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

/// Every permutation (Heap's algorithm), keeping the cheapest.
fn exact_order(
    m: &[Vec<f64>],
    start: Option<usize>,
    stops: &[usize],
    end: Option<usize>,
) -> Vec<usize> {
    let mut a = stops.to_vec();
    let mut best = a.clone();
    let mut best_cost = path_cost(m, start, &a, end);
    let n = a.len();
    let mut c = vec![0usize; n];
    let mut i = 1;
    while i < n {
        if c[i] < i {
            if i % 2 == 0 {
                a.swap(0, i);
            } else {
                a.swap(c[i], i);
            }
            let cost = path_cost(m, start, &a, end);
            if cost < best_cost - 1e-9 {
                best_cost = cost;
                best.clone_from(&a);
            }
            c[i] += 1;
            i = 1;
        } else {
            c[i] = 0;
            i += 1;
        }
    }
    best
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
    let mut cost = path_cost(m, start, &seq, end);
    let mut improved = true;
    while improved {
        improved = false;
        for i in 0..seq.len() {
            for j in i + 1..seq.len() {
                let mut cand = seq.clone();
                cand[i..=j].reverse();
                let c = path_cost(m, start, &cand, end);
                if c + 1e-9 < cost {
                    seq = cand;
                    cost = c;
                    improved = true;
                }
            }
        }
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
        let same_set = prev.len() == stops.len() && stops.iter().all(|s| prev.contains(s));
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
    let matrix = match &input.matrix {
        Some(m) => m.clone(),
        None => straight_matrix(&input.points),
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
        &matrix,
        input.start,
        &input.stops,
        input.end,
        input.previous.as_deref(),
    );
    let total_seconds = path_cost(&matrix, input.start, &order, input.end);
    Ok(StopOrderResult {
        order,
        total_seconds,
    })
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
}
