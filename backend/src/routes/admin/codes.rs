//! Code Setup master reference data, typed setting definitions, feature flags,
//! and workflow transition / entity status history endpoints.

use std::collections::BTreeMap;

use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Extension, Json,
};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::auth::CurrentUser;
use crate::codes::{CodeGroupDto, CodeItemDto};
use crate::error::{bad, conflict, not_found, AppResult};
use crate::i18n::ErrorKey;
use crate::perms::{Act, Page};
use crate::security::ResolvedSession;
use crate::state::AppState;
use crate::util::{audit, now, require};
use crate::workflow;

fn valid_code_slug(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 48
        && s.bytes()
            .next()
            .is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

#[derive(Deserialize)]
pub struct PublicCodesQuery {
    groups: Option<String>,
    include_inactive: Option<bool>,
}

/// Public read-only Code Setup catalog (`GET /api/codes`).
/// Supports `?groups=event_kind,ride_assistance` and `If-None-Match` ETag revalidation.
pub async fn get_public_codes(
    State(st): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<PublicCodesQuery>,
) -> AppResult<Response> {
    let snap = st.codes.snapshot().await;
    if !q.include_inactive.unwrap_or(false) && q.groups.is_none() {
        if let Some(inm) = headers
            .get(header::IF_NONE_MATCH)
            .and_then(|v| v.to_str().ok())
        {
            if inm.trim() == snap.etag {
                return Ok((
                    StatusCode::NOT_MODIFIED,
                    [
                        (header::ETAG, snap.etag.clone()),
                        (header::CACHE_CONTROL, "private, max-age=60".to_string()),
                    ],
                )
                    .into_response());
            }
        }
    }

    let filter: Option<Vec<String>> = q.groups.as_deref().map(|raw| {
        raw.split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect()
    });

    let groups: Vec<&CodeGroupDto> = snap
        .groups
        .iter()
        .filter(|g| filter.as_ref().is_none_or(|f| f.contains(&g.group_key)))
        .collect();

    let mut items: BTreeMap<String, Vec<CodeItemDto>> = BTreeMap::new();
    if q.include_inactive.unwrap_or(false) {
        let rows = sqlx::query!(
            r#"SELECT group_key, code, label_en, label_zh, label_ms,
                      description_en, description_zh, icon, color_token,
                      sort_order, is_default, is_active, is_system,
                      parent_code, metadata::text AS "metadata!",
                      effective_from, effective_to, updated_at
               FROM code_items
               ORDER BY group_key ASC, sort_order ASC, code ASC"#
        )
        .fetch_all(&st.db)
        .await?;
        for r in rows {
            if filter.as_ref().is_some_and(|f| !f.contains(&r.group_key)) {
                continue;
            }
            let dto = CodeItemDto {
                group_key: r.group_key.clone(),
                code: r.code,
                label_en: r.label_en,
                label_zh: r.label_zh,
                label_ms: r.label_ms,
                description_en: r.description_en,
                description_zh: r.description_zh,
                icon: r.icon,
                color_token: r.color_token,
                sort_order: r.sort_order,
                is_default: r.is_default,
                is_active: r.is_active,
                is_system: r.is_system,
                parent_code: r.parent_code,
                metadata: serde_json::from_str(&r.metadata)
                    .unwrap_or_else(|_| Value::Object(Default::default())),
                effective_from: r.effective_from,
                effective_to: r.effective_to,
                updated_at: r.updated_at,
            };
            items.entry(r.group_key).or_default().push(dto);
        }
    } else {
        for (k, v) in &snap.items {
            if filter.as_ref().is_none_or(|f| f.contains(k)) {
                items.insert(k.clone(), v.clone());
            }
        }
    }

    let body = json!({
        "version": snap.version,
        "etag": snap.etag,
        "groups": groups,
        "items": items,
    });

    Ok((
        StatusCode::OK,
        [
            (header::ETAG, snap.etag.clone()),
            (header::CACHE_CONTROL, "private, max-age=60".to_string()),
        ],
        Json(body),
    )
        .into_response())
}

/// Public/member feature flag state (`GET /api/features`).
/// Applies user group rollout scope when an authenticated session is present.
pub(crate) async fn get_public_features(
    State(st): State<AppState>,
    session: Option<Extension<ResolvedSession>>,
) -> Response {
    let group_ids: Vec<i64> = match session {
        Some(Extension(ResolvedSession::Valid(ref s))) => s.group_scope.clone(),
        _ => Vec::new(),
    };
    let flags = st.codes.resolved_features(&group_ids).await;
    (
        StatusCode::OK,
        [(header::CACHE_CONTROL, "private, max-age=30")],
        Json(json!({ "flags": flags })),
    )
        .into_response()
}

/// Admin: list all code groups and all items (including inactive).
pub(super) async fn admin_list_codes(
    State(st): State<AppState>,
    u: CurrentUser,
) -> AppResult<Json<Value>> {
    require(&u, Page::AdminSettings, Act::View)?;

    let group_rows = sqlx::query!(
        r#"SELECT group_key, name_en, name_zh, name_ms, description_en, description_zh,
                  is_system, allow_custom, allow_deactivate,
                  meta_schema::text AS "meta_schema!", updated_at
           FROM code_groups
           ORDER BY is_system ASC, group_key ASC"#
    )
    .fetch_all(&st.db)
    .await?;

    let groups: Vec<CodeGroupDto> = group_rows
        .into_iter()
        .map(|r| CodeGroupDto {
            group_key: r.group_key,
            name_en: r.name_en,
            name_zh: r.name_zh,
            name_ms: r.name_ms,
            description_en: r.description_en,
            description_zh: r.description_zh,
            is_system: r.is_system,
            allow_custom: r.allow_custom,
            allow_deactivate: r.allow_deactivate,
            meta_schema: serde_json::from_str(&r.meta_schema)
                .unwrap_or_else(|_| Value::Object(Default::default())),
            updated_at: r.updated_at,
        })
        .collect();

    let item_rows = sqlx::query!(
        r#"SELECT group_key, code, label_en, label_zh, label_ms,
                  description_en, description_zh, icon, color_token,
                  sort_order, is_default, is_active, is_system,
                  parent_code, metadata::text AS "metadata!",
                  effective_from, effective_to, updated_at
           FROM code_items
           ORDER BY group_key ASC, sort_order ASC, code ASC"#
    )
    .fetch_all(&st.db)
    .await?;

    let mut items: BTreeMap<String, Vec<CodeItemDto>> = BTreeMap::new();
    for r in item_rows {
        let dto = CodeItemDto {
            group_key: r.group_key.clone(),
            code: r.code,
            label_en: r.label_en,
            label_zh: r.label_zh,
            label_ms: r.label_ms,
            description_en: r.description_en,
            description_zh: r.description_zh,
            icon: r.icon,
            color_token: r.color_token,
            sort_order: r.sort_order,
            is_default: r.is_default,
            is_active: r.is_active,
            is_system: r.is_system,
            parent_code: r.parent_code,
            metadata: serde_json::from_str(&r.metadata)
                .unwrap_or_else(|_| Value::Object(Default::default())),
            effective_from: r.effective_from,
            effective_to: r.effective_to,
            updated_at: r.updated_at,
        };
        items.entry(r.group_key).or_default().push(dto);
    }

    Ok(Json(json!({
        "etag": st.codes.etag().await,
        "groups": groups,
        "items": items,
    })))
}

#[derive(Deserialize)]
pub(super) struct CreateCodeItemIn {
    code: String,
    label_en: String,
    label_zh: String,
    label_ms: Option<String>,
    description_en: Option<String>,
    description_zh: Option<String>,
    icon: Option<String>,
    color_token: Option<String>,
    sort_order: Option<i32>,
    is_default: Option<bool>,
    is_active: Option<bool>,
    parent_code: Option<String>,
    metadata: Option<Value>,
    effective_from: Option<String>,
    effective_to: Option<String>,
}

pub(super) async fn admin_create_code_item(
    State(st): State<AppState>,
    u: CurrentUser,
    Path(group_key): Path<String>,
    Json(req): Json<CreateCodeItemIn>,
) -> AppResult<Json<Value>> {
    require(&u, Page::AdminSettings, Act::Update)?;
    let code = req.code.trim().to_ascii_lowercase();
    if !valid_code_slug(&code) {
        return Err(bad(u.lang, ErrorKey::InvalidAction));
    }
    let label_en = req.label_en.trim();
    let label_zh = req.label_zh.trim();
    if label_en.is_empty()
        || label_zh.is_empty()
        || label_en.chars().count() > 80
        || label_zh.chars().count() > 80
    {
        return Err(bad(u.lang, ErrorKey::InvalidAction));
    }

    let mut tx = st.db.begin().await?;
    let grp = sqlx::query!(
        "SELECT allow_custom FROM code_groups WHERE group_key = $1 FOR SHARE",
        group_key
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| not_found(u.lang))?;

    if !grp.allow_custom {
        return Err(bad(u.lang, ErrorKey::InvalidAction));
    }

    let existing = sqlx::query_scalar!(
        "SELECT code FROM code_items WHERE group_key = $1 AND code = $2",
        group_key,
        code
    )
    .fetch_optional(&mut *tx)
    .await?;
    if existing.is_some() {
        return Err(conflict(u.lang, ErrorKey::InvalidAction));
    }

    let is_default = req.is_default.unwrap_or(false);
    if is_default {
        sqlx::query!(
            "UPDATE code_items SET is_default = FALSE WHERE group_key = $1 AND is_default = TRUE",
            group_key
        )
        .execute(&mut *tx)
        .await?;
    }

    let metadata_str = serde_json::to_string(&req.metadata.unwrap_or_else(|| json!({})))
        .unwrap_or_else(|_| "{}".to_string());
    let now_str = now();
    let label_ms = req.label_ms.as_deref().unwrap_or("").trim().to_string();
    let desc_en = req
        .description_en
        .as_deref()
        .unwrap_or("")
        .trim()
        .to_string();
    let desc_zh = req
        .description_zh
        .as_deref()
        .unwrap_or("")
        .trim()
        .to_string();
    let icon = req.icon.as_deref().unwrap_or("").trim().to_string();
    let color_token = req.color_token.as_deref().unwrap_or("").trim().to_string();
    let sort_order = req.sort_order.unwrap_or(50);
    let is_active = req.is_active.unwrap_or(true);
    let parent_code = req
        .parent_code
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let eff_from = req
        .effective_from
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let eff_to = req
        .effective_to
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    sqlx::query!(
        r#"INSERT INTO code_items (
               group_key, code, label_en, label_zh, label_ms,
               description_en, description_zh, icon, color_token,
               sort_order, is_default, is_active, is_system,
               parent_code, metadata, effective_from, effective_to,
               updated_at, updated_by
           )
           VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, FALSE, $13, ($14::text)::jsonb, $15, $16, $17, $18)"#,
        group_key,
        code,
        label_en,
        label_zh,
        label_ms,
        desc_en,
        desc_zh,
        icon,
        color_token,
        sort_order,
        is_default,
        is_active,
        parent_code,
        metadata_str,
        eff_from,
        eff_to,
        now_str,
        u.id
    )
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    if let Ok((_, etag)) = st.codes.reload(&st.db).await {
        st.events.publish_codes(etag);
    }

    audit(
        &st.db,
        Some(u.id),
        "codes.create",
        "code_items",
        None,
        format!("{group_key}.{code}"),
    )
    .await;

    Ok(Json(
        json!({ "ok": true, "group_key": group_key, "code": code }),
    ))
}

#[derive(Deserialize)]
pub(super) struct UpdateCodeItemIn {
    label_en: String,
    label_zh: String,
    label_ms: Option<String>,
    description_en: Option<String>,
    description_zh: Option<String>,
    icon: Option<String>,
    color_token: Option<String>,
    sort_order: Option<i32>,
    is_default: Option<bool>,
    is_active: Option<bool>,
    parent_code: Option<String>,
    metadata: Option<Value>,
    effective_from: Option<String>,
    effective_to: Option<String>,
}

pub(super) async fn admin_update_code_item(
    State(st): State<AppState>,
    u: CurrentUser,
    Path((group_key, code)): Path<(String, String)>,
    Json(req): Json<UpdateCodeItemIn>,
) -> AppResult<Json<Value>> {
    require(&u, Page::AdminSettings, Act::Update)?;
    let label_en = req.label_en.trim();
    let label_zh = req.label_zh.trim();
    if label_en.is_empty()
        || label_zh.is_empty()
        || label_en.chars().count() > 80
        || label_zh.chars().count() > 80
    {
        return Err(bad(u.lang, ErrorKey::InvalidAction));
    }

    let mut tx = st.db.begin().await?;
    let row = sqlx::query!(
        r#"SELECT ci.is_system AS item_system, ci.is_default AS cur_default, ci.is_active AS cur_active,
                  ci.sort_order AS cur_sort, ci.metadata::text AS "cur_meta!",
                  cg.allow_deactivate
           FROM code_items ci
           JOIN code_groups cg ON cg.group_key = ci.group_key
           WHERE ci.group_key = $1 AND ci.code = $2
           FOR UPDATE OF ci"#,
        group_key,
        code
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| not_found(u.lang))?;

    let next_active = req.is_active.unwrap_or(row.cur_active);
    if !next_active && (row.item_system || !row.allow_deactivate) {
        return Err(bad(u.lang, ErrorKey::InvalidAction));
    }

    let next_default = req.is_default.unwrap_or(row.cur_default);
    if next_default && !row.cur_default {
        sqlx::query!(
            "UPDATE code_items SET is_default = FALSE WHERE group_key = $1 AND is_default = TRUE",
            group_key
        )
        .execute(&mut *tx)
        .await?;
    }

    let metadata_str = match req.metadata {
        Some(m) => serde_json::to_string(&m).unwrap_or_else(|_| "{}".to_string()),
        None => row.cur_meta,
    };
    let now_str = now();
    let label_ms = req.label_ms.as_deref().unwrap_or("").trim().to_string();
    let desc_en = req
        .description_en
        .as_deref()
        .unwrap_or("")
        .trim()
        .to_string();
    let desc_zh = req
        .description_zh
        .as_deref()
        .unwrap_or("")
        .trim()
        .to_string();
    let icon = req.icon.as_deref().unwrap_or("").trim().to_string();
    let color_token = req.color_token.as_deref().unwrap_or("").trim().to_string();
    let sort_order = req.sort_order.unwrap_or(row.cur_sort);
    let parent_code = req
        .parent_code
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let eff_from = req
        .effective_from
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let eff_to = req
        .effective_to
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    sqlx::query!(
        r#"UPDATE code_items
           SET label_en = $1, label_zh = $2, label_ms = $3,
               description_en = $4, description_zh = $5,
               icon = $6, color_token = $7, sort_order = $8,
               is_default = $9, is_active = $10, parent_code = $11,
               metadata = ($12::text)::jsonb, effective_from = $13, effective_to = $14,
               updated_at = $15, updated_by = $16
           WHERE group_key = $17 AND code = $18"#,
        label_en,
        label_zh,
        label_ms,
        desc_en,
        desc_zh,
        icon,
        color_token,
        sort_order,
        next_default,
        next_active,
        parent_code,
        metadata_str,
        eff_from,
        eff_to,
        now_str,
        u.id,
        group_key,
        code
    )
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    if let Ok((_, etag)) = st.codes.reload(&st.db).await {
        st.events.publish_codes(etag);
    }

    audit(
        &st.db,
        Some(u.id),
        "codes.update",
        "code_items",
        None,
        format!("{group_key}.{code}"),
    )
    .await;

    Ok(Json(json!({ "ok": true })))
}

pub(super) async fn admin_delete_code_item(
    State(st): State<AppState>,
    u: CurrentUser,
    Path((group_key, code)): Path<(String, String)>,
) -> AppResult<Json<Value>> {
    require(&u, Page::AdminSettings, Act::Update)?;

    let row = sqlx::query!(
        r#"SELECT ci.is_system AS item_system, cg.allow_custom
           FROM code_items ci
           JOIN code_groups cg ON cg.group_key = ci.group_key
           WHERE ci.group_key = $1 AND ci.code = $2"#,
        group_key,
        code
    )
    .fetch_optional(&st.db)
    .await?
    .ok_or_else(|| not_found(u.lang))?;

    if row.item_system || !row.allow_custom {
        return Err(bad(u.lang, ErrorKey::InvalidAction));
    }

    let res = sqlx::query!(
        "DELETE FROM code_items WHERE group_key = $1 AND code = $2",
        group_key,
        code
    )
    .execute(&st.db)
    .await;

    match res {
        Ok(_) => {}
        Err(sqlx::Error::Database(e))
            if e.is_foreign_key_violation() || e.code().as_deref() == Some("23001") =>
        {
            return Err(conflict(u.lang, ErrorKey::InvalidAction));
        }
        Err(e) => return Err(e.into()),
    }

    if let Ok((_, etag)) = st.codes.reload(&st.db).await {
        st.events.publish_codes(etag);
    }

    audit(
        &st.db,
        Some(u.id),
        "codes.delete",
        "code_items",
        None,
        format!("{group_key}.{code}"),
    )
    .await;

    Ok(Json(json!({ "ok": true })))
}

/// Admin: typed setting definitions paired with current `system_settings` values.
pub(super) async fn admin_list_setting_definitions(
    State(st): State<AppState>,
    u: CurrentUser,
) -> AppResult<Json<Value>> {
    require(&u, Page::AdminSettings, Act::View)?;

    let defs = st.codes.setting_definitions().await;
    let stored = sqlx::query!("SELECT key, value, updated_at FROM system_settings")
        .fetch_all(&st.db)
        .await?;
    let mut map: BTreeMap<String, (String, String)> = BTreeMap::new();
    for r in stored {
        map.insert(r.key, (r.value, r.updated_at));
    }

    let items: Vec<Value> = defs
        .into_iter()
        .map(|d| {
            let (cur, upd) = map
                .get(&d.key)
                .cloned()
                .unwrap_or_else(|| (d.default_value.clone(), String::new()));
            json!({
                "key": d.key,
                "category": d.category,
                "value_type": d.value_type,
                "code_group": d.code_group,
                "default_value": d.default_value,
                "current_value": cur,
                "updated_at": upd,
                "min_val": d.min_val,
                "max_val": d.max_val,
                "is_public": d.is_public,
                "label_en": d.label_en,
                "label_zh": d.label_zh,
                "description_en": d.description_en,
                "description_zh": d.description_zh,
                "sort_order": d.sort_order,
            })
        })
        .collect();

    Ok(Json(json!({ "definitions": items })))
}

/// Admin: list feature flags.
pub(super) async fn admin_list_features(
    State(st): State<AppState>,
    u: CurrentUser,
) -> AppResult<Json<Value>> {
    require(&u, Page::AdminSettings, Act::View)?;
    let flags = st.codes.feature_flags().await;
    Ok(Json(json!({ "flags": flags })))
}

#[derive(Deserialize)]
pub(super) struct UpdateFeatureFlagIn {
    enabled: bool,
    rollout_group_ids: Option<Vec<i64>>,
}

/// Admin: toggle or scope a feature flag.
pub(super) async fn admin_update_feature(
    State(st): State<AppState>,
    u: CurrentUser,
    Path(flag_key): Path<String>,
    Json(req): Json<UpdateFeatureFlagIn>,
) -> AppResult<Json<Value>> {
    require(&u, Page::AdminSettings, Act::Update)?;
    let rollout_json = match req.rollout_group_ids {
        Some(ids) => {
            if !ids.is_empty() {
                let valid_count: i64 = sqlx::query_scalar(
                    "SELECT COUNT(DISTINCT id)::BIGINT FROM groups WHERE id = ANY($1)",
                )
                .bind(&ids)
                .fetch_one(&st.db)
                .await?;
                let uniq: std::collections::HashSet<i64> = ids.iter().copied().collect();
                if valid_count != uniq.len() as i64 {
                    return Err(bad(u.lang, ErrorKey::InvalidAction));
                }
            }
            serde_json::to_string(&ids).unwrap_or_else(|_| "[]".to_string())
        }
        None => sqlx::query_scalar(
            "SELECT rollout_group_ids::text FROM feature_flags WHERE flag_key = $1",
        )
        .bind(&flag_key)
        .fetch_optional(&st.db)
        .await?
        .ok_or_else(|| not_found(u.lang))?,
    };

    let now_str = now();
    let res = sqlx::query(
        "UPDATE feature_flags
         SET enabled = $1, rollout_group_ids = ($2::text)::jsonb, updated_at = $3, updated_by = $4
         WHERE flag_key = $5",
    )
    .bind(req.enabled)
    .bind(&rollout_json)
    .bind(&now_str)
    .bind(u.id)
    .bind(&flag_key)
    .execute(&st.db)
    .await?;

    if res.rows_affected() == 0 {
        return Err(not_found(u.lang));
    }

    if let Ok((_, etag)) = st.codes.reload(&st.db).await {
        st.events.publish_codes(etag);
    }

    audit(
        &st.db,
        Some(u.id),
        "settings.feature_flag",
        "feature_flags",
        None,
        format!("{flag_key}: {}", req.enabled),
    )
    .await;

    Ok(Json(
        json!({ "ok": true, "flag_key": flag_key, "enabled": req.enabled }),
    ))
}

#[derive(Deserialize)]
pub(super) struct WorkflowQuery {
    workflow: Option<String>,
}

/// Admin: inspect declarative workflow transitions.
pub(super) async fn admin_list_workflow_transitions(
    State(st): State<AppState>,
    u: CurrentUser,
    Query(q): Query<WorkflowQuery>,
) -> AppResult<Json<Value>> {
    require(&u, Page::AdminDashboard, Act::View)?;
    let transitions = workflow::list_transitions(&st.db, q.workflow.as_deref()).await?;
    Ok(Json(json!({ "transitions": transitions })))
}

#[derive(Deserialize)]
pub(super) struct HistoryQuery {
    limit: Option<i64>,
}

/// Admin: inspect entity status transition history timeline.
pub(super) async fn admin_entity_status_history(
    State(st): State<AppState>,
    u: CurrentUser,
    Path((entity_type, entity_id)): Path<(String, i64)>,
    Query(q): Query<HistoryQuery>,
) -> AppResult<Json<Value>> {
    match entity_type.as_str() {
        "ride" => {
            crate::util::require_one(
                &u,
                &[(Page::AdminRides, Act::View), (Page::AdminPlan, Act::View)],
            )?;
            if !u.traffic_is_global() {
                let ev_created_by: Option<Option<i64>> = sqlx::query_scalar(
                    "SELECT e.created_by
                     FROM rides r
                     LEFT JOIN events e ON e.id = r.event_id
                     WHERE r.id = $1",
                )
                .bind(entity_id)
                .fetch_optional(&st.db)
                .await?;
                match ev_created_by {
                    Some(created_by) if crate::routes::rides::traffic_scope_ok(&u, created_by) => {}
                    Some(_) => {
                        return Err(crate::error::forbidden(u.lang, ErrorKey::CannotViewRide))
                    }
                    None => return Err(crate::error::not_found(u.lang)),
                }
            }
        }
        "event" => {
            crate::util::require_one(
                &u,
                &[
                    (Page::AdminEvents, Act::View),
                    (Page::AdminDashboard, Act::View),
                ],
            )?;
            if !u.can(Page::AdminEvents, Act::View) && !u.traffic_is_global() {
                let ev: Option<(i64, bool, Vec<i64>)> = sqlx::query_as(
                    "SELECT e.created_by,
                            COALESCE((SELECT bool_or(g.is_all = 1) FROM event_groups eg JOIN groups g ON g.id = eg.group_id WHERE eg.event_id = e.id), false),
                            COALESCE((SELECT array_agg(eg.group_id) FROM event_groups eg WHERE eg.event_id = e.id), '{}'::BIGINT[])
                     FROM events e
                     WHERE e.id = $1",
                )
                .bind(entity_id)
                .fetch_optional(&st.db)
                .await?;
                match ev {
                    Some((created_by, is_all, group_ids))
                        if crate::audience::sees_event(&u, created_by, is_all, &group_ids) => {}
                    Some(_) => {
                        return Err(crate::error::forbidden(u.lang, ErrorKey::CannotViewRide))
                    }
                    None => return Err(crate::error::not_found(u.lang)),
                }
            }
        }
        "reimbursement" => {
            crate::util::require_one(
                &u,
                &[
                    (Page::AdminReimbReview, Act::View),
                    (Page::AdminReimbPay, Act::View),
                ],
            )?;
        }
        "settlement" => {
            require(&u, Page::AdminBills, Act::View)?;
        }
        _ => {
            return Err(bad(u.lang, ErrorKey::InvalidAction));
        }
    }
    let history =
        workflow::list_entity_history(&st.db, &entity_type, entity_id, q.limit.unwrap_or(50))
            .await?;
    Ok(Json(json!({
        "entity_type": entity_type,
        "entity_id": entity_id,
        "history": history,
    })))
}
