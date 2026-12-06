import { describe, expect, it } from 'vitest';
import fc from 'fast-check';
import {
  boardInitials,
  makeShareablePlan,
} from '../pages/admin/planSharePrivacy';
import {
  driverLoad,
  fits,
  inGroup,
  vehicleCompatible,
  type Draft,
  type Plan,
  type PlanDriver,
  type PlanRide,
} from '../pages/admin/planLogic';
import { isPayoutEligible } from '../payoutEligibility';

const arbRide = (id: number, passengerId: number, areaId: number, matchGroupId: number | null, assistance: string, seats: number): PlanRide => ({
  id,
  passenger: { id: passengerId, name: `Secret Passenger ${passengerId} (Family)` },
  seats,
  area: { id: areaId, name: `Area ${areaId}` },
  pickup_at: '2026-12-10T09:00',
  pickup_address: `No 99 Jalan Secret ${id}`,
  destination: 'Church',
  assistance,
  notes: `Medical note ${id}`,
  status: 'pending_driver',
  driver_id: null,
  leg: 'outbound',
  last: { driver_id: 999, driver_name: 'Old Driver', times: 2, at: '2026-12-01' },
  match_group_id: matchGroupId,
});

const arbDriver = (id: number, carpool: boolean, cap: number, wheelchairOk: boolean, childSeat: boolean, driveGroupIds: number[]): PlanDriver => ({
  id,
  name: `Driver Secret ${id}`,
  carpool,
  cap,
  other_seats: 0,
  other_rides: 0,
  area_ids: [1, 2],
  drive_group_ids: driveGroupIds,
  vehicle: {
    model: `Toyota ${id}`,
    plate: `WXX${1000 + id}`,
    seats: cap,
    wheelchair_ok: wheelchairOk,
    child_seat: childSeat,
  },
});

describe('planLogic, privacy masking & SoD properties', () => {
  it('makeShareablePlan scrubs PII (addresses, plates, models, phones, notes, history)', () => {
    fc.assert(
      fc.property(
        fc.array(fc.tuple(fc.integer({ min: 1, max: 4 }), fc.boolean(), fc.integer({ min: 1, max: 5 })), { minLength: 1, maxLength: 5 }),
        fc.array(fc.tuple(fc.boolean(), fc.boolean(), fc.integer({ min: 1, max: 6 })), { minLength: 1, maxLength: 4 }),
        (rideSpecs, driverSpecs) => {
          const rides: PlanRide[] = rideSpecs.map(([seats, wc, grp], i) =>
            arbRide(100 + i, 200 + i, 1, grp === 5 ? null : grp, wc ? 'wheelchair' : '', seats),
          );
          const drivers: PlanDriver[] = driverSpecs.map(([carpool, wc, cap], i) =>
            arbDriver(500 + i, carpool, cap, wc, false, [1, 2, 3, 4]),
          );
          const plan: Plan = {
            event: { id: 1, title: 'Sunday', starts_at: '2026-12-10T09:00', location: 'Private Sanctuary Address', status: 'published' },
            rides,
            drivers,
            draft: {
              status: 'draft',
              assignments: [{ ride_id: rides[0].id, driver_id: drivers[0].id }],
            },
            visitors: [
              {
                id: 1,
                name: 'Visitor Fullname (Host)',
                phone: '+60129998888',
                notes: 'Secret visitor note',
                area: { id: 1, name: 'SS2' },
                pickup_address: '42 Lorong Secret',
                seats: 1,
                leg: 'outbound',
                driver_id: drivers[0].id,
                driver_name: 'Secret Driver Name',
                created_by: { id: 9, name: 'Secret Recorder' },
                created_at: '2026-12-06T00:00:00Z',
                updated_at: '2026-12-06T00:00:00Z',
                can_edit: true,
              },
            ],
          };

          const shared = makeShareablePlan(plan, (n) => `Car ${n}`);
          expect(shared.event.location).toBe('');
          for (const r of shared.rides) {
            expect(r.pickup_address).toBe('');
            expect(r.assistance).toBe('');
            expect(r.notes).toBe('');
            expect(r.last).toBeNull();
            expect(r.passenger.name).toBe(boardInitials(`Secret Passenger ${r.passenger.id} (Family)`));
          }
          for (const d of shared.drivers) {
            expect(d.vehicle.plate).toBeNull();
            expect(d.vehicle.model).toBeNull();
          }
          expect(shared.draft?.assignments).toEqual([]);
          for (const v of shared.visitors ?? []) {
            expect(v.phone).toBe('');
            expect(v.pickup_address).toBe('');
            expect(v.notes).toBe('');
            expect(v.driver_name).toBeNull();
            expect(v.created_by).toBeNull();
            expect(v.special_reimbursement).toBeNull();
          }
        },
      ),
      { numRuns: 100 },
    );
  });

  it('fits() implies no self-driving, accessible vehicle, within capacity and carpool rules', () => {
    fc.assert(
      fc.property(
        fc.integer({ min: 1, max: 4 }),
        fc.integer({ min: 1, max: 6 }),
        fc.boolean(),
        fc.boolean(),
        fc.boolean(),
        fc.boolean(),
        fc.boolean(),
        fc.constantFrom('', 'wheelchair', '\u8f6e\u6905', 'stroller', '\u5b89\u5168\u5ea7\u6905'),
        (seats, cap, samePerson, carpool, wcOk, csOk, preLoaded, assistance) => {
          const d = arbDriver(10, carpool, cap, wcOk, csOk, [1, 2]);
          const passengerId = samePerson ? 10 : 20;
          const ride1 = arbRide(1, passengerId, 1, 1, assistance, seats);
          const existingRide = arbRide(2, 21, 1, 1, '', 1);
          const plan: Plan = {
            event: { id: 1, title: 'E', starts_at: '2026-12-10T09:00', location: 'Hall', status: 'published' },
            rides: preLoaded ? [ride1, existingRide] : [ride1],
            drivers: [d],
          };
          const draft: Draft = preLoaded ? { [existingRide.id]: d.id } : {};

          const ok = fits(plan, draft, d, ride1);
          if (ok) {
            expect(samePerson).toBe(false);
            expect(vehicleCompatible(d, ride1)).toBe(true);
            const after = driverLoad(plan, { ...draft, [ride1.id]: d.id }, d, 'outbound');
            expect(after.over).toBe(false);
            expect(after.seats).toBeLessThanOrEqual(cap);
            if (!carpool) {
              expect(after.rides).toBeLessThanOrEqual(1);
            }
          }
          expect(inGroup(d, arbRide(3, 30, 1, null, '', 1))).toBe(true);
        },
      ),
      { numRuns: 150 },
    );
  });

  it('isPayoutEligible enforces strict Separation of Duties (creator, requester, reviewer != payer)', () => {
    fc.assert(
      fc.property(
        fc.integer({ min: 1, max: 20 }),
        fc.integer({ min: 1, max: 20 }),
        fc.integer({ min: 1, max: 20 }),
        fc.integer({ min: 1, max: 20 }),
        fc.constantFrom('pending', 'returned', 'rejected', 'approved', 'paid'),
        fc.option(fc.integer({ min: 1, max: 10 }), { nil: null }),
        (userId, requesterId, reviewerId, operatorId, status, batchId) => {
          const claim = {
            id: 1,
            status,
            batch_id: batchId,
            user: { id: userId, name: 'U' },
            requested_by: { id: requesterId, name: 'Req' },
            reviewer_id: reviewerId,
          } as Parameters<typeof isPayoutEligible>[0];

          const eligible = isPayoutEligible(claim, operatorId);
          const expected =
            status === 'approved' &&
            !batchId &&
            userId !== operatorId &&
            requesterId !== operatorId &&
            reviewerId !== operatorId;
          expect(eligible).toBe(expected);
        },
      ),
      { numRuns: 200 },
    );
  });
});
