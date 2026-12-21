import { get } from 'svelte/store';
import { getSystemTimezone } from '$lib/timezones';
import { exportMedia, saveWithFeedback } from '$lib/downloadMemory';
import type { Layout } from '$lib/viewerLayout';
import type { ExplorerMemory, ExportSinglePostOptions } from '$lib/types';
import { directSavePreferences, isMemoryVideo, getFormattedExportFilename, memoryExportSavePath } from '$lib/memoriesStore';
import { renderPhotoPreview } from '$lib/tauri';
import { save } from '@tauri-apps/plugin-dialog';

export function timestamps(post: ExplorerMemory, showWeekday = false) {
  const zone = post.timezoneOverride || post.timezone || getSystemTimezone();
  const taken = new Date(post.takenAt);
  const posted = new Date(post.social?.postedAt || '');
  try {
    const date = new Intl.DateTimeFormat(undefined, { timeZone: zone, dateStyle: showWeekday ? 'full' : 'medium' });
    const clock = new Intl.DateTimeFormat(undefined, { timeZone: zone, timeStyle: 'medium', hourCycle: 'h23' });
    const offset = new Intl.DateTimeFormat(undefined, { timeZone: zone, timeZoneName: 'longOffset' })
      .formatToParts(taken).find(part => part.type === 'timeZoneName')?.value;
    const day = date.format(taken);
    return {
      zone, offset, day, time: clock.format(taken),
      posted: Number.isFinite(+posted) && +posted !== +taken
        ? (date.format(posted) === day ? '' : date.format(posted) + ' · ') + clock.format(posted) : '',
    };
  } catch {
    return { zone, offset: '', day: post.dateFormatted, time: post.timeFormatted, posted: '' };
  }
}

export const canShareImage = typeof navigator !== 'undefined' && !!navigator.share &&
  navigator.canShare?.({ files: [new File(['x'], 'BeReal.png', { type: 'image/png' })] });

export async function imageFile(mem: ExplorerMemory, path: string, layout: Layout) {
  const kind = mem.secondaryPath ? 'combined_pip' : 'primary_only';
  const media = exportMedia(mem, path, kind, layout);
  const { dataUrl } = await renderPhotoPreview(media.primaryPath, media.secondaryPath,
    kind, media.photoEdits, media.pipCorner, true);
  const bytes = Uint8Array.from(atob(dataUrl.split(',')[1]), c => c.charCodeAt(0));
  return new File([bytes], 'BeReal.png', { type: 'image/png' });
}

export async function performWriteToClipboard(text: string): Promise<boolean> {
  try {
    if (navigator.clipboard && window.isSecureContext) {
      await navigator.clipboard.writeText(text);
      return true;
    }
  } catch (e) {
    console.warn('Standard clipboard write failed, trying fallback:', e);
  }

  try {
    const textarea = document.createElement('textarea');
    textarea.value = text;
    textarea.style.position = 'fixed';
    textarea.style.left = '-999999px';
    textarea.style.top = '-999999px';
    document.body.appendChild(textarea);
    textarea.focus();
    textarea.select();
    const success = document.execCommand('copy');
    document.body.removeChild(textarea);
    return success;
  } catch (err) {
    console.error('Fallback clipboard copy failed:', err);
    return false;
  }
}

export async function saveMemory(memory: ExplorerMemory, exportType: ExportSinglePostOptions['exportType'], layout: Layout) {
  if (!memory.primaryPath) return;
  const prefs = get(directSavePreferences);
  const media = exportMedia(memory, memory.primaryPath, exportType, layout);
  const isVideo = isMemoryVideo(memory) || exportType === 'bts_only';
  const ext = isVideo ? 'mp4' : exportType === 'apple_live_photo_pvt' ? 'pvt' : 'jpg';
  const defaultFilename = getFormattedExportFilename(memory, exportType, ext, media.primaryPath !== memory.primaryPath);
  const filters = isVideo
    ? [{ name: 'MP4 Video', extensions: ['mp4'] }]
    : exportType === 'apple_live_photo_pvt'
      ? [{ name: 'Apple Live Photo package', extensions: ['pvt'] }]
      : [{ name: 'JPEG Image', extensions: ['jpg', 'jpeg'] }];

  const savePath = await save({
    defaultPath: await memoryExportSavePath(defaultFilename),
    filters,
  });

  if (!savePath) return;

  await saveWithFeedback({
    memoryIndex: memory.index,
    ...media,
    btsPath: memory.btsPath,
    outputPath: savePath,
    exportType,
    format: 'Jpeg',
    quality: prefs.quality,
    embedExif: prefs.embedExif,
    takenAt: memory.takenAt,
    fallbackTimezone: memory.timezoneOverride ?? memory.timezone ?? getSystemTimezone(),
    latitude: prefs.embedExif && prefs.embedGps ? memory.location?.latitude : undefined,
    longitude: prefs.embedExif && prefs.embedGps ? memory.location?.longitude : undefined,
    caption: prefs.embedExif ? memory.caption : undefined,
  });
}
