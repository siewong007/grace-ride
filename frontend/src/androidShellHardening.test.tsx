import { describe, expect, it, vi, beforeEach, afterEach } from 'vitest';
import { render, waitFor } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import { nativeInviteHandoff } from './androidInviteHandoff';
import { AutoLockProvider } from './components/AutoLock';
import * as apiMod from './api';
import * as authMod from './auth';

vi.mock('./auth', () => ({
  useAuth: vi.fn(),
}));

describe('Android shell hardening', () => {
  const origBridge = window.GraceRideNative;

  beforeEach(() => {
    vi.clearAllMocks();
    localStorage.clear();
  });

  afterEach(() => {
    if (origBridge === undefined) {
      delete (window as unknown as { GraceRideNative?: unknown }).GraceRideNative;
    } else {
      window.GraceRideNative = origBridge;
    }
    vi.restoreAllMocks();
  });

  it('never triggers native invite handoff inside GraceRideAndroid WebView UA', () => {
    const res = nativeInviteHandoff(
      'https://graceride.saliminn.my/invite/ValidToken1234567890',
      'Mozilla/5.0 (Linux; Android 15) AppleWebKit/537.36 GraceRideAndroid/1.2.0',
    );
    expect(res).toBeNull();
  });

  it('clears stale gr_locked_user and skips lock overlay inside Android shell', async () => {
    localStorage.setItem('gr_locked_user', '42');
    localStorage.setItem('gr_last_active', String(Date.now() - 3_600_000));
    window.GraceRideNative = {
      getNativeInfo: () => '{}',
      startLiveLocation: () => true,
      stopLiveLocation: () => true,
      isLiveLocationSharing: () => false,
      syncSession: vi.fn(() => true),
      notifyLoggedOut: vi.fn(() => true),
      notifySessionLocked: vi.fn(() => true),
      setLanguage: () => true,
      setThemeMode: () => true,
      openExternalUrl: () => true,
      shareText: () => true,
      openQrScanner: () => true,
      refreshWidget: () => true,
      setFlagSecure: () => true,
    };
    (authMod.useAuth as unknown as ReturnType<typeof vi.fn>).mockReturnValue({
      me: {
        id: 42,
        name: 'Member',
        locked: false,
        passkey_count: 1,
        totp_enabled: false,
        dev_mode: false,
      },
      refresh: vi.fn(),
      clearLocalAuth: vi.fn(),
    });

    const { queryByRole, getByText } = render(
      <MemoryRouter>
        <AutoLockProvider>
          <div>AppContentReady</div>
        </AutoLockProvider>
      </MemoryRouter>,
    );

    expect(getByText('AppContentReady')).toBeInTheDocument();
    expect(queryByRole('dialog')).not.toBeInTheDocument();
    await waitFor(() => {
      expect(localStorage.getItem('gr_locked_user')).toBeNull();
    });
  });

  it('syncs Android cookie bridge after successful non-GET /auth/ responses', async () => {
    const syncSpy = vi.fn(() => true);
    window.GraceRideNative = {
      getNativeInfo: () => '{}',
      startLiveLocation: () => true,
      stopLiveLocation: () => true,
      isLiveLocationSharing: () => false,
      syncSession: syncSpy,
      notifyLoggedOut: vi.fn(() => true),
      notifySessionLocked: vi.fn(() => true),
      setLanguage: () => true,
      setThemeMode: () => true,
      openExternalUrl: () => true,
      shareText: () => true,
      openQrScanner: () => true,
      refreshWidget: () => true,
      setFlagSecure: () => true,
    };
    const fetchSpy = vi
      .spyOn(globalThis, 'fetch')
      .mockResolvedValue(new Response(JSON.stringify({ ok: true }), { status: 200 }));

    await apiMod.post('/auth/login/finish', { id: 'abc' });
    expect(fetchSpy).toHaveBeenCalledTimes(1);
    expect(syncSpy).toHaveBeenCalledTimes(1);
  });
});
