// Transport exports can leave the app. Do not pass private fields to an export renderer.
import type { Plan } from './planLogic';

export function boardInitials(name: string): string {
  // Proxy bookings may append the booker in parentheses; that is not the rider.
  return (name.split(/[（(]/u, 1)[0] ?? '').trim().split(/\s+/u).slice(0, 3).flatMap((word) => {
    const first = word.match(/[\p{L}\p{N}]/u)?.[0];
    return first ? [`${first.toUpperCase()}.`] : [];
  }).join('') || '–';
}

export function boardCarLabels(plan: Plan, carLabel: (number: number) => string): Map<number, string> {
  return new Map(plan.drivers.map((driver, index) => [
    driver.id, `${carLabel(index + 1)} · ${boardInitials(driver.name)}`,
  ]));
}

export function makeShareablePlan(plan: Plan, carLabel: (number: number) => string): Plan {
  const cars = boardCarLabels(plan, carLabel);
  return {
    event: { ...plan.event, location: '' },
    rides: plan.rides.map((ride) => ({
      ...ride,
      passenger: { id: ride.passenger.id, name: boardInitials(ride.passenger.name) },
      pickup_address: '',
      assistance: '',
      notes: '',
      last: null,
    })),
    drivers: plan.drivers.map((driver) => ({
      ...driver,
      name: cars.get(driver.id)!,
      vehicle: { model: null, plate: null, seats: driver.vehicle.seats },
    })),
    draft: plan.draft ? { status: plan.draft.status, assignments: [] } : null,
    visitors: plan.visitors?.map((visitor) => ({
      ...visitor,
      name: boardInitials(visitor.name),
      driver_name: null,
      phone: '',
      pickup_address: '',
      notes: '',
      created_by: null,
      special_reimbursement: null,
    })),
  };
}
