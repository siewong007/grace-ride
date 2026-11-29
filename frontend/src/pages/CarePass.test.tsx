import { act, fireEvent, render, screen } from '@testing-library/react';
import { MemoryRouter, Link, Route, Routes } from 'react-router-dom';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import i18n from '../i18n';
import CarePass from './CarePass';

vi.mock('../components/AppChrome', () => ({ PublicDisplayBar: () => null }));
vi.mock('../components/LiveMap', () => ({ default: () => <div>Driver map</div> }));

const ride = {
  label: 'Care pass',
  rider_name: 'Test Rider',
  status: 'in_progress',
  pickup_at: '2026-11-29T10:00:00',
  area: { id: 1, name: 'Test Zone' },
  destination: 'Test Venue',
  readiness_status: 'unconfirmed',
  delay_minutes: 0,
  arrived_at_gate_at: null,
  picked_up_at: null,
  driver: { name: 'Test Driver', vehicle: { model: 'Test Car', plate: 'ABC123' } },
  location: { sharing: true, lat: 1, lng: 2 },
};
function json(body: unknown, status = 200) {
  return Promise.resolve(new Response(JSON.stringify(body), { status }));
}
function renderCarePass() {
  render(
    <MemoryRouter initialEntries={['/care/first']}>
      <Link to="/care/second">Open another link</Link>
      <Routes><Route path="/care/:token" element={<CarePass />} /></Routes>
    </MemoryRouter>,
  );
}

beforeAll(async () => { await i18n.changeLanguage('en'); });
afterEach(() => { vi.unstubAllGlobals(); });

describe('CarePass reconnecting', () => {
  it('shows only the last confirmed status after a temporary error then recovers when the connection returns', async () => {
    const fetch = vi.fn()
      .mockImplementationOnce(() => json(ride))
      .mockImplementationOnce(() => json({ error: 'Unavailable' }, 503))
      .mockImplementationOnce(() => json({ ...ride, status: 'completed', driver: null, location: { sharing: false } }));
    vi.stubGlobal('fetch', fetch);
    renderCarePass();

    expect(await screen.findByText('Test Driver')).toBeInTheDocument();
    act(() => window.dispatchEvent(new Event('gr:refresh')));
    expect(await screen.findByRole('heading', { name: 'Reconnecting…' })).toBeInTheDocument();
    expect(screen.getByText('Last known status')).toBeInTheDocument();
    expect(screen.getByText('In progress')).toBeInTheDocument();
    expect(screen.queryByText('Test Driver')).not.toBeInTheDocument();
    expect(screen.queryByText('Driver map')).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Test Rider is ready' })).not.toBeInTheDocument();

    act(() => window.dispatchEvent(new Event('online')));
    expect(await screen.findByText('Arrived safely at Test Venue')).toBeInTheDocument();
    expect(screen.queryByText('Last known status')).not.toBeInTheDocument();
    expect(fetch).toHaveBeenCalledTimes(3);
  });

  it('offers a manual retry on the first network failure without implying the link is closed', async () => {
    vi.stubGlobal('fetch', vi.fn()
      .mockRejectedValueOnce(new TypeError('Failed to fetch'))
      .mockImplementationOnce(() => json(ride)));
    renderCarePass();

    const retry = await screen.findByRole('button', { name: 'Try now' });
    expect(screen.queryByText('Last known status')).not.toBeInTheDocument();
    expect(screen.queryByRole('heading', { name: 'Safe-arrival link closed' })).not.toBeInTheDocument();
    fireEvent.click(retry);
    expect(await screen.findByText('Test Driver')).toBeInTheDocument();
  });

  it('does not show a previous token’s status or reveal cached data from a closed link', async () => {
    const fetch = vi.fn()
      .mockImplementationOnce(() => json(ride))
      .mockImplementationOnce(() => json({ error: 'Unavailable' }, 503))
      .mockImplementationOnce(() => json({ ...ride, rider_name: 'Second Rider', driver: null }))
      .mockImplementationOnce(() => json({ error: 'Revoked' }, 404))
      .mockImplementationOnce(() => json({ error: 'Unavailable' }, 503));
    vi.stubGlobal('fetch', fetch);
    renderCarePass();

    expect(await screen.findByText('Test Driver')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('link', { name: 'Open another link' }));
    expect(await screen.findByRole('heading', { name: 'Reconnecting…' })).toBeInTheDocument();
    expect(screen.queryByText('Last known status')).not.toBeInTheDocument();
    expect(screen.queryByText('Test Driver')).not.toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: 'Try now' }));
    expect(await screen.findByRole('heading', { name: 'Second Rider’s ride status' })).toBeInTheDocument();
    act(() => window.dispatchEvent(new Event('gr:refresh')));
    expect(await screen.findByRole('heading', { name: 'Safe-arrival link closed' })).toBeInTheDocument();
    expect(screen.queryByText('Last known status')).not.toBeInTheDocument();
    act(() => window.dispatchEvent(new Event('gr:refresh')));
    expect(await screen.findByRole('heading', { name: 'Reconnecting…' })).toBeInTheDocument();
    expect(screen.queryByText('Last known status')).not.toBeInTheDocument();
  });
});
