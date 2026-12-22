import type { RecapperConfig, RecapSourceInfo } from './types';

const minPhotoSeconds = 0.5;
const maxPhotoSeconds = 2;
const maxVideoSeconds = 7200;

// Invert the planner's 80% combined hold cap for a desired active duration.
function durationWithHolds(active: number, holds: number) {
  return Math.min(active + holds, active * 5);
}

export function soundtrackTarget(count: number, config: RecapperConfig, bpm?: number | null) {
  if (count < 1) return undefined;
  const tempo = config.speedMode === 'Beat' && count > 1 && bpm && Number.isFinite(bpm) && bpm > 0
    ? bpm : undefined;
  // Choose the whole number of beats closest to one second per photo.
  const beats = tempo ? Math.max(1, Math.round(tempo / 60)) : 0;
  const active = tempo ? count * beats * 60 / tempo : count;
  const holds = count > 1 ? Math.max(0, config.startPadding) + Math.max(0, config.endPadding) : 0;
  const held = Number(config.startPadding > 0) + Number(config.endPadding > 0);
  const seconds = tempo ? holds + (count - held) * beats * 60 / tempo : durationWithHolds(active, holds);
  const min = Math.max(0, config.minDurationSecs ?? 0);
  const max = Math.max(min, config.maxDurationSecs || maxVideoSeconds);
  return {
    seconds, beats, tempo,
    exceedsLimit: seconds > maxVideoSeconds,
    outsideRange: seconds < min || seconds > max,
  };
}

// Use the export planner's frame-rounded durations. Keep the first cut in
// each group at its real time, and encode overlapping cuts with taller ticks.
export function photoChanges(durations: number[], width: number, start: number, end: number, bpm?: number | null) {
  if (durations.length < 2) return undefined;
  const total = durations.reduce((sum, duration) => sum + duration, 0);
  if (total <= 0) return undefined;
  const groups: { position: number; count: number }[] = [];
  let time = 0;
  for (let i = 0; i < durations.length - 1; i++) {
    time += durations[i];
    const position = time / total;
    const previous = groups.at(-1);
    if (previous && (position - previous.position) * width < 4 && i !== durations.length - 2) {
      previous.count++;
    } else {
      groups.push({ position, count: 1 });
    }
  }
  const heldStart = start > 0 ? durations[0] : 0;
  const heldEnd = end > 0 ? durations[durations.length - 1] : 0;
  const moving = durations.length - Number(start > 0) - Number(end > 0);
  const average = moving ? (total - heldStart - heldEnd) / moving : 0;
  const beats = bpm && average ? Number((average * bpm / 60).toFixed(2)) : 0;
  const cadence = beats ? `≈ ${beats} ${beats === 1 ? 'beat' : 'beats'}/photo`
    : average ? `${average.toFixed(2)} s/photo` : '';
  return { groups, total, heldStart, heldEnd, cadence };
}

export function formatRecapDuration(seconds: number): string {
  if (seconds < 60) return `${Number(seconds.toFixed(1))} s`;
  const whole = Math.round(seconds);
  const minutes = Math.floor(whole / 60);
  if (minutes >= 60) {
    const hours = Math.floor(minutes / 60);
    const remaining = minutes % 60;
    return remaining ? `${hours}h ${remaining}m` : `${hours}h`;
  }
  return `${minutes}m ${String(whole % 60).padStart(2, '0')}s`;
}

export function countRecapFolderPhotos(
  source: RecapSourceInfo | undefined,
  start: string | undefined,
  end: string | undefined,
  estimatedCount: number,
): number {
  if (!source) return 0;
  if (!start && !end) return source.entryCount;
  if (!source.dailyCounts) return estimatedCount;
  const outsideRange = Object.entries(source.dailyCounts)
    .filter(([day]) => (start && day < start) || (end && day > end))
    .reduce((count, [, photos]) => count + photos, 0);
  return source.entryCount - outsideRange;
}

export function getRecapPacing(trackSeconds: number, photoCount: number, config: RecapperConfig) {
  const min = Math.max(0, config.minDurationSecs ?? 0);
  const max = Math.max(0, config.maxDurationSecs ?? 0);
  const target = Math.max(trackSeconds, min);
  const videoSeconds = Math.min(maxVideoSeconds, Math.max(0.5, max ? Math.min(target, Math.max(min, max)) : target));
  const requestedHolds = Math.max(0, config.startPadding) + Math.max(0, config.endPadding);
  const multiplePhotoHolds = Math.min(requestedHolds, videoSeconds * 0.8);
  const holdSeconds = photoCount > 1 ? multiplePhotoHolds : 0;
  const activeSeconds = videoSeconds - holdSeconds;
  const secondsPerPhoto = photoCount > 0 ? activeSeconds / photoCount : 0;
  const multiplePhotoSeconds = videoSeconds - multiplePhotoHolds;
  const onePhotoFits = videoSeconds >= minPhotoSeconds && videoSeconds <= maxPhotoSeconds;
  const minRecommendedPhotos = Math.max(2, Math.ceil(multiplePhotoSeconds / maxPhotoSeconds));
  const maxRecommendedPhotos = Math.floor(multiplePhotoSeconds / minPhotoSeconds);
  const recommendedPhotoCount = maxRecommendedPhotos >= minRecommendedPhotos
    ? { min: onePhotoFits ? 1 : minRecommendedPhotos, max: maxRecommendedPhotos }
    : onePhotoFits ? { min: 1, max: 1 } : undefined;
  const durationFor = (secondsPerPhoto: number) => durationWithHolds(photoCount * secondsPerPhoto, requestedHolds);

  const minRecommendedSeconds = photoCount === 1 ? minPhotoSeconds : durationFor(minPhotoSeconds);
  const maxRecommendedSeconds = Math.min(maxVideoSeconds, photoCount === 1 ? maxPhotoSeconds : durationFor(maxPhotoSeconds));

  return {
    videoSeconds,
    secondsPerPhoto,
    holdSeconds,
    recommendedPhotoCount,
    recommendedVideoLength: minRecommendedSeconds <= maxRecommendedSeconds
      ? { min: minRecommendedSeconds, max: maxRecommendedSeconds }
      : undefined,
    warning: photoCount === 0 ? undefined
      : photoCount > Math.round(videoSeconds * config.fps) ? 'frames'
      : secondsPerPhoto < minPhotoSeconds ? 'fast'
      : secondsPerPhoto > maxPhotoSeconds ? 'slow'
      : undefined,
  } as const;
}
