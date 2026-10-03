import { writable, derived, get } from 'svelte/store';
import type { ExplorerData, ExplorerMemory, ExplorerFilterState, PipCorner } from './types';
import { loadExplorerMemories, readMediaFileDataUrl, convertFileSrc, isTauri } from './tauri';
import { lastScannedArchivePath, currentArchive } from './stores';

export const initialFilterState: ExplorerFilterState = {
  searchQuery: '',
  selectedYear: 'all',
  selectedMonth: 'all',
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
export const isLoadingMemories = writable<boolean>(false);
export const memoriesLoadProgress = writable<{ percentage: number; stage: string }>({ percentage: 0, stage: 'Preparing archive...' });
export const memoriesLoadError = writable<string | null>(null);

export const activeExplorerView = writable<'grid' | 'calendar' | 'map'>('grid');
export const mapFocusMemory = writable<ExplorerMemory | null>(null);
export const activeFeedMemory = writable<ExplorerMemory | null>(null);
export const activeFeedIndex = writable<number | null>(null);

export function showMemoryOnMap(memory: ExplorerMemory) {
  if (!memory.location) return;
  mapFocusMemory.set(memory);
  activeExplorerView.set('map');
}

export const explorerFilter = writable<ExplorerFilterState>({ ...initialFilterState });

function matchesMemorySearch(m: ExplorerMemory, query: string): boolean {
  const q = query.toLowerCase().trim();
  if (!q) return true;

  const captionMatch = m.caption ? m.caption.toLowerCase().includes(q) : false;
  const locationMatch =
    (m.suburb ? m.suburb.toLowerCase().includes(q) : false) ||
    (m.city ? m.city.toLowerCase().includes(q) : false) ||
    (m.country ? m.country.toLowerCase().includes(q) : false) ||
    (m.locationName && !m.locationName.includes('°') && !/^-?\d+(\.\d+)?,\s*-?\d+/.test(m.locationName)
      ? m.locationName.toLowerCase().includes(q)
      : false);

  const isoDate = `${m.year}-${String(m.month).padStart(2, '0')}-${String(m.day).padStart(2, '0')}`;
  const isoDateTime = m.takenAt.replace(/(\.\d{3})?Z$/, '').replace(/([+-]\d{2}:?\d{2})$/, '');
  const dateMatch = [m.dateFormatted, m.monthKey, isoDate, isoDateTime, m.takenAt, m.timeFormatted]
    .some((value) => value.toLowerCase().includes(q));

  return captionMatch || locationMatch || dateMatch;
}

// Global Audio settings (default muted state and volume level)
export interface GlobalAudioSettings {
  defaultMuted: boolean;
  volume: number; // 0.0 to 1.0
}

const DEFAULT_AUDIO_SETTINGS: GlobalAudioSettings = {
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

export const showMemoryDebugBadges = writable<boolean>(loadDebugBadgesSetting());

if (typeof window !== 'undefined') {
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
  const hasName = !!m.locationName && !m.locationName.includes('°') && !/^-?\d+(\.\d+)?,\s*-?\d+/.test(m.locationName);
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
export const calendarCurrentMonth = writable<string>('');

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
  if (memoriesInMonth.length === 0) return;
  selectedMemoryIds.update((ids) => {
    const next = new Set(ids);
    const allSelected = memoriesInMonth.every((m) => next.has(m.id));
    if (allSelected) {
      for (const m of memoriesInMonth) next.delete(m.id);
    } else {
      for (const m of memoriesInMonth) next.add(m.id);
    }
    return next;
  });
}

export function toggleDateSelection(dateStr: string, memoriesOnDate: ExplorerMemory[]) {
  if (memoriesOnDate.length === 0) return;
  selectedMemoryIds.update((ids) => {
    const next = new Set(ids);
    const allSelected = memoriesOnDate.every((m) => next.has(m.id));
    if (allSelected) {
      for (const m of memoriesOnDate) next.delete(m.id);
    } else {
      for (const m of memoriesOnDate) next.add(m.id);
    }
    return next;
  });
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

// Batch update timezone override on in-memory explorer data
export function updateMemoriesTimezone(ids: Set<string>, timezone: string) {
  explorerData.update((data) => {
    if (!data) return data;
    const memories = data.memories.map((m) => {
      if (ids.has(m.id)) {
        return { ...m, timezone };
      }
      return m;
    });
    return { ...data, memories };
  });
}

// ─── Derived Filtered Memories Store ──────────────────────────────────────────

export const filteredMemories = derived<[typeof explorerData, typeof explorerFilter], ExplorerMemory[]>(
  [explorerData, explorerFilter],
  ([$data, $filter]) => {
    if (!$data || !$data.memories) return [];

    return $data.memories.filter((m: ExplorerMemory) => {
      // 1. Text search
      if (!matchesMemorySearch(m, $filter.searchQuery)) return false;

      // 2. Year filter
      if ($filter.selectedYear !== 'all' && m.year !== $filter.selectedYear) {
        return false;
      }

      // 3. Month filter
      if ($filter.selectedMonth !== 'all' && m.monthKey !== $filter.selectedMonth) {
        return false;
      }

      // 4. Country filter
      if ($filter.selectedCountry !== 'all' && m.country !== $filter.selectedCountry) {
        return false;
      }

      // 5. City filter
      if ($filter.selectedCity !== 'all' && m.city !== $filter.selectedCity) {
        return false;
      }

      // 6. Suburb filter
      if ($filter.selectedSuburb !== 'all' && m.suburb !== $filter.selectedSuburb) {
        return false;
      }

      // 7. Location filter ('all' | 'include' | 'exclude')
      const locFilter = $filter.locationFilter ?? ($filter.hasLocationOnly ? 'include' : 'all');
      if (locFilter === 'include' && !hasMemoryLocation(m)) return false;
      if (locFilter === 'exclude' && hasMemoryLocation(m)) return false;

      // 8. BTS filter ('all' | 'include' | 'exclude')
      const btsFilter = $filter.btsFilter ?? ($filter.hasBtsOnly ? 'include' : 'all');
      if (btsFilter === 'include' && !hasMemoryBts(m)) return false;
      if (btsFilter === 'exclude' && hasMemoryBts(m)) return false;

      // 9. Caption filter ('all' | 'include' | 'exclude')
      const capFilter = $filter.captionFilter ?? ($filter.hasCaptionOnly ? 'include' : 'all');
      if (capFilter === 'include' && !hasMemoryCaption(m)) return false;
      if (capFilter === 'exclude' && hasMemoryCaption(m)) return false;

      // 10. Media filter ('all' | 'include' = videos only | 'exclude' = photos only)
      const medFilter = $filter.mediaFilter ?? ($filter.hasVideoOnly ? 'include' : 'all');
      if (medFilter === 'include' && !isMemoryVideo(m)) return false;
      if (medFilter === 'exclude' && isMemoryVideo(m)) return false;

      return true;
    });
  }
);

// Helper for cross-dimension facet count calculation
function matchesFacet(m: ExplorerMemory, filter: ExplorerFilterState, ignoreDim?: 'year' | 'month' | 'country' | 'city' | 'suburb'): boolean {
  if (!matchesMemorySearch(m, filter.searchQuery)) return false;
  if (ignoreDim !== 'year' && filter.selectedYear !== 'all' && m.year !== filter.selectedYear) return false;
  if (ignoreDim !== 'month' && filter.selectedMonth !== 'all' && m.monthKey !== filter.selectedMonth) return false;
  if (ignoreDim !== 'country' && filter.selectedCountry !== 'all' && m.country !== filter.selectedCountry) return false;
  if (ignoreDim !== 'city' && filter.selectedCity !== 'all' && m.city !== filter.selectedCity) return false;
  if (ignoreDim !== 'suburb' && filter.selectedSuburb !== 'all' && m.suburb !== filter.selectedSuburb) return false;

  const locFilter = filter.locationFilter ?? (filter.hasLocationOnly ? 'include' : 'all');
  if (locFilter === 'include' && !hasMemoryLocation(m)) return false;
  if (locFilter === 'exclude' && hasMemoryLocation(m)) return false;

  const btsFilter = filter.btsFilter ?? (filter.hasBtsOnly ? 'include' : 'all');
  if (btsFilter === 'include' && !hasMemoryBts(m)) return false;
  if (btsFilter === 'exclude' && hasMemoryBts(m)) return false;

  const capFilter = filter.captionFilter ?? (filter.hasCaptionOnly ? 'include' : 'all');
  if (capFilter === 'include' && !hasMemoryCaption(m)) return false;
  if (capFilter === 'exclude' && hasMemoryCaption(m)) return false;

  const medFilter = filter.mediaFilter ?? (filter.hasVideoOnly ? 'include' : 'all');
  if (medFilter === 'include' && !isMemoryVideo(m)) return false;
  if (medFilter === 'exclude' && isMemoryVideo(m)) return false;

  return true;
}

// ─── Derived Location & Date Counts Store (Live Compound Counts) ──────────────────
export interface ExplorerFilterCounts {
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

export const explorerFilterCounts = derived(
  [explorerData, explorerFilter],
  ([$data, $filter]): ExplorerFilterCounts => {
    const counts: ExplorerFilterCounts = {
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

    if (!$data || !$data.memories) return counts;

    for (const m of $data.memories) {
      if (matchesFacet(m, $filter, 'year')) {
        counts.byYear.set(m.year, (counts.byYear.get(m.year) || 0) + 1);
      }
      if (matchesFacet(m, $filter, 'month')) {
        counts.byMonth.set(m.monthKey, (counts.byMonth.get(m.monthKey) || 0) + 1);
      }
      if (m.country && matchesFacet(m, $filter, 'country')) {
        counts.byCountry.set(m.country, (counts.byCountry.get(m.country) || 0) + 1);
      }
      if (m.city && matchesFacet(m, $filter, 'city')) {
        counts.byCity.set(m.city, (counts.byCity.get(m.city) || 0) + 1);
      }
      if (m.suburb && matchesFacet(m, $filter, 'suburb')) {
        counts.bySuburb.set(m.suburb, (counts.bySuburb.get(m.suburb) || 0) + 1);
      }

      // Live counts for quick chips taking into account text search and date/region filters
      if (!matchesMemorySearch(m, $filter.searchQuery)) continue;
      if ($filter.selectedYear !== 'all' && m.year !== $filter.selectedYear) continue;
      if ($filter.selectedMonth !== 'all' && m.monthKey !== $filter.selectedMonth) continue;
      if ($filter.selectedCountry !== 'all' && m.country !== $filter.selectedCountry) continue;
      if ($filter.selectedCity !== 'all' && m.city !== $filter.selectedCity) continue;
      if ($filter.selectedSuburb !== 'all' && m.suburb !== $filter.selectedSuburb) continue;

      if (hasMemoryLocation(m)) {
        counts.locationWithCount++;
        counts.locationCount++;
      } else {
        counts.locationWithoutCount++;
      }

      if (isMemoryVideo(m)) {
        counts.videoCount++;
      } else {
        counts.photoCount++;
      }

      if (hasMemoryBts(m)) {
        counts.btsWithCount++;
        counts.btsCount++;
      } else {
        counts.btsWithoutCount++;
      }

      if (hasMemoryCaption(m)) {
        counts.captionWithCount++;
      } else {
        counts.captionWithoutCount++;
      }
    }

    return counts;
  }
);

// Group cities by country for rich-looking dropdown menus (Live Filtered)
export interface CountryCityGroup {
  country: string;
  totalPosts: number;
  cities: { name: string; count: number }[];
}

export const citiesByCountry = derived(
  [explorerData, explorerFilter],
  ([$data, $filter]): CountryCityGroup[] => {
    if (!$data || !$data.memories) return [];
    const countryMap = new Map<string, Map<string, number>>();

    for (const m of $data.memories) {
      if (!matchesFacet(m, $filter, 'city')) continue;

      const country = m.country || 'Other';
      const city = m.city || (m.locationName ? m.locationName.split(',')[0].trim() : '');
      if (!city) continue;

      if (!countryMap.has(country)) {
        countryMap.set(country, new Map());
      }
      const cityMap = countryMap.get(country)!;
      cityMap.set(city, (cityMap.get(city) || 0) + 1);
    }

    const result: CountryCityGroup[] = [];
    for (const [country, cityMap] of countryMap.entries()) {
      let totalPosts = 0;
      const cities: { name: string; count: number }[] = [];
      for (const [name, count] of cityMap.entries()) {
        totalPosts += count;
        cities.push({ name, count });
      }
      cities.sort((a, b) => b.count - a.count || a.name.localeCompare(b.name));
      result.push({ country, totalPosts, cities });
    }

    result.sort((a, b) => b.totalPosts - a.totalPosts || a.country.localeCompare(b.country));
    return result;
  }
);

// Count of currently active filters for clear UI indication
export const activeFilterCount = derived(explorerFilter, ($f) => {
  let count = 0;
  if ($f.searchQuery.trim()) count++;
  if ($f.selectedYear !== 'all') count++;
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
export async function loadMemories(path?: string): Promise<boolean> {
  const targetPath = path || get(lastScannedArchivePath);
  if (!targetPath) {
    memoriesLoadError.set('No BeReal archive or folder selected.');
    return false;
  }

  isLoadingMemories.set(true);
  memoriesLoadError.set(null);
  memoriesLoadProgress.set({ percentage: 20, stage: 'Reading archive & extracting cached media...' });

  // Progress simulation ticker during native extraction
  const ticker = setInterval(() => {
    memoriesLoadProgress.update((p) => {
      if (p.percentage < 85) {
        const nextPct = p.percentage + Math.min(15, (85 - p.percentage) * 0.35);
        const stage = nextPct > 55 ? 'Reverse geocoding locations & indexing calendar...' : 'Parsing posts and dual camera perspectives...';
        return { percentage: Math.round(nextPct), stage };
      }
      return p;
    });
  }, 180);

  try {
    const data = await loadExplorerMemories(targetPath);
    clearInterval(ticker);
    memoriesLoadProgress.set({ percentage: 100, stage: 'Memories loaded!' });
    explorerData.set(data);

    // Default calendar month to latest month in dataset
    if (data.uniqueMonths.length > 0) {
      calendarCurrentMonth.set(data.uniqueMonths[data.uniqueMonths.length - 1]);
    }

    setTimeout(() => {
      isLoadingMemories.set(false);
    }, 250);
    return true;
  } catch (err: any) {
    clearInterval(ticker);
    console.error('Failed to load explorer memories:', err);
    memoriesLoadError.set(err?.message || String(err));
    isLoadingMemories.set(false);
    return false;
  }
}

const mediaDataUrlCache = new Map<string, string>();
const safeImageSrcCache = new Map<string, string>();

/**
 * Resolve a local disk image path to a safe browser/Tauri file asset URL with instant memoization.
 */
export function getSafeImageSrc(filePath?: string): string {
  if (!filePath) return '';
  if (filePath.startsWith('http://') || filePath.startsWith('https://') || filePath.startsWith('data:')) {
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
  if (filePath.startsWith('http://') || filePath.startsWith('https://') || filePath.startsWith('data:')) {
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
  explorerFilter.set({ ...initialFilterState });
}

// ─── Custom Context Menu State ────────────────────────────────────────────────
export interface ContextMenuState {
  isOpen: boolean;
  x: number;
  y: number;
  memory: ExplorerMemory | null;
}

export const contextMenuState = writable<ContextMenuState>({
  isOpen: false,
  x: 0,
  y: 0,
  memory: null,
});

export function openContextMenu(e: MouseEvent, memory: ExplorerMemory) {
  e.preventDefault();
  e.stopPropagation();

  // Clamp coordinates to viewport dimensions
  const menuWidth = 230;
  const menuHeight = 280;
  const x = Math.min(e.clientX, window.innerWidth - menuWidth - 10);
  const y = Math.min(e.clientY, window.innerHeight - menuHeight - 10);

  contextMenuState.set({
    isOpen: true,
    x: Math.max(10, x),
    y: Math.max(10, y),
    memory,
  });
}

export function closeContextMenu() {
  contextMenuState.update((s) => ({ ...s, isOpen: false }));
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

export const defaultPhotoPreferences: PhotoExportPreferences = {
  exportType: 'combined_pip',
  format: 'Jpeg',
  quality: 95,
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
      if (saved) return { ...defaultPhotoPreferences, ...JSON.parse(saved) };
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

if (typeof window !== 'undefined') {
  photoExportPreferences.subscribe((val) => {
    try {
      localStorage.setItem('bereal_photo_export_prefs', JSON.stringify(val));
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

export const exportModalState = writable<{
  isOpen: boolean;
  memory: ExplorerMemory | null;
  initialCorner?: PipCorner;
}>({
  isOpen: false,
  memory: null,
});

export function openExportModal(memory: ExplorerMemory, initialCorner?: PipCorner) {
  exportModalState.set({
    isOpen: true,
    memory,
    initialCorner,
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
export function isFirstBeRealOfDay(memory: ExplorerMemory): boolean {
  if (!memory) return false;
  const dateStr = `${memory.year}-${String(memory.month).padStart(2, '0')}-${String(memory.day).padStart(2, '0')}`;
  const map = get(rawMemoriesByDate);
  const posts = map.get(dateStr);
  if (!posts || posts.length === 0) return true;
  return posts[0].id === memory.id;
}

export function replaceTimeTagPlaceholders(template: string, memory: ExplorerMemory): string {
  if (!template) return '';
  const shortDate = formatShortDate(memory);
  const isFirst = isFirstBeRealOfDay(memory);
  const isLateHighlight = memory.isLate && isFirst;
  const lateStr = isLateHighlight ? (memory.lateDuration || 'Late') : 'On time';
  const lateExactStr = isLateHighlight ? (memory.lateExact || memory.lateDuration || 'Late') : 'On time';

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

  const isFirst = isFirstBeRealOfDay(memory);
  const isLateHighlight = memory.isLate && isFirst;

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
export const isBatchExportModalOpen = writable<boolean>(false);
export const isBatchZipExport = writable<boolean>(false);
export const isBatchTimezoneModalOpen = writable<boolean>(false);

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

