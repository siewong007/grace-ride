import { detectInAppBrowser } from './inAppBrowser';

const PLAY_PACKAGE = 'com.graceride';
const PLAY_HOST = 'graceride.saliminn.my';
const INVITE_PATH = /^\/invite\/([A-Za-z0-9]{16,128})$/;

/**
 * Chrome keeps an invite opened from the address bar, so App Links never run
 * and the browser would use the one-time link itself. Send that unused link
 * to the Play app. `?web=1` is the fallback when the app is not installed,
 * and must not redirect again.
 */
export function androidPlayInviteHandoff(href: string, userAgent: string): string | null {
  if (!/Android/i.test(userAgent) || detectInAppBrowser(userAgent)) return null;
  let url: URL;
  try {
    url = new URL(href);
  } catch {
    return null;
  }
  if (url.protocol !== 'https:' || url.hostname !== PLAY_HOST || url.port) return null;
  if (url.searchParams.get('web') === '1') return null;
  const token = INVITE_PATH.exec(url.pathname)?.[1];
  if (!token) return null;
  const fallback = `https://${PLAY_HOST}/invite/${token}?web=1`;
  return `intent://${PLAY_HOST}/invite/${token}#Intent;scheme=https;package=${PLAY_PACKAGE};S.browser_fallback_url=${encodeURIComponent(fallback)};end`;
}
