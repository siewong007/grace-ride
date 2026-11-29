import { afterEach, describe, expect, it, vi } from 'vitest';
import { postOrQueue } from './offlineQueue';
import { loadTodayRidesSnapshot, saveTodayRidesSnapshot } from './offlineSnapshot';
import type { Ride } from './components/RideCard';

afterEach(() => {
  vi.restoreAllMocks();
  localStorage.clear();
  Object.defineProperty(navigator, 'onLine', { configurable: true, value: true });
});

describe('offline ride regression fixes', () => {
  it('does not acknowledge an offline action when local storage rejects the write', async () => {
    Object.defineProperty(navigator, 'onLine', { configurable: true, value: false });
    vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => {
      throw new DOMException('quota exceeded', 'QuotaExceededError');
    });

    await expect(postOrQueue({
      userId: 7,
      rideId: 12,
      path: '/rides/12/readiness',
      body: { status: 'ready' },
      label: 'Ready',
    })).rejects.toThrow('could not be saved');
  });

  it("drops a cached ride when its refreshed pickup moves off today's date", () => {
    const today = new Date();
    const date = (d: Date) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
    const ride = (pickup_at: string) => ({
      id: 12,
      status: 'confirmed',
      pickup_at: `${pickup_at}T09:00:00`,
      viewer: { is_passenger: true, is_driver: false, is_staff: false },
    }) as Ride;
    saveTodayRidesSnapshot(7, [ride(date(today))]);
    expect(loadTodayRidesSnapshot(7)?.rides).toHaveLength(1);

    today.setDate(today.getDate() + 1);
    saveTodayRidesSnapshot(7, [ride(date(today))]);
    expect(loadTodayRidesSnapshot(7)).toBeNull();
  });
});
