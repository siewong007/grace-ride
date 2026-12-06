import { ensureLocaleNamespaces, type Namespace } from './i18n';

type RouteLoader = {
  load: () => Promise<unknown>;
  ns: readonly Namespace[];
};

const ROUTE_LOADERS: Record<string, RouteLoader> = {
  '/rides': { load: () => import('./pages/Rides'), ns: ['rides'] },
  '/rides/new': { load: () => import('./pages/RideNew'), ns: ['rideNew'] },
  '/drive': { load: () => import('./pages/Drive'), ns: ['drive'] },
  '/events': { load: () => import('./pages/Events'), ns: ['events', 'eventDetail'] },
  '/settlements': { load: () => import('./pages/Settlements'), ns: ['settlements'] },
  '/costs': { load: () => import('./pages/Costs'), ns: ['costs'] },
  '/reimbursements': { load: () => import('./pages/Reimbursements'), ns: ['reimbursements'] },
  '/help': { load: () => import('./pages/Help'), ns: ['help'] },
  '/report': { load: () => import('./pages/Report'), ns: ['report'] },
  '/notifications': { load: () => import('./pages/Notifications'), ns: ['notifications'] },
  '/me': { load: () => import('./pages/Profile'), ns: ['profile', 'studio', 'rideNew'] },
  '/admin/menu': { load: () => import('./pages/admin/Menu'), ns: ['admin'] },
  '/admin/traffic': { load: () => import('./pages/admin/TrafficHub'), ns: ['admin', 'plan', 'events'] },
  '/admin': { load: () => import('./pages/admin/Dashboard'), ns: ['admin'] },
  '/admin/rides': { load: () => import('./pages/admin/Rides'), ns: ['admin'] },
  '/admin/live': { load: () => import('./pages/admin/Live'), ns: ['admin'] },
  '/admin/members': { load: () => import('./pages/admin/Members'), ns: ['admin'] },
  '/admin/settings': { load: () => import('./pages/admin/Settings'), ns: ['admin'] },
  '/admin/reimbursements': { load: () => import('./pages/admin/Reimbursements'), ns: ['admin'] },
  '/admin/announcements': { load: () => import('./pages/admin/Announcements'), ns: ['admin'] },
  '/admin/audit': { load: () => import('./pages/admin/Audit'), ns: ['admin'] },
  '/admin/reports': { load: () => import('./pages/admin/Reports'), ns: ['admin'] },
  '/admin/roles': { load: () => import('./pages/admin/Roles'), ns: ['admin'] },
};

const prefetched = new Set<string>();

function isSaveDataEnabled(): boolean {
  if (typeof navigator === 'undefined') return false;
  const conn = (navigator as Navigator & { connection?: { saveData?: boolean } }).connection;
  return Boolean(conn?.saveData);
}

/** Preload a route's JS chunk and i18n namespaces once, ignoring offline errors. */
export function prefetchRoute(pathname: string): void {
  if (isSaveDataEnabled()) return;
  const base = pathname.split('?')[0];
  if (prefetched.has(base)) return;
  const entry = ROUTE_LOADERS[base];
  if (!entry) return;
  prefetched.add(base);
  void entry.load().catch(() => {});
  if (entry.ns.length > 0) {
    void ensureLocaleNamespaces(entry.ns).catch(() => {});
  }
}

/** Warm up the first few primary nav routes during browser idle time after mount. */
export function prefetchIdleRoutes(paths: readonly string[]): () => void {
  if (typeof window === 'undefined' || isSaveDataEnabled()) return () => {};
  const targets = paths.filter((p) => ROUTE_LOADERS[p.split('?')[0]]).slice(0, 4);
  if (targets.length === 0) return () => {};

  const run = () => {
    for (const p of targets) {
      prefetchRoute(p);
    }
  };

  type IdleWin = Window & {
    requestIdleCallback?: (cb: () => void, opts?: { timeout: number }) => number;
    cancelIdleCallback?: (id: number) => void;
  };
  const win = window as IdleWin;
  if (typeof win.requestIdleCallback === 'function') {
    const id = win.requestIdleCallback(run, { timeout: 1500 });
    return () => {
      win.cancelIdleCallback?.(id);
    };
  }
  const timer = window.setTimeout(run, 600);
  return () => window.clearTimeout(timer);
}
