// Pure rules for the transport planning board (PlanTransport.tsx), mirroring the server's
// checks in backend/src/routes/plan.rs so the board can warn before anything is sent.

import {
  runArrangeEventPlanScenariosWasm,
  runArrangeEventPlanWasm,
  runOptimizeStopOrderWasm,
} from '../../wasm/admin';

export interface PlanRide {
  id: number;
  passenger: { id: number; name: string };
  seats: number;
  area: { id: number; name: string };
  pickup_at: string;
  pickup_address: string;
  destination?: string;
  point?: { lat: number; lng: number } | null;
  supper_choice?: string;
  assistance: string;
  notes: string;
  status: string;
  driver_id: number | null;
  leg?: 'outbound' | 'return';
  paired_ride_id?: number | null;
  last: { driver_id: number; driver_name: string; times: number; at: string } | null;
  /** The group drivers are matched on (the host's for a visitor). None: any driver. */
  match_group_id?: number | null;
  reimbursement_excluded?: boolean;
}

export interface PlanDriver {
  id: number;
  name: string;
  carpool: boolean;
  cap: number;
  other_seats: number;
  other_rides: number;
  other_outbound_seats?: number;
  other_outbound_rides?: number;
  other_return_seats?: number;
  other_return_rides?: number;
  area_ids: number[];
  /** Groups this driver may drive for: their groups and every group below them. */
  drive_group_ids?: number[];
  recurring_area_ids?: number[];
  vehicle: {
    model: string | null;
    plate: string | null;
    seats: number | null;
    wheelchair_ok?: boolean;
    low_step?: boolean;
    child_seat?: boolean;
  };
}

/** May this driver take this rider without an admin override? (`audience::drives_for`) */
export const inGroup = (d: PlanDriver, r: PlanRide): boolean =>
  r.match_group_id == null || (d.drive_group_ids ?? []).includes(r.match_group_id);

export interface DraftVisitorEntry {
  temp_id: string;
  op: 'add' | 'update' | 'delete';
  live_visitor_id?: number | null;
  name: string;
  phone: string;
  notes: string;
  area_id: number | null;
  area_name?: string | null;
  pickup_address: string;
  seats: number;
  leg: 'outbound' | 'return';
  driver_id: number | null;
  driver_name?: string | null;
}

export interface PlanDraft {
  id?: number;
  event_id?: number;
  version?: number;
  label?: string;
  status: 'draft' | 'pending_approval' | 'approved' | 'returned' | 'superseded';
  assignments: Array<{ ride_id: number; driver_id: number | null }>;
  visitors?: DraftVisitorEntry[];
  created_by?: { id: number; name: string };
  created_at?: string;
  updated_by?: { id: number; name: string };
  updated_at?: string;
  submitted_by?: { id: number; name: string } | null;
  submitted_at?: string | null;
  reviewed_by?: { id: number; name: string } | null;
  reviewed_at?: string | null;
  review_notes?: string;
  locked_by?: { id: number; name: string } | null;
  locked_at?: string | null;
  lock_expires_at?: string | null;
  lock_is_mine?: boolean;
}

/** Someone without an account noted on the plan for the record (no ride, no messages). */
export interface PlanVisitor {
  id: number;
  name: string;
  phone: string;
  notes: string;
  area: { id: number; name: string | null } | null;
  pickup_address: string;
  seats: number;
  leg: 'outbound' | 'return';
  /** The car they ride in, for the record; the driver is not notified. */
  driver_id: number | null;
  driver_name: string | null;
  created_by: { id: number; name: string | null } | null;
  created_at: string;
  updated_at: string;
  /** The recorder, or a traffic lead. */
  can_edit: boolean;
  /** The latest special reimbursement asked for this visitor (paid to their driver). */
  special_reimbursement?: VisitorReimb | null;
}

export interface VisitorReimb {
  id: number;
  status: 'pending' | 'returned' | 'rejected' | 'approved' | 'paid';
  amount_cents: number;
  /** Over RM 100: a warning for the requester and reviewers, never a block. */
  high_amount?: boolean;
  reason: string;
  review_note: string;
  payee_name: string | null;
}

export interface Plan {
  event: { id: number; title: string; starts_at: string; location: string; status: string };
  rides: PlanRide[];
  drivers: PlanDriver[];
  draft?: PlanDraft | null;
  drafts?: PlanDraft[];
  can_approve?: boolean;
  visitors?: PlanVisitor[];
}

/** Draft assignment: ride id → driver id, or null for "no driver yet". */
export type Draft = Record<number, number | null>;

export const savedDraft = (plan: Plan): Draft =>
  Object.fromEntries(plan.rides.map((r) => [r.id, r.driver_id]));

export interface Load {
  seats: number;
  rides: number;
  /** Seats used beyond the car's capacity, or a second booking for a driver who doesn't carpool. */
  over: boolean;
}

export function driverLoad(plan: Plan, draft: Draft, d: PlanDriver, leg?: 'outbound' | 'return'): Load {
  if (leg) {
    const mine = plan.rides.filter(
      (r) => draft[r.id] === d.id && (r.leg === 'return' ? 'return' : 'outbound') === leg,
    );
    const baseSeats =
      leg === 'return' ? (d.other_return_seats ?? 0) : (d.other_outbound_seats ?? d.other_seats ?? 0);
    const baseRides =
      leg === 'return' ? (d.other_return_rides ?? 0) : (d.other_outbound_rides ?? d.other_rides ?? 0);
    // Visitors recorded in this car take seats and consume a booking slot.
    const legVisitors = (plan.visitors ?? []).filter((v) => v.driver_id === d.id && v.leg === leg);
    const visitorSeats = legVisitors.reduce((n, v) => n + v.seats, 0);
    const seats = baseSeats + visitorSeats + mine.reduce((n, r) => n + r.seats, 0);
    const rides = baseRides + legVisitors.length + mine.length;
    return { seats, rides, over: seats > d.cap || (!d.carpool && rides > 1) };
  }
  const out = driverLoad(plan, draft, d, 'outbound');
  const hasReturn =
    plan.rides.some((r) => r.leg === 'return') ||
    (d.other_return_rides ?? 0) > 0 ||
    (plan.visitors ?? []).some((v) => v.driver_id === d.id && v.leg === 'return');
  if (!hasReturn) return out;
  const ret = driverLoad(plan, draft, d, 'return');
  return {
    seats: Math.max(out.seats, ret.seats),
    rides: out.rides + ret.rides,
    over: out.over || ret.over,
  };
}

/** Check whether a driver's vehicle supports the rider's mobility/equipment requirements. */
export function vehicleCompatible(d: PlanDriver, ride: PlanRide): boolean {
  const raw = ride.assistance || '';
  const lower = raw.toLowerCase();
  if (
    (lower.includes('wheelchair') ||
      lower.includes('kerusi roda') ||
      raw.includes('\u8f6e\u6905') ||
      raw.includes('\u8f2a\u6905')) &&
    !d.vehicle.wheelchair_ok
  ) {
    return false;
  }
  if (
    (lower.includes('stroller') ||
      lower.includes('child seat') ||
      lower.includes('child_seat') ||
      lower.includes('kereta sorong') ||
      raw.includes('\u5a74\u513f\u8f66') ||
      raw.includes('\u5b30\u5152\u8eca') ||
      raw.includes('\u513f\u7ae5\u5ea7\u6905') ||
      raw.includes('\u5152\u7ae5\u5ea7\u6905') ||
      raw.includes('\u5b89\u5168\u5ea7\u6905')) &&
    !d.vehicle.child_seat
  ) {
    return false;
  }
  return true;
}

/** Would adding this ride keep the driver within their seats, booking rules, and vehicle accessibility? */
export function fits(plan: Plan, draft: Draft, d: PlanDriver, ride: PlanRide): boolean {
  if (ride.passenger.id === d.id) return false;
  if (!vehicleCompatible(d, ride)) return false;
  const leg = ride.leg === 'return' ? 'return' : 'outbound';
  return !driverLoad(plan, { ...draft, [ride.id]: d.id }, d, leg).over;
}

export const servesArea = (d: PlanDriver, ride: PlanRide) => d.area_ids.includes(ride.area.id);

/**
 * "Same as last time": give each passenger without a driver their previous driver, when
 * that driver is on the board and still has room. Returns the new draft and how many
 * passengers were placed.
 */
export function applyLastTime(plan: Plan, draft: Draft): { draft: Draft; placed: number; candidates: number } {
  const next: Draft = { ...draft };
  const byId = new Map(plan.drivers.map((d) => [d.id, d]));
  let placed = 0;
  let candidates = 0;
  // Most-travelled pairs first, so long-standing pairings win a contested seat.
  const open = plan.rides
    .filter((r) => next[r.id] == null && r.last && byId.has(r.last.driver_id))
    .sort((a, b) => (b.last?.times ?? 0) - (a.last?.times ?? 0));
  for (const r of open) {
    candidates++;
    const d = byId.get(r.last!.driver_id)!;
    if (fits(plan, next, d, r)) {
      next[r.id] = d.id;
      placed++;
    }
  }
  return { draft: next, placed, candidates };
}

/**
 * "Match return drivers": assign unassigned return-leg rides to the same driver handling
 * their paired outbound ride (or the same passenger's outbound ride) when the car fits.
 */
export function applyMatchReturnDrivers(
  plan: Plan,
  draft: Draft,
): { draft: Draft; placed: number; candidates: number } {
  const next: Draft = { ...draft };
  const byDriverId = new Map(plan.drivers.map((d) => [d.id, d]));
  const rideById = new Map(plan.rides.map((r) => [r.id, r]));
  let placed = 0;
  let candidates = 0;
  for (const r of plan.rides) {
    if (r.leg !== 'return' || next[r.id] != null) continue;
    const paired =
      (r.paired_ride_id != null ? rideById.get(r.paired_ride_id) : undefined) ??
      plan.rides.find((o) => o.id !== r.id && o.passenger.id === r.passenger.id && o.leg !== 'return');
    if (!paired) continue;
    const outboundDriverId = next[paired.id] ?? null;
    if (outboundDriverId == null) continue;
    const d = byDriverId.get(outboundDriverId);
    if (!d) continue;
    candidates++;
    if (fits(plan, next, d, r)) {
      next[r.id] = d.id;
      placed++;
    }
  }
  return { draft: next, placed, candidates };
}

export interface Change {
  ride_id: number;
  from_driver_id: number | null;
  driver_id: number | null;
}

/** What the server needs: every ride whose draft driver differs from the saved one. */
export const changesOf = (plan: Plan, draft: Draft): Change[] =>
  plan.rides
    .filter((r) => (draft[r.id] ?? null) !== r.driver_id)
    .map((r) => ({ ride_id: r.id, from_driver_id: r.driver_id, driver_id: draft[r.id] ?? null }));

/** Why Auto-arrange put a passenger in a car (from POST …/plan/arrange). */
export interface Reason {
  driver_id: number;
  near: { ride_id: number; name: string; km: number | null } | null;
  in_area: boolean;
  together: number;
}

export type BottleneckKind =
  | 'wheelchair_shortage'
  | 'child_seat_shortage'
  | 'group_scope_mismatch'
  | 'non_carpool_locked'
  | 'seat_fragmentation'
  | 'total_capacity_shortage'
  | 'driver_is_passenger'
  | 'no_drivers_available';

export interface RescueOption {
  kind: 'enable_carpool' | 'assign_outside_group' | string;
  driver_id: number | null;
  free_seats: number;
  km: number | null;
  seats_needed: number;
}

export interface UnplacedDiagnosis {
  ride_id: number;
  primary_bottleneck: BottleneckKind;
  seats_needed: number;
  total_free_seats_compatible: number;
  rescue_options: RescueOption[];
}

export interface ArrangeResult {
  placed: (Reason & { ride_id: number })[];
  unplaced: number[];
  /** Pickups without cached coordinates, grouped by area instead of distance. */
  approximate: number;
  rescued_count?: number;
  diagnoses?: UnplacedDiagnosis[];
}

export const draftEntries = (plan: Plan, draft: Draft) =>
  plan.rides.map((r) => ({ ride_id: r.id, driver_id: draft[r.id] ?? null }));

export type ArrangeStrategy = 'balanced' | 'min_cars' | 'min_detour';

export interface ArrangeScenarioSummary {
  strategy: ArrangeStrategy;
  placed_count: number;
  unplaced_count: number;
  cars_used: number;
  estimated_detour_km: number;
  output: ArrangeResult;
}

function buildArrangePayload(
  plan: Plan,
  draft: Draft,
  visitors: Pick<PlanVisitor, 'driver_id' | 'seats' | 'leg'>[],
  strategy: ArrangeStrategy,
) {
  return {
    rides: plan.rides.map((r) => ({
      ride_id: r.id,
      passenger_id: r.passenger.id,
      passenger_name: r.passenger.name,
      seats: r.seats,
      area_id: r.area.id,
      point: r.point ?? null,
      assistance: r.assistance || '',
      last: r.last ? [r.last.driver_id, r.last.times] : null,
      match_group_id: r.match_group_id ?? null,
      leg: r.leg ?? 'outbound',
      paired_ride_id: r.paired_ride_id ?? null,
      supper_choice: r.supper_choice ?? 'unspecified',
      pickup_at: r.pickup_at || '',
      driver_id: r.driver_id,
    })),
    drivers: plan.drivers.map((d) => ({
      driver_id: d.id,
      cap: d.cap,
      carpool: d.carpool,
      other_outbound_seats: d.other_outbound_seats ?? d.other_seats ?? 0,
      other_outbound_rides: d.other_outbound_rides ?? d.other_rides ?? 0,
      other_return_seats: d.other_return_seats ?? 0,
      other_return_rides: d.other_return_rides ?? 0,
      area_ids: d.area_ids,
      drive_group_ids: d.drive_group_ids ?? [],
      wheelchair_ok: Boolean(d.vehicle.wheelchair_ok),
      low_step: Boolean(d.vehicle.low_step),
      child_seat: Boolean(d.vehicle.child_seat),
      recurring_area_ids: d.recurring_area_ids ?? [],
    })),
    visitors: visitors.map((v) => ({
      driver_id: v.driver_id,
      seats: v.seats,
      leg: v.leg,
    })),
    draft: draftEntries(plan, draft),
    strategy,
  };
}

/**
 * Runs the exact Rust two-leg auto-arrange solver locally inside the Admin WASM Worker
 * so planning previews stay instant and work offline.
 */
export async function arrangePlanLocal(
  plan: Plan,
  draft: Draft,
  visitors: Pick<PlanVisitor, 'driver_id' | 'seats' | 'leg'>[] = plan.visitors ?? [],
  strategy: ArrangeStrategy = 'balanced',
): Promise<ArrangeResult> {
  const payload = buildArrangePayload(plan, draft, visitors, strategy);
  const outJson = await runArrangeEventPlanWasm(JSON.stringify(payload));
  return JSON.parse(outJson) as ArrangeResult;
}

/** Evaluates `balanced`, `min_cars`, and `min_detour` scenarios side by side in the Admin WASM Worker. */
export async function compareArrangeScenariosLocal(
  plan: Plan,
  draft: Draft,
  visitors: Pick<PlanVisitor, 'driver_id' | 'seats' | 'leg'>[] = plan.visitors ?? [],
): Promise<ArrangeScenarioSummary[]> {
  const payload = buildArrangePayload(plan, draft, visitors, 'balanced');
  const outJson = await runArrangeEventPlanScenariosWasm(JSON.stringify(payload));
  return JSON.parse(outJson) as ArrangeScenarioSummary[];
}

export interface StopOrderInput {
  points?: Array<{ lat: number; lng: number }>;
  matrix?: number[][];
  start?: number | null;
  stops: number[];
  end?: number | null;
  previous?: number[] | null;
}

export interface StopOrderResult {
  order: number[];
  total_seconds: number;
}

export async function optimizeStopOrderLocal(input: StopOrderInput): Promise<StopOrderResult> {
  const outJson = await runOptimizeStopOrderWasm(JSON.stringify(input));
  return JSON.parse(outJson) as StopOrderResult;
}

export interface EffectiveVisitor extends PlanVisitor {
  _draftOp?: 'add' | 'update' | 'delete';
  _tempId?: string;
}

export function mergeEffectiveVisitors(
  live: PlanVisitor[],
  draftOps: DraftVisitorEntry[],
  drivers: PlanDriver[],
): EffectiveVisitor[] {
  const driverMap = new Map(drivers.map((d) => [d.id, d.name]));
  const byLiveId = new Map<number, DraftVisitorEntry>();
  const added: DraftVisitorEntry[] = [];
  for (const op of draftOps) {
    if (op.op === 'add') added.push(op);
    else if (op.live_visitor_id != null) byLiveId.set(op.live_visitor_id, op);
  }
  const mergedLive: EffectiveVisitor[] = live.map((v) => {
    const patch = byLiveId.get(v.id);
    if (!patch) return v;
    if (patch.op === 'delete') {
      return { ...v, _draftOp: 'delete', _tempId: patch.temp_id };
    }
    const driverId = patch.driver_id ?? null;
    return {
      ...v,
      name: patch.name,
      phone: patch.phone,
      notes: patch.notes,
      area: patch.area_id != null ? { id: patch.area_id, name: patch.area_name ?? v.area?.name ?? null } : null,
      pickup_address: patch.pickup_address,
      seats: patch.seats,
      leg: patch.leg,
      driver_id: driverId,
      driver_name: driverId != null ? (patch.driver_name ?? driverMap.get(driverId) ?? null) : null,
      _draftOp: 'update',
      _tempId: patch.temp_id,
    };
  });
  const syntheticAdded: EffectiveVisitor[] = added.map((a, idx) => {
    const driverId = a.driver_id ?? null;
    return {
      id: -(idx + 1),
      name: a.name,
      phone: a.phone,
      notes: a.notes,
      area: a.area_id != null ? { id: a.area_id, name: a.area_name ?? null } : null,
      pickup_address: a.pickup_address,
      seats: a.seats,
      leg: a.leg,
      driver_id: driverId,
      driver_name: driverId != null ? (a.driver_name ?? driverMap.get(driverId) ?? null) : null,
      created_by: null,
      created_at: '',
      updated_at: '',
      can_edit: true,
      _draftOp: 'add',
      _tempId: a.temp_id,
    };
  });
  return [...mergedLive, ...syntheticAdded];
}

export interface DraftDiffItem {
  rideId: number;
  passengerName: string;
  fromDriver: string | null;
  toDriver: string | null;
  kind: 'assigned' | 'reassigned' | 'unassigned';
}

export interface DraftDiffSummary {
  assigned: number;
  reassigned: number;
  unassigned: number;
  totalRideChanges: number;
  visitorChanges: number;
  items: DraftDiffItem[];
}

export function summarizeDraftDiff(
  plan: Plan,
  draft: Draft,
  draftVisitors: DraftVisitorEntry[] = [],
): DraftDiffSummary {
  const driverNames = new Map(plan.drivers.map((d) => [d.id, d.name]));
  const items: DraftDiffItem[] = [];
  let assigned = 0;
  let reassigned = 0;
  let unassigned = 0;
  for (const r of plan.rides) {
    const nextDriver = draft[r.id] ?? null;
    if (nextDriver === r.driver_id) continue;
    const kind: DraftDiffItem['kind'] =
      r.driver_id == null ? 'assigned' : nextDriver == null ? 'unassigned' : 'reassigned';
    if (kind === 'assigned') assigned += 1;
    else if (kind === 'reassigned') reassigned += 1;
    else unassigned += 1;
    items.push({
      rideId: r.id,
      passengerName: r.passenger.name,
      fromDriver: r.driver_id != null ? (driverNames.get(r.driver_id) ?? `#${r.driver_id}`) : null,
      toDriver: nextDriver != null ? (driverNames.get(nextDriver) ?? `#${nextDriver}`) : null,
      kind,
    });
  }
  return {
    assigned,
    reassigned,
    unassigned,
    totalRideChanges: items.length,
    visitorChanges: draftVisitors.length,
    items,
  };
}
