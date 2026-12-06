import { useState } from 'react';
import { ChevronDown, ChevronUp, History } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { useApi } from '../api';
import { useAuth } from '../auth';
import { fmtDateTime } from '../format';
import { CardSkeleton, ErrorBox, Pill } from './ui';

export interface StatusHistoryEntry {
  id: number;
  entity_type: string;
  entity_id: number;
  from_status: string | null;
  to_status: string;
  changed_by: number | null;
  changed_by_name?: string | null;
  reason: string;
  changed_at: string;
}

export function StatusHistoryDrawer({
  entityType,
  entityId,
  label,
}: {
  entityType: 'ride' | 'event' | 'reimbursement' | 'settlement';
  entityId: number | string | undefined;
  label?: string;
}) {
  const { t } = useTranslation('common');
  const auth = useAuth();
  const can = auth?.can;
  const [open, setOpen] = useState(false);

  const canView =
    !!can &&
    ((entityType === 'ride' && (can('admin_rides', 'view') || can('admin_plan', 'view'))) ||
      (entityType === 'event' && (can('admin_events', 'view') || can('admin_dashboard', 'view'))) ||
      (entityType === 'reimbursement' &&
        (can('admin_reimb_review', 'view') || can('admin_reimb_pay', 'view'))) ||
      (entityType === 'settlement' && can('admin_bills', 'view')));

  const history = useApi<{ items: StatusHistoryEntry[] } | StatusHistoryEntry[]>(
    open && canView && entityId != null
      ? `/admin/workflow/history/${entityType}/${entityId}`
      : null,
  );

  if (!canView || entityId == null) return null;

  const heading = label || t('statusHistory');
  const rows: StatusHistoryEntry[] = Array.isArray(history.data)
    ? history.data
    : history.data?.items ?? [];

  return (
    <div className="card flat" style={{ padding: '0.75rem 1rem' }}>
      <button
        type="button"
        className="btn ghost sm"
        style={{ width: '100%', justifyContent: 'space-between', padding: '0.25rem 0' }}
        aria-expanded={open}
        onClick={() => setOpen((v) => !v)}
      >
        <span className="row gap-xs items-center">
          <History size={16} aria-hidden="true" />
          <strong>{heading}</strong>
        </span>
        {open ? <ChevronUp size={16} aria-hidden="true" /> : <ChevronDown size={16} aria-hidden="true" />}
      </button>
      {open && (
        <div className="stack-xs" style={{ marginTop: '0.75rem' }}>
          {history.loading && <CardSkeleton count={1} />}
          {history.error && <ErrorBox error={history.error} onRetry={history.reload} />}
          {!history.loading && !history.error && rows.length === 0 && (
            <p className="muted tiny no-margin">
              {t('noStatusHistory')}
            </p>
          )}
          {rows.map((r) => (
            <div
              key={r.id}
              className="row between wrap gap-xs small"
              style={{ borderTop: '1px solid var(--border-soft)', paddingTop: '0.45rem' }}
            >
              <div className="row wrap gap-xs items-center">
                {r.from_status && <Pill tone="neutral">{r.from_status}</Pill>}
                {r.from_status && <span aria-hidden="true">→</span>}
                <Pill tone="info">{r.to_status}</Pill>
                {r.changed_by_name && <span className="muted">· {r.changed_by_name}</span>}
                {r.reason && <span className="muted">· {r.reason}</span>}
              </div>
              <span className="muted tiny">{fmtDateTime(r.changed_at)}</span>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
