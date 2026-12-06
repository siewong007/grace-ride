import { describe, expect, it } from 'vitest';
import {
  extractReceiptRefLocal,
  passwordReasonTranslationKey,
  stripImageMetadataLocal,
  validatePasswordLocal,
} from './member';

describe('WASM member pipeline (password_policy, receipt, media)', () => {
  it('enforces NIST SP 800-63B-4 rules with NFC normalization', async () => {
    const ctx = { email: 'alice.tan@example.org', name: 'Alice Tan', phone: '012-345 6789' };

    const shortRes = await validatePasswordLocal('short pass', ctx);
    expect(shortRes).toEqual({ ok: false, code: 'too_short' });
    if (!shortRes.ok) {
      expect(passwordReasonTranslationKey(shortRes)).toBe('passwordReasonTooShort');
    }

    const breached = await validatePasswordLocal('password1234567', ctx);
    expect(breached).toEqual({ ok: false, code: 'compromised', reason: 'breached' });

    const userInfo = await validatePasswordLocal('hello alice.tan 99', ctx);
    expect(userInfo).toEqual({ ok: false, code: 'compromised', reason: 'user_info' });

    const seq = await validatePasswordLocal('1234567890987654', ctx);
    expect(seq).toEqual({ ok: false, code: 'compromised', reason: 'sequential' });

    // 14 base + 1 combining accent -> NFC combines to 14 chars (< 15)!
    const nfdShort = 'cafee\u{0301}riverwalk';
    expect(await validatePasswordLocal(nfdShort, ctx)).toEqual({ ok: false, code: 'too_short' });

    // Valid passphrase passes cleanly
    expect(await validatePasswordLocal('morning cedar lantern walk', ctx)).toEqual({ ok: true });
  });

  it('extracts DuitNow / FPX reference from receipt bytes and SMS text', async () => {
    const rawPdf = new TextEncoder().encode('%PDF-1.4\n(Reference No: DN20261206123456) Tj');
    const extracted = await extractReceiptRefLocal(rawPdf, 'application/pdf');
    expect(extracted.reference).toBe('DN20261206123456');
    expect(extracted.candidates).toContain('DN20261206123456');
  });

  it('strips JPEG APP1 EXIF segment locally before upload', async () => {
    const jpgWithExif = new Uint8Array([
      0xff, 0xd8,
      0xff, 0xe0, 0x00, 0x04, 0x4a, 0x46,
      0xff, 0xe1, 0x00, 0x06, 0x45, 0x78, 0x69, 0x66,
      0xff, 0xda, 0x00, 0x02, 0x11, 0x22,
      0xff, 0xd9,
    ]);
    const clean = await stripImageMetadataLocal(jpgWithExif);
    expect(Array.from(clean)).toEqual([
      0xff, 0xd8,
      0xff, 0xe0, 0x00, 0x04, 0x4a, 0x46,
      0xff, 0xda, 0x00, 0x02, 0x11, 0x22,
      0xff, 0xd9,
    ]);
  });
});
