import type { AreaFare, FareArea } from './pages/admin/AreaFares';
import { escapeCsvCell, triggerBlobDownload } from './lib/download';
import {
  runParseCsvSync,
  runParseFareAmountRmSync,
  runParseFareFileWasm,
  runParseFareGridSync,
} from './wasm/admin';
import {
  buildXlsxWorkbook,
  buildXlsxWorkbookAsync,
  colIndexToLetters,
  XlsxError,
  type XlsxErrorCode,
  type XlsxSheetCell,
  type XlsxWriteCell,
} from './xlsxCodec';

export const MAX_FARE_FILE_BYTES = 5 * 1024 * 1024;
export const MAX_AREA_NAME_CHARS = 80;
export const MAX_FARE_CENTS = 50_000;

export type FareSheetLayout = 'matrix' | 'list';

export type FareImportRowStatus = 'new' | 'update' | 'unchanged' | 'unknown_area';

export interface ParsedFareRow {
  areaAName: string;
  areaBName: string;
  areaAExists: boolean;
  areaBExists: boolean;
  areaAId: number | null;
  areaBId: number | null;
  currentCents: number | null;
  amountCents: number;
  status: FareImportRowStatus;
  sourceRow: number;
  sourceCol: number;
}

export type FareIssueKind =
  | 'invalid_amount'
  | 'conflict'
  | 'missing_area'
  | 'invalid_area_name';

export interface FareParseIssue {
  kind: FareIssueKind;
  row: number;
  col: number;
  raw?: string;
  route?: string;
  firstCents?: number;
  secondCents?: number;
}

export interface ParsedFareSheet {
  layout: FareSheetLayout;
  rows: ParsedFareRow[];
  issues: FareParseIssue[];
  unknownAreas: string[];
}

export interface FareWorkbookParseResult {
  fileName: string;
  sheets: { name: string; parsed: ParsedFareSheet }[];
}

export type ParsedFareAmount =
  | { kind: 'blank' }
  | { kind: 'ok'; cents: number }
  | { kind: 'invalid' };

const pairIdKey = (a: number, b: number) => (a <= b ? `${a}-${b}` : `${b}-${a}`);

export function normalizeAreaName(s: string): string {
  return s.trim().replace(/\s+/g, ' ');
}

export function areaLookupKey(s: string): string {
  return normalizeAreaName(s).toLowerCase();
}

export function isValidAreaName(s: string): boolean {
  const norm = normalizeAreaName(s);
  if (!norm || norm.length > MAX_AREA_NAME_CHARS) return false;
  for (let i = 0; i < norm.length; i++) {
    const code = norm.charCodeAt(i);
    if (code < 32 || code === 127) return false;
  }
  return true;
}

export function buildFaresCsv(
  areas: FareArea[],
  fares: AreaFare[],
  originLabel: string,
): string {
  const open = areas.filter((a) => a.active).sort((x, y) => x.name.localeCompare(y.name));
  const byPair = new Map<string, number>();
  for (const f of fares) {
    byPair.set(pairIdKey(f.area_a.id, f.area_b.id), f.amount_cents);
  }

  const lines: string[] = [];
  lines.push([originLabel, ...open.map((a) => a.name)].map(escapeCsvCell).join(','));
  for (let i = 0; i < open.length; i++) {
    const row: string[] = [escapeCsvCell(open[i].name)];
    for (let j = 0; j < open.length; j++) {
      if (j < i) {
        row.push('');
      } else {
        const cents = byPair.get(pairIdKey(open[i].id, open[j].id));
        row.push(cents !== undefined ? (cents / 100).toFixed(2) : '');
      }
    }
    lines.push(row.join(','));
  }
  return `\uFEFF${lines.join('\r\n')}\r\n`;
}

function prepareFaresXlsxSpec(
  areas: FareArea[],
  fares: AreaFare[],
  opts: { sheetName: string; originLabel: string },
): { sheetName: string; rows: XlsxWriteCell[][]; colWidths: number[] } {
  const open = areas.filter((a) => a.active).sort((x, y) => x.name.localeCompare(y.name));
  const byPair = new Map<string, number>();
  for (const f of fares) {
    byPair.set(pairIdKey(f.area_a.id, f.area_b.id), f.amount_cents);
  }

  const rows: XlsxWriteCell[][] = [];
  const header: XlsxWriteCell[] = [{ value: opts.originLabel, style: 'header' }];
  for (const a of open) {
    header.push({ value: a.name, style: 'header' });
  }
  rows.push(header);

  for (let i = 0; i < open.length; i++) {
    const row: XlsxWriteCell[] = [{ value: open[i].name, style: 'header' }];
    for (let j = 0; j < open.length; j++) {
      const cents = byPair.get(pairIdKey(open[i].id, open[j].id));
      const rmValue = cents !== undefined ? Number((cents / 100).toFixed(2)) : undefined;
      if (j >= i) {
        row.push({
          ...(rmValue !== undefined ? { value: rmValue } : {}),
          style: i === j ? 'diagonal' : 'fare',
        });
      } else {
        const upperRef = `${colIndexToLetters(i + 1)}${j + 2}`;
        row.push({
          formula: `IF(${upperRef}="","",${upperRef})`,
          value: rmValue !== undefined ? rmValue : '',
          style: 'mirror',
        });
      }
    }
    rows.push(row);
  }

  const firstColWidth = Math.min(
    30,
    Math.max(14, opts.originLabel.length + 4, ...open.map((a) => a.name.length + 4)),
  );
  const colWidths = [
    firstColWidth,
    ...open.map((a) => Math.min(30, Math.max(12, a.name.length + 4))),
  ];

  return { sheetName: opts.sheetName, rows, colWidths };
}

export function buildFaresXlsx(
  areas: FareArea[],
  fares: AreaFare[],
  opts: { sheetName: string; originLabel: string },
): Uint8Array {
  const spec = prepareFaresXlsxSpec(areas, fares, opts);
  return buildXlsxWorkbook(spec.sheetName, spec.rows, spec.colWidths);
}

export function buildFaresXlsxAsync(
  areas: FareArea[],
  fares: AreaFare[],
  opts: { sheetName: string; originLabel: string },
): Promise<Uint8Array> {
  const spec = prepareFaresXlsxSpec(areas, fares, opts);
  return buildXlsxWorkbookAsync(spec.sheetName, spec.rows, spec.colWidths);
}

/** Parses CSV/TSV/semicolon text using the pure-Rust `graceride-core::fare_sheet` WASM parser. */
export function parseCsv(rawText: string): string[][] {
  return JSON.parse(runParseCsvSync(rawText)) as string[][];
}

/** Parses RM / MYR amount strings via `graceride-core::fare_sheet` WASM. */
export function parseFareAmountRm(raw: string): ParsedFareAmount {
  return JSON.parse(runParseFareAmountRmSync(raw)) as ParsedFareAmount;
}

/** Parses matrix or route-list cell grids and classifies diffs via `graceride-core::fare_sheet` WASM. */
export function parseFareGrid(
  rawCells: XlsxSheetCell[][],
  allAreas: FareArea[],
  existingFares: AreaFare[],
): ParsedFareSheet {
  return JSON.parse(
    runParseFareGridSync(
      JSON.stringify(rawCells),
      JSON.stringify(allAreas),
      JSON.stringify(existingFares),
    ),
  ) as ParsedFareSheet;
}

/** Reads an uploaded `.xlsx` or `.csv` file off-thread in the Admin WASM Worker and returns classified sheets. */
export async function readFareFile(
  file: File,
  allAreas: FareArea[],
  existingFares: AreaFare[],
): Promise<FareWorkbookParseResult> {
  if (file.size > MAX_FARE_FILE_BYTES) {
    throw new XlsxError('TOO_LARGE', 'File exceeds the 5 MB limit');
  }
  const buffer = await file.arrayBuffer();
  const bytes = new Uint8Array(buffer);
  if (bytes.byteLength > MAX_FARE_FILE_BYTES) {
    throw new XlsxError('TOO_LARGE', 'File exceeds the 5 MB limit');
  }

  const res = JSON.parse(
    await runParseFareFileWasm(
      bytes,
      file.name,
      JSON.stringify(allAreas),
      JSON.stringify(existingFares),
    ),
  ) as {
    ok: boolean;
    result?: FareWorkbookParseResult;
    code?: XlsxErrorCode;
    message?: string;
  };
  if (!res.ok || !res.result) {
    throw new XlsxError(res.code ?? 'INVALID_XLSX', res.message);
  }
  return res.result;
}

export { triggerBlobDownload };
