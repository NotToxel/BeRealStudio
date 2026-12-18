import { expect, test } from 'bun:test';
import { matchesMemoryQuery, parseMemoryQuery, parseCaptureTime } from '../src/lib/memorySearch';
import type { ExplorerData, ExplorerMemory } from '../src/lib/types';

const archive = { uniqueCities: ['London', 'St. Albans'], uniqueCountries: ['United Kingdom'] } as ExplorerData;
const memory = (city: string, year: number, month: number, day = 1) => ({
  city, year, month, day, monthKey: `${year}-${String(month).padStart(2, '0')}`,
}) as ExplorerMemory;

test('a scene can be combined with an archive place and a season', () => {
  const query = parseMemoryQuery('dogs in St. Albans in summer 2024', archive);
  expect(query.phrase).toBe('dogs');
  expect(matchesMemoryQuery(memory('St. Albans', 2024, 7), query)).toBe(true);
  expect(matchesMemoryQuery(memory('London', 2024, 7), query)).toBe(false);
  expect(matchesMemoryQuery(memory('St. Albans', 2024, 12), query)).toBe(false);
});

test('winter crosses years and date ranges include their endpoints', () => {
  const winter = parseMemoryQuery('snow in London in winter 2024', archive);
  expect(matchesMemoryQuery(memory('London', 2025, 1), winter)).toBe(true);
  expect(matchesMemoryQuery(memory('London', 2024, 1), winter)).toBe(false);
  const dates = parseMemoryQuery('screens in London from 2024-03-01 to 2024-05-01', archive);
  expect(dates.phrase).toBe('screens');
  expect(matchesMemoryQuery(memory('London', 2024, 5), dates)).toBe(true);
  expect(matchesMemoryQuery(memory('London', 2024, 5, 2), dates)).toBe(false);
});

test('this time of year spans adjacent months in any archive year', () => {
  const query = parseMemoryQuery('street lights around this time of year', archive, new Date(2026, 0, 8));
  expect(query.phrase).toBe('street lights');
  expect(matchesMemoryQuery(memory('London', 2024, 12), query)).toBe(true);
  expect(matchesMemoryQuery(memory('London', 2025, 2), query)).toBe(true);
  expect(matchesMemoryQuery(memory('London', 2024, 8), query)).toBe(false);
});

test('capture time tokens combine with search terms and preserve midnight and Sunday', () => {
  expect(parseCaptureTime('weekday:Sun dogs hour:00:00 in London')).toEqual({ phrase: 'dogs in london', weekday: 0, hour: 0 });
  expect(parseCaptureTime('hour:18 weekday:Friday')).toEqual({ phrase: '', weekday: 5, hour: 18 });
  expect(parseCaptureTime('Friday night hour:24 weekday:unknown').phrase).toBe('friday night hour:24 weekday:unknown');
});

test('AI metadata filters leave only the visual or keyword phrase', () => {
  const q = parseMemoryQuery('dogs with music bonus posts weekday:Friday hour:0 in summer 2024', null);
  expect(q.phrase).toBe('dogs');
  expect(q.music).toBe(true);
  expect(q.main).toBe(false);
  expect(q.hour).toBe(0);
  expect(q.weekday).toBe(5);
  expect(q.year).toBe(2024);
});

test('late phrases filter posts and leave the visual search intact', () => {
  for (const phrase of ['late', 'posted late', 'late posts', 'is:late']) {
    const query = parseMemoryQuery('dogs ' + phrase, archive);
    expect(query).toEqual({ phrase: 'dogs', late: true });
    const m = memory('London', 2024, 5);
    expect(matchesMemoryQuery(m, query)).toBe(false);
    expect(matchesMemoryQuery({ ...m, isLate: true }, query)).toBe(true);
  }
  expect(parseMemoryQuery('chocolate', archive)).toEqual({ phrase: 'chocolate' });
});

test('camera phrases combine with scenes, dates and places', () => {
  for (const camera of ['camera:front', 'in selfie', 'secondary', 'on the front camera']) {
    expect(parseMemoryQuery('coffee ' + camera + ' in London', archive))
      .toEqual({ phrase: 'coffee', camera: 'secondary', place: 'london' });
  }
  for (const camera of ['camera:back', 'primary', 'on back camera']) {
    expect(parseMemoryQuery(camera + ' dogs in 2025', archive))
      .toEqual({ phrase: 'dogs', camera: 'primary', year: 2025 });
  }
});

test('AI search combines natural weekdays and hours with camera and scene filters', () => {
  expect(parseMemoryQuery('City lights on Fridays at 21:00 on back camera', archive)).toMatchObject({
    phrase: 'city lights', weekday: 5, hour: 21, camera: 'primary',
  });
  expect(parseMemoryQuery('Coffee on Sunday at 00:00', archive)).toMatchObject({
    phrase: 'coffee', weekday: 0, hour: 0,
  });
});
test('retake searches combine with scenes and exclude unknown counts even for zero', () => {
  const results = (text: string) => {
    const query = parseMemoryQuery(text, archive);
    expect(query.phrase).toBe('dogs');
    return [null, 0, 1, 2, 3].filter(retakeCounter =>
      matchesMemoryQuery({ ...memory('London', 2024, 7), retakeCounter }, query));
  };
  expect(results('dogs with no retakes')).toEqual([0]);
  expect(results('dogs with 1 retake')).toEqual([1]);
  expect(results('dogs with at least two retakes in London')).toEqual([2, 3]);
  expect(results('dogs with fewer than 2 retakes')).toEqual([0, 1]);
  expect(results('dogs after 2+ retakes')).toEqual([2, 3]);
  expect(results('dogs retakes:3')).toEqual([3]);
  expect(results('dogs with retakes')).toEqual([1, 2, 3]);
});
