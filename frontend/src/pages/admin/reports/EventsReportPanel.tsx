import { useState } from 'react';
import { Link } from 'react-router-dom';
import { Download, FileText } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { useApi } from '../../../api';
import {
  Button,
  Card,
  CardSkeleton,
  EmptyState,
  ErrorBox,
  Field,
  Notice,
  Pill,
  Stat,
} from '../../../components/ui';
import { EVENT_KIND, fmtDateTime, useFormatT } from '../../../format';
import { useCodes } from '../../../codes';
import { downloadCsv, escapeCsv, exportReportPdf } from '../../../reportExport';
import type { EventsReportData } from '../../../types/domain';
import {
  buildPeriodQuery,
  DeltaPill,
  type GroupFilterOption,
  PeriodControls,
  type PeriodFilterState,
} from './PeriodControls';

const KIND_OPTIONS = ['badminton', 'bowling', 'kayak', 'walk', 'other'] as const;

export default function EventsReportPanel({
  period,
  groupId: controlledGroupId,
  onGroupChange,
}: {
  period: PeriodFilterState;
  groupId?: string;
  onGroupChange?: (next: string) => void;
}) {
  const { t, i18n } = useTranslation('admin');
  const ft = useFormatT();
  const { activeItems } = useCodes();
  const dynamicKinds = activeItems('event_kind');
  const kindOptions =
    dynamicKinds.length > 0
      ? dynamicKinds.map((item) => ({
          code: item.code,
          label: i18n.language.startsWith('zh') ? item.label_zh : item.label_en,
        }))
      : KIND_OPTIONS.map((k) => ({ code: k, label: ft(EVENT_KIND[k]?.label ?? k) }));
  const [kind, setKind] = useState('');
  const [localGroupId, setLocalGroupId] = useState('');
  const [exportingPdf, setExportingPdf] = useState(false);
  const [exportErr, setExportErr] = useState<string | null>(null);
  const groupId = controlledGroupId !== undefined ? controlledGroupId : localGroupId;
  const setGroupId = onGroupChange ?? setLocalGroupId;

  const { data: groupsData } = useApi<GroupFilterOption[]>('/groups');
  const groups = Array.isArray(groupsData) ? groupsData.filter((g) => !g.is_visitor) : [];

  const baseQuery = buildPeriodQuery(period);
  const query = (() => {
    if (!baseQuery) return null;
    const sp = new URLSearchParams(baseQuery);
    if (kind) sp.set('kind', kind);
    if (groupId) sp.set('group_id', groupId);
    return sp.toString();
  })();

  const { data, loading, error } = useApi<EventsReportData>(
    query ? `/admin/reports/events?${query}` : null,
  );
  const ev = data && 'totals' in data ? data : null;
  const cmp = ev?.comparison;

  const exportCsv = () => {
    if (!ev) return;
    const lines: string[] = [];
    lines.push('Grace Ride — Events Report Export');
    lines.push(`Scope,${ev.scope}`);
    lines.push(`Period,${escapeCsv(ev.period)}`);
    lines.push(`Window,${escapeCsv(`${ev.from} to ${ev.to}`)}`);
    lines.push('');
    lines.push('Summary,Value');
    lines.push(`Events,${ev.totals.events_count}`);
    if (ev.totals.tracked_events_count != null) {
      lines.push(`Tracked attendance events,${ev.totals.tracked_events_count}`);
    }
    lines.push(`Cancelled events,${ev.totals.cancelled_events}`);
    lines.push(`Total going,${ev.totals.total_going}`);
    lines.push(`Total waitlist,${ev.totals.total_waitlist}`);
    lines.push(`Total attended,${ev.totals.total_attended}`);
    lines.push(`Attendance rate (%),${ev.totals.attendance_rate_pct}%`);
    lines.push(`Need ride,${ev.totals.need_ride_count}`);
    lines.push(`Self transport,${ev.totals.self_transport_count}`);
    lines.push(`Offer drive,${ev.totals.offer_drive_count}`);
    lines.push(`Visitor passes,${ev.totals.visitor_passes_count}`);
    if (ev.totals.plan_visitors_count != null) {
      lines.push(`Plan visitors,${ev.totals.plan_visitors_count}`);
    }
    lines.push('');
    lines.push('Group,Going,Attended,Attendance Rate (%),Need Ride,Self Transport,Offer Drive');
    for (const g of ev.by_group) {
      lines.push(
        `${escapeCsv(g.group_name ?? t('reports.unassignedGroup'))},${g.going},${g.attended},${g.attendance_rate_pct}%,${g.need_ride},${g.self_transport},${g.offer_drive}`,
      );
    }
    lines.push('');
    const hasRideCols = ev.events.some((item) => item.rides_matched != null);
    lines.push(
      hasRideCols
        ? 'Event ID,Title,Kind,Starts At,Status,Organiser,Going,Attended,Attendance Rate (%),Rides Matched,Rides Unfilled'
        : 'Event ID,Title,Kind,Starts At,Status,Organiser,Going,Attended,Attendance Rate (%)',
    );
    for (const item of ev.events) {
      const rateCell =
        item.attendance_enabled && item.attendance_rate_pct != null
          ? `${item.attendance_rate_pct}%`
          : '';
      const base = `${item.id},${escapeCsv(item.title)},${escapeCsv(item.kind)},${escapeCsv(item.starts_at)},${escapeCsv(item.status)},${escapeCsv(item.creator_name)},${item.going},${item.attended},${rateCell}`;
      lines.push(
        hasRideCols
          ? `${base},${item.rides_matched ?? ''},${item.rides_unfilled ?? ''}`
          : base,
      );
    }
    downloadCsv(`grace-ride-events-report-${ev.period}`, lines);
  };

  const exportPdf = async () => {
    if (!ev || exportingPdf) return;
    setExportErr(null);
    setExportingPdf(true);
    try {
      await exportReportPdf({
        fileBase: `grace-ride-events-report-${ev.period}`,
        title: t('reports.eventsPdfTitle'),
        meta: [
          `${t('reports.period')}: ${ev.period}`,
          `${t('reports.window')}: ${ev.from} – ${ev.to}`,
          `${t('reports.scopeLabel')}: ${ev.scope === 'global' ? t('reports.scopeGlobal') : t('reports.scopeOwnEvents')}`,
        ],
        summaryHeading: t('reports.summary'),
        summaryRows: [
          [t('reports.eventsCount'), String(ev.totals.events_count)],
          [t('reports.totalGoing'), String(ev.totals.total_going)],
          [t('reports.totalAttended'), String(ev.totals.total_attended)],
          [t('reports.attendanceRate'), `${ev.totals.attendance_rate_pct}%`],
          [t('reports.needRideCount'), String(ev.totals.need_ride_count)],
          [t('reports.selfTransportCount'), String(ev.totals.self_transport_count)],
          [t('reports.visitorPasses'), String(ev.totals.visitor_passes_count)],
        ],
        sections: [
          {
            heading: t('reports.byGroupHeading'),
            items: ev.by_group.map(
              (g) =>
                `${g.group_name ?? t('reports.unassignedGroup')}: ${g.attended}/${g.going} (${g.attendance_rate_pct}%)`,
            ),
          },
          {
            heading: t('reports.byKind'),
            items: ev.by_kind.map(
              (k) =>
                `${ft(EVENT_KIND[k.kind]?.label ?? k.kind)}: ${k.events_count} · ${k.attended}/${k.going} (${k.attendance_rate_pct}%)`,
            ),
          },
          {
            heading: t('reports.eventsListHeading'),
            items: ev.events.map(
              (item) =>
                `${item.title} (${fmtDateTime(item.starts_at, ft)}) — ${item.attended}/${item.going} (${item.attendance_enabled && item.attendance_rate_pct != null ? `${item.attendance_rate_pct}%` : '—'})`,
            ),
          },
        ],
      });
    } catch (e) {
      setExportErr(e instanceof Error ? e.message : String(e));
    } finally {
      setExportingPdf(false);
    }
  };

  return (
    <div className="stack">
      <PeriodControls
        period={period}
        scope={ev?.scope}
        extraFilter={
          <>
            <Field label={t('reports.eventKind')}>
              <select
                className="input"
                value={kind}
                onChange={(e) => setKind(e.target.value)}
              >
                <option value="">{t('reports.allKinds')}</option>
                {kindOptions.map((opt) => (
                  <option key={opt.code} value={opt.code}>
                    {opt.label}
                  </option>
                ))}
              </select>
            </Field>
            {groups.length > 0 && (
              <Field label={t('reports.groupFilter')}>
                <select
                  className="input"
                  value={groupId}
                  onChange={(e) => setGroupId(e.target.value)}
                >
                  <option value="">{t('reports.allGroups')}</option>
                  {groups.map((g) => (
                    <option key={g.id} value={g.id}>
                      {g.name}
                    </option>
                  ))}
                </select>
              </Field>
            )}
          </>
        }
        actions={
          <>
            <Button
              variant="secondary"
              size="sm"
              onClick={exportCsv}
              disabled={!ev}
              icon={<FileText size={16} />}
            >
              {t('reports.exportCsv')}
            </Button>
            <Button
              variant="secondary"
              size="sm"
              onClick={exportPdf}
              disabled={!ev || exportingPdf}
              loading={exportingPdf}
              icon={<Download size={16} />}
            >
              {t('reports.exportPdf')}
            </Button>
          </>
        }
      />

      {ev?.scope === 'own_events' && (
        <Notice tone="info">{t('reports.ownEventsScopeNotice')}</Notice>
      )}

      <ErrorBox error={error || exportErr} />

      {loading ? (
        <CardSkeleton count={3} />
      ) : !ev ? (
        <EmptyState title={t('reports.none')} />
      ) : (
        <>
          <div className={ev.totals.plan_visitors_count != null ? 'report-stats cols-3' : 'report-stats'}>
            <Stat
              label={t('reports.eventsCount')}
              value={
                <span className="report-stat-val">
                  <span>{ev.totals.events_count}</span>
                  <DeltaPill delta={cmp?.events_count_delta} prevPeriod={cmp?.prev_period} />
                </span>
              }
            />
            <Stat
              label={t('reports.totalGoing')}
              value={
                <span className="report-stat-val">
                  <span>{ev.totals.total_going}</span>
                  <DeltaPill delta={cmp?.total_going_delta} prevPeriod={cmp?.prev_period} />
                </span>
              }
            />
            <Stat
              label={t('reports.totalAttended')}
              value={
                <span className="report-stat-val">
                  <span>{ev.totals.total_attended}</span>
                  <DeltaPill delta={cmp?.total_attended_delta} prevPeriod={cmp?.prev_period} />
                </span>
              }
            />
            <Stat
              label={t('reports.attendanceRate')}
              value={
                <span className="report-stat-val">
                  <span>{ev.totals.attendance_rate_pct}%</span>
                  <DeltaPill
                    delta={cmp?.attendance_rate_delta}
                    unit="%"
                    prevPeriod={cmp?.prev_period}
                  />
                </span>
              }
            />
            <Stat label={t('reports.needRideCount')} value={ev.totals.need_ride_count} />
            <Stat label={t('reports.selfTransportCount')} value={ev.totals.self_transport_count} />
            <Stat label={t('reports.offerDriveCount')} value={ev.totals.offer_drive_count} />
            <Stat label={t('reports.visitorPasses')} value={ev.totals.visitor_passes_count} />
            {ev.totals.plan_visitors_count != null && (
              <Stat label={t('reports.planVisitors')} value={ev.totals.plan_visitors_count} />
            )}
          </div>

          {ev.totals.tracked_events_count != null &&
            ev.totals.tracked_events_count < ev.totals.events_count && (
              <p className="muted tiny">
                {t('reports.attendanceTrackedNote', {
                  tracked: ev.totals.tracked_events_count,
                  total: ev.totals.events_count,
                })}
              </p>
            )}

          <div className="report-cols-2">
            <Card className="stack-sm">
              <h2>{t('reports.byGroupHeading')}</h2>
              {ev.by_group.length === 0 ? (
                <p className="muted small">{t('reports.none')}</p>
              ) : (
                <div className="stack-sm">
                  {ev.by_group.map((g, idx) => (
                    <div key={g.group_id ?? `none-${idx}`} className="report-bar-row">
                      <div className="report-bar-head">
                        <span className="bold">
                          {g.group_name ?? t('reports.unassignedGroup')}
                        </span>
                        <span className="small muted nowrap">
                          {g.attended}/{g.going} ({g.attendance_rate_pct}%)
                        </span>
                      </div>
                      <div className="bar">
                        <div style={{ width: `${Math.min(100, g.attendance_rate_pct)}%` }} />
                      </div>
                      <div className="row gap-xs flex-wrap muted tiny">
                        <span>{t('reports.needRideTag', { count: g.need_ride })}</span>
                        <span>·</span>
                        <span>{t('reports.selfTransportTag', { count: g.self_transport })}</span>
                        <span>·</span>
                        <span>{t('reports.offerDriveTag', { count: g.offer_drive })}</span>
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </Card>

            <Card className="stack-sm">
              <h2>{t('reports.byKind')}</h2>
              {ev.by_kind.length === 0 ? (
                <p className="muted small">{t('reports.none')}</p>
              ) : (
                <div className="list">
                  {ev.by_kind.map((k) => (
                    <div key={k.kind} className="item report-kv-item">
                      <span className="bold">{ft(EVENT_KIND[k.kind]?.label ?? k.kind)}</span>
                      <span className="small muted nowrap">
                        {k.events_count} · {k.attended}/{k.going} ({k.attendance_rate_pct}%)
                      </span>
                    </div>
                  ))}
                </div>
              )}
            </Card>
          </div>

          <Card className="stack-sm">
            <h2>{t('reports.eventsListHeading')}</h2>
            {ev.events_truncated && (
              <Notice tone="info">
                {t('reports.listTruncatedNotice', {
                  shown: ev.events.length,
                  total: ev.events_total ?? ev.events.length,
                })}
              </Notice>
            )}
            {ev.events.length === 0 ? (
              <p className="muted small">{t('reports.none')}</p>
            ) : (
              <div className="list">
                {ev.events.map((item) => (
                  <Link key={item.id} to={`/events/${item.id}`} className="item">
                    <div className="grow min-w-0 stack-xs">
                      <div className="row gap-xs items-center flex-wrap">
                        <span className="bold ellipsis">{item.title}</span>
                        <Pill tone={item.status === 'cancelled' ? 'danger' : 'neutral'}>
                          {ft(EVENT_KIND[item.kind]?.label ?? item.kind)}
                        </Pill>
                      </div>
                      <div className="muted tiny">
                        {fmtDateTime(item.starts_at, ft)} · {item.creator_name}
                      </div>
                    </div>
                    <div className="stack-xs text-right no-wrap">
                      <span className="bold small">
                        {item.attendance_enabled && item.attendance_rate_pct != null
                          ? `${item.attended}/${item.going} (${item.attendance_rate_pct}%)`
                          : `${item.going} · —`}
                      </span>
                      {item.rides_matched != null && (
                        <span className="muted tiny">
                          {t('reports.eventRidesLine', {
                            matched: item.rides_matched,
                            unfilled: item.rides_unfilled ?? 0,
                          })}
                        </span>
                      )}
                    </div>
                  </Link>
                ))}
              </div>
            )}
          </Card>
        </>
      )}
    </div>
  );
}
