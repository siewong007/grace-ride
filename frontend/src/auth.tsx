import { createContext, ReactNode, useCallback, useContext, useEffect, useMemo, useRef, useState } from 'react';
import { api, ApiError, clearClientSessionStorage, isSessionLocked, isStreamConnected, post, subscribe } from './api';
import { clearAutoLock } from './offlineSnapshot';
import { resetPushState, syncAppBadge } from './pushNotifications';
import { closeTrayNotifications, REFRESH_EVENT, UNREAD_EVENT } from './notificationSync';
import {
  notifyAndroidLoggedOut,
  notifyAndroidSessionLocked,
  syncAndroidSession,
} from './androidBridge';
import type { Act, Can, PageKey } from './perms';

export interface Me {
  id: number;
  name: string;
  email: string;
  phone: string;
  photo_file_id: number | null;
  /** A key from `AVATAR_COLORS`, or null for the default background. */
  avatar_color?: string | null;
  /** A key from `AVATAR_ICONS`, or null to show the initial. */
  avatar_icon?: string | null;
  /** Role keys. Built-in ones are named by the app, custom ones by `role_names`. */
  roles: string[];
  role_names: Record<string, string>;
  /** What this session may do, as '<page>.<action>'. Staff permissions are absent until `mfa_ok`. */
  permissions: string[];
  status: 'active' | 'pending' | 'disabled';
  terms_accepted: boolean;
  mfa_ok: boolean;
  totp_enabled: boolean;
  has_password: boolean;
  passkey_count: number;
  google_verified?: boolean;
  google_email?: string | null;
  badges_opt_out: boolean;
  readiness_prompt_mins?: number;
  gate_wait_mins?: number;
  auto_lock_mins?: number;
  session_timeout_mins?: number;
  backup_codes_count?: number;
  locked?: boolean;
  telegram_chat_id?: string;
  whatsapp_opt_in?: boolean;
  push_opt_in?: boolean;
  /** The member hid the Getting started checklist on Home. */
  onboarding_dismissed?: boolean;
  caregiver_user_id?: number | null;
  privileged: boolean;
  unread: number;
  active_sessions_count?: number;
  groups: { id: number; name: string }[];
  dev_mode: boolean;
}

interface AuthCtx {
  me: Me | null;
  loading: boolean;
  refresh: () => Promise<void>;
  clearLocalAuth: () => void;
  /** May the member do `act` (default: view) on `page`? */
  can: Can;
}

const Ctx = createContext<AuthCtx>(null as unknown as AuthCtx);

let prefetchedMePromise: Promise<Me> | null = null;

/** Kick off `/api/auth/me` before React/i18n mounts so boot network I/O overlaps JS initialization. */
export function prefetchInitialMe(): void {
  if (!prefetchedMePromise) {
    prefetchedMePromise = api<Me>('/auth/me');
    void prefetchedMePromise.catch(() => {});
  }
}

export function AuthProvider({ children }: { children: ReactNode }) {
  const [me, setMe] = useState<Me | null>(null);
  const [loading, setLoading] = useState(true);
  const [retryInitialLookup, setRetryInitialLookup] = useState(false);
  const meRef = useRef(me);
  const meDigestRef = useRef('');
  meRef.current = me;

  const clearLocalAuth = useCallback(() => {
    meDigestRef.current = '';
    setMe(null);
  }, []);

  const refresh = useCallback(async () => {
    try {
      if (typeof localStorage !== 'undefined' && localStorage.getItem('gr_pending_logout') === '1') {
        prefetchedMePromise = null;
        try {
          await post('/auth/logout', {});
          localStorage.removeItem('gr_pending_logout');
        } catch (logoutErr) {
          if (logoutErr instanceof ApiError && logoutErr.status === 401) {
            localStorage.removeItem('gr_pending_logout');
          } else {
            meDigestRef.current = '';
            setMe(null);
            return;
          }
        }
      }
      const pending = prefetchedMePromise;
      prefetchedMePromise = null;
      const next = pending ? await pending : await api<Me>('/auth/me');
      const digest = JSON.stringify(next);
      if (digest !== meDigestRef.current) {
        meDigestRef.current = digest;
        setMe(next);
        syncAndroidSession();
      }
      setRetryInitialLookup(false);
    } catch (err) {
      prefetchedMePromise = null;
      if (err instanceof ApiError && err.status === 401) {
        syncAppBadge(0);
        resetPushState();
        clearAutoLock();
        clearClientSessionStorage();
        notifyAndroidLoggedOut();
        meDigestRef.current = '';
        setMe(null);
        setRetryInitialLookup(false);
      } else if (!meRef.current) {
        setRetryInitialLookup(true);
      }
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    refresh();
    const onUnauth = () => {
      syncAppBadge(0);
      resetPushState();
      clearClientSessionStorage();
      notifyAndroidLoggedOut();
      setMe(null);
    };
    const onTermsRequired = () => {
      void refresh();
    };
    const onSessionLocked = () => {
      notifyAndroidSessionLocked();
    };
    window.addEventListener('gr:unauthorized', onUnauth);
    window.addEventListener('gr:terms-required', onTermsRequired);
    window.addEventListener('gr:session-locked', onSessionLocked);
    return () => {
      window.removeEventListener('gr:unauthorized', onUnauth);
      window.removeEventListener('gr:terms-required', onTermsRequired);
      window.removeEventListener('gr:session-locked', onSessionLocked);
    };
  }, [refresh]);

  // Keep the unread badge fresh. Re-subscribe only when the signed-in user changes.
  const meId = me?.id;

  const unread = me?.unread;
  const prevUnreadRef = useRef<number | undefined>(undefined);
  useEffect(() => {
    syncAppBadge(unread ?? 0);
    // The last unread item was just read: clear the tray. Only on that drop, not on every
    // launch with nothing unread, so pushes that have no inbox row (trip chat) survive.
    const prev = prevUnreadRef.current;
    prevUnreadRef.current = unread;
    if (unread === 0 && typeof prev === 'number' && prev > 0) closeTrayNotifications({ all: true });
  }, [unread]);

  useEffect(() => {
    const onUnread = (e: Event) => {
      const n = (e as CustomEvent<number>).detail;
      if (typeof n === 'number' && Number.isFinite(n) && n >= 0) {
        setMe((prev) => (prev && prev.unread !== n ? { ...prev, unread: n } : prev));
      }
    };
    const onRefresh = () => {
      void refresh();
    };
    window.addEventListener(UNREAD_EVENT, onUnread);
    window.addEventListener(REFRESH_EVENT, onRefresh);
    return () => {
      window.removeEventListener(UNREAD_EVENT, onUnread);
      window.removeEventListener(REFRESH_EVENT, onRefresh);
    };
  }, [refresh]);

  useEffect(() => {
    if (meId == null && !retryInitialLookup) return;
    let skipped = 0;
    const t = setInterval(() => {
      if (document.visibilityState !== 'visible' || isSessionLocked()) return;
      if (isStreamConnected() && ++skipped < 4) return;
      skipped = 0;
      void refresh();
    }, 30_000);
    const unsub = subscribe((kind) => {
      if (kind.startsWith('unread:')) {
        const nextUnread = Number.parseInt(kind.slice(7), 10);
        if (Number.isFinite(nextUnread) && nextUnread >= 0) {
          setMe((prev) => (prev && prev.unread !== nextUnread ? { ...prev, unread: nextUnread } : prev));
        }
        return;
      }
      if (kind === 'notify' || kind === 'resume' || kind === 'unlocked') {
        if (meId != null || retryInitialLookup) void refresh();
      }
    });
    return () => {
      clearInterval(t);
      unsub();
    };
  }, [meId, refresh, retryInitialLookup]);

  const granted = useMemo(() => new Set(me?.permissions ?? []), [me?.permissions]);
  const can = useCallback((page: PageKey, act: Act = 'view') => granted.has(`${page}.${act}`), [granted]);
  const ctxValue = useMemo(
    () => ({ me, loading, refresh, clearLocalAuth, can }),
    [me, loading, refresh, clearLocalAuth, can],
  );

  return <Ctx.Provider value={ctxValue}>{children}</Ctx.Provider>;
}

export const useAuth = () => useContext(Ctx);
