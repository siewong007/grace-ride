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
const LOW_STEP_BONUS_KM: f64 = 2.5;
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BottleneckKind {
    WheelchairShortage,
    ChildSeatShortage,
    GroupScopeMismatch,
    NonCarpoolLocked,
    SeatFragmentation,
    TotalCapacityShortage,
    DriverIsPassenger,
    NoDriversAvailable,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RescueOption {
    pub kind: String,
    #[serde(default)]
    pub driver_id: Option<i64>,
    pub free_seats: i64,
    #[serde(default)]
    pub km: Option<f64>,
    pub seats_needed: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UnplacedDiagnosis {
    pub ride_id: i64,
    pub primary_bottleneck: BottleneckKind,
    pub seats_needed: i64,
    pub total_free_seats_compatible: i64,
    #[serde(default)]
    pub rescue_options: Vec<RescueOption>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Arrangement {
    pub placed: Vec<Placement>,
    /// Passengers no car had room for.
    pub unplaced: Vec<i64>,
    /// Number of riders saved from unplaced via augmenting-path car rebalancing.
    #[serde(default)]
    pub rescued_count: usize,
    /// Counterfactual bottleneck explanations and rescue hints for each remaining unplaced ride.
    #[serde(default)]
    pub diagnoses: Vec<UnplacedDiagnosis>,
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
    let n_r = riders.len();
    let n_c = cars.len();
    let car_idx: HashMap<i64, usize> = cars
        .iter()
        .enumerate()
        .map(|(i, c)| (c.driver_id, i))
        .collect();
    let mut groups: Vec<Vec<usize>> = vec![Vec::new(); n_c];
    let mut car_seats: Vec<i64> = vec![0; n_c];
    let mut rider_car: Vec<Option<usize>> = vec![None; n_r];
    let mut is_fixed: Vec<bool> = vec![false; n_r];
    let mut open = Vec::new();
    let seat_of = |idx: usize| -> i64 { riders[idx].seats.max(1) };
    let clean_point = |pt: Option<LatLng>| -> Option<LatLng> {
        pt.filter(|p| {
            p.lat.is_finite()
                && (-90.0..=90.0).contains(&p.lat)
                && p.lng.is_finite()
                && (-180.0..=180.0).contains(&p.lng)
        })
    };

    for (i, r) in riders.iter().enumerate() {
        if let Some(&d) = fixed.get(&r.ride_id) {
            is_fixed[i] = true;
            if let Some(&c) = car_idx.get(&d) {
                groups[c].push(i);
                car_seats[c] += seat_of(i);
                rider_car[i] = Some(c);
            }
        } else {
            open.push(i);
        }
    }

    if n_c == 0 || open.is_empty() {
        let mut unplaced: Vec<i64> = open.iter().map(|&i| riders[i].ride_id).collect();
        unplaced.sort();
        let mut diagnoses: Vec<UnplacedDiagnosis> = open
            .into_iter()
            .map(|i| UnplacedDiagnosis {
                ride_id: riders[i].ride_id,
                primary_bottleneck: BottleneckKind::NoDriversAvailable,
                seats_needed: seat_of(i),
                total_free_seats_compatible: 0,
                rescue_options: vec![RescueOption {
                    kind: "add_capacity".into(),
                    driver_id: None,
                    free_seats: 0,
                    km: None,
                    seats_needed: seat_of(i),
                }],
            })
            .collect();
        diagnoses.sort_by_key(|d| d.ride_id);
        return Arrangement {
            placed: Vec::new(),
            unplaced,
            rescued_count: 0,
            diagnoses,
        };
    }

    // Precompute immutable per-rider metadata once.
    struct RiderMeta {
        is_wheelchair: bool,
        is_stroller: bool,
        prefers_low_step: bool,
        supper: u8,
        pickup_mins: Option<i64>,
    }
    let meta: Vec<RiderMeta> = riders
        .iter()
        .map(|r| {
            let trimmed = r.assistance.trim();
            let (is_wheelchair, is_stroller, prefers_low_step) = if trimmed.is_empty() {
                (false, false, false)
            } else {
                let assist = trimmed.to_ascii_lowercase();
                (
                    assist.contains("wheelchair")
                        || assist.contains("kerusi roda")
                        || r.assistance.contains("轮椅")
                        || r.assistance.contains("輪椅"),
                    assist.contains("stroller")
                        || assist.contains("child")
                        || assist.contains("kereta sorong")
                        || r.assistance.contains("婴儿车")
                        || r.assistance.contains("嬰兒車")
                        || r.assistance.contains("儿童座椅")
                        || r.assistance.contains("兒童座椅")
                        || r.assistance.contains("安全座椅"),
                    assist.contains("low step")
                        || assist.contains("low-step")
                        || assist.contains("walker")
                        || assist.contains("cane")
                        || assist.contains("crutch")
                        || assist.contains("elder")
                        || r.assistance.contains("低底盘")
                        || r.assistance.contains("低台阶")
                        || r.assistance.contains("拐杖")
                        || r.assistance.contains("助行器")
                        || r.assistance.contains("行动不便")
                        || r.assistance.contains("上车困难"),
                )
            };
            let supper = match r.supper_choice.as_str() {
                "supper" => 1,
                "direct_home" => 2,
                _ => 0,
            };
            let pickup_mins = if r.pickup_at.is_empty() {
                None
            } else {
                parse_pickup_minutes(&r.pickup_at)
            };
            RiderMeta {
                is_wheelchair,
                is_stroller,
                prefers_low_step,
                supper,
                pickup_mins,
            }
        })
        .collect();

    // Precompute flat symmetric distance matrix `n_r * n_r` (half trig calls).
    let mut dist_scaled_km = vec![0.0_f64; n_r * n_r];
    for i in 0..n_r {
        for j in (i + 1)..n_r {
            let d = distance_km_clean(
                riders[i].area_id,
                clean_point(riders[i].point),
                riders[j].area_id,
                clean_point(riders[j].point),
            ) * weights.distance_scale;
            dist_scaled_km[i * n_r + j] = d;
            dist_scaled_km[j * n_r + i] = d;
        }
    }

    // Precompute flat `n_c * n_r` static compatibility and base per-(car, rider) cost.
    let mut can_pair = vec![false; n_c * n_r];
    let mut base_cost = vec![0.0_f64; n_c * n_r];
    for (c, car) in cars.iter().enumerate() {
        let row_off = c * n_r;
        let extra_area_cost =
            weights.per_extra_area_km * car.area_ids.len().saturating_sub(1) as f64;
        for (i, (r, m)) in riders.iter().zip(meta.iter()).enumerate() {
            let ok = r.passenger_id != car.driver_id
                && !r.group.is_some_and(|grp| !car.drive_groups.contains(&grp))
                && (!m.is_wheelchair || car.wheelchair_ok)
                && (!m.is_stroller || car.child_seat);
            can_pair[row_off + i] = ok;

            let mut km = if car.area_ids.contains(&r.area_id) {
                extra_area_cost
            } else {
                weights.area_penalty_km
            };
            if let Some((prev, times)) = r.last {
                if prev == car.driver_id {
                    km -= LAST_DRIVER_KM + PER_RIDE_TOGETHER_KM * times.min(MAX_TOGETHER) as f64;
                }
            }
            if r.paired_driver_id == Some(car.driver_id) {
                km -= PAIRED_LEG_CONTINUITY_KM;
            }
            if m.prefers_low_step && car.low_step {
                km -= LOW_STEP_BONUS_KM;
            }
            if car.recurring_areas.contains(&r.area_id) {
                km -= RECURRING_AVAILABILITY_BONUS_KM;
            }
            base_cost[row_off + i] = km;
        }
    }

    let fits_into = |c: usize, used_seats: i64, count: usize, i: usize| -> bool {
        let car = &cars[c];
        can_pair[c * n_r + i]
            && used_seats + seat_of(i) <= car.seats_left
            && (car.carpool || (car.other_rides == 0 && count == 0))
    };

    let rider_cost_in = |c: usize, members: &[usize], i: usize| -> f64 {
        let mut km = base_cost[c * n_r + i];
        let mut min_dist = f64::INFINITY;
        let mut has_other = false;
        let my_sup = meta[i].supper;
        let mut clash = false;
        let my_mins = meta[i].pickup_mins;
        let mut diverges = false;
        let d_off = i * n_r;
        for &j in members {
            if j == i {
                continue;
            }
            has_other = true;
            let d = dist_scaled_km[d_off + j];
            if d < min_dist {
                min_dist = d;
            }
            if !clash && my_sup != 0 {
                let oc = meta[j].supper;
                if oc != 0 && oc != my_sup {
                    clash = true;
                }
            }
            if !diverges {
                if let (Some(a), Some(b)) = (my_mins, meta[j].pickup_mins) {
                    if (b - a).abs() > 30 {
                        diverges = true;
                    }
                }
            }
        }
        km += if has_other {
            min_dist
        } else {
            weights.empty_car_km
        };
        if clash {
            km += SUPPER_MISMATCH_KM;
        }
        if diverges {
            km += TIME_SPREAD_PENALTY_KM;
        }
        km
    };

    let mut is_placed_by_us = vec![false; n_r];
    let car_cost = |c: usize, members: &[usize], placed_flags: &[bool]| -> f64 {
        let mut s = 0.0;
        for &i in members {
            if placed_flags[i] {
                s += rider_cost_in(c, members, i);
            }
        }
        s
    };

    // Hardest first.
    open.sort_by_key(|&i| {
        let opts = (0..n_c)
            .filter(|&c| fits_into(c, car_seats[c], groups[c].len(), i))
            .count();
        (
            !riders[i].needs_assistance,
            opts,
            -seat_of(i),
            riders[i].ride_id,
        )
    });
    let mut unplaced_indices: Vec<usize> = Vec::new();
    let mut placed_by_us: Vec<usize> = Vec::with_capacity(open.len());
    for &i in &open {
        let mut best: Option<(usize, f64)> = None;
        for c in 0..n_c {
            if !fits_into(c, car_seats[c], groups[c].len(), i) {
                continue;
            }
            groups[c].push(i);
            let sc = rider_cost_in(c, &groups[c], i);
            groups[c].pop();
            if best.is_none_or(|(_, bc)| sc < bc) {
                best = Some((c, sc));
            }
        }
        match best {
            Some((c, _)) => {
                groups[c].push(i);
                car_seats[c] += seat_of(i);
                rider_car[i] = Some(c);
                is_placed_by_us[i] = true;
                placed_by_us.push(i);
            }
            None => unplaced_indices.push(i),
        }
    }

    // Smart Rescue Pass: bounded 1-hop, pair-eviction, and 2-hop Kempe-chain rebalancing
    // to recover unplaced riders blocked by greedy car hogging or seat fragmentation.
    let mut rescued_count: usize = 0;
    if !unplaced_indices.is_empty() {
        unplaced_indices.sort_by_key(|&i| {
            let compat = (0..n_c).filter(|&c| can_pair[c * n_r + i]).count();
            (
                !(meta[i].is_wheelchair || meta[i].is_stroller || riders[i].needs_assistance),
                -seat_of(i),
                compat,
                riders[i].ride_id,
            )
        });

        let mut remaining_unplaced: Vec<usize> = Vec::with_capacity(unplaced_indices.len());
        enum RescueMove {
            OneHop {
                target_car: usize,
                evict: usize,
                dest: usize,
            },
            TwoEvict {
                target_car: usize,
                evict1: usize,
                dest1: usize,
                evict2: usize,
                dest2: usize,
            },
            KempeTwoHop {
                target_car: usize,
                evict1: usize,
                mid_car: usize,
                evict2: usize,
                dest2: usize,
            },
        }

        for u in unplaced_indices {
            let su = seat_of(u);
            let mut chosen: Option<(f64, RescueMove)> = None;

            for c in 0..n_c {
                if !can_pair[c * n_r + u] || cars[c].seats_left < su {
                    continue;
                }
                if !cars[c].carpool
                    && (cars[c].other_rides > 0
                        || groups[c].iter().any(|&idx| !is_placed_by_us[idx]))
                {
                    continue;
                }
                let movable: Vec<usize> = groups[c]
                    .iter()
                    .copied()
                    .filter(|&idx| is_placed_by_us[idx])
                    .collect();
                if movable.is_empty() {
                    continue;
                }

                // 1. Single-rider eviction (r1: c -> c2, u -> c).
                for &r1 in &movable {
                    let s1 = seat_of(r1);
                    let rem_seats = car_seats[c] - s1;
                    let rem_cnt = groups[c].len() - 1;
                    if rem_seats + su > cars[c].seats_left {
                        continue;
                    }
                    if !cars[c].carpool && rem_cnt > 0 {
                        continue;
                    }
                    for c2 in 0..n_c {
                        if c2 == c || !fits_into(c2, car_seats[c2], groups[c2].len(), r1) {
                            continue;
                        }
                        let score = base_cost[c * n_r + u] + base_cost[c2 * n_r + r1]
                            - base_cost[c * n_r + r1];
                        if chosen.as_ref().is_none_or(|(best, _)| score < *best) {
                            chosen = Some((
                                score,
                                RescueMove::OneHop {
                                    target_car: c,
                                    evict: r1,
                                    dest: c2,
                                },
                            ));
                        }
                    }
                }

                // 2. Pair eviction (evict two 1-2 seat riders to fit a multi-seat party u in carpool).
                if chosen.is_none() && cars[c].carpool && movable.len() >= 2 {
                    for (idx_a, &r1) in movable.iter().enumerate() {
                        let s1 = seat_of(r1);
                        for &r2 in &movable[idx_a + 1..] {
                            let s2 = seat_of(r2);
                            if car_seats[c] - s1 - s2 + su > cars[c].seats_left {
                                continue;
                            }
                            for c2 in 0..n_c {
                                if c2 == c || !fits_into(c2, car_seats[c2], groups[c2].len(), r1) {
                                    continue;
                                }
                                let c2_seats_after = car_seats[c2] + s1;
                                let c2_cnt_after = groups[c2].len() + 1;
                                for c3 in 0..n_c {
                                    if c3 == c {
                                        continue;
                                    }
                                    let (u3_seats, u3_cnt) = if c3 == c2 {
                                        (c2_seats_after, c2_cnt_after)
                                    } else {
                                        (car_seats[c3], groups[c3].len())
                                    };
                                    if !fits_into(c3, u3_seats, u3_cnt, r2) {
                                        continue;
                                    }
                                    let score = base_cost[c * n_r + u]
                                        + base_cost[c2 * n_r + r1]
                                        + base_cost[c3 * n_r + r2]
                                        - base_cost[c * n_r + r1]
                                        - base_cost[c * n_r + r2];
                                    if chosen.as_ref().is_none_or(|(best, _)| score < *best) {
                                        chosen = Some((
                                            score,
                                            RescueMove::TwoEvict {
                                                target_car: c,
                                                evict1: r1,
                                                dest1: c2,
                                                evict2: r2,
                                                dest2: c3,
                                            },
                                        ));
                                    }
                                }
                            }
                        }
                    }
                }

                // 3. 2-hop Kempe chain (r2: c2 -> c3, r1: c -> c2, u -> c).
                if chosen.is_none() {
                    for &r1 in &movable {
                        let s1 = seat_of(r1);
                        if car_seats[c] - s1 + su > cars[c].seats_left {
                            continue;
                        }
                        if !cars[c].carpool && groups[c].len() > 1 {
                            continue;
                        }
                        for c2 in 0..n_c {
                            if c2 == c || !can_pair[c2 * n_r + r1] || cars[c2].seats_left < s1 {
                                continue;
                            }
                            if !cars[c2].carpool
                                && (cars[c2].other_rides > 0
                                    || groups[c2].iter().any(|&idx| !is_placed_by_us[idx]))
                            {
                                continue;
                            }
                            for &r2 in &groups[c2] {
                                if !is_placed_by_us[r2] {
                                    continue;
                                }
                                let s2 = seat_of(r2);
                                if car_seats[c2] - s2 + s1 > cars[c2].seats_left {
                                    continue;
                                }
                                if !cars[c2].carpool && groups[c2].len() > 1 {
                                    continue;
                                }
                                for c3 in 0..n_c {
                                    if c3 == c
                                        || c3 == c2
                                        || !fits_into(c3, car_seats[c3], groups[c3].len(), r2)
                                    {
                                        continue;
                                    }
                                    let score = base_cost[c * n_r + u]
                                        + base_cost[c2 * n_r + r1]
                                        + base_cost[c3 * n_r + r2]
                                        - base_cost[c * n_r + r1]
                                        - base_cost[c2 * n_r + r2]
                                        + 1.0;
                                    if chosen.as_ref().is_none_or(|(best, _)| score < *best) {
                                        chosen = Some((
                                            score,
                                            RescueMove::KempeTwoHop {
                                                target_car: c,
                                                evict1: r1,
                                                mid_car: c2,
                                                evict2: r2,
                                                dest2: c3,
                                            },
                                        ));
                                    }
                                }
                            }
                        }
                    }
                }
            }

            let move_rider = |groups: &mut [Vec<usize>],
                              car_seats: &mut [i64],
                              rider_car: &mut [Option<usize>],
                              r_idx: usize,
                              from_c: usize,
                              to_c: usize| {
                if let Some(pos) = groups[from_c].iter().position(|&x| x == r_idx) {
                    groups[from_c].remove(pos);
                }
                let s = seat_of(r_idx);
                car_seats[from_c] -= s;
                car_seats[to_c] += s;
                groups[to_c].push(r_idx);
                rider_car[r_idx] = Some(to_c);
            };

            match chosen {
                Some((
                    _,
                    RescueMove::OneHop {
                        target_car,
                        evict,
                        dest,
                    },
                )) => {
                    move_rider(
                        &mut groups,
                        &mut car_seats,
                        &mut rider_car,
                        evict,
                        target_car,
                        dest,
                    );
                    groups[target_car].push(u);
                    car_seats[target_car] += su;
                    rider_car[u] = Some(target_car);
                    is_placed_by_us[u] = true;
                    placed_by_us.push(u);
                    rescued_count += 1;
                }
                Some((
                    _,
                    RescueMove::TwoEvict {
                        target_car,
                        evict1,
                        dest1,
                        evict2,
                        dest2,
                    },
                )) => {
                    move_rider(
                        &mut groups,
                        &mut car_seats,
                        &mut rider_car,
                        evict1,
                        target_car,
                        dest1,
                    );
                    move_rider(
                        &mut groups,
                        &mut car_seats,
                        &mut rider_car,
                        evict2,
                        target_car,
                        dest2,
                    );
                    groups[target_car].push(u);
                    car_seats[target_car] += su;
                    rider_car[u] = Some(target_car);
                    is_placed_by_us[u] = true;
                    placed_by_us.push(u);
                    rescued_count += 1;
                }
                Some((
                    _,
                    RescueMove::KempeTwoHop {
                        target_car,
                        evict1,
                        mid_car,
                        evict2,
                        dest2,
                    },
                )) => {
                    move_rider(
                        &mut groups,
                        &mut car_seats,
                        &mut rider_car,
                        evict2,
                        mid_car,
                        dest2,
                    );
                    move_rider(
                        &mut groups,
                        &mut car_seats,
                        &mut rider_car,
                        evict1,
                        target_car,
                        mid_car,
                    );
                    groups[target_car].push(u);
                    car_seats[target_car] += su;
                    rider_car[u] = Some(target_car);
                    is_placed_by_us[u] = true;
                    placed_by_us.push(u);
                    rescued_count += 1;
                }
                None => remaining_unplaced.push(u),
            }
        }
        unplaced_indices = remaining_unplaced;
    }

    let mut car_costs: Vec<f64> = (0..n_c)
        .map(|c| car_cost(c, &groups[c], &is_placed_by_us))
        .collect();
    let car_movable: Vec<bool> = (0..n_c)
        .map(|c| groups[c].iter().all(|&i| is_placed_by_us[i]))
        .collect();

    for _ in 0..IMPROVE_PASSES {
        let mut improved = false;

        // 1. Single-rider relocation (in-place incremental delta over the 2 affected cars).
        for &i in &placed_by_us {
            let Some(from) = rider_car[i] else {
                continue;
            };
            let Some(pos_in_from) = groups[from].iter().position(|&x| x == i) else {
                continue;
            };
            let r_seats = seat_of(i);
            groups[from].remove(pos_in_from);
            let old_from = car_costs[from];
            let new_from = car_cost(from, &groups[from], &is_placed_by_us);
            let mut best_c = None;
            let mut best_gain = MIN_GAIN_KM;
            let mut best_to_cost = 0.0;

            for c in 0..n_c {
                if c == from || !fits_into(c, car_seats[c], groups[c].len(), i) {
                    continue;
                }
                groups[c].push(i);
                let new_to = car_cost(c, &groups[c], &is_placed_by_us);
                groups[c].pop();
                let before_pair = old_from + car_costs[c];
                let after_pair = new_from + new_to;
                if after_pair + best_gain < before_pair {
                    best_gain = before_pair - after_pair;
                    best_c = Some(c);
                    best_to_cost = new_to;
                }
            }

            if let Some(c) = best_c {
                groups[c].push(i);
                car_seats[from] -= r_seats;
                car_seats[c] += r_seats;
                rider_car[i] = Some(c);
                car_costs[from] = new_from;
                car_costs[c] = best_to_cost;
                improved = true;
            } else {
                groups[from].insert(pos_in_from, i);
            }
        }

        // 2. Pairwise rider swap (O(1) pre-checks + incremental 2-car evaluation, zero clones).
        for (x, &i) in placed_by_us.iter().enumerate() {
            for &j in &placed_by_us[x + 1..] {
                let (Some(a), Some(b)) = (rider_car[i], rider_car[j]) else {
                    continue;
                };
                if a == b || !can_pair[b * n_r + i] || !can_pair[a * n_r + j] {
                    continue;
                }
                let si = seat_of(i);
                let sj = seat_of(j);
                let new_a_seats = car_seats[a] - si + sj;
                let new_b_seats = car_seats[b] - sj + si;
                if new_a_seats > cars[a].seats_left || new_b_seats > cars[b].seats_left {
                    continue;
                }
                // Car counts remain unchanged in both `a` and `b`, so carpool limits still hold if already valid,
                // unless `carpool == false` requires `other_rides == 0 && count == 1`.
                if (!cars[a].carpool && (cars[a].other_rides > 0 || groups[a].len() > 1))
                    || (!cars[b].carpool && (cars[b].other_rides > 0 || groups[b].len() > 1))
                {
                    continue;
                }
                let Some(pa) = groups[a].iter().position(|&k| k == i) else {
                    continue;
                };
                let Some(pb) = groups[b].iter().position(|&k| k == j) else {
                    continue;
                };
                groups[a][pa] = j;
                groups[b][pb] = i;
                let new_a_cost = car_cost(a, &groups[a], &is_placed_by_us);
                let new_b_cost = car_cost(b, &groups[b], &is_placed_by_us);
                if new_a_cost + new_b_cost + MIN_GAIN_KM < car_costs[a] + car_costs[b] {
                    car_seats[a] = new_a_seats;
                    car_seats[b] = new_b_seats;
                    rider_car[i] = Some(b);
                    rider_car[j] = Some(a);
                    car_costs[a] = new_a_cost;
                    car_costs[b] = new_b_cost;
                    improved = true;
                } else {
                    groups[a][pa] = i;
                    groups[b][pb] = j;
                }
            }
        }

        // 3. Whole-car swap (O(C^2) with precomputed car_movable + in-place costs, zero clones).
        for a in 0..n_c {
            if !car_movable[a] {
                continue;
            }
            for b in (a + 1)..n_c {
                if !car_movable[b] || (groups[a].is_empty() && groups[b].is_empty()) {
                    continue;
                }
                let b_fits_a = car_seats[b] <= cars[a].seats_left
                    && (cars[a].carpool || (cars[a].other_rides == 0 && groups[b].len() <= 1))
                    && groups[b].iter().all(|&i| can_pair[a * n_r + i]);
                if !b_fits_a {
                    continue;
                }
                let a_fits_b = car_seats[a] <= cars[b].seats_left
                    && (cars[b].carpool || (cars[b].other_rides == 0 && groups[a].len() <= 1))
                    && groups[a].iter().all(|&i| can_pair[b * n_r + i]);
                if !a_fits_b {
                    continue;
                }
                let new_a_cost = car_cost(a, &groups[b], &is_placed_by_us);
                let new_b_cost = car_cost(b, &groups[a], &is_placed_by_us);
                if new_a_cost + new_b_cost + MIN_GAIN_KM < car_costs[a] + car_costs[b] {
                    groups.swap(a, b);
                    car_seats.swap(a, b);
                    for &i in &groups[a] {
                        rider_car[i] = Some(a);
                    }
                    for &i in &groups[b] {
                        rider_car[i] = Some(b);
                    }
                    car_costs[a] = new_a_cost;
                    car_costs[b] = new_b_cost;
                    improved = true;
                }
            }
        }

        if !improved {
            break;
        }
    }

    // Explain each placement and diagnose every remaining unplaced ride.
    let mut placed = Vec::with_capacity(placed_by_us.len());
    for (c, g) in groups.iter().enumerate() {
        for &i in g.iter().filter(|&&idx| is_placed_by_us[idx]) {
            let r = &riders[i];
            let near = g
                .iter()
                .copied()
                .filter(|&j| j != i)
                .map(|j| {
                    (
                        j,
                        metres_clean(clean_point(r.point), clean_point(riders[j].point)),
                    )
                })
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

    let mut diagnoses: Vec<UnplacedDiagnosis> = Vec::with_capacity(unplaced_indices.len());
    for &u in &unplaced_indices {
        let r = &riders[u];
        let m = &meta[u];
        let su = seat_of(u);
        let mut total_free_compat: i64 = 0;
        let mut max_free_compat: i64 = 0;
        let mut outside_group_opts: Vec<RescueOption> = Vec::new();
        let mut non_carpool_opts: Vec<RescueOption> = Vec::new();
        let mut has_wheelchair_car_with_seats = false;
        let mut has_child_seat_car_with_seats = false;
        let mut has_self_driver = false;

        for (c, car) in cars.iter().enumerate() {
            let free = (car.seats_left - car_seats[c]).max(0);
            let in_grp = r.group.is_none_or(|grp| car.drive_groups.contains(&grp));
            let not_self = car.driver_id != r.passenger_id;
            if !not_self {
                has_self_driver = true;
            }
            let access_ok =
                (!m.is_wheelchair || car.wheelchair_ok) && (!m.is_stroller || car.child_seat);
            let slot_ok = car.carpool || (car.other_rides == 0 && groups[c].is_empty());

            let est_km = {
                let mut best_d: Option<f64> = None;
                for &j in &groups[c] {
                    if let Some(d_m) =
                        metres_clean(clean_point(r.point), clean_point(riders[j].point))
                    {
                        let d_km = (d_m / 100.0).round() / 10.0;
                        best_d = Some(best_d.map_or(d_km, |cur| cur.min(d_km)));
                    }
                }
                best_d
            };

            if in_grp && not_self {
                if car.wheelchair_ok && free >= su {
                    has_wheelchair_car_with_seats = true;
                }
                if car.child_seat && free >= su {
                    has_child_seat_car_with_seats = true;
                }
                if access_ok && slot_ok {
                    total_free_compat += free;
                    if free > max_free_compat {
                        max_free_compat = free;
                    }
                }
                if access_ok
                    && !car.carpool
                    && free >= su
                    && (car.other_rides > 0 || !groups[c].is_empty())
                {
                    non_carpool_opts.push(RescueOption {
                        kind: "enable_carpool".into(),
                        driver_id: Some(car.driver_id),
                        free_seats: free,
                        km: est_km,
                        seats_needed: su,
                    });
                }
            } else if !in_grp && not_self && access_ok && slot_ok && free >= su {
                outside_group_opts.push(RescueOption {
                    kind: "assign_outside_group".into(),
                    driver_id: Some(car.driver_id),
                    free_seats: free,
                    km: est_km,
                    seats_needed: su,
                });
            }
        }

        outside_group_opts.sort_by(|a, b| {
            let ka = (
                !cars[car_idx[&a.driver_id.unwrap()]]
                    .area_ids
                    .contains(&r.area_id),
                a.km.unwrap_or(f64::INFINITY),
                -a.free_seats,
                a.driver_id,
            );
            let kb = (
                !cars[car_idx[&b.driver_id.unwrap()]]
                    .area_ids
                    .contains(&r.area_id),
                b.km.unwrap_or(f64::INFINITY),
                -b.free_seats,
                b.driver_id,
            );
            ka.partial_cmp(&kb).unwrap_or(std::cmp::Ordering::Equal)
        });
        outside_group_opts.truncate(3);

        non_carpool_opts.sort_by(|a, b| {
            let ka = (
                !cars[car_idx[&a.driver_id.unwrap()]]
                    .area_ids
                    .contains(&r.area_id),
                -a.free_seats,
                a.driver_id,
            );
            let kb = (
                !cars[car_idx[&b.driver_id.unwrap()]]
                    .area_ids
                    .contains(&r.area_id),
                -b.free_seats,
                b.driver_id,
            );
            ka.cmp(&kb)
        });
        non_carpool_opts.truncate(3);

        let (primary_bottleneck, rescue_options) =
            if m.is_wheelchair && !has_wheelchair_car_with_seats {
                (
                    BottleneckKind::WheelchairShortage,
                    vec![RescueOption {
                        kind: "add_accessible_car".into(),
                        driver_id: None,
                        free_seats: 0,
                        km: None,
                        seats_needed: su,
                    }],
                )
            } else if m.is_stroller && !has_child_seat_car_with_seats {
                (
                    BottleneckKind::ChildSeatShortage,
                    vec![RescueOption {
                        kind: "add_accessible_car".into(),
                        driver_id: None,
                        free_seats: 0,
                        km: None,
                        seats_needed: su,
                    }],
                )
            } else if !outside_group_opts.is_empty() {
                (BottleneckKind::GroupScopeMismatch, outside_group_opts)
            } else if !non_carpool_opts.is_empty() {
                (BottleneckKind::NonCarpoolLocked, non_carpool_opts)
            } else if su > 1 && total_free_compat >= su {
                (
                    BottleneckKind::SeatFragmentation,
                    vec![RescueOption {
                        kind: "split_party".into(),
                        driver_id: None,
                        free_seats: total_free_compat,
                        km: None,
                        seats_needed: su,
                    }],
                )
            } else if has_self_driver && total_free_compat == 0 {
                (BottleneckKind::DriverIsPassenger, Vec::new())
            } else {
                (
                    BottleneckKind::TotalCapacityShortage,
                    vec![RescueOption {
                        kind: "add_capacity".into(),
                        driver_id: None,
                        free_seats: max_free_compat,
                        km: None,
                        seats_needed: (su - max_free_compat).max(1),
                    }],
                )
            };

        diagnoses.push(UnplacedDiagnosis {
            ride_id: r.ride_id,
            primary_bottleneck,
            seats_needed: su,
            total_free_seats_compatible: total_free_compat,
            rescue_options,
        });
    }
    diagnoses.sort_by_key(|d| d.ride_id);

    let mut unplaced: Vec<i64> = unplaced_indices
        .into_iter()
        .map(|i| riders[i].ride_id)
        .collect();
    unplaced.sort();
    Arrangement {
        placed,
        unplaced,
        rescued_count,
        diagnoses,
    }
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
    if !(1970..=9999).contains(&y)
        || dparts.next().is_some()
        || !(1..=12).contains(&m)
        || d < 1
        || d > days_in_month(y, m)
    {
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

fn metres_clean(a: Option<LatLng>, b: Option<LatLng>) -> Option<f64> {
    Some(haversine_m(a?, b?))
}

fn distance_km_clean(area_a: i64, pt_a: Option<LatLng>, area_b: i64, pt_b: Option<LatLng>) -> f64 {
    match metres_clean(pt_a, pt_b) {
        Some(m) => m / 1000.0,
        None if area_a == area_b => SAME_AREA_KM,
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
    #[serde(default)]
    pub rescued_count: usize,
    #[serde(default)]
    pub diagnoses: Vec<UnplacedDiagnosis>,
}

/// Runs outbound then return-leg auto-arrangement identically to the backend handler,
/// keeping visitor seat/booking load and outbound→return driver continuity in sync.
pub fn arrange_event_plan(input: &EventArrangeInput) -> EventArrangeOutput {
    arrange_event_plan_with_strategy(input, input.strategy)
}

fn arrange_event_plan_with_strategy(
    input: &EventArrangeInput,
    strategy: ArrangeStrategy,
) -> EventArrangeOutput {
    let approximate = input.rides.iter().filter(|r| r.point.is_none()).count();

    let mut visitor_loads: HashMap<(i64, bool), (i64, i64)> = HashMap::new();
    for v in &input.visitors {
        if let Some(d) = v.driver_id {
            let entry = visitor_loads
                .entry((d, v.leg == "return"))
                .or_insert((0, 0));
            entry.0 += v.seats;
            entry.1 += 1;
        }
    }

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
                let (v_seats, v_cnt) = visitor_loads
                    .get(&(d.driver_id, want_return))
                    .copied()
                    .unwrap_or((0, 0));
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
        let weights = ArrangeWeights::for_strategy(strategy);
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
    let outbound_ids: HashSet<i64> = input
        .rides
        .iter()
        .filter(|r| r.leg != "return")
        .map(|r| r.ride_id)
        .collect();
    for e in &input.draft {
        if !outbound_ids.contains(&e.ride_id) {
            continue;
        }
        match e.driver_id {
            Some(d) => {
                outbound_drivers.insert(e.ride_id, d);
            }
            None => {
                outbound_drivers.remove(&e.ride_id);
            }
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
    let rescued_count = out_res.rescued_count + ret_res.rescued_count;
    let mut diagnoses: Vec<UnplacedDiagnosis> = out_res
        .diagnoses
        .into_iter()
        .chain(ret_res.diagnoses)
        .collect();
    diagnoses.sort_by_key(|d| d.ride_id);

    EventArrangeOutput {
        placed,
        unplaced,
        approximate,
        rescued_count,
        diagnoses,
    }
}

/// Evaluates all three planning strategies (`balanced`, `min_cars`, `min_detour`) in one pass
/// so admins can compare car count vs detour trade-offs before accepting.
pub fn arrange_event_plan_scenarios(input: &EventArrangeInput) -> Vec<ArrangeScenarioSummary> {
    let draft_map: HashMap<i64, Option<i64>> = input
        .draft
        .iter()
        .map(|d| (d.ride_id, d.driver_id))
        .collect();
    let ride_map: HashMap<i64, &EventArrangeRideInput> =
        input.rides.iter().map(|r| (r.ride_id, r)).collect();

    [
        ArrangeStrategy::Balanced,
        ArrangeStrategy::MinCars,
        ArrangeStrategy::MinDetour,
    ]
    .into_iter()
    .map(|strategy| {
        let output = arrange_event_plan_with_strategy(input, strategy);
        let mut active_drivers: HashSet<i64> = HashSet::new();
        let mut by_driver_leg: HashMap<(i64, bool), Vec<LatLng>> = HashMap::new();
        for r in &input.rides {
            let assigned = draft_map.get(&r.ride_id).copied().unwrap_or(r.driver_id);
            if let Some(d) = assigned {
                active_drivers.insert(d);
                if let Some(pt) = r.point.filter(|p| {
                    p.lat.is_finite()
                        && (-90.0..=90.0).contains(&p.lat)
                        && p.lng.is_finite()
                        && (-180.0..=180.0).contains(&p.lng)
                }) {
                    by_driver_leg
                        .entry((d, r.leg == "return"))
                        .or_default()
                        .push(pt);
                }
            }
        }
        for p in &output.placed {
            active_drivers.insert(p.driver_id);
            if let Some(r) = ride_map.get(&p.ride_id) {
                if let Some(pt) = r.point.filter(|pt| {
                    pt.lat.is_finite()
                        && (-90.0..=90.0).contains(&pt.lat)
                        && pt.lng.is_finite()
                        && (-180.0..=180.0).contains(&pt.lng)
                }) {
                    by_driver_leg
                        .entry((p.driver_id, r.leg == "return"))
                        .or_default()
                        .push(pt);
                }
            }
        }
        let mut route_spread_km = 0.0_f64;
        for pts in by_driver_leg.values() {
            if pts.len() < 2 {
                continue;
            }
            let n = pts.len();
            let mut m = vec![vec![0.0_f64; n]; n];
            for i in 0..n {
                for j in (i + 1)..n {
                    let km = haversine_m(pts[i], pts[j]) / 1000.0;
                    m[i][j] = km;
                    m[j][i] = km;
                }
            }
            let stops: Vec<usize> = (0..n).collect();
            let ord = crate::order::best_order(&m, None, &stops, None);
            route_spread_km += crate::order::path_cost(&m, None, &ord, None);
        }
        ArrangeScenarioSummary {
            strategy,
            placed_count: output.placed.len(),
            unplaced_count: output.unplaced.len(),
            cars_used: active_drivers.len(),
            estimated_detour_km: (route_spread_km * 10.0).round() / 10.0,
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

    #[test]
    fn fixed_ride_with_missing_driver_is_never_reassigned() {
        let r = Rider {
            assistance: "kerusi roda".into(),
            ..rider(1, 1, None)
        };
        let c = Car {
            wheelchair_ok: true,
            ..car(10, 4, &[1])
        };
        let mut fixed = HashMap::new();
        fixed.insert(1, 999); // driver 999 is not in `cars`
        let res = arrange(&[r], &[c], &fixed);
        assert!(res.placed.is_empty());
        assert!(res.unplaced.is_empty());
    }

    #[test]
    fn traditional_chinese_and_malay_assistance_keywords_require_compatible_vehicle() {
        let r_wc = Rider {
            assistance: "需要輪椅車廂".into(),
            ..rider(1, 1, None)
        };
        let r_st = Rider {
            assistance: "kereta sorong / 兒童座椅".into(),
            ..rider(2, 1, None)
        };
        let plain_car = car(10, 4, &[1]);
        let res_plain = arrange(&[r_wc.clone(), r_st.clone()], &[plain_car], &HashMap::new());
        assert!(res_plain.placed.is_empty());
        assert_eq!(res_plain.unplaced, vec![1, 2]);

        let equipped = Car {
            wheelchair_ok: true,
            child_seat: true,
            ..car(20, 4, &[1])
        };
        let res_ok = arrange(&[r_wc, r_st], &[equipped], &HashMap::new());
        assert_eq!(res_ok.placed.len(), 2);
        assert!(res_ok.unplaced.is_empty());
    }

    #[test]
    fn rescue_pass_solves_wheelchair_hogging_and_2hop_kempe_chains() {
        // Rider 1 (plain, last with car 10) sits in wheelchair car 10 via greedy preference;
        // Rider 2 (wheelchair) only fits in car 10! Rescue must evict Rider 1 -> car 20
        // and place Rider 2 -> car 10.
        let mut r1 = rider(1, 1, None);
        r1.last = Some((10, 5));
        let mut r2 = rider(2, 1, None);
        r2.needs_assistance = true;
        r2.assistance = "wheelchair".into();
        let mut wc_car = car(10, 1, &[1]);
        wc_car.wheelchair_ok = true;
        let plain_car = car(20, 1, &[1]);
        let res = arrange(&[r1, r2], &[wc_car, plain_car], &HashMap::new());
        assert!(res.unplaced.is_empty(), "{res:?}");
        assert_eq!(driver_of(&res, 2), Some(10));
        assert_eq!(driver_of(&res, 1), Some(20));

        // 2-hop Kempe chain:
        // Car 10 (cap 3, group [1]): holds k1 (needs_assistance, 2 seats, group [1], last=10)
        // Car 20 (cap 2, group [1,2]): holds k2 (needs_assistance, 2 seats, group [2], last=20)
        // Car 30 (cap 2, group [2]): empty initially (area mismatch so k2 preferred Car 20)
        // k3 (3 seats, group [1], needs_assistance=false) sorts after k1/k2 in greedy, so it is left unplaced.
        // k1 cannot go to Car 30 (group 1 != [2]), so Kempe chain moves k2: 20->30, k1: 10->20, k3: ->10!
        let mut k1 = rider(101, 1, None);
        k1.group = Some(1);
        k1.needs_assistance = true;
        k1.assistance = "low step".into();
        k1.seats = 2;
        k1.last = Some((10, 5));
        let mut k2 = rider(102, 1, None);
        k2.group = Some(2);
        k2.needs_assistance = true;
        k2.assistance = "low step".into();
        k2.seats = 2;
        k2.last = Some((20, 5));
        let mut k3 = rider(103, 1, None);
        k3.group = Some(1);
        k3.seats = 3;
        let mut kc1 = car(10, 3, &[1]);
        kc1.drive_groups = vec![1];
        let mut kc2 = car(20, 2, &[1]);
        kc2.drive_groups = vec![1, 2];
        let mut kc3 = car(30, 2, &[9]); // area mismatch so greedy put k2 in 20
        kc3.drive_groups = vec![2];
        let kres = arrange(&[k1, k2, k3], &[kc1, kc2, kc3], &HashMap::new());
        assert!(kres.unplaced.is_empty(), "{kres:?}");
        assert_eq!(kres.rescued_count, 1);
        assert_eq!(driver_of(&kres, 103), Some(10));
        assert_eq!(driver_of(&kres, 101), Some(20));
        assert_eq!(driver_of(&kres, 102), Some(30));
    }

    #[test]
    fn rescue_pass_evicts_pair_for_multi_seat_party_and_diagnoses_bottlenecks() {
        // Car 10 (cap 3) holds two 1-seat riders, Car 20 (cap 2) is empty; Rider 3 needs 3 seats.
        let mut r3 = rider(3, 1, None);
        r3.seats = 3;
        let res = arrange(
            &[rider(1, 1, None), rider(2, 1, None), r3],
            &[car(10, 3, &[1]), car(20, 2, &[1])],
            &HashMap::new(),
        );
        assert!(res.unplaced.is_empty(), "{res:?}");
        assert_eq!(driver_of(&res, 3), Some(10));

        // Counterfactual diagnosis checks: GroupScopeMismatch, NonCarpoolLocked, SeatFragmentation
        let mut grp_r = rider(10, 1, None);
        grp_r.group = Some(5);
        let out_car = car(50, 4, &[1]);
        let d_grp = arrange(&[grp_r], &[out_car], &HashMap::new());
        assert_eq!(d_grp.diagnoses.len(), 1);
        assert_eq!(
            d_grp.diagnoses[0].primary_bottleneck,
            BottleneckKind::GroupScopeMismatch
        );
        assert_eq!(
            d_grp.diagnoses[0].rescue_options[0].kind,
            "assign_outside_group"
        );
        assert_eq!(d_grp.diagnoses[0].rescue_options[0].driver_id, Some(50));

        let mut solo_car = car(60, 4, &[1]);
        solo_car.carpool = false;
        let d_nc = arrange(
            &[rider(11, 1, None), rider(12, 1, None)],
            &[solo_car],
            &HashMap::new(),
        );
        assert_eq!(d_nc.diagnoses.len(), 1);
        assert_eq!(
            d_nc.diagnoses[0].primary_bottleneck,
            BottleneckKind::NonCarpoolLocked
        );
        assert_eq!(d_nc.diagnoses[0].rescue_options[0].kind, "enable_carpool");

        let mut big_r = rider(13, 1, None);
        big_r.seats = 4;
        let d_frag = arrange(
            &[big_r],
            &[car(70, 2, &[1]), car(71, 2, &[1])],
            &HashMap::new(),
        );
        assert_eq!(d_frag.diagnoses.len(), 1);
        assert_eq!(
            d_frag.diagnoses[0].primary_bottleneck,
            BottleneckKind::SeatFragmentation
        );
        assert_eq!(d_frag.diagnoses[0].rescue_options[0].kind, "split_party");
    }

    #[test]
    fn low_step_bonus_and_draft_unassign_continuity_and_year_bounds() {
        assert_eq!(parse_pickup_minutes("999999999999-01-01T09:00"), None);
        let mut elder = rider(1, 1, None);
        elder.assistance = "low step".into();
        let plain = car(10, 4, &[1]);
        let mut low = car(20, 4, &[1]);
        low.low_step = true;
        let res = arrange(&[elder], &[plain, low], &HashMap::new());
        assert_eq!(driver_of(&res, 1), Some(20));

        // Explicit draft unassign (driver_id: None) on outbound must clear stale outbound_drivers continuity.
        let out = arrange_event_plan(&EventArrangeInput {
            rides: vec![
                EventArrangeRideInput {
                    ride_id: 1,
                    passenger_id: 101,
                    passenger_name: "A".into(),
                    seats: 1,
                    area_id: 1,
                    point: None,
                    assistance: String::new(),
                    last: None,
                    match_group_id: Some(1),
                    leg: "outbound".into(),
                    paired_ride_id: None,
                    supper_choice: "unspecified".into(),
                    pickup_at: String::new(),
                    driver_id: Some(10),
                },
                EventArrangeRideInput {
                    ride_id: 2,
                    passenger_id: 101,
                    passenger_name: "A".into(),
                    seats: 1,
                    area_id: 1,
                    point: None,
                    assistance: String::new(),
                    last: None,
                    match_group_id: Some(1),
                    leg: "return".into(),
                    paired_ride_id: Some(1),
                    supper_choice: "unspecified".into(),
                    pickup_at: String::new(),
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
                    drive_group_ids: vec![], // no longer in group 1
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
                    drive_group_ids: vec![1],
                    wheelchair_ok: false,
                    low_step: false,
                    child_seat: false,
                    recurring_area_ids: vec![],
                },
            ],
            visitors: vec![],
            draft: vec![EventArrangeDraftEntry {
                ride_id: 1,
                driver_id: None,
            }],
            strategy: ArrangeStrategy::Balanced,
        });
        assert_eq!(out.placed.len(), 2);
        assert!(out.placed.iter().all(|p| p.driver_id == 20));
    }
}
