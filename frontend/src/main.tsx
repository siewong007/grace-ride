import React from 'react';
import ReactDOM from 'react-dom/client';
import { BrowserRouter } from 'react-router-dom';
import App from './App';
import { AuthProvider, prefetchInitialMe } from './auth';
import { CodesProvider } from './codes';
import { SeasonalThemeProvider } from './components/SeasonalTheme';
import { ConfirmProvider, ToastProvider } from './components/ui';
import { ErrorBoundary, OfflineBanner, SkipLink, UpdateBanner } from './components/AppChrome';
import { startUpdateWatch } from './appUpdate';
import { hideSplash } from './splash';
import { initI18n } from './i18n';
import './prefs';
import './pwaInstall';
// Jost for the Grace Ride wordmark (Light "Ride", Medium splash captions, Bold "Grace").
// Self-hosted: the server CSP only allows fonts from 'self'.
import '@fontsource/jost/latin-300.css';
import '@fontsource/jost/latin-500.css';
import '@fontsource/jost/latin-700.css';
import './styles.css';

// Sentry: opt-in error monitoring. Set VITE_SENTRY_DSN in the production environment.
// Dynamically imported only when configured so zero-DSN builds stay lean.
// Never send personal data (names, phone numbers, addresses) in Sentry events.
function scrubSentryUrl(raw: string): string {
  return raw
    .replace(/(\/(?:visit|care|invite)\/)[^/?#]+/g, '$1[REDACTED]')
    .replace(/[?#].*$/, '');
}

if (import.meta.env.VITE_SENTRY_DSN) {
  void import('@sentry/react').then((Sentry) => {
    Sentry.init({
      dsn: import.meta.env.VITE_SENTRY_DSN,
      environment: import.meta.env.MODE,
      tracesSampleRate: 0.0, // Errors only; performance tracing is off.
      beforeSend(event) {
        if (event.user) {
          delete event.user.id;
          delete event.user.email;
          delete event.user.username;
          delete event.user.ip_address;
        }
        if (event.request) {
          if (typeof event.request.url === 'string') {
            event.request.url = scrubSentryUrl(event.request.url);
          }
          delete event.request.query_string;
          delete event.request.data;
          if (event.request.headers) {
            delete event.request.headers.cookie;
            delete event.request.headers.Cookie;
            delete event.request.headers.authorization;
            delete event.request.headers.Authorization;
          }
        }
        if (Array.isArray(event.breadcrumbs)) {
          event.breadcrumbs = event.breadcrumbs.map((bc) => ({
            ...bc,
            data: bc.data
              ? Object.fromEntries(
                  Object.entries(bc.data).filter(
                    ([k]) => k !== 'url' && k !== 'to' && k !== 'from',
                  ),
                )
              : bc.data,
          }));
        }
        return event;
      },
    });
  });
}

// App normally hides the boot splash once auth resolves; never leave it covering a stuck or crashed load.
window.setTimeout(() => hideSplash(true), 10_000);

if (typeof window !== 'undefined') {
  const preloadKey = 'gr-preload-reload';
  window.addEventListener('vite:preloadError', (event) => {
    try {
      if (!sessionStorage.getItem(preloadKey)) {
        sessionStorage.setItem(preloadKey, '1');
        event.preventDefault();
        window.location.reload();
      }
    } catch {
      /* storage blocked */
    }
  });
  window.setTimeout(() => {
    try {
      sessionStorage.removeItem(preloadKey);
    } catch {
      /* storage blocked */
    }
  }, 15_000);
}

if (typeof window !== 'undefined' && import.meta.env.PROD) {
  window.addEventListener('load', () => {
    startUpdateWatch();
    // Ask the browser not to evict today's offline ride snapshot and queued trip actions
    // under storage pressure (granted silently for installed PWAs / engaged sites).
    void navigator.storage?.persist?.().catch(() => false);
  });
}

prefetchInitialMe();

void initI18n().then(() => {
  ReactDOM.createRoot(document.getElementById('root')!).render(
    <React.StrictMode>
      <ErrorBoundary>
        <BrowserRouter>
          <SkipLink />
          <OfflineBanner />
          <UpdateBanner />
          <SeasonalThemeProvider>
            <AuthProvider>
              <CodesProvider>
                <ToastProvider>
                  <ConfirmProvider>
                    <App />
                  </ConfirmProvider>
                </ToastProvider>
              </CodesProvider>
            </AuthProvider>
          </SeasonalThemeProvider>
        </BrowserRouter>
      </ErrorBoundary>
    </React.StrictMode>,
  );
});
