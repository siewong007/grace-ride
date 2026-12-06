//! Declarative workflow transitions and entity status history helpers.
//!
//! Backed by `workflow_transitions` (seeded in `backend/seed.sql`) and
//! `entity_status_history` (`0001_init.sql`).

use serde::Serialize;
use sqlx::{PgConnection, PgPool};

use crate::error::AppResult;

#[derive(Clone, Debug, Serialize)]
pub struct WorkflowTransitionDto {
    pub workflow_key: String,
    pub from_status: String,
    pub to_status: String,
    pub required_perm: String,
    pub requires_reason: bool,
    pub auto_notify: bool,
    pub is_active: bool,
    pub description_en: String,
    pub description_zh: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct StatusHistoryDto {
    pub id: i64,
    pub entity_type: String,
    pub entity_id: i64,
    pub from_status: Option<String>,
    pub to_status: String,
    pub changed_by: Option<i64>,
    pub changed_by_name: Option<String>,
    pub reason: String,
    pub changed_at: String,
}

/// Set transaction-local actor and reason so `wf_record_status_history()` triggers
/// capture the exact acting user and reason without altering table UPDATE schemas.
pub async fn set_tx_actor_context(
    tx: &mut PgConnection,
    actor_id: Option<i64>,
    reason: Option<&str>,
) -> AppResult<()> {
    let actor_str = actor_id.map(|id| id.to_string()).unwrap_or_default();
    let reason_str = reason.unwrap_or_default().trim();
    sqlx::query!(
        r#"SELECT set_config('app.actor_id', $1, true) AS "a", set_config('app.status_reason', $2, true) AS "r""#,
        actor_str,
        reason_str
    )
    .fetch_one(tx)
    .await?;
    Ok(())
}

pub async fn list_transitions(
    db: &PgPool,
    workflow_key: Option<&str>,
) -> AppResult<Vec<WorkflowTransitionDto>> {
    let rows = sqlx::query!(
        r#"SELECT workflow_key, from_status, to_status, required_perm,
                  requires_reason, auto_notify, is_active, description_en, description_zh
           FROM workflow_transitions
           WHERE ($1::text IS NULL OR workflow_key = $1)
           ORDER BY workflow_key ASC, from_status ASC, to_status ASC"#,
        workflow_key
    )
    .fetch_all(db)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| WorkflowTransitionDto {
            workflow_key: r.workflow_key,
            from_status: r.from_status,
            to_status: r.to_status,
            required_perm: r.required_perm,
            requires_reason: r.requires_reason,
            auto_notify: r.auto_notify,
            is_active: r.is_active,
            description_en: r.description_en,
            description_zh: r.description_zh,
        })
        .collect())
}

pub async fn allowed_next_statuses(
    db: &PgPool,
    workflow_key: &str,
    from_status: &str,
) -> AppResult<Vec<String>> {
    let nexts = sqlx::query_scalar!(
        r#"SELECT to_status
           FROM workflow_transitions
           WHERE workflow_key = $1 AND from_status = $2 AND is_active = TRUE
           ORDER BY to_status ASC"#,
        workflow_key,
        from_status
    )
    .fetch_all(db)
    .await?;
    Ok(nexts)
}

pub async fn list_entity_history(
    db: &PgPool,
    entity_type: &str,
    entity_id: i64,
    limit: i64,
) -> AppResult<Vec<StatusHistoryDto>> {
    let clamped = limit.clamp(1, 200);
    let rows = sqlx::query!(
        r#"SELECT h.id, h.entity_type, h.entity_id, h.from_status, h.to_status,
                  h.changed_by, u.name AS "changed_by_name?", h.reason, h.changed_at
           FROM entity_status_history h
           LEFT JOIN users u ON u.id = h.changed_by
           WHERE h.entity_type = $1 AND h.entity_id = $2
           ORDER BY h.id DESC
           LIMIT $3"#,
        entity_type,
        entity_id,
        clamped
    )
    .fetch_all(db)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| StatusHistoryDto {
            id: r.id,
            entity_type: r.entity_type,
            entity_id: r.entity_id,
            from_status: r.from_status,
            to_status: r.to_status,
            changed_by: r.changed_by,
            changed_by_name: r.changed_by_name,
            reason: r.reason,
            changed_at: r.changed_at,
        })
        .collect())
}
