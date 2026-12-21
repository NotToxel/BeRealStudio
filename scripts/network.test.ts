import { afterEach, expect, test } from 'bun:test';
import { fetchResource } from '../src/lib/network';

const original = globalThis.fetch;
const url = 'https://example.invalid/style';
afterEach(() => { globalThis.fetch = original; });

for (const message of ['Failed to fetch', 'DNS lookup failed']) {
  test(message + ' leaves the next request usable', async () => {
    const owner = new AbortController();
    globalThis.fetch = (async () => { throw new TypeError(message); }) as typeof fetch;
    await expect(fetchResource(url, 'json', owner.signal)).rejects.toThrow(message);
    globalThis.fetch = (async () => Response.json({ version: 8 })) as typeof fetch;
    expect(await fetchResource(url, 'json', owner.signal)).toEqual({ version: 8 });
  });
}

test('rejects server errors before parsing the body', async () => {
  globalThis.fetch = (async () => new Response('oops', { status: 500 })) as typeof fetch;
  await expect(fetchResource(url, 'json', new AbortController().signal)).rejects.toThrow('HTTP 500');
});

for (const stage of ['headers', 'body']) {
  test('deadline aborts stalled ' + stage, async () => {
    globalThis.fetch = (async (_url, init) => {
      const stalled = new Promise<Response>((_, reject) => {
        init!.signal!.addEventListener('abort', () => reject(new Error('aborted')));
      });
      return stage === 'headers' ? stalled : { ok: true, json: () => stalled } as unknown as Response;
    }) as typeof fetch;
    await expect(fetchResource(url, 'json', new AbortController().signal, 20)).rejects.toThrow('aborted');
  });
}

test('slow successful tile and navigation cancellation', async () => {
  globalThis.fetch = (async (_url, init) => new Promise<Response>((resolve, reject) => {
    const timer = setTimeout(() => resolve(new Response('tile')), 30);
    init!.signal!.addEventListener('abort', () => { clearTimeout(timer); reject(new Error('aborted')); });
  })) as typeof fetch;
  const owner = new AbortController();
  const data = await fetchResource(url, 'arrayBuffer', owner.signal);
  expect(new TextDecoder().decode(data)).toBe('tile');
  const pending = fetchResource(url, 'arrayBuffer', owner.signal);
  owner.abort();
  await expect(pending).rejects.toThrow('aborted');
});
