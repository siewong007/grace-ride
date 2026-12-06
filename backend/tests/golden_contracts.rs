//! Golden Cross-Client Contract verifier for the Rust backend + graceride-core.

use std::collections::HashMap;
use std::path::Path;

use grace_ride::perms::{defaults, Page};
use grace_ride::routes::settlements::equal_split;
use grace_ride::util::norm_dt;
use graceride_core::arrange::{arrange, Car, Rider};
use serde::Deserialize;

fn load_golden(name: &str) -> String {
    let p = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace root")
        .join("contracts")
        .join("golden")
        .join(name);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("failed to read {}: {e}", p.display()))
}

#[derive(Deserialize)]
struct PermsContract {
    admin_pages: Vec<String>,
    system_roles: Vec<String>,
    mileage_authorisers: Vec<String>,
    plan_approvers: Vec<String>,
}

#[test]
fn golden_perms_contract() {
    let c: PermsContract = serde_json::from_str(&load_golden("perms_contract.json")).unwrap();
    assert_eq!(c.admin_pages.len(), 21);
    for page_key in &c.admin_pages {
        assert!(
            page_key.starts_with("admin_"),
            "unexpected admin page key: {page_key}"
        );
    }
    let admin_defaults = defaults("admin");
    assert!(admin_defaults.iter().any(|p| p.0 == Page::AdminPlan));
    assert!(c.system_roles.contains(&"superadmin".to_string()));
    for auth_role in &c.mileage_authorisers {
        assert!(c.system_roles.contains(auth_role));
    }
    for approver in &c.plan_approvers {
        assert!(c.system_roles.contains(approver));
    }
}

#[derive(Deserialize)]
struct KlNormCase {
    input: String,
    expected: Option<String>,
}

#[derive(Deserialize)]
struct KlVectors {
    kl_local_norm_cases: Vec<KlNormCase>,
}

#[test]
fn golden_kltime_norm_dt_vectors() {
    let v: KlVectors = serde_json::from_str(&load_golden("kltime_vectors.json")).unwrap();
    for case in v.kl_local_norm_cases {
        assert_eq!(
            norm_dt(&case.input),
            case.expected,
            "norm_dt mismatch on {:?}",
            case.input
        );
    }
}

#[derive(Deserialize)]
struct SplitCase {
    total: i64,
    n: usize,
    expected: Vec<i64>,
}

#[derive(Deserialize)]
struct FareVectors {
    equal_split_cases: Vec<SplitCase>,
}

#[test]
fn golden_fare_and_split_vectors() {
    let v: FareVectors = serde_json::from_str(&load_golden("fare_sheet_vectors.json")).unwrap();
    for s in v.equal_split_cases {
        assert_eq!(
            equal_split(s.total, s.n),
            s.expected,
            "equal_split({}, {})",
            s.total,
            s.n
        );
    }
}

#[derive(Deserialize)]
struct PlanCase {
    name: String,
    driver_id: i64,
    passenger_id: i64,
    carpool: bool,
    cap: i64,
    wheelchair_ok: bool,
    child_seat: bool,
    seats: i64,
    assistance: String,
    preloaded_rides: usize,
    expected_fits: bool,
}

#[derive(Deserialize)]
struct PlanVectors {
    cases: Vec<PlanCase>,
}

#[test]
fn golden_plan_logic_vectors() {
    let v: PlanVectors = serde_json::from_str(&load_golden("plan_logic_vectors.json")).unwrap();
    for c in v.cases {
        let car = Car {
            driver_id: c.driver_id,
            area_ids: vec![1],
            seats_left: c.cap,
            carpool: c.carpool,
            other_rides: c.preloaded_rides as i64,
            wheelchair_ok: c.wheelchair_ok,
            low_step: false,
            child_seat: c.child_seat,
            drive_groups: vec![1],
            recurring_areas: Vec::new(),
        };
        let make_rider = |ride_id: i64, passenger_id: i64, seats: i64, assistance: String| Rider {
            ride_id,
            passenger_id,
            area_id: 1,
            point: None,
            seats,
            needs_assistance: !assistance.is_empty(),
            assistance,
            last: None,
            group: Some(1),
            paired_driver_id: None,
            supper_choice: String::new(),
            pickup_at: "2026-12-10T09:00".into(),
        };
        let mut riders = vec![make_rider(1, c.passenger_id, c.seats, c.assistance.clone())];
        let mut fixed = HashMap::new();
        if c.preloaded_rides > 0 && c.carpool {
            riders.insert(0, make_rider(900, 99, 1, String::new()));
            fixed.insert(900, c.driver_id);
        }
        let out = arrange(&riders, &[car], &fixed);
        let placed_1 = out
            .placed
            .iter()
            .any(|p| p.ride_id == 1 && p.driver_id == c.driver_id);
        assert_eq!(
            placed_1, c.expected_fits,
            "case {} failed: {:?}",
            c.name, out
        );
    }
}
