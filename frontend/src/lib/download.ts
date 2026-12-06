/**
 * Shared CSV escaping and browser file download utilities.
 */

/**
 * Escapes a single CSV cell using minimal quoting and neutralizes spreadsheet
 * formula-injection prefixes (`=`, `+`, `-`, `@`, `|`, `%`, tab, CR).
 */
export function escapeCsvCell(v: unknown): string {
  const raw =
    typeof v === 'string' && (/^[=+\-@\t\r|%]/.test(v) || /^[=+\-@\t\r|%]/.test(v.replace(/^ +/, '')))
      ? `'${v}`
      : String(v ?? '');
  if (/[",\n\r]/.test(raw)) return `"${raw.replace(/"/g, '""')}"`;
  return raw;
}

/**
 * Triggers a browser download for a Blob and releases the temporary object URL.
 */
export function triggerBlobDownload(blob: Blob, filename: string): void {
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  document.body.removeChild(a);
  URL.revokeObjectURL(url);
}

/**
 * Triggers a browser download for a data URL (such as a rendered PNG canvas).
 */
export function downloadDataUrl(dataUrl: string, filename: string): void {
  const a = document.createElement('a');
  a.href = dataUrl;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  document.body.removeChild(a);
}
