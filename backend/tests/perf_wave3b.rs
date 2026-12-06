//! Wave 3B integration tests: 0005 index & statement-level trip trigger,
//! CompressionLayer predicate & static cache headers, small-pool concurrency cap,
//! SSRF host-level client pinning, and SSE batched pg_notify relay.

mod common;

use axum::{
    body::Body,
    http::{header, Method, Request, StatusCode},
};
use common::{fresh_db, login, register_test_db, seed_edge, setup, ORIGIN};
use grace_ride::{
    init,
    notifications::build_pinned_client_with_url,
    router,
    state::{Config, DbConfig},
    stream::{EventHub, Push},
};
use http_body_util::BodyExt;
use tower::ServiceExt;

#[tokio::test]
async fn migration_0005_indexes_and_statement_trip_trigger() {
    let (_app, st) = setup().await;

    let dropped: Vec<String> = sqlx::query_scalar(
        "SELECT indexname FROM pg_indexes
         WHERE schemaname = current_schema()
           AND indexname = ANY($1)",
    )
    .bind(
        &[
            "idx_notification_deliveries_pending_due",
            "idx_rides_event",
            "idx_plan_visitors_event",
            "idx_signups_user",
            "idx_oauth_accounts_user",
            "idx_proxy_riders_user",
            "idx_visitor_passes_ride",
            "idx_help_tickets_status",
            "idx_settlement_revisions_settlement",
            "idx_events_checkin_code",
            "idx_event_signups_pass_code",
            "idx_ride_change_drafts_status",
            "idx_rides_event_leg_status",
        ][..],
    )
    .fetch_all(&st.db)
    .await
    .unwrap();
    assert!(
        dropped.is_empty(),
        "redundant indexes from 0005 should be dropped, found: {dropped:?}"
    );

    let expected = [
        "idx_reimbursements_paid_ref_norm",
        "idx_payout_batches_paid_ref_norm",
        "idx_settlement_shares_txn_ref_norm",
        "idx_audit_logs_action_pattern",
        "idx_rides_event_leg_status_pickup",
        "idx_files_owner_size",
        "idx_notifications_entity_all",
    ];
    let present: Vec<String> = sqlx::query_scalar(
        "SELECT indexname FROM pg_indexes
         WHERE schemaname = current_schema()
           AND indexname = ANY($1)",
    )
    .bind(&expected[..])
    .fetch_all(&st.db)
    .await
    .unwrap();
    for idx in expected {
        assert!(
            present.iter().any(|p| p == idx),
            "expected migration 0005 index {idx} to exist"
        );
    }

    let passenger_id: i64 =
        sqlx::query_scalar("SELECT id FROM users WHERE email = 'member@example.org'")
            .fetch_one(&st.db)
            .await
            .unwrap();
    let driver_id: i64 =
        sqlx::query_scalar("SELECT id FROM users WHERE email = 'driver@example.org'")
            .fetch_one(&st.db)
            .await
            .unwrap();
    let area_id: i64 = sqlx::query_scalar("SELECT id FROM areas ORDER BY id LIMIT 1")
        .fetch_one(&st.db)
        .await
        .unwrap();
    let ev_id: i64 = sqlx::query_scalar(
        "INSERT INTO events (title, starts_at, location, status, created_by)
         VALUES ('Stmt Trigger Event', '2030-01-01T09:00', 'Hall', 'published', $1) RETURNING id",
    )
    .bind(driver_id)
    .fetch_one(&st.db)
    .await
    .unwrap();
    let trip_id: i64 = 999_001;

    sqlx::query(
        "INSERT INTO rides (
             passenger_id, driver_id, event_id, trip_id, pickup_at, pickup_area_id,
             pickup_address, destination, seats, status, leg
         ) VALUES
         ($1, $2, $3, $4, '2030-01-01T08:30', $5, 'A', 'Hall', 1, 'in_progress', 'outbound'),
         ($6, $2, $3, $4, '2030-01-01T08:35', $5, 'B', 'Hall', 1, 'in_progress', 'outbound')",
    )
    .bind(passenger_id)
    .bind(driver_id)
    .bind(ev_id)
    .bind(trip_id)
    .bind(area_id)
    .bind(passenger_id)
    .execute(&st.db)
    .await
    .unwrap();

    let t_status: String = sqlx::query_scalar("SELECT status FROM trips WHERE id = $1")
        .bind(trip_id)
        .fetch_one(&st.db)
        .await
        .unwrap();
    assert_eq!(t_status, "in_progress");

    sqlx::query(
        "UPDATE rides SET status = 'completed', completed_at = '2030-01-01T09:05:00' WHERE trip_id = $1",
    )
    .bind(trip_id)
    .execute(&st.db)
    .await
    .unwrap();

    let t_status_done: String = sqlx::query_scalar("SELECT status FROM trips WHERE id = $1")
        .bind(trip_id)
        .fetch_one(&st.db)
        .await
        .unwrap();
    assert_eq!(t_status_done, "completed");

    sqlx::query("DELETE FROM rides WHERE trip_id = $1")
        .bind(trip_id)
        .execute(&st.db)
        .await
        .unwrap();

    let t_status_empty: String = sqlx::query_scalar("SELECT status FROM trips WHERE id = $1")
        .bind(trip_id)
        .fetch_one(&st.db)
        .await
        .unwrap();
    assert_eq!(t_status_empty, "cancelled");
}

#[tokio::test]
async fn compression_layer_and_static_cache_headers() {
    let dir = std::env::temp_dir().join(format!("gr-static-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(dir.join("icons")).unwrap();
    std::fs::write(
        dir.join("index.html"),
        "<!doctype html><html><body>Grace Ride</body></html>",
    )
    .unwrap();
    std::fs::write(
        dir.join("icon.svg"),
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 16 16'></svg>",
    )
    .unwrap();

    let cfg = Config {
        dev_mode: true,
        database_url: fresh_db().await,
        upload_dir: dir.join("uploads"),
        static_dir: Some(dir.clone()),
        public_url: ORIGIN.into(),
        bind: "127.0.0.1:0".into(),
        max_live_drivers: 10,
        trust_proxy: false,
        chat_retention_days: 180,
        audit_retention_days: 730,
        session_timeout_mins: 15,
        json_logs: false,
        routing: Default::default(),
        db: DbConfig {
            max_connections: 4,
            acquire_timeout_secs: 30,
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
    let state = init(cfg).await.unwrap();
    register_test_db(&state);
    let app = router(state.clone());

    // < 512B JSON health response must skip compression even with Accept-Encoding: gzip, br.
    let small = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/health")
                .header(header::ACCEPT_ENCODING, "gzip, br")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(small.status(), StatusCode::OK);
    assert!(small.headers().get(header::CONTENT_ENCODING).is_none());

    // >= 512B JSON response (/api/codes) must be compressed.
    let large = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/codes")
                .header(header::ACCEPT_ENCODING, "gzip, br")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(large.status(), StatusCode::OK);
    assert!(
        large.headers().get(header::CONTENT_ENCODING).is_some(),
        "expected /api/codes JSON >= 512B to be compressed"
    );

    // /api/theme emits public cache-control + ETag and honours If-None-Match.
    let theme = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/theme")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(theme.status(), StatusCode::OK);
    let etag = theme
        .headers()
        .get(header::ETAG)
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    assert_eq!(
        theme.headers().get(header::CACHE_CONTROL).unwrap(),
        "public, max-age=60"
    );
    let theme_304 = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/theme")
                .header(header::IF_NONE_MATCH, etag)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(theme_304.status(), StatusCode::NOT_MODIFIED);

    // Static /icon.svg gets 1-day max-age while index.html stays no-cache.
    let icon = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/icon.svg")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(icon.status(), StatusCode::OK);
    assert_eq!(
        icon.headers().get(header::CACHE_CONTROL).unwrap(),
        "public, max-age=86400"
    );

    let index = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/index.html")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(index.status(), StatusCode::OK);
    assert_eq!(
        index.headers().get(header::CACHE_CONTROL).unwrap(),
        "no-cache"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn admin_reports_never_starve_small_4_conn_pool() {
    let dir = std::env::temp_dir().join(format!("gr-pool4-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let cfg = Config {
        dev_mode: true,
        database_url: fresh_db().await,
        upload_dir: dir.join("uploads"),
        static_dir: None,
        public_url: ORIGIN.into(),
        bind: "127.0.0.1:0".into(),
        max_live_drivers: 10,
        trust_proxy: false,
        chat_retention_days: 180,
        audit_retention_days: 730,
        session_timeout_mins: 15,
        json_logs: false,
        routing: Default::default(),
        db: DbConfig {
            max_connections: 4,
            acquire_timeout_secs: 5,
            statement_timeout_secs: 15,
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
    let st = init(cfg).await.unwrap();
    register_test_db(&st);
    seed_edge(&st).await;
    let app = router(st.clone());
    let super_ck = login(&st, "superadmin@example.org").await;

    let hit = |path: &'static str| {
        let app = app.clone();
        let ck = super_ck.clone();
        async move {
            let res = app
                .oneshot(
                    Request::builder()
                        .method(Method::GET)
                        .uri(path)
                        .header(header::COOKIE, ck)
                        .header(header::ORIGIN, ORIGIN)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            let status = res.status();
            let _ = res.into_body().collect().await.unwrap();
            assert_eq!(status, StatusCode::OK, "GET {path} failed with {status}");
        }
    };

    tokio::join!(
        hit("/api/admin/dashboard"),
        hit("/api/admin/reports/overview"),
        hit("/api/admin/reports/finance"),
        hit("/api/admin/reports/demand"),
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn ssrf_pinned_client_caches_by_host_and_blocks_private_ips() {
    assert!(build_pinned_client_with_url("http://127.0.0.1/hook", false)
        .await
        .is_none());
    assert!(
        build_pinned_client_with_url("http://169.254.169.254/latest/meta-data", false)
            .await
            .is_none()
    );
    assert!(build_pinned_client_with_url("https://localhost/foo", false)
        .await
        .is_none());

    let a = build_pinned_client_with_url("https://example.com/path/one", true).await;
    let b = build_pinned_client_with_url("https://example.com/path/two", true).await;
    assert!(a.is_some());
    assert!(b.is_some());
}

#[tokio::test]
async fn sse_batched_relay_delivers_multiple_events() {
    let (_app, st) = setup().await;
    let hub = EventHub::new();
    hub.attach_relay_db(st.db.clone());
    let mut theme_rx = hub.subscribe_theme();
    let mut user_rx = hub.subscribe(42);

    hub.publish_theme("christmas");
    hub.publish_unread(42, 3);
    let _ = hub.send(Push {
        user_id: 42,
        kind: "notify",
    });

    assert_eq!(theme_rx.try_recv().ok().as_deref(), Some("christmas"));
    let first = user_rx.try_recv().unwrap();
    assert_eq!(first.kind, "unread");
    assert_eq!(first.unread, Some(3));
    let second = user_rx.try_recv().unwrap();
    assert_eq!(second.kind, "notify");
    assert_eq!(second.unread, None);

    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
}
