//! Strict binary magic-byte sniffing and lossless EXIF/XMP/ancillary chunk stripping
//! for JPEG, PNG, and WebP images.

/// Identify allowed upload media types purely from magic bytes.
pub fn sniff_media_mime(b: &[u8]) -> Option<(&'static str, &'static str)> {
    if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(("image/jpeg", "jpg"))
    } else if b.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some(("image/png", "png"))
    } else if b.len() >= 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        Some(("image/webp", "webp"))
    } else if b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a") {
        Some(("image/gif", "gif"))
    } else if b.len() >= 12
        && &b[4..8] == b"ftyp"
        && matches!(&b[8..12], b"heic" | b"heix" | b"mif1" | b"msf1" | b"hevc")
    {
        Some(("image/heic", "heic"))
    } else if b.starts_with(b"%PDF-") {
        Some(("application/pdf", "pdf"))
    } else {
        None
    }
}

/// Strip APP1 (Exif/XMP), APP2 (MPF/extended ICC), APP13 (IPTC), COM comments, and
/// trailing post-EOI bytes from a JPEG stream.
/// Returns `Ok(None)` when already clean, `Ok(Some(clean))` when stripped, or `Err(())` when invalid.
#[allow(clippy::result_unit_err)]
pub fn strip_jpeg_metadata_strict(data: &[u8]) -> Result<Option<Vec<u8>>, ()> {
    if !data.starts_with(&[0xFF, 0xD8]) {
        return Err(());
    }
    let mut out: Option<Vec<u8>> = None;
    let mut pos = 2;
    loop {
        if pos + 1 >= data.len() || data[pos] != 0xFF {
            return Err(());
        }
        let marker = data[pos + 1];
        if marker == 0xFF {
            pos += 1;
            continue;
        }
        if marker == 0xD9 {
            if pos + 2 < data.len() {
                let v = out.get_or_insert_with(|| {
                    let mut buf = Vec::with_capacity(pos + 2);
                    buf.extend_from_slice(&data[..pos]);
                    buf
                });
                v.extend_from_slice(&[0xFF, 0xD9]);
            } else if let Some(ref mut v) = out {
                v.extend_from_slice(&[0xFF, 0xD9]);
            }
            break;
        }
        if marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
            if let Some(ref mut v) = out {
                v.extend_from_slice(&data[pos..pos + 2]);
            }
            pos += 2;
            continue;
        }
        if pos + 4 > data.len() {
            return Err(());
        }
        let len = u16::from_be_bytes([data[pos + 2], data[pos + 3]]) as usize;
        if len < 2 || pos + 2 + len > data.len() {
            return Err(());
        }
        let end = pos + 2 + len;
        if marker == 0xDA {
            let scan_start = end;
            let mut i = scan_start;
            let next_marker_pos = loop {
                let Some(rel) = data[i..].iter().position(|&b| b == 0xFF) else {
                    return Err(());
                };
                i += rel;
                while i + 1 < data.len() && data[i + 1] == 0xFF {
                    i += 1;
                }
                if i + 1 >= data.len() {
                    return Err(());
                }
                let next = data[i + 1];
                if next == 0x00 || (0xD0..=0xD7).contains(&next) {
                    i += 2;
                    continue;
                }
                break i;
            };
            if let Some(ref mut v) = out {
                v.extend_from_slice(&data[pos..next_marker_pos]);
            }
            pos = next_marker_pos;
            continue;
        }
        let keep_segment = match marker {
            // Keep standard JFIF APP0, but strip JFXX extension thumbnails.
            0xE0 => !data[pos + 4..end].starts_with(b"JFXX\0"),
            // Keep standard Adobe APP14 color-transform marker only if well-formed Adobe header.
            0xEE => end - (pos + 4) == 12 && data[pos + 4..end].starts_with(b"Adobe\0"),
            // Baseline/progressive/extended SOF, DHT, DQT, DRI, DNL, Restart, EOI handled above.
            0xC0..=0xCF | 0xDB | 0xDC | 0xDD => true,
            _ => false,
        };
        if !keep_segment {
            out.get_or_insert_with(|| {
                let mut buf = Vec::with_capacity(data.len() - (end - pos));
                buf.extend_from_slice(&data[..pos]);
                buf
            });
        } else if let Some(ref mut v) = out {
            v.extend_from_slice(&data[pos..end]);
        }
        pos = end;
    }
    Ok(out)
}

/// Convenience wrapper returning `Some(clean)` when JPEG metadata was removed.
pub fn strip_jpeg_metadata(data: &[u8]) -> Option<Vec<u8>> {
    strip_jpeg_metadata_strict(data).ok().flatten()
}

/// Strip PNG ancillary text/metadata chunks (`eXIf`, `tEXt`, `zTXt`, `iTXt`).
/// Returns `Err(())` when PNG chunk framing is malformed, or `Ok(None)` when clean.
#[allow(clippy::result_unit_err)]
pub fn strip_png_metadata_strict(data: &[u8]) -> Result<Option<Vec<u8>>, ()> {
    const SIG: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
    if !data.starts_with(SIG) || data.len() < 20 {
        return Err(());
    }
    let mut out: Option<Vec<u8>> = None;
    let mut pos = 8usize;
    let mut saw_iend = false;
    while pos + 12 <= data.len() {
        let len =
            u32::from_be_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]) as usize;
        let total = 12usize.checked_add(len).ok_or(())?;
        let end = pos.checked_add(total).ok_or(())?;
        if end > data.len() {
            return Err(());
        }
        let ctype = &data[pos + 4..pos + 8];
        let keep_chunk = matches!(
            ctype,
            b"IHDR"
                | b"PLTE"
                | b"IDAT"
                | b"IEND"
                | b"tRNS"
                | b"gAMA"
                | b"cHRM"
                | b"sRGB"
                | b"bKGD"
                | b"acTL"
                | b"fcTL"
                | b"fdAT"
        );
        if !keep_chunk {
            out.get_or_insert_with(|| {
                let mut buf = Vec::with_capacity(data.len() - total);
                buf.extend_from_slice(&data[..pos]);
                buf
            });
        } else if let Some(ref mut v) = out {
            v.extend_from_slice(&data[pos..end]);
        }
        pos = end;
        if ctype == b"IEND" {
            saw_iend = true;
            break;
        }
    }
    if !saw_iend || pos != data.len() {
        return Err(());
    }
    Ok(out)
}

/// Convenience wrapper returning `Some(clean)` when PNG metadata was removed.
pub fn strip_png_metadata(data: &[u8]) -> Option<Vec<u8>> {
    strip_png_metadata_strict(data).ok().flatten()
}

/// Strip WebP `EXIF` and `XMP ` RIFF chunks and clear matching `VP8X` feature bits.
#[allow(clippy::result_unit_err)]
pub fn strip_webp_metadata_strict(data: &[u8]) -> Result<Option<Vec<u8>>, ()> {
    if data.len() < 20 || &data[..4] != b"RIFF" || &data[8..12] != b"WEBP" {
        return Err(());
    }
    let mut out: Option<Vec<u8>> = None;
    let mut pos = 12usize;
    while pos + 8 <= data.len() {
        let fourcc = &data[pos..pos + 4];
        let size = u32::from_le_bytes([data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]])
            as usize;
        let padded = size.checked_add(size & 1).ok_or(())?;
        let end = pos
            .checked_add(8)
            .and_then(|v| v.checked_add(padded))
            .ok_or(())?;
        if end > data.len() {
            return Err(());
        }
        let keep_chunk = matches!(
            fourcc,
            b"VP8 " | b"VP8L" | b"VP8X" | b"ALPH" | b"ANIM" | b"ANMF"
        );
        if !keep_chunk {
            out.get_or_insert_with(|| {
                let mut buf = Vec::with_capacity(data.len() - (end - pos));
                buf.extend_from_slice(&data[..pos]);
                buf
            });
        } else if let Some(ref mut v) = out {
            v.extend_from_slice(&data[pos..end]);
        }
        pos = end;
    }
    if pos != data.len() {
        return Err(());
    }
    if out.is_none() && data.len() >= 24 && &data[12..16] == b"VP8X" && (data[20] & 0x2C) != 0 {
        let mut buf = data.to_vec();
        buf[20] &= !0x2C;
        return Ok(Some(buf));
    }
    let Some(mut out) = out else {
        return Ok(None);
    };
    if out.len() >= 24 && &out[12..16] == b"VP8X" {
        out[20] &= !(0x20 | 0x08 | 0x04);
    }
    let riff_size = u32::try_from(out.len().saturating_sub(8)).map_err(|_| ())?;
    out[4..8].copy_from_slice(&riff_size.to_le_bytes());
    Ok(Some(out))
}

/// Convenience wrapper returning `Some(clean)` when WebP metadata was removed.
pub fn strip_webp_metadata(data: &[u8]) -> Option<Vec<u8>> {
    strip_webp_metadata_strict(data).ok().flatten()
}

/// Auto-detects JPEG/PNG/WebP and strips EXIF/XMP/ancillary text metadata in one pass.
/// Returns `Ok(None)` when the file is already clean or a non-JPEG/PNG/WebP container.
#[allow(clippy::result_unit_err)]
pub fn strip_image_metadata(data: &[u8]) -> Result<Option<(Vec<u8>, &'static str)>, ()> {
    match sniff_media_mime(data) {
        Some(("image/jpeg", _)) => {
            Ok(strip_jpeg_metadata_strict(data)?.map(|clean| (clean, "image/jpeg")))
        }
        Some(("image/png", _)) => {
            Ok(strip_png_metadata_strict(data)?.map(|clean| (clean, "image/png")))
        }
        Some(("image/webp", _)) => {
            Ok(strip_webp_metadata_strict(data)?.map(|clean| (clean, "image/webp")))
        }
        _ => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sniffs_supported_media_signatures() {
        assert_eq!(
            sniff_media_mime(&[0xFF, 0xD8, 0xFF, 0xE0]),
            Some(("image/jpeg", "jpg"))
        );
        assert_eq!(
            sniff_media_mime(b"\x89PNG\r\n\x1a\nxxxx"),
            Some(("image/png", "png"))
        );
        assert_eq!(
            sniff_media_mime(b"RIFF1234WEBP"),
            Some(("image/webp", "webp"))
        );
        assert_eq!(
            sniff_media_mime(b"%PDF-1.7\n"),
            Some(("application/pdf", "pdf"))
        );
        assert_eq!(sniff_media_mime(b"not-an-image"), None);
    }

    #[test]
    fn strips_jpeg_png_and_webp_metadata() {
        let app0 = [0xFF, 0xE0, 0x00, 0x04, 0x4A, 0x46];
        let exif = [0xFF, 0xE1, 0x00, 0x06, b'E', b'x', b'i', b'f'];
        let scan = [0xFF, 0xDA, 0x00, 0x02, 0x11, 0x22, 0xFF, 0xD9];
        let mut jpg = vec![0xFF, 0xD8];
        jpg.extend_from_slice(&app0);
        jpg.extend_from_slice(&exif);
        jpg.extend_from_slice(&scan);
        let (clean, mime) = strip_image_metadata(&jpg)
            .expect("valid jpeg")
            .expect("exif stripped");
        assert_eq!(mime, "image/jpeg");
        assert!(!clean.windows(4).any(|w| w == b"Exif"));

        // Minimal PNG with tEXt + IEND
        let mut png = Vec::from(b"\x89PNG\r\n\x1a\n".as_slice());
        // IHDR (len 13 dummy)
        png.extend_from_slice(&13u32.to_be_bytes());
        png.extend_from_slice(b"IHDR");
        png.extend_from_slice(&[0u8; 13 + 4]);
        // tEXt (len 4: "k=v!")
        png.extend_from_slice(&4u32.to_be_bytes());
        png.extend_from_slice(b"tEXt");
        png.extend_from_slice(b"k=v!");
        png.extend_from_slice(&[0u8; 4]);
        // IEND
        png.extend_from_slice(&0u32.to_be_bytes());
        png.extend_from_slice(b"IEND");
        png.extend_from_slice(&[0u8; 4]);
        let (clean_png, pmime) = strip_image_metadata(&png)
            .expect("valid png")
            .expect("tEXt stripped");
        assert_eq!(pmime, "image/png");
        assert!(!clean_png.windows(4).any(|w| w == b"tEXt"));

        // Minimal WebP with VP8X (exif flag 0x08) + EXIF chunk
        let mut webp = Vec::from(b"RIFF____WEBP".as_slice());
        webp.extend_from_slice(b"VP8X");
        webp.extend_from_slice(&10u32.to_le_bytes());
        webp.extend_from_slice(&[0x08, 0, 0, 0, 1, 0, 0, 1, 0, 0]);
        webp.extend_from_slice(b"EXIF");
        webp.extend_from_slice(&4u32.to_le_bytes());
        webp.extend_from_slice(b"GPS!");
        let (clean_webp, wmime) = strip_image_metadata(&webp)
            .expect("valid webp")
            .expect("EXIF stripped");
        assert_eq!(wmime, "image/webp");
        assert!(!clean_webp.windows(4).any(|w| w == b"EXIF"));
    }

    #[test]
    fn allowlist_strips_vendor_jpeg_png_iccp_time_and_rejects_huge_chunk() {
        // JPEG with APP3 (vendor GPS) and APP11 (C2PA)
        let mut jpg = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x04, 0x4A, 0x46];
        jpg.extend_from_slice(&[0xFF, 0xE3, 0x00, 0x06, b'M', b'E', b'T', b'A']);
        jpg.extend_from_slice(&[0xFF, 0xEB, 0x00, 0x06, b'C', b'2', b'P', b'A']);
        jpg.extend_from_slice(&[0xFF, 0xDA, 0x00, 0x02, 0x11, 0x22, 0xFF, 0xD9]);
        let clean = strip_jpeg_metadata_strict(&jpg)
            .expect("valid")
            .expect("stripped");
        assert!(!clean.windows(4).any(|w| w == b"META" || w == b"C2PA"));
        assert!(strip_jpeg_metadata_strict(&clean)
            .expect("re-check")
            .is_none());

        // PNG with tIME and iCCP
        let mut png = Vec::from(b"\x89PNG\r\n\x1a\n".as_slice());
        png.extend_from_slice(&13u32.to_be_bytes());
        png.extend_from_slice(b"IHDR");
        png.extend_from_slice(&[0u8; 13 + 4]);
        png.extend_from_slice(&7u32.to_be_bytes());
        png.extend_from_slice(b"tIME");
        png.extend_from_slice(&[0u8; 7 + 4]);
        png.extend_from_slice(&4u32.to_be_bytes());
        png.extend_from_slice(b"iCCP");
        png.extend_from_slice(b"ICCP");
        png.extend_from_slice(&[0u8; 4]);
        png.extend_from_slice(&0u32.to_be_bytes());
        png.extend_from_slice(b"IEND");
        png.extend_from_slice(&[0u8; 4]);
        let clean_png = strip_png_metadata_strict(&png)
            .expect("valid")
            .expect("stripped");
        assert!(!clean_png.windows(4).any(|w| w == b"tIME" || w == b"iCCP"));
        assert!(strip_png_metadata_strict(&clean_png)
            .expect("re-check")
            .is_none());

        // PNG chunk length overflow guard (must never wrap around on 32-bit or 64-bit)
        let mut bad_png = Vec::from(b"\x89PNG\r\n\x1a\n".as_slice());
        bad_png.extend_from_slice(&0u32.to_be_bytes());
        bad_png.extend_from_slice(b"IHDR");
        bad_png.extend_from_slice(&[0u8; 4]);
        bad_png.extend_from_slice(&0xFFFF_FFE8u32.to_be_bytes());
        bad_png.extend_from_slice(b"ABCD");
        bad_png.extend_from_slice(&[0u8; 4]);
        assert!(strip_png_metadata_strict(&bad_png).is_err());
    }
}
