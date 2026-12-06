//! Admin settings: system retention/concurrency settings, and alert channels.

use axum::{
    extract::{Path, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Map, Value};

use crate::auth::CurrentUser;
use crate::error::{bad, AppError, AppResult};
use crate::i18n::ErrorKey;
use crate::perms::{Act, Page};
use crate::state::AppState;
use crate::util::{audit, now, require};

pub const SEASONAL_THEMES: &[&str] = &[
    "normal",
    "christmas",
    "hari_raya",
    "chinese_new_year",
    "deepavali",
];

pub fn normalize_seasonal_theme(raw: &str) -> Option<&'static str> {
    let trimmed = raw.trim().to_ascii_lowercase();
    SEASONAL_THEMES
        .iter()
        .copied()
        .find(|&candidate| candidate == trimmed)
}

pub async fn load_seasonal_theme(db: &sqlx::PgPool) -> AppResult<String> {
    let stored: Option<String> =
        sqlx::query_scalar("SELECT value FROM system_settings WHERE key = 'seasonal_theme'")
            .fetch_optional(db)
            .await?;
    let trimmed = stored.as_deref().unwrap_or("").trim().to_ascii_lowercase();
    if trimmed.is_empty() {
        return Ok("normal".to_string());
    }
    if let Some(builtin) = normalize_seasonal_theme(&trimmed) {
        return Ok(builtin.to_string());
    }
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM code_items WHERE group_key = 'seasonal_theme' AND code = $1 AND is_active = TRUE)",
    )
    .bind(&trimmed)
    .fetch_one(db)
    .await
    .unwrap_or(false);
    Ok(if exists {
        trimmed
    } else {
        "normal".to_string()
    })
}

pub async fn get_public_theme(State(st): State<AppState>, headers: HeaderMap) -> Response {
    let theme = st.codes.seasonal_theme().await;
    let mut available = st.codes.active_codes("seasonal_theme").await;
    if available.is_empty() {
        available = SEASONAL_THEMES.iter().map(|s| (*s).to_string()).collect();
    }
    let etag = format!("\"{}:{}\"", theme, available.join("+"));
    if headers
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|raw| {
            raw.split(',').any(|tag| {
                let t = tag.trim();
                let candidate = t.strip_prefix("W/").unwrap_or(t);
                candidate == etag || candidate == "*"
            })
        })
    {
        return (
            StatusCode::NOT_MODIFIED,
            [
                (header::ETAG, etag),
                (header::CACHE_CONTROL, "public, max-age=60".to_string()),
            ],
        )
            .into_response();
    }
    (
        StatusCode::OK,
        [
            (header::ETAG, etag),
            (header::CACHE_CONTROL, "public, max-age=60".to_string()),
        ],
        Json(json!({
            "seasonal_theme": theme,
            "available": available,
        })),
    )
        .into_response()
}

#[derive(Deserialize)]
pub(super) struct UpdateThemeIn {
    seasonal_theme: String,
}

pub(super) async fn get_system_settings(
    State(st): State<AppState>,
    u: CurrentUser,
) -> AppResult<Json<Value>> {
    require(&u, Page::AdminSettings, Act::View)?;
    let defs = st.codes.setting_definitions().await;
    let rows: Vec<(String, String)> = sqlx::query_as("SELECT key, value FROM system_settings")
        .fetch_all(&st.db)
        .await?;
    let stored: std::collections::HashMap<String, String> = rows.into_iter().collect();

    let mut out = Map::new();
    // Seed defaults from `setting_definitions`, then overlay stored `system_settings`.
    for def in &defs {
        let raw = stored
            .get(&def.key)
            .map(String::as_str)
            .unwrap_or(&def.default_value);
        let typed = match def.value_type.as_str() {
            "int" => raw
                .trim()
                .parse::<i64>()
                .ok()
                .map(|n| json!(n))
                .unwrap_or_else(|| json!(def.default_value.parse::<i64>().unwrap_or(0))),
            "bool" => json!(matches!(raw.trim(), "1" | "true" | "TRUE")),
            "json" => serde_json::from_str::<Value>(raw).unwrap_or_else(|_| json!(raw)),
            "code" => {
                let trimmed = raw.trim().to_ascii_lowercase();
                json!(trimmed)
            }
            _ => json!(raw),
        };
        out.insert(def.key.clone(), typed);
    }

    // Preserve Config fallback defaults and legacy `auto_lock_mins` alias.
    if !stored.contains_key("audit_retention_days") {
        out.insert(
            "audit_retention_days".into(),
            json!(st.cfg.audit_retention_days),
        );
    }
    if !stored.contains_key("chat_retention_days") {
        out.insert(
            "chat_retention_days".into(),
            json!(st.cfg.chat_retention_days),
        );
    }
    if !stored.contains_key("max_live_drivers") {
        out.insert("max_live_drivers".into(), json!(st.cfg.max_live_drivers));
    }
    if !stored.contains_key("session_timeout_mins") {
        out.insert(
            "session_timeout_mins".into(),
            json!(st.cfg.session_timeout_mins),
        );
    }
    let session_timeout = out
        .get("session_timeout_mins")
        .and_then(|v| v.as_i64())
        .unwrap_or(st.cfg.session_timeout_mins);
    out.insert("auto_lock_mins".into(), json!(session_timeout));

    let seasonal = out
        .get("seasonal_theme")
        .and_then(|v| v.as_str())
        .unwrap_or("normal")
        .to_ascii_lowercase();
    if !(st.codes.is_active_code("seasonal_theme", &seasonal).await
        || normalize_seasonal_theme(&seasonal).is_some())
    {
        out.insert("seasonal_theme".into(), json!("normal"));
    }

    Ok(Json(Value::Object(out)))
}

pub(super) async fn update_seasonal_theme(
    State(st): State<AppState>,
    u: CurrentUser,
    Json(req): Json<UpdateThemeIn>,
) -> AppResult<Json<Value>> {
    require(&u, Page::AdminSettings, Act::Update)?;
    let trimmed = req.seasonal_theme.trim().to_ascii_lowercase();
    if trimmed.is_empty()
        || (!st.codes.is_active_code("seasonal_theme", &trimmed).await
            && normalize_seasonal_theme(&trimmed).is_none())
    {
        return Err(bad(u.lang, ErrorKey::InvalidAction));
    }
    let theme = trimmed;

    let now_str = now();
    sqlx::query(
        "INSERT INTO system_settings (key, value, updated_at, updated_by)
         VALUES ('seasonal_theme', $1, $2, $3)
         ON CONFLICT (key) DO UPDATE
         SET value = EXCLUDED.value, updated_at = EXCLUDED.updated_at, updated_by = EXCLUDED.updated_by",
    )
    .bind(&theme)
    .bind(&now_str)
    .bind(u.id)
    .execute(&st.db)
    .await?;

    st.codes.set_seasonal_theme(theme.clone()).await;
    let detail = format!("seasonal_theme: {theme}");
    audit(
        &st.db,
        Some(u.id),
        "settings.theme",
        "system_settings",
        None,
        &detail,
    )
    .await;
    st.events.publish_theme(&theme);

    Ok(Json(json!({
        "ok": true,
        "seasonal_theme": theme,
    })))
}

pub(super) async fn update_system_settings(
    State(st): State<AppState>,
    u: CurrentUser,
    Json(mut body): Json<Map<String, Value>>,
) -> AppResult<Json<Value>> {
    require(&u, Page::AdminSettings, Act::Update)?;

    // Support legacy alias `auto_lock_mins` alongside `session_timeout_mins`.
    if let Some(auto_lock) = body.remove("auto_lock_mins") {
        body.entry("session_timeout_mins".to_string())
            .or_insert(auto_lock);
    }
    if body.is_empty() {
        return Err(bad(u.lang, ErrorKey::InvalidAction));
    }

    let defs = st.codes.setting_definitions().await;
    let def_map: std::collections::HashMap<&str, &crate::codes::SettingDefinitionDto> =
        defs.iter().map(|d| (d.key.as_str(), d)).collect();

    let mut updates: Vec<(String, String)> = Vec::new();
    for (key, val) in body {
        let Some(def) = def_map.get(key.as_str()) else {
            return Err(bad(u.lang, ErrorKey::InvalidAction));
        };
        let serialized = match def.value_type.as_str() {
            "int" => {
                let n = if let Some(n) = val.as_i64() {
                    n
                } else if let Some(s) = val.as_str() {
                    s.trim()
                        .parse::<i64>()
                        .map_err(|_| bad(u.lang, ErrorKey::InvalidAction))?
                } else {
                    return Err(bad(u.lang, ErrorKey::InvalidAction));
                };
                let allows_zero = matches!(
                    key.as_str(),
                    "inactive_account_retention_days" | "ride_history_retention_days"
                );
                if !(allows_zero && n == 0) {
                    if let Some(min_v) = def.min_val {
                        if n < min_v {
                            return Err(bad(u.lang, ErrorKey::InvalidAction));
                        }
                    }
                    if let Some(max_v) = def.max_val {
                        if n > max_v {
                            return Err(bad(u.lang, ErrorKey::InvalidAction));
                        }
                    }
                }
                n.to_string()
            }
            "bool" => {
                let b = if let Some(b) = val.as_bool() {
                    b
                } else if let Some(s) = val.as_str() {
                    match s.trim().to_ascii_lowercase().as_str() {
                        "true" | "1" => true,
                        "false" | "0" => false,
                        _ => return Err(bad(u.lang, ErrorKey::InvalidAction)),
                    }
                } else {
                    return Err(bad(u.lang, ErrorKey::InvalidAction));
                };
                if b { "true" } else { "false" }.to_string()
            }
            "code" => {
                let code = val
                    .as_str()
                    .map(|s| s.trim().to_ascii_lowercase())
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| bad(u.lang, ErrorKey::InvalidAction))?;
                if let Some(grp) = def.code_group.as_deref() {
                    let ok = st.codes.is_active_code(grp, &code).await
                        || (grp == "seasonal_theme" && normalize_seasonal_theme(&code).is_some());
                    if !ok {
                        return Err(bad(u.lang, ErrorKey::InvalidAction));
                    }
                }
                code
            }
            "json" => {
                if val.is_null() {
                    return Err(bad(u.lang, ErrorKey::InvalidAction));
                }
                serde_json::to_string(&val).map_err(|_| bad(u.lang, ErrorKey::InvalidAction))?
            }
            _ => {
                let s = val
                    .as_str()
                    .map(|v| v.trim().to_string())
                    .ok_or_else(|| bad(u.lang, ErrorKey::InvalidAction))?;
                if s.chars().count() > 500 {
                    return Err(bad(u.lang, ErrorKey::InvalidAction));
                }
                s
            }
        };
        updates.push((key, serialized));
    }

    let now_str = now();
    let mut tx = st.db.begin().await?;
    for (k, v) in &updates {
        sqlx::query(
            "INSERT INTO system_settings (key, value, updated_at, updated_by)
             VALUES ($1, $2, $3, $4)
             ON CONFLICT (key) DO UPDATE
             SET value = EXCLUDED.value, updated_at = EXCLUDED.updated_at, updated_by = EXCLUDED.updated_by",
        )
        .bind(k)
        .bind(v)
        .bind(&now_str)
        .bind(u.id)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    st.session_cache.clear();
    if let Some((_, theme)) = updates.iter().find(|(k, _)| k == "seasonal_theme") {
        st.codes.set_seasonal_theme(theme.clone()).await;
        st.events.publish_theme(theme);
    }

    let detail = updates
        .iter()
        .map(|(k, v)| {
            if k.ends_with("_days") {
                format!("{k}: {v}d")
            } else if k.ends_with("_mins") {
                format!("{k}: {v}m")
            } else {
                format!("{k}: {v}")
            }
        })
        .collect::<Vec<_>>()
        .join(", ");
    audit(
        &st.db,
        Some(u.id),
        "settings.system",
        "system_settings",
        None,
        &detail,
    )
    .await;

    Ok(Json(json!({ "ok": true })))
}

fn mask_webhook_url(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if let Ok(parsed) = url::Url::parse(trimmed) {
        let host = parsed.host_str().unwrap_or("");
        let port = parsed.port().map(|p| format!(":{p}")).unwrap_or_default();
        return format!("{}://{host}{port}/***", parsed.scheme());
    }
    "***".to_string()
}

fn validate_telegram_bot_token(tok: &str) -> bool {
    let Some((bot_id, secret)) = tok.split_once(':') else {
        return false;
    };
    !bot_id.is_empty()
        && bot_id.bytes().all(|b| b.is_ascii_digit())
        && secret.len() >= 10
        && secret
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn is_masked_url(raw: &str) -> bool {
    let t = raw.trim();
    t == "***" || t.ends_with("/***")
}

pub(super) async fn get_alert_settings(
    State(st): State<AppState>,
    u: CurrentUser,
) -> AppResult<Json<Value>> {
    require(&u, Page::AdminSettings, Act::View)?;
    let _ = crate::web_push::ensure_vapid_keys(&st.db).await;
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT name, value FROM app_secrets
         WHERE name IN (
             'telegram_bot_token', 'telegram_bot_username',
             'alert_webhook_url', 'alert_webhook_secret', 'mobile_push_webhook_url',
             'vapid_public_key', 'vapid_private_key',
             'fcm_service_account_json', 'apns_key_p8', 'apns_key_id',
             'apns_team_id', 'apns_bundle_id', 'apns_use_sandbox'
         )",
    )
    .fetch_all(&st.db)
    .await?;

    let mut tg_token = String::new();
    let mut tg_username = String::new();
    let mut webhook_url = String::new();
    let mut webhook_secret_configured = false;
    let mut mobile_webhook_url = String::new();
    let mut vapid_public_key = String::new();
    let mut vapid_private_key = String::new();
    let mut fcm_json = String::new();
    let mut apns_p8 = String::new();
    let mut apns_key_id = String::new();
    let mut apns_team_id = String::new();
    let mut apns_bundle_id = String::new();
    let mut apns_use_sandbox = false;
    for (k, v) in rows {
        let plain = crate::crypto::decrypt_secret(&format!("app_secret:{k}"), &v)
            .map_err(AppError::Other)?;
        match k.as_str() {
            "telegram_bot_token" => tg_token = plain,
            "telegram_bot_username" => tg_username = plain,
            "alert_webhook_url" => webhook_url = plain,
            "alert_webhook_secret" => webhook_secret_configured = !plain.trim().is_empty(),
            "mobile_push_webhook_url" => mobile_webhook_url = plain,
            "vapid_public_key" => vapid_public_key = plain,
            "vapid_private_key" => vapid_private_key = plain,
            "fcm_service_account_json" => fcm_json = plain,
            "apns_key_p8" => apns_p8 = plain,
            "apns_key_id" => apns_key_id = plain,
            "apns_team_id" => apns_team_id = plain,
            "apns_bundle_id" => apns_bundle_id = plain,
            "apns_use_sandbox" => apns_use_sandbox = matches!(plain.trim(), "1" | "true" | "TRUE"),
            _ => {}
        }
    }
    let can_update = u.can(Page::AdminSettings, Act::Update);
    let tg_configured = !tg_token.trim().is_empty();
    let telegram_webhook_secret = if tg_configured && can_update {
        crate::routes::community::telegram_webhook_secret(&tg_token)
    } else {
        String::new()
    };
    let telegram_webhook_path = if tg_configured {
        if can_update {
            format!("/api/push/telegram/webhook/{telegram_webhook_secret}")
        } else {
            "/api/push/telegram/webhook/<redacted>".to_string()
        }
    } else {
        String::new()
    };
    let telegram_webhook_header_path = if tg_configured {
        "/api/push/telegram/webhook"
    } else {
        ""
    };
    let vapid_private_configured =
        crate::web_push::VapidSigner::from_stored(&vapid_public_key, &vapid_private_key).is_ok();
    let push_subscriptions_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM push_subscriptions")
            .fetch_one(&st.db)
            .await?;
    let mobile_push_subscriptions_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM mobile_push_tokens")
            .fetch_one(&st.db)
            .await?;

    let stat_rows: Vec<(String, String, i64)> = sqlx::query_as(
        "SELECT channel, status, COUNT(*) FROM notification_deliveries
         WHERE created_at >= $1
         GROUP BY channel, status",
    )
    .bind(crate::util::in_hours(-24))
    .fetch_all(&st.db)
    .await?;
    let mut stats_map: serde_json::Map<String, Value> = serde_json::Map::new();
    for (ch, st_name, cnt) in stat_rows {
        let entry = stats_map.entry(ch).or_insert_with(
            || json!({ "delivered": 0, "pending": 0, "retry": 0, "failed": 0, "gone": 0 }),
        );
        if let Some(obj) = entry.as_object_mut() {
            obj.insert(st_name, json!(cnt));
        }
    }

    let parsed_fcm = if fcm_json.trim().is_empty() {
        None
    } else {
        crate::notifications::mobile_push::FcmConfig::parse(&fcm_json).ok()
    };
    let parsed_apns = if apns_p8.trim().is_empty() {
        None
    } else {
        crate::notifications::mobile_push::ApnsConfig::parse(
            &apns_p8,
            &apns_key_id,
            &apns_team_id,
            &apns_bundle_id,
            apns_use_sandbox,
        )
        .ok()
    };

    Ok(Json(json!({
        "telegram_bot_configured": tg_configured,
        "telegram_bot_username": tg_username,
        "telegram_webhook_path": telegram_webhook_path,
        "telegram_webhook_header_path": telegram_webhook_header_path,
        "telegram_webhook_secret": telegram_webhook_secret,
        "alert_webhook_configured": !webhook_url.trim().is_empty(),
        "alert_webhook_url": mask_webhook_url(&webhook_url),
        "alert_webhook_secret_configured": webhook_secret_configured,
        "mobile_push_webhook_configured": !mobile_webhook_url.trim().is_empty(),
        "mobile_push_webhook_url": mask_webhook_url(&mobile_webhook_url),
        "fcm_configured": parsed_fcm.is_some(),
        "fcm_project_id": parsed_fcm.as_ref().map(|c| c.project_id()).unwrap_or(""),
        "apns_configured": parsed_apns.is_some(),
        "apns_key_id": parsed_apns.as_ref().map(|c| c.key_id()).unwrap_or(apns_key_id.trim()),
        "apns_team_id": parsed_apns.as_ref().map(|c| c.team_id()).unwrap_or(apns_team_id.trim()),
        "apns_bundle_id": parsed_apns.as_ref().map(|c| c.bundle_id()).unwrap_or(apns_bundle_id.trim()),
        "apns_use_sandbox": apns_use_sandbox,
        "mobile_push_subscriptions_count": mobile_push_subscriptions_count,
        "vapid_public_key": vapid_public_key,
        "vapid_private_configured": vapid_private_configured,
        "push_subscriptions_count": push_subscriptions_count,
        "delivery_stats_24h": Value::Object(stats_map),
    })))
}

#[derive(Deserialize)]
pub(super) struct UpdateAlertSettingsIn {
    telegram_bot_token: Option<String>,
    clear_telegram_bot_token: Option<bool>,
    telegram_bot_username: Option<String>,
    alert_webhook_url: Option<String>,
    clear_alert_webhook_url: Option<bool>,
    alert_webhook_secret: Option<String>,
    clear_alert_webhook_secret: Option<bool>,
    mobile_push_webhook_url: Option<String>,
    clear_mobile_push_webhook_url: Option<bool>,
    fcm_service_account_json: Option<String>,
    clear_fcm_service_account_json: Option<bool>,
    apns_key_p8: Option<String>,
    apns_key_id: Option<String>,
    apns_team_id: Option<String>,
    apns_bundle_id: Option<String>,
    apns_use_sandbox: Option<bool>,
    clear_apns: Option<bool>,
    vapid_public_key: Option<String>,
    vapid_private_key: Option<String>,
    rotate_vapid_keys: Option<bool>,
}

pub(super) async fn update_alert_settings(
    State(st): State<AppState>,
    u: CurrentUser,
    Json(req): Json<UpdateAlertSettingsIn>,
) -> AppResult<Json<Value>> {
    require(&u, Page::AdminSettings, Act::Update)?;

    if let Some(tok) = req
        .telegram_bot_token
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if !req.clear_telegram_bot_token.unwrap_or(false) && !validate_telegram_bot_token(tok) {
            return Err(bad(u.lang, ErrorKey::InvalidAction));
        }
    }

    if let Some(username) = req.telegram_bot_username.as_deref() {
        let cleaned = username.trim().trim_start_matches('@');
        if !cleaned.is_empty()
            && (!(5..=32).contains(&cleaned.len())
                || !cleaned
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_'))
        {
            return Err(bad(u.lang, ErrorKey::InvalidAction));
        }
    }

    let clear_webhook = req.clear_alert_webhook_url.unwrap_or(false);
    let new_webhook = req.alert_webhook_url.as_deref().map(str::trim);
    if !clear_webhook {
        if let Some(cleaned) = new_webhook.filter(|s| !s.is_empty()) {
            if is_masked_url(cleaned)
                || !crate::util::validate_webhook_target(cleaned, st.cfg.dev_mode).await
            {
                return Err(bad(u.lang, ErrorKey::InvalidAction));
            }
        }
    }

    let clear_mobile_hook = req.clear_mobile_push_webhook_url.unwrap_or(false);
    let new_mobile_hook = req.mobile_push_webhook_url.as_deref().map(str::trim);
    if !clear_mobile_hook {
        if let Some(cleaned) = new_mobile_hook.filter(|s| !s.is_empty()) {
            if is_masked_url(cleaned)
                || !crate::util::validate_webhook_target(cleaned, st.cfg.dev_mode).await
            {
                return Err(bad(u.lang, ErrorKey::InvalidAction));
            }
        }
    }

    let clear_fcm = req.clear_fcm_service_account_json.unwrap_or(false);
    let new_fcm_json = req
        .fcm_service_account_json
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if !clear_fcm {
        if let Some(raw_json) = new_fcm_json {
            crate::notifications::mobile_push::FcmConfig::parse(raw_json)
                .map_err(|_| bad(u.lang, ErrorKey::InvalidAction))?;
        }
    }

    let clear_apns = req.clear_apns.unwrap_or(false);
    let apns_touched = !clear_apns
        && (req
            .apns_key_p8
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty())
            || req
                .apns_key_id
                .as_deref()
                .is_some_and(|s| !s.trim().is_empty())
            || req
                .apns_team_id
                .as_deref()
                .is_some_and(|s| !s.trim().is_empty())
            || req
                .apns_bundle_id
                .as_deref()
                .is_some_and(|s| !s.trim().is_empty())
            || req.apns_use_sandbox.is_some());
    if apns_touched {
        let existing: Vec<(String, String)> = sqlx::query_as(
            "SELECT name, value FROM app_secrets
             WHERE name IN ('apns_key_p8', 'apns_key_id', 'apns_team_id', 'apns_bundle_id', 'apns_use_sandbox')",
        )
        .fetch_all(&st.db)
        .await?;
        let mut eff_p8 = String::new();
        let mut eff_key_id = String::new();
        let mut eff_team_id = String::new();
        let mut eff_bundle_id = String::new();
        let mut eff_sandbox = false;
        for (k, v) in existing {
            let plain = crate::crypto::decrypt_secret(&format!("app_secret:{k}"), &v)
                .map_err(AppError::Other)?;
            match k.as_str() {
                "apns_key_p8" => eff_p8 = plain,
                "apns_key_id" => eff_key_id = plain,
                "apns_team_id" => eff_team_id = plain,
                "apns_bundle_id" => eff_bundle_id = plain,
                "apns_use_sandbox" => {
                    eff_sandbox = matches!(plain.trim(), "1" | "true" | "TRUE");
                }
                _ => {}
            }
        }
        if let Some(v) = req
            .apns_key_p8
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            eff_p8 = v.to_string();
        }
        if let Some(v) = req
            .apns_key_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            eff_key_id = v.to_string();
        }
        if let Some(v) = req
            .apns_team_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            eff_team_id = v.to_string();
        }
        if let Some(v) = req
            .apns_bundle_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            eff_bundle_id = v.to_string();
        }
        if let Some(v) = req.apns_use_sandbox {
            eff_sandbox = v;
        }
        // Only validate complete tuple if key or metadata was supplied (allow pure apns_use_sandbox toggle when unconfigured only if complete)
        let has_any_apns = !eff_p8.is_empty()
            || !eff_key_id.is_empty()
            || !eff_team_id.is_empty()
            || !eff_bundle_id.is_empty();
        if has_any_apns {
            crate::notifications::mobile_push::ApnsConfig::parse(
                &eff_p8,
                &eff_key_id,
                &eff_team_id,
                &eff_bundle_id,
                eff_sandbox,
            )
            .map_err(|_| bad(u.lang, ErrorKey::InvalidAction))?;
        }
    }

    let rotate_vapid = req.rotate_vapid_keys.unwrap_or(false);
    let new_vapid_pub = req.vapid_public_key.as_deref().map(str::trim);
    let new_vapid_priv = req
        .vapid_private_key
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let validated_signer = if !rotate_vapid {
        if let Some(priv_str) = new_vapid_priv {
            let pub_hint = new_vapid_pub.unwrap_or("");
            let signer = crate::web_push::VapidSigner::from_stored(pub_hint, priv_str)
                .map_err(|_| bad(u.lang, ErrorKey::InvalidAction))?;
            Some(signer)
        } else {
            None
        }
    } else {
        None
    };

    let mut tx = st.db.begin().await?;
    if req.clear_telegram_bot_token.unwrap_or(false) {
        sqlx::query("DELETE FROM app_secrets WHERE name='telegram_bot_token'")
            .execute(&mut *tx)
            .await?;
    } else if let Some(tok) = req
        .telegram_bot_token
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let enc = crate::crypto::encrypt_secret("app_secret:telegram_bot_token", tok)
            .map_err(AppError::Other)?;
        sqlx::query(
            "INSERT INTO app_secrets (name, value) VALUES ('telegram_bot_token', $1)
             ON CONFLICT (name) DO UPDATE SET value = EXCLUDED.value",
        )
        .bind(&enc)
        .execute(&mut *tx)
        .await?;
    }

    if let Some(username) = req.telegram_bot_username.as_deref() {
        let cleaned = username.trim().trim_start_matches('@');
        sqlx::query(
            "INSERT INTO app_secrets (name, value) VALUES ('telegram_bot_username', $1)
             ON CONFLICT (name) DO UPDATE SET value = EXCLUDED.value",
        )
        .bind(cleaned)
        .execute(&mut *tx)
        .await?;
    }

    if clear_webhook || new_webhook == Some("") {
        sqlx::query("DELETE FROM app_secrets WHERE name='alert_webhook_url'")
            .execute(&mut *tx)
            .await?;
    } else if let Some(cleaned) = new_webhook.filter(|s| !s.is_empty()) {
        let enc = crate::crypto::encrypt_secret("app_secret:alert_webhook_url", cleaned)
            .map_err(AppError::Other)?;
        sqlx::query(
            "INSERT INTO app_secrets (name, value) VALUES ('alert_webhook_url', $1)
             ON CONFLICT (name) DO UPDATE SET value = EXCLUDED.value",
        )
        .bind(&enc)
        .execute(&mut *tx)
        .await?;
    }

    if req.clear_alert_webhook_secret.unwrap_or(false) {
        sqlx::query("DELETE FROM app_secrets WHERE name='alert_webhook_secret'")
            .execute(&mut *tx)
            .await?;
    } else if let Some(sec) = req
        .alert_webhook_secret
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let enc = crate::crypto::encrypt_secret("app_secret:alert_webhook_secret", sec)
            .map_err(AppError::Other)?;
        sqlx::query(
            "INSERT INTO app_secrets (name, value) VALUES ('alert_webhook_secret', $1)
             ON CONFLICT (name) DO UPDATE SET value = EXCLUDED.value",
        )
        .bind(&enc)
        .execute(&mut *tx)
        .await?;
    }

    if clear_mobile_hook || new_mobile_hook == Some("") {
        sqlx::query("DELETE FROM app_secrets WHERE name='mobile_push_webhook_url'")
            .execute(&mut *tx)
            .await?;
    } else if let Some(cleaned) = new_mobile_hook.filter(|s| !s.is_empty()) {
        let enc = crate::crypto::encrypt_secret("app_secret:mobile_push_webhook_url", cleaned)
            .map_err(AppError::Other)?;
        sqlx::query(
            "INSERT INTO app_secrets (name, value) VALUES ('mobile_push_webhook_url', $1)
             ON CONFLICT (name) DO UPDATE SET value = EXCLUDED.value",
        )
        .bind(&enc)
        .execute(&mut *tx)
        .await?;
    }

    if clear_fcm {
        sqlx::query("DELETE FROM app_secrets WHERE name='fcm_service_account_json'")
            .execute(&mut *tx)
            .await?;
    } else if let Some(raw_json) = new_fcm_json {
        let enc = crate::crypto::encrypt_secret("app_secret:fcm_service_account_json", raw_json)
            .map_err(AppError::Other)?;
        sqlx::query(
            "INSERT INTO app_secrets (name, value) VALUES ('fcm_service_account_json', $1)
             ON CONFLICT (name) DO UPDATE SET value = EXCLUDED.value",
        )
        .bind(&enc)
        .execute(&mut *tx)
        .await?;
    }

    if clear_apns {
        sqlx::query(
            "DELETE FROM app_secrets
             WHERE name IN ('apns_key_p8', 'apns_key_id', 'apns_team_id', 'apns_bundle_id', 'apns_use_sandbox')",
        )
        .execute(&mut *tx)
        .await?;
    } else {
        let apns_updates: [(&str, Option<String>); 5] = [
            (
                "apns_key_p8",
                req.apns_key_p8
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToString::to_string),
            ),
            (
                "apns_key_id",
                req.apns_key_id
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToString::to_string),
            ),
            (
                "apns_team_id",
                req.apns_team_id
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToString::to_string),
            ),
            (
                "apns_bundle_id",
                req.apns_bundle_id
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToString::to_string),
            ),
            (
                "apns_use_sandbox",
                req.apns_use_sandbox
                    .map(|b| if b { "true" } else { "false" }.to_string()),
            ),
        ];
        for (key, maybe_val) in apns_updates {
            if let Some(val) = maybe_val {
                let enc = crate::crypto::encrypt_secret(&format!("app_secret:{key}"), &val)
                    .map_err(AppError::Other)?;
                sqlx::query(
                    "INSERT INTO app_secrets (name, value) VALUES ($1, $2)
                     ON CONFLICT (name) DO UPDATE SET value = EXCLUDED.value",
                )
                .bind(key)
                .bind(&enc)
                .execute(&mut *tx)
                .await?;
            }
        }
    }

    let current_pub: Option<String> =
        sqlx::query_scalar("SELECT value FROM app_secrets WHERE name='vapid_public_key'")
            .fetch_optional(&mut *tx)
            .await?;

    if rotate_vapid {
        let (gen_pub, gen_priv) =
            crate::web_push::generate_vapid_keypair().map_err(AppError::Other)?;
        sqlx::query(
            "INSERT INTO app_secrets (name, value) VALUES ('vapid_public_key', $1)
             ON CONFLICT (name) DO UPDATE SET value = EXCLUDED.value",
        )
        .bind(&gen_pub)
        .execute(&mut *tx)
        .await?;
        let enc_priv = crate::crypto::encrypt_secret("app_secret:vapid_private_key", &gen_priv)
            .map_err(AppError::Other)?;
        sqlx::query(
            "INSERT INTO app_secrets (name, value) VALUES ('vapid_private_key', $1)
             ON CONFLICT (name) DO UPDATE SET value = EXCLUDED.value",
        )
        .bind(&enc_priv)
        .execute(&mut *tx)
        .await?;
        sqlx::query("DELETE FROM push_subscriptions")
            .execute(&mut *tx)
            .await?;
    } else if let Some(signer) = validated_signer {
        let pub_key = signer.public_key_b64();
        let priv_key = new_vapid_priv.unwrap_or_default();
        let enc_priv = crate::crypto::encrypt_secret("app_secret:vapid_private_key", priv_key)
            .map_err(AppError::Other)?;
        sqlx::query(
            "INSERT INTO app_secrets (name, value) VALUES ('vapid_public_key', $1)
             ON CONFLICT (name) DO UPDATE SET value = EXCLUDED.value",
        )
        .bind(pub_key)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "INSERT INTO app_secrets (name, value) VALUES ('vapid_private_key', $1)
             ON CONFLICT (name) DO UPDATE SET value = EXCLUDED.value",
        )
        .bind(&enc_priv)
        .execute(&mut *tx)
        .await?;
        if current_pub.as_deref().map(str::trim) != Some(pub_key) {
            sqlx::query("DELETE FROM push_subscriptions")
                .execute(&mut *tx)
                .await?;
        }
    } else if let Some(vapid) = new_vapid_pub {
        // Only block changing an already-stored public key without also providing the
        // private key (mismatched keypair). On a fresh install (current_pub is None)
        // the admin may store just the public key for client-side push config lookup
        // while keeping the private key in an external signer.
        if !vapid.is_empty() {
            if let Some(current) = current_pub.as_deref().map(str::trim) {
                if current != vapid {
                    return Err(bad(u.lang, ErrorKey::InvalidAction));
                }
            } else {
                sqlx::query(
                    "INSERT INTO app_secrets (name, value) VALUES ('vapid_public_key', $1)
                     ON CONFLICT (name) DO UPDATE SET value = EXCLUDED.value",
                )
                .bind(vapid)
                .execute(&mut *tx)
                .await?;
            }
        }
    }

    tx.commit().await?;
    st.session_cache.clear();
    audit(
        &st.db,
        Some(u.id),
        "settings.alerts",
        "app_secrets",
        None,
        if rotate_vapid {
            "rotated VAPID push keys"
        } else {
            "updated alert channels"
        },
    )
    .await;
    Ok(Json(json!({ "ok": true })))
}

pub(super) async fn test_alert_webhook(
    State(st): State<AppState>,
    u: CurrentUser,
) -> AppResult<Json<Value>> {
    require(&u, Page::AdminSettings, Act::Update)?;
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT name, value FROM app_secrets WHERE name IN ('alert_webhook_url', 'alert_webhook_secret')",
    )
    .fetch_all(&st.db)
    .await?;
    let mut url = String::new();
    let mut secret = String::new();
    for (k, v) in rows {
        let plain = crate::crypto::decrypt_secret(&format!("app_secret:{k}"), &v)
            .map_err(AppError::Other)?;
        match k.as_str() {
            "alert_webhook_url" => url = plain.trim().to_string(),
            "alert_webhook_secret" => secret = plain.trim().to_string(),
            _ => {}
        }
    }
    if url.is_empty() {
        return Err(bad(u.lang, ErrorKey::InvalidAction));
    }
    let Some((target_url, client)) =
        crate::notifications::build_pinned_client_with_url(&url, st.cfg.dev_mode).await
    else {
        return Err(bad(u.lang, ErrorKey::InvalidAction));
    };

    let delivery_id = format!("test-{}", uuid::Uuid::new_v4());
    let payload_bytes = serde_json::to_vec(&json!({
        "delivery_id": delivery_id,
        "channel": "test",
        "event": "webhook.test",
        "message": "Grace Ride test alert",
        "tested_by": u.id,
    }))
    .unwrap_or_default();
    let (ts, sig) = crate::notifications::sign_webhook_headers(&secret, &payload_bytes);
    let started = std::time::Instant::now();
    let mut req = client
        .post(&target_url)
        .header("Content-Type", "application/json")
        .header("X-GraceRide-Timestamp", ts)
        .header("X-GraceRide-Delivery-Id", &delivery_id);
    if let Some(s) = sig {
        req = req.header("X-GraceRide-Signature", s);
    }

    let result = req.body(payload_bytes).send().await;
    let latency_ms = started.elapsed().as_millis() as i64;
    match result {
        Ok(res) => {
            let status_code = res.status().as_u16();
            Ok(Json(json!({
                "ok": (200..=299).contains(&status_code),
                "status_code": status_code,
                "latency_ms": latency_ms,
            })))
        }
        Err(e) => Ok(Json(json!({
            "ok": false,
            "status_code": 0,
            "latency_ms": latency_ms,
            "error": e.without_url().to_string(),
        }))),
    }
}

#[derive(Deserialize)]
pub(super) struct PushChannelTestIn {
    channel: String,
}

/// Admin push channel diagnostics: verifies FCM OAuth, APNs JWT, or Telegram `getMe`.
pub(super) async fn test_push_channel(
    State(st): State<AppState>,
    u: CurrentUser,
    Json(req): Json<PushChannelTestIn>,
) -> AppResult<Json<Value>> {
    require(&u, Page::AdminSettings, Act::Update)?;
    let channel = req.channel.trim().to_ascii_lowercase();
    let secrets = crate::notifications::outbox::load_alert_secrets(&st.db).await;
    let started = std::time::Instant::now();
    let client = crate::util::shared_http_10s_client();
    match channel.as_str() {
        "fcm" => {
            let Some(fcm) = secrets.fcm.as_ref() else {
                return Ok(Json(json!({
                    "ok": false,
                    "channel": "fcm",
                    "error": "FCM service account JSON not configured",
                    "latency_ms": started.elapsed().as_millis() as i64,
                })));
            };
            match fcm.access_token(client).await {
                Ok(_) => Ok(Json(json!({
                    "ok": true,
                    "channel": "fcm",
                    "project_id": fcm.project_id(),
                    "latency_ms": started.elapsed().as_millis() as i64,
                }))),
                Err(e) => Ok(Json(json!({
                    "ok": false,
                    "channel": "fcm",
                    "error": e.to_string(),
                    "latency_ms": started.elapsed().as_millis() as i64,
                }))),
            }
        }
        "apns" => {
            let Some(apns) = secrets.apns.as_ref() else {
                return Ok(Json(json!({
                    "ok": false,
                    "channel": "apns",
                    "error": "APNs key/team/bundle not configured",
                    "latency_ms": started.elapsed().as_millis() as i64,
                })));
            };
            match apns.provider_jwt().await {
                Ok(_) => Ok(Json(json!({
                    "ok": true,
                    "channel": "apns",
                    "bundle_id": apns.bundle_id(),
                    "sandbox": apns.use_sandbox(),
                    "latency_ms": started.elapsed().as_millis() as i64,
                }))),
                Err(e) => Ok(Json(json!({
                    "ok": false,
                    "channel": "apns",
                    "error": e.to_string(),
                    "latency_ms": started.elapsed().as_millis() as i64,
                }))),
            }
        }
        "telegram" => {
            if secrets.telegram_bot_token.is_empty() {
                return Ok(Json(json!({
                    "ok": false,
                    "channel": "telegram",
                    "error": "Telegram bot token not configured",
                    "latency_ms": started.elapsed().as_millis() as i64,
                })));
            }
            let tg_url = format!(
                "https://api.telegram.org/bot{}/getMe",
                secrets.telegram_bot_token
            );
            match client.get(&tg_url).send().await {
                Ok(res) => {
                    let code = res.status().as_u16();
                    let body: Value = res.json().await.unwrap_or(Value::Null);
                    let ok = code == 200 && body["ok"].as_bool() == Some(true);
                    Ok(Json(json!({
                        "ok": ok,
                        "channel": "telegram",
                        "status_code": code,
                        "username": body["result"]["username"],
                        "latency_ms": started.elapsed().as_millis() as i64,
                    })))
                }
                Err(e) => Ok(Json(json!({
                    "ok": false,
                    "channel": "telegram",
                    "error": e.without_url().to_string(),
                    "latency_ms": started.elapsed().as_millis() as i64,
                }))),
            }
        }
        _ => Err(bad(u.lang, ErrorKey::InvalidAction)),
    }
}

pub(super) async fn list_outbox_failures(
    State(st): State<AppState>,
    u: CurrentUser,
) -> AppResult<Json<Value>> {
    require(&u, Page::AdminSettings, Act::View)?;
    let rows: Vec<(i64, i64, String, String, String, i64, String, String, String)> = sqlx::query_as(
        "SELECT id, user_id, channel, category, status, attempts, last_error, created_at, next_attempt_at
         FROM notification_deliveries
         WHERE status IN ('failed', 'retry')
         ORDER BY id DESC
         LIMIT 100",
    )
    .fetch_all(&st.db)
    .await?;
    Ok(Json(json!({
        "items": rows.into_iter().map(|(id, uid, ch, cat, st, att, err, ca, na)| json!({
            "id": id,
            "user_id": uid,
            "channel": ch,
            "category": cat,
            "status": st,
            "attempts": att,
            "last_error": err,
            "created_at": ca,
            "next_attempt_at": na,
        })).collect::<Vec<_>>(),
    })))
}

pub(super) async fn retry_outbox_failure(
    State(st): State<AppState>,
    u: CurrentUser,
    Path(id): Path<i64>,
) -> AppResult<Json<Value>> {
    require(&u, Page::AdminSettings, Act::Update)?;
    let res = sqlx::query(
        "UPDATE notification_deliveries
         SET status='pending', attempts=0, next_attempt_at=$1, last_error=''
         WHERE id=$2 AND status IN ('failed', 'retry', 'gone')",
    )
    .bind(now())
    .bind(id)
    .execute(&st.db)
    .await?;
    if res.rows_affected() == 0 {
        return Err(crate::error::not_found(u.lang));
    }
    audit(
        &st.db,
        Some(u.id),
        "outbox.retry",
        "notification_delivery",
        Some(id),
        "",
    )
    .await;
    Ok(Json(json!({ "ok": true })))
}

#[cfg(test)]
mod tests {
    use super::{normalize_seasonal_theme, SEASONAL_THEMES};

    #[test]
    fn seasonal_theme_normalization_accepts_canonical_keys_case_insensitively() {
        for &key in SEASONAL_THEMES {
            assert_eq!(normalize_seasonal_theme(key), Some(key));
        }
        assert_eq!(normalize_seasonal_theme("  Christmas "), Some("christmas"));
        assert_eq!(normalize_seasonal_theme("HARI_RAYA"), Some("hari_raya"));
        assert_eq!(
            normalize_seasonal_theme("chinese_new_year"),
            Some("chinese_new_year")
        );
        assert_eq!(normalize_seasonal_theme("Deepavali"), Some("deepavali"));
        assert_eq!(normalize_seasonal_theme("halloween"), None);
        assert_eq!(normalize_seasonal_theme(""), None);
    }
}
