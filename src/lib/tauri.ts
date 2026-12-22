import { exportNaming } from './exportDefaults';
import { get, writable } from 'svelte/store';
import { recordActivity } from './stores';
import { invoke, convertFileSrc, Channel } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { open, save } from '@tauri-apps/plugin-dialog';
import { openPath, openUrl } from '@tauri-apps/plugin-opener';
import { getPhotoEdits, photoEditsForArchive } from './photoEdits';
import { captureTimezonesForArchive } from './memoryTimezones';
import type { PhotoEdits, PhotoInspection, PipCorner, OrientationModelStatus } from './types';
export { openPath, openUrl, convertFileSrc };
import type {
  ArchiveInfo,
  ToolkitConfig,
  RecapperConfig,
  RecapPhoto,
  RecapRenderPreview,
  RecapSourceInfo,
  ProcessingResult,
  AppSettings,
  FontInfo,
  ProgressEvent,
  LogEvent,
  OfflineGeoDbStatus,
  DownloadProgressEvent,
  AudioAnalysis, BeatPreview,
  ActivityRecord,
  DestinationStatus,
  HardwareAccelerationInfo,
  ExplorerData,
  ExportSinglePostOptions,
  BatchExportOptions,
  BatchZipExportOptions,
  BatchExportResult,
  TimezoneOption,
} from './types';

export const nativeOperations = writable(0);
export const installingUpdate = writable(false);

export function isTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export async function safeInvoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauri()) {
    throw new Error(`[Tauri Mock] Command '${cmd}' called outside Tauri runtime.`);
  }
  if (cmd === 'install_update' || cmd === 'discard_update' || cmd === 'download_update' || cmd === 'check_for_updates') {
    return invoke<T>(cmd, args);
  }
  // Lock both sides of the restart boundary, including imports and indexing
  // that have no entry in the processing queue.
  if (get(installingUpdate)) throw new Error('Studio is restarting for an update.');
  nativeOperations.update(n => n + 1);
  try {
    return await invoke<T>(cmd, args);
  } finally {
    nativeOperations.update(n => n - 1);
  }
}

// Archive & Scanning
export async function scanArchive(path: string, includePreview = false): Promise<ArchiveInfo> {
  const info = await safeInvoke<ArchiveInfo>('scan_archive', { path, includePreview });
  const warnings = [...info.validationErrors, ...info.warnings];
  recordActivity({
    type: 'archive',
    title: path.split(/[\\/]/).filter(Boolean).at(-1) || path,
    inputPath: path,
    outputPath: '',
    durationSecs: 0,
    status: !info.isValid ? 'error' : warnings.length ? 'warning' : 'success',
    itemCount: 0,
    memoriesCount: info.validPostCount,
    dateRange: formatActivityDateRange(info.earliestDate, info.latestDate),
    warnings,
  });
  return info;
}

export async function extractZip(zipPath: string, destDir: string): Promise<string> {
  return await safeInvoke<string>('extract_zip', { zipPath, destDir });
}

// Memories Explorer
export interface ImportPreview {
  photo: string;
  date: string;
}

export async function loadExplorerMemories(archivePath: string, onPreview: (item: ImportPreview) => void): Promise<ExplorerData> {
  const preview = isTauri() ? new Channel<ImportPreview>(onPreview) : undefined;
  return await safeInvoke<ExplorerData>('load_explorer_memories', { archivePath, preview });
}

export async function readMediaFileDataUrl(filePath: string): Promise<string> {
  return await safeInvoke<string>('read_media_file_data_url', { filePath });
}

export async function exportSingleMemory(opts: ExportSinglePostOptions): Promise<string> {
  // A native JPEG save dialog cannot warn about an existing MOV companion.
  if (opts.exportType === 'apple_live_photo' && isTauri()) {
    const stem = opts.outputPath.replace(/\.jpe?g$/i, '');
    if ((await checkDestinationStatus(stem + '.mov')).exists) {
      let index = 1;
      while ((await checkDestinationStatus(stem + '_' + index + '.jpg')).exists ||
        (await checkDestinationStatus(stem + '_' + index + '.mov')).exists) index++;
      opts = { ...opts, outputPath: stem + '_' + index + '.jpg' };
    }
  }
  const snapshot = { ...opts, photoEdits: opts.photoEdits ?? getPhotoEdits(opts.primaryPath) };
  const outputPath = await safeInvoke<string>('export_single_memory', { opts: snapshot });
  const extension = exportExtension(outputPath);
  const details = opts.exportType === 'apple_live_photo' ? 'Apple Live Photo (JPG + MOV)'
    : opts.exportType === 'apple_live_photo_pvt' ? 'Apple Live Photo (PVT)'
    : opts.exportType === 'motion_photo' ? 'Motion Photo'
    : extension;
  recordActivity({
    type: 'memory-export',
    title: 'Memory Export',
    outputPath,
    outputKind: opts.exportType === 'apple_live_photo' ? 'live-photo-pair'
      : opts.exportType === 'apple_live_photo_pvt' ? 'folder' : 'file',
    inputPath: '',
    durationSecs: 0,
    status: 'success',
    itemCount: 1,
    dateRange: formatActivityDateRange(opts.takenAt),
    details,
  });
  return outputPath;
}

function batchExportProgress(exportId?: string, onProgress?: (completed: number | null) => void) {
  const progress = new Channel<number | null>(onProgress);
  return { exportId, progress };
}

export async function exportSelectedMemories(opts: BatchExportOptions, exportId?: string, onProgress?: (completed: number | null) => void): Promise<BatchExportResult> {
  const snapshot = { ...opts, naming: get(exportNaming), items: opts.items.map(item => ({ ...item, photoEdits: item.photoEdits ?? getPhotoEdits(item.primaryPath) })) };
  const result = await safeInvoke<BatchExportResult>('export_selected_memories', { opts: snapshot, ...batchExportProgress(exportId, onProgress) });
  const formats = new Set(result.exportedPaths.map(exportExtension).filter(Boolean));
  recordBatchExport(result, opts.outputDir, 'folder', opts.items, [...formats].join(' / '));
  return result;
}

export async function exportSelectedMemoriesZip(opts: BatchZipExportOptions, exportId?: string, onProgress?: (completed: number | null) => void): Promise<BatchExportResult> {
  const snapshot = { ...opts, naming: get(exportNaming), items: opts.items.map(item => ({ ...item, photoEdits: item.photoEdits ?? getPhotoEdits(item.primaryPath) })) };
  const result = await safeInvoke<BatchExportResult>('export_selected_memories_zip', { opts: snapshot, ...batchExportProgress(exportId, onProgress) });
  recordBatchExport(result, result.exportedPaths[0] ?? opts.outputZipPath, 'file', opts.items, 'ZIP');
  return result;
}

function exportExtension(path: string) {
  return path.match(/\.([^.\\/]+)$/)?.[1]?.toUpperCase();
}

function formatActivityDateRange(start?: string, end?: string) {
  const first = start?.slice(0, 10);
  const last = end?.slice(0, 10);
  return first && last && first !== last ? `${first} – ${last}` : first || last;
}

function recordBatchExport(
  result: BatchExportResult,
  outputPath: string,
  outputKind: 'file' | 'folder',
  items: BatchExportOptions['items'],
  format: string,
) {
  const dates = items.flatMap((item) => item.takenAt ? [item.takenAt] : []).sort();
  recordActivity({
    type: 'memory-export',
    title: 'Memories Export',
    outputPath: result.successCount ? outputPath : '',
    outputKind,
    inputPath: '',
    durationSecs: 0,
    status: result.cancelled ? 'cancelled' : !result.successCount ? 'error' : result.errorCount ? 'warning' : 'success',
    itemCount: result.successCount - (result.unchanged ?? 0),
    dateRange: formatActivityDateRange(dates[0], dates.at(-1)),
    details: [format, `${result.successCount - (result.unchanged ?? 0)} saved`, result.unchanged ? `${result.unchanged} unchanged` : "", result.errorCount ? `${result.errorCount} failed` : ""].filter(Boolean).join(' · '),
  });
}

export function inspectPhotoPaths(paths: string[], includeContent = false): Promise<PhotoInspection[]> {
  return safeInvoke('inspect_photo_paths', { paths, includeContent });
}

export interface OrientationScanProgress {
  phase: 'waiting' | 'metadata' | 'content';
  completed: number;
  total: number;
  cached: number;
  uncachedDone: number;
  uncachedTotal: number;
  freshBatches: number;
  results: PhotoInspection[];
}
export interface OrientationScanSummary { completed: number; cached: number; stopped: boolean; elapsedMs: number }
export async function scanPhotoOrientations(paths: string[], includeContent: boolean, scanId: string, onProgress: (progress: OrientationScanProgress) => void, shouldContinue: () => boolean = () => true): Promise<OrientationScanSummary> {
  const channel = new Channel<OrientationScanProgress>();
  channel.onmessage = onProgress;
  const deadline = Date.now() + 10_000;
  let waiting = false;
  while (shouldContinue()) {
    try {
      return await safeInvoke('scan_photo_orientations', { paths, includeContent, scanId, onProgress: channel });
    } catch (error) {
      if (!String(error).includes('ORIENTATION_SCAN_BUSY:')) throw error;
      if (Date.now() >= deadline) throw new Error('The previous scan is taking longer to stop. Try scanning again shortly.');
      if (!waiting) {
        waiting = true;
        onProgress({ phase: 'waiting', completed: 0, total: paths.length, cached: 0, uncachedDone: 0, uncachedTotal: 0, freshBatches: 0, results: [] });
      }
      await new Promise(resolve => setTimeout(resolve, 125));
    }
  }
  return { completed: 0, cached: 0, stopped: true, elapsedMs: 0 };
}
export function cancelOrientationScan(scanId?: string): Promise<void> {
  return safeInvoke('cancel_orientation_scan', { scanId: scanId ?? null });
}

export function getOrientationModelStatus(): Promise<OrientationModelStatus> {
  return safeInvoke('orientation_model_status');
}

export async function transfer<T>(cmd: string, args: Record<string, unknown>, signal: AbortSignal): Promise<T> {
  signal.throwIfAborted();
  const transferId = crypto.randomUUID();
  const cancel = () => void safeInvoke('cancel_transfer', { id: transferId }).catch(() => {});
  signal.addEventListener('abort', cancel, { once: true });
  try {
    const result = await safeInvoke<T>(cmd, { ...args, transferId });
    signal.throwIfAborted();
    return result;
  } finally {
    signal.removeEventListener('abort', cancel);
  }
}

export function downloadOrientationModel(signal: AbortSignal, force = false): Promise<OrientationModelStatus> {
  return transfer('download_orientation_model', { force }, signal);
}

export function onOrientationModelProgress(callback: (progress: { downloaded: number; total: number }) => void): Promise<UnlistenFn> {
  return listen('orientation-model-progress', event => callback(event.payload as { downloaded: number; total: number }));
}

export function renderPhotoPreview(primaryPath: string, secondaryPath: string | undefined, kind: string, edits: PhotoEdits, corner: PipCorner = 'top-left', fullResolution = false): Promise<{ dataUrl: string; width: number; height: number }> {
  return safeInvoke('render_photo_preview', { primaryPath, secondaryPath, kind, edits, corner, fullResolution });
}

export async function listCommonTimezones(): Promise<TimezoneOption[]> {
  return await safeInvoke<TimezoneOption[]>('list_common_timezones');
}

// Processing
export async function startToolkit(config: ToolkitConfig, jobId?: string): Promise<ProcessingResult> {
  return await safeInvoke<ProcessingResult>('start_toolkit', {
    config: {
      ...config, naming: get(exportNaming),
      photoEdits: photoEditsForArchive(config.inputPath),
      captureTimezones: captureTimezonesForArchive(config.inputPath),
    },
    jobId,
  });
}

export async function cancelToolkit(): Promise<void> {
  return await safeInvoke<void>('cancel_toolkit');
}

export async function startRecapper(config: RecapperConfig, jobId?: string, photos?: RecapPhoto[], automaticName = false): Promise<ProcessingResult> {
  return await safeInvoke<ProcessingResult>('start_recapper', { config, jobId, photos, automaticName });
}

export function scanRecapFolder(path: string): Promise<RecapSourceInfo> {
  return safeInvoke('scan_recap_folder', { path });
}

export function scanRecapSelection(photos: RecapPhoto[]): Promise<RecapSourceInfo> {
  return safeInvoke('scan_recap_selection', { photos });
}

export async function cancelRecapper(): Promise<void> {
  return await safeInvoke<void>('cancel_recapper');
}

export function renderRecapOverlays(
  config: RecapperConfig,
  sampleTimestamp: string,
  location: string,
): Promise<{ image: string; caption: string; usedFallbackFont: boolean }> {
  return safeInvoke('render_recap_overlays', { config, sampleTimestamp, location });
}

export async function cancelJob(jobId: string, deleteFiles: boolean): Promise<boolean> {
  return await safeInvoke<boolean>('cancel_job', { jobId, deleteFiles });
}

export async function listInterruptedJobs(): Promise<{ id: string; feature: string; destination: string; input: string; staging: string }[]> {
  if (!isTauri()) return [];
  return invoke('list_interrupted_jobs');
}

export async function listActiveJobs(): Promise<string[]> {
  return await safeInvoke<string[]>('list_active_jobs');
}

// Settings
export async function loadSettings(): Promise<AppSettings> {
  return await safeInvoke<AppSettings>('load_settings');
}

export async function saveSettings(settings: AppSettings): Promise<void> {
  return await safeInvoke<void>('save_settings', { settings });
}

export async function resetSettings(): Promise<AppSettings> {
  return await safeInvoke<AppSettings>('reset_settings');
}

export async function loadActivityHistory(): Promise<ActivityRecord[]> {
  try {
    return await safeInvoke<ActivityRecord[]>('load_activity_history');
  } catch {
    return [];
  }
}

export async function saveActivityHistory(history: ActivityRecord[]): Promise<void> {
  try {
    await safeInvoke<void>('save_activity_history', { history });
  } catch (e) {
    console.warn('Failed to save activity history to native store:', e);
  }
}

export async function clearNativeActivityHistory(): Promise<void> {
  try {
    await safeInvoke<void>('clear_activity_history');
  } catch (e) {
    console.warn('Failed to clear native activity history:', e);
  }
}

import { ffmpegInfo } from './stores';

// System
export async function checkFfmpeg(): Promise<string> {
  return await safeInvoke<string>('check_ffmpeg');
}

export async function checkExiftool(): Promise<string> {
  return await safeInvoke<string>('check_exiftool');
}

export async function detectFfmpeg(): Promise<string | null> {
  ffmpegInfo.update((s) => ({ ...s, checking: true }));
  try {
    const p = await checkFfmpeg();
    ffmpegInfo.set({ path: p || null, checking: false, checked: true });
    return p || null;
  } catch {
    ffmpegInfo.set({ path: null, checking: false, checked: true });
    return null;
  }
}

export async function listSystemFonts(): Promise<FontInfo[]> {
  return await safeInvoke<FontInfo[]>('list_system_fonts');
}

export async function checkDestinationStatus(path: string): Promise<DestinationStatus> {
  return await safeInvoke<DestinationStatus>('check_destination_status', { path });
}

// Debug logs
export async function exportDebugLog(outputPath: string): Promise<string> {
  return await safeInvoke<string>('export_debug_log', { outputPath });
}

export async function getDebugLogs(): Promise<LogEvent[]> {
  return await safeInvoke<LogEvent[]>('get_debug_logs');
}

export async function clearDebugLogs(): Promise<void> {
  return await safeInvoke<void>('clear_debug_logs');
}

export async function checkHardwareAcceleration(): Promise<HardwareAccelerationInfo> {
  return await safeInvoke<HardwareAccelerationInfo>('check_hardware_acceleration');
}

// File / Folder Pickers
export async function pickFolder(title?: string, defaultPath?: string): Promise<string | null> {
  if (!isTauri()) return null;
  const selected = await open({
    directory: true,
    multiple: false,
    title: title || 'Select Folder',
    defaultPath,
  });
  return typeof selected === 'string' ? selected : null;
}

export async function pickFile(
  title: string,
  extensions: string[]
): Promise<string | null> {
  if (!isTauri()) return null;
  const selected = await open({
    directory: false,
    multiple: false,
    title,
    filters: [{ name: 'Allowed Files', extensions }],
  });
  return typeof selected === 'string' ? selected : null;
}

export async function saveFilePicker(
  title: string,
  defaultPath?: string,
  extensions: string[] = ['json']
): Promise<string | null> {
  if (!isTauri()) return null;
  const selected = await save({
    title,
    defaultPath,
    filters: [{ name: 'Allowed Files', extensions }],
  });
  return typeof selected === 'string' ? selected : null;
}

export async function showInFolder(path: string): Promise<void> {
  if (!isTauri()) return;
  await safeInvoke('show_in_folder', { path });
}

export async function openFile(path: string): Promise<void> {
  if (!isTauri()) return;
  try {
    await safeInvoke('open_file', { path });
  } catch (e) {
    console.warn('Native open_file fallback to openPath:', e);
    await openPath(path);
  }
}

export async function revealInFolder(path: string): Promise<void> {
  await showInFolder(path);
}

// Geocoding Database
export async function checkOfflineGeoDb(): Promise<OfflineGeoDbStatus> {
  return await safeInvoke<OfflineGeoDbStatus>('check_offline_geodb');
}

export async function downloadOfflineGeoDb(signal: AbortSignal): Promise<void> {
  return await transfer<void>('download_offline_geodb', {}, signal);
}

export async function deleteOfflineGeoDb(): Promise<OfflineGeoDbStatus> {
  return await safeInvoke<OfflineGeoDbStatus>('delete_offline_geodb');
}

export async function analyzeAudio(path: string, buckets: number = 120, beatSync = false, onProgress?: (value: number) => void): Promise<AudioAnalysis> {
  return await safeInvoke<AudioAnalysis>('analyze_audio', { path, buckets, beatSync, progress: new Channel<number>(onProgress) });
}

export function suggestRecapPhotos(photos: RecapPhoto[], config: RecapperConfig, limit: number) {
  return safeInvoke<[RecapPhoto[], number[]]>('suggest_recap_photos', {
    photos: photos.length ? photos : undefined, folder: config.inputFolder,
    start: config.dateRangeStart, end: config.dateRangeEnd, limit,
  });
}

export function previewBeatPlan(analysis: AudioAnalysis, total: number, count: number, start: number, end: number, limits: { fps: number; min: number; max: number }) {
  return safeInvoke<BeatPreview>('preview_beat_plan', {
    analysis: { ...analysis, waveform: [] }, total, count, start, end, limits,
  });
}

// Generic Typed Event Subscription Wrapper
export async function subscribeToEvent<T>(
  event: string,
  cb: (payload: T) => void
): Promise<UnlistenFn> {
  if (!isTauri()) {
    return () => {};
  }
  return await listen<T>(event, (e) => cb(e.payload));
}

// Event Subscriptions
export async function onToolkitProgress(
  cb: (event: ProgressEvent) => void
): Promise<UnlistenFn> {
  return await subscribeToEvent<ProgressEvent>('toolkit-progress', cb);
}

export async function onToolkitLog(
  cb: (event: LogEvent) => void
): Promise<UnlistenFn> {
  return await subscribeToEvent<LogEvent>('toolkit-log', cb);
}

export async function onRecapperProgress(
  cb: (event: ProgressEvent) => void
): Promise<UnlistenFn> {
  return await subscribeToEvent<ProgressEvent>('recapper-progress', cb);
}

export async function onRecapperLog(
  cb: (event: LogEvent) => void
): Promise<UnlistenFn> {
  return await subscribeToEvent<LogEvent>('recapper-log', cb);
}

export async function onJobProgress(
  jobId: string,
  cb: (event: ProgressEvent) => void
): Promise<UnlistenFn> {
  return await subscribeToEvent<ProgressEvent>(`job-progress-${jobId}`, cb);
}

export function onJobPreview(jobId: string, cb: (preview: RecapRenderPreview) => void): Promise<UnlistenFn> {
  return subscribeToEvent<RecapRenderPreview>(`job-preview-${jobId}`, cb);
}

export async function onJobLog(
  jobId: string,
  cb: (event: LogEvent) => void
): Promise<UnlistenFn> {
  return await subscribeToEvent<LogEvent>(`job-log-${jobId}`, cb);
}

export async function onDownloadProgress(
  cb: (event: DownloadProgressEvent) => void
): Promise<UnlistenFn> {
  return await subscribeToEvent<DownloadProgressEvent>('download-progress', cb);
}
