//! Wave 2B regression tests proving Money, Temporal, Effective-Fare,
//! Capacity/Vehicle, Planner, and Proxy invariants remain enforced.

mod common;

use axum::http::{Method, StatusCode};
use common::{call, login, setup, tomorrow, upload_png};
use serde_json::{json, Value};

async fn id_of(st: &grace_ride::state::AppState, email: &str) -> i64 {
    sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
        .bind(email)
        .fetch_one(&st.db)
        .await
        .unwrap()
}

fn yesterday(hhmm: &str) -> String {
    let tz = chrono_tz::Asia::Kuala_Lumpur;
    let d = (chrono::Utc::now().with_timezone(&tz).date_naive() - chrono::Duration::days(1))
        .format("%Y-%m-%d")
        .to_string();
    format!("{d}T{hhmm}")
}

#[tokio::test]
async fn wave2b_batch_payout_records_actor_and_blocks_cancelled_event() {
    let (app, st) = setup().await;
    let super_ck = login(&st, "superadmin@example.org").await;
    let finance_ck = login(&st, "finance@example.org").await;
    let driver_ck = login(&st, "driver@example.org").await;
    let finance_id = id_of(&st, "finance@example.org").await;
    let driver_id = id_of(&st, "driver@example.org").await;
    let admin_id = id_of(&st, "admin@example.org").await;

    let areas: Vec<i64> = sqlx::query_scalar("SELECT id FROM areas ORDER BY id LIMIT 2")
        .fetch_all(&st.db)
        .await
        .unwrap();

    // Event 1: stays published; batch pay must log payer actor & paid_ref into entity_status_history.
    let ev_ok: i64 = sqlx::query_scalar(
        "INSERT INTO events (title, starts_at, location, status, created_by, area_id, mileage_claimable)
         VALUES ('Batch OK Event', $1, 'Main Hall', 'published', $2, $3, 1) RETURNING id",
    )
    .bind(tomorrow("09:00"))
    .bind(admin_id)
    .bind(areas[0])
    .fetch_one(&st.db)
    .await
    .unwrap();

    let receipt1 = upload_png(&app, &driver_ck).await;
    let claim1: i64 = sqlx::query_scalar(
        "INSERT INTO reimbursements (user_id, event_id, amount_cents, description, receipt_file_id, payee_name, payee_phone, status, kind, reviewed_by, review_note, created_at, updated_at)
         VALUES ($1, $2, 1500, 'Mileage 1', $3, 'Driver', '0123456789', 'approved', 'mileage', $4, 'stale-review-note', app_now(), app_now())
         RETURNING id",
    )
    .bind(driver_id)
    .bind(ev_ok)
    .bind(receipt1)
    .bind(admin_id)
    .fetch_one(&st.db)
    .await
    .unwrap();

    let batch_ok = call(
        &app,
        Method::POST,
        "/api/reimbursements/batches",
        Some(&super_ck),
        Some(json!({ "title": "OK Batch", "claim_ids": [claim1] })),
    )
    .await;
    assert_eq!(batch_ok.status, StatusCode::OK, "{}", batch_ok.json);
    let bid_ok = batch_ok.json["id"].as_i64().unwrap();

    let pay_ok = call(
        &app,
        Method::POST,
        &format!("/api/reimbursements/batches/{bid_ok}/pay"),
        Some(&finance_ck),
        Some(json!({ "payee_verified": true, "paid_ref": "IBG-WAVE2B-01" })),
    )
    .await;
    assert_eq!(pay_ok.status, StatusCode::OK, "{}", pay_ok.json);

    let (hist_actor, hist_reason): (Option<i64>, Option<String>) = sqlx::query_as(
        "SELECT changed_by, reason FROM entity_status_history
         WHERE entity_type = 'reimbursement' AND entity_id = $1 AND to_status = 'paid'
         ORDER BY id DESC LIMIT 1",
    )
    .bind(claim1)
    .fetch_one(&st.db)
    .await
    .unwrap();
    assert_eq!(hist_actor, Some(finance_id));
    assert_eq!(hist_reason.as_deref(), Some("IBG-WAVE2B-01"));

    // Event 2: published when batched, then cancelled before pay_payout_batch -> blocks payout.
    let ev_cancel: i64 = sqlx::query_scalar(
        "INSERT INTO events (title, starts_at, location, status, created_by, area_id, mileage_claimable)
         VALUES ('Batch Cancel Event', $1, 'Main Hall', 'published', $2, $3, 1) RETURNING id",
    )
    .bind(tomorrow("11:00"))
    .bind(admin_id)
    .bind(areas[0])
    .fetch_one(&st.db)
    .await
    .unwrap();

    let receipt2 = upload_png(&app, &driver_ck).await;
    let claim2: i64 = sqlx::query_scalar(
        "INSERT INTO reimbursements (user_id, event_id, amount_cents, description, receipt_file_id, payee_name, payee_phone, status, kind, reviewed_by, created_at, updated_at)
         VALUES ($1, $2, 1500, 'Mileage 2', $3, 'Driver', '0123456789', 'approved', 'mileage', $4, app_now(), app_now())
         RETURNING id",
    )
    .bind(driver_id)
    .bind(ev_cancel)
    .bind(receipt2)
    .bind(admin_id)
    .fetch_one(&st.db)
    .await
    .unwrap();

    let batch_cancel = call(
        &app,
        Method::POST,
        "/api/reimbursements/batches",
        Some(&super_ck),
        Some(json!({ "title": "Cancel Batch", "claim_ids": [claim2] })),
    )
    .await;
    assert_eq!(batch_cancel.status, StatusCode::OK, "{}", batch_cancel.json);
    let bid_cancel = batch_cancel.json["id"].as_i64().unwrap();

    sqlx::query("UPDATE events SET status = 'cancelled' WHERE id = $1")
        .bind(ev_cancel)
        .execute(&st.db)
        .await
        .unwrap();

    let pay_blocked = call(
        &app,
        Method::POST,
        &format!("/api/reimbursements/batches/{bid_cancel}/pay"),
        Some(&finance_ck),
        Some(json!({ "payee_verified": true, "paid_ref": "IBG-WAVE2B-02" })),
    )
    .await;
    assert_eq!(
        pay_blocked.status,
        StatusCode::BAD_REQUEST,
        "{}",
        pay_blocked.json
    );
    assert_eq!(pay_blocked.json["code"], "EVENT_NOT_OPEN");
}

#[tokio::test]
async fn wave2b_carpool_trip_blocks_auto_fare_plus_mileage_receipt_double_dip() {
    let (app, st) = setup().await;
    let admin_ck = login(&st, "admin@example.org").await;
    let driver_ck = login(&st, "driver@example.org").await;
    let admin_id = id_of(&st, "admin@example.org").await;
    let driver_id = id_of(&st, "driver@example.org").await;
    let p1 = id_of(&st, "member@example.org").await;
    let p2 = id_of(&st, "sophie@example.org").await;

    // Pick two distinct areas without a fare yet.
    let a1: i64 = sqlx::query_scalar(
        "INSERT INTO areas (name, active) VALUES ('Wave2B Zone X', 1) RETURNING id",
    )
    .fetch_one(&st.db)
    .await
    .unwrap();
    let a2: i64 = sqlx::query_scalar(
        "INSERT INTO areas (name, active) VALUES ('Wave2B Zone Y', 1) RETURNING id",
    )
    .fetch_one(&st.db)
    .await
    .unwrap();

    let ev_id: i64 = sqlx::query_scalar(
        "INSERT INTO events (title, starts_at, location, status, created_by, area_id, mileage_claimable)
         VALUES ('Carpool Double Dip', $1, 'Church', 'published', $2, $3, 1) RETURNING id",
    )
    .bind(tomorrow("09:00"))
    .bind(admin_id)
    .bind(a2)
    .fetch_one(&st.db)
    .await
    .unwrap();

    let (r1,): (i64,) = sqlx::query_as(
        "INSERT INTO rides (event_id, passenger_id, driver_id, pickup_area_id, pickup_address, pickup_at, destination, leg, status, created_at, updated_at)
         VALUES ($1, $2, $3, $4, '10 Jalan A', $5, 'Church', 'outbound', 'in_progress', app_now(), app_now()) RETURNING id",
    )
    .bind(ev_id)
    .bind(p1)
    .bind(driver_id)
    .bind(a1)
    .bind(tomorrow("08:30"))
    .fetch_one(&st.db)
    .await
    .unwrap();
    let (r2,): (i64,) = sqlx::query_as(
        "INSERT INTO rides (event_id, passenger_id, driver_id, pickup_area_id, pickup_address, pickup_at, destination, leg, status, created_at, updated_at)
         VALUES ($1, $2, $3, $4, '12 Jalan B', $5, 'Church', 'outbound', 'in_progress', app_now(), app_now()) RETURNING id",
    )
    .bind(ev_id)
    .bind(p2)
    .bind(driver_id)
    .bind(a1)
    .bind(tomorrow("08:30"))
    .fetch_one(&st.db)
    .await
    .unwrap();

    let trip_id: i64 = sqlx::query_scalar(
        "INSERT INTO trips (id, event_id, driver_id, leg, status, created_at, updated_at)
         VALUES ($1, $2, $3, 'outbound', 'in_progress', app_now(), app_now()) RETURNING id",
    )
    .bind(r1)
    .bind(ev_id)
    .bind(driver_id)
    .fetch_one(&st.db)
    .await
    .unwrap();
    sqlx::query("UPDATE rides SET trip_id = $1 WHERE id IN ($2, $3)")
        .bind(trip_id)
        .bind(r1)
        .bind(r2)
        .execute(&st.db)
        .await
        .unwrap();

    // 1. Complete r1 with no fare -> mileage_receipt_needed = 1; driver submits RM 15 mileage claim.
    let comp1 = call(
        &app,
        Method::POST,
        &format!("/api/rides/{r1}/complete"),
        Some(&driver_ck),
        Some(json!({})),
    )
    .await;
    assert_eq!(comp1.status, StatusCode::OK, "{}", comp1.json);

    let receipt = upload_png(&app, &driver_ck).await;
    let claim = call(
        &app,
        Method::POST,
        "/api/reimbursements",
        Some(&driver_ck),
        Some(json!({
            "kind": "mileage",
            "ride_id": r1,
            "amount_cents": 1500,
            "description": "Fuel receipt",
            "receipt_file_id": receipt,
            "payee_name": "Driver",
            "payee_phone": "0123456789"
        })),
    )
    .await;
    assert_eq!(claim.status, StatusCode::OK, "{}", claim.json);
    let claim_id = claim.json["id"].as_i64().unwrap();

    // 2. Now admin configures area_fare = RM 15. Completing r2 must NOT grant another RM 15 on top of r1's pending claim.
    let set_fare = call(
        &app,
        Method::PUT,
        "/api/admin/settings/fares",
        Some(&admin_ck),
        Some(json!({ "area_a_id": a1, "area_b_id": a2, "amount_cents": 1500 })),
    )
    .await;
    assert_eq!(set_fare.status, StatusCode::OK, "{}", set_fare.json);

    let comp2 = call(
        &app,
        Method::POST,
        &format!("/api/rides/{r2}/complete"),
        Some(&driver_ck),
        Some(json!({})),
    )
    .await;
    assert_eq!(comp2.status, StatusCode::OK, "{}", comp2.json);
    let r2_amt: i64 =
        sqlx::query_scalar("SELECT reimbursement_amount_cents FROM rides WHERE id = $1")
            .bind(r2)
            .fetch_one(&st.db)
            .await
            .unwrap();
    assert_eq!(
        r2_amt, 0,
        "Sibling auto-fare must be 0 when live mileage claim already exists"
    );

    // 3. Even if r2 were forced to have auto-fare, approving r1's mileage claim is rejected with 409.
    sqlx::query("UPDATE rides SET reimbursement_amount_cents = 1500 WHERE id = $1")
        .bind(r2)
        .execute(&st.db)
        .await
        .unwrap();
    let approve_dup = call(
        &app,
        Method::POST,
        &format!("/api/reimbursements/{claim_id}/review"),
        Some(&admin_ck),
        Some(json!({ "action": "approve", "note": "Check" })),
    )
    .await;
    assert_eq!(
        approve_dup.status,
        StatusCode::CONFLICT,
        "{}",
        approve_dup.json
    );
    assert_eq!(approve_dup.json["code"], "REIMBURSEMENT_ALREADY_CLAIMED");
}

#[tokio::test]
async fn wave2b_post_event_respects_dynamic_max_reimbursement_cents_setting() {
    let (app, st) = setup().await;
    let admin_ck = login(&st, "admin@example.org").await;
    let admin_id = id_of(&st, "admin@example.org").await;
    let driver_id = id_of(&st, "driver@example.org").await;
    let area_id: i64 = sqlx::query_scalar("SELECT id FROM areas ORDER BY id LIMIT 1")
        .fetch_one(&st.db)
        .await
        .unwrap();

    let ev_id: i64 = sqlx::query_scalar(
        "INSERT INTO events (title, starts_at, location, status, created_by, area_id, mileage_claimable)
         VALUES ('Dynamic Cap Event', $1, 'Hall', 'published', $2, $3, 1) RETURNING id",
    )
    .bind(tomorrow("19:00"))
    .bind(admin_id)
    .bind(area_id)
    .fetch_one(&st.db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO rides (event_id, passenger_id, driver_id, pickup_area_id, pickup_address, pickup_at, destination, leg, status, reimbursement_amount_cents, created_at, updated_at)
         VALUES ($1, $2, $3, $4, '10 Jalan', $5, 'Hall', 'return', 'completed', 1200, app_now(), app_now())",
    )
    .bind(ev_id)
    .bind(admin_id)
    .bind(driver_id)
    .bind(area_id)
    .bind(tomorrow("21:00"))
    .execute(&st.db)
    .await
    .unwrap();

    // Lower cap to RM 20.00 (2000 cents).
    sqlx::query(
        "INSERT INTO system_settings (key, value, updated_by, updated_at)
         VALUES ('max_reimbursement_cents', '2000', $1, app_now())
         ON CONFLICT (key) DO UPDATE SET value = '2000', updated_at = app_now()",
    )
    .bind(admin_id)
    .execute(&st.db)
    .await
    .unwrap();

    let over_cap = call(
        &app,
        Method::POST,
        &format!("/api/events/{ev_id}/post-event-reimbursements"),
        Some(&admin_ck),
        Some(json!({
            "claims": [{
                "driver_id": driver_id,
                "trip_type": "supper",
                "destination_area_id": area_id,
                "amount_cents": 2500
            }]
        })),
    )
    .await;
    assert_eq!(
        over_cap.status,
        StatusCode::BAD_REQUEST,
        "{}",
        over_cap.json
    );
    assert_eq!(over_cap.json["code"], "AMOUNT_RANGE_INVALID");

    // Direct-return claim when return ride already paid auto-fare -> 409 Conflict.
    let dup_ret = call(
        &app,
        Method::POST,
        &format!("/api/events/{ev_id}/post-event-reimbursements"),
        Some(&admin_ck),
        Some(json!({
            "claims": [{
                "driver_id": driver_id,
                "trip_type": "direct_return",
                "destination_area_id": area_id,
                "amount_cents": 1500
            }]
        })),
    )
    .await;
    assert_eq!(dup_ret.status, StatusCode::CONFLICT, "{}", dup_ret.json);
    assert_eq!(dup_ret.json["code"], "REIMBURSEMENT_ALREADY_CLAIMED");
}

#[tokio::test]
async fn wave2b_settlement_validates_due_date_and_keeps_needs_info_nudgeable() {
    let (app, st) = setup().await;
    let admin_ck = login(&st, "admin@example.org").await;
    let member_ck = login(&st, "member@example.org").await;
    let admin_id = id_of(&st, "admin@example.org").await;
    let member_id = id_of(&st, "member@example.org").await;

    let ev_id: i64 = sqlx::query_scalar(
        "INSERT INTO events (title, starts_at, location, status, created_by)
         VALUES ('Settlement Date Test', $1, 'Court', 'published', $2) RETURNING id",
    )
    .bind(tomorrow("18:00"))
    .bind(admin_id)
    .fetch_one(&st.db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO event_signups (event_id, user_id, status, attended, created_at)
         VALUES ($1, $2, 'going', 1, app_now())",
    )
    .bind(ev_id)
    .bind(member_id)
    .execute(&st.db)
    .await
    .unwrap();

    for bad_date in ["2026-12-07T12:00", "07/12/2026"] {
        let bad_res = call(
            &app,
            Method::POST,
            &format!("/api/events/{ev_id}/settlements"),
            Some(&admin_ck),
            Some(json!({
                "title": "Bad Date Bill",
                "items": [{ "label": "Court", "amount_cents": 2000 }],
                "subsidy_cents": 0,
                "split_mode": "equal",
                "participants": [{ "user_id": member_id }],
                "payee_name": "Admin",
                "payee_account": "012-345",
                "due_date": bad_date
            })),
        )
        .await;
        assert_eq!(
            bad_res.status,
            StatusCode::BAD_REQUEST,
            "{bad_date}: {}",
            bad_res.json
        );
        assert_eq!(bad_res.json["code"], "INVALID_DATE");
    }

    let valid_due = tomorrow("18:00")[..10].to_string();
    let created = call(
        &app,
        Method::POST,
        &format!("/api/events/{ev_id}/settlements"),
        Some(&admin_ck),
        Some(json!({
            "title": "Valid Bill",
            "items": [{ "label": "Court", "amount_cents": 2000 }],
            "subsidy_cents": 0,
            "split_mode": "equal",
            "participants": [{ "user_id": member_id }],
            "payee_name": "Admin",
            "payee_account": "012-345",
            "due_date": format!("  {valid_due}  ")
        })),
    )
    .await;
    assert_eq!(created.status, StatusCode::OK, "{}", created.json);
    let sid = created.json["id"].as_i64().unwrap();

    let pub_res = call(
        &app,
        Method::POST,
        &format!("/api/settlements/{sid}/publish"),
        Some(&admin_ck),
        None,
    )
    .await;
    assert_eq!(pub_res.status, StatusCode::OK, "{}", pub_res.json);

    let share_id: i64 = sqlx::query_scalar(
        "SELECT id FROM settlement_shares WHERE settlement_id = $1 AND user_id = $2",
    )
    .bind(sid)
    .bind(member_id)
    .fetch_one(&st.db)
    .await
    .unwrap();

    let proof_file = upload_png(&app, &member_ck).await;
    let proof_res = call(
        &app,
        Method::POST,
        &format!("/api/shares/{share_id}/proof"),
        Some(&member_ck),
        Some(json!({ "proof_file_id": proof_file, "txn_ref": "BAD-PROOF-01" })),
    )
    .await;
    assert_eq!(proof_res.status, StatusCode::OK, "{}", proof_res.json);

    // Unverified proof must keep paid_cents = 0!
    let paid_before_verify: i64 =
        sqlx::query_scalar("SELECT paid_cents FROM settlement_shares WHERE id = $1")
            .bind(share_id)
            .fetch_one(&st.db)
            .await
            .unwrap();
    assert_eq!(paid_before_verify, 0);

    // Flag needs_info -> duplicate needs_info self-transition rejected; nudge counts share!
    let ni1 = call(
        &app,
        Method::POST,
        &format!("/api/shares/{share_id}/verify"),
        Some(&admin_ck),
        Some(json!({ "action": "needs_info", "note": "Receipt blurry" })),
    )
    .await;
    assert_eq!(ni1.status, StatusCode::OK, "{}", ni1.json);

    let ni_self = call(
        &app,
        Method::POST,
        &format!("/api/shares/{share_id}/verify"),
        Some(&admin_ck),
        Some(json!({ "action": "needs_info", "note": "Same again" })),
    )
    .await;
    assert_eq!(ni_self.status, StatusCode::CONFLICT, "{}", ni_self.json);

    let nudge = call(
        &app,
        Method::POST,
        &format!("/api/settlements/{sid}/nudge"),
        Some(&admin_ck),
        None,
    )
    .await;
    assert_eq!(nudge.status, StatusCode::OK, "{}", nudge.json);
    assert_eq!(nudge.json["nudged"], 1);
}

#[tokio::test]
async fn wave2b_visitor_pass_event_moved_past_event_never_violates_window_check() {
    let (_app, st) = setup().await;
    let admin_id = id_of(&st, "admin@example.org").await;
    let driver_id = id_of(&st, "driver@example.org").await;
    let passenger_id = id_of(&st, "member@example.org").await;
    let area_id: i64 = sqlx::query_scalar("SELECT id FROM areas ORDER BY id LIMIT 1")
        .fetch_one(&st.db)
        .await
        .unwrap();

    let ev_id: i64 = sqlx::query_scalar(
        "INSERT INTO events (title, starts_at, location, status, created_by)
         VALUES ('Past Event', $1, 'Old Hall', 'published', $2) RETURNING id",
    )
    .bind(yesterday("09:00"))
    .bind(admin_id)
    .fetch_one(&st.db)
    .await
    .unwrap();
    let ride_id: i64 = sqlx::query_scalar(
        "INSERT INTO rides (event_id, passenger_id, driver_id, pickup_area_id, pickup_address, pickup_at, destination, status, created_at, updated_at)
         VALUES ($1, $2, $3, $4, '10 Jalan', $5, 'Old Hall', 'confirmed', app_now(), app_now()) RETURNING id",
    )
    .bind(ev_id)
    .bind(passenger_id)
    .bind(driver_id)
    .bind(area_id)
    .bind(yesterday("08:30"))
    .fetch_one(&st.db)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO visitor_passes (token_hash, ride_id, event_id, host_id, name, valid_from, valid_until, created_at)
         VALUES ('past-event-token-hash', $1, $2, $3, 'Guest Visitor', $4, $5, app_now())",
    )
    .bind(ride_id)
    .bind(ev_id)
    .bind(admin_id)
    .bind(format!("{}:00", yesterday("06:30")))
    .bind(format!("{}:00", yesterday("21:00")))
    .execute(&st.db)
    .await
    .unwrap();

    grace_ride::routes::visitors::event_moved(&st.db, ev_id, &yesterday("09:15"))
        .await
        .expect("event_moved on past event must clamp valid_from <= valid_until");

    let (vfrom, vuntil): (String, String) =
        sqlx::query_as("SELECT valid_from, valid_until FROM visitor_passes WHERE ride_id = $1")
            .bind(ride_id)
            .fetch_one(&st.db)
            .await
            .unwrap();
    assert!(vfrom <= vuntil, "{vfrom} > {vuntil}");
}

#[tokio::test]
async fn wave2b_future_effective_fare_does_not_leak_into_today_completion_or_post_event() {
    let (app, st) = setup().await;
    let admin_ck = login(&st, "admin@example.org").await;
    let driver_ck = login(&st, "driver@example.org").await;
    let admin_id = id_of(&st, "admin@example.org").await;
    let driver_id = id_of(&st, "driver@example.org").await;
    let passenger_id = id_of(&st, "member@example.org").await;

    let a1: i64 =
        sqlx::query_scalar("INSERT INTO areas (name, active) VALUES ('Future A', 1) RETURNING id")
            .fetch_one(&st.db)
            .await
            .unwrap();
    let a2: i64 =
        sqlx::query_scalar("INSERT INTO areas (name, active) VALUES ('Future B', 1) RETURNING id")
            .fetch_one(&st.db)
            .await
            .unwrap();

    // 1. Set today's active fare = 1200, then schedule 2500 effective in 2099.
    let f_now = call(
        &app,
        Method::PUT,
        "/api/admin/settings/fares",
        Some(&admin_ck),
        Some(json!({ "area_a_id": a1, "area_b_id": a2, "amount_cents": 1200 })),
    )
    .await;
    assert_eq!(f_now.status, StatusCode::OK, "{}", f_now.json);

    let f_future = call(
        &app,
        Method::PUT,
        "/api/admin/settings/fares",
        Some(&admin_ck),
        Some(json!({
            "area_a_id": a1,
            "area_b_id": a2,
            "amount_cents": 2500,
            "effective_from": "2099-01-01"
        })),
    )
    .await;
    assert_eq!(f_future.status, StatusCode::OK, "{}", f_future.json);

    let today = grace_ride::util::today_local()
        .format("%Y-%m-%d")
        .to_string();
    assert_eq!(
        grace_ride::routes::admin::fares::fare_for_date(&st.db, a1, a2, &today)
            .await
            .unwrap(),
        Some(1200)
    );
    assert_eq!(
        grace_ride::routes::admin::fares::fare_for_date(&st.db, a1, a2, "2099-02-01")
            .await
            .unwrap(),
        Some(2500)
    );

    // 2. Completing today's ride must pay 1200, NOT future 2500.
    let today_18 = format!("{today}T18:00");
    let today_1730 = format!("{today}T17:30");
    let ev_id: i64 = sqlx::query_scalar(
        "INSERT INTO events (title, starts_at, location, status, created_by, area_id, mileage_claimable)
         VALUES ('Today Event', $1, 'Church', 'published', $2, $3, 1) RETURNING id",
    )
    .bind(&today_18)
    .bind(admin_id)
    .bind(a2)
    .fetch_one(&st.db)
    .await
    .unwrap();
    let ride_id: i64 = sqlx::query_scalar(
        "INSERT INTO rides (event_id, passenger_id, driver_id, pickup_area_id, pickup_address, pickup_at, destination, leg, status, created_at, updated_at)
         VALUES ($1, $2, $3, $4, '1 Jalan', $5, 'Church', 'outbound', 'in_progress', app_now(), app_now()) RETURNING id",
    )
    .bind(ev_id)
    .bind(passenger_id)
    .bind(driver_id)
    .bind(a1)
    .bind(&today_1730)
    .fetch_one(&st.db)
    .await
    .unwrap();

    let comp = call(
        &app,
        Method::POST,
        &format!("/api/rides/{ride_id}/complete"),
        Some(&driver_ck),
        Some(json!({})),
    )
    .await;
    assert_eq!(comp.status, StatusCode::OK, "{}", comp.json);
    let reimb_amt: i64 =
        sqlx::query_scalar("SELECT reimbursement_amount_cents FROM rides WHERE id = $1")
            .bind(ride_id)
            .fetch_one(&st.db)
            .await
            .unwrap();
    assert_eq!(reimb_amt, 1200);

    // 3. post-event-drivers must also surface 1200 for today's event.
    let ped = call(
        &app,
        Method::GET,
        &format!("/api/events/{ev_id}/post-event-drivers"),
        Some(&admin_ck),
        None,
    )
    .await;
    assert_eq!(ped.status, StatusCode::OK, "{}", ped.json);
    let area_opt = ped.json["available_areas"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["id"] == a1)
        .unwrap();
    assert_eq!(area_opt["fare_cents"], 1200);
}

#[tokio::test]
async fn wave2b_create_vehicle_and_confirm_assignment_enforce_capacity_and_accessibility() {
    let (app, st) = setup().await;
    let admin_id = id_of(&st, "admin@example.org").await;
    let driver_ck = login(&st, "driver@example.org").await;
    let driver_id = id_of(&st, "driver@example.org").await;
    let passenger_id = id_of(&st, "member@example.org").await;
    let area_id: i64 = sqlx::query_scalar("SELECT id FROM areas ORDER BY id LIMIT 1")
        .fetch_one(&st.db)
        .await
        .unwrap();

    // Give driver a 7-seat wheelchair_ok vehicle + spare_seats = 6.
    sqlx::query("UPDATE users SET spare_seats = 6 WHERE id = $1")
        .bind(driver_id)
        .execute(&st.db)
        .await
        .unwrap();
    sqlx::query("UPDATE vehicles SET seats = 7, wheelchair_ok = 1, child_seat = 1 WHERE user_id = $1 AND is_active = 1")
        .bind(driver_id)
        .execute(&st.db)
        .await
        .unwrap();

    let ev_id: i64 = sqlx::query_scalar(
        "INSERT INTO events (title, starts_at, location, status, created_by)
         VALUES ('Vehicle Capacity Event', $1, 'Hall', 'published', $2) RETURNING id",
    )
    .bind(tomorrow("09:00"))
    .bind(admin_id)
    .fetch_one(&st.db)
    .await
    .unwrap();

    // Confirmed 4-seat wheelchair ride.
    sqlx::query(
        "INSERT INTO rides (event_id, passenger_id, driver_id, pickup_area_id, pickup_address, pickup_at, destination, seats, assistance, status, created_at, updated_at)
         VALUES ($1, $2, $3, $4, '10 Jalan', $5, 'Hall', 4, 'wheelchair', 'confirmed', app_now(), app_now())",
    )
    .bind(ev_id)
    .bind(passenger_id)
    .bind(driver_id)
    .bind(area_id)
    .bind(tomorrow("08:30"))
    .execute(&st.db)
    .await
    .unwrap();

    // POST /api/driver/vehicles activating a 3-seater (cap 2 < 4) must be rejected.
    let small_v = call(
        &app,
        Method::POST,
        "/api/driver/vehicles",
        Some(&driver_ck),
        Some(json!({
            "model": "Small Car",
            "color": "Silver",
            "plate": "WSMALL1",
            "seats": 3,
            "vehicle_type": "standard",
            "wheelchair_ok": true,
            "is_active": true
        })),
    )
    .await;
    assert_eq!(small_v.status, StatusCode::BAD_REQUEST, "{}", small_v.json);

    // POST /api/driver/vehicles activating a 7-seater WITHOUT wheelchair_ok must be rejected too!
    let no_wc_v = call(
        &app,
        Method::POST,
        "/api/driver/vehicles",
        Some(&driver_ck),
        Some(json!({
            "model": "Big NonWC",
            "color": "Black",
            "plate": "WNOWC01",
            "seats": 7,
            "vehicle_type": "standard",
            "wheelchair_ok": false,
            "is_active": true
        })),
    )
    .await;
    assert_eq!(no_wc_v.status, StatusCode::BAD_REQUEST, "{}", no_wc_v.json);

    // Test confirm-assignment rejects incompatible vehicle when driver lacks child_seat.
    sqlx::query("UPDATE vehicles SET child_seat = 0 WHERE user_id = $1 AND is_active = 1")
        .bind(driver_id)
        .execute(&st.db)
        .await
        .unwrap();
    let stroller_ride: i64 = sqlx::query_scalar(
        "INSERT INTO rides (event_id, passenger_id, driver_id, pickup_area_id, pickup_address, pickup_at, destination, seats, assistance, status, created_at, updated_at)
         VALUES ($1, $2, $3, $4, '10 Jalan', $5, 'Hall', 1, 'stroller', 'pending_driver_confirm', app_now(), app_now()) RETURNING id",
    )
    .bind(ev_id)
    .bind(passenger_id)
    .bind(driver_id)
    .bind(area_id)
    .bind(tomorrow("14:00"))
    .fetch_one(&st.db)
    .await
    .unwrap();
    let conf_bad = call(
        &app,
        Method::POST,
        &format!("/api/rides/{stroller_ride}/confirm-assignment"),
        Some(&driver_ck),
        None,
    )
    .await;
    assert_eq!(
        conf_bad.status,
        StatusCode::BAD_REQUEST,
        "{}",
        conf_bad.json
    );
}

#[tokio::test]
async fn wave2b_proxy_rider_dedup_is_case_insensitive_and_arrange_counts_in_progress() {
    let (app, st) = setup().await;
    let admin_ck = login(&st, "admin@example.org").await;
    let member_ck = login(&st, "member@example.org").await;
    let admin_id = id_of(&st, "admin@example.org").await;
    let member_id = id_of(&st, "member@example.org").await;
    let area_id: i64 = sqlx::query_scalar("SELECT id FROM areas ORDER BY id LIMIT 1")
        .fetch_one(&st.db)
        .await
        .unwrap();

    let ev_id: i64 = sqlx::query_scalar(
        "INSERT INTO events (title, starts_at, location, status, created_by)
         VALUES ('Proxy + Arrange Event', $1, 'Hall', 'published', $2) RETURNING id",
    )
    .bind(tomorrow("09:00"))
    .bind(admin_id)
    .fetch_one(&st.db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO event_groups (event_id, group_id)
         SELECT $1, id FROM groups WHERE is_all = 1",
    )
    .bind(ev_id)
    .execute(&st.db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO event_signups (event_id, user_id, status, created_at)
         VALUES ($1, $2, 'going', app_now())",
    )
    .bind(ev_id)
    .bind(member_id)
    .execute(&st.db)
    .await
    .unwrap();

    // 1. Proxy booking "Ah Ma" then " ah ma " -> 409 DUPLICATE_EVENT_RIDE.
    let first_proxy = call(
        &app,
        Method::POST,
        "/api/rides",
        Some(&member_ck),
        Some(json!({
            "event_id": ev_id,
            "is_proxy": true,
            "rider_name": "Ah Ma",
            "pickup_area_id": area_id,
            "pickup_address": "10 Jalan",
            "destination": "Hall",
            "pickup_at": tomorrow("08:30"),
            "seats": 1
        })),
    )
    .await;
    assert_eq!(first_proxy.status, StatusCode::OK, "{}", first_proxy.json);

    let dup_proxy = call(
        &app,
        Method::POST,
        "/api/rides",
        Some(&member_ck),
        Some(json!({
            "event_id": ev_id,
            "is_proxy": true,
            "rider_name": "  ah ma ",
            "pickup_area_id": area_id,
            "pickup_address": "10 Jalan",
            "destination": "Hall",
            "pickup_at": tomorrow("08:30"),
            "seats": 1
        })),
    )
    .await;
    assert_eq!(
        dup_proxy.status,
        StatusCode::BAD_REQUEST,
        "{}",
        dup_proxy.json
    );
    assert_eq!(dup_proxy.json["code"], "DUPLICATE_EVENT_RIDE");

    // 2. Disable carpooling for every active driver except `driver`, give `driver` an in_progress ride on this event.
    let driver_id = id_of(&st, "driver@example.org").await;
    sqlx::query("DELETE FROM vehicles WHERE user_id <> $1")
        .bind(driver_id)
        .execute(&st.db)
        .await
        .unwrap();
    sqlx::query("UPDATE users SET carpool_enabled = 0, spare_seats = 4 WHERE id = $1")
        .bind(driver_id)
        .execute(&st.db)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO rides (event_id, passenger_id, driver_id, pickup_area_id, pickup_address, pickup_at, destination, leg, status, created_at, updated_at)
         VALUES ($1, $2, $3, $4, '10 Jalan', $5, 'Hall', 'outbound', 'in_progress', app_now(), app_now())",
    )
    .bind(ev_id)
    .bind(admin_id)
    .bind(driver_id)
    .bind(area_id)
    .bind(tomorrow("08:30"))
    .execute(&st.db)
    .await
    .unwrap();

    let arr = call(
        &app,
        Method::POST,
        &format!("/api/admin/events/{ev_id}/plan/arrange"),
        Some(&admin_ck),
        Some(json!({ "draft": [] })),
    )
    .await;
    assert_eq!(arr.status, StatusCode::OK, "{}", arr.json);
    let placed: Vec<Value> = arr.json["placed"].as_array().cloned().unwrap_or_default();
    assert!(
        !placed.iter().any(|p| p["driver_id"] == driver_id),
        "arrange must NOT assign a second booking to carpool=0 driver already holding an in_progress ride: {}",
        arr.json
    );
}
