import { Link } from 'react-router-dom';
import { CarFront, QrCode } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { EventIcon } from '../../eventIcon';
import { fmtTime, useFormatT } from '../../format';
import type { EventItem } from '../../pages/Events';
import { Button, Pill } from '../ui';

export function EventTodayBanner({
  event, signup, transportSummary, action, canScan, onShowPass, onScan,
}: {
  event: Pick<EventItem, 'id' | 'title' | 'icon' | 'kind' | 'starts_at' | 'location'>;
  signup: EventItem['my_signup'];
  transportSummary: string | null;
  action?: { to: string; label: string };
  canScan: boolean;
  onShowPass: () => void;
  onScan: () => void;
}) {
  const { t } = useTranslation('events');
  const ft = useFormatT();

  const attended = signup?.attended === 1;
  const canShowPass = canScan && Boolean(signup?.pass_code);
  const eyebrow = t('todayEyebrow', { time: fmtTime(event.starts_at, ft) });

  return (
    <section className="focus-surface focus-surface--today" aria-label={eyebrow}>
      <div className="row between nowrap">
        <span className="home-focus-eyebrow">{eyebrow}</span>
        {signup?.status === 'going' && (
          <Pill tone="success">{attended ? t('statusAttended', { ns: 'eventDetail' }) : t('signedUp')}</Pill>
        )}
      </div>
      <div className="stack-xs">
        <Link to={`/events/${event.id}`} className="bold event-today-title">
          <span className="event-title-with-icon">
            <EventIcon icon={event.icon} kind={event.kind} size={22} />
            <span>{event.title}</span>
          </span>
        </Link>
        <div className="muted small">{event.location}</div>
        {transportSummary && (
          <div className="small event-today-transport">
            <CarFront size={15} className="event-today-transport-icon" aria-hidden="true" />
            <span>{transportSummary}</span>
          </div>
        )}
      </div>
      <div className="btn-row">
        {action && <Button variant="primary" size="sm" to={action.to}>{action.label}</Button>}
        {canShowPass && (
          <Button variant={action ? 'secondary' : 'primary'} size="sm" icon={<QrCode size={16} />} onClick={onShowPass}>
            {t('showMyPass')}
          </Button>
        )}
        {canScan && (
          <Button variant={action || canShowPass ? 'secondary' : 'primary'} size="sm" icon={<QrCode size={16} />} onClick={onScan}>
            {t('scanToAttend', { ns: 'eventDetail' })}
          </Button>
        )}
        {!action && !canScan && <Button variant="primary" size="sm" to={`/events/${event.id}`}>{t('viewDetails')}</Button>}
      </div>
    </section>
  );
}
