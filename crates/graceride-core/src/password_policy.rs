//! NIST SP 800-63B-4 §3.1.1.2 memorized-secret (password) policy & Unicode NFC normalization.
//!
//! Key rules enforced here:
//! - Minimum length: 15 Unicode scalar values (satisfies NIST SP 800-63B-4 floor).
//! - Maximum length: 1024 UTF-8 bytes (exceeds >= 64 char requirement; never truncates).
//! - Unicode Normalization Form C (NFC) when `unicode-nfc` feature is enabled (backend),
//!   or pre-normalized by caller via JS `String.prototype.normalize('NFC')` in WASM builds.
//! - Spaces, printable ASCII, and Unicode allowed; NO composition rules.

use serde::{Deserialize, Serialize};

#[cfg(feature = "unicode-nfc")]
use unicode_normalization::UnicodeNormalization;

/// Minimum length for newly created/reset passwords (NIST SP 800-63B-4 §3.1.1.2).
pub const MIN_PASSWORD_CHARS: usize = 15;

/// Maximum length in bytes accepted for passwords (exceeds NIST >= 64 char requirement).
pub const MAX_PASSWORD_BYTES: usize = 1024;

/// Context values compared against candidate passwords to block user/service-derived secrets.
#[derive(Debug, Clone, Copy, Default)]
pub struct PasswordContext<'a> {
    pub email: &'a str,
    pub name: &'a str,
    pub phone: &'a str,
}

/// Specific compromise category surfaced to client hints while server maps all to `PasswordCompromised`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompromiseReason {
    Breached,
    Repeated,
    Sequential,
    Context,
    UserInfo,
}

/// Validation failure returned by `validate_new_password`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PasswordPolicyError {
    TooShort,
    TooLong,
    Compromised(CompromiseReason),
}

/// Apply Unicode Normalization Form C (NFC) when the `unicode-nfc` feature is enabled.
/// Browser WASM builds skip embedding ~30 KB of Unicode tables by normalizing via `String.normalize('NFC')` in JS.
pub fn normalize_nfc(raw: &str) -> String {
    #[cfg(feature = "unicode-nfc")]
    {
        raw.nfc().collect()
    }
    #[cfg(not(feature = "unicode-nfc"))]
    {
        raw.to_string()
    }
}

/// Curated blocklist of common/breached passwords and passphrases (lowercase & collapsed forms).
const COMMON_BREACHED_PASSWORDS: &[&str] = &[
    "123456789012345",
    "1234567890123456",
    "12345678901234567",
    "123456789012345678",
    "12345678901234567890",
    "012345678901234",
    "0123456789012345",
    "987654321098765",
    "9876543210987654",
    "111111111111111",
    "000000000000000",
    "password1234567",
    "password12345678",
    "password123456789",
    "password1234567890",
    "password!@#$%^&*",
    "p@ssw0rd1234567",
    "passw0rd1234567",
    "passphrase12345",
    "passphrase123456",
    "correcthorsebatterystaple",
    "correct horse battery staple",
    "tr0ub4dor&312345",
    "qwertyuiopasdfg",
    "qwertyuiopasdfgh",
    "qwertyuiopasdfghj",
    "qwertyuiopasdfghjkl",
    "qwertyuiop12345",
    "qwertyuiop123456",
    "qwerty123456789",
    "qwerty1234567890",
    "qazwsxedcrfvtgb",
    "qazwsxedcrfvtgbyhn",
    "zaq12wsxcde34rfv",
    "letmein12345678",
    "letmein123456789",
    "welcome12345678",
    "welcome123456789",
    "welcome2thechurch",
    "iloveyou1234567",
    "iloveyou12345678",
    "administrator12",
    "administrator123",
    "administrator1234",
    "admin1234567890",
    "changeme1234567",
    "changeme12345678",
    "trustno11234567",
    "trustno112345678",
    "superman1234567",
    "spiderman123456",
    "batman123456789",
    "sunshine1234567",
    "princess1234567",
    "football1234567",
    "baseball1234567",
    "basketball12345",
    "dragon123456789",
    "monkey123456789",
    "shadow123456789",
    "master123456789",
    "michael12345678",
    "jennifer1234567",
    "daniel123456789",
    "ashley123456789",
    "mustang12345678",
    "charlie12345678",
    "chocolate123456",
    "strawberry12345",
    "butterflies1234",
    "starwars1234567",
    "harrypotter1234",
    "jesuslovesme123",
    "jesuslovesyou12",
    "jesusisgood1234",
    "jesusischrist12",
    "godisgood123456",
    "godblessyou1234",
    "hallelujah12345",
    "hallelujah123456",
    "churchmember123",
    "churchmember1234",
    "christianity123",
    "praisethelord12",
    "amazinggrace123",
    "amazinggrace1234",
    "abcdefghijklmno",
    "abcdefghijklmnop",
    "abcdefghijklmnopqrstuvwxyz",
    "zyxwvutsrqponml",
    "aaabbbcccdddeee",
    "abc123abc123abc",
    "1qaz2wsx3edc4rfv",
    "1q2w3e4r5t6y7u8i",
    "123qweasdzxc123",
    "1234qwerasdfzxcv",
    "testpassword123",
    "testpassword1234",
    "secretpassword1",
    "secretpassword12",
    "mypassword12345",
    "mypassword123456",
    "defaultpassword",
    "nopassword12345",
    "forgotpassword1",
    "resetpassword12",
    "temp1234temp1234",
    "temporary123456",
    "confidential123",
    "iloveyouforever",
    "loveispatient12",
    "fellowship12345",
    "sundayservice12",
    "petalingjaya123",
    "kualalumpur1234",
    "malaysia1234567",
    "malaysia12345678",
];

/// Short common base words whose pure repetitions are blocked.
const COMMON_REPEAT_WORDS: &[&str] = &[
    "password",
    "passw0rd",
    "123456",
    "12345678",
    "123456789",
    "qwerty",
    "admin",
    "welcome",
    "abc123",
    "letmein",
    "iloveyou",
    "changeme",
    "grace",
    "church",
];

/// Fixed service & organization identifiers that must not appear in passwords.
const CONTEXT_SERVICE_TERMS: &[&str] = &[
    "graceride",
    "grace ride",
    "pjstatecmc",
    "pj state",
    "恩典同行",
    "八打灵神恩堂",
];

const QWERTY_POS: [u8; 128] = {
    let mut table = [u8::MAX; 128];
    let stream = b"qwertyuiopasdfghjklzxcvbnm";
    let mut i = 0;
    while i < stream.len() {
        table[stream[i] as usize] = i as u8;
        i += 1;
    }
    table
};

fn equals_collapsed_ascii_alnum(raw: &str, collapsed: &str) -> bool {
    let mut cb = collapsed.bytes();
    for b in raw.bytes() {
        if b.is_ascii_alphanumeric() && cb.next() != Some(b.to_ascii_lowercase()) {
            return false;
        }
    }
    cb.next().is_none()
}

fn collapse_ascii_alnum(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn is_repeated_base_word(collapsed: &str) -> bool {
    if collapsed.is_empty() {
        return false;
    }
    COMMON_REPEAT_WORDS.iter().any(|word| {
        if !collapsed.starts_with(word) || collapsed.len() < word.len() {
            return false;
        }
        let mut rest = collapsed;
        while let Some(next) = rest.strip_prefix(word) {
            rest = next;
        }
        rest.is_empty() || rest.bytes().all(|b| b.is_ascii_digit())
    })
}

fn is_cyclic_repeat(chars: &[char]) -> bool {
    for period in 1..=5 {
        if chars.len() > period
            && chars
                .iter()
                .enumerate()
                .all(|(i, &c)| c == chars[i % period])
        {
            return true;
        }
    }
    false
}

fn is_mostly_sequential(chars: &[char]) -> bool {
    if chars.len() < 8 {
        return false;
    }
    let mut seq_steps = 0usize;
    let total_steps = chars.len() - 1;
    let mut prev = chars[0].to_ascii_lowercase();
    for &raw_cur in &chars[1..] {
        let cur = raw_cur.to_ascii_lowercase();
        let a = prev as u32;
        let b = cur as u32;
        if b == a + 1 || a == b + 1 {
            seq_steps += 1;
        } else if (a as usize) < 128 && (b as usize) < 128 {
            let ia = QWERTY_POS[a as usize];
            let ib = QWERTY_POS[b as usize];
            if ia != u8::MAX && ib != u8::MAX && ia.abs_diff(ib) == 1 {
                seq_steps += 1;
            }
        }
        prev = cur;
    }
    seq_steps * 4 >= total_steps * 3
}

fn contains_service_term(lower: &str, collapsed: &str) -> bool {
    CONTEXT_SERVICE_TERMS.iter().any(|term| {
        if lower.contains(term) {
            return true;
        }
        let mut buf = [0u8; 32];
        let mut len = 0usize;
        for b in term.bytes() {
            if b.is_ascii_alphanumeric() && len < buf.len() {
                buf[len] = b.to_ascii_lowercase();
                len += 1;
            }
        }
        len > 0
            && std::str::from_utf8(&buf[..len])
                .ok()
                .is_some_and(|t| collapsed.contains(t))
    })
}

fn contains_user_info(
    lower: &str,
    collapsed: &str,
    digits_only: &str,
    ctx: &PasswordContext<'_>,
) -> bool {
    let email_lower = normalize_nfc(ctx.email).trim().to_ascii_lowercase();
    if email_lower.chars().count() >= 4 {
        let email_collapsed = collapse_ascii_alnum(&email_lower);
        if lower.contains(&email_lower)
            || (email_collapsed.len() >= 4 && collapsed.contains(&email_collapsed))
        {
            return true;
        }
        if let Some((local, _)) = email_lower.split_once('@') {
            if local.chars().count() >= 4 {
                let local_collapsed = collapse_ascii_alnum(local);
                if lower.contains(local)
                    || (local_collapsed.len() >= 4 && collapsed.contains(&local_collapsed))
                {
                    return true;
                }
            }
        }
    }

    let name_lower = normalize_nfc(ctx.name).trim().to_ascii_lowercase();
    if name_lower.chars().count() >= 4 {
        let name_collapsed = collapse_ascii_alnum(&name_lower);
        if lower.contains(&name_lower)
            || (name_collapsed.len() >= 4 && collapsed.contains(&name_collapsed))
        {
            return true;
        }
    }

    let phone_digits: String = ctx.phone.chars().filter(|c| c.is_ascii_digit()).collect();
    phone_digits.len() >= 7 && digits_only.contains(&phone_digits)
}

/// Validate a newly chosen or reset password per NIST SP 800-63B-4 §3.1.1.2,
/// returning the normalized password on success.
pub fn validate_new_password(
    raw: &str,
    ctx: &PasswordContext<'_>,
) -> Result<String, PasswordPolicyError> {
    let normalized = normalize_nfc(raw);
    let chars: Vec<char> = normalized.chars().collect();
    if chars.len() < MIN_PASSWORD_CHARS {
        return Err(PasswordPolicyError::TooShort);
    }
    if normalized.len() > MAX_PASSWORD_BYTES {
        return Err(PasswordPolicyError::TooLong);
    }

    let lower = normalized.trim().to_ascii_lowercase();
    let collapsed = collapse_ascii_alnum(&normalized);
    let digits_only: String = normalized.chars().filter(|c| c.is_ascii_digit()).collect();

    if COMMON_BREACHED_PASSWORDS.iter().any(|&b| {
        lower == b || (!collapsed.is_empty() && equals_collapsed_ascii_alnum(b, &collapsed))
    }) {
        return Err(PasswordPolicyError::Compromised(CompromiseReason::Breached));
    }

    if contains_service_term(&lower, &collapsed) {
        return Err(PasswordPolicyError::Compromised(CompromiseReason::Context));
    }

    if contains_user_info(&lower, &collapsed, &digits_only, ctx) {
        return Err(PasswordPolicyError::Compromised(CompromiseReason::UserInfo));
    }

    let mut uniq = ['\0'; 4];
    let mut uniq_len = 0usize;
    for &ch in &chars {
        if !uniq[..uniq_len].contains(&ch) {
            uniq[uniq_len] = ch;
            uniq_len += 1;
            if uniq_len == 4 {
                break;
            }
        }
    }
    if uniq_len < 4 || is_cyclic_repeat(&chars) {
        return Err(PasswordPolicyError::Compromised(CompromiseReason::Repeated));
    }

    if is_mostly_sequential(&chars) {
        return Err(PasswordPolicyError::Compromised(
            CompromiseReason::Sequential,
        ));
    }

    if is_repeated_base_word(&collapsed) {
        return Err(PasswordPolicyError::Compromised(CompromiseReason::Repeated));
    }

    Ok(normalized)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_ctx() -> PasswordContext<'static> {
        PasswordContext {
            email: "alice.tan@example.org",
            name: "Alice Tan",
            phone: "012-345 6789",
        }
    }

    #[test]
    fn rejects_under_15_chars_and_over_1024_bytes() {
        let ctx = sample_ctx();
        assert_eq!(
            validate_new_password("fourteen chars", &ctx),
            Err(PasswordPolicyError::TooShort)
        );
        assert_eq!(
            validate_new_password("a".repeat(1025).as_str(), &ctx),
            Err(PasswordPolicyError::TooLong)
        );
    }

    #[test]
    fn allows_passphrases_with_spaces_lowercase_only_and_unicode() {
        let ctx = sample_ctx();
        assert!(validate_new_password("morning cedar lantern walk", &ctx).is_ok());
        assert!(validate_new_password("清晨散步喝茶看书真舒畅十五个字", &ctx).is_ok());
        assert!(validate_new_password("CedarRiverLantern2027!", &ctx).is_ok());
        assert!(validate_new_password("AnotherPassword2026!", &ctx).is_ok());
    }

    #[cfg(feature = "unicode-nfc")]
    #[test]
    fn normalizes_unicode_to_nfc() {
        let ctx = sample_ctx();
        let nfd = "cafe\u{0301} au lait riverwalk";
        let nfc = "caf\u{00e9} au lait riverwalk";
        assert_eq!(normalize_nfc(nfd), nfc);
        assert_eq!(
            validate_new_password(nfd, &ctx).unwrap(),
            validate_new_password(nfc, &ctx).unwrap()
        );
    }

    #[test]
    fn rejects_breached_and_repeated_passwords() {
        let ctx = sample_ctx();
        for bad_pw in [
            "password1234567",
            "correcthorsebatterystaple",
            "Correct Horse Battery Staple",
            "123456789012345",
            "qwerty123456789",
            "welcome12345678",
        ] {
            assert_eq!(
                validate_new_password(bad_pw, &ctx),
                Err(PasswordPolicyError::Compromised(CompromiseReason::Breached)),
                "expected {bad_pw} to be rejected as breached"
            );
        }
        assert_eq!(
            validate_new_password("passwordpassword", &ctx),
            Err(PasswordPolicyError::Compromised(CompromiseReason::Repeated))
        );
    }

    #[test]
    fn rejects_context_specific_terms() {
        let ctx = sample_ctx();
        for bad_pw in [
            "GraceRideIsGreat!",
            "my pjstatecmc pass",
            "恩典同行欢迎大家一起来参加聚会",
        ] {
            assert_eq!(
                validate_new_password(bad_pw, &ctx),
                Err(PasswordPolicyError::Compromised(CompromiseReason::Context)),
                "expected context password {bad_pw} to be rejected"
            );
        }
        for bad_pw in [
            "alice.tan@example.org!",
            "alice.tan secret 99",
            "hello Alice Tan 2026",
            "my number 0123456789!",
        ] {
            assert_eq!(
                validate_new_password(bad_pw, &ctx),
                Err(PasswordPolicyError::Compromised(CompromiseReason::UserInfo)),
                "expected user-info password {bad_pw} to be rejected"
            );
        }
    }

    #[test]
    fn rejects_repetitive_and_sequential_patterns() {
        let ctx = sample_ctx();
        for bad_pw in ["aaaaaaaaaaaaaaa", "abababababababa", "abcdeabcdeabcde"] {
            assert_eq!(
                validate_new_password(bad_pw, &ctx),
                Err(PasswordPolicyError::Compromised(CompromiseReason::Repeated)),
                "expected pattern {bad_pw} to be rejected"
            );
        }
        assert_eq!(
            validate_new_password("1234567890987654", &ctx),
            Err(PasswordPolicyError::Compromised(
                CompromiseReason::Sequential
            ))
        );
    }
}
