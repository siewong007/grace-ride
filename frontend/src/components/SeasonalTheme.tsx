import {
  createContext,
  lazy,
  ReactNode,
  Suspense,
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


const LazySeasonalOverlayCanvas = lazy(() => import('./SeasonalOverlayCanvas'));

export function SeasonalOverlay({ season }: { season?: SeasonalTheme }) {
  const ctxValue = useSeasonalTheme();
  const activeSeason = season ?? ctxValue.effectiveSeason;
  const reducedMotion = usePrefersReducedMotion();

  if (activeSeason === 'normal' || reducedMotion) {
    return null;
  }

  return (
    <Suspense fallback={null}>
      <LazySeasonalOverlayCanvas activeSeason={activeSeason} />
    </Suspense>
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
