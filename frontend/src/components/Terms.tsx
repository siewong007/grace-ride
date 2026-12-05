import { useState } from 'react';
import { Link, useNavigate } from 'react-router-dom';
import { ArrowLeft } from 'lucide-react';
import { post } from '../api';
import { useAuth } from '../auth';
import { signOutClient } from '../pushNotifications';
import { SwipeBackGesture, useSmartBack } from './BackNavigation';
import { Globe } from 'lucide-react';
import { Button, ErrorBox, useAction } from './ui';
import { useTranslation } from 'react-i18next';
import ms from '../locales/terms.ms';
import i18n, { setLanguage, SupportedLanguage } from '../i18n';

export const TERMS_SECTIONS = [
  'service', 'who', 'controller', 'info', 'sensitive', 'purpose', 'location', 'see', 'third',
  'external', 'security', 'retention', 'rights', 'drivers', 'conduct', 'ownership', 'changes', 'accept',
] as const;

/**
 * The terms and privacy notice. `heading` is h1 on a page of its own, lower when shown
 * inside another step. The notice is rendered in the app language (Chinese/English).
 * A Globe icon in the header switches and saves the language, like on the login screen.
 */
export function TermsText({ heading: Heading = 'h2' }: { heading?: 'h1' | 'h2' | 'h3' }) {
  const { t: tUi } = useTranslation('terms');
  const { t: tC } = useTranslation('chrome');
  const appLang: SupportedLanguage = i18n.language?.startsWith('zh') ? 'zh' : 'en';
  // Malay is only a reading language for this notice (PDPA s.7(3)); the app stays zh/en.
  const [malay, setMalay] = useState(false);
  const t = (key: keyof typeof ms) => (malay ? ms[key] : tUi(key));
  const options: { value: SupportedLanguage | 'ms'; label: string }[] = [
    { value: 'zh', label: tC('zh') },
    { value: 'en', label: tC('en') },
    { value: 'ms', label: 'Bahasa Malaysia' },
  ];
  const active = malay ? 'ms' : appLang;
  const choose = (v: SupportedLanguage | 'ms') => {
    setMalay(v === 'ms');
    if (v !== 'ms') setLanguage(v);
  };

  return (
    <div className="terms-measure stack" lang={malay ? 'ms' : appLang}>
      <div className="row between">
        <div>
          <Heading className="terms-title">{t('title')}</Heading>
          <p className="muted small">{t('updated')}</p>
        </div>
        <div className="row nowrap lang-toggle" role="group" aria-label={tC('switchLang')}>
          <Globe size={16} aria-hidden="true" />
          {options.map((o) => (
            <button
              key={o.value}
              type="button"
              className="btn sm ghost"
              aria-pressed={active === o.value}
              lang={o.value === 'ms' ? 'ms' : undefined}
              onClick={() => choose(o.value)}
            >
              {o.label}
            </button>
          ))}
        </div>
      </div>
      <p className="terms-intro">{t('intro')}</p>
      {TERMS_SECTIONS.map((key) => (
        <section key={key} className="stack-sm">
          <h3>{t(`${key}Title`)}</h3>
          <p className="muted">{t(`${key}Body`)}</p>
        </section>
      ))}
      <p className="small">
        <Link to="/licences">{t('licences')}</Link>
      </p>
    </div>
  );
}

export function TermsOptIn({ checked, onChange }: { checked: boolean; onChange: (v: boolean) => void }) {
  const { t } = useTranslation('terms');
  return (
    <label className={`check ${checked ? 'on' : ''}`}>
      <input type="checkbox" checked={checked} onChange={(e) => onChange(e.target.checked)} />
      {t('optIn')}
    </label>
  );
}

/** Blocks the app after sign-in until the person opts in. */
export function TermsGate() {
  const { t } = useTranslation('terms');
  const { refresh, clearLocalAuth } = useAuth();
  const nav = useNavigate();
  const [checked, setChecked] = useState(false);
  const { busy, error, run } = useAction();

  return (
    <div className="terms-gate-page">
      <div className="terms-gate-container terms-measure stack">
        <TermsText heading="h1" />
        <ErrorBox error={error} />
      </div>

      {/* Sticky accept bar at the bottom */}
      <div className="terms-sticky-bar">
        <div className="terms-sticky-inner terms-measure row between">
          <TermsOptIn checked={checked} onChange={setChecked} />
          <div className="row">
            <Button
              variant="ghost"
              disabled={busy}
              onClick={() => run(async () => { await signOutClient(); clearLocalAuth?.(); nav('/login'); })}
            >
              {t('logout')}
            </Button>
            <Button
              variant="primary"
              disabled={busy || !checked}
              loading={busy}
              onClick={() => run(async () => { await post('/auth/terms', { accepted: true }); await refresh(); })}
            >
              {t('agree')}
            </Button>
          </div>
        </div>
      </div>
    </div>
  );
}

export default function TermsPage() {
  const { t } = useTranslation('terms');
  const { t: tc } = useTranslation();
  const auth = useAuth();
  const me = auth?.me ?? null;
  const smartBack = useSmartBack(me ? '/' : '/login', { isAuthenticated: Boolean(me) });
  const backLabel = me ? tc('back') : t('back');
  return (
    <div className="auth-page">
      <div className="card auth-card terms-measure stack">
        <div>
          <Link to={smartBack.href} onClick={smartBack.onClick} className="icon-btn topbar-back" aria-label={backLabel}>
            <ArrowLeft size={22} />
          </Link>
        </div>
        <TermsText heading="h1" />
        <div>
          <Button variant="secondary" to={smartBack.href} onClick={smartBack.onClick}>{backLabel}</Button>
        </div>
      </div>
      <SwipeBackGesture enabled onBack={smartBack.goBack} />
    </div>
  );
}
