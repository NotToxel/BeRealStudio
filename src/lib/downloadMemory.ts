import { getSystemTimezone } from './timezones';
import { DEFAULT_IMAGE_QUALITY } from './exportDefaults';
import { get } from 'svelte/store';
import { save } from '@tauri-apps/plugin-dialog';
import { notifyMemory } from './memoryNotice';
import { exportSingleMemory } from './tauri';
import type { ExplorerMemory, ExportSinglePostOptions } from './types';
import { getPhotoEdits } from './photoEdits';
import { exportLayout, type Layout } from './viewerLayout';
import {
  globalPerspective,
  openExportModal,
  photoExportPreferences,
  videoExportPreferences,
  isMemoryVideo,
  getFormattedExportFilename,
  memoryExportSavePath,
} from './memoriesStore';

// Snapshot both camera paths and their rotations before opening a native save dialog.
// Explicit single-camera saves and motion formats retain their source identities.
export function exportMedia(mem: ExplorerMemory, primaryPath: string, type: ExportSinglePostOptions['exportType'],
  layout: Layout = exportLayout(primaryPath) ?? {}) {
  const video = isMemoryVideo(mem);
  const prefs = video ? get(videoExportPreferences) : get(photoExportPreferences);
  const edits = getPhotoEdits(primaryPath);
  const pipCorner = layout.corner ?? edits.pipCorner ?? prefs.pipCorner ?? 'top-left';
  const reversed = !video && !!mem.secondaryPath && (type === 'combined_pip' || type === 'combined_sidebyside')
    && (layout.swapped ?? get(globalPerspective) === 'secondary');
  return {
    primaryPath: reversed ? mem.secondaryPath! : primaryPath,
    secondaryPath: reversed ? primaryPath : mem.secondaryPath,
    pipCorner,
    photoEdits: {
      ...edits, pipCorner,
      primaryFlip: reversed ? edits.secondaryFlip : edits.primaryFlip,
      secondaryFlip: reversed ? edits.primaryFlip : edits.secondaryFlip,
      primaryRotation: reversed ? edits.secondaryRotation : edits.primaryRotation,
      secondaryRotation: reversed ? edits.primaryRotation : edits.secondaryRotation,
    },
  };
}

export async function saveWithFeedback(options: ExportSinglePostOptions, mode: 'save' | 'export' = 'save') {
  const dismiss = notifyMemory({ kind: 'pending', title: mode === 'save' ? 'Saving BeReal…' : 'Exporting BeReal…' });
  try {
    const path = await exportSingleMemory(options);
    notifyMemory({
      kind: 'success',
      title: mode === 'save' ? 'BeReal saved' : 'BeReal exported',
      text: path.split(/[\\/]/).pop(),
      path,
    });
  } finally {
    dismiss();
  }
}

export async function handleQuickDownload(mem: ExplorerMemory, layout: Layout = exportLayout(mem.primaryPath) ?? {}) {
  if (!mem.primaryPath) return;
  const isVideo = isMemoryVideo(mem);
  const prefs = isVideo ? get(videoExportPreferences) : get(photoExportPreferences);

  const needsPair = ['combined_pip', 'combined_sidebyside', 'secondary_only'].includes(prefs.exportType);
  const needsClip = ['motion_photo', 'apple_live_photo', 'apple_live_photo_pvt', 'bts_only'].includes(prefs.exportType);
  if (!prefs.isDefaultSet || (needsPair && !mem.secondaryPath) || (needsClip && !mem.btsPath)) {
    openExportModal(mem, layout.corner, layout.swapped);
    return;
  }

  try {
    const media = exportMedia(mem, mem.primaryPath, prefs.exportType, layout);
    const format = needsClip || !('format' in prefs) ? 'Jpeg' : prefs.format;
    const ext = prefs.exportType === 'apple_live_photo_pvt' ? 'pvt'
      : isVideo ? 'mp4' : format === 'Png' ? 'png' : format === 'WebP' ? 'webp' : 'jpg';
    const embedExif = !('embedExif' in prefs) || prefs.embedExif;
    const location = embedExif && prefs.embedGps ? mem.location : undefined;
    const defaultFilename = getFormattedExportFilename(mem, prefs.exportType, ext, media.primaryPath !== mem.primaryPath);

    const savePath = await save({
      defaultPath: await memoryExportSavePath(defaultFilename),
      filters: isVideo
        ? [{ name: 'MP4 Video', extensions: ['mp4'] }]
        : [{ name: ext === 'pvt' ? 'Apple Live Photo package' : 'Image', extensions: [ext] }],
    });

    if (!savePath) return;

    await saveWithFeedback({
      memoryIndex: mem.index,
      ...media,
      btsPath: mem.btsPath,
      outputPath: savePath,
      exportType: prefs.exportType,
      format,
      quality: ('quality' in prefs && prefs.quality) || DEFAULT_IMAGE_QUALITY,
      embedExif,
      takenAt: mem.takenAt,
      fallbackTimezone: mem.timezoneOverride ?? mem.timezone ?? getSystemTimezone(),
      latitude: location?.latitude,
      longitude: location?.longitude,
      caption: embedExif ? mem.caption : undefined,
    });
  } catch (e) {
    notifyMemory({ kind: 'error', title: 'Couldn’t save BeReal', text: String(e) });
    console.error('Quick download failed:', e);
    openExportModal(mem, layout.corner, layout.swapped);
  }
}
