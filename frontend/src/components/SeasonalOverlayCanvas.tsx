import { useEffect, useRef } from 'react';
import type { SeasonalTheme } from '../seasonal';

/* ---------- Color & CSS Token Bridge (zero literal hexes in TSX) ---------- */

type Rgb = readonly [number, number, number];

interface SeasonalPalette {
  aurora: [Rgb, Rgb, Rgb];
  ribbonCore: Rgb;
  ribbonGlow: Rgb;
  particles: [Rgb, Rgb, Rgb];
  spark: Rgb;
  glow: Rgb;
  snowTop: Rgb;
  snowMid: Rgb;
  snowShadow: Rgb;
  snowRidge: Rgb;
  snowInk: Rgb;
  primary: Rgb;
  accent2: Rgb;
  isDark: boolean;
  key: string;
}

function parseHexPair(a: string, b: string): number {
  const n = Number.parseInt(a + b, 16);
  return Number.isFinite(n) ? n : 255;
}

function parseRgb(color: string, fallback: Rgb = [255, 255, 255]): Rgb {
  const s = color.trim();
  if (!s || s === 'transparent') return [0, 0, 0];
  if (s.charCodeAt(0) === 35) {
    const raw = s.slice(1);
    if (raw.length === 3) {
      return [
        parseHexPair(raw[0], raw[0]),
        parseHexPair(raw[1], raw[1]),
        parseHexPair(raw[2], raw[2]),
      ];
    }
    if (raw.length >= 6) {
      return [
        parseHexPair(raw[0], raw[1]),
        parseHexPair(raw[2], raw[3]),
        parseHexPair(raw[4], raw[5]),
      ];
    }
  }
  const nums = s.match(/\d+(\.\d+)?/g);
  if (nums && nums.length >= 3) {
    return [Number(nums[0]), Number(nums[1]), Number(nums[2])];
  }
  return fallback;
}

function rgba(rgb: Rgb, alpha: number): string {
  const a = alpha <= 0 ? 0 : alpha >= 1 ? 1 : Math.round(alpha * 1000) / 1000;
  return `rgba(${rgb[0]},${rgb[1]},${rgb[2]},${a})`;
}

function readSeasonalPalette(): SeasonalPalette {
  const darkMedia =
    typeof window !== 'undefined' &&
    typeof window.matchMedia === 'function' &&
    window.matchMedia('(prefers-color-scheme: dark)').matches;
  const themeAttr =
    typeof document !== 'undefined' ? document.documentElement.getAttribute('data-theme') : null;
  const isDark = themeAttr === 'dark' || (themeAttr !== 'light' && darkMedia);

  if (typeof getComputedStyle !== 'function' || typeof document === 'undefined') {
    const fallbackInk: Rgb = isDark ? [245, 250, 255] : [255, 255, 255];
    return {
      aurora: [
        [156, 221, 248],
        [194, 235, 249],
        [123, 188, 230],
      ],
      ribbonCore: [103, 185, 224],
      ribbonGlow: [189, 232, 250],
      particles: [fallbackInk, [226, 243, 253], [140, 201, 232]],
      spark: [30, 91, 115],
      glow: [191, 230, 250],
      snowTop: [255, 255, 255],
      snowMid: [234, 244, 250],
      snowShadow: [196, 219, 232],
      snowRidge: [215, 234, 245],
      snowInk: fallbackInk,
      primary: [30, 91, 115],
      accent2: [123, 211, 247],
      isDark,
      key: isDark ? 'd' : 'l',
    };
  }

  const style = getComputedStyle(document.documentElement);
  const v = (name: string, fb: Rgb): Rgb => {
    const raw = style.getPropertyValue(name);
    return raw ? parseRgb(raw, fb) : fb;
  };

  const aurora1 = v('--season-aurora-1', [156, 221, 248]);
  const aurora2 = v('--season-aurora-2', [194, 235, 249]);
  const aurora3 = v('--season-aurora-3', [123, 188, 230]);
  const particle1 = v('--season-particle-1', [255, 255, 255]);
  const particle2 = v('--season-particle-2', [226, 243, 253]);
  const particle3 = v('--season-particle-3', [140, 201, 232]);
  const spark = v('--season-spark', [30, 91, 115]);
  const snowTop = v('--season-snow-top', [255, 255, 255]);
  const snowInk = v('--season-snow-ink', [255, 255, 255]);

  return {
    aurora: [aurora1, aurora2, aurora3],
    ribbonCore: v('--season-ribbon-core', [103, 185, 224]),
    ribbonGlow: v('--season-ribbon-glow', [189, 232, 250]),
    particles: [particle1, particle2, particle3],
    spark,
    glow: v('--season-glow', [191, 230, 250]),
    snowTop,
    snowMid: v('--season-snow-mid', [234, 244, 250]),
    snowShadow: v('--season-snow-shadow', [196, 219, 232]),
    snowRidge: v('--season-snow-ridge', [215, 234, 245]),
    snowInk,
    primary: v('--primary', [30, 91, 115]),
    accent2: v('--season-accent-2', [123, 211, 247]),
    isDark,
    key: `${snowInk.join(',')}|${particle1.join(',')}|${particle3.join(',')}|${spark.join(',')}|${isDark ? 'd' : 'l'}`,
  };
}

/* ---------- Pre-Baked Sprite, Glow & Noise Texture Atlas ---------- */

type SnowSpriteKind = 'fluffy1' | 'fluffy2' | 'mist' | 'dendrite' | 'plate' | 'bokeh';

interface SnowAtlas {
  inkKey: string;
  sprites: Record<SnowSpriteKind, HTMLCanvasElement>;
  glows: [HTMLCanvasElement, HTMLCanvasElement, HTMLCanvasElement];
  mistPuff: HTMLCanvasElement;
  noiseTile: HTMLCanvasElement;
}

function makeSpriteCanvas(size: number, draw: (ctx: CanvasRenderingContext2D, mid: number) => void): HTMLCanvasElement | null {
  const canvas = document.createElement('canvas');
  canvas.width = size;
  canvas.height = size;
  const ctx = canvas.getContext('2d');
  if (!ctx) return null;
  draw(ctx, size * 0.5);
  return canvas;
}

function buildSnowAtlas(pal: SeasonalPalette): SnowAtlas | null {
  const S = 72;
  const ink = pal.snowInk;
  const coolTint = pal.particles[2];

  const renderClump = (puffs: readonly [number, number, number][]) =>
    makeSpriteCanvas(S, (ctx, mid) => {
      const halo = ctx.createRadialGradient(mid, mid, 1, mid, mid, S * 0.44);
      halo.addColorStop(0, rgba(ink, 0.36));
      halo.addColorStop(0.55, rgba(coolTint, 0.14));
      halo.addColorStop(1, rgba(ink, 0));
      ctx.fillStyle = halo;
      ctx.beginPath();
      ctx.arc(mid, mid, S * 0.44, 0, Math.PI * 2);
      ctx.fill();

      for (const [dx, dy, pr] of puffs) {
        const cx = mid + dx;
        const cy = mid + dy;
        const g = ctx.createRadialGradient(cx, cy, 0, cx, cy, pr);
        g.addColorStop(0, rgba(ink, 0.88));
        g.addColorStop(0.55, rgba(ink, 0.48));
        g.addColorStop(1, rgba(ink, 0));
        ctx.fillStyle = g;
        ctx.beginPath();
        ctx.arc(cx, cy, pr, 0, Math.PI * 2);
        ctx.fill();
      }
    });

  const fluffy1 = renderClump([
    [0, 0, 12],
    [-8, -5, 9],
    [8, -3, 10],
    [-4, 8, 9],
    [7, 7, 8],
    [0, -9, 7],
  ]);
  const fluffy2 = renderClump([
    [0, 0, 11],
    [-7, 4, 10],
    [7, -5, 9],
    [-5, -7, 8],
    [9, 4, 8],
    [1, 10, 7],
  ]);

  const mist = makeSpriteCanvas(S, (ctx, mid) => {
    const g = ctx.createRadialGradient(mid, mid, 0, mid, mid, S * 0.46);
    g.addColorStop(0, rgba(ink, 0.92));
    g.addColorStop(0.32, rgba(ink, 0.52));
    g.addColorStop(0.7, rgba(coolTint, 0.14));
    g.addColorStop(1, rgba(ink, 0));
    ctx.fillStyle = g;
    ctx.beginPath();
    ctx.arc(mid, mid, S * 0.46, 0, Math.PI * 2);
    ctx.fill();
  });

  const bokeh = makeSpriteCanvas(48, (ctx, mid) => {
    const c = pal.particles[0];
    const g = ctx.createRadialGradient(mid, mid, 0, mid, mid, mid);
    g.addColorStop(0, rgba(c, 0.9));
    g.addColorStop(0.55, rgba(c, 0.35));
    g.addColorStop(1, rgba(c, 0));
    ctx.fillStyle = g;
    ctx.beginPath();
    ctx.arc(mid, mid, mid, 0, Math.PI * 2);
    ctx.fill();
  });

  const mistPuff = makeSpriteCanvas(48, (ctx, mid) => {
    const g = ctx.createRadialGradient(mid, mid, 0, mid, mid, mid);
    g.addColorStop(0, rgba(pal.snowTop, 1));
    g.addColorStop(1, rgba(pal.snowTop, 0));
    ctx.fillStyle = g;
    ctx.beginPath();
    ctx.arc(mid, mid, mid, 0, Math.PI * 2);
    ctx.fill();
  });

  const makeGlowSprite = (col: Rgb) =>
    makeSpriteCanvas(48, (ctx, mid) => {
      const g = ctx.createRadialGradient(mid, mid, 0, mid, mid, mid);
      g.addColorStop(0, rgba(pal.spark, 1));
      g.addColorStop(0.5, rgba(col, 0.45));
      g.addColorStop(1, rgba(col, 0));
      ctx.fillStyle = g;
      ctx.beginPath();
      ctx.arc(mid, mid, mid, 0, Math.PI * 2);
      ctx.fill();
    });

  const glow0 = makeGlowSprite(pal.particles[0]);
  const glow1 = makeGlowSprite(pal.particles[1]);
  const glow2 = makeGlowSprite(pal.particles[2]);

  const dendrite = makeSpriteCanvas(S, (ctx, mid) => {
    const g = ctx.createRadialGradient(mid, mid, 0, mid, mid, S * 0.45);
    g.addColorStop(0, rgba(ink, 0.5));
    g.addColorStop(0.45, rgba(coolTint, 0.16));
    g.addColorStop(1, rgba(ink, 0));
    ctx.fillStyle = g;
    ctx.beginPath();
    ctx.arc(mid, mid, S * 0.45, 0, Math.PI * 2);
    ctx.fill();

    ctx.save();
    ctx.translate(mid, mid);
    ctx.strokeStyle = rgba(ink, 0.94);
    ctx.lineCap = 'round';
    ctx.lineJoin = 'round';
    const armLen = S * 0.36;
    for (let i = 0; i < 6; i++) {
      ctx.save();
      ctx.rotate((i * Math.PI) / 3);
      ctx.lineWidth = 1.6;
      ctx.beginPath();
      ctx.moveTo(0, 0);
      ctx.lineTo(0, -armLen);
      ctx.stroke();

      ctx.lineWidth = 1.15;
      for (const [ratio, bLen] of [
        [0.42, 0.25],
        [0.68, 0.2],
        [0.86, 0.11],
      ] as const) {
        const y = -armLen * ratio;
        const bl = armLen * bLen;
        ctx.beginPath();
        ctx.moveTo(0, y);
        ctx.lineTo(-bl * 0.72, y - bl * 0.72);
        ctx.moveTo(0, y);
        ctx.lineTo(bl * 0.72, y - bl * 0.72);
        ctx.stroke();
      }
      ctx.restore();
    }
    ctx.fillStyle = rgba(ink, 0.96);
    ctx.beginPath();
    for (let i = 0; i < 6; i++) {
      const a = (i * Math.PI) / 3;
      const px = Math.cos(a) * 3.8;
      const py = Math.sin(a) * 3.8;
      if (i === 0) ctx.moveTo(px, py);
      else ctx.lineTo(px, py);
    }
    ctx.closePath();
    ctx.fill();
    ctx.restore();
  });

  const plate = makeSpriteCanvas(S, (ctx, mid) => {
    const g = ctx.createRadialGradient(mid, mid, 0, mid, mid, S * 0.42);
    g.addColorStop(0, rgba(ink, 0.42));
    g.addColorStop(0.6, rgba(coolTint, 0.15));
    g.addColorStop(1, rgba(ink, 0));
    ctx.fillStyle = g;
    ctx.beginPath();
    ctx.arc(mid, mid, S * 0.42, 0, Math.PI * 2);
    ctx.fill();

    ctx.save();
    ctx.translate(mid, mid);
    ctx.fillStyle = rgba(ink, 0.62);
    ctx.strokeStyle = rgba(ink, 0.92);
    ctx.lineWidth = 1.4;
    ctx.beginPath();
    for (let i = 0; i < 6; i++) {
      const a = (i * Math.PI) / 3;
      const px = Math.cos(a) * 16;
      const py = Math.sin(a) * 16;
      if (i === 0) ctx.moveTo(px, py);
      else ctx.lineTo(px, py);
    }
    ctx.closePath();
    ctx.fill();
    ctx.stroke();

    ctx.lineWidth = 0.9;
    ctx.strokeStyle = rgba(coolTint, 0.85);
    ctx.beginPath();
    for (let i = 0; i < 6; i++) {
      const a = (i * Math.PI) / 3;
      const px = Math.cos(a) * 9.5;
      const py = Math.sin(a) * 9.5;
      if (i === 0) ctx.moveTo(px, py);
      else ctx.lineTo(px, py);
    }
    ctx.closePath();
    ctx.stroke();
    ctx.restore();
  });

  const noiseTile = makeSpriteCanvas(64, (ctx) => {
    let seed = 1337;
    const rand = () => {
      seed = (seed * 16807) % 2147483647;
      return (seed - 1) / 2147483646;
    };
    for (let i = 0; i < 160; i++) {
      const gx = rand() * 64;
      const gy = rand() * 64;
      const r = 0.6 + rand() * 1.4;
      ctx.fillStyle =
        rand() > 0.35
          ? rgba(ink, 0.08 + rand() * 0.14)
          : rgba(coolTint, 0.08 + rand() * 0.1);
      ctx.beginPath();
      ctx.arc(gx, gy, r, 0, Math.PI * 2);
      ctx.fill();
    }
  });

  if (!fluffy1 || !fluffy2 || !mist || !bokeh || !mistPuff || !glow0 || !glow1 || !glow2 || !dendrite || !plate || !noiseTile) {
    return null;
  }

  return {
    inkKey: pal.key,
    sprites: { fluffy1, fluffy2, mist, dendrite, plate, bokeh },
    glows: [glow0, glow1, glow2],
    mistPuff,
    noiseTile,
  };
}

/* ---------- 5-Layer Frozen-Caliber Particle, Ribbon, Bloom & Snow Physics Types ---------- */

const RIBBON_SEGS = 36;
const FRAME_INTERVAL_MS = 32;
const AURORA_INTERVAL_MS = 100;

interface WindRibbon {
  yBase: number;
  amp: number;
  freq: number;
  phase: number;
  speed: number;
  head: number;
  width: number;
}

interface GrowingBloom {
  x: number;
  y: number;
  maxR: number;
  rot: number;
  age: number;
  growDur: number;
  holdDur: number;
  fadeDur: number;
  seed: number;
}

interface MistPuff {
  x: number;
  y: number;
  vx: number;
  vy: number;
  r: number;
  maxR: number;
  alpha: number;
  life: number;
  maxLife: number;
}

interface AmbientParticle {
  x: number;
  y: number;
  vx: number;
  vy: number;
  r: number;
  alpha: number;
  colorIdx: 0 | 1 | 2;
  kind: SnowSpriteKind | 'star' | 'petal' | 'spark' | 'ember';
  depth: number;
  phase: number;
  rot: number;
  vRot: number;
  tumble: number;
  vTumble: number;
  bouncesLeft: number;
  stillTimer: number;
  temp?: boolean;
}

interface GroundGlitter {
  col: number;
  phase: number;
  speed: number;
  r: number;
}

/* ---------- Layer 1: Aurora Curtains (rendered into quarter-res offscreen cache) ---------- */

function drawAuroraCurtains(
  ctx: CanvasRenderingContext2D,
  w: number,
  h: number,
  t: number,
  pal: SeasonalPalette,
  season: SeasonalTheme,
  applyBlend = true,
): void {
  ctx.save();
  if (applyBlend) {
    ctx.globalCompositeOperation = pal.isDark ? 'lighter' : 'source-over';
  }
  const baseOpacity =
    season === 'christmas' ? (pal.isDark ? 0.12 : 0.10) : pal.isDark ? 0.09 : 0.08;

  for (let band = 0; band < 3; band++) {
    const col = pal.aurora[band % 3];
    const yBase = h * (0.02 + band * 0.045);
    const amp = h * (0.025 + band * 0.01);
    const curtainH = h * (0.18 + band * 0.04);
    const step = Math.max(18, Math.floor(w / 24));

    ctx.beginPath();
    ctx.moveTo(-20, yBase);
    for (let x = 0; x <= w + step; x += step) {
      const y =
        yBase +
        Math.sin(x * 0.0042 + t * (0.35 + band * 0.08) + band * 1.4) * amp +
        Math.cos(x * 0.0085 - t * 0.25 + band) * (amp * 0.42);
      ctx.lineTo(x, y);
    }
    ctx.lineTo(w + 20, yBase + curtainH);
    ctx.lineTo(-20, yBase + curtainH);
    ctx.closePath();

    const grad = ctx.createLinearGradient(0, yBase - amp, 0, yBase + curtainH);
    grad.addColorStop(0, rgba(col, 0));
    grad.addColorStop(0.28, rgba(col, baseOpacity * (1 - band * 0.16)));
    grad.addColorStop(0.68, rgba(col, baseOpacity * 0.42));
    grad.addColorStop(1, rgba(col, 0));
    ctx.fillStyle = grad;
    ctx.fill();
  }

  ctx.restore();
}

/* ---------- Layer 2: Perimeter Magic Wind Ribbons (zero-GC Float32Array path buffer) ---------- */

function updateAndDrawRibbons(
  ctx: CanvasRenderingContext2D,
  ribbons: WindRibbon[],
  pts: Float32Array,
  w: number,
  h: number,
  t: number,
  dt: number,
  pal: SeasonalPalette,
  season: SeasonalTheme,
): void {
  ctx.save();
  ctx.globalCompositeOperation = pal.isDark ? 'lighter' : 'source-over';
  const seasonScale = season === 'christmas' ? 0.40 : 0.68;

  for (let idx = 0; idx < ribbons.length; idx++) {
    const rb = ribbons[idx];
    if (w < 640 && idx === 0) continue;
    rb.head += rb.speed * dt;
    if (rb.head > 1.38) {
      rb.head = -0.35;
      rb.yBase = idx === 0 ? 0.06 + Math.random() * 0.04 : 0.86 + Math.random() * 0.05;
      rb.phase = Math.random() * Math.PI * 2;
    }

    const tailSpan = 0.46;
    const amp = Math.min(rb.amp, h * 0.022);
    for (let i = 0; i <= RIBBON_SEGS; i++) {
      const f = i / RIBBON_SEGS;
      const u = rb.head - (1 - f) * tailSpan;
      const x = u * w;
      const y =
        rb.yBase * h +
        Math.sin(u * Math.PI * 2 * rb.freq + t * 0.85 + rb.phase) * amp +
        Math.cos(u * Math.PI * 3.1 - t * 0.55) * (amp * 0.38);
      pts[i * 2] = x;
      pts[i * 2 + 1] = y;
    }

    const p0x = pts[0];
    const p0y = pts[1];
    const lastOff = RIBBON_SEGS * 2;
    const pLastX = pts[lastOff];
    const pLastY = pts[lastOff + 1];

    ctx.lineCap = 'round';
    ctx.lineJoin = 'round';

    const glowGrad = ctx.createLinearGradient(p0x, p0y, pLastX, pLastY);
    glowGrad.addColorStop(0, rgba(pal.ribbonGlow, 0));
    glowGrad.addColorStop(
      0.45,
      rgba(pal.ribbonGlow, (pal.isDark ? 0.14 : 0.16) * seasonScale),
    );
    glowGrad.addColorStop(
      0.88,
      rgba(pal.ribbonGlow, (pal.isDark ? 0.24 : 0.26) * seasonScale),
    );
    glowGrad.addColorStop(1, rgba(pal.ribbonCore, 0));
    ctx.strokeStyle = glowGrad;
    ctx.lineWidth = rb.width * 7;
    ctx.beginPath();
    ctx.moveTo(pts[0], pts[1]);
    for (let i = 1; i <= RIBBON_SEGS; i++) {
      ctx.lineTo(pts[i * 2], pts[i * 2 + 1]);
    }
    ctx.stroke();

    const midGrad = ctx.createLinearGradient(p0x, p0y, pLastX, pLastY);
    midGrad.addColorStop(0, rgba(pal.ribbonCore, 0));
    midGrad.addColorStop(
      0.55,
      rgba(pal.ribbonCore, (pal.isDark ? 0.26 : 0.28) * seasonScale),
    );
    midGrad.addColorStop(
      0.92,
      rgba(pal.ribbonCore, (pal.isDark ? 0.52 : 0.45) * seasonScale),
    );
    midGrad.addColorStop(1, rgba(pal.ribbonCore, 0));
    ctx.strokeStyle = midGrad;
    ctx.lineWidth = rb.width * 2.1;
    ctx.stroke();

    ctx.strokeStyle = rgba(pal.spark, (pal.isDark ? 0.62 : 0.45) * seasonScale);
    ctx.lineWidth = 1.05;
    ctx.beginPath();
    const startCore = Math.floor(RIBBON_SEGS * 0.55);
    for (let i = startCore; i <= RIBBON_SEGS; i++) {
      const px = pts[i * 2];
      const py = pts[i * 2 + 1];
      if (i === startCore) ctx.moveTo(px, py);
      else ctx.lineTo(px, py);
    }
    ctx.stroke();

    if (pLastX > -10 && pLastX < w + 10) {
      const flair = (pal.isDark ? 0.72 : 0.55) * seasonScale;
      const rg = ctx.createRadialGradient(pLastX, pLastY, 0, pLastX, pLastY, 13);
      rg.addColorStop(0, rgba(pal.spark, flair));
      rg.addColorStop(0.45, rgba(pal.ribbonCore, 0.28 * seasonScale));
      rg.addColorStop(1, rgba(pal.ribbonGlow, 0));
      ctx.fillStyle = rg;
      ctx.beginPath();
      ctx.arc(pLastX, pLastY, 13, 0, Math.PI * 2);
      ctx.fill();
    }
  }

  ctx.restore();
}

/* ---------- Layer 3: Real-Time Growing Fractal Crystal & Ethnic Blooms ---------- */

function drawSnowflakeBranch(
  ctx: CanvasRenderingContext2D,
  len: number,
  progress: number,
  color: Rgb,
  alpha: number,
  lineW: number,
  depth: number,
): void {
  if (progress <= 0 || len < 2) return;
  const curLen = len * Math.min(1, progress);
  ctx.strokeStyle = rgba(color, alpha);
  ctx.lineWidth = lineW;
  ctx.lineCap = 'round';
  ctx.beginPath();
  ctx.moveTo(0, 0);
  ctx.lineTo(0, -curLen);
  ctx.stroke();

  if (depth > 0 && progress > 0.35) {
    const subProg = (progress - 0.35) / 0.65;
    for (const ratio of [0.46, 0.74]) {
      const by = -len * ratio;
      if (Math.abs(by) <= curLen) {
        const subLen = len * (ratio === 0.46 ? 0.38 : 0.24);
        for (const dir of [-1, 1]) {
          ctx.save();
          ctx.translate(0, by);
          ctx.rotate(dir * (Math.PI / 3));
          drawSnowflakeBranch(ctx, subLen, subProg, color, alpha * 0.88, lineW * 0.72, depth - 1);
          ctx.restore();
        }
      }
    }
  }
}

function drawGrowingCrystalBloom(
  ctx: CanvasRenderingContext2D,
  bloom: GrowingBloom,
  pal: SeasonalPalette,
  season: SeasonalTheme,
): void {
  const { age, growDur, holdDur, fadeDur } = bloom;
  let growth = 1;
  let alphaEnv: number;
  if (age < growDur) {
    const p = age / growDur;
    growth = 1 - Math.pow(1 - p, 3);
    alphaEnv = Math.min(1, p * 2.2);
  } else if (age < growDur + holdDur) {
    alphaEnv = 1;
  } else {
    const p = (age - growDur - holdDur) / fadeDur;
    alphaEnv = Math.max(0, 1 - p);
  }
  if (alphaEnv <= 0.01) return;

  const baseAlpha = alphaEnv * (pal.isDark ? 0.42 : 0.36);
  const c1 = pal.ribbonCore;
  const c2 = pal.ribbonGlow;
  const sp = pal.spark;

  ctx.save();
  ctx.translate(bloom.x, bloom.y);
  ctx.rotate(bloom.rot);
  ctx.globalCompositeOperation = pal.isDark ? 'lighter' : 'source-over';

  const halo = ctx.createRadialGradient(0, 0, 0, 0, 0, bloom.maxR * growth * 1.18);
  halo.addColorStop(0, rgba(c2, baseAlpha * 0.22));
  halo.addColorStop(0.65, rgba(c1, baseAlpha * 0.07));
  halo.addColorStop(1, rgba(c1, 0));
  ctx.fillStyle = halo;
  ctx.beginPath();
  ctx.arc(0, 0, bloom.maxR * growth * 1.18, 0, Math.PI * 2);
  ctx.fill();

  if (season === 'christmas') {
    for (let i = 0; i < 6; i++) {
      ctx.save();
      ctx.rotate((i * Math.PI) / 3);
      drawSnowflakeBranch(ctx, bloom.maxR, growth, c1, baseAlpha, 1.55, 2);
      ctx.restore();
    }
    if (growth > 0.25) {
      const pR = bloom.maxR * 0.26 * Math.min(1, (growth - 0.25) / 0.75);
      ctx.strokeStyle = rgba(sp, baseAlpha * 0.85);
      ctx.lineWidth = 1.05;
      ctx.beginPath();
      for (let i = 0; i < 6; i++) {
        const a = (i * Math.PI) / 3 + Math.PI / 6;
        const px = Math.cos(a) * pR;
        const py = Math.sin(a) * pR;
        if (i === 0) ctx.moveTo(px, py);
        else ctx.lineTo(px, py);
      }
      ctx.closePath();
      ctx.stroke();
    }
  } else if (season === 'hari_raya') {
    const r = bloom.maxR * growth;
    ctx.strokeStyle = rgba(c1, baseAlpha);
    ctx.lineWidth = 1.25;
    for (let k = 0; k < 2; k++) {
      ctx.save();
      ctx.rotate((k * Math.PI) / 4);
      const s = r * 0.68;
      ctx.strokeRect(-s, -s, s * 2, s * 2);
      ctx.restore();
    }
    if (growth > 0.35) {
      const innerR = r * 0.35;
      ctx.strokeStyle = rgba(sp, baseAlpha * 0.9);
      ctx.beginPath();
      ctx.arc(0, 0, innerR, 0, Math.PI * 2);
      ctx.stroke();
    }
    ctx.fillStyle = rgba(sp, baseAlpha);
    ctx.beginPath();
    ctx.arc(0, 0, 2.4, 0, Math.PI * 2);
    ctx.fill();
  } else if (season === 'chinese_new_year') {
    const r = bloom.maxR * growth;
    ctx.strokeStyle = rgba(c1, baseAlpha);
    ctx.fillStyle = rgba(c2, baseAlpha * 0.18);
    ctx.lineWidth = 1.3;
    for (let i = 0; i < 5; i++) {
      ctx.save();
      ctx.rotate((i * Math.PI * 2) / 5);
      ctx.beginPath();
      ctx.ellipse(0, -r * 0.5, r * 0.25, r * 0.48, 0, 0, Math.PI * 2);
      ctx.fill();
      ctx.stroke();
      ctx.restore();
    }
    ctx.strokeStyle = rgba(sp, baseAlpha * 0.72);
    ctx.beginPath();
    ctx.arc(0, 0, r * 0.95, 0, Math.PI * 2 * growth);
    ctx.stroke();
  } else {
    const petals = 12;
    const r = bloom.maxR * growth;
    ctx.strokeStyle = rgba(c1, baseAlpha);
    ctx.fillStyle = rgba(c2, baseAlpha * 0.15);
    ctx.lineWidth = 1.15;
    for (let i = 0; i < petals; i++) {
      ctx.save();
      ctx.rotate((i * Math.PI * 2) / petals);
      ctx.beginPath();
      ctx.moveTo(0, 0);
      ctx.quadraticCurveTo(r * 0.2, -r * 0.45, 0, -r * 0.92);
      ctx.quadraticCurveTo(-r * 0.2, -r * 0.45, 0, 0);
      ctx.fill();
      ctx.stroke();
      ctx.restore();
    }
    ctx.strokeStyle = rgba(sp, baseAlpha * 0.7);
    ctx.beginPath();
    ctx.arc(0, 0, r * 0.36, 0, Math.PI * 2);
    ctx.stroke();
  }

  ctx.restore();
}

/* ---------- Layer 5: Elastic Snowpack Heightfield Renderer ---------- */

function drawSnowpackBody(
  ctx: CanvasRenderingContext2D,
  w: number,
  h: number,
  cols: number,
  colW: number,
  snowHeight: Float32Array,
  pattern: CanvasPattern | null,
  pal: SeasonalPalette,
): void {
  const sampleAt = (c: number) => snowHeight[Math.max(0, Math.min(cols - 1, c))];
  let minTopY = h - 4;

  ctx.save();
  // Receding cool ridge behind foreground snowpack
  ctx.beginPath();
  ctx.moveTo(0, h);
  for (let c = 0; c < cols; c++) {
    const x = c * colW;
    const drift = sampleAt(c) * 1.18 + 3 + Math.sin(c * 0.14 + 1.2) * 2.5;
    const y = h - drift;
    if (y < minTopY) minTopY = y;
    ctx.lineTo(x, y);
  }
  ctx.lineTo(w + colW, h);
  ctx.closePath();
  ctx.fillStyle = rgba(pal.snowRidge, pal.isDark ? 0.46 : 0.72);
  ctx.fill();

  // Foreground snowpack quadratic contour
  ctx.beginPath();
  ctx.moveTo(0, h);
  ctx.lineTo(0, h - sampleAt(0));
  for (let c = 0; c < cols - 1; c++) {
    const x0 = c * colW;
    const y0 = h - sampleAt(c);
    const x1 = (c + 1) * colW;
    const y1 = h - sampleAt(c + 1);
    const mx = (x0 + x1) * 0.5;
    const my = (y0 + y1) * 0.5;
    ctx.quadraticCurveTo(x0, y0, mx, my);
  }
  ctx.lineTo(w + colW, h);
  ctx.closePath();

  const bodyGrad = ctx.createLinearGradient(0, Math.max(0, minTopY), 0, h);
  bodyGrad.addColorStop(0, rgba(pal.snowTop, pal.isDark ? 0.82 : 0.86));
  bodyGrad.addColorStop(0.45, rgba(pal.snowMid, pal.isDark ? 0.76 : 0.82));
  bodyGrad.addColorStop(1, rgba(pal.snowShadow, pal.isDark ? 0.72 : 0.78));
  ctx.fillStyle = bodyGrad;
  ctx.fill();

  if (pattern) {
    ctx.save();
    ctx.clip();
    ctx.globalAlpha = pal.isDark ? 0.45 : 0.55;
    ctx.fillStyle = pattern;
    ctx.fillRect(0, Math.max(0, minTopY - 4), w, h - minTopY + 8);
    ctx.restore();
  }

  // Luminous upper crest edge
  ctx.beginPath();
  ctx.moveTo(0, h - sampleAt(0));
  for (let c = 0; c < cols - 1; c++) {
    const x0 = c * colW;
    const y0 = h - sampleAt(c);
    const x1 = (c + 1) * colW;
    const y1 = h - sampleAt(c + 1);
    ctx.quadraticCurveTo(x0, y0, (x0 + x1) * 0.5, (y0 + y1) * 0.5);
  }
  ctx.strokeStyle = rgba(pal.snowTop, pal.isDark ? 0.72 : 0.95);
  ctx.lineWidth = 1.3;
  ctx.stroke();

  ctx.restore();
}

function drawSnowGlitters(
  ctx: CanvasRenderingContext2D,
  h: number,
  cols: number,
  colW: number,
  snowHeight: Float32Array,
  glitters: GroundGlitter[],
  pal: SeasonalPalette,
  t: number,
): void {
  for (const g of glitters) {
    const col = Math.min(cols - 1, Math.max(0, g.col));
    const sh = snowHeight[col];
    if (sh < 5) continue;
    const tw = Math.pow(Math.max(0, Math.sin(t * g.speed + g.phase)), 7);
    if (tw < 0.08) continue;
    const gx = col * colW;
    const gy = h - sh * 0.65;
    ctx.fillStyle = rgba(pal.spark, tw * 0.75);
    ctx.beginPath();
    ctx.arc(gx, gy, g.r * (0.6 + tw * 0.7), 0, Math.PI * 2);
    ctx.fill();
  }
}

/* ---------- Non-Snow Minimal Floor Glow ---------- */

function drawMinimalFloorMist(
  ctx: CanvasRenderingContext2D,
  w: number,
  h: number,
  pal: SeasonalPalette,
): void {
  const mist = ctx.createLinearGradient(0, h - 42, 0, h);
  mist.addColorStop(0, rgba(pal.glow, 0));
  mist.addColorStop(1, rgba(pal.glow, pal.isDark ? 0.14 : 0.12));
  ctx.fillStyle = mist;
  ctx.fillRect(0, h - 42, w, 42);
}

function getCornerAnchors(w: number): readonly [number, number][] {
  if (w < 640) {
    return [
      [0.86, 0.80],
      [0.14, 0.85],
      [0.82, 0.90],
      [0.18, 0.78],
    ];
  }
  return [
    [0.07, 0.14],
    [0.93, 0.14],
    [0.07, 0.86],
    [0.93, 0.86],
  ];
}

function contentZoneFade(x: number, y: number, w: number, h: number): number {
  if (w < 640) {
    const inY = y >= h * 0.05 && y <= h * 0.70;
    const inX = x >= w * 0.06 && x <= w * 0.94;
    if (!inY || !inX) return 1;
    const topBlend = Math.min(1, Math.max(0, (y - h * 0.05) / (h * 0.06)));
    const bottomBlend = Math.min(1, Math.max(0, (h * 0.70 - y) / (h * 0.12)));
    const xBlend = Math.min(1, Math.max(0, Math.min(x - w * 0.06, w * 0.94 - x) / (w * 0.10)));
    return 1 - topBlend * bottomBlend * xBlend * 0.65;
  }
  const halfContent = Math.min(w * 0.34, 380);
  const dx = Math.abs(x - w * 0.5);
  if (dx >= halfContent || y > h * 0.88) return 1;
  const xBlend = Math.min(1, (halfContent - dx) / 80);
  const yBlend =
    y < h * 0.10
      ? Math.max(0, y / (h * 0.10))
      : y > h * 0.78
        ? Math.max(0, (h * 0.88 - y) / (h * 0.10))
        : 1;
  return 1 - xBlend * yBlend * 0.55;
}

/* ---------- Overlay Component ---------- */

export default function SeasonalOverlayCanvas({ activeSeason }: { activeSeason: Exclude<SeasonalTheme, 'normal'> }) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    let pal = readSeasonalPalette();
    let atlas = activeSeason === 'christmas' ? buildSnowAtlas(pal) : null;
    let snowPattern: CanvasPattern | null =
      atlas && typeof ctx.createPattern === 'function' ? ctx.createPattern(atlas.noiseTile, 'repeat') : null;

    let rafId = 0;
    let width = Math.max(320, window.innerWidth || 1024);
    let height = Math.max(320, window.innerHeight || 768);
    let dpr = Math.min(window.devicePixelRatio || 1, width < 640 ? 1.25 : 1.5);
    let hidden = document.visibilityState === 'hidden';

    const COL_W = 4;
    let cols = Math.ceil(width / COL_W) + 2;
    let snowHeight = new Float32Array(cols);
    let snowTarget = new Float32Array(cols);
    let snowDirty = true;

    const maxSnowHeight = () => Math.min(26, Math.round(height * 0.045));
    const snowStripHeight = () => maxSnowHeight() + 18;

    // Offscreen caches: dirty-flagged snowpack strip & quarter-res throttled aurora
    const snowCanvas = document.createElement('canvas');
    const snowCtx = snowCanvas.getContext('2d');
    let snowPatternOffscreen: CanvasPattern | null =
      atlas && snowCtx && typeof snowCtx.createPattern === 'function'
        ? snowCtx.createPattern(atlas.noiseTile, 'repeat')
        : null;

    const auroraCanvas = document.createElement('canvas');
    const auroraCtx = auroraCanvas.getContext('2d');
    let auroraLastDraw = -1000;
    let auroraDirty = true;
    const auroraDrawHeight = () => Math.max(80, Math.ceil(height * 0.42));

    const ribbonPts = new Float32Array((RIBBON_SEGS + 1) * 2);

    const seedSnowBaseline = () => {
      snowHeight.fill(0);
      snowTarget.fill(0);
      snowDirty = true;
      if (activeSeason !== 'christmas') return;
      for (let c = 0; c < cols; c++) {
        const u = c / Math.max(1, cols - 1);
        const edgeSlope = Math.cos(u * Math.PI * 2) * 3.5;
        const base =
          5 + edgeSlope + Math.sin(u * Math.PI * 3.2) * 2.6 + Math.cos(u * Math.PI * 7.1) * 1.1;
        snowHeight[c] = Math.max(2, base);
        snowTarget[c] = snowHeight[c];
      }
    };

    const syncOffscreenSizes = () => {
      const stripH = snowStripHeight();
      snowCanvas.width = Math.max(1, Math.ceil(width * dpr));
      snowCanvas.height = Math.max(1, Math.ceil(stripH * dpr));
      if (snowCtx) {
        snowCtx.setTransform(dpr, 0, 0, dpr, 0, 0);
      }
      snowDirty = true;

      const aH = auroraDrawHeight();
      auroraCanvas.width = Math.max(80, Math.round(width * 0.25));
      auroraCanvas.height = Math.max(40, Math.round(aH * 0.25));
      if (auroraCtx) {
        auroraCtx.setTransform(0.25, 0, 0, 0.25, 0, 0);
      }
      auroraDirty = true;
    };

    const resize = () => {
      width = Math.max(320, window.innerWidth || 1024);
      height = Math.max(320, window.innerHeight || 768);
      dpr = Math.min(window.devicePixelRatio || 1, width < 640 ? 1.25 : 1.5);
      canvas.width = Math.floor(width * dpr);
      canvas.height = Math.floor(height * dpr);
      canvas.style.width = `${width}px`;
      canvas.style.height = `${height}px`;
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

      const newCols = Math.ceil(width / COL_W) + 2;
      if (newCols !== cols) {
        cols = newCols;
        snowHeight = new Float32Array(cols);
        snowTarget = new Float32Array(cols);
        seedSnowBaseline();
      }
      syncOffscreenSizes();
    };

    seedSnowBaseline();
    resize();

    const depositSnow = (x: number, amount: number) => {
      const cCenter = Math.round(x / COL_W);
      const cap = maxSnowHeight();
      for (let dc = -3; dc <= 3; dc++) {
        const col = cCenter + dc;
        if (col >= 0 && col < cols) {
          const weight = Math.exp(-(dc * dc) / 3.2);
          const next = Math.min(cap, snowTarget[col] + amount * weight);
          if (Math.abs(next - snowTarget[col]) > 0.02) {
            snowTarget[col] = next;
            snowDirty = true;
          }
        }
      }
    };

    const relaxSnow = (): boolean => {
      let moved = false;
      for (let pass = 0; pass < 2; pass++) {
        for (let c = 1; c < cols - 1; c++) {
          const diffL = snowTarget[c] - snowTarget[c - 1];
          const diffR = snowTarget[c] - snowTarget[c + 1];
          if (diffL > 1.4) {
            const flow = (diffL - 1.4) * 0.25;
            snowTarget[c] -= flow;
            snowTarget[c - 1] += flow;
          }
          if (diffR > 1.4) {
            const flow = (diffR - 1.4) * 0.25;
            snowTarget[c] -= flow;
            snowTarget[c + 1] += flow;
          }
          const delta = (snowTarget[c] - snowHeight[c]) * 0.2;
          if (Math.abs(delta) > 0.05) moved = true;
          snowHeight[c] += delta;
        }
        const d0 = (snowTarget[0] - snowHeight[0]) * 0.2;
        const dLast = (snowTarget[cols - 1] - snowHeight[cols - 1]) * 0.2;
        if (Math.abs(d0) > 0.05 || Math.abs(dLast) > 0.05) moved = true;
        snowHeight[0] += d0;
        snowHeight[cols - 1] += dLast;
      }
      return moved;
    };

    const pickSnowKind = (depth: number): SnowSpriteKind => {
      const r = Math.random();
      if (depth > 0.85 && r > 0.72) return 'bokeh';
      if (r < 0.28) return 'fluffy1';
      if (r < 0.56) return 'fluffy2';
      if (r < 0.72) return 'mist';
      if (r < 0.86) return 'dendrite';
      return 'plate';
    };

    const spawnParticle = (atTop: boolean): AmbientParticle => {
      const depth = 0.2 + Math.random() * 0.85;
      const colorIdx = (Math.floor(Math.random() * 3) as 0 | 1 | 2);
      if (activeSeason === 'christmas') {
        const kind = pickSnowKind(depth);
        const radius =
          kind === 'bokeh'
            ? 8 + Math.random() * 7
            : kind === 'dendrite' || kind === 'plate'
              ? 3.8 + depth * 5.2
              : 2.2 + depth * 4.4;
        return {
          x: Math.random() * width,
          y: atTop ? -14 - Math.random() * 60 : Math.random() * Math.max(80, height - 30),
          vx: (Math.random() - 0.5) * 14,
          vy: 18 + depth * 44,
          r: radius,
          alpha: kind === 'bokeh' ? 0.12 + Math.random() * 0.08 : 0.34 + depth * 0.32,
          colorIdx,
          kind,
          depth,
          phase: Math.random() * Math.PI * 2,
          rot: Math.random() * Math.PI * 2,
          vRot: (Math.random() - 0.5) * 1.1,
          tumble: Math.random() * Math.PI * 2,
          vTumble: 0.7 + Math.random() * 1.4,
          bouncesLeft: kind === 'bokeh' ? 0 : 2,
          stillTimer: 0,
        };
      }
      if (activeSeason === 'hari_raya') {
        const isStar = Math.random() < 0.38;
        return {
          x: Math.random() * width,
          y: atTop ? height + 12 + Math.random() * 30 : Math.random() * height,
          vx: (Math.random() - 0.5) * 10,
          vy: -(9 + depth * 20),
          r: isStar ? 2.5 + depth * 2.5 : 1.3 + depth * 1.9,
          alpha: 0.26 + depth * 0.32,
          colorIdx,
          kind: isStar ? 'star' : 'spark',
          depth,
          phase: Math.random() * Math.PI * 2,
          rot: Math.random() * Math.PI * 2,
          vRot: (Math.random() - 0.5) * 0.6,
          tumble: 0,
          vTumble: 0,
          bouncesLeft: 0,
          stillTimer: 0,
        };
      }
      if (activeSeason === 'chinese_new_year') {
        const isPetal = Math.random() < 0.55;
        return {
          x: atTop ? -18 : Math.random() * width,
          y: atTop ? Math.random() * height * 0.65 : Math.random() * height,
          vx: 14 + depth * 24,
          vy: 10 + depth * 18,
          r: isPetal ? 3 + depth * 3.5 : 1.4 + depth * 1.8,
          alpha: 0.26 + depth * 0.32,
          colorIdx,
          kind: isPetal ? 'petal' : 'spark',
          depth,
          phase: Math.random() * Math.PI * 2,
          rot: Math.random() * Math.PI * 2,
          vRot: (Math.random() - 0.5) * 1.4,
          tumble: Math.random() * Math.PI * 2,
          vTumble: 1.1,
          bouncesLeft: 0,
          stillTimer: 0,
        };
      }
      // deepavali
      const isStar = Math.random() < 0.3;
      return {
        x: Math.random() * width,
        y: atTop ? height + 12 + Math.random() * 25 : Math.random() * height,
        vx: (Math.random() - 0.5) * 12,
        vy: -(11 + depth * 22),
        r: isStar ? 2.4 + depth * 2.4 : 1.4 + depth * 2.1,
        alpha: 0.26 + depth * 0.32,
        colorIdx,
        kind: isStar ? 'star' : 'ember',
        depth,
        phase: Math.random() * Math.PI * 2,
        rot: Math.random() * Math.PI * 2,
        vRot: (Math.random() - 0.5) * 0.7,
        tumble: 0,
        vTumble: 0,
        bouncesLeft: 0,
        stillTimer: 0,
      };
    };

    const count = activeSeason === 'christmas' ? 42 : 28;
    const particles: AmbientParticle[] = Array.from({ length: count }, () => spawnParticle(false));
    const mistPuffs: MistPuff[] = [];
    const glitters: GroundGlitter[] = Array.from({ length: 18 }, () => ({
      col: Math.floor(Math.random() * Math.max(1, cols)),
      phase: Math.random() * Math.PI * 2,
      speed: 2.2 + Math.random() * 3,
      r: 0.8 + Math.random() * 0.8,
    }));

    const ribbons: WindRibbon[] = [
      {
        yBase: 0.08,
        amp: Math.min(14, height * 0.02),
        freq: 1.35,
        phase: 0.4,
        speed: 0.14,
        head: 0.15,
        width: 1.1,
      },
      {
        yBase: 0.88,
        amp: Math.min(16, height * 0.022),
        freq: 1.65,
        phase: 2.3,
        speed: 0.11,
        head: -0.25,
        width: 1.0,
      },
    ];

    let cornerCursor = 0;
    const initialAnchors = getCornerAnchors(width);

    const blooms: GrowingBloom[] = [
      {
        x: width * initialAnchors[0][0],
        y: height * initialAnchors[0][1],
        maxR: width < 640 ? 28 : 32,
        rot: 0.2,
        age: 0.3,
        growDur: 1.4,
        holdDur: 2.8,
        fadeDur: 1.5,
        seed: 1,
      },
    ];
    let nextBloomIn = 2.6;

    const addBloom = (bx: number, by: number, maxR: number) => {
      if (blooms.length > 7) blooms.shift();
      blooms.push({
        x: bx,
        y: by,
        maxR,
        rot: Math.random() * Math.PI * 2,
        age: 0,
        growDur: 1.3,
        holdDur: 2.6,
        fadeDur: 1.4,
        seed: Math.random() * 100,
      });
    };

    const disturbSnow = (px: number, force = 12) => {
      if (activeSeason !== 'christmas') return;
      const cCenter = Math.round(px / COL_W);
      for (let dc = -5; dc <= 5; dc++) {
        const col = cCenter + dc;
        if (col >= 0 && col < cols && snowTarget[col] > 4) {
          const factor = Math.exp(-(dc * dc) / 9);
          const taken = Math.min(snowTarget[col] - 2, force * 0.25 * factor);
          if (taken > 0) {
            snowTarget[col] -= taken;
            snowHeight[col] = Math.max(2, snowHeight[col] - taken * 0.6);
            snowDirty = true;
          }
        }
      }
      if (particles.length < 95) {
        for (let k = 0; k < 4; k++) {
          const depth = 0.5 + Math.random() * 0.45;
          particles.push({
            x: px + (Math.random() - 0.5) * 26,
            y: height - (snowHeight[Math.max(0, Math.min(cols - 1, cCenter))] || 6) - 2,
            vx: (Math.random() - 0.5) * 95,
            vy: -(48 + Math.random() * 75),
            r: 1.8 + Math.random() * 2.8,
            alpha: 0.72,
            colorIdx: k % 2 === 0 ? 0 : 1,
            kind: k % 2 === 0 ? 'fluffy1' : 'mist',
            depth,
            phase: Math.random() * Math.PI * 2,
            rot: 0,
            vRot: 0,
            tumble: 0,
            vTumble: 0,
            bouncesLeft: 1,
            stillTimer: 0,
            temp: true,
          });
        }
      }
    };

    const onCelebrationBurst = () => {
      if (width < 640) {
        addBloom(width * 0.14, height * 0.84, 30);
        addBloom(width * 0.86, height * 0.80, 30);
      } else {
        addBloom(width * 0.08, height * 0.15, 36);
        addBloom(width * 0.92, height * 0.15, 36);
      }
      ribbons.forEach((r, idx) => {
        r.head = idx === 0 ? 0.05 : -0.15;
      });
      if (particles.length < 95) {
        for (let k = 0; k < 14; k++) {
          const p = spawnParticle(true);
          p.temp = true;
          p.x = width * (0.2 + Math.random() * 0.6);
          p.y = activeSeason === 'hari_raya' || activeSeason === 'deepavali' ? height * 0.75 : height * 0.18;
          p.vx = (Math.random() - 0.5) * 90;
          p.vy = activeSeason === 'christmas' ? 10 + Math.random() * 35 : -(25 + Math.random() * 55);
          particles.push(p);
        }
      }
    };

    let lastStirX = -100;
    const onPointerMove = (e: PointerEvent) => {
      if (activeSeason !== 'christmas') return;
      if (e.clientY > height - 72 && Math.abs(e.clientX - lastStirX) > 14) {
        lastStirX = e.clientX;
        disturbSnow(e.clientX, 10);
      }
    };

    const onPointerDown = (e: PointerEvent) => {
      const target = e.target as HTMLElement | null;
      if (target && target.closest('button, a, input, select, textarea, label, .card, .focus-surface, form')) return;
      addBloom(e.clientX, e.clientY, width < 640 ? 26 : 30);
    };

    const syncThemeVars = () => {
      pal = readSeasonalPalette();
      const nextAtlas = activeSeason === 'christmas' ? buildSnowAtlas(pal) : null;
      if (nextAtlas) {
        atlas = nextAtlas;
        snowPattern =
          typeof ctx.createPattern === 'function' ? ctx.createPattern(nextAtlas.noiseTile, 'repeat') : null;
        snowPatternOffscreen =
          snowCtx && typeof snowCtx.createPattern === 'function'
            ? snowCtx.createPattern(nextAtlas.noiseTile, 'repeat')
            : null;
      }
      snowDirty = true;
      auroraDirty = true;
    };

    const mqDark =
      typeof window.matchMedia === 'function'
        ? window.matchMedia('(prefers-color-scheme: dark)')
        : null;
    const obs = new MutationObserver(syncThemeVars);
    obs.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ['data-theme', 'data-season'],
    });
    mqDark?.addEventListener?.('change', syncThemeVars);

    let last = performance.now();
    let lastDraw = 0;

    const frame = (now: number) => {
      if (hidden) {
        rafId = 0;
        return;
      }
      if (lastDraw !== 0 && now - lastDraw < FRAME_INTERVAL_MS) {
        rafId = requestAnimationFrame(frame);
        return;
      }
      const dt = last === 0 ? 0.016 : Math.min((now - last) / 1000, 0.06);
      last = now;
      lastDraw = now;

      const t = now * 0.001;
      ctx.clearRect(0, 0, width, height);

      // 1. Aurora Curtains (quarter-res offscreen cache refreshed at ~10fps)
      const auroraH = auroraDrawHeight();
      if (auroraCtx) {
        if (auroraDirty || now - auroraLastDraw >= AURORA_INTERVAL_MS) {
          auroraCtx.clearRect(0, 0, width, auroraH);
          drawAuroraCurtains(auroraCtx, width, height, t, pal, activeSeason, false);
          auroraLastDraw = now;
          auroraDirty = false;
        }
        ctx.save();
        ctx.globalCompositeOperation = pal.isDark ? 'lighter' : 'source-over';
        ctx.drawImage(auroraCanvas, 0, 0, width, auroraH);
        ctx.restore();
      } else {
        drawAuroraCurtains(ctx, width, height, t, pal, activeSeason);
      }

      // 2. Magic Wind Ribbons
      updateAndDrawRibbons(ctx, ribbons, ribbonPts, width, height, t, dt, pal, activeSeason);

      // 3. Growing Fractal Crystal & Ethnic Blooms
      nextBloomIn -= dt;
      if (nextBloomIn <= 0) {
        const anchors = getCornerAnchors(width);
        const [ax, ay] = anchors[cornerCursor % anchors.length];
        cornerCursor += 1;
        addBloom(
          width * (ax + (Math.random() - 0.5) * 0.03),
          height * (ay + (Math.random() - 0.5) * 0.04),
          width < 640 ? 22 + Math.random() * 10 : 26 + Math.random() * 12,
        );
        nextBloomIn = 3.2 + Math.random() * 2.2;
      }
      for (let i = blooms.length - 1; i >= 0; i--) {
        const b = blooms[i];
        b.age += dt;
        drawGrowingCrystalBloom(ctx, b, pal, activeSeason);
        if (b.age >= b.growDur + b.holdDur + b.fadeDur) {
          blooms.splice(i, 1);
        }
      }

      // 4. Particles & Spatial Coherent Wind Eddies
      for (let i = particles.length - 1; i >= 0; i--) {
        const p = particles[i];
        const windX =
          Math.sin(t * 0.52 + p.y * 0.004 + p.x * 0.002) * 14 +
          Math.cos(t * 0.28 + p.phase) * 6;

        if (activeSeason === 'christmas') {
          p.vx += (windX * (0.4 + p.depth * 0.5) - p.vx) * dt * 1.4;
          p.vy += 12 * p.depth * dt;
          if (p.vy > 22 + p.depth * 48) p.vy = 22 + p.depth * 48;
          p.x += p.vx * dt;
          p.y += p.vy * dt;
          p.rot += p.vRot * dt;
          p.tumble += p.vTumble * dt;

          const col = Math.max(0, Math.min(cols - 1, Math.round(p.x / COL_W)));
          const groundY = height - snowHeight[col];

          if (p.kind !== 'bokeh' && p.y + p.r * 0.6 >= groundY) {
            p.y = groundY - p.r * 0.6;
            if (p.bouncesLeft > 0 && p.vy > 22) {
              p.vy = -p.vy * (0.28 + Math.random() * 0.16);
              p.vx += (Math.random() - 0.5) * 44;
              p.bouncesLeft -= 1;
              p.r = Math.max(1.5, p.r * 0.88);
              p.stillTimer = 0;

              if (mistPuffs.length < 40) {
                for (let m = 0; m < 2; m++) {
                  mistPuffs.push({
                    x: p.x + (Math.random() - 0.5) * 4,
                    y: groundY - 1,
                    vx: (Math.random() - 0.5) * 28,
                    vy: -(8 + Math.random() * 14),
                    r: 1.8,
                    maxR: 7 + Math.random() * 5,
                    alpha: 0.42,
                    life: 0,
                    maxLife: 0.45 + Math.random() * 0.2,
                  });
                }
              }
            } else {
              p.vy *= 0.45;
              p.vx *= 0.84;
              if (Math.abs(p.vy) < 18 && Math.abs(p.vx) < 26) {
                p.stillTimer += dt;
              }
              if (p.stillTimer >= 0.18) {
                depositSnow(p.x, Math.min(1.6, p.r * 0.24));
                if (p.temp) {
                  particles.splice(i, 1);
                  continue;
                }
                const fresh = spawnParticle(true);
                particles[i] = fresh;
                continue;
              }
            }
          }

          if (p.x < -30) p.x = width + 25;
          if (p.x > width + 30) p.x = -25;
          if (p.y > height + 24) {
            if (p.temp) {
              particles.splice(i, 1);
              continue;
            }
            particles[i] = spawnParticle(true);
            continue;
          }

          // Render sprite or pre-baked bokeh disc
          const visAlpha = p.alpha * contentZoneFade(p.x, p.y, width, height);
          if (p.kind === 'bokeh') {
            if (atlas) {
              const sz = p.r * 2;
              ctx.save();
              ctx.globalAlpha = visAlpha;
              ctx.drawImage(atlas.sprites.bokeh, p.x - p.r, p.y - p.r, sz, sz);
              ctx.restore();
            } else {
              const c = pal.particles[p.colorIdx];
              const grad = ctx.createRadialGradient(p.x, p.y, 0, p.x, p.y, p.r);
              grad.addColorStop(0, rgba(c, visAlpha * 0.9));
              grad.addColorStop(0.55, rgba(c, visAlpha * 0.35));
              grad.addColorStop(1, rgba(c, 0));
              ctx.fillStyle = grad;
              ctx.beginPath();
              ctx.arc(p.x, p.y, p.r, 0, Math.PI * 2);
              ctx.fill();
            }
          } else if (atlas) {
            const spr = atlas.sprites[p.kind as Exclude<SnowSpriteKind, 'bokeh'>];
            const sz = p.r * 3.1;
            ctx.save();
            ctx.translate(p.x, p.y);
            ctx.rotate(p.rot);
            if (p.kind === 'dendrite' || p.kind === 'plate') {
              ctx.scale(1, Math.max(0.28, Math.abs(Math.cos(p.tumble))));
            }
            ctx.globalAlpha = visAlpha;
            ctx.drawImage(spr, -sz * 0.5, -sz * 0.5, sz, sz);
            ctx.restore();
          }
        } else {
          // Non-snow refined festive particles
          p.x += (p.vx + windX * 0.35) * dt;
          p.y += p.vy * dt;
          p.rot += p.vRot * dt;
          p.tumble += p.vTumble * dt;

          const out =
            p.y < -30 || p.y > height + 30 || p.x < -30 || p.x > width + 30;
          if (out) {
            if (p.temp) {
              particles.splice(i, 1);
              continue;
            }
            particles[i] = spawnParticle(true);
            continue;
          }

          const col = pal.particles[p.colorIdx];
          const tw = 0.72 + 0.28 * Math.sin(t * 2.4 + p.phase);
          const visAlpha = p.alpha * tw * contentZoneFade(p.x, p.y, width, height);
          ctx.save();
          ctx.translate(p.x, p.y);
          ctx.rotate(p.rot);
          if (p.kind === 'star') {
            ctx.fillStyle = rgba(col, visAlpha);
            ctx.beginPath();
            for (let k = 0; k < 8; k++) {
              const rad = k % 2 === 0 ? p.r * 1.45 : p.r * 0.42;
              const a = (k * Math.PI) / 4;
              const px = Math.cos(a) * rad;
              const py = Math.sin(a) * rad;
              if (k === 0) ctx.moveTo(px, py);
              else ctx.lineTo(px, py);
            }
            ctx.closePath();
            ctx.fill();
          } else if (p.kind === 'petal') {
            ctx.fillStyle = rgba(col, visAlpha);
            ctx.scale(1, Math.max(0.32, Math.abs(Math.cos(p.tumble))));
            ctx.beginPath();
            ctx.ellipse(0, 0, p.r * 1.15, p.r * 0.55, 0, 0, Math.PI * 2);
            ctx.fill();
          } else if (atlas) {
            const rad = p.r * 2.1;
            ctx.globalAlpha = visAlpha;
            ctx.drawImage(atlas.glows[p.colorIdx], -rad, -rad, rad * 2, rad * 2);
          } else {
            const g = ctx.createRadialGradient(0, 0, 0, 0, 0, p.r * 2.1);
            g.addColorStop(0, rgba(pal.spark, visAlpha));
            g.addColorStop(0.5, rgba(col, visAlpha * 0.45));
            g.addColorStop(1, rgba(col, 0));
            ctx.fillStyle = g;
            ctx.beginPath();
            ctx.arc(0, 0, p.r * 2.1, 0, Math.PI * 2);
            ctx.fill();
          }
          ctx.restore();
        }
      }

      // 5. Impact Powder Mist Puffs & Dirty-Flagged Rest-to-Gather Snowpack
      for (let i = mistPuffs.length - 1; i >= 0; i--) {
        const m = mistPuffs[i];
        m.life += dt;
        m.x += m.vx * dt;
        m.y += m.vy * dt;
        m.vx *= 0.92;
        m.vy += 12 * dt;
        const p = m.life / m.maxLife;
        if (p >= 1) {
          mistPuffs.splice(i, 1);
          continue;
        }
        const curR = m.r + (m.maxR - m.r) * p;
        const a = m.alpha * (1 - p);
        if (atlas) {
          ctx.save();
          ctx.globalAlpha = a;
          ctx.drawImage(atlas.mistPuff, m.x - curR, m.y - curR, curR * 2, curR * 2);
          ctx.restore();
        } else {
          const mg = ctx.createRadialGradient(m.x, m.y, 0, m.x, m.y, curR);
          mg.addColorStop(0, rgba(pal.snowTop, a));
          mg.addColorStop(1, rgba(pal.snowTop, 0));
          ctx.fillStyle = mg;
          ctx.beginPath();
          ctx.arc(m.x, m.y, curR, 0, Math.PI * 2);
          ctx.fill();
        }
      }

      if (activeSeason === 'christmas') {
        if (relaxSnow()) {
          snowDirty = true;
        }
        const stripH = snowStripHeight();
        if (snowCtx) {
          if (snowDirty) {
            snowCtx.clearRect(0, 0, width, stripH);
            drawSnowpackBody(
              snowCtx,
              width,
              stripH,
              cols,
              COL_W,
              snowHeight,
              snowPatternOffscreen ?? snowPattern,
              pal,
            );
            snowDirty = false;
          }
          ctx.drawImage(snowCanvas, 0, height - stripH, width, stripH);
        } else {
          drawSnowpackBody(ctx, width, height, cols, COL_W, snowHeight, snowPattern, pal);
        }
        drawSnowGlitters(ctx, height, cols, COL_W, snowHeight, glitters, pal, t);
      } else {
        drawMinimalFloorMist(ctx, width, height, pal);
      }

      rafId = requestAnimationFrame(frame);
    };

    const onVisibility = () => {
      hidden = document.visibilityState === 'hidden';
      if (hidden) {
        if (rafId !== 0) {
          cancelAnimationFrame(rafId);
          rafId = 0;
        }
      } else {
        last = performance.now();
        lastDraw = 0;
        if (rafId === 0) {
          rafId = requestAnimationFrame(frame);
        }
      }
    };

    window.addEventListener('resize', resize);
    window.addEventListener('gr:season-burst', onCelebrationBurst);
    window.addEventListener('pointermove', onPointerMove, { passive: true });
    window.addEventListener('pointerdown', onPointerDown, { passive: true });
    document.addEventListener('visibilitychange', onVisibility);

    if (!hidden) {
      rafId = requestAnimationFrame(frame);
    }

    return () => {
      if (rafId !== 0) cancelAnimationFrame(rafId);
      obs.disconnect();
      mqDark?.removeEventListener?.('change', syncThemeVars);
      window.removeEventListener('resize', resize);
      window.removeEventListener('gr:season-burst', onCelebrationBurst);
      window.removeEventListener('pointermove', onPointerMove);
      window.removeEventListener('pointerdown', onPointerDown);
      document.removeEventListener('visibilitychange', onVisibility);
    };
  }, [activeSeason]);

  return (
    <canvas
      ref={canvasRef}
      className="seasonal-overlay-canvas"
      aria-hidden="true"
      data-season-effect={activeSeason}
    />
  );
}
