//! Integration verification suite for Phase 1 & Phase 2 DB enhancements:
//! - Code Setup (`code_groups`, `code_items`, `/api/codes`, `/api/admin/codes`, ETag/304, composite FKs)
//! - Typed Settings (`setting_definitions`) & Feature Flags (`feature_flags`, `/api/features`)
//! - Phase 1 Integrity (JSONB conversions, `role_permissions` FK, PG 18 `VIRTUAL` columns)
//! - Workflow Transition Matrix (`workflow_transitions`, `wf_guard_transition`, `entity_status_history`)
//! - Effective-Dated Area Fares (`area_fare_history` with PG 18 `WITHOUT OVERLAPS`, `fare_for_date`)
//! - First-Class `trips` (`GET /api/trips/{id}`, `refresh_trip_summary`)
//! - PostgreSQL `LISTEN / NOTIFY` (`pg_listener::spawn_config_listener`)

mod common;

use std::time::Duration;

use axum::{
    body::Body,
    http::{header, Method, Request, StatusCode},
};
use common::*;
use serde_json::json;
use tower::ServiceExt;

#[tokio::test]
async fn code_setup_crud_etag_and_composite_fks() {
    let (app, st) = setup().await;
    let admin = login(&st, "admin@example.org").await;
    let member = login(&st, "member@example.org").await;
    let driver = login(&st, "driver@example.org").await;

    // 1. Public GET /api/codes returns ETag and supports 304 Not Modified.
    let res = call(&app, Method::GET, "/api/codes", None, None).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json);
    let etag = res
        .headers
        .get(header::ETAG)
        .and_then(|v| v.to_str().ok())
        .expect("ETag header")
        .to_string();
    assert!(res.json["items"]["event_kind"].as_array().unwrap().len() >= 5);

    let req304 = Request::builder()
        .method(Method::GET)
        .uri("/api/codes")
        .header(header::IF_NONE_MATCH, &etag)
        .header(header::ORIGIN, ORIGIN)
        .body(Body::empty())
        .unwrap();
    let res304 = app.clone().oneshot(req304).await.unwrap();
    assert_eq!(res304.status(), StatusCode::NOT_MODIFIED);

    // 2. Admin creates custom event_kind (`fellowship`), vehicle_type (`mpv`), ride_assistance (`walker`)
    let r = call(
        &app,
        Method::POST,
        "/api/admin/codes/event_kind/items",
        Some(&admin),
        Some(json!({
            "code": "fellowship",
            "label_en": "Fellowship Meal",
            "label_zh": "团契聚餐",
            "label_ms": "Jamuan",
            "sort_order": 5
        })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);

    let r = call(
        &app,
        Method::POST,
        "/api/admin/codes/vehicle_type/items",
        Some(&admin),
        Some(json!({
            "code": "mpv",
            "label_en": "7-Seater MPV",
            "label_zh": "七人休旅车",
            "sort_order": 15
        })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);

    let r = call(
        &app,
        Method::POST,
        "/api/admin/codes/ride_assistance/items",
        Some(&admin),
        Some(json!({
            "code": "walker",
            "label_en": "Walking Frame",
            "label_zh": "助行架",
            "sort_order": 15
        })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);

    // 3. New codes work end-to-end in events, vehicles, and rides without any migration.
    let all_gid: i64 = sqlx::query_scalar("SELECT id FROM groups WHERE is_all = 1 LIMIT 1")
        .fetch_one(&st.db)
        .await
        .unwrap();
    let area_id: i64 = sqlx::query_scalar("SELECT MIN(id) FROM areas WHERE active = 1")
        .fetch_one(&st.db)
        .await
        .unwrap();

    let ev_res = call(
        &app,
        Method::POST,
        "/api/events",
        Some(&admin),
        Some(json!({
            "title": "Fellowship Dinner",
            "kind": "fellowship",
            "starts_at": tomorrow("18:30"),
            "location": "Church Hall",
            "group_ids": [all_gid]
        })),
    )
    .await;
    assert_eq!(ev_res.status, StatusCode::OK, "{}", ev_res.json);
    let ev_id = ev_res.json["id"].as_i64().unwrap();

    // Unknown event kind rejected by handler AND direct SQL composite FK
    let bad_ev = call(
        &app,
        Method::POST,
        "/api/events",
        Some(&admin),
        Some(json!({
            "title": "Bad Event",
            "kind": "nonexistent_kind",
            "starts_at": tomorrow("19:00"),
            "location": "Hall",
            "group_ids": [all_gid]
        })),
    )
    .await;
    assert_eq!(bad_ev.status, StatusCode::BAD_REQUEST);

    let sql_fk_err = sqlx::query(
        "INSERT INTO events (title, kind, starts_at, location, created_by) VALUES ('FK Fail', 'nonexistent_kind', '2026-12-30T10:00', 'Hall', (SELECT MIN(id) FROM users))",
    )
    .execute(&st.db)
    .await;
    assert!(
        sql_fk_err.is_err(),
        "composite FK must reject unknown event kind"
    );

    // Vehicle with custom vehicle_type (`mpv`)
    let veh_res = call(
        &app,
        Method::POST,
        "/api/driver/vehicles",
        Some(&driver),
        Some(json!({
            "model": "Perodua Alza",
            "color": "Silver",
            "plate": "WMPV 777",
            "seats": 7,
            "vehicle_type": "mpv",
            "is_active": true
        })),
    )
    .await;
    assert_eq!(veh_res.status, StatusCode::OK, "{}", veh_res.json);

    // Signup + ride with custom assistance (`walker`)
    let member_gid: i64 = sqlx::query_scalar(
        "SELECT gm.group_id FROM group_members gm JOIN users u ON u.id = gm.user_id WHERE u.email = 'member@example.org' ORDER BY gm.group_id LIMIT 1",
    )
    .fetch_one(&st.db)
    .await
    .unwrap();
    let signup = call(
        &app,
        Method::POST,
        &format!("/api/events/{ev_id}/signup"),
        Some(&member),
        Some(json!({ "as_group_id": member_gid })),
    )
    .await;
    assert_eq!(signup.status, StatusCode::OK, "{}", signup.json);

    let ride_res = call(
        &app,
        Method::POST,
        "/api/rides",
        Some(&member),
        Some(json!({
            "event_id": ev_id,
            "pickup_at": tomorrow("17:45"),
            "pickup_area_id": area_id,
            "pickup_address": "12 Jalan SS2",
            "destination": "Church Hall",
            "seats": 1,
            "assistance": "walker"
        })),
    )
    .await;
    assert_eq!(ride_res.status, StatusCode::OK, "{}", ride_res.json);
    let ride_id = ride_res.json["id"].as_i64().unwrap();
    let stored_assist: String = sqlx::query_scalar("SELECT assistance FROM rides WHERE id = $1")
        .bind(ride_id)
        .fetch_one(&st.db)
        .await
        .unwrap();
    assert_eq!(stored_assist, "walker");

    // 4. Deleting an in-use code item returns 409 Conflict; deactivating keeps existing rows valid.
    let del_in_use = call(
        &app,
        Method::DELETE,
        "/api/admin/codes/event_kind/items/fellowship",
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(
        del_in_use.status,
        StatusCode::CONFLICT,
        "{}",
        del_in_use.json
    );

    let deact = call(
        &app,
        Method::PUT,
        "/api/admin/codes/event_kind/items/fellowship",
        Some(&admin),
        Some(json!({
            "label_en": "Fellowship Meal (Retired)",
            "label_zh": "团契聚餐（停用）",
            "is_active": false
        })),
    )
    .await;
    assert_eq!(deact.status, StatusCode::OK, "{}", deact.json);

    let ev_after_deact = call(
        &app,
        Method::POST,
        "/api/events",
        Some(&admin),
        Some(json!({
            "title": "Blocked Retired Kind",
            "kind": "fellowship",
            "starts_at": tomorrow("19:30"),
            "location": "Hall",
            "group_ids": [all_gid]
        })),
    )
    .await;
    assert_eq!(ev_after_deact.status, StatusCode::BAD_REQUEST);

    // 5. System-locked groups refuse creation & deactivation, but allow label updates.
    let sys_add = call(
        &app,
        Method::POST,
        "/api/admin/codes/ride_status/items",
        Some(&admin),
        Some(json!({
            "code": "custom_state",
            "label_en": "Custom",
            "label_zh": "自定义"
        })),
    )
    .await;
    assert_eq!(sys_add.status, StatusCode::BAD_REQUEST);

    let sys_deact = call(
        &app,
        Method::PUT,
        "/api/admin/codes/ride_status/items/confirmed",
        Some(&admin),
        Some(json!({
            "label_en": "Confirmed",
            "label_zh": "已确认",
            "is_active": false
        })),
    )
    .await;
    assert_eq!(sys_deact.status, StatusCode::BAD_REQUEST);

    let sys_label_edit = call(
        &app,
        Method::PUT,
        "/api/admin/codes/ride_status/items/confirmed",
        Some(&admin),
        Some(json!({
            "label_en": "Confirmed & Ready",
            "label_zh": "已确认安排",
            "is_active": true
        })),
    )
    .await;
    assert_eq!(
        sys_label_edit.status,
        StatusCode::OK,
        "{}",
        sys_label_edit.json
    );
}

#[tokio::test]
async fn typed_settings_feature_flags_and_phase1_integrity() {
    let (app, st) = setup().await;
    let admin = login(&st, "admin@example.org").await;

    // Typed setting definitions
    let defs = call(
        &app,
        Method::GET,
        "/api/admin/settings/definitions",
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(defs.status, StatusCode::OK, "{}", defs.json);
    let list = defs.json["definitions"].as_array().unwrap();
    let theme_def = list.iter().find(|d| d["key"] == "seasonal_theme").unwrap();
    assert_eq!(theme_def["value_type"], "code");
    assert_eq!(theme_def["code_group"], "seasonal_theme");

    // Feature flags GET + PUT
    let f_pub = call(&app, Method::GET, "/api/features", None, None).await;
    assert_eq!(f_pub.status, StatusCode::OK);
    assert_eq!(f_pub.json["flags"]["feature.auto_arrange"], true);

    let f_off = call(
        &app,
        Method::PUT,
        "/api/admin/settings/features/feature.auto_arrange",
        Some(&admin),
        Some(json!({ "enabled": false })),
    )
    .await;
    assert_eq!(f_off.status, StatusCode::OK, "{}", f_off.json);

    let f_pub2 = call(&app, Method::GET, "/api/features", None, None).await;
    assert_eq!(f_pub2.json["flags"]["feature.auto_arrange"], false);

    // Phase 1 JSONB columns check
    let jsonb_cols: Vec<(String, String)> = sqlx::query_as(
        "SELECT table_name::text, column_name::text
         FROM information_schema.columns
         WHERE table_schema = current_schema()
           AND data_type = 'jsonb'
           AND (
               (table_name = 'event_plan_drafts' AND column_name IN ('assignments', 'visitors'))
               OR (table_name = 'user_notification_prefs' AND column_name = 'muted_categories')
           )
         ORDER BY table_name, column_name",
    )
    .fetch_all(&st.db)
    .await
    .unwrap();
    assert_eq!(jsonb_cols.len(), 3, "{jsonb_cols:?}");

    // role_permissions -> permission_catalog FK enforced
    let bad_rp = sqlx::query(
        "INSERT INTO role_permissions (role_key, permission) VALUES ('member', 'totally.fake_perm')",
    )
    .execute(&st.db)
    .await;
    assert!(
        bad_rp.is_err(),
        "role_permissions FK must reject unknown permissions"
    );

    // PG 18 VIRTUAL generated columns: users.phone_norm & reimbursements.effective_paid_at
    let norm_phone: String = sqlx::query_scalar(
        "UPDATE users SET phone = '012-345 6789' WHERE email = 'member@example.org' RETURNING phone_norm",
    )
    .fetch_one(&st.db)
    .await
    .unwrap();
    assert_eq!(norm_phone, "60123456789");
}

#[tokio::test]
async fn workflow_matrix_history_trips_and_temporal_fares() {
    let (app, st) = setup().await;
    let admin = login(&st, "admin@example.org").await;
    let member = login(&st, "member@example.org").await;
    let driver = login(&st, "driver@example.org").await;

    // 1. Workflow transitions catalog
    let wf = call(
        &app,
        Method::GET,
        "/api/admin/workflow/transitions?workflow=ride",
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(wf.status, StatusCode::OK, "{}", wf.json);
    assert!(!wf.json["transitions"].as_array().unwrap().is_empty());

    // 2. Walk a ride through pending_driver -> pending_passenger -> pending_approval -> confirmed -> in_progress -> completed
    let area_a: i64 = sqlx::query_scalar("SELECT id FROM areas WHERE name = 'UT'")
        .fetch_one(&st.db)
        .await
        .unwrap();
    let area_b: i64 = sqlx::query_scalar("SELECT id FROM areas WHERE name = 'KK'")
        .fetch_one(&st.db)
        .await
        .unwrap();

    // Set effective-dated fares across two dates
    let f1 = call(
        &app,
        Method::PUT,
        "/api/admin/settings/fares",
        Some(&admin),
        Some(json!({
            "area_a_id": area_a,
            "area_b_id": area_b,
            "amount_cents": 1200,
            "effective_from": "2026-01-01"
        })),
    )
    .await;
    assert_eq!(f1.status, StatusCode::OK, "{}", f1.json);

    let f2 = call(
        &app,
        Method::PUT,
        "/api/admin/settings/fares",
        Some(&admin),
        Some(json!({
            "area_a_id": area_a,
            "area_b_id": area_b,
            "amount_cents": 1500,
            "effective_from": "2026-06-01"
        })),
    )
    .await;
    assert_eq!(f2.status, StatusCode::OK, "{}", f2.json);

    let fhist = call(
        &app,
        Method::GET,
        &format!("/api/admin/settings/fares/history?area_a_id={area_a}&area_b_id={area_b}"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(fhist.status, StatusCode::OK, "{}", fhist.json);
    let hist_arr = fhist.json["history"].as_array().unwrap();
    assert_eq!(hist_arr.len(), 2, "{}", fhist.json);
    assert_eq!(hist_arr[0]["amount_cents"], 1500);
    assert_eq!(hist_arr[0]["is_current"], true);
    assert_eq!(hist_arr[1]["amount_cents"], 1200);
    assert_eq!(hist_arr[1]["effective_to"], "2026-06-01");

    // fare_for_date returns historical vs current price
    let old_fare =
        grace_ride::routes::admin::fares::fare_for_date(&st.db, area_a, area_b, "2026-03-15")
            .await
            .unwrap();
    let new_fare =
        grace_ride::routes::admin::fares::fare_for_date(&st.db, area_a, area_b, "2026-07-01")
            .await
            .unwrap();
    assert_eq!(old_fare, Some(1200));
    assert_eq!(new_fare, Some(1500));

    // PG 18 WITHOUT OVERLAPS rejects overlapping daterange insert directly in SQL
    let lo = area_a.min(area_b);
    let hi = area_a.max(area_b);
    let overlap_err = sqlx::query(
        "INSERT INTO area_fare_history (area_a_id, area_b_id, valid_period, amount_cents)
         VALUES ($1, $2, '[2026-02-01,2026-04-01)'::daterange, 999)",
    )
    .bind(lo)
    .bind(hi)
    .execute(&st.db)
    .await;
    assert!(
        overlap_err.is_err(),
        "WITHOUT OVERLAPS must reject overlapping fare ranges"
    );

    // Ride lifecycle + trips summary + entity_status_history
    let create_ride = call(
        &app,
        Method::POST,
        "/api/rides",
        Some(&member),
        Some(json!({
            "pickup_at": tomorrow("09:00"),
            "pickup_area_id": area_a,
            "pickup_address": "1 Jalan UT",
            "destination": "Church",
            "seats": 1
        })),
    )
    .await;
    assert_eq!(create_ride.status, StatusCode::OK, "{}", create_ride.json);
    let ride_id = create_ride.json["id"].as_i64().unwrap();

    assert_eq!(
        call(
            &app,
            Method::POST,
            &format!("/api/rides/{ride_id}/claim"),
            Some(&driver),
            None,
        )
        .await
        .status,
        StatusCode::OK
    );
    assert_eq!(
        call(
            &app,
            Method::POST,
            &format!("/api/rides/{ride_id}/respond"),
            Some(&member),
            Some(json!({ "accept": true })),
        )
        .await
        .status,
        StatusCode::OK
    );
    assert_eq!(
        call(
            &app,
            Method::POST,
            &format!("/api/rides/{ride_id}/approve"),
            Some(&admin),
            None,
        )
        .await
        .status,
        StatusCode::OK
    );
    assert_eq!(
        call(
            &app,
            Method::POST,
            &format!("/api/rides/{ride_id}/start"),
            Some(&driver),
            None,
        )
        .await
        .status,
        StatusCode::OK
    );

    let trip_id: i64 = sqlx::query_scalar("SELECT trip_id FROM rides WHERE id = $1")
        .bind(ride_id)
        .fetch_one(&st.db)
        .await
        .unwrap();
    let trip_in_prog = call(
        &app,
        Method::GET,
        &format!("/api/trips/{trip_id}"),
        Some(&member),
        None,
    )
    .await;
    assert_eq!(trip_in_prog.status, StatusCode::OK, "{}", trip_in_prog.json);
    assert_eq!(trip_in_prog.json["status"], "in_progress");
    assert!(trip_in_prog.json["started_at"].as_str().is_some());

    assert_eq!(
        call(
            &app,
            Method::POST,
            &format!("/api/rides/{ride_id}/complete"),
            Some(&driver),
            None,
        )
        .await
        .status,
        StatusCode::OK
    );

    let trip_done = call(
        &app,
        Method::GET,
        &format!("/api/trips/{trip_id}"),
        Some(&driver),
        None,
    )
    .await;
    assert_eq!(trip_done.json["status"], "completed");
    assert!(trip_done.json["completed_at"].as_str().is_some());

    // Illegal transition completed -> pending_driver blocked by wf_guard_transition trigger
    let illegal = sqlx::query("UPDATE rides SET status = 'pending_driver' WHERE id = $1")
        .bind(ride_id)
        .execute(&st.db)
        .await;
    assert!(
        illegal.is_err(),
        "wf_guard_transition must reject completed -> pending_driver"
    );

    // entity_status_history recorded full ride lifecycle
    let history = call(
        &app,
        Method::GET,
        &format!("/api/admin/workflow/history/ride/{ride_id}"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(history.status, StatusCode::OK, "{}", history.json);
    let statuses: Vec<&str> = history.json["history"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| h["to_status"].as_str().unwrap())
        .collect();
    assert_eq!(
        statuses,
        vec![
            "completed",
            "in_progress",
            "confirmed",
            "pending_approval",
            "pending_passenger",
            "pending_driver"
        ]
    );
}

#[tokio::test]
async fn pg_listener_reloads_codes_and_publishes_sse_on_db_change() {
    let (_app, st) = setup().await;
    let initial_ver = st.codes.snapshot().await.version;
    let mut rx = st.events.subscribe_codes();

    let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let handle = grace_ride::pg_listener::spawn_config_listener(
        st.db.clone(),
        st.codes.clone(),
        st.events.clone(),
        shutdown_rx,
    );

    // Give PgListener a brief moment to connect and LISTEN.
    tokio::time::sleep(Duration::from_millis(250)).await;

    sqlx::query(
        "INSERT INTO code_items (group_key, code, label_en, label_zh)
         VALUES ('event_kind', 'picnic', 'Church Picnic', '教会野餐')
         ON CONFLICT (group_key, code) DO NOTHING",
    )
    .execute(&st.db)
    .await
    .unwrap();

    let new_etag = tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            let etag = rx.recv().await.expect("codes broadcast recv");
            if st.codes.is_active_code("event_kind", "picnic").await {
                break etag;
            }
        }
    })
    .await
    .expect("timed out waiting for pg_notify SSE broadcast");
    assert!(!new_etag.is_empty());
    assert!(st.codes.snapshot().await.version > initial_ver);
    assert!(st.codes.is_active_code("event_kind", "picnic").await);

    let _ = shutdown_tx.send(true);
    let _ = tokio::time::timeout(Duration::from_secs(2), handle).await;
}
