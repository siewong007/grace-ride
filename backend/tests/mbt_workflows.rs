//! Wave 4 Model-Based Integration Tests (MBT-1 .. MBT-5) against real PostgreSQL + Axum router.

mod common;

use axum::http::{Method, StatusCode};
use common::{call, login, setup, tomorrow, upload_png};
use rand::{rngs::StdRng, RngExt, SeedableRng};
use serde_json::json;

async fn id_of(st: &grace_ride::state::AppState, email: &str) -> i64 {
    sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
        .bind(email)
        .fetch_one(&st.db)
        .await
        .unwrap()
}

#[tokio::test]
async fn mbt1_ride_lifecycle_capacity_and_self_drive() {
    let (app, st) = setup().await;
    let member_ck = login(&st, "member@example.org").await;
    let amina_ck = login(&st, "amina@example.org").await;
    let driver_ck = login(&st, "driver@example.org").await;
    let driver2_ck = login(&st, "driver2@example.org").await;
    let transport_ck = login(&st, "transport@example.org").await;

    let driver_id = id_of(&st, "driver@example.org").await;
    let area_id: i64 =
        sqlx::query_scalar("SELECT id FROM areas WHERE active = 1 ORDER BY id LIMIT 1")
            .fetch_one(&st.db)
            .await
            .unwrap();

    // Give driver exact spare_seats = 2 with carpool enabled.
    sqlx::query("UPDATE users SET spare_seats = 2, carpool_enabled = 1 WHERE id = $1")
        .bind(driver_id)
        .execute(&st.db)
        .await
        .unwrap();

    let mut rides: Vec<(i64, String)> = Vec::new(); // (id, passenger_ck_tag)
    let mut rng = StdRng::seed_from_u64(0xBEEF_0001);

    for step in 0..32usize {
        let op = rng.random_range(0..6);
        match op {
            0 => {
                // Book a 1-seat ride for member / amina / driver (test self-drive invariant later).
                let who = step % 3;
                let (ck, tag) = match who {
                    0 => (&member_ck, "member"),
                    1 => (&amina_ck, "amina"),
                    _ => (&driver_ck, "driver"),
                };
                let seats = if rng.random_bool(0.8) { 1 } else { 2 };
                let r = call(
                    &app,
                    Method::POST,
                    "/api/rides",
                    Some(ck),
                    Some(json!({
                        "pickup_at": tomorrow("14:30"),
                        "pickup_area_id": area_id,
                        "pickup_address": format!("Street {step}"),
                        "destination": "Church",
                        "seats": seats
                    })),
                )
                .await;
                if r.status == StatusCode::OK {
                    rides.push((r.json["id"].as_i64().unwrap(), tag.to_string()));
                } else {
                    assert!(r.status.is_client_error(), "unexpected 5xx: {}", r.json);
                }
            }
            1 if !rides.is_empty() => {
                let idx = rng.random_range(0..rides.len());
                let (rid, ref tag) = rides[idx];
                let d_ck = if rng.random_bool(0.75) {
                    &driver_ck
                } else {
                    &driver2_ck
                };
                let r = call(
                    &app,
                    Method::POST,
                    &format!("/api/rides/{rid}/claim"),
                    Some(d_ck),
                    Some(json!({})),
                )
                .await;
                if tag == "driver" && d_ck == &driver_ck {
                    // Self-driving claim must ALWAYS be rejected!
                    assert!(
                        r.status.is_client_error(),
                        "self-drive claim succeeded for rid={rid}: {}",
                        r.json
                    );
                }
                assert!(!r.status.is_server_error(), "5xx on claim: {}", r.json);
            }
            2 if !rides.is_empty() => {
                let idx = rng.random_range(0..rides.len());
                let (rid, ref tag) = rides[idx];
                let ck = match tag.as_str() {
                    "member" => &member_ck,
                    "amina" => &amina_ck,
                    _ => &driver_ck,
                };
                let r = call(
                    &app,
                    Method::POST,
                    &format!("/api/rides/{rid}/respond"),
                    Some(ck),
                    Some(json!({ "accept": rng.random_bool(0.75) })),
                )
                .await;
                assert!(!r.status.is_server_error(), "5xx on respond: {}", r.json);
            }
            3 if !rides.is_empty() => {
                let idx = rng.random_range(0..rides.len());
                let (rid, _) = rides[idx];
                let r = call(
                    &app,
                    Method::POST,
                    &format!("/api/rides/{rid}/approve"),
                    Some(&transport_ck),
                    Some(json!({})),
                )
                .await;
                assert!(!r.status.is_server_error(), "5xx on approve: {}", r.json);
            }
            4 if !rides.is_empty() => {
                let idx = rng.random_range(0..rides.len());
                let (rid, _) = rides[idx];
                let r = call(
                    &app,
                    Method::POST,
                    &format!("/api/rides/{rid}/start"),
                    Some(&driver_ck),
                    Some(json!({})),
                )
                .await;
                assert!(!r.status.is_server_error(), "5xx on start: {}", r.json);
                let c = call(
                    &app,
                    Method::POST,
                    &format!("/api/rides/{rid}/complete"),
                    Some(&driver_ck),
                    Some(json!({})),
                )
                .await;
                assert!(!c.status.is_server_error(), "5xx on complete: {}", c.json);
            }
            _ if !rides.is_empty() => {
                let idx = rng.random_range(0..rides.len());
                let (rid, ref tag) = rides[idx];
                let ck = match tag.as_str() {
                    "member" => &member_ck,
                    "amina" => &amina_ck,
                    _ => &driver_ck,
                };
                let r = call(
                    &app,
                    Method::POST,
                    &format!("/api/rides/{rid}/cancel"),
                    Some(ck),
                    Some(json!({ "reason": "mbt cancel" })),
                )
                .await;
                assert!(!r.status.is_server_error(), "5xx on cancel: {}", r.json);
            }
            _ => {}
        }

        // Check global invariants after every transition:
        // 1) No active/assigned ride has driver_id == passenger_id.
        let self_drives: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM rides WHERE driver_id IS NOT NULL AND driver_id = passenger_id",
        )
        .fetch_one(&st.db)
        .await
        .unwrap();
        assert_eq!(self_drives, 0, "self-drive persisted at step {step}");

        // 2) Driver's active held seats never exceed spare_seats.
        let held_seats: i64 = sqlx::query_scalar(
            "SELECT COALESCE(SUM(seats), 0)::BIGINT FROM rides
             WHERE driver_id = $1
               AND status IN ('pending_passenger','pending_approval','pending_driver_confirm','confirmed','in_progress')",
        )
        .bind(driver_id)
        .fetch_one(&st.db)
        .await
        .unwrap();
        assert!(
            held_seats <= 2,
            "driver seat cap exceeded at step {step}: {held_seats} > 2"
        );
    }
}

#[tokio::test]
async fn mbt2_plan_draft_lease_conflict_and_approval() {
    let (app, st) = setup().await;
    let admin_ck = login(&st, "admin@example.org").await;
    let transport_ck = login(&st, "transport@example.org").await;
    let traffic_head_ck = login(&st, "traffichead@example.org").await;

    let admin_id = id_of(&st, "admin@example.org").await;
    let driver_id = id_of(&st, "driver@example.org").await;
    let area_id: i64 = sqlx::query_scalar("SELECT id FROM areas ORDER BY id LIMIT 1")
        .fetch_one(&st.db)
        .await
        .unwrap();
    let p_id = id_of(&st, "member@example.org").await;

    let event_id: i64 = sqlx::query_scalar(
        "INSERT INTO events (title, starts_at, location, status, created_by, area_id)
         VALUES ('MBT2 Plan Event', $1, 'Main Hall', 'published', $2, $3) RETURNING id",
    )
    .bind(tomorrow("19:00"))
    .bind(admin_id)
    .bind(area_id)
    .fetch_one(&st.db)
    .await
    .unwrap();

    let ride_id: i64 = sqlx::query_scalar(
        "INSERT INTO rides (passenger_id, event_id, pickup_at, pickup_area_id, pickup_address, destination, seats)
         VALUES ($1, $2, $3, $4, 'Lot 5', 'Main Hall', 1) RETURNING id",
    )
    .bind(p_id)
    .bind(event_id)
    .bind(tomorrow("18:30"))
    .bind(area_id)
    .fetch_one(&st.db)
    .await
    .unwrap();

    // Editor 1 (transport) creates a draft (acquires lease).
    let created = call(
        &app,
        Method::POST,
        &format!("/api/admin/events/{event_id}/plan/drafts"),
        Some(&transport_ck),
        Some(json!({ "label": "Draft V1", "assignments": [{"ride_id": ride_id, "driver_id": driver_id}] })),
    )
    .await;
    assert_eq!(created.status, StatusCode::OK, "{}", created.json);
    let did = created.json["draft"]["id"].as_i64().unwrap();

    // Non-holder (admin) trying to mutate the locked draft without force must be rejected (423 Locked).
    let hijack = call(
        &app,
        Method::PUT,
        &format!("/api/admin/events/{event_id}/plan/drafts/{did}"),
        Some(&admin_ck),
        Some(json!({ "label": "Hijack" })),
    )
    .await;
    assert_eq!(hijack.status, StatusCode::LOCKED, "{}", hijack.json);

    // Non-force lock steal by admin must also fail with LOCKED while lease is active.
    let steal = call(
        &app,
        Method::POST,
        &format!("/api/admin/events/{event_id}/plan/drafts/{did}/lock"),
        Some(&admin_ck),
        Some(json!({ "force": false })),
    )
    .await;
    assert_eq!(steal.status, StatusCode::LOCKED, "{}", steal.json);

    // Transport submits draft for approval.
    let req_app = call(
        &app,
        Method::POST,
        &format!("/api/admin/events/{event_id}/plan/request-approval"),
        Some(&transport_ck),
        Some(json!({
            "draft_id": did,
            "assignments": [{"ride_id": ride_id, "driver_id": driver_id}]
        })),
    )
    .await;
    assert_eq!(req_app.status, StatusCode::OK, "{}", req_app.json);

    // Plain `transport` (not traffic lead) cannot approve!
    let forbidden_approve = call(
        &app,
        Method::POST,
        &format!("/api/admin/events/{event_id}/plan/approve"),
        Some(&transport_ck),
        Some(json!({
            "draft_id": did,
            "changes": [{ "ride_id": ride_id, "from_driver_id": null, "driver_id": driver_id }]
        })),
    )
    .await;
    assert_eq!(forbidden_approve.status, StatusCode::FORBIDDEN);

    // Traffic head approves -> draft moves to approved and assignments apply atomically.
    let ok_approve = call(
        &app,
        Method::POST,
        &format!("/api/admin/events/{event_id}/plan/approve"),
        Some(&traffic_head_ck),
        Some(json!({
            "draft_id": did,
            "changes": [{ "ride_id": ride_id, "from_driver_id": null, "driver_id": driver_id }]
        })),
    )
    .await;
    assert_eq!(ok_approve.status, StatusCode::OK, "{}", ok_approve.json);

    let (status,): (String,) = sqlx::query_as("SELECT status FROM event_plan_drafts WHERE id = $1")
        .bind(did)
        .fetch_one(&st.db)
        .await
        .unwrap();
    assert_eq!(status, "approved");

    // Lock invariant: no draft holds an expired or conflicting dual lock.
    let multi_lock_events: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM event_plan_drafts
         WHERE id = $1 AND status = 'approved' AND locked_by IS NOT NULL",
    )
    .bind(did)
    .fetch_one(&st.db)
    .await
    .unwrap();
    assert_eq!(multi_lock_events, 0);
}

#[tokio::test]
async fn mbt3_settlement_reimbursement_sod_and_conservation() {
    let (app, st) = setup().await;
    let admin_ck = login(&st, "admin@example.org").await;
    let finance_ck = login(&st, "finance@example.org").await;
    let driver_ck = login(&st, "driver@example.org").await;
    let member_ck = login(&st, "member@example.org").await;
    let amina_ck = login(&st, "amina@example.org").await;

    let admin_id = id_of(&st, "admin@example.org").await;
    let member_id = id_of(&st, "member@example.org").await;
    let amina_id = id_of(&st, "amina@example.org").await;
    let area_id: i64 = sqlx::query_scalar("SELECT id FROM areas ORDER BY id LIMIT 1")
        .fetch_one(&st.db)
        .await
        .unwrap();

    let ev_id: i64 = sqlx::query_scalar(
        "INSERT INTO events (title, starts_at, location, status, created_by, area_id)
         VALUES ('Badminton Court', $1, 'Sport Center', 'published', $2, $3) RETURNING id",
    )
    .bind(tomorrow("20:00"))
    .bind(admin_id)
    .bind(area_id)
    .fetch_one(&st.db)
    .await
    .unwrap();

    for uid in [member_id, amina_id, admin_id] {
        sqlx::query(
            "INSERT INTO event_signups (event_id, user_id, status, attended)
             VALUES ($1, $2, 'going', 1)
             ON CONFLICT (event_id, user_id) DO UPDATE SET status = 'going', attended = 1",
        )
        .bind(ev_id)
        .bind(uid)
        .execute(&st.db)
        .await
        .unwrap();
    }

    // Fuzz equal settlement amounts for exact sen conservation: sum(shares) == total - subsidy.
    let mut rng = StdRng::seed_from_u64(0xCAFE_0003);
    for round in 0..4usize {
        let court = rng.random_range(1000..15000);
        let shuttle = rng.random_range(500..4000);
        let subsidy = rng.random_range(0..(court + shuttle) / 2);
        let expected_net = court + shuttle - subsidy;

        let created = call(
            &app,
            Method::POST,
            &format!("/api/events/{ev_id}/settlements"),
            Some(&admin_ck),
            Some(json!({
                "title": format!("Session {round}"),
                "items": [
                    { "label": "Court", "amount_cents": court },
                    { "label": "Shuttle", "amount_cents": shuttle }
                ],
                "subsidy_cents": subsidy,
                "split_mode": "equal",
                "participants": [
                    { "user_id": member_id },
                    { "user_id": amina_id },
                    { "user_id": admin_id }
                ],
                "payee_name": "Admin",
                "payee_account": "TNG 0123456789"
            })),
        )
        .await;
        assert_eq!(created.status, StatusCode::OK, "{}", created.json);
        let sid = created.json["id"].as_i64().unwrap();

        let (sum_shares, min_share): (i64, i64) = sqlx::query_as(
            "SELECT COALESCE(SUM(amount_cents), 0)::BIGINT, COALESCE(MIN(amount_cents), 0)::BIGINT
             FROM settlement_shares WHERE settlement_id = $1",
        )
        .bind(sid)
        .fetch_one(&st.db)
        .await
        .unwrap();
        assert_eq!(sum_shares, expected_net, "sen conservation failed");
        assert!(min_share >= 0);

        let pub_res = call(
            &app,
            Method::POST,
            &format!("/api/settlements/{sid}/publish"),
            Some(&admin_ck),
            None,
        )
        .await;
        assert_eq!(pub_res.status, StatusCode::OK, "{}", pub_res.json);

        // Non-organiser cannot verify shares (SoD on settlement payee).
        let (share_id,): (i64,) = sqlx::query_as(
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
            Some(json!({ "proof_file_id": proof_file, "txn_ref": format!("TNG{round}999") })),
        )
        .await;
        assert_eq!(proof_res.status, StatusCode::OK, "{}", proof_res.json);

        let sod_block = call(
            &app,
            Method::POST,
            &format!("/api/shares/{share_id}/verify"),
            Some(&amina_ck),
            Some(json!({ "action": "confirm" })),
        )
        .await;
        assert_eq!(sod_block.status, StatusCode::FORBIDDEN);
    }

    // 3-party SoD across creator -> reviewer -> payer on /reimbursements/{id}/review & /pay:
    let receipt = upload_png(&app, &driver_ck).await;
    let reimb = call(
        &app,
        Method::POST,
        "/api/reimbursements",
        Some(&driver_ck),
        Some(json!({
            "kind": "grab",
            "amount_cents": 1250,
            "description": "MBT grab claim",
            "receipt_file_id": receipt,
            "payee_name": "Driver",
            "payee_phone": "0123456789"
        })),
    )
    .await;
    assert_eq!(reimb.status, StatusCode::OK, "{}", reimb.json);
    let rid = reimb.json["id"].as_i64().unwrap();

    // Driver cannot self-review their own reimbursement.
    let self_app = call(
        &app,
        Method::POST,
        &format!("/api/reimbursements/{rid}/review"),
        Some(&driver_ck),
        Some(json!({ "action": "approve" })),
    )
    .await;
    assert_eq!(self_app.status, StatusCode::FORBIDDEN);

    let ok_app = call(
        &app,
        Method::POST,
        &format!("/api/reimbursements/{rid}/review"),
        Some(&admin_ck),
        Some(json!({ "action": "approve" })),
    )
    .await;
    assert_eq!(ok_app.status, StatusCode::OK, "{}", ok_app.json);

    // Reviewer (`admin`) cannot pay the same claim (SoD).
    let reviewer_pay = call(
        &app,
        Method::POST,
        &format!("/api/reimbursements/{rid}/pay"),
        Some(&admin_ck),
        Some(json!({ "payee_verified": true, "paid_ref": "IBG-BAD-01" })),
    )
    .await;
    assert_eq!(reviewer_pay.status, StatusCode::FORBIDDEN);

    // Distinct finance user pays once, then second pay is rejected.
    let ok_pay = call(
        &app,
        Method::POST,
        &format!("/api/reimbursements/{rid}/pay"),
        Some(&finance_ck),
        Some(json!({ "payee_verified": true, "paid_ref": "IBG-MBT3-01" })),
    )
    .await;
    assert_eq!(ok_pay.status, StatusCode::OK, "{}", ok_pay.json);

    let dup_pay = call(
        &app,
        Method::POST,
        &format!("/api/reimbursements/{rid}/pay"),
        Some(&finance_ck),
        Some(json!({ "payee_verified": true, "paid_ref": "IBG-MBT3-DUP" })),
    )
    .await;
    assert!(dup_pay.status.is_client_error(), "{}", dup_pay.json);
}

#[tokio::test]
async fn mbt4_auth_mfa_last_admin_and_report_month_utf8_fuzz() {
    let (app, st) = setup().await;
    let super_ck = login(&st, "superadmin@example.org").await;
    let member_ck = login(&st, "member@example.org").await;
    let super_id = id_of(&st, "superadmin@example.org").await;

    // 7-byte multi-byte UTF-8 fuzz on report month query never panics the server.
    let pct_encode = |s: &str| -> String {
        let mut out = String::new();
        for b in s.as_bytes() {
            if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.') {
                out.push(*b as char);
            } else {
                out.push_str(&format!("%{:02X}", b));
            }
        }
        out
    };
    for month in [
        "20\u{0800}06",
        "2026-\u{27286}",
        "\u{1F600}ab",
        "9999-99",
        "2026-12",
    ] {
        let r = call(
            &app,
            Method::GET,
            &format!("/api/reports/monthly?month={}", pct_encode(month)),
            Some(&member_ck),
            None,
        )
        .await;
        assert!(
            r.status == StatusCode::OK || r.status.is_client_error(),
            "report month fuzz crashed on {month:?}: {} {}",
            r.status,
            r.json
        );
    }

    // Last active admin protection: cannot strip `superadmin` role when sole remaining admin.
    sqlx::query("UPDATE users SET status = 'disabled' WHERE id <> $1")
        .bind(super_id)
        .execute(&st.db)
        .await
        .unwrap();

    let demote = call(
        &app,
        Method::PUT,
        &format!("/api/admin/users/{super_id}"),
        Some(&super_ck),
        Some(json!({ "roles": ["member"], "status": "active", "president_acknowledged": true })),
    )
    .await;
    assert!(
        demote.status == StatusCode::BAD_REQUEST
            || demote.status == StatusCode::CONFLICT
            || demote.status == StatusCode::FORBIDDEN,
        "demoting last superadmin unexpectedly succeeded: {} {}",
        demote.status,
        demote.json
    );
    assert!(
        demote.json["code"] == "LAST_SUPERADMIN" || demote.json["code"] == "LAST_ACTIVE_ADMIN",
        "{}",
        demote.json
    );
}

#[tokio::test]
async fn mbt5_audience_and_privacy_isolation() {
    let (app, st) = setup().await;
    let leader_ck = login(&st, "enci@example.org").await;
    let member_ck = login(&st, "member@example.org").await;
    let amina_ck = login(&st, "amina@example.org").await;

    let amina_id = id_of(&st, "amina@example.org").await;
    let youth_id: i64 = sqlx::query_scalar("SELECT id FROM groups WHERE name = '青年团契'")
        .fetch_one(&st.db)
        .await
        .unwrap();

    // Verify amina is not in `青年团契` for this test.
    sqlx::query("DELETE FROM group_members WHERE user_id = $1 AND group_id = $2")
        .bind(amina_id)
        .bind(youth_id)
        .execute(&st.db)
        .await
        .unwrap();

    // Leader creates a group-private published event scoped strictly to `青年团契`.
    let created = call(
        &app,
        Method::POST,
        "/api/events",
        Some(&leader_ck),
        Some(json!({
            "title": "Youth Secret Gathering",
            "kind": "other",
            "starts_at": tomorrow("19:00"),
            "location": "Room 3",
            "capacity": 20,
            "group_ids": [youth_id]
        })),
    )
    .await;
    assert_eq!(created.status, StatusCode::OK, "{}", created.json);
    let ev_id = created.json["id"].as_i64().unwrap();
    if created.json["status"].as_str() == Some("draft") {
        let pub_r = call(
            &app,
            Method::POST,
            &format!("/api/events/{ev_id}/publish"),
            Some(&leader_ck),
            None,
        )
        .await;
        assert_eq!(pub_r.status, StatusCode::OK, "{}", pub_r.json);
    }

    // Outsider (`amina`) must not see private event in GET /api/events/{id} or list!
    let detail_outsider = call(
        &app,
        Method::GET,
        &format!("/api/events/{ev_id}"),
        Some(&amina_ck),
        None,
    )
    .await;
    assert!(
        detail_outsider.status == StatusCode::FORBIDDEN
            || detail_outsider.status == StatusCode::NOT_FOUND,
        "outsider leaked private event: {}",
        detail_outsider.json
    );
    let signup_outsider = call(
        &app,
        Method::POST,
        &format!("/api/events/{ev_id}/signup"),
        Some(&amina_ck),
        Some(json!({})),
    )
    .await;
    assert!(signup_outsider.status.is_client_error());

    // Private ride isolation: member creates a ride, outsider amina cannot view its detail!
    let area_id: i64 = sqlx::query_scalar("SELECT id FROM areas ORDER BY id LIMIT 1")
        .fetch_one(&st.db)
        .await
        .unwrap();
    let ride = call(
        &app,
        Method::POST,
        "/api/rides",
        Some(&member_ck),
        Some(json!({
            "pickup_at": tomorrow("11:00"),
            "pickup_area_id": area_id,
            "pickup_address": "Private Gate",
            "destination": "Church",
            "seats": 1
        })),
    )
    .await;
    assert_eq!(ride.status, StatusCode::OK, "{}", ride.json);
    let rid = ride.json["id"].as_i64().unwrap();

    let leak = call(
        &app,
        Method::GET,
        &format!("/api/rides/{rid}"),
        Some(&amina_ck),
        None,
    )
    .await;
    assert!(
        leak.status == StatusCode::FORBIDDEN || leak.status == StatusCode::NOT_FOUND,
        "outsider viewed private ride detail: {}",
        leak.json
    );
}
