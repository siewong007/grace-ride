import { useCallback, useEffect, useRef, useState } from 'react';
import { RefreshCw } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { refreshAppData } from '../notificationSync';

/** Pull distance (px, after resistance) that triggers a refresh on release. */
export const PULL_THRESHOLD = 64;
const MAX_PULL = 96;
const MIN_SPIN_MS = 700;

/** Re-fetch everything on screen; `refreshing` stays true long enough for the spinner to read. */
export function useAppRefresh(): { refreshing: boolean; refresh: () => void } {
  const [refreshing, setRefreshing] = useState(false);
  const timer = useRef<number | null>(null);
  const refresh = useCallback(() => {
    refreshAppData();
    setRefreshing(true);
    if (timer.current !== null) window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => {
      timer.current = null;
      setRefreshing(false);
    }, MIN_SPIN_MS);
  }, []);
  useEffect(
    () => () => {
      if (timer.current !== null) window.clearTimeout(timer.current);
    },
    [],
  );
  return { refreshing, refresh };
}

// Never hijack drags that belong to a map, an open sheet or dialog, a form field or a scrolled panel.
function startsInsideScroller(target: EventTarget | null): boolean {
  // Any open sheet, modal or lock screen owns the gesture (its backdrop has no dialog role).
  if (document.querySelector('.modal-bg, [aria-modal="true"]')) return true;
  let el = target instanceof Element ? target : null;
  if (el?.closest('.leaflet-container, [role="dialog"], [data-no-pull-refresh], input, textarea, select')) {
    return true;
  }
  while (el && el !== document.body) {
    if (el.scrollTop > 0) return true;
    el = el.parentElement;
  }
  return false;
}

/**
 * Pull down at the top of the page to refresh. Only mounted in the installed app,
 * which has no browser reload button or native pull-to-refresh.
 */
export function PullToRefresh({ onRefresh, refreshing }: { onRefresh: () => void; refreshing: boolean }) {
  const { t } = useTranslation('layout');
  const [pull, setPull] = useState(0);
  const pullRef = useRef(0);
  const start = useRef<{ x: number; y: number } | null>(null);
  const active = useRef(false);
  const onRefreshRef = useRef(onRefresh);
  onRefreshRef.current = onRefresh;

  useEffect(() => {
    const setDist = (d: number) => {
      pullRef.current = d;
      setPull(d);
    };
    const onStart = (e: TouchEvent) => {
      if (e.touches.length !== 1 || window.scrollY > 0 || startsInsideScroller(e.target)) {
        start.current = null;
        return;
      }
      start.current = { x: e.touches[0].clientX, y: e.touches[0].clientY };
      active.current = false;
    };
    const onMove = (e: TouchEvent) => {
      const s = start.current;
      if (!s) return;
      const dx = e.touches[0].clientX - s.x;
      const dy = e.touches[0].clientY - s.y;
      if (!active.current) {
        // Decide once: a mostly-vertical downward drag from the very top is ours; anything
        // else (sideways tab swipes, scrolling up) is left alone for the rest of the gesture.
        if (Math.abs(dy) < 8 && Math.abs(dx) < 8) return;
        if (dy <= 0 || Math.abs(dx) > dy || window.scrollY > 0) {
          start.current = null;
          return;
        }
        active.current = true;
      }
      if (e.cancelable) e.preventDefault();
      setDist(Math.min(MAX_PULL, Math.max(0, dy * 0.5)));
    };
    const onEnd = () => {
      if (active.current && pullRef.current >= PULL_THRESHOLD) onRefreshRef.current();
      start.current = null;
      active.current = false;
      setDist(0);
    };
    window.addEventListener('touchstart', onStart, { passive: true });
    window.addEventListener('touchmove', onMove, { passive: false });
    window.addEventListener('touchend', onEnd);
    window.addEventListener('touchcancel', onEnd);
    return () => {
      window.removeEventListener('touchstart', onStart);
      window.removeEventListener('touchmove', onMove);
      window.removeEventListener('touchend', onEnd);
      window.removeEventListener('touchcancel', onEnd);
    };
  }, []);

  const shown = refreshing || pull > 0;
  const ready = pull >= PULL_THRESHOLD;
  const label = refreshing ? t('refreshing') : ready ? t('releaseToRefresh') : t('pullToRefresh');
  const offset = refreshing ? PULL_THRESHOLD * 0.6 : pull * 0.6;
  return (
    <div
      className={`pull-refresh ${shown ? 'is-shown' : ''} ${ready ? 'is-ready' : ''} ${refreshing ? 'is-refreshing' : ''}`.trim()}
      style={{ transform: `translate(-50%, ${offset}px)` }}
      role="status"
      aria-live="polite"
      aria-hidden={!shown}
      data-testid="pull-refresh"
    >
      <RefreshCw
        size={16}
        aria-hidden="true"
        className="pull-refresh-icon"
        style={refreshing ? undefined : { transform: `rotate(${Math.round((pull / PULL_THRESHOLD) * 270)}deg)` }}
      />
      {shown && <span>{label}</span>}
    </div>
  );
}
