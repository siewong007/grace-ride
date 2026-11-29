import { post } from './api';

/** Fired with `detail: number` when the server reports a new unread count. */
export const UNREAD_EVENT = 'gr:unread';
/** Fired when the user asks the installed app to re-fetch everything on screen. */
export const REFRESH_EVENT = 'gr:refresh';

// Mirrors backend `notifications::resolve::entity_from_path`: the detail pages whose
// notifications are "seen" once the page is open.
const ENTITY_PAGE = /^\/(?:admin\/rides|admin\/events|rides|events|help|reimbursements|settlements)\/(\d+)(?:\/|$)/;

/** The entity page path (`/rides/42`) for a route, or null if the route is not one. */
export function entityPagePath(pathname: string): string | null {
  const m = ENTITY_PAGE.exec(pathname);
  if (!m || Number(m[1]) <= 0) return null;
  return pathname.slice(0, m[0].endsWith('/') ? m[0].length - 1 : m[0].length);
}

export function announceUnread(count: number): void {
  if (typeof window === 'undefined' || !Number.isFinite(count) || count < 0) return;
  window.dispatchEvent(new CustomEvent<number>(UNREAD_EVENT, { detail: Math.floor(count) }));
}

const TAG_PREFIX: Record<string, string> = {
  rides: 'ride',
  'admin/rides': 'ride',
  events: 'event',
  'admin/events': 'event',
  help: 'help',
  reimbursements: 'reimb',
  settlements: 'settlement',
};

/** Push tag the backend gives notifications about this entity page (`ride-42`). */
export function entityTag(path: string): string {
  const m = /^\/(.+)\/(\d+)$/.exec(path);
  const prefix = m ? TAG_PREFIX[m[1]] : undefined;
  return prefix && m ? `${prefix}-${m[2]}` : '';
}

/** Ask the service worker to close tray notifications: all of them, or those about `path`. */
export function closeTrayNotifications(opts: { all?: boolean; path?: string }): void {
  if (typeof navigator === 'undefined') return;
  const ctrl = navigator.serviceWorker?.controller;
  if (!ctrl) return;
  try {
    const path = opts.path ?? '';
    ctrl.postMessage({ type: 'CLOSE_NOTIFICATIONS', all: Boolean(opts.all), path, tag: path ? entityTag(path) : '' });
  } catch {
    /* the worker may be restarting; the next route change retries */
  }
}

/** Opening an entity page marks the viewer's notifications about it read and clears its tray entries. */
export async function markEntityPageSeen(pathname: string, hasUnread: boolean): Promise<void> {
  const path = entityPagePath(pathname);
  if (!path) return;
  closeTrayNotifications({ path });
  if (!hasUnread) return;
  try {
    const res = await post<{ changed?: boolean; unread?: number }>('/notifications/read-path', { path });
    if (typeof res?.unread === 'number') announceUnread(res.unread);
  } catch {
    /* offline or locked: the badge catches up on the next refresh */
  }
}

/** Re-fetch every on-screen data hook and the session (unread badge included). */
export function refreshAppData(): void {
  if (typeof window === 'undefined') return;
  window.dispatchEvent(new Event(REFRESH_EVENT));
  window.dispatchEvent(new Event('gr:ride-stale'));
}
