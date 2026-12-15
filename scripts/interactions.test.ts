import { expect, test } from 'bun:test';
import { friendDirectory, timeline, summary, publication, groupBy } from '../src/lib/interactionStats';
import type { ExplorerMemory } from '../src/lib/types';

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
