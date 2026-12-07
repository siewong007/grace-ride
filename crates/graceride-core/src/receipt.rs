//! Payment receipt reference extractor (DuitNow / FPX / TNG / bank refs) supporting raw
//! image/PDF ASCII runs and bounded `/FlateDecode` PDF text streams.

const MAX_SCAN_BYTES: usize = 512 * 1024;
const MAX_PDF_STREAMS: usize = 64;
const MAX_STREAM_INFLATE_BYTES: usize = 512 * 1024;
const MAX_TOTAL_INFLATE_BYTES: usize = 2 * 1024 * 1024;

const REF_PREFIXES: &[&str] = &[
    "DN", "TNG", "M2U", "MAE", "CIMB", "RHB", "HLB", "PBE", "FPX", "IBG", "REF", "TXN", "TRX",
    "MYCN", "GRAB", "DUIT", "APP",
];

const NOISE_WORDS: &[&str] = &[
    "APPLICATION",
    "CHROME",
    "COMMENT",
    "CONTENT",
    "CREATE",
    "DEFAULT",
    "DEFLATE",
    "DUITNOW",
    "ENDOF",
    "FILTER",
    "HEIGHT",
    "HEADER",
    "IMAGE",
    "JFIF",
    "LENGTH",
    "LINEARIZED",
    "MODDATE",
    "OBJECT",
    "PREVIEW",
    "PRODUCER",
    "RECEIPT",
    "REFERENCE",
    "RGB",
    "SRGB",
    "STREAM",
    "TRANSFER",
    "WIDTH",
];

const LABELS: &[&str] = &[
    "reference no",
    "ref no",
    "reference",
    "txn ref",
    "trx id",
    "transaction id",
    "trace no",
    "approval code",
    "duitnow",
    "tng",
    "fpx",
    "ref",
    "txn",
];

fn is_ref_token(tok: &str) -> bool {
    let clean = tok.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_');
    if clean.len() < 6 || clean.len() > 36 {
        return false;
    }
    if NOISE_WORDS.iter().any(|&n| clean.eq_ignore_ascii_case(n)) {
        return false;
    }
    let digits = clean.bytes().filter(|b| b.is_ascii_digit()).count();
    let alpha = clean.bytes().filter(|b| b.is_ascii_alphabetic()).count();
    if digits < 3 {
        return false;
    }
    let prefixed = REF_PREFIXES.iter().any(|&p| {
        clean
            .as_bytes()
            .get(..p.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(p.as_bytes()))
    });
    prefixed || digits >= 8 || (alpha >= 2 && digits >= 4)
}

fn find_ascii_ci(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|w| w.eq_ignore_ascii_case(needle))
}

fn scan_receipt_line(line: &str, labelled: &mut Vec<String>, unlabelled: &mut Vec<String>) {
    let line_bytes = line.as_bytes();
    for lbl in LABELS {
        if labelled.len() >= 5 {
            break;
        }
        if let Some(pos) = find_ascii_ci(line_bytes, lbl.as_bytes()) {
            // `lbl` is pure ASCII, and ASCII bytes (0x00..=0x7F) never appear inside UTF-8 continuation bytes,
            // so `pos + lbl.len()` is always a valid UTF-8 char boundary if in bounds.
            if let Some(tail) = line.get(pos + lbl.len()..) {
                for word in tail.split(|c: char| {
                    c.is_whitespace() || matches!(c, ':' | '#' | '=' | '(' | ')' | ',' | ';' | '"')
                }) {
                    let clean = word
                        .trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_');
                    if is_ref_token(clean) && !labelled.iter().any(|x| x == clean) {
                        labelled.push(clean.to_string());
                        break;
                    }
                }
            }
        }
    }
    const MAX_UNLABELLED: usize = 16;
    if unlabelled.len() >= MAX_UNLABELLED && labelled.len() >= 5 {
        return;
    }
    for word in line.split(|c: char| {
        c.is_whitespace()
            || matches!(
                c,
                ':' | '#' | '=' | '(' | ')' | ',' | ';' | '"' | '/' | '\\'
            )
    }) {
        if unlabelled.len() >= MAX_UNLABELLED {
            break;
        }
        let clean = word.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_');
        if is_ref_token(clean)
            && !labelled.iter().any(|x| x == clean)
            && !unlabelled.iter().any(|x| x == clean)
        {
            unlabelled.push(clean.to_string());
        }
    }
}

fn extract_ascii_runs(data: &[u8]) -> Vec<&str> {
    let slice = &data[..data.len().min(MAX_SCAN_BYTES)];
    let mut out = Vec::new();
    let mut run_start: Option<usize> = None;
    for (idx, &b) in slice.iter().enumerate() {
        if (0x20..=0x7E).contains(&b) {
            if run_start.is_none() {
                run_start = Some(idx);
            }
        } else if let Some(start) = run_start.take() {
            if idx - start >= 6 {
                if let Ok(s) = std::str::from_utf8(&slice[start..idx]) {
                    out.push(s);
                }
            }
        }
    }
    if let Some(start) = run_start {
        if slice.len() - start >= 6 {
            if let Ok(s) = std::str::from_utf8(&slice[start..]) {
                out.push(s);
            }
        }
    }
    out
}

fn find_bytes(haystack: &[u8], needle: &[u8], start: usize) -> Option<usize> {
    if needle.is_empty() || haystack.len() < start + needle.len() {
        return None;
    }
    haystack[start..]
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|rel| start + rel)
}

/// Extract readable literal `(...)` and ASCII/UTF-16BE hex `<...>` strings from decompressed PDF text operators.
fn extract_pdf_text_tokens(stream: &[u8], out: &mut Vec<String>) {
    let mut i = 0usize;
    const MAX_TOKENS: usize = 4096;
    while i < stream.len() && out.len() < MAX_TOKENS {
        match stream[i] {
            b'(' => {
                i += 1;
                let mut depth = 1usize;
                let mut text = Vec::new();
                while i < stream.len() && depth > 0 {
                    match stream[i] {
                        b'\\' if i + 1 < stream.len() => {
                            i += 1;
                            match stream[i] {
                                b'n' => text.push(b' '),
                                b'r' => text.push(b' '),
                                b't' => text.push(b' '),
                                b'(' | b')' | b'\\' => text.push(stream[i]),
                                b'0'..=b'7' => {
                                    let mut val = stream[i] - b'0';
                                    for _ in 0..2 {
                                        if i + 1 < stream.len()
                                            && (b'0'..=b'7').contains(&stream[i + 1])
                                        {
                                            i += 1;
                                            val =
                                                val.wrapping_mul(8).wrapping_add(stream[i] - b'0');
                                        }
                                    }
                                    if (0x20..=0x7E).contains(&val) {
                                        text.push(val);
                                    }
                                }
                                other => text.push(other),
                            }
                        }
                        b'(' => {
                            depth += 1;
                            text.push(b'(');
                        }
                        b')' => {
                            depth -= 1;
                            if depth > 0 {
                                text.push(b')');
                            }
                        }
                        b => {
                            if (0x20..=0x7E).contains(&b) {
                                text.push(b);
                            }
                        }
                    }
                    i += 1;
                }
                if text.len() >= 4 {
                    if let Ok(s) = std::str::from_utf8(&text) {
                        out.push(s.to_string());
                    }
                }
            }
            b'<' if i + 1 < stream.len() && stream[i + 1] != b'<' => {
                const MAX_HEX_SCAN: usize = 512;
                let start = i + 1;
                let window_end = stream.len().min(start + MAX_HEX_SCAN);
                if let Some(end_rel) = stream[start..window_end].iter().position(|&b| b == b'>') {
                    let hex_slice = &stream[start..start + end_rel];
                    let nibbles: Vec<u8> = hex_slice
                        .iter()
                        .filter_map(|&b| match b {
                            b'0'..=b'9' => Some(b - b'0'),
                            b'a'..=b'f' => Some(b - b'a' + 10),
                            b'A'..=b'F' => Some(b - b'A' + 10),
                            _ => None,
                        })
                        .collect();
                    if nibbles.len() >= 8 && nibbles.len() <= 256 {
                        let bytes: Vec<u8> = nibbles
                            .as_chunks::<2>()
                            .0
                            .iter()
                            .map(|p| (p[0] << 4) | p[1])
                            .collect();
                        let decoded: Vec<u8> = if bytes.starts_with(&[0xFE, 0xFF]) {
                            bytes[2..]
                                .as_chunks::<2>()
                                .0
                                .iter()
                                .filter_map(|pair| {
                                    (pair[0] == 0 && (0x20..=0x7E).contains(&pair[1]))
                                        .then_some(pair[1])
                                })
                                .collect()
                        } else {
                            bytes
                                .into_iter()
                                .filter(|b| (0x20..=0x7E).contains(b))
                                .collect()
                        };
                        if decoded.len() >= 6 {
                            if let Ok(s) = std::str::from_utf8(&decoded) {
                                out.push(s.to_string());
                            }
                        }
                    }
                    i = start + end_rel + 1;
                    continue;
                }
                i += 1;
            }
            _ => i += 1,
        }
    }
}

/// Decompress bounded `/FlateDecode` streams inside a `%PDF-` payload and scan them for bank statement refs.
fn scan_pdf_flate_strings(pdf: &[u8], labelled: &mut Vec<String>, unlabelled: &mut Vec<String>) {
    if !pdf.starts_with(b"%PDF-") {
        return;
    }
    let mut total_inflated = 0usize;
    let mut pos = 0usize;
    let mut streams_seen = 0usize;
    let mut tokens = Vec::new();

    while streams_seen < MAX_PDF_STREAMS
        && total_inflated < MAX_TOTAL_INFLATE_BYTES
        && labelled.len() < 5
    {
        let Some(kw) = find_bytes(pdf, b"stream", pos) else {
            break;
        };
        let after = kw + 6;
        let data_start = if pdf.get(after..after + 2) == Some(b"\r\n") {
            after + 2
        } else if pdf.get(after) == Some(&b'\n') || pdf.get(after) == Some(&b'\r') {
            after + 1
        } else {
            pos = after;
            continue;
        };
        let Some(end_pos) = find_bytes(pdf, b"endstream", data_start) else {
            break;
        };
        let dict_start = kw.saturating_sub(512);
        let dict_window = &pdf[dict_start..kw];
        pos = end_pos + 9;
        if find_bytes(dict_window, b"/FlateDecode", 0).is_none() {
            continue;
        }
        streams_seen += 1;
        let compressed = &pdf[data_start..end_pos];
        if compressed.is_empty() || compressed.len() > MAX_STREAM_INFLATE_BYTES {
            continue;
        }
        let Ok(decompressed) = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(
            compressed,
            MAX_STREAM_INFLATE_BYTES,
        )
        .or_else(|_| {
            miniz_oxide::inflate::decompress_to_vec_with_limit(compressed, MAX_STREAM_INFLATE_BYTES)
        }) else {
            continue;
        };
        total_inflated = total_inflated.saturating_add(decompressed.len());
        tokens.clear();
        extract_pdf_text_tokens(&decompressed, &mut tokens);
        for tok in &tokens {
            scan_receipt_line(tok, labelled, unlabelled);
            if labelled.len() >= 5 {
                return;
            }
        }
        for run in extract_ascii_runs(&decompressed) {
            scan_receipt_line(run, labelled, unlabelled);
            if labelled.len() >= 5 {
                return;
            }
        }
    }
}

/// Extract up to 5 ranked payment reference candidates from a receipt binary, filename, and optional text.
pub fn extract_receipt_ref(
    data: &[u8],
    original_name: &str,
    extra_text: Option<&str>,
) -> Vec<String> {
    let mut labelled = Vec::new();
    let mut unlabelled = Vec::new();

    if let Some(t) = extra_text.map(str::trim).filter(|s| !s.is_empty()) {
        scan_receipt_line(t, &mut labelled, &mut unlabelled);
    }
    if labelled.len() < 5 && data.starts_with(b"%PDF-") {
        scan_pdf_flate_strings(data, &mut labelled, &mut unlabelled);
    }
    if labelled.len() < 5 {
        for run in extract_ascii_runs(data) {
            scan_receipt_line(run, &mut labelled, &mut unlabelled);
            if labelled.len() >= 5 {
                break;
            }
        }
    }
    if labelled.len() < 5 && !original_name.trim().is_empty() {
        scan_receipt_line(original_name, &mut labelled, &mut unlabelled);
    }

    labelled.extend(unlabelled);
    labelled.truncate(5);
    labelled
}

#[cfg(test)]
mod tests {
    use super::extract_receipt_ref;

    #[test]
    fn extracts_ref_from_plain_text_and_compressed_pdf_stream() {
        let body = b"BT /F1 12 Tf (Reference No: DN20261206998811) Tj ET";
        let compressed = miniz_oxide::deflate::compress_to_vec_zlib(body, 6);
        let mut pdf = Vec::from(
            b"%PDF-1.4\n1 0 obj\n<< /Length 99 /Filter /FlateDecode >>\nstream\n".as_slice(),
        );
        pdf.extend_from_slice(&compressed);
        pdf.extend_from_slice(b"\nendstream\nendobj\n%%EOF");

        let refs = extract_receipt_ref(&pdf, "receipt.pdf", None);
        assert_eq!(refs.first().map(String::as_str), Some("DN20261206998811"));
    }

    #[test]
    fn prioritizes_labelled_extra_text_over_filename() {
        let refs = extract_receipt_ref(
            b"",
            "20261206_file.jpg",
            Some("FPX Transaction ID: M2U8844221100"),
        );
        assert_eq!(refs.first().map(String::as_str), Some("M2U8844221100"));
    }

    #[test]
    fn handles_multibyte_utf8_tokens_without_panicking() {
        let refs = extract_receipt_ref(b"", "r.jpg", Some("00\u{0800}0 0\u{27286}00"));
        assert!(refs.len() <= 5);
    }

    #[test]
    fn unclosed_hex_brackets_and_many_tokens_stay_linear_time() {
        let mut stream = Vec::with_capacity(200_000);
        for _ in 0..100_000 {
            stream.extend_from_slice(b"<a");
        }
        let compressed = miniz_oxide::deflate::compress_to_vec_zlib(&stream, 6);
        let mut pdf = Vec::from(
            b"%PDF-1.4\n1 0 obj\n<< /Length 99 /Filter /FlateDecode >>\nstream\n".as_slice(),
        );
        pdf.extend_from_slice(&compressed);
        pdf.extend_from_slice(b"\nendstream\nendobj\n%%EOF");
        let refs = extract_receipt_ref(&pdf, "fast.pdf", None);
        assert!(refs.is_empty());
    }
}
