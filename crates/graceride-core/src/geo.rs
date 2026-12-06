//! Geographic coordinates, Haversine distances, straight-line fallbacks, and polyline leg splitting.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LatLng {
    pub lat: f64,
    pub lng: f64,
}

/// Great-circle distance in metres.
pub fn haversine_m(a: LatLng, b: LatLng) -> f64 {
    const R: f64 = 6_371_000.0;
    let (p1, p2) = (a.lat.to_radians(), b.lat.to_radians());
    let dp = p2 - p1;
    let dl = (b.lng - a.lng).to_radians();
    let h = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
    2.0 * R * h.sqrt().min(1.0).asin()
}

/// Straight-line fallback: city roads run ~35 % longer than the crow flies, at ~30 km/h.
const ROAD_FACTOR: f64 = 1.35;
const CITY_SPEED_MS: f64 = 30.0 / 3.6;

pub fn estimate(a: LatLng, b: LatLng) -> (f64, f64) {
    let d = haversine_m(a, b) * ROAD_FACTOR;
    (d, d / CITY_SPEED_MS)
}

pub fn straight_matrix(points: &[LatLng]) -> Vec<Vec<f64>> {
    let n = points.len();
    let mut out = vec![vec![0.0_f64; n]; n];
    for i in 0..n {
        for j in (i + 1)..n {
            let secs = estimate(points[i], points[j]).1;
            out[i][j] = secs;
            out[j][i] = secs;
        }
    }
    out
}

pub fn round5(x: f64) -> f64 {
    (x * 1e5).round() / 1e5
}

/// For each waypoint, the index of the closest point on `line`, searching forward so the
/// legs stay in order. The first and last waypoints are the line's ends.
pub fn split_points(line: &[[f64; 2]], waypoints: &[LatLng]) -> Vec<usize> {
    let d2 = |p: [f64; 2], w: &LatLng| (p[0] - w.lat).powi(2) + (p[1] - w.lng).powi(2);
    let mut out = Vec::with_capacity(waypoints.len());
    let mut from = 0;
    for (k, w) in waypoints.iter().enumerate() {
        let idx = if line.is_empty() || k == 0 {
            0
        } else if k == waypoints.len() - 1 {
            line.len() - 1
        } else {
            let mut best_idx = from;
            let mut best_dist = f64::INFINITY;
            for (pos, &pt) in line.iter().enumerate().skip(from) {
                let d = d2(pt, w);
                if d < best_dist {
                    best_dist = d;
                    best_idx = pos;
                }
            }
            best_idx
        };
        from = idx;
        out.push(idx);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn haversine_is_sane() {
        let pj = LatLng {
            lat: 3.1073,
            lng: 101.6067,
        };
        let kl = LatLng {
            lat: 3.1390,
            lng: 101.6869,
        };
        let d = haversine_m(pj, kl);
        assert!((9_000.0..10_000.0).contains(&d), "{d}");
        assert_eq!(haversine_m(pj, pj), 0.0);
    }
}
