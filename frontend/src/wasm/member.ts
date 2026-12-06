import initMemberWasm, {
  extract_receipt_refs_lines,
  initSync,
  strip_image_metadata_bytes,
  validate_password_code,
} from './pkg/member/graceride_wasm_member.js';
import { createWasmLoader } from './loader';

const memberLoader = createWasmLoader(
  () => new URL('./pkg/member/graceride_wasm_member_bg.wasm', import.meta.url).href,
  './pkg/member/graceride_wasm_member_bg.wasm',
  initMemberWasm,
  initSync,
  {
    extract_receipt_refs_lines,
    strip_image_metadata_bytes,
    validate_password_code,
  },
);

export function ensureMemberWasm() {
  return memberLoader.ensure();
}

export type PasswordCompromiseReason =
  | 'breached'
  | 'repeated'
  | 'sequential'
  | 'context'
  | 'user_info';

export type PasswordValidationResult =
  | { ok: true }
  | { ok: false; code: 'too_short' | 'too_long' }
  | { ok: false; code: 'compromised'; reason: PasswordCompromiseReason };

export async function validatePasswordLocal(
  rawPassword: string,
  context: { email?: string; name?: string; phone?: string } = {},
): Promise<PasswordValidationResult> {
  const mod = await ensureMemberWasm();
  const verdict = mod.validate_password_code(
    rawPassword.normalize('NFC'),
    (context.email ?? '').normalize('NFC'),
    (context.name ?? '').normalize('NFC'),
    (context.phone ?? '').normalize('NFC'),
  );
  if (verdict === 'ok') return { ok: true };
  if (verdict === 'too_short' || verdict === 'too_long') return { ok: false, code: verdict };
  return {
    ok: false,
    code: 'compromised',
    reason: verdict as PasswordCompromiseReason,
  };
}

export type PasswordReasonKey =
  | 'passwordReasonTooShort'
  | 'passwordReasonTooLong'
  | 'passwordReasonBreached'
  | 'passwordReasonRepeated'
  | 'passwordReasonSequential'
  | 'passwordReasonContext'
  | 'passwordReasonUserInfo';

export function passwordReasonTranslationKey(
  res: Exclude<PasswordValidationResult, { ok: true }>,
): PasswordReasonKey {
  if (res.code !== 'compromised') {
    return res.code === 'too_short' ? 'passwordReasonTooShort' : 'passwordReasonTooLong';
  }
  switch (res.reason) {
    case 'repeated':
      return 'passwordReasonRepeated';
    case 'sequential':
      return 'passwordReasonSequential';
    case 'context':
      return 'passwordReasonContext';
    case 'user_info':
      return 'passwordReasonUserInfo';
    case 'breached':
    default:
      return 'passwordReasonBreached';
  }
}

export async function extractReceiptRefLocal(
  bytes: Uint8Array,
  _mime: string,
  _amountCents?: number,
  description?: string,
): Promise<{ reference: string | null; candidates: string[] }> {
  const mod = await ensureMemberWasm();
  const raw = mod.extract_receipt_refs_lines(bytes, description);
  const candidates = raw ? raw.split('\n').filter(Boolean) : [];
  return {
    reference: candidates[0] ?? null,
    candidates,
  };
}

/**
 * Strips EXIF/XMP/IPTC/ancillary metadata from JPEG/PNG/WebP bytes before upload.
 * Non-JPEG/PNG/WebP files (e.g. PDF/GIF) are returned unchanged.
 */
export async function stripImageMetadataLocal(bytes: Uint8Array): Promise<Uint8Array> {
  const mod = await ensureMemberWasm();
  return mod.strip_image_metadata_bytes(bytes);
}
