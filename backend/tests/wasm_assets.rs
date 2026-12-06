//! Integration tests verifying CSP WASM allowance and static `.wasm` MIME/compression headers.

mod common;

use axum::{
    body::Body,
    http::{header, Method, Request, StatusCode},
};
use grace_ride::{init, router, state::Config};
use http_body_util::BodyExt;
use tower::ServiceExt;

#[tokio::test]
async fn csp_allows_wasm_without_unsafe_eval_and_serves_wasm_mime_and_br() {
    let dir = std::env::temp_dir().join(format!("gr-wasm-static-{}", uuid::Uuid::new_v4()));
    let assets_dir = dir.join("assets");
    std::fs::create_dir_all(&assets_dir).unwrap();
    std::fs::write(dir.join("index.html"), "<!doctype html><html></html>").unwrap();

    // Minimal valid WASM magic+version header (8 bytes) plus precompressed .br sibling.
    let wasm_bytes: &[u8] = &[0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00];
    std::fs::write(assets_dir.join("test-mod.wasm"), wasm_bytes).unwrap();
    std::fs::write(assets_dir.join("test-mod.wasm.br"), b"fake-br-stream").unwrap();

    let cfg = Config {
        dev_mode: true,
        database_url: common::schema::fresh_schema("gr_wasm_").await,
        upload_dir: dir.join("uploads"),
        static_dir: Some(dir.clone()),
        public_url: "http://localhost:5173".into(),
        bind: "127.0.0.1:0".into(),
        max_live_drivers: 10,
        trust_proxy: false,
        chat_retention_days: 180,
        audit_retention_days: 730,
        session_timeout_mins: 15,
        json_logs: false,
        routing: Default::default(),
        db: Default::default(),
        housekeeping_interval_mins: 60,
        notification_retention_days: 90,
        turnstile: Default::default(),
        google_oauth: Default::default(),
        android_cert_sha256_fingerprints: Vec::new(),
        ios_app_ids: Vec::new(),
        require_biometric_attestation: false,
    };
    cfg.validate().unwrap();
    let state = init(cfg).await.unwrap();
    common::register_test_db(&state);
    let app = router(state);

    // 1. Check CSP allows wasm-unsafe-eval and forbids unsafe-eval.
    let health_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/health")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let csp = health_res.headers()["content-security-policy"]
        .to_str()
        .unwrap();
    assert!(
        csp.contains("'wasm-unsafe-eval'"),
        "CSP missing wasm-unsafe-eval: {csp}"
    );
    assert!(
        !csp.contains("'unsafe-eval'"),
        "CSP must not allow JS unsafe-eval: {csp}"
    );

    // 2. Check raw .wasm MIME type.
    let raw_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/assets/test-mod.wasm")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(raw_res.status(), StatusCode::OK);
    let raw_ct = raw_res.headers()[header::CONTENT_TYPE].to_str().unwrap();
    assert!(
        raw_ct.starts_with("application/wasm"),
        "Expected application/wasm, got {raw_ct}"
    );
    let raw_body = raw_res.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(&raw_body[..], wasm_bytes);

    // 3. Check precompressed .wasm.br MIME + Content-Encoding.
    let br_res = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/assets/test-mod.wasm")
                .header(header::ACCEPT_ENCODING, "br")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(br_res.status(), StatusCode::OK);
    let br_ct = br_res.headers()[header::CONTENT_TYPE].to_str().unwrap();
    assert!(
        br_ct.starts_with("application/wasm"),
        "Expected application/wasm on br response, got {br_ct}"
    );
    assert_eq!(
        br_res.headers()[header::CONTENT_ENCODING].to_str().unwrap(),
        "br"
    );

    let _ = std::fs::remove_dir_all(&dir);
}
