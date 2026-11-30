//! Bulk member approval must not apply stale directory data.
mod common;

use axum::http::{Method, StatusCode};
use common::*;
use serde_json::json;

async fn uid(st: &grace_ride::state::AppState, email: &str) -> i64 {
    sqlx::query_scalar("SELECT id FROM users WHERE email=$1")
        .bind(email)
        .fetch_one(&st.db)
        .await
        .unwrap()
}

#[tokio::test]
async fn bulk_approval_rejects_a_member_whose_pending_status_changed() {
    let (app, st) = setup().await;
    let admin = login(&st, "admin@example.org").await;
    let member_id = uid(&st, "member@example.org").await;
    sqlx::query("UPDATE users SET status='pending', roles='' WHERE id=$1")
        .bind(member_id)
        .execute(&st.db)
        .await
        .unwrap();

    // Another authorized coordinator changes the member after the bulk page was loaded.
    let concurrent = call(
        &app,
        Method::PUT,
        &format!("/api/admin/users/{member_id}"),
        Some(&admin),
        Some(json!({"roles":["driver"],"status":"disabled"})),
    )
    .await;
    assert_eq!(concurrent.status, StatusCode::OK, "{}", concurrent.json);

    // The stale bulk request carries the old role array; the new precondition must
    // reject it before it can reactivate the account or restore those stale roles.
    let stale = call(
        &app,
        Method::PUT,
        &format!("/api/admin/users/{member_id}"),
        Some(&admin),
        Some(json!({"roles":[],"status":"active","pending_only":true})),
    )
    .await;
    assert_eq!(stale.status, StatusCode::CONFLICT, "{}", stale.json);

    let (status, roles): (String, String) =
        sqlx::query_as("SELECT status, roles FROM users WHERE id=$1")
            .bind(member_id)
            .fetch_one(&st.db)
            .await
            .unwrap();
    assert_eq!(status, "disabled");
    assert_eq!(roles, "driver");
}

#[tokio::test]
async fn bulk_approval_activates_only_pending_and_preserves_locked_roles_when_omitted() {
    let (app, st) = setup().await;
    let admin = login(&st, "admin@example.org").await;
    let member_id = uid(&st, "member@example.org").await;
    // Seed a synthetic pending account with a role changed after the coordinator's
    // directory view was loaded. This models a legitimate concurrent role edit.
    sqlx::query("UPDATE users SET status='pending', roles='driver' WHERE id=$1")
        .bind(member_id)
        .execute(&st.db)
        .await
        .unwrap();

    let approved = call(
        &app,
        Method::PUT,
        &format!("/api/admin/users/{member_id}"),
        Some(&admin),
        Some(json!({"status":"active","pending_only":true})),
    )
    .await;
    assert_eq!(approved.status, StatusCode::OK, "{}", approved.json);

    let (status, roles): (String, String) =
        sqlx::query_as("SELECT status, roles FROM users WHERE id=$1")
            .bind(member_id)
            .fetch_one(&st.db)
            .await
            .unwrap();
    assert_eq!(status, "active");
    assert_eq!(roles, "driver");
}
