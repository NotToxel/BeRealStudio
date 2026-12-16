import { DEFAULT_IMAGE_QUALITY } from './exportDefaults';
import { get } from 'svelte/store';
import { save } from '@tauri-apps/plugin-dialog';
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

export async function handleQuickDownload(mem: ExplorerMemory, layout: Layout = exportLayout(mem.primaryPath) ?? {}) {
  if (!mem.primaryPath) return;
  const isVideo = isMemoryVideo(mem);
  const prefs = isVideo ? get(videoExportPreferences) : get(photoExportPreferences);

  if (!prefs.isDefaultSet) {
    openExportModal(mem, layout.corner, layout.swapped);
    return;
  }

  try {
    const media = exportMedia(mem, mem.primaryPath, prefs.exportType, layout);
    const ext =
      prefs.exportType === 'apple_live_photo_pvt'
        ? 'pvt'
        : isVideo
          ? 'mp4'
          : (prefs as any).format?.toLowerCase() === 'png'
            ? 'png'
            : (prefs as any).format?.toLowerCase() === 'webp'
              ? 'webp'
              : 'jpg';
    const defaultFilename = getFormattedExportFilename(mem, prefs.exportType, ext);

    const savePath = await save({
      defaultPath: await memoryExportSavePath(defaultFilename),
      filters: isVideo
        ? [{ name: 'MP4 Video', extensions: ['mp4'] }]
        : [{ name: ext === 'pvt' ? 'Apple Live Photo package' : 'Image', extensions: [ext] }],
    });

    if (!savePath) return;

    await exportSingleMemory({
      memoryIndex: mem.index,
      ...media,
      btsPath: mem.btsPath,
      outputPath: savePath,
      exportType: prefs.exportType,
      format: isVideo ? 'Jpeg' : (prefs as any).format || 'Jpeg',
      quality: ('quality' in prefs && prefs.quality) || DEFAULT_IMAGE_QUALITY,
      embedExif: isVideo ? true : ((prefs as any).embedExif ?? true),
      takenAt: mem.takenAt,
      fallbackTimezone: mem.timezoneOverride,
      latitude: prefs.embedGps && mem.location ? mem.location.latitude : undefined,
      longitude: prefs.embedGps && mem.location ? mem.location.longitude : undefined,
      caption: mem.caption,
    });
  } catch (e) {
    console.error('Quick download failed:', e);
    openExportModal(mem, layout.corner, layout.swapped);
  }
}
