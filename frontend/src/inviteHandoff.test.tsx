import './i18n';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import { MemoryRouter, Route, Routes } from 'react-router-dom';
import Invite from './pages/Invite';
import { ConfirmProvider } from './components/ui';

const handoff = vi.hoisted(() =>
  vi.fn((_href: string, _userAgent: string): { url: string; replace: boolean } | null => null),
);
vi.mock('./androidInviteHandoff', () => ({
  nativeInviteHandoff: (href: string, userAgent: string) => handoff(href, userAgent),
}));

vi.mock('./auth', () => ({
  useAuth: () => ({ me: null, refresh: vi.fn() }),
}));

vi.mock('./api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('./api')>()),
  useApi: () => ({
    data: { kind: 'recovery', email: 'admin@example.com', name: 'Admin' },
    loading: false,
    error: null,
  }),
  post: vi.fn(),
}));

const renderInvite = () =>
  render(
    <ConfirmProvider>
      <MemoryRouter initialEntries={['/invite/Abcd1234EFGH5678ijkl9012MNOP3456']}>
        <Routes>
          <Route path="/invite/:token" element={<Invite />} />
        </Routes>
      </MemoryRouter>
    </ConfirmProvider>,
  );

describe('Invite hands an Android browser to the Play app', () => {
  beforeEach(() => {
    handoff.mockReset();
    handoff.mockReturnValue(null);
    sessionStorage.clear();
  });

  it('leaves the page before the browser can accept the invite', () => {
    const next = 'intent://graceride.saliminn.my/invite/Abcd1234EFGH5678ijkl9012MNOP3456#Intent;end';
    handoff.mockReturnValue({ url: next, replace: true });
    const replaced: string[] = [];
    const assigned: string[] = [];
    vi.stubGlobal('location', {
      ...window.location,
      href: window.location.href,
      replace: (url: string) => replaced.push(url),
      assign: (url: string) => assigned.push(url),
    });
    renderInvite();
    expect(handoff).toHaveBeenCalledWith(window.location.href, navigator.userAgent);
    expect(replaced).toEqual([next]);
    expect(assigned).toEqual([]);
    expect(screen.queryByRole('button', { name: /agree/i })).toBeNull();
    vi.unstubAllGlobals();
  });

  it('tries the iOS app once and still shows the invite form', () => {
    const next = 'graceride://open/invite/Abcd1234EFGH5678ijkl9012MNOP3456';
    handoff.mockReturnValue({ url: next, replace: false });
    const assigned: string[] = [];
    vi.stubGlobal('location', {
      ...window.location,
      href: window.location.href,
      replace: () => {},
      assign: (url: string) => assigned.push(url),
    });
    renderInvite();
    expect(assigned).toEqual([next]);
    expect(screen.getByRole('heading', { name: /recover account/i })).toBeInTheDocument();
    vi.unstubAllGlobals();
  });

  it('shows the invite when this browser should keep it', () => {
    renderInvite();
    expect(screen.getByRole('heading', { name: /recover account/i })).toBeInTheDocument();
  });
});
