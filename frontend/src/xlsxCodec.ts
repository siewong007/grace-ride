/**
 * OOXML (.xlsx) reader and writer backed by Rust WASM (`miniz_oxide` + `quick-xml` + `crc32fast`),
 * offloaded to a Web Worker in the browser for large workbooks.
 */

import {
  ensureAdminWasm,
  runAssertSafeXlsxXmlSync,
  runBuildXlsxWasmAsync,
  runBuildXlsxWasmSync,
  runReadXlsxWasm,
} from './wasm/admin';

export type XlsxErrorCode = 'LEGACY_XLS' | 'INVALID_XLSX' | 'TOO_LARGE';

export class XlsxError extends Error {
  code: XlsxErrorCode;

  constructor(code: XlsxErrorCode, message?: string) {
    super(message ?? code);
    this.name = 'XlsxError';
    this.code = code;
  }
}

export interface XlsxSheetCell {
  row: number;
  col: number;
  value: string;
  formula?: string;
}

export interface XlsxSheet {
  name: string;
  rows: XlsxSheetCell[][];
}

export interface XlsxWorkbook {
  sheets: XlsxSheet[];
}

export type XlsxWriteStyle = 'default' | 'header' | 'fare' | 'diagonal' | 'mirror';

export interface XlsxWriteCell {
  value?: string | number;
  formula?: string;
  style?: XlsxWriteStyle;
}

export function colIndexToLetters(col: number): string {
  let n = col + 1;
  let out = '';
  while (n > 0) {
    const rem = (n - 1) % 26;
    out = String.fromCharCode(65 + rem) + out;
    n = Math.floor((n - 1) / 26);
  }
  return out;
}

export function lettersToColIndex(letters: string): number {
  let col = 0;
  const upper = letters.toUpperCase();
  for (let i = 0; i < upper.length; i++) {
    const code = upper.charCodeAt(i);
    if (code < 65 || code > 90) return -1;
    col = col * 26 + (code - 64);
  }
  return col - 1;
}

export function parseCellRef(ref: string): { row: number; col: number } | null {
  const m = /^([A-Za-z]+)(\d+)$/.exec(ref.trim());
  if (!m) return null;
  const col = lettersToColIndex(m[1]);
  const row = Number.parseInt(m[2], 10) - 1;
  if (col < 0 || !Number.isFinite(row) || row < 0) return null;
  return { row, col };
}

export function assertSafeXlsxXml(text: string): void {
  const res = JSON.parse(runAssertSafeXlsxXmlSync(text)) as {
    ok: boolean;
    code?: XlsxErrorCode;
    message?: string;
  };
  if (!res.ok) {
    throw new XlsxError(res.code ?? 'INVALID_XLSX', res.message);
  }
}

export async function readXlsxWorkbook(bytes: Uint8Array): Promise<XlsxWorkbook> {
  const res = JSON.parse(await runReadXlsxWasm(bytes)) as {
    ok: boolean;
    workbook?: XlsxWorkbook;
    code?: XlsxErrorCode;
    message?: string;
  };
  if (!res.ok || !res.workbook) {
    throw new XlsxError(res.code ?? 'INVALID_XLSX', res.message);
  }
  return res.workbook;
}

export function buildXlsxWorkbook(
  sheetName: string,
  rows: XlsxWriteCell[][],
  colWidths?: number[],
): Uint8Array {
  return runBuildXlsxWasmSync(
    JSON.stringify({
      sheet_name: sheetName,
      rows,
      col_widths: colWidths ?? null,
    }),
  );
}

export async function buildXlsxWorkbookAsync(
  sheetName: string,
  rows: XlsxWriteCell[][],
  colWidths?: number[],
): Promise<Uint8Array> {
  await ensureAdminWasm();
  return runBuildXlsxWasmAsync(
    JSON.stringify({
      sheet_name: sheetName,
      rows,
      col_widths: colWidths ?? null,
    }),
  );
}
