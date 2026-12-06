import { describe, expect, it } from 'vitest';
import { decodeQrRgbaDirect, encodeQrModules, encodeQrSvgDataUrl } from './qr';

async function renderQrRgba(
  payload: string,
  inverted = false,
): Promise<{ data: Uint8ClampedArray; width: number; height: number }> {
  const { size: side, modules } = await encodeQrModules(payload);
  const quiet = 4;
  const scale = 4;
  const total = (side + quiet * 2) * scale;
  const data = new Uint8ClampedArray(total * total * 4);
  const bg = inverted ? 12 : 250;
  const fg = inverted ? 245 : 12;

  for (let y = 0; y < total; y++) {
    for (let x = 0; x < total; x++) {
      const mx = Math.floor(x / scale) - quiet;
      const my = Math.floor(y / scale) - quiet;
      const dark = mx >= 0 && my >= 0 && mx < side && my < side && modules[my * side + mx] === 1;
      const v = dark ? fg : bg;
      const idx = (y * total + x) * 4;
      data[idx] = v;
      data[idx + 1] = v;
      data[idx + 2] = v;
      data[idx + 3] = 255;
    }
  }
  return { data, width: total, height: total };
}

describe('WASM QR codec (rqrr + qrcode)', () => {
  it('encodes crisp SVG data URLs and decodes standard and inverted QR frames', async () => {
    const url = 'https://graceride.example/events/9/checkin?code=CHECK123';
    const svgUrl = await encodeQrSvgDataUrl(url, 1);
    expect(svgUrl.startsWith('data:image/svg+xml;charset=utf-8,')).toBe(true);
    expect(decodeURIComponent(svgUrl)).toContain('<svg ');

    const normal = await renderQrRgba(url, false);
    await expect(decodeQrRgbaDirect(normal.data, normal.width, normal.height)).resolves.toBe(url);

    const inverted = await renderQrRgba('GR-PASS:42:XYZ', true);
    await expect(decodeQrRgbaDirect(inverted.data, inverted.width, inverted.height)).resolves.toBe('GR-PASS:42:XYZ');
  });

  it('decodes low-contrast and center-ROI QR frames', async () => {
    const { data: low, width, height } = await renderQrRgba('GR-LOWLIGHT-42', false);
    for (let i = 0; i < low.length; i += 4) {
      const scaled = 92 + Math.floor((low[i] * 40) / 255);
      low[i] = scaled;
      low[i + 1] = scaled;
      low[i + 2] = scaled;
    }
    await expect(decodeQrRgbaDirect(low, width, height)).resolves.toBe('GR-LOWLIGHT-42');

    const small = await renderQrRgba('GR-ROI-CHECKIN', false);
    const fw = 360;
    const fh = 360;
    const frame = new Uint8ClampedArray(fw * fh * 4).fill(240);
    const ox = Math.floor((fw - small.width) / 2);
    const oy = Math.floor((fh - small.height) / 2);
    for (let y = 0; y < small.height; y++) {
      for (let x = 0; x < small.width; x++) {
        const src = (y * small.width + x) * 4;
        const dst = ((oy + y) * fw + (ox + x)) * 4;
        frame[dst] = small.data[src];
        frame[dst + 1] = small.data[src + 1];
        frame[dst + 2] = small.data[src + 2];
        frame[dst + 3] = 255;
      }
    }
    await expect(decodeQrRgbaDirect(frame, fw, fh)).resolves.toBe('GR-ROI-CHECKIN');
  });

  it('returns null for blank frames or invalid dimensions', async () => {
    const blank = new Uint8ClampedArray(120 * 120 * 4).fill(245);
    await expect(decodeQrRgbaDirect(blank, 120, 120)).resolves.toBeNull();
    await expect(decodeQrRgbaDirect(new Uint8ClampedArray(4), 0, 0)).resolves.toBeNull();
  });
});
