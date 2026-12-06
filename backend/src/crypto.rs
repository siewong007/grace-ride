//! Envelope encryption (`AES-256-GCM`) for sensitive database secret values
//! (`users.totp_secret` and secret rows in `app_secrets`).
//!
//! Supports key rotation via `SECRETS_ENCRYPTION_KEYS="kid1:<key1>,kid2:<key2>"`
//! (first key encrypts as `"enc:v2:<kid>:" || base64(nonce_12 || ciphertext_with_tag)`
//! bound via GCM AAD `"{context}\0{kid}"`), while decrypting `enc:v2:` with any
//! matching key ID, legacy `"enc:v1:"` rows with `SECRETS_ENCRYPTION_KEY` (or the
//! primary keyring key), and legacy plaintext rows until rotated.

use std::{collections::HashMap, sync::OnceLock};

use base64::Engine as _;
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM};
use ring::rand::{SecureRandom, SystemRandom};

const PREFIX_V1: &str = "enc:v1:";
const PREFIX_V2: &str = "enc:v2:";
const NONCE_LEN: usize = 12;

#[derive(Clone, Debug)]
pub struct Keyring {
    primary_kid: String,
    keys: HashMap<String, [u8; 32]>,
    order: Vec<String>,
}

impl Keyring {
    pub fn parse_multi(raw: &str) -> anyhow::Result<Self> {
        let mut keys = HashMap::new();
        let mut order = Vec::new();
        for entry in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            let (kid_raw, key_raw) = entry.split_once(':').ok_or_else(|| {
                anyhow::anyhow!("SECRETS_ENCRYPTION_KEYS entries must be <kid>:<key>")
            })?;
            let kid = kid_raw.trim();
            if kid.is_empty()
                || kid.len() > 32
                || !kid
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            {
                anyhow::bail!("invalid key ID in SECRETS_ENCRYPTION_KEYS: {kid}");
            }
            if keys.contains_key(kid) {
                anyhow::bail!("duplicate key ID in SECRETS_ENCRYPTION_KEYS: {kid}");
            }
            let key = parse_key_material(key_raw)?;
            keys.insert(kid.to_string(), key);
            order.push(kid.to_string());
        }
        let primary_kid = order
            .first()
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("SECRETS_ENCRYPTION_KEYS must not be empty"))?;
        Ok(Self {
            primary_kid,
            keys,
            order,
        })
    }

    pub fn from_single(kid: impl Into<String>, key: [u8; 32]) -> Self {
        let kid = kid.into();
        let mut keys = HashMap::new();
        keys.insert(kid.clone(), key);
        Self {
            order: vec![kid.clone()],
            primary_kid: kid,
            keys,
        }
    }

    pub fn primary_kid(&self) -> &str {
        &self.primary_kid
    }

    pub fn primary_key(&self) -> &[u8; 32] {
        &self.keys[&self.primary_kid]
    }

    pub fn get(&self, kid: &str) -> Option<&[u8; 32]> {
        self.keys.get(kid)
    }

    pub fn encrypt(&self, context: &str, plaintext: &str) -> anyhow::Result<String> {
        encrypt_with_kid(self.primary_key(), &self.primary_kid, context, plaintext)
    }

    pub fn decrypt(
        &self,
        context: &str,
        stored: &str,
        legacy_v1_key: Option<&[u8; 32]>,
    ) -> anyhow::Result<String> {
        if let Some(rest) = stored.strip_prefix(PREFIX_V2) {
            let (kid, encoded) = rest
                .split_once(':')
                .ok_or_else(|| anyhow::anyhow!("Malformed enc:v2 secret header"))?;
            let key_bytes = self
                .keys
                .get(kid)
                .ok_or_else(|| anyhow::anyhow!("Unknown secret encryption key ID: {kid}"))?;
            let aad = format!("{context}\0{kid}");
            return decrypt_gcm_b64(key_bytes, &aad, encoded);
        }
        if stored.starts_with(PREFIX_V1) {
            if let Some(k) = legacy_v1_key {
                if let Ok(plain) = decrypt_with_key(Some(k), context, stored) {
                    return Ok(plain);
                }
            }
            for kid in &self.order {
                if let Ok(plain) = decrypt_with_key(self.keys.get(kid), context, stored) {
                    return Ok(plain);
                }
            }
            anyhow::bail!("Secret decryption authentication failed for enc:v1 payload");
        }
        Ok(stored.to_string())
    }
}

/// Parse a 32-byte encryption key from 64 hex chars or standard/URL base64.
pub fn parse_key_material(raw: &str) -> anyhow::Result<[u8; 32]> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        anyhow::bail!("SECRETS_ENCRYPTION_KEY must not be empty");
    }
    if trimmed.len() == 64 && trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        let bytes = hex::decode(trimmed)?;
        let arr: [u8; 32] = bytes
            .try_into()
            .map_err(|_| anyhow::anyhow!("SECRETS_ENCRYPTION_KEY hex length mismatch"))?;
        return Ok(arr);
    }
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(trimmed)
        .or_else(|_| base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(trimmed))
        .map_err(|_| {
            anyhow::anyhow!("SECRETS_ENCRYPTION_KEY must be 64 hex chars or 32-byte base64")
        })?;
    let arr: [u8; 32] = decoded
        .try_into()
        .map_err(|_| anyhow::anyhow!("SECRETS_ENCRYPTION_KEY must decode to exactly 32 bytes"))?;
    Ok(arr)
}

#[derive(Clone, Debug)]
struct ConfiguredCrypto {
    keyring: Option<Keyring>,
    legacy_v1: Option<[u8; 32]>,
}

fn load_configured_crypto_uncached() -> anyhow::Result<ConfiguredCrypto> {
    let legacy_v1 = match std::env::var("SECRETS_ENCRYPTION_KEY") {
        Ok(raw) if !raw.trim().is_empty() => Some(parse_key_material(&raw)?),
        _ => None,
    };
    let keyring = match std::env::var("SECRETS_ENCRYPTION_KEYS") {
        Ok(raw) if !raw.trim().is_empty() => Some(Keyring::parse_multi(&raw)?),
        _ => legacy_v1.map(|k| Keyring::from_single("v1", k)),
    };
    Ok(ConfiguredCrypto { keyring, legacy_v1 })
}

static CONFIGURED_CRYPTO: OnceLock<ConfiguredCrypto> = OnceLock::new();

fn configured_crypto() -> anyhow::Result<ConfiguredCrypto> {
    if cfg!(test) {
        return load_configured_crypto_uncached();
    }
    if let Some(cached) = CONFIGURED_CRYPTO.get() {
        return Ok(cached.clone());
    }
    let loaded = load_configured_crypto_uncached()?;
    let _ = CONFIGURED_CRYPTO.set(loaded.clone());
    Ok(loaded)
}

pub fn load_configured_key() -> anyhow::Result<Option<[u8; 32]>> {
    let cfg = configured_crypto()?;
    Ok(cfg
        .keyring
        .as_ref()
        .map(|k| *k.primary_key())
        .or(cfg.legacy_v1))
}

pub fn validate_configured_key() -> anyhow::Result<()> {
    let _ = configured_crypto()?;
    Ok(())
}

fn seal_gcm_b64(key_bytes: &[u8; 32], aad: &str, plaintext: &str) -> anyhow::Result<String> {
    let mut nonce_bytes = [0u8; NONCE_LEN];
    SystemRandom::new()
        .fill(&mut nonce_bytes)
        .map_err(|_| anyhow::anyhow!("CSPRNG failed"))?;
    let unbound = UnboundKey::new(&AES_256_GCM, key_bytes)
        .map_err(|_| anyhow::anyhow!("Invalid AES-256-GCM key"))?;
    let key = LessSafeKey::new(unbound);
    let mut in_out = plaintext.as_bytes().to_vec();
    key.seal_in_place_append_tag(
        Nonce::assume_unique_for_key(nonce_bytes),
        Aad::from(aad.as_bytes()),
        &mut in_out,
    )
    .map_err(|_| anyhow::anyhow!("Secret encryption failed"))?;
    let mut combined = Vec::with_capacity(NONCE_LEN + in_out.len());
    combined.extend_from_slice(&nonce_bytes);
    combined.extend_from_slice(&in_out);
    Ok(base64::engine::general_purpose::STANDARD.encode(combined))
}

fn decrypt_gcm_b64(key_bytes: &[u8; 32], aad: &str, encoded: &str) -> anyhow::Result<String> {
    let mut buf = base64::engine::general_purpose::STANDARD
        .decode(encoded.trim())
        .map_err(|_| anyhow::anyhow!("Invalid encrypted secret encoding"))?;
    if buf.len() < NONCE_LEN + AES_256_GCM.tag_len() {
        anyhow::bail!("Truncated encrypted secret payload");
    }
    let nonce_bytes: [u8; NONCE_LEN] = buf[..NONCE_LEN]
        .try_into()
        .map_err(|_| anyhow::anyhow!("Invalid secret nonce"))?;
    let unbound = UnboundKey::new(&AES_256_GCM, key_bytes)
        .map_err(|_| anyhow::anyhow!("Invalid AES-256-GCM key"))?;
    let key = LessSafeKey::new(unbound);
    let plain = key
        .open_in_place(
            Nonce::assume_unique_for_key(nonce_bytes),
            Aad::from(aad.as_bytes()),
            &mut buf[NONCE_LEN..],
        )
        .map_err(|_| anyhow::anyhow!("Secret decryption authentication failed"))?;
    Ok(String::from_utf8(plain.to_vec())?)
}

pub fn encrypt_with_key(
    key_bytes: &[u8; 32],
    context: &str,
    plaintext: &str,
) -> anyhow::Result<String> {
    if plaintext.is_empty() {
        return Ok(String::new());
    }
    Ok(format!(
        "{PREFIX_V1}{}",
        seal_gcm_b64(key_bytes, context, plaintext)?
    ))
}

pub fn encrypt_with_kid(
    key_bytes: &[u8; 32],
    kid: &str,
    context: &str,
    plaintext: &str,
) -> anyhow::Result<String> {
    if plaintext.is_empty() {
        return Ok(String::new());
    }
    let aad = format!("{context}\0{kid}");
    Ok(format!(
        "{PREFIX_V2}{kid}:{}",
        seal_gcm_b64(key_bytes, &aad, plaintext)?
    ))
}

pub fn decrypt_with_key(
    key_bytes: Option<&[u8; 32]>,
    context: &str,
    stored: &str,
) -> anyhow::Result<String> {
    let Some(encoded) = stored.strip_prefix(PREFIX_V1) else {
        return Ok(stored.to_string());
    };
    let key_bytes = key_bytes.ok_or_else(|| {
        anyhow::anyhow!("Encrypted secret encountered but SECRETS_ENCRYPTION_KEY is not configured")
    })?;
    decrypt_gcm_b64(key_bytes, context, encoded)
}

pub fn encrypt_secret(context: &str, plaintext: &str) -> anyhow::Result<String> {
    let cfg = configured_crypto()?;
    let Some(ref kr) = cfg.keyring else {
        return Ok(plaintext.to_string());
    };
    if std::env::var("SECRETS_ENCRYPTION_KEYS")
        .ok()
        .is_some_and(|v| !v.trim().is_empty())
    {
        kr.encrypt(context, plaintext)
    } else {
        encrypt_with_key(kr.primary_key(), context, plaintext)
    }
}

pub fn decrypt_secret(context: &str, stored: &str) -> anyhow::Result<String> {
    if !is_encrypted(stored) {
        return Ok(stored.to_string());
    }
    let cfg = configured_crypto()?;
    let Some(ref kr) = cfg.keyring else {
        anyhow::bail!(
            "Encrypted secret encountered but SECRETS_ENCRYPTION_KEY(S) is not configured"
        );
    };
    kr.decrypt(context, stored, cfg.legacy_v1.as_ref())
}

pub fn is_encrypted(stored: &str) -> bool {
    stored.starts_with(PREFIX_V1) || stored.starts_with(PREFIX_V2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_context_binding() {
        let key =
            parse_key_material("000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f")
                .unwrap();
        let enc = encrypt_with_key(&key, "totp_secret:42", "JBSWY3DPEHPK3PXP").unwrap();
        assert!(enc.starts_with("enc:v1:"));
        assert!(!enc.contains("JBSWY3DPEHPK3PXP"));

        let dec = decrypt_with_key(Some(&key), "totp_secret:42", &enc).unwrap();
        assert_eq!(dec, "JBSWY3DPEHPK3PXP");

        // Wrong context AAD must fail authentication.
        assert!(decrypt_with_key(Some(&key), "totp_secret:99", &enc).is_err());

        // Legacy plaintext rows remain readable during migration.
        assert_eq!(
            decrypt_with_key(Some(&key), "totp_secret:42", "LEGACYBASE32").unwrap(),
            "LEGACYBASE32"
        );
    }

    #[test]
    fn keyring_v2_rotation_and_v1_fallback() {
        let k1_hex = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";
        let k2_hex = "ff0102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";
        let k1 = parse_key_material(k1_hex).unwrap();

        let kr_initial = Keyring::parse_multi(&format!("k1:{k1_hex}")).unwrap();
        let enc_v2_k1 = kr_initial
            .encrypt("app_secret:vapid", "secret-val")
            .unwrap();
        assert!(enc_v2_k1.starts_with("enc:v2:k1:"));
        assert!(is_encrypted(&enc_v2_k1));

        // Legacy enc:v1 ciphertext encrypted with k1.
        let enc_v1_k1 = encrypt_with_key(&k1, "app_secret:vapid", "legacy-val").unwrap();

        // Rotate primary key to k2 while keeping k1 in the keyring.
        let kr_rotated = Keyring::parse_multi(&format!("k2:{k2_hex},k1:{k1_hex}")).unwrap();
        let enc_v2_k2 = kr_rotated.encrypt("app_secret:vapid", "new-val").unwrap();
        assert!(enc_v2_k2.starts_with("enc:v2:k2:"));

        // All formats decrypt cleanly under rotated keyring.
        assert_eq!(
            kr_rotated
                .decrypt("app_secret:vapid", &enc_v2_k2, None)
                .unwrap(),
            "new-val"
        );
        assert_eq!(
            kr_rotated
                .decrypt("app_secret:vapid", &enc_v2_k1, None)
                .unwrap(),
            "secret-val"
        );
        assert_eq!(
            kr_rotated
                .decrypt("app_secret:vapid", &enc_v1_k1, Some(&k1))
                .unwrap(),
            "legacy-val"
        );
        assert_eq!(
            kr_rotated
                .decrypt("app_secret:vapid", &enc_v1_k1, None)
                .unwrap(),
            "legacy-val"
        );

        // Tampering the key ID breaks AAD binding even if replaced with another valid kid.
        let tampered = enc_v2_k1.replacen("enc:v2:k1:", "enc:v2:k2:", 1);
        assert!(kr_rotated
            .decrypt("app_secret:vapid", &tampered, None)
            .is_err());
    }
}
