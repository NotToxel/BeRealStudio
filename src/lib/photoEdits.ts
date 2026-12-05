import { navigation } from './navigation';
import { get, writable } from 'svelte/store';
import type { ExplorerMemory, PhotoEdits, PhotoInspection, PipCorner } from './types';

export const defaultPhotoEdits: PhotoEdits = { primaryRotation: 0, secondaryRotation: 0, frame: 'auto' };
export const activePhotoArchive = writable('');
export const orientationEditor = navigation.store<ExplorerMemory | null>('orientation-editor', null, false, undefined, 'orientation-photo');
export const orientationReviewOpen = navigation.store('orientation-review', false, true);
export const photoInspections = writable<Record<string, PhotoInspection>>({});
export const photoEditStorageError = writable('');
export interface SavedPhotoEdit {
  archive: string;
  primaryFile: string;
  edits: PhotoEdits;
  status: 'adjusted' | 'keep';
}
export const mediaFilename = (path = '') => path.replace(/\\/g, '/').split('/').pop() || '';
export const photoEditKey = (path: string, archive: string) => JSON.stringify([archive, mediaFilename(path)]);
const key = photoEditKey;
export const viewerInsetCorners = writable<Record<string, PipCorner>>({});
export const viewerCameraSwaps = writable<Record<string, boolean>>({});

export function rememberViewerCameraSwap(path: string, archive: string, swapped: boolean) {
  const memoryKey = photoEditKey(path, archive);
  viewerCameraSwaps.update(swaps => ({ ...swaps, [memoryKey]: swapped }));
}

export function rememberViewerInsetCorner(path: string, archive: string, corner: PipCorner) {
  const memoryKey = photoEditKey(path, archive);
  viewerInsetCorners.update(corners => corners[memoryKey] === corner ? corners : { ...corners, [memoryKey]: corner });
}

function load(): Record<string, SavedPhotoEdit> {
  if (typeof localStorage === 'undefined') return {};
  try {
    const saved = JSON.parse(localStorage.getItem('bereal_photo_edits_v1') || '{}');
    if (!saved || Array.isArray(saved) || typeof saved !== 'object') return {};
    return Object.fromEntries(Object.entries(saved).filter(([, v]: [string, any]) =>
      v && typeof v.archive === 'string' && typeof v.primaryFile === 'string' &&
      v.edits && [0, 90, 180, 270].includes(v.edits.primaryRotation) &&
      [0, 90, 180, 270].includes(v.edits.secondaryRotation) &&
      ['auto', 'portrait', 'landscape'].includes(v.edits.frame) &&
      (!v.edits.pipCorner || ['top-left', 'top-right', 'bottom-left', 'bottom-right'].includes(v.edits.pipCorner)) &&
      ['adjusted', 'keep'].includes(v.status))) as Record<string, SavedPhotoEdit>;
  } catch { return {}; }
}
export const savedPhotoEdits = writable<Record<string, SavedPhotoEdit>>(load());
if (typeof localStorage !== 'undefined') savedPhotoEdits.subscribe(value => {
  try {
    localStorage.setItem('bereal_photo_edits_v1', JSON.stringify(value));
    photoEditStorageError.set('');
  } catch { photoEditStorageError.set('Edits are available for this session, but could not be saved. Free some storage and save again before closing the app.'); }
});

export function getSavedPhotoEdit(path: string, archive = get(activePhotoArchive)) {
  return get(savedPhotoEdits)[key(path, archive)];
}
export function getPhotoEdits(path: string, archive = get(activePhotoArchive)): PhotoEdits {
  return { ...defaultPhotoEdits, ...getSavedPhotoEdit(path, archive)?.edits };
}
export function savePhotoEdit(path: string, edits: PhotoEdits, status: SavedPhotoEdit['status'] = 'adjusted', archive = get(activePhotoArchive)) {
  savedPhotoEdits.update(all => ({ ...all, [key(path, archive)]: { archive, primaryFile: mediaFilename(path), edits: { ...edits }, status } }));
}

export interface PhotoEditUndo {
  changes: Array<{ key: string; after: SavedPhotoEdit }>;
}

/** One store update (and persistence write) for the entire batch. Recheck saved
 * decisions here, so a stale suggestion list cannot overwrite a manual edit. */
export function applyBatchPhotoEdits(items: Array<{ path: string; edits: PhotoEdits }>, archive = get(activePhotoArchive)): PhotoEditUndo {
  const undo: PhotoEditUndo = { changes: [] };
  savedPhotoEdits.update(all => {
    const next = { ...all };
    for (const item of items) {
      const entryKey = key(item.path, archive);
      if (next[entryKey]) continue;
      const after: SavedPhotoEdit = { archive, primaryFile: mediaFilename(item.path), edits: { ...item.edits }, status: 'adjusted' };
      next[entryKey] = after;
      undo.changes.push({ key: entryKey, after });
    }
    return undo.changes.length ? next : all;
  });
  return undo;
}

/** Remove only records still owned by this batch. Even an identical later Save
 * is a new human decision and must survive undo, hence the identity check. */
export function undoBatchPhotoEdits(undo: PhotoEditUndo): number {
  let count = 0;
  savedPhotoEdits.update(all => {
    const next = { ...all };
    for (const change of undo.changes) {
      if (next[change.key] !== change.after) continue;
      delete next[change.key];
      count++;
    }
    return count ? next : all;
  });
  return count;
}

export function readContentDetectionPreference(): boolean {
  try { return typeof localStorage === 'undefined' || localStorage.getItem('bereal_content_orientation_enabled') !== 'false'; }
  catch { return true; }
}
export function saveContentDetectionPreference(enabled: boolean) {
  try { if (typeof localStorage !== 'undefined') localStorage.setItem('bereal_content_orientation_enabled', String(enabled)); }
  catch { /* The checkbox still works for this session if preference storage is unavailable. */ }
}
export function photoEditsForArchive(archive: string) {
  return Object.fromEntries(Object.values(get(savedPhotoEdits)).filter(v => v.archive === archive).map(v => [v.primaryFile, { ...v.edits }]));
}
export function openOrientationEditor(memory: ExplorerMemory) { orientationEditor.set(memory); orientationReviewOpen.set(true); }
