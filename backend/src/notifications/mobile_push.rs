//! Direct FCM HTTP v1 and APNs HTTP/2 mobile push delivery without external relay webhooks.

use std::{
    collections::HashMap,
    sync::{Arc, OnceLock},
    time::{SystemTime, UNIX_EPOCH},
};

use base64::{
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
    Engine as _,
};
use ring::{
    digest::{Context, SHA256},
    rand::SystemRandom,
    signature::{EcdsaKeyPair, RsaKeyPair, ECDSA_P256_SHA256_FIXED_SIGNING, RSA_PKCS1_SHA256},
};
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::sync::RwLock;

use crate::web_push::PushOutcome;

const FCM_SCOPE: &str = "https://www.googleapis.com/auth/firebase.messaging";
const DEFAULT_FCM_TOKEN_URI: &str = "https://oauth2.googleapis.com/token";
const DEFAULT_FCM_ENDPOINT_BASE: &str = "https://fcm.googleapis.com";
const DEFAULT_APNS_PROD_BASE: &str = "https://api.push.apple.com";
const DEFAULT_APNS_SANDBOX_BASE: &str = "https://api.sandbox.push.apple.com";
const MAX_PUSH_RESPONSE_BYTES: usize = 65_536;
const FCM_TOKEN_MAX_CACHE_SECS: u64 = 3_000;
const APNS_JWT_CACHE_SECS: u64 = 2_700;

#[derive(Clone, Debug)]
pub struct MobilePushPayload<'a> {
    pub title: &'a str,
    pub body: &'a str,
    pub link: &'a str,
    pub category: &'a str,
    pub priority: &'a str,
    pub tag: &'a str,
    pub badge_count: Option<i64>,
}

#[derive(Clone)]
struct CachedToken {
    token: String,
    expires_at: u64,
}

static FCM_TOKEN_CACHE: OnceLock<RwLock<HashMap<[u8; 32], CachedToken>>> = OnceLock::new();
static APNS_JWT_CACHE: OnceLock<RwLock<HashMap<[u8; 32], CachedToken>>> = OnceLock::new();

fn unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn allowed_google_endpoint(raw: &str, allowed_prod_host: &str) -> bool {
    let trimmed = raw.trim();
    let Ok(parsed) = url::Url::parse(trimmed) else {
        return false;
    };
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return false;
    }
    let Some(host) = parsed.host_str() else {
        return false;
    };
    let host_norm = host.trim_end_matches('.').to_ascii_lowercase();
    if parsed.scheme() == "https"
        && matches!(parsed.port(), None | Some(443))
        && host_norm == allowed_prod_host
    {
        return true;
    }
    if (cfg!(test) || crate::util::is_dev_mode())
        && matches!(parsed.scheme(), "http" | "https")
        && matches!(host_norm.as_str(), "127.0.0.1" | "localhost")
    {
        return true;
    }
    false
}

#[cfg(test)]
pub fn validate_fcm_endpoint_for_test(raw: &str, expected_host: &str) -> bool {
    allowed_google_endpoint(raw, expected_host)
}

/// Strip PEM armor lines and whitespace from a PKCS#8 private key and base64-decode it.
pub fn decode_pkcs8_pem(pem: &str) -> anyhow::Result<Vec<u8>> {
    let normalized = pem.replace("\\n", "\n");
    let b64: String = normalized
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("-----"))
        .collect::<Vec<_>>()
        .concat();
    anyhow::ensure!(!b64.is_empty(), "empty PEM key material");
    let compact: String = b64.chars().filter(|c| !c.is_ascii_whitespace()).collect();
    let der = STANDARD.decode(compact.as_bytes())?;
    anyhow::ensure!(!der.is_empty(), "decoded PKCS#8 key is empty");
    Ok(der)
}

#[derive(Deserialize)]
struct RawFcmServiceAccount {
    #[serde(default)]
    project_id: String,
    #[serde(default)]
    client_email: String,
    #[serde(default)]
    private_key: String,
    #[serde(default)]
    token_uri: String,
    #[serde(default)]
    endpoint_base: String,
}

#[derive(Clone)]
pub struct FcmConfig {
    project_id: String,
    client_email: String,
    token_uri: String,
    endpoint_base: String,
    key_pair: Arc<RsaKeyPair>,
    cache_key: [u8; 32],
}

impl FcmConfig {
    pub fn parse(raw_json: &str) -> anyhow::Result<Self> {
        let raw: RawFcmServiceAccount = serde_json::from_str(raw_json.trim())?;
        let project_id = raw.project_id.trim().to_string();
        let client_email = raw.client_email.trim().to_string();
        anyhow::ensure!(!project_id.is_empty(), "fcm project_id required");
        anyhow::ensure!(
            project_id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == ':'),
            "invalid fcm project_id"
        );
        anyhow::ensure!(
            !client_email.is_empty() && client_email.contains('@'),
            "valid fcm client_email required"
        );
        let token_uri = if raw.token_uri.trim().is_empty() {
            DEFAULT_FCM_TOKEN_URI.to_string()
        } else {
            raw.token_uri.trim().to_string()
        };
        let endpoint_base = if raw.endpoint_base.trim().is_empty() {
            DEFAULT_FCM_ENDPOINT_BASE.to_string()
        } else {
            raw.endpoint_base.trim().trim_end_matches('/').to_string()
        };
        anyhow::ensure!(
            allowed_google_endpoint(&token_uri, "oauth2.googleapis.com"),
            "disallowed fcm token_uri"
        );
        anyhow::ensure!(
            allowed_google_endpoint(&endpoint_base, "fcm.googleapis.com"),
            "disallowed fcm endpoint_base"
        );

        let der = decode_pkcs8_pem(&raw.private_key)?;
        let key_pair = RsaKeyPair::from_pkcs8(&der)
            .map_err(|_| anyhow::anyhow!("invalid RSA PKCS#8 private key in service account"))?;

        let mut hasher = Context::new(&SHA256);
        hasher.update(project_id.as_bytes());
        hasher.update(b"|");
        hasher.update(client_email.as_bytes());
        hasher.update(b"|");
        hasher.update(token_uri.as_bytes());
        hasher.update(b"|");
        hasher.update(endpoint_base.as_bytes());
        hasher.update(b"|");
        hasher.update(&der);
        let cache_key: [u8; 32] = hasher
            .finish()
            .as_ref()
            .try_into()
            .expect("SHA-256 output is 32 bytes");

        Ok(Self {
            project_id,
            client_email,
            token_uri,
            endpoint_base,
            key_pair: Arc::new(key_pair),
            cache_key,
        })
    }

    pub fn project_id(&self) -> &str {
        &self.project_id
    }

    pub fn endpoint_base(&self) -> &str {
        &self.endpoint_base
    }

    pub fn with_endpoints(mut self, token_uri: String, endpoint_base: String) -> Self {
        self.token_uri = token_uri;
        self.endpoint_base = endpoint_base.trim_end_matches('/').to_string();
        let mut hasher = Context::new(&SHA256);
        hasher.update(&self.cache_key);
        hasher.update(self.token_uri.as_bytes());
        hasher.update(b"|");
        hasher.update(self.endpoint_base.as_bytes());
        self.cache_key = hasher
            .finish()
            .as_ref()
            .try_into()
            .expect("SHA-256 output is 32 bytes");
        self
    }

    pub fn build_oauth_assertion(&self, now_secs: u64) -> anyhow::Result<String> {
        let header = json!({ "alg": "RS256", "typ": "JWT" });
        let claims = json!({
            "iss": self.client_email,
            "scope": FCM_SCOPE,
            "aud": self.token_uri,
            "iat": now_secs,
            "exp": now_secs + 3600,
        });
        let h = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&header)?);
        let c = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&claims)?);
        let signing_input = format!("{h}.{c}");
        let rng = SystemRandom::new();
        let mut sig = vec![0u8; self.key_pair.public().modulus_len()];
        self.key_pair
            .sign(&RSA_PKCS1_SHA256, &rng, signing_input.as_bytes(), &mut sig)
            .map_err(|_| anyhow::anyhow!("RSA signing failed"))?;
        Ok(format!("{signing_input}.{}", URL_SAFE_NO_PAD.encode(&sig)))
    }

    async fn invalidate_cached_token(&self) {
        let cache = FCM_TOKEN_CACHE.get_or_init(|| RwLock::new(HashMap::new()));
        let mut guard = cache.write().await;
        guard.remove(&self.cache_key);
    }

    pub(crate) async fn access_token(&self, client: &reqwest::Client) -> anyhow::Result<String> {
        let now_secs = unix_secs();
        let cache = FCM_TOKEN_CACHE.get_or_init(|| RwLock::new(HashMap::new()));
        {
            let guard = cache.read().await;
            if let Some(hit) = guard.get(&self.cache_key) {
                if hit.expires_at > now_secs + 60 {
                    return Ok(hit.token.clone());
                }
            }
        }

        anyhow::ensure!(
            allowed_google_endpoint(&self.token_uri, "oauth2.googleapis.com"),
            "disallowed fcm token_uri"
        );
        let (target_url, pinned_client) = if cfg!(test) || crate::util::is_dev_mode() {
            (self.token_uri.clone(), None)
        } else {
            let (u, c) =
                crate::notifications::ssrf::build_pinned_client_with_url(&self.token_uri, false)
                    .await
                    .ok_or_else(|| anyhow::anyhow!("blocked non-global FCM OAuth host"))?;
            (u, Some(c))
        };
        let active_client = pinned_client.as_ref().unwrap_or(client);
        let assertion = self.build_oauth_assertion(now_secs)?;
        let form_body = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("grant_type", "urn:ietf:params:oauth:grant-type:jwt-bearer")
            .append_pair("assertion", &assertion)
            .finish();
        let res = active_client
            .post(&target_url)
            .header("Content-Type", "application/x-www-form-urlencoded")
            .body(form_body)
            .send()
            .await?;
        let status = res.status().as_u16();
        let bytes = crate::util::read_response_bytes_bounded(res, MAX_PUSH_RESPONSE_BYTES).await?;
        anyhow::ensure!(
            (200..=299).contains(&status),
            "OAuth2 token exchange failed with HTTP {status}"
        );
        #[derive(Deserialize)]
        struct TokenResp {
            access_token: String,
            #[serde(default)]
            expires_in: u64,
        }
        let parsed: TokenResp = serde_json::from_slice(&bytes)?;
        anyhow::ensure!(!parsed.access_token.trim().is_empty(), "empty OAuth2 token");
        let ttl = parsed
            .expires_in
            .saturating_sub(300)
            .clamp(60, FCM_TOKEN_MAX_CACHE_SECS);
        let mut guard = cache.write().await;
        if guard.len() >= 16 {
            guard.clear();
        }
        guard.insert(
            self.cache_key,
            CachedToken {
                token: parsed.access_token.clone(),
                expires_at: now_secs + ttl,
            },
        );
        Ok(parsed.access_token)
    }
}

#[derive(Clone)]
pub struct ApnsConfig {
    key_id: String,
    team_id: String,
    bundle_id: String,
    use_sandbox: bool,
    endpoint_base: String,
    key_pair: Arc<EcdsaKeyPair>,
    cache_key: [u8; 32],
}

impl ApnsConfig {
    pub fn parse(
        key_p8: &str,
        key_id: &str,
        team_id: &str,
        bundle_id: &str,
        use_sandbox: bool,
    ) -> anyhow::Result<Self> {
        let key_id_t = key_id.trim().to_string();
        let team_id_t = team_id.trim().to_string();
        let bundle_id_t = bundle_id.trim().to_string();
        anyhow::ensure!(
            (6..=20).contains(&key_id_t.len())
                && key_id_t.chars().all(|c| c.is_ascii_alphanumeric()),
            "invalid APNs key_id"
        );
        anyhow::ensure!(
            (6..=20).contains(&team_id_t.len())
                && team_id_t.chars().all(|c| c.is_ascii_alphanumeric()),
            "invalid APNs team_id"
        );
        anyhow::ensure!(
            !bundle_id_t.is_empty()
                && bundle_id_t
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-'),
            "invalid APNs bundle_id"
        );

        let der = decode_pkcs8_pem(key_p8)?;
        let rng = SystemRandom::new();
        let key_pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &der, &rng)
            .map_err(|_| anyhow::anyhow!("invalid APNs P-256 PKCS#8 private key"))?;
        let endpoint_base = if use_sandbox {
            DEFAULT_APNS_SANDBOX_BASE.to_string()
        } else {
            DEFAULT_APNS_PROD_BASE.to_string()
        };

        let mut hasher = Context::new(&SHA256);
        hasher.update(key_id_t.as_bytes());
        hasher.update(b"|");
        hasher.update(team_id_t.as_bytes());
        hasher.update(b"|");
        hasher.update(bundle_id_t.as_bytes());
        hasher.update(b"|");
        hasher.update(&der);
        let cache_key: [u8; 32] = hasher
            .finish()
            .as_ref()
            .try_into()
            .expect("SHA-256 output is 32 bytes");

        Ok(Self {
            key_id: key_id_t,
            team_id: team_id_t,
            bundle_id: bundle_id_t,
            use_sandbox,
            endpoint_base,
            key_pair: Arc::new(key_pair),
            cache_key,
        })
    }

    pub fn key_id(&self) -> &str {
        &self.key_id
    }

    pub fn team_id(&self) -> &str {
        &self.team_id
    }

    pub fn bundle_id(&self) -> &str {
        &self.bundle_id
    }

    pub fn use_sandbox(&self) -> bool {
        self.use_sandbox
    }

    pub fn with_endpoint_base(mut self, base: String) -> Self {
        self.endpoint_base = base.trim_end_matches('/').to_string();
        self
    }

    pub fn build_provider_jwt(&self, now_secs: u64) -> anyhow::Result<String> {
        let header = json!({ "alg": "ES256", "kid": self.key_id });
        let claims = json!({ "iss": self.team_id, "iat": now_secs });
        let h = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&header)?);
        let c = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&claims)?);
        let signing_input = format!("{h}.{c}");
        let rng = SystemRandom::new();
        let sig = self
            .key_pair
            .sign(&rng, signing_input.as_bytes())
            .map_err(|_| anyhow::anyhow!("ES256 signing failed"))?;
        Ok(format!(
            "{signing_input}.{}",
            URL_SAFE_NO_PAD.encode(sig.as_ref())
        ))
    }

    pub(crate) async fn provider_jwt(&self) -> anyhow::Result<String> {
        let now_secs = unix_secs();
        let cache = APNS_JWT_CACHE.get_or_init(|| RwLock::new(HashMap::new()));
        {
            let guard = cache.read().await;
            if let Some(hit) = guard.get(&self.cache_key) {
                if hit.expires_at > now_secs + 60 {
                    return Ok(hit.token.clone());
                }
            }
        }
        let jwt = self.build_provider_jwt(now_secs)?;
        let mut guard = cache.write().await;
        if guard.len() >= 16 {
            guard.clear();
        }
        guard.insert(
            self.cache_key,
            CachedToken {
                token: jwt.clone(),
                expires_at: now_secs + APNS_JWT_CACHE_SECS,
            },
        );
        Ok(jwt)
    }
}

fn android_channel_for(category: &str, priority: &str) -> &'static str {
    if priority == "urgent" {
        "rides_urgent"
    } else if category == "chat" {
        "chat_messages"
    } else if category == "ride" {
        "rides_updates"
    } else {
        "community"
    }
}

fn parse_fcm_error_code(bytes: &[u8]) -> Option<String> {
    let val: Value = serde_json::from_slice(bytes).ok()?;
    if let Some(details) = val.pointer("/error/details").and_then(|v| v.as_array()) {
        for item in details {
            if let Some(code) = item.get("errorCode").and_then(|v| v.as_str()) {
                return Some(code.to_string());
            }
        }
    }
    val.pointer("/error/status")
        .and_then(|v| v.as_str())
        .map(ToString::to_string)
}

fn parse_retry_after(headers: &reqwest::header::HeaderMap) -> Option<u64> {
    headers
        .get("retry-after")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<u64>().ok())
        .filter(|secs| *secs > 0 && *secs <= 86_400)
}

pub async fn send_fcm(
    client: &reqwest::Client,
    cfg: &FcmConfig,
    device_token: &str,
    payload: &MobilePushPayload<'_>,
) -> PushOutcome {
    let url = format!(
        "{}/v1/projects/{}/messages:send",
        cfg.endpoint_base, cfg.project_id
    );
    let channel_id = android_channel_for(payload.category, payload.priority);
    let android_priority = if payload.priority == "urgent" {
        "HIGH"
    } else {
        "NORMAL"
    };
    let mut data_map = serde_json::Map::new();
    data_map.insert("link".to_string(), json!(payload.link));
    data_map.insert("category".to_string(), json!(payload.category));
    data_map.insert("priority".to_string(), json!(payload.priority));
    if !payload.tag.is_empty() {
        data_map.insert("tag".to_string(), json!(payload.tag));
    }
    if let Some(badge) = payload.badge_count {
        data_map.insert("badge".to_string(), json!(badge.to_string()));
    }

    let mut android_notif = json!({
        "channel_id": channel_id,
    });
    if !payload.tag.is_empty() {
        if let Some(obj) = android_notif.as_object_mut() {
            obj.insert("tag".to_string(), json!(payload.tag));
        }
    }

    let body = json!({
        "message": {
            "token": device_token,
            "notification": {
                "title": payload.title,
                "body": payload.body,
            },
            "data": Value::Object(data_map),
            "android": {
                "priority": android_priority,
                "notification": android_notif,
            }
        }
    });

    if !allowed_google_endpoint(&cfg.endpoint_base, "fcm.googleapis.com") {
        return PushOutcome::Failed("disallowed fcm endpoint_base".to_string());
    }
    let (target_url, pinned_client) = if cfg!(test) || crate::util::is_dev_mode() {
        (url.clone(), None)
    } else {
        match crate::notifications::ssrf::build_pinned_client_with_url(&url, false).await {
            Some((u, c)) => (u, Some(c)),
            None => return PushOutcome::Failed("blocked non-global FCM host".to_string()),
        }
    };
    let send_client = pinned_client.as_ref().unwrap_or(client);

    for attempt in 0..2 {
        let access = match cfg.access_token(client).await {
            Ok(tok) => tok,
            Err(e) => return PushOutcome::Retryable(format!("fcm oauth: {e}")),
        };
        let res = match send_client
            .post(&target_url)
            .bearer_auth(access)
            .json(&body)
            .send()
            .await
        {
            Ok(r) => r,
            Err(e) => return PushOutcome::Retryable(e.without_url().to_string()),
        };

        let status = res.status().as_u16();
        let retry_after = parse_retry_after(res.headers());
        let resp_bytes = crate::util::read_response_bytes_bounded(res, MAX_PUSH_RESPONSE_BYTES)
            .await
            .unwrap_or_default();

        if status == 401 && attempt == 0 {
            cfg.invalidate_cached_token().await;
            continue;
        }
        if (200..=299).contains(&status) {
            return PushOutcome::Delivered;
        }
        if status == 404 {
            return PushOutcome::Gone;
        }
        if status == 400 {
            if let Some(code) = parse_fcm_error_code(&resp_bytes) {
                if code == "UNREGISTERED" || code == "INVALID_ARGUMENT" {
                    return PushOutcome::Gone;
                }
            }
            return PushOutcome::Failed("FCM HTTP 400".to_string());
        }
        if status == 429 {
            return PushOutcome::RateLimited(retry_after);
        }
        if status >= 500 || status == 408 {
            return PushOutcome::Retryable(format!("FCM HTTP {status}"));
        }
        return PushOutcome::Failed(format!("FCM HTTP {status}"));
    }

    PushOutcome::Retryable("FCM HTTP 401".to_string())
}

fn parse_ride_id_from_link(link: &str) -> Option<i64> {
    let trimmed = link.trim().split(['?', '#']).next().unwrap_or_default();
    let rest = trimmed.strip_prefix("/rides/")?;
    rest.split('/').next()?.parse::<i64>().ok()
}

pub async fn send_apns(
    client: &reqwest::Client,
    cfg: &ApnsConfig,
    device_token: &str,
    payload: &MobilePushPayload<'_>,
) -> PushOutcome {
    let jwt = match cfg.provider_jwt().await {
        Ok(tok) => tok,
        Err(e) => return PushOutcome::Failed(format!("apns jwt: {e}")),
    };
    let clean_token = device_token.trim();
    if clean_token.is_empty() || clean_token.contains('/') || clean_token.contains('?') {
        return PushOutcome::Gone;
    }
    let url = format!("{}/3/device/{clean_token}", cfg.endpoint_base);
    let priority_hdr = if payload.priority == "urgent" {
        "10"
    } else {
        "5"
    };
    let interruption_level = if payload.priority == "urgent" {
        "time-sensitive"
    } else {
        "active"
    };
    let apns_category = if payload.category == "chat" {
        Some("GR_TRIP_CHAT")
    } else if payload.category == "ride" {
        Some("GR_RIDE_UPDATE")
    } else {
        None
    };

    let mut aps = json!({
        "alert": {
            "title": payload.title,
            "body": payload.body,
        },
        "sound": "default",
        "thread-id": payload.category,
        "interruption-level": interruption_level,
    });
    if let Some(cat) = apns_category {
        if let Some(obj) = aps.as_object_mut() {
            obj.insert("category".to_string(), json!(cat));
        }
    }
    if let Some(badge) = payload.badge_count {
        if let Some(obj) = aps.as_object_mut() {
            obj.insert("badge".to_string(), json!(badge.max(0)));
        }
    }

    let mut body = json!({
        "aps": aps,
        "link": payload.link,
        "category": payload.category,
        "priority": payload.priority,
        "tag": payload.tag,
    });
    if let Some(ride_id) = parse_ride_id_from_link(payload.link) {
        if let Some(obj) = body.as_object_mut() {
            obj.insert("rideId".to_string(), json!(ride_id));
        }
    }

    let mut req = client
        .post(&url)
        .bearer_auth(jwt)
        .header("apns-topic", &cfg.bundle_id)
        .header("apns-push-type", "alert")
        .header("apns-priority", priority_hdr);
    if !payload.tag.is_empty() && payload.tag.len() <= 64 {
        req = req.header("apns-collapse-id", payload.tag);
    }

    let res = match req.json(&body).send().await {
        Ok(r) => r,
        Err(e) => return PushOutcome::Retryable(e.without_url().to_string()),
    };
    let status = res.status().as_u16();
    let retry_after = parse_retry_after(res.headers());
    let resp_bytes = crate::util::read_response_bytes_bounded(res, MAX_PUSH_RESPONSE_BYTES)
        .await
        .unwrap_or_default();

    if (200..=299).contains(&status) {
        return PushOutcome::Delivered;
    }
    if status == 410 {
        return PushOutcome::Gone;
    }
    if status == 400 {
        let reason = serde_json::from_slice::<Value>(&resp_bytes)
            .ok()
            .and_then(|v| {
                v.get("reason")
                    .and_then(|r| r.as_str())
                    .map(ToString::to_string)
            })
            .unwrap_or_default();
        if reason == "BadDeviceToken"
            || reason == "Unregistered"
            || reason == "DeviceTokenNotForTopic"
        {
            return PushOutcome::Gone;
        }
        return PushOutcome::Failed(if reason.is_empty() {
            "APNs HTTP 400".to_string()
        } else {
            format!("APNs {reason}")
        });
    }
    if status == 429 {
        return PushOutcome::RateLimited(retry_after);
    }
    if status >= 500 || status == 408 {
        return PushOutcome::Retryable(format!("APNs HTTP {status}"));
    }
    PushOutcome::Failed(format!("APNs HTTP {status}"))
}

#[cfg(test)]
mod tests {
    use super::validate_fcm_endpoint_for_test;

    #[test]
    fn google_fcm_endpoint_allowlist_blocks_arbitrary_hosts() {
        assert!(validate_fcm_endpoint_for_test(
            "https://oauth2.googleapis.com/token",
            "oauth2.googleapis.com"
        ));
        assert!(validate_fcm_endpoint_for_test(
            "https://fcm.googleapis.com",
            "fcm.googleapis.com"
        ));
        for bad in [
            "https://evil.example.com/token",
            "https://oauth2.googleapis.com.evil.com/token",
            "https://user:pass@oauth2.googleapis.com/token",
            "https://oauth2.googleapis.com:8443/token",
        ] {
            assert!(
                !validate_fcm_endpoint_for_test(bad, "oauth2.googleapis.com"),
                "must reject {bad}"
            );
        }
    }
}
