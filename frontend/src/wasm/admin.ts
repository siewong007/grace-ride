import initAdminWasm, {
  arrange_event_plan_json,
  arrange_event_plan_scenarios_json,
  assert_safe_xlsx_xml_json,
  build_xlsx_workbook_bytes,
  initSync,
  optimize_stop_order_json,
  parse_csv_json,
  parse_fare_amount_rm_json,
  parse_fare_file_json,
  parse_fare_grid_json,
  pdf_build_jpeg_pages,
  pdf_build_vector,
  pdf_measure_wrap_json,
  read_xlsx_workbook_json,
  route_er_connectors_json,
} from './pkg/admin/graceride_wasm_admin.js';
import { createWasmLoader } from './loader';

const adminLoader = createWasmLoader(
  () => new URL('./pkg/admin/graceride_wasm_admin_bg.wasm', import.meta.url).href,
  './pkg/admin/graceride_wasm_admin_bg.wasm',
  initAdminWasm,
  initSync,
  {
    arrange_event_plan_json,
    arrange_event_plan_scenarios_json,
    assert_safe_xlsx_xml_json,
    build_xlsx_workbook_bytes,
    optimize_stop_order_json,
    parse_csv_json,
    parse_fare_amount_rm_json,
    parse_fare_file_json,
    parse_fare_grid_json,
    pdf_build_jpeg_pages,
    pdf_build_vector,
    pdf_measure_wrap_json,
    read_xlsx_workbook_json,
    route_er_connectors_json,
  },
);

export function ensureAdminWasm() {
  return adminLoader.ensure();
}

export function getAdminWasmSync() {
  return adminLoader.getSync();
}

type AdminWorkerSuccess = { id: number; ok: true; resultJson?: string; buffer?: ArrayBuffer };
type AdminWorkerFailure = { id: number; ok: false; error: string };
type AdminWorkerResponse = AdminWorkerSuccess | AdminWorkerFailure;

let adminWorker: Worker | null = null;
let nextWorkerId = 1;
const pendingWorker = new Map<
  number,
  { resolve: (res: AdminWorkerSuccess) => void; reject: (err: Error) => void }
>();

function getAdminWorker(): Worker | null {
  if (typeof Worker === 'undefined') return null;
  if (!adminWorker) {
    adminWorker = new Worker(new URL('./adminWorker.ts', import.meta.url), { type: 'module' });
    adminWorker.onmessage = (event: MessageEvent<AdminWorkerResponse>) => {
      const entry = pendingWorker.get(event.data.id);
      if (!entry) return;
      pendingWorker.delete(event.data.id);
      if (event.data.ok) {
        entry.resolve(event.data);
      } else {
        entry.reject(new Error(event.data.error));
      }
    };
    adminWorker.onerror = (event) => {
      const err = new Error(event.message || 'Admin WASM worker error');
      for (const [, entry] of pendingWorker) entry.reject(err);
      pendingWorker.clear();
      adminWorker?.terminate();
      adminWorker = null;
    };
  }
  return adminWorker;
}

function callAdminWorker(
  payload:
    | { op: 'arrangePlan'; inputJson: string }
    | { op: 'arrangeScenarios'; inputJson: string }
    | { op: 'optimizeStopOrder'; inputJson: string }
    | { op: 'readXlsx'; buffer: ArrayBuffer }
    | {
        op: 'parseFareFile';
        buffer: ArrayBuffer;
        fileName: string;
        areasJson: string;
        existingFaresJson: string;
      }
    | { op: 'buildXlsx'; specJson: string }
    | { op: 'buildVectorPdf'; pagesJson: string }
    | { op: 'buildJpegPdf'; buffers: ArrayBuffer[]; widths: Uint32Array; heights: Uint32Array },
  transfer: Transferable[] = [],
): Promise<AdminWorkerSuccess> {
  const worker = getAdminWorker();
  if (!worker) return Promise.reject(new Error('Web Worker unavailable'));
  const id = nextWorkerId++;
  return new Promise((resolve, reject) => {
    pendingWorker.set(id, { resolve, reject });
    worker.postMessage({ id, ...payload }, transfer);
  });
}

export async function runArrangeEventPlanWasm(inputJson: string): Promise<string> {
  if (typeof Worker !== 'undefined') {
    const res = await callAdminWorker({ op: 'arrangePlan', inputJson });
    return res.resultJson ?? '{}';
  }
  const mod = await ensureAdminWasm();
  return mod.arrange_event_plan_json(inputJson);
}

export async function runArrangeEventPlanScenariosWasm(inputJson: string): Promise<string> {
  if (typeof Worker !== 'undefined') {
    const res = await callAdminWorker({ op: 'arrangeScenarios', inputJson });
    return res.resultJson ?? '[]';
  }
  const mod = await ensureAdminWasm();
  return mod.arrange_event_plan_scenarios_json(inputJson);
}

export function runRouteErConnectorsSync(geomJson: string): string | null {
  const mod = getAdminWasmSync();
  return mod ? mod.route_er_connectors_json(geomJson) : null;
}

export async function runOptimizeStopOrderWasm(inputJson: string): Promise<string> {
  if (typeof Worker !== 'undefined') {
    const res = await callAdminWorker({ op: 'optimizeStopOrder', inputJson });
    return res.resultJson ?? '{}';
  }
  const mod = await ensureAdminWasm();
  return mod.optimize_stop_order_json(inputJson);
}

export async function runReadXlsxWasm(bytes: Uint8Array): Promise<string> {
  if (typeof Worker !== 'undefined') {
    const copy = new Uint8Array(bytes.byteLength);
    copy.set(bytes);
    const res = await callAdminWorker({ op: 'readXlsx', buffer: copy.buffer }, [copy.buffer]);
    return res.resultJson ?? '{}';
  }
  const mod = await ensureAdminWasm();
  return mod.read_xlsx_workbook_json(bytes);
}

export async function runParseFareFileWasm(
  bytes: Uint8Array,
  fileName: string,
  areasJson: string,
  existingFaresJson: string,
): Promise<string> {
  if (typeof Worker !== 'undefined') {
    const copy = new Uint8Array(bytes.byteLength);
    copy.set(bytes);
    const res = await callAdminWorker(
      {
        op: 'parseFareFile',
        buffer: copy.buffer,
        fileName,
        areasJson,
        existingFaresJson,
      },
      [copy.buffer],
    );
    return res.resultJson ?? '{}';
  }
  const mod = await ensureAdminWasm();
  return mod.parse_fare_file_json(bytes, fileName, areasJson, existingFaresJson);
}

export function runParseCsvSync(rawText: string): string {
  const mod = getAdminWasmSync();
  if (!mod) {
    throw new Error('Admin WASM module is not initialized yet; call ensureAdminWasm() or readFareFile()');
  }
  return mod.parse_csv_json(rawText);
}

export function runParseFareAmountRmSync(raw: string): string {
  const mod = getAdminWasmSync();
  if (!mod) {
    throw new Error('Admin WASM module is not initialized yet; call ensureAdminWasm() or readFareFile()');
  }
  return mod.parse_fare_amount_rm_json(raw);
}

export function runParseFareGridSync(
  rawCellsJson: string,
  areasJson: string,
  existingFaresJson: string,
): string {
  const mod = getAdminWasmSync();
  if (!mod) {
    throw new Error('Admin WASM module is not initialized yet; call ensureAdminWasm() or readFareFile()');
  }
  return mod.parse_fare_grid_json(rawCellsJson, areasJson, existingFaresJson);
}

export async function runBuildXlsxWasmAsync(specJson: string): Promise<Uint8Array> {
  if (typeof Worker !== 'undefined') {
    const res = await callAdminWorker({ op: 'buildXlsx', specJson });
    return res.buffer ? new Uint8Array(res.buffer) : new Uint8Array();
  }
  const mod = await ensureAdminWasm();
  return mod.build_xlsx_workbook_bytes(specJson);
}

export async function runBuildVectorPdfWasmAsync(pagesJson: string): Promise<Uint8Array> {
  if (typeof Worker !== 'undefined') {
    const res = await callAdminWorker({ op: 'buildVectorPdf', pagesJson });
    return res.buffer ? new Uint8Array(res.buffer) : new Uint8Array();
  }
  const mod = await ensureAdminWasm();
  return mod.pdf_build_vector(pagesJson);
}

export async function runBuildJpegPdfWasmAsync(
  jpegPages: Uint8Array[],
  widths: Uint32Array,
  heights: Uint32Array,
): Promise<Uint8Array> {
  if (typeof Worker !== 'undefined') {
    const buffers = jpegPages.map((p) => {
      const copy = new Uint8Array(p.byteLength);
      copy.set(p);
      return copy.buffer;
    });
    const res = await callAdminWorker({ op: 'buildJpegPdf', buffers, widths, heights }, buffers);
    return res.buffer ? new Uint8Array(res.buffer) : new Uint8Array();
  }
  const mod = await ensureAdminWasm();
  return mod.pdf_build_jpeg_pages(jpegPages, widths, heights);
}

export function runBuildXlsxWasmSync(specJson: string): Uint8Array {
  const mod = getAdminWasmSync();
  if (!mod) {
    throw new Error('Admin WASM module is not initialized yet; call ensureAdminWasm() or buildXlsxWorkbookAsync()');
  }
  return mod.build_xlsx_workbook_bytes(specJson);
}

export function runAssertSafeXlsxXmlSync(xml: string): string {
  const mod = getAdminWasmSync();
  if (mod) {
    return mod.assert_safe_xlsx_xml_json(xml);
  }
  if (/<!(?:DOCTYPE|ENTITY)\b/i.test(xml)) {
    return JSON.stringify({
      ok: false,
      code: 'INVALID_XLSX',
      message: 'Unsafe XML declaration inside .xlsx archive',
    });
  }
  return '{"ok":true}';
}
