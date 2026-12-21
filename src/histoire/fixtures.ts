import { get } from 'svelte/store';
import * as app from '../lib/stores';
import * as memories from '../lib/memoriesStore';
import * as social from '../lib/morphe';
import * as updates from '../lib/updates';
import * as imports from '../lib/libraryManager';
import { orientationReviewOpen } from '../lib/photoEdits';
import { navigation } from '../lib/navigation';
import type { ArchiveInfo, ExplorerMemory, ExplorerData, ActivityRecord, ActiveJob, AudioAnalysis, ProcessingResult } from '../lib/types';

// Deliberately local and deterministic. No personal archive or remote image service.
const portrait = (sky: string, ground: string, label: string) => 'data:image/svg+xml,' + encodeURIComponent(
  `<svg xmlns="http://www.w3.org/2000/svg" width="600" height="800" viewBox="0 0 600 800"><rect width="600" height="800" fill="${sky}"/><circle cx="450" cy="180" r="76" fill="#ffe5a3"/><path d="M0 530L210 280L420 570L600 380V800H0Z" fill="${ground}"/><path d="M0 680L300 480L600 700V800H0Z" fill="#192b35"/><text x="36" y="750" fill="white" font-family="sans-serif" font-size="24">${label}</text></svg>`);
export const primary = portrait('#325e76', '#627c62', 'Studio sample · rear camera');
export const secondary = portrait('#674b73', '#bd8790', 'Studio sample · front camera');
export const sampleMemories: ExplorerMemory[] = Array.from({ length: 18 }, (_, index) => {
  const day = index + 1;
  const takenAt = `2024-08-${String(day).padStart(2, '0')}T14:30:00.000Z`;
  return {
    id: `studio-${index}`, index, takenAt, dateFormatted: `${day} August 2024`,
    dayNumber: String(day), monthKey: '2024-08', year: 2024, month: 8, day,
    timeFormatted: '15:30', isLate: index % 3 === 0, lateDuration: '12 min late',
    retakeCounter: index % 4, caption: index === 0 ? 'A long summer afternoon with friends, exploring the city and making memories together.' : `Summer memory ${day}`,
    location: { latitude: 51.5074 + (index % 5) * 0.02, longitude: -0.1278 + (index % 4) * 0.02 },
    city: 'London', country: 'United Kingdom', locationName: 'London, United Kingdom',
    primaryPath: primary, secondaryPath: secondary, isVideo: false, timezone: 'Europe/London', width: 600, height: 800,
    social: { id: `social-${index}`, postedAt: takenAt, takenAt, isMain: true, visibility: ['friends'],
      comments: [{ username: 'alex', postedAt: takenAt, text: 'What a lovely day! ☀️' }],
      realmojis: [{ username: 'sam', postedAt: takenAt, emoji: '😍', url: secondary }],
      music: index % 2 ? undefined : 'Summer days · Studio sample' },
  };
});
export const memory = sampleMemories[0];
export const library: ExplorerData = {
  memories: sampleMemories, totalCount: sampleMemories.length, uniqueYears: [2024], uniqueMonths: ['2024-08'],
  uniqueSuburbs: [], uniqueCities: ['London'], uniqueCountries: ['United Kingdom'],
  userName: 'studio', userFullname: 'Studio Sample', profilePictureDataUrl: secondary, mediaBasePath: '/studio-sample',
  enhanced: { folder: '/studio-sample', events: sampleMemories.map(item => item.social!),
    friends: [{ friendUsername: 'alex', friendFullname: 'Alex Sample', createdAt: memory.takenAt }, { friendUsername: 'sam', friendFullname: 'Sam Sample', createdAt: memory.takenAt }] },
};
export const archive: ArchiveInfo = {
  isValid: true, archiveType: 'Zip', userName: 'studio', userFullname: 'Studio Sample', profilePictureDataUrl: secondary,
  entryCount: 18, validPostCount: 18, corruptedPostCount: 0, totalMediaCount: 36, foundMediaCount: 36,
  missingMediaCount: 0, missingFilesSample: [], earliestDate: memory.takenAt, latestDate: sampleMemories.at(-1)!.takenAt,
  primaryPhotoCount: 18, secondaryPhotoCount: 18, primaryVideoCount: 0, secondaryVideoCount: 0,
  btsCount: 0, withLocationCount: 18, withCaptionCount: 18, retakeStats: { min: 0, max: 3, avg: 1.5 },
  hasPostsJson: true, hasPhotosDir: true, hasUserJson: true, hasVideos: false, hasBts: false,
  monthlyHistogram: [{ month: '2024-08', count: 18 }], photoMonthlyHistogram: [{ month: '2024-08', count: 18 }], videoMonthlyHistogram: [],
  validationErrors: [], warnings: [], postsJsonPath: '/studio-sample/posts.json', mediaBasePath: '/studio-sample',
};
export const activity: ActivityRecord = {
  id: 'studio-activity', type: 'toolkit', title: 'Summer photo collection', timestamp: memory.takenAt,
  outputPath: '/studio-sample/Photos', inputPath: '/studio-sample/archive.zip', durationSecs: 24.8,
  status: 'success', itemCount: 36, memoriesCount: 18, dateRange: '1–18 August 2024', details: '18 memories processed successfully',
};
export const logs = [
  { level: 'Info' as const, message: 'Found 18 memories in the sample archive.', timestamp: memory.takenAt },
  { level: 'Warn' as const, message: 'Two memories have no GPS coordinates.', timestamp: memory.takenAt },
  { level: 'Info' as const, message: 'Compositing front and rear cameras…', timestamp: memory.takenAt },
];
export const result: ProcessingResult = { entriesProcessed: 18, filesConverted: 36, combinedCreated: 18, reversedCreated: 0,
  motionPhotosCreated: 0, filesSkipped: 0, errors: [], durationSecs: 24.8, outputPath: '/studio-sample/Photos' };
export const job: ActiveJob = { id: 'studio-job', type: 'toolkit', title: 'Summer photo collection',
  inputPath: activity.inputPath, outputPath: activity.outputPath, memoriesCount: 18, startTime: Date.parse(memory.takenAt),
  stage: 'Compositing', current: 9, total: 18, percentage: 50, status: 'running', logs };
export const audio: AudioAnalysis = { duration: 45, sampleRate: 44100, channels: 2, bpm: 120,
  waveform: Array.from({ length: 120 }, (_, i) => ({ min: -0.5, max: 0.7, rms: 0.1 + Math.abs(Math.sin(i * 0.7)) * 0.7 })) };
export const timezones = [
  { value: 'Europe/London', label: 'London', offset: '+00:00' },
  { value: 'America/New_York', label: 'New York', offset: '-05:00' },
  { value: 'Asia/Singapore', label: 'Singapore', offset: '+08:00' },
];
export const noop = () => {};

// Props live alongside the data so stories stay small and new components are easy to add.
export function propsFor(name: string, state: string): any {
  const disabled = state === 'Disabled';
  const props: Record<string, Record<string, unknown>> = {
    ActivityActions: { activity }, ActivityJobDetails: { activity }, ActivityStatus: { status: state === 'Warning' ? 'warning' : 'success' },
    BrowserLink: { href: 'https://bereal.com', label: 'BeReal website' },
    CaptionColorPicker: { label: 'Caption color', value: '#ffffff', defaultValue: '#ffffff' },
    CountryCodePicker: { label: 'Country', value: 'gb', onChange: noop }, CountryFlag: { country: 'gb', size: 'md' },
    DateRangePicker: { histogram: [{ month: '2024-06', count: 12 }, { month: '2024-07', count: 28 }, { month: '2024-08', count: 18 }],
      minDate: '2024-06-01', maxDate: '2024-08-31', totalCount: 58, selectedCount: 58, loading: state === 'Loading' },
    EditorHeader: { title: 'Photo studio', description: 'Prepare your memories for export.', background: '#fcf0ad', onPreview: noop },
    FilePicker: { label: 'Archive', value: state === 'Empty' ? '' : '/studio-sample/archive.zip', disabled },
    FilterSelect: { label: 'Sort memories', value: 'date', disabled, options: [{ value: 'date', label: 'Date taken' }, { value: 'long', label: 'A very long option label for checking menu alignment at the edge of the viewport' }, ...Array.from({ length: 30 }, (_, i) => ({ value: `option-${i}`, label: `Sample option ${i + 1}` }))] },
    FontPicker: { selectedPath: 'inter' }, FontSizePicker: { value: 100 },
    LogConsole: { logs: state === 'Empty' ? [] : logs }, Modal: { open: true, title: 'Review your export', withinView: true },
    NavigationScope: { name: 'studio-preview' }, NavigationState: { name: 'studio-preview', value: false },
    ProgressBar: { stage: 'Compositing', current: 9, total: 18, percentage: state === 'Complete' ? 100 : 50 },
    RecapPreview: { frame: state === 'Empty' ? undefined : { imageUrl: primary, positionSecs: 12 } },
    RecapTextPreview: { config: app.defaultRecapperConfig, sampleTimestamp: memory.takenAt, location: 'London, United Kingdom' },
    RuleEditor: { rules: structuredClone(app.defaultRecapperConfig.locationRules) },
    Slider: { label: 'Image quality', value: 85, unit: '%', disabled }, Skeleton: { height: '100px' },
    SoundtrackWaveform: { analysis: state === 'Empty' ? undefined : audio, loading: state === 'Loading' },
    SpeedCurvePreview: { mode: state === 'Even' ? 'Even' : 'Ramp', count: 18 },
    Stepper: { label: 'Frames per second', value: 30, min: 1, max: 60, presets: [{ label: '24 FPS', value: 24 }, { label: '30 FPS', value: 30 }, { label: '60 FPS', value: 60 }] },
    TimezonePicker: { value: 'Europe/London', timezones }, Toggle: { label: 'Restore photo metadata', description: 'Keep capture dates and locations with your photos.', checked: true, disabled },
    ViewLoading: { name: 'summer archive', detail: 'Preparing 18 memories', previews: [{ photo: primary, date: '1 August 2024' }], leave: noop },
    ViewRecovery: { message: 'This archive could not be opened. Choose another archive or try again.', retry: noop },
    VolumeIcon: { size: 28, muted: state === 'Muted' }, ActivityIcon: { label: 'Comment', size: 24 },
    ActivityBreakdown: { group: 'month', bucket: '', groups: [['2024-08', [{ memory, event: memory.social!.comments[0] }]]] },
    BatchExportModal: { isOpen: true, onClose: noop }, BatchTimezoneModal: { isOpen: true, onClose: noop },
    DualCameraFrame: { primarySrc: primary, secondarySrc: secondary, takenAt: memory.takenAt, badgeText: 'Studio sample', isLate: state === 'Late', lateDuration: '12 min late' },
    EnhancedImport: { close: noop }, ExportCaptureTimezone: { description: 'Capture timezone for memories without GPS.' },
    ExportImageFormat: { showJpegQuality: true }, ExportMetadata: { showGps: true, disabled },
    FeedSubtitle: { full: 'London, United Kingdom', short: 'London', time: '15:30', timeTitle: '1 August 2024, 15:30', openMap: noop },
    MapLoadStatus: { title: 'Map unavailable', detail: 'Browse your memories while the map is offline.', onBrowse: noop, onRetry: noop },
    MemoryActionMenu: { memory }, MemoryMapThumbnail: { memory }, MusicLine: { music: 'Summer days · Studio sample', hasMetadata: true },
    PhotoPreview: { primaryPath: primary, secondaryPath: secondary, native: false, maxSize: 600 }, ReactionStack: { memory },
    PhotoContentSearch: { archive: library, panel: true, fitMenu: () => ({ destroy: noop }) },
    SocialAvatar: { user: 'sam', reaction: memory.social!.realmojis[0], size: 56 }, SocialDetail: { memory },
    TravelTimezoneReview: { open: true, memories: sampleMemories, homeTimezone: 'Europe/London', defaultSuggestions: [] },
    WorkProgress: { label: 'Preparing photos', stage: 'Compositing', done: 9, total: 18 },
  };
  return props[name] || {};
}

export function seedPreview(name: string, state: string) {
  app.currentArchive.set(structuredClone(archive));
  app.lastScannedArchivePath.set('/studio-sample/archive.zip');
  app.toolkitConfig.set({ ...app.defaultToolkitConfig, inputPath: '/studio-sample/archive.zip', outputPath: '/studio-sample/Photos' });
  app.recapperConfig.set({ ...app.defaultRecapperConfig, inputFolder: '/studio-sample/Photos', outputPath: '/studio-sample/recap.mp4' });
  app.activityHistory.set([activity, { ...activity, id: 'studio-warning', title: 'Archive with missing photos', status: 'warning' }]);
  app.activeJobs.set([job]); app.liveLogs.set(logs); app.progressState.set({ stage: 'Compositing', current: 9, total: 18, percentage: 50 });
  app.completion.set({ type: 'toolkit', result, logs, createCombined: true }); app.toolkitResult.set(result);
  app.ffmpegInfo.set({ path: '/studio-sample/ffmpeg', checking: false, checked: true });
  app.exiftoolStore.set({ path: '/studio-sample/exiftool', checked: true });
  app.hwInfoStore.set({ gpuName: 'Studio sample GPU', encoderName: 'H.264', isGpuAccelerated: true, cpuCores: 8, parallelThreads: 8 });
  memories.explorerData.set(structuredClone(library)); memories.calendarCurrentMonth.set('2024-08');
  memories.explorerFilter.set({ ...memories.initialFilterState }); memories.memoriesLoadError.set(null);
  memories.isLoadingMemories.set(false); memories.selectedMemoryIds.set(new Set()); memories.activeFeedMemory.set(null); memories.activeFeedIndex.set(null);
  memories.closeContextMenu(); memories.closeExportModal();
  social.experimentalMorpheImport.set(true); social.libraryOwner.set('studio'); social.profile.set(''); social.socialFilter.set({}); social.details.set(null);
  social.cache.set({}); social.imagePanel.set(false); updates.updatePromptOpen.set(false); imports.importPanel.set(false); orientationReviewOpen.set(false);
  const screenViews = { Home: 'home', ToolkitConfig: 'toolkit-config', RecapperConfig: 'recapper-config', MemoriesView: 'memories', Settings: 'settings', About: 'about', Activity: 'activity', Processing: 'processing', Complete: 'complete' } as const;
  app.activeError.set(null); app.currentView.set(screenViews[name as keyof typeof screenViews] || 'memories');
  memories.activeExplorerView.set(state === 'Calendar' || name === 'CalendarGrid' ? 'calendar' : state === 'Map' || name === 'MemoriesMap' ? 'map' : state === 'People' || name === 'People' ? 'people' : 'grid');
  if (state === 'Empty') { memories.explorerData.set(null); app.currentArchive.set(null); app.activityHistory.set([]); app.activeJobs.set([]); }
  if (state === 'No results') memories.explorerFilter.update(value => ({ ...value, searchQuery: 'no-such-memory' }));
  if (['MemorySelectionDock', 'BatchExportModal', 'BatchTimezoneModal'].includes(name)) memories.selectedMemoryIds.set(new Set(sampleMemories.slice(0, 3).map(item => item.id)));
  if (['MemoryFeedModal', 'MemoryTools'].includes(name)) memories.openFeedAt(memory);
  if (name === 'ExportMemoryModal') memories.openExportModal(memory);
  if (name === 'MemoryContextMenu') memories.contextMenuState.set({ isOpen: true, memory, x: 32, y: 80 });
  if (name === 'ErrorModal') app.activeError.set({ title: 'Archive could not be opened', message: 'The selected archive is missing posts.json. Choose a complete BeReal data export.' });
  if (name === 'UpdatePrompt') { updates.availableUpdate.set('3.0.0'); updates.releaseNotes.set('Studio sample release notes.'); updates.updatePromptOpen.set(true); }
  if (name === 'OrientationReview') orientationReviewOpen.set(true);
  if (name === 'OfflineImages') social.imagePanel.set(true);
  if (name === 'ImportProgress') { imports.stage.set('Reading sidecar metadata'); imports.progress.set({ current: 9, total: 18 }); imports.importPanel.set(true); }
  if (name === 'SocialDetail') social.details.set({ memory, tab: 'comments' });
  if (name === 'People') social.profile.set('alex');
  if (name === 'Processing') app.isProcessing.set(true);
  else app.isProcessing.set(false);
  if (state === 'Loading') memories.isLoadingMemories.set(true);
  const dialogTitles: Record<string, string> = { Modal: 'Review your export', UpdatePrompt: 'Update available', OfflineImages: 'Offline images', ImportProgress: 'Import metadata', TravelTimezoneReview: 'Travel time zones' };
  if (dialogTitles[name]) navigation.change(`app:modal:${dialogTitles[name]}`, true, false);
}

export function nativeResponse(command: string, payload: any): unknown {
  if (command === 'list_common_timezones') return timezones;
  if (command === 'list_system_fonts' || command === 'list_interrupted_jobs' || command === 'list_active_jobs' || command === 'list_libraries') return [];
  if (command === 'check_offline_geodb' || command === 'delete_offline_geodb') return { isInstalled: false, isStale: false, fileSizeBytes: 0, cityCount: 0, path: '', version: 'sample' };
  if (command === 'get_orientation_model_status') return { installed: false, bytes: 0, version: 'sample' };
  if (command === 'analyze_audio') return audio;
  if (command === 'photo_search_status') return { downloaded: 0, total: 156000000, baseReady: false, savedIndex: false, completedIndex: false };
  if (command === 'render_photo_preview') return { dataUrl: primary, width: 600, height: 800 };
  if (command === 'render_recap_overlays') return { image: primary, caption: '1 August 2024 · London', usedFallbackFont: false };
  if (command === 'check_ffmpeg' || command === 'check_exiftool') return '/studio-sample/tool';
  if (command === 'check_hardware_acceleration') return get(app.hwInfoStore);
  if (command === 'morphe_setting') return true;
  if (command === 'check_destination_status' || command === 'check_toolkit_conflicts') return { exists: false, isDirectory: false, isFile: false, fileCount: 0 };
  if (command === 'scan_recap_folder' || command === 'scan_recap_selection') return { entryCount: 18, portraitFallbackCount: 0, landscapeFitCount: 0, unreadableCount: 0, monthlyHistogram: [{ month: '2024-08', count: 18 }], earliestDate: memory.takenAt, latestDate: sampleMemories.at(-1)!.takenAt };
  if (command === 'start_toolkit' || command === 'start_recapper') return result;
  if (command === 'load_settings' || command === 'reset_settings') return { toolkit: app.defaultToolkitConfig, recapper: app.defaultRecapperConfig };
  if (command === 'read_media_file_data_url') return primary;
  if (command === 'plugin:window|is_maximized') return false;
  if (command === 'plugin:dialog|open') return payload?.options?.directory ? '/studio-sample/Photos' : '/studio-sample/archive.zip';
  if (command === 'plugin:dialog|save') return '/studio-sample/export.jpg';
  if (command.startsWith('plugin:') || command.startsWith('save_') || command.startsWith('cancel_') || command.startsWith('clear_')) return null;
  // All native calls remain inside the preview. Unknown commands are visible when developing stories.
  console.info(`[Studio preview] Simulated native command ${command}`);
  return [];
}
