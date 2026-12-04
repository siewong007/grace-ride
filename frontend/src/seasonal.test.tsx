import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import i18n, { initI18n } from './i18n';
import { DisplayPreferences } from './components/AppChrome';
import { SeasonalGreetingBanner, SeasonalOverlay, SeasonalThemeProvider } from './components/SeasonalTheme';
import { applyPrefs, loadPrefs, savePrefs } from './prefs';
import { normalizeSeasonalTheme } from './seasonal';

describe('Seasonal themes & snowing overlay', () => {
  beforeAll(async () => {
    await initI18n();
    await i18n.changeLanguage('en');
  });

  beforeEach(() => {
    localStorage.clear();
    delete document.documentElement.dataset.season;
    delete document.documentElement.dataset.theme;
    vi.restoreAllMocks();
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('normalizes canonical seasonal keys and falls back to normal', () => {
    expect(normalizeSeasonalTheme('christmas')).toBe('christmas');
    expect(normalizeSeasonalTheme('  HARI_RAYA ')).toBe('hari_raya');
    expect(normalizeSeasonalTheme('chinese_new_year')).toBe('chinese_new_year');
    expect(normalizeSeasonalTheme('Deepavali')).toBe('deepavali');
    expect(normalizeSeasonalTheme('unknown')).toBe('normal');
    expect(normalizeSeasonalTheme(null)).toBe('normal');
  });

  it('preserves normal mode without data-season and respects per-user opt-out', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn().mockResolvedValue({
        ok: true,
        json: async () => ({ seasonal_theme: 'christmas' }),
      }),
    );

    render(
      <SeasonalThemeProvider>
        <DisplayPreferences />
      </SeasonalThemeProvider>,
    );

    await waitFor(() => {
      expect(document.documentElement.dataset.season).toBe('christmas');
    });
    expect(document.querySelector('[data-season-effect="christmas"]')).toBeInTheDocument();

    const toggle = screen.getByRole('switch', { name: /seasonal themes/i });
    expect(toggle).toHaveAttribute('aria-checked', 'true');
    fireEvent.click(toggle);

    expect(toggle).toHaveAttribute('aria-checked', 'false');
    expect(loadPrefs().seasonalEffects).toBe(false);
    expect(document.documentElement.dataset.season).toBeUndefined();
    expect(document.querySelector('.seasonal-overlay-canvas')).not.toBeInTheDocument();

    // Turning back on restores the active season immediately
    fireEvent.click(toggle);
    expect(document.documentElement.dataset.season).toBe('christmas');
    expect(document.querySelector('[data-season-effect="christmas"]')).toBeInTheDocument();
  });

  it('hot-swaps live on gr:theme SSE events without reload', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn().mockResolvedValue({
        ok: true,
        json: async () => ({ seasonal_theme: 'normal' }),
      }),
    );

    render(
      <SeasonalThemeProvider>
        <div>app</div>
      </SeasonalThemeProvider>,
    );

    await waitFor(() => {
      expect(document.documentElement.dataset.season).toBeUndefined();
    });

    for (const season of ['christmas', 'hari_raya', 'chinese_new_year', 'deepavali'] as const) {
      act(() => {
        window.dispatchEvent(new CustomEvent('gr:theme', { detail: season }));
      });
      expect(document.documentElement.dataset.season).toBe(season);
      expect(document.querySelector(`[data-season-effect="${season}"]`)).toBeInTheDocument();
    }

    act(() => {
      window.dispatchEvent(new CustomEvent('gr:theme', { detail: 'normal' }));
    });
    expect(document.documentElement.dataset.season).toBeUndefined();
    expect(document.querySelector('.seasonal-overlay-canvas')).not.toBeInTheDocument();
  });

  it('unmounts overlay for normal or prefers-reduced-motion: reduce', () => {
    const { container, unmount } = render(<SeasonalOverlay season="normal" />);
    expect(container.querySelector('canvas')).not.toBeInTheDocument();
    unmount();

    vi.stubGlobal(
      'matchMedia',
      vi.fn().mockImplementation((query: string) => ({
        matches: query.includes('prefers-reduced-motion'),
        media: query,
        addEventListener: vi.fn(),
        removeEventListener: vi.fn(),
      })),
    );
    const reduced = render(<SeasonalOverlay season="christmas" />);
    expect(reduced.container.querySelector('canvas')).not.toBeInTheDocument();

    savePrefs({ textSize: 'normal', theme: 'light', seasonalEffects: true });
    applyPrefs(loadPrefs());
  });

  it('renders SeasonalGreetingBanner only for active festive seasons and triggers burst on click', async () => {
    const fetchMock = vi.fn().mockResolvedValue({
      ok: true,
      json: async () => ({ seasonal_theme: 'normal' }),
    });
    vi.stubGlobal('fetch', fetchMock);

    const onBurst = vi.fn();
    window.addEventListener('gr:season-burst', onBurst);

    render(
      <SeasonalThemeProvider>
        <SeasonalGreetingBanner />
      </SeasonalThemeProvider>,
    );

    await waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(1));
    await act(async () => {
      await Promise.resolve();
    });
    expect(screen.queryByRole('button', { name: /celebrate/i })).not.toBeInTheDocument();

    for (const [season, heading] of [
      ['christmas', /blessed christmas/i],
      ['hari_raya', /selamat hari raya/i],
      ['chinese_new_year', /blessed lunar new year/i],
      ['deepavali', /happy deepavali/i],
    ] as const) {
      act(() => {
        window.dispatchEvent(new CustomEvent('gr:theme', { detail: season }));
      });
      expect(await screen.findByText(heading)).toBeInTheDocument();
    }

    const beforeClicks = onBurst.mock.calls.length;
    fireEvent.click(screen.getByRole('button', { name: /celebrate/i }));
    expect(onBurst.mock.calls.length).toBeGreaterThan(beforeClicks);
    window.removeEventListener('gr:season-burst', onBurst);
  });
});
