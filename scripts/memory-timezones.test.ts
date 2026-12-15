import { describe, expect, test } from 'bun:test';
import { captureTimezoneMemoryKey, captureTimezonesForArchive, inferHomeTimezone, localizeMemoryTimezone, rememberCaptureTimezones, suggestTravelTimezones } from '../src/lib/memoryTimezones';
import type { ExplorerMemory } from '../src/lib/types';

const home = 'Europe/London';
const away = 'America/New_York';
const location = { latitude: 40.7, longitude: -74.0 };

function photo(id: string, takenAt: string, timezone?: string): ExplorerMemory {
  return {
    id, takenAt, timezone, location: timezone ? location : undefined,
    index: 0, year: 2025, month: 3, day: 9, monthKey: '2025-03', dayNumber: '9',
    dateFormatted: 'March 9, 2025', timeFormatted: '12:00', isLate: false,
    isVideo: false, retakeCounter: 0, primaryPath: `${id}.jpg`,
  };
}

const before = photo('before', '2025-03-08T08:00:00Z', away);
const missing = photo('missing', '2025-03-09T08:00:00Z');
const after = photo('after', '2025-03-10T08:00:00Z', away);

describe('travel time zone suggestions', () => {
  test('uses the same away zone on both sides regardless of archive order', () => {
    expect(suggestTravelTimezones([after, before, missing], home)).toEqual([
      {
        id: 'missing', takenAt: missing.takenAt, timezone: away,
        beforeAnchorId: 'before', afterAnchorId: 'after',
        previousMemoryId: 'before', nextMemoryId: 'after',
      },
    ]);
  });

  test('distinguishes nearby posts from the GPS evidence across multiple candidates', () => {
    const next = photo('next', '2025-03-09T12:00:00Z');
    expect(suggestTravelTimezones([next, after, before, missing], home)).toMatchObject([
      { id: 'missing', beforeAnchorId: 'before', afterAnchorId: 'after', previousMemoryId: 'before', nextMemoryId: 'next' },
      { id: 'next', beforeAnchorId: 'before', afterAnchorId: 'after', previousMemoryId: 'missing', nextMemoryId: 'after' },
    ]);
  });

  test('requires two nearby geotags in the same away zone', () => {
    expect(suggestTravelTimezones([before, missing], home)).toEqual([]);
    expect(suggestTravelTimezones([before, missing, after], away)).toEqual([]);
    expect(suggestTravelTimezones([before, missing, { ...after, timezone: home }], home)).toEqual([]);
    expect(suggestTravelTimezones([before, missing, { ...after, takenAt: '2025-03-11T08:00:01Z' }], home)).toEqual([]);
    expect(suggestTravelTimezones([before, missing, { ...after, location: undefined }], home)).toEqual([]);
  });

  test('an unresolved geotag, conflicting edit or tied capture instant prevents an inference', () => {
    const intervening = photo('intervening', '2025-03-09T16:00:00Z');
    for (const blocker of [
      { ...intervening, location },
      { ...intervening, timezoneOverride: home },
      { ...intervening, takenAt: before.takenAt },
    ]) {
      expect(suggestTravelTimezones([before, missing, blocker, after], home)).toEqual([]);
    }
  });

  test('skips videos, unparseable times and prior edits without blocking compatible suggestions', () => {
    const candidates = [
      { ...missing, id: 'first-edit', timezoneOverride: away },
      { ...missing, id: 'video', isVideo: true },
      { ...missing, id: 'no-recording', primaryPath: undefined },
      { ...missing, id: 'unknown-time', takenAt: '2025-03-09T08:00:00' },
      missing,
    ];
    expect(suggestTravelTimezones([before, ...candidates, after], home).map(({ id }) => id)).toEqual(['missing']);
  });

  test('localizes each capture instant with its own daylight saving offset and preserves GPS', () => {
    expect(localizeMemoryTimezone(before, home)).toBe(before);
    expect(localizeMemoryTimezone({ ...missing, location }, away).timezoneOverride).toBeUndefined();
    const beforeTransition = { ...missing, takenAt: '2025-03-09T06:55:00Z' };
    const afterTransition = { ...missing, takenAt: '2025-03-09T07:05:00Z' };
    expect(localizeMemoryTimezone(beforeTransition, away).timeFormatted).toBe('01:55');
    expect(localizeMemoryTimezone(afterTransition, away)).toMatchObject({
      takenAt: afterTransition.takenAt, timeFormatted: '03:05', location: undefined, timezoneOverride: away,
    });
  });

  test('infers home from a majority of distinct geotagged days, with a fallback for ambiguous archives', () => {
    const homePhotos = [
      photo('home-first', '2025-03-01T09:00:00Z', home),
      photo('home-second', '2025-03-02T09:00:00Z', home),
      photo('home-third', '2025-03-03T09:00:00Z', home),
    ];
    const awayBurst = Array.from({ length: 10 }, (_, index) => ({ ...before, id: `burst-${index}` }));
    expect(inferHomeTimezone([...homePhotos, ...awayBurst, after], 'UTC')).toBe(home);
    expect(inferHomeTimezone([homePhotos[0], ...awayBurst], 'Asia/Tokyo')).toBe('Asia/Tokyo');
  });

  test('keys corrections by capture instant and both camera filenames within one source archive', () => {
    const key = captureTimezoneMemoryKey({
      ...missing,
      primaryPath: 'C:/cache/missing.jpg',
      secondaryPath: 'C:\\cache\\selfie.jpg',
    });
    expect(JSON.parse(key)).toEqual([missing.takenAt, 'missing.jpg', 'selfie.jpg']);
    expect(JSON.parse(captureTimezoneMemoryKey(missing))).toEqual([missing.takenAt, 'missing.jpg', null]);
    rememberCaptureTimezones('travel-fixture.zip', { [key]: away });
    expect(captureTimezonesForArchive('travel-fixture.zip')).toEqual({ [key]: away });
    expect(captureTimezonesForArchive('unrelated-fixture.zip')).toEqual({});
  });
});
