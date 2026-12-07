//! PostgreSQL `LISTEN / NOTIFY` bridge for `gr_config_changed` and `gr_stream_events`.
//!
//! Keeps the in-memory `CodeRegistry`, `SessionCache`, and live SSE clients (`codes`, `theme`,
//! `notify`, `chat`, `unread` events) synchronized across replicas or out-of-band SQL updates.

use std::{sync::Arc, time::Duration};

use serde::Deserialize;
use sqlx::{postgres::PgListener, PgPool};
use tokio::{sync::watch, task::JoinHandle};

use crate::{
    codes::CodeRegistry,
    security::SessionCache,
    stream::{origin_id, EventHub, Push},
};

#[derive(Deserialize)]
struct ConfigNotifyPayload {
    schema: String,
    table: String,
}

#[derive(Deserialize)]
struct StreamNotifyBatchItem {
    event: String,
    user_id: Option<i64>,
    unread: Option<i64>,
    text: Option<String>,
}

#[derive(Deserialize)]
struct StreamNotifyPayload {
    origin: String,
    schema: String,
    #[serde(default)]
    event: Option<String>,
    #[serde(default)]
    user_id: Option<i64>,
    #[serde(default)]
    unread: Option<i64>,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    batch: Option<Vec<StreamNotifyBatchItem>>,
}

async fn apply_stream_event(
    codes: &CodeRegistry,
    events: &EventHub,
    event: &str,
    user_id: Option<i64>,
    unread: Option<i64>,
    text: Option<String>,
) {
    match event {
        "theme" => {
            if let Some(t) = text {
                codes.set_seasonal_theme(t.clone()).await;
                events.publish_theme_local(t);
            }
        }
        "codes" => {
            if let Some(etag) = text {
                events.publish_codes_local(etag);
            }
        }
        "unread" => {
            if let (Some(uid), Some(unread)) = (user_id, unread) {
                events.publish_unread_local(uid, unread);
            }
        }
        "push" => {
            if let (Some(uid), Some(kind)) = (user_id, text) {
                let static_kind: &'static str = match kind.as_str() {
                    "chat" => "chat",
                    "unread" => "unread",
                    _ => "notify",
                };
                let _ = events.send_local(Push {
                    user_id: uid,
                    kind: static_kind,
                });
            }
        }
        "revoke_session" => {
            if let Some(hash) = text {
                crate::stream::revoke_session_local(&hash);
            }
        }
        "revoke_other_sessions" => {
            if let (Some(uid), Some(keep_hash)) = (user_id, text) {
                crate::stream::revoke_other_sessions_local(uid, &keep_hash);
            }
        }
        "revoke_user" => {
            if let Some(uid) = user_id {
                crate::stream::revoke_user_local(uid);
            }
        }
        _ => {}
    }
}

pub fn spawn_config_listener(
    db: PgPool,
    codes: Arc<CodeRegistry>,
    events: EventHub,
    shutdown: watch::Receiver<bool>,
) -> JoinHandle<()> {
    spawn_config_listener_with_cache(db, codes, events, None, shutdown)
}

pub fn spawn_config_listener_with_cache(
    db: PgPool,
    codes: Arc<CodeRegistry>,
    events: EventHub,
    session_cache: Option<Arc<SessionCache>>,
    mut shutdown: watch::Receiver<bool>,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        let my_schema: String = sqlx::query_scalar("SELECT current_schema()::text")
            .fetch_one(&db)
            .await
            .unwrap_or_else(|_| "public".to_string());

        let mut backoff = Duration::from_secs(1);
        loop {
            if *shutdown.borrow() {
                break;
            }
            let mut listener = match PgListener::connect_with(&db).await {
                Ok(l) => {
                    backoff = Duration::from_secs(1);
                    l
                }
                Err(e) => {
                    tracing::warn!(error = %e, "config pg_listener connect failed; retrying");
                    tokio::select! {
                        _ = tokio::time::sleep(backoff) => {},
                        _ = shutdown.changed() => break,
                    }
                    backoff = (backoff * 2).min(Duration::from_secs(30));
                    continue;
                }
            };
            if let Err(e) = listener.listen("gr_config_changed").await {
                tracing::warn!(error = %e, "config pg_listener LISTEN gr_config_changed failed; retrying");
                tokio::select! {
                    _ = tokio::time::sleep(backoff) => {},
                    _ = shutdown.changed() => break,
                }
                backoff = (backoff * 2).min(Duration::from_secs(30));
                continue;
            }
            if let Err(e) = listener.listen("gr_stream_events").await {
                tracing::warn!(error = %e, "config pg_listener LISTEN gr_stream_events failed; retrying");
                tokio::select! {
                    _ = tokio::time::sleep(backoff) => {},
                    _ = shutdown.changed() => break,
                }
                backoff = (backoff * 2).min(Duration::from_secs(30));
                continue;
            }

            loop {
                tokio::select! {
                    _ = shutdown.changed() => {
                        if *shutdown.borrow() {
                            return;
                        }
                    }
                    notif = listener.recv() => {
                        match notif {
                            Ok(msg) if msg.channel() == "gr_stream_events" => {
                                let Ok(parsed) = serde_json::from_str::<StreamNotifyPayload>(msg.payload()) else {
                                    continue;
                                };
                                if parsed.origin == origin_id() || parsed.schema != my_schema {
                                    continue;
                                }
                                if let Some(items) = parsed.batch {
                                    for item in items {
                                        apply_stream_event(
                                            &codes,
                                            &events,
                                            &item.event,
                                            item.user_id,
                                            item.unread,
                                            item.text,
                                        )
                                        .await;
                                    }
                                } else if let Some(event) = parsed.event.as_deref() {
                                    apply_stream_event(
                                        &codes,
                                        &events,
                                        event,
                                        parsed.user_id,
                                        parsed.unread,
                                        parsed.text,
                                    )
                                    .await;
                                }
                            }
                            Ok(msg) => {
                                let Ok(parsed) = serde_json::from_str::<ConfigNotifyPayload>(msg.payload()) else {
                                    continue;
                                };
                                if parsed.schema != my_schema {
                                    continue;
                                }
                                if matches!(
                                    parsed.table.as_str(),
                                    "code_groups"
                                        | "code_items"
                                        | "feature_flags"
                                        | "system_settings"
                                        | "workflow_transitions"
                                ) {
                                    match codes.reload(&db).await {
                                        Ok((_, etag)) => {
                                            events.publish_codes_local(etag);
                                        }
                                        Err(e) => {
                                            tracing::warn!(error = %e, "failed reloading CodeRegistry after pg_notify");
                                        }
                                    }
                                }
                                if matches!(
                                    parsed.table.as_str(),
                                    "system_settings"
                                        | "roles"
                                        | "role_permissions"
                                        | "groups"
                                        | "passkeys"
                                        | "biometric_credentials"
                                ) {
                                    if let Some(ref sc) = session_cache {
                                        sc.clear();
                                    }
                                }
                                if parsed.table == "system_settings" {
                                    let theme = codes.seasonal_theme().await;
                                    events.publish_theme_local(theme);
                                }
                            }
                            Err(e) => {
                                tracing::warn!(error = %e, "config pg_listener recv error; reconnecting");
                                break;
                            }
                        }
                    }
                }
            }
        }
    })
}
