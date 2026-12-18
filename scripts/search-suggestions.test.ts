import { expect, test } from 'bun:test';
import { matchesMemoryQuery, parseMemoryQuery } from '../src/lib/memorySearch';
import { searchSuggestions } from '../src/lib/searchSuggestions';
import type { ExplorerData, ExplorerMemory } from '../src/lib/types';

test('suggestions mix distinct formats, subjects and filters backed by indexed posts', () => {
  const cities = ['London', 'Lisbon', 'Prague', 'Paris', 'Seoul', 'Manila', 'Oslo', 'Toronto'];
  const memories = Array.from({ length: 144 }, (_, i) => ({
    id: String(i), month: i % 12 + 1, year: 2023 + i % 4, day: (i % 28) + 1,
    city: cities[i % cities.length], timeFormatted: String(i % 24) + ':00',
    retakeCounter: i % 4, isLate: !!(i % 2), isVideo: i % 3 === 0, caption: 'A post', btsPath: 'clip.mp4',
    social: { isMain: i % 2 === 0, music: 'Song', realmojis: [], comments: [{ username: 'person' + i }] },
  })) as unknown as ExplorerMemory[];
  const archive = { memories, uniqueCities: cities } as ExplorerData;
  const topics = ['Dogs', 'Beach', 'Pink', 'Green', 'Coffee in selfie', 'Boats on back camera', 'Street art', 'Blue'];
  const seeds = memories.map((m, i) => ({ id: m.id, topic: topics[i] ?? null }));
  const examples = searchSuggestions(archive, seeds);
  expect(examples.length).toBeGreaterThan(48);
  expect(new Set(examples).size).toBe(examples.length);
  expect(examples.join(' ')).toMatch(/selfie/);
  expect(examples.join(' ')).toContain('@person');
  expect(examples.join(' ')).toContain('Late posts');
  expect(examples.join(' ')).toContain('retakes');
  const years = examples.flatMap(s => s.match(/\b20\d\d\b/g) ?? []);
  expect(new Set(years).size).toBe(years.length);
  for (const example of examples) {
    const q = parseMemoryQuery(example, archive);
    expect(memories.some((m, i) => {
      if (!matchesMemoryQuery(m, q)) return false;
      if (q.weekday != null && new Date(Date.UTC(m.year, m.month-1, m.day)).getUTCDay() !== q.weekday) return false;
      if (q.hour != null && q.hour !== i % 24) return false;
      return !q.phrase || q.phrase === '@person' + i || topics[i]?.toLowerCase().startsWith(q.phrase);
    }), example).toBe(true);
  }
});

test('missing posts and unindexed photos never supply examples', () => {
  const archive = { memories: [] } as unknown as ExplorerData;
  expect(searchSuggestions(archive, [{ id: 'missing', topic: 'Dogs' }])).toEqual([]);
});
