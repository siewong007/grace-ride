//! Streaming OOXML (`.xlsx`) reader & writer built on `miniz_oxide`, `crc32fast`, and `quick-xml`.
//!
//! Enforces strict ZIP/XML/grid bounds against zip bombs and XXE (`<!DOCTYPE` / `<!ENTITY`)
//! before parsing, skips `<rPh>` ruby phonetic guides in rich-text shared strings, and emits
//! real DEFLATE-compressed `.xlsx` archives on export.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;

use quick_xml::events::Event;
use quick_xml::Reader;
use serde::{Deserialize, Serialize};

pub const MAX_FILE_BYTES: usize = 5 * 1024 * 1024;
pub const MAX_ZIP_ENTRIES: usize = 500;
pub const MAX_ENTRY_BYTES: usize = 10 * 1024 * 1024;
pub const MAX_TOTAL_BYTES: usize = 20 * 1024 * 1024;
pub const MAX_SHEETS: usize = 20;
pub const MAX_SHEET_ROWS: usize = 5_000;
pub const MAX_SHEET_COLS: usize = 500;
pub const MAX_GRID_CELLS: usize = 100_000;
pub const MAX_TOTAL_GRID_CELLS: usize = 250_000;
pub const MAX_TOTAL_CELL_TEXT_BYTES: usize = 20 * 1024 * 1024;

const OLE2_MAGIC: [u8; 8] = [0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum XlsxErrorCode {
    #[serde(rename = "LEGACY_XLS")]
    LegacyXls,
    #[serde(rename = "INVALID_XLSX")]
    InvalidXlsx,
    #[serde(rename = "TOO_LARGE")]
    TooLarge,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct XlsxError {
    pub code: XlsxErrorCode,
    pub message: String,
}

impl XlsxError {
    pub fn new(code: XlsxErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for XlsxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct XlsxSheetCell {
    pub row: usize,
    pub col: usize,
    pub value: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub formula: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct XlsxSheet {
    pub name: String,
    pub rows: Vec<Vec<XlsxSheetCell>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct XlsxWorkbook {
    pub sheets: Vec<XlsxSheet>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum XlsxWriteStyle {
    #[default]
    Default,
    Header,
    Fare,
    Diagonal,
    Mirror,
}

impl XlsxWriteStyle {
    fn index(self) -> usize {
        match self {
            Self::Default => 0,
            Self::Header => 1,
            Self::Fare => 2,
            Self::Diagonal => 3,
            Self::Mirror => 4,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum XlsxCellInputValue {
    Text(String),
    Number(f64),
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct XlsxWriteCell {
    #[serde(default)]
    pub value: Option<XlsxCellInputValue>,
    #[serde(default)]
    pub formula: Option<String>,
    #[serde(default)]
    pub style: Option<XlsxWriteStyle>,
}

pub fn col_index_to_letters(col: usize) -> String {
    let mut n = col + 1;
    let mut out = String::new();
    while n > 0 {
        let rem = (n - 1) % 26;
        out.insert(0, (b'A' + rem as u8) as char);
        n = (n - 1) / 26;
    }
    out
}

pub fn letters_to_col_index(letters: &str) -> Option<usize> {
    if letters.is_empty() {
        return None;
    }
    let mut col: usize = 0;
    for b in letters.bytes() {
        let upper = b.to_ascii_uppercase();
        if !upper.is_ascii_uppercase() {
            return None;
        }
        col = col
            .checked_mul(26)?
            .checked_add((upper - b'A' + 1) as usize)?;
    }
    col.checked_sub(1)
}

pub fn parse_cell_ref(cell_ref: &str) -> Option<(usize, usize)> {
    let s = cell_ref.trim();
    let mut chars = s.char_indices().peekable();
    if chars.peek().is_some_and(|&(_, ch)| ch == '$') {
        chars.next();
    }
    let letter_start = chars.peek()?.0;
    let mut letter_end = letter_start;
    while let Some(&(idx, ch)) = chars.peek() {
        if ch.is_ascii_alphabetic() {
            letter_end = idx + ch.len_utf8();
            chars.next();
        } else {
            break;
        }
    }
    let letters = &s[letter_start..letter_end];
    if chars.peek().is_some_and(|&(_, ch)| ch == '$') {
        chars.next();
    }
    let digit_start = chars.peek()?.0;
    let rest = &s[digit_start..];
    if rest.is_empty() || !rest.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let col = letters_to_col_index(letters)?;
    let row_one_based: usize = rest.parse().ok()?;
    let row = row_one_based.checked_sub(1)?;
    Some((row, col))
}

fn read_u16_le(bytes: &[u8], off: usize) -> Result<u16, XlsxError> {
    let slice = bytes
        .get(off..off + 2)
        .ok_or_else(|| XlsxError::new(XlsxErrorCode::InvalidXlsx, "Unexpected EOF reading u16"))?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32_le(bytes: &[u8], off: usize) -> Result<u32, XlsxError> {
    let slice = bytes
        .get(off..off + 4)
        .ok_or_else(|| XlsxError::new(XlsxErrorCode::InvalidXlsx, "Unexpected EOF reading u32"))?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

struct ZipCdEntry {
    compression_method: u16,
    compressed_size: usize,
    local_header_offset: usize,
}

fn find_eocd_offset(bytes: &[u8]) -> Option<usize> {
    if bytes.len() < 22 {
        return None;
    }
    let min_pos = bytes.len().saturating_sub(22 + 65_535);
    for pos in (min_pos..=bytes.len() - 22).rev() {
        if bytes[pos..pos + 4] != [0x50, 0x4b, 0x05, 0x06] {
            continue;
        }
        let comment_len = u16::from_le_bytes([bytes[pos + 20], bytes[pos + 21]]) as usize;
        if pos + 22 + comment_len != bytes.len() {
            continue;
        }
        let cd_size = u32::from_le_bytes([
            bytes[pos + 12],
            bytes[pos + 13],
            bytes[pos + 14],
            bytes[pos + 15],
        ]) as usize;
        let cd_offset = u32::from_le_bytes([
            bytes[pos + 16],
            bytes[pos + 17],
            bytes[pos + 18],
            bytes[pos + 19],
        ]) as usize;
        if cd_offset.checked_add(cd_size).is_some_and(|end| end <= pos) {
            return Some(pos);
        }
    }
    None
}

fn normalize_zip_path(raw: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for seg in raw.split(['/', '\\']) {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            parts.pop();
        } else {
            parts.push(seg);
        }
    }
    parts.join("/")
}

fn resolve_target(base_dir: &str, target: &str) -> String {
    if let Some(stripped) = target.strip_prefix('/') {
        normalize_zip_path(stripped)
    } else if base_dir.is_empty() {
        normalize_zip_path(target)
    } else {
        normalize_zip_path(&format!("{base_dir}/{target}"))
    }
}

fn split_dir_file(path: &str) -> (&str, &str) {
    match path.rfind('/') {
        Some(idx) => (&path[..idx], &path[idx + 1..]),
        None => ("", path),
    }
}

fn parse_central_directory(bytes: &[u8]) -> Result<HashMap<String, ZipCdEntry>, XlsxError> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err(XlsxError::new(
            XlsxErrorCode::TooLarge,
            "File exceeds 5 MiB limit",
        ));
    }
    if bytes.len() >= OLE2_MAGIC.len() && bytes[..OLE2_MAGIC.len()] == OLE2_MAGIC {
        return Err(XlsxError::new(
            XlsxErrorCode::LegacyXls,
            "Legacy .xls binary format is not supported",
        ));
    }
    if bytes.len() < 22 {
        return Err(XlsxError::new(
            XlsxErrorCode::InvalidXlsx,
            "File is too small to be an .xlsx archive",
        ));
    }

    let eocd_pos = find_eocd_offset(bytes).ok_or_else(|| {
        XlsxError::new(
            XlsxErrorCode::InvalidXlsx,
            "Missing ZIP end of central directory",
        )
    })?;

    let total_entries = read_u16_le(bytes, eocd_pos + 10)? as usize;
    if total_entries > MAX_ZIP_ENTRIES {
        return Err(XlsxError::new(
            XlsxErrorCode::TooLarge,
            "Archive has too many entries",
        ));
    }
    let cd_size = read_u32_le(bytes, eocd_pos + 12)? as usize;
    let cd_offset = read_u32_le(bytes, eocd_pos + 16)? as usize;
    let cd_end = cd_offset
        .checked_add(cd_size)
        .filter(|&end| end <= eocd_pos)
        .ok_or_else(|| {
            XlsxError::new(
                XlsxErrorCode::InvalidXlsx,
                "Invalid ZIP central directory bounds",
            )
        })?;

    let mut entries = HashMap::with_capacity(total_entries);
    let mut pos = cd_offset;
    for _ in 0..total_entries {
        if pos + 46 > cd_end || read_u32_le(bytes, pos)? != 0x0201_4b50 {
            return Err(XlsxError::new(
                XlsxErrorCode::InvalidXlsx,
                "Invalid ZIP central directory header",
            ));
        }
        let compression_method = read_u16_le(bytes, pos + 10)?;
        let compressed_size = read_u32_le(bytes, pos + 20)? as usize;
        let uncompressed_size = read_u32_le(bytes, pos + 24)? as usize;
        let name_len = read_u16_le(bytes, pos + 28)? as usize;
        let extra_len = read_u16_le(bytes, pos + 30)? as usize;
        let comment_len = read_u16_le(bytes, pos + 32)? as usize;
        let local_header_offset = read_u32_le(bytes, pos + 42)? as usize;

        let next_pos = pos + 46 + name_len + extra_len + comment_len;
        if next_pos > cd_end {
            return Err(XlsxError::new(
                XlsxErrorCode::InvalidXlsx,
                "Truncated ZIP central directory entry",
            ));
        }
        if uncompressed_size > MAX_ENTRY_BYTES {
            return Err(XlsxError::new(
                XlsxErrorCode::TooLarge,
                "Worksheet XML exceeds size limit",
            ));
        }
        let raw_name =
            std::str::from_utf8(&bytes[pos + 46..pos + 46 + name_len]).map_err(|_| {
                XlsxError::new(
                    XlsxErrorCode::InvalidXlsx,
                    "Invalid UTF-8 ZIP entry filename",
                )
            })?;
        let norm_name = normalize_zip_path(raw_name).to_ascii_lowercase();
        entries.insert(
            norm_name,
            ZipCdEntry {
                compression_method,
                compressed_size,
                local_header_offset,
            },
        );
        pos = next_pos;
    }

    Ok(entries)
}

fn extract_zip_entry(
    bytes: &[u8],
    entry: &ZipCdEntry,
    remaining_budget: &mut usize,
) -> Result<Vec<u8>, XlsxError> {
    let lh = entry.local_header_offset;
    if lh.checked_add(30).is_none_or(|e| e > bytes.len()) || read_u32_le(bytes, lh)? != 0x0403_4b50
    {
        return Err(XlsxError::new(
            XlsxErrorCode::InvalidXlsx,
            "Invalid ZIP local file header",
        ));
    }
    let lh_name_len = read_u16_le(bytes, lh + 26)? as usize;
    let lh_extra_len = read_u16_le(bytes, lh + 28)? as usize;
    let data_start = lh
        .checked_add(30)
        .and_then(|v| v.checked_add(lh_name_len))
        .and_then(|v| v.checked_add(lh_extra_len))
        .ok_or_else(|| {
            XlsxError::new(
                XlsxErrorCode::InvalidXlsx,
                "Invalid ZIP local header offset",
            )
        })?;
    let data_end = data_start
        .checked_add(entry.compressed_size)
        .filter(|&end| end <= bytes.len())
        .ok_or_else(|| XlsxError::new(XlsxErrorCode::InvalidXlsx, "Truncated ZIP entry payload"))?;
    let slice = &bytes[data_start..data_end];

    let max_allowed = MAX_ENTRY_BYTES.min(*remaining_budget);
    let data =
        match entry.compression_method {
            0 => {
                if slice.len() > max_allowed {
                    return Err(XlsxError::new(
                        XlsxErrorCode::TooLarge,
                        "Workbook entry exceeds size limit",
                    ));
                }
                slice.to_vec()
            }
            8 => miniz_oxide::inflate::decompress_to_vec_with_limit(slice, max_allowed).map_err(
                |e| match e.status {
                    miniz_oxide::inflate::TINFLStatus::HasMoreOutput => XlsxError::new(
                        XlsxErrorCode::TooLarge,
                        "Decompressed XML exceeds size limit",
                    ),
                    _ => XlsxError::new(
                        XlsxErrorCode::InvalidXlsx,
                        "Failed to decompress .xlsx entry",
                    ),
                },
            )?,
            m => {
                return Err(XlsxError::new(
                    XlsxErrorCode::InvalidXlsx,
                    format!("Unsupported ZIP compression method {m}"),
                ))
            }
        };

    *remaining_budget -= data.len();
    Ok(data)
}

/// Rejects XML containing `<!DOCTYPE` or `<!ENTITY` declarations (XXE defence).
pub fn assert_safe_xlsx_xml(text: &str) -> Result<(), XlsxError> {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i + 2 < bytes.len() {
        if bytes[i] == b'<' && bytes[i + 1] == b'!' {
            let mut j = i + 2;
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            let rest = &bytes[j..];
            let is_doctype = rest.len() >= 7
                && rest[..7].eq_ignore_ascii_case(b"DOCTYPE")
                && (rest.len() == 7 || !rest[7].is_ascii_alphanumeric());
            let is_entity = rest.len() >= 6
                && rest[..6].eq_ignore_ascii_case(b"ENTITY")
                && (rest.len() == 6 || !rest[6].is_ascii_alphanumeric());
            if is_doctype || is_entity {
                return Err(XlsxError::new(
                    XlsxErrorCode::InvalidXlsx,
                    "Unsafe XML declaration inside .xlsx archive",
                ));
            }
        }
        i += 1;
    }
    Ok(())
}

fn decode_utf8_safe_xml(bytes: &[u8]) -> Result<String, XlsxError> {
    let text = std::str::from_utf8(bytes).map_err(|_| {
        XlsxError::new(XlsxErrorCode::InvalidXlsx, "Invalid UTF-8 XML inside .xlsx")
    })?;
    let trimmed = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    assert_safe_xlsx_xml(trimmed)?;
    Ok(trimmed.to_string())
}

fn local_name_of(qname: &str) -> &str {
    match qname.rfind(':') {
        Some(idx) => &qname[idx + 1..],
        None => qname,
    }
}

fn attr_value(
    e: &quick_xml::events::BytesStart<'_>,
    want_local: &str,
) -> Result<Option<String>, XlsxError> {
    for attr in e.attributes() {
        let attr = attr.map_err(|_| {
            XlsxError::new(
                XlsxErrorCode::InvalidXlsx,
                "Malformed XML attribute inside .xlsx",
            )
        })?;
        if local_name_of(attr.key.as_ref()) == want_local {
            let val = attr
                .normalized_value(quick_xml::XmlVersion::default())
                .map_err(|_| {
                    XlsxError::new(XlsxErrorCode::InvalidXlsx, "Malformed XML attribute entity")
                })?;
            return Ok(Some(val.into_owned()));
        }
    }
    Ok(None)
}

fn push_general_ref(
    out: &mut String,
    e: &quick_xml::events::BytesRef<'_>,
) -> Result<(), XlsxError> {
    let raw: &str = e.as_ref();
    if let Some(ch) = e.resolve_char_ref().map_err(|_| {
        XlsxError::new(
            XlsxErrorCode::InvalidXlsx,
            "Invalid XML character reference",
        )
    })? {
        out.push(ch);
        return Ok(());
    }
    match raw {
        "amp" => out.push('&'),
        "lt" => out.push('<'),
        "gt" => out.push('>'),
        "quot" => out.push('"'),
        "apos" => out.push('\''),
        other => {
            return Err(XlsxError::new(
                XlsxErrorCode::InvalidXlsx,
                format!("Unsupported XML entity &{other};"),
            ));
        }
    }
    Ok(())
}

#[derive(Clone, Debug)]
struct RelEntry {
    type_uri: String,
    target: String,
}

fn parse_rels(xml: &str, base_dir: &str) -> Result<HashMap<String, RelEntry>, XlsxError> {
    let mut reader = Reader::from_str(xml);
    let mut map = HashMap::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(ref e)) | Ok(Event::Empty(ref e)) => {
                if local_name_of(e.name().as_ref()) == "Relationship" {
                    let id = attr_value(e, "Id")?.unwrap_or_default();
                    let type_uri = attr_value(e, "Type")?.unwrap_or_default();
                    let raw_target = attr_value(e, "Target")?.unwrap_or_default();
                    if !id.is_empty() && !raw_target.is_empty() {
                        map.insert(
                            id,
                            RelEntry {
                                type_uri,
                                target: resolve_target(base_dir, &raw_target),
                            },
                        );
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => {
                return Err(XlsxError::new(
                    XlsxErrorCode::InvalidXlsx,
                    "Malformed XML inside .xlsx archive",
                ))
            }
            _ => {}
        }
    }
    Ok(map)
}

fn parse_shared_strings(xml: &str) -> Result<Vec<String>, XlsxError> {
    let mut reader = Reader::from_str(xml);
    let mut out = Vec::new();
    let mut in_si = false;
    let mut skip_depth: usize = 0;
    let mut in_t = false;
    let mut cur = String::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(ref e)) => {
                let qname = e.name();
                let name = local_name_of(qname.as_ref());
                if !in_si && name == "si" {
                    in_si = true;
                    cur.clear();
                } else if in_si {
                    if skip_depth > 0 || name == "rPh" || name == "phoneticPr" {
                        skip_depth += 1;
                    } else if name == "t" {
                        in_t = true;
                    }
                }
            }
            Ok(Event::Empty(ref e)) => {
                if in_si && skip_depth == 0 && local_name_of(e.name().as_ref()) == "t" {
                    // empty <t/> adds nothing
                }
            }
            Ok(Event::Text(ref e)) if in_si && skip_depth == 0 && in_t => {
                cur.push_str(e.as_ref());
            }
            Ok(Event::CData(ref e)) if in_si && skip_depth == 0 && in_t => {
                cur.push_str(e.as_ref());
            }
            Ok(Event::GeneralRef(ref e)) if in_si && skip_depth == 0 && in_t => {
                push_general_ref(&mut cur, e)?;
            }
            Ok(Event::End(ref e)) => {
                let qname = e.name();
                let name = local_name_of(qname.as_ref());
                if in_si {
                    if skip_depth > 0 {
                        skip_depth -= 1;
                    } else if name == "t" {
                        in_t = false;
                    } else if name == "si" {
                        out.push(std::mem::take(&mut cur));
                        in_si = false;
                        in_t = false;
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => {
                return Err(XlsxError::new(
                    XlsxErrorCode::InvalidXlsx,
                    "Malformed XML inside .xlsx archive",
                ))
            }
            _ => {}
        }
    }
    Ok(out)
}

#[derive(Clone, Debug)]
struct WorkbookSheetMeta {
    name: String,
    rid: String,
}

fn parse_workbook_sheets(xml: &str) -> Result<Vec<WorkbookSheetMeta>, XlsxError> {
    let mut reader = Reader::from_str(xml);
    let mut in_sheets = false;
    let mut found_sheets = false;
    let mut sheets = Vec::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(ref e)) => {
                let qname = e.name();
                let name = local_name_of(qname.as_ref());
                if name == "sheets" {
                    in_sheets = true;
                    found_sheets = true;
                } else if in_sheets && name == "sheet" {
                    let sname = attr_value(e, "name")?
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| format!("Sheet{}", sheets.len() + 1));
                    let rid = attr_value(e, "id")?.unwrap_or_default();
                    sheets.push(WorkbookSheetMeta { name: sname, rid });
                }
            }
            Ok(Event::Empty(ref e)) => {
                let qname = e.name();
                let name = local_name_of(qname.as_ref());
                if name == "sheets" {
                    found_sheets = true;
                } else if in_sheets && name == "sheet" {
                    let sname = attr_value(e, "name")?
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| format!("Sheet{}", sheets.len() + 1));
                    let rid = attr_value(e, "id")?.unwrap_or_default();
                    sheets.push(WorkbookSheetMeta { name: sname, rid });
                }
            }
            Ok(Event::End(ref e)) => {
                if local_name_of(e.name().as_ref()) == "sheets" {
                    in_sheets = false;
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => {
                return Err(XlsxError::new(
                    XlsxErrorCode::InvalidXlsx,
                    "Malformed XML inside .xlsx archive",
                ))
            }
            _ => {}
        }
    }
    if !found_sheets {
        return Err(XlsxError::new(
            XlsxErrorCode::InvalidXlsx,
            "Workbook contains no sheets list",
        ));
    }
    Ok(sheets)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CellChildTag {
    None,
    Formula,
    Value,
    InlineText,
}

fn parse_worksheet(
    xml: &str,
    shared_strings: &[String],
    remaining_total_cells: &mut usize,
) -> Result<Vec<Vec<XlsxSheetCell>>, XlsxError> {
    let mut reader = Reader::from_str(xml);
    let mut in_sheet_data = false;
    let mut in_row = false;
    let mut next_row_idx: usize = 0;
    let mut current_row_idx: usize = 0;
    let mut next_col_idx: usize = 0;

    let mut in_cell = false;
    let mut cell_row: usize = 0;
    let mut cell_col: usize = 0;
    let mut cell_type = String::new();
    let mut cell_child = CellChildTag::None;
    let mut in_is = false;
    let mut is_skip_depth: usize = 0;
    let mut buf_f = String::new();
    let mut buf_v = String::new();
    let mut buf_is = String::new();

    let mut row_map: BTreeMap<usize, BTreeMap<usize, XlsxSheetCell>> = BTreeMap::new();
    let mut max_row: Option<usize> = None;
    let mut max_col: Option<usize> = None;
    let mut cell_count: usize = 0;
    let mut cell_text_bytes: usize = 0;

    let finish_cell = |cell_row: usize,
                       cell_col: usize,
                       cell_type: &str,
                       buf_f: &str,
                       buf_v: &str,
                       buf_is: &str,
                       row_map: &mut BTreeMap<usize, BTreeMap<usize, XlsxSheetCell>>,
                       max_row: &mut Option<usize>,
                       max_col: &mut Option<usize>,
                       cell_count: &mut usize,
                       cell_text_bytes: &mut usize|
     -> Result<(), XlsxError> {
        let trimmed_f = buf_f.trim();
        let formula = if trimmed_f.is_empty() {
            None
        } else {
            Some(trimmed_f.to_string())
        };
        let value = match cell_type {
            "s" => buf_v
                .trim()
                .parse::<usize>()
                .ok()
                .and_then(|idx| shared_strings.get(idx))
                .cloned()
                .unwrap_or_default(),
            "inlineStr" => buf_is.to_string(),
            "b" => {
                if buf_v == "1" || buf_v.eq_ignore_ascii_case("true") {
                    "TRUE".to_string()
                } else {
                    "FALSE".to_string()
                }
            }
            _ => buf_v.to_string(),
        };

        if value.is_empty() && formula.is_none() {
            return Ok(());
        }
        if cell_row >= MAX_SHEET_ROWS || cell_col >= MAX_SHEET_COLS {
            return Err(XlsxError::new(
                XlsxErrorCode::TooLarge,
                "Worksheet dimensions exceed supported bounds",
            ));
        }

        let added_bytes = value.len() + formula.as_ref().map_or(0, String::len);
        *cell_text_bytes = cell_text_bytes.saturating_add(added_bytes);
        if *cell_text_bytes > MAX_TOTAL_CELL_TEXT_BYTES {
            return Err(XlsxError::new(
                XlsxErrorCode::TooLarge,
                "Worksheet text payload exceeds supported bounds",
            ));
        }
        let next_mr = max_row.map_or(cell_row, |m| m.max(cell_row));
        let next_mc = max_col.map_or(cell_col, |m| m.max(cell_col));
        let next_grid = (next_mr + 1).saturating_mul(next_mc + 1);
        if next_grid > MAX_GRID_CELLS || next_grid > *remaining_total_cells {
            return Err(XlsxError::new(
                XlsxErrorCode::TooLarge,
                "Worksheet cell grid exceeds supported bounds",
            ));
        }
        let row_entry = row_map.entry(cell_row).or_default();
        if !row_entry.contains_key(&cell_col) {
            *cell_count += 1;
            if *cell_count > MAX_GRID_CELLS {
                return Err(XlsxError::new(
                    XlsxErrorCode::TooLarge,
                    "Worksheet cell count exceeds supported bounds",
                ));
            }
        }
        row_entry.insert(
            cell_col,
            XlsxSheetCell {
                row: cell_row,
                col: cell_col,
                value,
                formula,
            },
        );
        *max_row = Some(next_mr);
        *max_col = Some(next_mc);
        Ok(())
    };

    loop {
        match reader.read_event() {
            Ok(Event::Start(ref e)) => {
                let qname = e.name();
                let name = local_name_of(qname.as_ref());
                if !in_sheet_data {
                    if name == "sheetData" {
                        in_sheet_data = true;
                    }
                } else if !in_row {
                    if name == "row" {
                        in_row = true;
                        let parsed = attr_value(e, "r")?
                            .and_then(|r| r.trim().parse::<usize>().ok())
                            .and_then(|r| r.checked_sub(1));
                        current_row_idx = parsed.unwrap_or(next_row_idx);
                        if current_row_idx >= MAX_SHEET_ROWS {
                            return Err(XlsxError::new(
                                XlsxErrorCode::TooLarge,
                                "Worksheet dimensions exceed supported bounds",
                            ));
                        }
                        next_row_idx = current_row_idx.saturating_add(1);
                        next_col_idx = 0;
                    }
                } else if !in_cell {
                    if name == "c" {
                        in_cell = true;
                        let parsed = attr_value(e, "r")?.and_then(|r| parse_cell_ref(&r));
                        if let Some((r, c)) = parsed {
                            cell_row = r;
                            cell_col = c;
                        } else {
                            cell_row = current_row_idx;
                            cell_col = next_col_idx;
                        }
                        if cell_row >= MAX_SHEET_ROWS || cell_col >= MAX_SHEET_COLS {
                            return Err(XlsxError::new(
                                XlsxErrorCode::TooLarge,
                                "Worksheet dimensions exceed supported bounds",
                            ));
                        }
                        next_col_idx = cell_col.saturating_add(1);
                        cell_type = attr_value(e, "t")?.unwrap_or_default();
                        cell_child = CellChildTag::None;
                        in_is = false;
                        is_skip_depth = 0;
                        buf_f.clear();
                        buf_v.clear();
                        buf_is.clear();
                    }
                } else if !in_is {
                    match name {
                        "f" => cell_child = CellChildTag::Formula,
                        "v" => cell_child = CellChildTag::Value,
                        "is" => in_is = true,
                        _ => {}
                    }
                } else if is_skip_depth > 0 || name == "rPh" || name == "phoneticPr" {
                    is_skip_depth += 1;
                } else if name == "t" {
                    cell_child = CellChildTag::InlineText;
                }
            }
            Ok(Event::Empty(ref e)) => {
                let qname = e.name();
                let name = local_name_of(qname.as_ref());
                if in_sheet_data && !in_row && name == "row" {
                    let parsed = attr_value(e, "r")?
                        .and_then(|r| r.trim().parse::<usize>().ok())
                        .and_then(|r| r.checked_sub(1));
                    let row_idx = parsed.unwrap_or(next_row_idx);
                    if row_idx >= MAX_SHEET_ROWS {
                        return Err(XlsxError::new(
                            XlsxErrorCode::TooLarge,
                            "Worksheet dimensions exceed supported bounds",
                        ));
                    }
                    next_row_idx = row_idx.saturating_add(1);
                } else if in_row && !in_cell && name == "c" {
                    let parsed = attr_value(e, "r")?.and_then(|r| parse_cell_ref(&r));
                    let c = parsed.map_or(next_col_idx, |(_, col)| col);
                    if c >= MAX_SHEET_COLS {
                        return Err(XlsxError::new(
                            XlsxErrorCode::TooLarge,
                            "Worksheet dimensions exceed supported bounds",
                        ));
                    }
                    next_col_idx = c.saturating_add(1);
                }
            }
            Ok(Event::Text(ref e)) if in_cell && cell_child != CellChildTag::None => {
                let txt: &str = e.as_ref();
                match cell_child {
                    CellChildTag::Formula => buf_f.push_str(txt),
                    CellChildTag::Value => buf_v.push_str(txt),
                    CellChildTag::InlineText if is_skip_depth == 0 => buf_is.push_str(txt),
                    _ => {}
                }
            }
            Ok(Event::CData(ref e)) if in_cell && cell_child != CellChildTag::None => {
                let txt: &str = e.as_ref();
                match cell_child {
                    CellChildTag::Formula => buf_f.push_str(txt),
                    CellChildTag::Value => buf_v.push_str(txt),
                    CellChildTag::InlineText if is_skip_depth == 0 => buf_is.push_str(txt),
                    _ => {}
                }
            }
            Ok(Event::GeneralRef(ref e)) if in_cell && cell_child != CellChildTag::None => {
                match cell_child {
                    CellChildTag::Formula => push_general_ref(&mut buf_f, e)?,
                    CellChildTag::Value => push_general_ref(&mut buf_v, e)?,
                    CellChildTag::InlineText if is_skip_depth == 0 => {
                        push_general_ref(&mut buf_is, e)?
                    }
                    _ => {}
                }
            }
            Ok(Event::End(ref e)) => {
                let qname = e.name();
                let name = local_name_of(qname.as_ref());
                if in_cell {
                    if in_is {
                        if is_skip_depth > 0 {
                            is_skip_depth -= 1;
                        } else if name == "t" {
                            cell_child = CellChildTag::None;
                        } else if name == "is" {
                            in_is = false;
                            cell_child = CellChildTag::None;
                        }
                    } else if name == "f" || name == "v" {
                        cell_child = CellChildTag::None;
                    } else if name == "c" {
                        finish_cell(
                            cell_row,
                            cell_col,
                            &cell_type,
                            &buf_f,
                            &buf_v,
                            &buf_is,
                            &mut row_map,
                            &mut max_row,
                            &mut max_col,
                            &mut cell_count,
                            &mut cell_text_bytes,
                        )?;
                        in_cell = false;
                    }
                } else if in_row && name == "row" {
                    in_row = false;
                } else if in_sheet_data && name == "sheetData" {
                    in_sheet_data = false;
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => {
                return Err(XlsxError::new(
                    XlsxErrorCode::InvalidXlsx,
                    "Malformed XML inside .xlsx archive",
                ))
            }
            _ => {}
        }
    }

    let (Some(mr), Some(mc)) = (max_row, max_col) else {
        return Ok(Vec::new());
    };
    let grid_cells = (mr + 1).saturating_mul(mc + 1);
    if grid_cells > MAX_GRID_CELLS || grid_cells > *remaining_total_cells {
        return Err(XlsxError::new(
            XlsxErrorCode::TooLarge,
            "Worksheet cell grid exceeds supported bounds",
        ));
    }
    *remaining_total_cells -= grid_cells;

    let mut grid = Vec::with_capacity(mr + 1);
    for r in 0..=mr {
        let mut src_row = row_map.remove(&r);
        let mut out_row = Vec::with_capacity(mc + 1);
        for c in 0..=mc {
            if let Some(cell) = src_row.as_mut().and_then(|m| m.remove(&c)) {
                out_row.push(cell);
            } else {
                out_row.push(XlsxSheetCell {
                    row: r,
                    col: c,
                    value: String::new(),
                    formula: None,
                });
            }
        }
        grid.push(out_row);
    }
    Ok(grid)
}

pub fn read_xlsx_workbook(bytes: &[u8]) -> Result<XlsxWorkbook, XlsxError> {
    let entries = parse_central_directory(bytes)?;
    let mut budget = MAX_TOTAL_BYTES;

    let mut read_entry_xml = |path: &str| -> Result<Option<String>, XlsxError> {
        let key = normalize_zip_path(path).to_ascii_lowercase();
        let Some(entry) = entries.get(&key) else {
            return Ok(None);
        };
        let raw = extract_zip_entry(bytes, entry, &mut budget)?;
        Ok(Some(decode_utf8_safe_xml(&raw)?))
    };

    let mut workbook_path = "xl/workbook.xml".to_string();
    if let Some(root_rels_xml) = read_entry_xml("_rels/.rels")? {
        let root_rels = parse_rels(&root_rels_xml, "")?;
        for rel in root_rels.values() {
            if rel.type_uri.ends_with("/officeDocument") {
                workbook_path = rel.target.clone();
                break;
            }
        }
    }

    let workbook_xml = read_entry_xml(&workbook_path)?.ok_or_else(|| {
        XlsxError::new(
            XlsxErrorCode::InvalidXlsx,
            "Missing workbook.xml in .xlsx archive",
        )
    })?;

    let (wb_dir, wb_file) = split_dir_file(&workbook_path);
    let wb_rels_path = if wb_dir.is_empty() {
        format!("_rels/{wb_file}.rels")
    } else {
        format!("{wb_dir}/_rels/{wb_file}.rels")
    };
    let wb_rels = match read_entry_xml(&wb_rels_path)? {
        Some(xml) => parse_rels(&xml, wb_dir)?,
        None => HashMap::new(),
    };

    let mut shared_strings_path = if wb_dir.is_empty() {
        "sharedStrings.xml".to_string()
    } else {
        format!("{wb_dir}/sharedStrings.xml")
    };
    for rel in wb_rels.values() {
        if rel.type_uri.ends_with("/sharedStrings") {
            shared_strings_path = rel.target.clone();
            break;
        }
    }
    let shared_strings = match read_entry_xml(&shared_strings_path)? {
        Some(xml) => parse_shared_strings(&xml)?,
        None => Vec::new(),
    };

    let sheet_metas = parse_workbook_sheets(&workbook_xml)?;
    if sheet_metas.len() > MAX_SHEETS {
        return Err(XlsxError::new(
            XlsxErrorCode::TooLarge,
            "Workbook contains too many sheets",
        ));
    }

    let mut sheets = Vec::with_capacity(sheet_metas.len());
    let mut seen_paths = HashSet::new();
    let mut cell_budget = MAX_TOTAL_GRID_CELLS;

    for (idx, meta) in sheet_metas.iter().enumerate() {
        let rel = if meta.rid.is_empty() {
            None
        } else {
            wb_rels.get(&meta.rid)
        };
        if let Some(r) = rel {
            if !r.type_uri.is_empty() && !r.type_uri.ends_with("/worksheet") {
                continue;
            }
        }
        let sheet_path = match rel {
            Some(r) => r.target.clone(),
            None if wb_dir.is_empty() => format!("worksheets/sheet{}.xml", idx + 1),
            None => format!("{wb_dir}/worksheets/sheet{}.xml", idx + 1),
        };
        let norm_path = normalize_zip_path(&sheet_path).to_ascii_lowercase();
        if !seen_paths.insert(norm_path) {
            return Err(XlsxError::new(
                XlsxErrorCode::InvalidXlsx,
                format!("Duplicate worksheet reference {sheet_path}"),
            ));
        }

        let Some(sheet_xml) = read_entry_xml(&sheet_path)? else {
            if rel.is_some() {
                return Err(XlsxError::new(
                    XlsxErrorCode::InvalidXlsx,
                    format!("Missing worksheet file {sheet_path}"),
                ));
            }
            continue;
        };
        let rows = parse_worksheet(&sheet_xml, &shared_strings, &mut cell_budget)?;
        sheets.push(XlsxSheet {
            name: meta.name.clone(),
            rows,
        });
    }

    if sheets.is_empty() {
        return Err(XlsxError::new(
            XlsxErrorCode::InvalidXlsx,
            "Workbook contains no readable worksheets",
        ));
    }

    Ok(XlsxWorkbook { sheets })
}

/* ---------------- Writer ---------------- */

fn escape_xml(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        let code = ch as u32;
        if !(code == 9 || code == 10 || code == 13 || code >= 32) {
            continue;
        }
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

fn format_js_number(v: f64) -> String {
    if v == 0.0 {
        return "0".to_string();
    }
    if v.fract() == 0.0 && v.abs() < 1e15 {
        return format!("{:.0}", v);
    }
    let s = format!("{v}");
    s
}

fn build_zip(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut local_parts: Vec<u8> = Vec::new();
    let mut cd_parts: Vec<u8> = Vec::new();

    for (name, raw) in files {
        let name_bytes = name.as_bytes();
        let crc = crc32fast::hash(raw);
        let uncomp_size = raw.len() as u32;
        let deflated = miniz_oxide::deflate::compress_to_vec(raw, 6);
        let (method, payload): (u16, &[u8]) = if deflated.len() < raw.len() {
            (8, &deflated)
        } else {
            (0, raw)
        };
        let comp_size = payload.len() as u32;
        let offset = local_parts.len() as u32;

        // Local file header (30 bytes + name)
        local_parts.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        local_parts.extend_from_slice(&20u16.to_le_bytes());
        local_parts.extend_from_slice(&0x0800u16.to_le_bytes());
        local_parts.extend_from_slice(&method.to_le_bytes());
        local_parts.extend_from_slice(&0u16.to_le_bytes());
        local_parts.extend_from_slice(&0x5421u16.to_le_bytes());
        local_parts.extend_from_slice(&crc.to_le_bytes());
        local_parts.extend_from_slice(&comp_size.to_le_bytes());
        local_parts.extend_from_slice(&uncomp_size.to_le_bytes());
        local_parts.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        local_parts.extend_from_slice(&0u16.to_le_bytes());
        local_parts.extend_from_slice(name_bytes);
        local_parts.extend_from_slice(payload);

        // Central directory header (46 bytes + name)
        cd_parts.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        cd_parts.extend_from_slice(&20u16.to_le_bytes());
        cd_parts.extend_from_slice(&20u16.to_le_bytes());
        cd_parts.extend_from_slice(&0x0800u16.to_le_bytes());
        cd_parts.extend_from_slice(&method.to_le_bytes());
        cd_parts.extend_from_slice(&0u16.to_le_bytes());
        cd_parts.extend_from_slice(&0x5421u16.to_le_bytes());
        cd_parts.extend_from_slice(&crc.to_le_bytes());
        cd_parts.extend_from_slice(&comp_size.to_le_bytes());
        cd_parts.extend_from_slice(&uncomp_size.to_le_bytes());
        cd_parts.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        cd_parts.extend_from_slice(&0u16.to_le_bytes());
        cd_parts.extend_from_slice(&0u16.to_le_bytes());
        cd_parts.extend_from_slice(&0u16.to_le_bytes());
        cd_parts.extend_from_slice(&0u16.to_le_bytes());
        cd_parts.extend_from_slice(&0u32.to_le_bytes());
        cd_parts.extend_from_slice(&offset.to_le_bytes());
        cd_parts.extend_from_slice(name_bytes);
    }

    let cd_offset = local_parts.len() as u32;
    let cd_size = cd_parts.len() as u32;
    let count = files.len() as u16;

    let mut out = Vec::with_capacity(local_parts.len() + cd_parts.len() + 22);
    out.extend_from_slice(&local_parts);
    out.extend_from_slice(&cd_parts);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

#[derive(Clone, Debug, Deserialize)]
pub struct BuildXlsxInput {
    pub sheet_name: String,
    pub rows: Vec<Vec<XlsxWriteCell>>,
    #[serde(default)]
    pub col_widths: Option<Vec<usize>>,
}

pub fn build_xlsx_workbook(
    sheet_name: &str,
    rows: &[Vec<XlsxWriteCell>],
    col_widths: Option<&[usize]>,
) -> Vec<u8> {
    let cleaned_name: String = sheet_name
        .chars()
        .map(|c| match c {
            '\\' | '/' | '?' | '*' | '[' | ']' | ':' => ' ',
            _ => c,
        })
        .collect();
    let trimmed_name = cleaned_name.trim();
    let safe_sheet_name: String = if trimmed_name.is_empty() {
        "Fares".to_string()
    } else {
        trimmed_name.chars().take(31).collect()
    };

    let mut shared_strings: Vec<String> = Vec::new();
    let mut sst_map: HashMap<String, usize> = HashMap::new();
    let mut shared_string_refs: usize = 0;

    let mut intern_string = |s: &str| -> usize {
        shared_string_refs += 1;
        if let Some(&idx) = sst_map.get(s) {
            return idx;
        }
        let idx = shared_strings.len();
        shared_strings.push(s.to_string());
        sst_map.insert(s.to_string(), idx);
        idx
    };

    let mut row_xml = String::new();
    for (r, row) in rows.iter().enumerate() {
        let mut cells_xml = String::new();
        for (c, cell) in row.iter().enumerate() {
            let cell_ref = format!("{}{}", col_index_to_letters(c), r + 1);
            let style_idx = cell.style.unwrap_or_default().index();
            let s_attr = if style_idx > 0 {
                format!(r#" s="{style_idx}""#)
            } else {
                String::new()
            };

            if let Some(formula) = cell.formula.as_deref().filter(|f| !f.is_empty()) {
                let expr = formula.strip_prefix('=').unwrap_or(formula);
                match &cell.value {
                    Some(XlsxCellInputValue::Number(num)) if num.is_finite() => {
                        cells_xml.push_str(&format!(
                            r#"<c r="{cell_ref}"{s_attr}><f>{}</f><v>{}</v></c>"#,
                            escape_xml(expr),
                            format_js_number(*num),
                        ));
                    }
                    other => {
                        let cached = match other {
                            Some(XlsxCellInputValue::Text(t)) => t.as_str(),
                            Some(XlsxCellInputValue::Number(_)) | None => "",
                        };
                        cells_xml.push_str(&format!(
                            r#"<c r="{cell_ref}"{s_attr} t="str"><f>{}</f><v>{}</v></c>"#,
                            escape_xml(expr),
                            escape_xml(cached),
                        ));
                    }
                }
            } else {
                match &cell.value {
                    Some(XlsxCellInputValue::Number(num)) if num.is_finite() => {
                        cells_xml.push_str(&format!(
                            r#"<c r="{cell_ref}"{s_attr}><v>{}</v></c>"#,
                            format_js_number(*num),
                        ));
                    }
                    Some(XlsxCellInputValue::Text(txt)) if !txt.is_empty() => {
                        let idx = intern_string(txt);
                        cells_xml.push_str(&format!(
                            r#"<c r="{cell_ref}"{s_attr} t="s"><v>{idx}</v></c>"#,
                        ));
                    }
                    _ if style_idx > 0 => {
                        cells_xml.push_str(&format!(r#"<c r="{cell_ref}"{s_attr}/>"#));
                    }
                    _ => {}
                }
            }
        }
        if !cells_xml.is_empty() {
            row_xml.push_str(&format!(r#"<row r="{}">{cells_xml}</row>"#, r + 1));
        }
    }

    let cols_xml = match col_widths {
        Some(widths) if !widths.is_empty() => {
            let mut s = String::from("<cols>");
            for (i, &w) in widths.iter().enumerate() {
                let clamped = w.clamp(8, 60);
                let col_num = i + 1;
                s.push_str(&format!(
                    r#"<col min="{col_num}" max="{col_num}" width="{clamped}" customWidth="1"/>"#
                ));
            }
            s.push_str("</cols>");
            s
        }
        _ => String::new(),
    };

    let sheet_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetViews><sheetView workbookViewId="0"><pane xSplit="1" ySplit="1" topLeftCell="B2" activePane="bottomRight" state="frozen"/></sheetView></sheetViews>{cols_xml}<sheetData>{row_xml}</sheetData></worksheet>"#
    );

    let mut sst_items = String::new();
    for s in &shared_strings {
        let starts_ws = s.chars().next().is_some_and(|c| c.is_whitespace());
        let ends_ws = s.chars().next_back().is_some_and(|c| c.is_whitespace());
        let preserve = if starts_ws || ends_ws {
            r#" xml:space="preserve""#
        } else {
            ""
        };
        sst_items.push_str(&format!("<si><t{preserve}>{}</t></si>", escape_xml(s)));
    }
    let shared_strings_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><sst xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" count="{shared_string_refs}" uniqueCount="{}">{sst_items}</sst>"#,
        shared_strings.len()
    );

    let styles_xml = concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        r#"<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">"#,
        r#"<numFmts count="1"><numFmt numFmtId="164" formatCode="0.00"/></numFmts>"#,
        r#"<fonts count="3">"#,
        r#"<font><sz val="11"/><name val="Calibri"/></font>"#,
        r#"<font><b/><sz val="11"/><color rgb="FF1E293B"/><name val="Calibri"/></font>"#,
        r#"<font><i/><sz val="11"/><color rgb="FF64748B"/><name val="Calibri"/></font>"#,
        r#"</fonts>"#,
        r#"<fills count="5">"#,
        r#"<fill><patternFill patternType="none"/></fill>"#,
        r#"<fill><patternFill patternType="gray125"/></fill>"#,
        r#"<fill><patternFill patternType="solid"><fgColor rgb="FFEEF2FF"/></patternFill></fill>"#,
        r#"<fill><patternFill patternType="solid"><fgColor rgb="FFF8FAFC"/></patternFill></fill>"#,
        r#"<fill><patternFill patternType="solid"><fgColor rgb="FFF1F5F9"/></patternFill></fill>"#,
        r#"</fills>"#,
        r#"<borders count="2">"#,
        r#"<border><left/><right/><top/><bottom/><diagonal/></border>"#,
        r#"<border>"#,
        r#"<left style="thin"><color rgb="FFCBD5E1"/></left>"#,
        r#"<right style="thin"><color rgb="FFCBD5E1"/></right>"#,
        r#"<top style="thin"><color rgb="FFCBD5E1"/></top>"#,
        r#"<bottom style="thin"><color rgb="FFCBD5E1"/></bottom>"#,
        r#"<diagonal/></border>"#,
        r#"</borders>"#,
        r#"<cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs>"#,
        r#"<cellXfs count="5">"#,
        r#"<xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/>"#,
        r#"<xf numFmtId="0" fontId="1" fillId="2" borderId="1" xfId="0" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center"/></xf>"#,
        r#"<xf numFmtId="164" fontId="0" fillId="0" borderId="1" xfId="0" applyNumberFormat="1" applyBorder="1" applyAlignment="1"><alignment horizontal="right" vertical="center"/></xf>"#,
        r#"<xf numFmtId="164" fontId="0" fillId="3" borderId="1" xfId="0" applyNumberFormat="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="right" vertical="center"/></xf>"#,
        r#"<xf numFmtId="164" fontId="2" fillId="4" borderId="1" xfId="0" applyNumberFormat="1" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="right" vertical="center"/></xf>"#,
        r#"</cellXfs>"#,
        r#"</styleSheet>"#,
    );

    let workbook_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="{}" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
        escape_xml(&safe_sheet_name),
    );

    let workbook_rels_xml = concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
        r#"<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/>"#,
        r#"<Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>"#,
        r#"<Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/sharedStrings" Target="sharedStrings.xml"/>"#,
        r#"</Relationships>"#,
    );

    let root_rels_xml = concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
        r#"<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/>"#,
        r#"</Relationships>"#,
    );

    let content_types_xml = concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">"#,
        r#"<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>"#,
        r#"<Default Extension="xml" ContentType="application/xml"/>"#,
        r#"<Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>"#,
        r#"<Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>"#,
        r#"<Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>"#,
        r#"<Override PartName="/xl/sharedStrings.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sharedStrings+xml"/>"#,
        r#"</Types>"#,
    );

    build_zip(&[
        ("[Content_Types].xml", content_types_xml.as_bytes().to_vec()),
        ("_rels/.rels", root_rels_xml.as_bytes().to_vec()),
        ("xl/workbook.xml", workbook_xml.into_bytes()),
        (
            "xl/_rels/workbook.xml.rels",
            workbook_rels_xml.as_bytes().to_vec(),
        ),
        ("xl/styles.xml", styles_xml.as_bytes().to_vec()),
        ("xl/sharedStrings.xml", shared_strings_xml.into_bytes()),
        ("xl/worksheets/sheet1.xml", sheet_xml.into_bytes()),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_deflated_xlsx_with_cjk_formulas_and_control_char_stripping() {
        let bytes = build_xlsx_workbook(
            "Area: Fares/2026",
            &[
                vec![
                    XlsxWriteCell {
                        value: Some(XlsxCellInputValue::Text("Origin".into())),
                        formula: None,
                        style: Some(XlsxWriteStyle::Header),
                    },
                    XlsxWriteCell {
                        value: Some(XlsxCellInputValue::Text("八打灵 & PJ".into())),
                        formula: None,
                        style: Some(XlsxWriteStyle::Header),
                    },
                ],
                vec![
                    XlsxWriteCell {
                        value: Some(XlsxCellInputValue::Text("Safe\x00Text\x08Here!\tOK".into())),
                        formula: None,
                        style: Some(XlsxWriteStyle::Default),
                    },
                    XlsxWriteCell {
                        value: Some(XlsxCellInputValue::Number(15.5)),
                        formula: Some("IF(B2=\"\",\"\",B2)".into()),
                        style: Some(XlsxWriteStyle::Mirror),
                    },
                ],
            ],
            Some(&[24, 14]),
        );

        let wb = read_xlsx_workbook(&bytes).unwrap();
        assert_eq!(wb.sheets.len(), 1);
        assert_eq!(wb.sheets[0].name, "Area  Fares 2026");
        assert_eq!(wb.sheets[0].rows[0][1].value, "八打灵 & PJ");
        assert_eq!(wb.sheets[0].rows[1][0].value, "SafeTextHere!\tOK");
        assert_eq!(
            wb.sheets[0].rows[1][1].formula.as_deref(),
            Some("IF(B2=\"\",\"\",B2)")
        );
        assert_eq!(wb.sheets[0].rows[1][1].value, "15.5");
    }

    #[test]
    fn skips_ruby_phonetics_and_rejects_xxe_ole2_and_corrupt_zips() {
        assert_eq!(
            assert_safe_xlsx_xml("<!DOCTYPE lolz><a/>")
                .unwrap_err()
                .code,
            XlsxErrorCode::InvalidXlsx
        );
        assert_eq!(
            assert_safe_xlsx_xml("<!ENTITY x \"y\"><a/>")
                .unwrap_err()
                .code,
            XlsxErrorCode::InvalidXlsx
        );

        let ole2 = [0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1, 0, 0];
        assert_eq!(
            read_xlsx_workbook(&ole2).unwrap_err().code,
            XlsxErrorCode::LegacyXls
        );
        assert_eq!(
            read_xlsx_workbook(&[0x50, 0x4b, 0x03, 0x04, 1, 2, 3, 4])
                .unwrap_err()
                .code,
            XlsxErrorCode::InvalidXlsx
        );

        let sst = parse_shared_strings(
            r#"<sst xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><si><r><t>八打</t></r><r><t>灵</t></r><rPh sb="0" eb="2"><t>IGNORE</t></rPh></si></sst>"#,
        )
        .unwrap();
        assert_eq!(sst, vec!["八打灵".to_string()]);
    }

    #[test]
    fn rejects_shared_string_amplification_and_huge_empty_row_indices() {
        let huge_str = "A".repeat(128 * 1024);
        let shared = vec![huge_str];
        let mut cells = String::new();
        // 200 cells * 128 KiB = 25 MiB > MAX_TOTAL_CELL_TEXT_BYTES (20 MiB)
        for i in 1..=200 {
            cells.push_str(&format!("<c r=\"A{i}\" t=\"s\"><v>0</v></c>"));
        }
        let xml = format!(
            "<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData><row r=\"1\">{cells}</row></sheetData></worksheet>"
        );
        let mut budget = MAX_TOTAL_GRID_CELLS;
        let err = parse_worksheet(&xml, &shared, &mut budget).expect_err("must reject text OOM");
        assert_eq!(err.code, XlsxErrorCode::TooLarge);

        let wrap_xml = "<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData><row r=\"4294967295\"/><row><c><v>x</v></c></row></sheetData></worksheet>";
        let mut budget2 = MAX_TOTAL_GRID_CELLS;
        let err2 = parse_worksheet(wrap_xml, &[], &mut budget2)
            .expect_err("must reject out-of-bounds empty row index");
        assert_eq!(err2.code, XlsxErrorCode::TooLarge);
    }
}
