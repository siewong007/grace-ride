import fs from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import {
  ADMIN_PAGES,
  SYSTEM_ROLES,
  canApprovePlan,
  canAuthoriseMileage,
} from '../perms';
import { parseLocal } from '../format';
import { parseFareAmountRm } from '../fareSheet';
import { fits, type Plan, type PlanDriver, type PlanRide } from '../pages/admin/planLogic';

function loadGolden<T>(fileName: string): T {
  const full = path.resolve(process.cwd(), '../contracts/golden', fileName);
  return JSON.parse(fs.readFileSync(full, 'utf-8')) as T;
}

interface PermsContract {
  admin_pages: string[];
  system_roles: string[];
  mileage_authorisers: string[];
  plan_approvers: string[];
}

interface KlVectors {
  kl_local_norm_cases: Array<{ input: string; expected: string | null }>;
}

interface FareVectors {
  amount_cases: Array<{ raw: string; kind: 'ok' | 'blank' | 'invalid'; cents: number | null }>;
}

interface PlanVectors {
  cases: Array<{
    name: string;
    driver_id: number;
    passenger_id: number;
    carpool: boolean;
    cap: number;
    wheelchair_ok: boolean;
    child_seat: boolean;
    seats: number;
    assistance: string;
    preloaded_rides: number;
    expected_fits: boolean;
  }>;
}

describe('cross-client golden contracts (Web TypeScript / WASM)', () => {
  it('matches perms_contract.json (admin pages, roles, mileage & plan approvers)', () => {
    const c = loadGolden<PermsContract>('perms_contract.json');
    expect(ADMIN_PAGES).toEqual(c.admin_pages);
    expect(SYSTEM_ROLES).toEqual(c.system_roles);
    for (const r of c.system_roles) {
      expect(canAuthoriseMileage([r])).toBe(c.mileage_authorisers.includes(r));
      expect(canApprovePlan([r])).toBe(c.plan_approvers.includes(r));
    }
  });

  it('matches kltime_vectors.json for local KL timestamps in parseLocal', () => {
    const v = loadGolden<KlVectors>('kltime_vectors.json');
    for (const c of v.kl_local_norm_cases) {
      const dt = parseLocal(c.input);
      if (c.expected === null) {
        expect(Number.isNaN(dt.getTime())).toBe(true);
      } else {
        const pad = (n: number) => String(n).padStart(2, '0');
        const rendered = `${dt.getFullYear()}-${pad(dt.getMonth() + 1)}-${pad(dt.getDate())}T${pad(dt.getHours())}:${pad(dt.getMinutes())}`;
        expect(rendered).toBe(c.expected);
      }
    }
  });

  it('matches fare_sheet_vectors.json via parseFareAmountRm (WASM)', () => {
    const v = loadGolden<FareVectors>('fare_sheet_vectors.json');
    for (const c of v.amount_cases) {
      const got = parseFareAmountRm(c.raw);
      expect(got.kind, `raw=${c.raw}`).toBe(c.kind);
      if (got.kind === 'ok') {
        expect(got.cents).toBe(c.cents);
      }
    }
  });

  it('matches plan_logic_vectors.json via fits()', () => {
    const v = loadGolden<PlanVectors>('plan_logic_vectors.json');
    for (const c of v.cases) {
      const driver: PlanDriver = {
        id: c.driver_id,
        name: 'Driver',
        carpool: c.carpool,
        cap: c.cap,
        other_seats: 0,
        other_rides: 0,
        area_ids: [1],
        drive_group_ids: [1],
        vehicle: {
          model: 'Car',
          plate: 'ABC1234',
          seats: c.cap,
          wheelchair_ok: c.wheelchair_ok,
          child_seat: c.child_seat,
        },
      };
      const existingRide: PlanRide = {
        id: 900,
        passenger: { id: 99, name: 'Existing' },
        seats: 1,
        area: { id: 1, name: 'SS2' },
        pickup_at: '2026-12-10T09:00',
        pickup_address: 'Lot 1',
        assistance: '',
        notes: '',
        status: 'confirmed',
        driver_id: c.driver_id,
        leg: 'outbound',
        last: null,
        match_group_id: 1,
      };
      const candidate: PlanRide = {
        id: 1,
        passenger: { id: c.passenger_id, name: 'Rider' },
        seats: c.seats,
        area: { id: 1, name: 'SS2' },
        pickup_at: '2026-12-10T09:00',
        pickup_address: 'Lot 2',
        assistance: c.assistance,
        notes: '',
        status: 'pending_driver',
        driver_id: null,
        leg: 'outbound',
        last: null,
        match_group_id: 1,
      };
      const rides = c.preloaded_rides > 0 ? [existingRide, candidate] : [candidate];
      const draft = c.preloaded_rides > 0 ? { [existingRide.id]: c.driver_id } : {};
      const plan: Plan = {
        event: { id: 1, title: 'Sunday', starts_at: '2026-12-10T09:00', location: 'Hall', status: 'published' },
        rides,
        drivers: [driver],
      };
      expect(fits(plan, draft, driver, candidate), c.name).toBe(c.expected_fits);
    }
  });
});
