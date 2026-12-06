import { describe, expect, it } from 'vitest';
import fc from 'fast-check';
import { escapeCsvCell as downloadEscapeCsv } from '../lib/download';
import { escapeCsv, formatInclusivePeriodEnd } from '../reportExport';
import { escapeCsvCell, parseLocal, toCents } from '../format';
import { generateIcs } from '../calendar';
import { navigableLink, safeInternalPath } from '../guideLinks';
import { inferAreaId } from '../areaMatch';

describe('sanitization, CSV/ICS/URL safety, area matching & formatting properties', () => {
  it('escapeCsvCell and escapeCsv neutralize every dangerous spreadsheet prefix', () => {
    fc.assert(
      fc.property(
        fc.constantFrom('', ' ', '  ', '\t'),
        fc.constantFrom('=', '+', '-', '@', '\t', '\r', '|', '%'),
        fc.string({ maxLength: 32 }),
        (pad, prefix, tail) => {
          const payload = `${pad}${prefix}${tail}`;
          for (const fn of [escapeCsv, downloadEscapeCsv, escapeCsvCell]) {
            const out = fn(payload);
            const inner = out.startsWith('"') && out.endsWith('"') ? out.slice(1, -1) : out;
            // Neutralized cells either start with `'` or had leading `\t`/`'` already neutralized.
            expect(inner.startsWith("'")).toBe(true);
          }
        },
      ),
      { numRuns: 120 },
    );
  });

  it('safeInternalPath & navigableLink reject external, protocol-relative, control-char, and /api URLs', () => {
    fc.assert(
      fc.property(
        fc.oneof(
          fc.constant('//evil.example/steal'),
          fc.constant('https://evil.example/phish'),
          fc.constant('javascript:alert(1)'),
          fc.constant('/\\evil.example'),
          fc.constant('/api/admin/settings'),
          fc.constant('/api'),
          fc.constant('/rides\n/foo'),
          fc.constant('/rides\r/foo'),
          fc.string({ maxLength: 30 }).map((s) => `//${s}`),
        ),
        (dangerous) => {
          expect(safeInternalPath(dangerous, null)).toBeNull();
          expect(safeInternalPath(dangerous, '/home')).toBe('/home');
          expect(navigableLink(dangerous)).toBeNull();
        },
      ),
      { numRuns: 120 },
    );

    expect(navigableLink('/rides/*')).toBe('/rides');
    expect(navigableLink('/events/new')).toBe('/events/new');
  });

  it('generateIcs emits balanced VCALENDAR/VEVENT without unescaped control characters or injected properties', () => {
    fc.assert(
      fc.property(
        fc.string({ minLength: 1, maxLength: 40 }),
        fc.string({ maxLength: 60 }),
        fc.string({ maxLength: 40 }),
        fc.integer({ min: 15, max: 360 }),
        (title, desc, loc, mins) => {
          const ics = generateIcs({
            uid: 'ride-1',
            title: `${title}\r\nATTENDEE:evil`,
            description: desc,
            location: loc,
            startsAt: '2026-12-10T09:30',
            durationMinutes: mins,
          });
          expect(ics).toContain('BEGIN:VCALENDAR\r\n');
          expect(ics).toContain('END:VCALENDAR');
          // Injected newline inside title must be escaped as literal `\n`, never starting a raw ATTENDEE property line!
          expect(ics.split('\r\n').some((line) => line.startsWith('ATTENDEE:'))).toBe(false);
        },
      ),
      { numRuns: 100 },
    );
  });

  it('parseLocal, toCents, formatInclusivePeriodEnd & inferAreaId uphold totality and boundary rules', () => {
    fc.assert(
      fc.property(
        fc.integer({ min: 2020, max: 2035 }),
        fc.integer({ min: 1, max: 12 }),
        fc.integer({ min: 1, max: 28 }),
        fc.integer({ min: 0, max: 23 }),
        fc.integer({ min: 0, max: 59 }),
        fc.constantFrom('', 'Z', '+08:00', '+00:00', '.123Z'),
        (y, m, d, hh, mm, suffix) => {
          const pad = (n: number) => String(n).padStart(2, '0');
          const iso = `${y}-${pad(m)}-${pad(d)}T${pad(hh)}:${pad(mm)}${suffix}`;
          const parsed = parseLocal(iso);
          expect(parsed.getFullYear()).toBe(y);
          expect(parsed.getMonth()).toBe(m - 1);
          expect(parsed.getDate()).toBe(d);
          expect(parsed.getHours()).toBe(hh);
          expect(parsed.getMinutes()).toBe(mm);
        },
      ),
      { numRuns: 100 },
    );

    fc.assert(
      fc.property(fc.integer({ min: 0, max: 50_000 }), (cents) => {
        const formatted = `${Math.floor(cents / 100)}.${String(cents % 100).padStart(2, '0')}`;
        expect(toCents(formatted)).toBe(cents);
      }),
      { numRuns: 100 },
    );

    expect(formatInclusivePeriodEnd('2026-03-01')).toBe('2026-02-28');
    expect(formatInclusivePeriodEnd('2024-03-01')).toBe('2024-02-29');

    // Longest-match wins for area names:
    const areas = [
      { id: 1, name: 'SS2' },
      { id: 2, name: 'SS20' },
      { id: 3, name: 'Damansara Jaya' },
    ];
    expect(inferAreaId('12 Jalan SS20/10', areas)).toBe(2);
    expect(inferAreaId('12 Jalan SS2/10', areas)).toBe(1);
    expect(inferAreaId('No 5 Damansara Jaya PJ', areas)).toBe(3);
  });
});
