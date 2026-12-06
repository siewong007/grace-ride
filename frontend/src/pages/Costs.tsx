import { useState } from 'react';
import { Link } from 'react-router-dom';
import { Copy, QrCode, Sparkles, Upload } from 'lucide-react';
import { post, useApi } from '../api';
import { useAuth } from '../auth';
import {
  BackToTop,
  Button,
  Card,
  EmptyState,
  ErrorBox,
  Field,
  FileInput,
  Modal,
  Page,
  PageHeader,
  Spinner,
  StatusPill,
  useAction,
  useToast,
} from '../components/ui';
import { fmtDateTime, fmtDay, rm, SHARE_STATUS, todayStr, useFormatT } from '../format';
import { useTranslation } from 'react-i18next';

interface Share {
  id: number;
  settlement_id: number;
  title: string;
  event_title: string;
  amount_cents: number;
  status: string;
  payee_name: string;
  payee_account: string;
  payee_qr_file_id?: number | null;
  due_date: string | null;
  note: string;
  txn_ref: string;
  proof_file_id: number | null;
}

export default function Costs() {
  const { t } = useTranslation('costs');
  const ft = useFormatT();
  const { can } = useAuth();
  const { data, error, loading, reload } = useApi<Share[]>('/me/shares');
  const toast = useToast();
  const [paying, setPaying] = useState<Share | null>(null);
  const [showCount, setShowCount] = useState(10);
  const owing = data?.filter((s) => s.status !== 'confirmed') ?? [];
  const done = data?.filter((s) => s.status === 'confirmed') ?? [];
  const visibleDone = done.slice(0, showCount);
  const hasMoreDone = done.length > showCount;

  const copyAccount = (share: Share) => {
    navigator.clipboard?.writeText(share.payee_account);
    toast.success(t('copied'));
  };

  const copyAmount = (share: Share) => {
    navigator.clipboard?.writeText((share.amount_cents / 100).toFixed(2));
    toast.success(t('copiedAmount'));
  };

  const [showQrId, setShowQrId] = useState<number | null>(null);

  return (
    <Page width="medium">
      <div className="stack">
        <PageHeader title={t('title')} subtitle={t('desc')} back="/me" />

        <ErrorBox error={error} onRetry={reload} />

        {loading ? (
          <Spinner />
        ) : error && !data ? null : !data?.length ? (
          <EmptyState title={t('none')} />
        ) : (
          <>
            <div className="stack">
              {owing.map((s) => (
                <Card key={s.id} className="stack">
                  <div className="row between nowrap">
                    <div className="min-w-0">
                      <div className="bold ellipsis">{s.title}</div>
                      <div className="muted small ellipsis">{s.event_title}</div>
                    </div>
                    <StatusPill map={SHARE_STATUS} status={s.status} />
                  </div>

                  <div className="row between nowrap gap-sm">
                    <div className="costs-amount">{rm(s.amount_cents)}</div>
                    <Button
                      variant="ghost"
                      size="sm"
                      onClick={() => copyAmount(s)}
                      icon={<Copy size={14} />}
                    >
                      {t('copyAmount')}
                    </Button>
                  </div>

                  <div className="detail-section stack-sm">
                    <div className="small">{t('payee', { name: s.payee_name })}</div>
                    <div className="row between nowrap">
                      <span className="mono bold">{s.payee_account}</span>
                      <div className="row nowrap gap-xs">
                        {s.payee_qr_file_id && (
                          <Button
                            variant="secondary"
                            size="sm"
                            icon={<QrCode size={15} />}
                            onClick={() => setShowQrId(showQrId === s.id ? null : s.id)}
                          >
                            {t('showQr')}
                          </Button>
                        )}
                        <Button
                          variant="ghost"
                          size="sm"
                          onClick={() => copyAccount(s)}
                          icon={<Copy size={16} />}
                        >
                          {t('copy')}
                        </Button>
                      </div>
                    </div>
                    {showQrId === s.id && s.payee_qr_file_id && (
                      <div className="center" style={{ paddingTop: 'var(--space-2)' }}>
                        <img
                          src={`/api/files/${s.payee_qr_file_id}`}
                          alt={t('payeeQrAlt')}
                          style={{ maxWidth: 200, borderRadius: 'var(--radius)', border: '1px solid var(--border)' }}
                        />
                      </div>
                    )}
                    {s.due_date && <div className="small muted">{t('due', { date: s.due_date.includes('T') ? fmtDateTime(s.due_date, ft) : fmtDay(s.due_date, ft) })}</div>}
                  </div>

                  {s.note && <div className="notice warning small">{s.note}</div>}

                  {s.status === 'pending' ? (
                    <div className="notice info small">{t('pending', { ref: s.txn_ref })}</div>
                  ) : can('costs', 'update') ? (
                    <Button
                      variant="primary"
                      block
                      onClick={() => setPaying(s)}
                      icon={<Upload size={18} />}
                    >
                      {t('uploadReceipt')}
                    </Button>
                  ) : null}

                  <Link className="small center" to={`/settlements/${s.settlement_id}`}>
                    {t('viewBill')}
                  </Link>
                </Card>
              ))}

              {owing.length === 0 && <div className="notice ok">{t('allPaid')}</div>}
            </div>

            {done.length > 0 && (
              <section>
                <div className="section-head">
                  <h2>{t('paid')}</h2>
                  <span className="muted small">({done.length})</span>
                </div>
                <div className="list list-ruled">
                  {visibleDone.map((s) => (
                    <Link key={s.id} to={`/settlements/${s.settlement_id}`} className="item">
                      <div className="grow min-w-0">
                        <div className="bold ellipsis">{s.title}</div>
                        <div className="muted small ellipsis">{s.event_title}</div>
                      </div>
                      <div className="money-row-side">
                        <span className="money">{rm(s.amount_cents)}</span>
                        <StatusPill map={SHARE_STATUS} status={s.status} />
                      </div>
                    </Link>
                  ))}
                </div>
                {hasMoreDone && (
                  <div className="center pt-sm">
                    <Button
                      variant="secondary"
                      onClick={() => setShowCount((c) => c + 15)}
                    >
                      {t('showMore', { count: done.length - showCount })}
                    </Button>
                  </div>
                )}
              </section>
            )}
          </>
        )}

        {paying && (
          <ProofModal
            share={paying}
            onClose={() => setPaying(null)}
            onDone={() => {
              setPaying(null);
              reload();
            }}
          />
        )}
      </div>
      <BackToTop />
    </Page>
  );
}

function ProofModal({
  share,
  onClose,
  onDone,
}: {
  share: Share;
  onClose: () => void;
  onDone: () => void;
}) {
  const { t } = useTranslation('costs');
  const [file, setFile] = useState<number | null>(null);
  const [txn, setTxn] = useState('');
  const [date, setDate] = useState(todayStr());
  const [pasteText, setPasteText] = useState('');
  const [candidates, setCandidates] = useState<string[]>([]);
  const [extracting, setExtracting] = useState(false);
  const { busy, error, run } = useAction();

  const extractRefLocal = async (selectedFile: File) => {
    try {
      const { extractReceiptRefLocal } = await import('../wasm/member');
      const raw = new Uint8Array(await selectedFile.arrayBuffer());
      const res = await extractReceiptRefLocal(raw, selectedFile.type, share.amount_cents, pasteText || undefined);
      if (res.candidates.length > 0) {
        setCandidates(res.candidates);
        if (res.reference && !txn.trim()) setTxn(res.reference);
      }
    } catch {
      // Local WASM preview is best-effort; server extraction runs once uploaded.
    }
  };

  const extractRef = async (fid: number | null, text = pasteText) => {
    if (!fid) return;
    setExtracting(true);
    try {
      const res = await post<{ ref?: string; candidates?: string[] }>(`/files/${fid}/extract-ref`, {
        text: text.trim() || undefined,
      });
      const list = Array.isArray(res?.candidates) ? res.candidates : [];
      setCandidates((prev) => (list.length > 0 ? list : prev));
      if (res?.ref && !txn.trim()) setTxn(res.ref);
    } catch {
      // helper is best-effort only
    } finally {
      setExtracting(false);
    }
  };

  const submit = () => {
    run(async () => {
      await post(`/shares/${share.id}/proof`, { proof_file_id: file, txn_ref: txn, paid_date: date });
      onDone();
    }, t('submitted'));
  };

  return (
    <Modal title={t('receiptModal', { amount: rm(share.amount_cents) })} onClose={onClose}>
      <FileInput
        label={t('receiptLabel')}
        value={file}
        onFileSelected={(f) => {
          void extractRefLocal(f);
        }}
        onChange={(fid) => {
          setFile(fid);
          if (fid) void extractRef(fid);
          else setCandidates([]);
        }}
      />
      {file && (
        <div className="stack-xs">
          <div className="row nowrap gap-xs">
            <input
              className="input grow"
              value={pasteText}
              onChange={(e) => setPasteText(e.target.value)}
              placeholder={t('pasteSmsPlaceholder')}
            />
            <Button
              variant="secondary"
              size="sm"
              disabled={extracting}
              onClick={() => extractRef(file, pasteText)}
              icon={<Sparkles size={14} />}
            >
              {t('extractRefBtn')}
            </Button>
          </div>
          {candidates.length > 0 && (
            <div className="chips">
              {candidates.map((c) => (
                <button
                  key={c}
                  type="button"
                  className={`chip ${txn === c ? 'active' : ''}`}
                  onClick={() => setTxn(c)}
                >
                  {c}
                </button>
              ))}
            </div>
          )}
        </div>
      )}
      <Field label={t('txnLabel')} hint={t('txnHint')}>
        <input className="input" required value={txn} onChange={(e) => setTxn(e.target.value)} />
      </Field>
      <Field label={t('paidDate')}>
        <input className="input" type="date" value={date} onChange={(e) => setDate(e.target.value)} />
      </Field>
      <p className="muted tiny">{t('privacy')}</p>
      <ErrorBox error={error} />
      <Button variant="primary" block disabled={busy || !file || !txn} onClick={submit}>
        {t('submit')}
      </Button>
    </Modal>
  );
}
