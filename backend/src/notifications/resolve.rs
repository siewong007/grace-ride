//! Keeps the unread badge honest once the work behind a notification is done.
//!
//! Two rules:
//! - **Actor rule:** any successful change a member makes to a ride, event, help ticket,
//!   reimbursement or settlement marks *their own* unread notifications about it read —
//!   they have evidently seen it.
//! - **Queue rule:** a "resolving" action (approve, claim, close, pay, …) also marks the
//!   role-broadcast queue notifications about that item read for *every* recipient
//!   (`event_type = 'staff_queue'`), so the other drivers or staff stop seeing a task
//!   someone else already picked up. Personal notifications to a passenger or driver
//!   are never touched by someone else's action.

use axum::{
    body::{Body, HttpBody},
    extract::{Request, State},
    http::Method,
    middleware::Next,
    response::{IntoResponse, Response},
};
use sqlx::PgPool;

use crate::{security::ResolvedSession, state::AppState, util::now};

/// `event_type` stamped on notifications broadcast to everyone holding a permission
/// (new ride requests for area drivers, help-desk queue, approval requests).
pub const QUEUE_EVENT: &str = "staff_queue";

/// Entity a request path acts on, plus the action segment after the id (if any).
#[derive(Debug, PartialEq, Eq)]
pub struct EntityAction<'a> {
    pub entity_type: &'static str,
    pub entity_id: i64,
    pub verb: Option<&'a str>,
}

const PREFIXES: &[(&str, &str)] = &[
    ("/admin/events/", "event"),
    ("/admin/rides/", "ride"),
    ("/rides/", "ride"),
    ("/events/", "event"),
    ("/help/", "help"),
    ("/reimbursements/", "reimbursement"),
    ("/settlements/", "settlement"),
];

/// Map an API path (with or without the `/api` prefix) to the entity it changes.
pub fn entity_from_path(path: &str) -> Option<EntityAction<'_>> {
    let path = path.strip_prefix("/api").unwrap_or(path);
    for (prefix, entity_type) in PREFIXES {
        let Some(rest) = path.strip_prefix(prefix) else {
            continue;
        };
        let mut segs = rest.split('/').filter(|s| !s.is_empty());
        let id: i64 = segs.next()?.parse().ok()?;
        if id <= 0 {
            return None;
        }
        // `/admin/events/{id}/plan/approve` → verb "approve".
        let verb = segs.next_back();
        return Some(EntityAction {
            entity_type,
            entity_id: id,
            verb,
        });
    }
    None
}

/// Actions that settle the task a queue notification asked someone to do.
pub fn is_resolving_verb(entity_type: &str, verb: Option<&str>) -> bool {
    let Some(v) = verb else { return false };
    match entity_type {
        "ride" => matches!(
            v,
            // `return` settles the approval task; the drivers' request is then reopened.
            "approve" | "return" | "reassign" | "claim" | "cancel" | "complete" | "no-show"
        ),
        "help" => matches!(v, "claim" | "close"),
        "reimbursement" => matches!(v, "review" | "pay"),
        "event" => matches!(v, "approve" | "return" | "cancel" | "finish"),
        "settlement" => matches!(v, "close" | "publish"),
        _ => false,
    }
}

/// Paths that change an entity but say nothing about having read its notifications
/// (high-frequency background writes).
fn is_passive_write(verb: Option<&str>) -> bool {
    matches!(verb, Some("location"))
}

/// Link of the per-area "New ride request" broadcast to drivers.
const DRIVE_REQUEST_LINK: &str = "/drive";

/// Which queue copies to hand back when an action puts the task back up for grabs.
#[derive(Debug, PartialEq, Eq)]
enum Reopen {
    /// Every shared copy about the item (help ticket released).
    All,
    /// Only copies with this link (a ride back to `pending_driver`: the drivers' request).
    Link(&'static str),
}

/// Actions that can put a task back in the queue. `body` is the request JSON, when read.
fn reopens(entity_type: &str, verb: Option<&str>, body: Option<&[u8]>) -> Option<Reopen> {
    match (entity_type, verb) {
        // Driver withdraws, or staff send the ride back: it needs a driver again.
        ("ride", Some("withdraw" | "return")) => Some(Reopen::Link(DRIVE_REQUEST_LINK)),
        // Passenger declines the offered driver.
        ("ride", Some("respond"))
            if body.is_some_and(|b| json_flag(b, "accept") == Some(false)) =>
        {
            Some(Reopen::Link(DRIVE_REQUEST_LINK))
        }
        ("help", Some("claim")) if body.is_some_and(is_release) => Some(Reopen::All),
        _ => None,
    }
}

/// Whether the guard must read the request body to classify this action.
fn needs_body(entity_type: &str, verb: Option<&str>) -> bool {
    matches!(
        (entity_type, verb),
        ("help", Some("claim")) | ("ride", Some("respond"))
    )
}

/// Push-tag prefix the notification engine uses for an entity type (`ride-42`, `reimb-7`).
pub fn tag_prefix(entity_type: &str) -> &str {
    match entity_type {
        "reimbursement" => "reimb",
        other => other,
    }
}

/// Mark notifications about one entity read and push the new unread count to every
/// member whose badge changed. Only rows with `id <= max_id` (those that existed before the
/// action ran) are touched, so follow-up notifications the action itself just sent
/// (e.g. "awaiting payment" after an approval) stay unread. Returns the affected user ids.
pub async fn mark_entity_read(
    db: &PgPool,
    actor_id: i64,
    entity_type: &str,
    entity_id: i64,
    clear_queue: bool,
    max_id: i64,
) -> Vec<i64> {
    let rows: Vec<(i64,)> = match sqlx::query_as(
        "UPDATE notifications SET read_at = $1
         WHERE read_at IS NULL AND entity_type = $2 AND entity_id = $3 AND id <= $7
           AND (user_id = $4 OR ($5 AND event_type = $6))
         RETURNING user_id",
    )
    .bind(now())
    .bind(entity_type)
    .bind(entity_id)
    .bind(actor_id)
    .bind(clear_queue)
    .bind(QUEUE_EVENT)
    .bind(max_id)
    .fetch_all(db)
    .await
    {
        Ok(rows) => rows,
        Err(e) => {
            tracing::warn!(error = %e, entity_type, entity_id, "auto-read of entity notifications failed");
            return Vec::new();
        }
    };
    let mut users: Vec<i64> = rows.into_iter().map(|(u,)| u).collect();
    users.sort_unstable();
    users.dedup();
    publish_counts(db, &users).await;
    users
}

/// Hand a reopened task back: mark the other recipients' shared copies unread again and
/// push their new counts. Only copies that existed before the action (`id <= max_id`).
pub async fn reopen_queue(
    db: &PgPool,
    actor_id: i64,
    entity_type: &str,
    entity_id: i64,
    link: Option<&str>,
    max_id: i64,
) -> Vec<i64> {
    let rows: Vec<(i64,)> = match sqlx::query_as(
        "UPDATE notifications SET read_at = NULL
         WHERE read_at IS NOT NULL AND entity_type = $1 AND entity_id = $2 AND event_type = $3
           AND user_id <> $4 AND id <= $5 AND ($6::TEXT IS NULL OR link = $6)
         RETURNING user_id",
    )
    .bind(entity_type)
    .bind(entity_id)
    .bind(QUEUE_EVENT)
    .bind(actor_id)
    .bind(max_id)
    .bind(link)
    .fetch_all(db)
    .await
    {
        Ok(rows) => rows,
        Err(e) => {
            tracing::warn!(error = %e, entity_type, entity_id, "reopening queue notifications failed");
            return Vec::new();
        }
    };
    let mut users: Vec<i64> = rows.into_iter().map(|(u,)| u).collect();
    users.sort_unstable();
    users.dedup();
    publish_counts(db, &users).await;
    users
}

async fn publish_counts(db: &PgPool, users: &[i64]) {
    if users.is_empty() {
        return;
    }
    match sqlx::query_as::<_, (i64, i64)>(
        "SELECT u.id, (SELECT COUNT(*) FROM notifications n WHERE n.user_id = u.id AND n.read_at IS NULL)
         FROM unnest($1::BIGINT[]) AS u(id)",
    )
    .bind(users)
    .fetch_all(db)
    .await
    {
        Ok(counts) => {
            for (uid, unread) in counts {
                crate::stream::publish_unread(uid, unread);
            }
        }
        Err(e) => tracing::warn!(error = %e, "unread recount after auto-read failed"),
    }
}

fn json_flag(body: &[u8], key: &str) -> Option<bool> {
    serde_json::from_slice::<serde_json::Value>(body)
        .ok()
        .and_then(|v| v.get(key).and_then(serde_json::Value::as_bool))
}

/// Largest JSON body the guard will buffer to inspect (claim flags, `changed` results).
const INSPECT_LIMIT: usize = 16 * 1024;

/// `{"claim": false}` releases a claim: the task goes back to the queue, so it must not
/// clear everyone else's copy.
fn is_release(body: &[u8]) -> bool {
    json_flag(body, "claim") == Some(false)
}

/// A 2xx reply of `{"changed": false}` means nothing happened (e.g. releasing someone else's claim).
fn reports_no_change(body: &[u8]) -> bool {
    json_flag(body, "changed") == Some(false)
}

/// After a successful write to an entity route, apply the actor and queue rules in the
/// background so the response is not held up.
pub async fn entity_read_guard(State(st): State<AppState>, req: Request, next: Next) -> Response {
    let is_write = matches!(
        *req.method(),
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    );
    let target = if is_write {
        req.extensions()
            .get::<ResolvedSession>()
            .and_then(|s| match s {
                ResolvedSession::Valid(d) if d.status == "active" => {
                    Some((d.id, crate::i18n::Lang::from_code(&d.lang)))
                }
                _ => None,
            })
            .and_then(|(uid, lang)| {
                let ea = entity_from_path(req.uri().path())?;
                if is_passive_write(ea.verb) {
                    return None;
                }
                let queue = is_resolving_verb(ea.entity_type, ea.verb);
                let verb = ea.verb.map(str::to_owned);
                Some((uid, lang, ea.entity_type, ea.entity_id, queue, verb))
            })
    } else {
        None
    };
    let Some((uid, lang, entity_type, entity_id, mut queue, verb)) = target else {
        return next.run(req).await;
    };
    let verb = verb.as_deref();
    // Newest notification id before the handler runs; anything the action itself sends is newer.
    let max_id: i64 = match sqlx::query_scalar("SELECT COALESCE(MAX(id), 0) FROM notifications")
        .fetch_one(&st.db)
        .await
    {
        Ok(id) => id,
        Err(e) => {
            tracing::warn!(error = %e, "auto-read: could not read notification high-water mark");
            return next.run(req).await;
        }
    };

    // Claims may be releases and replies may be declines; peek at the (small) JSON body.
    let (req, reopen) = if needs_body(entity_type, verb) {
        let (parts, body) = req.into_parts();
        let Ok(bytes) = axum::body::to_bytes(body, INSPECT_LIMIT).await else {
            return crate::error::bad(lang, crate::i18n::ErrorKey::InvalidAction).into_response();
        };
        if is_release(&bytes) {
            queue = false;
        }
        let reopen = reopens(entity_type, verb, Some(&bytes));
        (Request::from_parts(parts, Body::from(bytes)), reopen)
    } else {
        (req, reopens(entity_type, verb, None))
    };

    let res = next.run(req).await;
    if !res.status().is_success() {
        return res;
    }

    // A `{"changed": false}` reply means nothing happened: neither resolve nor reopen.
    // Only replies whose exact size is known and small are read; others count as a change.
    let mut changed = true;
    let res = if (queue || reopen.is_some())
        && res
            .body()
            .size_hint()
            .exact()
            .is_some_and(|n| n as usize <= INSPECT_LIMIT)
    {
        let (parts, body) = res.into_parts();
        match axum::body::to_bytes(body, INSPECT_LIMIT).await {
            Ok(bytes) => {
                changed = !reports_no_change(&bytes);
                Response::from_parts(parts, Body::from(bytes))
            }
            Err(e) => {
                // The action already committed: never turn it into an error. Skip auto-read.
                tracing::warn!(error = %e, "could not buffer response for auto-read check");
                return Response::from_parts(parts, Body::empty());
            }
        }
    } else {
        res
    };

    let db = st.db.clone();
    tokio::spawn(async move {
        mark_entity_read(&db, uid, entity_type, entity_id, queue && changed, max_id).await;
        if changed {
            match reopen {
                Some(Reopen::All) => {
                    reopen_queue(&db, uid, entity_type, entity_id, None, max_id).await;
                }
                Some(Reopen::Link(link)) => {
                    reopen_queue(&db, uid, entity_type, entity_id, Some(link), max_id).await;
                }
                None => {}
            }
        }
    });
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_entity_paths() {
        assert_eq!(
            entity_from_path("/api/rides/42/approve"),
            Some(EntityAction {
                entity_type: "ride",
                entity_id: 42,
                verb: Some("approve")
            })
        );
        assert_eq!(
            entity_from_path("/help/7"),
            Some(EntityAction {
                entity_type: "help",
                entity_id: 7,
                verb: None
            })
        );
        assert_eq!(
            entity_from_path("/admin/events/3/plan/approve"),
            Some(EntityAction {
                entity_type: "event",
                entity_id: 3,
                verb: Some("approve")
            })
        );
        assert_eq!(entity_from_path("/rides/mine"), None);
        assert_eq!(entity_from_path("/help/guides/9/feedback"), None);
        assert_eq!(entity_from_path("/notifications/5/read"), None);
        assert_eq!(entity_from_path("/rides/0/cancel"), None);
    }

    #[test]
    fn resolving_verbs_are_scoped_per_entity() {
        assert!(is_resolving_verb("ride", Some("claim")));
        assert!(is_resolving_verb("help", Some("close")));
        assert!(!is_resolving_verb("help", Some("replies")));
        assert!(!is_resolving_verb("ride", Some("readiness")));
        assert!(!is_resolving_verb("ride", None));
        assert!(is_passive_write(Some("location")));
    }

    #[test]
    fn release_and_no_op_bodies_are_detected() {
        assert!(is_release(br#"{"claim":false}"#));
        assert!(!is_release(br#"{"claim":true}"#));
        assert!(!is_release(b""));
        assert!(reports_no_change(br#"{"ok":true,"changed":false}"#));
        assert!(!reports_no_change(br#"{"ok":true,"changed":true}"#));
        assert!(!reports_no_change(br#"{"ok":true}"#));
        assert_eq!(tag_prefix("reimbursement"), "reimb");
        assert_eq!(
            reopens("ride", Some("respond"), Some(br#"{"accept":false}"#)),
            Some(Reopen::Link("/drive"))
        );
        assert_eq!(
            reopens("ride", Some("respond"), Some(br#"{"accept":true}"#)),
            None
        );
        assert_eq!(
            reopens("ride", Some("withdraw"), None),
            Some(Reopen::Link("/drive"))
        );
        assert_eq!(
            reopens("ride", Some("return"), None),
            Some(Reopen::Link("/drive"))
        );
        assert_eq!(
            reopens("help", Some("claim"), Some(br#"{"claim":false}"#)),
            Some(Reopen::All)
        );
        assert_eq!(
            reopens("help", Some("claim"), Some(br#"{"claim":true}"#)),
            None
        );
        assert_eq!(tag_prefix("ride"), "ride");
    }
}
