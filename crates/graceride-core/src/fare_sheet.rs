//! Pure-Rust CSV / XLSX matrix & route-list fare parser and diff classifier.
//! Mirrors every rule in `frontend/src/fareSheet.ts` so both browser WASM and mobile FFI share
//! one bounded, Excel/WPS/Google-Sheets-compatible parser.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::xlsx::{
    read_xlsx_workbook, XlsxError, XlsxErrorCode, XlsxSheetCell, MAX_FILE_BYTES, MAX_GRID_CELLS,
    MAX_SHEET_COLS, MAX_SHEET_ROWS,
};

pub const MAX_FARE_FILE_BYTES: usize = MAX_FILE_BYTES;
pub const MAX_AREA_NAME_CHARS: usize = 80;
pub const MAX_FARE_CENTS: i64 = 50_000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FareAreaInput {
    pub id: i64,
    pub name: String,
    #[serde(default = "default_true")]
    pub active: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FareAreaRef {
    pub id: i64,
    #[serde(default)]
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExistingAreaFareInput {
    pub area_a: FareAreaRef,
    pub area_b: FareAreaRef,
    pub amount_cents: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FareSheetLayout {
    Matrix,
    List,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FareImportRowStatus {
    New,
    Update,
    Unchanged,
    UnknownArea,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedFareRow {
    pub area_a_name: String,
    pub area_b_name: String,
    pub area_a_exists: bool,
    pub area_b_exists: bool,
    pub area_a_id: Option<i64>,
    pub area_b_id: Option<i64>,
    pub current_cents: Option<i64>,
    pub amount_cents: i64,
    pub status: FareImportRowStatus,
    pub source_row: usize,
    pub source_col: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FareIssueKind {
    InvalidAmount,
    Conflict,
    MissingArea,
    InvalidAreaName,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FareParseIssue {
    pub kind: FareIssueKind,
    pub row: usize,
    pub col: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub route: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_cents: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub second_cents: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedFareSheet {
    pub layout: FareSheetLayout,
    pub rows: Vec<ParsedFareRow>,
    pub issues: Vec<FareParseIssue>,
    pub unknown_areas: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedNamedFareSheet {
    pub name: String,
    pub parsed: ParsedFareSheet,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FareWorkbookParseResult {
    pub file_name: String,
    pub sheets: Vec<ParsedNamedFareSheet>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ParsedFareAmount {
    Blank,
    Ok { cents: i64 },
    Invalid,
}

fn pair_id_key(a: i64, b: i64) -> (i64, i64) {
    if a <= b {
        (a, b)
    } else {
        (b, a)
    }
}

pub fn normalize_area_name(s: &str) -> String {
    let mut out = String::new();
    for word in s.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    out
}

pub fn area_lookup_key(s: &str) -> String {
    normalize_area_name(s).to_ascii_lowercase()
}

pub fn is_valid_area_name(s: &str) -> bool {
    let norm = normalize_area_name(s);
    if norm.is_empty() || norm.chars().count() > MAX_AREA_NAME_CHARS {
        return false;
    }
    !norm.chars().any(char::is_control)
}

fn detect_delimiter(text: &str) -> char {
    let mut line_has_delim = false;
    let mut commas = 0usize;
    let mut tabs = 0usize;
    let mut semis = 0usize;
    let mut in_quotes = false;
    let bytes = text.as_bytes();
    let mut i = 0usize;

    while i < bytes.len() {
        let ch = bytes[i];
        if ch == b'"' {
            if in_quotes && bytes.get(i + 1) == Some(&b'"') {
                i += 2;
                continue;
            }
            in_quotes = !in_quotes;
            i += 1;
            continue;
        }
        if !in_quotes {
            match ch {
                b',' => {
                    commas += 1;
                    line_has_delim = true;
                }
                b'\t' => {
                    tabs += 1;
                    line_has_delim = true;
                }
                b';' => {
                    semis += 1;
                    line_has_delim = true;
                }
                b'\r' | b'\n' if line_has_delim => break,
                _ => {}
            }
        }
        i += 1;
    }

    if tabs > commas && tabs >= semis {
        '\t'
    } else if semis > commas && semis > tabs {
        ';'
    } else {
        ','
    }
}

/// Parses RFC-4180 CSV/TSV/semicolon-separated text (preserving quoted newlines and UTF-8 BOM).
pub fn parse_csv(raw_text: &str) -> Vec<Vec<String>> {
    let text = raw_text.strip_prefix('\u{FEFF}').unwrap_or(raw_text);
    if text.trim().is_empty() {
        return Vec::new();
    }
    let delim = detect_delimiter(text);

    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut at_field_start = true;
    let mut chars = text.chars().peekable();

    while let Some(ch) = chars.next() {
        if in_quotes {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(ch);
            }
            continue;
        }

        if at_field_start && ch == '"' {
            in_quotes = true;
            at_field_start = false;
            continue;
        }

        if ch == delim {
            row.push(std::mem::take(&mut field));
            at_field_start = true;
            continue;
        }

        if ch == '\r' || ch == '\n' {
            if ch == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
            }
            row.push(std::mem::take(&mut field));
            rows.push(std::mem::take(&mut row));
            at_field_start = true;
            continue;
        }

        field.push(ch);
        at_field_start = false;
    }

    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }

    while rows
        .last()
        .is_some_and(|r| r.iter().all(|cell| cell.is_empty()))
    {
        rows.pop();
    }

    rows
}

fn is_blank_marker(raw: &str) -> bool {
    raw.is_empty()
        || raw == "-"
        || raw.eq_ignore_ascii_case("n/a")
        || raw.eq_ignore_ascii_case("na")
        || raw.eq_ignore_ascii_case("none")
        || raw.eq_ignore_ascii_case("not set")
        || raw.eq_ignore_ascii_case("unset")
        || matches!(
            raw,
            "\u{2014}"
                | "\u{2013}"
                | "\u{672a}\u{8bbe}\u{5b9a}"
                | "\u{672a}\u{8a2d}\u{5b9a}"
                | "\u{672a}\u{8bbe}\u{7f6e}"
                | "\u{672a}\u{8a2d}\u{7f6e}"
                | "\u{65e0}"
                | "\u{7121}"
        )
}

/// Parses Ringgit Malaysia values (`"RM 15.50"`, `"MYR12"`, `"15"`, blank markers -> `Blank`).
pub fn parse_fare_amount_rm(raw: &str) -> ParsedFareAmount {
    let trimmed = raw.trim();
    if is_blank_marker(trimmed) {
        return ParsedFareAmount::Blank;
    }

    let bytes = trimmed.as_bytes();
    let stripped = if bytes
        .get(..3)
        .is_some_and(|b| b.eq_ignore_ascii_case(b"myr"))
    {
        trimmed[3..].trim()
    } else if bytes
        .get(..2)
        .is_some_and(|b| b.eq_ignore_ascii_case(b"rm"))
    {
        trimmed[2..].trim()
    } else {
        trimmed
    };
    if is_blank_marker(stripped) {
        return ParsedFareAmount::Blank;
    }

    let (int_part, frac_part) = if let Some((i, f)) = stripped.split_once('.') {
        (i, Some(f))
    } else {
        (stripped, None)
    };
    if int_part.is_empty() || !int_part.bytes().all(|b| b.is_ascii_digit()) {
        return ParsedFareAmount::Invalid;
    }
    let Ok(ringgit) = int_part.parse::<i64>() else {
        return ParsedFareAmount::Invalid;
    };
    if ringgit > 500 {
        return ParsedFareAmount::Invalid;
    }
    let (sen, carry): (i64, i64) = match frac_part {
        None => (0, 0),
        Some(f) => {
            if f.is_empty() || !f.bytes().all(|b| b.is_ascii_digit()) {
                return ParsedFareAmount::Invalid;
            }
            let b = f.as_bytes();
            let d0 = i64::from(b[0] - b'0');
            let d1 = if b.len() >= 2 {
                i64::from(b[1] - b'0')
            } else {
                0
            };
            let tail = if b.len() > 2 { &b[2..] } else { &[] };
            let carry = if tail.is_empty()
                || tail.iter().all(|&c| c == b'0')
                || (tail.len() >= 4
                    && (&tail[..4] == b"0000"
                        || (&tail[..3] == b"000"
                            && tail[3] == b'1'
                            && tail[4..].iter().all(|&c| c == b'0'))))
            {
                0
            } else if tail.len() >= 4 && &tail[..4] == b"9999" {
                1
            } else {
                return ParsedFareAmount::Invalid;
            };
            (d0 * 10 + d1, carry)
        }
    };
    let Some(cents) = ringgit
        .checked_mul(100)
        .and_then(|v| v.checked_add(sen))
        .and_then(|v| v.checked_add(carry))
    else {
        return ParsedFareAmount::Invalid;
    };
    if !(0..=MAX_FARE_CENTS).contains(&cents) {
        return ParsedFareAmount::Invalid;
    }
    ParsedFareAmount::Ok { cents }
}

fn is_from_header_alias(tok: &str) -> bool {
    matches!(
        tok,
        "from"
            | "origin"
            | "area a"
            | "area 1"
            | "area1"
            | "from area"
            | "pickup"
            | "pickup area"
            | "\u{51fa}\u{53d1}\u{5730}\u{533a}"
            | "\u{8d77}\u{70b9}"
            | "\u{5730}\u{533a}1"
            | "\u{5730}\u{533a}a"
            | "\u{4e0a}\u{8f66}\u{5730}\u{533a}"
    )
}

fn is_to_header_alias(tok: &str) -> bool {
    matches!(
        tok,
        "to" | "dest"
            | "destination"
            | "area b"
            | "area 2"
            | "area2"
            | "to area"
            | "other area"
            | "event area"
            | "dropoff"
            | "\u{5230}\u{8fbe}\u{5730}\u{533a}"
            | "\u{76ee}\u{7684}\u{5730}\u{533a}"
            | "\u{7ec8}\u{70b9}"
            | "\u{5730}\u{533a}2"
            | "\u{5730}\u{533a}b"
            | "\u{6d3b}\u{52a8}\u{5730}\u{533a}"
            | "\u{53e6}\u{4e00}\u{5730}\u{533a}"
    )
}

fn is_fare_header_alias(tok: &str) -> bool {
    matches!(
        tok,
        "fare"
            | "amount"
            | "price"
            | "rate"
            | "rm"
            | "myr"
            | "fare rm"
            | "fare myr"
            | "amount rm"
            | "amount myr"
            | "price rm"
            | "rate rm"
            | "rate myr"
            | "\u{8f66}\u{8d39}"
            | "\u{91d1}\u{989d}"
            | "\u{8d39}\u{7528}"
            | "\u{4ef7}\u{683c}"
            | "\u{8f66}\u{8d39} rm"
            | "\u{91d1}\u{989d} rm"
            | "\u{8d39}\u{7528} rm"
    )
}

fn normalize_header_token(s: &str) -> String {
    let mapped: String = s
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| match c {
            '_' | '(' | ')' | '[' | ']' => ' ',
            _ => c,
        })
        .collect();
    normalize_area_name(&mapped)
}

fn parse_cell_ref(raw: &str) -> Option<(usize, usize)> {
    let trimmed = raw.trim();
    let split = trimmed.find(|c: char| !c.is_ascii_alphabetic())?;
    let letters = &trimmed[..split];
    let digits = &trimmed[split..];
    if letters.is_empty() || digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let mut col: usize = 0;
    for b in letters.bytes() {
        let up = b.to_ascii_uppercase();
        if !up.is_ascii_uppercase() {
            return None;
        }
        col = col.checked_mul(26)?.checked_add((up - b'A') as usize + 1)?;
    }
    let row_1: usize = digits.parse().ok()?;
    if col == 0 || row_1 == 0 {
        return None;
    }
    Some((row_1 - 1, col - 1))
}

fn parse_transpose_mirror_ref(formula: &str) -> Option<(usize, usize)> {
    let cleaned: String = formula
        .trim()
        .trim_start_matches('=')
        .chars()
        .filter(|&c| c != '$')
        .collect();
    let trimmed = cleaned.trim();
    if let Some(direct) = parse_cell_ref(trimmed) {
        return Some(direct);
    }

    // Match: IF(A1="","",A1) case-insensitively with optional whitespace.
    let upper = trimmed.to_ascii_uppercase();
    let rest = upper.strip_prefix("IF")?.trim_start();
    let rest = rest.strip_prefix('(')?.strip_suffix(')')?.trim();
    let (cond, tail) = rest.split_once(',')?;
    let (lhs, rhs) = cond.split_once('=')?;
    if rhs.trim() != "\"\"" {
        return None;
    }
    let (empty_branch, ref_branch) = tail.split_once(',')?;
    if empty_branch.trim() != "\"\"" {
        return None;
    }
    let left_ref = lhs.trim();
    let right_ref = ref_branch.trim();
    if left_ref != right_ref {
        return None;
    }
    parse_cell_ref(left_ref)
}

fn trim_outer_empty(cells: &[Vec<XlsxSheetCell>]) -> Vec<Vec<XlsxSheetCell>> {
    let non_empty_rows: Vec<&Vec<XlsxSheetCell>> = cells
        .iter()
        .filter(|row| {
            row.iter()
                .any(|c| !c.value.trim().is_empty() || c.formula.is_some())
        })
        .collect();
    if non_empty_rows.is_empty() {
        return Vec::new();
    }

    let max_len = non_empty_rows.iter().map(|r| r.len()).max().unwrap_or(0);
    let mut first_col = max_len;
    let mut last_col: isize = -1;
    for row in &non_empty_rows {
        for (c, cell) in row.iter().enumerate() {
            if !cell.value.trim().is_empty() || cell.formula.is_some() {
                if c < first_col {
                    first_col = c;
                }
                if (c as isize) > last_col {
                    last_col = c as isize;
                }
            }
        }
    }
    if last_col < first_col as isize {
        return Vec::new();
    }
    let last_col = last_col as usize;
    let width = last_col - first_col + 1;
    if non_empty_rows.len() > MAX_SHEET_ROWS
        || width > MAX_SHEET_COLS
        || non_empty_rows.len().saturating_mul(width) > MAX_GRID_CELLS
    {
        return Vec::new();
    }

    let mut trimmed: Vec<Vec<XlsxSheetCell>> = non_empty_rows
        .into_iter()
        .map(|row| {
            let base_row = row.first().map(|c| c.row).unwrap_or(0);
            let base_col = row.get(first_col).map(|c| c.col).unwrap_or(first_col);
            let mut slice = Vec::with_capacity(last_col - first_col + 1);
            for c in first_col..=last_col {
                if let Some(existing) = row.get(c) {
                    slice.push(existing.clone());
                } else {
                    slice.push(XlsxSheetCell {
                        row: base_row,
                        col: base_col + (c - first_col),
                        value: String::new(),
                        formula: None,
                    });
                }
            }
            slice
        })
        .collect();

    while trimmed.len() >= 3
        && !trimmed[0][0].value.trim().is_empty()
        && trimmed[0]
            .iter()
            .filter(|c| !c.value.trim().is_empty())
            .count()
            == 1
        && trimmed[1]
            .iter()
            .filter(|c| !c.value.trim().is_empty())
            .count()
            >= 2
    {
        trimmed.remove(0);
    }

    trimmed
}

fn detect_layout(grid: &[Vec<XlsxSheetCell>]) -> (FareSheetLayout, bool) {
    let col_count = grid.first().map(|r| r.len()).unwrap_or(0);
    if col_count != 3 {
        return (FareSheetLayout::Matrix, true);
    }

    let h0 = normalize_header_token(&grid[0][0].value);
    let h1 = normalize_header_token(&grid[0][1].value);
    let h2 = normalize_header_token(&grid[0][2].value);
    if is_from_header_alias(&h0) && is_to_header_alias(&h1) && is_fare_header_alias(&h2) {
        return (FareSheetLayout::List, true);
    }

    let is_two_area_matrix = grid.len() >= 3
        && !grid[0][1].value.trim().is_empty()
        && !grid[0][2].value.trim().is_empty()
        && area_lookup_key(&grid[0][1].value) == area_lookup_key(&grid[1][0].value)
        && area_lookup_key(&grid[0][2].value) == area_lookup_key(&grid[2][0].value);
    if is_two_area_matrix {
        return (FareSheetLayout::Matrix, true);
    }

    if matches!(
        parse_fare_amount_rm(&grid[0][2].value),
        ParsedFareAmount::Ok { .. }
    ) && is_valid_area_name(&grid[0][0].value)
        && is_valid_area_name(&grid[0][1].value)
    {
        return (FareSheetLayout::List, false);
    }

    (FareSheetLayout::Matrix, true)
}

struct SeenRoute {
    area_a_name: String,
    area_b_name: String,
    amount_cents: i64,
    source_row: usize,
    source_col: usize,
}

#[allow(clippy::too_many_arguments)]
fn record_route(
    area_by_key: &HashMap<String, FareAreaInput>,
    issues: &mut Vec<FareParseIssue>,
    seen_order: &mut Vec<String>,
    seen_routes: &mut HashMap<String, SeenRoute>,
    raw_a: &str,
    raw_b: &str,
    cents: i64,
    row1: usize,
    col1: usize,
) {
    let norm_a = normalize_area_name(raw_a);
    let norm_b = normalize_area_name(raw_b);
    let key_a = area_lookup_key(&norm_a);
    let key_b = area_lookup_key(&norm_b);
    let disp_a = area_by_key
        .get(&key_a)
        .map(|a| a.name.clone())
        .unwrap_or(norm_a);
    let disp_b = area_by_key
        .get(&key_b)
        .map(|a| a.name.clone())
        .unwrap_or(norm_b);
    let route_key = if key_a <= key_b {
        format!("{key_a}\0{key_b}")
    } else {
        format!("{key_b}\0{key_a}")
    };

    if let Some(prev) = seen_routes.get(&route_key) {
        if prev.amount_cents != cents {
            issues.push(FareParseIssue {
                kind: FareIssueKind::Conflict,
                row: row1,
                col: col1,
                raw: None,
                route: Some(if disp_a == disp_b {
                    disp_a
                } else {
                    format!("{disp_a} \u{2194} {disp_b}")
                }),
                first_cents: Some(prev.amount_cents),
                second_cents: Some(cents),
            });
        }
        return;
    }

    seen_order.push(route_key.clone());
    seen_routes.insert(
        route_key,
        SeenRoute {
            area_a_name: disp_a,
            area_b_name: disp_b,
            amount_cents: cents,
            source_row: row1,
            source_col: col1,
        },
    );
}

/// Parses a trimmed/untrimmed 2D spreadsheet grid (matrix or list layout) against known areas and fares.
pub fn parse_fare_grid(
    raw_cells: &[Vec<XlsxSheetCell>],
    all_areas: &[FareAreaInput],
    existing_fares: &[ExistingAreaFareInput],
) -> ParsedFareSheet {
    let grid = trim_outer_empty(raw_cells);
    if grid.is_empty() {
        return ParsedFareSheet {
            layout: FareSheetLayout::Matrix,
            rows: Vec::new(),
            issues: Vec::new(),
            unknown_areas: Vec::new(),
        };
    }

    let mut sorted_areas = all_areas.to_vec();
    sorted_areas.sort_by_key(|a| std::cmp::Reverse(a.active));
    let mut area_by_key: HashMap<String, FareAreaInput> = HashMap::new();
    for area in sorted_areas {
        area_by_key
            .entry(area_lookup_key(&area.name))
            .or_insert(area);
    }

    let mut fare_by_pair_id: HashMap<(i64, i64), i64> = HashMap::new();
    for f in existing_fares {
        fare_by_pair_id.insert(pair_id_key(f.area_a.id, f.area_b.id), f.amount_cents);
    }

    let (layout, has_header) = detect_layout(&grid);
    let mut issues: Vec<FareParseIssue> = Vec::new();
    let mut seen_order: Vec<String> = Vec::new();
    let mut seen_routes: HashMap<String, SeenRoute> = HashMap::new();

    if layout == FareSheetLayout::List {
        let start_row = usize::from(has_header);
        for (r, row) in grid.iter().enumerate().skip(start_row) {
            let empty_cell = |col: usize| XlsxSheetCell {
                row: r,
                col,
                value: String::new(),
                formula: None,
            };
            let c0 = row.first().cloned().unwrap_or_else(|| empty_cell(0));
            let c1 = row.get(1).cloned().unwrap_or_else(|| empty_cell(1));
            let c2 = row.get(2).cloned().unwrap_or_else(|| empty_cell(2));
            let a = normalize_area_name(&c0.value);
            let b = normalize_area_name(&c1.value);
            let parsed = parse_fare_amount_rm(&c2.value);

            if a.is_empty() && b.is_empty() && parsed == ParsedFareAmount::Blank {
                continue;
            }
            if parsed == ParsedFareAmount::Blank {
                continue;
            }
            if a.is_empty() || b.is_empty() {
                issues.push(FareParseIssue {
                    kind: FareIssueKind::MissingArea,
                    row: c0.row + 1,
                    col: (if a.is_empty() { c0.col } else { c1.col }) + 1,
                    raw: None,
                    route: None,
                    first_cents: None,
                    second_cents: None,
                });
                continue;
            }
            if !is_valid_area_name(&a) || !is_valid_area_name(&b) {
                issues.push(FareParseIssue {
                    kind: FareIssueKind::InvalidAreaName,
                    row: c0.row + 1,
                    col: (if !is_valid_area_name(&a) {
                        c0.col
                    } else {
                        c1.col
                    }) + 1,
                    raw: Some(if !is_valid_area_name(&a) { a } else { b }),
                    route: None,
                    first_cents: None,
                    second_cents: None,
                });
                continue;
            }
            match parsed {
                ParsedFareAmount::Invalid => {
                    issues.push(FareParseIssue {
                        kind: FareIssueKind::InvalidAmount,
                        row: c2.row + 1,
                        col: c2.col + 1,
                        raw: Some(c2.value.clone()),
                        route: Some(if a == b {
                            a
                        } else {
                            format!("{a} \u{2194} {b}")
                        }),
                        first_cents: None,
                        second_cents: None,
                    });
                }
                ParsedFareAmount::Ok { cents } => {
                    record_route(
                        &area_by_key,
                        &mut issues,
                        &mut seen_order,
                        &mut seen_routes,
                        &a,
                        &b,
                        cents,
                        c2.row + 1,
                        c2.col + 1,
                    );
                }
                ParsedFareAmount::Blank => {}
            }
        }
    } else {
        let header_row = &grid[0];
        let mut row_label_by_sheet_row: HashMap<usize, String> = HashMap::new();
        let mut col_header_by_sheet_col: HashMap<usize, String> = HashMap::new();
        let col_count = header_row.len();
        let mut col_names: Vec<String> = Vec::with_capacity(col_count);
        let mut col_keys: Vec<String> = Vec::with_capacity(col_count);
        let mut col_valid: Vec<bool> = Vec::with_capacity(col_count);
        for (c, cell) in header_row.iter().enumerate() {
            let name = normalize_area_name(&cell.value);
            let key = area_lookup_key(&name);
            let valid = is_valid_area_name(&name);
            if c > 0 {
                col_header_by_sheet_col.insert(cell.col, key.clone());
            }
            col_names.push(name);
            col_keys.push(key);
            col_valid.push(valid);
        }
        for row in grid.iter().skip(1) {
            row_label_by_sheet_row.insert(
                row[0].row,
                area_lookup_key(&normalize_area_name(&row[0].value)),
            );
        }

        for row in grid.iter().skip(1) {
            let from_name = normalize_area_name(&row[0].value);
            let from_key = area_lookup_key(&from_name);
            let from_valid = is_valid_area_name(&from_name);
            for c in 1..col_count {
                let cell = &row[c];
                let to_name = &col_names[c];

                if let Some(formula) = cell.formula.as_deref() {
                    if let Some((mr, mc)) = parse_transpose_mirror_ref(formula) {
                        if let (Some(target_from_key), Some(target_to_key)) = (
                            row_label_by_sheet_row.get(&mr),
                            col_header_by_sheet_col.get(&mc),
                        ) {
                            if *target_from_key == col_keys[c] && *target_to_key == from_key {
                                continue;
                            }
                        }
                    }
                }

                let parsed = parse_fare_amount_rm(&cell.value);
                if parsed == ParsedFareAmount::Blank {
                    continue;
                }
                if from_name.is_empty() || to_name.is_empty() {
                    issues.push(FareParseIssue {
                        kind: FareIssueKind::MissingArea,
                        row: cell.row + 1,
                        col: cell.col + 1,
                        raw: Some(cell.value.clone()),
                        route: None,
                        first_cents: None,
                        second_cents: None,
                    });
                    continue;
                }
                if !from_valid || !col_valid[c] {
                    issues.push(FareParseIssue {
                        kind: FareIssueKind::InvalidAreaName,
                        row: cell.row + 1,
                        col: cell.col + 1,
                        raw: Some(if !from_valid {
                            from_name.clone()
                        } else {
                            to_name.clone()
                        }),
                        route: None,
                        first_cents: None,
                        second_cents: None,
                    });
                    continue;
                }
                match parsed {
                    ParsedFareAmount::Invalid => {
                        issues.push(FareParseIssue {
                            kind: FareIssueKind::InvalidAmount,
                            row: cell.row + 1,
                            col: cell.col + 1,
                            raw: Some(cell.value.clone()),
                            route: Some(if from_name == *to_name {
                                from_name.clone()
                            } else {
                                format!("{from_name} \u{2194} {to_name}")
                            }),
                            first_cents: None,
                            second_cents: None,
                        });
                    }
                    ParsedFareAmount::Ok { cents } => {
                        record_route(
                            &area_by_key,
                            &mut issues,
                            &mut seen_order,
                            &mut seen_routes,
                            &from_name,
                            to_name,
                            cents,
                            cell.row + 1,
                            cell.col + 1,
                        );
                    }
                    ParsedFareAmount::Blank => {}
                }
            }
        }
    }

    let mut rows = Vec::with_capacity(seen_order.len());
    let mut unknown_seen: HashSet<String> = HashSet::new();
    let mut unknown_areas: Vec<String> = Vec::new();

    for key in seen_order {
        let Some(item) = seen_routes.remove(&key) else {
            continue;
        };
        let key_a = area_lookup_key(&item.area_a_name);
        let key_b = area_lookup_key(&item.area_b_name);
        let area_a = area_by_key.get(&key_a);
        let area_b = area_by_key.get(&key_b);
        if area_a.is_none() && unknown_seen.insert(key_a) {
            unknown_areas.push(item.area_a_name.clone());
        }
        if area_b.is_none() && unknown_seen.insert(key_b) {
            unknown_areas.push(item.area_b_name.clone());
        }

        let (current_cents, status) = match (area_a, area_b) {
            (Some(a), Some(b)) => {
                let existing = fare_by_pair_id.get(&pair_id_key(a.id, b.id)).copied();
                let st = match existing {
                    None => FareImportRowStatus::New,
                    Some(cur) if cur == item.amount_cents => FareImportRowStatus::Unchanged,
                    Some(_) => FareImportRowStatus::Update,
                };
                (existing, st)
            }
            _ => (None, FareImportRowStatus::UnknownArea),
        };

        rows.push(ParsedFareRow {
            area_a_name: item.area_a_name,
            area_b_name: item.area_b_name,
            area_a_exists: area_a.is_some(),
            area_b_exists: area_b.is_some(),
            area_a_id: area_a.map(|a| a.id),
            area_b_id: area_b.map(|b| b.id),
            current_cents,
            amount_cents: item.amount_cents,
            status,
            source_row: item.source_row,
            source_col: item.source_col,
        });
    }

    ParsedFareSheet {
        layout,
        rows,
        issues,
        unknown_areas,
    }
}

fn is_zip_signature(bytes: &[u8]) -> bool {
    bytes.len() >= 4
        && bytes[0] == 0x50
        && bytes[1] == 0x4b
        && matches!((bytes[2], bytes[3]), (0x03, 0x04) | (0x05, 0x06))
}

fn is_ole2_signature(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1])
}

/// Parses an uploaded `.csv` or `.xlsx` fare file end-to-end with size/OLE2/XXE guards.
pub fn parse_fare_file(
    bytes: &[u8],
    file_name: &str,
    all_areas: &[FareAreaInput],
    existing_fares: &[ExistingAreaFareInput],
) -> Result<FareWorkbookParseResult, XlsxError> {
    if bytes.len() > MAX_FARE_FILE_BYTES {
        return Err(XlsxError::new(
            XlsxErrorCode::TooLarge,
            "File exceeds the 5 MB limit",
        ));
    }

    let lower_name = file_name.to_ascii_lowercase();
    if is_ole2_signature(bytes) || lower_name.ends_with(".xls") {
        return Err(XlsxError::new(
            XlsxErrorCode::LegacyXls,
            "Legacy .xls files must be saved as .xlsx or .csv",
        ));
    }

    if is_zip_signature(bytes) || lower_name.ends_with(".xlsx") {
        let wb = read_xlsx_workbook(bytes)?;
        let sheets = wb
            .sheets
            .into_iter()
            .map(|s| ParsedNamedFareSheet {
                name: s.name,
                parsed: parse_fare_grid(&s.rows, all_areas, existing_fares),
            })
            .collect();
        return Ok(FareWorkbookParseResult {
            file_name: file_name.to_string(),
            sheets,
        });
    }

    let text = String::from_utf8_lossy(bytes);
    let csv_rows = parse_csv(&text);
    if csv_rows.len() > MAX_SHEET_ROWS {
        return Err(XlsxError::new(
            XlsxErrorCode::TooLarge,
            "CSV rows exceed supported bounds",
        ));
    }
    let mut non_empty_rows = 0usize;
    let mut max_cols = 0usize;
    for row in &csv_rows {
        if row.len() > MAX_SHEET_COLS {
            return Err(XlsxError::new(
                XlsxErrorCode::TooLarge,
                "CSV columns exceed supported bounds",
            ));
        }
        if row.iter().any(|v| !v.trim().is_empty()) {
            non_empty_rows += 1;
            max_cols = max_cols.max(row.len());
        }
    }
    if non_empty_rows.saturating_mul(max_cols) > MAX_GRID_CELLS {
        return Err(XlsxError::new(
            XlsxErrorCode::TooLarge,
            "CSV cell grid exceeds supported bounds",
        ));
    }
    let grid: Vec<Vec<XlsxSheetCell>> = csv_rows
        .into_iter()
        .enumerate()
        .map(|(r, row)| {
            row.into_iter()
                .enumerate()
                .map(|(c, value)| XlsxSheetCell {
                    row: r,
                    col: c,
                    value,
                    formula: None,
                })
                .collect()
        })
        .collect();
    Ok(FareWorkbookParseResult {
        file_name: file_name.to_string(),
        sheets: vec![ParsedNamedFareSheet {
            name: file_name.to_string(),
            parsed: parse_fare_grid(&grid, all_areas, existing_fares),
        }],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xlsx::{build_xlsx_workbook, XlsxCellInputValue, XlsxWriteCell, XlsxWriteStyle};

    fn sample_areas() -> Vec<FareAreaInput> {
        vec![
            FareAreaInput {
                id: 1,
                name: "UT".into(),
                active: true,
            },
            FareAreaInput {
                id: 2,
                name: "KK".into(),
                active: true,
            },
            FareAreaInput {
                id: 3,
                name: "Pacific/RM".into(),
                active: true,
            },
            FareAreaInput {
                id: 4,
                name: "八打灵".into(),
                active: true,
            },
        ]
    }

    fn sample_fares() -> Vec<ExistingAreaFareInput> {
        vec![ExistingAreaFareInput {
            area_a: FareAreaRef {
                id: 1,
                name: "UT".into(),
            },
            area_b: FareAreaRef {
                id: 2,
                name: "KK".into(),
            },
            amount_cents: 1500,
        }]
    }

    #[test]
    fn parses_csv_with_bom_quotes_and_delimiters() {
        let rows = parse_csv("\u{FEFF}\"From\",To,Fare\r\nUT,\"KK, Sabah\",RM 15.50\r\n");
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0], vec!["From", "To", "Fare"]);
        assert_eq!(rows[1], vec!["UT", "KK, Sabah", "RM 15.50"]);

        let tsv = parse_csv("UT\tKK\t12.00\n");
        assert_eq!(tsv, vec![vec!["UT", "KK", "12.00"]]);
    }

    #[test]
    fn parses_rm_amounts_and_rejects_bad_values() {
        assert_eq!(parse_fare_amount_rm("-"), ParsedFareAmount::Blank);
        assert_eq!(parse_fare_amount_rm("RM -"), ParsedFareAmount::Blank);
        assert_eq!(parse_fare_amount_rm("none"), ParsedFareAmount::Blank);
        assert_eq!(parse_fare_amount_rm("未设定"), ParsedFareAmount::Blank);
        assert_eq!(parse_fare_amount_rm("未设置"), ParsedFareAmount::Blank);
        assert_eq!(parse_fare_amount_rm("无"), ParsedFareAmount::Blank);
        assert_eq!(
            parse_fare_amount_rm("RM 15.50"),
            ParsedFareAmount::Ok { cents: 1550 }
        );
        assert_eq!(
            parse_fare_amount_rm("MYR 0"),
            ParsedFareAmount::Ok { cents: 0 }
        );
        assert_eq!(
            parse_fare_amount_rm("12.500"),
            ParsedFareAmount::Ok { cents: 1250 }
        );
        assert_eq!(
            parse_fare_amount_rm("15.100000000000001"),
            ParsedFareAmount::Ok { cents: 1510 }
        );
        assert_eq!(
            parse_fare_amount_rm("15.099999999999999"),
            ParsedFareAmount::Ok { cents: 1510 }
        );
        assert_eq!(
            parse_fare_amount_rm("500.00"),
            ParsedFareAmount::Ok { cents: 50_000 }
        );
        assert_eq!(parse_fare_amount_rm("12.345"), ParsedFareAmount::Invalid);
        assert_eq!(parse_fare_amount_rm("12.3401"), ParsedFareAmount::Invalid);
        assert_eq!(
            parse_fare_amount_rm("500.00999999999999"),
            ParsedFareAmount::Invalid
        );
        assert_eq!(parse_fare_amount_rm("600"), ParsedFareAmount::Invalid);
        assert_eq!(parse_fare_amount_rm("free"), ParsedFareAmount::Invalid);
    }

    #[test]
    fn parses_matrix_with_mirror_formula_and_diffs_and_emits_camel_case_json() {
        let header = |v: &str| XlsxWriteCell {
            value: Some(XlsxCellInputValue::Text(v.into())),
            style: Some(XlsxWriteStyle::Header),
            ..Default::default()
        };
        let fare = |n: f64| XlsxWriteCell {
            value: Some(XlsxCellInputValue::Number(n)),
            style: Some(XlsxWriteStyle::Fare),
            ..Default::default()
        };
        let rows = vec![
            vec![header("Area"), header("KK"), header("UT")],
            vec![
                header("KK"),
                XlsxWriteCell {
                    value: None,
                    style: Some(XlsxWriteStyle::Diagonal),
                    ..Default::default()
                },
                fare(18.0),
            ],
            vec![
                header("UT"),
                XlsxWriteCell {
                    value: Some(XlsxCellInputValue::Text(String::new())),
                    formula: Some("IF(C2=\"\",\"\",C2)".into()),
                    style: Some(XlsxWriteStyle::Mirror),
                },
                XlsxWriteCell::default(),
            ],
        ];
        let xlsx = build_xlsx_workbook("Fares", &rows, None);
        let res = parse_fare_file(&xlsx, "fares.xlsx", &sample_areas(), &sample_fares())
            .expect("parse xlsx");
        assert_eq!(res.sheets.len(), 1);
        let sheet = &res.sheets[0].parsed;
        assert_eq!(sheet.layout, FareSheetLayout::Matrix);
        assert!(sheet.issues.is_empty());
        assert_eq!(sheet.rows.len(), 1);
        assert_eq!(sheet.rows[0].status, FareImportRowStatus::Update);
        assert_eq!(sheet.rows[0].current_cents, Some(1500));
        assert_eq!(sheet.rows[0].amount_cents, 1800);

        let json = serde_json::to_string(&res).expect("json");
        assert!(json.contains("\"areaAName\":"));
        assert!(json.contains("\"areaBId\":"));
        assert!(json.contains("\"currentCents\":1500"));
        assert!(json.contains("\"unknownAreas\":[]"));
    }

    #[test]
    fn parses_list_conflicts_and_unknown_areas_from_csv() {
        let csv = b"From,To,Fare\nUT,KK,15\nKK,UT,22\nUT,BrandNewArea,30\n";
        let res =
            parse_fare_file(csv, "fares.csv", &sample_areas(), &sample_fares()).expect("parse csv");
        let parsed = &res.sheets[0].parsed;
        assert_eq!(parsed.layout, FareSheetLayout::List);
        assert_eq!(parsed.issues.len(), 1);
        assert_eq!(parsed.issues[0].kind, FareIssueKind::Conflict);
        assert_eq!(parsed.unknown_areas, vec!["BrandNewArea"]);
        assert_eq!(parsed.rows[0].status, FareImportRowStatus::Unchanged);
        assert_eq!(parsed.rows[1].status, FareImportRowStatus::UnknownArea);
    }

    #[test]
    fn rejects_ole2_and_oversize_fare_files() {
        let ole2 = [0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1, 0x00];
        let err = parse_fare_file(&ole2, "old.xls", &[], &[]).expect_err("ole2 rejected");
        assert_eq!(err.code, XlsxErrorCode::LegacyXls);

        let huge = vec![b'a'; MAX_FARE_FILE_BYTES + 1];
        let err = parse_fare_file(&huge, "big.csv", &[], &[]).expect_err("oversize rejected");
        assert_eq!(err.code, XlsxErrorCode::TooLarge);
    }

    #[test]
    fn parse_fare_amount_rm_handles_multibyte_utf8_without_panicking() {
        assert_eq!(parse_fare_amount_rm("RM—"), ParsedFareAmount::Blank);
        for sample in ["免费", "待定", "备注", "RM待定", "MYR€", "€15", "🚗"] {
            assert_eq!(
                parse_fare_amount_rm(sample),
                ParsedFareAmount::Invalid,
                "sample={sample}"
            );
        }
    }

    #[test]
    fn rejects_csv_rectangularization_oom_bomb() {
        // 1 row with 501 columns exceeds MAX_SHEET_COLS (500)
        let wide = format!("{}\n", vec!["x"; MAX_SHEET_COLS + 1].join(","));
        let err = parse_fare_file(wide.as_bytes(), "wide.csv", &[], &[])
            .expect_err("wide CSV must be rejected");
        assert_eq!(err.code, XlsxErrorCode::TooLarge);

        // 400 cols x 300 rows = 120,000 cells > MAX_GRID_CELLS (100,000)
        let mut bomb = vec!["1"; 400].join(",");
        bomb.push('\n');
        let mut multi = String::with_capacity(bomb.len() * 300);
        for _ in 0..300 {
            multi.push_str(&bomb);
        }
        let err2 = parse_fare_file(multi.as_bytes(), "bomb.csv", &[], &[])
            .expect_err("grid bomb CSV must be rejected");
        assert_eq!(err2.code, XlsxErrorCode::TooLarge);
    }
}
