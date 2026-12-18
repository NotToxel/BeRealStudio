import { matchesMemoryQuery, parseMemoryQuery, weekdays } from './memorySearch';
import type { ExplorerData } from './types';

// The native index supplies a matching post for each ranked scene or colour,
// plus a sample of readable posts for metadata and exact handle searches.
export type SuggestionSeed = { id: string; topic: string | null };

const months = 'January February March April May June July August September October November December'.split(' ');
const seasons = ['Winter', 'Spring', 'Summer', 'Autumn'];
const colors = new Set('Red Orange Yellow Green Teal Blue Purple Pink Brown Black Grey White'.split(' '));

export function searchSuggestions(archive: ExplorerData, seeds: SuggestionSeed[]): string[] {
  const posts = new Map(archive.memories.map(m => [m.id, m]));
  const groups = new Map<string, Set<string>>();
  const years = new Set<number>();
  const handles = new Set<string>();

  for (const { id, topic } of seeds) {
    const m = posts.get(id);
    if (!m) continue;
    const day = new Date(Date.UTC(m.year, m.month - 1, m.day)).getUTCDay();
    const hour = Number(m.timeFormatted.split(':')[0]);
    const time = 'at ' + String(hour).padStart(2, '0') + ':00';
    const weekday = 'on ' + weekdays[day] + 's';
    const month = months[m.month - 1];
    const season = seasons[Math.floor((m.month % 12) / 3)];
    const place = m.city || m.suburb || m.country;
    const features = [
      m.social?.music && 'music', m.social?.comments.length && 'comments',
      m.social?.realmojis.length && 'RealMojis', m.btsPath && 'BTS',
      m.isVideo && 'video', m.caption && 'caption', m.location && 'location',
    ].filter((value): value is string => !!value);
    const feature = features.length ? features[(m.day + hour) % features.length] : undefined;
    const kind = m.social?.isMain == null ? '' : m.social.isMain ? 'Main posts' : 'Bonus posts';

    // Reject collisions such as a city named after a season, or a username
    // parsed as a camera modifier. Never substitute an unrelated visual phrase.
    const add = (group: string, text: string, expected = '') => {
      const bucket = groups.get(group) ?? new Set<string>();
      if (bucket.size >= 12 || bucket.has(text) || text.length > 56) return false;
      const query = parseMemoryQuery(text, archive);
      if (query.phrase !== expected.toLowerCase() || !matchesMemoryQuery(m, query) ||
          (query.weekday != null && query.weekday !== day) || (query.hour != null && query.hour !== hour)) return false;
      bucket.add(text);
      groups.set(group, bucket);
      return true;
    };

    if (topic) {
      const subject = topic.replace(/ (on back camera|in selfie)$/, '');
      const group = subject !== topic ? 'camera' : colors.has(subject) ? 'colour' : 'scene';
      if (group === 'camera') {
        add(group, topic, subject);
        continue;
      }
      const modifiers = [place && 'near ' + place, feature && 'with ' + feature,
        'in ' + season, weekday, time, 'during ' + month, m.isLate && 'posted late'].filter(Boolean);
      const offset = (groups.get(group)?.size ?? 0) % modifiers.length;
      for (let i = 0; i < modifiers.length; i++) {
        if (add(group, topic + ' ' + modifiers[(i + offset) % modifiers.length], subject)) break;
      }
      continue;
    }

    if (place) {
      add('place', season + ' in ' + place);
      if (feature) add('local activity', 'Memories near ' + place + ' with ' + feature);
    }
    if (m.retakeCounter != null) {
      const count = m.retakeCounter === 1 ? '1 retake' : m.retakeCounter + ' retakes';
      add('retakes', 'Photos with ' + count + ' ' + weekday);
    }
    if (m.isLate) add('late', 'Late posts in ' + month);
    if (kind) add('post type', kind + ' ' + weekday);
    if (feature) {
      add('activity', month + ' with ' + feature);
      add('time', 'Photos with ' + feature + ' ' + time);
      if (kind) add('social', kind + ' with ' + feature);
    }
    const year = m.year - Number(m.month < 3);
    if (!years.has(year) && add('year', season + ' ' + year + (feature ? ' with ' + feature : ''))) years.add(year);
    add('clock', 'Weekday:' + weekdays[day] + ' ' + time);
    add('calendar', 'Photos ' + weekday + ' in ' + month);
    if (m.social && handles.size < 10) {
      for (const { username } of [...m.social.comments, ...m.social.realmojis]) {
        const handle = '@' + username;
        if (!/^@[\p{L}\p{N}][\p{L}\p{N}._-]*$/u.test(handle) || handles.has(handle.toLowerCase())) continue;
        if (add('people', handle + ' in ' + season, handle)) handles.add(handle.toLowerCase());
        break;
      }
    }
  }

  // Space similar formats apart. Prefer an unseen subject over a second
  // variation of the last place, feature, weekday or time of day.
  const result: string[] = [];
  const recent: Set<string>[] = [];
  const words = (s: string) => new Set(s.toLowerCase().split(/\s+/).filter(w =>
    !['in', 'during', 'near', 'with', 'posts', 'memories', 'photos'].includes(w)));
  const buckets = [...groups.values()];
  while (result.length < 96) {
    const before = result.length;
    for (const bucket of buckets) {
      const next = [...bucket].find(text => !recent.some(previous => [...words(text)].some(w => previous.has(w))));
      if (!next) continue;
      bucket.delete(next);
      result.push(next);
      recent.push(words(next));
      if (recent.length > 3) recent.shift();
      if (result.length === 96) break;
    }
    if (result.length === before) break;
  }
  return result;
}
