export const SEASONAL_THEMES = [
  'normal',
  'christmas',
  'hari_raya',
  'chinese_new_year',
  'deepavali',
] as const;

export type SeasonalTheme = (typeof SEASONAL_THEMES)[number];

export type SeasonalEffectKind = 'none' | 'snow' | 'raya' | 'cny' | 'deepavali';

export interface SeasonalThemeMeta {
  key: SeasonalTheme;
  effect: SeasonalEffectKind;
  swatchClass: string;
}

export const SEASONAL_THEME_META: readonly SeasonalThemeMeta[] = [
  { key: 'normal', effect: 'none', swatchClass: 'season-swatch-normal' },
  { key: 'christmas', effect: 'snow', swatchClass: 'season-swatch-christmas' },
  { key: 'hari_raya', effect: 'raya', swatchClass: 'season-swatch-hari-raya' },
  { key: 'chinese_new_year', effect: 'cny', swatchClass: 'season-swatch-cny' },
  { key: 'deepavali', effect: 'deepavali', swatchClass: 'season-swatch-deepavali' },
];

const SEASON_STORAGE_KEY = 'gr-season';

export function normalizeSeasonalTheme(raw: unknown): SeasonalTheme {
  if (typeof raw !== 'string') return 'normal';
  const normalized = raw.trim().toLowerCase();
  return (SEASONAL_THEMES as readonly string[]).includes(normalized)
    ? (normalized as SeasonalTheme)
    : 'normal';
}

export function loadCachedSeason(): SeasonalTheme {
  try {
    return normalizeSeasonalTheme(localStorage.getItem(SEASON_STORAGE_KEY));
  } catch {
    return 'normal';
  }
}

export function saveCachedSeason(season: SeasonalTheme): void {
  try {
    localStorage.setItem(SEASON_STORAGE_KEY, season);
  } catch {
    /* storage unavailable */
  }
}
