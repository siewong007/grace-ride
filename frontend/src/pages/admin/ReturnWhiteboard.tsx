import { useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Download, Printer } from 'lucide-react';
import { Button, Modal, useToast } from '../../components/ui';
import { fmtDateTime, useFormatT } from '../../format';
import { createPdfWriter } from '../../pdfWriter';
import type { Draft, Plan } from './planLogic';
import { sanitizeFilename } from './planImageExport';
import { boardCarLabels, boardInitials } from './planSharePrivacy';

interface WhiteboardRow {
  key: string;
  rider: string;
  zone: string | null;
  car: string | null;
  seats: number;
}

export function returnWhiteboardRows(plan: Plan, draft: Draft, carLabel: (number: number) => string): WhiteboardRow[] {
  const cars = boardCarLabels(plan, carLabel);
  const carOrder = new Map(plan.drivers.map((driver, index) => [driver.id, index]));
  const returns = [
    ...plan.rides.filter((ride) => ride.leg === 'return').map((ride) => ({
      key: `ride-${ride.id}`,
      name: ride.passenger.name,
      // Standalone returns store a pickup zone, which may be the church, not the rider's drop-off zone.
      // A paired round trip uses the rider's outbound service zone. Do not infer it from a private address.
      zone: ride.paired_ride_id != null ? ride.area.name : null,
      driverId: Object.hasOwn(draft, ride.id) ? draft[ride.id] : ride.driver_id,
      seats: ride.seats,
    })),
    ...(plan.visitors ?? []).filter((visitor) => visitor.leg === 'return').map((visitor) => ({
      key: `visitor-${visitor.id}`,
      name: visitor.name,
      zone: visitor.area?.name ?? null,
      driverId: visitor.driver_id,
      seats: visitor.seats,
    })),
  ].sort((a, b) => {
    const carIndex = (id: number | null) => (id == null ? Infinity : carOrder.get(id) ?? Infinity);
    return (carIndex(a.driverId) - carIndex(b.driverId)) || (a.zone ?? '').localeCompare(b.zone ?? '');
  });

  const counts = new Map<string, number>();
  for (const row of returns) {
    const label = boardInitials(row.name);
    counts.set(label, (counts.get(label) ?? 0) + 1);
  }
  const used = new Map<string, number>();
  return returns.map((row) => {
    const initials = boardInitials(row.name);
    const index = (used.get(initials) ?? 0) + 1;
    used.set(initials, index);
    return {
      key: row.key,
      rider: (counts.get(initials) ?? 0) > 1 ? `${initials} ${index}` : initials,
      zone: row.zone?.trim() || null,
      car: row.driverId == null ? null : cars.get(row.driverId) ?? null,
      seats: row.seats,
    };
  });
}

const printStyles = `
  @page { size: A4 portrait; margin: 14mm; }
  body { color: rgb(24 24 24); font: 12pt system-ui, sans-serif; margin: 0; }
  h2 { font-size: 20pt; margin: 0 0 2mm; }
  p { margin: 0 0 4mm; }
  table { width: 100%; border-collapse: collapse; }
  thead { display: table-header-group; }
  tr { break-inside: avoid; }
  th, td { border: 1px solid rgb(119 119 119); padding: 2.4mm; text-align: left; }
  th { font-weight: 700; }
  th:last-child, td:last-child { text-align: right; }
`;

/** Print just the already-sanitized preview, never the planner behind the dialog. */
function printBoard(preview: HTMLElement, title: string, language: string): boolean {
  const frame = document.createElement('iframe');
  frame.title = title;
  frame.setAttribute('aria-hidden', 'true');
  frame.tabIndex = -1;
  Object.assign(frame.style, { position: 'fixed', right: '0', bottom: '0', width: '0', height: '0', border: '0' });
  document.body.append(frame);
  const target = frame.contentWindow;
  const doc = frame.contentDocument;
  if (!target || !doc) {
    frame.remove();
    return false;
  }
  doc.title = title;
  doc.documentElement.lang = language;
  const style = doc.createElement('style');
  style.textContent = printStyles;
  doc.head.append(style);
  doc.body.append(doc.importNode(preview, true));
  const clean = () => frame.remove();
  target.addEventListener('afterprint', clean, { once: true });
  try {
    target.focus();
    target.print();
    return true;
  } catch {
    clean();
    return false;
  }
}

export default function ReturnWhiteboard({ plan, draft, isDraft, onClose }: {
  plan: Plan;
  draft: Draft;
  isDraft: boolean;
  onClose: () => void;
}) {
  const { t, i18n } = useTranslation('plan');
  const ft = useFormatT();
  const toast = useToast();
  const preview = useRef<HTMLElement>(null);
  const [pdfBusy, setPdfBusy] = useState(false);
  const rows = returnWhiteboardRows(plan, draft, (number) => t('whiteboardCarNumber', { number }));
  const title = t('whiteboardTitle');
  const print = () => {
    if (preview.current && !printBoard(preview.current, title, i18n.resolvedLanguage ?? i18n.language)) {
      toast.error(t('whiteboardPrintFailed'));
    }
  };
  const downloadPdf = async () => {
    if (!rows.length) return;
    setPdfBusy(true);
    try {
      const samples = [
        plan.event.title,
        title,
        t('whiteboardRider'),
        t('whiteboardZone'),
        t('whiteboardCar'),
        ...rows.flatMap((r) => [r.rider, r.zone ?? '', r.car ?? '']),
      ];
      const doc = await createPdfWriter(samples);
      const margin = 14;
      const contentW = doc.width - margin * 2;
      let y = 18;
      y += doc.text(plan.event.title, margin, y, { size: 18, bold: true, maxWidth: contentW });
      y += doc.text(`${title} · ${fmtDateTime(plan.event.starts_at, ft)}`, margin, y + 1, {
        size: 10,
        maxWidth: contentW,
      });
      if (isDraft) {
        y += doc.text(t('whiteboardDraft'), margin, y + 2, { size: 10, bold: true, maxWidth: contentW });
      }
      y += 4;
      const colRider = margin + 2;
      const colZone = margin + 44;
      const colCar = margin + 104;
      const colSeats = doc.width - margin - 2;
      const drawHeader = () => {
        doc.band(margin, y, contentW, 8);
        doc.text(t('whiteboardRider'), colRider, y + 2, { size: 9, bold: true });
        doc.text(t('whiteboardZone'), colZone, y + 2, { size: 9, bold: true });
        doc.text(t('whiteboardCar'), colCar, y + 2, { size: 9, bold: true });
        doc.text(t('whiteboardSeats'), colSeats, y + 2, { size: 9, bold: true, align: 'right' });
        y += 10;
      };
      drawHeader();
      for (const row of rows) {
        if (y > doc.height - 18) {
          doc.addPage();
          y = 18;
          drawHeader();
        }
        const h1 = doc.text(row.rider, colRider, y, { size: 9.5, maxWidth: 38 });
        const h2 = doc.text(row.zone ?? t('whiteboardNoZone'), colZone, y, { size: 9.5, maxWidth: 56 });
        const h3 = doc.text(row.car ?? t('whiteboardNoCar'), colCar, y, { size: 9.5, maxWidth: 52 });
        doc.text(String(row.seats), colSeats, y, { size: 9.5, align: 'right' });
        y += Math.max(h1, h2, h3, 5) + 2;
      }
      await doc.saveAsync(`${sanitizeFilename(plan.event.title)}-return-board.pdf`);
    } catch {
      toast.error(t('whiteboardPrintFailed'));
    } finally {
      setPdfBusy(false);
    }
  };
  return (
    <Modal
      title={title}
      description={t('whiteboardDesc')}
      onClose={onClose}
      size="lg"
      footer={
        <div className="row wrap gap-sm">
          <Button variant="primary" icon={<Printer size={16} />} onClick={print} disabled={!rows.length}>
            {t('whiteboardPrint')}
          </Button>
          <Button
            variant="secondary"
            icon={<Download size={16} />}
            onClick={downloadPdf}
            loading={pdfBusy}
            disabled={!rows.length || pdfBusy}
          >
            {t('whiteboardDownloadPdf')}
          </Button>
          <Button variant="ghost" onClick={onClose}>{t('close', { ns: 'common' })}</Button>
        </div>
      }
    >
      <article ref={preview} className="plan-whiteboard-preview">
        <h2>{plan.event.title}</h2>
        <p>{title} · {fmtDateTime(plan.event.starts_at, ft)}</p>
        {isDraft && <p><strong>{t('whiteboardDraft')}</strong></p>}
        {rows.length > 0 ? (
          <table aria-label={title}>
            <thead>
              <tr>
                <th scope="col">{t('whiteboardRider')}</th>
                <th scope="col">{t('whiteboardZone')}</th>
                <th scope="col">{t('whiteboardCar')}</th>
                <th scope="col">{t('whiteboardSeats')}</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((row) => (
                <tr key={row.key}>
                  <td>{row.rider}</td>
                  <td>{row.zone ?? t('whiteboardNoZone')}</td>
                  <td>{row.car ?? t('whiteboardNoCar')}</td>
                  <td>{row.seats}</td>
                </tr>
              ))}
            </tbody>
          </table>
        ) : <p>{t('whiteboardEmpty')}</p>}
      </article>
    </Modal>
  );
}
