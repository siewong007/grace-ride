//! Server-sent events: push "something changed for you" to open tabs.
//!
//! Polling stays as the fallback. This only removes the wait between a change
//! and the next poll tick, so a dropped stream degrades quietly.
//!
//! Each signed-in user gets an independent bounded broadcast channel so a
//! church-wide announcement never overflows a single global ring buffer or wakes
//! unrelated users' open tabs.

use std::{
    collections::HashMap,
    convert::Infallible,
    sync::{Arc, Mutex as StdMutex, OnceLock, RwLock as StdRwLock},
    time::Duration,
};

use axum::{
    extract::State,
    response::sse::{Event, KeepAlive, Sse},
};
use serde::Serialize;
use tokio::sync::{broadcast, mpsc};
use tokio_stream::{
    wrappers::{BroadcastStream, IntervalStream, WatchStream},
    Stream, StreamExt,
};

use crate::{
    auth::CurrentUser,
    error::{bad, AppResult},
    i18n::ErrorKey,
    state::AppState,
};

/// `kind` is only a hint for the client: "notify" (ride/event/settlement
/// updates) or "chat" (a trip message).
#[derive(Clone, Debug)]
pub struct Push {
    pub user_id: i64,
    pub kind: &'static str,
}

#[derive(Clone, Debug)]
pub struct StreamEvent {
    pub kind: &'static str,
    pub unread: Option<i64>,
}

const USER_CHANNEL_CAPACITY: usize = 64;
const THEME_CHANNEL_CAPACITY: usize = 16;
const MAX_STREAMS_PER_USER: usize = 5;
const MAX_TOTAL_STREAMS: usize = 1000;
const RELAY_QUEUE_CAPACITY: usize = 2048;
const RELAY_BATCH_MAX_ITEMS: usize = 32;
const RELAY_BATCH_MAX_BYTES: usize = 6_500;

#[derive(Clone, Debug, Serialize)]
struct StreamRelayItem {
    event: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    user_id: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    unread: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
}

#[derive(Serialize)]
struct StreamRelayBatch<'a> {
    origin: &'a str,
    schema: &'a str,
    batch: &'a [StreamRelayItem],
}

#[derive(Clone)]
pub struct EventHub {
    channels: Arc<StdRwLock<HashMap<i64, broadcast::Sender<StreamEvent>>>>,
    theme_tx: broadcast::Sender<String>,
    codes_tx: broadcast::Sender<String>,
    relay_tx: Arc<OnceLock<mpsc::Sender<StreamRelayItem>>>,
}

impl Default for EventHub {
    fn default() -> Self {
        Self {
            channels: Arc::new(StdRwLock::new(HashMap::new())),
            theme_tx: broadcast::channel(THEME_CHANNEL_CAPACITY).0,
            codes_tx: broadcast::channel(THEME_CHANNEL_CAPACITY).0,
            relay_tx: Arc::new(OnceLock::new()),
        }
    }
}

impl EventHub {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn attach_relay_db(&self, db: sqlx::PgPool) {
        let (tx, mut rx) = mpsc::channel::<StreamRelayItem>(RELAY_QUEUE_CAPACITY);
        if self.relay_tx.set(tx).is_err() {
            return;
        }
        tokio::spawn(async move {
            let schema: String = sqlx::query_scalar("SELECT current_schema()::text")
                .fetch_one(&db)
                .await
                .unwrap_or_else(|_| "public".to_string());
            let origin = origin_id();
            let mut batch: Vec<StreamRelayItem> = Vec::with_capacity(RELAY_BATCH_MAX_ITEMS);
            let mut deferred: Option<StreamRelayItem> = None;
            loop {
                let first = match deferred.take() {
                    Some(item) => item,
                    None => match rx.recv().await {
                        Some(item) => item,
                        None => break,
                    },
                };
                batch.clear();
                let mut est_bytes = 64 + first.text.as_ref().map_or(0, String::len);
                batch.push(first);
                while batch.len() < RELAY_BATCH_MAX_ITEMS {
                    let Ok(next) = rx.try_recv() else {
                        break;
                    };
                    let item_bytes = 64 + next.text.as_ref().map_or(0, String::len);
                    if est_bytes + item_bytes > RELAY_BATCH_MAX_BYTES {
                        deferred = Some(next);
                        break;
                    }
                    est_bytes += item_bytes;
                    batch.push(next);
                }
                if let Ok(payload) = serde_json::to_string(&StreamRelayBatch {
                    origin,
                    schema: &schema,
                    batch: &batch,
                }) {
                    let _ = sqlx::query("SELECT pg_notify('gr_stream_events', $1)")
                        .bind(payload)
                        .execute(&db)
                        .await;
                }
            }
        });
    }

    fn emit_relay(
        &self,
        event_type: &'static str,
        user_id: Option<i64>,
        unread: Option<i64>,
        text: Option<String>,
    ) {
        let Some(tx) = self.relay_tx.get() else {
            return;
        };
        if let Err(mpsc::error::TrySendError::Full(_)) = tx.try_send(StreamRelayItem {
            event: event_type,
            user_id,
            unread,
            text,
        }) {
            tracing::warn!("SSE pg_notify relay queue full; skipping relay batch item");
        }
    }

    pub fn subscribe_theme(&self) -> broadcast::Receiver<String> {
        self.theme_tx.subscribe()
    }

    pub fn publish_theme_local(&self, theme: impl Into<String>) {
        let _ = self.theme_tx.send(theme.into());
    }

    pub fn publish_theme(&self, theme: impl Into<String>) {
        let theme = theme.into();
        self.emit_relay("theme", None, None, Some(theme.clone()));
        self.publish_theme_local(theme);
    }

    pub fn subscribe_codes(&self) -> broadcast::Receiver<String> {
        self.codes_tx.subscribe()
    }

    pub fn publish_codes_local(&self, etag: impl Into<String>) {
        let _ = self.codes_tx.send(etag.into());
    }

    pub fn publish_codes(&self, etag: impl Into<String>) {
        let etag = etag.into();
        self.emit_relay("codes", None, None, Some(etag.clone()));
        self.publish_codes_local(etag);
    }

    pub fn subscribe(&self, user_id: i64) -> broadcast::Receiver<StreamEvent> {
        {
            let map = self.channels.read().unwrap_or_else(|e| e.into_inner());
            if let Some(tx) = map.get(&user_id) {
                return tx.subscribe();
            }
        }
        let mut map = self.channels.write().unwrap_or_else(|e| e.into_inner());
        let tx = map
            .entry(user_id)
            .or_insert_with(|| broadcast::channel(USER_CHANNEL_CAPACITY).0);
        tx.subscribe()
    }

    pub fn send_local(&self, push: Push) -> Result<usize, Infallible> {
        let sender = {
            let map = self.channels.read().unwrap_or_else(|e| e.into_inner());
            map.get(&push.user_id).cloned()
        };
        match sender {
            Some(tx) => Ok(tx
                .send(StreamEvent {
                    kind: push.kind,
                    unread: None,
                })
                .unwrap_or(0)),
            None => Ok(0),
        }
    }

    pub fn send(&self, push: Push) -> Result<usize, Infallible> {
        self.emit_relay(
            "push",
            Some(push.user_id),
            None,
            Some(push.kind.to_string()),
        );
        self.send_local(push)
    }

    pub fn publish_unread_local(&self, user_id: i64, unread: i64) {
        let sender = {
            let map = self.channels.read().unwrap_or_else(|e| e.into_inner());
            map.get(&user_id).cloned()
        };
        if let Some(tx) = sender {
            let _ = tx.send(StreamEvent {
                kind: "unread",
                unread: Some(unread),
            });
        }
    }

    pub fn publish_unread(&self, user_id: i64, unread: i64) {
        self.emit_relay("unread", Some(user_id), Some(unread), None);
        self.publish_unread_local(user_id, unread);
    }

    fn remove_if_empty(&self, user_id: i64) {
        let mut map = self.channels.write().unwrap_or_else(|e| e.into_inner());
        if let Some(tx) = map.get(&user_id) {
            if tx.receiver_count() == 0 {
                map.remove(&user_id);
            }
        }
    }
}

struct StreamEntry {
    stream_id: u64,
    session_hash: String,
    revoke_tx: tokio::sync::watch::Sender<bool>,
}

static ORIGIN_ID: OnceLock<String> = OnceLock::new();
static EVENTS: OnceLock<EventHub> = OnceLock::new();
static ACTIVE_STREAMS: OnceLock<StdMutex<HashMap<i64, Vec<StreamEntry>>>> = OnceLock::new();
static NEXT_STREAM_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

pub fn origin_id() -> &'static str {
    ORIGIN_ID.get_or_init(|| uuid::Uuid::new_v4().to_string())
}

pub fn active_connections() -> usize {
    stream_map()
        .lock()
        .ok()
        .map(|map| map.values().map(Vec::len).sum())
        .unwrap_or(0)
}

fn stream_map() -> &'static StdMutex<HashMap<i64, Vec<StreamEntry>>> {
    ACTIVE_STREAMS.get_or_init(|| StdMutex::new(HashMap::new()))
}

struct StreamGuard {
    user_id: i64,
    stream_id: u64,
}
impl Drop for StreamGuard {
    fn drop(&mut self) {
        let mut became_empty = false;
        if let Ok(mut map) = stream_map().lock() {
            if let Some(entries) = map.get_mut(&self.user_id) {
                entries.retain(|e| e.stream_id != self.stream_id);
                if entries.is_empty() {
                    map.remove(&self.user_id);
                    became_empty = true;
                }
            }
        }
        if became_empty {
            if let Some(hub) = EVENTS.get() {
                hub.remove_if_empty(self.user_id);
            }
        }
    }
}

pub fn channel() -> EventHub {
    EVENTS.get_or_init(EventHub::new).clone()
}

/// Wake this user's open tabs. Dropped silently when nobody is listening.
pub fn publish(user_id: i64, kind: &'static str) {
    if let Some(hub) = EVENTS.get() {
        let _ = hub.send(Push { user_id, kind });
    }
}

/// Push an updated unread notification badge count to this user's open tabs.
pub fn publish_unread(user_id: i64, unread: i64) {
    if let Some(hub) = EVENTS.get() {
        hub.publish_unread(user_id, unread);
    }
}

/// Broadcast a church-wide seasonal theme hot-swap to all open streams.
pub fn publish_theme(theme: impl Into<String>) {
    if let Some(hub) = EVENTS.get() {
        hub.publish_theme(theme);
    }
}

/// Broadcast a reference-code / feature-flag cache ETag change to all open streams.
pub fn publish_codes(etag: impl Into<String>) {
    if let Some(hub) = EVENTS.get() {
        hub.publish_codes(etag);
    }
}

/// True when the user currently has at least one open live SSE stream.
pub fn has_active_stream(user_id: i64) -> bool {
    stream_map()
        .lock()
        .ok()
        .is_some_and(|map| map.get(&user_id).is_some_and(|entries| !entries.is_empty()))
}

/// Immediately terminate any active SSE streams on this replica for a revoked session hash.
pub fn revoke_session_local(session_hash: &str) {
    if let Ok(map) = stream_map().lock() {
        for entries in map.values() {
            for entry in entries {
                if entry.session_hash == session_hash {
                    let _ = entry.revoke_tx.send(true);
                }
            }
        }
    }
}

/// Immediately terminate any active SSE streams across all replicas for a revoked session hash.
pub fn revoke_session(session_hash: &str) {
    revoke_session_local(session_hash);
    if let Some(hub) = EVENTS.get() {
        hub.emit_relay("revoke_session", None, None, Some(session_hash.to_string()));
    }
}

/// Immediately terminate any active SSE streams on this replica for all other sessions of a user.
pub fn revoke_other_sessions_local(user_id: i64, keep_session_hash: &str) {
    if let Ok(map) = stream_map().lock() {
        if let Some(entries) = map.get(&user_id) {
            for entry in entries {
                if entry.session_hash != keep_session_hash {
                    let _ = entry.revoke_tx.send(true);
                }
            }
        }
    }
}

/// Immediately terminate any active SSE streams across all replicas for all other sessions of a user.
pub fn revoke_other_sessions(user_id: i64, keep_session_hash: &str) {
    revoke_other_sessions_local(user_id, keep_session_hash);
    if let Some(hub) = EVENTS.get() {
        hub.emit_relay(
            "revoke_other_sessions",
            Some(user_id),
            None,
            Some(keep_session_hash.to_string()),
        );
    }
}

/// Immediately terminate all active SSE streams on this replica owned by `user_id`.
pub fn revoke_user_local(user_id: i64) {
    if let Ok(map) = stream_map().lock() {
        if let Some(entries) = map.get(&user_id) {
            for entry in entries {
                let _ = entry.revoke_tx.send(true);
            }
        }
    }
}

/// Immediately terminate all active SSE streams across all replicas owned by `user_id`.
pub fn revoke_user(user_id: i64) {
    revoke_user_local(user_id);
    if let Some(hub) = EVENTS.get() {
        hub.emit_relay("revoke_user", Some(user_id), None, None);
    }
}

/// How often an open stream checks that its session is still valid.
const SESSION_CHECK: Duration = Duration::from_secs(60);

enum Tick {
    Push(Event),
    /// Result of the periodic session check.
    Session(bool),
}

/// Is this session still one the app accepts (not signed out, expired or disabled)?
pub async fn session_alive(db: &sqlx::PgPool, session_id: &str) -> bool {
    sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM sessions s JOIN users u ON u.id = s.user_id
         WHERE s.token = $1 AND s.expires_at > $2 AND s.locked_at IS NULL AND u.status IN ('active', 'pending')",
    )
    .bind(session_id)
    .bind(crate::util::now())
    .fetch_one(db)
    .await
    // Fail closed when session validity cannot be verified.
    .is_ok_and(|n| n > 0)
}

pub async fn handler(
    State(st): State<AppState>,
    u: CurrentUser,
) -> AppResult<Sse<impl Stream<Item = Result<Event, Infallible>>>> {
    let stream_id = NEXT_STREAM_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let (revoke_tx, revoke_rx) = tokio::sync::watch::channel(false);
    {
        let mut map = stream_map().lock().unwrap_or_else(|e| e.into_inner());
        let total: usize = map.values().map(Vec::len).sum();
        if total >= MAX_TOTAL_STREAMS {
            return Err(bad(u.lang, ErrorKey::RateLimited));
        }
        let entries = map.entry(u.id).or_default();
        if entries.len() >= MAX_STREAMS_PER_USER {
            return Err(bad(u.lang, ErrorKey::RateLimited));
        }
        entries.push(StreamEntry {
            stream_id,
            session_hash: u.session_id.clone(),
            revoke_tx,
        });
    }
    let guard = Arc::new(StreamGuard {
        user_id: u.id,
        stream_id,
    });
    let rx = st.events.subscribe(u.id);
    let theme_rx = st.events.subscribe_theme();
    let codes_rx = st.events.subscribe_codes();
    let pushes = BroadcastStream::new(rx).filter_map(move |msg| {
        // A lagged receiver just misses a tick; the next poll catches up.
        let ev = msg.ok()?;
        let sse = match ev.unread {
            Some(n) => Event::default().event("unread").data(n.to_string()),
            None => Event::default().data(ev.kind),
        };
        Some(Tick::Push(sse))
    });
    let theme_pushes = BroadcastStream::new(theme_rx).filter_map(|msg| {
        msg.ok()
            .map(|t| Tick::Push(Event::default().event("theme").data(t)))
    });
    let codes_pushes = BroadcastStream::new(codes_rx).filter_map(|msg| {
        msg.ok()
            .map(|etag| Tick::Push(Event::default().event("codes").data(etag)))
    });
    // Signing out, a session running out, or an admin disabling the member closes the
    // stream within a minute instead of leaving it open until the tab closes.
    let state = st.clone();
    let session_id = u.session_id.clone();
    let jitter = Duration::from_secs(stream_id % 15);
    let mut checks = tokio::time::interval_at(
        tokio::time::Instant::now() + SESSION_CHECK + jitter,
        SESSION_CHECK,
    );
    checks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let err_ticks = Arc::new(std::sync::atomic::AtomicU8::new(0));
    let checks = IntervalStream::new(checks).then(move |_| {
        let state = state.clone();
        let session_id = session_id.clone();
        let err_ticks = err_ticks.clone();
        async move {
            let tick =
                match crate::security::evaluate_session_alive_and_lock_checked(&state, &session_id)
                    .await
                {
                    Ok(true) => {
                        err_ticks.store(0, std::sync::atomic::Ordering::Relaxed);
                        true
                    }
                    Ok(false) => false,
                    Err(_) => {
                        // Fail closed after 3 consecutive DB errors (~3 min) instead of staying open forever.
                        let n = err_ticks.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
                        n < 3
                    }
                };
            Tick::Session(tick)
        }
    });
    let revoked =
        WatchStream::new(revoke_rx).filter_map(|revoked| revoked.then_some(Tick::Session(false)));
    let shutdown = WatchStream::new(st.shutdown.subscribe())
        .filter_map(|stop| stop.then_some(Tick::Session(false)));
    let stream = pushes
        .merge(theme_pushes)
        .merge(codes_pushes)
        .merge(checks)
        .merge(revoked)
        .merge(shutdown)
        .take_while(|t| !matches!(t, Tick::Session(false)))
        .filter_map(move |t| {
            let _hold = &guard;
            match t {
                Tick::Push(ev) => Some(Ok(ev)),
                Tick::Session(_) => None,
            }
        });
    Ok(Sse::new(stream).keep_alive(
        KeepAlive::new()
            .interval(Duration::from_secs(15))
            .text("keep-alive"),
    ))
}

#[cfg(test)]
mod tests {
    use super::EventHub;

    #[test]
    fn event_hub_broadcasts_seasonal_theme_updates() {
        let hub = EventHub::new();
        let mut rx_a = hub.subscribe_theme();
        let mut rx_b = hub.subscribe_theme();
        hub.publish_theme("christmas");
        assert_eq!(rx_a.try_recv().ok().as_deref(), Some("christmas"));
        assert_eq!(rx_b.try_recv().ok().as_deref(), Some("christmas"));
    }
}
