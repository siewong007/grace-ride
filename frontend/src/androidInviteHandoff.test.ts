import { describe, expect, it } from 'vitest';
import { androidPlayInviteHandoff, iosAppInviteHandoff, nativeInviteHandoff } from './androidInviteHandoff';

const ANDROID =
  'Mozilla/5.0 (Linux; Android 14; sdk_gphone64_arm64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36';
const TOKEN = 'Abcd1234EFGH5678ijkl9012MNOP3456';
const INVITE = `https://graceride.saliminn.my/invite/${TOKEN}`;

describe('androidPlayInviteHandoff', () => {
  it('sends an unused Android invite to the Play app before the browser can accept it', () => {
    expect(androidPlayInviteHandoff(INVITE, ANDROID)).toBe(
      `intent://graceride.saliminn.my/invite/${TOKEN}#Intent;scheme=https;package=com.graceride;S.browser_fallback_url=${encodeURIComponent(`${INVITE}?web=1`)};end`,
    );
  });

  it('stays on the page when the Play app is missing and sends the browser back', () => {
    expect(androidPlayInviteHandoff(`${INVITE}?web=1`, ANDROID)).toBeNull();
  });

  it('stays in the browser on a computer, a local preview, and a non-invite page', () => {
    const mac = 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 Version/17.0 Safari/605.1.15';
    expect(androidPlayInviteHandoff(INVITE, mac)).toBeNull();
    expect(androidPlayInviteHandoff(`http://localhost:5173/invite/${TOKEN}`, ANDROID)).toBeNull();
    expect(androidPlayInviteHandoff('https://graceride.saliminn.my/login', ANDROID)).toBeNull();
  });

  it('stays in a chat app browser that cannot open the Play app', () => {
    const whatsapp = `${ANDROID} WhatsApp/2.24.1.0`;
    expect(androidPlayInviteHandoff(INVITE, whatsapp)).toBeNull();
  });

  it('refuses a token that could rewrite the intent', () => {
    expect(androidPlayInviteHandoff('https://graceride.saliminn.my/invite/abc;package=evil.example', ANDROID)).toBeNull();
    expect(androidPlayInviteHandoff('https://graceride.saliminn.my/invite/short', ANDROID)).toBeNull();
  });
});

const IPHONE =
  'Mozilla/5.0 (iPhone; CPU iPhone OS 17_5 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.5 Mobile/15E148 Safari/604.1';

describe('iosAppInviteHandoff', () => {
  it('tries the iOS app and leaves the https page in place', () => {
    expect(iosAppInviteHandoff(INVITE, IPHONE)).toBe(`graceride://open/invite/${TOKEN}`);
    expect(nativeInviteHandoff(INVITE, IPHONE)).toEqual({
      url: `graceride://open/invite/${TOKEN}`,
      replace: false,
    });
  });

  it('stays on the page when the visitor asked for the website', () => {
    expect(iosAppInviteHandoff(`${INVITE}?web=1`, IPHONE)).toBeNull();
  });

  it('does not treat Android, a Mac, or a chat app as an iPhone', () => {
    expect(iosAppInviteHandoff(INVITE, ANDROID)).toBeNull();
    expect(iosAppInviteHandoff(INVITE, 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) Version/17.0 Safari/605.1.15')).toBeNull();
    expect(iosAppInviteHandoff(INVITE, `${IPHONE} WhatsApp/2.24.1.0`)).toBeNull();
  });

  it('sends Android through the Play app instead', () => {
    const next = nativeInviteHandoff(INVITE, ANDROID);
    expect(next?.replace).toBe(true);
    expect(next?.url.startsWith('intent://')).toBe(true);
  });
});
