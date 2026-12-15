import type { ExplorerMemory } from './types';

type TimelineMemory = Pick<ExplorerMemory, 'id' | 'takenAt' | 'location' | 'timezone' | 'timezoneOverride' | 'isVideo' | 'primaryPath' | 'secondaryPath'>;

export interface TravelTimezoneSuggestion {
  id: string;
  takenAt: string;
  timezone: string;
  beforeAnchorId: string;
  afterAnchorId: string;
  previousMemoryId: string;
  nextMemoryId: string;
}

const dayMs = 24 * 60 * 60 * 1000;
const maxTravelGapMs = 3 * dayMs;

export function canSetMemoryTimezone(memory: Pick<TimelineMemory, 'location' | 'timezone'>): boolean {
  return !memory.location && !memory.timezone;
}

function captureInstant(takenAt: string): number {
  // Without an explicit offset a timestamp depends on the device's local time zone.
  return /(?:Z|[+-]\d{2}:?\d{2})$/i.test(takenAt) ? Date.parse(takenAt) : NaN;
}

const clocks = new Map<string, Intl.DateTimeFormat | null>();

function getClock(timezone: string): Intl.DateTimeFormat | null {
  if (!clocks.has(timezone)) {
    try {
      clocks.set(timezone, new Intl.DateTimeFormat('en-GB', {
        timeZone: timezone,
        hour: '2-digit',
        minute: '2-digit',
        hourCycle: 'h23',
      }));
    } catch {
      clocks.set(timezone, null);
    }
  }
  return clocks.get(timezone) ?? null;
}

function canonicalZone(timezone?: string): string | undefined {
  return timezone ? getClock(timezone)?.resolvedOptions().timeZone : undefined;
}

function taggedZone(memory: TimelineMemory): string | undefined {
  return memory.location ? canonicalZone(memory.timezone) : undefined;
}

/** Repeated posts on a single day count once. Days spent crossing time zones are inconclusive. */
export function inferHomeTimezone(memories: readonly TimelineMemory[], fallback: string): string {
  const zonesByDay = new Map<number, Set<string>>();
  for (const memory of memories) {
    const zone = taggedZone(memory);
    const instant = captureInstant(memory.takenAt);
    if (!zone || !Number.isFinite(instant)) continue;
    const day = Math.floor(instant / dayMs);
    if (!zonesByDay.has(day)) zonesByDay.set(day, new Set());
    zonesByDay.get(day)!.add(zone);
  }
  const daysByZone = new Map<string, number>();
  for (const zones of zonesByDay.values()) {
    if (zones.size !== 1) continue;
    const [zone] = zones;
    daysByZone.set(zone, (daysByZone.get(zone) ?? 0) + 1);
  }
  for (const [zone, days] of daysByZone) {
    if (days >= 3 && days * 2 > zonesByDay.size) return zone;
  }
  return canonicalZone(fallback) ?? 'UTC';
}

export function suggestTravelTimezones(memories: readonly TimelineMemory[], homeTimezone: string): TravelTimezoneSuggestion[] {
  const home = canonicalZone(homeTimezone);
  if (!home) return [];

  const timeline = memories.map(memory => ({ memory, instant: captureInstant(memory.takenAt) }))
    .filter(({ instant }) => Number.isFinite(instant))
    .sort((a, b) => a.instant - b.instant);
  const suggestions: TravelTimezoneSuggestion[] = [];
  let previousAnchor = -1;

  for (let index = 0; index < timeline.length; index++) {
    const { memory, instant } = timeline[index];
    if (!memory.location) continue;

    const previous = timeline[previousAnchor];
    const start = previousAnchor + 1;
    previousAnchor = index;
    const zone = taggedZone(memory);
    if (!previous || !zone || zone === home || taggedZone(previous.memory) !== zone ||
        instant - previous.instant > maxTravelGapMs) continue;

    // Geotags on an identical timestamp cannot establish an ordering at the gap boundary.
    if (timeline[start]?.instant === previous.instant ||
        timeline[index - 1]?.instant === instant ||
        timeline[index + 1]?.instant === instant ||
        timeline[start - 2]?.instant === previous.instant) continue;

    const between = timeline.slice(start, index);
    if (between.some(({ memory }) => {
      const existingZone = memory.timezoneOverride ?? memory.timezone;
      return existingZone && canonicalZone(existingZone) !== zone;
    })) continue;

    for (let candidateIndex = start; candidateIndex < index; candidateIndex++) {
      const { memory: candidate } = timeline[candidateIndex];
      if (!canSetMemoryTimezone(candidate) || candidate.timezoneOverride || candidate.isVideo ||
          (!candidate.primaryPath && !candidate.secondaryPath)) continue;
      // Preserve the backend's original IANA name for EXIF localization.
      suggestions.push({
        id: candidate.id,
        takenAt: candidate.takenAt,
        timezone: memory.timezone!,
        beforeAnchorId: previous.memory.id,
        afterAnchorId: memory.id,
        previousMemoryId: timeline[candidateIndex - 1].memory.id,
        nextMemoryId: timeline[candidateIndex + 1].memory.id,
      });
    }
  }

  return suggestions;
}

export function localizeMemoryTimezone(memory: ExplorerMemory, timezone: string): ExplorerMemory {
  if (!canSetMemoryTimezone(memory) || memory.timezoneOverride === timezone) return memory;
  // An empty value restores device time and masks inherited overrides on linked archives.
  const clock = getClock(timezone || Intl.DateTimeFormat().resolvedOptions().timeZone);
  if (!clock) return memory;
  const instant = captureInstant(memory.takenAt);
  const timeFormatted = Number.isFinite(instant) ? clock.format(instant) : memory.timeFormatted;
  return { ...memory, timezoneOverride: timezone || undefined, timeFormatted };
}

export function captureTimezoneMemoryKey(memory: ExplorerMemory): string {
  const filename = (path?: string) => path?.split(/[\\/]/).at(-1) || null;
  return JSON.stringify([memory.takenAt, filename(memory.primaryPath), filename(memory.secondaryPath)]);
}

function captureTimezoneStorageKey(archive: string): string {
  return `bereal_capture_timezones_v1:${archive}`;
}

let sessionTimezones: { archive: string; zones: Record<string, string> } | undefined;

export function captureTimezonesForArchive(archive: string): Record<string, string> {
  if (sessionTimezones?.archive === archive) return sessionTimezones.zones;
  try {
    const entries: unknown = JSON.parse(localStorage.getItem(captureTimezoneStorageKey(archive)) ?? '{}');
    if (entries && typeof entries === 'object' && !Array.isArray(entries)) {
      return Object.fromEntries(Object.entries(entries).filter(([, value]) => typeof value === 'string'));
    }
  } catch { /* The archive can still open when local preferences are unavailable. */ }
  return {};
}

export function rememberCaptureTimezones(archive: string, updates: Record<string, string>): boolean {
  const zones = { ...captureTimezonesForArchive(archive), ...updates };
  sessionTimezones = { archive, zones };
  try {
    localStorage.setItem(captureTimezoneStorageKey(archive), JSON.stringify(zones));
    return true;
  } catch {
    return false;
  }
}
