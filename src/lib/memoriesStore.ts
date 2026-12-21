import { mainPost, resolveMemoryDays } from './memoryDays';
import { savedAvatarDirectory } from './avatars';
import { isDev } from './developer';
import { DEFAULT_IMAGE_QUALITY, exportNaming, mediaStem, savedPreference } from './exportDefaults';
import { clearExportLayouts, exportLayout } from './viewerLayout';
import { countryLabel } from './countryFlags';
import { experimentalMorpheImport, matching, readCache, restoreOwner, socialFilter, profile, details, setting } from './morphe';
import { savedPhotoEdits, photoEditKey, orientationScan, photoInspections } from './photoEdits';
import { navigation } from './navigation';
import { getSystemTimezone } from './timezones';
import { writable, derived, get } from 'svelte/store';
import { join } from '@tauri-apps/api/path';
import type { ExplorerData, ExplorerMemory, ExplorerFilterState, PipCorner } from './types';
import { loadExplorerMemories, scanArchive, readMediaFileDataUrl, convertFileSrc, isTauri, checkDestinationStatus, type ImportPreview } from './tauri';
import { lastScannedArchivePath, currentArchive } from './stores';
import { captureTimezoneMemoryKey, captureTimezonesForArchive, localizeMemoryTimezone, rememberCaptureTimezones } from './memoryTimezones';
import { matchesMemoryQuery, parseMemoryQuery, parseCaptureTime } from './memorySearch';

export const initialFilterState: ExplorerFilterState = {
  searchQuery: '',
  selectedYear: 'all',
  selectedMonth: 'all',
  selectedWeekday: 'all',
  selectedRetakes: 'all',
  selectedHour: 'all',
  selectedCountry: 'all',
  selectedCity: 'all',
  selectedSuburb: 'all',
  locationFilter: 'all',
  btsFilter: 'all',
  mediaFilter: 'all',
  captionFilter: 'all',
  hasLocationOnly: false,
  hasBtsOnly: false,
  hasCaptionOnly: false,
  hasVideoOnly: false,
};

// ─── Core Stores ──────────────────────────────────────────────────────────────

export const explorerData = writable<ExplorerData | null>(null);
export const avatarProfiles = derived(explorerData, savedAvatarDirectory);
export const photoSearchMode = writable(false);
export const photoSearchMatches = writable<{ archive: string; phrase: string; ranks: ReadonlyMap<string, number> } | null>(null);
let timezoneArchive: { path: string; mediaBasePath: string; userName?: string } | undefined;
let previousArchiveData: ExplorerData | null = null;
explorerData.subscribe(data => {
  // Replacing or disconnecting an archive must not resurrect its old dialogs.
  if (Boolean(data) !== Boolean(previousArchiveData) || data?.mediaBasePath !== previousArchiveData?.mediaBasePath || data?.userName !== previousArchiveData?.userName) {
    clearExportLayouts();
    orientationScan.set(null);
    photoInspections.set({});
    navigation.invalidate(key => key.startsWith('memories:') || key.startsWith('app:memory-menu:') || key.startsWith('app:orientation-') ||
      ['explorer-filter', 'calendar-month', 'feed', 'feed-index', 'context-menu', 'memory-export', 'batch-export', 'batch-timezone', 'map-focus', 'orientation-editor', 'orientation-review'].includes(key));
  }
  previousArchiveData = data;
});
export const isLoadingMemories = writable<boolean>(false);
export const importPreviews = writable<ImportPreview[]>([]);
let memoriesLoadRequest = 0;

export function leaveMemoriesLoad() {
  memoriesLoadRequest++;
  importPreviews.set([]);
  isLoadingMemories.set(false);
}
export const memoriesLoadError = writable<string | null>(null);

export const activeExplorerView = navigation.store<'grid' | 'calendar' | 'map' | 'people' | 'realmojis'>('explorer-view', 'grid');
export const mapFocusMemory = navigation.store<ExplorerMemory | null>('map-focus', null);
export const activeFeedMemory = navigation.store<ExplorerMemory | null>('feed', null, true, undefined, 'feed');
export const activeFeedIndex = navigation.store<number | null>('feed-index', null, false, undefined, 'feed');

export function showMemoryOnMap(memory: ExplorerMemory) {
  if (!memory.location) return;
  mapFocusMemory.set(memory);
  activeExplorerView.set('map');
}

export const explorerFilter = navigation.store<ExplorerFilterState & { lateOnly?: boolean }>('explorer-filter', { ...initialFilterState }, false, (previous, next) => {
  const { searchQuery: before, ...previousFilters } = previous;
  const { searchQuery: after, ...nextFilters } = next;
  return before !== after && JSON.stringify(previousFilters) === JSON.stringify(nextFilters) ? 300 : 0;
}, 'filters');

const noPhotoMatches: ReadonlyMap<string, number> = new Map();
export const visualQuery = derived([explorerData, explorerFilter, photoSearchMode], ([$data, filter, enabled]) =>
  enabled && !$data?.demo && filter.searchQuery.trim() ? parseMemoryQuery(filter.searchQuery, $data) : null);
export const photoContentRanks = derived([explorerData, visualQuery, photoSearchMatches], ([$data, query, matches]) =>
  query && matches?.archive === $data?.mediaBasePath && matches?.phrase === JSON.stringify(query)
    ? matches?.ranks ?? null : query?.phrase ? noPhotoMatches : null);

const memorySearchFields = new WeakMap<ExplorerMemory, string[]>();

function hasSearchableLocationName(name?: string | null): name is string {
  return !!name && !name.includes('°') && !/^-?\d+(\.\d+)?,\s*-?\d+/.test(name);
}

function matchesMemorySearch(memory: ExplorerMemory, query: string): boolean {
  if (!query) return true;

  if (memory.social) {
    const matchesUser = ({ username }: { username: string }) => ('@' + username.toLowerCase()).includes(query);
    if (memory.social.comments.some(matchesUser) || memory.social.realmojis.some(matchesUser)) return true;
  }

  let fields = memorySearchFields.get(memory);
  if (!fields) {
    const isoDate = `${memory.year}-${String(memory.month).padStart(2, '0')}-${String(memory.day).padStart(2, '0')}`;
    const isoDateTime = memory.takenAt.replace(/(\.\d{3})?Z$/, '').replace(/([+-]\d{2}:?\d{2})$/, '');
    fields = [
      memory.demoTags, memory.caption, memory.suburb, memory.city, memory.country,
      hasSearchableLocationName(memory.locationName) ? memory.locationName : null,
      memory.dateFormatted, memory.monthKey, isoDate, isoDateTime, memory.takenAt, memory.timeFormatted,
    ].flatMap(value => value ? [value.toLowerCase()] : []);
    memorySearchFields.set(memory, fields);
  }

  return fields.some(field => field.includes(query));
}

// Playback preferences stored under the existing audio settings key
export interface GlobalAudioSettings {
  autoplayOnHover: boolean;
  defaultMuted: boolean;
  volume: number; // 0.0 to 1.0
}

export const DEFAULT_AUDIO_SETTINGS: GlobalAudioSettings = {
  autoplayOnHover: true,
  defaultMuted: true,
  volume: 0.8,
};

function loadGlobalAudioSettings(): GlobalAudioSettings {
  if (typeof window !== 'undefined') {
    try {
      const saved = localStorage.getItem('bereal_audio_settings');
      if (saved) return { ...DEFAULT_AUDIO_SETTINGS, ...JSON.parse(saved) };
    } catch {}
  }
  return { ...DEFAULT_AUDIO_SETTINGS };
}

export const globalAudioSettings = writable<GlobalAudioSettings>(loadGlobalAudioSettings());

if (typeof window !== 'undefined') {
  globalAudioSettings.subscribe((val) => {
    try {
      localStorage.setItem('bereal_audio_settings', JSON.stringify(val));
    } catch {}
  });
}

// Memory Inspector & Metadata Debug Badges Flag (Hidden behind feature flag, default: false)
function loadDebugBadgesSetting(): boolean {
  if (typeof window !== 'undefined') {
    try {
      return localStorage.getItem('bereal_show_debug_badges') === 'true';
    } catch {}
  }
  return false;
}

export const showMemoryDebugBadges = writable<boolean>(isDev && loadDebugBadgesSetting());

if (isDev) {
  showMemoryDebugBadges.subscribe((val) => {
    try {
      localStorage.setItem('bereal_show_debug_badges', String(val));
    } catch {}
  });
}

// Global perspective toggle ('primary' = main camera large | 'secondary' = selfie camera large)
export const globalPerspective = writable<'primary' | 'secondary'>('primary');

export function toggleGlobalPerspective() {
  globalPerspective.update((p) => (p === 'primary' ? 'secondary' : 'primary'));
}

export function isMemoryVideo(m?: ExplorerMemory | null): boolean {
  if (!m) return false;
  return !!(
    m.isVideo ||
    (m.primaryPath && (m.primaryPath.toLowerCase().endsWith('.mp4') || m.primaryPath.toLowerCase().endsWith('.mov') || m.primaryPath.toLowerCase().endsWith('.webm'))) ||
    (m.secondaryPath && (m.secondaryPath.toLowerCase().endsWith('.mp4') || m.secondaryPath.toLowerCase().endsWith('.mov') || m.secondaryPath.toLowerCase().endsWith('.webm')))
  );
}

export function hasMemoryLocation(m: ExplorerMemory): boolean {
  const hasCoords = !!m.location && (m.location.latitude !== 0 || m.location.longitude !== 0);
  const hasName = hasSearchableLocationName(m.locationName);
  const hasRegion = !!m.city || !!m.country || !!m.suburb;
  return hasCoords || hasName || hasRegion;
}

export function hasMemoryBts(m: ExplorerMemory): boolean {
  return !!m.btsPath;
}

export function hasMemoryCaption(m: ExplorerMemory): boolean {
  return !!m.caption && m.caption.trim().length > 0;
}

// Setters for TriFilter
export function setLocationFilter(val: 'all' | 'include' | 'exclude') {
  explorerFilter.update((f) => ({ ...f, locationFilter: val, hasLocationOnly: val === 'include' }));
}

export function setBtsFilter(val: 'all' | 'include' | 'exclude') {
  explorerFilter.update((f) => ({ ...f, btsFilter: val, hasBtsOnly: val === 'include' }));
}

export function setMediaFilter(val: 'all' | 'include' | 'exclude') {
  explorerFilter.update((f) => ({ ...f, mediaFilter: val, hasVideoOnly: val === 'include' }));
}

export function setCaptionFilter(val: 'all' | 'include' | 'exclude') {
  explorerFilter.update((f) => ({ ...f, captionFilter: val, hasCaptionOnly: val === 'include' }));
}

// Helper to toggle Videos and BTS as mutually exclusive (legacy compatibility)
export function toggleVideoOnlyFilter() {
  explorerFilter.update((f) => {
    const nextVal = f.mediaFilter === 'include' ? 'all' : 'include';
    return {
      ...f,
      mediaFilter: nextVal,
      hasVideoOnly: nextVal === 'include',
    };
  });
}

export function toggleBtsOnlyFilter() {
  explorerFilter.update((f) => {
    const nextVal = f.btsFilter === 'include' ? 'all' : 'include';
    return {
      ...f,
      btsFilter: nextVal,
      hasBtsOnly: nextVal === 'include',
    };
  });
}

// Current month viewed in the Calendar view ("YYYY-MM")
export const calendarCurrentMonth = navigation.store<string>('calendar-month', '', false, undefined, 'calendar');

// ─── Multi-Selection Store ───────────────────────────────────────────────────

export const selectedMemoryIds = writable<Set<string>>(new Set());
export const lastSelectedMemoryId = writable<string | null>(null);
export const lastSelectedCalendarDate = writable<string | null>(null);

export const selectedCount = derived(selectedMemoryIds, ($ids) => $ids.size);

export const selectedMemories = derived(
  [explorerData, selectedMemoryIds],
  ([$data, $selectedIds]) => {
    if (!$data || !$data.memories || $selectedIds.size === 0) return [];
    return $data.memories.filter((m) => $selectedIds.has(m.id));
  }
);

export function toggleMemorySelection(id: string) {
  selectedMemoryIds.update((ids) => {
    const next = new Set(ids);
    if (next.has(id)) {
      next.delete(id);
    } else {
      next.add(id);
    }
    return next;
  });
  lastSelectedMemoryId.set(id);
}

export function selectMemoryRange(targetId: string, currentList: ExplorerMemory[]) {
  const lastId = get(lastSelectedMemoryId);
  if (!lastId) {
    toggleMemorySelection(targetId);
    return;
  }

  const lastIdx = currentList.findIndex((m) => m.id === lastId);
  const targetIdx = currentList.findIndex((m) => m.id === targetId);

  if (lastIdx === -1 || targetIdx === -1) {
    toggleMemorySelection(targetId);
    return;
  }

  const start = Math.min(lastIdx, targetIdx);
  const end = Math.max(lastIdx, targetIdx);

  selectedMemoryIds.update((ids) => {
    const next = new Set(ids);
    // Shift-deselect: if ALL items in the range are already selected, deselect them!
    let allSelected = true;
    for (let i = start; i <= end; i++) {
      if (!next.has(currentList[i].id)) {
        allSelected = false;
        break;
      }
    }
    for (let i = start; i <= end; i++) {
      if (allSelected) {
        next.delete(currentList[i].id);
      } else {
        next.add(currentList[i].id);
      }
    }
    return next;
  });
  lastSelectedMemoryId.set(targetId);
}

export function toggleMonthSelection(monthKey: string, memoriesInMonth: ExplorerMemory[]) {
  toggleMemoryGroup(memoriesInMonth);
}

export function toggleMemoryGroup(memories: ExplorerMemory[]) {
  if (!memories.length) return;
  selectedMemoryIds.update((ids) => {
    const next = new Set(ids);
    const allSelected = memories.every(memory => ids.has(memory.id));
    for (const memory of memories) {
      if (allSelected) next.delete(memory.id);
      else next.add(memory.id);
    }
    return next;
  });
}

export function toggleDateSelection(dateStr: string, memoriesOnDate: ExplorerMemory[]) {
  if (memoriesOnDate.length === 0) return;
  toggleMemoryGroup(memoriesOnDate);
  lastSelectedCalendarDate.set(dateStr);
  if (memoriesOnDate.length > 0) {
    lastSelectedMemoryId.set(memoriesOnDate[0].id);
  }
}

/**
 * Returns all dates between two ISO date strings ("YYYY-MM-DD") inclusive.
 */
export function getDatesBetween(d1: string, d2: string): string[] {
  const [start, end] = d1 <= d2 ? [d1, d2] : [d2, d1];
  const dates: string[] = [];
  const curr = new Date(start + 'T00:00:00Z');
  const last = new Date(end + 'T00:00:00Z');

  while (curr <= last) {
    dates.push(curr.toISOString().slice(0, 10));
    curr.setUTCDate(curr.getUTCDate() + 1);
  }
  return dates;
}

/**
 * Selects or deselects an entire range of dates in the calendar between the anchor and target.
 */
export function selectCalendarDateRange(
  targetDateStr: string,
  memoriesByDateMap: Map<string, ExplorerMemory[]>,
  rawMemoriesByDateMap?: Map<string, ExplorerMemory[]>
) {
  const lastDate = get(lastSelectedCalendarDate);
  if (!lastDate) {
    const posts = memoriesByDateMap.get(targetDateStr) || (rawMemoriesByDateMap ? rawMemoriesByDateMap.get(targetDateStr) || [] : []);
    toggleDateSelection(targetDateStr, posts);
    lastSelectedCalendarDate.set(targetDateStr);
    return;
  }

  const dateList = getDatesBetween(lastDate, targetDateStr);
  const rangeMemories: ExplorerMemory[] = [];
  for (const d of dateList) {
    const posts = memoriesByDateMap.get(d) || (rawMemoriesByDateMap ? rawMemoriesByDateMap.get(d) || [] : []);
    for (const p of posts) rangeMemories.push(p);
  }

  if (rangeMemories.length === 0) {
    lastSelectedCalendarDate.set(targetDateStr);
    return;
  }

  selectedMemoryIds.update((ids) => {
    const next = new Set(ids);
    // Shift-deselect: if ALL memories across the date range are currently selected, deselect them!
    const allSelected = rangeMemories.every((m) => next.has(m.id));
    if (allSelected) {
      for (const m of rangeMemories) next.delete(m.id);
    } else {
      for (const m of rangeMemories) next.add(m.id);
    }
    return next;
  });

  lastSelectedCalendarDate.set(targetDateStr);
  if (rangeMemories.length > 0) {
    lastSelectedMemoryId.set(rangeMemories[rangeMemories.length - 1].id);
  }
}

export function selectAllFiltered(currentFiltered: ExplorerMemory[]) {
  selectedMemoryIds.update((ids) => {
    const next = new Set(ids);
    for (const m of currentFiltered) next.add(m.id);
    return next;
  });
}

export function clearSelection() {
  selectedMemoryIds.set(new Set());
  lastSelectedMemoryId.set(null);
  lastSelectedCalendarDate.set(null);
}

export function updateMemoriesTimezones(zones: ReadonlyMap<string, string>, onlyUnedited = false) {
  let count = 0;
  let persisted = true;
  explorerData.update((data) => {
    if (!data) return data;
    const changed: Array<{ memory: ExplorerMemory; zone: string }> = [];
    const memories = data.memories.map((memory) => {
      const zone = zones.get(memory.id);
      if (zone === undefined || (onlyUnedited && memory.timezoneOverride)) return memory;
      const updated = localizeMemoryTimezone(memory, zone);
      if (updated !== memory) changed.push({ memory, zone });
      return updated;
    });
    if (!changed.length) return data;

    count = changed.length;
    const archive = timezoneArchive;
    persisted = !!archive && archive.mediaBasePath === data.mediaBasePath && archive.userName === data.userName &&
      rememberCaptureTimezones(archive.path, Object.fromEntries(changed.map(({ memory, zone }) => [captureTimezoneMemoryKey(memory), zone])));
    return { ...data, memories };
  });
  return { count, persisted };
}

export function updateMemoriesTimezone(ids: Set<string>, timezone: string) {
  return updateMemoriesTimezones(new Map([...ids].map(id => [id, timezone])));
}

export interface ExplorerFilterCounts {
  socialCandidates: ExplorerMemory["social"][];
  byWeekday: Map<number, number>;
  byRetakes: Map<number, number>;
  byHour: Map<number, number>;
  byYear: Map<number, number>;
  byMonth: Map<string, number>;
  byCountry: Map<string, number>;
  byCity: Map<string, number>;
  bySuburb: Map<string, number>;
  locationWithCount: number;
  locationWithoutCount: number;
  videoCount: number;
  photoCount: number;
  btsWithCount: number;
  btsWithoutCount: number;
  captionWithCount: number;
  captionWithoutCount: number;
  locationCount: number;
  btsCount: number;
}

export interface CountryCityGroup {
  country: string;
  totalPosts: number;
  cities: { name: string; count: number }[];
}

const YEAR = 1;
const MONTH = 2;
const COUNTRY = 4;
const CITY = 8;
const SUBURB = 16;
const WEEKDAY = 32;
const HOUR = 64;
const RETAKES = 128;

function increment<Key>(counts: Map<Key, number>, key: Key) {
  counts.set(key, (counts.get(key) ?? 0) + 1);
}

function matchesQuickFilter(filter: 'all' | 'include' | 'exclude', hasValue: boolean) {
  return filter === 'all' || (filter === 'include') === hasValue;
}

function accepts(selection: string | number | string[] | number[], value?: number | string) {
  return selection === 'all' || (Array.isArray(selection) ? selection.some(item => item === value) : selection === value);
}

const explorerResults = derived([explorerData, explorerFilter, photoContentRanks, visualQuery, socialFilter], ([$data, filter, photoRanks, visual, social]) => {
  const memories: ExplorerMemory[] = [];
  const cityCountsByCountry = new Map<string, Map<string, number>>();
  const counts: ExplorerFilterCounts = {
    socialCandidates: [],
    byWeekday: new Map(),
    byRetakes: new Map(),
    byHour: new Map(),
    byYear: new Map(),
    byMonth: new Map(),
    byCountry: new Map(),
    byCity: new Map(),
    bySuburb: new Map(),
    locationWithCount: 0,
    locationWithoutCount: 0,
    videoCount: 0,
    photoCount: 0,
    btsWithCount: 0,
    btsWithoutCount: 0,
    captionWithCount: 0,
    captionWithoutCount: 0,
    locationCount: 0,
    btsCount: 0,
  };

  const { phrase: query, weekday: searchDay, hour: searchHour } = parseCaptureTime(filter.searchQuery);
  // Sample scenes use curated words, never model inference or a persistent index.
  const demoQuery = $data?.demo && query ? parseMemoryQuery(query, $data) : null;
  const demoWords = demoQuery?.phrase.split(/\s+/).filter(Boolean) ?? [];
  const locationFilter = filter.locationFilter ?? (filter.hasLocationOnly ? 'include' : 'all');
  const btsFilter = filter.btsFilter ?? (filter.hasBtsOnly ? 'include' : 'all');
  const captionFilter = filter.captionFilter ?? (filter.hasCaptionOnly ? 'include' : 'all');
  const mediaFilter = filter.mediaFilter ?? (filter.hasVideoOnly ? 'include' : 'all');

  // Preserve the exact posts matching a People insight, including its event-level filters.
  const activityIds = filter.activity && new Set(filter.activity.ids);
  for (const memory of $data?.memories ?? []) {
    if (filter.lateOnly && !memory.isLate) continue;
    if (activityIds && !activityIds.has(memory.id)) continue;
    const matchesSocial = !$data?.enhanced || matching(memory.social, social);
    if (photoRanks && !photoRanks.has(memory.id)) continue;
    if (visual ? !matchesMemoryQuery(memory, visual) : !matchesMemorySearch(memory, query)) {
      if (!demoQuery || !matchesMemoryQuery(memory, demoQuery) ||
          !demoWords.every(word => matchesMemorySearch(memory, word))) continue;
    }

    // A facet includes records that fail only that facet's own filter.
    let excludedBy = 0;
    if (!accepts(filter.selectedYear, memory.year)) excludedBy |= YEAR;
    if (!accepts(filter.selectedMonth, memory.monthKey)) excludedBy |= MONTH;
    // Use the same local calendar date and capture time as the post.
    const weekday = new Date(Date.UTC(memory.year, memory.month - 1, memory.day)).getUTCDay();
    const hour = Number(memory.timeFormatted.split(':', 1)[0]);
    if ((searchDay !== undefined && weekday !== searchDay) || (searchHour !== undefined && hour !== searchHour)) continue;
    if (!accepts(filter.selectedWeekday ?? 'all', weekday)) excludedBy |= WEEKDAY;
    if (!accepts(filter.selectedRetakes ?? 'all', memory.retakeCounter ?? undefined)) excludedBy |= RETAKES;
    if (!accepts(filter.selectedHour ?? 'all', hour)) excludedBy |= HOUR;
    const country = countryLabel(memory.country);
    if (!accepts(filter.selectedCountry, country)) excludedBy |= COUNTRY;
    if (!accepts(filter.selectedCity, memory.city)) excludedBy |= CITY;
    if (!accepts(filter.selectedSuburb, memory.suburb)) excludedBy |= SUBURB;
    if ((excludedBy & (excludedBy - 1)) !== 0) continue;

    const hasLocation = hasMemoryLocation(memory);
    const hasBts = hasMemoryBts(memory);
    const hasCaption = hasMemoryCaption(memory);
    const hasVideo = isMemoryVideo(memory);

    // Quick chip counts omit all four quick filters.
    if (matchesSocial && excludedBy === 0) {
      counts[hasLocation ? 'locationWithCount' : 'locationWithoutCount']++;
      counts[hasBts ? 'btsWithCount' : 'btsWithoutCount']++;
      counts[hasCaption ? 'captionWithCount' : 'captionWithoutCount']++;
      counts[hasVideo ? 'videoCount' : 'photoCount']++;
    }

    if (!matchesQuickFilter(locationFilter, hasLocation) || !matchesQuickFilter(btsFilter, hasBts)
      || !matchesQuickFilter(captionFilter, hasCaption) || !matchesQuickFilter(mediaFilter, hasVideo)) continue;

    if (!excludedBy && $data?.enhanced) counts.socialCandidates.push(memory.social);
    if (!matchesSocial) continue;
    if (excludedBy === 0) memories.push(memory);
    if (excludedBy === 0 || excludedBy === WEEKDAY) increment(counts.byWeekday, weekday);
    if (memory.retakeCounter != null && (excludedBy === 0 || excludedBy === RETAKES)) {
      increment(counts.byRetakes, memory.retakeCounter);
    }
    if (excludedBy === 0 || excludedBy === HOUR) increment(counts.byHour, hour);
    if (excludedBy === 0 || excludedBy === YEAR) increment(counts.byYear, memory.year);
    if (excludedBy === 0 || excludedBy === MONTH) increment(counts.byMonth, memory.monthKey);
    if ((excludedBy === 0 || excludedBy === COUNTRY) && country) increment(counts.byCountry, country);
    if ((excludedBy === 0 || excludedBy === SUBURB) && memory.suburb) increment(counts.bySuburb, memory.suburb);
    if (excludedBy === 0 || excludedBy === CITY) {
      if (memory.city) increment(counts.byCity, memory.city);
      const city = memory.city || (memory.locationName?.split(',', 1)[0].trim() ?? '');
      if (city) {
        const group = country || 'Other';
        let cityCounts = cityCountsByCountry.get(group);
        if (!cityCounts) {
          cityCounts = new Map();
          cityCountsByCountry.set(group, cityCounts);
        }
        increment(cityCounts, city);
      }
    }
  }

  counts.locationCount = counts.locationWithCount;
  counts.btsCount = counts.btsWithCount;
  const cities: CountryCityGroup[] = [];
  for (const [country, cityCounts] of cityCountsByCountry) {
    let totalPosts = 0;
    const groupedCities = Array.from(cityCounts, ([name, count]) => {
      totalPosts += count;
      return { name, count };
    });
    cities.push({ country, totalPosts, cities: groupedCities });
  }
  if (photoRanks) {
    memories.sort((a, b) => photoRanks.get(a.id)! - photoRanks.get(b.id)!);
  }
  return { memories, counts, cities };
});

export const filteredMemories = derived(explorerResults, result => result.memories);
export const explorerFilterCounts = derived(explorerResults, result => result.counts);
export const citiesByCountry = derived(explorerResults, result => result.cities);

// Count of currently active filters for clear UI indication
export const activeFilterCount = derived([explorerFilter, socialFilter], ([$f, social]) => {
  let count = Object.values(social).filter(Boolean).length;
  if ($f.lateOnly) count++;
  if ($f.activity) count++;
  if ($f.searchQuery.trim()) count++;
  if ($f.selectedYear !== 'all') count++;
  if (($f.selectedWeekday ?? 'all') !== 'all') count++;
  if (($f.selectedRetakes ?? 'all') !== 'all') count++;
  if (($f.selectedHour ?? 'all') !== 'all') count++;
  if ($f.selectedMonth !== 'all') count++;
  if ($f.selectedCountry !== 'all') count++;
  if ($f.selectedCity !== 'all') count++;
  if ($f.selectedSuburb !== 'all') count++;
  if (($f.locationFilter && $f.locationFilter !== 'all') || $f.hasLocationOnly) count++;
  if (($f.btsFilter && $f.btsFilter !== 'all') || $f.hasBtsOnly) count++;
  if (($f.captionFilter && $f.captionFilter !== 'all') || $f.hasCaptionOnly) count++;
  if (($f.mediaFilter && $f.mediaFilter !== 'all') || $f.hasVideoOnly) count++;
  return count;
});

// Group filtered memories by month for fast month jumping
export const memoriesByMonth = derived(filteredMemories, ($memories) => {
  const map = new Map<string, ExplorerMemory[]>();
  for (const m of $memories) {
    if (!map.has(m.monthKey)) {
      map.set(m.monthKey, []);
    }
    map.get(m.monthKey)!.push(m);
  }
  return map;
});

// Group ALL raw memories by date string ("YYYY-MM-DD")
export const rawMemoriesByDate = derived(explorerData, ($data) => {
  const map = new Map<string, ExplorerMemory[]>();
  if (!$data || !$data.memories) return map;
  for (const m of $data.memories) {
    const dateStr = `${m.year}-${String(m.month).padStart(2, '0')}-${String(m.day).padStart(2, '0')}`;
    if (!map.has(dateStr)) {
      map.set(dateStr, []);
    }
    map.get(dateStr)!.push(m);
  }
  return map;
});

// Group filtered memories by date string ("YYYY-MM-DD") for the Calendar day cells
export const memoriesByDate = derived(filteredMemories, ($memories) => {
  const map = new Map<string, ExplorerMemory[]>();
  for (const m of $memories) {
    const dateStr = `${m.year}-${String(m.month).padStart(2, '0')}-${String(m.day).padStart(2, '0')}`;
    if (!map.has(dateStr)) {
      map.set(dateStr, []);
    }
    map.get(dateStr)!.push(m);
  }
  return map;
});

// ─── Actions & Helpers ────────────────────────────────────────────────────────

/**
 * Load memories from the given path (or fallback to last scanned path).
 */
export async function loadMemories(path?: string, recordImport = false): Promise<boolean> {
  const targetPath = path || get(lastScannedArchivePath);
  if (!targetPath) {
    memoriesLoadError.set('No BeReal archive or folder selected.');
    return false;
  }

  if (get(isLoadingMemories)) return false;
  importPreviews.set([]);
  isLoadingMemories.set(true);
  memoriesLoadError.set(null);
  const request = ++memoriesLoadRequest;
  try {
    const data = await loadExplorerMemories(targetPath, item => {
      if (request === memoriesLoadRequest && get(isLoadingMemories)) {
        importPreviews.update(items => [...items, item]);
      }
    });
    if (request !== memoriesLoadRequest) return false;
    lastScannedArchivePath.set(targetPath);
    timezoneArchive = { path: targetPath, mediaBasePath: data.mediaBasePath, userName: data.userName };
    profile.set(''); details.set(null); socialFilter.set({});
    if (get(activeExplorerView) === 'realmojis') activeExplorerView.set('grid');
    if (!data.enhanced && get(activeExplorerView)==='people') activeExplorerView.set('grid');
    restoreOwner(targetPath,data.userName);
    if (data.enhanced) {
      if (!get(experimentalMorpheImport) && !(await setting())) throw Error('Enhanced import disabled');
      void readCache().catch(()=>{});
      for (const m of data.memories) m.social=data.enhanced.events[m.index] || undefined;
    }
    resolveMemoryDays(data);
    const original=data.enhanced?.original;
    const savedTimezones = captureTimezonesForArchive(targetPath);
    if(original){
      const inherited=captureTimezonesForArchive(original);
      if(Object.keys(inherited).length) {
        Object.assign(savedTimezones,{...inherited,...savedTimezones});
        rememberCaptureTimezones(targetPath,savedTimezones);
      }
      const edits=get(savedPhotoEdits);
      const inheritedEdits=Object.values(edits).filter(e=>e.archive===original && !edits[photoEditKey(e.primaryFile,targetPath)]);
      if(inheritedEdits.length) savedPhotoEdits.update(current=>{
        const next={...current};
        for(const e of inheritedEdits) next[photoEditKey(e.primaryFile,targetPath)]={...e,archive:targetPath};
        return next;
      });
    }
    explorerData.set({
      ...data,
      memories: data.memories.map(memory => {
        const zone = savedTimezones[captureTimezoneMemoryKey(memory)];
        return zone ? localizeMemoryTimezone(memory, zone) : memory;
      }),
    });
    if (path && recordImport) {
      void scanArchive(targetPath).catch((error) => console.warn('Could not validate imported archive:', error));
    }

    // Default calendar month to latest month in dataset
    if (data.uniqueMonths.length > 0) {
      calendarCurrentMonth.set(data.uniqueMonths[data.uniqueMonths.length - 1]);
    }

    return true;
  } catch (err: any) {
    if (request !== memoriesLoadRequest) return false;
    console.error('Failed to load explorer memories:', err);
    memoriesLoadError.set(err?.message || String(err));
    return false;
  } finally {
    if (request === memoriesLoadRequest) {
      isLoadingMemories.set(false);
      importPreviews.set([]);
    }
  }
}

const mediaDataUrlCache = new Map<string, string>();
const safeImageSrcCache = new Map<string, string>();

/**
 * Resolve a local disk image path to a safe browser/Tauri file asset URL with instant memoization.
 */
export function getSafeImageSrc(filePath?: string): string {
  if (!filePath) return '';
  if (filePath.startsWith('/demo/') || filePath.startsWith('http://') || filePath.startsWith('https://') || filePath.startsWith('data:')) {
    return filePath;
  }
  if (safeImageSrcCache.has(filePath)) {
    return safeImageSrcCache.get(filePath)!;
  }
  if (mediaDataUrlCache.has(filePath)) {
    return mediaDataUrlCache.get(filePath)!;
  }
  const result = isTauri() ? convertFileSrc(filePath) : filePath;
  safeImageSrcCache.set(filePath, result);
  return result;
}

/**
 * Fetch Data URL for a local media file with caching.
 */
export async function getMediaDataUrl(filePath?: string): Promise<string> {
  if (!filePath) return '';
  if (filePath.startsWith('/demo/') || filePath.startsWith('http://') || filePath.startsWith('https://') || filePath.startsWith('data:')) {
    return filePath;
  }
  if (mediaDataUrlCache.has(filePath)) {
    return mediaDataUrlCache.get(filePath)!;
  }

  if (isTauri()) {
    try {
      const dataUrl = await readMediaFileDataUrl(filePath);
      if (dataUrl) {
        mediaDataUrlCache.set(filePath, dataUrl);
        return dataUrl;
      }
    } catch (e) {
      console.warn('Failed to read data URL for:', filePath, e);
    }
  }

  return getSafeImageSrc(filePath);
}

/**
 * Open full Feed view focused on a specific memory index.
 */
export function openFeedAt(memory: ExplorerMemory) {
  activeFeedMemory.set(memory);
  activeFeedIndex.set(memory.index);
}

export function closeFeed() {
  activeFeedMemory.set(null);
  activeFeedIndex.set(null);
}

export function nextFeedMemory() {
  const current = get(activeFeedMemory);
  const data = get(filteredMemories);
  if (!current || data.length === 0) return;

  const currentIdx = data.findIndex((m) => m.id === current.id);
  if (currentIdx !== -1 && currentIdx < data.length - 1) {
    activeFeedMemory.set(data[currentIdx + 1]);
    activeFeedIndex.set(data[currentIdx + 1].index);
  }
}

export function prevFeedMemory() {
  const current = get(activeFeedMemory);
  const data = get(filteredMemories);
  if (!current || data.length === 0) return;

  const currentIdx = data.findIndex((m) => m.id === current.id);
  if (currentIdx > 0) {
    activeFeedMemory.set(data[currentIdx - 1]);
    activeFeedIndex.set(data[currentIdx - 1].index);
  }
}

export function resetFilters() {
  socialFilter.set({});
  explorerFilter.set({ ...initialFilterState });
  photoSearchMatches.set(null);
}

// ─── Custom Context Menu State ────────────────────────────────────────────────
interface PlaceMenuTarget {
  name: string;
  memories: ExplorerMemory[];
}

export interface ContextMenuState {
  place?: PlaceMenuTarget;
  day?: { date: string; memories: ExplorerMemory[] };
  isOpen: boolean;
  x: number;
  y: number;
  memory: ExplorerMemory | null;
}

export const contextMenuState = navigation.store<ContextMenuState>('context-menu', {
  isOpen: false,
  x: 0,
  y: 0,
  memory: null,
}, true);

export function openContextMenu(e: MouseEvent, target: ExplorerMemory | PlaceMenuTarget, day?: ContextMenuState['day']) {
  e.preventDefault();
  e.stopPropagation();

  contextMenuState.set({
    isOpen: true,
    x: e.clientX,
    y: e.clientY,
    ...('memories' in target ? { place: target, memory: null } : { memory: target, day }),
  });
}

export function closeContextMenu() {
  contextMenuState.set({ isOpen: false, x: 0, y: 0, memory: null });
}

// ─── Partitioned Export Preferences (Photos, Videos, BTS) ─────────────────────
export interface PhotoExportPreferences {
  exportType: 'combined_pip' | 'combined_sidebyside' | 'primary_only' | 'secondary_only' | 'motion_photo' | 'apple_live_photo' | 'apple_live_photo_pvt';
  format: 'Jpeg' | 'WebP' | 'Png';
  quality: number;
  embedExif: boolean;
  embedGps: boolean;
  isDefaultSet: boolean;
  pipCorner?: PipCorner;
}

export interface VideoExportPreferences {
  exportType: 'combined_pip' | 'combined_sidebyside' | 'primary_only' | 'secondary_only';
  embedGps: boolean;
  isDefaultSet: boolean;
  pipCorner?: PipCorner;
}

export interface BtsExportPreferences {
  exportType: 'bts_only';
  isDefaultSet: boolean;
}

export type ExportPreferences = PhotoExportPreferences;

export const directSaveDefaults = { quality: DEFAULT_IMAGE_QUALITY, embedExif: true, embedGps: true };
export const directSavePreferences = savedPreference('bereal_direct_save', directSaveDefaults);

export const defaultPhotoPreferences: PhotoExportPreferences = {
  exportType: 'combined_pip',
  format: 'Jpeg',
  quality: DEFAULT_IMAGE_QUALITY,
  embedExif: true,
  embedGps: true,
  isDefaultSet: false,
  pipCorner: 'top-left',
};

export const defaultVideoPreferences: VideoExportPreferences = {
  exportType: 'combined_pip',
  embedGps: true,
  isDefaultSet: false,
  pipCorner: 'top-left',
};

export const defaultBtsPreferences: BtsExportPreferences = {
  exportType: 'bts_only',
  isDefaultSet: false,
};

function loadSavedPhotoPreferences(): PhotoExportPreferences {
  if (typeof window !== 'undefined') {
    try {
      const saved = localStorage.getItem('bereal_photo_export_prefs') || localStorage.getItem('bereal_export_preferences');
      if (saved) {
        const prefs = { ...defaultPhotoPreferences, ...JSON.parse(saved) };
        // Older builds persisted their initial value even before the first export.
        if (!prefs.qualityVersion && !prefs.isDefaultSet && (prefs.quality === 95 || prefs.quality === 92)) {
          prefs.quality = DEFAULT_IMAGE_QUALITY;
        }
        return prefs;
      }
    } catch {}
  }
  return { ...defaultPhotoPreferences };
}

function loadSavedVideoPreferences(): VideoExportPreferences {
  if (typeof window !== 'undefined') {
    try {
      const saved = localStorage.getItem('bereal_video_export_prefs');
      if (saved) return { ...defaultVideoPreferences, ...JSON.parse(saved) };
    } catch {}
  }
  return { ...defaultVideoPreferences };
}

function loadSavedBtsPreferences(): BtsExportPreferences {
  if (typeof window !== 'undefined') {
    try {
      const saved = localStorage.getItem('bereal_bts_export_prefs');
      if (saved) return { ...defaultBtsPreferences, ...JSON.parse(saved) };
    } catch {}
  }
  return { ...defaultBtsPreferences };
}

export const photoExportPreferences = writable<PhotoExportPreferences>(loadSavedPhotoPreferences());
export const videoExportPreferences = writable<VideoExportPreferences>(loadSavedVideoPreferences());
export const btsExportPreferences = writable<BtsExportPreferences>(loadSavedBtsPreferences());
export const exportPreferences = photoExportPreferences; // backward compatibility

const exportFolderKey = 'bereal_memory_export_folders';
const exportFolderDefaults = { individual: '', group: '' };
function loadExportFolders() {
  try {
    const saved = JSON.parse(localStorage.getItem(exportFolderKey) || '{}');
    return {
      individual: typeof saved?.individual === 'string' ? saved.individual : '',
      group: typeof saved?.group === 'string' ? saved.group : '',
    };
  } catch {
    return { ...exportFolderDefaults };
  }
}

export const memoryExportFolders = writable(loadExportFolders());
if (typeof window !== 'undefined') memoryExportFolders.subscribe(folders => {
  try { localStorage.setItem(exportFolderKey, JSON.stringify(folders)); } catch {}
});

export async function memoryExportSavePath(filename: string, destination: keyof typeof exportFolderDefaults = 'individual') {
  const folder = get(memoryExportFolders)[destination];
  if (!folder || !isTauri()) return filename;
  const path = await join(folder, filename);
  if (destination !== 'individual') return path;
  const dot = path.lastIndexOf('.');
  for (let i = 0; i < 100; i++) {
    const stem = path.slice(0, dot) + (i ? '_' + i : '');
    const candidate = stem + path.slice(dot);
    if ((await checkDestinationStatus(candidate)).exists) continue;
    if (/\.jpg$/i.test(candidate) && (await checkDestinationStatus(stem + '.mov')).exists) continue;
    return candidate;
  }
  return path;
}

if (typeof window !== 'undefined') {
  photoExportPreferences.subscribe((val) => {
    try {
      localStorage.setItem('bereal_photo_export_prefs', JSON.stringify({ ...val, qualityVersion: 1 }));
    } catch {}
  });

  videoExportPreferences.subscribe((val) => {
    try {
      localStorage.setItem('bereal_video_export_prefs', JSON.stringify(val));
    } catch {}
  });

  btsExportPreferences.subscribe((val) => {
    try {
      localStorage.setItem('bereal_bts_export_prefs', JSON.stringify(val));
    } catch {}
  });
}

export const exportModalState = navigation.store<{
  isOpen: boolean;
  memory: ExplorerMemory | null;
  initialCorner?: PipCorner;
  initialSwapped?: boolean;
}>('memory-export', {
  isOpen: false,
  memory: null,
}, true);

export function openExportModal(memory: ExplorerMemory, initialCorner?: PipCorner, initialSwapped?: boolean) {
  const remembered = exportLayout(memory.primaryPath);
  exportModalState.set({
    isOpen: true,
    memory,
    initialCorner: initialCorner ?? remembered?.corner,
    initialSwapped: initialSwapped ?? remembered?.swapped,
  });
}

export function closeExportModal() {
  exportModalState.set({
    isOpen: false,
    memory: null,
  });
}

// ─── Header Display Customization Settings ────────────────────────────────────
import type { MemoryHeaderSettings } from './types';

export const defaultMemoryHeaderSettings: MemoryHeaderSettings = {
  showLocation: true,
  locationFormat: 'city_country',
  customLocationText: '',
  showTimeTag: true,
  timeTagFormat: 'late_duration',
  customTimeTagText: '',
  showLateAddition: true,
  showLatePillsInGrid: true,
  showLatePillsInCalendar: true,
  showInteractions: true,
  beRealFeedStyle: false,
  showFeedCommentIcon: false,
  showWeekdays: true,
  showRetakesInDetails: true,
  showRetakesInCalendar: true,
};

function loadMemoryHeaderSettings(): MemoryHeaderSettings {
  if (typeof window !== 'undefined') {
    try {
      const saved = localStorage.getItem('bereal_header_settings');
      if (saved) return { ...defaultMemoryHeaderSettings, ...JSON.parse(saved) };
    } catch {}
  }
  return { ...defaultMemoryHeaderSettings };
}

export const memoryHeaderSettings = writable<MemoryHeaderSettings>(loadMemoryHeaderSettings());

if (typeof window !== 'undefined') {
  memoryHeaderSettings.subscribe((val) => {
    try {
      localStorage.setItem('bereal_header_settings', JSON.stringify(val));
    } catch {}
  });
}

const MONTH_ABBRS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];

export function formatShortDate(memory: ExplorerMemory): string {
  if (!memory) return '';
  const d = memory.day;
  const m = MONTH_ABBRS[(memory.month || 1) - 1] || 'Jan';
  const y = memory.year;
  const currentYear = new Date().getFullYear();
  if (y === currentYear) {
    return `${d} ${m}`;
  }
  return `${d} ${m} ${y}`;
}

export function replaceLocationPlaceholders(template: string, memory: ExplorerMemory): string {
  if (!template) return '';
  let result = template
    .replace(/\{city\}/gi, memory.city || '')
    .replace(/\{suburb\}|\{area\}/gi, memory.suburb || '')
    .replace(/\{country\}/gi, memory.country || '')
    .replace(/\{location\}|\{locationName\}/gi, memory.locationName || '')
    .replace(/\{lat\}|\{latitude\}/gi, memory.location ? memory.location.latitude.toFixed(4) : '')
    .replace(/\{lng\}|\{lon\}|\{longitude\}/gi, memory.location ? memory.location.longitude.toFixed(4) : '');

  return result
    .replace(/\s*,\s*,\s*/g, ', ')
    .replace(/^\s*,\s*|\s*,\s*$/g, '')
    .trim();
}

/**
 * Returns true if this memory is the first BeReal taken on that day / moment cycle.
 * Subsequent posts on the same date are Bonus BeReals and do not highlight late status.
 */
export function isFirstBeRealOfDay(memory: ExplorerMemory, days = get(rawMemoriesByDate)): boolean {
  if (!memory) return false;
  const dateStr = `${memory.year}-${String(memory.month).padStart(2, '0')}-${String(memory.day).padStart(2, '0')}`;
  const posts = days.get(dateStr);
  return posts?.length ? mainPost(posts)?.id === memory.id : memory.social?.isMain !== false;
}

export function isLateBeReal(memory: ExplorerMemory): boolean {
  return memory.isLate && isFirstBeRealOfDay(memory);
}

export function replaceTimeTagPlaceholders(template: string, memory: ExplorerMemory): string {
  if (!template) return '';
  const shortDate = formatShortDate(memory);
  const isLateHighlight = isLateBeReal(memory);
  const lateStr = isLateHighlight ? (memory.lateDuration || 'Late') : '';
  const lateExactStr = isLateHighlight ? (memory.lateExact || memory.lateDuration || 'Late') : '';

  let result = template
    .replace(/\{time\}/gi, memory.timeFormatted || '')
    .replace(/\{date\}/gi, shortDate)
    .replace(/\{full_date\}|\{dateFormatted\}/gi, memory.dateFormatted || '')
    .replace(/\{day\}/gi, String(memory.day || ''))
    .replace(/\{month\}/gi, MONTH_ABBRS[(memory.month || 1) - 1] || '')
    .replace(/\{year\}/gi, String(memory.year || ''))
    .replace(/\{late\}|\{lateDuration\}/gi, lateStr)
    .replace(/\{late_exact\}|\{lateExact\}/gi, lateExactStr)
    .replace(/\{caption\}/gi, memory.caption || '');

  return result
    .replace(/\s*•\s*•\s*/g, ' • ')
    .replace(/^\s*•\s*|\s*•\s*$/g, '')
    .trim();
}

export function formatMemoryLocation(memory: ExplorerMemory, settings: MemoryHeaderSettings): string {
  if (!settings.showLocation) return '';
  if (settings.locationFormat === 'country_only') return memory.country || '';

  if (settings.locationFormat === 'custom') {
    return replaceLocationPlaceholders(settings.customLocationText?.trim() || '', memory);
  }

  if (settings.locationFormat === 'city_country') {
    if (memory.city && memory.country) return `${memory.city}, ${memory.country}`;
    if (memory.city) return memory.city;
    if (memory.country) return memory.country;
  } else if (settings.locationFormat === 'suburb_city_country') {
    const parts = [memory.suburb, memory.city, memory.country].filter(Boolean);
    if (parts.length > 0) return parts.join(', ');
  } else if (settings.locationFormat === 'suburb_city') {
    const parts = [memory.suburb, memory.city].filter(Boolean);
    if (parts.length > 0) return parts.join(', ');
  } else if (settings.locationFormat === 'city_only') {
    if (memory.city) return memory.city;
  }

  // If locationName has coordinates like "51.46°, -0.25°", return clean formatted or empty
  if (memory.locationName && !memory.locationName.includes('°')) {
    return memory.locationName;
  }

  if (memory.city) return memory.city;
  if (memory.country) return memory.country;

  return '';
}

export function formatMemoryTimeTag(memory: ExplorerMemory, settings: MemoryHeaderSettings): string {
  if (!settings.showTimeTag) return '';

  const isLateHighlight = isLateBeReal(memory);

  if (settings.timeTagFormat === 'custom') {
    let customFormatted = replaceTimeTagPlaceholders(settings.customTimeTagText?.trim() || '', memory);
    if (settings.showLateAddition && isLateHighlight && !customFormatted.includes(memory.lateDuration || 'Late')) {
      const lateStr = memory.lateDuration || 'Late';
      customFormatted = customFormatted ? `${customFormatted} • ${lateStr}` : lateStr;
    }
    return customFormatted;
  }

  const dateStr = formatShortDate(memory);
  const timeFormatted = memory.timeFormatted || '12:00';
  let baseTime = '';

  if (settings.timeTagFormat === 'date_only') {
    baseTime = dateStr;
  } else if (settings.timeTagFormat === 'time_only') {
    baseTime = timeFormatted;
  } else if (settings.timeTagFormat === 'datetime') {
    baseTime = `${dateStr} • ${timeFormatted}`;
  } else {
    // Default / Smart Progressive ('late_duration' or 'smart_progressive'):
    // Always shows the date and timestamp by default even if late
    baseTime = `${dateStr} • ${timeFormatted}`;
  }

  // Show how late you were as an addition separated by a dot if enabled, matching theme text
  // Highlight late ONLY if it is the first BeReal of the day from the BeReal moment
  if (settings.showLateAddition && isLateHighlight && (memory.lateDuration || memory.lateExact)) {
    const lateStr = memory.lateDuration || 'Late';
    return `${baseTime} • ${lateStr}`;
  }

  return baseTime;
}

// ─── Batch Modals Shared Triggers ─────────────────────────────────────────────
export const isBatchExportModalOpen = navigation.store<boolean>('batch-export', false, true);
export const isBatchZipExport = writable<boolean>(false);
export const isBatchTimezoneModalOpen = navigation.store<boolean>('batch-timezone', false, true);

export function openBatchExport(asZip: boolean = false) {
  isBatchZipExport.set(asZip);
  isBatchExportModalOpen.set(true);
}

export function closeBatchExport() {
  isBatchExportModalOpen.set(false);
}

export function openBatchTimezone() {
  isBatchTimezoneModalOpen.set(true);
}

export function closeBatchTimezone() {
  isBatchTimezoneModalOpen.set(false);
}

// ─── Export Filename Helpers ──────────────────────────────────────────────────
/**
 * Resolves the localized timestamp prefix for a memory (e.g. "2024-08-25T17-05-00").
 * Respects the memory's location-based timezone or any manual timezone override.
 */
export function getMemoryFilenamePrefix(memory: ExplorerMemory): string {
  // If memory has an explicit timezone override or custom timezone set, localize using Intl
  const timezone = memory.timezoneOverride ?? memory.timezone ?? getSystemTimezone();
  if (timezone) {
    try {
      const d = new Date(memory.takenAt);
      if (!isNaN(d.getTime())) {
        const formatter = new Intl.DateTimeFormat('en-CA', {
          timeZone: timezone,
          year: 'numeric',
          month: '2-digit',
          day: '2-digit',
          hour: '2-digit',
          minute: '2-digit',
          second: '2-digit',
          hour12: false,
        });
        const parts = formatter.formatToParts(d);
        const getPart = (type: string) => parts.find((p) => p.type === type)?.value || '00';
        const year = getPart('year');
        const month = getPart('month');
        const day = getPart('day');
        let hour = getPart('hour');
        if (hour === '24') hour = '00';
        const minute = getPart('minute');
        const second = getPart('second');
        return `${year}-${month}-${day}T${hour}-${minute}-${second}`;
      }
    } catch {
      // Fall through to fallback
    }
  }

  if (memory.filenamePrefix) {
    return memory.filenamePrefix;
  }

  return 'unknown-date';
}

// The calendar fields already use the photo's local date. Keep the host
// timezone from shifting it to the previous day when formatting the weekday.
const weekdayName = new Intl.DateTimeFormat(undefined, { weekday: 'long', timeZone: 'UTC' });
export function memoryWeekday(memory: ExplorerMemory): string {
  const day = Date.UTC(memory.year, memory.month - 1, memory.day);
  return Number.isFinite(day) ? weekdayName.format(day) : '';
}

export function formatMemoryCaptureTime(memory: ExplorerMemory, showWeekday = false): string {
  const timezone = memory.timezoneOverride ?? memory.timezone ?? getSystemTimezone();
  const takenAt = new Date(memory.takenAt);
  if (Number.isNaN(takenAt.getTime())) return timezone;

  try {
    const formatter = new Intl.DateTimeFormat(undefined, {
      timeZone: timezone,
      weekday: showWeekday ? 'long' : undefined,
      year: 'numeric',
      month: 'short',
      day: 'numeric',
      hour: '2-digit',
      minute: '2-digit',
      second: '2-digit',
      timeZoneName: 'longOffset',
    });
    return `${formatter.format(takenAt)} (${timezone})`;
  } catch {
    return `${memory.timeFormatted} (${timezone})`;
  }
}

/**
 * Returns the standardized output filename for single or quick exports.
 * Preserves the full timezone-adjusted capture timestamp and maps 'combined_pip' to 'combined'.
 */
export function getFormattedExportFilename(
  memory: ExplorerMemory,
  exportType: string = 'combined_pip',
  ext: string = 'jpg',
  swapped = false,
): string {
  const prefix = getMemoryFilenamePrefix(memory);
  const composite = exportType === 'combined_pip' || exportType === 'combined_sidebyside';
  const single = exportType === 'primary_only' || exportType === 'secondary_only';
  const kind = !memory.secondaryPath && exportType !== 'bts_only' ? 'primary_only'
    : swapped && single ? (exportType === 'primary_only' ? 'secondary_only' : 'primary_only') : exportType;
  const stem = mediaStem(prefix, kind, composite && swapped && !!memory.secondaryPath, get(exportNaming));
  const extension = exportType === 'apple_live_photo_pvt'
    ? 'pvt'
    : exportType === 'bts_only'
    ? 'mp4'
    : ext.replace(/^\./, '');

  return `${stem}.${extension}`;
}

