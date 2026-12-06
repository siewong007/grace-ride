import { useEffect, useState } from 'react';
import type { PasswordReasonKey } from './member';

/**
 * Debounced (250 ms) client-side NIST SP 800-63B password policy hint backed by
 * `graceride-wasm-member`. Only loads the WASM chunk once at least 15 Unicode scalar
 * values are entered.
 */
export function usePasswordPolicyHint(
  password: string,
  context: { email?: string; name?: string; phone?: string } = {},
): PasswordReasonKey | null {
  const [hint, setHint] = useState<PasswordReasonKey | null>(null);
  const { email = '', name = '', phone = '' } = context;

  useEffect(() => {
    if (Array.from(password).length < 15) {
      setHint(null);
      return;
    }
    let cancelled = false;
    const timer = window.setTimeout(() => {
      void import('./member')
        .then(async ({ passwordReasonTranslationKey, validatePasswordLocal }) => {
          const verdict = await validatePasswordLocal(password, { email, name, phone });
          if (cancelled) return;
          setHint(verdict.ok ? null : passwordReasonTranslationKey(verdict));
        })
        .catch(() => {
          if (!cancelled) setHint(null);
        });
    }, 250);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [password, email, name, phone]);

  return hint;
}
