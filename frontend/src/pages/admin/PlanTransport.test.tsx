import { describe, expect, it, vi, beforeEach } from 'vitest';
import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { MemoryRouter, Route, Routes } from 'react-router-dom';
import { ConfirmProvider } from '../../components/ui';
import PlanTransport from './PlanTransport';
import type { Plan } from './planLogic';
import * as apiMod from '../../api';
import * as authMod from '../../auth';

vi.mock('../../auth', () => ({
  useAuth: vi.fn(),
}));

const planFixture = {
  event: { id: 5, title: 'Sunday Service', starts_at: '2026-11-22T09:00:00', location: 'Church Hall', status: 'published' },
  rides: [
    {
      id: 11,
      status: 'pending_driver',
      pickup_at: '2026-11-22T08:15:00',
      pickup_address: '10 Jalan SS2',
      seats: 1,
      assistance: '',
      driver_id: null,
      area: { id: 1, name: 'SS2' },
      passenger: { id: 20, name: 'Uncle Lim' },
      last: null,
    },
  ],
  drivers: [
    {
      id: 30,
      name: 'Driver Grace',
      carpool: true,
      cap: 4,
      other_seats: 0,
      other_rides: 0,
      area_ids: [1],
      vehicle: { model: 'Innova', plate: 'VAA 1111', seats: 4 },
    },
  ],
};

describe('PlanTransport draft & traffic lead approval', () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it('renders Save Draft and Ask Lead to Approve for traffic group member', async () => {
    (authMod.useAuth as unknown as ReturnType<typeof vi.fn>).mockReturnValue({
      can: () => true,
      me: { id: 2, name: 'Member Bob', roles: ['traffic_member'] },
    });

    vi.spyOn(apiMod, 'useApi').mockReturnValue({
      data: {
        ...planFixture,
        can_approve: false,
        draft: null,
      },
      error: null,
      loading: false,
      refreshing: false,
      reload: vi.fn(),
      setData: vi.fn(),
    });

    const postSpy = vi.spyOn(apiMod, 'post').mockResolvedValue({ ok: true, status: 'draft' });

    render(
      <MemoryRouter initialEntries={['/admin/events/5/plan']}>
        <Routes>
          <Route path="/admin/events/:id/plan" element={<PlanTransport />} />
        </Routes>
      </MemoryRouter>,
    );

    const saveDraftBtn = screen.getByRole('button', { name: /save draft/i });
    const askApprovalBtn = screen.getByRole('button', { name: /ask lead to approve/i });

    expect(saveDraftBtn).toBeInTheDocument();
    expect(askApprovalBtn).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /approve & notify/i })).not.toBeInTheDocument();

    await userEvent.click(saveDraftBtn);
    expect(postSpy).toHaveBeenCalledWith('/admin/events/5/plan/draft', expect.objectContaining({
      assignments: expect.any(Array),
    }));
  });

  it('renders pending approval banner and allows traffic lead to approve or return', async () => {
    (authMod.useAuth as unknown as ReturnType<typeof vi.fn>).mockReturnValue({
      can: () => true,
      me: { id: 18, name: 'Lead Zhang', roles: ['traffic_head'] },
    });

    vi.spyOn(apiMod, 'useApi').mockReturnValue({
      data: {
        ...planFixture,
        can_approve: true,
        draft: {
          status: 'pending_approval',
          assignments: [{ ride_id: 11, driver_id: 30 }],
          submitted_by: { id: 2, name: 'Member Bob' },
          submitted_at: '2026-11-20T10:00:00',
        },
      },
      error: null,
      loading: false,
      refreshing: false,
      reload: vi.fn(),
      setData: vi.fn(),
    });

    const postSpy = vi.spyOn(apiMod, 'post').mockResolvedValue({ ok: true });

    render(
      <MemoryRouter initialEntries={['/admin/events/5/plan']}>
        <Routes>
          <Route path="/admin/events/:id/plan" element={<PlanTransport />} />
        </Routes>
      </MemoryRouter>,
    );

    expect(screen.getAllByText(/pending lead approval/i).length).toBeGreaterThan(0);
    expect(screen.getByText(/Member Bob/)).toBeInTheDocument();

    const returnBtn = screen.getByRole('button', { name: /return for changes/i });
    const approveBtn = screen.getByRole('button', { name: /approve & notify/i });

    expect(returnBtn).toBeInTheDocument();
    expect(approveBtn).toBeInTheDocument();

    await userEvent.click(returnBtn);
    const dialog = screen.getByRole('dialog');
    await userEvent.type(within(dialog).getByLabelText(/return reason or suggestions/i), 'Need to adjust route');
    await userEvent.click(within(dialog).getByRole('button', { name: /return draft/i }));
    expect(postSpy).toHaveBeenCalledWith('/admin/events/5/plan/return', { notes: 'Need to adjust route' });
  });

  it('previews only return riders with initials, zones, cars and seats on the whiteboard', async () => {
    (authMod.useAuth as unknown as ReturnType<typeof vi.fn>).mockReturnValue({
      can: () => true,
      me: { id: 2, name: 'Member Bob', roles: ['traffic_member'] },
    });
    vi.spyOn(apiMod, 'useApi').mockReturnValue({
      data: {
        ...planFixture,
        rides: [
          ...planFixture.rides,
          {
            ...planFixture.rides[0],
            id: 12,
            leg: 'return',
            paired_ride_id: 11,
            passenger: { id: 21, name: 'Catherine Lee (Amanda Tan \u4ee3\u8ba2)' },
            pickup_address: '25 Private Lane',
            assistance: 'Wheelchair assistance',
            notes: 'Gate code 4921',
            driver_id: 30,
            seats: 2,
          },
          {
            ...planFixture.rides[0],
            id: 13,
            leg: 'return',
            passenger: { id: 22, name: 'Cheryl Low' },
            pickup_address: 'Church Hall',
            area: { id: 2, name: 'Church zone' },
            driver_id: null,
          },
        ],
        draft: null,
      },
      error: null,
      loading: false,
      refreshing: false,
      reload: vi.fn(),
      setData: vi.fn(),
    });

    render(
      <MemoryRouter initialEntries={['/admin/events/5/plan']}>
        <Routes>
          <Route path="/admin/events/:id/plan" element={<PlanTransport />} />
        </Routes>
      </MemoryRouter>,
    );
    await userEvent.click(screen.getByRole('button', { name: /return whiteboard/i }));

    const dialog = screen.getByRole('dialog', { name: /return whiteboard/i });
    const table = within(dialog).getByRole('table', { name: /return whiteboard/i });
    const rows = within(table).getAllByRole('row');
    expect(rows).toHaveLength(3);
    expect(rows[1]).toHaveTextContent('C.L. 1');
    expect(rows[1]).toHaveTextContent('SS2');
    expect(rows[1]).toHaveTextContent('Car 1 · D.G.');
    expect(within(rows[1]).getByRole('cell', { name: '2' })).toBeInTheDocument();
    expect(rows[2]).toHaveTextContent('C.L. 2');
    expect(rows[2]).toHaveTextContent('Confirm with driver');
    expect(rows[2]).toHaveTextContent('Unassigned');
    const printButton = within(dialog).getByRole('button', { name: /print or save pdf/i });
    expect(printButton).toBeEnabled();
    const privateDetails = /Uncle Lim|Catherine|Cheryl|Amanda|Private Lane|wheelchair|4921|church hall|church zone|VAA 1111/i;
    expect(dialog).not.toHaveTextContent(privateDetails);

    let printText = '';
    const append = document.body.append.bind(document.body);
    const mockAppend = vi.spyOn(document.body, 'append').mockImplementation((...nodes) => {
      append(...nodes);
      const frame = nodes.find((node): node is HTMLIFrameElement => node instanceof HTMLIFrameElement);
      if (!frame?.contentWindow) return;
      const printWindow = frame.contentWindow;
      vi.spyOn(printWindow, 'focus').mockImplementation(() => {});
      vi.spyOn(printWindow, 'print').mockImplementation(() => {
        printText = frame.contentDocument?.body.textContent ?? '';
        printWindow.dispatchEvent(new Event('afterprint'));
      });
    });
    try {
      await userEvent.click(printButton);
      expect(printText).toContain('Car 1 · D.G.');
      expect(printText).not.toMatch(privateDetails);
      expect(document.querySelector('iframe')).not.toBeInTheDocument();
    } finally {
      mockAppend.mockRestore();
    }
  });

  it('allows traffic group member to export assignment image and view high-quality preview modal', async () => {
    (authMod.useAuth as unknown as ReturnType<typeof vi.fn>).mockReturnValue({
      can: () => true,
      me: { id: 2, name: 'Member Bob', roles: ['traffic_member'] },
    });

    vi.spyOn(apiMod, 'useApi').mockReturnValue({
      data: {
        ...planFixture,
        can_approve: false,
        draft: null,
      },
      error: null,
      loading: false,
      refreshing: false,
      reload: vi.fn(),
      setData: vi.fn(),
    });

    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue({
      fillStyle: '',
      strokeStyle: '',
      lineWidth: 1,
      font: '',
      textAlign: '',
      textBaseline: '',
      fillRect: vi.fn(),
      strokeRect: vi.fn(),
      fillText: vi.fn(),
      beginPath: vi.fn(),
      moveTo: vi.fn(),
      lineTo: vi.fn(),
      arcTo: vi.fn(),
      closePath: vi.fn(),
      fill: vi.fn(),
      stroke: vi.fn(),
      roundRect: vi.fn(),
      scale: vi.fn(),
      save: vi.fn(),
      restore: vi.fn(),
      setLineDash: vi.fn(),
      clip: vi.fn(),
      measureText: vi.fn((str: string) => ({ width: str.length * 8 })),
    } as unknown as CanvasRenderingContext2D);
    vi.spyOn(HTMLCanvasElement.prototype, 'toDataURL').mockReturnValue('data:image/png;base64,mockImageDataUrl');

    render(
      <MemoryRouter initialEntries={['/admin/events/5/plan']}>
        <Routes>
          <Route path="/admin/events/:id/plan" element={<PlanTransport />} />
        </Routes>
      </MemoryRouter>,
    );

    const exportBtn = screen.getByRole('button', { name: /export.*image/i });
    expect(exportBtn).toBeInTheDocument();

    await userEvent.click(exportBtn);

    // Modal opens with preview and action buttons
    expect(screen.getByRole('dialog')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /download image/i })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /copy image/i })).toBeInTheDocument();

    const previewImg = screen.getByRole('img', { name: /export.*image/i });
    expect(previewImg).toHaveAttribute('src', 'data:image/png;base64,mockImageDataUrl');
  });

  it('allows traffic lead to export final assignment image when approved', async () => {
    (authMod.useAuth as unknown as ReturnType<typeof vi.fn>).mockReturnValue({
      can: () => true,
      me: { id: 18, name: 'Lead Zhang', roles: ['traffic_head'] },
    });

    vi.spyOn(apiMod, 'useApi').mockReturnValue({
      data: {
        ...planFixture,
        can_approve: true,
        draft: {
          status: 'approved',
          assignments: [{ ride_id: 11, driver_id: 30 }],
          reviewed_by: { id: 18, name: 'Lead Zhang' },
          reviewed_at: '2026-11-20T11:00:00',
        },
      },
      error: null,
      loading: false,
      refreshing: false,
      reload: vi.fn(),
      setData: vi.fn(),
    });

    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue({
      fillStyle: '',
      strokeStyle: '',
      lineWidth: 1,
      font: '',
      textAlign: '',
      textBaseline: '',
      fillRect: vi.fn(),
      strokeRect: vi.fn(),
      fillText: vi.fn(),
      beginPath: vi.fn(),
      moveTo: vi.fn(),
      lineTo: vi.fn(),
      arcTo: vi.fn(),
      closePath: vi.fn(),
      fill: vi.fn(),
      stroke: vi.fn(),
      roundRect: vi.fn(),
      scale: vi.fn(),
      save: vi.fn(),
      restore: vi.fn(),
      setLineDash: vi.fn(),
      clip: vi.fn(),
      measureText: vi.fn((str: string) => ({ width: str.length * 8 })),
    } as unknown as CanvasRenderingContext2D);
    vi.spyOn(HTMLCanvasElement.prototype, 'toDataURL').mockReturnValue('data:image/png;base64,mockApprovedDataUrl');

    render(
      <MemoryRouter initialEntries={['/admin/events/5/plan']}>
        <Routes>
          <Route path="/admin/events/:id/plan" element={<PlanTransport />} />
        </Routes>
      </MemoryRouter>,
    );

    const exportBtn = screen.getByRole('button', { name: /export.*image/i });
    expect(exportBtn).toBeInTheDocument();

    await userEvent.click(exportBtn);

    expect(screen.getByRole('dialog')).toBeInTheDocument();
    const previewImg = screen.getByRole('img', { name: /export.*image/i });
    expect(previewImg).toHaveAttribute('src', 'data:image/png;base64,mockApprovedDataUrl');
  });

  it('shows read-only lock banner when locked by another member and lets Lead take over editing', async () => {
    (authMod.useAuth as unknown as ReturnType<typeof vi.fn>).mockReturnValue({
      can: () => true,
      me: { id: 18, name: 'Lead Zhang', roles: ['traffic_head'] },
    });

    vi.spyOn(apiMod, 'useApi').mockReturnValue({
      data: {
        ...planFixture,
        can_approve: true,
        drafts: [
          {
            id: 7,
            version: 1,
            label: 'Sunday Draft',
            status: 'draft',
            assignments: [{ ride_id: 11, driver_id: 30 }],
            visitors: [],
            locked_by: { id: 2, name: 'Member Bob' },
            lock_expires_at: '2099-01-01T12:00:00',
            lock_is_mine: false,
          },
        ],
        draft: {
          id: 7,
          version: 1,
          label: 'Sunday Draft',
          status: 'draft',
          assignments: [{ ride_id: 11, driver_id: 30 }],
          visitors: [],
          locked_by: { id: 2, name: 'Member Bob' },
          lock_expires_at: '2099-01-01T12:00:00',
          lock_is_mine: false,
        },
      },
      error: null,
      loading: false,
      refreshing: false,
      reload: vi.fn(),
      setData: vi.fn(),
    });

    const postSpy = vi.spyOn(apiMod, 'post').mockResolvedValue({ ok: true });

    render(
      <MemoryRouter initialEntries={['/admin/events/5/plan?draft=7']}>
        <Routes>
          <Route path="/admin/events/:id/plan" element={<PlanTransport />} />
        </Routes>
      </MemoryRouter>,
    );

    expect(screen.getByText(/currently locked by Member Bob/i)).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /save draft/i })).toBeDisabled();

    const takeoverBtn = screen.getByRole('button', { name: /take over editing/i });
    await userEvent.click(takeoverBtn);
    expect(postSpy).toHaveBeenCalledWith('/admin/events/5/plan/drafts/7/lock', { force: true });
  });

  it('enables Approve & notify on zero-diff pending draft and shows Lead diff summary', async () => {
    (authMod.useAuth as unknown as ReturnType<typeof vi.fn>).mockReturnValue({
      can: () => true,
      me: { id: 18, name: 'Lead Zhang', roles: ['traffic_head'] },
    });

    vi.spyOn(apiMod, 'useApi').mockReturnValue({
      data: {
        ...planFixture,
        can_approve: true,
        drafts: [
          {
            id: 9,
            version: 1,
            label: '',
            status: 'pending_approval',
            assignments: [{ ride_id: 11, driver_id: null }],
            visitors: [],
            submitted_by: { id: 2, name: 'Member Bob' },
            submitted_at: '2026-11-20T10:00:00',
          },
        ],
        draft: {
          id: 9,
          version: 1,
          label: '',
          status: 'pending_approval',
          assignments: [{ ride_id: 11, driver_id: null }],
          visitors: [],
          submitted_by: { id: 2, name: 'Member Bob' },
          submitted_at: '2026-11-20T10:00:00',
        },
      },
      error: null,
      loading: false,
      refreshing: false,
      reload: vi.fn(),
      setData: vi.fn(),
    });

    const postSpy = vi.spyOn(apiMod, 'post').mockResolvedValue({ ok: true });

    render(
      <ConfirmProvider>
        <MemoryRouter initialEntries={['/admin/events/5/plan?draft=9']}>
          <Routes>
            <Route path="/admin/events/:id/plan" element={<PlanTransport />} />
          </Routes>
        </MemoryRouter>
      </ConfirmProvider>,
    );

    expect(screen.getByText(/changes ready for lead approval/i)).toBeInTheDocument();
    expect(screen.getByText(/no ride assignment changes/i)).toBeInTheDocument();
    const approveBtn = screen.getByRole('button', { name: /approve & notify \(0\)/i });
    expect(approveBtn).toBeEnabled();

    await userEvent.click(approveBtn);
    const dialog = screen.getByRole('dialog');
    await userEvent.click(within(dialog).getByRole('button', { name: /^approve$/i }));
    expect(postSpy).toHaveBeenCalledWith('/admin/events/5/plan/approve', { draft_id: 9, changes: [] });
  });

  it('supports draft version switcher, creating a new draft, and draft visitors for traffic member', async () => {
    (authMod.useAuth as unknown as ReturnType<typeof vi.fn>).mockReturnValue({
      can: () => true,
      me: { id: 2, name: 'Member Bob', roles: ['traffic_member'] },
    });

    const boardData = {
      ...planFixture,
      can_approve: false,
      drafts: [
        {
          id: 12,
          version: 1,
          label: 'Plan A',
          status: 'draft',
          assignments: [{ ride_id: 11, driver_id: 30 }],
          visitors: [],
          created_by: { id: 2, name: 'Member Bob' },
        },
      ],
      draft: {
        id: 12,
        version: 1,
        label: 'Plan A',
        status: 'draft',
        assignments: [{ ride_id: 11, driver_id: 30 }],
        visitors: [],
        created_by: { id: 2, name: 'Member Bob' },
      },
      visitors: [],
    };
    vi.spyOn(apiMod, 'useApi').mockImplementation(((path: string | null) =>
      path === '/areas'
        ? { data: [{ id: 1, name: 'SS2', active: true }], error: null, loading: false, refreshing: false, reload: vi.fn(), setData: vi.fn() }
        : { data: boardData, error: null, loading: false, refreshing: false, reload: vi.fn(), setData: vi.fn() }) as unknown as typeof apiMod.useApi);

    const postSpy = vi.spyOn(apiMod, 'post').mockResolvedValue({ ok: true, draft: { id: 13, version: 2 } });

    render(
      <MemoryRouter initialEntries={['/admin/events/5/plan?draft=12']}>
        <Routes>
          <Route path="/admin/events/:id/plan" element={<PlanTransport />} />
        </Routes>
      </MemoryRouter>,
    );

    expect(screen.getByRole('button', { name: /v1 · Plan A/i })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Live' })).toBeInTheDocument();
    // Empty visitors starts collapsed behind filter chip; expanding lets member add a visitor in draftMode.
    await userEvent.click(screen.getByRole('button', { name: /visitors \(0\)/i }));
    await userEvent.click(screen.getByRole('button', { name: 'Add visitor' }));
    const visitorDlg = screen.getByRole('dialog');
    await userEvent.type(within(visitorDlg).getByLabelText('Name'), 'Draft Guest');
    await userEvent.click(within(visitorDlg).getByRole('button', { name: 'Add visitor' }));
    expect(screen.getByText('Draft Guest')).toBeInTheDocument();
    expect(postSpy).not.toHaveBeenCalledWith('/admin/events/5/plan/visitors', expect.anything());

    // Member can create a new draft version.
    await userEvent.click(screen.getByRole('button', { name: /new draft/i }));
    const newDraftDlg = screen.getByRole('dialog');
    await userEvent.type(within(newDraftDlg).getByLabelText(/label/i), 'Plan B');
    await userEvent.click(within(newDraftDlg).getByRole('button', { name: /create draft/i }));
    expect(postSpy).toHaveBeenCalledWith('/admin/events/5/plan/drafts', expect.objectContaining({
      label: 'Plan B',
    }));
  });

  it('shows the real assignment through withdraw, substitute assignment, and confirmation snapshots', async () => {
    (authMod.useAuth as unknown as ReturnType<typeof vi.fn>).mockReturnValue({
      can: () => true,
      me: { id: 7005, name: 'Synthetic Coordinator', roles: ['traffic_head'] },
    });

    const originalDriver = {
      id: 7003,
      name: 'Original Driver',
      carpool: true,
      cap: 4,
      other_seats: 0,
      other_rides: 0,
      other_outbound_seats: 0,
      other_outbound_rides: 0,
      other_return_seats: 0,
      other_return_rides: 0,
      area_ids: [1],
      drive_group_ids: [],
      vehicle: { model: 'Synthetic', plate: 'SYN 0', seats: 5, wheelchair_ok: false, low_step: false, child_seat: false },
    };
    const substitute = {
      id: 7004,
      name: 'Synthetic Substitute',
      carpool: false,
      cap: 1,
      other_seats: 0,
      other_rides: 0,
      other_outbound_seats: 0,
      other_outbound_rides: 0,
      other_return_seats: 0,
      other_return_rides: 0,
      area_ids: [1],
      drive_group_ids: [],
      vehicle: { model: 'Synthetic', plate: 'SYN 1', seats: 2, wheelchair_ok: false, low_step: false, child_seat: false },
    };
    const makePlan = (status: string, driverId: number | null): Plan => ({
      event: {
        id: 7001,
        title: 'After-start return test',
        starts_at: '2026-11-29T10:00:00',
        location: 'Synthetic Hall',
        status: 'published',
      },
      rides: [{
        id: 99001,
        passenger: { id: 7002, name: 'Synthetic Rider' },
        seats: 1,
        area: { id: 1, name: 'Synthetic Area' },
        pickup_at: '2026-11-29T11:30:00',
        pickup_address: 'Synthetic return pickup',
        assistance: '',
        notes: '',
        status,
        driver_id: driverId,
        leg: 'return',
        paired_ride_id: null,
        match_group_id: null,
        reimbursement_excluded: false,
        last: null,
      }],
      drivers: [originalDriver, substitute],
      draft: null,
      drafts: [],
      can_approve: false,
      visitors: [],
    });
    const snapshots = [
      { label: 'original assigned', status: 'confirmed', driverId: 7003, expectedCar: 'Car 1 · O.D.' },
      { label: 'after original withdraws', status: 'pending_driver', driverId: null, expectedCar: 'Unassigned' },
      { label: 'substitute assigned with one seat', status: 'pending_driver_confirm', driverId: 7004, expectedCar: 'Car 2 · S.S.' },
      { label: 'after substitute confirms', status: 'confirmed', driverId: 7004, expectedCar: 'Car 2 · S.S.' },
    ] as const;
    let currentPlan = makePlan(snapshots[0].status, snapshots[0].driverId);
    const useApiSpy = vi.spyOn(apiMod, 'useApi').mockImplementation(() => ({
      data: currentPlan,
      error: null,
      loading: false,
      refreshing: false,
      reload: vi.fn(),
      setData: vi.fn(),
    }));

    const renderPage = () => (
      <MemoryRouter initialEntries={['/admin/events/7001/plan']}>
        <Routes>
          <Route path="/admin/events/:id/plan" element={<PlanTransport />} />
        </Routes>
      </MemoryRouter>
    );
    const view = render(renderPage());
    expect(useApiSpy).toHaveBeenCalledWith('/admin/events/7001/plan');
    await userEvent.click(screen.getByRole('button', { name: /return whiteboard/i }));

    for (const [index, snapshot] of snapshots.entries()) {
      if (index > 0) {
        currentPlan = makePlan(snapshot.status, snapshot.driverId);
        view.rerender(renderPage());
      }
      const dialog = screen.getByRole('dialog', { name: /return whiteboard/i });
      const table = within(dialog).getByRole('table', { name: /return whiteboard/i });
      const riderRow = within(table).getAllByRole('row')[1];
      await waitFor(() => {
        expect(riderRow).toHaveTextContent('S.R.');
        expect(riderRow).toHaveTextContent(snapshot.expectedCar);
        expect(riderRow).toHaveTextContent('Confirm with driver');
        expect(within(riderRow).getByRole('cell', { name: '1' })).toBeInTheDocument();
      });
    }
    expect(currentPlan.rides[0].status).toBe('confirmed');
    expect(currentPlan.rides[0].driver_id).toBe(7004);
  });

  it('runs WASM auto-arrange scenarios and lets planners apply a scenario from DiagnosisDrawerModal', async () => {
    (authMod.useAuth as unknown as ReturnType<typeof vi.fn>).mockReturnValue({
      can: () => true,
      me: { id: 1, name: 'Admin', roles: ['admin'] },
    });

    vi.spyOn(apiMod, 'useApi').mockReturnValue({
      data: {
        ...planFixture,
        can_approve: true,
        draft: null,
        visitors: [],
      },
      error: null,
      loading: false,
      refreshing: false,
      reload: vi.fn(),
      setData: vi.fn(),
    });

    render(
      <ConfirmProvider>
        <MemoryRouter initialEntries={['/admin/events/5/plan']}>
          <Routes>
            <Route path="/admin/events/:id/plan" element={<PlanTransport />} />
          </Routes>
        </MemoryRouter>
      </ConfirmProvider>,
    );

    const strategySelect = screen.getByLabelText(/arrange mode/i);
    await userEvent.selectOptions(strategySelect, 'min_cars');
    expect((strategySelect as HTMLSelectElement).value).toBe('min_cars');

    await userEvent.click(screen.getByRole('button', { name: /auto-arrange/i }));

    const diagDialog = await screen.findByRole('dialog', { name: /auto-arrange insights/i });
    const scenarioBtn = await within(diagDialog).findByRole('button', { name: /shortest detour/i });
    await userEvent.click(scenarioBtn);

    await waitFor(() =>
      expect((strategySelect as HTMLSelectElement).value).toBe('min_detour'),
    );
  });

  it('displays Smart Rescue summary and lets planner apply 1-click Rescue Chips in DiagnosisDrawerModal', async () => {
    (authMod.useAuth as unknown as ReturnType<typeof vi.fn>).mockReturnValue({
      can: () => true,
      me: { id: 1, name: 'Admin', roles: ['admin'] },
    });

    vi.spyOn(apiMod, 'useApi').mockReturnValue({
      data: {
        event: { id: 15, title: 'Sunday Service', starts_at: '2026-11-22T09:00:00', location: 'Church Hall', status: 'published' },
        rides: [
          {
            id: 101,
            status: 'pending_driver',
            pickup_at: '2026-11-22T08:15:00',
            pickup_address: '10 Jalan SS2',
            seats: 2,
            assistance: 'low step',
            driver_id: null,
            leg: 'outbound',
            match_group_id: 1,
            area: { id: 1, name: 'SS2' },
            passenger: { id: 1001, name: 'Auntie Mei' },
            last: { driver_id: 10, driver_name: 'D10', times: 5, at: '2026-11-01' },
          },
          {
            id: 102,
            status: 'pending_driver',
            pickup_at: '2026-11-22T08:15:00',
            pickup_address: '12 Jalan SS2',
            seats: 2,
            assistance: 'low step',
            driver_id: null,
            leg: 'outbound',
            match_group_id: 2,
            area: { id: 1, name: 'SS2' },
            passenger: { id: 1002, name: 'Bro Lim' },
            last: { driver_id: 20, driver_name: 'D20', times: 5, at: '2026-11-01' },
          },
          {
            id: 103,
            status: 'pending_driver',
            pickup_at: '2026-11-22T08:15:00',
            pickup_address: '14 Jalan SS2',
            seats: 3,
            assistance: '',
            driver_id: null,
            leg: 'outbound',
            match_group_id: 1,
            area: { id: 1, name: 'SS2' },
            passenger: { id: 1003, name: 'Family Tan' },
            last: null,
          },
          {
            id: 104,
            status: 'pending_driver',
            pickup_at: '2026-11-22T08:15:00',
            pickup_address: '16 Jalan SS2',
            seats: 1,
            assistance: '',
            driver_id: null,
            leg: 'outbound',
            match_group_id: 3,
            area: { id: 1, name: 'SS2' },
            passenger: { id: 1004, name: 'Sis Grace' },
            last: null,
          },
        ],
        drivers: [
          { id: 10, name: 'Driver A', carpool: true, cap: 3, other_seats: 0, other_rides: 0, area_ids: [1], drive_group_ids: [1], vehicle: { model: 'Car', plate: 'A', seats: 4 } },
          { id: 20, name: 'Driver B', carpool: true, cap: 2, other_seats: 0, other_rides: 0, area_ids: [1], drive_group_ids: [1, 2], vehicle: { model: 'Car', plate: 'B', seats: 3 } },
          { id: 30, name: 'Driver C', carpool: true, cap: 2, other_seats: 0, other_rides: 0, area_ids: [9], drive_group_ids: [2], vehicle: { model: 'Car', plate: 'C', seats: 3 } },
          { id: 40, name: 'Driver Spare', carpool: true, cap: 3, other_seats: 0, other_rides: 0, area_ids: [1], drive_group_ids: [9], vehicle: { model: 'Car', plate: 'D', seats: 4 } },
        ],
        can_approve: true,
        draft: null,
        visitors: [],
      } as unknown as Plan & { can_approve: boolean; draft: null; visitors: [] },
      error: null,
      loading: false,
      refreshing: false,
      reload: vi.fn(),
      setData: vi.fn(),
    });

    render(
      <ConfirmProvider>
        <MemoryRouter initialEntries={['/admin/events/15/plan']}>
          <Routes>
            <Route path="/admin/events/:id/plan" element={<PlanTransport />} />
          </Routes>
        </MemoryRouter>
      </ConfirmProvider>,
    );

    await userEvent.click(screen.getByRole('button', { name: /auto-arrange/i }));
    const diagDialog = await screen.findByRole('dialog', { name: /auto-arrange insights/i });
    expect(within(diagDialog).getByText(/Smart Rescue rebalanced cars/i)).toBeInTheDocument();
    expect(within(diagDialog).getByText(/out-of-group driver has spare seats/i)).toBeInTheDocument();

    const rescueBtn = within(diagDialog).getByRole('button', { name: /Assign Driver Spare/i });
    await userEvent.click(rescueBtn);
    await waitFor(() => {
      expect(within(diagDialog).queryByRole('button', { name: /Assign Driver Spare/i })).not.toBeInTheDocument();
    });
  });
});
