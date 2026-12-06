/**
 * Optional native bridge (`window.GraceRideNative`) exposed only when running inside the
 * Android thin shell (`GraceRideWebShell`). All helpers are safe no-ops in standard browsers.
 */
export interface GraceRideNativeBridge {
  getNativeInfo?(): string;
  startLiveLocation?(rideId: number, tripId: number): boolean;
  stopLiveLocation?(notifyServer: boolean): boolean;
  isLiveLocationSharing?(): boolean;
  syncSession?(): boolean;
  notifyLoggedOut?(): boolean;
  notifySessionLocked?(): boolean;
  setLanguage?(lang: string): boolean;
  setThemeMode?(mode: string): boolean;
  openExternalUrl?(url: string): boolean;
  shareText?(title: string, text: string): boolean;
  openQrScanner?(callbackId: string): boolean;
  refreshWidget?(): boolean;
  setFlagSecure?(enabled: boolean): boolean;
}

declare global {
  interface Window {
    GraceRideNative?: GraceRideNativeBridge;
  }
}

function getBridge(): GraceRideNativeBridge | undefined {
  if (typeof window === 'undefined') return undefined;
  return window.GraceRideNative;
}

export function isAndroidShell(): boolean {
  return getBridge() !== undefined;
}

export function syncAndroidSession(): boolean {
  try {
    return Boolean(getBridge()?.syncSession?.());
  } catch {
    return false;
  }
}

export function notifyAndroidLoggedOut(): boolean {
  try {
    return Boolean(getBridge()?.notifyLoggedOut?.());
  } catch {
    return false;
  }
}

export function notifyAndroidSessionLocked(): boolean {
  try {
    return Boolean(getBridge()?.notifySessionLocked?.());
  } catch {
    return false;
  }
}

export function startAndroidLiveLocation(rideId = 0, tripId = 0): boolean {
  try {
    return Boolean(getBridge()?.startLiveLocation?.(rideId, tripId));
  } catch {
    return false;
  }
}

export function stopAndroidLiveLocation(notifyServer = false): boolean {
  try {
    return Boolean(getBridge()?.stopLiveLocation?.(notifyServer));
  } catch {
    return false;
  }
}

export function setAndroidLanguage(lang: 'en' | 'zh'): boolean {
  try {
    return Boolean(getBridge()?.setLanguage?.(lang));
  } catch {
    return false;
  }
}

export function setAndroidThemeMode(mode: 'system' | 'light' | 'dark'): boolean {
  try {
    return Boolean(getBridge()?.setThemeMode?.(mode));
  } catch {
    return false;
  }
}

export function refreshAndroidWidget(): boolean {
  try {
    return Boolean(getBridge()?.refreshWidget?.());
  } catch {
    return false;
  }
}
