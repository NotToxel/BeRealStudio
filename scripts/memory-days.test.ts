import { expect, test } from 'bun:test';
import type { ExplorerData, ExplorerMemory } from '../src/lib/types';
import { mainPost, resolveMemoryDays } from '../src/lib/memoryDays';

function post(takenAt: string, isMain?: boolean) {
  const [year, month, day] = takenAt.slice(0, 10).split('-').map(Number);
  return {
    id: takenAt, takenAt, year, month, day, dayNumber: String(day),
    monthKey: takenAt.slice(0, 7), dateFormatted: takenAt.slice(0, 10),
    social: isMain === undefined ? undefined : { isMain },
    isLate: true, lateDuration: 'Late', lateInSeconds: 60,
  } as ExplorerMemory;
}

test('overnight extras follow the prior main across New Year without changing capture order', () => {
  const first = post('2025-12-31T16:00Z', true);
  const extra = post('2026-01-01T02:00Z', false);
  const next = post('2026-01-01T13:00Z', true);
  const later = post('2026-01-01T19:00Z', false);
  const data = { memories: [later, next, extra, first] } as ExplorerData;
  resolveMemoryDays(data);
  expect(data.memories).toEqual([later, next, extra, first]);
  expect(extra).toMatchObject({ year: 2025, month: 12, day: 31, dateFormatted: '2025-12-31', takenAt: '2026-01-01T02:00Z', isLate: false });
  expect(extra.lateInSeconds).toBeUndefined();
  expect(later.day).toBe(1);
  expect(later.isLate).toBe(false);
  expect(next.isLate).toBe(true);
  expect(mainPost([extra, first])).toBe(first);
  expect(mainPost([later, next])).toBe(next);
});

test('a missing main does not promote an extra or attach it to a distant day', () => {
  const extra = post('2026-01-09T00:30Z', false);
  resolveMemoryDays({ memories: [extra, post('2026-01-01T12:00Z', true)] } as ExplorerData);
  expect(extra.day).toBe(9);
  expect(extra.isLate).toBe(false);
  expect(mainPost([extra])).toBeUndefined();
});

test('GDPR falls back to the earliest post within the assigned cycle', () => {
  const first = post('2026-01-01T13:00Z');
  const later = post('2026-01-01T14:00Z');
  resolveMemoryDays({ memories: [later, first] } as ExplorerData);
  expect(mainPost([later, first])).toBe(first);
  expect(later.isLate).toBe(false);
  expect(first.isLate).toBe(true);
});
