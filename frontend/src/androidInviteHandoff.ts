import { isAndroidShell } from './androidBridge';
import { detectInAppBrowser } from './inAppBrowser';

const PLAY_PACKAGE = 'com.graceride';
const PLAY_HOST = 'graceride.saliminn.my';
const INVITE_PATH = /^\/invite\/([A-Za-z0-9]{16,128})$/;

export type NativeInviteHandoff = { url: string; replace: boolean };

/** Production invite token, or null when this page should stay a normal web form. */
function productionInviteToken(href: string, userAgent: string): string | null {
  if (isAndroidShell() || userAgent.includes('GraceRideAndroid/') || detectInAppBrowser(userAgent)) {
    return null;
  }
  let url: URL;
  try {
    url = new URL(href);
  } catch {
    return null;
  }
  if (url.protocol !== 'https:' || url.hostname !== PLAY_HOST || url.port) return null;
  if (url.searchParams.get('web') === '1') return null;
  return INVITE_PATH.exec(url.pathname)?.[1] ?? null;
}

/**
 * Chrome keeps an invite opened from the address bar, so App Links never run
 * and the browser would use the one-time link itself. Send that unused link
 * to the Play app. `?web=1` is the fallback when the app is not installed,
 * and must not redirect again.
 */
export function androidPlayInviteHandoff(href: string, userAgent: string): string | null {
  if (!/Android/i.test(userAgent)) return null;
  const token = productionInviteToken(href, userAgent);
  if (!token) return null;
  const fallback = `https://${PLAY_HOST}/invite/${token}?web=1`;
  return `intent://${PLAY_HOST}/invite/${token}#Intent;scheme=https;package=${PLAY_PACKAGE};S.browser_fallback_url=${encodeURIComponent(fallback)};end`;
}

/**
 * Mail and Safari load the https invite, then try the installed iOS app.
 * The page stays up: a missing app must still be able to register a passkey here.
 * `?web=1` must not try the app again.
 */
export function iosAppInviteHandoff(href: string, userAgent: string): string | null {
  if (/Android/i.test(userAgent) || !/iPhone|iPad|iPod/i.test(userAgent)) return null;
  const token = productionInviteToken(href, userAgent);
  if (!token) return null;
  return `graceride://open/invite/${token}`;
}

/** Android replaces the page with the Play app. iOS tries the app and keeps the form. */
export function nativeInviteHandoff(href: string, userAgent: string): NativeInviteHandoff | null {
  const android = androidPlayInviteHandoff(href, userAgent);
  if (android) return { url: android, replace: true };
  const ios = iosAppInviteHandoff(href, userAgent);
  if (ios) return { url: ios, replace: false };
  return null;
}
