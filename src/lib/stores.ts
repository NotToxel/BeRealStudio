import { recapName } from './exportDefaults';
import { getSystemTimezone } from './timezones';
import { DEFAULT_IMAGE_QUALITY } from './exportDefaults';
import { navigation } from './navigation';
import { get, writable } from 'svelte/store';
import type {
  ViewMode,
  ToolkitConfig,
  RecapperConfig,
  RecapPhoto,
  RecapRenderPreview,
  ArchiveInfo,
  ProcessingResult,
  ProgressEvent,
  LogEvent,
  AppSettings,
  ActiveJob,
  OfflineGeoDbStatus,
  DownloadProgressEvent,
  ActivityRecord,
  HardwareAccelerationInfo,
} from './types';

// Default configurations
export const defaultToolkitConfig: ToolkitConfig = {
  inputPath: '',
  outputPath: '',
  dateRangeStart: undefined,
  dateRangeEnd: undefined,
  mediaFilter: 'All',
  convertFormat: 'Jpeg',
  quality: DEFAULT_IMAGE_QUALITY,
  createCombined: true,
  combineMode: 'PictureInPicture',
  createReversed: false,
  createMotionPhotos: false,
  createLivePhotos: false,
  packageLivePhotos: false,
  embedExif: true,
  adjustTimezone: true,
  fallbackTimezone: getSystemTimezone(),
  cleanupIntermediates: true,
};

export const defaultRecapperConfig: RecapperConfig = {
  inputFolder: '',
  outputPath: '',
  musicPath: '',
  dateRangeStart: undefined,
  dateRangeEnd: undefined,
  resolution: [1440, 1920],
  fps: 30,
  startPadding: 3.0,
  endPadding: 3.0,
  speedMode: 'Ramp',
  dateEnabled: true,
  dateFormat: '%d %B %Y',
  datePosition: 'BottomCenter',
  dateOffset: [0, -150],
  fontPath: '',
  fontSize: 100,
  shadowStrength: 5,
  textColor: '#ffffff',
  outlineColor: '#000000',
  outlineWidth: 4,
  locationEnabled: true,
  locationPosition: 'BelowDate',
  locationOffset: [0, 0],
  locationRules: [
    {
      comment: 'Default fallback',
      condition: 'Default',
      format: '{city}, {country}',
    },
  ],
  geocodingMode: 'Offline',
  minPhotoSecs: 0,
  maxPhotoSecs: 0,
  minDurationSecs: 0,
  maxDurationSecs: 0,
};

// Navigation & Active Mode
export const currentView = navigation.store<ViewMode>('view', 'home');
export const activeFeature = writable<'toolkit' | 'recapper'>('toolkit');
export const unreadActivityCount = writable<number>(0);

currentView.subscribe((view) => {
  if (view === 'activity') {
    unreadActivityCount.set(0);
  }
});

// Config Stores
export const toolkitConfig = writable<ToolkitConfig>({ ...defaultToolkitConfig });
export const recapPhotos = writable<RecapPhoto[]>([]);
export const recapSwapCameras = writable(false);
export const recapFolderRefresh = writable(0);
export const recapperConfig = writable<RecapperConfig>({ ...defaultRecapperConfig });

// A restored setting must never opt a new session into model inference.
export function restoredRecapMode(mode?: RecapperConfig['speedMode']) {
  return !mode || mode === 'Beat' ? defaultRecapperConfig.speedMode : mode;
}

export function startNewRecap() {
  recapperConfig.update(config => ({ ...config, speedMode: defaultRecapperConfig.speedMode }));
}

export function getPreferredRecapInputFolder(toolkitOutputPath: string, createCombined = true, createReversed = false): string {
  if (!toolkitOutputPath) return '';
  const sep = toolkitOutputPath.includes('\\') ? '\\' : '/';
  const clean = toolkitOutputPath.replace(/\\/g, '/').replace(/\/+$/, '');
  if (clean.endsWith('/combined') || clean.endsWith('/singles') || clean.endsWith('/combined_reversed')) {
    return toolkitOutputPath;
  }
  const sub = createCombined ? 'combined' : createReversed ? 'combined_reversed' : 'singles';
  return `${toolkitOutputPath.replace(/[\\/]+$/, '')}${sep}${sub}`;
}

export function getSensibleRecapOutputPath(inputFolder: string): string {
  if (!inputFolder) return '';
  const sep = inputFolder.includes('\\') ? '\\' : '/';
  const clean = inputFolder.replace(/\\/g, '/').replace(/\/+$/, '');
  const lastSlash = clean.lastIndexOf('/');
  
  // If the input folder is inside combined/singles/etc., save recap.mp4 in the parent folder
  if (clean.endsWith('/combined') || clean.endsWith('/singles') || clean.endsWith('/combined_reversed')) {
    const parent = lastSlash !== -1 ? inputFolder.slice(0, lastSlash) : inputFolder;
    return `${parent}${sep}${recapName()}`;
  }
  return `${inputFolder.replace(/[\\/]+$/, '')}${sep}${recapName()}`;
}

// Automatically link toolkit output to recapper input if recapper input is empty
toolkitConfig.subscribe((tk) => {
  if (tk.outputPath) {
    recapperConfig.update((rc) => {
      let updated = false;
      let newRc = { ...rc };
      if (!rc.inputFolder) {
        newRc.inputFolder = getPreferredRecapInputFolder(tk.outputPath, tk.createCombined, tk.createReversed);
        updated = true;
      }
      if (!rc.outputPath && newRc.inputFolder) {
        newRc.outputPath = getSensibleRecapOutputPath(newRc.inputFolder);
        updated = true;
      }
      return updated ? newRc : rc;
    });
  }
});

// Scan Metadata
export const currentArchive = writable<ArchiveInfo | null>(null);
export const archiveMetadata = currentArchive;
export const isScanning = writable<boolean>(false);

// Archive scan persistence
const initialSavedArchivePath = typeof window !== 'undefined' ? localStorage.getItem('bereal_last_archive_path') || '' : '';
export const lastScannedArchivePath = writable<string>(initialSavedArchivePath);

if (typeof window !== 'undefined') {
  lastScannedArchivePath.subscribe((val) => {
    if (val) {
      localStorage.setItem('bereal_last_archive_path', val);
    } else {
      localStorage.removeItem('bereal_last_archive_path');
    }
  });
}

// Processing & Progress (Active Primary Single View)
export const isProcessing = writable<boolean>(false);
export const progressState = writable<ProgressEvent>({
  stage: 'Scanning',
  current: 0,
  total: 0,
  percentage: 0,
  currentFile: undefined,
});
export const liveLogs = writable<LogEvent[]>([]);
export const completion = writable<{
  type: ActiveJob['type'];
  result: ProcessingResult;
  logs: LogEvent[];
  createCombined?: boolean;
  recapPreview?: RecapRenderPreview;
} | null>(null);
export const recapRenderPreviews = writable<Record<string, RecapRenderPreview>>({});
export const cancellingJobs = writable<ReadonlySet<string>>(new Set());

export function clearCancellationRequest(jobId: string) {
  cancellingJobs.update(jobs => new Set([...jobs].filter(id => id !== jobId)));
}
export const toolkitResult = writable<ProcessingResult | null>(null);
export const recapperResult = writable<ProcessingResult | null>(null);

// ─── Parallel Multi-Job Active Queue ─────────────────────────────────────────
export const activeJobs = writable<ActiveJob[]>([]);

export function disambiguateOutputPath(basePath: string, activeJobsList: ActiveJob[]): string {
  if (!basePath) return basePath;
  const runningPaths = new Set(
    activeJobsList
      .filter((j) => j.status === 'running')
      .map((j) => j.outputPath.replace(/\\/g, '/'))
  );
  let candidate = basePath;
  let counter = 1;
  while (runningPaths.has(candidate.replace(/\\/g, '/'))) {
    candidate = `${basePath}_${counter}`;
    counter++;
  }
  return candidate;
}

export function createActiveJob(
  params: {
    type: 'toolkit' | 'recapper';
    title: string;
    inputPath: string;
    outputPath: string;
    memoriesCount?: number;
    dateRange?: string;
  }
): ActiveJob {
  const newJob: ActiveJob = {
    id: `job_${Date.now()}_${Math.random().toString(36).slice(2, 7)}`,
    type: params.type,
    title: params.title,
    inputPath: params.inputPath,
    outputPath: params.outputPath,
    memoriesCount: params.memoriesCount,
    dateRange: params.dateRange,
    startTime: Date.now(),
    stage: 'Starting',
    current: 0,
    total: params.memoriesCount || 0,
    percentage: 0,
    status: 'running',
    logs: [],
  };

  activeJobs.update((list) => [newJob, ...list]);
  unreadActivityCount.update((n) => n + 1);
  return newJob;
}

export function updateActiveJobProgress(jobId: string, event: ProgressEvent) {
  activeJobs.update((list) =>
    list.map((j) => {
      if (j.id !== jobId) return j;
      return {
        ...j,
        stage: event.stage,
        current: event.current,
        total: event.total,
        percentage: event.percentage,
        currentFile: event.currentFile ?? j.currentFile,
      };
    })
  );
}

export function appendActiveJobLog(jobId: string, event: LogEvent) {
  activeJobs.update((list) =>
    list.map((j) => {
      if (j.id !== jobId) return j;
      return {
        ...j,
        logs: [...j.logs.slice(-200), event],
      };
    })
  );
}

export function completeActiveJob(jobId: string, result: ProcessingResult) {
  activeJobs.update((list) =>
    list.map((j) => {
      if (j.id !== jobId) return j;
      return {
        ...j,
        status: 'completed',
        outputPath: result.outputPath,
        percentage: 100,
        stage: 'Complete',
        result,
      };
    })
  );
}

export function cancelActiveJobById(jobId: string) {
  activeJobs.update((list) =>
    list.map((j) => {
      if (j.id !== jobId) return j;
      return {
        ...j,
        status: 'cancelled',
      };
    })
  );
}

export function errorActiveJob(jobId: string, errorMsg: string) {
  activeJobs.update((list) =>
    list.map((j) => {
      if (j.id !== jobId) return j;
      return {
        ...j,
        status: 'error',
        errorMessage: errorMsg,
      };
    })
  );
}

export function removeActiveJob(jobId: string) {
  activeJobs.update((list) => list.filter((j) => j.id !== jobId));
}

// ─── Offline Geocoding Database Stores ───────────────────────────────────────
export const offlineGeoDbStatus = writable<OfflineGeoDbStatus | null>(null);
export const isDownloadingGeoDb = writable<boolean>(false);
export const downloadGeoDbProgress = writable<DownloadProgressEvent | null>(null);

// Error Modal
export interface ModalError {
  title: string;
  message: string;
  details?: string;
}
export const activeError = navigation.store<ModalError | null>('error', null, true);

// FFmpeg Detection Store
export const ffmpegInfo = writable<{ path: string | null; checking: boolean; checked: boolean }>({
  path: null,
  checking: false,
  checked: false,
});

// Activity History Store
function loadStoredActivity(): ActivityRecord[] {
  if (typeof window === 'undefined') return [];
  try {
    const raw = localStorage.getItem('bereal_studio_activity_history');
    return raw ? JSON.parse(raw) : [];
  } catch {
    return [];
  }
}

export const activityHistory = writable<ActivityRecord[]>(loadStoredActivity());

// Dynamic saver to avoid circular dependency
let saveActivityNative: ((hist: ActivityRecord[]) => Promise<void>) | null = null;
let clearActivityNative: (() => Promise<void>) | null = null;

export function registerNativeActivitySync(
  saver: (hist: ActivityRecord[]) => Promise<void>,
  clearer: () => Promise<void>
) {
  saveActivityNative = saver;
  clearActivityNative = clearer;
}

if (typeof window !== 'undefined') {
  activityHistory.subscribe((list) => {
    try {
      localStorage.setItem('bereal_studio_activity_history', JSON.stringify(list));
    } catch {
      // Ignore storage quota errors
    }
    if (saveActivityNative) {
      saveActivityNative(list).catch(() => {});
    }
  });
}

export function recordActivity(entry: Omit<ActivityRecord, 'id' | 'timestamp'>, id?: string) {
  if (entry.status === 'cancelled' && entry.type === 'archive' && !entry.itemCount && !entry.memoriesCount) {
    return;
  }
  if (entry.type === 'archive') {
    const path = entry.inputPath.replace(/[\\/]+$/, '');
    const existing = get(activityHistory).find(
      (item) => item.type === 'archive' && item.inputPath.replace(/[\\/]+$/, '') === path,
    );
    if (existing) {
      if (existing.status !== entry.status || existing.memoriesCount !== entry.memoriesCount
        || existing.dateRange !== entry.dateRange || JSON.stringify(existing.warnings) !== JSON.stringify(entry.warnings)) {
        activityHistory.update((list) => list.map((item) => item.id === existing.id ? { ...item, ...entry } : item));
      }
      return;
    }
  }
  const newRecord: ActivityRecord = {
    ...entry,
    id: id ?? `act_${Date.now()}_${Math.random().toString(36).slice(2, 7)}`,
    timestamp: new Date().toISOString(),
  };
  activityHistory.update((list) => [newRecord, ...list.slice(0, 49)]);
  unreadActivityCount.update((n) => n + 1);
}

export function clearActivityHistory() {
  activityHistory.set([]);
  if (clearActivityNative) {
    clearActivityNative().catch(() => {});
  }
}

export function deleteActivityRecord(id: string) {
  activityHistory.update((list) => list.filter((item) => item.id !== id));
}

// ─── Hardware Acceleration & System Tool Stores ──────────────────────────────
export const hwInfoStore = writable<HardwareAccelerationInfo | null>(null);
export const exiftoolStore = writable<{ path: string | null; checked: boolean }>({ path: null, checked: false });

export const processingSettingsSaveStatus = writable<'idle' | 'saving' | 'saved' | 'cached' | 'error'>('idle');
