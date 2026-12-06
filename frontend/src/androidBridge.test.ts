import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  isAndroidShell,
  notifyAndroidLoggedOut,
  notifyAndroidSessionLocked,
  refreshAndroidWidget,
  setAndroidLanguage,
  setAndroidThemeMode,
  startAndroidLiveLocation,
  stopAndroidLiveLocation,
  syncAndroidSession,
} from './androidBridge';

describe('androidBridge', () => {
  afterEach(() => {
    delete window.GraceRideNative;
  });

  it('acts as a safe no-op when running outside the Android shell', () => {
    expect(isAndroidShell()).toBe(false);
    expect(syncAndroidSession()).toBe(false);
    expect(notifyAndroidLoggedOut()).toBe(false);
    expect(notifyAndroidSessionLocked()).toBe(false);
    expect(startAndroidLiveLocation(12, 0)).toBe(false);
    expect(stopAndroidLiveLocation(false)).toBe(false);
    expect(setAndroidLanguage('zh')).toBe(false);
    expect(setAndroidThemeMode('dark')).toBe(false);
    expect(refreshAndroidWidget()).toBe(false);
  });

  it('forwards calls to window.GraceRideNative when present', () => {
    const syncSession = vi.fn(() => true);
    const notifyLoggedOut = vi.fn(() => true);
    const notifySessionLocked = vi.fn(() => true);
    const startLiveLocation = vi.fn(() => true);
    const stopLiveLocation = vi.fn(() => true);
    const setLanguage = vi.fn(() => true);
    const setThemeMode = vi.fn(() => true);
    const refreshWidget = vi.fn(() => true);

    window.GraceRideNative = {
      syncSession,
      notifyLoggedOut,
      notifySessionLocked,
      startLiveLocation,
      stopLiveLocation,
      setLanguage,
      setThemeMode,
      refreshWidget,
    };

    expect(isAndroidShell()).toBe(true);
    expect(syncAndroidSession()).toBe(true);
    expect(notifyAndroidLoggedOut()).toBe(true);
    expect(notifyAndroidSessionLocked()).toBe(true);
    expect(startAndroidLiveLocation(42, 7)).toBe(true);
    expect(stopAndroidLiveLocation(true)).toBe(true);
    expect(setAndroidLanguage('en')).toBe(true);
    expect(setAndroidThemeMode('light')).toBe(true);
    expect(refreshAndroidWidget()).toBe(true);

    expect(startLiveLocation).toHaveBeenCalledWith(42, 7);
    expect(stopLiveLocation).toHaveBeenCalledWith(true);
    expect(setLanguage).toHaveBeenCalledWith('en');
    expect(setThemeMode).toHaveBeenCalledWith('light');
  });
});
