import { test, expect } from 'bun:test';
import { emptyProgress, processImages, retryable, type Task } from '../src/lib/imageQueue';
const profile: Task = { user: 'example', key: '@example', category: 'Profiles' };
async function simulate(errors: string[]) {
  const state = emptyProgress();
  let clock = 0;
  const attempts: number[] = [];
  await processImages(
    [profile],
    async () => {
      attempts.push(clock);
      const kind = errors.shift();
      if (kind) throw { kind, stage: 'profile', retryAfter: kind === 'limited' ? 42 : undefined };
    },
    state,
    () => {},
    () => true,
    () => false,
    async (ms) => {
      clock += ms;
    },
    () => clock,
  );
  return { state, attempts };
}
test('honours rate-limit wait before retry and counts successful task once', async () => {
  const { state, attempts } = await simulate(['limited']);
  expect(attempts).toEqual([0, 42000]);
  expect(state).toMatchObject({ done: 1, saved: 1, retries: 1, limited: 1 });
});
test('missing profile and denial have separate outcomes and no automatic retries', async () => {
  for (const kind of ['no_photo', 'missing', 'denied', 'mismatch']) {
    const { state, attempts } = await simulate([kind]);
    expect(attempts).toHaveLength(1);
    expect(retryable(state.failures[0].issue)).toBe(kind === 'denied');
  }
});
test('stops at two retries and keeps original identity for manual retry', async () => {
  const { state, attempts } = await simulate(['server', 'timeout', 'network']);
  expect(attempts).toHaveLength(3);
  expect(state.failures[0]).toMatchObject({ ...profile, issue: { kind: 'network' } });
  expect(state.done).toBe(1);
});
test('image workers share one queue and request every image exactly once', async () => {
  const tasks = Array.from({ length: 9 }, (_, i): Task => ({ ...profile, key: String(i), category: 'Instant' }));
  const seen: string[] = [];
  const state = emptyProgress();
  await processImages(
    tasks,
    async (t) => {
      seen.push(t.key);
    },
    state,
    () => {},
    () => true,
    () => false,
  );
  expect(seen.sort()).toEqual(tasks.map((t) => t.key));
  expect(state.done).toBe(9);
});

test('pause holds queued work and cancellation discards a late response', async () => {
  let paused = true;
  let active = true;
  let calls = 0;
  const state = emptyProgress();
  await processImages(
    [profile, { ...profile, key: '@second' }],
    async () => {
      calls++;
      active = false;
    },
    state,
    () => {},
    () => active,
    () => paused,
    async () => {
      expect(calls).toBe(0);
      paused = false;
    },
  );
  expect(calls).toBe(1);
  expect(state.done).toBe(0);
  expect(state.saved).toBe(0);
});

test('a persistent rate limit leaves a cooldown for the next run', async () => {
  const { state, attempts } = await simulate(['limited', 'limited', 'limited']);
  expect(attempts).toEqual([0, 42000, 84000]);
  expect(state.waitUntil).toBe(126000);
  expect(state.failures[0].issue.kind).toBe('limited');
});

test('a matching profile hash completes the check without counting a save', async () => {
  const state = emptyProgress();
  await processImages([profile], async () => 'unchanged' as const, state, () => {}, () => true, () => false);
  expect(state).toMatchObject({done: 1, saved: 0, unchanged: 1, failures: []});
});

test('an offline batch keeps the unattempted profiles available for retry', async () => {
  const state = emptyProgress();
  const tasks = Array.from({ length: 100 }, (_, i) => ({ ...profile, key: '@' + i }));
  let calls = 0, now = 0;
  await processImages(tasks, async () => {
    calls++;
    throw { kind: 'network', stage: 'profile' };
  }, state, () => {}, () => true, () => false, async ms => { now += ms; }, () => now);
  expect(calls).toBe(3);
  expect(state.done).toBe(tasks.length);
  expect(new Set(state.failures.map(f => f.key)).size).toBe(tasks.length);
});
