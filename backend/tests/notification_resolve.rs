//! Notifications clear themselves once the task behind them is handled:
//! - actor rule: a member's own notifications about an entity go read when they change it
//! - queue rule: a resolving action (claim/close/approve…) clears the role-broadcast
//!   queue copies for every other recipient, but never personal notifications
//! - opening a detail page (`/notifications/read-path`) marks only the viewer's own

mod common;

use axum::http::{Method, StatusCode};
use common::*;
use grace_ride::state::AppState;
use serde_json::json;

async fn user_id(st: &AppState, email: &str) -> i64 {
    sqlx::query_scalar("SELECT id FROM users WHERE email=$1")
        .bind(email)
        .fetch_one(&st.db)
        .await
        .unwrap()
}

/// Auto-read runs in the background after the response; wait for it to land.
async fn settles_to(st: &AppState, uid: i64, entity_type: &str, entity_id: i64, want: i64) {
    let mut got = -1;
    for _ in 0..50 {
        got = unread_for(st, uid, entity_type, entity_id).await;
        if got == want {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(40)).await;
    }
    panic!("user {uid} {entity_type} {entity_id}: unread {got}, wanted {want}");
}

/// For "must stay unread" checks: give the background task time to run first.
async fn settle() {
    tokio::time::sleep(std::time::Duration::from_millis(400)).await;
}

async fn unread_for(st: &AppState, uid: i64, entity_type: &str, entity_id: i64) -> i64 {
    sqlx::query_scalar(
        "SELECT COUNT(*) FROM notifications
         WHERE user_id=$1 AND entity_type=$2 AND entity_id=$3 AND read_at IS NULL",
    )
    .bind(uid)
    .bind(entity_type)
    .bind(entity_id)
    .fetch_one(&st.db)
    .await
    .unwrap()
}

#[tokio::test]
async fn claiming_a_help_ticket_clears_the_queue_for_every_staff_member() {
    let (app, st) = setup().await;
    let member = login(&st, "member@example.org").await;
    let staff = login(&st, "transport@example.org").await;
    let staff_id = user_id(&st, "transport@example.org").await;
    let admin_id = user_id(&st, "admin@example.org").await;
    let member_id = user_id(&st, "member@example.org").await;

    let r = call(
        &app,
        Method::POST,
        "/api/help",
        Some(&member),
        Some(json!({"subject":"Late","body":"Still waiting"})),
    )
    .await;
    let id = r.json["id"].as_i64().unwrap();

    // Broadcast copies are tagged as queue items.
    let queue: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM notifications WHERE entity_type='help' AND entity_id=$1 AND event_type='staff_queue'",
    )
    .bind(id)
    .fetch_one(&st.db)
    .await
    .unwrap();
    assert!(queue >= 2, "help-desk broadcast should reach several staff");
    assert_eq!(unread_for(&st, admin_id, "help", id).await, 1);

    // A personal notification to the member about the same ticket must survive staff actions.
    grace_ride::util::notify(
        &st.db,
        member_id,
        ("帮助中心已回复", "Help center has replied"),
        ("x", "x"),
        &format!("/help/{id}"),
    )
    .await;

    let r = call(
        &app,
        Method::POST,
        &format!("/api/help/{id}/claim"),
        Some(&staff),
        Some(json!({"claim":true})),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);

    settles_to(&st, staff_id, "help", id, 0).await;
    settles_to(&st, admin_id, "help", id, 0).await;
    settle().await;
    assert_eq!(unread_for(&st, member_id, "help", id).await, 1);
}

#[tokio::test]
async fn non_resolving_write_only_clears_the_actors_own() {
    let (app, st) = setup().await;
    let member = login(&st, "member@example.org").await;
    let staff = login(&st, "transport@example.org").await;
    let staff_id = user_id(&st, "transport@example.org").await;
    let admin_id = user_id(&st, "admin@example.org").await;

    let r = call(
        &app,
        Method::POST,
        "/api/help",
        Some(&member),
        Some(json!({"subject":"Q","body":"?"})),
    )
    .await;
    let id = r.json["id"].as_i64().unwrap();

    let r = call(
        &app,
        Method::POST,
        &format!("/api/help/{id}/replies"),
        Some(&staff),
        Some(json!({"body":"Looking into it"})),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    settles_to(&st, staff_id, "help", id, 0).await;
    settle().await;
    assert_eq!(unread_for(&st, admin_id, "help", id).await, 1);

    // A rejected write changes nothing.
    let r = call(
        &app,
        Method::POST,
        &format!("/api/help/{id}/claim"),
        Some(&member),
        Some(json!({"claim":true})),
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    settle().await;
    assert_eq!(unread_for(&st, admin_id, "help", id).await, 1);
}

#[tokio::test]
async fn opening_a_page_marks_only_the_viewers_notifications_read() {
    let (app, st) = setup().await;
    let member = login(&st, "member@example.org").await;
    let admin = login(&st, "admin@example.org").await;
    let admin_id = user_id(&st, "admin@example.org").await;
    let staff_id = user_id(&st, "transport@example.org").await;

    let r = call(
        &app,
        Method::POST,
        "/api/help",
        Some(&member),
        Some(json!({"subject":"Open me","body":"b"})),
    )
    .await;
    let id = r.json["id"].as_i64().unwrap();
    let before: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM notifications WHERE user_id=$1 AND read_at IS NULL",
    )
    .bind(admin_id)
    .fetch_one(&st.db)
    .await
    .unwrap();

    let r = call(
        &app,
        Method::POST,
        "/api/notifications/read-path",
        Some(&admin),
        Some(json!({"path": format!("/help/{id}?tab=replies")})),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json["changed"], true);
    assert_eq!(r.json["unread"], before - 1);
    assert_eq!(unread_for(&st, admin_id, "help", id).await, 0);
    assert_eq!(unread_for(&st, staff_id, "help", id).await, 1);

    // Paths that are not an entity page are a harmless no-op.
    let r = call(
        &app,
        Method::POST,
        "/api/notifications/read-path",
        Some(&admin),
        Some(json!({"path": "/events"})),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json["changed"], false);
}

#[tokio::test]
async fn releasing_a_claim_hands_the_ticket_back_to_other_staff() {
    let (app, st) = setup().await;
    let member = login(&st, "member@example.org").await;
    let staff = login(&st, "transport@example.org").await;
    let staff_id = user_id(&st, "transport@example.org").await;
    let admin_id = user_id(&st, "admin@example.org").await;

    let r = call(
        &app,
        Method::POST,
        "/api/help",
        Some(&member),
        Some(json!({"subject":"Release","body":"b"})),
    )
    .await;
    let id = r.json["id"].as_i64().unwrap();

    // Releasing a ticket nobody claimed changes nothing: only the actor's own copy goes read
    // (same UPDATE as any queue clearing, so once it lands the admin's copy is settled too).
    let r = call(
        &app,
        Method::POST,
        &format!("/api/help/{id}/claim"),
        Some(&staff),
        Some(json!({"claim":false})),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    settles_to(&st, staff_id, "help", id, 0).await;
    assert_eq!(unread_for(&st, admin_id, "help", id).await, 1);

    // Claim clears everyone's copy; a real release hands it back to the others.
    let r = call(
        &app,
        Method::POST,
        &format!("/api/help/{id}/claim"),
        Some(&staff),
        Some(json!({"claim":true})),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    settles_to(&st, admin_id, "help", id, 0).await;
    let r = call(
        &app,
        Method::POST,
        &format!("/api/help/{id}/claim"),
        Some(&staff),
        Some(json!({"claim":false})),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    assert_eq!(r.json["changed"], true);
    settles_to(&st, admin_id, "help", id, 1).await;
    // The one who let go is not re-notified about their own release.
    assert_eq!(unread_for(&st, staff_id, "help", id).await, 0);
}

#[tokio::test]
async fn a_driver_claiming_a_ride_clears_the_request_for_other_drivers() {
    let (app, st) = setup().await;
    let member = login(&st, "member@example.org").await;
    let driver = login(&st, "driver@example.org").await;
    let driver_id = user_id(&st, "driver@example.org").await;
    let driver2_id = user_id(&st, "driver2@example.org").await;
    let area: i64 = sqlx::query_scalar("SELECT id FROM areas ORDER BY id LIMIT 1")
        .fetch_one(&st.db)
        .await
        .unwrap();
    for uid in [driver_id, driver2_id] {
        sqlx::query(
            "INSERT INTO driver_areas (user_id, area_id) VALUES ($1,$2) ON CONFLICT DO NOTHING",
        )
        .bind(uid)
        .bind(area)
        .execute(&st.db)
        .await
        .unwrap();
    }

    let r = call(
        &app,
        Method::POST,
        "/api/rides",
        Some(&member),
        Some(json!({
            "pickup_at": tomorrow("15:00"),
            "pickup_area_id": area,
            "pickup_address": "Lot 21",
            "destination": "教会",
            "seats": 1,
        })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    let ride = r.json["id"].as_i64().unwrap();
    // The area broadcast now names the ride and is a shared queue item.
    let tagged: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM notifications
         WHERE entity_type='ride' AND entity_id=$1 AND event_type='staff_queue' AND link='/drive'",
    )
    .bind(ride)
    .fetch_one(&st.db)
    .await
    .unwrap();
    assert!(tagged >= 2, "both area drivers get the request");
    assert_eq!(unread_for(&st, driver2_id, "ride", ride).await, 1);

    let r = call(
        &app,
        Method::POST,
        &format!("/api/rides/{ride}/claim"),
        Some(&driver),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    settles_to(&st, driver2_id, "ride", ride, 0).await;
    settles_to(&st, driver_id, "ride", ride, 0).await;

    // The driver lets go: the ride needs a driver again, so the request is back for the others.
    let r = call(
        &app,
        Method::POST,
        &format!("/api/rides/{ride}/withdraw"),
        Some(&driver),
        Some(json!({"reason":"sick"})),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    settles_to(&st, driver2_id, "ride", ride, 1).await;
}

#[tokio::test]
async fn approving_a_reimbursement_clears_review_queue_but_keeps_payment_queue() {
    let (app, st) = setup().await;
    let claimant = login(&st, "member@example.org").await;
    let transport = login(&st, "transport@example.org").await;
    let finance_id = user_id(&st, "finance@example.org").await;
    let receipt = upload_png(&app, &claimant).await;

    let r = call(
        &app,
        Method::POST,
        "/api/reimbursements",
        Some(&claimant),
        Some(json!({
            "ride_id": null,
            "amount_cents": 2850,
            "description": "Grab",
            "receipt_file_id": receipt,
            "payee_name": "陈法拉",
            "payee_phone": "012-300 0006"
        })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    let id = r.json["id"].as_i64().unwrap();
    let reviewers: Vec<i64> = sqlx::query_scalar(
        "SELECT user_id FROM notifications
         WHERE entity_type='reimbursement' AND entity_id=$1 AND event_type='staff_queue' AND read_at IS NULL",
    )
    .bind(id)
    .fetch_all(&st.db)
    .await
    .unwrap();
    assert!(
        !reviewers.is_empty(),
        "review broadcast is tied to the claim"
    );

    let r = call(
        &app,
        Method::POST,
        &format!("/api/reimbursements/{id}/review"),
        Some(&transport),
        Some(json!({ "action": "approve", "note": "" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);

    // Every "new request" copy clears; the "awaiting payment" broadcast the approval sent stays.
    for uid in &reviewers {
        let left: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM notifications n WHERE n.user_id=$1 AND n.entity_type='reimbursement'
               AND n.entity_id=$2 AND n.read_at IS NULL AND n.title NOT IN ('Reimbursement awaiting payment','有报销待付款')",
        )
        .bind(uid)
        .bind(id)
        .fetch_one(&st.db)
        .await
        .unwrap();
        let mut tries = 0;
        let mut left = left;
        while left != 0 && tries < 50 {
            tokio::time::sleep(std::time::Duration::from_millis(40)).await;
            left = sqlx::query_scalar(
                "SELECT COUNT(*) FROM notifications n WHERE n.user_id=$1 AND n.entity_type='reimbursement'
                   AND n.entity_id=$2 AND n.read_at IS NULL AND n.title NOT IN ('Reimbursement awaiting payment','有报销待付款')",
            )
            .bind(uid)
            .bind(id)
            .fetch_one(&st.db)
            .await
            .unwrap();
            tries += 1;
        }
        assert_eq!(left, 0, "reviewer {uid} still has the review request");
    }
    settle().await;
    let awaiting: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM notifications WHERE user_id=$1 AND entity_type='reimbursement'
           AND entity_id=$2 AND read_at IS NULL",
    )
    .bind(finance_id)
    .bind(id)
    .fetch_one(&st.db)
    .await
    .unwrap();
    assert!(awaiting >= 1, "finance still sees the payment task");
}

#[tokio::test]
async fn traffic_staff_broadcasts_are_shared_queue_items() {
    let (_app, st) = setup().await;
    grace_ride::notifications::notify_traffic_task_for_event(
        &st.db,
        None,
        None,
        ("需要重新安排司机", "Driver needs reassignment"),
        ("x", "x"),
        "/admin/rides/77",
    )
    .await;
    let rows: Vec<(String, String, Option<i64>)> = sqlx::query_as(
        "SELECT event_type, entity_type, entity_id FROM notifications WHERE link='/admin/rides/77'",
    )
    .fetch_all(&st.db)
    .await
    .unwrap();
    assert!(!rows.is_empty());
    for (event_type, entity_type, entity_id) in rows {
        assert_eq!(event_type, "staff_queue");
        assert_eq!(entity_type, "ride");
        assert_eq!(entity_id, Some(77));
    }
    // Informational alerts are not tasks: nobody else's action should clear them.
    grace_ride::notifications::notify_traffic_for_event(
        &st.db,
        None,
        None,
        ("乘客未到场", "Passenger no-show"),
        ("x", "x"),
        "/admin/rides/78",
    )
    .await;
    let queue: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM notifications WHERE link='/admin/rides/78' AND event_type='staff_queue'",
    )
    .fetch_one(&st.db)
    .await
    .unwrap();
    assert_eq!(queue, 0);
}
