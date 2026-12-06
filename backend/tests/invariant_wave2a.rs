//! Wave 2A regression tests proving all critical/high Auth, RBAC, Session,
//! Workflow/Lease, and Capability Isolation counterexamples stay closed.

mod common;

use axum::{
    body::Body,
    http::{header, Method, Request, StatusCode},
    routing::get,
    Json, Router,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use common::{call, call_raw, login, setup, tomorrow, valid_png_bytes, ORIGIN};
use grace_ride::auth::SESSION_COOKIE;
use http_body_util::BodyExt;
use ring::{
    rand::SystemRandom,
    signature::{RsaKeyPair, RSA_PKCS1_SHA256},
};
use serde_json::{json, Value};
use tokio::net::TcpListener;
use tower::ServiceExt;
use webauthn_authenticator_rs::{
    prelude::{Url, WebauthnAuthenticator},
    softpasskey::SoftPasskey,
};

async fn id_of(st: &grace_ride::state::AppState, email: &str) -> i64 {
    sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
        .bind(email)
        .fetch_one(&st.db)
        .await
        .unwrap()
}

fn cookie_named(res: &common::Res, names: &[&str]) -> Option<String> {
    res.headers
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .find_map(|raw| {
            let pair = raw.split(';').next()?.trim();
            if names.iter().any(|n| pair.starts_with(&format!("{n}="))) && !pair.ends_with('=') {
                Some(pair.to_string())
            } else {
                None
            }
        })
}

#[tokio::test]
async fn sole_superadmin_cannot_erasure_deactivate_when_only_traffic_head_remains() {
    let (app, st) = setup().await;
    let super_id = id_of(&st, "superadmin@example.org").await;
    let head_id = id_of(&st, "traffichead@example.org").await;
    let super_ck = login(&st, "superadmin@example.org").await;

    // Leave only superadmin and traffichead (who holds AdminMembers.Update but NOT superadmin/AdminRoles.Update).
    sqlx::query("UPDATE users SET status = 'disabled' WHERE id <> $1 AND id <> $2")
        .bind(super_id)
        .bind(head_id)
        .execute(&st.db)
        .await
        .unwrap();

    let res = call(
        &app,
        Method::POST,
        "/api/me/erasure-request",
        Some(&super_ck),
        Some(json!({ "reason": "Test", "deactivate_now": true })),
    )
    .await;
    assert_eq!(res.status, StatusCode::CONFLICT, "{}", res.json);
    assert_eq!(res.json["code"], "LAST_ACTIVE_ADMIN");
}

#[tokio::test]
async fn passkey_reset_blocks_72h_single_admin_promotion_via_members_and_roles() {
    let (app, st) = setup().await;
    let admin_ck = login(&st, "admin@example.org").await;
    let super_ck = login(&st, "superadmin@example.org").await;
    let member_id = id_of(&st, "member@example.org").await;

    // Give member a custom unprivileged role too so we can test role-escalation bypass.
    let role_create = call(
        &app,
        Method::POST,
        "/api/admin/roles",
        Some(&super_ck),
        Some(json!({
            "name": "Greeter",
            "permissions": ["events.view"]
        })),
    )
    .await;
    assert_eq!(role_create.status, StatusCode::OK, "{}", role_create.json);
    let custom_key = role_create.json["key"]
        .as_str()
        .expect("role key")
        .to_string();

    let assign_custom = call(
        &app,
        Method::PUT,
        &format!("/api/admin/users/{member_id}"),
        Some(&super_ck),
        Some(json!({
            "roles": ["member", custom_key],
            "status": "active",
            "president_acknowledged": true
        })),
    )
    .await;
    assert_eq!(
        assign_custom.status,
        StatusCode::OK,
        "{}",
        assign_custom.json
    );

    // Admin issues a passkey reset link for member (unprivileged => single approver).
    let issue = call(
        &app,
        Method::POST,
        &format!("/api/admin/users/{member_id}/passkey-reset"),
        Some(&admin_ck),
        Some(json!({})),
    )
    .await;
    assert_eq!(issue.status, StatusCode::OK, "{}", issue.json);
    let token = issue.json["url"]
        .as_str()
        .unwrap()
        .split_once('#')
        .unwrap()
        .1
        .to_string();

    // Complete passkey reset enrollment (deletes passkey_resets row, records passkey_reset_history).
    let start = call(
        &app,
        Method::POST,
        "/api/auth/passkey/reset/start",
        None,
        Some(json!({ "token": token })),
    )
    .await;
    assert_eq!(start.status, StatusCode::OK, "{}", start.json);
    let origin = Url::parse(ORIGIN).unwrap();
    let credential = SoftPasskey::new(true)
        .do_registration(
            origin,
            serde_json::from_value(start.json["options"].clone()).unwrap(),
        )
        .unwrap();
    let finish = call(
        &app,
        Method::POST,
        "/api/auth/passkey/reset/finish",
        None,
        Some(json!({
            "challenge_id": start.json["challenge_id"],
            "token": token,
            "credential": credential
        })),
    )
    .await;
    assert_eq!(finish.status, StatusCode::OK, "{}", finish.json);

    let hist_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM passkey_reset_history WHERE user_id = $1")
            .bind(member_id)
            .fetch_one(&st.db)
            .await
            .unwrap();
    assert_eq!(hist_count, 1);

    // 1. Direct promotion via PUT /admin/users/{id} by the same admin must be blocked for 72h.
    let promo_user = call(
        &app,
        Method::PUT,
        &format!("/api/admin/users/{member_id}"),
        Some(&admin_ck),
        Some(json!({
            "roles": ["member", "transport"],
            "status": "active"
        })),
    )
    .await;
    assert_eq!(
        promo_user.status,
        StatusCode::FORBIDDEN,
        "{}",
        promo_user.json
    );

    // 2. Indirect promotion via upgrading `custom_greeter` with privileged permissions must also be blocked.
    let promo_role = call(
        &app,
        Method::PUT,
        &format!("/api/admin/roles/{custom_key}"),
        Some(&admin_ck),
        Some(json!({
            "name": "Greeter",
            "permissions": ["events.view", "admin_rides.view"]
        })),
    )
    .await;
    assert_eq!(
        promo_role.status,
        StatusCode::FORBIDDEN,
        "{}",
        promo_role.json
    );
}

#[tokio::test]
async fn stale_first_approver_cannot_complete_dual_recovery() {
    let (app, st) = setup().await;
    let vp_ck = login(&st, "vicepresident@example.org").await;
    let admin_ck = login(&st, "admin@example.org").await;
    let super_ck = login(&st, "superadmin@example.org").await;

    let req_res = call(
        &app,
        Method::POST,
        "/api/auth/recovery-request",
        None,
        Some(json!({ "email": "traffichead@example.org", "reason": "Lost phone" })),
    )
    .await;
    assert_eq!(req_res.status, StatusCode::OK, "{}", req_res.json);
    let rec_id: i64 = sqlx::query_scalar(
        "SELECT id FROM recovery_requests WHERE email = 'traffichead@example.org' ORDER BY id DESC LIMIT 1",
    )
    .fetch_one(&st.db)
    .await
    .unwrap();

    // First approver flags request -> awaiting_second.
    let first = call(
        &app,
        Method::POST,
        &format!("/api/admin/recovery/{rec_id}/approve"),
        Some(&vp_ck),
        Some(json!({})),
    )
    .await;
    assert_eq!(first.status, StatusCode::OK, "{}", first.json);
    assert_eq!(first.json["awaiting_second"], true);

    // First approver loses eligibility (disabled) before second approval arrives.
    sqlx::query("UPDATE users SET status = 'disabled' WHERE email = 'vicepresident@example.org'")
        .execute(&st.db)
        .await
        .unwrap();

    // Second admin acts -> stale first approver is replaced; must remain awaiting_second (no link issued yet).
    let second = call(
        &app,
        Method::POST,
        &format!("/api/admin/recovery/{rec_id}/approve"),
        Some(&admin_ck),
        Some(json!({})),
    )
    .await;
    assert_eq!(second.status, StatusCode::OK, "{}", second.json);
    assert_eq!(second.json["awaiting_second"], true);
    assert!(second.json.get("url").is_none());

    // A fresh active second admin now completes dual approval.
    let third = call(
        &app,
        Method::POST,
        &format!("/api/admin/recovery/{rec_id}/approve"),
        Some(&super_ck),
        Some(json!({})),
    )
    .await;
    assert_eq!(third.status, StatusCode::OK, "{}", third.json);
    assert!(third.json["url"].as_str().is_some());
}

#[tokio::test]
async fn deleting_last_passkey_downgrades_mfa_ok_and_idle_privileged_session_cannot_bypass_lock() {
    let (app, st) = setup().await;
    let admin_id = id_of(&st, "admin@example.org").await;
    let admin_ck = login(&st, "admin@example.org").await;

    // Enroll a passkey for admin@example.org.
    let reg_start = call(
        &app,
        Method::POST,
        "/api/auth/passkey/register/start",
        Some(&admin_ck),
        Some(json!({})),
    )
    .await;
    assert_eq!(reg_start.status, StatusCode::OK, "{}", reg_start.json);
    let cred = SoftPasskey::new(true)
        .do_registration(
            Url::parse(ORIGIN).unwrap(),
            serde_json::from_value(reg_start.json["options"].clone()).unwrap(),
        )
        .unwrap();
    let reg_finish = call(
        &app,
        Method::POST,
        "/api/auth/passkey/register/finish",
        Some(&admin_ck),
        Some(json!({
            "challenge_id": reg_start.json["challenge_id"],
            "credential": cred,
            "label": "Admin YubiKey"
        })),
    )
    .await;
    assert_eq!(reg_finish.status, StatusCode::OK, "{}", reg_finish.json);
    let mfa_ck = common::cookie_from(&reg_finish).expect("rotated session after passkey register");
    let pk_id: i64 = sqlx::query_scalar("SELECT id FROM passkeys WHERE user_id = $1 LIMIT 1")
        .bind(admin_id)
        .fetch_one(&st.db)
        .await
        .unwrap();

    // Ensure session has recent auth stamp and delete the sole passkey (password exists, totp_enabled=0).
    let del = call(
        &app,
        Method::DELETE,
        &format!("/api/auth/passkeys/{pk_id}"),
        Some(&mfa_ck),
        None,
    )
    .await;
    assert_eq!(del.status, StatusCode::OK, "{}", del.json);

    let mfa_ok: i64 = sqlx::query_scalar("SELECT MAX(mfa_ok) FROM sessions WHERE user_id = $1")
        .bind(admin_id)
        .fetch_one(&st.db)
        .await
        .unwrap();
    assert_eq!(
        mfa_ok, 0,
        "mfa_ok must drop to 0 when sole strong factor is deleted"
    );

    // In a non-dev environment without passkey/biometric/TOTP, an idle privileged session
    // past 60m must be terminated (fail closed -> 401), never allowed to continue unlocked.
    let dir = std::env::temp_dir().join(format!("gr-prod-test-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let prod_cfg = grace_ride::state::Config {
        dev_mode: false,
        database_url: common::fresh_db().await,
        upload_dir: dir.join("uploads"),
        static_dir: None,
        public_url: "https://graceride.example.org".into(),
        bind: "127.0.0.1:0".into(),
        max_live_drivers: 10,
        trust_proxy: false,
        chat_retention_days: 180,
        audit_retention_days: 730,
        session_timeout_mins: 15,
        json_logs: false,
        routing: Default::default(),
        db: grace_ride::state::DbConfig {
            max_connections: 5,
            acquire_timeout_secs: 60,
            ..Default::default()
        },
        housekeeping_interval_mins: 60,
        notification_retention_days: 90,
        turnstile: Default::default(),
        google_oauth: Default::default(),
        android_cert_sha256_fingerprints: Vec::new(),
        ios_app_ids: Vec::new(),
        require_biometric_attestation: false,
    };
    let prod_st = grace_ride::init(prod_cfg).await.unwrap();
    // Seed a privileged active user with password_hash only (0 passkeys, 0 biometrics, totp_enabled=0).
    let priv_uid: i64 = sqlx::query_scalar(
        "INSERT INTO users (name, email, phone, roles, status, password_hash, webauthn_uuid, terms_accepted_at, auto_lock_mins)
         VALUES ('Prod Admin', 'prodadmin@example.org', '012-900 1122', 'admin', 'active', 'hash', 'uuid-pa', '2026-01-01T00:00:00', 0)
         RETURNING id",
    )
    .fetch_one(&prod_st.db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO member_roles (user_id, role_key) VALUES ($1, 'admin') ON CONFLICT DO NOTHING",
    )
    .bind(priv_uid)
    .execute(&prod_st.db)
    .await
    .unwrap();
    let idle_ck = login(&prod_st, "prodadmin@example.org").await;
    sqlx::query("UPDATE sessions SET last_seen_at = $1 WHERE user_id = $2")
        .bind(grace_ride::util::minutes_ago(61))
        .bind(priv_uid)
        .execute(&prod_st.db)
        .await
        .unwrap();
    let prod_app = grace_ride::router(prod_st.clone());
    let https_cookie = idle_ck.replacen("gr_session=", "__Host-gr_session=", 1);
    let req = Request::builder()
        .method(Method::GET)
        .uri("/api/rides")
        .header(header::COOKIE, &https_cookie)
        .header(header::ORIGIN, "https://graceride.example.org")
        .body(Body::empty())
        .unwrap();
    let resp = prod_app.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
    let sess_left: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sessions WHERE user_id = $1")
        .bind(priv_uid)
        .fetch_one(&prod_st.db)
        .await
        .unwrap();
    assert_eq!(sess_left, 0);
}

#[tokio::test]
async fn return_draft_enforces_pending_approval_and_lease_lock_and_save_plan_no_hijack() {
    let (app, st) = setup().await;
    let tmember_id: i64 = sqlx::query_scalar(
        "INSERT INTO users (name, email, phone, roles, status, password_hash, webauthn_uuid, terms_accepted_at)
         VALUES ('Traffic Ed', 'ted2a@example.org', '012-401 0099', 'traffic_member', 'active', 'hash', 'uuid-ted2a', '2026-01-01T00:00:00')
         RETURNING id",
    )
    .fetch_one(&st.db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO member_roles (user_id, role_key) VALUES ($1, 'traffic_member') ON CONFLICT DO NOTHING",
    )
    .bind(tmember_id)
    .execute(&st.db)
    .await
    .unwrap();
    let ted = login(&st, "ted2a@example.org").await;
    let lead = login(&st, "traffichead@example.org").await;
    let driver = id_of(&st, "driver@example.org").await;
    let passenger = id_of(&st, "member@example.org").await;
    let area: i64 = sqlx::query_scalar("SELECT id FROM areas ORDER BY id LIMIT 1")
        .fetch_one(&st.db)
        .await
        .unwrap();
    let ev: i64 = sqlx::query_scalar(
        "INSERT INTO events (title, starts_at, location, created_by)
         VALUES ('Draft Guard', $1, 'Hall', $2) RETURNING id",
    )
    .bind(tomorrow("19:00"))
    .bind(id_of(&st, "transport@example.org").await)
    .fetch_one(&st.db)
    .await
    .unwrap();
    let ride: i64 = sqlx::query_scalar(
        "INSERT INTO rides (passenger_id, event_id, pickup_at, pickup_area_id, pickup_address, destination, seats)
         VALUES ($1, $2, $3, $4, '10 Jalan A', 'Hall', 1) RETURNING id",
    )
    .bind(passenger)
    .bind(ev)
    .bind(tomorrow("18:30"))
    .bind(area)
    .fetch_one(&st.db)
    .await
    .unwrap();

    // Save a draft (status = 'draft') and lock it as traffic_member.
    let draft_res = call(
        &app,
        Method::POST,
        &format!("/api/admin/events/{ev}/plan/draft"),
        Some(&ted),
        Some(json!({
            "assignments": [{ "ride_id": ride, "driver_id": driver }],
            "visitors": [{ "name": "Staged Guest", "phone": "012-777 8899", "pickup_area_id": area, "driver_id": driver }]
        })),
    )
    .await;
    assert_eq!(draft_res.status, StatusCode::OK, "{}", draft_res.json);
    let did = draft_res.json["draft"]["id"].as_i64().unwrap();

    // Return while in 'draft' status must fail with 409 Conflict.
    let ret_draft = call(
        &app,
        Method::POST,
        &format!("/api/admin/events/{ev}/plan/return"),
        Some(&lead),
        Some(json!({ "draft_id": did, "notes": "Cannot return unsubmitted draft" })),
    )
    .await;
    assert_eq!(ret_draft.status, StatusCode::CONFLICT, "{}", ret_draft.json);

    // Direct SQL invalid transition ('draft' -> 'returned') must also fail in Postgres trigger.
    let bad_sql = sqlx::query("UPDATE event_plan_drafts SET status = 'returned' WHERE id = $1")
        .bind(did)
        .execute(&st.db)
        .await;
    assert!(bad_sql.is_err(), "DB trigger must reject draft -> returned");

    // Submit draft, lock by editor (`ted` grabs lock -> simulates concurrent edit lease), verify return respects lock.
    let sub = call(
        &app,
        Method::POST,
        &format!("/api/admin/events/{ev}/plan/request-approval"),
        Some(&ted),
        Some(json!({ "draft_id": did })),
    )
    .await;
    assert_eq!(sub.status, StatusCode::OK, "{}", sub.json);

    // Ad-hoc POST /plan by traffic lead with empty/non-matching changes must NOT hijack the pending draft or create its visitors.
    let adhoc = call(
        &app,
        Method::POST,
        &format!("/api/admin/events/{ev}/plan"),
        Some(&lead),
        Some(json!({ "changes": [] })),
    )
    .await;
    assert_eq!(adhoc.status, StatusCode::OK, "{}", adhoc.json);
    let draft_status: String =
        sqlx::query_scalar("SELECT status FROM event_plan_drafts WHERE id = $1")
            .bind(did)
            .fetch_one(&st.db)
            .await
            .unwrap();
    assert_eq!(draft_status, "pending_approval");
    let vis_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM plan_visitors WHERE event_id = $1")
            .bind(ev)
            .fetch_one(&st.db)
            .await
            .unwrap();
    assert_eq!(vis_count, 0);

    // Simulate active lease held by `ted`, then verify `return_draft` returns 423 Locked.
    sqlx::query("UPDATE event_plan_drafts SET locked_by = $1, lock_expires_at = $2 WHERE id = $3")
        .bind(tmember_id)
        .bind(grace_ride::util::in_minutes(10))
        .bind(did)
        .execute(&st.db)
        .await
        .unwrap();
    let ret_locked = call(
        &app,
        Method::POST,
        &format!("/api/admin/events/{ev}/plan/return"),
        Some(&lead),
        Some(json!({ "draft_id": did, "notes": "Locked by another editor" })),
    )
    .await;
    assert_eq!(ret_locked.status, StatusCode::LOCKED, "{}", ret_locked.json);

    // Same lease lock check on single-ride change draft return.
    let rd = call(
        &app,
        Method::POST,
        &format!("/api/rides/{ride}/drafts"),
        Some(&ted),
        Some(json!({ "action": "reassign", "driver_id": driver, "reason": "shift" })),
    )
    .await;
    assert_eq!(rd.status, StatusCode::OK, "{}", rd.json);
    let rdid = rd.json["draft"]["id"].as_i64().unwrap();
    let rd_ret_draft = call(
        &app,
        Method::POST,
        &format!("/api/rides/{ride}/drafts/{rdid}/return"),
        Some(&lead),
        Some(json!({ "notes": "not submitted" })),
    )
    .await;
    assert_eq!(
        rd_ret_draft.status,
        StatusCode::CONFLICT,
        "{}",
        rd_ret_draft.json
    );
    let rd_sub = call(
        &app,
        Method::POST,
        &format!("/api/rides/{ride}/drafts/{rdid}/request-approval"),
        Some(&ted),
        Some(json!({})),
    )
    .await;
    assert_eq!(rd_sub.status, StatusCode::OK, "{}", rd_sub.json);
    sqlx::query("UPDATE ride_change_drafts SET locked_by = $1, lock_expires_at = $2 WHERE id = $3")
        .bind(tmember_id)
        .bind(grace_ride::util::in_minutes(10))
        .bind(rdid)
        .execute(&st.db)
        .await
        .unwrap();
    let rd_ret_locked = call(
        &app,
        Method::POST,
        &format!("/api/rides/{ride}/drafts/{rdid}/return"),
        Some(&lead),
        Some(json!({ "notes": "locked" })),
    )
    .await;
    assert_eq!(
        rd_ret_locked.status,
        StatusCode::LOCKED,
        "{}",
        rd_ret_locked.json
    );
}

#[tokio::test]
async fn finance_paid_proof_hidden_from_non_finance_reviewer_and_custom_role_trip_scoped() {
    let (app, st) = setup().await;
    let super_ck = login(&st, "superadmin@example.org").await;
    let transport_ck = login(&st, "transport@example.org").await;
    let finance_ck = login(&st, "finance@example.org").await;
    let driver_id = id_of(&st, "driver@example.org").await;
    let super_id = id_of(&st, "superadmin@example.org").await;

    // Upload PNG files via `/api/files` so FileStorage + files metadata match production.
    let driver_ck = login(&st, "driver@example.org").await;
    let png = valid_png_bytes(None);
    let upload_file = |cookie: &str, name: &str| {
        let router = app.clone();
        let ck = cookie.to_string();
        let bytes = png.clone();
        let fname = name.to_string();
        async move {
            let boundary = "XWave2ABoundary";
            let mut body = format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{fname}\"\r\nContent-Type: image/png\r\n\r\n"
            )
            .into_bytes();
            body.extend_from_slice(&bytes);
            body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
            let req = Request::builder()
                .method(Method::POST)
                .uri("/api/files")
                .header(header::COOKIE, ck)
                .header(header::ORIGIN, ORIGIN)
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={boundary}"),
                )
                .body(Body::from(body))
                .unwrap();
            let res = router.oneshot(req).await.unwrap();
            assert_eq!(res.status(), StatusCode::OK);
            let b = res.into_body().collect().await.unwrap().to_bytes();
            let v: Value = serde_json::from_slice(&b).unwrap();
            v["id"].as_i64().unwrap()
        }
    };
    let receipt_id = upload_file(&driver_ck, "receipt.png").await;
    let paid_proof_id = upload_file(&super_ck, "paid_proof.png").await;
    let area: i64 = sqlx::query_scalar("SELECT id FROM areas ORDER BY id LIMIT 1")
        .fetch_one(&st.db)
        .await
        .unwrap();
    let ev: i64 = sqlx::query_scalar(
        "INSERT INTO events (title, starts_at, location, created_by)
         VALUES ('Proof Ev', $1, 'Hall', $2) RETURNING id",
    )
    .bind(tomorrow("10:00"))
    .bind(super_id)
    .fetch_one(&st.db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO reimbursements (user_id, event_id, kind, amount_cents, receipt_file_id, paid_proof_file_id, status, reviewed_by, paid_by, destination_area_id, created_at)
         VALUES ($1, $2, 'mileage', 1200, $3, $4, 'paid', $5, $6, $7, $8)",
    )
    .bind(driver_id)
    .bind(ev)
    .bind(receipt_id)
    .bind(paid_proof_id)
    .bind(id_of(&st, "transport@example.org").await)
    .bind(id_of(&st, "finance@example.org").await)
    .bind(area)
    .bind(grace_ride::util::now())
    .execute(&st.db)
    .await
    .unwrap();

    // `transport` has AdminReimbReview.View but NOT AdminReimbPay.View -> receipt OK, paid_proof 403!
    let (st_rec, _, _) = call_raw(
        &app,
        Method::GET,
        &format!("/api/files/{receipt_id}"),
        Some(&transport_ck),
    )
    .await;
    assert_eq!(st_rec, StatusCode::OK);
    let (st_proof_tr, _, _) = call_raw(
        &app,
        Method::GET,
        &format!("/api/files/{paid_proof_id}"),
        Some(&transport_ck),
    )
    .await;
    assert_eq!(st_proof_tr, StatusCode::FORBIDDEN);
    // `finance` has AdminReimbPay.View -> paid_proof OK!
    let (st_proof_fin, _, _) = call_raw(
        &app,
        Method::GET,
        &format!("/api/files/{paid_proof_id}"),
        Some(&finance_ck),
    )
    .await;
    assert_eq!(st_proof_fin, StatusCode::OK);

    // Custom role with ONLY `admin_rides.view` (no `admin_dashboard.view`) is NOT global -> cannot view another user's trip.
    let role_res = call(
        &app,
        Method::POST,
        "/api/admin/roles",
        Some(&super_ck),
        Some(json!({
            "name": "Scoped Viewer",
            "permissions": ["admin_rides.view"]
        })),
    )
    .await;
    assert_eq!(role_res.status, StatusCode::OK, "{}", role_res.json);
    let scoped_key = role_res.json["key"].as_str().expect("role key").to_string();
    let sophie_id = id_of(&st, "sophie@example.org").await;
    call(
        &app,
        Method::PUT,
        &format!("/api/admin/users/{sophie_id}"),
        Some(&super_ck),
        Some(json!({ "roles": ["member", scoped_key], "status": "active" })),
    )
    .await;
    let sophie_ck = login(&st, "sophie@example.org").await;
    let tid = 9101i64;
    sqlx::query(
        "INSERT INTO trips (id, driver_id, event_id, leg, status, created_at, updated_at)
         VALUES ($1, $2, $3, 'outbound', 'planned', $4, $4)",
    )
    .bind(tid)
    .bind(driver_id)
    .bind(ev)
    .bind(grace_ride::util::now())
    .execute(&st.db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO rides (passenger_id, driver_id, trip_id, event_id, pickup_at, pickup_area_id, pickup_address, destination, seats, status)
         VALUES ($1, $2, $3, $4, $5, $6, 'Addr', 'Hall', 1, 'confirmed')",
    )
    .bind(id_of(&st, "member@example.org").await)
    .bind(driver_id)
    .bind(tid)
    .bind(ev)
    .bind(tomorrow("09:30"))
    .bind(area)
    .execute(&st.db)
    .await
    .unwrap();

    let trip_res = call(
        &app,
        Method::GET,
        &format!("/api/trips/{tid}"),
        Some(&sophie_ck),
        None,
    )
    .await;
    assert_eq!(trip_res.status, StatusCode::FORBIDDEN, "{}", trip_res.json);
}

#[tokio::test]
async fn empty_trip_summary_resets_and_self_drive_check_enforced() {
    let (_app, st) = setup().await;
    let driver_id = id_of(&st, "driver@example.org").await;
    let member_id = id_of(&st, "member@example.org").await;
    let area: i64 = sqlx::query_scalar("SELECT id FROM areas ORDER BY id LIMIT 1")
        .fetch_one(&st.db)
        .await
        .unwrap();
    let ev: i64 = sqlx::query_scalar(
        "INSERT INTO events (title, starts_at, location, created_by)
         VALUES ('Trip Sync Ev', $1, 'Hall', $2) RETURNING id",
    )
    .bind(tomorrow("11:00"))
    .bind(id_of(&st, "admin@example.org").await)
    .fetch_one(&st.db)
    .await
    .unwrap();
    let tid = 9201i64;
    sqlx::query(
        "INSERT INTO trips (id, driver_id, event_id, leg, status, created_at, updated_at)
         VALUES ($1, $2, $3, 'outbound', 'planned', $4, $4)",
    )
    .bind(tid)
    .bind(driver_id)
    .bind(ev)
    .bind(grace_ride::util::now())
    .execute(&st.db)
    .await
    .unwrap();
    let rid: i64 = sqlx::query_scalar(
        "INSERT INTO rides (passenger_id, driver_id, trip_id, event_id, pickup_at, pickup_area_id, pickup_address, destination, seats, status)
         VALUES ($1, $2, $3, $4, $5, $6, 'Addr', 'Hall', 1, 'confirmed') RETURNING id",
    )
    .bind(member_id)
    .bind(driver_id)
    .bind(tid)
    .bind(ev)
    .bind(tomorrow("10:30"))
    .bind(area)
    .fetch_one(&st.db)
    .await
    .unwrap();

    // 1. DB CHECK constraint forbids self-driving.
    let self_drive = sqlx::query("UPDATE rides SET driver_id = passenger_id WHERE id = $1")
        .bind(rid)
        .execute(&st.db)
        .await;
    assert!(
        self_drive.is_err(),
        "chk_rides_no_self_drive must reject driver_id = passenger_id"
    );

    // 2. Removing/deleting the last ride resets empty trip summary to cancelled with NULL driver/vehicle.
    sqlx::query("DELETE FROM rides WHERE id = $1")
        .bind(rid)
        .execute(&st.db)
        .await
        .unwrap();
    let (status, drv): (String, Option<i64>) =
        sqlx::query_as("SELECT status, driver_id FROM trips WHERE id = $1")
            .bind(tid)
            .fetch_one(&st.db)
            .await
            .unwrap();
    assert_eq!(status, "cancelled");
    assert_eq!(drv, None);
}

#[tokio::test]
async fn apple_native_totp_enabled_blocks_session_until_totp_complete() {
    let (app, st) = setup().await;
    let member_id = id_of(&st, "member@example.org").await;

    // Generate an ephemeral throwaway RSA-2048 PKCS#8 DER key using openssl CLI for signing a synthetic RS256 ID token.
    let key_out = std::process::Command::new("openssl")
        .args([
            "genpkey",
            "-algorithm",
            "RSA",
            "-pkeyopt",
            "rsa_keygen_bits:2048",
            "-outform",
            "DER",
        ])
        .output()
        .expect("openssl genpkey");
    assert!(
        key_out.status.success(),
        "openssl failed: {:?}",
        String::from_utf8_lossy(&key_out.stderr)
    );
    let key_pair = RsaKeyPair::from_der(&key_out.stdout).expect("RsaKeyPair");
    // Decode PKCS#1 RSAPublicKey DER (`SEQUENCE { INTEGER n, INTEGER e }`) for JWK `n` / `e`.
    fn read_der_tlv(buf: &[u8], expected_tag: u8) -> (&[u8], &[u8]) {
        assert_eq!(buf[0], expected_tag);
        let (len, hdr) = if buf[1] & 0x80 == 0 {
            (buf[1] as usize, 2usize)
        } else {
            let nbytes = (buf[1] & 0x7f) as usize;
            let mut l = 0usize;
            for &b in &buf[2..2 + nbytes] {
                l = (l << 8) | (b as usize);
            }
            (l, 2 + nbytes)
        };
        (&buf[hdr..hdr + len], &buf[hdr + len..])
    }
    let (seq_body, _) = read_der_tlv(key_pair.public().as_ref(), 0x30);
    let (n_raw, rest) = read_der_tlv(seq_body, 0x02);
    let (e_raw, _) = read_der_tlv(rest, 0x02);
    let n_bytes = n_raw.strip_prefix(&[0]).unwrap_or(n_raw);
    let e_bytes = e_raw.strip_prefix(&[0]).unwrap_or(e_raw);
    let n_b64 = URL_SAFE_NO_PAD.encode(n_bytes);
    let e_b64 = URL_SAFE_NO_PAD.encode(e_bytes);

    let jwks = json!({
        "keys": [{ "kty": "RSA", "kid": "apple-test-kid", "n": n_b64, "e": e_b64 }]
    });
    let jwks_router = Router::new().route(
        "/keys",
        get(move || {
            let doc = jwks.clone();
            async move { Json(doc) }
        }),
    );
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, jwks_router).await.unwrap();
    });

    std::env::set_var("APPLE_CLIENT_ID", "org.pjstatecm.graceride.test");
    std::env::set_var("APPLE_JWKS_URL", format!("http://{addr}/keys"));

    // Enable TOTP with an 8-char backup code on member@example.org.
    let backup = "ABCD-EFGH";
    let hashes =
        serde_json::to_string(&vec![hex::encode(grace_ride::util::sha256(b"ABCDEFGH"))]).unwrap();
    sqlx::query(
        "UPDATE users SET totp_enabled = 1, totp_secret = 'MFRGGZDF73DGXYP3', totp_backup_codes = $1 WHERE id = $2",
    )
    .bind(hashes)
    .bind(member_id)
    .execute(&st.db)
    .await
    .unwrap();

    // Sign valid Apple ID token with nonce.
    let raw_nonce = "apple-test-nonce-xyz";
    let hashed_nonce = hex::encode(grace_ride::util::sha256(raw_nonce.as_bytes()));
    let exp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
        + 3600;
    let h_b64 = URL_SAFE_NO_PAD.encode(br#"{"alg":"RS256","kid":"apple-test-kid"}"#);
    let payload = json!({
        "iss": "https://appleid.apple.com",
        "aud": "org.pjstatecm.graceride.test",
        "sub": "apple-sub-0001",
        "exp": exp,
        "email": "member@example.org",
        "email_verified": true,
        "nonce": hashed_nonce
    });
    let p_b64 = URL_SAFE_NO_PAD.encode(payload.to_string().as_bytes());
    let msg = format!("{h_b64}.{p_b64}");
    let mut sig = vec![0u8; key_pair.public().modulus_len()];
    let rng = SystemRandom::new();
    key_pair
        .sign(&RSA_PKCS1_SHA256, &rng, msg.as_bytes(), &mut sig)
        .unwrap();
    let jwt = format!("{msg}.{}", URL_SAFE_NO_PAD.encode(&sig));

    let apple_res = call(
        &app,
        Method::POST,
        "/api/auth/apple/native",
        None,
        Some(json!({ "id_token": jwt, "nonce": raw_nonce })),
    )
    .await;
    assert_eq!(apple_res.status, StatusCode::OK, "{}", apple_res.json);
    assert_eq!(apple_res.json["ok"], false);
    assert_eq!(apple_res.json["requires_totp"], true);
    // Must NEVER issue a live session cookie before TOTP is completed!
    assert!(
        cookie_named(&apple_res, &[SESSION_COOKIE, "__Host-gr_session"]).is_none(),
        "Apple TOTP-gated login must not mint session cookie"
    );
    let totp_ck = cookie_named(&apple_res, &["gr_google_totp", "__Host-gr_google_totp"])
        .expect("must issue ephemeral TOTP challenge cookie");

    // Verify completing TOTP mints the mfa_ok = 1 session cookie.
    let complete = call(
        &app,
        Method::POST,
        "/api/auth/google/totp/complete",
        Some(&totp_ck),
        Some(json!({ "code": backup })),
    )
    .await;
    assert_eq!(complete.status, StatusCode::OK, "{}", complete.json);
    assert_eq!(complete.json["ok"], true);
    let session_ck = common::cookie_from(&complete).expect("session minted only after TOTP verify");
    let me = call(&app, Method::GET, "/api/auth/me", Some(&session_ck), None).await;
    assert_eq!(me.status, StatusCode::OK, "{}", me.json);
    assert_eq!(me.json["email"], "member@example.org");
}
