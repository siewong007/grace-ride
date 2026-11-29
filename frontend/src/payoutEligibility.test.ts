import { describe, expect, it } from 'vitest';
import { isPayoutEligible } from './payoutEligibility';
import type { Reimb } from './pages/Reimbursements';

const claim: Reimb = {
  id: 1,
  user: { id: 10, name: 'Claimant' },
  ride_id: null,
  ride_at: null,
  amount_cents: 1000,
  description: 'Claim',
  receipt_file_id: null,
  payee_name: 'Claimant',
  payee_phone: '0123456789',
  status: 'approved',
  review_note: '',
  reviewer: null,
  reviewer_id: 30,
  payee_verified: false,
  paid_ref: null,
  paid_at: null,
  created_at: '',
  requested_by: { id: 20, name: 'Requester' },
  batch_id: null,
};

describe('individual reimbursement payout eligibility', () => {
  it('excludes the claimant, visitor requester, and approving operator', () => {
    expect(isPayoutEligible(claim, 10)).toBe(false);
    expect(isPayoutEligible(claim, 20)).toBe(false);
    expect(isPayoutEligible(claim, 30)).toBe(false);
    expect(isPayoutEligible(claim, 40)).toBe(true);
  });
});
