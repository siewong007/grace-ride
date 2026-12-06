import { useCallback } from 'react';
import { useTranslation } from 'react-i18next';

/** Pick the active language, falling back to the other when empty. */
export function usePick() {
  const { i18n } = useTranslation();
  const isZh = i18n.language.startsWith('zh');
  return useCallback((zh: string, en: string) => (isZh ? zh || en : en || zh), [isZh]);
}
