use graceride_core::{
    media::strip_image_metadata,
    password_policy::{
        validate_new_password, CompromiseReason, PasswordContext, PasswordPolicyError,
    },
    receipt::extract_receipt_ref,
};
use wasm_bindgen::prelude::*;

/// Validates a pre-NFC-normalized password against NIST SP 800-63B-4 policy.
/// Returns `"ok"`, `"too_short"`, `"too_long"`, `"breached"`, `"repeated"`, `"sequential"`, `"context"`, or `"user_info"`.
#[wasm_bindgen]
pub fn validate_password_code(password: &str, email: &str, name: &str, phone: &str) -> String {
    let ctx = PasswordContext { email, name, phone };
    let code = match validate_new_password(password, &ctx) {
        Ok(_) => "ok",
        Err(PasswordPolicyError::TooShort) => "too_short",
        Err(PasswordPolicyError::TooLong) => "too_long",
        Err(PasswordPolicyError::Compromised(CompromiseReason::Breached)) => "breached",
        Err(PasswordPolicyError::Compromised(CompromiseReason::Repeated)) => "repeated",
        Err(PasswordPolicyError::Compromised(CompromiseReason::Sequential)) => "sequential",
        Err(PasswordPolicyError::Compromised(CompromiseReason::Context)) => "context",
        Err(PasswordPolicyError::Compromised(CompromiseReason::UserInfo)) => "user_info",
    };
    code.to_string()
}

/// Extracts newline-separated payment reference candidates from receipt bytes
/// (including compressed `/FlateDecode` PDF text streams).
#[wasm_bindgen]
pub fn extract_receipt_refs_lines(bytes: &[u8], extra_text: Option<String>) -> String {
    extract_receipt_ref(bytes, "", extra_text.as_deref()).join("\n")
}

/// Strips EXIF/XMP/IPTC/ancillary chunks from JPEG/PNG/WebP uploads in-browser before network transfer.
#[wasm_bindgen]
pub fn strip_image_metadata_bytes(bytes: &[u8]) -> Result<Vec<u8>, JsValue> {
    match strip_image_metadata(bytes) {
        Ok(Some((clean, _))) => Ok(clean),
        Ok(None) => Ok(bytes.to_vec()),
        Err(()) => Err(JsValue::from_str("invalid image container framing")),
    }
}
