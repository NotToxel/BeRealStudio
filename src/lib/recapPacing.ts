import type { RecapperConfig, RecapSourceInfo } from './types';

const minPhotoSeconds = 0.5;
const maxPhotoSeconds = 2;
const maxVideoSeconds = 7200;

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
  const durationFor = (secondsPerPhoto: number) => {
    const photoSeconds = photoCount * secondsPerPhoto;
    return Math.min(photoSeconds + requestedHolds, photoSeconds * 5);
  };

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
  };
}
