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
    extract::{Request, State},
    http::Method,
    middleware::Next,
    response::Response,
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
        let verb = segs.last();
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

/// Mark notifications about one entity read and push the new unread count to every
/// member whose badge changed. Returns the affected user ids.
pub async fn mark_entity_read(
    db: &PgPool,
    actor_id: i64,
    entity_type: &str,
    entity_id: i64,
    clear_queue: bool,
) -> Vec<i64> {
    let rows: Vec<(i64,)> = sqlx::query_as(
        "UPDATE notifications SET read_at = $1
         WHERE read_at IS NULL AND entity_type = $2 AND entity_id = $3
           AND (user_id = $4 OR ($5 AND event_type = $6))
         RETURNING user_id",
    )
    .bind(now())
    .bind(entity_type)
    .bind(entity_id)
    .bind(actor_id)
    .bind(clear_queue)
    .bind(QUEUE_EVENT)
    .fetch_all(db)
    .await
    .unwrap_or_default();
    let mut users: Vec<i64> = rows.into_iter().map(|(u,)| u).collect();
    users.sort_unstable();
    users.dedup();
    if users.is_empty() {
        return users;
    }
    let counts: Vec<(i64, i64)> = sqlx::query_as(
        "SELECT u.id, (SELECT COUNT(*) FROM notifications n WHERE n.user_id = u.id AND n.read_at IS NULL)
         FROM unnest($1::BIGINT[]) AS u(id)",
    )
    .bind(&users)
    .fetch_all(db)
    .await
    .unwrap_or_default();
    for (uid, unread) in counts {
        crate::stream::publish_unread(uid, unread);
    }
    users
}

/// After a successful write to an entity route, apply the actor and queue rules.
pub async fn entity_read_guard(State(st): State<AppState>, req: Request, next: Next) -> Response {
    let is_write = matches!(
        *req.method(),
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    );
    let target = if is_write {
        req.extensions()
            .get::<ResolvedSession>()
            .and_then(|s| match s {
                ResolvedSession::Valid(d) if d.status == "active" => Some(d.id),
                _ => None,
            })
            .and_then(|uid| {
                let ea = entity_from_path(req.uri().path())?;
                if is_passive_write(ea.verb) {
                    return None;
                }
                let queue = is_resolving_verb(ea.entity_type, ea.verb);
                Some((uid, ea.entity_type, ea.entity_id, queue))
            })
    } else {
        None
    };
    let res = next.run(req).await;
    if let Some((uid, et, eid, queue)) = target {
        if res.status().is_success() {
            mark_entity_read(&st.db, uid, et, eid, queue).await;
        }
    }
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
}
