use graceride_core::{
    arrange::{arrange_event_plan, arrange_event_plan_scenarios, EventArrangeInput},
    fare_sheet::{
        parse_csv, parse_fare_amount_rm, parse_fare_file, parse_fare_grid, ExistingAreaFareInput,
        FareAreaInput, FareWorkbookParseResult,
    },
    order::{optimize_stop_order, optimize_stop_orders_batch, StopOrderInput},
    pdf::{build_jpeg_pdf, build_vector_pdf, measure_wrap, JpegPage, VectorPage},
    plan_diagram::{route_er_connectors, ErLayoutGeometry},
    xlsx::{
        assert_safe_xlsx_xml, build_xlsx_workbook, read_xlsx_workbook, BuildXlsxInput, XlsxError,
        XlsxErrorCode, XlsxSheetCell, XlsxWorkbook,
    },
};
use serde::Serialize;
use wasm_bindgen::prelude::*;

#[derive(Serialize)]
struct JsonErr<'a> {
    ok: bool,
    code: &'a XlsxErrorCode,
    message: &'a str,
}

#[derive(Serialize)]
struct PlainOk {
    ok: bool,
}

#[derive(Serialize)]
struct WorkbookOk<'a> {
    ok: bool,
    workbook: &'a XlsxWorkbook,
}

#[derive(Serialize)]
struct FareFileOk<'a> {
    ok: bool,
    result: &'a FareWorkbookParseResult,
}

/// Runs two-leg transport auto-arrangement synchronously in WASM from JSON board state.
#[wasm_bindgen]
pub fn arrange_event_plan_json(input_json: &str) -> Result<String, JsValue> {
    let input: EventArrangeInput = serde_json::from_str(input_json)
        .map_err(|e| JsValue::from_str(&format!("invalid arrange input: {e}")))?;
    let output = arrange_event_plan(&input);
    serde_json::to_string(&output)
        .map_err(|e| JsValue::from_str(&format!("failed to serialize arrange output: {e}")))
}

/// Evaluates `balanced`, `min_cars`, and `min_detour` scenarios in one call for side-by-side comparison.
#[wasm_bindgen]
pub fn arrange_event_plan_scenarios_json(input_json: &str) -> Result<String, JsValue> {
    let input: EventArrangeInput = serde_json::from_str(input_json)
        .map_err(|e| JsValue::from_str(&format!("invalid arrange scenarios input: {e}")))?;
    let output = arrange_event_plan_scenarios(&input);
    serde_json::to_string(&output)
        .map_err(|e| JsValue::from_str(&format!("failed to serialize arrange scenarios: {e}")))
}

/// Computes orthogonal ER diagram connectors (`drivesTo` / `picksUpIn`) in WASM.
#[wasm_bindgen]
pub fn route_er_connectors_json(geom_json: &str) -> Result<String, JsValue> {
    let geom: ErLayoutGeometry = serde_json::from_str(geom_json)
        .map_err(|e| JsValue::from_str(&format!("invalid ER geometry: {e}")))?;
    serde_json::to_string(&route_er_connectors(&geom))
        .map_err(|e| JsValue::from_str(&format!("failed to serialize ER connectors: {e}")))
}

/// Optimizes pickup stop ordering using exact TSP (<=8 stops) or nearest-neighbour + 2-opt.
#[wasm_bindgen]
pub fn optimize_stop_order_json(input_json: &str) -> Result<String, JsValue> {
    let input: StopOrderInput = serde_json::from_str(input_json)
        .map_err(|e| JsValue::from_str(&format!("invalid stop order input: {e}")))?;
    let output = optimize_stop_order(&input).map_err(|e| JsValue::from_str(&e))?;
    serde_json::to_string(&output)
        .map_err(|e| JsValue::from_str(&format!("failed to serialize stop order output: {e}")))
}

/// Optimizes a batch of pickup stop-ordering requests in a single WASM call.
#[wasm_bindgen]
pub fn optimize_stop_orders_batch_json(input_json: &str) -> Result<String, JsValue> {
    let inputs: Vec<StopOrderInput> = serde_json::from_str(input_json)
        .map_err(|e| JsValue::from_str(&format!("invalid stop order batch input: {e}")))?;
    let outputs = optimize_stop_orders_batch(&inputs).map_err(|e| JsValue::from_str(&e))?;
    serde_json::to_string(&outputs)
        .map_err(|e| JsValue::from_str(&format!("failed to serialize stop order batch: {e}")))
}

/// Parses an OOXML `.xlsx` archive into JSON (`{ ok: true, workbook }` or `{ ok: false, code, message }`).
#[wasm_bindgen]
pub fn read_xlsx_workbook_json(bytes: &[u8]) -> Result<String, JsValue> {
    match read_xlsx_workbook(bytes) {
        Ok(workbook) => serde_json::to_string(&WorkbookOk {
            ok: true,
            workbook: &workbook,
        }),
        Err(XlsxError { code, message }) => serde_json::to_string(&JsonErr {
            ok: false,
            code: &code,
            message: &message,
        }),
    }
    .map_err(|e| JsValue::from_str(&format!("failed to serialize xlsx output: {e}")))
}

/// Validates XML text for forbidden DOCTYPE/ENTITY declarations.
#[wasm_bindgen]
pub fn assert_safe_xlsx_xml_json(xml: &str) -> Result<String, JsValue> {
    match assert_safe_xlsx_xml(xml) {
        Ok(()) => serde_json::to_string(&PlainOk { ok: true }),
        Err(XlsxError { code, message }) => serde_json::to_string(&JsonErr {
            ok: false,
            code: &code,
            message: &message,
        }),
    }
    .map_err(|e| JsValue::from_str(&format!("failed to serialize xml check: {e}")))
}

/// Builds a DEFLATE-compressed `.xlsx` workbook archive from a JSON sheet specification.
#[wasm_bindgen]
pub fn build_xlsx_workbook_bytes(spec_json: &str) -> Result<Vec<u8>, JsValue> {
    let spec: BuildXlsxInput = serde_json::from_str(spec_json)
        .map_err(|e| JsValue::from_str(&format!("invalid xlsx build spec: {e}")))?;
    Ok(build_xlsx_workbook(
        &spec.sheet_name,
        &spec.rows,
        spec.col_widths.as_deref(),
    ))
}

/// Measures and wraps text using Base-14 Helvetica / Helvetica-Bold WinAnsi AFM metrics.
#[wasm_bindgen]
pub fn pdf_measure_wrap_json(
    text: &str,
    size_pt: f32,
    bold: bool,
    max_width_mm: Option<f32>,
    max_lines: Option<u32>,
) -> Result<String, JsValue> {
    let res = measure_wrap(
        text,
        size_pt,
        bold,
        max_width_mm,
        max_lines.map(|n| n as usize),
    );
    serde_json::to_string(&res)
        .map_err(|e| JsValue::from_str(&format!("failed to serialize pdf wrap output: {e}")))
}

/// Builds an A4 vector PDF from serialized `VectorPage[]` drawing operations.
#[wasm_bindgen]
pub fn pdf_build_vector(pages_json: &str) -> Result<Vec<u8>, JsValue> {
    let pages: Vec<VectorPage> = serde_json::from_str(pages_json)
        .map_err(|e| JsValue::from_str(&format!("invalid pdf vector pages: {e}")))?;
    build_vector_pdf(&pages).map_err(|e| JsValue::from_str(&e))
}

/// Builds an A4 PDF embedding pre-rendered JPEG canvas pages (`Uint8Array[]` + dimensions).
#[wasm_bindgen]
pub fn pdf_build_jpeg_pages(
    jpeg_pages: js_sys::Array,
    widths: &[u32],
    heights: &[u32],
) -> Result<Vec<u8>, JsValue> {
    let count = jpeg_pages.length() as usize;
    if count != widths.len() || count != heights.len() {
        return Err(JsValue::from_str(
            "jpeg_pages, widths, and heights lengths must match",
        ));
    }
    let mut buffers = Vec::with_capacity(count);
    for idx in 0..count {
        let item = jpeg_pages.get(idx as u32);
        let arr = js_sys::Uint8Array::new(&item);
        buffers.push(arr.to_vec());
    }
    let refs: Vec<JpegPage<'_>> = buffers
        .iter()
        .enumerate()
        .map(|(i, buf)| JpegPage {
            jpeg: buf.as_slice(),
            width: widths[i],
            height: heights[i],
        })
        .collect();
    build_jpeg_pdf(&refs).map_err(|e| JsValue::from_str(&e))
}

/// Parses RFC-4180 CSV/TSV/semicolon text into `string[][]` JSON.
#[wasm_bindgen]
pub fn parse_csv_json(raw_text: &str) -> Result<String, JsValue> {
    serde_json::to_string(&parse_csv(raw_text))
        .map_err(|e| JsValue::from_str(&format!("failed to serialize csv output: {e}")))
}

/// Parses a single MYR/RM fare value into `{ kind: 'blank' | 'ok' | 'invalid', cents? }`.
#[wasm_bindgen]
pub fn parse_fare_amount_rm_json(raw: &str) -> Result<String, JsValue> {
    serde_json::to_string(&parse_fare_amount_rm(raw))
        .map_err(|e| JsValue::from_str(&format!("failed to serialize fare amount: {e}")))
}

/// Parses a 2D fare grid (`XlsxSheetCell[][]`) against known areas and existing fares.
#[wasm_bindgen]
pub fn parse_fare_grid_json(
    raw_cells_json: &str,
    areas_json: &str,
    existing_fares_json: &str,
) -> Result<String, JsValue> {
    let raw_cells: Vec<Vec<XlsxSheetCell>> = serde_json::from_str(raw_cells_json)
        .map_err(|e| JsValue::from_str(&format!("invalid grid cells: {e}")))?;
    let areas: Vec<FareAreaInput> = serde_json::from_str(areas_json)
        .map_err(|e| JsValue::from_str(&format!("invalid areas json: {e}")))?;
    let existing: Vec<ExistingAreaFareInput> = serde_json::from_str(existing_fares_json)
        .map_err(|e| JsValue::from_str(&format!("invalid existing fares json: {e}")))?;
    serde_json::to_string(&parse_fare_grid(&raw_cells, &areas, &existing))
        .map_err(|e| JsValue::from_str(&format!("failed to serialize parsed fare sheet: {e}")))
}

/// Parses a `.csv` or `.xlsx` fare file end-to-end into `{ ok: true, result } | { ok: false, code, message }`.
#[wasm_bindgen]
pub fn parse_fare_file_json(
    bytes: &[u8],
    file_name: &str,
    areas_json: &str,
    existing_fares_json: &str,
) -> Result<String, JsValue> {
    let areas: Vec<FareAreaInput> = serde_json::from_str(areas_json)
        .map_err(|e| JsValue::from_str(&format!("invalid areas json: {e}")))?;
    let existing: Vec<ExistingAreaFareInput> = serde_json::from_str(existing_fares_json)
        .map_err(|e| JsValue::from_str(&format!("invalid existing fares json: {e}")))?;
    match parse_fare_file(bytes, file_name, &areas, &existing) {
        Ok(result) => serde_json::to_string(&FareFileOk {
            ok: true,
            result: &result,
        }),
        Err(XlsxError { code, message }) => serde_json::to_string(&JsonErr {
            ok: false,
            code: &code,
            message: &message,
        }),
    }
    .map_err(|e| JsValue::from_str(&format!("failed to serialize fare file result: {e}")))
}
