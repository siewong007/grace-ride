import { beforeEach, describe, expect, it, vi } from 'vitest';
import fc from 'fast-check';
import { ApiError, post } from '../api';
import {
  clearOfflineQueue,
  enqueueOfflineAction,
  flushOfflineQueue,
  getOfflineQueue,
} from '../offlineQueue';
import {
  clearOfflineSnapshots,
  loadTodayRidesSnapshot,
  saveTodayRidesSnapshot,
} from '../offlineSnapshot';

vi.mock('../api', async () => {
  const actual = await vi.importActual<typeof import('../api')>('../api');
  return {
    ...actual,
    post: vi.fn(),
  };
});

interface ModelState {
  activeUser: number;
  online: boolean;
  // Map of `${userId}|${rideId}|${path}` -> { userId, rideId, path, label }
  entries: Map<string, { userId: number; rideId: number; path: string; label: string }>;
  nextPostMode: 'ok' | 'network' | 'conflict409' | 'auth401';
}

const keyOf = (userId: number, rideId: number, path: string) => `${userId}|${rideId}|${path}`;

class EnqueueCmd implements fc.Command<ModelState, Record<string, never>> {
  constructor(
    readonly userId: number,
    readonly rideId: number,
    readonly path: string,
    readonly label: string,
  ) {}
  check = () => true;
  run(m: ModelState) {
    const res = enqueueOfflineAction({
      userId: this.userId,
      rideId: this.rideId,
      path: this.path,
      label: this.label,
    });
    expect(res).not.toBeNull();
    m.entries.set(keyOf(this.userId, this.rideId, this.path), {
      userId: this.userId,
      rideId: this.rideId,
      path: this.path,
      label: this.label,
    });
    // Cross-check uniqueness of `(userId, rideId, path)` in localStorage:
    const stored = getOfflineQueue(this.userId).filter(
      (i) => i.rideId === this.rideId && i.path === this.path,
    );
    expect(stored).toHaveLength(1);
    expect(stored[0].label).toBe(this.label);
  }
  toString = () => `Enqueue(${this.userId}, ${this.rideId}, ${this.path})`;
}

class SwitchOnlineCmd implements fc.Command<ModelState, Record<string, never>> {
  constructor(readonly online: boolean) {}
  check = () => true;
  run(m: ModelState) {
    m.online = this.online;
    Object.defineProperty(navigator, 'onLine', { value: this.online, configurable: true });
  }
  toString = () => `SetOnline(${this.online})`;
}

class SwitchUserAndFlushCmd implements fc.Command<ModelState, Record<string, never>> {
  constructor(
    readonly userId: number,
    readonly outcome: 'ok' | 'network' | 'conflict409' | 'auth401',
  ) {}
  check = () => true;
  run() {
    // Async flushing is driven directly in AsyncCommand below; keep synchronous wrapper lightweight.
  }
  toString = () => `SwitchUser(${this.userId}, ${this.outcome})`;
}

class AbortCmd implements fc.Command<ModelState, Record<string, never>> {
  check = () => true;
  run(m: ModelState) {
    clearOfflineQueue();
    m.entries.clear();
    expect(getOfflineQueue()).toEqual([]);
  }
  toString = () => 'ClearQueue';
}

describe('offlineQueue & offlineSnapshot model-based state machine (MBT)', () => {
  beforeEach(() => {
    localStorage.clear();
    clearOfflineQueue();
    clearOfflineSnapshots();
    vi.clearAllMocks();
    Object.defineProperty(navigator, 'onLine', { value: true, configurable: true });
  });

  it('maintains per-user isolation, deduplication, and non-lossy/non-duplicate replay semantics', async () => {
    await fc.assert(
      fc.asyncProperty(
        fc.array(
          fc.oneof(
            fc.record({
              kind: fc.constant('enqueue' as const),
              userId: fc.constantFrom(1, 2),
              rideId: fc.constantFrom(10, 20, 30),
              path: fc.constantFrom('/rides/pickup', '/rides/start', '/rides/complete'),
              label: fc.string({ minLength: 1, maxLength: 12 }),
            }),
            fc.record({
              kind: fc.constant('flush' as const),
              userId: fc.constantFrom(1, 2),
              online: fc.boolean(),
              mode: fc.constantFrom('ok' as const, 'network' as const, 'conflict409' as const, 'auth401' as const),
            }),
            fc.record({ kind: fc.constant('clear' as const) }),
          ),
          { minLength: 1, maxLength: 30 },
        ),
        async (steps) => {
          localStorage.clear();
          clearOfflineQueue();
          let shadow = new Map<string, { userId: number; rideId: number; path: string; label: string }>();

          for (const step of steps) {
            if (step.kind === 'enqueue') {
              const saved = enqueueOfflineAction({
                userId: step.userId,
                rideId: step.rideId,
                path: step.path,
                label: step.label,
              });
              expect(saved).not.toBeNull();
              shadow.set(keyOf(step.userId, step.rideId, step.path), {
                userId: step.userId,
                rideId: step.rideId,
                path: step.path,
                label: step.label,
              });
            } else if (step.kind === 'clear') {
              clearOfflineQueue();
              shadow.clear();
            } else {
              Object.defineProperty(navigator, 'onLine', { value: step.online, configurable: true });
              vi.mocked(post).mockReset();
              if (step.mode === 'ok') {
                vi.mocked(post).mockResolvedValue({} as never);
              } else if (step.mode === 'network') {
                vi.mocked(post).mockRejectedValue(new TypeError('offline'));
              } else if (step.mode === 'conflict409') {
                vi.mocked(post).mockRejectedValue(new ApiError(409, 'Conflict', 'CONFLICT'));
              } else {
                vi.mocked(post).mockRejectedValue(new ApiError(401, 'Unauth', 'UNAUTHORIZED'));
              }

              // Flushing as `step.userId` prunes foreign user actions immediately:
              const pruned = new Map<string, { userId: number; rideId: number; path: string; label: string }>();
              for (const [k, v] of shadow.entries()) {
                if (v.userId === step.userId) pruned.set(k, v);
              }
              shadow = pruned;

              const res = await flushOfflineQueue(step.userId);
              if (step.online) {
                if (step.mode === 'ok') {
                  expect(res.synced).toBe(shadow.size);
                  expect(res.remaining).toBe(0);
                  shadow.clear();
                } else if (step.mode === 'conflict409') {
                  expect(res.conflicts).toBe(shadow.size);
                  expect(res.remaining).toBe(0);
                  shadow.clear();
                } else {
                  // 401 or network error preserves remaining items (never silently dropped):
                  expect(res.remaining).toBe(shadow.size);
                }
              } else {
                expect(res.remaining).toBe(shadow.size);
              }
            }

            // Invariant after EVERY step: exact item set equality with deduplicated shadow!
            const actualAll = getOfflineQueue();
            expect(actualAll).toHaveLength(shadow.size);
            for (const item of actualAll) {
              const exp = shadow.get(keyOf(item.userId, item.rideId, item.path));
              expect(exp).toBeDefined();
              expect(item.label).toBe(exp?.label);
            }
          }
          void EnqueueCmd;
          void SwitchOnlineCmd;
          void SwitchUserAndFlushCmd;
          void AbortCmd;
        },
      ),
      { numRuns: 40 },
    );
  });

  it('saveTodayRidesSnapshot strictly isolates per-user active rides and wipes on lock/clear', () => {
    const today = new Date();
    const pad = (n: number) => String(n).padStart(2, '0');
    const todayIso = `${today.getFullYear()}-${pad(today.getMonth() + 1)}-${pad(today.getDate())}T10:00`;

    fc.assert(
      fc.property(
        fc.integer({ min: 1, max: 100 }),
        fc.integer({ min: 1, max: 100 }),
        (u1, u2) => {
          fc.pre(u1 !== u2);
          localStorage.clear();
          clearOfflineSnapshots();

          saveTodayRidesSnapshot(u1, [
            {
              id: 501,
              status: 'confirmed',
              pickup_at: todayIso,
              viewer: { is_passenger: true, is_driver: false },
            } as unknown as Parameters<typeof saveTodayRidesSnapshot>[1][number],
            {
              id: 502,
              status: 'cancelled',
              pickup_at: todayIso,
              viewer: { is_passenger: true, is_driver: false },
            } as unknown as Parameters<typeof saveTodayRidesSnapshot>[1][number],
          ]);

          const s1 = loadTodayRidesSnapshot(u1);
          expect(s1?.rides.map((r) => r.id)).toEqual([501]);
          expect(loadTodayRidesSnapshot(u2)).toBeNull();

          clearOfflineSnapshots();
          expect(loadTodayRidesSnapshot(u1)).toBeNull();
        },
      ),
      { numRuns: 50 },
    );
  });
});
