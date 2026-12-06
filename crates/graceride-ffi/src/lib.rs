//! UniFFI bindings exposing `graceride-core` to Kotlin (Android) and Swift (iOS).

use graceride_core::{
    arrange::{arrange_event_plan, arrange_event_plan_scenarios, EventArrangeInput},
    fare_sheet::{parse_fare_file, ExistingAreaFareInput, FareAreaInput},
    grokbot::{build_standalone_grokbot_svg, GrokBotColor, GrokBotFace, GrokBotShape},
    media::{sniff_media_mime, strip_image_metadata as core_strip_image_metadata},
    order::{optimize_stop_order, StopOrderInput},
    password_policy::{
        validate_new_password, CompromiseReason, PasswordContext, PasswordPolicyError,
    },
    plan_diagram::{route_er_connectors, ErLayoutGeometry},
    qr::{
        decode_qr_rgba as core_decode_qr_rgba, encode_qr_modules as core_encode_qr_modules,
        encode_qr_svg as core_encode_qr_svg,
    },
    receipt::extract_receipt_ref as core_extract_receipt_ref,
    xlsx::{build_xlsx_workbook, read_xlsx_workbook, BuildXlsxInput, XlsxError},
};

uniffi::setup_scaffolding!();

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum CoreFfiError {
    #[error("{reason}")]
    InvalidInput { reason: String },
}

impl From<String> for CoreFfiError {
    fn from(reason: String) -> Self {
        Self::InvalidInput { reason }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct FfiQrModules {
    pub size: u32,
    pub modules: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct FfiPasswordVerdict {
    pub ok: bool,
    pub code: Option<String>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct FfiReceiptExtraction {
    pub reference: Option<String>,
    pub candidates: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct FfiStrippedImage {
    pub bytes: Vec<u8>,
    pub mime: Option<String>,
    pub modified: bool,
}

#[uniffi::export]
pub fn decode_qr_rgba(rgba: Vec<u8>, width: u32, height: u32) -> Option<String> {
    core_decode_qr_rgba(&rgba, width, height)
}

#[uniffi::export]
pub fn encode_qr_svg(payload: String, margin: u32) -> Result<String, CoreFfiError> {
    core_encode_qr_svg(&payload, margin).map_err(CoreFfiError::from)
}

#[uniffi::export]
pub fn encode_qr_modules(payload: String) -> Result<FfiQrModules, CoreFfiError> {
    let raw = core_encode_qr_modules(&payload).map_err(CoreFfiError::from)?;
    if raw.len() < 4 {
        return Err(CoreFfiError::InvalidInput {
            reason: "malformed QR module buffer".into(),
        });
    }
    let size = u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]);
    Ok(FfiQrModules {
        size,
        modules: raw[4..].to_vec(),
    })
}

#[uniffi::export]
pub fn build_grokbot_svg(
    shape: String,
    face: String,
    color: String,
    size: u32,
) -> Result<String, CoreFfiError> {
    let s = GrokBotShape::parse_str(&shape).ok_or_else(|| CoreFfiError::InvalidInput {
        reason: format!("unknown shape: {shape}"),
    })?;
    let f = GrokBotFace::parse_str(&face).ok_or_else(|| CoreFfiError::InvalidInput {
        reason: format!("unknown face: {face}"),
    })?;
    let c = GrokBotColor::parse_str(&color).ok_or_else(|| CoreFfiError::InvalidInput {
        reason: format!("unknown color: {color}"),
    })?;
    Ok(build_standalone_grokbot_svg(s, f, c, size))
}

#[uniffi::export]
pub fn validate_password(
    password: String,
    email: String,
    name: String,
    phone: String,
) -> FfiPasswordVerdict {
    let ctx = PasswordContext {
        email: &email,
        name: &name,
        phone: &phone,
    };
    match validate_new_password(&password, &ctx) {
        Ok(_) => FfiPasswordVerdict {
            ok: true,
            code: None,
            reason: None,
        },
        Err(PasswordPolicyError::TooShort) => FfiPasswordVerdict {
            ok: false,
            code: Some("too_short".into()),
            reason: None,
        },
        Err(PasswordPolicyError::TooLong) => FfiPasswordVerdict {
            ok: false,
            code: Some("too_long".into()),
            reason: None,
        },
        Err(PasswordPolicyError::Compromised(r)) => {
            let reason = match r {
                CompromiseReason::Breached => "breached",
                CompromiseReason::Repeated => "repeated",
                CompromiseReason::Sequential => "sequential",
                CompromiseReason::Context => "context",
                CompromiseReason::UserInfo => "user_info",
            };
            FfiPasswordVerdict {
                ok: false,
                code: Some("compromised".into()),
                reason: Some(reason.into()),
            }
        }
    }
}

#[uniffi::export]
pub fn extract_receipt_ref(
    bytes: Vec<u8>,
    original_name: String,
    extra_text: Option<String>,
) -> FfiReceiptExtraction {
    let candidates = core_extract_receipt_ref(&bytes, &original_name, extra_text.as_deref());
    let reference = candidates.first().cloned();
    FfiReceiptExtraction {
        reference,
        candidates,
    }
}

#[uniffi::export]
pub fn strip_image_metadata(bytes: Vec<u8>) -> Result<FfiStrippedImage, CoreFfiError> {
    let sniffed = sniff_media_mime(&bytes).map(|(mime, _)| mime.to_string());
    match core_strip_image_metadata(&bytes) {
        Ok(Some((clean, mime))) => Ok(FfiStrippedImage {
            bytes: clean,
            mime: Some(mime.to_string()),
            modified: true,
        }),
        Ok(None) => Ok(FfiStrippedImage {
            bytes,
            mime: sniffed,
            modified: false,
        }),
        Err(()) => Err(CoreFfiError::InvalidInput {
            reason: "invalid image container framing".into(),
        }),
    }
}

#[uniffi::export]
pub fn arrange_event_plan_json(input_json: String) -> Result<String, CoreFfiError> {
    let input: EventArrangeInput =
        serde_json::from_str(&input_json).map_err(|e| CoreFfiError::InvalidInput {
            reason: format!("invalid arrange input: {e}"),
        })?;
    let output = arrange_event_plan(&input);
    serde_json::to_string(&output).map_err(|e| CoreFfiError::InvalidInput {
        reason: format!("serialize arrange failed: {e}"),
    })
}

#[uniffi::export]
pub fn arrange_event_plan_scenarios_json(input_json: String) -> Result<String, CoreFfiError> {
    let input: EventArrangeInput =
        serde_json::from_str(&input_json).map_err(|e| CoreFfiError::InvalidInput {
            reason: format!("invalid arrange scenarios input: {e}"),
        })?;
    let output = arrange_event_plan_scenarios(&input);
    serde_json::to_string(&output).map_err(|e| CoreFfiError::InvalidInput {
        reason: format!("serialize scenarios failed: {e}"),
    })
}

#[uniffi::export]
pub fn optimize_stop_order_json(input_json: String) -> Result<String, CoreFfiError> {
    let input: StopOrderInput =
        serde_json::from_str(&input_json).map_err(|e| CoreFfiError::InvalidInput {
            reason: format!("invalid stop order input: {e}"),
        })?;
    let output = optimize_stop_order(&input).map_err(CoreFfiError::from)?;
    serde_json::to_string(&output).map_err(|e| CoreFfiError::InvalidInput {
        reason: format!("serialize stop order failed: {e}"),
    })
}

#[uniffi::export]
pub fn parse_fare_file_json(
    bytes: Vec<u8>,
    file_name: String,
    areas_json: String,
    existing_fares_json: String,
) -> Result<String, CoreFfiError> {
    let areas: Vec<FareAreaInput> =
        serde_json::from_str(&areas_json).map_err(|e| CoreFfiError::InvalidInput {
            reason: format!("invalid areas json: {e}"),
        })?;
    let existing: Vec<ExistingAreaFareInput> =
        serde_json::from_str(&existing_fares_json).map_err(|e| CoreFfiError::InvalidInput {
            reason: format!("invalid fares json: {e}"),
        })?;
    let env = match parse_fare_file(&bytes, &file_name, &areas, &existing) {
        Ok(result) => serde_json::json!({ "ok": true, "result": result }),
        Err(XlsxError { code, message }) => serde_json::json!({
            "ok": false,
            "code": code,
            "message": message,
        }),
    };
    serde_json::to_string(&env).map_err(|e| CoreFfiError::InvalidInput {
        reason: format!("serialize fare file failed: {e}"),
    })
}

#[uniffi::export]
pub fn read_xlsx_workbook_json(bytes: Vec<u8>) -> Result<String, CoreFfiError> {
    let env = match read_xlsx_workbook(&bytes) {
        Ok(workbook) => serde_json::json!({ "ok": true, "workbook": workbook }),
        Err(XlsxError { code, message }) => serde_json::json!({
            "ok": false,
            "code": code,
            "message": message,
        }),
    };
    serde_json::to_string(&env).map_err(|e| CoreFfiError::InvalidInput {
        reason: format!("serialize xlsx failed: {e}"),
    })
}

#[uniffi::export]
pub fn build_xlsx_workbook_bytes(spec_json: String) -> Result<Vec<u8>, CoreFfiError> {
    let spec: BuildXlsxInput =
        serde_json::from_str(&spec_json).map_err(|e| CoreFfiError::InvalidInput {
            reason: format!("invalid xlsx spec: {e}"),
        })?;
    Ok(build_xlsx_workbook(
        &spec.sheet_name,
        &spec.rows,
        spec.col_widths.as_deref(),
    ))
}

#[uniffi::export]
pub fn route_er_connectors_json(geom_json: String) -> Result<String, CoreFfiError> {
    let geom: ErLayoutGeometry =
        serde_json::from_str(&geom_json).map_err(|e| CoreFfiError::InvalidInput {
            reason: format!("invalid ER geometry: {e}"),
        })?;
    serde_json::to_string(&route_er_connectors(&geom)).map_err(|e| CoreFfiError::InvalidInput {
        reason: format!("serialize ER connectors failed: {e}"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exposes_qr_password_media_receipt_grokbot_and_plan_wrappers() {
        let qr_svg = encode_qr_svg("GR-FFI-TEST".into(), 2).expect("qr svg");
        assert!(qr_svg.contains("<svg "));

        let qr_mods = encode_qr_modules("GR-FFI-TEST".into()).expect("qr modules");
        let side = qr_mods.size as usize;
        assert_eq!(qr_mods.modules.len(), side * side);

        let svg = build_grokbot_svg("droplet".into(), "happy".into(), "turquoise".into(), 64)
            .expect("grokbot svg");
        assert!(svg.contains("<svg "));

        let bad_pw = validate_password(
            "password1234567".into(),
            "alice@example.org".into(),
            "Alice".into(),
            "".into(),
        );
        assert!(!bad_pw.ok);
        assert_eq!(bad_pw.code.as_deref(), Some("compromised"));
        assert_eq!(bad_pw.reason.as_deref(), Some("breached"));

        let good_pw = validate_password(
            "morning cedar lantern walk".into(),
            "alice@example.org".into(),
            "Alice".into(),
            "".into(),
        );
        assert!(good_pw.ok);

        let jpg_exif = vec![
            0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x04, 0x4A, 0x46, 0xFF, 0xE1, 0x00, 0x06, b'E', b'x',
            b'i', b'f', 0xFF, 0xDA, 0x00, 0x02, 0x11, 0x22, 0xFF, 0xD9,
        ];
        let scrubbed = strip_image_metadata(jpg_exif).expect("scrubbed jpeg");
        assert!(scrubbed.modified);
        assert_eq!(scrubbed.mime.as_deref(), Some("image/jpeg"));

        let receipt = extract_receipt_ref(
            b"DuitNow Reference No: DN202612060099".to_vec(),
            "receipt.jpg".into(),
            None,
        );
        assert_eq!(receipt.reference.as_deref(), Some("DN202612060099"));

        let fare_out = parse_fare_file_json(
            b"From,To,Fare\nUT,KK,18\n".to_vec(),
            "fares.csv".into(),
            r#"[{"id":1,"name":"UT","active":true},{"id":2,"name":"KK","active":true}]"#.into(),
            "[]".into(),
        )
        .expect("fare parse");
        assert!(fare_out.contains("\"ok\":true"));

        let stop_out = optimize_stop_order_json(
            r#"{"points":[{"lat":3.1,"lng":101.6},{"lat":3.11,"lng":101.61}],"start":0,"stops":[1]}"#
                .into(),
        )
        .expect("stop order");
        assert!(stop_out.contains("\"order\":[1]"));
    }
}
