import type { ExplorerMemory } from './types';
import type { Reaction, Comment } from './morphe';

export type Interaction = {
  event: Reaction | Comment;
  memory: ExplorerMemory;
  time: number;
  delay: number;
  user: string;
};
export function timeline(memories: ExplorerMemory[]) {
  const result: Interaction[] = [];
  for (const memory of memories) {
    const s = memory.social;
    if (!s) continue;
    for (const event of [...s.realmojis, ...s.comments]) {
      const time = Date.parse(event.postedAt);
      result.push({ event, memory, user: event.username, time, delay: time - Date.parse(s.postedAt) });
    }
  }
  return result.sort((a, b) => b.time - a.time);
}
export function median(values: number[]) {
  if (!values.length) return undefined;
  const sorted = values.slice().sort((a, b) => a - b);
  return (sorted[Math.floor((sorted.length - 1) / 2)] + sorted[Math.floor(sorted.length / 2)]) / 2;
}
export function summary(events: Interaction[]) {
  const delays = events.map((e) => e.delay).filter((d) => d >= 0);
  const posts = new Set(events.map((e) => e.memory.id));
  const reactions = events.filter((e) => 'emoji' in e.event).length;
  return {
    posts: posts.size,
    reactions,
    comments: events.length - reactions,
    median: median(delays),
    excluded: events.length - delays.length,
    first: events.at(-1)?.time,
    last: events[0]?.time,
  };
}
export function groupBy<T>(values: T[], key: (item: T) => string) {
  const groups = new Map<string, T[]>();
  for (const item of values) {
    const k = key(item);
    if (!groups.has(k)) groups.set(k, []);
    groups.get(k)!.push(item);
  }
  return [...groups.entries()];
}
export function publication(memories: ExplorerMemory[]) {
  const known = memories.flatMap((m) =>
    m.social ? [Date.parse(m.social.postedAt) - Date.parse(m.social.takenAt)] : [],
  );
  const positive = known.filter((g) => g > 0);
  return { covered: known.length, unknown: known.length - positive.length, median: median(positive) };
}

export type Friend = { username: string; name: string; since?: number };
export function friendDirectory(records: unknown) {
  const friends = new Map<string, Friend>();
  if (!Array.isArray(records)) return friends;
  for (const record of records) {
    if (!record || typeof record !== 'object') continue;
    const text = (...keys: string[]) => {
      for (const key of keys) {
        const value = (record as Record<string, unknown>)[key];
        if (typeof value === 'string' && value.trim()) return value.trim();
      }
      return '';
    };
    const username = text('friendUsername', 'username').replace(/^@/, '');
    if (!username || /\s/.test(username)) continue;
    const key = username.toLowerCase();
    const previous = friends.get(key);
    const date = Date.parse(text('createdAt', 'friendsSince'));
    friends.set(key, {
      username: previous?.username || username,
      name: text('friendFullname', 'friendFullName', 'fullName', 'fullname') || previous?.name || '',
      since: Number.isFinite(date) ? date : previous?.since,
    });
  }
  return friends;
}
