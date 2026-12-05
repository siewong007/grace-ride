//! End-to-end NIST SP 800-63-4 / SP 800-63B-4 & SP 800-52 Rev. 2 compliance tests.

mod common;

use axum::http::{Method, StatusCode};
use grace_ride::{auth::hash_token, routes::auth::TERMS_VERSION, util::minutes_ago};
use serde_json::json;

use common::{call, cookie_from, login, setup, totp_code, PW};

#[tokio::test]
async fn password_policy_nfc_and_blocklist_on_set() {
    let (app, st) = setup().await;
    let member_cookie = login(&st, "member@example.org").await;

    // 1. Rejects passwords under 15 characters with PASSWORD_TOO_SHORT.
    let short_res = call(
        &app,
        Method::POST,
        "/api/auth/password",
        Some(&member_cookie),
        Some(json!({ "current": PW, "new_password": "fourteen chars" })),
    )
    .await;
    assert_eq!(
        short_res.status,
        StatusCode::BAD_REQUEST,
        "{}",
        short_res.json
    );
    assert_eq!(short_res.json["code"], "PASSWORD_TOO_SHORT");

    // 2. Rejects breached and context-specific secrets (stays within 5 reqs/300s rate limit).
    for compromised in ["password1234567", "GraceRideIsGreat!"] {
        let res = call(
            &app,
            Method::POST,
            "/api/auth/password",
            Some(&member_cookie),
            Some(json!({ "current": PW, "new_password": compromised })),
        )
        .await;
        assert_eq!(
            res.status,
            StatusCode::BAD_REQUEST,
            "{compromised}: {}",
            res.json
        );
        assert_eq!(
            res.json["code"], "PASSWORD_COMPROMISED",
            "expected PASSWORD_COMPROMISED for {compromised}"
        );
    }

    // 3. Accepts >= 15-char lowercase passphrase with spaces (no composition rules).
    let passphrase = "morning cedar lantern walk";
    let ok_set = call(
        &app,
        Method::POST,
        "/api/auth/password",
        Some(&member_cookie),
        Some(json!({ "current": PW, "new_password": passphrase })),
    )
    .await;
    assert_eq!(ok_set.status, StatusCode::OK, "{}", ok_set.json);

    let login_passphrase = call(
        &app,
        Method::POST,
        "/api/auth/login",
        None,
        Some(json!({ "email": "member@example.org", "password": passphrase })),
    )
    .await;
    assert_eq!(
        login_passphrase.status,
        StatusCode::OK,
        "{}",
        login_passphrase.json
    );
    let sess2 = cookie_from(&login_passphrase).unwrap();

    // 4. Unicode NFC equivalence: NFD set validates & logs in with NFC form.
    let nfd = "cafe\u{0301} au lait riverwalk";
    let nfc = "caf\u{00e9} au lait riverwalk";
    let ok_nfd = call(
        &app,
        Method::POST,
        "/api/auth/password",
        Some(&sess2),
        Some(json!({ "current": passphrase, "new_password": nfd })),
    )
    .await;
    assert_eq!(ok_nfd.status, StatusCode::OK, "{}", ok_nfd.json);

    let login_nfc = call(
        &app,
        Method::POST,
        "/api/auth/login",
        None,
        Some(json!({ "email": "member@example.org", "password": nfc })),
    )
    .await;
    assert_eq!(login_nfc.status, StatusCode::OK, "{}", login_nfc.json);
}

#[tokio::test]
async fn google_password_reset_enforces_policy_before_consuming_token() {
    let (app, st) = setup().await;
    // Google-verified password-reset completion enforces the same policy before consuming the token.
    let uid: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email = 'member@example.org'")
        .fetch_one(&st.db)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO oauth_accounts (user_id, provider, provider_user_id, email)
         VALUES ($1, 'google', 'sub-nist-reset-1', 'member@example.org')
         ON CONFLICT DO NOTHING",
    )
    .bind(uid)
    .execute(&st.db)
    .await
    .unwrap();

    let raw_reset = "nistrst0123456789abcdefghijklmnopqrstuvwxyz01234";
    assert_eq!(raw_reset.len(), 48);
    sqlx::query(
        "INSERT INTO password_reset_tokens (token_hash, user_id, expires_at, created_at)
         VALUES ($1, $2, '2099-01-01T00:00:00', app_now())",
    )
    .bind(hash_token(raw_reset))
    .bind(uid)
    .execute(&st.db)
    .await
    .unwrap();
    let reset_cookie = format!("gr_pw_reset={raw_reset}");

    let bad_short_reset = call(
        &app,
        Method::POST,
        "/api/auth/password-reset/complete",
        Some(&reset_cookie),
        Some(json!({ "new_password": "shortpass12345" })),
    )
    .await;
    assert_eq!(bad_short_reset.status, StatusCode::BAD_REQUEST);
    assert_eq!(bad_short_reset.json["code"], "PASSWORD_TOO_SHORT");

    // Token must still be valid because policy validation occurs before consumption.
    let status_res = call(
        &app,
        Method::GET,
        "/api/auth/password-reset/status",
        Some(&reset_cookie),
        None,
    )
    .await;
    assert_eq!(status_res.status, StatusCode::OK);
    assert_eq!(status_res.json["valid"], true);

    let bad_breached_reset = call(
        &app,
        Method::POST,
        "/api/auth/password-reset/complete",
        Some(&reset_cookie),
        Some(json!({ "new_password": "password1234567" })),
    )
    .await;
    assert_eq!(bad_breached_reset.status, StatusCode::BAD_REQUEST);
    assert_eq!(bad_breached_reset.json["code"], "PASSWORD_COMPROMISED");

    let ok_reset = call(
        &app,
        Method::POST,
        "/api/auth/password-reset/complete",
        Some(&reset_cookie),
        Some(json!({ "new_password": "cedar river bridge lantern" })),
    )
    .await;
    assert_eq!(ok_reset.status, StatusCode::OK, "{}", ok_reset.json);
}

#[tokio::test]
async fn consecutive_login_failure_cap_blocks_across_15_minute_windows() {
    let (app, st) = setup().await;
    let old_ts = minutes_ago(60);
    for _ in 0..25 {
        sqlx::query("INSERT INTO login_failures (email, ip, created_at) VALUES ($1, $2, $3)")
            .bind("member@example.org")
            .bind("127.0.0.1")
            .bind(&old_ts)
            .execute(&st.db)
            .await
            .unwrap();
    }

    let res = call(
        &app,
        Method::POST,
        "/api/auth/login",
        None,
        Some(json!({ "email": "member@example.org", "password": PW })),
    )
    .await;
    assert_eq!(res.status, StatusCode::TOO_MANY_REQUESTS, "{}", res.json);
    assert_eq!(res.json["code"], "TOO_MANY_FAILED_LOGINS");
}

#[tokio::test]
async fn urgent_security_alerts_emitted_on_auth_and_recovery_events() {
    let (app, st) = setup().await;
    let cookie = login(&st, "member@example.org").await;
    let uid: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email = 'member@example.org'")
        .fetch_one(&st.db)
        .await
        .unwrap();

    // 1. Password change
    let set_pw = call(
        &app,
        Method::POST,
        "/api/auth/password",
        Some(&cookie),
        Some(json!({ "current": PW, "new_password": "riverwalk cedar morning lantern" })),
    )
    .await;
    assert_eq!(set_pw.status, StatusCode::OK, "{}", set_pw.json);

    // 2. TOTP setup + enable
    let setup_res = call(
        &app,
        Method::POST,
        "/api/auth/totp/setup",
        Some(&cookie),
        None,
    )
    .await;
    assert_eq!(setup_res.status, StatusCode::OK, "{}", setup_res.json);
    let secret = setup_res.json["secret"].as_str().unwrap().to_string();
    let code = totp_code(&secret, "member@example.org");
    let enable_res = call(
        &app,
        Method::POST,
        "/api/auth/totp/enable",
        Some(&cookie),
        Some(json!({ "code": code })),
    )
    .await;
    assert_eq!(enable_res.status, StatusCode::OK, "{}", enable_res.json);

    // TOTP enable rotates the session cookie; use the rotated session to regenerate backup codes.
    let rotated_cookie = cookie_from(&enable_res).unwrap();
    let regen_res = call(
        &app,
        Method::POST,
        "/api/auth/totp/backup-codes/regenerate",
        Some(&rotated_cookie),
        None,
    )
    .await;
    assert_eq!(regen_res.status, StatusCode::OK, "{}", regen_res.json);

    // 3. Recovery request
    let rec_res = call(
        &app,
        Method::POST,
        "/api/auth/recovery-request",
        None,
        Some(json!({ "email": "member@example.org", "reason": "Lost passkey device" })),
    )
    .await;
    assert_eq!(rec_res.status, StatusCode::OK, "{}", rec_res.json);

    let events: Vec<(String, String, String, String)> = sqlx::query_as(
        "SELECT event_type, priority, link, category
         FROM notifications
         WHERE user_id = $1 AND event_type LIKE 'security.%'
         ORDER BY id",
    )
    .bind(uid)
    .fetch_all(&st.db)
    .await
    .unwrap();

    for expected_event in [
        "security.password_changed",
        "security.totp_enabled",
        "security.backup_codes_regenerated",
        "security.recovery_requested",
    ] {
        assert!(
            events.iter().any(|(ev, pri, link, cat)| {
                ev == expected_event
                    && pri == "urgent"
                    && link == "/me?section=security"
                    && cat == "general"
            }),
            "missing urgent security alert {expected_event} in {events:?}"
        );
    }
}

#[tokio::test]
async fn privileged_aal2_idle_lock_ceiling_and_active_sessions_count() {
    let (app, st) = setup().await;
    let admin_cookie = login(&st, "admin@example.org").await;

    // 1. Privileged staff cannot disable auto-lock (-1) or set > 60 minutes.
    for invalid in [-1, 61, 90] {
        let res = call(
            &app,
            Method::PUT,
            "/api/me",
            Some(&admin_cookie),
            Some(json!({ "auto_lock_mins": invalid })),
        )
        .await;
        assert_eq!(
            res.status,
            StatusCode::BAD_REQUEST,
            "mins={invalid}: {}",
            res.json
        );
        assert_eq!(res.json["code"], "PRIVILEGED_IDLE_LOCK_REQUIRED");
    }

    let ok_staff = call(
        &app,
        Method::PUT,
        "/api/me",
        Some(&admin_cookie),
        Some(json!({ "auto_lock_mins": 30 })),
    )
    .await;
    assert_eq!(ok_staff.status, StatusCode::OK, "{}", ok_staff.json);

    // 2. Regular AAL1 members can still set auto_lock_mins = -1.
    let member_cookie_1 = login(&st, "member@example.org").await;
    let ok_member = call(
        &app,
        Method::PUT,
        "/api/me",
        Some(&member_cookie_1),
        Some(json!({ "auto_lock_mins": -1 })),
    )
    .await;
    assert_eq!(ok_member.status, StatusCode::OK, "{}", ok_member.json);

    // 3. Organization session_timeout_mins = 240 still caps privileged staff at 60m on server.
    call(
        &app,
        Method::PUT,
        "/api/me",
        Some(&admin_cookie),
        Some(json!({ "auto_lock_mins": 0 })),
    )
    .await;
    sqlx::query("UPDATE system_settings SET value = '240' WHERE key = 'session_timeout_mins'")
        .execute(&st.db)
        .await
        .unwrap();

    // Ensure admin has an unlock factor enabled (dev_mode is also true in setup, but bind a TOTP/passkey check cleanly).
    let raw_tok = admin_cookie.split_once('=').unwrap().1;
    sqlx::query("UPDATE sessions SET last_seen_at = $1 WHERE token = $2")
        .bind(minutes_ago(61))
        .bind(hash_token(raw_tok))
        .execute(&st.db)
        .await
        .unwrap();

    let locked_res = call(&app, Method::GET, "/api/rides", Some(&admin_cookie), None).await;
    assert_eq!(locked_res.status, StatusCode::LOCKED, "{}", locked_res.json);
    assert_eq!(locked_res.json["code"], "SESSION_LOCKED");

    // 4. active_sessions_count reflects concurrent non-expired sessions and decrements on logout.
    let member_cookie_2 = login(&st, "member@example.org").await;
    let me_two = call(
        &app,
        Method::GET,
        "/api/auth/me",
        Some(&member_cookie_1),
        None,
    )
    .await;
    assert_eq!(me_two.status, StatusCode::OK);
    assert_eq!(me_two.json["active_sessions_count"], 2);

    let out = call(
        &app,
        Method::POST,
        "/api/auth/logout",
        Some(&member_cookie_2),
        None,
    )
    .await;
    assert_eq!(out.status, StatusCode::OK);
    let me_one = call(
        &app,
        Method::GET,
        "/api/auth/me",
        Some(&member_cookie_1),
        None,
    )
    .await;
    assert_eq!(me_one.status, StatusCode::OK);
    assert_eq!(me_one.json["active_sessions_count"], 1);
}

#[tokio::test]
async fn terms_version_4_requires_reacceptance_from_v3_accounts() {
    assert_eq!(TERMS_VERSION, 4);
    let (app, st) = setup().await;
    let cookie = login(&st, "member@example.org").await;

    sqlx::query("UPDATE users SET terms_version = 3 WHERE email = 'member@example.org'")
        .execute(&st.db)
        .await
        .unwrap();

    let me_v3 = call(&app, Method::GET, "/api/auth/me", Some(&cookie), None).await;
    assert_eq!(me_v3.status, StatusCode::OK);
    assert_eq!(me_v3.json["terms_accepted"], false);
    assert_eq!(me_v3.json["terms_version"], 4);

    let blocked = call(&app, Method::GET, "/api/rides", Some(&cookie), None).await;
    assert_eq!(blocked.status, StatusCode::FORBIDDEN, "{}", blocked.json);
    assert_eq!(blocked.json["code"], "TERMS_REQUIRED");

    let accept = call(
        &app,
        Method::POST,
        "/api/auth/terms",
        Some(&cookie),
        Some(json!({ "accepted": true })),
    )
    .await;
    assert_eq!(accept.status, StatusCode::OK, "{}", accept.json);

    let me_v4 = call(&app, Method::GET, "/api/auth/me", Some(&cookie), None).await;
    assert_eq!(me_v4.json["terms_accepted"], true);
    let unblocked = call(&app, Method::GET, "/api/rides", Some(&cookie), None).await;
    assert_eq!(unblocked.status, StatusCode::OK, "{}", unblocked.json);
}
