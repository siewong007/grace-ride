import type { Reimb } from './pages/Reimbursements';

export function isPayoutEligible(claim: Reimb, operatorId: number): boolean {
  return claim.status === 'approved' && !claim.batch_id &&
    claim.user.id !== operatorId && claim.requested_by?.id !== operatorId &&
    claim.reviewer_id !== operatorId;
}
