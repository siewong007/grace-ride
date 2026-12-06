/**
 * One small drawing surface for the app's PDF exports (A4, millimetres).
 *
 * PDF Base-14 fonts (Helvetica) only support WinAnsi/CP1252 characters, so CJK text would
 * render as `?`. When any text is outside WinAnsi the pages are rasterized onto a 200 DPI
 * canvas using the device's own system fonts and embedded into an A4 PDF container via WASM
 * (`DCTDecode`). WinAnsi-only exports keep selectable vector PDF text and compressed FlateDecode
 * content streams. Callers use the exact same layout API for both modes.
 */
import { triggerBlobDownload } from './lib/download';
import { ensureAdminWasm, runBuildJpegPdfWasmAsync, runBuildVectorPdfWasmAsync } from './wasm/admin';

export interface TextOptions {
  /** Point size; defaults to 11. */
  size?: number;
  bold?: boolean;
  /** Wrap to this width (mm). Without `maxLines` a long text takes as many lines as it needs. */
  maxWidth?: number;
  /** Cut off after this many lines, ending in an ellipsis. */
  maxLines?: number;
  /** `right`: `x` is the right edge of the text. */
  align?: 'left' | 'right';
}

export interface PdfWriter {
  readonly width: number;
  readonly height: number;
  /** Draws text with its top-left at (x, y); returns the height it used, in mm. */
  text(s: string, x: number, y: number, o?: TextOptions): number;
  /** A light-grey filled box, e.g. a table header band. */
  band(x: number, y: number, w: number, h: number): void;
  addPage(): void;
  save(filename: string): void;
  saveAsync(filename: string): Promise<void>;
}

const PAGE_W = 210;
const PAGE_H = 297;
const MM_PER_PT = 25.4 / 72;
const LINE = 1.35; // line height as a multiple of the font size

const CP1252_EXTRA = new Set([
  0x20ac, 0x201a, 0x0192, 0x201e, 0x2026, 0x2020, 0x2021, 0x02c6, 0x2030,
  0x0160, 0x2039, 0x0152, 0x017d, 0x2018, 0x2019, 0x201c, 0x201d, 0x2022,
  0x2013, 0x2014, 0x02dc, 0x2122, 0x0161, 0x203a, 0x0153, 0x017e, 0x0178,
]);

/** True when every character is representable in PDF WinAnsi/CP1252 encoding. */
export function isLatin(s: string): boolean {
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i);
    const isAscii = c === 0x09 || c === 0x0a || c === 0x0d || (c >= 0x20 && c <= 0x7e);
    const isLatin1 = c >= 0xa0 && c <= 0xff;
    if (!isAscii && !isLatin1 && !CP1252_EXTRA.has(c)) return false;
  }
  return true;
}

type AdminWasmModule = Awaited<ReturnType<typeof ensureAdminWasm>>;

interface WrapResult {
  lines: string[];
  widths_mm: number[];
  height_mm: number;
}

type VectorOp =
  | { op: 'band'; x: number; y: number; w: number; h: number }
  | {
      op: 'text';
      lines: string[];
      widths_mm: number[];
      x: number;
      y: number;
      size: number;
      bold: boolean;
      align: 'left' | 'right';
    };

interface VectorPage {
  ops: VectorOp[];
}

export async function createPdfWriter(texts: string[]): Promise<PdfWriter> {
  const mod = await ensureAdminWasm();
  return texts.every(isLatin) ? vectorWriter(mod) : canvasWriter(mod);
}

function vectorWriter(mod: AdminWasmModule): PdfWriter {
  const pages: VectorPage[] = [{ ops: [] }];

  return {
    width: PAGE_W,
    height: PAGE_H,
    text(s, x, y, { size = 11, bold = false, maxWidth, maxLines, align = 'left' } = {}) {
      const wrapped = JSON.parse(
        mod.pdf_measure_wrap_json(s, size, bold, maxWidth ?? undefined, maxLines ?? undefined),
      ) as WrapResult;
      pages[pages.length - 1].ops.push({
        op: 'text',
        lines: wrapped.lines,
        widths_mm: wrapped.widths_mm,
        x,
        y,
        size,
        bold,
        align,
      });
      return wrapped.height_mm;
    },
    band(x, y, w, h) {
      pages[pages.length - 1].ops.push({ op: 'band', x, y, w, h });
    },
    addPage() {
      pages.push({ ops: [] });
    },
    save(filename) {
      const bytes = mod.pdf_build_vector(JSON.stringify(pages));
      const copy = new Uint8Array(bytes.byteLength);
      copy.set(bytes);
      triggerBlobDownload(new Blob([copy], { type: 'application/pdf' }), filename);
    },
    async saveAsync(filename) {
      const bytes = await runBuildVectorPdfWasmAsync(JSON.stringify(pages));
      const copy = new Uint8Array(bytes.byteLength);
      copy.set(bytes);
      triggerBlobDownload(new Blob([copy], { type: 'application/pdf' }), filename);
    },
  };
}

const SCALE = 8; // canvas pixels per mm (about 200 dpi)
const FONT = '"PingFang SC", "Noto Sans CJK SC", "Microsoft YaHei", "Hiragino Sans GB", "Heiti SC", sans-serif';

function decodeDataUrlBytes(dataUrl: string): Uint8Array {
  const b64 = dataUrl.replace(/^data:[^,]*,/, '');
  const binary = atob(b64);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) {
    bytes[i] = binary.charCodeAt(i);
  }
  return bytes;
}

const CAN_USE_TO_BLOB = typeof navigator === 'undefined' || !/jsdom/i.test(navigator.userAgent);

interface CanvasPageSlot {
  width: number;
  height: number;
  canvas: HTMLCanvasElement | null;
  bytes?: Uint8Array;
  promise?: Promise<{ bytes: Uint8Array; width: number; height: number }>;
}

function encodeCanvasPage(
  canvas: HTMLCanvasElement,
  release: boolean,
): Promise<{ bytes: Uint8Array; width: number; height: number }> {
  const width = canvas.width;
  const height = canvas.height;
  return new Promise((resolve) => {
    const fallback = () => {
      const bytes = decodeDataUrlBytes(canvas.toDataURL('image/jpeg', 0.92));
      if (release) {
        canvas.width = 0;
        canvas.height = 0;
      }
      resolve({ bytes, width, height });
    };
    if (CAN_USE_TO_BLOB && typeof canvas.toBlob === 'function') {
      try {
        canvas.toBlob(
          (blob) => {
            if (!blob) {
              fallback();
              return;
            }
            void blob
              .arrayBuffer()
              .then((buf) => {
                if (release) {
                  canvas.width = 0;
                  canvas.height = 0;
                }
                resolve({ bytes: new Uint8Array(buf), width, height });
              })
              .catch(fallback);
          },
          'image/jpeg',
          0.92,
        );
        return;
      } catch {
        // fallback below
      }
    }
    fallback();
  });
}

function canvasWriter(mod: AdminWasmModule): PdfWriter {
  const slots: CanvasPageSlot[] = [];
  let currentSlot: CanvasPageSlot | null = null;
  let ctx: CanvasRenderingContext2D;
  const flushCurrent = () => {
    if (!currentSlot) return;
    const slot = currentSlot;
    slots.push(slot);
    currentSlot = null;
    if (CAN_USE_TO_BLOB && slot.canvas) {
      slot.promise = encodeCanvasPage(slot.canvas, true).then((res) => {
        slot.bytes = res.bytes;
        slot.canvas = null;
        return res;
      });
    }
  };
  const newPage = () => {
    flushCurrent();
    const canvas = document.createElement('canvas');
    canvas.width = PAGE_W * SCALE;
    canvas.height = PAGE_H * SCALE;
    const c = canvas.getContext('2d');
    if (!c) throw new Error('Canvas is not available');
    c.fillStyle = '#fff';
    c.fillRect(0, 0, canvas.width, canvas.height);
    c.fillStyle = '#000';
    c.textBaseline = 'top';
    currentSlot = { width: canvas.width, height: canvas.height, canvas };
    ctx = c;
  };
  newPage();

  const lineH = (size: number) => size * MM_PER_PT * LINE;
  /** Greedy wrap that also breaks inside runs of Chinese and honours explicit newlines. */
  const wrap = (s: string, maxPx: number): string[] => {
    const out: string[] = [];
    for (const para of s.split(/\r?\n/)) {
      let line = '';
      for (const ch of para) {
        if (line && ctx.measureText(line + ch).width > maxPx) {
          out.push(line);
          line = ch === ' ' ? '' : ch;
        } else {
          line += ch;
        }
      }
      out.push(line);
    }
    return out;
  };

  return {
    width: PAGE_W,
    height: PAGE_H,
    text(s, x, y, { size = 11, bold = false, maxWidth, maxLines, align = 'left' } = {}) {
      ctx.font = `${bold ? '700 ' : ''}${size * MM_PER_PT * SCALE}px ${FONT}`;
      let lines = maxWidth ? wrap(s, maxWidth * SCALE) : [s];
      if (maxLines && lines.length > maxLines) {
        lines = lines.slice(0, maxLines);
        let last = lines[maxLines - 1];
        while (last && ctx.measureText(`${last}…`).width > (maxWidth ?? Infinity) * SCALE) last = last.slice(0, -1);
        lines[maxLines - 1] = `${last}…`;
      }
      ctx.textAlign = align === 'right' ? 'right' : 'left';
      lines.forEach((ln, i) => ctx.fillText(ln, x * SCALE, (y + i * lineH(size)) * SCALE));
      return lines.length * lineH(size);
    },
    band(x, y, w, h) {
      ctx.fillStyle = '#f5f5f5';
      ctx.fillRect(x * SCALE, y * SCALE, w * SCALE, h * SCALE);
      ctx.fillStyle = '#000';
    },
    addPage: newPage,
    save(filename) {
      const allSlots = currentSlot ? [...slots, currentSlot] : [...slots];
      currentSlot = null;
      const jpegPages: Uint8Array[] = [];
      const widthsArr: number[] = [];
      const heightsArr: number[] = [];
      for (const s of allSlots) {
        if (s.bytes) {
          jpegPages.push(s.bytes);
        } else if (s.canvas) {
          jpegPages.push(decodeDataUrlBytes(s.canvas.toDataURL('image/jpeg', 0.92)));
          s.canvas.width = 0;
          s.canvas.height = 0;
          s.canvas = null;
        }
        widthsArr.push(s.width);
        heightsArr.push(s.height);
      }
      const widths = new Uint32Array(widthsArr);
      const heights = new Uint32Array(heightsArr);
      const bytes = mod.pdf_build_jpeg_pages(jpegPages, widths, heights);
      const copy = new Uint8Array(bytes.byteLength);
      copy.set(bytes);
      triggerBlobDownload(new Blob([copy], { type: 'application/pdf' }), filename);
    },
    async saveAsync(filename) {
      const allSlots = currentSlot ? [...slots, currentSlot] : [...slots];
      currentSlot = null;
      const encoded = await Promise.all(
        allSlots.map((s) => {
          if (s.bytes) return Promise.resolve({ bytes: s.bytes, width: s.width, height: s.height });
          if (s.promise) return s.promise;
          return encodeCanvasPage(s.canvas!, true).then((res) => {
            s.bytes = res.bytes;
            s.canvas = null;
            return res;
          });
        }),
      );
      const jpegPages = encoded.map((p) => p.bytes);
      const widths = Uint32Array.from(encoded, (p) => p.width);
      const heights = Uint32Array.from(encoded, (p) => p.height);
      const bytes = await runBuildJpegPdfWasmAsync(jpegPages, widths, heights);
      const copy = new Uint8Array(bytes.byteLength);
      copy.set(bytes);
      triggerBlobDownload(new Blob([copy], { type: 'application/pdf' }), filename);
    },
  };
}
