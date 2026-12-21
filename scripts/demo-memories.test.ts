import { expect, test } from 'bun:test';
import { readFileSync, readdirSync } from 'node:fs';
import { demoMemories, demoProfile } from '../src/lib/demoScenes';
import { populateDemoSidecar } from '../src/lib/demoSidecar';

test('demo photos are distinct local camera pairs in a compact package', () => {
  const memories = demoMemories();
  const photos = memories.flatMap(m => [m.primaryPath!, m.secondaryPath!]);
  expect(memories.length).toBe(48);
  expect(new Set(photos.map(path => Bun.hash(readFileSync('static' + path)))).size).toBe(96);
  const bytes = readdirSync('static/demo').reduce((total, file) =>
    total + readFileSync('static/demo/' + file).byteLength, 0);
  expect(bytes).toBeLessThan(3 * 1024 * 1024);
  expect(memories.every(m => !m.social)).toBe(true);
  for (const field of ['caption', 'location', 'isLate'] as const) {
    expect(memories.filter(m => m[field]).length).toBeGreaterThan(1);
    expect(memories.filter(m => !m[field]).length).toBeGreaterThan(1);
  }
});

test('each sidecar thread belongs to its original post with valid local reactions', () => {
  const memories = demoMemories();
  const { friends, events } = populateDemoSidecar(memories);
  const accounts = new Set([demoProfile.userName, ...friends.map(f => f.friendUsername)]);
  const portraits = new Set<string>();
  const mainDays = new Set<string>();
  for (const m of memories) {
    const thread = events[m.index]!;
    expect(thread).toBe(m.social!);
    expect(thread.id).toBe(m.id);
    if (thread.isMain) {
      expect(mainDays.has(m.dateFormatted)).toBe(false);
      mainDays.add(m.dateFormatted);
    }
    for (const event of [...thread.comments, ...thread.realmojis]) {
      expect(accounts.has(event.username)).toBe(true);
      expect(Date.parse(event.postedAt)).toBeGreaterThan(Date.parse(thread.postedAt));
      if ('url' in event) {
        expect(event.emoji).toBeTruthy();
        expect(event.url).toMatch(/^\/demo\/react\d-\d\.webp$/);
        portraits.add(event.url);
      }
    }
  }
  expect(mainDays.size).toBe(new Set(memories.map(m => m.dateFormatted)).size);
  expect(portraits.size).toBe(56);
  for (const path of portraits) expect(readFileSync('static' + path).length).toBeGreaterThan(0);
  expect(demoMemories().every(m => !m.social)).toBe(true);
});
