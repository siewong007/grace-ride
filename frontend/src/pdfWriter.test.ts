import { beforeEach, describe, expect, it, vi } from 'vitest';
import * as downloadMod from './lib/download';
import { createPdfWriter, isLatin } from './pdfWriter';

describe('isLatin', () => {
  it('accepts letters the built-in PDF fonts can draw and rejects Chinese', () => {
    expect(isLatin('Sister Mary — Café 2026 · #4')).toBe(true);
    expect(isLatin('\u9648\u739b\u4e3d')).toBe(false);
    expect(isLatin('Mary \u9648')).toBe(false);
  });
});

describe('createPdfWriter', () => {
  const fills: string[] = [];
  let savedBlob: Blob | null = null;
  let savedFilename = '';
  const ctx = {
    fillStyle: '',
    font: '',
    textAlign: '',
    textBaseline: '',
    fillRect: vi.fn(),
    fillText: vi.fn((s: string) => fills.push(s)),
    measureText: (s: string) => ({ width: [...s].length * 10 }),
  };

  beforeEach(() => {
    fills.length = 0;
    savedBlob = null;
    savedFilename = '';
    ctx.fillText.mockClear();
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(ctx as unknown as CanvasRenderingContext2D);
    vi.spyOn(HTMLCanvasElement.prototype, 'toDataURL').mockReturnValue('data:image/jpeg;base64,/9j/4AAQSkZJRgABAQAAAP//');
    vi.spyOn(downloadMod, 'triggerBlobDownload').mockImplementation((blob, filename) => {
      savedBlob = blob;
      savedFilename = filename;
    });
  });

  it('keeps real PDF text when everything is Latin', async () => {
    const w = await createPdfWriter(['Member report', 'Mary']);
    w.band(20, 18, 170, 8);
    const h = w.text('Member report', 20, 20, { size: 18, bold: true });
    expect(h).toBeGreaterThan(0);
    w.save('r.pdf');

    expect(savedFilename).toBe('r.pdf');
    expect(savedBlob).not.toBeNull();
    const text = new TextDecoder('latin1').decode(new Uint8Array(await savedBlob!.arrayBuffer()));
    expect(text.startsWith('%PDF-1.')).toBe(true);
    expect(text).toContain('/Helvetica-Bold');
    expect(text).toContain('/FlateDecode');
    expect(text).not.toContain('/DCTDecode');
    expect(text.trimEnd().endsWith('%%EOF')).toBe(true);
  });

  it('draws Chinese on a canvas with the device fonts and puts the pages in the PDF as images', async () => {
    const w = await createPdfWriter(['\u4f1a\u5458\u62a5\u544a', 'Mary']);
    w.text('\u4f1a\u5458\u62a5\u544a', 20, 20, { size: 18 });
    expect(fills).toEqual(['\u4f1a\u5458\u62a5\u544a']);
    expect(ctx.font).toContain('PingFang SC');

    w.addPage();
    w.text('\u7b2c\u4e8c\u9875', 20, 20);
    w.save('r.pdf');

    expect(savedFilename).toBe('r.pdf');
    expect(savedBlob).not.toBeNull();
    const text = new TextDecoder('latin1').decode(new Uint8Array(await savedBlob!.arrayBuffer()));
    expect(text.startsWith('%PDF-1.')).toBe(true);
    expect(text).toContain('/Count 2');
    expect(text).toContain('/DCTDecode');
    expect(text.trimEnd().endsWith('%%EOF')).toBe(true);
  });

  it('wraps long Chinese text inside runs with no spaces, and can cut it with an ellipsis', async () => {
    const w = await createPdfWriter(['\u957f'.repeat(30)]);
    // 10 canvas px per character, 8 px per mm: 5 mm fits 4 characters.
    const wrapped = w.text('\u957f'.repeat(10), 20, 20, { maxWidth: 5 });
    expect(fills).toEqual(['\u957f\u957f\u957f\u957f', '\u957f\u957f\u957f\u957f', '\u957f\u957f']);
    const oneLine = w.text('\u957f'.repeat(10), 20, 40, { maxWidth: 5, maxLines: 1 });
    expect(fills.slice(3)).toEqual(['\u957f\u957f\u957f…']);
    expect(wrapped).toBeGreaterThan(oneLine);
  });

  it('right-aligns text against its x', async () => {
    const w = await createPdfWriter(['\u9648']);
    w.text('\u9648', 100, 20, { align: 'right' });
    expect(ctx.textAlign).toBe('right');
  });

  it('supports async worker-backed PDF saving for vector and canvas documents', async () => {
    const vec = await createPdfWriter(['Async report']);
    vec.text('Async report', 20, 20, { bold: true });
    await vec.saveAsync('async-vec.pdf');
    expect(savedFilename).toBe('async-vec.pdf');
    const vecText = new TextDecoder('latin1').decode(new Uint8Array(await savedBlob!.arrayBuffer()));
    expect(vecText.startsWith('%PDF-1.')).toBe(true);
    expect(vecText).toContain('/FlateDecode');

    const cjk = await createPdfWriter(['\u5f02\u6b65\u62a5\u544a']);
    cjk.text('\u5f02\u6b65\u62a5\u544a', 20, 20);
    await cjk.saveAsync('async-cjk.pdf');
    expect(savedFilename).toBe('async-cjk.pdf');
    const cjkText = new TextDecoder('latin1').decode(new Uint8Array(await savedBlob!.arrayBuffer()));
    expect(cjkText.startsWith('%PDF-1.')).toBe(true);
    expect(cjkText).toContain('/DCTDecode');
  });
});
