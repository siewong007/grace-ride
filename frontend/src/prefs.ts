// Per-device display preferences (large text mode / theme / seasonal opt-out). Stored in localStorage only;
// every access is guarded because storage can be unavailable (private mode, blocked).

import { loadCachedSeason, type SeasonalTheme } from './seasonal';

export type TextSize = 'normal' | 'large' | 'xlarge';
export type Theme = 'system' | 'light' | 'dark';

const KEY = 'gr-prefs';

export interface Prefs {
  textSize: TextSize;
  theme: Theme;
  seasonalEffects: boolean;
}

const DEFAULTS: Prefs = { textSize: 'normal', theme: 'system', seasonalEffects: true };

export function loadPrefs(): Prefs {
  try {
    const raw = localStorage.getItem(KEY);
    if (!raw) return DEFAULTS;
    const p = JSON.parse(raw) as Partial<Prefs>;
    return {
      textSize: p.textSize === 'large' || p.textSize === 'xlarge' ? p.textSize : 'normal',
      theme: p.theme === 'light' || p.theme === 'dark' ? p.theme : 'system',
      seasonalEffects: p.seasonalEffects !== false,
    };
  } catch {
    return DEFAULTS;
  }
}

export function applySeasonalTheme(season: SeasonalTheme, seasonalEffects: boolean) {
  const root = document.documentElement;
  if (seasonalEffects && season !== 'normal') {
    root.dataset.season = season;
  } else {
    delete root.dataset.season;
  }
  const meta = document.querySelector('meta[name="theme-color"]');
  if (meta) {
    const computedBg = typeof getComputedStyle === 'function'
      ? getComputedStyle(root).getPropertyValue('--bg').trim()
      : '';
    if (computedBg) {
      meta.setAttribute('content', computedBg);
    } else {
      const t = root.dataset.theme;
      const dark = t === 'dark' || (!t && window.matchMedia?.('(prefers-color-scheme: dark)').matches);
      meta.setAttribute('content', dark ? '#141517' : '#FFFFFF');
    }
  }
}

export function applyPrefs(p: Prefs) {
  const root = document.documentElement;
  root.dataset.text = p.textSize;
  if (p.theme === 'system') delete root.dataset.theme;
  else root.dataset.theme = p.theme;
  applySeasonalTheme(loadCachedSeason(), p.seasonalEffects);
}

export function savePrefs(p: Prefs) {
  try {
    localStorage.setItem(KEY, JSON.stringify(p));
  } catch {
    /* preference simply won't persist */
  }
  applyPrefs(p);
}

// Apply before first paint (imported from main.tsx).
applyPrefs(loadPrefs());
