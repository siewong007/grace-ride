import { FormEvent, useEffect, useMemo, useState } from 'react';
import { Link, useNavigate, useParams, useSearchParams } from 'react-router-dom';
import { Share2, Trash2 } from 'lucide-react';
import { useAuth } from '../auth';
import { del, post, put, useApi } from '../api';
import {
  Button,
  Card,
  EmptyState,
  ErrorBox,
  Field,
  FileInput,
  IconButton,
  Modal,
  Page,
  PageHeader,
  Pagination,
  Spinner,
  StatusPill,
  useAction,
} from '../components/ui';
import { fmtAgo, rm, SETTLEMENT_STATUS, SHARE_STATUS, toCents, useFormatT } from '../format';
import { StatusHistoryDrawer } from '../components/StatusHistoryDrawer';
import { useTranslation } from 'react-i18next';

interface ShareRow {
  id: number;
  user_id: number;
  name: string;
  amount_cents: number;
  status: string;
  proof_file_id: number | null;
  txn_ref: string;
  paid_date: string | null;
  note: string;
  updated_at: string;
}

interface Settlement {
  id: number;
  event: { id: number; title: string; starts_at: string };
  created_by: { id: number; name: string };
  title: string;
  split_mode: 'equal' | 'custom';
  subsidy_cents: number;
  payee_name: string;
  payee_account: string;
  payee_qr_file_id?: number | null;
  due_date: string | null;
  status: string;
  version: number;
  gross_cents: number;
  total_cents: number;
  items: { id: number; label: string; amount_cents: number; receipt_file_id: number | null }[];
  shares: ShareRow[];
  can_manage: boolean;
  can_delete?: boolean;
  participant_count?: number;
}

interface SettlementSummary {
  id: number;
  title: string;
  event_title: string;
  status: string;
  total_cents: number;
  confirmed: number;
  count: number;
}

interface PaginatedSettlements {
  items: SettlementSummary[];
  total: number;
  page: number;
  page_size: number;
  total_pages: number;
}

export default function Settlements() {
  const { t } = useTranslation('settlements');
  const { can } = useAuth();
  const [params, setParams] = useSearchParams();
  const page = Math.max(1, Number(params.get('page') ?? '1') || 1);
  const pageSize = Number(params.get('limit') ?? '25') || 25;
  const pagingQs = `?page=${page}&limit=${pageSize}`;
  const { data, error, loading, reload } = useApi<PaginatedSettlements | SettlementSummary[]>(
    `/settlements${pagingQs}`,
  );

  const items = Array.isArray(data) ? data : data?.items ?? [];
  const total = Array.isArray(data) ? data.length : data?.total ?? 0;
  const totalPages = Array.isArray(data) ? 1 : data?.total_pages ?? 1;

  return (
    <Page width="medium">
      <div className="stack">
        <PageHeader
          title={t('title')}
          subtitle={t('desc')}
          actions={
            can('settlements', 'create') ? (
              <Button variant="secondary" to="/events?tab=managing">
                {t('fromEvent')}
              </Button>
            ) : undefined
          }
        />

        <ErrorBox error={error} onRetry={reload} />

        {loading ? (
          <Spinner />
        ) : error && !items.length ? null : !items.length ? (
          <EmptyState title={t('none')} />
        ) : (
          <>
            <div className="list list-ruled">
              {items.map((s) => (
                <Link key={s.id} to={`/settlements/${s.id}`} className="item money-row">
                  <div className="grow min-w-0">
                    <div className="bold ellipsis">{s.title}</div>
                    <div className="muted small ellipsis">
                      {s.event_title} · {t('confirmedCount', { confirmed: s.confirmed, count: s.count })}
                    </div>
                  </div>
                  <div className="money-row-side">
                    <span className="money">{rm(s.total_cents)}</span>
                    <StatusPill map={SETTLEMENT_STATUS} status={s.status} />
                  </div>
                </Link>
              ))}
            </div>
            <Pagination
              page={page}
              totalPages={totalPages}
              total={total}
              pageSize={pageSize}
              onPageChange={(p) => {
                const next = new URLSearchParams(params);
                if (p > 1) next.set('page', String(p));
                else next.delete('page');
                setParams(next, { replace: true });
              }}
              onPageSizeChange={(sz) => {
                const next = new URLSearchParams(params);
                if (sz !== 25) next.set('limit', String(sz));
                else next.delete('limit');
                next.delete('page');
                setParams(next, { replace: true });
              }}
            />
          </>
        )}
      </div>
    </Page>
  );
}

interface Signup {
  user_id: number;
  name: string;
  status: string;
  attended: number | null;
}

interface Revision {
  version: number;
  by: string;
  created_at: string;
  reason: string;
}

/** Same split as the server: whole cents, the leftover cents going one each to the first people. */
export function equalSplit(total: number, n: number): number[] {
  if (n <= 0 || total < 0) return [];
  const base = Math.floor(total / n);
  const rem = total % n;
  return Array.from({ length: n }, (_, i) => base + (i < rem ? 1 : 0));
}

export function SettlementForm() {
  const { t } = useTranslation('settlements');
  const ft = useFormatT();
  const { can } = useAuth();
  const { eventId, id } = useParams();
  const nav = useNavigate();
  const { data: existing, reload } = useApi<Settlement>(id ? `/settlements/${id}` : null);
  const evId = eventId ?? existing?.event.id;
  const { data: signups } = useApi<Signup[]>(evId ? `/events/${evId}/signups` : null);
  const { data: event } = useApi<{ title: string }>(evId ? `/events/${evId}` : null);
  const { data: revisions } = useApi<Revision[]>(id ? `/settlements/${id}/revisions` : null);

  const [title, setTitle] = useState('');
  const [items, setItems] = useState([{ label: t('itemLabel'), amount: '', receipt: null as number | null }]);
  const [subsidy, setSubsidy] = useState('0');
  const [mode, setMode] = useState<'equal' | 'custom'>('equal');
  const [selected, setSelected] = useState<number[]>([]);
  const [custom, setCustom] = useState<Record<number, string>>({});
  const [payee, setPayee] = useState({ name: '', account: '' });
  const [payeeQr, setPayeeQr] = useState<number | null>(null);
  const [dueDate, setDueDate] = useState('');
  const [review, setReview] = useState<ShareRow | null>(null);
  // Set once the first save makes a draft, so saving again updates it instead of
  // creating a second bill (say, when publishing is refused over attendance).
  const [draftId, setDraftId] = useState<number | null>(id ? Number(id) : null);
  // After publishing, the server keeps the old version and needs a reason for changes.
  const [reason, setReason] = useState('');
  const isPublished = existing?.status === 'published';

  const { busy, error, run } = useAction();

  useEffect(() => {
    if (existing) {
      setTitle(existing.title);
      setSubsidy(String(existing.subsidy_cents / 100));
      setMode(existing.split_mode);
      setPayee({ name: existing.payee_name, account: existing.payee_account });
      setPayeeQr(existing.payee_qr_file_id ?? null);
      setDueDate(existing.due_date ?? '');
      setItems(
        existing.items.map((it) => ({
          label: it.label,
          amount: String(it.amount_cents / 100),
          receipt: it.receipt_file_id,
        })),
      );
      if (existing.shares) {
        setSelected(existing.shares.map((s) => s.user_id));
        const c: Record<number, string> = {};
        existing.shares.forEach((s) => {
          c[s.user_id] = String(s.amount_cents / 100);
        });
        setCustom(c);
      }
    }
  }, [existing]);

  const addItem = () => setItems([...items, { label: '', amount: '', receipt: null }]);
  const removeItem = (i: number) => setItems(items.filter((_, ix) => ix !== i));
  const subsidyCents = useMemo(() => {
    if (!subsidy.trim()) return 0;
    const c = toCents(subsidy);
    return Number.isFinite(c) ? c : Number.NaN;
  }, [subsidy]);
  const itemsValid = useMemo(
    () =>
      items.length > 0 &&
      items.every((it) => {
        const c = toCents(it.amount);
        return it.label.trim().length > 0 && Number.isFinite(c) && c > 0;
      }),
    [items],
  );
  const total = useMemo(() => {
    if (!Number.isFinite(subsidyCents) || subsidyCents < 0) return Number.NaN;
    return (
      items.reduce((s, it) => {
        const c = toCents(it.amount);
        return s + (Number.isFinite(c) ? c : 0);
      }, 0) - subsidyCents
    );
  }, [items, subsidyCents]);
  const equalAmounts = useMemo(
    () => equalSplit(Number.isFinite(total) ? Math.max(total, 0) : 0, selected.length),
    [total, selected.length],
  );
  const equalFor = (uid: number) => equalAmounts[selected.indexOf(uid)] ?? 0;

  const customSum = useMemo(() => {
    return selected.reduce((sum, uid) => {
      const v = custom[uid];
      const cents = v !== undefined && v !== '' ? toCents(v) : null;
      return sum + (cents !== null && Number.isFinite(cents) && cents >= 0 ? cents : 0);
    }, 0);
  }, [selected, custom]);

  const customValid = useMemo(() => {
    if (mode !== 'custom') return true;
    if (selected.length === 0 || !Number.isFinite(total)) return false;
    for (const uid of selected) {
      const v = custom[uid];
      const cents = v !== undefined && v !== '' ? toCents(v) : null;
      if (cents === null || !Number.isFinite(cents) || cents < 0) return false;
    }
    return customSum === total;
  }, [mode, selected, custom, customSum, total]);

  const save = (publish: boolean) => {
    if (!itemsValid || !Number.isFinite(subsidyCents) || subsidyCents < 0 || !Number.isFinite(total) || total <= 0 || !customValid) return;
    const body = {
      title,
      items: items.map((it) => ({
        label: it.label,
        amount_cents: toCents(it.amount),
        receipt_file_id: it.receipt,
      })),
      subsidy_cents: subsidyCents,
      split_mode: mode,
      payee_name: payee.name,
      payee_account: payee.account,
      payee_qr_file_id: payeeQr,
      due_date: dueDate || null,
      // The server works out an equal split itself; custom amounts are sent as typed.
      participants:
        mode === 'equal'
          ? selected.map((uid) => ({ user_id: uid }))
          : selected.map((uid) => ({ user_id: uid, amount_cents: toCents(custom[uid] || '0') })),
      reason: isPublished ? reason.trim() : undefined,
    };
    const done = isPublished ? t('updated') : publish ? t('billPublished') : t('draftSaved');
    run(async () => {
      let sid = draftId;
      if (sid) {
        await put(`/settlements/${sid}`, body);
      } else {
        if (!evId) throw new Error(t('noEvent'));
        sid = (await post<{ id: number }>(`/events/${evId}/settlements`, body)).id;
        setDraftId(sid);
      }
      if (publish && !isPublished) await post(`/settlements/${sid}/publish`);
      nav(`/settlements/${sid}`);
    }, done);
  };

  const submit = (e: FormEvent) => {
    e.preventDefault();
    save(!isPublished);
  };

  const canSave =
    !!title &&
    !!payee.name &&
    !!payee.account &&
    itemsValid &&
    Number.isFinite(subsidyCents) &&
    subsidyCents >= 0 &&
    selected.length > 0 &&
    Number.isFinite(total) &&
    total > 0 &&
    customValid;
  const confirmedShares = existing ? existing.shares.filter((x) => x.status === 'confirmed').length : 0;

  return (
    <Page width="medium">
      <div className="stack">
        <PageHeader
          title={id ? t('edit') : t('settlementTitle')}
          back={id ? `/settlements/${id}` : '/settlements'}
        />

        <form className="card stack" onSubmit={submit}>
          <div className="form-grid two">
            <Field label={t('titleLabel')}>
              <input
                className="input"
                required
                value={title}
                onChange={(e) => setTitle(e.target.value)}
                placeholder={t('titlePlaceholder')}
              />
            </Field>
            <div className="full">
              <Field label={t('eventLabel')}>
                {event ? (
                  <span className="input">{event.title}</span>
                ) : (
                  <span className="input muted">—</span>
                )}
              </Field>
            </div>
            <Field label={t('subsidyLabel')}>
              <input
                className="input"
                value={subsidy}
                onChange={(e) => setSubsidy(e.target.value)}
                placeholder="0"
              />
            </Field>
            <Field label={t('splitMode')}>
              <select
                className="input"
                value={mode}
                onChange={(e) => setMode(e.target.value as 'equal' | 'custom')}
              >
                <option value="equal">{t('splitEqual')}</option>
                <option value="custom">{t('splitCustom')}</option>
              </select>
            </Field>
            <Field label={t('payeeLabel')}>
              <input
                className="input"
                required
                value={payee.name}
                onChange={(e) => setPayee({ ...payee, name: e.target.value })}
              />
            </Field>
            <Field label={t('payeeAccountLabel')}>
              <input
                className="input"
                required
                value={payee.account}
                onChange={(e) => setPayee({ ...payee, account: e.target.value })}
              />
            </Field>
            <Field label={t('dueDateLabel')}>
              <input
                className="input"
                type="date"
                value={dueDate}
                onChange={(e) => setDueDate(e.target.value)}
              />
            </Field>
            <div className="full row wrap gap-xs items-end">
              <div className="grow">
                <FileInput label={t('payeeQrLabel')} accept="image/*" value={payeeQr} onChange={setPayeeQr} />
              </div>
              {payeeQr !== null && (
                <Button variant="ghost" size="sm" type="button" onClick={() => setPayeeQr(null)}>
                  {t('delete')}
                </Button>
              )}
            </div>
          </div>

          <div className="stack-sm">
            <strong>{t('item')}</strong>
            <div className="list">
              {items.map((it, i) => (
                <div key={i} className="item settlement-item-row">
                  <input
                    className="input grow"
                    value={it.label}
                    onChange={(e) =>
                      setItems(items.map((x, ix) => (ix === i ? { ...x, label: e.target.value } : x)))
                    }
                    placeholder={t('itemLabel')}
                  />
                  <input
                    className="input"
                    type="number"
                    step="0.01"
                    value={it.amount}
                    onChange={(e) =>
                      setItems(items.map((x, ix) => (ix === i ? { ...x, amount: e.target.value } : x)))
                    }
                    placeholder={t('amount')}
                  />
                  <FileInput
                    label={t('receipt')}
                    value={it.receipt}
                    onChange={(rid) =>
                      setItems(items.map((x, ix) => (ix === i ? { ...x, receipt: rid } : x)))
                    }
                  />
                  {items.length > 1 && (
                    <IconButton
                      size="sm"
                      variant="danger"
                      label={t('delete')}
                      icon={<Trash2 size={16} />}
                      onClick={() => removeItem(i)}
                    />
                  )}
                </div>
              ))}
              <Button variant="ghost" size="sm" type="button" onClick={addItem}>
                + {t('item')}
              </Button>
            </div>
          </div>

          <div className="stack-sm">
            <strong>{t('participantsLabel')}</strong>
            {signups ? (
              <div className="grid cols-3">
                {signups.map((s) => (
                  <div key={s.user_id} className="stack-xs">
                    <label className={`check ${selected.includes(s.user_id) ? 'on' : ''}`}>
                      <input
                        type="checkbox"
                        checked={selected.includes(s.user_id)}
                        onChange={() =>
                          setSelected(
                            selected.includes(s.user_id)
                              ? selected.filter((x) => x !== s.user_id)
                              : [...selected, s.user_id],
                          )
                        }
                      />
                      <span>
                        {s.name} {mode === 'equal' && selected.includes(s.user_id) && ` · ${rm(equalFor(s.user_id))}`}
                      </span>
                    </label>
                    {mode === 'custom' && selected.includes(s.user_id) && (
                      <input
                        type="number"
                        step="0.01"
                        min="0"
                        className="input"
                        placeholder="0.00"
                        value={custom[s.user_id] ?? ''}
                        onChange={(e) => setCustom({ ...custom, [s.user_id]: e.target.value })}
                      />
                    )}
                  </div>
                ))}
              </div>
            ) : (
              <div className="muted">{t('loading')}</div>
            )}
            {mode === 'custom' && selected.length > 0 && customSum !== total && (
              <div className="small field-error-msg">
                {t('customMismatch', { sum: rm(customSum), total: rm(Math.max(total, 0)) })}
              </div>
            )}
          </div>

          <div className="row between nowrap">
            <strong>{t('totalLabel')}</strong>
            <strong className="mono">{rm(Math.max(total, 0))}</strong>
          </div>

          {isPublished && (
            <Field label={t('revisionReason')} hint={t('revisionReasonHint')}>
              <input
                className="input"
                required
                value={reason}
                onChange={(e) => setReason(e.target.value)}
              />
            </Field>
          )}

          <ErrorBox error={error} />
          <div className="btn-row">
            {!isPublished && (
              <Button variant="secondary" disabled={busy || !canSave} onClick={() => save(false)}>
                {t('saveDraft')}
              </Button>
            )}
            <Button variant="primary" type="submit" disabled={busy || !canSave || (isPublished && !reason.trim())}>
              {busy ? t('saving') : isPublished ? t('saveChanges') : t('publishBill')}
            </Button>
          </div>
        </form>

        {id && existing && (
          <div className="btn-row">
            {existing.status === 'draft' && (existing.can_delete ?? can('settlements', 'delete')) && (
              <Button
                variant="danger"
                disabled={busy}
                onClick={() =>
                  run(
                    () => del(`/settlements/${existing.id}`).then(() => nav('/settlements')),
                    t('deletedBill'),
                  )
                }
              >
                {t('deleteDraft')}
              </Button>
            )}
            {existing.status === 'published' && (
              <Button
                variant="primary"
                disabled={busy || confirmedShares < existing.shares.length}
                onClick={() =>
                  run(() => post(`/settlements/${existing.id}/close`).then(reload), t('closed'))
                }
              >
                {t('close')}
              </Button>
            )}
          </div>
        )}

        {id && !!revisions?.length && (
          <Card className="stack-sm">
            <h3>{t('revisions')}</h3>
            {revisions.map((r) => (
              <div key={r.version} className="small muted">
                v{r.version} → v{r.version + 1} · {r.by} · {fmtAgo(r.created_at, ft)} · {r.reason}
              </div>
            ))}
          </Card>
        )}

        {id && existing && (
          <Card className="stack">
            <div className="row between nowrap">
              <h3>{existing.can_manage ? t('verifyReceipts') : t('myPayable')}</h3>
              {existing.can_manage && (
                <span className="muted small">
                  {t('confirmedCount', {
                    confirmed: confirmedShares,
                    count: existing.shares.length,
                  })}
                </span>
              )}
            </div>
            {existing.can_manage && <div className="notice info small">{t('receiptHint')}</div>}
            <div className="list">
              {existing.shares.map((x) => (
                <div key={x.id} className="item">
                  <div className="grow min-w-0">
                    <div className="bold ellipsis">
                      {x.name} · <span className="mono">{rm(x.amount_cents)}</span>
                    </div>
                    {x.txn_ref && (
                      <div className="muted tiny">
                        {t('txnRef', { ref: x.txn_ref })}
                        {x.paid_date && ` · ${x.paid_date}`}
                      </div>
                    )}
                    {x.note && <div className="tiny text-accent">{x.note}</div>}
                  </div>
                  <StatusPill map={SHARE_STATUS} status={x.status} />
                  {existing.can_manage && existing.status === 'published' && (
                    <Button variant="secondary" size="sm" onClick={() => setReview(x)}>
                      {t('verify')}
                    </Button>
                  )}
                </div>
              ))}
            </div>
            {!existing.can_manage && (
              <Button variant="primary" block to="/costs">
                {t('payLink')}
              </Button>
            )}
          </Card>
        )}

        {review && (
          <VerifyModal
            share={review}
            onClose={() => setReview(null)}
            onDone={() => {
              setReview(null);
              if (existing) reload();
            }}
          />
        )}
      </div>
    </Page>
  );
}

export function SettlementDetail() {
  const { t } = useTranslation('settlements');
  const { id } = useParams();
  const { can } = useAuth();
  const { data: s, error, reload } = useApi<Settlement>(id ? `/settlements/${id}` : null);
  // A member who only pays shares reaches a bill from My costs and cannot open the bills list.
  const backTo = can('settlements') || can('admin_bills') ? '/settlements' : '/costs';
  if (error) return <Page width="medium"><ErrorBox error={error} onRetry={reload} /></Page>;
  if (!s) return <Spinner />;

  const canEdit = s.can_manage;
  const paidCents = s.shares
    .filter((x) => x.status === 'confirmed')
    .reduce((sum, x) => sum + x.amount_cents, 0);
  const paidPercent =
    s.total_cents > 0 ? Math.min(100, Math.round((paidCents / s.total_cents) * 100)) : 0;

  return (
    <Page width="medium">
      <div className="stack">
        <PageHeader
          title={t('settlementDetail.title', { title: s.title })}
          back={backTo}
          actions={
            <div className="row nowrap gap-sm">
              <StatusPill map={SETTLEMENT_STATUS} status={s.status} />
              <Button
                variant="ghost"
                size="sm"
                icon={<Share2 size={16} />}
                onClick={() => {
                  const text = `${s.title}\n${t('settlementDetail.event')}: ${s.event.title}\n${t('settlementDetail.total')}: ${rm(s.total_cents)}\n${t('settlementDetail.payee')}: ${s.payee_name} (${s.payee_account})`;
                  window.open(`https://wa.me/?text=${encodeURIComponent(text)}`, '_blank', 'noopener,noreferrer');
                }}
              >
                {t('settlementDetail.shareWhatsApp')}
              </Button>
              {canEdit && (
                <Button variant="secondary" to={`/settlements/${s.id}/edit`}>
                  {t('settlementDetail.edit')}
                </Button>
              )}
            </div>
          }
        />

        <Card className="stack">
          <dl className="kv">
            <dt>{t('settlementDetail.event')}</dt>
            <dd>{s.event.title}</dd>
            <dt>{t('settlementDetail.split')}</dt>
            <dd>
              {s.split_mode === 'equal'
                ? t('settlementDetail.equal')
                : t('settlementDetail.custom')}
            </dd>
            <dt>{t('settlementDetail.payee')}</dt>
            <dd>{s.payee_name} · {s.payee_account}</dd>
            {s.payee_qr_file_id && (
              <>
                <dt>{t('payeeQrLabel')}</dt>
                <dd>
                  <img
                    src={`/api/files/${s.payee_qr_file_id}`}
                    alt={t('payeeQrLabel')}
                    style={{ maxWidth: 200, borderRadius: 'var(--radius)', border: '1px solid var(--border)' }}
                  />
                </dd>
              </>
            )}
            <dt>{t('settlementDetail.subsidy')}</dt>
            <dd>{rm(s.subsidy_cents)}</dd>
            <dt>{t('settlementDetail.total')}</dt>
            <dd><strong className="mono">{rm(s.total_cents)}</strong></dd>
          </dl>

          <Card className="stack-sm flat">
            <h3>{t('settlementDetail.items')}</h3>
            <div className="list">
              {s.items.map((it) => (
                <div key={it.id} className="item">
                  <div className="grow">{it.label}</div>
                  <div className="mono bold">{rm(it.amount_cents)}</div>
                </div>
              ))}
            </div>
          </Card>

          <Card className="stack-sm flat">
            <h3>{t('settlementDetail.shares')}</h3>
            <div className="list">
              {s.shares.map((x) => (
                <div key={x.id} className="item">
                  <div className="grow">
                    {x.name} · <span className="mono bold">{rm(x.amount_cents)}</span>
                  </div>
                  <StatusPill map={SHARE_STATUS} status={x.status} />
                </div>
              ))}
            </div>
          </Card>

          <Card className="stack-sm flat">
            <div className="row between nowrap">
              <h3>{t('settlementDetail.history')}</h3>
              {s.version > 1 && <span className="small muted">v{s.version}</span>}
            </div>
            {s.shares.filter((x) => x.status === 'confirmed').length > 0 && (
              <div className="stack-xs">
                <div className="row between small muted">
                  <span>{t('settlementDetail.paidPercent', { percent: paidPercent })}</span>
                  <span className="mono">{rm(paidCents)} / {rm(s.total_cents)}</span>
                </div>
                <div className="bar">
                  <div style={{ width: `${paidPercent}%` }} />
                </div>
              </div>
            )}
          </Card>
          <StatusHistoryDrawer entityType="settlement" entityId={s.id} />
        </Card>
      </div>
    </Page>
  );
}

function VerifyModal({
  share,
  onClose,
  onDone,
}: {
  share: ShareRow;
  onClose: () => void;
  onDone: () => void;
}) {
  const { t } = useTranslation('settlements');
  const [note, setNote] = useState('');
  const { busy, error, run } = useAction();
  const act = (action: string, msg: string) =>
    run(() => post(`/shares/${share.id}/verify`, { action, note }).then(onDone), msg);

  return (
    <Modal title={`${share.name} · ${rm(share.amount_cents)}`} onClose={onClose}>
      {share.proof_file_id ? (
        <a href={`/api/files/${share.proof_file_id}`} target="_blank" rel="noreferrer">
          <img
            className="receipt-thumb"
            src={`/api/files/${share.proof_file_id}`}
            alt={t('proofAlt')}
          />
        </a>
      ) : (
        <p className="muted">{t('noProofYet')}</p>
      )}
      {share.txn_ref && (
        <p>
          {t('txnRefLabel')}
          <strong>{share.txn_ref}</strong>
          {share.paid_date && ` · ${share.paid_date}`}
        </p>
      )}
      <Field label={t('noteLabel')}>
        <input
          className="input"
          value={note}
          onChange={(e) => setNote(e.target.value)}
          placeholder={t('notePlaceholder')}
        />
      </Field>
      <ErrorBox error={error} />
      <div className="btn-row">
        <Button
          variant="primary"
          disabled={busy}
          onClick={() => act('confirm', t('confirmReceivedDone'))}
        >
          {t('confirmReceived')}
        </Button>
        <Button
          variant="secondary"
          disabled={busy}
          onClick={() => act('needs_info', t('returnInfoDone'))}
        >
          {t('returnInfo')}
        </Button>
        {share.status !== 'unpaid' && (
          <Button
            variant="ghost"
            disabled={busy}
            onClick={() => act('reset', t('resetDone'))}
          >
            {t('resetStatus')}
          </Button>
        )}
      </div>
    </Modal>
  );
}
