import { navigation } from './navigation';
import { emptyProgress, processImages, type Task } from './imageQueue';
import { writable, get } from 'svelte/store';
import { safeInvoke, transfer, isTauri } from './tauri';
import type { ExplorerMemory } from './types';

export type Reaction = { username: string; postedAt: string; emoji: string; url: string };
export type Comment = { username: string; postedAt: string; text: string };
export type Social = {
  id: string;
  postedAt: string;
  takenAt: string;
  realmojis: Reaction[];
  comments: Comment[];
  music?: string;
  isMain: boolean;
  visibility: string[];
};
export type Library = {
  folder: string;
  folderStamp?: string;
  matched?: number;
  retained?: number;
  added?: number;
  base?: string;
  original?: string;
  events: (Social | null)[];
  friends: { friendUsername: string; friendFullname: string; createdAt: string }[];
};
export type Report = {
  path: string;
  token: string;
  total: number;
  added: number;
  retained: number;
  matched: number;
  newPosts?: number;
  unchanged?: boolean;
  commentsDelta?: number;
  reactionsDelta?: number;
  changes?: [string,string][];
  changed?: number;
  removed?: number;
  duplicates: number;
  missing: number;
  issues: string[];
  reactions: number;
  comments: number;
};
export const experimentalMorpheImport = writable(false);
export type SocialFilters = Partial<Record<'person' | 'activity' | 'emoji' | 'post' | 'audience', string | string[]>>;
export const socialFilter = writable<SocialFilters>({});
export const profile = navigation.store('memories:people-profile', '');
export const libraryOwner = writable('');
export function chooseOwner(path: string, name: string) {
  libraryOwner.set(name);
  try {
    if (name) localStorage.setItem('bereal-owner-' + path, name);
    else localStorage.removeItem('bereal-owner-' + path);
  } catch {
    /* The choice still applies to the current session. */
  }
}
export function restoreOwner(path: string, userName?: string) {
  let name = userName || '';
  try {
    name ||= localStorage.getItem('bereal-owner-' + path) || '';
  } catch {}
  libraryOwner.set(name);
}
export const cache = writable<Record<string, string>>({});
export const downloads = writable(emptyProgress());
export const imagePanel = writable(false);
export const imageSummary = writable(false);
export const avatarJobs = writable<Record<string, string>>({});
export const knownMissing = writable<string[]>([]);
function rememberMissing(value: string[]) {
  knownMissing.set(value);
  try {
    localStorage.setItem('bereal-unavailable-images', JSON.stringify(value));
  } catch {}
}
export function resetImages() {
  cache.set({});
  rememberMissing([]);
  avatarJobs.set({});
  downloads.set(emptyProgress());
  imageSummary.set(false);
}
export const audiences = new Map([
  ['friends', 'Friends'], ['friends-of-friends', 'Friends of Friends'], ['public', 'Public'],
]);
export function audienceLabel(value: string) {
  return audiences.get(value.toLowerCase().replace(/[ _]/g, '-')) ?? value;
}
export const details = navigation.store<{ memory: ExplorerMemory; tab: string; galleryIds?: string[] } | null>('memories:social-detail',null,true);
let generation = 0;
let batch: AbortController | undefined;
export async function setting(value?: boolean) {
  const enabled = isTauri() ? await safeInvoke<boolean>('morphe_setting', { value }) : false;
  experimentalMorpheImport.set(enabled);
  if (enabled) {
    try {
      const saved = JSON.parse(localStorage.getItem('bereal-unavailable-images') || '[]');
      if (Array.isArray(saved)) knownMissing.set(saved);
    } catch {}
  } else {
    imagePanel.set(false);
    imageSummary.set(false);
    cancelDownloads();
    downloads.set(emptyProgress());
    avatarJobs.set({});
    cache.set({});
    socialFilter.set({});
    details.set(null);
    profile.set('');
    libraryOwner.set('');
  }
  return enabled;
}
export function cancelDownloads() {
  generation++;
  batch?.abort();
  if (get(downloads).running) void safeInvoke('morphe_cache', { action: 'stop' }).catch(() => {});
  downloads.update((d) => ({ ...d, running: false, paused: false, cancelled: true }));
}
export async function readCache() {
  const version = generation;
  const result = await safeInvoke<Record<string, string>>('morphe_cache', { action: 'list' });
  if (version === generation && get(experimentalMorpheImport)) cache.set(result);
}
export function matching(s: Social | undefined, filter: SocialFilters) {
  const list = (v?:string|string[]) => Array.isArray(v) ? v : v ? [v] : [];
  const people = list(filter.person), activities = list(filter.activity), emojis = list(filter.emoji);
  const posts = list(filter.post), audiences = list(filter.audience);
  if (!s) return !people.length && !posts.length && !audiences.length
    && (!activities.length || activities.includes('none'))
    && (!emojis.length || emojis.includes('none'));
  if (posts.length && !posts.includes(s.isMain ? 'main' : 'extra')) return false;
  if (audiences.length && !audiences.some(a => s.visibility?.includes(a))) return false;
  const author = (name:string) => !people.length || people.includes(name);
  const reacted = s.realmojis.some(r => author(r.username) && (!emojis.length || emojis.includes(r.emoji)));
  const noReactions = !s.realmojis.length;
  if (emojis.length && !reacted && !(noReactions && emojis.includes('none'))) return false;
  const commented = s.comments.some(c => author(c.username));
  if (people.length && !commented && !reacted) return false;
  return !activities.length || activities.some(a => a === 'none'
    ? noReactions && !s.comments.length && !s.music
    : a === 'music' ? !!s.music : a === 'comments' ? commented : reacted);
}
export function assets(lib: Library, me?: string) {
  const standard = new Set<string>(),
    instant = new Set<string>(),
    people = new Map<string, string | undefined>();
  for (const s of lib.events) {
    if (!s) continue;
    for (const r of s.realmojis) {
      if (!r.url.startsWith('https://')) continue;
      (r.emoji === '⚡' ? instant : standard).add(r.url);
      people.set(r.username, r.url.split('/Photos/')[1]?.split('/')[0]);
    }
    for (const c of s.comments) if (!people.has(c.username)) people.set(c.username, undefined);
  }
  if (me) people.delete(me);
  return { standard, instant, people };
}
export async function startImages(tasks: Task[], refresh = false, retry = false) {
  if (get(downloads).running || !get(experimentalMorpheImport) || !tasks.length) return;
  const run = ++generation;
  const { signal } = batch = new AbortController();
  imageSummary.set(true);
  const previous = get(downloads);
  const retryKeys = new Set(tasks.map((t) => t.key));
  const state = {
    ...emptyProgress(),
    running: true,
    total: tasks.length,
    waitUntil: previous.waitUntil,
    waitReason: previous.waitReason,
    failures: retry ? previous.failures.filter((f) => !retryKeys.has(f.key)) : [],
    unchanged: retry ? previous.unchanged : 0,
    saved: retry ? previous.saved : 0,
  };
  downloads.set(state);
  try {
    await readCache();
  } catch {}
  if (run !== generation) return;
  const existing = get(cache);
  const pending = [...new Map(tasks.map((t) => [t.key, t])).values()].filter((t) => refresh || !existing[t.key]);
  state.done = state.unchanged + state.saved + state.failures.length;
  state.total = state.done + pending.length;
  const missing = new Set(get(knownMissing));
  const active = () => run === generation;
  const emit = () => {
    if (active()) downloads.update((d) => ({ ...state, paused: d.paused }));
  };
  await processImages(
    pending,
    async (task) => {
      const path = await transfer<string>('download_morphe_image', { key: task.key, account: task.account }, signal);
      if (!active()) return;
      missing.delete(task.key);
      // The backend names each preview with the SHA-256 of the original bytes.
      if (existing[task.key] === path) {
        if (task.category === 'Profiles') avatarJobs.update(j => ({ ...j, [task.user]: 'No change' }));
        return 'unchanged' as const;
      }
      cache.update((c) => {
        c[task.key] = path;
        return c;
      });
      if (task.category === 'Profiles') avatarJobs.update((j) => ({ ...j, [task.user]: 'Saved' }));
    },
    state,
    emit,
    active,
    () => get(downloads).paused,
  );
  if (!active()) return;
  for (const f of state.failures) {
    if (['missing', 'no_photo'].includes(f.issue.kind)) missing.add(f.key);
    if (f.category === 'Profiles') avatarJobs.update((j) => ({ ...j, [f.user]: f.issue.kind }));
  }
  rememberMissing([...missing]);
  downloads.set({ ...state, running: false, paused: false });
}
export async function fetchAvatar(user: string, account: string | undefined, signal: AbortSignal) {
  if (get(downloads).running) return;
  avatarJobs.update((j) => ({ ...j, [user]: 'Checking…' }));
  signal.addEventListener('abort', cancelDownloads, { once: true });
  try {
    await startImages([{ key: '@' + user, user, category: 'Profiles', account }], true);
  } finally {
    signal.removeEventListener('abort', cancelDownloads);
  }
  avatarJobs.update((j) => (j[user] === 'Checking…' ? { ...j, [user]: 'Cancelled' } : j));
}
export function stamp(time: string, m: ExplorerMemory, showWeekday = false) {
  return new Date(time).toLocaleString(undefined, {
    dateStyle: showWeekday ? 'full' : 'medium',
    timeStyle: 'medium',
    timeZone: m.timezoneOverride || m.timezone || undefined,
  });
}
export function delay(ms: number) {
  if (ms < 0) return 'Before recorded publication';
  if (ms < 1000) return ms + ' ms';
  return [Math.floor(ms / 3600000) + 'h', (Math.floor(ms / 60000) % 60) + 'm', (Math.floor(ms / 1000) % 60) + 's']
    .filter((v) => !v.startsWith('0'))
    .join(' ');
}
