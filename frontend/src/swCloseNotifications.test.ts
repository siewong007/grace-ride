import fs from 'node:fs';
import path from 'node:path';
import vm from 'node:vm';
import { describe, expect, it, vi } from 'vitest';

type Note = { tag: string; data: { url: string }; close: ReturnType<typeof vi.fn> };

function loadSw(notes: Note[]) {
  const source = fs.readFileSync(path.resolve(__dirname, '../public/sw.js'), 'utf-8');
  const listeners = new Map<string, (e: unknown) => void>();
  const self = {
    location: { origin: 'https://graceride.org' },
    addEventListener: (type: string, fn: (e: unknown) => void) => listeners.set(type, fn),
    registration: { getNotifications: vi.fn().mockResolvedValue(notes) },
  };
  vm.runInNewContext(source, { self, caches: {}, fetch: vi.fn(), URL, Promise });
  return async (data: unknown) => {
    const waits: Promise<unknown>[] = [];
    listeners.get('message')!({ data, waitUntil: (p: Promise<unknown>) => waits.push(p) });
    await Promise.all(waits);
  };
}

const note = (tag: string, url: string): Note => ({ tag, data: { url }, close: vi.fn() });

describe('service worker CLOSE_NOTIFICATIONS', () => {
  it('closes entries for the opened page by path or tag, and nothing else', async () => {
    const ride = note('ride-42', '/rides/42');
    const drive = note('ride-42', '/drive');
    const chat = note('trip-chat-9', '/rides/42');
    const other = note('ride-7', '/rides/7');
    const send = loadSw([ride, drive, chat, other]);
    await send({ type: 'CLOSE_NOTIFICATIONS', all: false, path: '/rides/42', tag: 'ride-42' });
    expect(ride.close).toHaveBeenCalled();
    expect(drive.close).toHaveBeenCalled();
    expect(chat.close).toHaveBeenCalled();
    expect(other.close).not.toHaveBeenCalled();
  });

  it('"all read" keeps trip-chat alerts, which have no inbox row', async () => {
    const ride = note('ride-42', '/rides/42');
    const chat = note('trip-chat-9', '/rides/42');
    const send = loadSw([ride, chat]);
    await send({ type: 'CLOSE_NOTIFICATIONS', all: true, path: '', tag: '' });
    expect(ride.close).toHaveBeenCalled();
    expect(chat.close).not.toHaveBeenCalled();
  });
});
