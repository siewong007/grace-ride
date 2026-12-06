//! Minimal A4 PDF container writer and WinAnsi Helvetica layout engine.
//!
//! Used by `graceride-wasm-admin` to produce vector text/table PDFs when all content fits in
//! WinAnsi/CP1252, and to wrap browser-rasterized 200 DPI CJK canvas JPEG pages when non-Latin
//! scripts (such as Chinese) are present.

use miniz_oxide::deflate::compress_to_vec_zlib;
use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect, Ref, Str};
use serde::{Deserialize, Serialize};

pub const PAGE_W_MM: f32 = 210.0;
pub const PAGE_H_MM: f32 = 297.0;
pub const PT_PER_MM: f32 = 72.0 / 25.4;
pub const MM_PER_PT: f32 = 25.4 / 72.0;
pub const LINE_HEIGHT_MULT: f32 = 1.35;
pub const A4_W_PT: f32 = PAGE_W_MM * PT_PER_MM;
pub const A4_H_PT: f32 = PAGE_H_MM * PT_PER_MM;

const MAX_PAGES: usize = 500;

/// Standard Base-14 `Helvetica` glyph widths (1/1000 em) for WinAnsi byte codes `0x20..=0xFF`.
#[rustfmt::skip]
const HELVETICA_WIDTHS: [u16; 224] = [
    280, 280, 350, 550, 550, 890, 660, 190, 330, 330, 390, 580, 280, 330, 280, 280,
    550, 550, 550, 550, 550, 550, 550, 550, 550, 550, 280, 280, 580, 580, 580, 550,
    1010, 660, 660, 720, 720, 660, 610, 780, 720, 280, 500, 660, 550, 830, 720, 780,
    660, 780, 720, 660, 610, 720, 660, 940, 660, 660, 610, 280, 280, 280, 470, 550,
    330, 550, 550, 500, 550, 550, 280, 550, 550, 220, 220, 500, 220, 830, 550, 550,
    550, 550, 330, 500, 280, 550, 500, 720, 500, 500, 500, 330, 260, 330, 580, 530,
    530, 280, 220, 550, 330, 1000, 550, 550, 330, 1000, 530, 330, 530, 280, 530, 280,
    280, 220, 220, 330, 330, 350, 550, 1000, 330, 1000, 530, 330, 530, 280, 530, 660,
    530, 330, 550, 550, 550, 550, 530, 550, 330, 730, 370, 550, 580, 530, 730, 330,
    400, 580, 530, 530, 330, 550, 530, 280, 330, 530, 360, 550, 530, 530, 530, 610,
    660, 660, 660, 660, 660, 660, 1000, 720, 660, 660, 660, 660, 280, 280, 280, 280,
    530, 720, 780, 780, 780, 780, 780, 530, 780, 720, 720, 720, 720, 530, 530, 610,
    550, 550, 550, 550, 550, 550, 890, 500, 550, 550, 550, 550, 280, 280, 280, 280,
    530, 550, 550, 550, 550, 550, 550, 580, 610, 550, 550, 550, 550, 530, 530, 500,
];

/// Standard Base-14 `Helvetica-Bold` glyph widths (1/1000 em) for WinAnsi byte codes `0x20..=0xFF`.
#[rustfmt::skip]
const HELVETICA_BOLD_WIDTHS: [u16; 224] = [
    280, 330, 470, 550, 550, 890, 720, 240, 330, 330, 390, 580, 280, 330, 280, 280,
    550, 550, 550, 550, 550, 550, 550, 550, 550, 550, 330, 330, 580, 580, 580, 610,
    970, 720, 720, 720, 720, 660, 610, 780, 720, 280, 550, 720, 610, 830, 720, 780,
    660, 780, 720, 660, 610, 720, 660, 940, 660, 660, 610, 330, 280, 330, 580, 550,
    330, 550, 610, 550, 610, 550, 330, 610, 610, 280, 280, 550, 280, 890, 610, 610,
    610, 610, 390, 550, 330, 610, 550, 780, 550, 550, 500, 390, 280, 390, 580, 560,
    560, 280, 280, 550, 500, 1000, 550, 550, 330, 1000, 560, 330, 560, 280, 560, 280,
    280, 280, 280, 500, 500, 350, 550, 1000, 330, 1000, 560, 330, 560, 280, 560, 660,
    560, 330, 550, 550, 550, 550, 560, 550, 330, 730, 370, 550, 580, 560, 730, 330,
    400, 580, 560, 560, 330, 610, 550, 280, 330, 560, 360, 550, 560, 560, 560, 610,
    720, 720, 720, 720, 720, 720, 1000, 720, 660, 660, 660, 660, 280, 280, 280, 280,
    560, 720, 780, 780, 780, 780, 780, 560, 780, 720, 720, 720, 720, 560, 560, 610,
    550, 550, 550, 550, 550, 550, 890, 550, 550, 550, 550, 550, 280, 280, 280, 280,
    560, 610, 610, 610, 610, 610, 610, 580, 610, 610, 610, 610, 610, 560, 560, 550,
];

#[derive(Debug, Clone, Serialize)]
pub struct WrapResult {
    pub lines: Vec<String>,
    pub widths_mm: Vec<f32>,
    pub height_mm: f32,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum PdfAlign {
    #[default]
    Left,
    Right,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum VectorOp {
    Band {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    },
    Text {
        lines: Vec<String>,
        widths_mm: Vec<f32>,
        x: f32,
        y: f32,
        size: f32,
        bold: bool,
        #[serde(default)]
        align: PdfAlign,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VectorPage {
    pub ops: Vec<VectorOp>,
}

pub struct JpegPage<'a> {
    pub jpeg: &'a [u8],
    pub width: u32,
    pub height: u32,
}

fn char_to_winansi_byte(ch: char) -> u8 {
    let code = ch as u32;
    match code {
        0x20..=0x7E | 0xA0..=0xFF => code as u8,
        0x09 => b' ',
        0x20AC => 0x80,
        0x201A => 0x82,
        0x0192 => 0x83,
        0x201E => 0x84,
        0x2026 => 0x85,
        0x2020 => 0x86,
        0x2021 => 0x87,
        0x02C6 => 0x88,
        0x2030 => 0x89,
        0x0160 => 0x8A,
        0x2039 => 0x8B,
        0x0152 => 0x8C,
        0x017D => 0x8E,
        0x2018 => 0x91,
        0x2019 => 0x92,
        0x201C => 0x93,
        0x201D => 0x94,
        0x2022 => 0x95,
        0x2013 => 0x96,
        0x2014 => 0x97,
        0x02DC => 0x98,
        0x2122 => 0x99,
        0x0161 => 0x9A,
        0x203A => 0x9B,
        0x0153 => 0x9C,
        0x017E => 0x9E,
        0x0178 => 0x9F,
        _ => b'?',
    }
}

/// Encodes a UTF-8 string into PDF `WinAnsiEncoding` (CP1252) single-byte encoding.
pub fn encode_winansi(s: &str) -> Vec<u8> {
    s.chars()
        .filter(|&c| c != '\r' && c != '\n')
        .map(char_to_winansi_byte)
        .collect()
}

fn char_width_mm(ch: char, size_pt: f32, bold: bool) -> f32 {
    if ch == '\r' || ch == '\n' {
        return 0.0;
    }
    let byte = char_to_winansi_byte(ch);
    let table = if bold {
        &HELVETICA_BOLD_WIDTHS
    } else {
        &HELVETICA_WIDTHS
    };
    let units = table[(byte.saturating_sub(0x20)) as usize] as f32;
    (units / 1000.0) * size_pt * MM_PER_PT
}

pub fn text_width_mm(s: &str, size_pt: f32, bold: bool) -> f32 {
    s.chars().map(|ch| char_width_mm(ch, size_pt, bold)).sum()
}

fn wrap_paragraph(para: &str, max_w: f32, size_pt: f32, bold: bool) -> Vec<String> {
    if para.is_empty() {
        return vec![String::new()];
    }
    let mut lines = Vec::new();
    let mut current = String::new();
    let mut current_w = 0.0f32;
    let space_w = char_width_mm(' ', size_pt, bold);

    let words: Vec<&str> = para.split(' ').collect();
    for (idx, word) in words.iter().enumerate() {
        let word_w = text_width_mm(word, size_pt, bold);
        let needs_space = idx > 0 && !current.is_empty();
        let candidate_w = current_w + if needs_space { space_w } else { 0.0 } + word_w;

        if candidate_w <= max_w {
            if needs_space {
                current.push(' ');
                current_w += space_w;
            }
            current.push_str(word);
            current_w += word_w;
            continue;
        }

        if !current.is_empty() {
            lines.push(std::mem::take(&mut current));
            current_w = 0.0;
        }

        if word_w <= max_w {
            current.push_str(word);
            current_w = word_w;
        } else {
            for ch in word.chars() {
                let cw = char_width_mm(ch, size_pt, bold);
                if !current.is_empty() && current_w + cw > max_w {
                    lines.push(std::mem::take(&mut current));
                    current_w = 0.0;
                }
                current.push(ch);
                current_w += cw;
            }
        }
    }

    lines.push(current);
    lines
}

/// Measures and wraps text to `max_width_mm` and optional `max_lines` using Helvetica/Bold AFM metrics.
pub fn measure_wrap(
    text: &str,
    size_pt: f32,
    bold: bool,
    max_width_mm: Option<f32>,
    max_lines: Option<usize>,
) -> WrapResult {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut lines: Vec<String> = match max_width_mm.filter(|w| w.is_finite() && *w > 0.0) {
        Some(max_w) => normalized
            .split('\n')
            .flat_map(|para| wrap_paragraph(para, max_w, size_pt, bold))
            .collect(),
        None => normalized
            .split('\n')
            .map(|para| para.to_string())
            .collect(),
    };

    if lines.is_empty() {
        lines.push(String::new());
    }

    if let Some(limit) = max_lines.filter(|l| *l >= 1) {
        if lines.len() > limit {
            lines.truncate(limit);
            let mut trimmed_len = lines[limit - 1].trim_end().len();
            let mut last = String::with_capacity(trimmed_len + '…'.len_utf8());
            last.push_str(&lines[limit - 1][..trimmed_len]);
            if let Some(max_w) = max_width_mm.filter(|w| w.is_finite() && *w > 0.0) {
                while !last.is_empty() {
                    let base_len = last.len();
                    last.push('…');
                    let w = text_width_mm(&last, size_pt, bold);
                    last.truncate(base_len);
                    if w <= max_w {
                        break;
                    }
                    last.pop();
                    trimmed_len = last.trim_end().len();
                    last.truncate(trimmed_len);
                }
            } else if let Some(idx) = last.rfind(char::is_whitespace) {
                trimmed_len = last[..idx].trim_end().len();
                last.truncate(trimmed_len);
            }
            last.push('…');
            lines[limit - 1] = last;
        }
    }

    let widths_mm = lines
        .iter()
        .map(|ln| text_width_mm(ln, size_pt, bold))
        .collect();
    let height_mm = (lines.len() as f32) * size_pt * MM_PER_PT * LINE_HEIGHT_MULT;
    WrapResult {
        lines,
        widths_mm,
        height_mm,
    }
}

/// Builds an A4 vector PDF using Base-14 `Helvetica` + `Helvetica-Bold` with `WinAnsiEncoding`.
pub fn build_vector_pdf(pages: &[VectorPage]) -> Result<Vec<u8>, String> {
    if pages.len() > MAX_PAGES {
        return Err(format!("PDF exceeds maximum page limit of {MAX_PAGES}"));
    }

    let blank = [VectorPage { ops: Vec::new() }];
    let active_pages = if pages.is_empty() { &blank[..] } else { pages };

    let mut pdf = Pdf::new();
    let catalog_id = Ref::new(1);
    let page_tree_id = Ref::new(2);
    let font_regular_id = Ref::new(3);
    let font_bold_id = Ref::new(4);
    let font_regular_name = Name(b"F1");
    let font_bold_name = Name(b"F2");

    pdf.catalog(catalog_id).pages(page_tree_id);
    pdf.type1_font(font_regular_id)
        .base_font(Name(b"Helvetica"))
        .encoding_predefined(Name(b"WinAnsiEncoding"));
    pdf.type1_font(font_bold_id)
        .base_font(Name(b"Helvetica-Bold"))
        .encoding_predefined(Name(b"WinAnsiEncoding"));

    let mut page_ids = Vec::with_capacity(active_pages.len());
    let mut next_id = 5i32;

    for pg in active_pages {
        let page_id = Ref::new(next_id);
        let content_id = Ref::new(next_id + 1);
        next_id += 2;
        page_ids.push(page_id);

        let mut page = pdf.page(page_id);
        page.media_box(Rect::new(0.0, 0.0, A4_W_PT, A4_H_PT));
        page.parent(page_tree_id);
        page.contents(content_id);
        {
            let mut resources = page.resources();
            let mut fonts = resources.fonts();
            fonts.pair(font_regular_name, font_regular_id);
            fonts.pair(font_bold_name, font_bold_id);
        }
        page.finish();

        let mut content = Content::new();
        for op in &pg.ops {
            match op {
                VectorOp::Band { x, y, w, h } => {
                    content.save_state();
                    content.set_fill_rgb(245.0 / 255.0, 245.0 / 255.0, 245.0 / 255.0);
                    content.rect(
                        x * PT_PER_MM,
                        A4_H_PT - (y + h) * PT_PER_MM,
                        w * PT_PER_MM,
                        h * PT_PER_MM,
                    );
                    content.fill_nonzero();
                    content.restore_state();
                }
                VectorOp::Text {
                    lines,
                    widths_mm,
                    x,
                    y,
                    size,
                    bold,
                    align,
                } => {
                    content.save_state();
                    content.set_fill_rgb(0.0, 0.0, 0.0);
                    let font_name = if *bold {
                        font_bold_name
                    } else {
                        font_regular_name
                    };
                    let step_mm = *size * MM_PER_PT * LINE_HEIGHT_MULT;
                    for (idx, line) in lines.iter().enumerate() {
                        let w_mm = match align {
                            PdfAlign::Left => 0.0,
                            PdfAlign::Right => widths_mm
                                .get(idx)
                                .copied()
                                .unwrap_or_else(|| text_width_mm(line, *size, *bold)),
                        };
                        let x_pt = (*x - w_mm) * PT_PER_MM;
                        let baseline_mm = *y + *size * MM_PER_PT + (idx as f32) * step_mm;
                        let y_pt = A4_H_PT - baseline_mm * PT_PER_MM;
                        let encoded = encode_winansi(line);
                        content.begin_text();
                        content.set_font(font_name, *size);
                        content.next_line(x_pt, y_pt);
                        content.show(Str(&encoded));
                        content.end_text();
                    }
                    content.restore_state();
                }
            }
        }
        let compressed = compress_to_vec_zlib(&content.finish(), 6);
        pdf.stream(content_id, &compressed)
            .filter(Filter::FlateDecode);
    }

    pdf.pages(page_tree_id)
        .kids(page_ids)
        .count(active_pages.len() as i32);

    Ok(pdf.finish())
}

/// Builds an A4 PDF container embedding pre-rendered JPEG canvas images (`DCTDecode` XObjects).
pub fn build_jpeg_pdf(pages: &[JpegPage<'_>]) -> Result<Vec<u8>, String> {
    if pages.is_empty() {
        return Err("PDF requires at least one JPEG page".to_string());
    }
    if pages.len() > MAX_PAGES {
        return Err(format!("PDF exceeds maximum page limit of {MAX_PAGES}"));
    }

    let mut pdf = Pdf::new();
    let catalog_id = Ref::new(1);
    let page_tree_id = Ref::new(2);
    let image_name = Name(b"Im1");

    pdf.catalog(catalog_id).pages(page_tree_id);

    let mut page_ids = Vec::with_capacity(pages.len());
    let mut next_id = 3i32;

    for pg in pages {
        if pg.width == 0 || pg.height == 0 {
            return Err("JPEG page dimensions must be positive".to_string());
        }
        let page_id = Ref::new(next_id);
        let image_id = Ref::new(next_id + 1);
        let content_id = Ref::new(next_id + 2);
        next_id += 3;
        page_ids.push(page_id);

        let mut page = pdf.page(page_id);
        page.media_box(Rect::new(0.0, 0.0, A4_W_PT, A4_H_PT));
        page.parent(page_tree_id);
        page.contents(content_id);
        page.resources().x_objects().pair(image_name, image_id);
        page.finish();

        let mut image = pdf.image_xobject(image_id, pg.jpeg);
        image.filter(Filter::DctDecode);
        image.width(pg.width as i32);
        image.height(pg.height as i32);
        image.color_space().device_rgb();
        image.bits_per_component(8);
        image.finish();

        let mut content = Content::new();
        content.save_state();
        content.transform([A4_W_PT, 0.0, 0.0, A4_H_PT, 0.0, 0.0]);
        content.x_object(image_name);
        content.restore_state();
        let compressed = compress_to_vec_zlib(&content.finish(), 6);
        pdf.stream(content_id, &compressed)
            .filter(Filter::FlateDecode);
    }

    pdf.pages(page_tree_id)
        .kids(page_ids)
        .count(pages.len() as i32);

    Ok(pdf.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_cp1252_and_latin1_bytes() {
        let encoded = encode_winansi("Grace’s Café — €5 · #4…");
        assert!(encoded.contains(&0x92)); // right single quote
        assert!(encoded.contains(&0xE9)); // é
        assert!(encoded.contains(&0x97)); // —
        assert!(encoded.contains(&0x80)); // €
        assert!(encoded.contains(&0xB7)); // ·
        assert!(encoded.contains(&0x85)); // …
    }

    #[test]
    fn wraps_long_text_preserves_newlines_and_truncates_with_ellipsis() {
        let nl = measure_wrap("First line\nSecond line", 11.0, false, Some(180.0), None);
        assert_eq!(nl.lines, vec!["First line", "Second line"]);
        assert!(nl.height_mm > 0.0);

        let truncated = measure_wrap(
            "One two three four five six seven eight",
            11.0,
            false,
            Some(25.0),
            Some(1),
        );
        assert_eq!(truncated.lines.len(), 1);
        assert!(truncated.lines[0].ends_with('…'));
        assert!(truncated.widths_mm[0] <= 25.0);
    }

    #[test]
    fn builds_valid_vector_pdf_with_fonts_bands_and_pages() {
        let heading = measure_wrap("Member report", 18.0, true, None, None);
        let right = measure_wrap("RM 12.50", 11.0, false, None, None);
        let pdf = build_vector_pdf(&[
            VectorPage {
                ops: vec![
                    VectorOp::Band {
                        x: 20.0,
                        y: 18.0,
                        w: 170.0,
                        h: 7.5,
                    },
                    VectorOp::Text {
                        lines: heading.lines,
                        widths_mm: heading.widths_mm,
                        x: 20.0,
                        y: 20.0,
                        size: 18.0,
                        bold: true,
                        align: PdfAlign::Left,
                    },
                ],
            },
            VectorPage {
                ops: vec![VectorOp::Text {
                    lines: right.lines,
                    widths_mm: right.widths_mm,
                    x: 190.0,
                    y: 20.0,
                    size: 11.0,
                    bold: false,
                    align: PdfAlign::Right,
                }],
            },
        ])
        .expect("vector pdf");

        let text = String::from_utf8_lossy(&pdf);
        assert!(text.starts_with("%PDF-1."));
        assert!(text.contains("/Helvetica-Bold"));
        assert!(text.contains("/WinAnsiEncoding"));
        assert!(text.contains("/FlateDecode"));
        assert!(text.contains("/Count 2"));
        assert!(text.trim_end().ends_with("%%EOF"));
    }

    #[test]
    fn builds_valid_jpeg_canvas_pdf() {
        let jpeg_a = vec![0xFF, 0xD8, 0xFF, 0xD9];
        let jpeg_b = vec![0xFF, 0xD8, 0xFF, 0xD9];
        let pdf = build_jpeg_pdf(&[
            JpegPage {
                jpeg: &jpeg_a,
                width: 1680,
                height: 2376,
            },
            JpegPage {
                jpeg: &jpeg_b,
                width: 1680,
                height: 2376,
            },
        ])
        .expect("jpeg pdf");

        let text = String::from_utf8_lossy(&pdf);
        assert!(text.starts_with("%PDF-1."));
        assert!(text.contains("/DCTDecode"));
        assert!(text.contains("/DeviceRGB"));
        assert!(text.contains("/Count 2"));
        assert!(text.trim_end().ends_with("%%EOF"));
    }
}
