//! Pure-Rust QR code decoder (`rqrr`) and SVG/module generator (`qrcode`).

/// Converts an RGBA buffer to 8-bit grayscale and decodes the first valid QR code.
///
/// Pipeline order keeps normal frames single-pass while recovering zoomed-out and
/// low-light mobile frames:
/// 1. Full-frame luma (plus low-contrast stretch & inverted retry).
/// 2. 60% center-crop ROI retry when `width >= 200 && height >= 200`.
#[cfg(feature = "qr")]
fn rgba_to_luma(rgba: &[u8], width: u32, height: u32) -> Option<(Vec<u8>, usize, usize)> {
    let w = usize::try_from(width).ok()?;
    let h = usize::try_from(height).ok()?;
    if w == 0 || h == 0 {
        return None;
    }
    let pixel_count = w.checked_mul(h)?;
    let required_bytes = pixel_count.checked_mul(4)?;
    if rgba.len() < required_bytes {
        return None;
    }

    let mut luma = Vec::with_capacity(pixel_count);
    for px in rgba[..required_bytes].as_chunks::<4>().0 {
        let r = px[0] as u32;
        let g = px[1] as u32;
        let b = px[2] as u32;
        luma.push(((77 * r + 150 * g + 29 * b) >> 8) as u8);
    }
    Some((luma, w, h))
}

#[cfg(feature = "qr")]
fn extract_center_roi(luma: &[u8], w: usize, h: usize) -> Option<(Vec<u8>, usize, usize)> {
    if w < 200 || h < 200 {
        return None;
    }
    let cw = (w * 3) / 5;
    let ch = (h * 3) / 5;
    let x0 = (w - cw) / 2;
    let y0 = (h - ch) / 2;
    let mut roi = Vec::with_capacity(cw * ch);
    for y in y0..(y0 + ch) {
        let start = y * w + x0;
        roi.extend_from_slice(&luma[start..start + cw]);
    }
    Some((roi, cw, ch))
}

#[cfg(feature = "qr")]
pub fn decode_qr_rgba(rgba: &[u8], width: u32, height: u32) -> Option<String> {
    let (luma, w, h) = rgba_to_luma(rgba, width, height)?;

    if let Some(decoded) = decode_luma_variants(&luma, w, h) {
        return Some(decoded);
    }

    // Mobile cameras held slightly back place small QR codes inside the center
    // viewfinder; cropping to the central 60% boosts finder grid sensitivity.
    if let Some((roi, cw, ch)) = extract_center_roi(&luma, w, h) {
        if let Some(decoded) = decode_luma_variants(&roi, cw, ch) {
            return Some(decoded);
        }
    }

    None
}

/// Runs a single staggered QR decode stage so animated camera loops can spread work across frames:
/// - `0`: full frame normal luma
/// - `1`: 60% center-crop ROI normal luma
/// - `2`: full frame contrast-stretched / inverted fallbacks
/// - `3`: 60% center-crop ROI contrast-stretched / inverted fallbacks
#[cfg(feature = "qr")]
pub fn decode_qr_rgba_pass(rgba: &[u8], width: u32, height: u32, pass_index: u8) -> Option<String> {
    if pass_index > 3 {
        return None;
    }
    let (luma, w, h) = rgba_to_luma(rgba, width, height)?;
    match pass_index {
        0 => try_decode_luma(&luma, w, h),
        1 => {
            let (roi, cw, ch) = extract_center_roi(&luma, w, h)?;
            try_decode_luma(&roi, cw, ch)
        }
        2 => decode_luma_fallback_variants(&luma, w, h),
        3 => {
            let (roi, cw, ch) = extract_center_roi(&luma, w, h)?;
            decode_luma_fallback_variants(&roi, cw, ch)
        }
        _ => None,
    }
}

#[cfg(feature = "qr")]
fn decode_luma_variants(luma: &[u8], w: usize, h: usize) -> Option<String> {
    if let Some(decoded) = try_decode_luma(luma, w, h) {
        return Some(decoded);
    }
    decode_luma_fallback_variants(luma, w, h)
}

#[cfg(feature = "qr")]
fn decode_luma_fallback_variants(luma: &[u8], w: usize, h: usize) -> Option<String> {
    let (min_v, max_v) = luma
        .iter()
        .fold((u8::MAX, u8::MIN), |(mn, mx), &v| (mn.min(v), mx.max(v)));
    let span = max_v.saturating_sub(min_v);
    let stretched = if (20..180).contains(&span) {
        let span_u32 = u32::from(span);
        let buf: Vec<u8> = luma
            .iter()
            .map(|&v| ((u32::from(v.saturating_sub(min_v)) * 255) / span_u32).min(255) as u8)
            .collect();
        if let Some(decoded) = try_decode_luma(&buf, w, h) {
            return Some(decoded);
        }
        Some(buf)
    } else {
        None
    };

    let mut inverted: Vec<u8> = luma.iter().map(|&b| 255 - b).collect();
    if let Some(decoded) = try_decode_luma(&inverted, w, h) {
        return Some(decoded);
    }

    if let Some(buf) = stretched {
        inverted.clear();
        inverted.extend(buf.into_iter().map(|b| 255 - b));
        return try_decode_luma(&inverted, w, h);
    }

    None
}

#[cfg(feature = "qr")]
fn try_decode_luma(luma: &[u8], width: usize, height: usize) -> Option<String> {
    let mut img =
        rqrr::PreparedImage::prepare_from_greyscale(width, height, |x, y| luma[y * width + x]);
    for grid in img.detect_grids() {
        if let Ok((_meta, content)) = grid.decode() {
            if !content.is_empty() {
                return Some(content);
            }
        }
    }
    None
}

#[cfg(feature = "qr-gen")]
fn push_usize(buf: &mut String, mut n: usize) {
    if n == 0 {
        buf.push('0');
        return;
    }
    let mut digits = [0u8; 20];
    let mut idx = 0;
    while n > 0 {
        digits[idx] = b'0' + (n % 10) as u8;
        n /= 10;
        idx += 1;
    }
    while idx > 0 {
        idx -= 1;
        buf.push(digits[idx] as char);
    }
}

/// Encodes `payload` as a crisp square QR code SVG (`EcLevel::M`) with horizontal run merging.
#[cfg(feature = "qr-gen")]
pub fn encode_qr_svg(payload: &str, margin: u32) -> Result<String, String> {
    if payload.is_empty() {
        return Err("QR payload cannot be empty".into());
    }
    let code = qrcode::QrCode::with_error_correction_level(payload.as_bytes(), qrcode::EcLevel::M)
        .map_err(|_| "QR encode failed".to_string())?;
    let side = code.width();
    let quiet = usize::try_from(margin.min(16)).unwrap_or(4);
    let total = side + quiet * 2;
    let colors = code.to_colors();

    let mut out = String::with_capacity(256 + side * side);
    out.push_str("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 ");
    push_usize(&mut out, total);
    out.push(' ');
    push_usize(&mut out, total);
    out.push_str("\" shape-rendering=\"crispEdges\"><rect width=\"100%\" height=\"100%\" fill=\"#ffffff\"/><path fill=\"#0f172a\" d=\"");

    for y in 0..side {
        let mut x = 0;
        while x < side {
            if colors[y * side + x] == qrcode::Color::Dark {
                let start = x;
                while x < side && colors[y * side + x] == qrcode::Color::Dark {
                    x += 1;
                }
                let run = x - start;
                out.push('M');
                push_usize(&mut out, start + quiet);
                out.push(',');
                push_usize(&mut out, y + quiet);
                out.push('h');
                push_usize(&mut out, run);
                out.push_str("v1h-");
                push_usize(&mut out, run);
                out.push('z');
            } else {
                x += 1;
            }
        }
    }

    out.push_str("\"/></svg>");
    Ok(out)
}

/// Encodes `payload` into raw binary modules: `[side_le: u32][side*side bytes (1=dark, 0=light)]`.
#[cfg(feature = "qr-gen")]
pub fn encode_qr_modules(payload: &str) -> Result<Vec<u8>, String> {
    if payload.is_empty() {
        return Err("QR payload cannot be empty".into());
    }
    let code = qrcode::QrCode::with_error_correction_level(payload.as_bytes(), qrcode::EcLevel::M)
        .map_err(|_| "QR encode failed".to_string())?;
    let side = u32::try_from(code.width()).map_err(|_| "QR width overflow".to_string())?;
    let colors = code.to_colors();
    let mut out = Vec::with_capacity(4 + colors.len());
    out.extend_from_slice(&side.to_le_bytes());
    for c in colors {
        out.push(if c == qrcode::Color::Dark { 1 } else { 0 });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    #[cfg(feature = "qr")]
    use super::decode_qr_rgba;
    #[cfg(feature = "qr-gen")]
    use super::{encode_qr_modules, encode_qr_svg};
    use qrcode::{Color, QrCode};

    fn render_qr_rgba(payload: &str, inverted: bool) -> (Vec<u8>, u32, u32) {
        let code = QrCode::new(payload.as_bytes()).expect("encode qr");
        let colors = code.to_colors();
        let side = code.width();
        let quiet = 4;
        let scale = 4;
        let total = (side + quiet * 2) * scale;
        let mut rgba = vec![if inverted { 12u8 } else { 250u8 }; total * total * 4];
        for (idx, c) in colors.into_iter().enumerate() {
            let mx = idx % side;
            let my = idx / side;
            let is_dark = c == Color::Dark;
            let val = match (is_dark, inverted) {
                (true, false) => 10u8,
                (false, false) => 250u8,
                (true, true) => 245u8,
                (false, true) => 12u8,
            };
            let px0 = (mx + quiet) * scale;
            let py0 = (my + quiet) * scale;
            for dy in 0..scale {
                for dx in 0..scale {
                    let offset = ((py0 + dy) * total + (px0 + dx)) * 4;
                    rgba[offset] = val;
                    rgba[offset + 1] = val;
                    rgba[offset + 2] = val;
                    rgba[offset + 3] = 255;
                }
            }
        }
        for px in rgba.as_chunks_mut::<4>().0 {
            px[3] = 255;
        }
        (rgba, total as u32, total as u32)
    }

    #[cfg(feature = "qr")]
    #[test]
    fn decodes_standard_and_inverted_qr_payloads() {
        let payload = "https://graceride.example/events/42/checkin?code=GR-2026-AB99";
        let (rgba, w, h) = render_qr_rgba(payload, false);
        assert_eq!(decode_qr_rgba(&rgba, w, h).as_deref(), Some(payload));

        let (inv_rgba, iw, ih) = render_qr_rgba("GR-MEMBER:107:TOKEN", true);
        assert_eq!(
            decode_qr_rgba(&inv_rgba, iw, ih).as_deref(),
            Some("GR-MEMBER:107:TOKEN")
        );
    }

    #[cfg(feature = "qr")]
    #[test]
    fn decodes_low_contrast_and_center_cropped_roi_qr() {
        let payload = "GR-LOWLIGHT-42";
        let (mut low_rgba, w, h) = render_qr_rgba(payload, false);
        // Compress RGB range into [92, 132] (span = 40 < 180)
        for px in low_rgba.as_chunks_mut::<4>().0 {
            let scaled = 92 + ((u16::from(px[0]) * 40) / 255) as u8;
            px[0] = scaled;
            px[1] = scaled;
            px[2] = scaled;
        }
        assert_eq!(decode_qr_rgba(&low_rgba, w, h).as_deref(), Some(payload));

        // Embed a smaller QR in the center of a 360x360 noisy border frame
        let (small_rgba, sw, sh) = render_qr_rgba("GR-CENTER-ROI", false);
        let fw = 360usize;
        let fh = 360usize;
        let mut frame = vec![240u8; fw * fh * 4];
        let ox = (fw - sw as usize) / 2;
        let oy = (fh - sh as usize) / 2;
        for y in 0..sh as usize {
            for x in 0..sw as usize {
                let src = (y * sw as usize + x) * 4;
                let dst = ((oy + y) * fw + (ox + x)) * 4;
                frame[dst..dst + 4].copy_from_slice(&small_rgba[src..src + 4]);
            }
        }
        assert_eq!(
            decode_qr_rgba(&frame, fw as u32, fh as u32).as_deref(),
            Some("GR-CENTER-ROI")
        );
    }

    #[cfg(feature = "qr")]
    #[test]
    fn rejects_invalid_dimensions_and_blank_frames_safely() {
        assert_eq!(decode_qr_rgba(&[], 0, 0), None);
        assert_eq!(decode_qr_rgba(&[255; 12], 2, 2), None);
        let blank = vec![240u8; 160 * 160 * 4];
        assert_eq!(decode_qr_rgba(&blank, 160, 160), None);
    }

    #[cfg(feature = "qr-gen")]
    #[test]
    fn encodes_compact_svg_and_round_trips_modules() {
        let payload = "otpauth://totp/GraceRide:user@example.com?secret=JBSWY3DPEHPK3PXP";
        let svg = encode_qr_svg(payload, 2).expect("svg");
        assert!(svg.starts_with("<svg "));
        assert!(svg.contains("shape-rendering=\"crispEdges\""));
        assert!(svg.contains("<path "));
        assert!(encode_qr_svg("", 2).is_err());

        let modules = encode_qr_modules(payload).expect("modules");
        let side = u32::from_le_bytes([modules[0], modules[1], modules[2], modules[3]]) as usize;
        assert_eq!(modules.len(), 4 + side * side);

        #[cfg(feature = "qr")]
        {
            let quiet = 4usize;
            let scale = 4usize;
            let total = (side + quiet * 2) * scale;
            let mut rgba = vec![255u8; total * total * 4];
            for y in 0..side {
                for x in 0..side {
                    let dark = modules[4 + y * side + x] == 1;
                    let v = if dark { 0u8 } else { 255u8 };
                    for dy in 0..scale {
                        for dx in 0..scale {
                            let idx = (((y + quiet) * scale + dy) * total
                                + ((x + quiet) * scale + dx))
                                * 4;
                            rgba[idx] = v;
                            rgba[idx + 1] = v;
                            rgba[idx + 2] = v;
                            rgba[idx + 3] = 255;
                        }
                    }
                }
            }
            assert_eq!(
                decode_qr_rgba(&rgba, total as u32, total as u32).as_deref(),
                Some(payload)
            );
        }
    }
}
