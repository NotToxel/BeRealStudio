import { expect, test } from 'bun:test';
import { friendDirectory, timeline, summary, publication, groupBy } from '../src/lib/interactionStats';
import { avatarDirectory, initials } from '../src/lib/avatars';
import type { ExplorerData, ExplorerMemory } from '../src/lib/types';

const t = '2025-01-01T12:00:00Z';
const memory = {
  id: '1',
  takenAt: t,
  social: {
    takenAt: t,
    postedAt: '2025-01-01T12:00:10Z',
    realmojis: [
      { username: 'alex', emoji: '👻', url: 'first', postedAt: t },
      { username: 'alex', emoji: '👻', url: 'second', postedAt: '2025-01-01T12:00:12Z' },
    ],
    comments: [{ username: 'me', text: 'test', postedAt: '2025-01-01T12:00:16Z' }],
  },
} as ExplorerMemory;

test('retains historical emoji and early actions without skewing response delays', () => {
  const events = timeline([memory]);
  expect(events).toHaveLength(3);
  expect(summary(events)).toMatchObject({ posts: 1, comments: 1, reactions: 2, excluded: 1, median: 4000 });
  expect(summary(events.filter((row) => row.user !== 'me'))).toMatchObject({ comments: 0, median: 2000 });
  expect(groupBy(events, (row) => row.user)).toHaveLength(2);
});
test('unknown publication times and GDPR-only records do not dilute delays', () => {
  expect(
    publication([
      memory,
      { ...memory, social: { ...memory.social!, postedAt: t } },
      { ...memory, social: undefined },
    ]),
  ).toEqual({ covered: 2, unknown: 1, median: 10000 });
});

test('friend records are optional and can be combined with later activity', () => {
  expect(friendDirectory(null).size).toBe(0);
  const friends = friendDirectory([null, false, {friendUsername:42}, {friendUsername:'@Alex',friendFullname:'Alex Example'},
    {friendUsername:'alex', createdAt:'2024-05-06T00:00:00Z'}, {username:'friend',createdAt:'no date'}]);
  expect(friends.size).toBe(2);
  expect(friends.get('alex')).toMatchObject({name:'Alex Example',since:Date.parse('2024-05-06T00:00:00Z')});
  expect(friends.get('friend')?.since).toBeUndefined();
});

test('profile initials prefer first and last names, falling back to one handle letter', () => {
  expect(initials('  Hope   Hui ', 'hopehui')).toBe('HH');
  expect(initials('Evangelyn', 'evee133')).toBe('E');
  expect(initials('Ana Maria Cruz', 'ana')).toBe('AC');
  expect(initials(' ', '@stephen')).toBe('S');
  expect(initials(undefined, '')).toBe('?');
});

test('profile colours cycle through the palette independently of roster order', () => {
  const friends = Array.from({ length: 14 }, (_, i) => ({ friendUsername: 'Friend' + i }));
  const data = { friends, memories: [] } as unknown as ExplorerData;
  const profiles = avatarDirectory(data, []);
  const colors = Array.from(profiles.values(), p => p.color);
  expect(new Set(colors.slice(0, 7)).size).toBe(7);
  expect(colors.slice(7)).toEqual(colors.slice(0, 7));
  expect(avatarDirectory({ ...data, friends: friends.reverse() }, [])).toEqual(profiles);
});

test('later imports append new people and reserve colours for returning people', () => {
  const archive = (...names: string[]) => ({
    friends: names.map(friendUsername => ({ friendUsername })),
    memories: [],
  } as unknown as ExplorerData);
  const order: number[] = [];
  const before = avatarDirectory(archive('Alex', 'Sam', 'Lou'), order);
  const restored = JSON.parse(JSON.stringify(order)) as number[];
  const after = avatarDirectory(archive('new', '@ALEX', 'Lou', 'another'), restored);
  expect(restored.slice(0, order.length)).toEqual(order);
  expect(restored.length).toBe(5);
  expect(after.get('alex')).toEqual(before.get('alex'));
  expect(after.get('lou')).toEqual(before.get('lou'));
  expect(avatarDirectory(archive('sam'), restored).get('sam')).toEqual(before.get('sam'));
  expect(restored.length).toBe(5);
});
