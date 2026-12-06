import initAdminWasm, {
  arrange_event_plan_json,
  arrange_event_plan_scenarios_json,
  build_xlsx_workbook_bytes,
  optimize_stop_order_json,
  parse_fare_file_json,
  pdf_build_jpeg_pages,
  pdf_build_vector,
  read_xlsx_workbook_json,
} from './pkg/admin/graceride_wasm_admin.js';

type WorkerRequest =
  | { id: number; op: 'arrangePlan'; inputJson: string }
  | { id: number; op: 'arrangeScenarios'; inputJson: string }
  | { id: number; op: 'optimizeStopOrder'; inputJson: string }
  | { id: number; op: 'readXlsx'; buffer: ArrayBuffer }
  | {
      id: number;
      op: 'parseFareFile';
      buffer: ArrayBuffer;
      fileName: string;
      areasJson: string;
      existingFaresJson: string;
    }
  | { id: number; op: 'buildXlsx'; specJson: string }
  | { id: number; op: 'buildVectorPdf'; pagesJson: string }
  | { id: number; op: 'buildJpegPdf'; buffers: ArrayBuffer[]; widths: Uint32Array; heights: Uint32Array };

interface WorkerScope {
  onmessage: ((event: MessageEvent<WorkerRequest>) => void) | null;
  postMessage(message: unknown, transfer?: Transferable[]): void;
}

const workerSelf = self as unknown as WorkerScope;

let ready: Promise<unknown> | null = null;

function ensureReady(): Promise<unknown> {
  if (!ready) {
    const wasmUrl = new URL('./pkg/admin/graceride_wasm_admin_bg.wasm', import.meta.url).href;
    ready = initAdminWasm({ module_or_path: wasmUrl }).catch((err) => {
      ready = null;
      throw err;
    });
  }
  return ready;
}

function toTransferableBuffer(bytes: Uint8Array): ArrayBuffer {
  return bytes.byteOffset === 0 &&
    bytes.byteLength === bytes.buffer.byteLength &&
    bytes.buffer instanceof ArrayBuffer
    ? bytes.buffer
    : bytes.slice().buffer;
}

workerSelf.onmessage = async (event: MessageEvent<WorkerRequest>) => {
  const req = event.data;
  try {
    await ensureReady();
    if (req.op === 'arrangePlan') {
      const resultJson = arrange_event_plan_json(req.inputJson);
      workerSelf.postMessage({ id: req.id, ok: true, resultJson });
      return;
    }
    if (req.op === 'arrangeScenarios') {
      const resultJson = arrange_event_plan_scenarios_json(req.inputJson);
      workerSelf.postMessage({ id: req.id, ok: true, resultJson });
      return;
    }
    if (req.op === 'optimizeStopOrder') {
      const resultJson = optimize_stop_order_json(req.inputJson);
      workerSelf.postMessage({ id: req.id, ok: true, resultJson });
      return;
    }
    if (req.op === 'readXlsx') {
      const resultJson = read_xlsx_workbook_json(new Uint8Array(req.buffer));
      workerSelf.postMessage({ id: req.id, ok: true, resultJson });
      return;
    }
    if (req.op === 'parseFareFile') {
      const resultJson = parse_fare_file_json(
        new Uint8Array(req.buffer),
        req.fileName,
        req.areasJson,
        req.existingFaresJson,
      );
      workerSelf.postMessage({ id: req.id, ok: true, resultJson });
      return;
    }
    if (req.op === 'buildVectorPdf') {
      const buf = toTransferableBuffer(pdf_build_vector(req.pagesJson));
      workerSelf.postMessage({ id: req.id, ok: true, buffer: buf }, [buf]);
      return;
    }
    if (req.op === 'buildJpegPdf') {
      const jpegs = req.buffers.map((b) => new Uint8Array(b));
      const buf = toTransferableBuffer(pdf_build_jpeg_pages(jpegs, req.widths, req.heights));
      workerSelf.postMessage({ id: req.id, ok: true, buffer: buf }, [buf]);
      return;
    }
    const buf = toTransferableBuffer(build_xlsx_workbook_bytes(req.specJson));
    workerSelf.postMessage({ id: req.id, ok: true, buffer: buf }, [buf]);
  } catch (err) {
    workerSelf.postMessage({
      id: req.id,
      ok: false,
      error: err instanceof Error ? err.message : String(err),
    });
  }
};
