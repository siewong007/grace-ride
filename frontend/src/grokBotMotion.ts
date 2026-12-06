/**
 * Grok Bot motion engine, powered by `graceride-wasm-studio` (`graceride-core::grokbot`).
 *
 * - Idle is alive: a slow vertical breath pinned at the body's base, a wandering gaze (or the
 *   cursor), and irregular blinks that are sometimes doubled.
 * - Every other move is a one-shot performance of roughly 1.2–2.9 s: the body morphs out of its
 *   current outline into the move's pose, performs, then morphs back to the living idle bot.
 *
 * During initial asynchronous browser `.wasm` streaming, a lightweight static rest frame is emitted
 * and any queued `play()` replays as soon as the WASM module is ready.
 */
import {
  eyePoseMatrix,
  faceEyePoses,
  GROKBOT_SHAPE_PATHS,
  type GrokBotColor,
  type GrokBotFace,
  type GrokBotMove,
  type GrokBotShape,
} from './grokBotStudio';
import { getStudioWasmSync } from './wasm/studio';
import type { WasmGrokBotAnimator, WasmGrokBotFrame } from './wasm/pkg/studio/graceride_wasm_studio.js';

export interface GrokBotRenderFrame {
  /** Body outline; null when it is unchanged since the previous frame. */
  bodyD: string | null;
  /** Breathing transform for the body group (body, mask and eyes). */
  wrapTransform: string;
  eyes: [{ d: string; transform: string }, { d: string; transform: string }];
  eyeOpacity: number;
  badge: { cx: number; cy: number; r: number } | null;
  back: string;
  front: string;
}

export interface GrokBotFrameInput {
  shape: GrokBotShape;
  face: GrokBotFace;
  color: GrokBotColor;
  uid: string;
  /** Normalised cursor position (-1..1), or null to let the gaze wander. */
  pointer: { x: number; y: number } | null;
  /** Breathing, wandering gaze and blinks (off under reduced motion). */
  ambient: boolean;
}

function convertWasmFrame(wf: WasmGrokBotFrame): GrokBotRenderFrame {
  return {
    bodyD: wf.body_d ?? null,
    wrapTransform: wf.wrap_transform,
    eyes: [
      { d: wf.left_eye_d, transform: wf.left_eye_transform },
      { d: wf.right_eye_d, transform: wf.right_eye_transform },
    ],
    eyeOpacity: wf.eye_opacity,
    badge: wf.has_badge ? { cx: wf.badge_cx, cy: wf.badge_cy, r: wf.badge_r } : null,
    back: wf.back,
    front: wf.front,
  };
}

function restFallbackFrame(shape: GrokBotShape, face: GrokBotFace, includeBody: boolean): GrokBotRenderFrame {
  const [l, r] = faceEyePoses(face, shape);
  return {
    bodyD: includeBody ? GROKBOT_SHAPE_PATHS[shape] : null,
    wrapTransform: '',
    eyes: [
      { d: l.d, transform: eyePoseMatrix(l) },
      { d: r.d, transform: eyePoseMatrix(r) },
    ],
    eyeOpacity: 1,
    badge: null,
    back: '',
    front: '',
  };
}

const badgeCache = new Map<GrokBotShape, [number, number]>();

/** Where a ray from the centre at -42° leaves the outline: the notification badge sits there. */
export function notificationAnchor(shape: GrokBotShape): [number, number] {
  let cached = badgeCache.get(shape);
  if (!cached) {
    const mod = getStudioWasmSync();
    if (mod) {
      const pair = mod.notification_anchor(shape);
      cached = [pair[0], pair[1]];
      badgeCache.set(shape, cached);
    } else {
      return [74.32, -67.07];
    }
  }
  return cached;
}

/** A still frame for Move tiles, exports and reduced motion: the move's pose mid-performance. */
export function staticGrokBotFrame(
  shape: GrokBotShape,
  face: GrokBotFace,
  color: GrokBotColor,
  move: GrokBotMove,
  uid: string,
): GrokBotRenderFrame {
  const mod = getStudioWasmSync();
  if (!mod) {
    return restFallbackFrame(shape, face, true);
  }
  const wf = mod.static_grokbot_frame(shape, face, color, move, uid);
  try {
    return convertWasmFrame(wf);
  } finally {
    wf.free();
  }
}

/** Per-instance animation state: gaze, blinks, breathing and the move currently performing. */
export class GrokBotAnimator {
  private readonly seed: string;
  private inner: WasmGrokBotAnimator | null = null;
  private pendingPlay: { move: GrokBotMove; nowMs: number } | null = null;
  private fallbackShape: GrokBotShape | null = null;
  private lastBack = '';
  private lastFront = '';

  constructor(seed: string) {
    this.seed = seed;
    const mod = getStudioWasmSync();
    if (mod) {
      this.inner = new mod.WasmGrokBotAnimator(seed);
    }
  }

  private ensureInner(): WasmGrokBotAnimator | null {
    if (!this.inner) {
      const mod = getStudioWasmSync();
      if (mod) {
        this.inner = new mod.WasmGrokBotAnimator(this.seed);
        this.lastBack = '';
        this.lastFront = '';
        if (this.pendingPlay) {
          this.inner.play(this.pendingPlay.move, this.pendingPlay.nowMs);
          this.pendingPlay = null;
        }
      }
    }
    return this.inner;
  }

  /** Starts (or replays) a move, morphing from whatever is on screen now. */
  play(move: GrokBotMove, nowMs: number): void {
    const wasm = this.ensureInner();
    if (wasm) {
      wasm.play(move, nowMs);
    } else {
      this.pendingPlay = { move, nowMs };
    }
  }

  frame(nowMs: number, p: GrokBotFrameInput): GrokBotRenderFrame {
    const wasm = this.ensureInner();
    if (!wasm) {
      const changed = this.fallbackShape !== p.shape;
      this.fallbackShape = p.shape;
      return restFallbackFrame(p.shape, p.face, changed);
    }
    const hasPtr = p.pointer !== null;
    const wf = wasm.frame(
      nowMs,
      p.shape,
      p.face,
      p.color,
      p.uid,
      hasPtr,
      p.pointer?.x ?? 0,
      p.pointer?.y ?? 0,
      p.ambient,
    );
    try {
      if (wf.back_changed) this.lastBack = wf.back;
      if (wf.front_changed) this.lastFront = wf.front;
      return {
        bodyD: wf.body_d ?? null,
        wrapTransform: wf.wrap_transform,
        eyes: [
          { d: wf.left_eye_d, transform: wf.left_eye_transform },
          { d: wf.right_eye_d, transform: wf.right_eye_transform },
        ],
        eyeOpacity: wf.eye_opacity,
        badge: wf.has_badge ? { cx: wf.badge_cx, cy: wf.badge_cy, r: wf.badge_r } : null,
        back: this.lastBack,
        front: this.lastFront,
      };
    } finally {
      wf.free();
    }
  }

  /** True while a move (or a shape morph) is still changing the outline. */
  get busy(): boolean {
    return this.inner ? this.inner.busy : false;
  }

  dispose(): void {
    if (this.inner) {
      this.inner.free();
      this.inner = null;
    }
    this.lastBack = '';
    this.lastFront = '';
  }
}

/* ------------------------------------------------------- shared frame ticker */

type FrameSub = (nowMs: number) => void;
const subs = new Set<FrameSub>();
let rafId = 0;

function loop(now: number) {
  if (typeof document === 'undefined' || !document.hidden) subs.forEach((f) => f(now));
  rafId = subs.size ? requestAnimationFrame(loop) : 0;
}

/** One requestAnimationFrame loop shared by every animated Grok Bot; stops when nobody listens. */
export function subscribeGrokBotFrames(fn: FrameSub): () => void {
  subs.add(fn);
  if (!rafId && typeof requestAnimationFrame === 'function') rafId = requestAnimationFrame(loop);
  return () => {
    subs.delete(fn);
    if (!subs.size && rafId) {
      cancelAnimationFrame(rafId);
      rafId = 0;
    }
  };
}

export const GROKBOT_MOVE_DURATIONS: Record<GrokBotMove, number> = {
  idle: 0.32,
  thinking: 2.915,
  wink: 2.0,
  wide_eyes: 2.1,
  alert: 2.367,
  notification: 2.45,
  exclamation: 2.367,
  sleep: 2.767,
  egg: 2.1,
  hexagon: 1.95,
  play: 2.3,
  orbit: 2.87,
  swirl: 1.3,
  burst: 2.767,
  comet: 2.75,
};
