//! TOTP 2FA setup/verification, backup codes, session lock/unlock, and password update.

use axum::{extract::State, Json};
use axum_extra::extract::cookie::CookieJar;
use serde::Deserialize;
use serde_json::{json, Value};
use totp_rs::Secret;

use super::passkeys::require_recent_sign_in;
use super::{
    hash_password_async, revoke_other_sessions, rotate_session, totp_for, verify_password_async,
    verify_totp,
};
use crate::auth::CurrentUser;
use crate::error::{bad, AppError, AppResult};
use crate::i18n::ErrorKey;
use crate::state::AppState;
use crate::util::{audit, now, Lang};

pub(super) async fn totp_setup(
    State(st): State<AppState>,
    u: CurrentUser,
) -> AppResult<Json<Value>> {
    // A stolen session must not be able to silently replace an existing second factor.
    let (enabled,): (i64,) = sqlx::query_as("SELECT totp_enabled FROM users WHERE id=$1")
        .bind(u.id)
        .fetch_one(&st.db)
        .await?;
    if enabled == 1 {
        return Err(bad(u.lang, ErrorKey::TwoFactorAlreadyEnabled));
    }
    require_recent_sign_in(&st, &u).await?;
    let secret = Secret::generate().to_base32();
    let stored_secret = crate::crypto::encrypt_secret(&format!("totp_secret:{}", u.id), &secret)
        .map_err(AppError::Other)?;
    sqlx::query("UPDATE users SET totp_secret=$1, totp_enabled=0 WHERE id=$2")
        .bind(&stored_secret)
        .bind(u.id)
        .execute(&st.db)
        .await?;
    let totp = totp_for(&secret, &u.email, u.lang)?;
    audit(&st.db, Some(u.id), "totp.setup", "user", Some(u.id), "").await;
    let url = totp
        .to_url()
        .map_err(|e| AppError::Other(anyhow::anyhow!("totp url: {e}")))?;
    Ok(Json(json!({ "secret": secret, "url": url })))
}

#[derive(Deserialize)]
pub(super) struct CodeReq {
    code: String,
}

fn hash_backup_code(user_id: i64, norm: &str) -> String {
    crate::auth::hash_token(&format!("backup:{user_id}:{norm}"))
}

fn generate_backup_codes(user_id: i64) -> (Vec<String>, Vec<String>) {
    use rand::RngExt;
    const CHARSET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut rng = rand::rng();
    let mut plain = Vec::with_capacity(8);
    let mut hashed = Vec::with_capacity(8);
    for _ in 0..8 {
        let p1: String = (0..4)
            .map(|_| CHARSET[rng.random_range(0..CHARSET.len())] as char)
            .collect();
        let p2: String = (0..4)
            .map(|_| CHARSET[rng.random_range(0..CHARSET.len())] as char)
            .collect();
        let code = format!("{p1}-{p2}");
        let norm = format!("{p1}{p2}");
        hashed.push(hash_backup_code(user_id, &norm));
        plain.push(code);
    }
    (plain, hashed)
}

pub(super) async fn totp_enable(
    State(st): State<AppState>,
    jar: CookieJar,
    u: CurrentUser,
    Json(req): Json<CodeReq>,
) -> AppResult<(CookieJar, Json<Value>)> {
    require_recent_sign_in(&st, &u).await?;
    let (secret, enabled): (Option<String>, i64) =
        sqlx::query_as("SELECT totp_secret, totp_enabled FROM users WHERE id=$1")
            .bind(u.id)
            .fetch_one(&st.db)
            .await?;
    if enabled == 1 {
        return Err(bad(u.lang, ErrorKey::TwoFactorAlreadyEnabled));
    }
    let secret_raw = secret.ok_or_else(|| bad(u.lang, ErrorKey::StartSetupFirst))?;
    let secret = crate::crypto::decrypt_secret(&format!("totp_secret:{}", u.id), &secret_raw)
        .map_err(|_| bad(u.lang, ErrorKey::Invalid2FaSecret))?;
    if let Err(e) = verify_totp(&st, u.id, &secret, &u.email, &req.code, u.lang).await {
        audit(&st.db, Some(u.id), "totp.failed", "user", Some(u.id), "").await;
        return Err(e);
    }
    let (plain_codes, hashed_codes) = generate_backup_codes(u.id);
    let backup_json =
        serde_json::to_string(&hashed_codes).map_err(|e| AppError::Other(anyhow::anyhow!(e)))?;
    sqlx::query("UPDATE users SET totp_enabled=1, totp_backup_codes=$1 WHERE id=$2")
        .bind(&backup_json)
        .bind(u.id)
        .execute(&st.db)
        .await?;
    let jar = rotate_session(&st, jar, &u, true, true, false).await?;
    audit(&st.db, Some(u.id), "totp.enable", "user", Some(u.id), "").await;
    super::notify_security_event(
        &st,
        u.id,
        "totp_enabled",
        ("安全提醒：已开启双重验证", "Security alert: 2FA enabled"),
        (
            "您的账号已启用双重验证（TOTP）并生成了备用恢复码。如非本人操作，请立即联系管理员。",
            "Two-factor authentication (TOTP) and backup codes were enabled on your account. Contact an admin immediately if this was not you.",
        ),
    )
    .await;
    Ok((
        jar,
        Json(json!({ "ok": true, "backup_codes": plain_codes })),
    ))
}

pub(super) async fn consume_backup_code(
    st: &AppState,
    user_id: i64,
    raw: &str,
    lang: Lang,
) -> AppResult<usize> {
    if st
        .limiter
        .check(
            &format!("totp_backup:user:{user_id}"),
            10,
            std::time::Duration::from_secs(300),
        )
        .is_err()
    {
        return Err(crate::error::too_many_requests(lang, ErrorKey::RateLimited));
    }
    let norm = raw.trim().replace(['-', ' '], "").to_uppercase();
    if norm.len() != 8 {
        return Err(bad(lang, ErrorKey::InvalidCode));
    }
    let mut consumed: Option<(String,)> = None;
    for code_hash in [
        hash_backup_code(user_id, &norm),
        crate::auth::hash_token(&norm),
    ] {
        consumed = sqlx::query_as(
            "UPDATE users
             SET totp_backup_codes = (
                 SELECT COALESCE(jsonb_agg(elem ORDER BY seq), '[]'::jsonb)::text
                 FROM jsonb_array_elements_text(totp_backup_codes::jsonb)
                      WITH ORDINALITY AS t(elem, seq)
                 WHERE elem <> $2
             )
             WHERE id = $1 AND totp_backup_codes::jsonb ? $2
             RETURNING totp_backup_codes",
        )
        .bind(user_id)
        .bind(&code_hash)
        .fetch_optional(&st.db)
        .await?;
        if consumed.is_some() {
            break;
        }
    }
    let Some((remaining_json,)) = consumed else {
        audit(
            &st.db,
            Some(user_id),
            "totp.backup_code_used",
            "user",
            Some(user_id),
            "already used",
        )
        .await;
        return Err(bad(lang, ErrorKey::InvalidCode));
    };
    let remaining: usize = serde_json::from_str::<Vec<String>>(&remaining_json)
        .map(|v| v.len())
        .unwrap_or(0);
    Ok(remaining)
}

pub(super) async fn lock_session(
    State(st): State<AppState>,
    jar: axum_extra::extract::cookie::CookieJar,
    u: CurrentUser,
) -> AppResult<(axum_extra::extract::cookie::CookieJar, Json<Value>)> {
    let (totp_enabled, passkey_count, biometric_count): (i64, i64, i64) = sqlx::query_as(
        "SELECT u.totp_enabled,
                (SELECT COUNT(*) FROM passkeys WHERE user_id=u.id),
                (SELECT COUNT(*) FROM biometric_credentials WHERE user_id=u.id)
         FROM users u WHERE u.id=$1",
    )
    .bind(u.id)
    .fetch_one(&st.db)
    .await?;
    let has_unlock_method =
        passkey_count > 0 || biometric_count > 0 || totp_enabled == 1 || st.cfg.dev_mode;
    if !has_unlock_method {
        sqlx::query("DELETE FROM sessions WHERE token=$1")
            .bind(&u.session_id)
            .execute(&st.db)
            .await?;
        crate::stream::revoke_session(&u.session_id);
        audit(
            &st.db,
            Some(u.id),
            "session.lock_logout",
            "user",
            Some(u.id),
            "",
        )
        .await;
        return Ok((
            super::clear_cookies(jar),
            Json(json!({ "ok": true, "logged_out": true })),
        ));
    }
    sqlx::query("UPDATE sessions SET locked_at=$1 WHERE token=$2")
        .bind(now())
        .bind(&u.session_id)
        .execute(&st.db)
        .await?;
    crate::stream::revoke_session(&u.session_id);
    audit(&st.db, Some(u.id), "session.lock", "user", Some(u.id), "").await;
    Ok((jar, Json(json!({ "ok": true }))))
}

#[derive(Deserialize)]
pub(super) struct UnlockReq {
    totp_code: Option<String>,
    backup_code: Option<String>,
    dev_unlock: Option<bool>,
}

pub(super) async fn unlock_session(
    State(st): State<AppState>,
    jar: CookieJar,
    u: CurrentUser,
    Json(req): Json<UnlockReq>,
) -> AppResult<(CookieJar, Json<Value>)> {
    let (totp_enabled, totp_secret, passkey_count, biometric_count): (
        i64,
        Option<String>,
        i64,
        i64,
    ) = sqlx::query_as(
        "SELECT u.totp_enabled, u.totp_secret,
                    (SELECT COUNT(*) FROM passkeys WHERE user_id=u.id),
                    (SELECT COUNT(*) FROM biometric_credentials WHERE user_id=u.id)
             FROM users u WHERE u.id=$1",
    )
    .bind(u.id)
    .fetch_one(&st.db)
    .await?;

    let mut mfa_verified = false;
    if let Some(code) = req
        .totp_code
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if totp_enabled != 1 {
            return Err(bad(u.lang, ErrorKey::TwoFactorNotConfigured));
        }
        let sec_raw = totp_secret.ok_or_else(|| bad(u.lang, ErrorKey::TwoFactorNotConfigured))?;
        let sec = crate::crypto::decrypt_secret(&format!("totp_secret:{}", u.id), &sec_raw)
            .map_err(|_| bad(u.lang, ErrorKey::Invalid2FaSecret))?;
        if let Err(err) = verify_totp(&st, u.id, &sec, &u.email, code, u.lang).await {
            audit(
                &st.db,
                Some(u.id),
                "totp.failed",
                "user",
                Some(u.id),
                "unlock",
            )
            .await;
            return Err(record_totp_failure(&st, &u, err).await);
        }
        mfa_verified = true;
    } else if let Some(bcode) = req
        .backup_code
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if totp_enabled != 1 {
            return Err(bad(u.lang, ErrorKey::TwoFactorNotConfigured));
        }
        if let Err(err) = consume_backup_code(&st, u.id, bcode, u.lang).await {
            audit(
                &st.db,
                Some(u.id),
                "totp.failed",
                "user",
                Some(u.id),
                "unlock_backup",
            )
            .await;
            return Err(record_totp_failure(&st, &u, err).await);
        }
        mfa_verified = true;
    } else if req.dev_unlock == Some(true) && st.cfg.dev_mode {
        if passkey_count > 0 || biometric_count > 0 || totp_enabled == 1 {
            return Err(bad(u.lang, ErrorKey::UnlockMethodRequired));
        }
    } else {
        return Err(bad(u.lang, ErrorKey::UnlockMethodRequired));
    }

    let jar = rotate_session(&st, jar, &u, mfa_verified || u.mfa_ok, true, false).await?;
    audit(
        &st.db,
        Some(u.id),
        "session.unlock",
        "user",
        Some(u.id),
        if mfa_verified { "2fa" } else { "dev" },
    )
    .await;
    Ok((jar, Json(json!({ "ok": true }))))
}

async fn record_totp_failure(st: &AppState, u: &CurrentUser, default_err: AppError) -> AppError {
    let attempts: i64 = sqlx::query_scalar(
        "UPDATE sessions SET failed_totp_attempts = failed_totp_attempts + 1 WHERE token = $1 RETURNING failed_totp_attempts",
    )
    .bind(&u.session_id)
    .fetch_optional(&st.db)
    .await
    .ok()
    .flatten()
    .unwrap_or(1);
    if attempts >= 11 {
        let _ = sqlx::query("DELETE FROM sessions WHERE token = $1")
            .bind(&u.session_id)
            .execute(&st.db)
            .await;
        crate::stream::revoke_session(&u.session_id);
        audit(
            &st.db,
            Some(u.id),
            "totp.session_revoked",
            "user",
            Some(u.id),
            "revoked after 11 failed TOTP attempts",
        )
        .await;
        return crate::error::unauthorized(u.lang);
    }
    default_err
}

pub(super) async fn totp_verify(
    State(st): State<AppState>,
    jar: CookieJar,
    u: CurrentUser,
    Json(req): Json<CodeReq>,
) -> AppResult<(CookieJar, Json<Value>)> {
    verify_totp_or_backup_and_rotate(&st, jar, &u, &req.code, false).await
}

pub(super) async fn totp_reauth(
    State(st): State<AppState>,
    jar: CookieJar,
    u: CurrentUser,
    Json(req): Json<CodeReq>,
) -> AppResult<(CookieJar, Json<Value>)> {
    verify_totp_or_backup_and_rotate(&st, jar, &u, &req.code, true).await
}

async fn verify_totp_or_backup_and_rotate(
    st: &AppState,
    jar: CookieJar,
    u: &CurrentUser,
    raw_code: &str,
    refresh_sign_in: bool,
) -> AppResult<(CookieJar, Json<Value>)> {
    let row: Option<(Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT totp_secret, totp_backup_codes FROM users WHERE id=$1 AND totp_enabled=1",
    )
    .bind(u.id)
    .fetch_optional(&st.db)
    .await?;

    let Some((secret, _backup_codes)) = row else {
        return Err(bad(u.lang, ErrorKey::TwoFactorNotConfigured));
    };

    let audit_action = if refresh_sign_in {
        "totp.reauth"
    } else {
        "totp.verify"
    };
    let clean = raw_code.trim();
    // 1. Check if 6 digits TOTP
    if clean.len() == 6 && clean.chars().all(|c| c.is_ascii_digit()) {
        if let Some(sec_raw) = secret {
            let sec = crate::crypto::decrypt_secret(&format!("totp_secret:{}", u.id), &sec_raw)
                .map_err(|_| bad(u.lang, ErrorKey::Invalid2FaSecret))?;
            match verify_totp(st, u.id, &sec, &u.email, clean, u.lang).await {
                Ok(()) => {
                    let jar = rotate_session(st, jar, u, true, true, refresh_sign_in).await?;
                    audit(&st.db, Some(u.id), audit_action, "user", Some(u.id), "totp").await;
                    return Ok((jar, Json(json!({ "ok": true, "method": "totp" }))));
                }
                Err(crate::error::AppError::BadRequest {
                    key: ErrorKey::CodeAlreadyUsed,
                    ..
                }) => {
                    return Err(bad(u.lang, ErrorKey::CodeAlreadyUsed));
                }
                Err(_) => {}
            }
        }
    }

    // 2. Check if single-use backup recovery code (8 characters ignoring hyphens/spaces)
    let norm = clean.replace(['-', ' '], "").to_uppercase();
    if norm.len() == 8 {
        match consume_backup_code(st, u.id, &norm, u.lang).await {
            Ok(remaining) => {
                let jar = rotate_session(st, jar, u, true, true, refresh_sign_in).await?;
                audit(
                    &st.db,
                    Some(u.id),
                    if refresh_sign_in {
                        "totp.reauth_backup"
                    } else {
                        "totp.backup_code_used"
                    },
                    "user",
                    Some(u.id),
                    format!("remaining: {remaining}"),
                )
                .await;
                return Ok((
                    jar,
                    Json(json!({
                        "ok": true,
                        "method": "backup_code",
                        "remaining_backup_codes": remaining
                    })),
                ));
            }
            Err(err @ AppError::TooManyRequests { .. }) => return Err(err),
            Err(_) => {}
        }
    }

    audit(
        &st.db,
        Some(u.id),
        "totp.failed",
        "user",
        Some(u.id),
        if refresh_sign_in { "reauth" } else { "verify" },
    )
    .await;
    Err(record_totp_failure(st, u, bad(u.lang, ErrorKey::InvalidCode)).await)
}

pub(super) async fn totp_regenerate_backup_codes(
    State(st): State<AppState>,
    u: CurrentUser,
) -> AppResult<Json<Value>> {
    require_recent_sign_in(&st, &u).await?;
    let (enabled,): (i64,) = sqlx::query_as("SELECT totp_enabled FROM users WHERE id=$1")
        .bind(u.id)
        .fetch_one(&st.db)
        .await?;
    if enabled != 1 {
        return Err(bad(u.lang, ErrorKey::TwoFactorNotConfigured));
    }
    let (plain_codes, hashed_codes) = generate_backup_codes(u.id);
    let backup_json =
        serde_json::to_string(&hashed_codes).map_err(|e| AppError::Other(anyhow::anyhow!(e)))?;
    sqlx::query("UPDATE users SET totp_backup_codes=$1 WHERE id=$2")
        .bind(&backup_json)
        .bind(u.id)
        .execute(&st.db)
        .await?;
    revoke_other_sessions(&st.db, u.id, &u.session_id).await?;
    audit(
        &st.db,
        Some(u.id),
        "totp.backup_codes_regenerated",
        "user",
        Some(u.id),
        "",
    )
    .await;
    super::notify_security_event(
        &st,
        u.id,
        "backup_codes_regenerated",
        ("安全提醒：已重新生成备用恢复码", "Security alert: Backup codes regenerated"),
        (
            "您的双重验证备用恢复码已重新生成，旧恢复码已失效。如非本人操作，请立即联系管理员。",
            "Your 2FA backup codes were regenerated and previous codes are no longer valid. Contact an admin immediately if this was not you.",
        ),
    )
    .await;
    Ok(Json(json!({ "ok": true, "backup_codes": plain_codes })))
}

#[derive(Deserialize)]
pub(super) struct PwReq {
    current: Option<String>,
    new_password: String,
}

pub(super) async fn set_password(
    State(st): State<AppState>,
    u: CurrentUser,
    Json(req): Json<PwReq>,
) -> AppResult<Json<Value>> {
    require_recent_sign_in(&st, &u).await?;
    let (hash, phone): (Option<String>, String) =
        sqlx::query_as("SELECT password_hash, phone FROM users WHERE id=$1")
            .bind(u.id)
            .fetch_one(&st.db)
            .await?;
    let normalized_pw = crate::password_policy::validate_new_password(
        &req.new_password,
        &crate::password_policy::PasswordContext {
            email: &u.email,
            name: &u.name,
            phone: &phone,
        },
    )
    .map_err(|key| bad(u.lang, key))?;
    if let Some(h) = hash {
        let current = req.current.unwrap_or_default();
        if current.len() > super::MAX_PASSWORD_BYTES || !verify_password_async(current, h).await? {
            audit(
                &st.db,
                Some(u.id),
                "password.failed",
                "user",
                Some(u.id),
                "current password incorrect",
            )
            .await;
            return Err(bad(u.lang, ErrorKey::CurrentPasswordIncorrect));
        }
    }
    let new_hash = hash_password_async(normalized_pw).await?;
    let mut tx = st.db.begin().await?;
    sqlx::query("UPDATE users SET password_hash=$1 WHERE id=$2")
        .bind(new_hash)
        .bind(u.id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM sessions WHERE user_id=$1 AND token <> $2")
        .bind(u.id)
        .bind(&u.session_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM password_reset_tokens WHERE user_id=$1")
        .bind(u.id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM auth_challenges WHERE user_id=$1 AND kind='google_totp'")
        .bind(u.id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM login_failures WHERE lower(email)=lower($1)")
        .bind(&u.email)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    crate::stream::revoke_other_sessions(u.id, &u.session_id);
    st.limiter
        .reset(&format!("pw_attempt:user:{}", u.email.to_lowercase()));
    audit(&st.db, Some(u.id), "password.set", "user", Some(u.id), "").await;
    super::notify_security_event(
        &st,
        u.id,
        "password_changed",
        ("安全提醒：登入密码已更新", "Security alert: Password updated"),
        (
            "您的账号密码已设置或更改，其他设备已自动登出。如非本人操作，请立即联系管理员。",
            "Your account password was set or changed and other sessions were signed out. Contact an admin immediately if this was not you.",
        ),
    )
    .await;
    Ok(Json(json!({ "ok": true })))
}
