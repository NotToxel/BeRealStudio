export type ViewMode =
  | 'home'
  | 'toolkit-config'
  | 'recapper-config'
  | 'memories'
  | 'processing'
  | 'complete'
  | 'activity'
  | 'settings'
  | 'about';

export interface ActivityRecord {
  id: string;
  type: 'toolkit' | 'recapper' | 'archive' | 'morphe' | 'memory-export';
  title: string;
  timestamp: string;
  outputPath: string;
  outputKind?: 'file' | 'folder' | 'live-photo-pair';
  inputPath: string;
  durationSecs: number;
  status: 'success' | 'warning' | 'error' | 'cancelled';
  itemCount: number;
  memoriesCount?: number;
  dateRange?: string;
  captureRange?: CaptureDateRange;
  recap?: { soundtrack: string; videoDurationSecs?: number; resolution: [number, number]; fps: number };
  photoExport?: { photosExported?: number; settings: PhotoExportSettings };
  details?: string;
  warnings?: string[];
  recoveryPath?: string;
}

export interface CaptureDateRange {
  start: string;
  end: string;
}

export type MediaFilter = 'All' | 'PhotosOnly' | 'VideosOnly';
export type OutputFormat = 'Jpeg' | 'WebP' | 'Png';
export type CombineMode = 'PictureInPicture' | 'SideBySide';
export type SpeedMode = 'Ramp' | 'Even' | 'Accelerate' | 'Decelerate' | 'Wave' | 'Beat';
export type GeocodingMode = 'Nominatim' | 'Offline';
export type TextPosition =
  | 'TopLeft'
  | 'TopCenter'
  | 'TopRight'
  | 'MiddleLeft'
  | 'MiddleCenter'
  | 'MiddleRight'
  | 'BottomLeft'
  | 'BottomCenter'
  | 'BottomRight'
  | 'BelowDate'
  | 'AboveDate';

export interface LocationRule {
  comment?: string;
  condition: 'Default' | Record<string, string>;
  format: string;
}

export interface ToolkitConfig {
  photoEdits?: Record<string, PhotoEdits>;
  captureTimezones?: Record<string, string>;
  inputPath: string;
  outputPath: string;
  dateRangeStart?: string;
  dateRangeEnd?: string;
  mediaFilter?: MediaFilter;
  convertFormat: OutputFormat;
  quality: number;
  createCombined: boolean;
  combineMode: CombineMode;
  createReversed: boolean;
  createMotionPhotos: boolean;
  createLivePhotos?: boolean;
  packageLivePhotos?: boolean;
  embedExif: boolean;
  adjustTimezone?: boolean;
  fallbackTimezone?: string;
  cleanupIntermediates: boolean;
}

export type PhotoExportSettings = Pick<ToolkitConfig,
  'mediaFilter' | 'convertFormat' | 'quality' | 'createCombined' | 'combineMode' | 'createReversed'
  | 'createMotionPhotos' | 'createLivePhotos' | 'packageLivePhotos' | 'embedExif' | 'adjustTimezone'
  | 'fallbackTimezone' | 'cleanupIntermediates'>;

export interface RecapPhoto {
  path: string;
  takenAt: string;
  secondaryPath?: string;
  photoEdits?: PhotoEdits;
  timezone?: string;
  metadataPath?: string;
  location?: { latitude: number; longitude: number };
}

export interface RecapSourceInfo {
  namingDates?: string[];
  dailyCounts?: Record<string, number>;
  entryCount: number;
  portraitFallbackCount: number;
  landscapeFitCount: number;
  unreadableCount: number;
  earliestDate?: string;
  latestDate?: string;
  monthlyHistogram: MonthCount[];
  preview?: {
    index: number;
    path?: string;
    capturedAt?: string;
    photoEdits: PhotoEdits;
    swapCameras: boolean;
    fitLandscape: boolean;
  };
}

export interface RecapperConfig {
  inputFolder: string;
  outputPath: string;
  musicPath: string;
  dateRangeStart?: string;
  dateRangeEnd?: string;
  resolution: [number, number];
  fps: number;
  startPadding: number;
  endPadding: number;
  speedMode: SpeedMode;
  dateEnabled: boolean;
  dateFormat: string;
  datePosition: TextPosition;
  dateOffset: [number, number];
  fontPath: string;
  fontSize: number;
  shadowStrength: number;
  textColor: string;
  outlineColor: string;
  outlineWidth: number;
  locationEnabled: boolean;
  locationPosition: TextPosition;
  locationOffset: [number, number];
  locationRules: LocationRule[];
  geocodingMode: GeocodingMode;
  minPhotoSecs: number;
  maxPhotoSecs: number;
  minDurationSecs: number;
  maxDurationSecs: number;
}

export interface MonthCount {
  month: string; // "YYYY-MM"
  count: number;
}

export interface MissingFileInfo {
  path: string;
  date?: string;
  timestamp?: string;
  cameraType?: string; // 'primary' | 'secondary' | 'bts'
}

export interface RetakeStats {
  min: number;
  max: number;
  avg: number;
}

export interface ArchivePhotoPreview {
  primary: string;
  secondary?: string;
  combinedPip?: string;
  reversedPip?: string;
  combinedSideBySide?: string;
  reversedSideBySide?: string;
}

export interface ArchiveInfo {
  isValid: boolean;
  archiveType: 'Zip' | 'Directory' | 'ImageFolder';
  userName?: string;
  userFullname?: string;
  profilePictureDataUrl?: string;
  photoPreview?: ArchivePhotoPreview;
  entryCount: number;
  validPostCount: number;
  corruptedPostCount: number;
  totalMediaCount: number;
  foundMediaCount: number;
  missingMediaCount: number;
  missingFilesSample: MissingFileInfo[];
  earliestDate?: string;
  latestDate?: string;
  // Rich media breakdown
  primaryPhotoCount: number;
  secondaryPhotoCount: number;
  primaryVideoCount: number;
  secondaryVideoCount: number;
  btsCount: number;
  withLocationCount: number;
  withCaptionCount: number;
  retakeStats?: RetakeStats;
  hasPostsJson: boolean;
  hasPhotosDir: boolean;
  hasUserJson: boolean;
  hasVideos: boolean;
  hasBts: boolean;
  monthlyHistogram: MonthCount[];
  photoMonthlyHistogram: MonthCount[];
  videoMonthlyHistogram: MonthCount[];
  validationErrors: string[];
  warnings: string[];
  postsJsonPath: string;
  mediaBasePath: string;
}

export type ProcessingStage =
  | 'Starting'
  | 'Publishing'
  | 'Scanning'
  | 'Extracting'
  | 'Parsing'
  | 'Converting'
  | 'Compositing'
  | 'WritingExif'
  | 'Cleanup'
  | 'Complete'
  | 'LoadingAudio'
  | 'Geocoding'
  | 'RenderingFrames'
  | 'EncodingVideo';

export interface ProgressEvent {
  jobId?: string;
  stage: ProcessingStage;
  current: number;
  total: number;
  percentage: number;
  currentFile?: string;
}

export interface LogEvent {
  jobId?: string;
  level: 'Info' | 'Warn' | 'Error' | 'Debug';
  message: string;
  timestamp: string;
}

export interface DownloadProgressEvent {
  bytesDownloaded: number;
  totalBytes: number;
  percentage: number;
  speedMbps: number;
  status: string;
}

export interface OfflineGeoDbStatus {
  isStale: boolean;
  isInstalled: boolean;
  fileSizeBytes: number;
  cityCount: number;
  path: string;
  version: string;
}

export interface ActiveJob {
  id: string;
  type: 'toolkit' | 'recapper';
  title: string;
  inputPath: string;
  outputPath: string;
  startTime: number;
  memoriesCount?: number;
  dateRange?: string;
  stage: ProcessingStage;
  current: number;
  total: number;
  percentage: number;
  currentFile?: string;
  status: 'running' | 'completed' | 'cancelled' | 'error';
  errorMessage?: string;
  logs: LogEvent[];
  result?: ProcessingResult;
}

export interface ProcessingResult {
  outputsWritten?: number;
  unchanged?: number;
  entriesProcessed: number;
  filesConverted: number;
  combinedCreated: number;
  reversedCreated: number;
  motionPhotosCreated: number;
  livePhotosCreated?: number;
  filesSkipped: number;
  errors: string[];
  durationSecs: number;
  outputPath: string;
  captureRange?: CaptureDateRange;
  videoDurationSecs?: number;
  photosExported?: number;
}

export interface FontInfo {
  family: string;
  style: string;
  path: string;
}

export interface AppSettings {
  toolkit: ToolkitConfig;
  recapper: RecapperConfig;
  lastInputPath?: string;
  lastOutputPath?: string;
}

export interface AudioWaveformBin {
  min: number;
  max: number;
  rms: number;
}

export interface AudioAnalysis {
  title?: string | null;
  duration: number;
  sampleRate: number;
  channels: number;
  waveform: AudioWaveformBin[];
  bpm?: number | null;
  beatConfidence?: number | null;
  mainStart?: number | null;
  mainEnd?: number | null;
  beats?: number[];
  beatLevels?: number[];
  downbeats?: number[];
  beatDetector?: string | null;
}

export interface BeatPreview {
  durations: number[];
  capacity: number;
  halfCapacity: number;
  wholeCuts: number;
  halfCuts: number;
  conflict?: string | null;
  fallbackReason?: string | null;
}

export interface RecapRenderPreview {
  imageUrl: string;
  positionSecs: number;
}

export interface DestinationStatus {
  exists: boolean;
  isDirectory: boolean;
  isFile: boolean;
  fileCount: number;
}

export interface HardwareAccelerationInfo {
  gpuName: string;
  encoderName: string;
  isGpuAccelerated: boolean;
  cpuCores: number;
  parallelThreads: number;
}

// ─── Memories Explorer Types ──────────────────────────────────────────────────

export interface ExplorerMemory {
  demoTags?: string;
  social?: import('./morphe').Social;
  id: string;
  index: number;
  takenAt: string;
  filenamePrefix?: string;
  dateFormatted: string;
  dayNumber: string;
  monthKey: string; // "YYYY-MM"
  year: number;
  month: number;
  day: number;
  timeFormatted: string;
  isLate: boolean;
  lateDuration?: string;
  lateExact?: string;
  lateInSeconds?: number;
  retakeCounter: number | null;
  caption?: string;
  location?: {
    latitude: number;
    longitude: number;
  };
  locationName?: string;
  suburb?: string;
  city?: string;
  country?: string;
  primaryPath?: string;
  secondaryPath?: string;
  btsPath?: string;
  isVideo: boolean;
  timezone?: string;
  timezoneOverride?: string;
  width?: number;
  height?: number;
  rawJson?: string;
  debugInfo?: string;
}

export interface ExplorerData {
  ownComments?: { text: string; postId?: string | null; postedAt: string | null }[];
  ownRealmojis?: { postId?: string | null; createdAt: string | null; emoji: string; path: string | null }[];
  friends?: unknown[];
  demo?: boolean;
  enhanced?: import('./morphe').Library;
  memories: ExplorerMemory[];
  totalCount: number;
  uniqueYears: number[];
  uniqueMonths: string[];
  uniqueSuburbs: string[];
  uniqueCities: string[];
  uniqueCountries: string[];
  userName?: string;
  userFullname?: string;
  profilePictureDataUrl?: string;
  mediaBasePath: string;
}

export type PipCorner = 'top-left' | 'top-right' | 'bottom-left' | 'bottom-right';

export interface PhotoEdits {
  primaryFlip?: boolean;
  secondaryFlip?: boolean;
  primaryRotation: number;
  secondaryRotation: number;
  pipCorner?: PipCorner;
  frame: 'auto' | 'portrait' | 'landscape';
}

export interface PhotoInspection {
  path: string;
  width: number;
  height: number;
  exifOrientation: number;
  error?: string;
  content?: ContentOrientation;
  contentError?: string;
}

export interface ContentOrientation {
  rotation: number;
  score: number;
  confident: boolean;
  candidate: boolean;
  reason?: string;
  modelVersion: string;
}

export interface OrientationModelStatus {
  installed: boolean;
  bytes: number;
  version: string;
}

export interface ExportSinglePostOptions {
  photoEdits?: PhotoEdits;
  memoryIndex: number;
  primaryPath: string;
  secondaryPath?: string;
  btsPath?: string;
  outputPath: string;
  exportType: 'combined_pip' | 'combined_sidebyside' | 'primary_only' | 'secondary_only' | 'bts_only' | 'motion_photo' | 'apple_live_photo' | 'apple_live_photo_pvt';
  format: 'Jpeg' | 'WebP' | 'Png';
  quality: number;
  embedExif: boolean;
  takenAt?: string;
  latitude?: number;
  longitude?: number;
  caption?: string;
  fallbackTimezone?: string;
  pipCorner?: PipCorner;
}

export type TriFilter = 'all' | 'include' | 'exclude';

export interface ExplorerFilterState {
  activity?: { label: string; ids: string[] };
  searchQuery: string;
  selectedYear: number | number[] | 'all';
  selectedRetakes?: number | number[] | 'all';
  selectedHour: number | number[] | 'all';
  selectedWeekday: number | number[] | 'all';
  selectedMonth: string | string[] | 'all'; // "YYYY-MM" or "all"
  selectedCountry: string | string[] | 'all';
  selectedCity: string | string[] | 'all';
  selectedSuburb: string | string[] | 'all';
  locationFilter: TriFilter;
  btsFilter: TriFilter;
  mediaFilter: TriFilter; // 'all' = any, 'include' = videos only, 'exclude' = photos only
  captionFilter: TriFilter;
  hasLocationOnly?: boolean;
  hasBtsOnly?: boolean;
  hasCaptionOnly?: boolean;
  hasVideoOnly?: boolean;
}

export interface TimezoneOption {
  value: string;
  label: string;
}

export interface BatchExportItem {
  photoEdits?: PhotoEdits;
  id: string;
  primaryPath: string;
  secondaryPath?: string;
  btsPath?: string;
  takenAt?: string;
  latitude?: number;
  longitude?: number;
  caption?: string;
  timezoneOverride?: string;
}

export interface BatchExportOptions {
  items: BatchExportItem[];
  outputDir: string;
  exportType: 'combined_pip' | 'combined_sidebyside' | 'primary_only' | 'secondary_only' | 'bts_only' | 'motion_photo' | 'apple_live_photo' | 'apple_live_photo_pvt';
  exportTypes?: BatchExportOptions['exportType'][];
  format: 'Jpeg' | 'WebP' | 'Png';
  quality: number;
  embedExif: boolean;
  fallbackTimezone?: string;
  pipCorner?: PipCorner;
}

export interface BatchZipExportOptions {
  items: BatchExportItem[];
  outputZipPath: string;
  exportType: 'combined_pip' | 'combined_sidebyside' | 'primary_only' | 'secondary_only' | 'bts_only' | 'motion_photo' | 'apple_live_photo' | 'apple_live_photo_pvt';
  exportTypes?: BatchExportOptions['exportType'][];
  format: 'Jpeg' | 'WebP' | 'Png';
  quality: number;
  embedExif: boolean;
  fallbackTimezone?: string;
  pipCorner?: PipCorner;
}

export interface BatchExportResult {
  unchanged?: number;
  cancelled?: boolean;
  totalRequested: number;
  successCount: number;
  errorCount: number;
  exportedPaths: string[];
  errors: string[];
}

export interface MemoryHeaderSettings {
  showLocation: boolean;
  locationFormat: 'city_country' | 'suburb_city_country' | 'suburb_city' | 'city_only' | 'country_only' | 'full' | 'custom';
  customLocationText?: string;
  showTimeTag: boolean;
  timeTagFormat: 'time_only' | 'date_only' | 'late_duration' | 'datetime' | 'smart_progressive' | 'custom';
  customTimeTagText?: string;
  showLateAddition: boolean;
  showLatePillsInGrid: boolean;
  showLatePillsInCalendar: boolean;
  showInteractions: boolean;
  beRealFeedStyle: boolean;
  showFeedCommentIcon: boolean;
  showWeekdays: boolean;
  showRetakesInDetails: boolean;
  showRetakesInCalendar: boolean;
}

