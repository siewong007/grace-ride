use wasm_bindgen::prelude::*;

/// Decodes a QR code from an RGBA camera frame buffer (`4 * width * height` bytes).
#[wasm_bindgen]
pub fn decode_qr_rgba(rgba: &[u8], width: u32, height: u32) -> Option<String> {
    graceride_core::qr::decode_qr_rgba(rgba, width, height)
}

/// Encodes `payload` into a crisp SVG QR graphic with `margin` quiet-zone modules.
#[wasm_bindgen]
pub fn encode_qr_svg(payload: &str, margin: u32) -> Result<String, JsValue> {
    graceride_core::qr::encode_qr_svg(payload, margin).map_err(|e| JsValue::from_str(&e))
}

/// Encodes `payload` into raw binary modules: `[side_le: u32][side * side bytes (1=dark, 0=light)]`.
#[wasm_bindgen]
pub fn encode_qr_modules(payload: &str) -> Result<Vec<u8>, JsValue> {
    graceride_core::qr::encode_qr_modules(payload).map_err(|e| JsValue::from_str(&e))
}
