import type { ExplorerData, ExplorerMemory } from './types';

export const weekdays = ['Sunday', 'Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday'];

// Only explicit tokens constrain time. A caption like "Friday night" stays searchable.
export function parseCaptureTime(text: string) {
  let weekday: number | undefined;
  let hour: number | undefined;
  const phrase = text.trim().toLowerCase()
    .replace(/(?:^|\s)weekday:([a-z]+)(?=\s|$)/, (token, name: string) => {
      const index = weekdays.findIndex(day => day.toLowerCase() === name || day.slice(0, 3).toLowerCase() === name);
      if (index < 0) return token;
      weekday = index;
      return '';
    })
    .replace(/(?:^|\s)hour:([01]?\d|2[0-3])(?::00)?(?=\s|$)/, (_, value) => {
      hour = Number(value);
      return '';
    }).trim();
  return { phrase, weekday, hour };
}

const monthNames = 'january february march april may june july august september october november december'.split(' ');
const seasons: Record<string, number[]> = { spring: [3, 4, 5], summer: [6, 7, 8], autumn: [9, 10, 11], fall: [9, 10, 11], winter: [12, 1, 2] };

export interface MemoryQuery {
  phrase: string;
  place?: string;
  year?: number;
  months?: number[];
  from?: string;
  to?: string;
  winter?: boolean;
  weekday?: number;
  hour?: number;
  main?: boolean;
  minRetakes?: number;
  maxRetakes?: number;
  late?: boolean;
  camera?: 'primary' | 'secondary';
  music?: boolean;
  reactions?: boolean;
  comments?: boolean;
  realmojis?: boolean;
  bts?: boolean;
  caption?: boolean;
  video?: boolean;
  location?: boolean;
}

const escape = (value: string) => value.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

export function parseMemoryQuery(query: string, archive: ExplorerData | null, now = new Date()): MemoryQuery {
  let phrase = query.trim().toLowerCase().replace(/\s+/g, ' ');
  const result: MemoryQuery = { phrase: '' };
  const time = parseCaptureTime(phrase
    .replace(/\bon (sunday|monday|tuesday|wednesday|thursday|friday|saturday)s?\b/g, 'weekday:$1')
    .replace(/\bat ([01]?\d|2[0-3]):00\b/g, 'hour:$1'));
  phrase = time.phrase.replace(/\b(?:with |after )?(?:(at least|at most|more than|less than|fewer than|exactly) )?(no|zero|one|two|three|four|five|\d+)(\+)? retakes?\b|\bretakes?:(\d+)\b|\b(without|with) retakes\b/g,
    (_, comparison, count, plus, explicit, presence) => {
      const word = ['zero', 'one', 'two', 'three', 'four', 'five'].indexOf(count);
      const n = presence === 'with' ? 1 : presence || count === 'no' ? 0 : word >= 0 ? word : Number(explicit ?? count);
      if (comparison === 'more than') result.minRetakes = n + 1;
      else if (comparison === 'less than' || comparison === 'fewer than') result.maxRetakes = n - 1;
      else if (comparison === 'at most') result.maxRetakes = n;
      else if (comparison === 'at least' || plus || presence === 'with') result.minRetakes = n;
      else result.minRetakes = result.maxRetakes = n;
      return '';
    });
  if (time.weekday !== undefined) result.weekday = time.weekday;
  if (time.hour !== undefined) result.hour = time.hour;
  phrase = phrase.replace(/\b(?:is:late|posted late|late(?: posts?)?)\b/g, () => {
    result.late = true;
    return '';
  }).replace(/\b(?:(?:in|on) (?:the )?)?(?:camera:)?(primary|secondary|back|front|selfie)(?: camera)?\b/g, (_, view) => {
    result.camera = view === 'primary' || view === 'back' ? 'primary' : 'secondary';
    return '';
  }).replace(/\b(main|bonus) posts\b/g, (_, kind) => {
    result.main = kind === 'main';
    return '';
  }).replace(/\bwith (music|comments|reactions|realmojis|bts|caption|video|location)\b/g, (_, key) => {
    Object.assign(result, { [key]: true });
    return '';
  }).replace(/\s+/g, ' ').trim();
  const remove = (match: RegExpExecArray) => {
    phrase = (phrase.slice(0, match.index) + ' ' + phrase.slice(match.index + match[0].length)).replace(/\s+/g, ' ').trim();
  };

  const day = '\\d{4}-\\d{2}-\\d{2}';
  const range = new RegExp(`(?:^|\\s)(?:on |from |between )?(${day})(?:\\s*(?:to|through|and|\\.\\.)\\s*(${day}))?(?=$|[\\s,])`).exec(phrase);
  if (range) {
    const dates = [range[1], range[2] ?? range[1]].sort();
    [result.from, result.to] = dates;
    remove(range);
  }

  const recurring = /(?:^|\s)(?:around |at )?this time of (?:the )?year\b/.exec(phrase);
  if (recurring) {
    result.months = [-1, 0, 1].map(offset => (now.getMonth() + offset + 12) % 12 + 1);
    remove(recurring);
  }

  const when = /(?:^|\s)(?:(?:in|during|from)\s+)?(spring|summer|autumn|fall|winter|january|february|march|april|may|june|july|august|september|october|november|december)(?:\s+(\d{4}))?(?=$|\s+(?:in|near|at|during|from)\s)/.exec(phrase);
  if (when && (when[2] || when.index === 0 || /^\s+(?:in|during|from)\s/.test(when[0]))) {
    result.months = seasons[when[1]] ?? [monthNames.indexOf(when[1]) + 1];
    result.winter = when[1] === 'winter';
    if (when[2]) result.year = Number(when[2]);
    remove(when);
  }

  const places = [...(archive?.uniqueCities ?? []), ...(archive?.uniqueSuburbs ?? []), ...(archive?.uniqueCountries ?? [])]
    .map(place => place.toLowerCase()).sort((a, b) => b.length - a.length);
  const explicit = /(?:^|\s)(?:in|city|place):(?:"([^"]+)"|([^\s,]+))/.exec(phrase);
  if (explicit) {
    result.place = explicit[1] ?? explicit[2];
    remove(explicit);
  } else {
    for (const place of places) {
      if (phrase === place) {
        result.place = place;
        phrase = '';
        break;
      }
      const match = new RegExp(`(?:^|\\s)(?:in|near|at|around|from) ${escape(place)}(?=$|[\\s,])`).exec(phrase);
      if (match) {
        result.place = place;
        remove(match);
        break;
      }
    }
  }

  const year = /(?:^|\s)(?:(?:in|during|from)\s+)?((?:19|20)\d{2})$/.exec(phrase);
  if (year && result.year === undefined) {
    result.year = Number(year[1]);
    remove(year);
  }
  result.phrase = phrase
    .replace(/^(?:(?:show me|find|search for)\s+)?(?:photos|pictures|memories)(?:\s+of)?(?:\s+|$)/, '')
    .replace(/^[\s,]+|[\s,]+$/g, '');
  return result;
}

export function matchesMemoryQuery(memory: ExplorerMemory, query: MemoryQuery): boolean {
  if (query.minRetakes !== undefined && (memory.retakeCounter == null || memory.retakeCounter < query.minRetakes)) return false;
  if (query.maxRetakes !== undefined && (memory.retakeCounter == null || memory.retakeCounter > query.maxRetakes)) return false;
  if (query.main !== undefined && query.main !== memory.social?.isMain) return false;
  if (query.late && !memory.isLate || query.music && !memory.social?.music ||
      query.comments && !memory.social?.comments.length || (query.realmojis || query.reactions) && !memory.social?.realmojis.length ||
      query.bts && !memory.btsPath || query.caption && !memory.caption || query.video && !memory.isVideo ||
      query.location && !memory.location) return false;
  if (query.place && ![memory.city, memory.suburb, memory.country].some(place => place?.toLowerCase() === query.place)) return false;
  if (query.months && !query.months.includes(memory.month)) return false;
  const year = query.winter && memory.month < 3 ? memory.year - 1 : memory.year;
  if (query.year !== undefined && year !== query.year) return false;
  if (query.from && query.to) {
    const date = `${memory.monthKey}-${String(memory.day).padStart(2, '0')}`;
    return date >= query.from && date <= query.to;
  }
  return true;
}
