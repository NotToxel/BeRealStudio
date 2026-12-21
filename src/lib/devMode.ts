import { populateDemoSidecar } from './demoSidecar';
import { profile, details } from './morphe';
import { demoMemories, demoProfile } from './demoScenes';
import { DEFAULT_IMAGE_QUALITY } from './exportDefaults';
import {
  archiveMetadata,
  currentArchive,
  toolkitConfig,
  recapperConfig,
  activityHistory,
  activeJobs,
  unreadActivityCount,
  lastScannedArchivePath,
  defaultToolkitConfig,
  defaultRecapperConfig,
} from './stores';
import { resetFilters, explorerData, calendarCurrentMonth, memoriesLoadError, isLoadingMemories } from './memoriesStore';
import type { ArchiveInfo, ActiveJob, ActivityRecord } from './types';

export { isDev } from './developer';
export const demoRecapInputFolder = 'C:\\Users\\Developer\\Downloads\\BeReal_Photos\\combined';

export function isDemoExplicitlyRequested(): boolean {
  if (typeof window === 'undefined') return false;
  const searchParams = new URLSearchParams(window.location.search);
  return searchParams.get('demo') === '1' || sessionStorage.getItem('bereal_studio_demo_active') === '1';
}

export function loadDemoArchive() {
  const memories = demoMemories();
  const totalEntries = memories.length;
  const histogram = new Map<string, number>();
  for (const { monthKey } of memories) {
    histogram.set(monthKey, (histogram.get(monthKey) ?? 0) + 1);
  }
  const months = Array.from(histogram, ([month, count]) => ({ month, count })).reverse();
  const retakes = memories.map(m => m.retakeCounter ?? 0);

  const mockMeta: ArchiveInfo = {
    isValid: true,
    archiveType: 'Zip',
    ...demoProfile,
    entryCount: totalEntries,
    validPostCount: totalEntries,
    corruptedPostCount: 0,
    totalMediaCount: totalEntries * 2,
    foundMediaCount: totalEntries * 2,
    missingMediaCount: 0,
    missingFilesSample: [],
    primaryPhotoCount: totalEntries,
    secondaryPhotoCount: totalEntries,
    primaryVideoCount: 0,
    secondaryVideoCount: 0,
    btsCount: 0,
    withLocationCount: memories.filter(m => m.location).length,
    withCaptionCount: memories.filter(m => m.caption).length,
    retakeStats: {
      min: Math.min(...retakes), max: Math.max(...retakes),
      avg: retakes.reduce((sum, n) => sum + n, 0) / totalEntries,
    },
    earliestDate: memories[totalEntries - 1].takenAt,
    latestDate: memories[0].takenAt,
    hasPostsJson: true,
    hasPhotosDir: true,
    hasUserJson: true,
    hasVideos: false,
    hasBts: false,
    monthlyHistogram: months,
    photoMonthlyHistogram: months,
    videoMonthlyHistogram: [],
    validationErrors: [],
    warnings: [],
    postsJsonPath: 'C:\\Users\\Developer\\Downloads\\BeReal_Archive_GDPR\\posts.json',
    mediaBasePath: 'C:\\Users\\Developer\\Downloads\\BeReal_Archive_GDPR\\Photos',
  };

  currentArchive.set(mockMeta);
  lastScannedArchivePath.set('C:\\Users\\Developer\\Downloads\\BeReal_Archive_GDPR.zip');
  toolkitConfig.update((cfg) => ({
    ...cfg,
    inputPath: 'C:\\Users\\Developer\\Downloads\\BeReal_Archive_GDPR.zip',
    outputPath: 'C:\\Users\\Developer\\Pictures\\BeReal_Photos',
    dateRangeStart: '2024-01-01',
    dateRangeEnd: memories[0].takenAt.slice(0, 10),
    convertFormat: 'Jpeg',
    quality: DEFAULT_IMAGE_QUALITY,
    createCombined: true,
    createReversed: false,
    createMotionPhotos: false,
    embedExif: true,
  }));
}

export function loadDemoRecapper() {
  const waveform: number[] = [];
  for (let i = 0; i < 120; i++) {
    // Generate realistic rhythm pulse envelope
    const base = Math.sin((i / 120) * Math.PI * 4) * 0.4 + 0.5;
    const noise = Math.sin(i * 1.7) * 0.15 + (Math.random() * 0.1 - 0.05);
    waveform.push(Math.max(0.08, Math.min(1.0, base + noise)));
  }

  recapperConfig.update((cfg) => ({
    ...cfg,
    inputFolder: demoRecapInputFolder,
    outputPath: 'C:\\Users\\Developer\\Videos\\BeReal_2024_Recap.mp4',
    musicPath: 'C:\\Users\\Developer\\Music\\Summer_Memories_2024.mp3',
    fps: 30,
    speedMode: 'Ramp',
    startPadding: 3.0,
    endPadding: 3.0,
    dateEnabled: true,
    dateFormat: '%d %B %Y',
    locationEnabled: true,
    locationPosition: 'BelowDate',
    locationRules: [
      { comment: 'United Kingdom formatting', condition: { Country: 'gb' }, format: '{city}, UK' },
      { comment: 'United States formatting', condition: { Country: 'us' }, format: '{city}, {state}' },
      { comment: 'Default fallback', condition: 'Default', format: '{city}, {country}' },
    ],
  }));

  return waveform;
}

export function loadDemoHistory() {
  const demoRecords: ActivityRecord[] = [
    {
      id: 'demo_act_1',
      type: 'toolkit',
      title: 'Photo Processing (48 Memories)',
      timestamp: new Date(Date.now() - 1000 * 60 * 42).toISOString(),
      outputPath: 'C:\\Users\\Developer\\Downloads\\BeReal_Photos',
      inputPath: 'C:\\Users\\Developer\\Downloads\\BeReal_Archive_2024_GDPR.zip',
      durationSecs: 24.8,
      status: 'success',
      itemCount: 96,
      memoriesCount: 48,
      dateRange: '1 Jan 2024 – 25 Aug 2024',
      details: '1 Jan 2024 – 25 Aug 2024 • Processed in 24.8s',
    },
    {
      id: 'demo_act_2',
      type: 'recapper',
      title: 'Recap Video (30 FPS)',
      timestamp: new Date(Date.now() - 1000 * 60 * 120).toISOString(),
      outputPath: 'C:\\Users\\Developer\\Videos\\BeReal_2024_Recap.mp4',
      inputPath: 'C:\\Users\\Developer\\Downloads\\BeReal_Photos\\combined',
      durationSecs: 41.2,
      status: 'success',
      itemCount: 48,
      memoriesCount: 48,
      dateRange: '1 Jan 2024 – 25 Aug 2024',
      details: 'Generated in 41.2s • H.264 / AAC 1440x1920',
    },
    {
      id: 'demo_act_3',
      type: 'toolkit',
      title: 'Photo Processing (35 Memories)',
      timestamp: new Date(Date.now() - 1000 * 60 * 60 * 24 * 2).toISOString(),
      outputPath: 'C:\\Users\\Developer\\Downloads\\BeReal_Summer_2024',
      inputPath: 'C:\\Users\\Developer\\Downloads\\BeReal_Archive_Summer.zip',
      durationSecs: 6.4,
      status: 'success',
      itemCount: 70,
      memoriesCount: 35,
      dateRange: '1 Jun 2024 – 25 Aug 2024',
      details: '1 Jun 2024 – 25 Aug 2024 • Processed in 6.4s',
    },
  ];

  activityHistory.set(demoRecords);
  unreadActivityCount.set(demoRecords.length);
}

export function loadDemoActiveJobs() {
  const mockJobs: ActiveJob[] = [
    {
      id: 'demo_job_1',
      type: 'toolkit',
      title: 'Photo Processing (48 Memories)',
      inputPath: 'C:\\Users\\Developer\\Downloads\\BeReal_Archive_2024_GDPR.zip',
      outputPath: 'C:\\Users\\Developer\\Downloads\\BeReal_Photos',
      memoriesCount: 48,
      dateRange: '1 Jan 2024 – 25 Aug 2024',
      startTime: Date.now() - 1000 * 18,
      stage: 'Compositing',
      current: 31,
      total: 48,
      percentage: 64.58,
      currentFile: 'Photos/post_2024-08-24_2003.jpg',
      status: 'running',
      logs: [
        { level: 'Info', message: 'Scanning archive ZIP with streaming JSON reader...', timestamp: new Date().toISOString() },
        { level: 'Info', message: 'Found 48 valid post memory pairs across 8 months.', timestamp: new Date().toISOString() },
        { level: 'Info', message: 'Spawning Rayon threadpool with 8 CPU worker cores.', timestamp: new Date().toISOString() },
        { level: 'Info', message: 'Compositing Picture-in-Picture lenses (33px radius, 4px border at 1080px width)...', timestamp: new Date().toISOString() },
      ],
    },
  ];

  activeJobs.set(mockJobs);
}

export function loadDemoExplorer(withSidecar = false) {
  const memories = demoMemories();
  const enhanced = withSidecar ? populateDemoSidecar(memories) : undefined;
  profile.set('');
  details.set(null);
  resetFilters();
  memoriesLoadError.set(null);
  isLoadingMemories.set(false);
  const distinct = (values: (string | undefined)[]) =>
    [...new Set(values.filter((value): value is string => !!value))].sort();
  explorerData.set({
    ...demoProfile, memories, enhanced, demo: true,
    totalCount: memories.length, uniqueYears: [2024],
    uniqueMonths: distinct(memories.map(m => m.monthKey)),
    uniqueSuburbs: [],
    uniqueCities: distinct(memories.map(m => m.city)),
    uniqueCountries: distinct(memories.map(m => m.country)),
    mediaBasePath: '/demo',
  });
  calendarCurrentMonth.set(memories[0].monthKey);
}

export function loadAllDemoData() {
  if (typeof window !== 'undefined') {
    sessionStorage.setItem('bereal_studio_demo_active', '1');
  }
  loadDemoArchive();
  loadDemoExplorer(typeof window !== 'undefined' && new URLSearchParams(window.location.search).get('sidecar') === '1');
  loadDemoRecapper();
  loadDemoHistory();
  loadDemoActiveJobs();
}

export function clearAllDemoData() {
  if (typeof window !== 'undefined') {
    sessionStorage.removeItem('bereal_studio_demo_active');
    try {
      const url = new URL(window.location.href);
      if (url.searchParams.has('demo')) {
        url.searchParams.delete('demo');
        url.searchParams.delete('sidecar');
        window.history.replaceState({}, '', url.pathname + (url.search ? url.search : ''));
      }
    } catch {
      // Ignore URL parse error
    }
  }

  currentArchive.set(null);
  lastScannedArchivePath.set('');
  explorerData.set(null);
  toolkitConfig.set({ ...defaultToolkitConfig });
  recapperConfig.set({ ...defaultRecapperConfig });
  activeJobs.update((jobs) => jobs.filter((j) => !j.id.startsWith('demo_')));
  activityHistory.update((hist) => hist.filter((r) => !r.id.startsWith('demo_')));
  unreadActivityCount.set(0);
}
