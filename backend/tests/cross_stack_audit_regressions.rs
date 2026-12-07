//! Regression tests covering cross-stack privacy, financial, authz, media, visitor,
//! and Smart Rescue Planner fixes added across Grace Ride backend + shared core.

mod common;

use axum::{
    body::Body,
    http::{header, Method, Request, StatusCode},
};
use common::{call, call_exact, cookie_from, login, setup, tomorrow, upload_png, ORIGIN};
use serde_json::{json, Value};
use tower::ServiceExt;

async fn id_of(st: &grace_ride::state::AppState, email: &str) -> i64 {
    sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
        .bind(email)
        .fetch_one(&st.db)
        .await
        .unwrap()
}

#[tokio::test]
async fn export_my_data_masks_return_destination_and_private_event_id() {
    let (app, st) = setup().await;
    let admin_id = id_of(&st, "admin@example.org").await;
    let driver_id = id_of(&st, "driver@example.org").await;
    let member_id = id_of(&st, "member@example.org").await;
    let driver_ck = login(&st, "driver@example.org").await;

    // Create a non-driver group and a private event belonging ONLY to that group.
    let secret_gid: i64 = sqlx::query_scalar(
        "INSERT INTO groups (name, is_all, parent_id) VALUES ('Secret Choir', 0, NULL) RETURNING id",
    )
    .fetch_one(&st.db)
    .await
    .unwrap();
    let priv_ev_id: i64 = sqlx::query_scalar(
        "INSERT INTO events (title, starts_at, location, status, created_by, area_id)
         VALUES ('Secret Rehearsal', $1, 'Choir Room', 'published', $2, 1) RETURNING id",
    )
    .bind(tomorrow("19:00"))
    .bind(admin_id)
    .fetch_one(&st.db)
    .await
    .unwrap();
    sqlx::query("INSERT INTO event_groups (event_id, group_id) VALUES ($1, $2)")
        .bind(priv_ev_id)
        .bind(secret_gid)
        .execute(&st.db)
        .await
        .unwrap();

    // Assign driver (outside Secret Choir) to a completed return ride with secret home destination.
    let (area_name,): (String,) = sqlx::query_as("SELECT name FROM areas WHERE id = 2")
        .fetch_one(&st.db)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO rides (passenger_id, driver_id, event_id, pickup_at, pickup_area_id, pickup_address, destination, seats, status, leg, created_at, updated_at)
         VALUES ($1, $2, $3, $4, 2, '10 Private Street', 'No 88 Secret Home Address', 1, 'completed', 'return', app_now(), app_now())",
    )
    .bind(member_id)
    .bind(driver_id)
    .bind(priv_ev_id)
    .bind(tomorrow("21:30"))
    .execute(&st.db)
    .await
    .unwrap();

    let res = call(&app, Method::GET, "/api/me/export", Some(&driver_ck), None).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json);
    let rides = res.json["rides_as_driver"].as_array().unwrap();
    let masked = rides
        .iter()
        .find(|r| r["destination"] == area_name && r["leg"] == "return")
        .expect("completed return ride exported with area_name mask");
    assert!(
        masked["event_id"].is_null(),
        "unseen private event_id must be nulled: {masked}"
    );
    assert_ne!(masked["destination"], "No 88 Secret Home Address");
}

#[tokio::test]
async fn request_erasure_deactivation_clears_plan_visitors_and_notifies_passengers() {
    let (app, st) = setup().await;
    let admin_id = id_of(&st, "admin@example.org").await;
    let driver_id = id_of(&st, "driver2@example.org").await;
    let member_id = id_of(&st, "member@example.org").await;
    let driver_ck = login(&st, "driver2@example.org").await;

    let ev_id: i64 = sqlx::query_scalar(
        "INSERT INTO events (title, starts_at, location, status, created_by, area_id)
         VALUES ('Erasure Test Event', $1, 'Main Hall', 'published', $2, 1) RETURNING id",
    )
    .bind(tomorrow("09:00"))
    .bind(admin_id)
    .fetch_one(&st.db)
    .await
    .unwrap();

    let ride_id: i64 = sqlx::query_scalar(
        "INSERT INTO rides (passenger_id, driver_id, event_id, pickup_at, pickup_area_id, pickup_address, destination, seats, status, leg, created_at, updated_at)
         VALUES ($1, $2, $3, $4, 2, '12 Jalan Test', 'Main Hall', 1, 'confirmed', 'outbound', app_now(), app_now())
         RETURNING id",
    )
    .bind(member_id)
    .bind(driver_id)
    .bind(ev_id)
    .bind(tomorrow("08:15"))
    .fetch_one(&st.db)
    .await
    .unwrap();

    let pv_id: i64 = sqlx::query_scalar(
        "INSERT INTO plan_visitors (event_id, name, area_id, seats, leg, driver_id, created_at, updated_at)
         VALUES ($1, 'Guest Lim', 2, 1, 'outbound', $2, app_now(), app_now()) RETURNING id",
    )
    .bind(ev_id)
    .bind(driver_id)
    .fetch_one(&st.db)
    .await
    .unwrap();

    let res = call(
        &app,
        Method::POST,
        "/api/me/erasure-request",
        Some(&driver_ck),
        Some(json!({ "deactivate_now": true, "reason": "moving away" })),
    )
    .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json);

    let pv_driver: Option<i64> =
        sqlx::query_scalar("SELECT driver_id FROM plan_visitors WHERE id = $1")
            .bind(pv_id)
            .fetch_one(&st.db)
            .await
            .unwrap();
    assert_eq!(pv_driver, None, "plan_visitors.driver_id must be cleared");

    let (ride_status, ride_driver): (String, Option<i64>) =
        sqlx::query_as("SELECT status, driver_id FROM rides WHERE id = $1")
            .bind(ride_id)
            .fetch_one(&st.db)
            .await
            .unwrap();
    assert_eq!(ride_status, "pending_driver");
    assert_eq!(ride_driver, None);

    let notif_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM notifications WHERE user_id = $1 AND link = $2")
            .bind(member_id)
            .bind(format!("/rides/{ride_id}"))
            .fetch_one(&st.db)
            .await
            .unwrap();
    assert!(
        notif_count >= 1,
        "affected passenger must receive notification"
    );
}

#[tokio::test]
async fn family_add_person_omits_enumerated_member_name() {
    let (app, st) = setup().await;
    let member_ck = login(&st, "member@example.org").await;
    let amina_phone: String =
        sqlx::query_scalar("SELECT phone FROM users WHERE email = 'amina@example.org'")
            .fetch_one(&st.db)
            .await
            .unwrap();

    // Ensure member has a family first.
    let create_fam = call(
        &app,
        Method::POST,
        "/api/me/family",
        Some(&member_ck),
        Some(json!({ "name": "Test Family" })),
    )
    .await;
    assert!(
        create_fam.status == StatusCode::OK || create_fam.status == StatusCode::CONFLICT,
        "{}",
        create_fam.json
    );

    let res = call(
        &app,
        Method::POST,
        "/api/me/family/people",
        Some(&member_ck),
        Some(json!({ "phone": amina_phone })),
    )
    .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json);
    assert_eq!(res.json["kind"], "request");
    assert!(
        res.json.get("name").is_none(),
        "family lookup must not leak target name: {}",
        res.json
    );
}

#[tokio::test]
async fn carpool_exclude_recomputes_remaining_sibling_fare_without_overpay() {
    let (app, st) = setup().await;
    let admin_ck = login(&st, "admin@example.org").await;
    let admin_id = id_of(&st, "admin@example.org").await;
    let driver_id = id_of(&st, "driver@example.org").await;
    let p1 = id_of(&st, "member@example.org").await;
    let p2 = id_of(&st, "amina@example.org").await;

    // Area 2 <-> 1 = RM 10 (1000c); Area 3 <-> 1 = RM 35 (3500c).
    let ev_id: i64 = sqlx::query_scalar(
        "INSERT INTO events (title, starts_at, location, status, created_by, area_id, mileage_claimable)
         VALUES ('Carpool Exclude Test', $1, 'Main Hall', 'published', $2, 1, 1) RETURNING id",
    )
    .bind(tomorrow("09:00"))
    .bind(admin_id)
    .fetch_one(&st.db)
    .await
    .unwrap();

    for (area, cents) in [(2i64, 1000i64), (3i64, 3500i64)] {
        sqlx::query(
            "INSERT INTO area_fares (area_a_id, area_b_id, amount_cents, updated_at)
             VALUES (1, $1, $2, app_now())
             ON CONFLICT (area_a_id, area_b_id) DO UPDATE SET amount_cents = $2",
        )
        .bind(area)
        .bind(cents)
        .execute(&st.db)
        .await
        .unwrap();
    }

    let trip_id: i64 = 9001;
    sqlx::query("INSERT INTO trips (id, driver_id, created_at) VALUES ($1, $2, app_now())")
        .bind(trip_id)
        .bind(driver_id)
        .execute(&st.db)
        .await
        .unwrap();

    // High-fare ride r_high (3500c) and low-fare sibling r_low (0c because trip already paid 3500c).
    let r_high: i64 = sqlx::query_scalar(
        "INSERT INTO rides (passenger_id, driver_id, event_id, trip_id, pickup_at, pickup_area_id, pickup_address, destination, seats, status, leg, reimbursement_amount_cents, created_at, updated_at)
         VALUES ($1, $2, $3, $4, $5, 3, 'Far Addr', 'Main Hall', 1, 'completed', 'outbound', 3500, app_now(), app_now()) RETURNING id",
    )
    .bind(p1)
    .bind(driver_id)
    .bind(ev_id)
    .bind(trip_id)
    .bind(tomorrow("08:00"))
    .fetch_one(&st.db)
    .await
    .unwrap();

    let r_low: i64 = sqlx::query_scalar(
        "INSERT INTO rides (passenger_id, driver_id, event_id, trip_id, pickup_at, pickup_area_id, pickup_address, destination, seats, status, leg, reimbursement_amount_cents, created_at, updated_at)
         VALUES ($1, $2, $3, $4, $5, 2, 'Near Addr', 'Main Hall', 1, 'completed', 'outbound', 0, app_now(), app_now()) RETURNING id",
    )
    .bind(p2)
    .bind(driver_id)
    .bind(ev_id)
    .bind(trip_id)
    .bind(tomorrow("08:10"))
    .fetch_one(&st.db)
    .await
    .unwrap();

    let res = call(
        &app,
        Method::PUT,
        &format!("/api/rides/{r_high}/reimbursement-excluded"),
        Some(&admin_ck),
        Some(json!({ "excluded": true })),
    )
    .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json);

    let (high_cents, low_cents): (i64, i64) = (
        sqlx::query_scalar("SELECT reimbursement_amount_cents FROM rides WHERE id = $1")
            .bind(r_high)
            .fetch_one(&st.db)
            .await
            .unwrap(),
        sqlx::query_scalar("SELECT reimbursement_amount_cents FROM rides WHERE id = $1")
            .bind(r_low)
            .fetch_one(&st.db)
            .await
            .unwrap(),
    );
    assert_eq!(high_cents, 0);
    assert_eq!(
        low_cents, 1000,
        "remaining sibling must receive its own 1000c fare, not excluded sibling's 3500c"
    );
}

#[tokio::test]
async fn post_event_direct_return_then_complete_return_ride_does_not_double_pay() {
    let (app, st) = setup().await;
    let admin_ck = login(&st, "admin@example.org").await;
    let driver_ck = login(&st, "driver@example.org").await;
    let admin_id = id_of(&st, "admin@example.org").await;
    let driver_id = id_of(&st, "driver@example.org").await;
    let member_id = id_of(&st, "member@example.org").await;

    let ev_id: i64 = sqlx::query_scalar(
        "INSERT INTO events (title, starts_at, location, status, created_by, area_id, mileage_claimable)
         VALUES ('Double Pay Guard', $1, 'Hall', 'published', $2, 1, 1) RETURNING id",
    )
    .bind(tomorrow("18:00"))
    .bind(admin_id)
    .fetch_one(&st.db)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO area_fares (area_a_id, area_b_id, amount_cents, updated_at)
         VALUES (1, 2, 1500, app_now())
         ON CONFLICT (area_a_id, area_b_id) DO UPDATE SET amount_cents = 1500",
    )
    .execute(&st.db)
    .await
    .unwrap();

    let ret_id: i64 = sqlx::query_scalar(
        "INSERT INTO rides (passenger_id, driver_id, event_id, pickup_at, pickup_area_id, pickup_address, destination, seats, status, leg, created_at, updated_at)
         VALUES ($1, $2, $3, $4, 2, 'Hall', 'Home', 1, 'in_progress', 'return', app_now(), app_now())
         RETURNING id",
    )
    .bind(member_id)
    .bind(driver_id)
    .bind(ev_id)
    .bind(tomorrow("21:00"))
    .fetch_one(&st.db)
    .await
    .unwrap();

    let claim = call(
        &app,
        Method::POST,
        &format!("/api/events/{ev_id}/post-event-reimbursements"),
        Some(&admin_ck),
        Some(json!({
            "claims": [{
                "driver_id": driver_id,
                "trip_type": "direct_return",
                "destination_area_id": 2,
                "amount_cents": 1500
            }]
        })),
    )
    .await;
    assert_eq!(claim.status, StatusCode::OK, "{}", claim.json);

    let done = call(
        &app,
        Method::POST,
        &format!("/api/rides/{ret_id}/complete"),
        Some(&driver_ck),
        None,
    )
    .await;
    assert_eq!(done.status, StatusCode::OK, "{}", done.json);

    let (reimb_cents, receipt_needed): (i64, i64) = sqlx::query_as(
        "SELECT reimbursement_amount_cents, mileage_receipt_needed FROM rides WHERE id = $1",
    )
    .bind(ret_id)
    .fetch_one(&st.db)
    .await
    .unwrap();
    assert_eq!(
        reimb_cents, 0,
        "return ride completion must deduct already-claimed direct_return reimbursement"
    );
    assert_eq!(receipt_needed, 0);
}

#[tokio::test]
async fn system_role_grant_cannot_escalate_past_caller_held_permissions() {
    let (app, st) = setup().await;
    let president_ck = login(&st, "president@example.org").await;
    let grantor_ck = login(&st, "member@example.org").await;
    let grantor_id = id_of(&st, "member@example.org").await;
    let target_id = id_of(&st, "amina@example.org").await;

    // Create a custom role with admin_members + admin_roles.update (lacking admin_plan/admin_recovery/etc.).
    let role_res = call(
        &app,
        Method::POST,
        "/api/admin/roles",
        Some(&president_ck),
        Some(json!({
            "name": "Member Helper",
            "permissions": ["admin_members.view", "admin_members.update", "admin_roles.view", "admin_roles.update"]
        })),
    )
    .await;
    assert_eq!(role_res.status, StatusCode::OK, "{}", role_res.json);
    let custom_key = role_res.json["key"].as_str().unwrap().to_string();

    let grant_custom = call(
        &app,
        Method::PUT,
        &format!("/api/admin/users/{grantor_id}"),
        Some(&president_ck),
        Some(json!({ "roles": [custom_key], "status": "active" })),
    )
    .await;
    assert_eq!(grant_custom.status, StatusCode::OK, "{}", grant_custom.json);

    // Caller tries to grant built-in system role `traffic_head` (which holds sensitive permissions
    // the caller does NOT hold, e.g. admin_plan.update / admin_fares.update). Must be forbidden.
    let escalate = call(
        &app,
        Method::PUT,
        &format!("/api/admin/users/{target_id}"),
        Some(&grantor_ck),
        Some(json!({ "roles": ["traffic_head"], "status": "active" })),
    )
    .await;
    assert_eq!(escalate.status, StatusCode::FORBIDDEN, "{}", escalate.json);
    assert_eq!(escalate.json["code"], "CANNOT_GRANT_UNHELD_PERMISSION");
}

#[tokio::test]
async fn workflow_history_and_admin_drivers_enforce_scope() {
    let (app, st) = setup().await;
    let admin_id = id_of(&st, "admin@example.org").await;
    let cell_ck = login(&st, "cellleader@example.org").await;
    let member_id = id_of(&st, "member@example.org").await;

    let other_ev: i64 = sqlx::query_scalar(
        "INSERT INTO events (title, starts_at, location, status, created_by, area_id)
         VALUES ('Admin Only Event', $1, 'Main Hall', 'published', $2, 1) RETURNING id",
    )
    .bind(tomorrow("10:00"))
    .bind(admin_id)
    .fetch_one(&st.db)
    .await
    .unwrap();
    let other_ride: i64 = sqlx::query_scalar(
        "INSERT INTO rides (passenger_id, event_id, pickup_at, pickup_area_id, pickup_address, destination, seats, status, leg, created_at, updated_at)
         VALUES ($1, $2, $3, 1, 'Addr', 'Hall', 1, 'pending_driver', 'outbound', app_now(), app_now())
         RETURNING id",
    )
    .bind(member_id)
    .bind(other_ev)
    .bind(tomorrow("09:00"))
    .fetch_one(&st.db)
    .await
    .unwrap();

    let hist = call(
        &app,
        Method::GET,
        &format!("/api/admin/workflow/history/ride/{other_ride}"),
        Some(&cell_ck),
        None,
    )
    .await;
    assert_eq!(hist.status, StatusCode::FORBIDDEN, "{}", hist.json);

    // Create a cell-scoped driver in a brand-new group outside cellleader's drive_scope,
    // plus give driver2 a group inside cellleader's drive_scope if needed, and verify scoping.
    let outside_gid: i64 = sqlx::query_scalar(
        "INSERT INTO groups (name, is_all, parent_id) VALUES ('Outside Cell', 0, NULL) RETURNING id",
    )
    .fetch_one(&st.db)
    .await
    .unwrap();
    let driver2_id = id_of(&st, "driver2@example.org").await;
    sqlx::query("DELETE FROM group_members WHERE user_id = $1")
        .bind(driver2_id)
        .execute(&st.db)
        .await
        .unwrap();
    sqlx::query("INSERT INTO group_members (user_id, group_id) VALUES ($1, $2)")
        .bind(driver2_id)
        .bind(outside_gid)
        .execute(&st.db)
        .await
        .unwrap();

    let drivers_res = call(
        &app,
        Method::GET,
        "/api/admin/drivers",
        Some(&cell_ck),
        None,
    )
    .await;
    assert_eq!(drivers_res.status, StatusCode::OK, "{}", drivers_res.json);
    let ids: Vec<i64> = drivers_res
        .json
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|d| d["id"].as_i64())
        .collect();
    assert!(
        !ids.contains(&driver2_id),
        "scoped cell leader must not see drivers outside their drive_scope"
    );
}

#[tokio::test]
async fn visitor_pass_blocks_use_before_valid_from() {
    let (app, st) = setup().await;
    let member_ck = login(&st, "member@example.org").await;
    let member_id = id_of(&st, "member@example.org").await;
    let driver_id = id_of(&st, "driver@example.org").await;

    let future_ev: i64 = sqlx::query_scalar(
        "INSERT INTO events (title, starts_at, location, status, created_by, area_id)
         VALUES ('Future Visitor Event', $1, 'Main Hall', 'published', $2, 1) RETURNING id",
    )
    .bind("2099-12-31T10:00:00")
    .bind(member_id)
    .fetch_one(&st.db)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO event_signups (event_id, user_id, status, created_at)
         VALUES ($1, $2, 'going', app_now()) ON CONFLICT DO NOTHING",
    )
    .bind(future_ev)
    .bind(member_id)
    .execute(&st.db)
    .await
    .unwrap();

    let ride_id: i64 = sqlx::query_scalar(
        "INSERT INTO rides (passenger_id, driver_id, event_id, pickup_at, pickup_area_id, pickup_address, destination, seats, status, leg, created_at, updated_at)
         VALUES ($1, $2, $3, '2099-12-31T09:00:00', 1, 'Addr', 'Hall', 1, 'confirmed', 'outbound', app_now(), app_now())
         RETURNING id",
    )
    .bind(member_id)
    .bind(driver_id)
    .bind(future_ev)
    .fetch_one(&st.db)
    .await
    .unwrap();

    // Insert an already-claimed visitor_session whose pass opens in 2099.
    let raw_visit = "v_tok_future_00000000000000000000000000000000000".to_string();
    let pass_tok = "p_tok_future_00000000000000000000000000000000000".to_string();
    let pass_id: i64 = sqlx::query_scalar(
        "INSERT INTO visitor_passes (ride_id, event_id, host_id, name, token_hash, valid_from, valid_until, created_at)
         VALUES ($1, $2, $3, 'Guest', $4, '2099-12-31T00:00:00', '2099-12-31T23:59:59', app_now()) RETURNING id",
    )
    .bind(ride_id)
    .bind(future_ev)
    .bind(member_id)
    .bind(grace_ride::auth::hash_token(&pass_tok))
    .fetch_one(&st.db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO visitor_sessions (pass_id, token_hash, expires_at)
         VALUES ($1, $2, '2099-12-31T23:59:59')",
    )
    .bind(pass_id)
    .bind(grace_ride::auth::hash_token(&raw_visit))
    .execute(&st.db)
    .await
    .unwrap();

    let res = call_exact(
        &app,
        Method::GET,
        "/api/visit/me",
        Some(&format!("gr_visit={raw_visit}")),
        None,
        Some(ORIGIN),
    )
    .await;
    assert_eq!(res.status, StatusCode::CONFLICT, "{}", res.json);
    assert_eq!(res.json["code"], "VISITOR_NOT_OPEN_YET");

    let _ = member_ck;
}

#[tokio::test]
async fn media_rejects_unstripped_gif_and_corrupt_thumb_fails_closed() {
    let (app, st) = setup().await;
    let member_ck = login(&st, "member@example.org").await;

    // 1. GIF upload must be rejected (no stripper -> fail closed)
    let gif_bytes = b"GIF89a\x01\x00\x01\x00\x00\x00\x00;\x00";
    let boundary = "XgrBOUNDARYgif";
    let mut body = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.gif\"\r\nContent-Type: image/gif\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(gif_bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    let req = Request::builder()
        .method(Method::POST)
        .uri("/api/files")
        .header(header::COOKIE, &member_ck)
        .header(header::ORIGIN, ORIGIN)
        .header(
            header::CONTENT_TYPE,
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(body))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    // 2. Upload valid PNG, then corrupt disk bytes with invalid JPEG header + update mime -> ?thumb=1 must fail closed!
    let fid = upload_png(&app, &member_ck).await;
    let stored: String = sqlx::query_scalar("SELECT stored_name FROM files WHERE id = $1")
        .bind(fid)
        .fetch_one(&st.db)
        .await
        .unwrap();
    sqlx::query("UPDATE files SET mime = 'image/jpeg' WHERE id = $1")
        .bind(fid)
        .execute(&st.db)
        .await
        .unwrap();
    st.storage
        .put(
            &stored,
            b"\xFF\xD8\xFF\xE1\x00\x10Exif\0\0truncated-corrupt",
        )
        .await
        .unwrap();

    let thumb_res = call(
        &app,
        Method::GET,
        &format!("/api/files/{fid}?thumb=1"),
        Some(&member_ck),
        None,
    )
    .await;
    assert_ne!(
        thumb_res.status,
        StatusCode::OK,
        "corrupt thumbnail source must never serve unstripped raw bytes"
    );
    let _ = cookie_from(&thumb_res);
}

#[tokio::test]
async fn smart_rescue_arrange_plan_returns_rescued_count_and_diagnoses_and_counts_in_progress() {
    let (app, st) = setup().await;
    let admin_ck = login(&st, "admin@example.org").await;
    let admin_id = id_of(&st, "admin@example.org").await;
    let d1 = id_of(&st, "driver@example.org").await;
    let d2 = id_of(&st, "driver2@example.org").await;
    let p1 = id_of(&st, "member@example.org").await;
    let p2 = id_of(&st, "amina@example.org").await;
    let p3 = id_of(&st, "sophie@example.org").await;

    let ev_id: i64 = sqlx::query_scalar(
        "INSERT INTO events (title, starts_at, location, status, created_by, area_id)
         VALUES ('Smart Rescue Event', $1, 'Main Hall', 'published', $2, 1) RETURNING id",
    )
    .bind(tomorrow("09:00"))
    .bind(admin_id)
    .fetch_one(&st.db)
    .await
    .unwrap();

    // Give driver1 an in_progress ride on this event so get_plan counts it.
    let p_ip = id_of(&st, "yawen@example.org").await;
    sqlx::query(
        "INSERT INTO rides (passenger_id, driver_id, event_id, pickup_at, pickup_area_id, pickup_address, destination, seats, status, leg, created_at, updated_at)
         VALUES ($1, $2, $3, $4, 1, 'InProg Addr', 'Hall', 1, 'in_progress', 'outbound', app_now(), app_now())",
    )
    .bind(p_ip)
    .bind(d1)
    .bind(ev_id)
    .bind(tomorrow("08:00"))
    .execute(&st.db)
    .await
    .unwrap();

    let plan_res = call(
        &app,
        Method::GET,
        &format!("/api/admin/events/{ev_id}/plan"),
        Some(&admin_ck),
        None,
    )
    .await;
    assert_eq!(plan_res.status, StatusCode::OK, "{}", plan_res.json);
    let d1_json = plan_res.json["drivers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["id"] == d1)
        .unwrap();
    assert!(
        d1_json["other_outbound_seats"].as_i64().unwrap() >= 1,
        "in_progress ride must count in other_outbound_seats: {d1_json}"
    );

    // Now test arrange endpoint returns rescued_count & diagnoses cleanly when a wheelchair rider
    // has no wheelchair-capable car in their group.
    // Force all vehicles non-wheelchair in this isolated test schema so wheelchair ride is unplaced.
    sqlx::query("UPDATE vehicles SET wheelchair_ok = 0")
        .execute(&st.db)
        .await
        .unwrap();
    let _ = d2;

    let wc_ride: i64 = sqlx::query_scalar(
        "INSERT INTO rides (passenger_id, event_id, pickup_at, pickup_area_id, pickup_address, destination, seats, assistance, status, leg, created_at, updated_at)
         VALUES ($1, $2, $3, 1, 'WC Addr', 'Hall', 1, 'wheelchair', 'pending_driver', 'outbound', app_now(), app_now())
         RETURNING id",
    )
    .bind(p1)
    .bind(ev_id)
    .bind(tomorrow("08:15"))
    .fetch_one(&st.db)
    .await
    .unwrap();
    let _ = (p2, p3);

    let arrange_res = call(
        &app,
        Method::POST,
        &format!("/api/admin/events/{ev_id}/plan/arrange"),
        Some(&admin_ck),
        Some(json!({ "draft": [] })),
    )
    .await;
    assert_eq!(arrange_res.status, StatusCode::OK, "{}", arrange_res.json);
    assert!(
        arrange_res.json["rescued_count"].is_number(),
        "rescued_count must be returned: {}",
        arrange_res.json
    );
    let diagnoses = arrange_res.json["diagnoses"].as_array().unwrap();
    let diag = diagnoses
        .iter()
        .find(|d| d["ride_id"] == wc_ride)
        .expect("wheelchair unplaced ride must have diagnosis");
    assert_eq!(diag["primary_bottleneck"], "wheelchair_shortage");
    let _val: Value = arrange_res.json;
}
