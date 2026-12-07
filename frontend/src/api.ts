import { useCallback, useEffect, useRef, useState } from 'react';
import type { Dispatch, SetStateAction } from 'react';
import i18n from './i18n';
import { clearClientSessionStorage as clearClientSessionStorageBase } from './offlineSnapshot';
import { isAndroidShell, notifyAndroidLoggedOut, syncAndroidSession } from './androidBridge';

const ERROR_GROUPS = ['common', 'admin', 'auth', 'events', 'rides', 'settlements', 'community', 'files', 'family'] as const

type ErrorBody = { error?: string; code?: string; params?: Record<string, unknown> } | null

/** Prefer the active UI language for a known error code. Fall back to the server message. */
export function apiMessage(data: ErrorBody, fallback: 'network' | 'uploadFailed'): string {
  const code = data?.code
  if (code) {
    for (const group of ERROR_GROUPS) {
      const key = `${group}.${code}`
      if (i18n.exists(key, { ns: 'errors' })) {
        return String(i18n.t(key, { ns: 'errors', ...(data?.params ?? {}) }))
      }
    }
  }
  if (data?.error) return data.error
  return String(i18n.t(fallback, { ns: 'errors' }))
}

export class ApiError extends Error {
  status: number;
  code?: string;
  constructor(status: number, message: string, code?: string) {
    super(message);
    this.status = status;
    this.code = code;
  }
}

async function parseApiResponse<T>(
  path: string,
  res: Response,
  fallback: 'network' | 'uploadFailed' = 'network',
): Promise<T> {
  const text = await res.text();
  let data: ErrorBody = null;
  if (text) {
    try {
      data = JSON.parse(text);
    } catch {
      data = { error: text.slice(0, 300) };
    }
  }
  if (!res.ok) {
    // Public visitor and caregiver pages have no member session; their 401 must not send anyone to sign-in.
    if (
      res.status === 401 &&
      !path.startsWith('/auth/') &&
      !path.startsWith('/visit/') &&
      !path.startsWith('/care/')
    ) {
      window.dispatchEvent(new Event('gr:unauthorized'));
    }
    if (res.status === 403 && data?.code === 'TERMS_REQUIRED' && typeof window !== 'undefined') {
      window.dispatchEvent(new Event('gr:terms-required'));
    }
    if ((res.status === 423 || data?.code === 'SESSION_LOCKED') && typeof window !== 'undefined') {
      window.dispatchEvent(new Event('gr:session-locked'));
    }
    if (data?.code === 'RIDE_STATUS_CHANGED' && typeof window !== 'undefined') {
      window.dispatchEvent(new Event('gr:ride-stale'));
    }
    throw new ApiError(res.status, apiMessage(data, fallback), data?.code);
  }
  return data as T;
}

type InflightGet = {
  controller: AbortController;
  waiters: number;
  promise: Promise<unknown>;
};

const MAX_SWR_ENTRIES = 80;
const SWR_TTL_MS = 60_000;
const swrCache = new Map<string, { data: unknown; storedAt: number }>();

function swrKey(path: string): string {
  const acceptLanguage = i18n.language || 'zh';
  return `${acceptLanguage}\0${path}`;
}

function isCacheablePath(path: string): boolean {
  return !path.startsWith('/auth/');
}

function readSwrCache<T>(path: string | null): T | undefined {
  if (!path || !isCacheablePath(path)) return undefined;
  const key = swrKey(path);
  const entry = swrCache.get(key);
  if (!entry) return undefined;
  if (Date.now() - entry.storedAt >= SWR_TTL_MS) {
    swrCache.delete(key);
    return undefined;
  }
  // Touch LRU order
  swrCache.delete(key);
  swrCache.set(key, entry);
  return entry.data as T;
}

function writeSwrCache(path: string, data: unknown): void {
  if (!isCacheablePath(path)) return;
  const key = swrKey(path);
  if (swrCache.has(key)) {
    swrCache.delete(key);
  } else if (swrCache.size >= MAX_SWR_ENTRIES) {
    const oldest = swrCache.keys().next().value;
    if (oldest !== undefined) swrCache.delete(oldest);
  }
  swrCache.set(key, { data, storedAt: Date.now() });
}

export function clearApiCache(): void {
  swrCache.clear();
}

export function clearClientSessionStorage(): void {
  clearApiCache();
  clearClientSessionStorageBase();
}

const inflightGets = new Map<string, InflightGet>();

function fetchGetShared<T>(path: string, signal?: AbortSignal): Promise<T> {
  if (signal?.aborted) {
    return Promise.reject(new DOMException('Aborted', 'AbortError'));
  }
  const acceptLanguage = i18n.language || 'zh';
  const key = `${acceptLanguage}\0${path}`;
  let entry = inflightGets.get(key);
  if (!entry) {
    const controller = new AbortController();
    const promise = fetch(`/api${path}`, {
      method: 'GET',
      headers: { 'Accept-Language': acceptLanguage },
      credentials: 'same-origin',
      signal: controller.signal,
    })
      .then((res) => parseApiResponse<T>(path, res))
      .then((data) => {
        writeSwrCache(path, data);
        return data;
      })
      .finally(() => {
        if (inflightGets.get(key) === entry) {
          inflightGets.delete(key);
        }
      });
    entry = { controller, waiters: 0, promise };
    inflightGets.set(key, entry);
  }
  entry.waiters++;
  const activeEntry = entry;
  return new Promise<T>((resolve, reject) => {
    let settled = false;
    const onAbort = () => {
      if (settled) return;
      settled = true;
      activeEntry.waiters = Math.max(0, activeEntry.waiters - 1);
      if (activeEntry.waiters === 0) {
        if (inflightGets.get(key) === activeEntry) {
          inflightGets.delete(key);
        }
        activeEntry.controller.abort();
      }
      reject(new DOMException('Aborted', 'AbortError'));
    };
    if (signal) {
      signal.addEventListener('abort', onAbort, { once: true });
    }
    activeEntry.promise.then(
      (data) => {
        if (settled) return;
        settled = true;
        signal?.removeEventListener('abort', onAbort);
        resolve(data as T);
      },
      (err) => {
        if (settled) return;
        settled = true;
        signal?.removeEventListener('abort', onAbort);
        reject(err);
      },
    );
  });
}

const NO_CACHE_INVALIDATE_RE = /\/(notifications\/read-path|messages\/read)$/;

export async function api<T = unknown>(
  path: string,
  opts: { method?: string; body?: unknown; signal?: AbortSignal; keepCache?: boolean } = {},
): Promise<T> {
  const method = opts.method ?? (opts.body !== undefined ? 'POST' : 'GET');
  if (method === 'GET' && opts.body === undefined) {
    return fetchGetShared<T>(path, opts.signal);
  }
  const acceptLanguage = i18n.language || 'zh';
  const init: RequestInit = {
    method,
    headers:
      opts.body !== undefined
        ? { 'Accept-Language': acceptLanguage, 'content-type': 'application/json' }
        : { 'Accept-Language': acceptLanguage },
    body: opts.body !== undefined ? JSON.stringify(opts.body) : undefined,
    credentials: 'same-origin',
  };
  if (opts.signal !== undefined) {
    init.signal = opts.signal;
  }
  const res = await fetch(`/api${path}`, init);
  const data = await parseApiResponse<T>(path, res);
  if (method !== 'GET' && !opts.keepCache && !NO_CACHE_INVALIDATE_RE.test(path.split('?')[0])) {
    clearApiCache();
  }
  const cleanPath = path.split('?')[0];
  if (cleanPath === '/auth/logout' || cleanPath === '/auth/logout-all') {
    clearClientSessionStorage();
    try {
      localStorage.removeItem('gr_pending_logout');
    } catch {
      /* ignore storage errors */
    }
    if (isAndroidShell()) {
      notifyAndroidLoggedOut();
    }
    if (typeof window !== 'undefined') {
      window.dispatchEvent(new Event('gr:push-reset'));
    }
  } else if (
    cleanPath.startsWith('/auth/') &&
    cleanPath !== '/auth/lock' &&
    method !== 'GET' &&
    isAndroidShell()
  ) {
    syncAndroidSession();
  }
  return data;
}

export const post = <T = unknown>(
  path: string,
  body: unknown = {},
  opts?: { keepCache?: boolean },
) => api<T>(path, { method: 'POST', body, keepCache: opts?.keepCache });
export const put = <T = unknown>(path: string, body: unknown) => api<T>(path, { method: 'PUT', body });
export const del = <T = unknown>(path: string) => api<T>(path, { method: 'DELETE' });

export async function uploadFile(file: File): Promise<{ id: number; mime: string; name: string }> {
  const fd = new FormData();
  fd.append('file', file);
  const res = await fetch('/api/files', {
    method: 'POST',
    headers: { 'Accept-Language': i18n.language || 'zh' },
    body: fd,
    credentials: 'same-origin',
  });
  const data = await parseApiResponse<{ id: number; mime: string; name: string } | null>(
    '/files',
    res,
    'uploadFailed',
  );
  if (!data || typeof data.id !== 'number') {
    throw new ApiError(res.status, apiMessage(null, 'uploadFailed'));
  }
  clearApiCache();
  return data;
}

/** One shared server-sent-events connection per tab. Polling stays as the
 *  fallback; events only make changes appear without waiting for the next tick.
 *  While SSE is open and healthy, fallback polling relaxes 4x. */
const listeners = new Set<(kind: string) => void>();
let stream: EventSource | null = null;
let streamOpen = false;
let sessionLocked = (() => {
  try {
    return typeof localStorage !== 'undefined' && Boolean(localStorage.getItem('gr_locked_user'));
  } catch {
    return false;
  }
})();

export function isStreamConnected(): boolean {
  return streamOpen;
}

export function isSessionLocked(): boolean {
  return sessionLocked;
}

function openStream() {
  if (
    stream ||
    sessionLocked ||
    typeof EventSource === 'undefined' ||
    document.visibilityState === 'hidden'
  ) {
    return;
  }
  const es = new EventSource('/api/stream');
  es.onopen = () => {
    streamOpen = true;
  };
  es.onerror = () => {
    streamOpen = false;
  };
  es.onmessage = (e) => {
    streamOpen = true;
    listeners.forEach((fn) => fn(e.data));
  };
  es.addEventListener('unread', (e) => {
    streamOpen = true;
    const data = (e as MessageEvent<string>).data;
    listeners.forEach((fn) => fn(`unread:${data}`));
  });
  es.addEventListener('theme', (e) => {
    streamOpen = true;
    const data = (e as MessageEvent<string>).data;
    listeners.forEach((fn) => fn(`theme:${data}`));
    if (typeof window !== 'undefined') {
      window.dispatchEvent(new CustomEvent('gr:theme', { detail: data }));
    }
  });
  es.addEventListener('codes', (e) => {
    streamOpen = true;
    const data = (e as MessageEvent<string>).data;
    listeners.forEach((fn) => fn(`codes:${data}`));
    if (typeof window !== 'undefined') {
      window.dispatchEvent(new CustomEvent('gr:codes', { detail: data }));
    }
  });
  stream = es;
}

function closeStream() {
  stream?.close();
  stream = null;
  streamOpen = false;
}

export function subscribe(fn: (kind: string) => void) {
  listeners.add(fn);
  openStream();
  return () => {
    listeners.delete(fn);
    if (!listeners.size) closeStream();
  };
}

if (typeof window !== 'undefined') {
  // EventSource retries a rejected handshake forever; a 401 or lock closes it cleanly.
  window.addEventListener('gr:unauthorized', () => {
    clearApiCache();
    sessionLocked = false;
    closeStream();
  });
  window.addEventListener('gr:session-locked', () => {
    clearApiCache();
    sessionLocked = true;
    closeStream();
  });
  window.addEventListener('gr:offline-queue-abort', () => {
    clearApiCache();
  });
  window.addEventListener('gr:session-unlocked', () => {
    sessionLocked = false;
    if (listeners.size && document.visibilityState !== 'hidden') {
      openStream();
      listeners.forEach((fn) => fn('unlocked'));
    }
  });
  let lastResumeAt = 0;
  document.addEventListener('visibilitychange', () => {
    if (document.hidden) {
      closeStream();
    } else if (listeners.size && !sessionLocked) {
      openStream();
      const nowMs = Date.now();
      if (nowMs - lastResumeAt >= 10_000) {
        lastResumeAt = nowMs;
        listeners.forEach((fn) => fn('resume'));
      }
    }
  });
}

/** Fetch JSON for a path; re-fetch on `reload()` and optionally poll every `pollMs`.
 *  Responses for requests superseded by a newer path or reload are always ignored,
 *  so a slow reply for a previous path can never replace the current path's data. */
export function useApi<T>(path: string | null, pollMs?: number, streamKinds?: string[]): {
  data: T | null;
  error: string | null;
  errorStatus?: number | null;
  loading: boolean;
  refreshing: boolean;
  reload: () => Promise<void>;
  setData: Dispatch<SetStateAction<T | null>>;
} {
  const initialWarm = readSwrCache<T>(path);
  const [data, setData] = useState<T | null>(() => initialWarm ?? null);
  const [error, setError] = useState<string | null>(null);
  const [errorStatus, setErrorStatus] = useState<number | null>(null);
  const [loading, setLoading] = useState(() => Boolean(path) && initialWarm === undefined);
  const [refreshing, setRefreshing] = useState(false);
  const pathRef = useRef(path);
  const prevBaseRef = useRef<string | null>(path ? path.split('?')[0] : null);
  const hasDataRef = useRef(false);
  const errorRef = useRef<string | null>(error);
  const streamKindsRef = useRef(streamKinds);
  const requestId = useRef(0);
  const abortRef = useRef<AbortController | null>(null);
  pathRef.current = path;
  hasDataRef.current = data !== null;
  errorRef.current = error;
  streamKindsRef.current = streamKinds;

  const reload = useCallback(async () => {
    const currentRequest = ++requestId.current;
    abortRef.current?.abort();
    const requestPath = pathRef.current;
    const isCurrent = () =>
      requestId.current === currentRequest && pathRef.current === requestPath;
    if (!requestPath) {
      abortRef.current = null;
      setLoading(false);
      setRefreshing(false);
      return;
    }
    const controller = new AbortController();
    abortRef.current = controller;
    if (hasDataRef.current) setRefreshing(true);
    try {
      const d = await api<T>(requestPath, { signal: controller.signal });
      if (isCurrent()) {
        setData(d);
        setError(null);
        setErrorStatus(null);
      }
    } catch (e) {
      if ((e as Error)?.name === 'AbortError' || controller.signal.aborted) {
        return;
      }
      if (isCurrent()) {
        setError((e as Error).message);
        setErrorStatus(e instanceof ApiError ? e.status : null);
      }
    } finally {
      if (abortRef.current === controller) {
        abortRef.current = null;
      }
      if (isCurrent()) {
        setLoading(false);
        setRefreshing(false);
      }
    }
  }, []);

  useEffect(() => {
    const requests = requestId;
    if (!path) {
      requests.current++;
      abortRef.current?.abort();
      abortRef.current = null;
      prevBaseRef.current = null;
      setLoading(false);
      setRefreshing(false);
      setData(null);
      setError(null);
      return;
    }
    const base = path.split('?')[0];
    const sameEndpoint = prevBaseRef.current === base && hasDataRef.current;
    prevBaseRef.current = base;
    if (!sameEndpoint) {
      const warm = readSwrCache<T>(path);
      if (warm !== undefined) {
        setData(warm);
        setLoading(false);
        setRefreshing(true);
      } else {
        setLoading(true);
        setData(null);
      }
    }
    reload();
    const onUnlocked = () => {
      if (errorRef.current !== null || !hasDataRef.current) {
        void reload();
      }
    };
    window.addEventListener('gr:session-unlocked', onUnlocked);
    // Manual refresh (header button / pull-to-refresh in the installed app).
    const onRefresh = () => {
      void reload();
    };
    window.addEventListener('gr:refresh', onRefresh);
    if (!pollMs) {
      return () => {
        window.removeEventListener('gr:session-unlocked', onUnlocked);
        window.removeEventListener('gr:refresh', onRefresh);
        abortRef.current?.abort();
        abortRef.current = null;
        requests.current++;
      };
    }
    let skipped = 0;
    const t = setInterval(() => {
      if (document.visibilityState !== 'visible' || sessionLocked) return;
      if (streamOpen && ++skipped < 4) return;
      skipped = 0;
      reload();
    }, pollMs);
    let sseTimer: ReturnType<typeof setTimeout> | null = null;
    const unsub = subscribe((kind) => {
      if (kind.startsWith('unread:')) return;
      const filter = streamKindsRef.current;
      if (filter && !filter.includes(kind)) return;
      // Server actions often emit 'notify' and 'chat' within tens of milliseconds; coalesce into one reload.
      if (sseTimer !== null) clearTimeout(sseTimer);
      sseTimer = setTimeout(() => {
        sseTimer = null;
        void reload();
      }, 150);
    });
    return () => {
      window.removeEventListener('gr:session-unlocked', onUnlocked);
      window.removeEventListener('gr:refresh', onRefresh);
      clearInterval(t);
      if (sseTimer !== null) clearTimeout(sseTimer);
      unsub();
      abortRef.current?.abort();
      abortRef.current = null;
      requests.current++;
    };
  }, [path, pollMs, reload]);

  return { data, error, errorStatus, loading, refreshing, reload, setData };
}
