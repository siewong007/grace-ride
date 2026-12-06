//! Admin observability endpoints: detailed subsystem health and Prometheus metrics.

use std::time::{Duration, Instant};

use axum::{
    body::Body,
    extract::State,
    http::{header, StatusCode},
    response::Response,
    Json,
};
use serde_json::{json, Value};

use crate::auth::CurrentUser;
use crate::error::{AppError, AppResult};
use crate::perms::{Act, Page};
use crate::state::AppState;
use crate::util::require;

struct OpsSnapshot {
    db_ok: bool,
    db_latency_ms: u64,
    uptime_secs: u64,
    pool_size: u32,
    pool_idle: usize,
    pool_active: u32,
    pool_max: u32,
    sse_connections: usize,
    session_cache_entries: usize,
    outbox_pending: i64,
    outbox_failed: i64,
    files_storage_bytes: i64,
    crl_entries: usize,
    crl_age_secs: Option<u64>,
    codes_etag: String,
}

async fn collect_ops_snapshot(st: &AppState) -> OpsSnapshot {
    let t0 = Instant::now();
    let db_ok = tokio::time::timeout(
        Duration::from_secs(2),
        sqlx::query("SELECT 1").execute(&st.db),
    )
    .await
    .is_ok_and(|r| r.is_ok());
    let db_latency_ms = t0.elapsed().as_millis() as u64;

    let (outbox_pending, outbox_failed, files_storage_bytes): (i64, i64, i64) =
        sqlx::query_as(
            "SELECT
                COALESCE((SELECT COUNT(*) FROM notification_deliveries WHERE status = 'pending'), 0)::BIGINT,
                COALESCE((SELECT COUNT(*) FROM notification_deliveries WHERE status = 'failed'), 0)::BIGINT,
                COALESCE((SELECT SUM(size) FROM files), 0)::BIGINT",
        )
        .fetch_one(&st.db)
        .await
        .unwrap_or((0, 0, 0));

    let pool_size = st.db.size();
    let pool_idle = st.db.num_idle();
    let pool_active = pool_size.saturating_sub(pool_idle as u32);

    OpsSnapshot {
        db_ok,
        db_latency_ms,
        uptime_secs: st.started_at.elapsed().as_secs(),
        pool_size,
        pool_idle,
        pool_active,
        pool_max: st.cfg.db.max_connections,
        sse_connections: crate::stream::active_connections(),
        session_cache_entries: st.session_cache.len(),
        outbox_pending,
        outbox_failed,
        files_storage_bytes,
        crl_entries: crate::attestation::crl_entry_count(),
        crl_age_secs: crate::attestation::crl_age_secs(),
        codes_etag: st.codes.snapshot().await.etag.clone(),
    }
}

pub(super) async fn health_detail(
    State(st): State<AppState>,
    u: CurrentUser,
) -> AppResult<Json<Value>> {
    require(&u, Page::AdminSettings, Act::View)?;
    let snap = collect_ops_snapshot(&st).await;
    Ok(Json(json!({
        "status": if snap.db_ok { "ok" } else { "degraded" },
        "version": env!("CARGO_PKG_VERSION"),
        "uptime_secs": snap.uptime_secs,
        "db_latency_ms": snap.db_latency_ms,
        "pool": {
            "size": snap.pool_size,
            "idle": snap.pool_idle,
            "active": snap.pool_active,
            "max_connections": snap.pool_max,
        },
        "sse_connections": snap.sse_connections,
        "session_cache_entries": snap.session_cache_entries,
        "outbox": {
            "pending": snap.outbox_pending,
            "failed": snap.outbox_failed,
        },
        "files_storage_bytes": snap.files_storage_bytes,
        "attestation_crl": {
            "entries": snap.crl_entries,
            "age_secs": snap.crl_age_secs,
        },
        "codes_etag": snap.codes_etag,
    })))
}

pub(super) async fn metrics(State(st): State<AppState>, u: CurrentUser) -> AppResult<Response> {
    require(&u, Page::AdminSettings, Act::View)?;
    let s = collect_ops_snapshot(&st).await;
    let mut out = String::with_capacity(1024);
    out.push_str("# HELP graceride_up Database connectivity health (1 = up, 0 = degraded).\n");
    out.push_str("# TYPE graceride_up gauge\n");
    out.push_str(&format!("graceride_up {}\n", i32::from(s.db_ok)));
    out.push_str("# HELP graceride_uptime_seconds Process uptime in seconds.\n");
    out.push_str("# TYPE graceride_uptime_seconds gauge\n");
    out.push_str(&format!("graceride_uptime_seconds {}\n", s.uptime_secs));
    out.push_str("# HELP graceride_db_latency_milliseconds Database ping query latency in ms.\n");
    out.push_str("# TYPE graceride_db_latency_milliseconds gauge\n");
    out.push_str(&format!(
        "graceride_db_latency_milliseconds {}\n",
        s.db_latency_ms
    ));
    out.push_str("# HELP graceride_db_pool_connections PostgreSQL pool connection counts.\n");
    out.push_str("# TYPE graceride_db_pool_connections gauge\n");
    out.push_str(&format!(
        "graceride_db_pool_connections{{state=\"total\"}} {}\n\
         graceride_db_pool_connections{{state=\"idle\"}} {}\n\
         graceride_db_pool_connections{{state=\"active\"}} {}\n",
        s.pool_size, s.pool_idle, s.pool_active
    ));
    out.push_str("# HELP graceride_sse_connections Open live SSE streams on this replica.\n");
    out.push_str("# TYPE graceride_sse_connections gauge\n");
    out.push_str(&format!(
        "graceride_sse_connections {}\n",
        s.sse_connections
    ));
    out.push_str("# HELP graceride_session_cache_entries Cached authorization scopes.\n");
    out.push_str("# TYPE graceride_session_cache_entries gauge\n");
    out.push_str(&format!(
        "graceride_session_cache_entries {}\n",
        s.session_cache_entries
    ));
    out.push_str("# HELP graceride_outbox_deliveries Notification delivery outbox queue depth.\n");
    out.push_str("# TYPE graceride_outbox_deliveries gauge\n");
    out.push_str(&format!(
        "graceride_outbox_deliveries{{status=\"pending\"}} {}\n\
         graceride_outbox_deliveries{{status=\"failed\"}} {}\n",
        s.outbox_pending, s.outbox_failed
    ));
    out.push_str("# HELP graceride_files_storage_bytes Total stored file bytes recorded in DB.\n");
    out.push_str("# TYPE graceride_files_storage_bytes gauge\n");
    out.push_str(&format!(
        "graceride_files_storage_bytes {}\n",
        s.files_storage_bytes
    ));
    out.push_str(
        "# HELP graceride_attestation_crl_entries Loaded Android attestation CRL entries.\n",
    );
    out.push_str("# TYPE graceride_attestation_crl_entries gauge\n");
    out.push_str(&format!(
        "graceride_attestation_crl_entries {}\n",
        s.crl_entries
    ));
    if let Some(age) = s.crl_age_secs {
        out.push_str("# HELP graceride_attestation_crl_age_seconds Seconds since last Android CRL refresh.\n");
        out.push_str("# TYPE graceride_attestation_crl_age_seconds gauge\n");
        out.push_str(&format!("graceride_attestation_crl_age_seconds {age}\n"));
    }

    Response::builder()
        .status(StatusCode::OK)
        .header(
            header::CONTENT_TYPE,
            "text/plain; version=0.0.4; charset=utf-8",
        )
        .header(header::CACHE_CONTROL, "no-store")
        .body(Body::from(out))
        .map_err(|e| AppError::Other(anyhow::anyhow!(e)))
}
