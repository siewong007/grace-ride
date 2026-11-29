import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  closeTrayNotifications,
  entityPagePath,
  entityTag,
  markEntityPageSeen,
  REFRESH_EVENT,
  UNREAD_EVENT,
} from './notificationSync';
import { PULL_THRESHOLD, PullToRefresh } from './components/PullToRefresh';

function stubController() {
  const postMessage = vi.fn();
  Object.defineProperty(navigator, 'serviceWorker', {
    configurable: true,
    value: { controller: { postMessage } },
  });
  return postMessage;
}

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  Object.defineProperty(navigator, 'serviceWorker', { configurable: true, value: undefined });
});

describe('entity page detection', () => {
  it('maps detail routes to their entity page and push tag', () => {
    expect(entityPagePath('/rides/42')).toBe('/rides/42');
    expect(entityPagePath('/rides/42/chat')).toBe('/rides/42');
    expect(entityPagePath('/admin/rides/7')).toBe('/admin/rides/7');
    expect(entityPagePath('/help/9')).toBe('/help/9');
    expect(entityPagePath('/events/3/edit')).toBe('/events/3');
    expect(entityPagePath('/rides')).toBeNull();
    expect(entityPagePath('/rides/new')).toBeNull();
    expect(entityPagePath('/help/guides/2')).toBeNull();
    expect(entityPagePath('/rides/0')).toBeNull();
    expect(entityTag('/rides/42')).toBe('ride-42');
    expect(entityTag('/admin/rides/42')).toBe('ride-42');
    expect(entityTag('/reimbursements/5')).toBe('reimb-5');
    expect(entityTag('/help/9')).toBe('help-9');
  });
});

describe('marking a page seen', () => {
  it('posts the page path, announces the new unread count and clears its tray entries', async () => {
    const postMessage = stubController();
    const fetchMock = vi.fn().mockResolvedValue(
      new Response(JSON.stringify({ ok: true, changed: true, unread: 2 }), {
        status: 200,
        headers: { 'content-type': 'application/json' },
      }),
    );
    vi.stubGlobal('fetch', fetchMock);
    const seen: number[] = [];
    const onUnread = (e: Event) => seen.push((e as CustomEvent<number>).detail);
    window.addEventListener(UNREAD_EVENT, onUnread);

    await markEntityPageSeen('/rides/42/chat', true);
    window.removeEventListener(UNREAD_EVENT, onUnread);

    expect(fetchMock).toHaveBeenCalledTimes(1);
    const [url, init] = fetchMock.mock.calls[0] as [string, RequestInit];
    expect(url).toBe('/api/notifications/read-path');
    expect(JSON.parse(String(init.body))).toEqual({ path: '/rides/42' });
    expect(seen).toEqual([2]);
    expect(postMessage).toHaveBeenCalledWith({
      type: 'CLOSE_NOTIFICATIONS',
      all: false,
      path: '/rides/42',
      tag: 'ride-42',
    });
  });

  it('skips the network when nothing is unread, and ignores non-entity pages', async () => {
    const postMessage = stubController();
    const fetchMock = vi.fn();
    vi.stubGlobal('fetch', fetchMock);
    await markEntityPageSeen('/help/9', false);
    await markEntityPageSeen('/events', true);
    expect(fetchMock).not.toHaveBeenCalled();
    expect(postMessage).toHaveBeenCalledTimes(1);
  });

  it('can close every tray notification at once', () => {
    const postMessage = stubController();
    closeTrayNotifications({ all: true });
    expect(postMessage).toHaveBeenCalledWith({ type: 'CLOSE_NOTIFICATIONS', all: true, path: '', tag: '' });
  });
});

describe('pull to refresh', () => {
  function touch(type: string, y: number, x = 100) {
    const t = { clientX: x, clientY: y } as Touch;
    fireEvent(
      window,
      Object.assign(new Event(type, { cancelable: true }), { touches: type === 'touchend' ? [] : [t] }),
    );
  }

  it('refreshes after a long downward pull from the top', () => {
    const onRefresh = vi.fn();
    render(<PullToRefresh onRefresh={onRefresh} refreshing={false} />);
    act(() => {
      touch('touchstart', 10);
      touch('touchmove', 40);
      touch('touchmove', 10 + PULL_THRESHOLD * 2 + 20);
    });
    expect(screen.getByTestId('pull-refresh')).toHaveTextContent('Release to refresh');
    act(() => touch('touchend', 0));
    expect(onRefresh).toHaveBeenCalledTimes(1);
  });

  it('ignores short pulls and sideways swipes', () => {
    const onRefresh = vi.fn();
    render(<PullToRefresh onRefresh={onRefresh} refreshing={false} />);
    act(() => {
      touch('touchstart', 10);
      touch('touchmove', 40);
      touch('touchend', 0);
      touch('touchstart', 10, 100);
      touch('touchmove', 200, 400);
      touch('touchend', 0);
    });
    expect(onRefresh).not.toHaveBeenCalled();
  });

  it('refresh event reaches data hooks', () => {
    const listener = vi.fn();
    window.addEventListener(REFRESH_EVENT, listener);
    window.dispatchEvent(new Event(REFRESH_EVENT));
    window.removeEventListener(REFRESH_EVENT, listener);
    expect(listener).toHaveBeenCalled();
  });
});

describe('pull to refresh with a sheet open', () => {
  it('leaves the gesture to an open modal', () => {
    const onRefresh = vi.fn();
    const backdrop = document.createElement('div');
    backdrop.className = 'modal-bg';
    document.body.appendChild(backdrop);
    render(<PullToRefresh onRefresh={onRefresh} refreshing={false} />);
    const fire = (type: string, y: number) =>
      fireEvent(
        window,
        Object.assign(new Event(type, { cancelable: true }), {
          touches: type === 'touchend' ? [] : [{ clientX: 100, clientY: y } as Touch],
        }),
      );
    act(() => {
      fire('touchstart', 10);
      fire('touchmove', 40);
      fire('touchmove', 300);
      fire('touchend', 0);
    });
    backdrop.remove();
    expect(onRefresh).not.toHaveBeenCalled();
  });
});
