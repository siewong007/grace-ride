//! Pickup stop ordering: exact solver for small trips and nearest-neighbour + 2-opt heuristic.

use serde::{Deserialize, Serialize};

use crate::geo::{straight_matrix, LatLng};

/// The new best order must save this much before a driver's stops are reshuffled.
const KEEP_ORDER_MARGIN_S: f64 = 60.0;
/// Most pickups solved exactly (8! orders); larger trips use a heuristic.
const EXACT_MAX: usize = 8;

/// Total travel time of visiting `seq` (matrix indices) from `start`, finishing at `end`.
pub fn path_cost(m: &[Vec<f64>], start: Option<usize>, seq: &[usize], end: Option<usize>) -> f64 {
    let mut it = start.into_iter().chain(seq.iter().copied()).chain(end);
    let Some(mut prev) = it.next() else {
        return 0.0;
    };
    let mut total = 0.0;
    for next in it {
        total += m[prev][next];
        prev = next;
    }
    total
}

/// Order of `stops` (matrix indices) with the least total travel time, starting at
/// `start` (the driver) and ending at `end` (the destination) when given. Exact for up to
/// eight stops; nearest-neighbour plus 2-opt beyond that. Ties keep the given order.
pub fn best_order(
    m: &[Vec<f64>],
    start: Option<usize>,
    stops: &[usize],
    end: Option<usize>,
) -> Vec<usize> {
    if stops.len() <= 1 {
        return stops.to_vec();
    }
    if stops.len() <= EXACT_MAX {
        exact_order(m, start, stops, end)
    } else {
        heuristic_order(m, start, stops, end)
    }
}

/// Held-Karp bitmask DP over positions `0..k` (`k <= EXACT_MAX`), preserving
/// left-to-right floating-point addition order and keeping `stops` on `1e-9` ties.
fn exact_order(
    m: &[Vec<f64>],
    start: Option<usize>,
    stops: &[usize],
    end: Option<usize>,
) -> Vec<usize> {
    let k = stops.len();
    let init_cost = path_cost(m, start, stops, end);
    let masks = 1usize << k;
    let size = masks * k;
    let mut dp = vec![f64::INFINITY; size];
    let mut parent = vec![u8::MAX; size];

    for (i, &stop) in stops.iter().enumerate() {
        let mask = 1usize << i;
        dp[mask * k + i] = match start {
            Some(s) => m[s][stop],
            None => 0.0,
        };
    }

    for mask in 1usize..masks {
        let base = mask * k;
        for last in 0..k {
            let cur_cost = dp[base + last];
            if !cur_cost.is_finite() {
                continue;
            }
            let from = stops[last];
            let mut rem = ((masks - 1) ^ mask) as u32;
            while rem != 0 {
                let next = rem.trailing_zeros() as usize;
                rem &= rem - 1;
                let next_mask = mask | (1usize << next);
                let cand = cur_cost + m[from][stops[next]];
                let slot = next_mask * k + next;
                if cand < dp[slot] {
                    dp[slot] = cand;
                    parent[slot] = last as u8;
                }
            }
        }
    }

    let full = masks - 1;
    let full_base = full * k;
    let mut best_last = 0usize;
    let mut best_cost = f64::INFINITY;
    for last in 0..k {
        let c = dp[full_base + last]
            + match end {
                Some(e) => m[stops[last]][e],
                None => 0.0,
            };
        if c < best_cost {
            best_cost = c;
            best_last = last;
        }
    }

    if !best_cost.is_finite() || (init_cost.is_finite() && best_cost + 1e-9 >= init_cost) {
        return stops.to_vec();
    }

    let mut order = vec![0usize; k];
    let mut mask = full;
    let mut cur = best_last;
    for pos in (0..k).rev() {
        order[pos] = stops[cur];
        let prev = parent[mask * k + cur];
        mask ^= 1usize << cur;
        if pos > 0 {
            if (prev as usize) >= k {
                return stops.to_vec();
            }
            cur = prev as usize;
        }
    }
    order
}

fn heuristic_order(
    m: &[Vec<f64>],
    start: Option<usize>,
    stops: &[usize],
    end: Option<usize>,
) -> Vec<usize> {
    let mut left = stops.to_vec();
    let mut seq = Vec::with_capacity(left.len());
    let mut cur = match start {
        Some(s) => s,
        None => {
            let first = left.remove(0);
            seq.push(first);
            first
        }
    };
    while !left.is_empty() {
        let k = (0..left.len())
            .min_by(|&a, &b| m[cur][left[a]].total_cmp(&m[cur][left[b]]))
            .unwrap_or(0);
        cur = left.remove(k);
        seq.push(cur);
    }
    let len = seq.len();
    if len < 2 {
        return seq;
    }
    let mut cost = path_cost(m, start, &seq, end);
    let init_cost = path_cost(m, start, stops, end);
    let mut fwd = vec![0.0_f64; len];
    let mut bwd = vec![0.0_f64; len];
    let mut improved = true;
    while improved {
        improved = false;
        fwd[0] = 0.0;
        bwd[0] = 0.0;
        for t in 1..len {
            fwd[t] = fwd[t - 1] + m[seq[t - 1]][seq[t]];
            bwd[t] = bwd[t - 1] + m[seq[t]][seq[t - 1]];
        }
        'outer: for i in 0..len {
            let prev_node = if i > 0 { Some(seq[i - 1]) } else { start };
            let si = seq[i];
            let prev_old = match prev_node {
                Some(p) => m[p][si],
                None => 0.0,
            };
            for j in i + 1..len {
                let sj = seq[j];
                let next_node = if j + 1 < len { Some(seq[j + 1]) } else { end };
                let prev_new = match prev_node {
                    Some(p) => m[p][sj],
                    None => 0.0,
                };
                let (next_old, next_new) = match next_node {
                    Some(nx) => (m[sj][nx], m[si][nx]),
                    None => (0.0, 0.0),
                };
                let fwd_seg = if fwd[j].is_finite() && fwd[i].is_finite() {
                    fwd[j] - fwd[i]
                } else {
                    (i..j).map(|t| m[seq[t]][seq[t + 1]]).sum()
                };
                let bwd_seg = if bwd[j].is_finite() && bwd[i].is_finite() {
                    bwd[j] - bwd[i]
                } else {
                    (i..j).rev().map(|t| m[seq[t + 1]][seq[t]]).sum()
                };
                let old_seg = prev_old + fwd_seg + next_old;
                let new_seg = prev_new + bwd_seg + next_new;
                if new_seg + 5e-10 < old_seg {
                    seq[i..=j].reverse();
                    let c = path_cost(m, start, &seq, end);
                    if c + 1e-9 < cost {
                        cost = c;
                        improved = true;
                        break 'outer;
                    }
                    seq[i..=j].reverse();
                }
            }
        }
    }
    if init_cost.is_finite() && (!cost.is_finite() || cost + 1e-9 >= init_cost) {
        return stops.to_vec();
    }
    seq
}

/// Best order, but keep the driver's current order unless the new one saves a minute or
/// more, so stops don't reshuffle every refresh as the car moves.
pub fn choose_order(
    m: &[Vec<f64>],
    start: Option<usize>,
    stops: &[usize],
    end: Option<usize>,
    previous: Option<&[usize]>,
) -> Vec<usize> {
    let best = best_order(m, start, stops, end);
    if let Some(prev) = previous {
        let same_set = prev.len() == stops.len() && {
            let mut a = prev.to_vec();
            let mut b = stops.to_vec();
            a.sort_unstable();
            b.sort_unstable();
            a == b
        };
        if same_set
            && path_cost(m, start, prev, end)
                <= path_cost(m, start, &best, end) + KEEP_ORDER_MARGIN_S
        {
            return prev.to_vec();
        }
    }
    best
}

#[derive(Clone, Debug, Deserialize)]
pub struct StopOrderInput {
    #[serde(default)]
    pub points: Vec<LatLng>,
    #[serde(default)]
    pub matrix: Option<Vec<Vec<f64>>>,
    #[serde(default)]
    pub start: Option<usize>,
    pub stops: Vec<usize>,
    #[serde(default)]
    pub end: Option<usize>,
    #[serde(default)]
    pub previous: Option<Vec<usize>>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct StopOrderResult {
    pub order: Vec<usize>,
    pub total_seconds: f64,
}

/// Validates indices and computes the optimal stop sequence using either the supplied
/// travel-time matrix or straight-line fallback estimates from `points`.
pub fn optimize_stop_order(input: &StopOrderInput) -> Result<StopOrderResult, String> {
    let computed_matrix;
    let matrix: &[Vec<f64>] = match &input.matrix {
        Some(m) => {
            if m.iter()
                .any(|row| row.iter().any(|&v| !v.is_finite() || v < 0.0))
            {
                return Err("matrix weights must be finite non-negative numbers".to_string());
            }
            m.as_slice()
        }
        None => {
            if input.points.iter().any(|pt| {
                !pt.lat.is_finite()
                    || !(-90.0..=90.0).contains(&pt.lat)
                    || !pt.lng.is_finite()
                    || !(-180.0..=180.0).contains(&pt.lng)
            }) {
                return Err("point coordinates must be finite valid lat/lng".to_string());
            }
            computed_matrix = straight_matrix(&input.points);
            &computed_matrix
        }
    };
    let n = matrix.len();
    if matrix.iter().any(|row| row.len() != n) {
        return Err("matrix must be square".to_string());
    }
    if let Some(s) = input.start {
        if s >= n {
            return Err("start index out of bounds".to_string());
        }
    }
    if let Some(e) = input.end {
        if e >= n {
            return Err("end index out of bounds".to_string());
        }
    }
    if input.stops.iter().any(|&idx| idx >= n) {
        return Err("stop index out of bounds".to_string());
    }
    if let Some(prev) = &input.previous {
        if prev.iter().any(|&idx| idx >= n) {
            return Err("previous stop index out of bounds".to_string());
        }
    }

    let order = choose_order(
        matrix,
        input.start,
        &input.stops,
        input.end,
        input.previous.as_deref(),
    );
    let total_seconds = path_cost(matrix, input.start, &order, input.end);
    Ok(StopOrderResult {
        order,
        total_seconds,
    })
}

/// Optimizes a batch of stop-ordering requests in a single call.
pub fn optimize_stop_orders_batch(
    inputs: &[StopOrderInput],
) -> Result<Vec<StopOrderResult>, String> {
    inputs.iter().map(optimize_stop_order).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line_matrix(xs: &[f64]) -> Vec<Vec<f64>> {
        xs.iter()
            .map(|a| xs.iter().map(|b| (a - b).abs()).collect())
            .collect()
    }

    #[test]
    fn exact_order_visits_stops_along_the_way() {
        let m = line_matrix(&[0.0, 7.0, 2.0, 5.0, 10.0]);
        assert_eq!(best_order(&m, Some(0), &[1, 2, 3], Some(4)), vec![2, 3, 1]);
        let m = line_matrix(&[5.0, 9.0, 7.0, 0.0]);
        assert_eq!(best_order(&m, Some(0), &[1, 2], Some(3)), vec![1, 2]);
    }

    #[test]
    fn order_without_driver_position_or_destination() {
        let m = line_matrix(&[4.0, 1.0, 9.0, 6.0]);
        let order = best_order(&m, None, &[0, 1, 2, 3], None);
        let cost = path_cost(&m, None, &order, None);
        assert_eq!(cost, 8.0, "{order:?}");
    }

    #[test]
    fn heuristic_handles_large_trips() {
        let xs: Vec<f64> = vec![
            0.0, 13.0, 3.0, 11.0, 5.0, 9.0, 1.0, 7.0, 12.0, 2.0, 8.0, 20.0,
        ];
        let m = line_matrix(&xs);
        let stops: Vec<usize> = (1..11).collect();
        let order = best_order(&m, Some(0), &stops, Some(11));
        let mut sorted = order.clone();
        sorted.sort();
        assert_eq!(sorted, stops, "every stop exactly once");
        assert_eq!(path_cost(&m, Some(0), &order, Some(11)), 20.0);
    }

    #[test]
    fn keeps_previous_order_unless_clearly_better() {
        let m = line_matrix(&[0.0, 100.0, 115.0, 200.0]);
        assert_eq!(
            choose_order(&m, Some(0), &[1, 2], Some(3), Some(&[2, 1])),
            vec![2, 1]
        );
        let m = line_matrix(&[0.0, 100.0, 300.0, 400.0]);
        assert_eq!(
            choose_order(&m, Some(0), &[1, 2], Some(3), Some(&[2, 1])),
            vec![1, 2]
        );
        assert_eq!(
            choose_order(&m, Some(0), &[1, 2], Some(3), Some(&[2])),
            vec![1, 2]
        );
        // Duplicate multiset stops must reject stale previous containing an outsider stop.
        assert_eq!(
            choose_order(&m, Some(0), &[1, 1], Some(3), Some(&[1, 2])),
            vec![1, 1]
        );
    }

    #[test]
    fn optimize_stop_order_uses_points_when_matrix_omitted() {
        let out = optimize_stop_order(&StopOrderInput {
            points: vec![
                LatLng {
                    lat: 3.100,
                    lng: 101.600,
                },
                LatLng {
                    lat: 3.130,
                    lng: 101.630,
                },
                LatLng {
                    lat: 3.110,
                    lng: 101.610,
                },
                LatLng {
                    lat: 3.135,
                    lng: 101.640,
                },
            ],
            matrix: None,
            start: Some(0),
            stops: vec![1, 2],
            end: Some(3),
            previous: None,
        })
        .unwrap();
        assert_eq!(out.order, vec![2, 1]);
        assert!(out.total_seconds > 0.0);
    }

    #[test]
    fn rejects_extreme_or_non_finite_coordinates_and_handles_inf_edges() {
        let err = optimize_stop_order(&StopOrderInput {
            points: vec![
                LatLng {
                    lat: 0.0,
                    lng: -1e308,
                },
                LatLng {
                    lat: 0.0,
                    lng: 1e308,
                },
            ],
            matrix: None,
            start: None,
            stops: vec![0, 1],
            end: None,
            previous: None,
        })
        .expect_err("out-of-range lng must be rejected");
        assert!(err.contains("lat/lng"));

        // Direct call to exact_order with NaN matrix must not OOB-panic
        let nan_m = vec![vec![0.0, f64::NAN], vec![f64::NAN, 0.0]];
        assert_eq!(best_order(&nan_m, None, &[0, 1], None), vec![0, 1]);

        // Heuristic order with +Inf edge must not worsen input order
        let mut inf_m = vec![vec![0.0; 10]; 10];
        for (i, row) in inf_m.iter_mut().enumerate().take(10) {
            for (j, cell) in row.iter_mut().enumerate().take(10) {
                if i != j {
                    *cell = 10.0;
                }
            }
        }
        inf_m[3][4] = f64::INFINITY;
        let stops: Vec<usize> = (0..10).collect();
        let res = best_order(&inf_m, None, &stops, None);
        assert!(path_cost(&inf_m, None, &res, None) <= path_cost(&inf_m, None, &stops, None));
    }
}
