import fc from 'fast-check';
import { describe, expect, it } from 'vitest';
import { GrokBotAnimator } from '../grokBotMotion';
import {
  buildStandaloneGrokBotSvg,
  coordsToBezier64Path,
  GROKBOT_COLORS,
  GROKBOT_FACES,
  GROKBOT_MOVES,
  GROKBOT_SHAPES,
  parseBezier64Coords,
  SHAPE_COORDS,
} from '../grokBotStudio';

describe('Grok Bot Studio property invariants', () => {
  it('bezier64 roundtrip preserves every silhouette within 0.02 SVG units', () => {
    fc.assert(
      fc.property(fc.constantFrom(...GROKBOT_SHAPES), (shape) => {
        const coords = SHAPE_COORDS[shape];
        const path = coordsToBezier64Path(coords);
        const decoded = parseBezier64Coords(path);
        expect(decoded.length).toBe(coords.length);
        for (let i = 0; i < coords.length; i++) {
          expect(Math.abs(coords[i] - decoded[i])).toBeLessThan(0.02);
        }
      }),
    );
  });

  it('produces valid standalone SVG for arbitrary (shape, face, color, size)', () => {
    fc.assert(
      fc.property(
        fc.constantFrom(...GROKBOT_SHAPES),
        fc.constantFrom(...GROKBOT_FACES),
        fc.constantFrom(...GROKBOT_COLORS),
        fc.integer({ min: 32, max: 1024 }),
        (shape, face, color, size) => {
          const svg = buildStandaloneGrokBotSvg({ shape, face, color }, size);
          expect(svg.startsWith('<svg ')).toBe(true);
          expect(svg.endsWith('</svg>')).toBe(true);
          expect(svg).toContain(`width="${size}" height="${size}"`);
        },
      ),
    );
  });

  it('produces finite transform & opacity frames for arbitrary animator sequences', () => {
    fc.assert(
      fc.property(
        fc.constantFrom(...GROKBOT_SHAPES),
        fc.constantFrom(...GROKBOT_FACES),
        fc.constantFrom(...GROKBOT_COLORS),
        fc.constantFrom(...GROKBOT_MOVES),
        fc.integer({ min: 0, max: 6000 }),
        (shape, face, color, move, dtMs) => {
          const anim = new GrokBotAnimator('prop-seed');
          const inp = { shape, face, color, uid: 'gb-prop', pointer: null, ambient: true };
          const f0 = anim.frame(0, inp);
          expect(f0.bodyD).toMatch(/^M.*Z$/);
          anim.play(move, 16);
          const f = anim.frame(16 + dtMs, inp);
          expect(Number.isFinite(f.eyeOpacity)).toBe(true);
          expect(f.eyeOpacity).toBeGreaterThanOrEqual(0);
          expect(f.eyeOpacity).toBeLessThanOrEqual(1);
          expect(f.eyes).toHaveLength(2);
          for (const eye of f.eyes) {
            expect(eye.d.length).toBeGreaterThan(0);
            expect(eye.transform).not.toContain('NaN');
          }
          expect(f.wrapTransform).not.toContain('NaN');
        },
      ),
      { numRuns: 50 },
    );
  });
});
