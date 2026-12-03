mod common;

use axum::{
    http::{header, Method, StatusCode},
    Router,
};
use common::{call, login, setup, ORIGIN};
use serde_json::{json, Value};
use webauthn_authenticator_rs::{
    prelude::{Url, WebauthnAuthenticator},
    softpasskey::SoftPasskey,
};

async fn post(app: &Router, path: &str, cookie: Option<&str>, body: Value) -> common::Res {
    call(app, Method::POST, path, cookie, Some(body)).await
}

#[tokio::test]
async fn reset_replaces_passkeys_only_after_verified_enrollment() {
    let (app, st) = setup().await;
    let member = login(&st, "member@example.org").await;
    let admin = login(&st, "admin@example.org").await;
    let user_id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE email='member@example.org'")
        .fetch_one(&st.db)
        .await
        .unwrap();
    let issue = format!("/api/admin/users/{user_id}/passkey-reset");
    let start_path = "/api/auth/passkey/reset/start";
    let finish_path = "/api/auth/passkey/reset/finish";

    let original = post(
        &app,
        "/api/auth/passkey/register/start",
        Some(&member),
        json!({}),
    )
    .await;
    assert_eq!(original.status, StatusCode::OK, "{}", original.json);
    let origin = Url::parse(ORIGIN).unwrap();
    let old_credential = SoftPasskey::new(true)
        .do_registration(
            origin.clone(),
            serde_json::from_value(original.json["options"].clone()).unwrap(),
        )
        .unwrap();
    let registered = post(&app, "/api/auth/passkey/register/finish", Some(&member), json!({
        "challenge_id": original.json["challenge_id"], "credential": old_credential, "label": "Old key"
    })).await;
    assert_eq!(registered.status, StatusCode::OK, "{}", registered.json);
    let locked = common::cookie_from(&registered).expect("session rotated on normal enrollment");
    assert_eq!(
        post(&app, &issue, Some(&locked), json!({})).await.status,
        StatusCode::FORBIDDEN
    );

    let issue_link = || async {
        let res = post(&app, &issue, Some(&admin), json!({})).await;
        assert_eq!(res.status, StatusCode::OK, "{}", res.json);
        assert_eq!(res.headers[header::CACHE_CONTROL], "no-store");
        res.json["url"]
            .as_str()
            .unwrap()
            .split_once('#')
            .unwrap()
            .1
            .to_owned()
    };
    sqlx::query("UPDATE sessions SET locked_at=$1 WHERE user_id=$2")
        .bind(grace_ride::util::now())
        .bind(user_id)
        .execute(&st.db)
        .await
        .unwrap();

    let expired = issue_link().await;
    sqlx::query("UPDATE passkey_resets SET expires_at=$1 WHERE user_id=$2")
        .bind(grace_ride::util::minutes_ago(1))
        .bind(user_id)
        .execute(&st.db)
        .await
        .unwrap();
    assert_eq!(
        post(&app, start_path, Some(&locked), json!({"token": expired}))
            .await
            .status,
        StatusCode::BAD_REQUEST,
    );

    let obsolete = issue_link().await;
    let token = issue_link().await;
    let stored: String =
        sqlx::query_scalar("SELECT token_hash FROM passkey_resets WHERE user_id=$1")
            .bind(user_id)
            .fetch_one(&st.db)
            .await
            .unwrap();
    assert_eq!(stored, grace_ride::auth::hash_token(&token));
    assert_eq!(
        post(&app, start_path, None, json!({"token": obsolete}))
            .await
            .status,
        StatusCode::BAD_REQUEST
    );
    let start = post(&app, start_path, Some(&locked), json!({"token": token})).await;
    assert_eq!(start.status, StatusCode::OK, "{}", start.json);
    assert!(!start.headers.contains_key(header::SET_COOKIE));

    let new_credential = SoftPasskey::new(true)
        .do_registration(
            origin.clone(),
            serde_json::from_value(start.json["options"].clone()).unwrap(),
        )
        .unwrap();
    let body = json!({"token": token, "challenge_id": start.json["challenge_id"], "credential": new_credential});
    let labels = || async {
        sqlx::query_scalar::<_, String>("SELECT label FROM passkeys WHERE user_id=$1")
            .bind(user_id)
            .fetch_all(&st.db)
            .await
            .unwrap()
    };
    assert_eq!(labels().await, ["Old key"]);

    let second = post(&app, start_path, None, json!({"token": token})).await;
    assert_eq!(second.status, StatusCode::OK, "{}", second.json);
    let mut incorrect = body.clone();
    incorrect["challenge_id"] = second.json["challenge_id"].clone();
    assert_eq!(
        post(&app, finish_path, None, incorrect).await.status,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(labels().await, ["Old key"]);

    let concurrent = post(&app, start_path, None, json!({"token": token})).await;
    assert_eq!(concurrent.status, StatusCode::OK, "{}", concurrent.json);
    let other_credential = SoftPasskey::new(true)
        .do_registration(
            origin,
            serde_json::from_value(concurrent.json["options"].clone()).unwrap(),
        )
        .unwrap();
    let other_body = json!({
        "token": token,
        "challenge_id": concurrent.json["challenge_id"],
        "credential": other_credential,
    });
    let (first, second) = tokio::join!(
        post(&app, finish_path, Some(&locked), body),
        post(&app, finish_path, None, other_body),
    );
    let (finished, rejected) = if first.status == StatusCode::OK {
        (first, second)
    } else {
        (second, first)
    };
    assert_eq!(finished.status, StatusCode::OK, "{}", finished.json);
    assert_eq!(
        rejected.status,
        StatusCode::BAD_REQUEST,
        "{}",
        rejected.json
    );
    assert!(!finished.headers.contains_key(header::SET_COOKIE));
    let sessions: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sessions WHERE user_id=$1")
        .bind(user_id)
        .fetch_one(&st.db)
        .await
        .unwrap();
    assert_eq!(sessions, 0);
    let remaining = labels().await;
    assert_eq!(remaining.len(), 1);
    assert_ne!(remaining[0], "Old key");
    assert_eq!(
        post(&app, start_path, None, json!({"token": token}))
            .await
            .status,
        StatusCode::BAD_REQUEST
    );
}

#[tokio::test]
async fn privileged_reset_needs_two_eligible_leaders() {
    let (app, st) = setup().await;
    let president = login(&st, "president@example.org").await;
    let root = login(&st, "superadmin@example.org").await;
    let admin = login(&st, "admin@example.org").await;
    let user_id: i64 =
        sqlx::query_scalar("SELECT id FROM users WHERE email='vicepresident@example.org'")
            .fetch_one(&st.db)
            .await
            .unwrap();
    let issue = format!("/api/admin/users/{user_id}/passkey-reset");
    let first = post(&app, &issue, Some(&president), json!({})).await;
    assert_eq!(first.status, StatusCode::OK, "{}", first.json);
    assert_eq!(first.json["awaiting_second"], true);
    assert!(first.json["url"].is_null());
    assert_eq!(
        post(&app, &issue, Some(&president), json!({})).await.status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        post(&app, &issue, Some(&admin), json!({})).await.status,
        StatusCode::FORBIDDEN
    );
    let second = post(&app, &issue, Some(&root), json!({})).await;
    assert_eq!(second.status, StatusCode::OK, "{}", second.json);
    let token = second.json["url"]
        .as_str()
        .unwrap()
        .split_once('#')
        .unwrap()
        .1;
    sqlx::query("UPDATE users SET status='disabled' WHERE email='president@example.org'")
        .execute(&st.db)
        .await
        .unwrap();
    let invalidated = post(
        &app,
        "/api/auth/passkey/reset/start",
        None,
        json!({"token": token}),
    )
    .await;
    assert_eq!(
        invalidated.status,
        StatusCode::BAD_REQUEST,
        "{}",
        invalidated.json
    );
}
