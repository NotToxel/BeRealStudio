import { expect, test } from 'bun:test';
import { matching, type Social } from '../src/lib/morphe';

test('absence filters include unlinked posts and respect other facets', () => {
  const empty: Social = { id: 'a', postedAt: '', takenAt: '', isMain: true, visibility: [], realmojis: [], comments: [] };
  for (const post of [undefined, empty]) {
    expect(matching(post, { activity: 'none', emoji: 'none' })).toBe(true);
    expect(matching(post, { activity: 'none', person: 'sam' })).toBe(false);
  }
  expect(matching(undefined, { emoji: 'none', post: 'main' })).toBe(false);
  expect(matching({ ...empty, music: 'Song' }, { activity: 'none' })).toBe(false);
  expect(matching({ ...empty, music: 'Song' }, { activity: ['none', 'music'], emoji: 'none' })).toBe(true);
});
