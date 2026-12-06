import { beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import i18n from '../../i18n';
import { ConfirmProvider } from '../../components/ui';
import CodeSetupPanel from './CodeSetupPanel';

const mocks = vi.hoisted(() => ({
  post: vi.fn(),
  put: vi.fn(),
  del: vi.fn(),
  reload: vi.fn(),
  can: vi.fn(() => true),
}));

vi.mock('../../auth', () => ({
  useAuth: () => ({ can: mocks.can }),
}));

const sampleCodes = {
  etag: '"abc123"',
  groups: [
    {
      group_key: 'event_kind',
      name_en: 'Event Categories',
      name_zh: 'Event Categories (ZH)',
      name_ms: 'Kategori Acara',
      description_en: 'Activity types for church events.',
      description_zh: 'Event Categories desc (ZH).',
      is_system: false,
      allow_custom: true,
      allow_deactivate: true,
    },
    {
      group_key: 'ride_status',
      name_en: 'Ride Lifecycle Statuses',
      name_zh: 'Ride Statuses (ZH)',
      name_ms: 'Status Perjalanan',
      description_en: 'System-enforced ride states.',
      description_zh: 'System-enforced ride states (ZH).',
      is_system: true,
      allow_custom: false,
      allow_deactivate: false,
    },
  ],
  items: {
    event_kind: [
      {
        group_key: 'event_kind',
        code: 'badminton',
        label_en: 'Badminton',
        label_zh: 'Badminton (ZH)',
        label_ms: 'Badminton',
        description_en: '',
        description_zh: '',
        icon: 'badminton',
        color_token: 'primary',
        sort_order: 10,
        is_default: false,
        is_active: true,
        is_system: false,
        updated_at: '2026-12-05T10:00:00',
      },
    ],
    ride_status: [
      {
        group_key: 'ride_status',
        code: 'confirmed',
        label_en: 'Confirmed',
        label_zh: 'Confirmed (ZH)',
        label_ms: 'Disahkan',
        description_en: '',
        description_zh: '',
        icon: '',
        color_token: 'success',
        sort_order: 50,
        is_default: false,
        is_active: true,
        is_system: true,
        updated_at: '2026-12-05T10:00:00',
      },
    ],
  },
};

const sampleFlags = {
  flags: [
    {
      flag_key: 'feature.auto_arrange',
      enabled: true,
      label_en: 'Auto-Arrange Event Transport',
      label_zh: 'Auto-Arrange (ZH)',
      description_en: 'Automatic pairing on planning board.',
      description_zh: 'Automatic pairing (ZH).',
      rollout_group_ids: [],
      updated_at: '2026-12-05T10:00:00',
    },
  ],
};

vi.mock('../../api', () => ({
  post: mocks.post,
  put: mocks.put,
  del: mocks.del,
  useApi: (path: string | null) => ({
    data:
      path === '/admin/codes'
        ? sampleCodes
        : path === '/admin/settings/features'
          ? sampleFlags
          : null,
    loading: false,
    error: null,
    reload: mocks.reload,
  }),
  can: vi.fn(() => true),
}));

vi.mock('../../auth', () => ({
  useAuth: () => ({ can: mocks.can }),
}));

beforeAll(async () => {
  await i18n.changeLanguage('en');
});

beforeEach(() => {
  mocks.post.mockReset().mockResolvedValue({ ok: true });
  mocks.put.mockReset().mockResolvedValue({ ok: true });
  mocks.del.mockReset().mockResolvedValue({ ok: true });
  mocks.reload.mockReset();
  mocks.can.mockReset().mockReturnValue(true);
});

const renderPanel = () =>
  render(
    <ConfirmProvider>
      <CodeSetupPanel />
    </ConfirmProvider>,
  );

describe('CodeSetupPanel', () => {
  it('adds a custom code item on an extensible group and toggles active state', async () => {
    renderPanel();
    expect(screen.getByText('Badminton')).toBeInTheDocument();
    expect(screen.getByText('Admin extensible')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: /Add code/i }));
    fireEvent.change(screen.getByLabelText(/Code key/i), { target: { value: 'fellowship' } });
    fireEvent.change(screen.getByLabelText(/English label/i), { target: { value: 'Fellowship' } });
    fireEvent.change(screen.getByLabelText(/Chinese label/i), { target: { value: 'Fellowship (ZH)' } });
    fireEvent.click(screen.getByRole('button', { name: 'Save' }));

    await waitFor(() =>
      expect(mocks.post).toHaveBeenCalledWith('/admin/codes/event_kind/items', {
        code: 'fellowship',
        label_en: 'Fellowship',
        label_zh: 'Fellowship (ZH)',
        label_ms: '',
        sort_order: 50,
        is_default: false,
        is_active: true,
      }),
    );

    await waitFor(() => expect(screen.getByRole('button', { name: 'Deactivate' })).toBeEnabled());
    fireEvent.click(screen.getByRole('button', { name: 'Deactivate' }));
    await waitFor(() =>
      expect(mocks.put).toHaveBeenCalledWith('/admin/codes/event_kind/items/badminton', {
        label_en: 'Badminton',
        label_zh: 'Badminton (ZH)',
        label_ms: 'Badminton',
        sort_order: 10,
        is_default: false,
        is_active: false,
      }),
    );
  });

  it('hides Add/Deactivate/Delete controls on system-locked groups and toggles feature flags', async () => {
    renderPanel();
    fireEvent.click(screen.getByRole('tab', { name: /Ride Lifecycle Statuses/i }));
    expect(screen.getByText('System workflow locked')).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /Add code/i })).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /Deactivate/i })).not.toBeInTheDocument();

    const flagBtn = screen.getByRole('button', { name: 'Enabled' });
    fireEvent.click(flagBtn);
    await waitFor(() =>
      expect(mocks.put).toHaveBeenCalledWith('/admin/settings/features/feature.auto_arrange', {
        enabled: false,
      }),
    );
  });

  it('renders read-only when admin_settings:update permission is absent', async () => {
    mocks.can.mockReturnValue(false);
    renderPanel();
    expect(screen.queryByRole('button', { name: /Add code/i })).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /Deactivate/i })).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Enabled' })).toBeDisabled();
  });
});
