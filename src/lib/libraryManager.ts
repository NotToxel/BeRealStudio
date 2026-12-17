import { writable, get } from 'svelte/store';
import { Channel } from '@tauri-apps/api/core';
import { safeInvoke, isTauri } from './tauri';
import { experimentalMorpheImport, imagePanel, type Report } from './morphe';
import { explorerData, loadMemories, memoriesLoadError } from './memoriesStore';
import { lastScannedArchivePath, currentView, recordActivity } from './stores';

export type SavedLibrary = { path: string; original?: string; folder: string; total: number; modified: number };
export const libraries = writable<SavedLibrary[]>([]);
export const importPanel = writable(false);
export const stage = writable('');
export const progress = writable({ current: 0, total: 0 });
export const report = writable<Report | undefined>();
export const importError = writable('');
export const finished = writable('');
let args: Record<string, unknown> = {};
experimentalMorpheImport.subscribe((enabled) => {
  if (enabled) return;
  libraries.set([]);
  importPanel.set(false);
  report.set(undefined);
  importError.set('');
  finished.set('');
  args = {};
});
function normal(path: string) {
  const clean = path.replace(/[\\/]+$/, '').replaceAll('\\', '/');
  return /^[a-z]:\//i.test(clean) || clean.startsWith('//') ? clean.toLowerCase() : clean;
}
export function resolveLibrary(path: string, list: SavedLibrary[]) {
  const same = (other?: string) => !!other && normal(other) === normal(path);
  return list.find((l) => same(l.path) || same(l.original)) || list.find((l) => !l.original && same(l.folder));
}
export async function refreshLibraries() {
  const list =
    get(experimentalMorpheImport) && isTauri() ? await safeInvoke<SavedLibrary[]>('list_morphe_libraries') : [];
  libraries.set(get(experimentalMorpheImport) ? list || [] : []);
  return get(libraries);
}
function run(token?: string) {
  progress.set({ current: 0, total: 0 });
  const channel = new Channel<{ current: number; total: number }>();
  channel.onmessage = (value) => progress.set(value);
  return safeInvoke<Report>('import_morphe', { ...args, token, progress: channel });
}
export function dismissImport() {
  importPanel.set(false);
  if (!get(stage)) {
    finished.set('');
    report.set(undefined);
    importError.set('');
    args = {};
  }
}
export async function inspectLibrary(merge: boolean, folder: string) {
  if (get(stage) || get(report) || get(finished)) {
    importPanel.set(true);
    return;
  }
  const data = get(explorerData),
    lib = data?.enhanced;
  // The last scan may point at the original ZIP or an unrelated archive.
  // Only reuse an index from Studio's library list for this exact source pair.
  const previous = merge && lib && get(libraries).find(entry =>
    normal(entry.folder) === normal(lib.folder) &&
    normal(entry.original || '') === normal(lib.original || '')
  );
  args = {
    folder,
    base: merge ? (lib ? lib.base : data?.mediaBasePath) : null,
    original: merge ? (lib ? lib.original : get(lastScannedArchivePath)) : null,
    previous: previous ? previous.path : null,
  };
  await previewLibrary(merge);
}
export async function retryImport() {
  if (get(stage)) return;
  if (get(finished)) return applyLibrary();
  // Obtain a fresh preview token if files changed while applying a report.
  report.set(undefined);
  await previewLibrary(!!(args.previous || args.base || args.original));
}
async function previewLibrary(merge: boolean) {
  const data = get(explorerData);
  importPanel.set(true);
  importError.set('');
  stage.set('Matching metadata to memories');
  try {
    const result = await run();
    if (!get(experimentalMorpheImport)) return;
    // An unchanged on-disk index can still differ from the archive currently on screen.
    if (result.unchanged && result.path && merge && get(explorerData) === data) {
      if (!(await loadMemories(result.path))) throw Error(get(memoriesLoadError) || 'Could not reload linked library.');
    }
    report.set(result);
  } catch (e) {
    if (get(experimentalMorpheImport)) importError.set(String(e));
  } finally {
    stage.set('');
  }
}
export async function applyLibrary() {
  if (get(stage)) return;
  importError.set('');
  try {
    if (!get(finished)) {
      const preview = get(report);
      if (!preview) return;
      stage.set('Verifying files and saving the library');
      const started = performance.now();
      const entry = {
        type: 'morphe' as const,
        title: args.previous ? 'Morphe backup refresh' : args.original ? 'Morphe backup linked to GDPR archive' : 'Morphe backup import',
        inputPath: String(args.folder),
        outputPath: '',
        itemCount: 0,
      };
      let result: Report;
      try {
        result = await run(preview.token);
      } catch (error) {
        recordActivity({ ...entry, status: 'error', details: String(error), durationSecs: (performance.now() - started) / 1000 });
        throw error;
      }
      const warnings = [...result.issues];
      if (result.missing) warnings.push(result.missing + ' missing camera pairs');
      recordActivity({
        ...entry,
        durationSecs: (performance.now() - started) / 1000,
        status: warnings.length ? 'warning' : 'success',
        memoriesCount: result.total,
        details: [result.matched + ' matched', result.added + ' Morphe only', result.retained + ' GDPR only',
          result.comments + ' comments', result.reactions + ' RealMojis'].join(' · '),
        warnings,
      });
      if (!get(experimentalMorpheImport)) return;
      finished.set(result.path);
      report.set(undefined);
      await refreshLibraries();
      if (!get(importPanel) && get(lastScannedArchivePath) !== args.previous &&
          get(lastScannedArchivePath) !== args.original) return;
    }
    stage.set('Opening memories');
    progress.set({ current: 0, total: 0 });
    const ok = await loadMemories(get(finished));
    if (!ok) throw Error(get(memoriesLoadError) || 'Could not open the saved library.');
    finished.set('');
    if (get(importPanel) && get(experimentalMorpheImport)) {
      currentView.set('memories');
      importPanel.set(false);
      imagePanel.set(true);
    }
  } catch (e) {
    if (get(experimentalMorpheImport)) importError.set(String(e));
  } finally {
    stage.set('');
  }
}
