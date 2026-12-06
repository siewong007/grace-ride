//! Leader-issued, enrollment-only passkey reset links.

use axum::{
    extract::{Path, State},
    http::{header, HeaderMap},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::{PgConnection, Postgres, Transaction};
use webauthn_rs::prelude::{PasskeyRegistration, RegisterPublicKeyCredential};

use crate::{
    auth::{hash_token, CurrentUser},
    error::{bad, forbidden, not_found, AppResult},
    i18n::ErrorKey,
    perms::{self, Act, Page},
    state::AppState,
    util::{audit_many, in_hours, now, random_token, require, Lang},
};

use super::auth::passkeys::{save_challenge, take_challenge};

#[derive(sqlx::FromRow)]
struct Account {
    email: String,
    name: String,
    webauthn_uuid: String,
    roles: String,
    status: String,
    last_privileged_at: Option<String>,
}

#[derive(sqlx::FromRow)]
struct Reset {
    user_id: i64,
    requested_by: i64,
    approved_by: Option<i64>,
}

async fn transaction(st: &AppState) -> AppResult<Transaction<'_, Postgres>> {
    let mut tx = st.db.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('grace_ride_roles_mutation', 0))")
        .execute(&mut *tx)
        .await?;
    Ok(tx)
}

async fn account(db: &mut PgConnection, id: i64) -> AppResult<Option<Account>> {
    Ok(sqlx::query_as(
        "SELECT email, name, webauthn_uuid, roles, status, last_privileged_at FROM users WHERE id=$1 FOR NO KEY UPDATE",
    )
    .bind(id)
    .fetch_optional(db)
    .await?)
}

async fn eligible(
    db: &mut PgConnection,
    issuer: i64,
    target: i64,
    recipient: &Account,
    target_admin: bool,
) -> AppResult<bool> {
    if issuer == target || !matches!(recipient.status.as_str(), "active" | "pending") {
        return Ok(false);
    }
    let Some(actor) = account(db, issuer).await? else {
        return Ok(false);
    };
    let roles = perms::parse_roles(&actor.roles);
    Ok(actor.status == "active"
        && perms::can_issue_passkey_reset(
            &roles,
            &perms::parse_roles(&recipient.roles),
            target_admin,
        )
        && perms::for_roles(db, &roles)
            .await?
            .has(Page::AdminRecovery, Act::Update))
}

fn needs_second(account: &Account, permissions: &perms::PermSet) -> bool {
    permissions.privileged()
        || account
            .last_privileged_at
            .as_deref()
            .is_some_and(|ts| ts >= in_hours(-30 * 24).as_str())
}

pub(super) async fn issue(
    State(st): State<AppState>,
    actor: CurrentUser,
    Path(target): Path<i64>,
) -> AppResult<(HeaderMap, Json<Value>)> {
    require(&actor, Page::AdminRecovery, Act::Update)?;
    let mut tx = transaction(&st).await?;
    let recipient = account(&mut tx, target)
        .await?
        .ok_or(not_found(actor.lang))?;
    let permissions = perms::for_roles(&mut *tx, &perms::parse_roles(&recipient.roles)).await?;
    let target_admin = permissions.has(Page::AdminRoles, Act::Update);
    if !eligible(&mut tx, actor.id, target, &recipient, target_admin).await? {
        return Err(forbidden(actor.lang, ErrorKey::NoPermission));
    }

    let mut requested_by = actor.id;
    let mut awaiting_second = false;
    if needs_second(&recipient, &permissions) {
        let pending: Option<i64> = sqlx::query_scalar(
            "SELECT requested_by FROM passkey_resets WHERE user_id=$1 AND token_hash IS NULL AND expires_at >= $2",
        )
        .bind(target)
        .bind(now())
        .fetch_optional(&mut *tx)
        .await?;
        match pending {
            Some(first) if first == actor.id => {
                return Err(forbidden(actor.lang, ErrorKey::SecondAdminRequired));
            }
            Some(first) if eligible(&mut tx, first, target, &recipient, target_admin).await? => {
                requested_by = first;
            }
            _ => awaiting_second = true,
        }
    }

    let token = (!awaiting_second).then(|| random_token(32));
    sqlx::query(
        "INSERT INTO passkey_resets (user_id, requested_by, approved_by, token_hash, expires_at)
         VALUES ($1,$2,$3,$4,$5)
         ON CONFLICT (user_id) DO UPDATE SET requested_by=EXCLUDED.requested_by,
             approved_by=EXCLUDED.approved_by, token_hash=EXCLUDED.token_hash, expires_at=EXCLUDED.expires_at",
    )
    .bind(target)
    .bind(requested_by)
    .bind(token.as_ref().map(|_| actor.id))
    .bind(token.as_deref().map(hash_token))
    .bind(in_hours(24))
    .execute(&mut *tx)
    .await?;
    if requested_by == actor.id {
        audit_many(
            &mut *tx,
            Some(actor.id),
            "passkey.reset_requested",
            "user",
            &[target],
            "",
        )
        .await?;
    }
    if !awaiting_second {
        audit_many(
            &mut *tx,
            Some(actor.id),
            "passkey.reset_link_issued",
            "user",
            &[target],
            "",
        )
        .await?;
    }
    tx.commit().await?;

    if !awaiting_second {
        crate::routes::auth::notify_security_event(
            &st,
            target,
            "passkey_reset_issued",
            ("安全提醒：已签发通行密钥重置连结", "Security alert: Passkey reset link issued"),
            (
                "管理员已为您的账号生成一次性通行密钥重置连结。如非本人申请，请立即联系管理员。",
                "An administrator issued a one-time passkey reset link for your account. Contact an admin immediately if you did not request this.",
            ),
        )
        .await;
    }

    let headers = HeaderMap::from_iter([(header::CACHE_CONTROL, "no-store".parse().unwrap())]);
    let url = token.map(|token| {
        format!(
            "{}/reset-passkey#{token}",
            st.cfg.public_url.trim_end_matches('/')
        )
    });
    Ok((
        headers,
        Json(json!({"url": url, "awaiting_second": awaiting_second})),
    ))
}

#[derive(Deserialize)]
pub(super) struct Start {
    token: String,
}

#[derive(Serialize, Deserialize)]
struct Enrollment {
    token_hash: String,
    registration: PasskeyRegistration,
}

async fn valid_reset(
    db: &mut PgConnection,
    token_hash: &str,
    lang: Lang,
) -> AppResult<(Reset, Account)> {
    let invalid = || bad(lang, ErrorKey::RecoveryLinkInvalid);
    let reset: Reset = sqlx::query_as(
        "SELECT user_id, requested_by, approved_by FROM passkey_resets WHERE token_hash=$1 AND expires_at >= $2",
    )
    .bind(token_hash)
    .bind(now())
    .fetch_optional(&mut *db)
    .await?
    .ok_or_else(invalid)?;
    let approver = reset.approved_by.ok_or_else(invalid)?;
    let recipient = account(db, reset.user_id).await?.ok_or_else(invalid)?;
    let permissions = perms::for_roles(&mut *db, &perms::parse_roles(&recipient.roles)).await?;
    let target_admin = permissions.has(Page::AdminRoles, Act::Update);
    if !eligible(db, approver, reset.user_id, &recipient, target_admin).await?
        || (needs_second(&recipient, &permissions) && reset.requested_by == approver)
        || (reset.requested_by != approver
            && !eligible(
                db,
                reset.requested_by,
                reset.user_id,
                &recipient,
                target_admin,
            )
            .await?)
    {
        return Err(invalid());
    }
    Ok((reset, recipient))
}

fn language(headers: &HeaderMap) -> Lang {
    Lang::from_accept_language(
        headers
            .get(header::ACCEPT_LANGUAGE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default(),
    )
}

pub(super) async fn start(
    State(st): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<Start>,
) -> AppResult<Json<Value>> {
    let token_hash = hash_token(&req.token);
    let lang = language(&headers);
    let mut tx = st.db.begin().await?;
    let (reset, recipient) = valid_reset(&mut tx, &token_hash, lang).await?;
    let uuid = uuid::Uuid::parse_str(&recipient.webauthn_uuid).map_err(anyhow::Error::from)?;
    let (options, registration) = st
        .webauthn
        .start_passkey_registration(uuid, &recipient.email, &recipient.name, None)
        .map_err(|err| anyhow::anyhow!("webauthn: {err:?}"))?;
    tx.commit().await?;
    let enrollment = Enrollment {
        token_hash,
        registration,
    };
    let challenge_id = save_challenge(
        &st,
        reset.user_id,
        "passkey_reset",
        serde_json::to_string(&enrollment).map_err(anyhow::Error::from)?,
    )
    .await?;
    Ok(Json(
        json!({"challenge_id": challenge_id, "options": options}),
    ))
}

#[derive(Deserialize)]
pub(super) struct Finish {
    challenge_id: String,
    token: String,
    credential: RegisterPublicKeyCredential,
}

pub(super) async fn finish(
    State(st): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<Finish>,
) -> AppResult<Json<Value>> {
    let lang = language(&headers);
    let (user_id, state) = take_challenge(&st, &req.challenge_id, "passkey_reset", lang).await?;
    let enrollment: Enrollment = serde_json::from_str(&state).map_err(anyhow::Error::from)?;
    if enrollment.token_hash != hash_token(&req.token) {
        return Err(bad(lang, ErrorKey::RecoveryLinkInvalid));
    }
    let key = st
        .webauthn
        .finish_passkey_registration(&req.credential, &enrollment.registration)
        .map_err(|_| bad(lang, ErrorKey::PasskeyFailed))?;
    let mut tx = transaction(&st).await?;
    let (reset, _) = valid_reset(&mut tx, &enrollment.token_hash, lang).await?;
    if user_id != reset.user_id {
        return Err(bad(lang, ErrorKey::RecoveryLinkInvalid));
    }
    sqlx::query("DELETE FROM passkeys WHERE user_id=$1")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM biometric_credentials WHERE user_id=$1")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO passkeys (user_id, cred_id, passkey, label) VALUES ($1,$2,$3,$4)")
        .bind(user_id)
        .bind(serde_json::to_string(key.cred_id()).map_err(anyhow::Error::from)?)
        .bind(serde_json::to_string(&key).map_err(anyhow::Error::from)?)
        .bind(crate::util::t(lang, "我的设备", "My device"))
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM sessions WHERE user_id=$1")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM auth_challenges WHERE user_id=$1")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    let completed_at = now();
    sqlx::query(
        "INSERT INTO passkey_reset_history (user_id, actor_id, completed_at) VALUES ($1, $2, $3)",
    )
    .bind(user_id)
    .bind(reset.requested_by)
    .bind(&completed_at)
    .execute(&mut *tx)
    .await?;
    if let Some(app_id) = reset.approved_by {
        if app_id != reset.requested_by {
            sqlx::query(
                "INSERT INTO passkey_reset_history (user_id, actor_id, completed_at) VALUES ($1, $2, $3)",
            )
            .bind(user_id)
            .bind(app_id)
            .bind(&completed_at)
            .execute(&mut *tx)
            .await?;
        }
    }
    sqlx::query("DELETE FROM passkey_resets WHERE user_id=$1")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    st.session_cache.invalidate_user(user_id);
    audit_many(
        &mut *tx,
        Some(user_id),
        "passkey.reset_completed",
        "user",
        &[user_id],
        "",
    )
    .await?;
    tx.commit().await?;
    crate::stream::revoke_user(user_id);
    crate::routes::auth::notify_security_event(
        &st,
        user_id,
        "passkey_reset_completed",
        ("安全提醒：已完成通行密钥重置", "Security alert: Passkey reset completed"),
        (
            "您的账号已通过重置连结注册新的通行密钥，所有旧会话与旧通行密钥已撤销。如非本人操作，请立即联系管理员。",
            "A new passkey was enrolled via your reset link and all prior passkeys and sessions were revoked. Contact an admin immediately if this was not you.",
        ),
    )
    .await;
    Ok(Json(json!({"ok": true})))
}
