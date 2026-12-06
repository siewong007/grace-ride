export const GROKBOT_SHAPES = [
  'circle',
  'pebble',
  'squircle',
  'capsule',
  'triangle',
  'hexagon',
  'cloud',
  'droplet',
] as const;
export type GrokBotShape = (typeof GROKBOT_SHAPES)[number];

export const GROKBOT_FACES = [
  'neutral',
  'attentive',
  'surprised',
  'excited',
  'happy',
  'laughing',
  'angry',
  'sad',
  'scared',
  'suspicious',
  'confused',
  'curious',
  'proud',
  'shy',
  'unimpressed',
  'sleepy',
] as const;
export type GrokBotFace = (typeof GROKBOT_FACES)[number];

export const GROKBOT_COLORS = [
  'ink',
  'brown',
  'red',
  'orange',
  'amber',
  'green',
  'turquoise',
  'blue',
  'purple',
  'pink',
  'grey',
  'cream',
] as const;
export type GrokBotColor = (typeof GROKBOT_COLORS)[number];

export const GROKBOT_MOVES = [
  'idle',
  'thinking',
  'wink',
  'wide_eyes',
  'alert',
  'notification',
  'exclamation',
  'sleep',
  'egg',
  'hexagon',
  'play',
  'orbit',
  'swirl',
  'burst',
  'comet',
] as const;
export type GrokBotMove = (typeof GROKBOT_MOVES)[number];

export interface GrokBotSpec {
  shape: GrokBotShape;
  face: GrokBotFace;
  color: GrokBotColor;
}

export const DEFAULT_GROKBOT_SPEC: GrokBotSpec = {
  shape: 'circle',
  face: 'neutral',
  color: 'blue',
};

export const isGrokBotShape = (v?: string | null): v is GrokBotShape =>
  !!v && (GROKBOT_SHAPES as readonly string[]).includes(v);

export const isGrokBotFace = (v?: string | null): v is GrokBotFace =>
  !!v && (GROKBOT_FACES as readonly string[]).includes(v);

export const isGrokBotColor = (v?: string | null): v is GrokBotColor =>
  !!v && (GROKBOT_COLORS as readonly string[]).includes(v);

export const isGrokBotMove = (v?: string | null): v is GrokBotMove =>
  !!v && (GROKBOT_MOVES as readonly string[]).includes(v);

export const isGrokBotIcon = (raw?: string | null): boolean =>
  raw === 'grokbot' || (typeof raw === 'string' && raw.startsWith('grokbot:'));

export function parseGrokBotIcon(raw?: string | null): GrokBotSpec | null {
  if (!raw) return null;
  const trimmed = raw.trim();
  if (trimmed === 'grokbot') return { ...DEFAULT_GROKBOT_SPEC };
  if (!trimmed.startsWith('grokbot:')) return null;
  const parts = trimmed.split(':');
  if (parts.length !== 4) return null;
  const [, sh, face, col] = parts;
  if (!isGrokBotShape(sh) || !isGrokBotFace(face) || !isGrokBotColor(col)) return null;
  return { shape: sh, face, color: col };
}

export function encodeGrokBotIcon(spec: GrokBotSpec): string {
  return `grokbot:${spec.shape}:${spec.face}:${spec.color}`;
}
