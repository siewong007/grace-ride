//! Synthetic after-start return ride: driver withdrawal, traffic reassignment,
//! and substitute confirmation through the public API entry points.
mod common;

use axum::http::{Method, StatusCode};
use common::*;
use grace_ride::state::AppState;
use serde_json::Value;

async fn user_id(st: &AppState, email: &str) -> i64 {
    sqlx::query_scalar("SELECT id FROM users WHERE email=$1")
        .bind(email)
        .fetch_one(&st.db)
        .await
        .unwrap()
}

async fn plan_snapshot(app: &axum::Router, transport: &str, event_id: i64, ride_id: i64) -> Value {
    let response = call(
        app,
        Method::GET,
        &format!("/api/admin/events/{event_id}/plan"),
        Some(transport),
        None,
    )
    .await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.json);
    response.json["rides"]
        .as_array()
        .unwrap()
        .iter()
        .find(|ride| ride["id"] == ride_id)
        .cloned()
        .expect("ride appears in the event plan snapshot")
}

async fn rider_snapshot(app: &axum::Router, passenger: &str, ride_id: i64) -> Value {
    let response = call(
        app,
        Method::GET,
        &format!("/api/rides/{ride_id}"),
        Some(passenger),
        None,
    )
    .await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.json);
    response.json
}

async fn notification_count(st: &AppState, recipient: i64, titles: &[&str], link: &str) -> i64 {
    let titles: Vec<String> = titles.iter().map(|title| (*title).to_string()).collect();
    sqlx::query_scalar(
        "SELECT COUNT(*) FROM notifications WHERE user_id=$1 AND title=ANY($2) AND link=$3",
    )
    .bind(recipient)
    .bind(titles)
    .bind(link)
    .fetch_one(&st.db)
    .await
    .unwrap()
}

#[tokio::test]
async fn after_start_return_ride_withdraws_reassigns_and_confirms_with_notifications() {
    let (app, st) = setup().await;
    let admin_id = user_id(&st, "admin@example.org").await;
    let passenger_id = user_id(&st, "member@example.org").await;
    let original_id = user_id(&st, "driver@example.org").await;
    let substitute_id = user_id(&st, "driver2@example.org").await;
    let passenger = login(&st, "member@example.org").await;
    let original = login(&st, "driver@example.org").await;
    let substitute = login(&st, "driver2@example.org").await;
    let transport_id = user_id(&st, "transport@example.org").await;
    let transport = login(&st, "transport@example.org").await;

    // One seat means the substitute has exactly the capacity needed for this ride.
    sqlx::query("UPDATE users SET carpool_enabled=0, spare_seats=1 WHERE id=$1")
        .bind(substitute_id)
        .execute(&st.db)
        .await
        .unwrap();
    sqlx::query("UPDATE vehicles SET seats=2 WHERE user_id=$1 AND is_active=1")
        .bind(substitute_id)
        .execute(&st.db)
        .await
        .unwrap();
    let area_id: i64 =
        sqlx::query_scalar("SELECT id FROM areas WHERE active=1 ORDER BY id LIMIT 1")
            .fetch_one(&st.db)
            .await
            .unwrap();

    let (event_id,): (i64,) = sqlx::query_as(
        "INSERT INTO events (title, starts_at, location, status, created_by, attendance_enabled)
         VALUES ('Synthetic after-start event', $1, 'Synthetic Hall', 'published', $2, 1) RETURNING id",
    )
    .bind(grace_ride::util::in_hours(-1))
    .bind(admin_id)
    .fetch_one(&st.db)
    .await
    .unwrap();
    let pickup_at = grace_ride::util::in_hours(2);
    let ride_id: i64 = sqlx::query_scalar(
        "INSERT INTO rides (passenger_id, driver_id, event_id, pickup_at, pickup_area_id,
                            pickup_address, destination, seats, status, leg)
         VALUES ($1,$2,$3,$4,$5,'Synthetic return pickup','Synthetic Hall',1,'confirmed','return')
         RETURNING id",
    )
    .bind(passenger_id)
    .bind(original_id)
    .bind(event_id)
    .bind(&pickup_at)
    .bind(area_id)
    .fetch_one(&st.db)
    .await
    .unwrap();

    let link = format!("/rides/{ride_id}");
    let before = plan_snapshot(&app, &transport, event_id, ride_id).await;
    let rider_before = rider_snapshot(&app, &passenger, ride_id).await;
    assert_eq!(before["status"], "confirmed");
    assert_eq!(before["driver_id"], original_id);
    assert_eq!(before["leg"], "return");
    assert_eq!(rider_before["status"], "confirmed");
    assert_eq!(rider_before["driver"]["id"], original_id);
    assert!(pickup_at > grace_ride::util::now());
    let rider_withdraw_before = notification_count(
        &st,
        passenger_id,
        &["司机无法出车", "Driver cannot drive"],
        &link,
    )
    .await;
    let traffic_withdraw_before = notification_count(
        &st,
        transport_id,
        &["需要重新安排司机", "Driver needs reassignment"],
        &format!("/admin/rides/{ride_id}"),
    )
    .await;

    // Original assigned driver withdraws before the future pickup.
    let withdrawn = call(
        &app,
        Method::POST,
        &format!("/api/rides/{ride_id}/withdraw"),
        Some(&original),
        Some(serde_json::json!({"reason":"Synthetic schedule change"})),
    )
    .await;
    assert_eq!(withdrawn.status, StatusCode::OK, "{}", withdrawn.json);
    let after_withdraw = plan_snapshot(&app, &transport, event_id, ride_id).await;
    let rider_after_withdraw = rider_snapshot(&app, &passenger, ride_id).await;
    assert_eq!(after_withdraw["status"], "pending_driver");
    assert!(after_withdraw["driver_id"].is_null());
    assert_eq!(rider_after_withdraw["status"], "pending_driver");
    assert!(rider_after_withdraw["driver"].is_null());
    assert_eq!(
        notification_count(
            &st,
            passenger_id,
            &["司机无法出车", "Driver cannot drive"],
            &link
        )
        .await,
        rider_withdraw_before + 1,
    );
    assert_eq!(
        notification_count(
            &st,
            transport_id,
            &["需要重新安排司机", "Driver needs reassignment"],
            &format!("/admin/rides/{ride_id}"),
        )
        .await,
        traffic_withdraw_before + 1,
    );
    let substitute_reassign_before = notification_count(
        &st,
        substitute_id,
        &[
            "交通组为您安排了接送",
            "Transport staff arranged a ride for you",
        ],
        "/drive",
    )
    .await;

    // Authorized transport coordinator assigns a substitute whose capacity is exactly 1.
    let reassigned = call(
        &app,
        Method::POST,
        &format!("/api/rides/{ride_id}/reassign"),
        Some(&transport),
        Some(serde_json::json!({"driver_id":substitute_id})),
    )
    .await;
    assert_eq!(reassigned.status, StatusCode::OK, "{}", reassigned.json);
    let after_reassign = plan_snapshot(&app, &transport, event_id, ride_id).await;
    let rider_after_reassign = rider_snapshot(&app, &passenger, ride_id).await;
    assert_eq!(after_reassign["status"], "pending_driver_confirm");
    assert_eq!(after_reassign["driver_id"], substitute_id);
    assert_eq!(rider_after_reassign["status"], "pending_driver_confirm");
    assert_eq!(rider_after_reassign["driver"]["id"], substitute_id);
    assert_eq!(
        notification_count(
            &st,
            substitute_id,
            &[
                "交通组为您安排了接送",
                "Transport staff arranged a ride for you"
            ],
            "/drive",
        )
        .await,
        substitute_reassign_before + 1,
    );
    let passenger_confirm_before = notification_count(
        &st,
        passenger_id,
        &[
            "已为您安排新的司机",
            "A new driver has been arranged for you",
        ],
        &link,
    )
    .await;
    let substitute_confirm_before = notification_count(
        &st,
        substitute_id,
        &["接送已获批准", "Ride approved"],
        "/drive",
    )
    .await;

    // The substitute accepts the assignment; the ride returns to confirmed.
    let confirmed = call(
        &app,
        Method::POST,
        &format!("/api/rides/{ride_id}/confirm-assignment"),
        Some(&substitute),
        None,
    )
    .await;
    assert_eq!(confirmed.status, StatusCode::OK, "{}", confirmed.json);
    let after_confirm = plan_snapshot(&app, &transport, event_id, ride_id).await;
    let rider_after_confirm = rider_snapshot(&app, &passenger, ride_id).await;
    assert_eq!(after_confirm["status"], "confirmed");
    assert_eq!(after_confirm["driver_id"], substitute_id);
    assert_eq!(rider_after_confirm["status"], "confirmed");
    assert_eq!(rider_after_confirm["driver"]["id"], substitute_id);
    assert_eq!(
        notification_count(
            &st,
            passenger_id,
            &[
                "已为您安排新的司机",
                "A new driver has been arranged for you"
            ],
            &link,
        )
        .await,
        passenger_confirm_before + 1,
    );
    assert_eq!(
        notification_count(
            &st,
            substitute_id,
            &["接送已获批准", "Ride approved"],
            "/drive"
        )
        .await,
        substitute_confirm_before + 1,
    );
}
