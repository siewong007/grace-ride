//! Auto-arrange for the transport planning board: put passengers who have no driver yet
//! into cars, without touching anyone the board already assigned.
//!
//! Hard rules: a car never takes more seats than it has left, a driver who doesn't carpool
//! takes one booking per trip, and nobody drives themselves. Within those rules each
//! passenger goes where they cost least:
//! - **distance** to the nearest passenger already in that car (straight line, from cached
//!   coordinates; without coordinates, sharing a pickup area counts as near);
//! - a strong **penalty** when the driver doesn't serve the passenger's area, and a small
//!   one per extra area a driver covers, so specialists take their area first and drivers
//!   who cover several areas stay free for the others;
//! - a **bonus** for their previous driver, growing with how often they've ridden together.
//!
//! Hardest-to-place passengers go first (assistance needs, then fewest possible cars,
//! then the most seats), then a few passes move single passengers to a cheaper car.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::geo::{haversine_m, LatLng};

/// Distance cost unit: kilometres. Penalties and bonuses are in the same unit.
const AREA_PENALTY_KM: f64 = 8.0;
const PER_EXTRA_AREA_KM: f64 = 1.0;
const SAME_AREA_KM: f64 = 1.0;
const OTHER_AREA_KM: f64 = 6.0;
/// Starting an empty car costs a little, so nearby passengers share rather than spread out.
const EMPTY_CAR_KM: f64 = 2.0;
const LAST_DRIVER_KM: f64 = 2.0;
const PAIRED_LEG_CONTINUITY_KM: f64 = 3.0;
const RECURRING_AVAILABILITY_BONUS_KM: f64 = 1.5;
const SUPPER_MISMATCH_KM: f64 = 6.0;
const TIME_SPREAD_PENALTY_KM: f64 = 2.5;
const PER_RIDE_TOGETHER_KM: f64 = 0.5;
const MAX_TOGETHER: i64 = 5;
const IMPROVE_PASSES: usize = 3;
const MIN_GAIN_KM: f64 = 0.3;

/// Auto-arrange optimization objective. `Balanced` reproduces the legacy default weights.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArrangeStrategy {
    #[default]
    Balanced,
    MinCars,
    MinDetour,
}

#[derive(Clone, Copy, Debug)]
struct ArrangeWeights {
    empty_car_km: f64,
    distance_scale: f64,
    area_penalty_km: f64,
    per_extra_area_km: f64,
}

impl ArrangeWeights {
    fn for_strategy(strategy: ArrangeStrategy) -> Self {
        match strategy {
            ArrangeStrategy::Balanced => Self {
                empty_car_km: EMPTY_CAR_KM,
                distance_scale: 1.0,
                area_penalty_km: AREA_PENALTY_KM,
                per_extra_area_km: PER_EXTRA_AREA_KM,
            },
            ArrangeStrategy::MinCars => Self {
                empty_car_km: 25.0,
                distance_scale: 0.5,
                area_penalty_km: 7.0,
                per_extra_area_km: 0.5,
            },
            ArrangeStrategy::MinDetour => Self {
                empty_car_km: 0.4,
                distance_scale: 2.2,
                area_penalty_km: 9.0,
                per_extra_area_km: 1.2,
            },
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Rider {
    pub ride_id: i64,
    pub passenger_id: i64,
    pub seats: i64,
    pub area_id: i64,
    pub point: Option<LatLng>,
    pub needs_assistance: bool,
    pub assistance: String,
    /// Previous driver and how many rides they've shared.
    pub last: Option<(i64, i64)>,
    /// The group an event rider is matched on; only drivers who serve it are suggested.
    pub group: Option<i64>,
    /// Driver already holding/suggested for this ride's paired leg (continuity bonus on return leg).
    pub paired_driver_id: Option<i64>,
    /// Post-event supper plan (`unspecified` | `supper` | `direct_home`).
    pub supper_choice: String,
    /// Scheduled pickup timestamp (`YYYY-MM-DDTHH:MM`).
    pub pickup_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Car {
    pub driver_id: i64,
    /// Passenger seats free for this event (capacity minus seats held elsewhere then).
    pub seats_left: i64,
    pub carpool: bool,
    /// Bookings the driver already has elsewhere around the same time.
    pub other_rides: i64,
    pub area_ids: Vec<i64>,
    /// The groups this driver may drive for: their groups and every group below them.
    pub drive_groups: Vec<i64>,
    pub wheelchair_ok: bool,
    pub low_step: bool,
    pub child_seat: bool,
    /// Area IDs this driver regularly covers on the event's weekday.
    pub recurring_areas: Vec<i64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Placement {
    pub ride_id: i64,
    pub driver_id: i64,
    /// Closest passenger sharing the car, and how far in metres (None: no coordinates).
    pub near: Option<(i64, Option<f64>)>,
    pub in_area: bool,
    pub together: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Arrangement {
    pub placed: Vec<Placement>,
    /// Passengers no car had room for.
    pub unplaced: Vec<i64>,
}

/// `fixed`: ride id → driver id for passengers the board already assigned; they stay put.
pub fn arrange(riders: &[Rider], cars: &[Car], fixed: &HashMap<i64, i64>) -> Arrangement {
    arrange_with_weights(
        riders,
        cars,
        fixed,
        ArrangeWeights::for_strategy(ArrangeStrategy::Balanced),
    )
}

fn arrange_with_weights(
    riders: &[Rider],
    cars: &[Car],
    fixed: &HashMap<i64, i64>,
    weights: ArrangeWeights,
) -> Arrangement {
    let car_idx: HashMap<i64, usize> = cars
        .iter()
        .enumerate()
        .map(|(i, c)| (c.driver_id, i))
        .collect();
    let mut groups: Vec<Vec<usize>> = vec![Vec::new(); cars.len()];
    let mut open = Vec::new();
    for (i, r) in riders.iter().enumerate() {
        match fixed.get(&r.ride_id).and_then(|d| car_idx.get(d)) {
            Some(&c) => groups[c].push(i),
            None => open.push(i),
        }
    }

    let fits = |groups: &[Vec<usize>], c: usize, i: usize| -> bool {
        let car = &cars[c];
        let r = &riders[i];
        if r.passenger_id == car.driver_id {
            return false;
        }
        // Suggestions stay inside the rider's group; only an admin's manual pick goes outside.
        if r.group.is_some_and(|grp| !car.drive_groups.contains(&grp)) {
            return false;
        }
        // Accessibility compatibility: wheelchair needs wheelchair-accessible boot; stroller needs child_seat.
        let assist = r.assistance.trim().to_ascii_lowercase();
        let is_wheelchair = assist.contains("wheelchair") || r.assistance.contains("轮椅");
        let is_stroller = assist.contains("stroller")
            || assist.contains("child")
            || r.assistance.contains("婴儿车")
            || r.assistance.contains("安全座椅");
        if is_wheelchair && !car.wheelchair_ok {
            return false;
        }
        if is_stroller && !car.child_seat {
            return false;
        }
        let used_seats: i64 = groups[c].iter().map(|&j| riders[j].seats).sum();
        if used_seats + r.seats > car.seats_left {
            return false;
        }
        if !car.carpool && (car.other_rides > 0 || !groups[c].is_empty()) {
            return false;
        }
        true
    };

    let cost = |groups: &[Vec<usize>], c: usize, i: usize| -> f64 {
        let car = &cars[c];
        let r = &riders[i];
        let others: Vec<usize> = groups[c].iter().copied().filter(|&j| j != i).collect();
        let mut km = if others.is_empty() {
            weights.empty_car_km
        } else {
            others
                .iter()
                .map(|&j| distance_km(r, &riders[j]) * weights.distance_scale)
                .fold(f64::INFINITY, f64::min)
        };
        if car.area_ids.contains(&r.area_id) {
            km += weights.per_extra_area_km * car.area_ids.len().saturating_sub(1) as f64;
        } else {
            km += weights.area_penalty_km;
        }
        if let Some((prev, times)) = r.last {
            if prev == car.driver_id {
                km -= LAST_DRIVER_KM + PER_RIDE_TOGETHER_KM * times.min(MAX_TOGETHER) as f64;
            }
        }
        if r.paired_driver_id == Some(car.driver_id) {
            km -= PAIRED_LEG_CONTINUITY_KM;
        }
        if car.recurring_areas.contains(&r.area_id) {
            km -= RECURRING_AVAILABILITY_BONUS_KM;
        }
        if r.supper_choice == "supper" || r.supper_choice == "direct_home" {
            let clash = others.iter().any(|&j| {
                let oc = riders[j].supper_choice.as_str();
                (oc == "supper" || oc == "direct_home") && oc != r.supper_choice
            });
            if clash {
                km += SUPPER_MISMATCH_KM;
            }
        }
        if !r.pickup_at.is_empty() {
            if let Some(my_mins) = parse_pickup_minutes(&r.pickup_at) {
                let diverges = others.iter().any(|&j| {
                    parse_pickup_minutes(&riders[j].pickup_at)
                        .is_some_and(|om| (om - my_mins).abs() > 30)
                });
                if diverges {
                    km += TIME_SPREAD_PENALTY_KM;
                }
            }
        }
        km
    };

    // Hardest first.
    let options =
        |groups: &[Vec<usize>], i: usize| (0..cars.len()).filter(|&c| fits(groups, c, i)).count();
    open.sort_by_key(|&i| {
        (
            !riders[i].needs_assistance,
            options(&groups, i),
            -riders[i].seats,
            riders[i].ride_id,
        )
    });
    let mut unplaced = Vec::new();
    let mut placed_by_us: Vec<usize> = Vec::new();
    for &i in &open {
        let best = (0..cars.len())
            .filter(|&c| fits(&groups, c, i))
            .map(|c| (c, cost(&groups, c, i)))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        match best {
            Some((c, _)) => {
                groups[c].push(i);
                placed_by_us.push(i);
            }
            None => unplaced.push(riders[i].ride_id),
        }
    }

    let car_of = |groups: &[Vec<usize>], i: usize| groups.iter().position(|g| g.contains(&i));
    let total = |groups: &[Vec<usize>]| -> f64 {
        placed_by_us
            .iter()
            .filter_map(|&i| car_of(groups, i).map(|c| cost(groups, c, i)))
            .sum()
    };
    for _ in 0..IMPROVE_PASSES {
        let mut improved = false;
        for &i in &placed_by_us {
            let Some(from) = car_of(&groups, i) else {
                continue;
            };
            let before = total(&groups);
            let mut without = groups.clone();
            without[from].retain(|&j| j != i);
            let best = (0..cars.len())
                .filter(|&c| c != from && fits(&without, c, i))
                .map(|c| {
                    let mut g = without.clone();
                    g[c].push(i);
                    let t = total(&g);
                    (g, t)
                })
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((g, after)) = best {
                if after + MIN_GAIN_KM < before {
                    groups = g;
                    improved = true;
                }
            }
        }
        for (x, &i) in placed_by_us.iter().enumerate() {
            for &j in &placed_by_us[x + 1..] {
                let (Some(a), Some(b)) = (car_of(&groups, i), car_of(&groups, j)) else {
                    continue;
                };
                if a == b {
                    continue;
                }
                let mut g = groups.clone();
                g[a].retain(|&k| k != i);
                g[b].retain(|&k| k != j);
                if !fits(&g, b, i) {
                    continue;
                }
                g[b].push(i);
                if !fits(&g, a, j) {
                    continue;
                }
                g[a].push(j);
                if total(&g) + MIN_GAIN_KM < total(&groups) {
                    groups = g;
                    improved = true;
                }
            }
        }
        let movable = |g: &Vec<usize>| g.iter().all(|i| placed_by_us.contains(i));
        for a in 0..cars.len() {
            for b in a + 1..cars.len() {
                if !movable(&groups[a]) || !movable(&groups[b]) {
                    continue;
                }
                let mut g = groups.clone();
                g.swap(a, b);
                let ok = [a, b].iter().all(|&c| {
                    let members = std::mem::take(&mut g[c]);
                    let fits_all = members.iter().enumerate().all(|(k, &i)| {
                        let mut partial = g.clone();
                        partial[c] = members[..k].to_vec();
                        fits(&partial, c, i)
                    });
                    g[c] = members;
                    fits_all
                });
                if ok && total(&g) + MIN_GAIN_KM < total(&groups) {
                    groups = g;
                    improved = true;
                }
            }
        }
        if !improved {
            break;
        }
    }

    // Explain each placement.
    let mut placed = Vec::new();
    for (c, g) in groups.iter().enumerate() {
        for &i in g.iter().filter(|i| placed_by_us.contains(i)) {
            let r = &riders[i];
            let near = g
                .iter()
                .copied()
                .filter(|&j| j != i)
                .map(|j| (j, metres(r, &riders[j])))
                .min_by(|a, b| {
                    let key = |m: Option<f64>, j: usize| {
                        (m.unwrap_or(f64::INFINITY), riders[j].area_id != r.area_id)
                    };
                    key(a.1, a.0)
                        .partial_cmp(&key(b.1, b.0))
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .map(|(j, m)| (riders[j].ride_id, m));
            placed.push(Placement {
                ride_id: r.ride_id,
                driver_id: cars[c].driver_id,
                near,
                in_area: cars[c].area_ids.contains(&r.area_id),
                together: r
                    .last
                    .filter(|(d, _)| *d == cars[c].driver_id)
                    .map(|(_, t)| t)
                    .unwrap_or(0),
            });
        }
    }
    placed.sort_by_key(|p| p.ride_id);
    unplaced.sort();
    Arrangement { placed, unplaced }
}

/// Converts civil YYYY-MM-DD to days since 1970-01-01 (Howard Hinnant's algorithm).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = y - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn is_leap_year(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn days_in_month(y: i64, m: i64) -> i64 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(y) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// Parses `YYYY-MM-DDTHH:MM` or `YYYY-MM-DDTHH:MM:SS` into minutes since Unix epoch.
/// Pure `std` replacement for `chrono::NaiveDateTime` so WASM avoids timezone/date crates.
pub fn parse_pickup_minutes(s: &str) -> Option<i64> {
    let s = s.trim();
    let (date, time) = s.split_once('T')?;
    let mut dparts = date.split('-');
    let y: i64 = dparts.next()?.parse().ok()?;
    let m: i64 = dparts.next()?.parse().ok()?;
    let d: i64 = dparts.next()?.parse().ok()?;
    if dparts.next().is_some() || !(1..=12).contains(&m) || d < 1 || d > days_in_month(y, m) {
        return None;
    }

    let mut tparts = time.split(':');
    let hh: i64 = tparts.next()?.parse().ok()?;
    let mm: i64 = tparts.next()?.parse().ok()?;
    if let Some(ss_str) = tparts.next() {
        let ss: i64 = ss_str.parse().ok()?;
        if !(0..=59).contains(&ss) || tparts.next().is_some() {
            return None;
        }
    }
    if !(0..=23).contains(&hh) || !(0..=59).contains(&mm) {
        return None;
    }

    Some(days_from_civil(y, m, d) * 1440 + hh * 60 + mm)
}

fn metres(a: &Rider, b: &Rider) -> Option<f64> {
    Some(haversine_m(a.point?, b.point?))
}

fn distance_km(a: &Rider, b: &Rider) -> f64 {
    match metres(a, b) {
        Some(m) => m / 1000.0,
        None if a.area_id == b.area_id => SAME_AREA_KM,
        None => OTHER_AREA_KM,
    }
}

/* ---------------- Two-Leg Event Plan Orchestration (Shared Server + WASM) ---------------- */

#[derive(Clone, Debug, Deserialize)]
pub struct EventArrangeRideInput {
    pub ride_id: i64,
    pub passenger_id: i64,
    pub passenger_name: String,
    pub seats: i64,
    pub area_id: i64,
    #[serde(default)]
    pub point: Option<LatLng>,
    #[serde(default)]
    pub assistance: String,
    #[serde(default)]
    pub last: Option<(i64, i64)>,
    #[serde(default)]
    pub match_group_id: Option<i64>,
    #[serde(default)]
    pub leg: String,
    #[serde(default)]
    pub paired_ride_id: Option<i64>,
    #[serde(default)]
    pub supper_choice: String,
    #[serde(default)]
    pub pickup_at: String,
    #[serde(default)]
    pub driver_id: Option<i64>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct EventArrangeDriverInput {
    pub driver_id: i64,
    pub cap: i64,
    pub carpool: bool,
    #[serde(default)]
    pub other_outbound_seats: i64,
    #[serde(default)]
    pub other_outbound_rides: i64,
    #[serde(default)]
    pub other_return_seats: i64,
    #[serde(default)]
    pub other_return_rides: i64,
    #[serde(default)]
    pub area_ids: Vec<i64>,
    #[serde(default)]
    pub drive_group_ids: Vec<i64>,
    #[serde(default)]
    pub wheelchair_ok: bool,
    #[serde(default)]
    pub low_step: bool,
    #[serde(default)]
    pub child_seat: bool,
    #[serde(default)]
    pub recurring_area_ids: Vec<i64>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct EventArrangeVisitorInput {
    #[serde(default)]
    pub driver_id: Option<i64>,
    pub seats: i64,
    #[serde(default)]
    pub leg: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct EventArrangeDraftEntry {
    pub ride_id: i64,
    pub driver_id: Option<i64>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct EventArrangeInput {
    pub rides: Vec<EventArrangeRideInput>,
    pub drivers: Vec<EventArrangeDriverInput>,
    #[serde(default)]
    pub visitors: Vec<EventArrangeVisitorInput>,
    #[serde(default)]
    pub draft: Vec<EventArrangeDraftEntry>,
    #[serde(default)]
    pub strategy: ArrangeStrategy,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct ArrangeScenarioSummary {
    pub strategy: ArrangeStrategy,
    pub placed_count: usize,
    pub unplaced_count: usize,
    pub cars_used: usize,
    pub estimated_detour_km: f64,
    pub output: EventArrangeOutput,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct EventArrangeNear {
    pub ride_id: i64,
    pub name: Option<String>,
    pub km: Option<f64>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct EventArrangePlaced {
    pub ride_id: i64,
    pub driver_id: i64,
    pub near: Option<EventArrangeNear>,
    pub in_area: bool,
    pub together: i64,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct EventArrangeOutput {
    pub placed: Vec<EventArrangePlaced>,
    pub unplaced: Vec<i64>,
    pub approximate: usize,
}

/// Runs outbound then return-leg auto-arrangement identically to the backend handler,
/// keeping visitor seat/booking load and outbound→return driver continuity in sync.
pub fn arrange_event_plan(input: &EventArrangeInput) -> EventArrangeOutput {
    let approximate = input.rides.iter().filter(|r| r.point.is_none()).count();

    let visitor_load = |driver_id: i64, want_return: bool| -> (i64, i64) {
        input
            .visitors
            .iter()
            .filter(|v| v.driver_id == Some(driver_id) && (v.leg == "return") == want_return)
            .fold((0, 0), |(s, c), v| (s + v.seats, c + 1))
    };

    let arrange_leg = |want_return: bool, outbound_drivers: &HashMap<i64, i64>| -> Arrangement {
        let leg_rides: Vec<&EventArrangeRideInput> = input
            .rides
            .iter()
            .filter(|r| (r.leg == "return") == want_return)
            .collect();
        let riders: Vec<Rider> = leg_rides
            .iter()
            .map(|r| Rider {
                ride_id: r.ride_id,
                passenger_id: r.passenger_id,
                seats: r.seats,
                area_id: r.area_id,
                point: r.point,
                needs_assistance: !r.assistance.is_empty(),
                assistance: r.assistance.clone(),
                last: r.last,
                group: r.match_group_id,
                paired_driver_id: r
                    .paired_ride_id
                    .and_then(|pid| outbound_drivers.get(&pid).copied()),
                supper_choice: if r.supper_choice.is_empty() {
                    "unspecified".to_string()
                } else {
                    r.supper_choice.clone()
                },
                pickup_at: r.pickup_at.clone(),
            })
            .collect();
        let cars: Vec<Car> = input
            .drivers
            .iter()
            .map(|d| {
                let (o_seats, o_rides) = if want_return {
                    (d.other_return_seats, d.other_return_rides)
                } else {
                    (d.other_outbound_seats, d.other_outbound_rides)
                };
                let (v_seats, v_cnt) = visitor_load(d.driver_id, want_return);
                Car {
                    driver_id: d.driver_id,
                    seats_left: d.cap - o_seats - v_seats,
                    carpool: d.carpool,
                    other_rides: o_rides + v_cnt,
                    area_ids: d.area_ids.clone(),
                    drive_groups: d.drive_group_ids.clone(),
                    wheelchair_ok: d.wheelchair_ok,
                    low_step: d.low_step,
                    child_seat: d.child_seat,
                    recurring_areas: d.recurring_area_ids.clone(),
                }
            })
            .collect();
        let known: HashSet<i64> = leg_rides.iter().map(|r| r.ride_id).collect();
        let fixed: HashMap<i64, i64> = input
            .draft
            .iter()
            .filter(|e| known.contains(&e.ride_id))
            .filter_map(|e| e.driver_id.map(|d| (e.ride_id, d)))
            .collect();
        let weights = ArrangeWeights::for_strategy(input.strategy);
        arrange_with_weights(&riders, &cars, &fixed, weights)
    };

    let empty_paired = HashMap::new();
    let out_res = arrange_leg(false, &empty_paired);
    let mut outbound_drivers: HashMap<i64, i64> = input
        .rides
        .iter()
        .filter(|r| r.leg != "return")
        .filter_map(|r| r.driver_id.map(|d| (r.ride_id, d)))
        .collect();
    for e in &input.draft {
        if let Some(d) = e.driver_id {
            outbound_drivers.insert(e.ride_id, d);
        }
    }
    for p in &out_res.placed {
        outbound_drivers.insert(p.ride_id, p.driver_id);
    }

    let ret_res = arrange_leg(true, &outbound_drivers);
    let names: HashMap<i64, &str> = input
        .rides
        .iter()
        .map(|r| (r.ride_id, r.passenger_name.as_str()))
        .collect();

    let placed = out_res
        .placed
        .into_iter()
        .chain(ret_res.placed)
        .map(|p| EventArrangePlaced {
            ride_id: p.ride_id,
            driver_id: p.driver_id,
            near: p.near.map(|(ride, m)| EventArrangeNear {
                ride_id: ride,
                name: names.get(&ride).map(|s| (*s).to_string()),
                km: m.map(|m| (m / 100.0).round() / 10.0),
            }),
            in_area: p.in_area,
            together: p.together,
        })
        .collect();
    let unplaced = out_res
        .unplaced
        .into_iter()
        .chain(ret_res.unplaced)
        .collect();

    EventArrangeOutput {
        placed,
        unplaced,
        approximate,
    }
}

/// Evaluates all three planning strategies (`balanced`, `min_cars`, `min_detour`) in one pass
/// so admins can compare car count vs detour trade-offs before accepting.
pub fn arrange_event_plan_scenarios(input: &EventArrangeInput) -> Vec<ArrangeScenarioSummary> {
    [
        ArrangeStrategy::Balanced,
        ArrangeStrategy::MinCars,
        ArrangeStrategy::MinDetour,
    ]
    .into_iter()
    .map(|strategy| {
        let mut scoped = input.clone();
        scoped.strategy = strategy;
        let output = arrange_event_plan(&scoped);
        let mut active_drivers: HashSet<i64> =
            input.draft.iter().filter_map(|d| d.driver_id).collect();
        for p in &output.placed {
            active_drivers.insert(p.driver_id);
        }
        let detour_sum: f64 = output
            .placed
            .iter()
            .filter_map(|p| p.near.as_ref().and_then(|n| n.km))
            .sum();
        ArrangeScenarioSummary {
            strategy,
            placed_count: output.placed.len(),
            unplaced_count: output.unplaced.len(),
            cars_used: active_drivers.len(),
            estimated_detour_km: (detour_sum * 10.0).round() / 10.0,
            output,
        }
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rider(id: i64, area: i64, at: Option<(f64, f64)>) -> Rider {
        Rider {
            ride_id: id,
            passenger_id: 100 + id,
            seats: 1,
            area_id: area,
            point: at.map(|(lat, lng)| LatLng { lat, lng }),
            needs_assistance: false,
            assistance: String::new(),
            last: None,
            group: None,
            paired_driver_id: None,
            supper_choice: "unspecified".into(),
            pickup_at: String::new(),
        }
    }
    fn car(id: i64, seats: i64, areas: &[i64]) -> Car {
        Car {
            driver_id: id,
            seats_left: seats,
            carpool: true,
            other_rides: 0,
            area_ids: areas.to_vec(),
            drive_groups: Vec::new(),
            wheelchair_ok: false,
            low_step: false,
            child_seat: false,
            recurring_areas: Vec::new(),
        }
    }

    #[test]
    fn pickup_minutes_handles_leap_years_and_month_boundaries() {
        let feb28_leap = parse_pickup_minutes("2024-02-28T23:45").unwrap();
        let feb29_leap = parse_pickup_minutes("2024-02-29T00:10:00").unwrap();
        assert_eq!(feb29_leap - feb28_leap, 25);

        let feb28_nonleap = parse_pickup_minutes("2026-02-28T23:45").unwrap();
        let mar01_nonleap = parse_pickup_minutes("2026-03-01T00:20").unwrap();
        assert_eq!(mar01_nonleap - feb28_nonleap, 35);

        assert_eq!(parse_pickup_minutes("2026-02-29T09:00"), None);
        assert_eq!(parse_pickup_minutes("bad"), None);
    }

    #[test]
    fn event_riders_are_suggested_only_drivers_from_their_group() {
        let youth = Rider {
            group: Some(7),
            ..rider(1, 1, None)
        };
        let outsider = car(10, 4, &[1]);
        let insider = Car {
            drive_groups: vec![7],
            ..car(11, 4, &[2])
        };
        let a = arrange(
            std::slice::from_ref(&youth),
            std::slice::from_ref(&outsider),
            &HashMap::new(),
        );
        assert_eq!(driver_of(&a, 1), None, "no in-group driver: left for staff");
        let a = arrange(&[youth], &[outsider, insider], &HashMap::new());
        assert_eq!(driver_of(&a, 1), Some(11));
    }
    fn driver_of(a: &Arrangement, ride: i64) -> Option<i64> {
        a.placed
            .iter()
            .find(|p| p.ride_id == ride)
            .map(|p| p.driver_id)
    }

    #[test]
    fn neighbours_share_a_car_and_areas_are_respected() {
        let riders = vec![
            rider(1, 1, Some((3.100, 101.600))),
            rider(2, 1, Some((3.101, 101.601))),
            rider(3, 2, Some((3.190, 101.640))),
            rider(4, 2, Some((3.191, 101.641))),
        ];
        let cars = vec![car(10, 2, &[1]), car(20, 2, &[2])];
        let a = arrange(&riders, &cars, &HashMap::new());
        assert!(a.unplaced.is_empty());
        assert_eq!(driver_of(&a, 1), Some(10));
        assert_eq!(driver_of(&a, 2), Some(10));
        assert_eq!(driver_of(&a, 3), Some(20));
        assert_eq!(driver_of(&a, 4), Some(20));
        let p2 = a.placed.iter().find(|p| p.ride_id == 2).unwrap();
        assert_eq!(p2.near.as_ref().map(|n| n.0), Some(1));
        assert!(p2.near.as_ref().unwrap().1.unwrap() < 200.0);
        assert!(p2.in_area);
    }

    #[test]
    fn seats_one_booking_rule_and_self_driving_are_hard_limits() {
        let riders = vec![rider(1, 1, None), rider(2, 1, None), rider(3, 1, None)];
        let mut solo = car(10, 4, &[1]);
        solo.carpool = false;
        let mut me = car(102, 4, &[1]);
        me.seats_left = 4;
        let a = arrange(&riders, &[solo, me, car(30, 0, &[1])], &HashMap::new());
        assert_eq!(
            a.placed.iter().filter(|p| p.driver_id == 10).count(),
            1,
            "no carpool: one booking"
        );
        assert_ne!(driver_of(&a, 2), Some(102), "nobody drives themselves");
        assert!(
            a.placed.iter().all(|p| p.driver_id != 30),
            "a full car takes nobody"
        );
        assert_eq!(a.placed.len() + a.unplaced.len(), 3);
    }

    #[test]
    fn fixed_assignments_stay_and_count_against_seats() {
        let riders = vec![rider(1, 1, None), rider(2, 1, None), rider(3, 1, None)];
        let cars = vec![car(10, 2, &[1]), car(20, 2, &[1])];
        let fixed = HashMap::from([(1, 20), (2, 20)]);
        let a = arrange(&riders, &cars, &fixed);
        assert_eq!(
            a.placed,
            vec![Placement {
                ride_id: 3,
                driver_id: 10,
                near: None,
                in_area: true,
                together: 0
            }]
        );
    }

    #[test]
    fn previous_driver_wins_a_close_call_and_full_boards_report_unplaced() {
        let mut r = rider(1, 1, None);
        r.last = Some((20, 3));
        let a = arrange(
            &[r, rider(2, 1, None)],
            &[car(10, 1, &[1]), car(20, 1, &[1])],
            &HashMap::new(),
        );
        assert_eq!(driver_of(&a, 1), Some(20));
        assert_eq!(
            a.placed.iter().find(|p| p.ride_id == 1).unwrap().together,
            3
        );

        let a = arrange(
            &[rider(1, 1, None), rider(2, 1, None)],
            &[car(10, 1, &[1])],
            &HashMap::new(),
        );
        assert_eq!(a.placed.len(), 1);
        assert_eq!(a.unplaced.len(), 1);
    }

    #[test]
    fn swaps_free_a_two_area_driver_for_the_area_only_they_serve() {
        let riders = vec![
            rider(1, 1, Some((3.100, 101.600))),
            rider(2, 1, Some((3.101, 101.600))),
            rider(3, 2, Some((3.130, 101.600))),
            rider(4, 2, Some((3.131, 101.600))),
        ];
        let cars = vec![car(10, 2, &[1, 2]), car(20, 2, &[1])];
        let a = arrange(&riders, &cars, &HashMap::new());
        assert!(a.placed.iter().all(|p| p.in_area), "{a:?}");
        assert_eq!(driver_of(&a, 3), Some(10));
        assert_eq!(driver_of(&a, 4), Some(10));
    }

    #[test]
    fn specialists_take_their_area_so_flexible_drivers_cover_the_rest() {
        let mut riders = Vec::new();
        for i in 0..6 {
            riders.push(rider(i, 4, Some((3.050 + i as f64 * 0.001, 101.585))));
            riders.push(rider(10 + i, 6, Some((3.025 + i as f64 * 0.001, 101.620))));
        }
        let cars = vec![car(10, 4, &[4]), car(20, 6, &[4, 6]), car(30, 4, &[6])];
        let a = arrange(&riders, &cars, &HashMap::new());
        assert!(a.unplaced.is_empty());
        assert!(a.placed.iter().all(|p| p.in_area), "{a:?}");
    }

    #[test]
    fn assistance_needs_are_placed_first() {
        let mut needs = rider(2, 1, None);
        needs.needs_assistance = true;
        let a = arrange(
            &[rider(1, 1, None), needs],
            &[car(10, 1, &[1])],
            &HashMap::new(),
        );
        assert_eq!(driver_of(&a, 2), Some(10));
        assert_eq!(a.unplaced, vec![1]);
    }

    #[test]
    fn wheelchair_and_stroller_require_compatible_vehicles() {
        let mut wheel = rider(1, 1, None);
        wheel.needs_assistance = true;
        wheel.assistance = "wheelchair".into();
        let mut stroller = rider(2, 1, None);
        stroller.needs_assistance = true;
        stroller.assistance = "stroller".into();

        let plain = car(10, 4, &[1]);
        let mut child_car = car(11, 4, &[1]);
        child_car.child_seat = true;
        let mut wheel_car = car(12, 4, &[1]);
        wheel_car.wheelchair_ok = true;
        wheel_car.low_step = true;

        let a = arrange(
            &[wheel.clone()],
            &[plain.clone(), child_car.clone()],
            &HashMap::new(),
        );
        assert_eq!(driver_of(&a, 1), None);
        assert_eq!(a.unplaced, vec![1]);

        let a = arrange(
            &[wheel, stroller],
            &[plain, child_car, wheel_car],
            &HashMap::new(),
        );
        assert_eq!(driver_of(&a, 1), Some(12));
        assert_eq!(driver_of(&a, 2), Some(11));
    }

    #[test]
    fn two_leg_event_arrange_propagates_outbound_driver_and_visitors() {
        let res = arrange_event_plan(&EventArrangeInput {
            rides: vec![
                EventArrangeRideInput {
                    ride_id: 1,
                    passenger_id: 101,
                    passenger_name: "Alice".into(),
                    seats: 1,
                    area_id: 1,
                    point: None,
                    assistance: String::new(),
                    last: None,
                    match_group_id: None,
                    leg: "outbound".into(),
                    paired_ride_id: None,
                    supper_choice: "unspecified".into(),
                    pickup_at: "2026-12-06T09:00".into(),
                    driver_id: None,
                },
                EventArrangeRideInput {
                    ride_id: 2,
                    passenger_id: 101,
                    passenger_name: "Alice".into(),
                    seats: 1,
                    area_id: 1,
                    point: None,
                    assistance: String::new(),
                    last: None,
                    match_group_id: None,
                    leg: "return".into(),
                    paired_ride_id: Some(1),
                    supper_choice: "unspecified".into(),
                    pickup_at: "2026-12-06T12:30".into(),
                    driver_id: None,
                },
            ],
            drivers: vec![
                EventArrangeDriverInput {
                    driver_id: 10,
                    cap: 2,
                    carpool: true,
                    other_outbound_seats: 0,
                    other_outbound_rides: 0,
                    other_return_seats: 0,
                    other_return_rides: 0,
                    area_ids: vec![1],
                    drive_group_ids: vec![],
                    wheelchair_ok: false,
                    low_step: false,
                    child_seat: false,
                    recurring_area_ids: vec![],
                },
                EventArrangeDriverInput {
                    driver_id: 20,
                    cap: 2,
                    carpool: true,
                    other_outbound_seats: 0,
                    other_outbound_rides: 0,
                    other_return_seats: 0,
                    other_return_rides: 0,
                    area_ids: vec![1],
                    drive_group_ids: vec![],
                    wheelchair_ok: false,
                    low_step: false,
                    child_seat: false,
                    recurring_area_ids: vec![],
                },
            ],
            visitors: vec![EventArrangeVisitorInput {
                driver_id: Some(10),
                seats: 2,
                leg: "return".into(),
            }],
            draft: vec![],
            strategy: ArrangeStrategy::Balanced,
        });
        assert_eq!(res.approximate, 2);
        assert!(res.unplaced.is_empty());
        let p_out = res.placed.iter().find(|p| p.ride_id == 1).unwrap();
        let p_ret = res.placed.iter().find(|p| p.ride_id == 2).unwrap();
        // Outbound can pick 10 or 20, return cannot use 10 because visitors filled its 2 return seats.
        assert_eq!(p_ret.driver_id, 20);
        assert!(p_out.driver_id == 10 || p_out.driver_id == 20);
    }

    #[test]
    fn scenarios_compare_min_cars_and_min_detour_strategies() {
        let make_ride = |id: i64, lat: f64, lng: f64| EventArrangeRideInput {
            ride_id: id,
            passenger_id: 200 + id,
            passenger_name: format!("R{id}"),
            seats: 1,
            area_id: 1,
            point: Some(LatLng { lat, lng }),
            assistance: String::new(),
            last: None,
            match_group_id: None,
            leg: "outbound".into(),
            paired_ride_id: None,
            supper_choice: "unspecified".into(),
            pickup_at: String::new(),
            driver_id: None,
        };
        let make_driver = |id: i64| EventArrangeDriverInput {
            driver_id: id,
            cap: 3,
            carpool: true,
            other_outbound_seats: 0,
            other_outbound_rides: 0,
            other_return_seats: 0,
            other_return_rides: 0,
            area_ids: vec![1],
            drive_group_ids: vec![],
            wheelchair_ok: false,
            low_step: false,
            child_seat: false,
            recurring_area_ids: vec![],
        };
        let input = EventArrangeInput {
            rides: vec![
                make_ride(1, 3.100, 101.600),
                make_ride(2, 3.102, 101.602),
                make_ride(3, 3.220, 101.720), // ~18 km away
            ],
            drivers: vec![make_driver(10), make_driver(20)],
            visitors: vec![],
            draft: vec![],
            strategy: ArrangeStrategy::Balanced,
        };
        let scenarios = arrange_event_plan_scenarios(&input);
        assert_eq!(scenarios.len(), 3);
        let min_cars = scenarios
            .iter()
            .find(|s| s.strategy == ArrangeStrategy::MinCars)
            .expect("min_cars");
        let min_detour = scenarios
            .iter()
            .find(|s| s.strategy == ArrangeStrategy::MinDetour)
            .expect("min_detour");
        assert_eq!(min_cars.placed_count, 3);
        assert_eq!(min_cars.cars_used, 1);
        assert_eq!(min_detour.placed_count, 3);
        assert!(min_detour.estimated_detour_km <= min_cars.estimated_detour_km);
    }
}
