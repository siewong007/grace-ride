import { beforeAll, beforeEach, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import i18n from '../../i18n';
import AdminReimbursements from './Reimbursements';

const mocks = vi.hoisted(() => ({ canPay: false }));

vi.mock('../../api', () => ({
  del: vi.fn(),
  post: vi.fn(),
  useApi: (path: string | null) => ({
    data: path?.startsWith('/reimbursements/batches')
      ? [{
          id: 47,
          month: '2026-11',
          title: 'November payout',
          total_cents: 3200,
          claim_count: 1,
          status: 'open',
          paid_ref: '',
          created_by: 'Batch maker',
          created_by_id: 11,
          paid_by: null,
          paid_at: null,
          can_pay: mocks.canPay,
        }]
      : path?.startsWith('/reimbursements?')
        ? { items: [], total: 0, page: 1, page_size: 25, total_pages: 1 }
        : [],
    loading: false,
    error: null,
    reload: vi.fn(),
  }),
}));

vi.mock('../../auth', () => ({
  useAuth: () => ({ can: () => true, me: { id: 99, roles: ['superadmin'], status: 'active' } }),
}));

vi.mock('../../staffNav', () => ({
  ADMIN_HOME: '/admin/menu',
  useStaffNav: () => ({ counts: null }),
}));

beforeAll(async () => {
  await i18n.changeLanguage('en');
});

beforeEach(() => {
  mocks.canPay = false;
});

const renderPayouts = () => render(
  <MemoryRouter initialEntries={['/admin/reimbursements?tab=payout']}>
    <AdminReimbursements />
  </MemoryRouter>,
);

it('keeps an open batch visible but hides Pay when the current user is ineligible', () => {
  renderPayouts();

  expect(screen.getByText('November payout')).toBeInTheDocument();
  expect(screen.getByRole('button', { name: 'Batch CSV' })).toBeInTheDocument();
  expect(screen.getByRole('button', { name: 'Cancel batch' })).toBeInTheDocument();
  expect(screen.queryByRole('button', { name: 'Mark batch paid' })).not.toBeInTheDocument();
});

it('shows Pay when the server marks the current user eligible', () => {
  mocks.canPay = true;
  renderPayouts();

  expect(screen.getByRole('button', { name: 'Mark batch paid' })).toBeInTheDocument();
});

it('closes transfer instructions when a refresh revokes batch eligibility', () => {
  mocks.canPay = true;
  const view = renderPayouts();
  fireEvent.click(screen.getByRole('button', { name: 'Mark batch paid' }));
  expect(screen.getByRole('dialog')).toBeInTheDocument();

  mocks.canPay = false;
  view.rerender(
    <MemoryRouter initialEntries={['/admin/reimbursements?tab=payout']}>
      <AdminReimbursements />
    </MemoryRouter>,
  );
  expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
});
