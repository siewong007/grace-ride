import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { MemoryRouter, useSearchParams } from 'react-router-dom';
import { api, ApiError, clearApiCache, clearClientSessionStorage, post, uploadFile, useApi } from './api';
import { AuthProvider, useAuth } from './auth';

function deferredResponse() {
  let resolve!: (response: Response) => void;
  const promise = new Promise<Response>((r) => {
    resolve = r;
  });
  return { promise, resolve };
}

function response(value: string) {
  return new Response(JSON.stringify({ value }), { status: 200 });
}

function Harness() {
  const [params, setParams] = useSearchParams();
  const { data, error } = useApi<{ value: string }>(`/members?sort=${params.get('sort')}`);
  return (
    <div>
      <output data-testid="value">{data?.value ?? ''}</output>
      <output data-testid="error">{error ?? ''}</output>
      <button onClick={() => setParams({ sort: 'desc' })}>Desc</button>
    </div>
  );
}

function AuthStatusProbe() {
  const { me, loading } = useAuth();
  return <output data-testid="auth-status">{loading ? 'loading' : me ? me.name : 'anon'}</output>;
}

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe('useApi stale responses and request cancellation', () => {
  it('does not let an older query response replace newer data', async () => {
    const requests: ReturnType<typeof deferredResponse>[] = [];
    vi.stubGlobal('fetch', vi.fn(() => {
      const request = deferredResponse();
      requests.push(request);
      return request.promise;
    }));

    render(
      <MemoryRouter initialEntries={['/members?sort=asc']}>
        <Harness />
      </MemoryRouter>,
    );

    await waitFor(() => expect(requests).toHaveLength(1));
    fireEvent.click(screen.getByRole('button', { name: 'Desc' }));
    await waitFor(() => expect(requests).toHaveLength(2));

    await act(async () => requests[1].resolve(response('desc')));
    await waitFor(() => expect(screen.getByTestId('value')).toHaveTextContent('desc'));

    await act(async () => requests[0].resolve(response('asc')));
    expect(screen.getByTestId('value')).toHaveTextContent('desc');
  });

  it('aborts in-flight requests when path changes or unmounts without setting an error', async () => {
    const signals: AbortSignal[] = [];
    vi.stubGlobal(
      'fetch',
      vi.fn((_input: RequestInfo | URL, init?: RequestInit) => {
        if (init?.signal) signals.push(init.signal);
        return new Promise<Response>((_resolve, reject) => {
          init?.signal?.addEventListener('abort', () => {
            reject(new DOMException('Aborted', 'AbortError'));
          });
        });
      }),
    );

    const { unmount } = render(
      <MemoryRouter initialEntries={['/members?sort=asc']}>
        <Harness />
      </MemoryRouter>,
    );

    await waitFor(() => expect(signals).toHaveLength(1));
    expect(signals[0].aborted).toBe(false);

    fireEvent.click(screen.getByRole('button', { name: 'Desc' }));
    await waitFor(() => expect(signals).toHaveLength(2));
    expect(signals[0].aborted).toBe(true);
    expect(signals[1].aborted).toBe(false);
    expect(screen.getByTestId('error')).toHaveTextContent('');

    unmount();
    expect(signals[1].aborted).toBe(true);
  });
});

describe('AuthProvider network polling hygiene', () => {
  it('does not poll /api/auth/me when unauthenticated', async () => {
    vi.useFakeTimers();
    const fetchMock = vi.fn().mockResolvedValue(new Response(JSON.stringify({ error: 'unauthorized' }), { status: 401 }));
    vi.stubGlobal('fetch', fetchMock);

    render(
      <AuthProvider>
        <AuthStatusProbe />
      </AuthProvider>,
    );

    await act(async () => {
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(screen.getByTestId('auth-status')).toHaveTextContent('anon');
    expect(fetchMock).toHaveBeenCalledTimes(1);

    await act(async () => {
      vi.advanceTimersByTime(120_000);
      await Promise.resolve();
    });
    expect(fetchMock).toHaveBeenCalledTimes(1);
  });
});

describe('api GET deduplication & ref-counted abort handling', () => {
  it('shares a single fetch across concurrent callers and keeps request alive until all abort', async () => {
    const deferred = deferredResponse();
    const signals: AbortSignal[] = [];
    const fetchMock = vi.fn((_input: RequestInfo | URL, init?: RequestInit) => {
      if (init?.signal) signals.push(init.signal);
      return deferred.promise;
    });
    vi.stubGlobal('fetch', fetchMock);

    const c1 = new AbortController();
    const c2 = new AbortController();
    const p1 = api<{ value: string }>('/shared', { signal: c1.signal });
    const p2 = api<{ value: string }>('/shared', { signal: c2.signal });

    expect(fetchMock).toHaveBeenCalledTimes(1);
    expect(signals[0].aborted).toBe(false);

    // Aborting one caller rejects only that caller while the shared fetch stays open for the second caller.
    c1.abort();
    await expect(p1).rejects.toMatchObject({ name: 'AbortError' });
    expect(signals[0].aborted).toBe(false);

    deferred.resolve(response('shared-ok'));
    await expect(p2).resolves.toEqual({ value: 'shared-ok' });

    // A second pair of callers where every caller aborts DOES abort the underlying fetch signal.
    const signals2: AbortSignal[] = [];
    const d2 = deferredResponse();
    const fetchMock2 = vi.fn((_input: RequestInfo | URL, init?: RequestInit) => {
      if (init?.signal) signals2.push(init.signal);
      return d2.promise;
    });
    vi.stubGlobal('fetch', fetchMock2);

    const a1 = new AbortController();
    const a2 = new AbortController();
    const q1 = api<{ value: string }>('/shared-abort', { signal: a1.signal });
    const q2 = api<{ value: string }>('/shared-abort', { signal: a2.signal });
    expect(fetchMock2).toHaveBeenCalledTimes(1);
    a1.abort();
    expect(signals2[0].aborted).toBe(false);
    a2.abort();
    expect(signals2[0].aborted).toBe(true);
    await expect(q1).rejects.toMatchObject({ name: 'AbortError' });
    await expect(q2).rejects.toMatchObject({ name: 'AbortError' });
  });
});

describe('uploadFile session & error handling', () => {
  it('dispatches gr:unauthorized on 401 and gr:session-locked on 423', async () => {
    const onUnauth = vi.fn();
    const onLocked = vi.fn();
    window.addEventListener('gr:unauthorized', onUnauth);
    window.addEventListener('gr:session-locked', onLocked);
    try {
      vi.stubGlobal(
        'fetch',
        vi.fn()
          .mockResolvedValueOnce(new Response(JSON.stringify({ error: 'unauthorized' }), { status: 401 }))
          .mockResolvedValueOnce(
            new Response(JSON.stringify({ error: 'locked', code: 'SESSION_LOCKED' }), { status: 423 }),
          ),
      );
      const file = new File(['abc'], 'receipt.png', { type: 'image/png' });

      await expect(uploadFile(file)).rejects.toBeInstanceOf(ApiError);
      expect(onUnauth).toHaveBeenCalledTimes(1);
      expect(onLocked).toHaveBeenCalledTimes(0);

      await expect(uploadFile(file)).rejects.toBeInstanceOf(ApiError);
      expect(onLocked).toHaveBeenCalledTimes(1);
    } finally {
      window.removeEventListener('gr:unauthorized', onUnauth);
      window.removeEventListener('gr:session-locked', onLocked);
    }
  });
});

function SwrProbe({ path }: { path: string }) {
  const { data, loading, refreshing } = useApi<{ value: string }>(path);
  return (
    <div>
      <output data-testid="swr-loading">{String(loading)}</output>
      <output data-testid="swr-refreshing">{String(refreshing)}</output>
      <output data-testid="swr-value">{data?.value ?? ''}</output>
    </div>
  );
}

describe('api SWR GET cache & invalidation', () => {
  it('serves warm cache immediately with loading=false and revalidates in background', async () => {
    clearApiCache();
    const first = deferredResponse();
    const second = deferredResponse();
    const fetchMock = vi.fn()
      .mockImplementationOnce(() => first.promise)
      .mockImplementationOnce(() => second.promise);
    vi.stubGlobal('fetch', fetchMock);

    const view = render(<SwrProbe path="/swr-items" />);
    expect(screen.getByTestId('swr-loading')).toHaveTextContent('true');

    await act(async () => first.resolve(response('v1')));
    await waitFor(() => expect(screen.getByTestId('swr-value')).toHaveTextContent('v1'));
    expect(screen.getByTestId('swr-loading')).toHaveTextContent('false');
    view.unmount();

    // Remounting renders warm v1 immediately with loading=false while revalidating silently
    render(<SwrProbe path="/swr-items" />);
    expect(screen.getByTestId('swr-loading')).toHaveTextContent('false');
    expect(screen.getByTestId('swr-value')).toHaveTextContent('v1');
    expect(screen.getByTestId('swr-refreshing')).toHaveTextContent('true');

    await act(async () => second.resolve(response('v2')));
    await waitFor(() => expect(screen.getByTestId('swr-value')).toHaveTextContent('v2'));
    expect(screen.getByTestId('swr-refreshing')).toHaveTextContent('false');
  });

  it('invalidates cached GET entries on mutations and session clears', async () => {
    clearApiCache();
    const fetchMock = vi.fn()
      .mockResolvedValueOnce(response('cached-1'))
      .mockResolvedValueOnce(response('mutated-ok'))
      .mockResolvedValueOnce(response('cached-2'))
      .mockResolvedValueOnce(response('cached-3'));
    vi.stubGlobal('fetch', fetchMock);

    await expect(api<{ value: string }>('/swr-mut')).resolves.toEqual({ value: 'cached-1' });
    await post('/swr-mut', { ok: true });

    // Cache was cleared by post(), so useApi starts cold with loading=true
    const v1 = render(<SwrProbe path="/swr-mut" />);
    expect(screen.getByTestId('swr-loading')).toHaveTextContent('true');
    await waitFor(() => expect(screen.getByTestId('swr-value')).toHaveTextContent('cached-2'));
    v1.unmount();

    // Session lock / unauthorized / clearClientSessionStorage also purge SWR cache
    window.dispatchEvent(new Event('gr:session-locked'));
    const v2 = render(<SwrProbe path="/swr-mut" />);
    expect(screen.getByTestId('swr-loading')).toHaveTextContent('true');
    await waitFor(() => expect(screen.getByTestId('swr-value')).toHaveTextContent('cached-3'));
    v2.unmount();

    clearClientSessionStorage();
    window.dispatchEvent(new Event('gr:unauthorized'));
  });
});
