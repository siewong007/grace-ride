mod common;

use axum::http::{Method, StatusCode};
use common::{call, call_exact, login, setup};
use serde_json::json;

async fn id_of(st: &grace_ride::state::AppState, email: &str) -> i64 {
    sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
        .bind(email)
        .fetch_one(&st.db)
        .await
        .unwrap()
}

#[tokio::test]
async fn terms_gate_blocks_protected_api_until_accepted_and_allows_bypass_paths() {
    let (app, st) = setup().await;
    let cookie = login(&st, "member@example.org").await;

    // 1. Null terms_accepted_at blocks regular API endpoints with 403 TERMS_REQUIRED.
    sqlx::query("UPDATE users SET terms_accepted_at = NULL WHERE email = 'member@example.org'")
        .execute(&st.db)
        .await
        .unwrap();

    for path in [
        "/api/rides",
        "/api/events",
        "/api/notifications",
        "/api/stream",
    ] {
        let res = call(&app, Method::GET, path, Some(&cookie), None).await;
        assert_eq!(res.status, StatusCode::FORBIDDEN, "{path}: {}", res.json);
        assert_eq!(res.json["code"], "TERMS_REQUIRED", "{path}: {}", res.json);
    }

    // Bypass paths remain accessible so the member can view status, export PDPA data, or accept/logout.
    let me = call(&app, Method::GET, "/api/auth/me", Some(&cookie), None).await;
    assert_eq!(me.status, StatusCode::OK, "{}", me.json);
    assert_eq!(me.json["terms_accepted"], json!(false));

    let export = call(&app, Method::GET, "/api/me/export", Some(&cookie), None).await;
    assert_eq!(export.status, StatusCode::OK, "{}", export.json);

    // 2. Older terms_version also blocks protected routes until re-accepted.
    sqlx::query(
        "UPDATE users SET terms_accepted_at = '2026-01-01T00:00:00', terms_version = 1
         WHERE email = 'member@example.org'",
    )
    .execute(&st.db)
    .await
    .unwrap();

    let rides_old = call(&app, Method::GET, "/api/rides", Some(&cookie), None).await;
    assert_eq!(
        rides_old.status,
        StatusCode::FORBIDDEN,
        "{}",
        rides_old.json
    );
    assert_eq!(rides_old.json["code"], "TERMS_REQUIRED");

    // 3. Accepting current terms immediately unlocks protected endpoints.
    let accept = call(
        &app,
        Method::POST,
        "/api/auth/terms",
        Some(&cookie),
        Some(json!({ "accepted": true })),
    )
    .await;
    assert_eq!(accept.status, StatusCode::OK, "{}", accept.json);

    let rides_ok = call(&app, Method::GET, "/api/rides", Some(&cookie), None).await;
    assert_eq!(rides_ok.status, StatusCode::OK, "{}", rides_ok.json);
}

#[tokio::test]
async fn pdpa_export_returns_user_data_redacts_secrets_and_rate_limits() {
    let (app, st) = setup().await;
    let cookie = login(&st, "member@example.org").await;
    let uid = id_of(&st, "member@example.org").await;
    let other_uid = id_of(&st, "driver@example.org").await;

    sqlx::query(
        "INSERT INTO saved_places (user_id, label, address, gate_notes, is_default)
         VALUES ($1, 'Home', '12 Jalan Test, PJ', 'Ring bell', 1)",
    )
    .bind(uid)
    .execute(&st.db)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO saved_places (user_id, label, address, gate_notes, is_default)
         VALUES ($1, 'Driver Secret Home', '999 Private Ave', 'Secret gate', 1)",
    )
    .bind(other_uid)
    .execute(&st.db)
    .await
    .unwrap();

    let r1 = call(&app, Method::GET, "/api/me/export", Some(&cookie), None).await;
    assert_eq!(r1.status, StatusCode::OK, "{}", r1.json);
    let disp = r1
        .headers
        .get("content-disposition")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(disp.contains("graceride-my-data.json"), "disp={disp}");
    assert_eq!(r1.json["profile"]["email"], "member@example.org");
    assert!(r1.json["profile"].get("password_hash").is_none());
    assert!(r1.json["profile"].get("totp_secret").is_none());
    assert!(r1.json["profile"].get("totp_backup_codes").is_none());

    let serialized = r1.json.to_string();
    assert!(serialized.contains("12 Jalan Test, PJ"));
    assert!(!serialized.contains("999 Private Ave"));

    let audit_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM audit_logs WHERE actor_id = $1 AND action = 'pdpa.export'",
    )
    .bind(uid)
    .fetch_one(&st.db)
    .await
    .unwrap();
    assert_eq!(audit_count, 1);

    // Rate limit: 3 exports/hour per member; 4th attempt returns 429.
    assert_eq!(
        call(&app, Method::GET, "/api/me/export", Some(&cookie), None)
            .await
            .status,
        StatusCode::OK
    );
    assert_eq!(
        call(&app, Method::GET, "/api/me/export", Some(&cookie), None)
            .await
            .status,
        StatusCode::OK
    );
    let r4 = call(&app, Method::GET, "/api/me/export", Some(&cookie), None).await;
    assert_eq!(r4.status, StatusCode::TOO_MANY_REQUESTS, "{}", r4.json);
}

#[tokio::test]
async fn configurable_retention_anonymises_disabled_users_and_scrubs_old_rides() {
    let (app, st) = setup().await;
    let super_ck = login(&st, "superadmin@example.org").await;
    let area_id: i64 = sqlx::query_scalar("SELECT id FROM areas ORDER BY id LIMIT 1")
        .fetch_one(&st.db)
        .await
        .unwrap();

    let old_ts = "2020-01-01T08:00:00";
    // Old disabled user eligible for anonymisation.
    let (old_disabled_uid,): (i64,) = sqlx::query_as(
        "INSERT INTO users (name, email, phone, status, webauthn_uuid, created_at)
         VALUES ('Old Disabled', 'olddisabled@example.org', '012-777 0001', 'disabled', 'uuid-old-dis', $1)
         RETURNING id",
    )
    .bind(old_ts)
    .fetch_one(&st.db)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO saved_places (user_id, label, address) VALUES ($1, 'Old Home', '88 Old Street')",
    )
    .bind(old_disabled_uid)
    .execute(&st.db)
    .await
    .unwrap();

    // Old disabled user WITH pending reimbursement — must NOT be anonymised.
    let (protected_uid,): (i64,) = sqlx::query_as(
        "INSERT INTO users (name, email, phone, status, webauthn_uuid, created_at)
         VALUES ('Protected Disabled', 'protected@example.org', '012-777 0002', 'disabled', 'uuid-prot-dis', $1)
         RETURNING id",
    )
    .bind(old_ts)
    .fetch_one(&st.db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO reimbursements (user_id, kind, amount_cents, description, status, created_at)
         VALUES ($1, 'grab', 1500, 'Pending claim', 'pending', $2)",
    )
    .bind(protected_uid)
    .bind(old_ts)
    .execute(&st.db)
    .await
    .unwrap();

    // Old completed ride whose pickup_address/destination/notes/rider_phone should be scrubbed.
    let (old_ride_id,): (i64,) = sqlx::query_as(
        "INSERT INTO rides (passenger_id, event_id, pickup_at, pickup_area_id, pickup_address, destination, notes, rider_phone, status, created_at, updated_at)
         VALUES ($1, NULL, $2, $3, '123 Secret Pickup Rd', 'Church Hall', 'Wait by gate', '012-888 9999', 'completed', $2, $2)
         RETURNING id",
    )
    .bind(old_disabled_uid)
    .bind(old_ts)
    .bind(area_id)
    .fetch_one(&st.db)
    .await
    .unwrap();

    // With retention = 0 (disabled default), housekeeping leaves records untouched.
    grace_ride::jobs::run_once(&st.db, &st.cfg).await.unwrap();
    let untouched_email: String = sqlx::query_scalar("SELECT email FROM users WHERE id = $1")
        .bind(old_disabled_uid)
        .fetch_one(&st.db)
        .await
        .unwrap();
    assert_eq!(untouched_email, "olddisabled@example.org");

    // Enable 90-day retention via system settings API.
    let upd = call(
        &app,
        Method::PUT,
        "/api/admin/settings/system",
        Some(&super_ck),
        Some(json!({
            "audit_retention_days": 730,
            "chat_retention_days": 180,
            "max_live_drivers": 10,
            "session_timeout_mins": 15,
            "inactive_account_retention_days": 90,
            "ride_history_retention_days": 90,
        })),
    )
    .await;
    assert_eq!(upd.status, StatusCode::OK, "{}", upd.json);

    let got = call(
        &app,
        Method::GET,
        "/api/admin/settings/system",
        Some(&super_ck),
        None,
    )
    .await;
    assert_eq!(got.json["inactive_account_retention_days"], 90);
    assert_eq!(got.json["ride_history_retention_days"], 90);

    // Run housekeeping with 90-day retention active.
    grace_ride::jobs::run_once(&st.db, &st.cfg).await.unwrap();

    let (anon_name, anon_email, anon_phone): (String, String, String) =
        sqlx::query_as("SELECT name, email, phone FROM users WHERE id = $1")
            .bind(old_disabled_uid)
            .fetch_one(&st.db)
            .await
            .unwrap();
    assert!(anon_name.starts_with("Deleted member #"));
    assert_eq!(
        anon_email,
        format!("deleted-{old_disabled_uid}@invalid.local")
    );
    assert_eq!(anon_phone, "");

    let saved_cnt: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM saved_places WHERE user_id = $1")
        .bind(old_disabled_uid)
        .fetch_one(&st.db)
        .await
        .unwrap();
    assert_eq!(saved_cnt, 0);

    // User with pending reimbursement was NOT anonymised.
    let prot_email: String = sqlx::query_scalar("SELECT email FROM users WHERE id = $1")
        .bind(protected_uid)
        .fetch_one(&st.db)
        .await
        .unwrap();
    assert_eq!(prot_email, "protected@example.org");

    // Old terminal ride addresses & notes scrubbed.
    let (pa, dest, notes, rphone): (String, String, String, String) = sqlx::query_as(
        "SELECT pickup_address, destination, notes, rider_phone FROM rides WHERE id = $1",
    )
    .bind(old_ride_id)
    .fetch_one(&st.db)
    .await
    .unwrap();
    assert_eq!(pa, "");
    assert_eq!(dest, "");
    assert_eq!(notes, "");
    assert_eq!(rphone, "");
}

#[tokio::test]
async fn unmatched_24h_dashboard_scoped_endpoint_and_idempotent_notifications() {
    let (app, st) = setup().await;
    let admin_ck = login(&st, "admin@example.org").await;
    let cell_ck = login(&st, "cellleader@example.org").await;
    let cell_id = id_of(&st, "cellleader@example.org").await;
    let admin_id = id_of(&st, "admin@example.org").await;
    let member_id = id_of(&st, "member@example.org").await;

    let area_id: i64 = sqlx::query_scalar("SELECT id FROM areas ORDER BY id LIMIT 1")
        .fetch_one(&st.db)
        .await
        .unwrap();
    let (gid_cell,): (i64,) = sqlx::query_as(
        "INSERT INTO groups (name, description, is_all) VALUES ('Alpha Cell', 'Test cell', 0) RETURNING id",
    )
    .fetch_one(&st.db)
    .await
    .unwrap();
    let (gid_other,): (i64,) = sqlx::query_as(
        "INSERT INTO groups (name, description, is_all) VALUES ('Beta Cell', 'Other cell', 0) RETURNING id",
    )
    .fetch_one(&st.db)
    .await
    .unwrap();

    let pickup_18h = grace_ride::util::in_hours(18);
    let (ev_cell,): (i64,) = sqlx::query_as(
        "INSERT INTO events (title, starts_at, location, status, created_by)
         VALUES ('Cell Prayer', $1, 'Room A', 'published', $2) RETURNING id",
    )
    .bind(&pickup_18h)
    .bind(cell_id)
    .fetch_one(&st.db)
    .await
    .unwrap();
    let (ev_admin,): (i64,) = sqlx::query_as(
        "INSERT INTO events (title, starts_at, location, status, created_by)
         VALUES ('General Event', $1, 'Hall', 'published', $2) RETURNING id",
    )
    .bind(&pickup_18h)
    .bind(admin_id)
    .fetch_one(&st.db)
    .await
    .unwrap();

    let (ride_cell,): (i64,) = sqlx::query_as(
        "INSERT INTO rides (passenger_id, event_id, pickup_at, pickup_area_id, status, as_group_id)
         VALUES ($1, $2, $3, $4, 'pending_driver', $5) RETURNING id",
    )
    .bind(member_id)
    .bind(ev_cell)
    .bind(&pickup_18h)
    .bind(area_id)
    .bind(gid_cell)
    .fetch_one(&st.db)
    .await
    .unwrap();

    let (_ride_other,): (i64,) = sqlx::query_as(
        "INSERT INTO rides (passenger_id, event_id, pickup_at, pickup_area_id, status, as_group_id)
         VALUES ($1, $2, $3, $4, 'pending_driver', $5) RETURNING id",
    )
    .bind(member_id)
    .bind(ev_admin)
    .bind(&pickup_18h)
    .bind(area_id)
    .bind(gid_other)
    .fetch_one(&st.db)
    .await
    .unwrap();

    // Dashboard shows both unmatched rides grouped by signup group.
    let dash = call_exact(
        &app,
        Method::GET,
        "/api/admin/dashboard",
        Some(&admin_ck),
        None,
        None,
    )
    .await;
    assert_eq!(dash.status, StatusCode::OK, "{}", dash.json);
    assert!(dash.json["unmatched_24h_total"].as_i64().unwrap() >= 2);
    let groups = dash.json["unmatched_24h_by_group"].as_array().unwrap();
    assert!(groups
        .iter()
        .any(|g| g["group_name"] == "Alpha Cell" && g["count"] == 1));
    assert!(groups
        .iter()
        .any(|g| g["group_name"] == "Beta Cell" && g["count"] == 1));

    // Cell leader sees only their own event's unmatched rides on /api/admin/traffic/unmatched-24h.
    let scoped = call_exact(
        &app,
        Method::GET,
        "/api/admin/traffic/unmatched-24h",
        Some(&cell_ck),
        None,
        None,
    )
    .await;
    assert_eq!(scoped.status, StatusCode::OK, "{}", scoped.json);
    assert_eq!(scoped.json["total"], 1);
    assert_eq!(scoped.json["by_group"][0]["group_name"], "Alpha Cell");

    // 24h job notifies staff + cell leader once (idempotent on second run).
    grace_ride::jobs::run_reminders(&st.db).await.unwrap();
    let c1: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM notifications WHERE entity_type = 'ride' AND entity_id = $1 AND event_type = 'unmatched_24h'",
    )
    .bind(ride_cell)
    .fetch_one(&st.db)
    .await
    .unwrap();
    assert!(c1 >= 1);

    grace_ride::jobs::run_reminders(&st.db).await.unwrap();
    let c2: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM notifications WHERE entity_type = 'ride' AND entity_id = $1 AND event_type = 'unmatched_24h'",
    )
    .bind(ride_cell)
    .fetch_one(&st.db)
    .await
    .unwrap();
    assert_eq!(c2, c1, "unmatched_24h notifications must be idempotent");
}

#[tokio::test]
async fn mobile_push_fcm_and_apns_signing_and_mock_delivery() {
    use axum::{extract::Path, routing::post, Router};
    use base64::{engine::general_purpose::STANDARD as B64_STD, Engine as _};
    use grace_ride::notifications::mobile_push::{
        send_apns, send_fcm, ApnsConfig, FcmConfig, MobilePushPayload,
    };
    use grace_ride::web_push::PushOutcome;
    use ring::signature::{EcdsaKeyPair, ECDSA_P256_SHA256_FIXED_SIGNING};
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };

    // Isolated nextest processes do not run common::setup(), so enable dev_mode for loopback mock delivery.
    grace_ride::util::set_dev_mode(true);

    // Runtime-generated disposable RSA-2048 PKCS#8 PEM for FCM test (never hardcoded).
    let rsa_out = std::process::Command::new("openssl")
        .args([
            "genpkey",
            "-algorithm",
            "RSA",
            "-pkeyopt",
            "rsa_keygen_bits:2048",
        ])
        .output()
        .expect("openssl genpkey");
    assert!(rsa_out.status.success(), "openssl failed");
    let rsa_pem = String::from_utf8(rsa_out.stdout).unwrap();

    // Runtime-generated disposable P-256 PKCS#8 PEM for APNs test.
    let rng = ring::rand::SystemRandom::new();
    let p256_pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &rng).unwrap();
    let pem_hdr = ["-----BEGIN ", "PRIVATE KEY-----"].concat();
    let pem_ftr = ["-----END ", "PRIVATE KEY-----"].concat();
    let p256_pem = format!(
        "{pem_hdr}\n{}\n{pem_ftr}\n",
        B64_STD.encode(p256_pkcs8.as_ref())
    );

    let sa_json = json!({
        "type": "service_account",
        "project_id": "grace-test",
        "private_key_id": "test-key-id",
        "private_key": rsa_pem,
        "client_email": "fcm-test@grace-test.iam.gserviceaccount.com",
        "token_uri": "https://oauth2.googleapis.com/token"
    })
    .to_string();

    let fcm_sends = Arc::new(AtomicUsize::new(0));
    let apns_sends = Arc::new(AtomicUsize::new(0));
    let fcm_sends_c = fcm_sends.clone();
    let apns_sends_c = apns_sends.clone();

    let mock_router = Router::new()
        .route(
            "/token",
            post(|| async {
                axum::Json(json!({ "access_token": "mock-fcm-access", "expires_in": 3600 }))
            }),
        )
        .route(
            "/v1/projects/grace-test/messages:send",
            post(move || {
                let c = fcm_sends_c.clone();
                async move {
                    let n = c.fetch_add(1, Ordering::SeqCst);
                    if n == 0 {
                        (
                            StatusCode::OK,
                            axum::Json(json!({ "name": "projects/grace-test/messages/1" })),
                        )
                    } else {
                        (
                            StatusCode::NOT_FOUND,
                            axum::Json(json!({ "error": { "status": "NOT_FOUND" } })),
                        )
                    }
                }
            }),
        )
        .route(
            "/3/device/{token}",
            post(move |Path(token): Path<String>| {
                let c = apns_sends_c.clone();
                async move {
                    c.fetch_add(1, Ordering::SeqCst);
                    if token == "valid-apns-tok" {
                        (StatusCode::OK, axum::Json(json!({})))
                    } else {
                        (
                            StatusCode::GONE,
                            axum::Json(json!({ "reason": "Unregistered" })),
                        )
                    }
                }
            }),
        );

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let srv = tokio::spawn(async move {
        axum::serve(listener, mock_router).await.unwrap();
    });
    let base = format!("http://{addr}");

    let fcm_cfg = FcmConfig::parse(&sa_json)
        .unwrap()
        .with_endpoints(format!("{base}/token"), base.clone());
    let assertion = fcm_cfg.build_oauth_assertion(1_700_000_000).unwrap();
    assert_eq!(assertion.split('.').count(), 3);

    let apns_cfg = ApnsConfig::parse(
        &p256_pem,
        "KEY1234567",
        "TEAM123456",
        "org.pjstatecm.graceride",
        true,
    )
    .unwrap()
    .with_endpoint_base(base);
    let provider_jwt = apns_cfg.build_provider_jwt(1_700_000_000).unwrap();
    assert_eq!(provider_jwt.split('.').count(), 3);

    let client = reqwest::Client::new();
    let payload = MobilePushPayload {
        title: "Test title",
        body: "Test body",
        link: "/rides/12",
        category: "ride",
        priority: "urgent",
        tag: "ride:12",
        badge_count: Some(2),
    };

    assert!(matches!(
        send_fcm(&client, &fcm_cfg, "tok-1", &payload).await,
        PushOutcome::Delivered
    ));
    assert!(matches!(
        send_fcm(&client, &fcm_cfg, "tok-stale", &payload).await,
        PushOutcome::Gone
    ));
    assert_eq!(fcm_sends.load(Ordering::SeqCst), 2);

    assert!(matches!(
        send_apns(&client, &apns_cfg, "valid-apns-tok", &payload).await,
        PushOutcome::Delivered
    ));
    assert!(matches!(
        send_apns(&client, &apns_cfg, "stale-apns-tok", &payload).await,
        PushOutcome::Gone
    ));
    assert_eq!(apns_sends.load(Ordering::SeqCst), 2);

    srv.abort();
}

#[tokio::test]
async fn admin_alert_settings_saves_masks_and_clears_fcm_apns_secrets() {
    use base64::{engine::general_purpose::STANDARD as B64_STD, Engine as _};
    use ring::signature::{EcdsaKeyPair, ECDSA_P256_SHA256_FIXED_SIGNING};

    let (app, st) = setup().await;
    let super_ck = login(&st, "superadmin@example.org").await;

    let rsa_out = std::process::Command::new("openssl")
        .args([
            "genpkey",
            "-algorithm",
            "RSA",
            "-pkeyopt",
            "rsa_keygen_bits:2048",
        ])
        .output()
        .expect("openssl genpkey");
    assert!(rsa_out.status.success());
    let rsa_pem = String::from_utf8(rsa_out.stdout).unwrap();
    let sa_json = json!({
        "type": "service_account",
        "project_id": "grace-secret-proj",
        "private_key": rsa_pem,
        "client_email": "fcm@grace-secret-proj.iam.gserviceaccount.com",
    })
    .to_string();

    let rng = ring::rand::SystemRandom::new();
    let p256_pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &rng).unwrap();
    let pem_hdr = ["-----BEGIN ", "PRIVATE KEY-----"].concat();
    let pem_ftr = ["-----END ", "PRIVATE KEY-----"].concat();
    let p256_pem = format!(
        "{pem_hdr}\n{}\n{pem_ftr}\n",
        B64_STD.encode(p256_pkcs8.as_ref())
    );

    let put = call(
        &app,
        Method::PUT,
        "/api/admin/settings/alerts",
        Some(&super_ck),
        Some(json!({
            "fcm_service_account_json": sa_json,
            "apns_key_p8": p256_pem,
            "apns_key_id": "ABCD123456",
            "apns_team_id": "TEAM123456",
            "apns_bundle_id": "org.pjstatecm.graceride",
            "apns_use_sandbox": true,
        })),
    )
    .await;
    assert_eq!(put.status, StatusCode::OK, "{}", put.json);

    let got = call(
        &app,
        Method::GET,
        "/api/admin/settings/alerts",
        Some(&super_ck),
        None,
    )
    .await;
    assert_eq!(got.status, StatusCode::OK, "{}", got.json);
    assert_eq!(got.json["fcm_configured"], true);
    assert_eq!(got.json["fcm_project_id"], "grace-secret-proj");
    assert_eq!(got.json["apns_configured"], true);
    assert_eq!(got.json["apns_key_id"], "ABCD123456");
    assert_eq!(got.json["apns_team_id"], "TEAM123456");
    assert_eq!(got.json["apns_bundle_id"], "org.pjstatecm.graceride");
    assert_eq!(got.json["apns_use_sandbox"], true);
    // Secrets must never be echoed back in GET responses.
    let serialized = got.json.to_string();
    assert!(!serialized.contains(&rsa_pem));
    assert!(!serialized.contains(&p256_pem));

    let cleared = call(
        &app,
        Method::PUT,
        "/api/admin/settings/alerts",
        Some(&super_ck),
        Some(json!({
            "clear_fcm_service_account_json": true,
            "clear_apns": true,
        })),
    )
    .await;
    assert_eq!(cleared.status, StatusCode::OK, "{}", cleared.json);

    let got_after = call(
        &app,
        Method::GET,
        "/api/admin/settings/alerts",
        Some(&super_ck),
        None,
    )
    .await;
    assert_eq!(got_after.json["fcm_configured"], false);
    assert_eq!(got_after.json["apns_configured"], false);
}

#[tokio::test]
async fn phase0_passkey_reset_wipes_biometric_credentials() {
    use webauthn_authenticator_rs::prelude::{Url, WebauthnAuthenticator};
    use webauthn_authenticator_rs::softpasskey::SoftPasskey;

    let (app, st) = setup().await;
    let admin = login(&st, "admin@example.org").await;
    let uid = id_of(&st, "member@example.org").await;
    let now_ts = grace_ride::util::now();

    sqlx::query(
        "INSERT INTO biometric_credentials (user_id, cred_id, public_key, label, created_at, updated_at, attested)
         VALUES ($1, 'bio-cred-p0-1234567890', $2, 'Old Phone', $3, $3, true)",
    )
    .bind(uid)
    .bind(vec![4u8; 65])
    .bind(&now_ts)
    .execute(&st.db)
    .await
    .unwrap();

    let issued = call(
        &app,
        Method::POST,
        &format!("/api/admin/users/{uid}/passkey-reset"),
        Some(&admin),
        Some(json!({})),
    )
    .await;
    assert_eq!(issued.status, StatusCode::OK, "{}", issued.json);
    let token = issued.json["url"]
        .as_str()
        .unwrap()
        .split_once('#')
        .unwrap()
        .1
        .to_owned();

    let start = call(
        &app,
        Method::POST,
        "/api/auth/passkey/reset/start",
        None,
        Some(json!({ "token": token })),
    )
    .await;
    assert_eq!(start.status, StatusCode::OK, "{}", start.json);

    let origin = Url::parse(common::ORIGIN).unwrap();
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
            "token": token,
            "challenge_id": start.json["challenge_id"],
            "credential": credential,
        })),
    )
    .await;
    assert_eq!(finish.status, StatusCode::OK, "{}", finish.json);

    let remaining_bio: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM biometric_credentials WHERE user_id=$1")
            .bind(uid)
            .fetch_one(&st.db)
            .await
            .unwrap();
    assert_eq!(remaining_bio, 0);
}

#[tokio::test]
async fn phase0_settlement_participant_can_download_item_receipt_when_published() {
    let (app, st) = setup().await;
    let admin = login(&st, "admin@example.org").await;
    let member = login(&st, "member@example.org").await;
    let outsider = login(&st, "driver2@example.org").await;
    let admin_id = id_of(&st, "admin@example.org").await;
    let member_id = id_of(&st, "member@example.org").await;

    let starts = common::tomorrow("19:00");
    let ev_id: i64 = sqlx::query_scalar(
        "INSERT INTO events (title, starts_at, location, status, created_by)
         VALUES ('Settlement Receipt Event', $1, 'Hall A', 'published', $2) RETURNING id",
    )
    .bind(&starts)
    .bind(admin_id)
    .fetch_one(&st.db)
    .await
    .unwrap();
    sqlx::query("INSERT INTO event_signups (event_id, user_id, status, attended) VALUES ($1, $2, 'going', 1)")
        .bind(ev_id)
        .bind(member_id)
        .execute(&st.db)
        .await
        .unwrap();

    let receipt_id = common::upload_png(&app, &admin).await;
    let created = call(
        &app,
        Method::POST,
        &format!("/api/events/{ev_id}/settlements"),
        Some(&admin),
        Some(json!({
            "title": "Receipt Share",
            "items": [{ "label": "Court", "amount_cents": 2000, "receipt_file_id": receipt_id }],
            "subsidy_cents": 0,
            "split_mode": "equal",
            "participants": [{ "user_id": member_id }],
            "payee_name": "Admin",
            "payee_account": "012-3456789"
        })),
    )
    .await;
    assert_eq!(created.status, StatusCode::OK, "{}", created.json);
    let sid = created.json["id"].as_i64().unwrap();

    // Draft receipt must remain hidden from participants.
    let draft_get = call(
        &app,
        Method::GET,
        &format!("/api/files/{receipt_id}"),
        Some(&member),
        None,
    )
    .await;
    assert_eq!(draft_get.status, StatusCode::FORBIDDEN);

    let pub_res = call(
        &app,
        Method::POST,
        &format!("/api/settlements/{sid}/publish"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(pub_res.status, StatusCode::OK, "{}", pub_res.json);

    let member_get = call(
        &app,
        Method::GET,
        &format!("/api/files/{receipt_id}"),
        Some(&member),
        None,
    )
    .await;
    assert_eq!(member_get.status, StatusCode::OK);

    let outsider_get = call(
        &app,
        Method::GET,
        &format!("/api/files/{receipt_id}"),
        Some(&outsider),
        None,
    )
    .await;
    assert_eq!(outsider_get.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn phase0_approve_plan_applies_saved_draft_assignments_when_changes_empty() {
    let (app, st) = setup().await;
    let tm = login(&st, "transport@example.org").await;
    let lead = login(&st, "president@example.org").await;
    let staff_id = id_of(&st, "transport@example.org").await;
    let driver_id = id_of(&st, "driver@example.org").await;
    let passenger_id = id_of(&st, "member@example.org").await;
    let area_id: i64 = sqlx::query_scalar("SELECT id FROM areas ORDER BY id LIMIT 1")
        .fetch_one(&st.db)
        .await
        .unwrap();

    sqlx::query("UPDATE users SET carpool_enabled=1, spare_seats=3 WHERE id=$1")
        .bind(driver_id)
        .execute(&st.db)
        .await
        .unwrap();

    let starts = common::tomorrow("18:30");
    let ev_id: i64 = sqlx::query_scalar(
        "INSERT INTO events (title, starts_at, location, status, created_by)
         VALUES ('Empty Changes Plan', $1, 'Main Hall', 'published', $2) RETURNING id",
    )
    .bind(&starts)
    .bind(staff_id)
    .fetch_one(&st.db)
    .await
    .unwrap();
    let ride_id: i64 = sqlx::query_scalar(
        "INSERT INTO rides (event_id, passenger_id, pickup_area_id, pickup_address, pickup_at, destination, status, created_at)
         VALUES ($1, $2, $3, '1 Jalan Test', $4, 'Main Hall', 'pending_driver', $5) RETURNING id",
    )
    .bind(ev_id)
    .bind(passenger_id)
    .bind(area_id)
    .bind(&starts)
    .bind(grace_ride::util::now())
    .fetch_one(&st.db)
    .await
    .unwrap();

    let draft_res = call(
        &app,
        Method::POST,
        &format!("/api/admin/events/{ev_id}/plan/drafts"),
        Some(&tm),
        Some(json!({
            "label": "Saved Only",
            "assignments": [{ "ride_id": ride_id, "driver_id": driver_id }]
        })),
    )
    .await;
    assert_eq!(draft_res.status, StatusCode::OK, "{}", draft_res.json);
    let draft_id = draft_res.json["draft"]["id"].as_i64().unwrap();

    let req_app = call(
        &app,
        Method::POST,
        &format!("/api/admin/events/{ev_id}/plan/request-approval"),
        Some(&tm),
        Some(json!({ "draft_id": draft_id })),
    )
    .await;
    assert_eq!(req_app.status, StatusCode::OK, "{}", req_app.json);

    let approve = call(
        &app,
        Method::POST,
        &format!("/api/admin/events/{ev_id}/plan/approve"),
        Some(&lead),
        Some(json!({ "draft_id": draft_id, "changes": [] })),
    )
    .await;
    assert_eq!(approve.status, StatusCode::OK, "{}", approve.json);

    let (assigned_driver, status): (Option<i64>, String) =
        sqlx::query_as("SELECT driver_id, status FROM rides WHERE id=$1")
            .bind(ride_id)
            .fetch_one(&st.db)
            .await
            .unwrap();
    assert_eq!(assigned_driver, Some(driver_id));
    assert_eq!(status, "pending_driver_confirm");
}

#[tokio::test]
async fn phase0_workflow_history_enforces_per_entity_rbac() {
    let (app, st) = setup().await;
    let uid = id_of(&st, "member@example.org").await;
    sqlx::query("UPDATE users SET roles='finance' WHERE id=$1")
        .bind(uid)
        .execute(&st.db)
        .await
        .unwrap();
    let finance = common::login_mfa(&st, "member@example.org", true).await;

    let denied = call(
        &app,
        Method::GET,
        "/api/admin/workflow/history/ride/1",
        Some(&finance),
        None,
    )
    .await;
    assert_eq!(denied.status, StatusCode::FORBIDDEN, "{}", denied.json);

    let allowed = call(
        &app,
        Method::GET,
        "/api/admin/workflow/history/reimbursement/1",
        Some(&finance),
        None,
    )
    .await;
    assert_eq!(allowed.status, StatusCode::OK, "{}", allowed.json);
}

#[tokio::test]
async fn phase0_start_ride_rejects_more_than_48h_ahead_and_png_rejects_zero_padding() {
    use axum::body::Body;
    use axum::http::{header, Request};
    use tower::ServiceExt;

    let (app, st) = setup().await;
    let driver = login(&st, "driver@example.org").await;
    let driver_id = id_of(&st, "driver@example.org").await;
    let passenger_id = id_of(&st, "member@example.org").await;
    let area_id: i64 = sqlx::query_scalar("SELECT id FROM areas ORDER BY id LIMIT 1")
        .fetch_one(&st.db)
        .await
        .unwrap();

    let far_future = grace_ride::util::in_hours(72);
    let ev_id: i64 = sqlx::query_scalar(
        "INSERT INTO events (title, starts_at, location, status, created_by)
         VALUES ('Future Ride Event', $1, 'Sanctuary', 'published', $2) RETURNING id",
    )
    .bind(&far_future)
    .bind(driver_id)
    .fetch_one(&st.db)
    .await
    .unwrap();
    let ride_id: i64 = sqlx::query_scalar(
        "INSERT INTO rides (event_id, passenger_id, driver_id, pickup_area_id, pickup_address, pickup_at, destination, status, created_at)
         VALUES ($1, $2, $3, $4, '1 Jalan Test', $5, 'Sanctuary', 'confirmed', $6) RETURNING id",
    )
    .bind(ev_id)
    .bind(passenger_id)
    .bind(driver_id)
    .bind(area_id)
    .bind(&far_future)
    .bind(grace_ride::util::now())
    .fetch_one(&st.db)
    .await
    .unwrap();

    let early_start = call(
        &app,
        Method::POST,
        &format!("/api/rides/{ride_id}/start"),
        Some(&driver),
        Some(json!({})),
    )
    .await;
    assert_eq!(
        early_start.status,
        StatusCode::BAD_REQUEST,
        "{}",
        early_start.json
    );
    assert_eq!(early_start.json["code"], "RIDE_START_TOO_EARLY");

    // Zero-padded fake PNG header must be rejected.
    let fake_png = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0];
    let boundary = "XgrFAKEPNG";
    let mut body = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"fake.png\"\r\nContent-Type: image/png\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(&fake_png);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    let req = Request::builder()
        .method(Method::POST)
        .uri("/api/files")
        .header(header::COOKIE, &driver)
        .header(header::ORIGIN, common::ORIGIN)
        .header(
            header::CONTENT_TYPE,
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(body))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn phase0_alert_unmatched_24h_claims_atomically_once() {
    let (_app, st) = setup().await;
    let staff_id = id_of(&st, "transport@example.org").await;
    let passenger_id = id_of(&st, "member@example.org").await;
    let area_id: i64 = sqlx::query_scalar("SELECT id FROM areas ORDER BY id LIMIT 1")
        .fetch_one(&st.db)
        .await
        .unwrap();

    let pickup = grace_ride::util::in_hours(18);
    let ev_id: i64 = sqlx::query_scalar(
        "INSERT INTO events (title, starts_at, location, status, created_by)
         VALUES ('Unmatched 24h Event', $1, 'Sanctuary', 'published', $2) RETURNING id",
    )
    .bind(&pickup)
    .bind(staff_id)
    .fetch_one(&st.db)
    .await
    .unwrap();
    let ride_id: i64 = sqlx::query_scalar(
        "INSERT INTO rides (event_id, passenger_id, pickup_area_id, pickup_address, pickup_at, destination, status, created_at)
         VALUES ($1, $2, $3, '1 Jalan Test', $4, 'Sanctuary', 'pending_driver', $5) RETURNING id",
    )
    .bind(ev_id)
    .bind(passenger_id)
    .bind(area_id)
    .bind(&pickup)
    .bind(grace_ride::util::now())
    .fetch_one(&st.db)
    .await
    .unwrap();

    grace_ride::jobs::run_reminders(&st.db).await.unwrap();
    let sent_at: Option<String> =
        sqlx::query_scalar("SELECT alert_24h_sent_at FROM rides WHERE id=$1")
            .bind(ride_id)
            .fetch_one(&st.db)
            .await
            .unwrap();
    assert!(sent_at.is_some(), "alert_24h_sent_at must be stamped");

    let count_after_first: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM notifications WHERE entity_type='ride' AND entity_id=$1",
    )
    .bind(ride_id)
    .fetch_one(&st.db)
    .await
    .unwrap();
    assert!(count_after_first > 0);

    // Second run must not duplicate the 24h unmatched alert.
    grace_ride::jobs::run_reminders(&st.db).await.unwrap();
    let count_after_second: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM notifications WHERE entity_type='ride' AND entity_id=$1",
    )
    .bind(ride_id)
    .fetch_one(&st.db)
    .await
    .unwrap();
    assert_eq!(count_after_second, count_after_first);
}

#[tokio::test]
async fn phase1_return_leg_auto_arrange_wheelchair_and_self_transport_cancel() {
    let (app, st) = setup().await;
    let lead = login(&st, "president@example.org").await;
    let member = login(&st, "member@example.org").await;
    let lead_id = id_of(&st, "president@example.org").await;
    let driver1_id = id_of(&st, "driver@example.org").await;
    let driver2_id = id_of(&st, "driver2@example.org").await;
    let member_id = id_of(&st, "member@example.org").await;
    let outsider_id = id_of(&st, "amina@example.org").await;
    let area_id: i64 = sqlx::query_scalar("SELECT id FROM areas ORDER BY id LIMIT 1")
        .fetch_one(&st.db)
        .await
        .unwrap();

    // Driver 1: active carpool, NO wheelchair capability. Driver 2: wheelchair-compatible vehicle.
    sqlx::query("UPDATE users SET carpool_enabled=1, spare_seats=3 WHERE id IN ($1, $2)")
        .bind(driver1_id)
        .bind(driver2_id)
        .execute(&st.db)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO driver_areas (user_id, area_id) VALUES ($1, $3), ($2, $3) ON CONFLICT DO NOTHING",
    )
    .bind(driver1_id)
    .bind(driver2_id)
    .bind(area_id)
    .execute(&st.db)
    .await
    .unwrap();
    sqlx::query("UPDATE vehicles SET is_active=0 WHERE user_id=$1 OR user_id=$2")
        .bind(driver1_id)
        .bind(driver2_id)
        .execute(&st.db)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO vehicles (user_id, model, color, plate, seats, is_active, wheelchair_ok)
         VALUES ($1, 'Sedan', 'Silver', 'WAA 1001', 4, 1, 0),
                ($2, 'MPV', 'White', 'WBB 2002', 6, 1, 1)",
    )
    .bind(driver1_id)
    .bind(driver2_id)
    .execute(&st.db)
    .await
    .unwrap();

    let starts = common::tomorrow("19:00");
    let ret_at = common::tomorrow("21:30");
    let ev_id: i64 = sqlx::query_scalar(
        "INSERT INTO events (title, starts_at, location, status, created_by, area_id)
         VALUES ('Return Leg Event', $1, 'Main Sanctuary', 'published', $2, $3) RETURNING id",
    )
    .bind(&starts)
    .bind(lead_id)
    .bind(area_id)
    .fetch_one(&st.db)
    .await
    .unwrap();
    sqlx::query("INSERT INTO event_groups (event_id, group_id) SELECT $1, id FROM groups WHERE is_all = 1 LIMIT 1")
        .bind(ev_id)
        .execute(&st.db)
        .await
        .unwrap();

    // Seed geocode points for pickup and return destinations so auto-arrange measures real coords.
    for (addr, lat, lng) in [
        ("12 Jalan Alpha", 3.110, 101.610),
        ("Main Sanctuary", 3.107, 101.607),
    ] {
        sqlx::query(
            "INSERT INTO geocode_cache (query, lat, lng, updated_at) VALUES ($1,$2,$3,$4)
             ON CONFLICT (query) DO UPDATE SET lat=$2, lng=$3",
        )
        .bind(addr)
        .bind(lat)
        .bind(lng)
        .bind(grace_ride::util::now())
        .execute(&st.db)
        .await
        .unwrap();
    }

    for uid in [member_id, outsider_id] {
        sqlx::query("INSERT INTO event_signups (event_id, user_id, status, self_transport) VALUES ($1, $2, 'going', 0)")
            .bind(ev_id)
            .bind(uid)
            .execute(&st.db)
            .await
            .unwrap();
    }
    sqlx::query(
        "INSERT INTO event_signups (event_id, user_id, status, offer_drive, offer_seats) VALUES ($1, $2, 'going', 1, 3), ($1, $3, 'going', 1, 5)",
    )
    .bind(ev_id)
    .bind(driver1_id)
    .bind(driver2_id)
    .execute(&st.db)
    .await
    .unwrap();

    // Member needs wheelchair assistance; outsider does not.
    let wc_ride: i64 = sqlx::query_scalar(
        "INSERT INTO rides (event_id, passenger_id, pickup_area_id, pickup_address, pickup_at, destination, leg, assistance, status, created_at)
         VALUES ($1, $2, $3, '12 Jalan Alpha', $4, 'Main Sanctuary', 'outbound', 'wheelchair', 'pending_driver', $5) RETURNING id",
    )
    .bind(ev_id)
    .bind(outsider_id)
    .bind(area_id)
    .bind(&starts)
    .bind(grace_ride::util::now())
    .fetch_one(&st.db)
    .await
    .unwrap();

    let out_ride: i64 = sqlx::query_scalar(
        "INSERT INTO rides (event_id, passenger_id, pickup_area_id, pickup_address, pickup_at, destination, leg, driver_id, status, created_at)
         VALUES ($1, $2, $3, '12 Jalan Alpha', $4, 'Main Sanctuary', 'outbound', $5, 'confirmed', $6) RETURNING id",
    )
    .bind(ev_id)
    .bind(member_id)
    .bind(area_id)
    .bind(&starts)
    .bind(driver2_id)
    .bind(grace_ride::util::now())
    .fetch_one(&st.db)
    .await
    .unwrap();

    let ret_ride: i64 = sqlx::query_scalar(
        "INSERT INTO rides (event_id, passenger_id, pickup_area_id, pickup_address, pickup_at, destination, leg, paired_ride_id, status, created_at)
         VALUES ($1, $2, $3, 'Main Sanctuary', $4, '12 Jalan Alpha', 'return', $5, 'pending_driver', $6) RETURNING id",
    )
    .bind(ev_id)
    .bind(member_id)
    .bind(area_id)
    .bind(&ret_at)
    .bind(out_ride)
    .bind(grace_ride::util::now())
    .fetch_one(&st.db)
    .await
    .unwrap();

    // Auto-arrange with out_ride fixed on driver2 should pair return leg with driver2 and cover wheelchair ride with driver2.
    let arrange = call(
        &app,
        Method::POST,
        &format!("/api/admin/events/{ev_id}/plan/arrange"),
        Some(&lead),
        Some(json!({ "draft": [{ "ride_id": out_ride, "driver_id": driver2_id }] })),
    )
    .await;
    assert_eq!(arrange.status, StatusCode::OK, "{}", arrange.json);
    let pairs = arrange.json["placed"].as_array().unwrap();
    let ret_sug = pairs.iter().find(|p| p["ride_id"] == ret_ride).unwrap();
    assert_eq!(ret_sug["driver_id"], driver2_id);
    let wc_sug = pairs.iter().find(|p| p["ride_id"] == wc_ride).unwrap();
    assert_eq!(wc_sug["driver_id"], driver2_id);

    // Assigning non-wheelchair driver1 to a wheelchair ride via plan save is rejected.
    let bad_assign = call(
        &app,
        Method::POST,
        &format!("/api/admin/events/{ev_id}/plan"),
        Some(&lead),
        Some(json!({
            "changes": [{ "ride_id": wc_ride, "driver_id": driver1_id }]
        })),
    )
    .await;
    assert_eq!(
        bad_assign.status,
        StatusCode::BAD_REQUEST,
        "{}",
        bad_assign.json
    );

    // Assigning wheelchair-compatible driver2 succeeds and increments traffic_marshal_assignments.
    let before_marshal: i64 =
        sqlx::query_scalar("SELECT traffic_marshal_assignments FROM users WHERE id=$1")
            .bind(lead_id)
            .fetch_one(&st.db)
            .await
            .unwrap();
    let good_assign = call(
        &app,
        Method::POST,
        &format!("/api/admin/events/{ev_id}/plan"),
        Some(&lead),
        Some(json!({
            "changes": [{ "ride_id": wc_ride, "driver_id": driver2_id }]
        })),
    )
    .await;
    assert_eq!(good_assign.status, StatusCode::OK, "{}", good_assign.json);
    let after_marshal: i64 =
        sqlx::query_scalar("SELECT traffic_marshal_assignments FROM users WHERE id=$1")
            .bind(lead_id)
            .fetch_one(&st.db)
            .await
            .unwrap();
    assert_eq!(after_marshal, before_marshal + 1);

    // Switching signup to self_transport=true cancels unstarted non-proxy rides cleanly.
    let transport = call(
        &app,
        Method::POST,
        &format!("/api/events/{ev_id}/transport"),
        Some(&member),
        Some(json!({ "self_transport": true })),
    )
    .await;
    assert_eq!(transport.status, StatusCode::OK, "{}", transport.json);
    let statuses: Vec<String> =
        sqlx::query_scalar("SELECT status FROM rides WHERE id IN ($1, $2) ORDER BY id")
            .bind(out_ride)
            .bind(ret_ride)
            .fetch_all(&st.db)
            .await
            .unwrap();
    assert_eq!(statuses, vec!["cancelled", "cancelled"]);
}

#[tokio::test]
async fn phase1_settlement_admin_fallback_nudge_csv_and_due_reminders() {
    let (app, st) = setup().await;
    let organiser = login(&st, "president@example.org").await;
    let finance = login(&st, "finance@example.org").await;
    let member = login(&st, "member@example.org").await;
    let organiser_id = id_of(&st, "president@example.org").await;
    let member_id = id_of(&st, "member@example.org").await;

    let starts = common::tomorrow("18:00");
    let due_date = starts[..10].to_string();
    let ev_id: i64 = sqlx::query_scalar(
        "INSERT INTO events (title, starts_at, location, status, created_by)
         VALUES ('Settlement Finance Event', $1, 'Hall B', 'published', $2) RETURNING id",
    )
    .bind(&starts)
    .bind(organiser_id)
    .fetch_one(&st.db)
    .await
    .unwrap();
    sqlx::query("INSERT INTO event_signups (event_id, user_id, status, attended) VALUES ($1, $2, 'going', 1)")
        .bind(ev_id)
        .bind(member_id)
        .execute(&st.db)
        .await
        .unwrap();

    let org_receipt = common::upload_png(&app, &organiser).await;
    let outsider_file = common::upload_png(&app, &member).await;
    let created = call(
        &app,
        Method::POST,
        &format!("/api/events/{ev_id}/settlements"),
        Some(&organiser),
        Some(json!({
            "title": "Badminton Split",
            "items": [{ "label": "Court", "amount_cents": 2400, "receipt_file_id": org_receipt }],
            "subsidy_cents": 0,
            "split_mode": "equal",
            "participants": [{ "user_id": member_id }],
            "payee_name": "Organiser",
            "payee_account": "012-3456789",
            "due_date": due_date
        })),
    )
    .await;
    assert_eq!(created.status, StatusCode::OK, "{}", created.json);
    let sid = created.json["id"].as_i64().unwrap();

    // Finance can edit keeping organiser's existing receipt, while foreign unattached receipt is still rejected.
    let bad_foreign = call(
        &app,
        Method::PUT,
        &format!("/api/settlements/{sid}"),
        Some(&finance),
        Some(json!({
            "title": "Badminton Split",
            "items": [{ "label": "Court", "amount_cents": 2400, "receipt_file_id": outsider_file }],
            "subsidy_cents": 0,
            "split_mode": "equal",
            "participants": [{ "user_id": member_id }],
            "payee_name": "Organiser",
            "payee_account": "012-3456789",
            "due_date": due_date
        })),
    )
    .await;
    assert_eq!(
        bad_foreign.status,
        StatusCode::FORBIDDEN,
        "{}",
        bad_foreign.json
    );

    let fin_edit = call(
        &app,
        Method::PUT,
        &format!("/api/settlements/{sid}"),
        Some(&finance),
        Some(json!({
            "title": "Badminton Split Updated",
            "items": [{ "label": "Court", "amount_cents": 2400, "receipt_file_id": org_receipt }],
            "subsidy_cents": 0,
            "split_mode": "equal",
            "participants": [{ "user_id": member_id }],
            "payee_name": "Organiser",
            "payee_account": "012-3456789",
            "due_date": due_date
        })),
    )
    .await;
    assert_eq!(fin_edit.status, StatusCode::OK, "{}", fin_edit.json);

    let fin_pub = call(
        &app,
        Method::POST,
        &format!("/api/settlements/{sid}/publish"),
        Some(&finance),
        None,
    )
    .await;
    assert_eq!(fin_pub.status, StatusCode::OK, "{}", fin_pub.json);

    // Nudge sends reminder once; second nudge within 60m is throttled (429).
    let nudge1 = call(
        &app,
        Method::POST,
        &format!("/api/settlements/{sid}/nudge"),
        Some(&finance),
        None,
    )
    .await;
    assert_eq!(nudge1.status, StatusCode::OK, "{}", nudge1.json);
    assert_eq!(nudge1.json["nudged"], 1);

    let nudge2 = call(
        &app,
        Method::POST,
        &format!("/api/settlements/{sid}/nudge"),
        Some(&finance),
        None,
    )
    .await;
    assert_eq!(
        nudge2.status,
        StatusCode::TOO_MANY_REQUESTS,
        "{}",
        nudge2.json
    );

    // Scheduled due reminder sends once and deduplicates on second tick.
    grace_ride::jobs::run_reminders(&st.db).await.unwrap();
    let due_cnt_1: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM notifications WHERE user_id=$1 AND event_type='settlement_due' AND entity_id=$2",
    )
    .bind(member_id)
    .bind(sid)
    .fetch_one(&st.db)
    .await
    .unwrap();
    assert_eq!(due_cnt_1, 1);
    grace_ride::jobs::run_reminders(&st.db).await.unwrap();
    let due_cnt_2: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM notifications WHERE user_id=$1 AND event_type='settlement_due' AND entity_id=$2",
    )
    .bind(member_id)
    .bind(sid)
    .fetch_one(&st.db)
    .await
    .unwrap();
    assert_eq!(due_cnt_2, 1);

    // CSV export starts with UTF-8 BOM and lists the participant share.
    let (csv_status, csv_headers, csv_body) = common::call_raw(
        &app,
        Method::GET,
        &format!("/api/settlements/{sid}/csv"),
        Some(&finance),
    )
    .await;
    assert_eq!(csv_status, StatusCode::OK);
    assert!(csv_headers
        .get(axum::http::header::CONTENT_TYPE)
        .unwrap()
        .to_str()
        .unwrap()
        .contains("text/csv"));
    assert!(csv_body.starts_with('\u{FEFF}'));
    assert!(csv_body.contains("24.00"));

    // Finance can verify member's share and close the bill.
    let share_id: i64 = sqlx::query_scalar(
        "SELECT id FROM settlement_shares WHERE settlement_id=$1 AND user_id=$2",
    )
    .bind(sid)
    .bind(member_id)
    .fetch_one(&st.db)
    .await
    .unwrap();
    let proof_id = common::upload_png(&app, &member).await;
    let proof = call(
        &app,
        Method::POST,
        &format!("/api/shares/{share_id}/proof"),
        Some(&member),
        Some(json!({ "proof_file_id": proof_id, "txn_ref": "REF-9001" })),
    )
    .await;
    assert_eq!(proof.status, StatusCode::OK, "{}", proof.json);

    let fin_verify = call(
        &app,
        Method::POST,
        &format!("/api/shares/{share_id}/verify"),
        Some(&finance),
        Some(json!({ "action": "confirm" })),
    )
    .await;
    assert_eq!(fin_verify.status, StatusCode::OK, "{}", fin_verify.json);

    let fin_close = call(
        &app,
        Method::POST,
        &format!("/api/settlements/{sid}/close"),
        Some(&finance),
        None,
    )
    .await;
    assert_eq!(fin_close.status, StatusCode::OK, "{}", fin_close.json);
}

#[tokio::test]
async fn phase1_reimbursement_withdraw_batch_detail_paid_proof_dup_ref_and_cap() {
    let (app, st) = setup().await;
    let member = login(&st, "member@example.org").await;
    let transport = login(&st, "transport@example.org").await;
    let finance = login(&st, "finance@example.org").await;
    let outsider = login(&st, "driver2@example.org").await;
    let member_id = id_of(&st, "member@example.org").await;

    let starts = common::tomorrow("10:00");
    let ev_id: i64 = sqlx::query_scalar(
        "INSERT INTO events (title, starts_at, location, status, created_by)
         VALUES ('Reimb Withdraw Event', $1, 'Main Hall', 'published', $2) RETURNING id",
    )
    .bind(&starts)
    .bind(id_of(&st, "transport@example.org").await)
    .fetch_one(&st.db)
    .await
    .unwrap();
    sqlx::query("INSERT INTO event_signups (event_id, user_id, status) VALUES ($1, $2, 'going')")
        .bind(ev_id)
        .bind(member_id)
        .execute(&st.db)
        .await
        .unwrap();

    // Lower configurable cap to RM 25 (2500 cents) and verify >2500 fails.
    sqlx::query(
        "INSERT INTO system_settings (key, value) VALUES ('max_reimbursement_cents', '2500')
         ON CONFLICT (key) DO UPDATE SET value = '2500'",
    )
    .execute(&st.db)
    .await
    .unwrap();

    let receipt = common::upload_png(&app, &member).await;
    let over_cap = call(
        &app,
        Method::POST,
        "/api/reimbursements",
        Some(&member),
        Some(json!({
            "event_id": ev_id,
            "amount_cents": 3000,
            "description": "Grab",
            "receipt_file_id": receipt,
            "payee_name": "Grace Member",
            "payee_phone": "012-000 0000"
        })),
    )
    .await;
    assert_eq!(
        over_cap.status,
        StatusCode::BAD_REQUEST,
        "{}",
        over_cap.json
    );

    let c1 = call(
        &app,
        Method::POST,
        "/api/reimbursements",
        Some(&member),
        Some(json!({
            "event_id": ev_id,
            "amount_cents": 1500,
            "description": "Grab 1",
            "receipt_file_id": receipt,
            "payee_name": "Grace Member",
            "payee_phone": "012-000 0000"
        })),
    )
    .await;
    assert_eq!(c1.status, StatusCode::OK, "{}", c1.json);
    let r1 = c1.json["id"].as_i64().unwrap();

    // Withdraw own pending claim -> frees receipt for fresh submission.
    let w1 = call(
        &app,
        Method::POST,
        &format!("/api/reimbursements/{r1}/withdraw"),
        Some(&member),
        None,
    )
    .await;
    assert_eq!(w1.status, StatusCode::OK, "{}", w1.json);

    let c2 = call(
        &app,
        Method::POST,
        "/api/reimbursements",
        Some(&member),
        Some(json!({
            "event_id": ev_id,
            "amount_cents": 1800,
            "description": "Grab Re-submitted",
            "receipt_file_id": receipt,
            "payee_name": "Grace Member",
            "payee_phone": "012-000 0000"
        })),
    )
    .await;
    assert_eq!(c2.status, StatusCode::OK, "{}", c2.json);
    let r2 = c2.json["id"].as_i64().unwrap();

    let rev = call(
        &app,
        Method::POST,
        &format!("/api/reimbursements/{r2}/review"),
        Some(&transport),
        Some(json!({ "action": "approve", "note": "ok" })),
    )
    .await;
    assert_eq!(rev.status, StatusCode::OK, "{}", rev.json);

    // Pay with paid_proof_file_id and check duplicate_paid_ref detection.
    let proof = common::upload_png(&app, &finance).await;
    let pay1 = call(
        &app,
        Method::POST,
        &format!("/api/reimbursements/{r2}/pay"),
        Some(&finance),
        Some(json!({
            "payee_verified": true,
            "paid_ref": "DUITNOW-REF-7788",
            "paid_proof_file_id": proof
        })),
    )
    .await;
    assert_eq!(pay1.status, StatusCode::OK, "{}", pay1.json);
    assert_eq!(pay1.json["duplicate_paid_ref"], false);

    // Claimant can download the finance payout proof, unrelated user cannot.
    let proof_member = call(
        &app,
        Method::GET,
        &format!("/api/files/{proof}"),
        Some(&member),
        None,
    )
    .await;
    assert_eq!(proof_member.status, StatusCode::OK);
    let proof_outsider = call(
        &app,
        Method::GET,
        &format!("/api/files/{proof}"),
        Some(&outsider),
        None,
    )
    .await;
    assert_eq!(proof_outsider.status, StatusCode::FORBIDDEN);

    // Second claim paid with same paid_ref triggers duplicate_paid_ref = true and can be viewed in batch detail.
    let receipt3 = common::upload_png(&app, &member).await;
    let c3 = call(
        &app,
        Method::POST,
        "/api/reimbursements",
        Some(&member),
        Some(json!({
            "event_id": ev_id,
            "amount_cents": 1200,
            "description": "Grab 3",
            "receipt_file_id": receipt3,
            "payee_name": "Grace Member",
            "payee_phone": "012-000 0000"
        })),
    )
    .await;
    let r3 = c3.json["id"].as_i64().unwrap();
    call(
        &app,
        Method::POST,
        &format!("/api/reimbursements/{r3}/review"),
        Some(&transport),
        Some(json!({ "action": "approve", "note": "ok" })),
    )
    .await;

    let super_pay = login(&st, "superadmin@example.org").await;
    let batch = call(
        &app,
        Method::POST,
        "/api/reimbursements/batches",
        Some(&super_pay),
        Some(json!({ "title": "Check Detail", "claim_ids": [r3] })),
    )
    .await;
    assert_eq!(batch.status, StatusCode::OK, "{}", batch.json);
    let bid = batch.json["id"].as_i64().unwrap();

    let batch_get = call(
        &app,
        Method::GET,
        &format!("/api/reimbursements/batches/{bid}"),
        Some(&finance),
        None,
    )
    .await;
    assert_eq!(batch_get.status, StatusCode::OK, "{}", batch_get.json);
    assert_eq!(batch_get.json["claims"].as_array().unwrap().len(), 1);

    let batch_pay = call(
        &app,
        Method::POST,
        &format!("/api/reimbursements/batches/{bid}/pay"),
        Some(&finance),
        Some(json!({ "payee_verified": true, "paid_ref": "duitnow-ref-7788" })),
    )
    .await;
    assert_eq!(batch_pay.status, StatusCode::OK, "{}", batch_pay.json);
    assert_eq!(batch_pay.json["duplicate_paid_ref"], true);
}

#[tokio::test]
async fn phase1_fare_malformed_date_unexclude_recalc_and_pdpa_housekeeping() {
    let (app, st) = setup().await;
    let admin = login(&st, "admin@example.org").await;
    let lead_id = id_of(&st, "president@example.org").await;
    let driver_id = id_of(&st, "driver@example.org").await;
    let passenger_id = id_of(&st, "member@example.org").await;
    let area_rows: Vec<(i64,)> = sqlx::query_as("SELECT id FROM areas ORDER BY id LIMIT 2")
        .fetch_all(&st.db)
        .await
        .unwrap();
    let a1 = area_rows[0].0;
    let a2 = area_rows[1].0;

    let fare_set = call(
        &app,
        Method::PUT,
        "/api/admin/settings/fares",
        Some(&admin),
        Some(json!({ "area_a_id": a1, "area_b_id": a2, "amount_cents": 1900 })),
    )
    .await;
    assert_eq!(fare_set.status, StatusCode::OK, "{}", fare_set.json);

    // Malformed / empty date must not 500 and falls back to active area_fares cleanly.
    let f = grace_ride::routes::admin::fares::fare_for_date(&st.db, a1, a2, "not-a-date")
        .await
        .unwrap();
    assert_eq!(f, Some(1900));

    // Completed ride excluded then un-excluded recalculates fare.
    let ev_id: i64 = sqlx::query_scalar(
        "INSERT INTO events (title, starts_at, location, status, created_by, area_id, mileage_claimable)
         VALUES ('Fare Recalc Event', $1, 'Main Hall', 'published', $2, $3, 1) RETURNING id",
    )
    .bind(common::tomorrow("11:00"))
    .bind(lead_id)
    .bind(a2)
    .fetch_one(&st.db)
    .await
    .unwrap();
    let rid: i64 = sqlx::query_scalar(
        "INSERT INTO rides (event_id, passenger_id, driver_id, pickup_area_id, pickup_address, pickup_at, destination, status, reimbursement_amount_cents, created_at)
         VALUES ($1, $2, $3, $4, '10 Jalan Fare', $5, 'Main Hall', 'completed', 1900, $6) RETURNING id",
    )
    .bind(ev_id)
    .bind(passenger_id)
    .bind(driver_id)
    .bind(a1)
    .bind(common::tomorrow("10:30"))
    .bind(grace_ride::util::now())
    .fetch_one(&st.db)
    .await
    .unwrap();

    let excl = call(
        &app,
        Method::PUT,
        &format!("/api/rides/{rid}/reimbursement-excluded"),
        Some(&admin),
        Some(json!({ "excluded": true })),
    )
    .await;
    assert_eq!(excl.status, StatusCode::OK, "{}", excl.json);
    let zero_cents: i64 =
        sqlx::query_scalar("SELECT reimbursement_amount_cents FROM rides WHERE id=$1")
            .bind(rid)
            .fetch_one(&st.db)
            .await
            .unwrap();
    assert_eq!(zero_cents, 0);

    let unexcl = call(
        &app,
        Method::PUT,
        &format!("/api/rides/{rid}/reimbursement-excluded"),
        Some(&admin),
        Some(json!({ "excluded": false })),
    )
    .await;
    assert_eq!(unexcl.status, StatusCode::OK, "{}", unexcl.json);
    let restored: i64 =
        sqlx::query_scalar("SELECT reimbursement_amount_cents FROM rides WHERE id=$1")
            .bind(rid)
            .fetch_one(&st.db)
            .await
            .unwrap();
    assert_eq!(restored, 1900);

    // PDPA housekeeping: expired passkey_resets, old expired invites, old closed caregiver_passes, aged status history.
    sqlx::query(
        "INSERT INTO passkey_resets (user_id, requested_by, expires_at) VALUES ($1, $2, $3)",
    )
    .bind(passenger_id)
    .bind(lead_id)
    .bind(grace_ride::util::minutes_ago(10))
    .execute(&st.db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO invites (token, kind, email, created_by, expires_at) VALUES ('old-inv-tok', 'invite', 'old@example.org', $1, $2)",
    )
    .bind(lead_id)
    .bind(grace_ride::util::minutes_ago(40 * 24 * 60))
    .execute(&st.db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO caregiver_passes (token_hash, ride_id, created_by, valid_until, closed_at)
         VALUES ('old-care-hash', $1, $2, $3, $3)",
    )
    .bind(rid)
    .bind(passenger_id)
    .bind(grace_ride::util::minutes_ago(40 * 24 * 60))
    .execute(&st.db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO entity_status_history (entity_type, entity_id, from_status, to_status, changed_at)
         VALUES ('ride', $1, 'confirmed', 'completed', $2)",
    )
    .bind(rid)
    .bind(grace_ride::util::minutes_ago(800 * 24 * 60))
    .execute(&st.db)
    .await
    .unwrap();

    grace_ride::jobs::run_once(&st.db, &st.cfg).await.unwrap();

    let (pr_cnt, inv_cnt, cp_cnt, esh_cnt): (i64, i64, i64, i64) = sqlx::query_as(
        "SELECT
            (SELECT COUNT(*) FROM passkey_resets WHERE user_id=$1),
            (SELECT COUNT(*) FROM invites WHERE token='old-inv-tok'),
            (SELECT COUNT(*) FROM caregiver_passes WHERE token_hash='old-care-hash'),
            (SELECT COUNT(*) FROM entity_status_history WHERE entity_id=$2 AND changed_at < $3)",
    )
    .bind(passenger_id)
    .bind(rid)
    .bind(grace_ride::util::minutes_ago(750 * 24 * 60))
    .fetch_one(&st.db)
    .await
    .unwrap();
    assert_eq!((pr_cnt, inv_cnt, cp_cnt, esh_cnt), (0, 0, 0, 0));

    // Durable traffic_marshal badge counter survives audit_log deletion.
    sqlx::query("UPDATE users SET traffic_marshal_assignments = 7 WHERE id = $1")
        .bind(lead_id)
        .execute(&st.db)
        .await
        .unwrap();
    sqlx::query("DELETE FROM audit_logs WHERE actor_id = $1 AND action = 'ride.plan_assign'")
        .bind(lead_id)
        .execute(&st.db)
        .await
        .unwrap();
    let lead_ck = login(&st, "president@example.org").await;
    let badges = call(&app, Method::GET, "/api/badges", Some(&lead_ck), None).await;
    assert_eq!(badges.status, StatusCode::OK, "{}", badges.json);
    let marshal = badges
        .json
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["key"] == "traffic_marshal")
        .unwrap();
    assert!(marshal["progress"].as_i64().unwrap() >= 7);
}

#[tokio::test]
async fn phase2_feature_flags_enforced_across_all_six_surfaces() {
    let (app, st) = setup().await;
    let admin_ck = login(&st, "admin@example.org").await;
    let member_ck = login(&st, "member@example.org").await;
    let driver_ck = login(&st, "driver@example.org").await;

    let area_id: i64 = sqlx::query_scalar("SELECT id FROM areas ORDER BY id LIMIT 1")
        .fetch_one(&st.db)
        .await
        .unwrap();
    let admin_id = id_of(&st, "admin@example.org").await;
    let ev_starts = grace_ride::util::in_hours(48);
    let ev_id: i64 = sqlx::query_scalar(
        "INSERT INTO events (title, starts_at, location, status, attendance_enabled, mileage_claimable, created_by)
         VALUES ('Flag Test Event', $1, 'Main Hall', 'published', 1, 1, $2) RETURNING id",
    )
    .bind(&ev_starts)
    .bind(admin_id)
    .fetch_one(&st.db)
    .await
    .unwrap();

    // Ensure member is signed up so visitor pass creation reaches feature gate
    let member_id = id_of(&st, "member@example.org").await;
    sqlx::query("INSERT INTO event_signups (event_id, user_id, status) VALUES ($1, $2, 'going') ON CONFLICT DO NOTHING")
        .bind(ev_id)
        .bind(member_id)
        .execute(&st.db)
        .await
        .unwrap();

    let set_flag = |flag: &'static str, enabled: bool| {
        let app = app.clone();
        let admin_ck = admin_ck.clone();
        async move {
            let res = call(
                &app,
                Method::PUT,
                &format!("/api/admin/settings/features/{flag}"),
                Some(&admin_ck),
                Some(json!({ "enabled": enabled })),
            )
            .await;
            assert_eq!(
                res.status,
                StatusCode::OK,
                "set {flag}={enabled}: {}",
                res.json
            );
        }
    };

    // 1. feature.proxy_riders -> POST /api/proxy-riders & proxy booking
    set_flag("feature.proxy_riders", false).await;
    let r = call(
        &app,
        Method::POST,
        "/api/proxy-riders",
        Some(&member_ck),
        Some(json!({ "name": "Auntie", "phone": "0123456789", "relationship": "parent", "area_id": area_id, "pickup_address": "12 Jalan SS2" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.json);
    assert_eq!(r.json["code"], "FEATURE_DISABLED");
    set_flag("feature.proxy_riders", true).await;

    // 2. feature.visitor_passes -> POST /api/events/{id}/visitors
    set_flag("feature.visitor_passes", false).await;
    let r = call(
        &app,
        Method::POST,
        &format!("/api/events/{ev_id}/visitors"),
        Some(&member_ck),
        Some(json!({ "name": "Guest", "phone": "", "pickup_at": ev_starts, "pickup_area_id": area_id, "pickup_address": "5 Road" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.json);
    assert_eq!(r.json["code"], "FEATURE_DISABLED");
    set_flag("feature.visitor_passes", true).await;

    // 3. feature.recurring_schedules -> POST /api/recurring-schedules
    set_flag("feature.recurring_schedules", false).await;
    let r = call(
        &app,
        Method::POST,
        "/api/recurring-schedules",
        Some(&member_ck),
        Some(json!({ "kind": "passenger", "label": "Sunday Ride", "weekday": 0, "pickup_time": "08:30", "area_id": area_id, "pickup_address": "12 Jalan SS2" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.json);
    assert_eq!(r.json["code"], "FEATURE_DISABLED");
    set_flag("feature.recurring_schedules", true).await;

    // 4. feature.live_gps -> POST /api/driver/location
    set_flag("feature.live_gps", false).await;
    let r = call(
        &app,
        Method::POST,
        "/api/driver/location",
        Some(&driver_ck),
        Some(json!({ "lat": 3.11, "lng": 101.62 })),
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.json);
    assert_eq!(r.json["code"], "FEATURE_DISABLED");
    set_flag("feature.live_gps", true).await;

    // 5. feature.auto_arrange -> POST /api/admin/events/{id}/plan/arrange
    set_flag("feature.auto_arrange", false).await;
    let r = call(
        &app,
        Method::POST,
        &format!("/api/admin/events/{ev_id}/plan/arrange"),
        Some(&admin_ck),
        Some(json!({ "draft": [] })),
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.json);
    assert_eq!(r.json["code"], "FEATURE_DISABLED");
    set_flag("feature.auto_arrange", true).await;

    // 6. feature.post_event_reimb -> POST /api/events/{id}/post-event-reimbursements
    set_flag("feature.post_event_reimb", false).await;
    let r = call(
        &app,
        Method::POST,
        &format!("/api/events/{ev_id}/post-event-reimbursements"),
        Some(&admin_ck),
        Some(json!({ "claims": [] })),
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.json);
    assert_eq!(r.json["code"], "FEATURE_DISABLED");
    set_flag("feature.post_event_reimb", true).await;
}

#[tokio::test]
async fn phase2_recurring_schedules_cap_totp_reauth_and_last_credential_guard() {
    let (app, st) = setup().await;
    let member_ck = login(&st, "member@example.org").await;
    let driver_ck = login(&st, "driver@example.org").await;
    let member_id = id_of(&st, "member@example.org").await;
    let area_id: i64 = sqlx::query_scalar("SELECT id FROM areas ORDER BY id LIMIT 1")
        .fetch_one(&st.db)
        .await
        .unwrap();

    // 1. Recurring schedule cap at 20 per user
    for i in 0..20 {
        let res = call(
            &app,
            Method::POST,
            "/api/recurring-schedules",
            Some(&driver_ck),
            Some(json!({
                "kind": "driver",
                "label": format!("Schedule {i}"),
                "weekday": i % 7,
                "pickup_time": "08:30",
                "area_id": area_id,
                "pickup_address": "12 Jalan SS2",
                "destination": "Grace Sanctuary",
                "notes": format!("Schedule {i}")
            })),
        )
        .await;
        assert_eq!(res.status, StatusCode::OK, "create {i}: {}", res.json);
    }
    let over_cap = call(
        &app,
        Method::POST,
        "/api/recurring-schedules",
        Some(&driver_ck),
        Some(json!({
            "kind": "driver",
            "label": "Over cap",
            "weekday": 0,
            "pickup_time": "08:30",
            "area_id": area_id,
            "pickup_address": "12 Jalan SS2"
        })),
    )
    .await;
    assert_eq!(
        over_cap.status,
        StatusCode::BAD_REQUEST,
        "{}",
        over_cap.json
    );

    // 2. Last sign-in method guard: give member 1 passkey only (no password/Google/biometric), verify deletion blocked
    sqlx::query("UPDATE users SET password_hash = NULL WHERE id = $1")
        .bind(member_id)
        .execute(&st.db)
        .await
        .unwrap();
    sqlx::query("DELETE FROM oauth_accounts WHERE user_id = $1")
        .bind(member_id)
        .execute(&st.db)
        .await
        .unwrap();
    sqlx::query("DELETE FROM biometric_credentials WHERE user_id = $1")
        .bind(member_id)
        .execute(&st.db)
        .await
        .unwrap();
    sqlx::query("DELETE FROM passkeys WHERE user_id = $1")
        .bind(member_id)
        .execute(&st.db)
        .await
        .unwrap();
    let pk_id: i64 = sqlx::query_scalar(
        "INSERT INTO passkeys (user_id, cred_id, passkey, label, created_at)
         VALUES ($1, 'dummy-cred-1', '{}', 'Only Passkey', $2) RETURNING id",
    )
    .bind(member_id)
    .bind(grace_ride::util::now())
    .fetch_one(&st.db)
    .await
    .unwrap();
    // Make session recent so recent_sign_in check passes and we hit CannotDeleteLastSignInMethod
    sqlx::query("UPDATE sessions SET created_at = $1, mfa_ok = 1 WHERE user_id = $2")
        .bind(grace_ride::util::now())
        .bind(member_id)
        .execute(&st.db)
        .await
        .unwrap();

    let del_last = call(
        &app,
        Method::DELETE,
        &format!("/api/auth/passkeys/{pk_id}"),
        Some(&member_ck),
        None,
    )
    .await;
    assert_eq!(
        del_last.status,
        StatusCode::BAD_REQUEST,
        "{}",
        del_last.json
    );
    assert_eq!(del_last.json["code"], "CANNOT_DELETE_LAST_SIGN_IN_METHOD");

    // 3. TOTP setup/enable + POST /api/auth/totp/reauth refreshes last_reauth_at
    let setup_res = call(
        &app,
        Method::POST,
        "/api/auth/totp/setup",
        Some(&member_ck),
        None,
    )
    .await;
    assert_eq!(setup_res.status, StatusCode::OK, "{}", setup_res.json);
    let secret_b32 = setup_res.json["secret"].as_str().unwrap().to_string();
    let totp = totp_rs::Builder::new()
        .with_secret(totp_rs::Secret::try_from_base32(&secret_b32).unwrap())
        .with_issuer(Some("GraceRide"))
        .with_account_name("member@example.org")
        .build()
        .unwrap();
    let code = totp.generate_current().to_string();
    let en = call(
        &app,
        Method::POST,
        "/api/auth/totp/enable",
        Some(&member_ck),
        Some(json!({ "code": code })),
    )
    .await;
    assert_eq!(en.status, StatusCode::OK, "{}", en.json);
    let member_ck = en
        .headers
        .get(axum::http::header::SET_COOKIE)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(';').next())
        .map(str::to_string)
        .unwrap_or(member_ck);

    // Expire created_at and verify totp/reauth succeeds using a backup code and refreshes created_at
    let backup = en.json["backup_codes"][0].as_str().unwrap().to_string();
    sqlx::query("UPDATE sessions SET created_at = $1 WHERE user_id = $2")
        .bind(grace_ride::util::minutes_ago(60))
        .bind(member_id)
        .execute(&st.db)
        .await
        .unwrap();
    let reauth = call(
        &app,
        Method::POST,
        "/api/auth/totp/reauth",
        Some(&member_ck),
        Some(json!({ "code": backup })),
    )
    .await;
    assert_eq!(reauth.status, StatusCode::OK, "{}", reauth.json);
    assert_eq!(reauth.json["ok"], true);
}

#[tokio::test]
async fn phase2_settings_push_ssrf_outbox_apple_and_erasure() {
    let (app, st) = setup().await;
    let admin_ck = login(&st, "admin@example.org").await;
    let member_ck = login(&st, "member@example.org").await;
    let member_id = id_of(&st, "member@example.org").await;

    // 1. Dynamic setting_definitions validation & max_reimbursement_cents update
    let defs = call(
        &app,
        Method::GET,
        "/api/admin/settings/definitions",
        Some(&admin_ck),
        None,
    )
    .await;
    assert_eq!(defs.status, StatusCode::OK, "{}", defs.json);
    assert!(defs.json["definitions"]
        .as_array()
        .unwrap()
        .iter()
        .any(|d| d["key"] == "max_reimbursement_cents"));

    let bad_upd = call(
        &app,
        Method::PUT,
        "/api/admin/settings/system",
        Some(&admin_ck),
        Some(json!({ "max_reimbursement_cents": "-10" })),
    )
    .await;
    assert_eq!(bad_upd.status, StatusCode::BAD_REQUEST, "{}", bad_upd.json);

    let ok_upd = call(
        &app,
        Method::PUT,
        "/api/admin/settings/system",
        Some(&admin_ck),
        Some(json!({ "max_reimbursement_cents": "45000" })),
    )
    .await;
    assert_eq!(ok_upd.status, StatusCode::OK, "{}", ok_upd.json);

    // 2. UnifiedPush SSRF rejection for private/loopback URL
    let reg_ssrf = call(
        &app,
        Method::POST,
        "/api/push/mobile-token",
        Some(&member_ck),
        Some(json!({
            "platform": "android",
            "provider": "unifiedpush",
            "token": "http://169.254.169.254/latest/meta-data",
            "device_label": "Bad Endpoint"
        })),
    )
    .await;
    assert_eq!(
        reg_ssrf.status,
        StatusCode::BAD_REQUEST,
        "{}",
        reg_ssrf.json
    );

    // 3. Outbox failures list + retry
    let fail_id: i64 = sqlx::query_scalar(
        "INSERT INTO notification_deliveries (user_id, channel, category, title, body, status, attempts, last_error, created_at, next_attempt_at)
         VALUES ($1, 'telegram', 'ride', 'Test', 'Body', 'failed', 5, 'timeout', $2, $2) RETURNING id",
    )
    .bind(member_id)
    .bind(grace_ride::util::now())
    .fetch_one(&st.db)
    .await
    .unwrap();
    let list_fail = call(
        &app,
        Method::GET,
        "/api/admin/settings/outbox-failures",
        Some(&admin_ck),
        None,
    )
    .await;
    assert_eq!(list_fail.status, StatusCode::OK, "{}", list_fail.json);
    assert!(list_fail.json["items"]
        .as_array()
        .unwrap()
        .iter()
        .any(|r| r["id"] == fail_id));

    let retry_res = call(
        &app,
        Method::POST,
        &format!("/api/admin/settings/outbox-failures/{fail_id}/retry"),
        Some(&admin_ck),
        None,
    )
    .await;
    assert_eq!(retry_res.status, StatusCode::OK, "{}", retry_res.json);
    let retried_status: String =
        sqlx::query_scalar("SELECT status FROM notification_deliveries WHERE id = $1")
            .bind(fail_id)
            .fetch_one(&st.db)
            .await
            .unwrap();
    assert_eq!(retried_status, "pending");

    // 4. Apple Sign In config & disabled behavior
    let apple_cfg = call(&app, Method::GET, "/api/auth/apple/config", None, None).await;
    assert_eq!(apple_cfg.status, StatusCode::OK, "{}", apple_cfg.json);
    assert_eq!(apple_cfg.json["enabled"], false);
    let apple_native = call(
        &app,
        Method::POST,
        "/api/auth/apple/native",
        None,
        Some(json!({ "id_token": "invalid.jwt.token" })),
    )
    .await;
    assert_ne!(apple_native.status, StatusCode::OK);

    // 5. PDPA erasure-request: blocks last active admin with 409 LAST_ACTIVE_ADMIN, succeeds for member
    // Demote other admins so admin@example.org is the sole active admin in this test
    let admin_id = id_of(&st, "admin@example.org").await;
    sqlx::query("UPDATE users SET status = 'disabled' WHERE id <> $1 AND id <> $2")
        .bind(admin_id)
        .bind(member_id)
        .execute(&st.db)
        .await
        .unwrap();
    let admin_erasure = call(
        &app,
        Method::POST,
        "/api/me/erasure-request",
        Some(&admin_ck),
        Some(json!({ "reason": "Leaving", "deactivate_now": true })),
    )
    .await;
    assert_eq!(
        admin_erasure.status,
        StatusCode::CONFLICT,
        "{}",
        admin_erasure.json
    );
    assert_eq!(admin_erasure.json["code"], "LAST_ACTIVE_ADMIN");

    let member_erasure = call(
        &app,
        Method::POST,
        "/api/me/erasure-request",
        Some(&member_ck),
        Some(json!({ "reason": "Moving away", "deactivate_now": true })),
    )
    .await;
    assert_eq!(
        member_erasure.status,
        StatusCode::OK,
        "{}",
        member_erasure.json
    );
    assert_eq!(member_erasure.json["ok"], true);
    assert_eq!(member_erasure.json["deactivated"], true);

    let (m_status, sess_cnt): (String, i64) = sqlx::query_as(
        "SELECT (SELECT status FROM users WHERE id = $1), (SELECT COUNT(*) FROM sessions WHERE user_id = $1)",
    )
    .bind(member_id)
    .fetch_one(&st.db)
    .await
    .unwrap();
    assert_eq!(m_status, "disabled");
    assert_eq!(sess_cnt, 0);

    let audit_cnt: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM audit_logs WHERE actor_id = $1 AND action = 'pdpa.erasure_request'",
    )
    .bind(member_id)
    .fetch_one(&st.db)
    .await
    .unwrap();
    assert!(audit_cnt >= 1);
}

#[tokio::test]
async fn phase3_session_cache_crypto_rotation_and_storage_thumbs() {
    use axum::{
        body::Body,
        http::{header, Request},
    };
    use http_body_util::BodyExt as _;
    use tower::ServiceExt as _;

    let (app, st) = setup().await;
    let admin_ck = login(&st, "admin@example.org").await;
    let member_ck = login(&st, "member@example.org").await;
    let driver_ck = login(&st, "driver@example.org").await;

    // 1. SessionCache populates on authenticated request and invalidates on system setting change.
    let me_res = call(&app, Method::GET, "/api/auth/me", Some(&member_ck), None).await;
    assert_eq!(me_res.status, StatusCode::OK, "{}", me_res.json);
    assert!(
        !st.session_cache.is_empty(),
        "SessionCache should hold at least 1 entry after /api/auth/me"
    );

    let set_upd = call(
        &app,
        Method::PUT,
        "/api/admin/settings/system",
        Some(&admin_ck),
        Some(json!({ "max_reimbursement_cents": "45000" })),
    )
    .await;
    assert_eq!(set_upd.status, StatusCode::OK, "{}", set_upd.json);
    assert_eq!(
        st.session_cache.len(),
        0,
        "SessionCache must be invalidated on system settings update"
    );

    // 2. Keyring enc:v2 key rotation & legacy enc:v1 fallback + tamper/AAD rejection.
    let k1 = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";
    let k2 = "f0e1d2c3b4a5968778695a4b3c2d1e0f00112233445566778899aabbccddeeff";
    let ring1 = grace_ride::crypto::Keyring::parse_multi(&format!("k1:{k1}")).unwrap();
    let ct_v2 = ring1.encrypt("totp_secret", "JBSWY3DPEHPK3PXP").unwrap();
    assert!(ct_v2.starts_with("enc:v2:k1:"));

    let k1_bytes = grace_ride::crypto::parse_key_material(k1).unwrap();
    let ct_v1 =
        grace_ride::crypto::encrypt_with_key(&k1_bytes, "totp_secret", "LEGACYSECRET").unwrap();
    assert!(ct_v1.starts_with("enc:v1:"));

    let ring2 = grace_ride::crypto::Keyring::parse_multi(&format!("k2:{k2},k1:{k1}")).unwrap();
    assert_eq!(
        ring2.decrypt("totp_secret", &ct_v2, None).unwrap(),
        "JBSWY3DPEHPK3PXP"
    );
    assert_eq!(
        ring2.decrypt("totp_secret", &ct_v1, None).unwrap(),
        "LEGACYSECRET"
    );
    let ct_v2_new = ring2.encrypt("totp_secret", "ROTATED").unwrap();
    assert!(ct_v2_new.starts_with("enc:v2:k2:"));
    assert_eq!(
        ring2.decrypt("totp_secret", &ct_v2_new, None).unwrap(),
        "ROTATED"
    );
    assert!(ring2.decrypt("wrong_ctx", &ct_v2_new, None).is_err());
    assert!(ring2
        .decrypt(
            "totp_secret",
            &ct_v2_new.replacen("enc:v2:k2:", "enc:v2:unknown:", 1),
            None
        )
        .is_err());

    // 3. Storage & thumbnail sidecar caching (?thumb=1 immutable cache + 304 Not Modified).
    const PNG_1X1: [u8; 70] = [
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F,
        0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0xF8,
        0xCF, 0xC0, 0xF0, 0x1F, 0x00, 0x05, 0x00, 0x01, 0xFF, 0x89, 0x99, 0x3D, 0x1D, 0x00, 0x00,
        0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];
    let boundary = "XgrPhase3Png";
    let mut mp_body = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"t.png\"\r\nContent-Type: image/png\r\n\r\n"
    )
    .into_bytes();
    mp_body.extend_from_slice(&PNG_1X1);
    mp_body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

    let up_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/files")
                .header(header::COOKIE, &member_ck)
                .header(header::ORIGIN, common::ORIGIN)
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={boundary}"),
                )
                .body(Body::from(mp_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(up_res.status(), StatusCode::OK);
    let up_json: serde_json::Value =
        serde_json::from_slice(&up_res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    let file_id = up_json["id"].as_i64().unwrap();

    let stored_name: String = sqlx::query_scalar("SELECT stored_name FROM files WHERE id = $1")
        .bind(file_id)
        .fetch_one(&st.db)
        .await
        .unwrap();

    let link_photo = call(
        &app,
        Method::PUT,
        "/api/me",
        Some(&member_ck),
        Some(json!({ "photo_file_id": file_id })),
    )
    .await;
    assert_eq!(link_photo.status, StatusCode::OK, "{}", link_photo.json);

    let full_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/files/{file_id}"))
                .header(header::COOKIE, &driver_ck)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(full_res.status(), StatusCode::OK);
    assert_eq!(
        full_res.headers()[header::CACHE_CONTROL],
        "private, no-cache"
    );

    let thumb_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/files/{file_id}?thumb=1"))
                .header(header::COOKIE, &driver_ck)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(thumb_res.status(), StatusCode::OK);
    assert_eq!(
        thumb_res.headers()[header::CACHE_CONTROL],
        "private, max-age=31536000, immutable"
    );
    let thumb_etag = thumb_res.headers()[header::ETAG]
        .to_str()
        .unwrap()
        .to_string();
    assert!(
        st.storage.exists_thumb(&stored_name).await.unwrap(),
        "sidecar thumbnail must be persisted in FileStorage"
    );

    let not_mod = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/files/{file_id}?thumb=1"))
                .header(header::COOKIE, &driver_ck)
                .header(header::IF_NONE_MATCH, &thumb_etag)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(not_mod.status(), StatusCode::NOT_MODIFIED);
}

#[tokio::test]
async fn phase3_demand_sql_audit_export_and_ops_endpoints() {
    use axum::{
        body::Body,
        http::{header, Request},
    };
    use http_body_util::BodyExt as _;
    use tower::ServiceExt as _;

    let (app, st) = setup().await;
    let admin_ck = login(&st, "admin@example.org").await;
    let member_ck = login(&st, "member@example.org").await;
    let admin_id = id_of(&st, "admin@example.org").await;
    let member_id = id_of(&st, "member@example.org").await;
    let driver_id = id_of(&st, "driver@example.org").await;

    let area_id: i64 = sqlx::query_scalar("SELECT id FROM areas ORDER BY id LIMIT 1")
        .fetch_one(&st.db)
        .await
        .unwrap();
    let group_id: i64 = sqlx::query_scalar("SELECT id FROM groups ORDER BY id LIMIT 1")
        .fetch_one(&st.db)
        .await
        .unwrap();

    // 1. Seed rides in 2026-08 and verify SQL-aggregated demand report.
    let ts = "2026-08-15T09:00";
    sqlx::query(
        "INSERT INTO rides (passenger_id, driver_id, event_id, pickup_at, pickup_area_id, pickup_address, destination, assistance, leg, is_proxy, as_group_id, seats, status, created_at, updated_at)
         VALUES ($1, $2, NULL, $3, $4, '10 Jalan Grace', 'Church', 'wheelchair', 'return', 1, $5, 2, 'confirmed', $3, $3)",
    )
    .bind(member_id)
    .bind(driver_id)
    .bind(ts)
    .bind(area_id)
    .bind(group_id)
    .execute(&st.db)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO rides (passenger_id, driver_id, event_id, pickup_at, pickup_area_id, pickup_address, destination, seats, status, created_at, updated_at)
         VALUES ($1, NULL, NULL, $2, $3, '12 Jalan Hope', 'Church', 1, 'pending_driver', $2, $2)",
    )
    .bind(member_id)
    .bind(ts)
    .bind(area_id)
    .execute(&st.db)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO rides (passenger_id, driver_id, event_id, pickup_at, pickup_area_id, pickup_address, destination, seats, status, created_at, updated_at)
         VALUES ($1, NULL, NULL, $2, $3, '14 Jalan Joy', 'Church', 1, 'cancelled', $2, $2)",
    )
    .bind(member_id)
    .bind(ts)
    .bind(area_id)
    .execute(&st.db)
    .await
    .unwrap();

    let demand = call(
        &app,
        Method::GET,
        "/api/admin/reports/demand?month=2026-08",
        Some(&admin_ck),
        None,
    )
    .await;
    assert_eq!(demand.status, StatusCode::OK, "{}", demand.json);
    assert_eq!(demand.json["totals"]["total_requests"], 2);
    assert_eq!(demand.json["totals"]["fulfilled"], 1);
    assert_eq!(demand.json["totals"]["unfilled"], 1);
    assert_eq!(demand.json["totals"]["cancelled_total"], 1);
    assert_eq!(demand.json["totals"]["cancelled_unassigned"], 1);
    assert_eq!(demand.json["totals"]["wheelchair_requests"], 1);
    assert_eq!(demand.json["totals"]["return_requests"], 1);
    assert_eq!(demand.json["totals"]["proxy_rides"], 1);
    assert_eq!(demand.json["totals"]["seats_unfilled"], 1);
    assert!(!demand.json["by_area"].as_array().unwrap().is_empty());
    assert!(!demand.json["by_slot"].as_array().unwrap().is_empty());
    assert!(!demand.json["by_group"].as_array().unwrap().is_empty());

    // 2. Audit CSV export formula neutralization & self-audit row.
    grace_ride::util::audit(
        &st.db,
        Some(admin_id),
        "test.formula",
        "user",
        Some(admin_id),
        "=CMD|' /C calc'!A0",
    )
    .await;

    let exp_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/admin/audit/export")
                .header(header::COOKIE, &admin_ck)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(exp_res.status(), StatusCode::OK);
    let csv_bytes = exp_res.into_body().collect().await.unwrap().to_bytes();
    let csv_text = String::from_utf8(csv_bytes.to_vec()).unwrap();
    assert!(
        csv_text.contains("'=CMD"),
        "CSV formula payload must be neutralized with leading single quote: {csv_text}"
    );

    let export_audit_cnt: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM audit_logs WHERE actor_id = $1 AND action = 'audit.export'",
    )
    .bind(admin_id)
    .fetch_one(&st.db)
    .await
    .unwrap();
    assert!(export_audit_cnt >= 1);

    // 3. Health & observability endpoints (/api/health, /api/admin/health/detail, /api/admin/metrics).
    let health = call(&app, Method::GET, "/api/health", None, None).await;
    assert_eq!(health.status, StatusCode::OK, "{}", health.json);
    assert_eq!(health.json["status"], "ok");
    assert_eq!(health.json["db"], true);
    assert!(health.json["db_latency_ms"].is_number());
    assert!(health.json["uptime_secs"].is_number());

    let detail_forbidden = call(
        &app,
        Method::GET,
        "/api/admin/health/detail",
        Some(&member_ck),
        None,
    )
    .await;
    assert_eq!(detail_forbidden.status, StatusCode::FORBIDDEN);

    let detail = call(
        &app,
        Method::GET,
        "/api/admin/health/detail",
        Some(&admin_ck),
        None,
    )
    .await;
    assert_eq!(detail.status, StatusCode::OK, "{}", detail.json);
    for key in [
        "pool",
        "sse_connections",
        "session_cache_entries",
        "outbox",
        "files_storage_bytes",
        "attestation_crl",
        "codes_etag",
    ] {
        assert!(detail.json.get(key).is_some(), "missing {key}");
    }

    let metrics_forbidden = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/admin/metrics")
                .header(header::COOKIE, &member_ck)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(metrics_forbidden.status(), StatusCode::FORBIDDEN);

    let metrics_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/admin/metrics")
                .header(header::COOKIE, &admin_ck)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(metrics_res.status(), StatusCode::OK);
    assert_eq!(
        metrics_res.headers()[header::CONTENT_TYPE],
        "text/plain; version=0.0.4; charset=utf-8"
    );
    let metrics_text = String::from_utf8(
        metrics_res
            .into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .to_vec(),
    )
    .unwrap();
    for needle in [
        "graceride_up 1",
        "graceride_db_pool_connections",
        "graceride_session_cache_entries",
        "graceride_files_storage_bytes",
    ] {
        assert!(
            metrics_text.contains(needle),
            "metrics output missing {needle}: {metrics_text}"
        );
    }
}
