//! Deterministic orthogonal ER connector router for Grace Ride printable transport boards.
//! Keeps `drivesTo` (top gutter & outer side rails) and `picksUpIn` (bottom & center gutters)
//! on disjoint orthogonal trunks without intersecting entity cards.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ErPoint {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ErBox {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ErCardInput {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    #[serde(default)]
    pub area_keys: Vec<String>,
    #[serde(default)]
    pub is_unassigned: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ErAreaInput {
    pub key: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ErLayoutGeometry {
    pub canvas_width: f64,
    pub grid_x: f64,
    pub grid_width: f64,
    pub grid_bottom: f64,
    pub col_count: usize,
    pub col_xs: Vec<f64>,
    pub table_header_h: f64,
    pub event_entity: ErBox,
    pub drives_label: String,
    pub picks_label: String,
    pub driver_cards: Vec<ErCardInput>,
    #[serde(default)]
    pub area_sources: Vec<ErCardInput>,
    #[serde(default)]
    pub area_entities: Vec<ErAreaInput>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ErConnectorKind {
    #[serde(rename = "drivesTo")]
    DrivesTo,
    #[serde(rename = "picksUpIn")]
    PicksUpIn,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ErConnector {
    pub kind: ErConnectorKind,
    pub label: String,
    pub points: Vec<ErPoint>,
    pub from_card: &'static str,
    pub to_card: &'static str,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub dashed: bool,
}

pub fn collapse_colinear(points: &[ErPoint]) -> Vec<ErPoint> {
    if points.len() <= 2 {
        return points.to_vec();
    }
    let mut out = Vec::with_capacity(points.len());
    out.push(points[0]);
    for i in 1..(points.len() - 1) {
        let a = out[out.len() - 1];
        let b = points[i];
        let c = points[i + 1];
        let colinear = ((a.x - b.x).abs() < 1e-9 && (b.x - c.x).abs() < 1e-9)
            || ((a.y - b.y).abs() < 1e-9 && (b.y - c.y).abs() < 1e-9);
        if !colinear {
            out.push(b);
        }
    }
    out.push(points[points.len() - 1]);
    out
}

/// Computes orthogonal non-overlapping ER relationship connectors for an export board.
pub fn route_er_connectors(geom: &ErLayoutGeometry) -> Vec<ErConnector> {
    let mut connectors = Vec::new();
    let col_count = geom.col_count.max(1);
    let center_rail_x = geom.canvas_width / 2.0;
    let left_drive_rail_x = geom.grid_x - 16.0;
    let right_drive_rail_x = geom.grid_x + geom.grid_width + 16.0;
    let event_bus_y = geom.event_entity.y + geom.event_entity.height + 28.0;
    let event_bottom = ErPoint {
        x: geom.event_entity.x + geom.event_entity.width / 2.0,
        y: geom.event_entity.y + geom.event_entity.height,
    };

    let col0_x = geom.col_xs.first().copied().unwrap_or(0.0);
    let mut last_y_by_col = vec![0.0f64; col_count];
    for (c, slot) in last_y_by_col.iter_mut().enumerate().take(col_count) {
        let target_x = geom.col_xs.get(c).copied().unwrap_or(col0_x);
        let max_y = geom
            .driver_cards
            .iter()
            .chain(geom.area_sources.iter().filter(|s| s.is_unassigned))
            .filter(|b| (b.x - target_x).abs() < 1e-6)
            .map(|b| b.y)
            .fold(0.0f64, f64::max);
        *slot = max_y;
    }

    let first_row_y = geom
        .driver_cards
        .iter()
        .map(|c| c.y)
        .fold(f64::INFINITY, f64::min);

    for card in &geom.driver_cards {
        let col = usize::from(col_count > 1 && (card.x - col0_x).abs() > 1e-6);
        let car_mid_x = card.x + card.width / 2.0;
        let straight = col_count == 1
            && geom.driver_cards.len() == 1
            && (car_mid_x - event_bottom.x).abs() < 4.0;
        let is_first_row = first_row_y.is_finite() && (card.y - first_row_y).abs() < 1.0;

        let points = if straight {
            vec![
                event_bottom,
                ErPoint {
                    x: event_bottom.x,
                    y: card.y,
                },
            ]
        } else if is_first_row {
            collapse_colinear(&[
                event_bottom,
                ErPoint {
                    x: event_bottom.x,
                    y: event_bus_y,
                },
                ErPoint {
                    x: car_mid_x,
                    y: event_bus_y,
                },
                ErPoint {
                    x: car_mid_x,
                    y: card.y,
                },
            ])
        } else {
            let rail_x = if col_count == 1 || col == 0 {
                left_drive_rail_x
            } else {
                right_drive_rail_x
            };
            let outer_x = if col_count == 1 || col == 0 {
                card.x
            } else {
                card.x + card.width
            };
            let port_y = card.y + geom.table_header_h / 2.0;
            collapse_colinear(&[
                event_bottom,
                ErPoint {
                    x: event_bottom.x,
                    y: event_bus_y,
                },
                ErPoint {
                    x: rail_x,
                    y: event_bus_y,
                },
                ErPoint {
                    x: rail_x,
                    y: port_y,
                },
                ErPoint {
                    x: outer_x,
                    y: port_y,
                },
            ])
        };

        connectors.push(ErConnector {
            kind: ErConnectorKind::DrivesTo,
            label: geom.drives_label.clone(),
            points,
            from_card: "one",
            to_card: "many",
            dashed: false,
        });
    }

    let area_by_key: HashMap<&str, &ErAreaInput> = geom
        .area_entities
        .iter()
        .map(|a| (a.key.as_str(), a))
        .collect();

    let area_bus_top = geom.grid_bottom + 20.0;
    let mut lane_index = 0usize;
    for src in &geom.area_sources {
        let mut seen = HashSet::new();
        let mut targets: Vec<&ErAreaInput> = Vec::new();
        for key in &src.area_keys {
            if seen.insert(key.as_str()) {
                if let Some(&ent) = area_by_key.get(key.as_str()) {
                    targets.push(ent);
                }
            }
        }
        if targets.is_empty() {
            continue;
        }
        let lane_y = area_bus_top + 10.0 + (lane_index as f64) * 14.0;
        lane_index += 1;

        let src_col = usize::from(col_count > 1 && (src.x - col0_x).abs() > 1e-6);
        let is_bottom = (src.y - last_y_by_col[src_col]).abs() < 1.0;
        let pick_rail_x = if col_count == 1 {
            geom.grid_x + geom.grid_width + 16.0
        } else {
            center_rail_x
        };
        let area_port_y = src.y + src.height - 16.0
            + if col_count == 1 {
                0.0
            } else if src_col == 0 {
                -6.0
            } else {
                6.0
            };
        let inner_x = if col_count == 1 || src_col == 0 {
            src.x + src.width
        } else {
            src.x
        };
        let start = if is_bottom {
            ErPoint {
                x: src.x + src.width / 2.0,
                y: src.y + src.height,
            }
        } else {
            ErPoint {
                x: inner_x,
                y: area_port_y,
            }
        };
        let via_rail = if is_bottom {
            vec![
                start,
                ErPoint {
                    x: start.x,
                    y: lane_y,
                },
            ]
        } else {
            vec![
                start,
                ErPoint {
                    x: pick_rail_x,
                    y: area_port_y,
                },
                ErPoint {
                    x: pick_rail_x,
                    y: lane_y,
                },
            ]
        };

        for ent in targets {
            let dest = ErPoint {
                x: ent.x + ent.width / 2.0,
                y: ent.y,
            };
            let mut full = Vec::with_capacity(via_rail.len() + 2);
            full.extend_from_slice(&via_rail);
            full.push(ErPoint {
                x: dest.x,
                y: lane_y,
            });
            full.push(dest);
            connectors.push(ErConnector {
                kind: ErConnectorKind::PicksUpIn,
                label: geom.picks_label.clone(),
                points: collapse_colinear(&full),
                from_card: "many",
                to_card: "many",
                dashed: src.is_unassigned,
            });
        }
    }

    connectors
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes_drives_to_and_picks_up_in_with_dashed_unassigned() {
        let geom = ErLayoutGeometry {
            canvas_width: 1200.0,
            grid_x: 56.0,
            grid_width: 1088.0,
            grid_bottom: 600.0,
            col_count: 2,
            col_xs: vec![56.0, 650.0],
            table_header_h: 34.0,
            event_entity: ErBox {
                x: 440.0,
                y: 80.0,
                width: 320.0,
                height: 80.0,
            },
            drives_label: "drives to".into(),
            picks_label: "picks up in".into(),
            driver_cards: vec![
                ErCardInput {
                    x: 56.0,
                    y: 230.0,
                    width: 494.0,
                    height: 150.0,
                    area_keys: vec!["1::UT".into()],
                    is_unassigned: false,
                },
                ErCardInput {
                    x: 650.0,
                    y: 230.0,
                    width: 494.0,
                    height: 150.0,
                    area_keys: vec!["2::KK".into()],
                    is_unassigned: false,
                },
                ErCardInput {
                    x: 56.0,
                    y: 410.0,
                    width: 494.0,
                    height: 150.0,
                    area_keys: vec!["1::UT".into()],
                    is_unassigned: false,
                },
            ],
            area_sources: vec![
                ErCardInput {
                    x: 56.0,
                    y: 410.0,
                    width: 494.0,
                    height: 150.0,
                    area_keys: vec!["1::UT".into()],
                    is_unassigned: false,
                },
                ErCardInput {
                    x: 650.0,
                    y: 230.0,
                    width: 494.0,
                    height: 150.0,
                    area_keys: vec!["2::KK".into()],
                    is_unassigned: false,
                },
                ErCardInput {
                    x: 650.0,
                    y: 420.0,
                    width: 494.0,
                    height: 120.0,
                    area_keys: vec!["1::UT".into()],
                    is_unassigned: true,
                },
            ],
            area_entities: vec![
                ErAreaInput {
                    key: "1::UT".into(),
                    x: 360.0,
                    y: 700.0,
                    width: 180.0,
                    height: 48.0,
                },
                ErAreaInput {
                    key: "2::KK".into(),
                    x: 620.0,
                    y: 700.0,
                    width: 180.0,
                    height: 48.0,
                },
            ],
        };
        let out = route_er_connectors(&geom);
        assert_eq!(out.len(), 6);
        assert_eq!(
            out.iter()
                .filter(|c| c.kind == ErConnectorKind::DrivesTo)
                .count(),
            3
        );
        assert_eq!(
            out.iter()
                .filter(|c| c.kind == ErConnectorKind::PicksUpIn && c.dashed)
                .count(),
            1
        );
        // Every connector must stay orthogonal across consecutive segments
        for conn in &out {
            for win in conn.points.windows(2) {
                assert!(
                    (win[0].x - win[1].x).abs() < 1e-6 || (win[0].y - win[1].y).abs() < 1e-6,
                    "non-orthogonal segment: {:?}",
                    win
                );
            }
        }
    }
}
