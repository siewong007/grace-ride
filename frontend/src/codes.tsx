import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from 'react';
import { api } from './api';
import { useAuth } from './auth';

export interface PublicCodeItem {
  code: string;
  label_en: string;
  label_zh: string;
  label_ms?: string;
  description_en?: string;
  description_zh?: string;
  icon?: string;
  color_token?: string;
  sort_order: number;
  is_default: boolean;
}

export interface PublicCodesPayload {
  version: number;
  etag: string;
  groups: { group_key: string; name_en: string; name_zh: string; name_ms?: string }[];
  items: Record<string, PublicCodeItem[]>;
}

export interface PublicFeaturesPayload {
  flags: Record<string, boolean>;
}

interface CodesContextValue {
  codes: PublicCodesPayload | null;
  features: Record<string, boolean>;
  loading: boolean;
  reload: () => Promise<void>;
  activeItems: (groupKey: string) => PublicCodeItem[];
  isFeatureEnabled: (flagKey: string, defaultValue?: boolean) => boolean;
}

const CodesCtx = createContext<CodesContextValue>({
  codes: null,
  features: {},
  loading: false,
  reload: async () => {},
  activeItems: () => [],
  isFeatureEnabled: (_flagKey, defaultValue = true) => defaultValue,
});

let cachedEtag = '';
let cachedCodes: PublicCodesPayload | null = null;

export function CodesProvider({ children }: { children: ReactNode }) {
  const { me, loading: authLoading } = useAuth();
  const [codes, setCodes] = useState<PublicCodesPayload | null>(cachedCodes);
  const [features, setFeatures] = useState<Record<string, boolean>>({});
  const [loading, setLoading] = useState(false);

  const reload = useCallback(async () => {
    setLoading(true);
    try {
      const headers: Record<string, string> = {};
      if (cachedEtag) {
        headers['If-None-Match'] = `"${cachedEtag}"`;
      }
      const codesPromise = fetch('/api/codes', {
        credentials: 'same-origin',
        headers,
      })
        .then(async (res) => {
          if (res.status === 304 && cachedCodes) {
            return cachedCodes;
          }
          if (!res.ok) return cachedCodes;
          const payload = (await res.json()) as PublicCodesPayload;
          cachedCodes = payload;
          cachedEtag = payload.etag || '';
          return payload;
        })
        .catch(() => cachedCodes);

      const featuresPromise = api<PublicFeaturesPayload>('/features').catch(() => null);
      const [nextCodes, nextFeatures] = await Promise.all([codesPromise, featuresPromise]);
      if (nextCodes) {
        setCodes((prev) =>
          prev && prev.version === nextCodes.version && prev.etag === nextCodes.etag ? prev : nextCodes,
        );
      }
      if (nextFeatures?.flags) {
        const nextFlags = nextFeatures.flags;
        setFeatures((prev) => {
          const prevKeys = Object.keys(prev);
          const nextKeys = Object.keys(nextFlags);
          if (
            prevKeys.length === nextKeys.length &&
            nextKeys.every((k) => prev[k] === nextFlags[k])
          ) {
            return prev;
          }
          return nextFlags;
        });
      }
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    if (authLoading) return;
    void reload();
  }, [reload, authLoading, me?.id]);

  useEffect(() => {
    const onCodesChanged = () => {
      void reload();
    };
    window.addEventListener('gr:codes', onCodesChanged);
    return () => window.removeEventListener('gr:codes', onCodesChanged);
  }, [reload]);

  const value = useMemo<CodesContextValue>(
    () => ({
      codes,
      features,
      loading,
      reload,
      activeItems: (groupKey: string) => codes?.items?.[groupKey] ?? [],
      isFeatureEnabled: (flagKey: string, defaultValue = true) =>
        Object.prototype.hasOwnProperty.call(features, flagKey)
          ? Boolean(features[flagKey])
          : defaultValue,
    }),
    [codes, features, loading, reload],
  );

  return <CodesCtx.Provider value={value}>{children}</CodesCtx.Provider>;
}

export const useCodes = () => useContext(CodesCtx);

export function useFeatures() {
  const { features, isFeatureEnabled, reload, loading } = useContext(CodesCtx);
  return { features, isEnabled: isFeatureEnabled, reload, loading };
}
