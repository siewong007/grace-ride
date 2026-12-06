import initQrWasm, { decode_qr_rgba } from './pkg/qr/graceride_wasm_qr.js';

type DecodeReq =
  | { id: number; width: number; height: number; buffer: ArrayBuffer }
  | { id: number; bitmap: ImageBitmap };

let ready: Promise<unknown> | null = null;
let scratchCanvas: OffscreenCanvas | null = null;

function ensureReady(): Promise<unknown> {
  if (!ready) {
    const wasmUrl = new URL('./pkg/qr/graceride_wasm_qr_bg.wasm', import.meta.url).href;
    ready = initQrWasm({ module_or_path: wasmUrl }).catch((err) => {
      ready = null;
      throw err;
    });
  }
  return ready;
}

self.onmessage = async (event: MessageEvent<DecodeReq>) => {
  const req = event.data;
  try {
    await ensureReady();
    if ('bitmap' in req) {
      const bitmap = req.bitmap;
      try {
        const vw = bitmap.width;
        const vh = bitmap.height;
        if (vw <= 0 || vh <= 0 || typeof OffscreenCanvas === 'undefined') {
          self.postMessage({ id: req.id, text: null });
          return;
        }
        const scale = Math.min(1, 640 / Math.max(vw, vh));
        const cw = Math.max(1, Math.floor(vw * scale));
        const ch = Math.max(1, Math.floor(vh * scale));
        if (!scratchCanvas) {
          scratchCanvas = new OffscreenCanvas(cw, ch);
        } else {
          if (scratchCanvas.width !== cw) scratchCanvas.width = cw;
          if (scratchCanvas.height !== ch) scratchCanvas.height = ch;
        }
        const ctx = scratchCanvas.getContext('2d', { willReadFrequently: true });
        if (!ctx) {
          self.postMessage({ id: req.id, text: null });
          return;
        }
        ctx.drawImage(bitmap, 0, 0, cw, ch);
        const imgData = ctx.getImageData(0, 0, cw, ch);
        const view = new Uint8Array(
          imgData.data.buffer,
          imgData.data.byteOffset,
          imgData.data.byteLength,
        );
        const text = decode_qr_rgba(view, cw, ch) ?? null;
        self.postMessage({ id: req.id, text });
      } finally {
        bitmap.close();
      }
      return;
    }

    const text = decode_qr_rgba(new Uint8Array(req.buffer), req.width, req.height) ?? null;
    self.postMessage({ id: req.id, text });
  } catch {
    self.postMessage({ id: req.id, text: null });
  }
};
