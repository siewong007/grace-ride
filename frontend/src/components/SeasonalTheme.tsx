import {
  createContext,
  ReactNode,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
} from 'react';
import { Sparkles } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { applySeasonalTheme, loadPrefs, savePrefs } from '../prefs';
import {
  loadCachedSeason,
  normalizeSeasonalTheme,
  saveCachedSeason,
  type SeasonalTheme,
} from '../seasonal';

interface SeasonalThemeContextValue {
  serverSeason: SeasonalTheme;
  seasonalEffects: boolean;
  effectiveSeason: SeasonalTheme;
  setServerSeason: (season: SeasonalTheme) => void;
  setSeasonalEffects: (enabled: boolean) => void;
  refreshSeason: () => Promise<void>;
  triggerBurst: () => void;
}

export function triggerSeasonalBurst(): void {
  if (typeof window !== 'undefined') {
    window.dispatchEvent(new CustomEvent('gr:season-burst'));
  }
}

const DEFAULT_CTX: SeasonalThemeContextValue = {
  serverSeason: 'normal',
  seasonalEffects: true,
  effectiveSeason: 'normal',
  setServerSeason: () => {},
  setSeasonalEffects: () => {},
  refreshSeason: async () => {},
  triggerBurst: triggerSeasonalBurst,
};

const SeasonalThemeContext = createContext<SeasonalThemeContextValue>(DEFAULT_CTX);

export function useSeasonalTheme(): SeasonalThemeContextValue {
  return useContext(SeasonalThemeContext);
}

export function SeasonalThemeProvider({ children }: { children: ReactNode }) {
  const [serverSeason, setServerSeasonState] = useState<SeasonalTheme>(loadCachedSeason);
  const [seasonalEffects, setSeasonalEffectsState] = useState<boolean>(() => loadPrefs().seasonalEffects);

  const setServerSeason = useCallback((next: SeasonalTheme) => {
    const normalized = normalizeSeasonalTheme(next);
    setServerSeasonState(normalized);
    saveCachedSeason(normalized);
  }, []);

  const setSeasonalEffects = useCallback((enabled: boolean) => {
    setSeasonalEffectsState(enabled);
    const current = loadPrefs();
    if (current.seasonalEffects !== enabled) {
      savePrefs({ ...current, seasonalEffects: enabled });
    }
  }, []);

  const refreshSeason = useCallback(async () => {
    try {
      const res = await fetch('/api/theme', {
        credentials: 'same-origin',
        headers: { Accept: 'application/json' },
      });
      if (!res.ok) return;
      const body = (await res.json()) as { seasonal_theme?: string };
      if (body && typeof body.seasonal_theme === 'string') {
        setServerSeason(normalizeSeasonalTheme(body.seasonal_theme));
      }
    } catch {
      /* offline or unmounted */
    }
  }, [setServerSeason]);

  const effectiveSeason: SeasonalTheme = seasonalEffects ? serverSeason : 'normal';
  const prevEffectiveRef = useRef<SeasonalTheme>(effectiveSeason);

  useEffect(() => {
    applySeasonalTheme(serverSeason, seasonalEffects);
    if (prevEffectiveRef.current !== effectiveSeason && effectiveSeason !== 'normal') {
      triggerSeasonalBurst();
    }
    prevEffectiveRef.current = effectiveSeason;
  }, [serverSeason, seasonalEffects, effectiveSeason]);

  useEffect(() => {
    void refreshSeason();

    const onThemeEvent = (e: Event) => {
      const raw = (e as CustomEvent<string>).detail;
      setServerSeason(normalizeSeasonalTheme(raw));
    };
    const onVisibility = () => {
      if (document.visibilityState === 'visible') {
        void refreshSeason();
      }
    };
    const onPrefsSync = () => {
      setSeasonalEffectsState(loadPrefs().seasonalEffects);
    };

    window.addEventListener('gr:theme', onThemeEvent);
    window.addEventListener('gr:prefs-changed', onPrefsSync);
    document.addEventListener('visibilitychange', onVisibility);
    return () => {
      window.removeEventListener('gr:theme', onThemeEvent);
      window.removeEventListener('gr:prefs-changed', onPrefsSync);
      document.removeEventListener('visibilitychange', onVisibility);
    };
  }, [refreshSeason, setServerSeason]);

  const value = useMemo<SeasonalThemeContextValue>(
    () => ({
      serverSeason,
      seasonalEffects,
      effectiveSeason,
      setServerSeason,
      setSeasonalEffects,
      refreshSeason,
      triggerBurst: triggerSeasonalBurst,
    }),
    [serverSeason, seasonalEffects, effectiveSeason, setServerSeason, setSeasonalEffects, refreshSeason],
  );

  return (
    <SeasonalThemeContext.Provider value={value}>
      {children}
      <SeasonalOverlay season={effectiveSeason} />
    </SeasonalThemeContext.Provider>
  );
}

/* ---------- Color & CSS Token Bridge (zero literal hexes in TSX) ---------- */

interface SeasonalPalette {
  aurora: [string, string, string];
  ribbonCore: string;
  ribbonGlow: string;
  particles: [string, string, string];
  spark: string;
  glow: string;
  snowTop: string;
  snowMid: string;
  snowShadow: string;
  snowRidge: string;
  snowInk: string;
  primary: string;
  accent2: string;
  isDark: boolean;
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
    const fallbackInk = isDark ? 'rgb(245 250 255)' : 'rgb(255 255 255)';
    return {
      aurora: ['rgb(156 221 248)', 'rgb(194 235 249)', 'rgb(123 188 230)'],
      ribbonCore: 'rgb(103 185 224)',
      ribbonGlow: 'rgb(189 232 250)',
      particles: [fallbackInk, 'rgb(226 243 253)', 'rgb(140 201 232)'],
      spark: 'rgb(30 91 115)',
      glow: 'rgb(191 230 250)',
      snowTop: 'rgb(255 255 255)',
      snowMid: 'rgb(234 244 250)',
      snowShadow: 'rgb(196 219 232)',
      snowRidge: 'rgb(215 234 245)',
      snowInk: fallbackInk,
      primary: 'rgb(30 91 115)',
      accent2: 'rgb(123 211 247)',
      isDark,
    };
  }

  const style = getComputedStyle(document.documentElement);
  const v = (name: string, fb: string) => style.getPropertyValue(name).trim() || fb;

  return {
    aurora: [
      v('--season-aurora-1', 'rgb(156 221 248)'),
      v('--season-aurora-2', 'rgb(194 235 249)'),
      v('--season-aurora-3', 'rgb(123 188 230)'),
    ],
    ribbonCore: v('--season-ribbon-core', 'rgb(103 185 224)'),
    ribbonGlow: v('--season-ribbon-glow', 'rgb(189 232 250)'),
    particles: [
      v('--season-particle-1', 'rgb(255 255 255)'),
      v('--season-particle-2', 'rgb(226 243 253)'),
      v('--season-particle-3', 'rgb(140 201 232)'),
    ],
    spark: v('--season-spark', 'rgb(30 91 115)'),
    glow: v('--season-glow', 'rgb(191 230 250)'),
    snowTop: v('--season-snow-top', 'rgb(255 255 255)'),
    snowMid: v('--season-snow-mid', 'rgb(234 244 250)'),
    snowShadow: v('--season-snow-shadow', 'rgb(196 219 232)'),
    snowRidge: v('--season-snow-ridge', 'rgb(215 234 245)'),
    snowInk: v('--season-snow-ink', 'rgb(255 255 255)'),
    primary: v('--primary', 'rgb(30 91 115)'),
    accent2: v('--season-accent-2', 'rgb(123 211 247)'),
    isDark,
  };
}

function parseHexChannel(pair: string): number {
  const n = Number.parseInt(pair, 16);
  return Number.isFinite(n) ? n : 255;
}

function withAlpha(color: string, alpha: number): string {
  const a = Math.max(0, Math.min(1, alpha));
  const s = color.trim();
  if (!s || s === 'transparent') return `rgba(0,0,0,${a.toFixed(3)})`;
  if (s.charCodeAt(0) === 35) {
    const raw = s.slice(1);
    if (raw.length === 3) {
      const r = parseHexChannel(raw[0] + raw[0]);
      const g = parseHexChannel(raw[1] + raw[1]);
      const b = parseHexChannel(raw[2] + raw[2]);
      return `rgba(${r},${g},${b},${a.toFixed(3)})`;
    }
    if (raw.length >= 6) {
      const r = parseHexChannel(raw.slice(0, 2));
      const g = parseHexChannel(raw.slice(2, 4));
      const b = parseHexChannel(raw.slice(4, 6));
      return `rgba(${r},${g},${b},${a.toFixed(3)})`;
    }
  }
  const nums = s.match(/\d+(\.\d+)?/g);
  if (nums && nums.length >= 3) {
    return `rgba(${nums[0]},${nums[1]},${nums[2]},${a.toFixed(3)})`;
  }
  return `rgba(255,255,255,${a.toFixed(3)})`;
}

/* ---------- 5-Sprite Photorealistic Snow & Noise Texture Atlas ---------- */

type SnowSpriteKind = 'fluffy1' | 'fluffy2' | 'mist' | 'dendrite' | 'plate' | 'bokeh';

interface SnowAtlas {
  inkKey: string;
  sprites: Record<Exclude<SnowSpriteKind, 'bokeh'>, HTMLCanvasElement>;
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
  const inkKey = `${pal.snowInk}|${pal.particles[2]}|${pal.isDark ? 'd' : 'l'}`;
  const S = 72;
  const ink = pal.snowInk;
  const coolTint = pal.particles[2];

  const renderClump = (puffs: readonly [number, number, number][]) =>
    makeSpriteCanvas(S, (ctx, mid) => {
      const halo = ctx.createRadialGradient(mid, mid, 1, mid, mid, S * 0.44);
      halo.addColorStop(0, withAlpha(ink, 0.36));
      halo.addColorStop(0.55, withAlpha(coolTint, 0.14));
      halo.addColorStop(1, withAlpha(ink, 0));
      ctx.fillStyle = halo;
      ctx.beginPath();
      ctx.arc(mid, mid, S * 0.44, 0, Math.PI * 2);
      ctx.fill();

      for (const [dx, dy, pr] of puffs) {
        const cx = mid + dx;
        const cy = mid + dy;
        const g = ctx.createRadialGradient(cx, cy, 0, cx, cy, pr);
        g.addColorStop(0, withAlpha(ink, 0.88));
        g.addColorStop(0.55, withAlpha(ink, 0.48));
        g.addColorStop(1, withAlpha(ink, 0));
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
    g.addColorStop(0, withAlpha(ink, 0.92));
    g.addColorStop(0.32, withAlpha(ink, 0.52));
    g.addColorStop(0.7, withAlpha(coolTint, 0.14));
    g.addColorStop(1, withAlpha(ink, 0));
    ctx.fillStyle = g;
    ctx.beginPath();
    ctx.arc(mid, mid, S * 0.46, 0, Math.PI * 2);
    ctx.fill();
  });

  const dendrite = makeSpriteCanvas(S, (ctx, mid) => {
    const g = ctx.createRadialGradient(mid, mid, 0, mid, mid, S * 0.45);
    g.addColorStop(0, withAlpha(ink, 0.5));
    g.addColorStop(0.45, withAlpha(coolTint, 0.16));
    g.addColorStop(1, withAlpha(ink, 0));
    ctx.fillStyle = g;
    ctx.beginPath();
    ctx.arc(mid, mid, S * 0.45, 0, Math.PI * 2);
    ctx.fill();

    ctx.save();
    ctx.translate(mid, mid);
    ctx.strokeStyle = withAlpha(ink, 0.94);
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
    ctx.fillStyle = withAlpha(ink, 0.96);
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
    g.addColorStop(0, withAlpha(ink, 0.42));
    g.addColorStop(0.6, withAlpha(coolTint, 0.15));
    g.addColorStop(1, withAlpha(ink, 0));
    ctx.fillStyle = g;
    ctx.beginPath();
    ctx.arc(mid, mid, S * 0.42, 0, Math.PI * 2);
    ctx.fill();

    ctx.save();
    ctx.translate(mid, mid);
    ctx.fillStyle = withAlpha(ink, 0.62);
    ctx.strokeStyle = withAlpha(ink, 0.92);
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
    ctx.strokeStyle = withAlpha(coolTint, 0.85);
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
          ? withAlpha(ink, 0.08 + rand() * 0.14)
          : withAlpha(coolTint, 0.08 + rand() * 0.1);
      ctx.beginPath();
      ctx.arc(gx, gy, r, 0, Math.PI * 2);
      ctx.fill();
    }
  });

  if (!fluffy1 || !fluffy2 || !mist || !dendrite || !plate || !noiseTile) {
    return null;
  }

  return {
    inkKey,
    sprites: { fluffy1, fluffy2, mist, dendrite, plate },
    noiseTile,
  };
}

/* ---------- 5-Layer Frozen-Caliber Particle, Ribbon, Bloom & Snow Physics Types ---------- */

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

/* ---------- Layer 1: Aurora Curtains ---------- */

function drawAuroraCurtains(
  ctx: CanvasRenderingContext2D,
  w: number,
  h: number,
  t: number,
  pal: SeasonalPalette,
  season: SeasonalTheme,
): void {
  ctx.save();
  ctx.globalCompositeOperation = pal.isDark ? 'lighter' : 'source-over';
  const baseOpacity =
    season === 'christmas' ? (pal.isDark ? 0.16 : 0.14) : pal.isDark ? 0.12 : 0.11;

  for (let band = 0; band < 3; band++) {
    const col = pal.aurora[band % 3];
    const yBase = h * (0.08 + band * 0.075);
    const amp = h * (0.04 + band * 0.015);
    const curtainH = h * (0.28 + band * 0.05);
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
    grad.addColorStop(0, withAlpha(col, 0));
    grad.addColorStop(0.28, withAlpha(col, baseOpacity * (1 - band * 0.16)));
    grad.addColorStop(0.68, withAlpha(col, baseOpacity * 0.42));
    grad.addColorStop(1, withAlpha(col, 0));
    ctx.fillStyle = grad;
    ctx.fill();
  }

  ctx.restore();
}

/* ---------- Layer 2: Perimeter Magic Wind Ribbons ---------- */

function updateAndDrawRibbons(
  ctx: CanvasRenderingContext2D,
  ribbons: WindRibbon[],
  w: number,
  h: number,
  t: number,
  dt: number,
  pal: SeasonalPalette,
  season: SeasonalTheme,
): void {
  ctx.save();
  ctx.globalCompositeOperation = pal.isDark ? 'lighter' : 'source-over';
  const seasonScale = season === 'christmas' ? 0.55 : 1;

  for (const rb of ribbons) {
    rb.head += rb.speed * dt;
    if (rb.head > 1.38) {
      rb.head = -0.35;
      rb.yBase = rb.yBase < 0.5 ? 0.11 + Math.random() * 0.09 : 0.8 + Math.random() * 0.07;
      rb.phase = Math.random() * Math.PI * 2;
    }

    const tailSpan = 0.46;
    const segs = 36;
    const pts: { x: number; y: number }[] = [];
    for (let i = 0; i <= segs; i++) {
      const f = i / segs;
      const u = rb.head - (1 - f) * tailSpan;
      const x = u * w;
      const y =
        rb.yBase * h +
        Math.sin(u * Math.PI * 2 * rb.freq + t * 0.85 + rb.phase) * rb.amp +
        Math.cos(u * Math.PI * 3.1 - t * 0.55) * (rb.amp * 0.38);
      pts.push({ x, y });
    }

    const p0 = pts[0];
    const pLast = pts[pts.length - 1];
    if (!p0 || !pLast) continue;

    ctx.lineCap = 'round';
    ctx.lineJoin = 'round';

    const glowGrad = ctx.createLinearGradient(p0.x, p0.y, pLast.x, pLast.y);
    glowGrad.addColorStop(0, withAlpha(pal.ribbonGlow, 0));
    glowGrad.addColorStop(
      0.45,
      withAlpha(pal.ribbonGlow, (pal.isDark ? 0.14 : 0.16) * seasonScale),
    );
    glowGrad.addColorStop(
      0.88,
      withAlpha(pal.ribbonGlow, (pal.isDark ? 0.24 : 0.26) * seasonScale),
    );
    glowGrad.addColorStop(1, withAlpha(pal.ribbonCore, 0));
    ctx.strokeStyle = glowGrad;
    ctx.lineWidth = rb.width * 7;
    ctx.beginPath();
    pts.forEach((pt, idx) => (idx === 0 ? ctx.moveTo(pt.x, pt.y) : ctx.lineTo(pt.x, pt.y)));
    ctx.stroke();

    const midGrad = ctx.createLinearGradient(p0.x, p0.y, pLast.x, pLast.y);
    midGrad.addColorStop(0, withAlpha(pal.ribbonCore, 0));
    midGrad.addColorStop(
      0.55,
      withAlpha(pal.ribbonCore, (pal.isDark ? 0.26 : 0.28) * seasonScale),
    );
    midGrad.addColorStop(
      0.92,
      withAlpha(pal.ribbonCore, (pal.isDark ? 0.52 : 0.45) * seasonScale),
    );
    midGrad.addColorStop(1, withAlpha(pal.ribbonCore, 0));
    ctx.strokeStyle = midGrad;
    ctx.lineWidth = rb.width * 2.1;
    ctx.stroke();

    ctx.strokeStyle = withAlpha(pal.spark, (pal.isDark ? 0.62 : 0.45) * seasonScale);
    ctx.lineWidth = 1.05;
    ctx.beginPath();
    const startCore = Math.floor(segs * 0.55);
    for (let i = startCore; i <= segs; i++) {
      const pt = pts[i];
      if (i === startCore) ctx.moveTo(pt.x, pt.y);
      else ctx.lineTo(pt.x, pt.y);
    }
    ctx.stroke();

    if (pLast.x > -10 && pLast.x < w + 10) {
      const flair = (pal.isDark ? 0.72 : 0.55) * seasonScale;
      const rg = ctx.createRadialGradient(pLast.x, pLast.y, 0, pLast.x, pLast.y, 13);
      rg.addColorStop(0, withAlpha(pal.spark, flair));
      rg.addColorStop(0.45, withAlpha(pal.ribbonCore, 0.28 * seasonScale));
      rg.addColorStop(1, withAlpha(pal.ribbonGlow, 0));
      ctx.fillStyle = rg;
      ctx.beginPath();
      ctx.arc(pLast.x, pLast.y, 13, 0, Math.PI * 2);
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
  color: string,
  alpha: number,
  lineW: number,
  depth: number,
): void {
  if (progress <= 0 || len < 2) return;
  const curLen = len * Math.min(1, progress);
  ctx.strokeStyle = withAlpha(color, alpha);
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

  const baseAlpha = alphaEnv * (pal.isDark ? 0.64 : 0.56);
  const c1 = pal.ribbonCore;
  const c2 = pal.ribbonGlow;
  const sp = pal.spark;

  ctx.save();
  ctx.translate(bloom.x, bloom.y);
  ctx.rotate(bloom.rot);
  ctx.globalCompositeOperation = pal.isDark ? 'lighter' : 'source-over';

  const halo = ctx.createRadialGradient(0, 0, 0, 0, 0, bloom.maxR * growth * 1.18);
  halo.addColorStop(0, withAlpha(c2, baseAlpha * 0.22));
  halo.addColorStop(0.65, withAlpha(c1, baseAlpha * 0.07));
  halo.addColorStop(1, withAlpha(c1, 0));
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
      ctx.strokeStyle = withAlpha(sp, baseAlpha * 0.85);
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
    ctx.strokeStyle = withAlpha(c1, baseAlpha);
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
      ctx.strokeStyle = withAlpha(sp, baseAlpha * 0.9);
      ctx.beginPath();
      ctx.arc(0, 0, innerR, 0, Math.PI * 2);
      ctx.stroke();
    }
    ctx.fillStyle = withAlpha(sp, baseAlpha);
    ctx.beginPath();
    ctx.arc(0, 0, 2.4, 0, Math.PI * 2);
    ctx.fill();
  } else if (season === 'chinese_new_year') {
    const r = bloom.maxR * growth;
    ctx.strokeStyle = withAlpha(c1, baseAlpha);
    ctx.fillStyle = withAlpha(c2, baseAlpha * 0.18);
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
    ctx.strokeStyle = withAlpha(sp, baseAlpha * 0.72);
    ctx.beginPath();
    ctx.arc(0, 0, r * 0.95, 0, Math.PI * 2 * growth);
    ctx.stroke();
  } else {
    const petals = 12;
    const r = bloom.maxR * growth;
    ctx.strokeStyle = withAlpha(c1, baseAlpha);
    ctx.fillStyle = withAlpha(c2, baseAlpha * 0.15);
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
    ctx.strokeStyle = withAlpha(sp, baseAlpha * 0.7);
    ctx.beginPath();
    ctx.arc(0, 0, r * 0.36, 0, Math.PI * 2);
    ctx.stroke();
  }

  ctx.restore();
}

/* ---------- Layer 5: Elastic Snowpack Heightfield Renderer ---------- */

function drawSnowpack(
  ctx: CanvasRenderingContext2D,
  w: number,
  h: number,
  cols: number,
  colW: number,
  snowHeight: Float32Array,
  glitters: GroundGlitter[],
  pattern: CanvasPattern | null,
  pal: SeasonalPalette,
  t: number,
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
  ctx.fillStyle = withAlpha(pal.snowRidge, pal.isDark ? 0.46 : 0.72);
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
  bodyGrad.addColorStop(0, withAlpha(pal.snowTop, pal.isDark ? 0.94 : 0.98));
  bodyGrad.addColorStop(0.45, withAlpha(pal.snowMid, pal.isDark ? 0.88 : 0.95));
  bodyGrad.addColorStop(1, withAlpha(pal.snowShadow, pal.isDark ? 0.84 : 0.9));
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
  ctx.strokeStyle = withAlpha(pal.snowTop, pal.isDark ? 0.72 : 0.95);
  ctx.lineWidth = 1.3;
  ctx.stroke();

  // Micro crystalline surface glints on settled snowpack
  for (const g of glitters) {
    const col = Math.min(cols - 1, Math.max(0, g.col));
    const sh = snowHeight[col];
    if (sh < 5) continue;
    const tw = Math.pow(Math.max(0, Math.sin(t * g.speed + g.phase)), 7);
    if (tw < 0.08) continue;
    const gx = col * colW;
    const gy = h - sh * 0.65;
    ctx.fillStyle = withAlpha(pal.spark, tw * 0.75);
    ctx.beginPath();
    ctx.arc(gx, gy, g.r * (0.6 + tw * 0.7), 0, Math.PI * 2);
    ctx.fill();
  }

  ctx.restore();
}

/* ---------- Non-Snow Minimal Floor Glow ---------- */

function drawMinimalFloorMist(
  ctx: CanvasRenderingContext2D,
  w: number,
  h: number,
  pal: SeasonalPalette,
): void {
  const mist = ctx.createLinearGradient(0, h - 42, 0, h);
  mist.addColorStop(0, withAlpha(pal.glow, 0));
  mist.addColorStop(1, withAlpha(pal.glow, pal.isDark ? 0.14 : 0.12));
  ctx.fillStyle = mist;
  ctx.fillRect(0, h - 42, w, 42);
}

/* ---------- Overlay Component ---------- */

function usePrefersReducedMotion(): boolean {
  const [reduced, setReduced] = useState<boolean>(() => {
    if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return false;
    return window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  });

  useEffect(() => {
    if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return;
    const mq = window.matchMedia('(prefers-reduced-motion: reduce)');
    const onChange = () => setReduced(mq.matches);
    mq.addEventListener?.('change', onChange);
    return () => mq.removeEventListener?.('change', onChange);
  }, []);

  return reduced;
}

export function SeasonalOverlay({ season }: { season?: SeasonalTheme }) {
  const ctxValue = useSeasonalTheme();
  const activeSeason = season ?? ctxValue.effectiveSeason;
  const reducedMotion = usePrefersReducedMotion();
  const canvasRef = useRef<HTMLCanvasElement | null>(null);

  useEffect(() => {
    if (activeSeason === 'normal' || reducedMotion) return;
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    let pal = readSeasonalPalette();
    let atlas = buildSnowAtlas(pal);
    let snowPattern: CanvasPattern | null =
      atlas && typeof ctx.createPattern === 'function' ? ctx.createPattern(atlas.noiseTile, 'repeat') : null;

    let rafId = 0;
    let width = Math.max(320, window.innerWidth || 1024);
    let height = Math.max(320, window.innerHeight || 768);
    let hidden = document.visibilityState === 'hidden';

    const COL_W = 4;
    let cols = Math.ceil(width / COL_W) + 2;
    let snowHeight = new Float32Array(cols);
    let snowTarget = new Float32Array(cols);

    const seedSnowBaseline = () => {
      snowHeight.fill(0);
      snowTarget.fill(0);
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

    const resize = () => {
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      width = Math.max(320, window.innerWidth || 1024);
      height = Math.max(320, window.innerHeight || 768);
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
    };

    seedSnowBaseline();
    resize();

    const maxSnowHeight = () => Math.min(36, Math.round(height * 0.065));

    const depositSnow = (x: number, amount: number) => {
      const cCenter = Math.round(x / COL_W);
      const cap = maxSnowHeight();
      for (let dc = -3; dc <= 3; dc++) {
        const col = cCenter + dc;
        if (col >= 0 && col < cols) {
          const weight = Math.exp(-(dc * dc) / 3.2);
          snowTarget[col] = Math.min(cap, snowTarget[col] + amount * weight);
        }
      }
    };

    const relaxSnow = () => {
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
          snowHeight[c] += (snowTarget[c] - snowHeight[c]) * 0.2;
        }
        snowHeight[0] += (snowTarget[0] - snowHeight[0]) * 0.2;
        snowHeight[cols - 1] += (snowTarget[cols - 1] - snowHeight[cols - 1]) * 0.2;
      }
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
          alpha: kind === 'bokeh' ? 0.16 + Math.random() * 0.12 : 0.52 + depth * 0.42,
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
          alpha: 0.35 + depth * 0.42,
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
          alpha: 0.42 + depth * 0.38,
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
        alpha: 0.38 + depth * 0.44,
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

    const count = activeSeason === 'christmas' ? 56 : 36;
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
        yBase: 0.14,
        amp: Math.min(26, height * 0.038),
        freq: 1.35,
        phase: 0.4,
        speed: 0.14,
        head: 0.15,
        width: 1.2,
      },
      {
        yBase: 0.84,
        amp: Math.min(24, height * 0.032),
        freq: 1.65,
        phase: 2.3,
        speed: 0.11,
        head: -0.25,
        width: 1.1,
      },
    ];

    const cornerAnchors: readonly [number, number][] = [
      [0.13, 0.17],
      [0.87, 0.17],
      [0.12, 0.83],
      [0.88, 0.83],
    ];
    let cornerCursor = 0;

    const blooms: GrowingBloom[] = [
      {
        x: width * cornerAnchors[0][0],
        y: height * cornerAnchors[0][1],
        maxR: 38,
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
      addBloom(width * 0.14, height * 0.18, 44);
      addBloom(width * 0.86, height * 0.18, 44);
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
      if (target && target.closest('button, a, input, select, textarea, label')) return;
      addBloom(e.clientX, e.clientY, 34);
    };

    const syncThemeVars = () => {
      pal = readSeasonalPalette();
      const nextAtlas = buildSnowAtlas(pal);
      if (nextAtlas) {
        atlas = nextAtlas;
        snowPattern =
          typeof ctx.createPattern === 'function' ? ctx.createPattern(nextAtlas.noiseTile, 'repeat') : null;
      }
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

    const onVisibility = () => {
      hidden = document.visibilityState === 'hidden';
    };

    window.addEventListener('resize', resize);
    window.addEventListener('gr:season-burst', onCelebrationBurst);
    window.addEventListener('pointermove', onPointerMove, { passive: true });
    window.addEventListener('pointerdown', onPointerDown, { passive: true });
    document.addEventListener('visibilitychange', onVisibility);

    let last = performance.now();

    const frame = (now: number) => {
      const dt = Math.min((now - last) / 1000, 0.05);
      last = now;
      if (hidden) {
        rafId = requestAnimationFrame(frame);
        return;
      }

      const t = now * 0.001;
      ctx.clearRect(0, 0, width, height);

      // 1. Aurora Curtains
      drawAuroraCurtains(ctx, width, height, t, pal, activeSeason);

      // 2. Magic Wind Ribbons
      updateAndDrawRibbons(ctx, ribbons, width, height, t, dt, pal, activeSeason);

      // 3. Growing Fractal Crystal & Ethnic Blooms
      nextBloomIn -= dt;
      if (nextBloomIn <= 0) {
        const [ax, ay] = cornerAnchors[cornerCursor % cornerAnchors.length];
        cornerCursor += 1;
        addBloom(
          width * (ax + (Math.random() - 0.5) * 0.03),
          height * (ay + (Math.random() - 0.5) * 0.04),
          28 + Math.random() * 14,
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

          // Render sprite or bokeh
          if (p.kind === 'bokeh' || !atlas) {
            const grad = ctx.createRadialGradient(p.x, p.y, 0, p.x, p.y, p.r);
            const c = pal.particles[p.colorIdx];
            grad.addColorStop(0, withAlpha(c, p.alpha * 0.9));
            grad.addColorStop(0.55, withAlpha(c, p.alpha * 0.35));
            grad.addColorStop(1, withAlpha(c, 0));
            ctx.fillStyle = grad;
            ctx.beginPath();
            ctx.arc(p.x, p.y, p.r, 0, Math.PI * 2);
            ctx.fill();
          } else {
            const spriteKey = p.kind as Exclude<SnowSpriteKind, 'bokeh'>;
            const spr = atlas.sprites[spriteKey];
            const sz = p.r * 3.1;
            ctx.save();
            ctx.translate(p.x, p.y);
            ctx.rotate(p.rot);
            if (spriteKey === 'dendrite' || spriteKey === 'plate') {
              ctx.scale(1, Math.max(0.28, Math.abs(Math.cos(p.tumble))));
            }
            ctx.globalAlpha = p.alpha;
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
          ctx.save();
          ctx.translate(p.x, p.y);
          ctx.rotate(p.rot);
          ctx.fillStyle = withAlpha(col, p.alpha * tw);
          ctx.strokeStyle = withAlpha(pal.spark, p.alpha * 0.65 * tw);
          if (p.kind === 'star') {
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
            ctx.scale(1, Math.max(0.32, Math.abs(Math.cos(p.tumble))));
            ctx.beginPath();
            ctx.ellipse(0, 0, p.r * 1.15, p.r * 0.55, 0, 0, Math.PI * 2);
            ctx.fill();
          } else {
            const g = ctx.createRadialGradient(0, 0, 0, 0, 0, p.r * 2.1);
            g.addColorStop(0, withAlpha(pal.spark, p.alpha * tw));
            g.addColorStop(0.5, withAlpha(col, p.alpha * 0.45 * tw));
            g.addColorStop(1, withAlpha(col, 0));
            ctx.fillStyle = g;
            ctx.beginPath();
            ctx.arc(0, 0, p.r * 2.1, 0, Math.PI * 2);
            ctx.fill();
          }
          ctx.restore();
        }
      }

      // 5. Impact Powder Mist Puffs & Rest-to-Gather Snowpack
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
        const mg = ctx.createRadialGradient(m.x, m.y, 0, m.x, m.y, curR);
        mg.addColorStop(0, withAlpha(pal.snowTop, a));
        mg.addColorStop(1, withAlpha(pal.snowTop, 0));
        ctx.fillStyle = mg;
        ctx.beginPath();
        ctx.arc(m.x, m.y, curR, 0, Math.PI * 2);
        ctx.fill();
      }

      if (activeSeason === 'christmas') {
        relaxSnow();
        drawSnowpack(ctx, width, height, cols, COL_W, snowHeight, glitters, snowPattern, pal, t);
      } else {
        drawMinimalFloorMist(ctx, width, height, pal);
      }

      rafId = requestAnimationFrame(frame);
    };

    rafId = requestAnimationFrame(frame);

    return () => {
      cancelAnimationFrame(rafId);
      obs.disconnect();
      mqDark?.removeEventListener?.('change', syncThemeVars);
      window.removeEventListener('resize', resize);
      window.removeEventListener('gr:season-burst', onCelebrationBurst);
      window.removeEventListener('pointermove', onPointerMove);
      window.removeEventListener('pointerdown', onPointerDown);
      document.removeEventListener('visibilitychange', onVisibility);
    };
  }, [activeSeason, reducedMotion]);

  if (activeSeason === 'normal' || reducedMotion) {
    return null;
  }

  return (
    <canvas
      ref={canvasRef}
      className="seasonal-overlay-canvas"
      aria-hidden="true"
      data-season-effect={activeSeason}
    />
  );
}

/* ---------- Quiet Minimalist Editorial Banner Monograms ---------- */

function SeasonalMonogram({ season }: { season: Exclude<SeasonalTheme, 'normal'> }) {
  switch (season) {
    case 'christmas':
      return (
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.25} strokeLinecap="round" aria-hidden="true">
          <path d="M12 2.5v19M3.8 7.25l16.4 9.5M20.2 7.25l-16.4 9.5" />
          <path d="M9.6 5.2L12 7.5l2.4-2.3M9.6 18.8L12 16.5l2.4 2.3" />
          <circle cx="12" cy="12" r="2.1" />
        </svg>
      );
    case 'hari_raya':
      return (
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.25} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
          <path d="M15.8 18.2a6.6 6.6 0 0 1-8.8-9.2 6.8 6.8 0 0 0 9.6 8.4l-.8.8Z" />
          <path d="M16.5 6.2v3.6M14.7 8h3.6" />
        </svg>
      );
    case 'chinese_new_year':
      return (
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.25} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
          <path d="M12 3v2.5M9 5.5h6M9 18.5h6M12 18.5V21" />
          <rect x="6.5" y="5.5" width="11" height="13" rx="5.5" />
          <path d="M12 5.5v13" />
        </svg>
      );
    case 'deepavali':
      return (
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.25} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
          <path d="M12 4.2c1.8 2.2 2.5 3.9 1.6 5.5a2 2 0 0 1-3.2 0c-.9-1.6-.2-3.3 1.6-5.5Z" />
          <path d="M4.5 13.5c2 3.4 4.8 4.8 7.5 4.8s5.5-1.4 7.5-4.8Z" />
        </svg>
      );
  }
}

export function SeasonalGreetingBanner() {
  const { t } = useTranslation('chrome');
  const { effectiveSeason, triggerBurst } = useSeasonalTheme();

  if (effectiveSeason === 'normal') {
    return null;
  }

  return (
    <section
      className="seasonal-banner"
      data-season-banner={effectiveSeason}
      aria-label={t(`seasons.${effectiveSeason}`)}
    >
      <span className="seasonal-banner-emblem">
        <SeasonalMonogram season={effectiveSeason} />
      </span>
      <div className="seasonal-banner-body">
        <div className="seasonal-banner-title">{t(`seasonBanner.${effectiveSeason}.title`)}</div>
        <div className="seasonal-banner-sub">{t(`seasonBanner.${effectiveSeason}.subtitle`)}</div>
      </div>
      <button
        type="button"
        className="seasonal-banner-action"
        onClick={triggerBurst}
      >
        <Sparkles size={14} aria-hidden="true" />
        <span>{t('seasonCelebrate')}</span>
      </button>
    </section>
  );
}
