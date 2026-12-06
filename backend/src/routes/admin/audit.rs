//! Admin audit log search, pagination, and streaming CSV export.

use std::collections::HashMap;

use axum::{
    body::Body,
    extract::{Query, State},
    http::{header, StatusCode},
    response::Response,
    Json,
};
use chrono::NaiveDate;
use serde::Deserialize;
use serde_json::{json, Value};
use tokio_stream::StreamExt;

use crate::auth::CurrentUser;
use crate::error::{bad, AppError, AppResult};
use crate::i18n::ErrorKey;
use crate::perms::{Act, Page};
use crate::state::AppState;
use crate::util::{escape_like, now, require, Lang};

#[derive(Deserialize)]
pub(super) struct AuditQuery {
    entity: Option<String>,
    entity_id: Option<i64>,
    action: Option<String>,
    actor_id: Option<i64>,
    /// Text to find in the actor's name, the action, the object or the detail.
    q: Option<String>,
    /// Filter to security-sensitive events only.
    security: Option<bool>,
    /// First and last day to include, `YYYY-MM-DD`.
    from: Option<String>,
    to: Option<String>,
    /// Entries older than this id: the `next_before` of the previous page.
    before: Option<i64>,
    limit: Option<i64>,
}

/// Entries per page of the audit log unless the caller asks for fewer or more.
const AUDIT_PAGE: i64 = 100;
const AUDIT_PAGE_MAX: i64 = 200;

fn audit_attendance(action: &str, detail: &str) -> Option<(i64, &'static str)> {
    if action != "event.attendance" {
        return None;
    }
    let (member, value) = detail.strip_prefix("user ")?.split_once(" = ")?;
    let status = match value {
        "Some(true)" => "attended",
        "Some(false)" => "absent",
        "None" => "cleared",
        _ => return None,
    };
    Some((member.parse().ok()?, status))
}

/// Live lookup SQL used only for legacy/unpopulated rows (`entity_name = ''`) or
/// locale-specific `guide_workflow` titles on the bounded page/export rows.
fn audit_name_sql(lang: Lang, alias: &str) -> String {
    let guide_title = match lang {
        Lang::Zh => "title_zh",
        Lang::En => "title_en",
    };
    format!(
        r"COALESCE(
            CASE WHEN {alias}.entity = 'guide_workflow' THEN (SELECT {guide_title} FROM guide_workflows WHERE id = {alias}.entity_id) END,
            NULLIF({alias}.entity_name, ''),
            CASE {alias}.entity
                WHEN 'user' THEN (SELECT name FROM users WHERE id = {alias}.entity_id)
                WHEN 'ride' THEN (SELECT p.name FROM rides r JOIN users p ON p.id = r.passenger_id WHERE r.id = {alias}.entity_id)
                WHEN 'event' THEN (SELECT title FROM events WHERE id = {alias}.entity_id)
                WHEN 'group' THEN (SELECT name FROM groups WHERE id = {alias}.entity_id)
                WHEN 'area' THEN (SELECT name FROM areas WHERE id = {alias}.entity_id)
                WHEN 'settlement' THEN (SELECT title FROM settlements WHERE id = {alias}.entity_id)
                WHEN 'settlement_share' THEN (SELECT p.name FROM settlement_shares s JOIN users p ON p.id = s.user_id WHERE s.id = {alias}.entity_id)
                WHEN 'reimbursement' THEN (SELECT p.name FROM reimbursements r JOIN users p ON p.id = r.user_id WHERE r.id = {alias}.entity_id)
                WHEN 'announcement' THEN (SELECT title FROM announcements WHERE id = {alias}.entity_id)
                WHEN 'help_ticket' THEN (SELECT subject FROM help_tickets WHERE id = {alias}.entity_id)
                WHEN 'file' THEN (SELECT NULLIF(original_name, '') FROM files WHERE id = {alias}.entity_id)
                WHEN 'invite' THEN (SELECT COALESCE(NULLIF(name, ''), NULLIF(email, '')) FROM invites WHERE id = {alias}.entity_id)
                WHEN 'recovery' THEN (SELECT email FROM recovery_requests WHERE id = {alias}.entity_id)
                WHEN 'visitor_pass' THEN (SELECT name FROM visitor_passes WHERE id = {alias}.entity_id)
                WHEN 'role' THEN CASE
                    WHEN {alias}.action = 'role.update' THEN COALESCE(
                        (SELECT NULLIF(name, '') FROM roles WHERE key = split_part({alias}.detail, ':', 1)),
                        NULLIF(split_part({alias}.detail, ':', 1), ''))
                    ELSE substring({alias}.detail from '^(.*) \([a-z][a-z0-9_]*\)[:;]')
                END
            END,
            CASE
                WHEN {alias}.action IN ('group.create', 'group.update', 'group.delete', 'area.create',
                                  'announcement.create', 'announcement.update', 'announcement.delete',
                                  'settlement.create', 'event.create', 'event.cancel')
                    THEN NULLIF({alias}.detail, '')
                WHEN {alias}.action = 'settlement.delete' THEN NULLIF(regexp_replace({alias}.detail, '^draft: ', ''), '')
            END
        )"
    )
}

/// 管理员可查看谁在何时修改了安排。 Newest first, one page at a time: `next_before` is
/// the cursor for the next page and is null on the last one, so the whole retained log
/// can be read, not just its newest entries.
pub(super) async fn audit_log(
    State(st): State<AppState>,
    u: CurrentUser,
    Query(q): Query<AuditQuery>,
) -> AppResult<Json<Value>> {
    require(&u, Page::AdminAudit, Act::View)?;
    let day = |s: &Option<String>| -> AppResult<Option<NaiveDate>> {
        match s.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            None => Ok(None),
            Some(s) => NaiveDate::parse_from_str(s, "%Y-%m-%d")
                .map(Some)
                .map_err(|_| bad(u.lang, ErrorKey::InvalidDate)),
        }
    };
    // `created_at` is ISO text, so a date bounds it as a plain string comparison.
    let from = day(&q.from)?.map(|d| d.to_string());
    let until = day(&q.to)?
        .and_then(|d| d.succ_opt())
        .map(|d| d.to_string());
    // The search text is matched literally: `%` and `_` are not wildcards.
    let like =
        q.q.as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| format!("%{}%", escape_like(s)));
    let action = q.action.filter(|a| !a.is_empty());
    let entity = q.entity.filter(|e| !e.is_empty());
    let limit = q.limit.unwrap_or(AUDIT_PAGE).clamp(1, AUDIT_PAGE_MAX);

    enum BindVal<'a> {
        I64(i64),
        Str(&'a str),
    }
    let mut conds: Vec<String> = Vec::new();
    let mut params: Vec<BindVal<'_>> = Vec::new();
    if let Some(e) = entity.as_deref() {
        params.push(BindVal::Str(e));
        conds.push(format!("a.entity = ${}", params.len()));
    }
    if let Some(eid) = q.entity_id {
        params.push(BindVal::I64(eid));
        conds.push(format!("a.entity_id = ${}", params.len()));
    }
    if let Some(l) = like.as_deref() {
        params.push(BindVal::Str(l));
        let p = params.len();
        conds.push(format!(
            "(a.action ILIKE ${p} ESCAPE '\\' OR a.entity ILIKE ${p} ESCAPE '\\' OR a.detail ILIKE ${p} ESCAPE '\\' OR u.name ILIKE ${p} ESCAPE '\\' OR a.entity_name ILIKE ${p} ESCAPE '\\'
              OR (a.entity = 'guide_workflow' AND EXISTS (SELECT 1 FROM guide_workflows gw WHERE gw.id = a.entity_id AND (gw.title_zh ILIKE ${p} ESCAPE '\\' OR gw.title_en ILIKE ${p} ESCAPE '\\'))))"
        ));
    }
    if let Some(f) = from.as_deref() {
        params.push(BindVal::Str(f));
        conds.push(format!("a.created_at >= ${}", params.len()));
    }
    if let Some(u_day) = until.as_deref() {
        params.push(BindVal::Str(u_day));
        conds.push(format!("a.created_at < ${}", params.len()));
    }
    if let Some(b) = q.before {
        params.push(BindVal::I64(b));
        conds.push(format!("a.id < ${}", params.len()));
    }
    if let Some(act) = action.as_deref() {
        params.push(BindVal::Str(act));
        conds.push(format!("a.action = ${}", params.len()));
    }
    if let Some(aid) = q.actor_id {
        params.push(BindVal::I64(aid));
        conds.push(format!("a.actor_id = ${}", params.len()));
    }
    if q.security.unwrap_or(false) {
        conds.push(
            "(a.action LIKE 'login.%' OR a.action LIKE 'totp.%' OR a.action LIKE 'password.%' OR a.action LIKE 'passkey.%' OR a.action LIKE 'biometric.%' OR a.action LIKE 'google.%' OR a.action LIKE 'recovery.%' OR a.action LIKE 'session%' OR a.action LIKE 'role.%' OR a.action = 'pdpa.export')".to_string(),
        );
    }
    let where_sql = if conds.is_empty() {
        String::new()
    } else {
        format!("WHERE {}", conds.join(" AND "))
    };
    let lim_p = params.len() + 1;
    let sql = if like.is_some() {
        format!(
            "WITH paged AS (
                 SELECT a.id, a.actor_id, u.name AS actor_name, a.action, a.entity, a.entity_id,
                        a.entity_name, a.detail, a.created_at
                 FROM audit_logs a LEFT JOIN users u ON u.id=a.actor_id
                 {where_sql}
                 ORDER BY a.id DESC LIMIT ${lim_p}
             )
             SELECT paged.id, paged.actor_id, paged.actor_name, paged.action, paged.entity, paged.entity_id,
                    {name},
                    CASE WHEN paged.entity = 'ride' THEN (SELECT pickup_at FROM rides WHERE id = paged.entity_id) END,
                    paged.detail, paged.created_at
             FROM paged
             ORDER BY paged.id DESC",
            name = audit_name_sql(u.lang, "paged"),
        )
    } else {
        format!(
            "WITH paged AS (
                 SELECT a.id, a.actor_id, a.action, a.entity, a.entity_id,
                        a.entity_name, a.detail, a.created_at
                 FROM audit_logs a
                 {where_sql}
                 ORDER BY a.id DESC LIMIT ${lim_p}
             )
             SELECT paged.id, paged.actor_id, u.name AS actor_name, paged.action, paged.entity, paged.entity_id,
                    {name},
                    CASE WHEN paged.entity = 'ride' THEN (SELECT pickup_at FROM rides WHERE id = paged.entity_id) END,
                    paged.detail, paged.created_at
             FROM paged
             LEFT JOIN users u ON u.id = paged.actor_id
             ORDER BY paged.id DESC",
            name = audit_name_sql(u.lang, "paged"),
        )
    };
    // One row more than the page shows whether another page follows.
    let mut query = sqlx::query_as::<
        _,
        (
            i64,
            Option<i64>,
            Option<String>,
            String,
            String,
            Option<i64>,
            Option<String>,
            Option<String>,
            String,
            String,
        ),
    >(sqlx::AssertSqlSafe(&*sql));
    for p in &params {
        query = match p {
            BindVal::I64(v) => query.bind(*v),
            BindVal::Str(v) => query.bind(*v),
        };
    }
    let mut rows = query.bind(limit + 1).fetch_all(&st.db).await?;
    let more = rows.len() as i64 > limit;
    rows.truncate(limit as usize);
    let next_before = rows.last().filter(|_| more).map(|r| r.0);
    let attendance: Vec<_> = rows
        .iter()
        .map(|(_, _, _, action, _, _, _, _, detail, _)| audit_attendance(action, detail))
        .collect();
    let member_ids: Vec<_> = attendance.iter().flatten().map(|(id, _)| *id).collect();
    let member_names: HashMap<i64, String> = if member_ids.is_empty() {
        HashMap::new()
    } else {
        sqlx::query_as("SELECT id, name FROM users WHERE id = ANY($1)")
            .bind(&member_ids)
            .fetch_all(&st.db)
            .await?
            .into_iter()
            .collect()
    };
    let retention_days: i64 = sqlx::query_scalar::<_, String>(
        "SELECT value FROM system_settings WHERE key='audit_retention_days'",
    )
    .fetch_optional(&st.db)
    .await
    .ok()
    .flatten()
    .and_then(|s| s.parse::<i64>().ok())
    .unwrap_or(st.cfg.audit_retention_days);

    Ok(Json(json!({
        "items": rows.into_iter().zip(attendance).map(|((id, aid, actor, action, entity, eid, name, entity_at, detail, at), attendance)| {
            let attendance = attendance.map(|(member_id, status)| json!({
                "member_id": member_id, "member_name": member_names.get(&member_id), "status": status,
            }));
            json!({
                "id": id, "actor_id": aid, "actor": actor, "action": action, "entity": entity, "entity_id": eid,
                "entity_name": name, "entity_at": entity_at, "detail": detail, "attendance": attendance, "created_at": at,
            })
        }).collect::<Vec<_>>(),
        "next_before": next_before,
        "retention_days": retention_days,
    })))
}

#[derive(Deserialize)]
pub(super) struct AuditExportQuery {
    entity: Option<String>,
    entity_id: Option<i64>,
    action: Option<String>,
    actor_id: Option<i64>,
    q: Option<String>,
    security: Option<bool>,
    from: Option<String>,
    to: Option<String>,
    limit: Option<i64>,
}

fn escape_csv_field(s: &str) -> String {
    crate::util::escape_csv_cell(s)
}

const AUDIT_EXPORT_MAX: i64 = 50_000;

/// Stream audit logs directly to client as CSV without buffering the full dataset in memory.
pub(super) async fn audit_export(
    State(st): State<AppState>,
    u: CurrentUser,
    Query(q): Query<AuditExportQuery>,
) -> AppResult<Response> {
    require(&u, Page::AdminAudit, Act::View)?;
    let day = |s: &Option<String>| -> AppResult<Option<NaiveDate>> {
        match s.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            None => Ok(None),
            Some(s) => NaiveDate::parse_from_str(s, "%Y-%m-%d")
                .map(Some)
                .map_err(|_| bad(u.lang, ErrorKey::InvalidDate)),
        }
    };
    let from = day(&q.from)?.map(|d| d.to_string());
    let until = day(&q.to)?
        .and_then(|d| d.succ_opt())
        .map(|d| d.to_string());
    let like =
        q.q.as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| format!("%{}%", escape_like(s)));
    let action = q.action.filter(|a| !a.is_empty());
    let entity = q.entity.filter(|e| !e.is_empty());
    let limit = q
        .limit
        .unwrap_or(AUDIT_EXPORT_MAX)
        .clamp(1, AUDIT_EXPORT_MAX);

    let pool = st.db.clone();
    let sql = format!(
        "SELECT a.id, a.actor_id, u.name, a.action, a.entity, a.entity_id, {name}, a.detail, a.created_at \
         FROM audit_logs a LEFT JOIN users u ON u.id=a.actor_id \
         WHERE ($1::text IS NULL OR a.entity = $1) \
           AND ($2::bigint IS NULL OR a.entity_id = $2) \
           AND ($3::text IS NULL OR a.action ILIKE $3 ESCAPE '\\' OR a.entity ILIKE $3 ESCAPE '\\' OR a.detail ILIKE $3 ESCAPE '\\' OR u.name ILIKE $3 ESCAPE '\\' OR a.entity_name ILIKE $3 ESCAPE '\\' \
                OR (a.entity = 'guide_workflow' AND EXISTS (SELECT 1 FROM guide_workflows gw WHERE gw.id = a.entity_id AND (gw.title_zh ILIKE $3 ESCAPE '\\' OR gw.title_en ILIKE $3 ESCAPE '\\')))) \
           AND ($4::text IS NULL OR a.created_at >= $4) \
           AND ($5::text IS NULL OR a.created_at < $5) \
           AND ($6::text IS NULL OR a.action = $6) \
           AND ($7::bigint IS NULL OR a.actor_id = $7) \
           AND ($9::bool = FALSE OR a.action LIKE 'login.%' OR a.action LIKE 'totp.%' OR a.action LIKE 'password.%' OR a.action LIKE 'passkey.%' OR a.action LIKE 'biometric.%' OR a.action LIKE 'google.%' OR a.action LIKE 'recovery.%' OR a.action LIKE 'session%' OR a.action LIKE 'role.%' OR a.action = 'pdpa.export') \
         ORDER BY a.id DESC LIMIT $8",
        name = audit_name_sql(u.lang, "a"),
    );
    let stream = async_stream::stream! {
        // UTF-8 BOM so Excel and spreadsheet viewers recognize UTF-8 encoding (CJK text).
        yield Ok::<String, std::io::Error>("\u{FEFF}ID,Timestamp,Actor ID,Actor,Action,Entity,Entity ID,Entity Name,Detail\r\n".to_string());

        let mut rows = sqlx::query_as::<_, (i64, Option<i64>, Option<String>, String, String, Option<i64>, Option<String>, String, String)>(sqlx::AssertSqlSafe(&*sql))
        .bind(&entity)
        .bind(q.entity_id)
        .bind(&like)
        .bind(&from)
        .bind(&until)
        .bind(&action)
        .bind(q.actor_id)
        .bind(limit)
        .bind(q.security.unwrap_or(false))
        .fetch(&pool);

        while let Some(row) = rows.next().await {
            match row {
                Ok((id, aid, actor, act, ent, eid, name, detail, at)) => {
                    let line = format!(
                        "{},{},{},{},{},{},{},{},{}\r\n",
                        id,
                        escape_csv_field(&at),
                        aid.map(|v| v.to_string()).unwrap_or_default(),
                        escape_csv_field(&actor.unwrap_or_else(|| "System".to_string())),
                        escape_csv_field(&act),
                        escape_csv_field(&ent),
                        eid.map(|v| v.to_string()).unwrap_or_default(),
                        escape_csv_field(&name.unwrap_or_default()),
                        escape_csv_field(&detail),
                    );
                    yield Ok(line);
                }
                Err(e) => {
                    yield Err(std::io::Error::other(e));
                    break;
                }
            }
        }
    };

    let filename = format!(
        "audit_export_{}.csv",
        &now().replace([':', '-'], "").replace('T', "_")[..15]
    );
    crate::util::audit(
        &st.db,
        Some(u.id),
        "audit.export",
        "audit",
        None,
        format!("limit={limit}, security={}", q.security.unwrap_or(false)),
    )
    .await;
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "text/csv; charset=utf-8")
        .header(
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{filename}\""),
        )
        .header(header::CACHE_CONTROL, "no-cache, no-store, must-revalidate")
        .body(Body::from_stream(stream))
        .map_err(|e| AppError::Other(anyhow::anyhow!(e)))
}
