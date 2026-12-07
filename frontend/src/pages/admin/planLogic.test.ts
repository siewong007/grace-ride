import { describe, expect, it } from 'vitest';
import {
  applyLastTime,
  arrangePlanLocal,
  changesOf,
  driverLoad,
  fits,
  optimizeStopOrderLocal,
  Plan,
  PlanRide,
  savedDraft,
} from './planLogic';

const ride = (id: number, last?: { driver_id: number; times: number }, seats = 1): PlanRide => ({
  id,
  passenger: { id: 100 + id, name: `P${id}` },
  seats,
  area: { id: 1, name: 'PJ' },
  pickup_at: '2026-11-20T19:00',
  pickup_address: '',
  assistance: '',
  notes: '',
  status: 'pending_driver',
  driver_id: null,
  last: last ? { ...last, driver_name: `D${last.driver_id}`, at: '2026-11-01T09:00' } : null,
});

const plan: Plan = {
  event: { id: 9, title: 'Night', starts_at: '2026-11-20T19:30', location: 'Hall', status: 'published' },
  rides: [ride(1, { driver_id: 1, times: 5 }), ride(2, { driver_id: 1, times: 1 }), ride(3, { driver_id: 2, times: 2 }), ride(4)],
  drivers: [
    { id: 1, name: 'Carpooler', carpool: true, cap: 1, other_seats: 0, other_rides: 0, area_ids: [1], vehicle: { model: null, plate: null, seats: 5 } },
    { id: 2, name: 'Solo', carpool: false, cap: 2, other_seats: 0, other_rides: 0, area_ids: [], vehicle: { model: null, plate: null, seats: 5 } },
  ],
};

describe('planLogic', () => {
  it('counts seats and the one-booking rule', () => {
    const solo = plan.drivers[1];
    expect(driverLoad(plan, { 3: 2 }, solo)).toEqual({ seats: 1, rides: 1, over: false });
    expect(driverLoad(plan, { 3: 2, 4: 2 }, solo).over).toBe(true); // doesn't carpool
    expect(fits(plan, {}, plan.drivers[0], plan.rides[0])).toBe(true);

    const soloWithVisitorPlan: Plan = {
      ...plan,
      visitors: [
        {
          id: 501,
          name: 'Visitor One',
          phone: '',
          notes: '',
          area: { id: 1, name: 'PJ' },
          pickup_address: '',
          seats: 1,
          leg: 'outbound',
          driver_id: solo.id,
          driver_name: solo.name,
          created_by: null,
          created_at: '',
          updated_at: '',
          can_edit: true,
        },
      ],
    };
    const loadWithVisitor = driverLoad(soloWithVisitorPlan, { 3: solo.id }, solo, 'outbound');
    expect(loadWithVisitor).toEqual({ seats: 2, rides: 2, over: true });
    expect(fits(soloWithVisitorPlan, {}, solo, plan.rides[0])).toBe(false);
  });

  it('same-as-last-time favours long-standing pairs and respects seats', () => {
    const { draft, placed, candidates } = applyLastTime(plan, savedDraft(plan));
    expect(candidates).toBe(3);
    expect(placed).toBe(2);
    expect(draft[1]).toBe(1); // 5 rides together beats 1 for the single seat
    expect(draft[2]).toBeNull();
    expect(draft[3]).toBe(2);
  });

  it('lists only real changes with the driver the board saw', () => {
    const p = { ...plan, rides: plan.rides.map((r) => (r.id === 4 ? { ...r, driver_id: 2 } : r)) };
    const draft = { ...savedDraft(p), 1: 1, 4: null };
    expect(changesOf(p, draft)).toEqual([
      { ride_id: 1, from_driver_id: null, driver_id: 1 },
      { ride_id: 4, from_driver_id: 2, driver_id: null },
    ]);
  });

  it('runs WASM two-leg auto-arrange with wheelchair compatibility, visitors, and continuity', async () => {
    const wasmPlan: Plan = {
      event: { id: 1, title: 'Sunday', starts_at: '2026-12-06T09:00', location: 'Church', status: 'published' },
      rides: [
        {
          ...ride(1),
          assistance: 'wheelchair',
          point: { lat: 3.1, lng: 101.6 },
          leg: 'outbound',
        },
        {
          ...ride(2),
          assistance: '',
          point: { lat: 3.101, lng: 101.601 },
          leg: 'return',
          paired_ride_id: 1,
        },
      ],
      drivers: [
        {
          id: 10,
          name: 'Plain',
          carpool: true,
          cap: 3,
          other_seats: 0,
          other_rides: 0,
          area_ids: [1],
          vehicle: { model: null, plate: null, seats: 4, wheelchair_ok: false },
        },
        {
          id: 20,
          name: 'WheelchairVan',
          carpool: true,
          cap: 2,
          other_seats: 0,
          other_rides: 0,
          area_ids: [1],
          vehicle: { model: null, plate: null, seats: 4, wheelchair_ok: true },
        },
      ],
      visitors: [
        {
          id: 99,
          name: 'Guest',
          phone: '',
          notes: '',
          area: { id: 1, name: 'PJ' },
          pickup_address: '',
          seats: 2,
          leg: 'return',
          driver_id: 20,
          driver_name: 'WheelchairVan',
          created_by: null,
          created_at: '',
          updated_at: '',
          can_edit: true,
        },
      ],
    };
    const res = await arrangePlanLocal(wasmPlan, savedDraft(wasmPlan), wasmPlan.visitors);
    expect(res.approximate).toBe(0);
    expect(res.unplaced).toEqual([]);
    const out = res.placed.find((p) => p.ride_id === 1);
    const ret = res.placed.find((p) => p.ride_id === 2);
    expect(out?.driver_id).toBe(20); // wheelchair requires wheelchair_ok
    expect(ret?.driver_id).toBe(10); // driver 20's return seats occupied by visitor
  });

  it('runs WASM TSP stop-order optimizer with 60s hysteresis margin', async () => {
    const matrix = [
      [0, 100, 115, 200],
      [100, 0, 30, 100],
      [115, 30, 0, 85],
      [200, 100, 85, 0],
    ];
    const best = await optimizeStopOrderLocal({ matrix, start: 0, stops: [1, 2], end: 3 });
    expect(best.order).toEqual([1, 2]);
    // 15s hysteresis keeps previous order [2, 1] because margin is 60s
    const kept = await optimizeStopOrderLocal({
      matrix,
      start: 0,
      stops: [1, 2],
      end: 3,
      previous: [2, 1],
    });
    expect(kept.order).toEqual([2, 1]);
  });

  it('rescues multi-seat unplaced rider via 2-hop Kempe chain and diagnoses out-of-group bottleneck', async () => {
    const plan = {
      event: { id: 9, title: 'Rescue', starts_at: '2026-11-22T09:00:00', location: 'Hall', status: 'published' },
      rides: [
        {
          id: 101,
          status: 'pending_driver',
          pickup_at: '2026-11-22T08:15:00',
          pickup_address: 'A',
          seats: 2,
          assistance: 'low step',
          driver_id: null,
          leg: 'outbound',
          match_group_id: 1,
          area: { id: 1, name: 'SS2' },
          passenger: { id: 1001, name: 'K1' },
          last: { driver_id: 10, driver_name: 'D10', times: 5, at: '2026-11-01' },
        },
        {
          id: 102,
          status: 'pending_driver',
          pickup_at: '2026-11-22T08:15:00',
          pickup_address: 'B',
          seats: 2,
          assistance: 'low step',
          driver_id: null,
          leg: 'outbound',
          match_group_id: 2,
          area: { id: 1, name: 'SS2' },
          passenger: { id: 1002, name: 'K2' },
          last: { driver_id: 20, driver_name: 'D20', times: 5, at: '2026-11-01' },
        },
        {
          id: 103,
          status: 'pending_driver',
          pickup_at: '2026-11-22T08:15:00',
          pickup_address: 'C',
          seats: 3,
          assistance: '',
          driver_id: null,
          leg: 'outbound',
          match_group_id: 1,
          area: { id: 1, name: 'SS2' },
          passenger: { id: 1003, name: 'K3' },
          last: null,
        },
        {
          id: 104,
          status: 'pending_driver',
          pickup_at: '2026-11-22T08:15:00',
          pickup_address: 'D',
          seats: 1,
          assistance: '',
          driver_id: null,
          leg: 'outbound',
          match_group_id: 3,
          area: { id: 1, name: 'SS2' },
          passenger: { id: 1004, name: 'Blocked' },
          last: null,
        },
      ],
      drivers: [
        { id: 10, name: 'D10', carpool: true, cap: 3, other_seats: 0, other_rides: 0, area_ids: [1], drive_group_ids: [1], vehicle: { model: 'Car', plate: 'A', seats: 4 } },
        { id: 20, name: 'D20', carpool: true, cap: 2, other_seats: 0, other_rides: 0, area_ids: [1], drive_group_ids: [1, 2], vehicle: { model: 'Car', plate: 'B', seats: 3 } },
        { id: 30, name: 'D30', carpool: true, cap: 2, other_seats: 0, other_rides: 0, area_ids: [9], drive_group_ids: [2], vehicle: { model: 'Car', plate: 'C', seats: 3 } },
        { id: 40, name: 'D40 Spare', carpool: true, cap: 3, other_seats: 0, other_rides: 0, area_ids: [1], drive_group_ids: [9], vehicle: { model: 'Car', plate: 'D', seats: 4 } },
      ],
    } as unknown as Parameters<typeof arrangePlanLocal>[0];

    const res = await arrangePlanLocal(plan, {}, [], 'balanced');
    expect(res.rescued_count).toBeGreaterThanOrEqual(1);
    const byRide = new Map(res.placed.map((p) => [p.ride_id, p.driver_id]));
    expect(byRide.get(103)).toBe(10);
    expect(byRide.get(101)).toBe(20);
    expect(byRide.get(102)).toBe(30);
    expect(res.unplaced).toContain(104);
    const diag = res.diagnoses?.find((d) => d.ride_id === 104);
    expect(diag?.primary_bottleneck).toBe('group_scope_mismatch');
    expect(diag?.rescue_options.some((o) => o.kind === 'assign_outside_group' && o.driver_id === 40)).toBe(true);
  });
});
