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
