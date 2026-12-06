//! Opt-in Sign in with Apple (OIDC RS256 ID token verification against Apple JWKS).
//!
//! Enabled only when `APPLE_CLIENT_ID` is set in the environment (e.g. Service ID or
//! iOS Bundle ID). Matches verified member emails or linked `oauth_accounts` (`provider='apple'`).

use std::sync::{OnceLock, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

use axum::{extract::State, http::HeaderMap, Json};
use axum_extra::extract::cookie::CookieJar;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use ring::signature::{RsaPublicKeyComponents, RSA_PKCS1_2048_8192_SHA256};
use serde::Deserialize;
use serde_json::{json, Value};

use super::{create_session, visitor_lang};
use crate::error::{bad, forbidden, AppResult};
use crate::i18n::ErrorKey;
use crate::state::AppState;
use crate::util::{audit, now};

const APPLE_ISSUER: &str = "https://appleid.apple.com";
const APPLE_JWKS_URL: &str = "https://appleid.apple.com/auth/keys";
const JWKS_TTL_SECS: u64 = 3_600;

#[derive(Clone, Deserialize)]
struct AppleJwk {
    kid: String,
    n: String,
    e: String,
}

#[derive(Deserialize)]
struct AppleJwksDoc {
    keys: Vec<AppleJwk>,
}

#[derive(Deserialize)]
struct JwtHeader {
    alg: Option<String>,
    kid: Option<String>,
}

#[derive(Deserialize)]
struct AppleClaims {
    iss: String,
    aud: String,
    sub: String,
    exp: u64,
    email: Option<String>,
    email_verified: Option<Value>,
}

#[derive(Deserialize)]
pub(super) struct AppleNativeReq {
    pub(super) id_token: String,
    pub(super) name: Option<String>,
}

static JWKS_CACHE: OnceLock<RwLock<Option<(u64, Vec<AppleJwk>)>>> = OnceLock::new();

pub(crate) fn apple_client_id() -> Option<String> {
    std::env::var("APPLE_CLIENT_ID")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

async fn load_apple_jwks() -> Result<Vec<AppleJwk>, String> {
    let ts = unix_secs();
    let lock = JWKS_CACHE.get_or_init(|| RwLock::new(None));
    if let Ok(guard) = lock.read() {
        if let Some((cached_at, keys)) = &*guard {
            if ts.saturating_sub(*cached_at) < JWKS_TTL_SECS && !keys.is_empty() {
                return Ok(keys.clone());
            }
        }
    }
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|e| e.to_string())?;
    let url = std::env::var("APPLE_JWKS_URL").unwrap_or_else(|_| APPLE_JWKS_URL.to_string());
    let doc: AppleJwksDoc = client
        .get(&url)
        .send()
        .await
        .map_err(|e| e.without_url().to_string())?
        .error_for_status()
        .map_err(|e| format!("jwks http: {}", e.status().map(|s| s.as_u16()).unwrap_or(0)))?
        .json()
        .await
        .map_err(|e| e.to_string())?;
    if let Ok(mut guard) = lock.write() {
        *guard = Some((ts, doc.keys.clone()));
    }
    Ok(doc.keys)
}

fn is_claim_true(v: Option<&Value>) -> bool {
    match v {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => s.eq_ignore_ascii_case("true"),
        _ => false,
    }
}

async fn verify_apple_id_token(token: &str, client_id: &str) -> Result<AppleClaims, String> {
    let mut parts = token.trim().split('.');
    let (Some(h_b64), Some(p_b64), Some(s_b64), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err("malformed jwt".into());
    };
    let h_bytes = URL_SAFE_NO_PAD
        .decode(h_b64)
        .map_err(|_| "bad header b64".to_string())?;
    let header: JwtHeader =
        serde_json::from_slice(&h_bytes).map_err(|_| "bad header json".to_string())?;
    if header.alg.as_deref() != Some("RS256") {
        return Err("unsupported alg".into());
    }
    let kid = header.kid.ok_or_else(|| "missing kid".to_string())?;
    let sig = URL_SAFE_NO_PAD
        .decode(s_b64)
        .map_err(|_| "bad sig b64".to_string())?;
    let keys = load_apple_jwks().await?;
    let jwk = keys
        .into_iter()
        .find(|k| k.kid == kid)
        .ok_or_else(|| "unknown kid".to_string())?;
    let n = URL_SAFE_NO_PAD
        .decode(&jwk.n)
        .map_err(|_| "bad jwk n".to_string())?;
    let e = URL_SAFE_NO_PAD
        .decode(&jwk.e)
        .map_err(|_| "bad jwk e".to_string())?;
    let msg = format!("{h_b64}.{p_b64}");
    RsaPublicKeyComponents { n: &n, e: &e }
        .verify(&RSA_PKCS1_2048_8192_SHA256, msg.as_bytes(), &sig)
        .map_err(|_| "invalid signature".to_string())?;

    let p_bytes = URL_SAFE_NO_PAD
        .decode(p_b64)
        .map_err(|_| "bad claims b64".to_string())?;
    let claims: AppleClaims =
        serde_json::from_slice(&p_bytes).map_err(|_| "bad claims json".to_string())?;
    if claims.iss != APPLE_ISSUER || claims.aud != client_id || claims.sub.trim().is_empty() {
        return Err("issuer or audience mismatch".into());
    }
    if claims.exp <= unix_secs() {
        return Err("token expired".into());
    }
    Ok(claims)
}

pub(super) async fn apple_config() -> Json<Value> {
    let client_id = apple_client_id();
    Json(json!({
        "enabled": client_id.is_some(),
        "client_id": client_id,
    }))
}

pub(super) async fn apple_native(
    State(st): State<AppState>,
    jar: CookieJar,
    headers: HeaderMap,
    Json(req): Json<AppleNativeReq>,
) -> AppResult<(CookieJar, Json<Value>)> {
    let lang = visitor_lang(&headers);
    let Some(client_id) = apple_client_id() else {
        return Err(bad(lang, ErrorKey::InvalidAction));
    };
    let _ = &req.name;
    let claims = verify_apple_id_token(&req.id_token, &client_id)
        .await
        .map_err(|e| {
            tracing::warn!("apple id token verification failed: {e}");
            bad(lang, ErrorKey::InvalidCredentials)
        })?;

    // Look up already-linked Apple account first, then verified email match for existing member.
    let existing_uid: Option<i64> = sqlx::query_scalar(
        "SELECT user_id FROM oauth_accounts WHERE provider='apple' AND provider_user_id=$1",
    )
    .bind(claims.sub.trim())
    .fetch_optional(&st.db)
    .await?;

    let uid = if let Some(uid) = existing_uid {
        uid
    } else {
        let email = claims
            .email
            .as_deref()
            .map(str::trim)
            .filter(|e| !e.is_empty() && is_claim_true(claims.email_verified.as_ref()))
            .ok_or_else(|| forbidden(lang, ErrorKey::GoogleNotMember))?;
        let user_id: Option<i64> =
            sqlx::query_scalar("SELECT id FROM users WHERE LOWER(email) = LOWER($1)")
                .bind(email)
                .fetch_optional(&st.db)
                .await?;
        let Some(uid) = user_id else {
            return Err(forbidden(lang, ErrorKey::GoogleNotMember));
        };
        sqlx::query(
            "INSERT INTO oauth_accounts (user_id, provider, provider_user_id, email, created_at)
             VALUES ($1, 'apple', $2, $3, $4)
             ON CONFLICT (provider, provider_user_id) DO NOTHING",
        )
        .bind(uid)
        .bind(claims.sub.trim())
        .bind(email.to_ascii_lowercase())
        .bind(now())
        .execute(&st.db)
        .await?;
        uid
    };

    let (status, totp_enabled): (String, i64) =
        sqlx::query_as("SELECT status, totp_enabled FROM users WHERE id=$1")
            .bind(uid)
            .fetch_one(&st.db)
            .await?;
    if status == "disabled" {
        return Err(forbidden(lang, ErrorKey::AuthDisabled));
    }

    let jar = create_session(&st, jar, uid, false).await?;
    audit(&st.db, Some(uid), "auth.apple", "user", Some(uid), "").await;
    Ok((
        jar,
        Json(json!({
            "ok": true,
            "requires_totp": totp_enabled == 1,
        })),
    ))
}
