//! NIST SP 800-63B-4 §3.1.1.2 password policy & Unicode NFC adapter delegating to `graceride_core`.

use graceride_core::password_policy::{
    self as core_pw, PasswordContext as CoreContext, PasswordPolicyError,
};

use crate::i18n::ErrorKey;

/// Minimum length for newly created/reset passwords (NIST SP 800-63B-4 §3.1.1.2).
pub const MIN_PASSWORD_CHARS: usize = core_pw::MIN_PASSWORD_CHARS;

/// Maximum length in bytes accepted for passwords (exceeds NIST >= 64 char requirement).
pub const MAX_PASSWORD_BYTES: usize = core_pw::MAX_PASSWORD_BYTES;

/// Context values compared against candidate passwords to block user/service-derived secrets.
pub struct PasswordContext<'a> {
    pub email: &'a str,
    pub name: &'a str,
    pub phone: &'a str,
}

/// Apply Unicode Normalization Form C (NFC) without trimming or stripping spaces/characters.
pub fn normalize_nfc(raw: &str) -> String {
    core_pw::normalize_nfc(raw)
}

/// Validate a newly chosen or reset password per NIST SP 800-63B-4 §3.1.1.2,
/// returning the NFC-normalized password on success.
pub fn validate_new_password(raw: &str, ctx: &PasswordContext<'_>) -> Result<String, ErrorKey> {
    let core_ctx = CoreContext {
        email: ctx.email,
        name: ctx.name,
        phone: ctx.phone,
    };
    core_pw::validate_new_password(raw, &core_ctx).map_err(|err| match err {
        PasswordPolicyError::TooShort => ErrorKey::PasswordTooShort,
        PasswordPolicyError::TooLong => ErrorKey::PasswordTooLong,
        PasswordPolicyError::Compromised(_) => ErrorKey::PasswordCompromised,
    })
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
            Err(ErrorKey::PasswordTooShort)
        );
        assert_eq!(
            validate_new_password("a".repeat(1025).as_str(), &ctx),
            Err(ErrorKey::PasswordTooLong)
        );
    }

    #[test]
    fn allows_passphrases_with_spaces_lowercase_only_and_unicode_without_composition_rules() {
        let ctx = sample_ctx();
        assert!(validate_new_password("morning cedar lantern walk", &ctx).is_ok());
        assert!(validate_new_password("清晨散步喝茶看书真舒畅十五个字", &ctx).is_ok());
        assert!(validate_new_password("CedarRiverLantern2027!", &ctx).is_ok());
        assert!(validate_new_password("AnotherPassword2026!", &ctx).is_ok());
    }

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
            "passwordpassword",
            "welcome12345678",
        ] {
            assert_eq!(
                validate_new_password(bad_pw, &ctx),
                Err(ErrorKey::PasswordCompromised),
                "expected {bad_pw} to be rejected"
            );
        }
    }

    #[test]
    fn rejects_context_specific_terms() {
        let ctx = sample_ctx();
        for bad_pw in [
            "GraceRideIsGreat!",
            "my pjstatecmc pass",
            "恩典同行欢迎大家一起来参加聚会",
            "alice.tan@example.org!",
            "alice.tan secret 99",
            "hello Alice Tan 2026",
            "my number 0123456789!",
        ] {
            assert_eq!(
                validate_new_password(bad_pw, &ctx),
                Err(ErrorKey::PasswordCompromised),
                "expected context password {bad_pw} to be rejected"
            );
        }
    }

    #[test]
    fn rejects_repetitive_and_sequential_patterns() {
        let ctx = sample_ctx();
        for bad_pw in [
            "aaaaaaaaaaaaaaa",
            "abababababababa",
            "abcdeabcdeabcde",
            "123456789012345",
            "987654321098765",
            "abcdefghijklmno",
            "qwertyuiopasdfg",
        ] {
            assert_eq!(
                validate_new_password(bad_pw, &ctx),
                Err(ErrorKey::PasswordCompromised),
                "expected pattern {bad_pw} to be rejected"
            );
        }
    }
}
