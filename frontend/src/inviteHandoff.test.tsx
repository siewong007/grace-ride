import './i18n';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import { MemoryRouter, Route, Routes } from 'react-router-dom';
import Invite from './pages/Invite';
import { ConfirmProvider } from './components/ui';

const handoff = vi.hoisted(() =>
  vi.fn((_href: string, _userAgent: string): string | null => null),
);
vi.mock('./androidInviteHandoff', () => ({
  androidPlayInviteHandoff: (href: string, userAgent: string) => handoff(href, userAgent),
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
  });

  it('leaves the page before the browser can accept the invite', () => {
    const next = 'intent://graceride.saliminn.my/invite/Abcd1234EFGH5678ijkl9012MNOP3456#Intent;end';
    handoff.mockReturnValue(next);
    const opened: string[] = [];
    vi.stubGlobal('location', { ...window.location, href: window.location.href, replace: (url: string) => opened.push(url) });
    renderInvite();
    expect(handoff).toHaveBeenCalledWith(window.location.href, navigator.userAgent);
    expect(opened).toEqual([next]);
    expect(screen.queryByRole('button', { name: /agree/i })).toBeNull();
    vi.unstubAllGlobals();
  });

  it('shows the invite when this browser should keep it', () => {
    renderInvite();
    expect(screen.getByRole('heading', { name: /recover account/i })).toBeInTheDocument();
  });
});
