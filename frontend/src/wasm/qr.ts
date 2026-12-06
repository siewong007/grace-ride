import initQrWasm, {
  decode_qr_rgba,
  encode_qr_modules,
  encode_qr_svg,
  initSync,
} from './pkg/qr/graceride_wasm_qr.js';
import { canUseBrowserWorker, createWasmLoader } from './loader';

const qrLoader = createWasmLoader(
  () => new URL('./pkg/qr/graceride_wasm_qr_bg.wasm', import.meta.url).href,
  './pkg/qr/graceride_wasm_qr_bg.wasm',
  initQrWasm,
  initSync,
  { decode_qr_rgba, encode_qr_svg, encode_qr_modules },
);

export async function decodeQrRgbaDirect(
  rgba: Uint8Array | Uint8ClampedArray,
  width: number,
  height: number,
): Promise<string | null> {
  const mod = await qrLoader.ensure();
  const view =
    rgba instanceof Uint8Array
      ? rgba
      : new Uint8Array(rgba.buffer, rgba.byteOffset, rgba.byteLength);
  return mod.decode_qr_rgba(view, width, height) ?? null;
}

/** Generates a crisp vector SVG string for `payload` using Rust `qrcode`. */
export async function encodeQrSvg(payload: string, margin = 1): Promise<string> {
  const mod = await qrLoader.ensure();
  return mod.encode_qr_svg(payload, margin);
}

/** Generates an `<img src>` SVG data URL (`EcLevel::M`, crispEdges) without npm `qrcode`. */
export async function encodeQrSvgDataUrl(payload: string, margin = 1): Promise<string> {
  const svg = await encodeQrSvg(payload, margin);
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
}

/** Returns square side length and row-major `0`/`1` module values for testing and custom canvas drawing. */
export async function encodeQrModules(
  payload: string,
): Promise<{ size: number; modules: Uint8Array }> {
  const mod = await qrLoader.ensure();
  const raw = mod.encode_qr_modules(payload);
  const view = new DataView(raw.buffer, raw.byteOffset, raw.byteLength);
  const size = view.getUint32(0, true);
  return { size, modules: raw.subarray(4) };
}

export interface QrDecoder {
  decode(rgba: Uint8ClampedArray, width: number, height: number): Promise<string | null>;
  decodeBitmap?(bitmap: ImageBitmap): Promise<string | null>;
  dispose(): void;
}

export function createQrDecoder(): QrDecoder {
  if (canUseBrowserWorker()) {
    const worker = new Worker(new URL('./qrWorker.ts', import.meta.url), { type: 'module' });
    let nextId = 1;
    const inflight = new Map<number, (val: string | null) => void>();
    let disposed = false;

    worker.onmessage = (event: MessageEvent<{ id: number; text: string | null }>) => {
      const resolve = inflight.get(event.data.id);
      if (resolve) {
        inflight.delete(event.data.id);
        resolve(event.data.text ?? null);
      }
    };

    worker.onerror = () => {
      for (const [, resolve] of inflight) resolve(null);
      inflight.clear();
    };

    return {
      decode(rgba, width, height) {
        if (disposed) return Promise.resolve(null);
        const id = nextId++;
        const buf =
          rgba.byteOffset === 0 && rgba.byteLength === rgba.buffer.byteLength && rgba.buffer instanceof ArrayBuffer
            ? rgba.buffer
            : rgba.slice().buffer;
        return new Promise((resolve) => {
          inflight.set(id, resolve);
          worker.postMessage({ id, width, height, buffer: buf }, [buf]);
        });
      },
      decodeBitmap(bitmap) {
        if (disposed) {
          bitmap.close();
          return Promise.resolve(null);
        }
        const id = nextId++;
        return new Promise((resolve) => {
          inflight.set(id, resolve);
          try {
            worker.postMessage({ id, bitmap }, [bitmap]);
          } catch {
            inflight.delete(id);
            bitmap.close();
            resolve(null);
          }
        });
      },
      dispose() {
        if (disposed) return;
        disposed = true;
        for (const [, resolve] of inflight) resolve(null);
        inflight.clear();
        worker.terminate();
      },
    };
  }

  let disposed = false;
  return {
    async decode(rgba, width, height) {
      if (disposed) return null;
      return decodeQrRgbaDirect(rgba, width, height);
    },
    dispose() {
      disposed = true;
    },
  };
}
