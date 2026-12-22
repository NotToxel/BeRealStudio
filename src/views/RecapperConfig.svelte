<script module lang="ts">
  import { writable } from 'svelte/store';
  import type { AudioAnalysis, RecapSourceInfo } from '$lib/types';

  const folderScan = writable<{ path: string; pending: boolean; metadata?: RecapSourceInfo; error?: 'empty' | 'unreadable'; retried?: boolean }>({
    path: '', pending: false,
  });
  const audioScan = writable<{ path: string; beat?: boolean; progress?: number; pending: boolean; analysis?: AudioAnalysis; failed?: boolean }>({
    path: '', pending: false,
  });
  let folderRequest = 0;
  let lastFolderRefresh = 0;
  let audioRequest = 0;
  let previewPanel: HTMLElement;
</script>

<script lang="ts">
  import { videoDir, downloadDir } from "@tauri-apps/api/path";
  import { recapName, automaticRecapPath, refreshRecapPath } from '$lib/exportDefaults';
  import { fade, slide } from 'svelte/transition';
  import { prefersReducedMotion } from 'svelte/motion';
  import { listenWithDeadline, withDeadline } from '$lib/jobCancellation';
  import { onDestroy, onMount } from 'svelte';
  import { normalizeRecapFontSize } from '$lib/recapFontSize';
  import { animateJobResults } from '$lib/viewLoaders';
  import { countRecapFolderPhotos, formatRecapDuration, getRecapPacing, soundtrackTarget } from '$lib/recapPacing';
  import { JOB_CANCELLED } from '$lib/jobCancellation';
  import { get } from 'svelte/store';
  import { demoRecapInputFolder, isDemoExplicitlyRequested } from '$lib/devMode';
  import {
    currentView,
    toolkitConfig,
    recapperConfig,
    defaultRecapperConfig,
    recapperResult,
    recapRenderPreviews,
    isProcessing,
    progressState,
    liveLogs,
    activeError,
    activeJobs,
    disambiguateOutputPath,
    createActiveJob,
    updateActiveJobProgress,
    appendActiveJobLog,
    completeActiveJob,
    completion,
    cancelActiveJobById,
    clearCancellationRequest,
    activeFeature,
    errorActiveJob,
    offlineGeoDbStatus,
    isDownloadingGeoDb,
    downloadGeoDbProgress,
    recordActivity,
    getPreferredRecapInputFolder,
    getSensibleRecapOutputPath,
    currentArchive,
    recapFolderRefresh,
    recapPhotos,
    recapSwapCameras,
  } from '$lib/stores';
  import {
    isTauri,
    listInterruptedJobs,
    scanRecapFolder,
    scanRecapSelection,
    renderPhotoPreview,
    startRecapper, suggestRecapPhotos,
    onRecapperProgress,
    onRecapperLog,
    onJobProgress,
    onJobPreview,
    onJobLog,
    checkOfflineGeoDb,
    downloadOfflineGeoDb,
    onDownloadProgress,
    analyzeAudio, previewBeatPlan,
  } from '$lib/tauri';
  import type { BeatPreview, RecapPhoto, SpeedMode } from '$lib/types';
  import { defaultPhotoEdits } from '$lib/photoEdits';
  import { getSafeImageSrc } from '$lib/memoriesStore';
  import FolderSearch from 'lucide-svelte/icons/folder-search';
  import Images from 'lucide-svelte/icons/images';
  import RefreshCw from 'lucide-svelte/icons/refresh-cw';
  import ChevronDown from 'lucide-svelte/icons/chevron-down';
  import Music from 'lucide-svelte/icons/music';
  import Type from 'lucide-svelte/icons/type';
  import Activity from 'lucide-svelte/icons/activity';
  import Play from 'lucide-svelte/icons/play';
  import Plus from 'lucide-svelte/icons/plus';
  import RotateCcw from 'lucide-svelte/icons/rotate-ccw';
  import AlertTriangle from 'lucide-svelte/icons/triangle-alert';
  import Sparkles from 'lucide-svelte/icons/sparkles';
  import Calendar from 'lucide-svelte/icons/calendar';
  import MapPin from 'lucide-svelte/icons/map-pin';
  import Cloud from 'lucide-svelte/icons/cloud';
  import Database from 'lucide-svelte/icons/database';
  import Download from 'lucide-svelte/icons/download';
  import CheckCircle from 'lucide-svelte/icons/circle-check';
  import HardDrive from 'lucide-svelte/icons/hard-drive';
  import Loader2 from 'lucide-svelte/icons/loader-circle';
  import User from 'lucide-svelte/icons/circle-user';
  import Mountain from 'lucide-svelte/icons/mountain';
  import EditorHeader from '$components/EditorHeader.svelte';
  import FilePicker from '$components/FilePicker.svelte';
  import DateRangePicker from '$components/DateRangePicker.svelte';
  import Toggle from '$components/Toggle.svelte';
  import FontPicker from '$components/FontPicker.svelte';
  import CaptionColorPicker from '$components/CaptionColorPicker.svelte';
  import PhotoPace from '$components/PhotoPace.svelte';
  import BeatPhotoReview from '$components/BeatPhotoReview.svelte';
  import BeatProgress from "$components/BeatProgress.svelte";
  import BeatGuideLoading from '$components/BeatGuideLoading.svelte';
  import SoundtrackWaveform from '$components/SoundtrackWaveform.svelte';
  import Skeleton from '$components/Skeleton.svelte';
  import PerspectiveSwitcher from '$components/memories/PerspectiveSwitcher.svelte';
  import FontSizePicker from '$components/FontSizePicker.svelte';
  import RecapTextPreview from '$components/RecapTextPreview.svelte';
  import Stepper from '$components/Stepper.svelte';
  import SpeedCurvePreview from '$components/SpeedCurvePreview.svelte';
  import RuleEditor from '$components/RuleEditor.svelte';

  const maxMinimumVideoLength = 300;

  let selectedMemoriesCount = 0;
  let retryFinished = false;
  let folderDebounce: ReturnType<typeof setTimeout> | undefined;

  $: inputFolder = $recapperConfig.inputFolder;
  $: folderStatus = $folderScan.path === inputFolder ? $folderScan : undefined;
  $: recapperArchiveMeta = folderStatus?.metadata;
  $: soundtrackPath = $recapperConfig.musicPath.trim();
  $: beatMode = $recapperConfig.speedMode === 'Beat';
  $: audioStatus = $audioScan.path === soundtrackPath && Boolean($audioScan.beat) === beatMode ? $audioScan : undefined;
  $: soundtrackLoading = Boolean(soundtrackPath) && (!audioStatus || audioStatus.pending);
  $: hasPacingSource = Boolean($recapPhotos.length || $recapperConfig.inputFolder.trim());
  $: folderLoading = !$recapPhotos.length && Boolean(inputFolder.trim()) && (!folderStatus || folderStatus.pending);
  $: availableCount = selectedRecapPhotos.length
    ? (verifiedMemoryCount?.selection === $recapPhotos ? verifiedMemoryCount.count : selectedRecapPhotos.length)
    : countRecapFolderPhotos(recapperArchiveMeta, $recapperConfig.dateRangeStart, $recapperConfig.dateRangeEnd, selectedMemoriesCount);
  let choice: { key: string; selection: RecapPhoto[]; photos: RecapPhoto[]; candidates: RecapPhoto[]; picked: number[] } | undefined;
  let reviewing = false;
  let preparing = false;
  let reviewError = '';
  let candidates: RecapPhoto[] = [];
  let picked: number[] = [];
  async function reviewPhotos(limit: number) {
    if (choice && limit === choice.photos.length) {
      candidates = choice.candidates;
      picked = choice.picked;
      reviewing = true;
      return;
    }
    const key = selectionKey;
    const source = $recapPhotos;
    preparing = true;
    reviewError = '';
    try {
      const result = await suggestRecapPhotos(selectedRecapPhotos, $recapperConfig, limit);
      if (key !== selectionKey || source !== $recapPhotos) return;
      [candidates, picked] = result;
      reviewing = true;
    } catch {
      reviewError = 'Could not prepare the photo selection. Check the source and try again.';
    } finally {
      preparing = false;
    }
  }
  $: selectionKey = JSON.stringify([beatMode, soundtrackPath, inputFolder, availableCount, $recapSwapCameras,
    $recapperConfig.dateRangeStart, $recapperConfig.dateRangeEnd]);
  $: if (choice && (choice.key !== selectionKey || choice.selection !== $recapPhotos)) choice = undefined;
  $: pacingPhotoCount = choice?.photos.length ?? availableCount;
  $: pacing = audioStatus?.analysis && pacingPhotoCount > 0
    ? getRecapPacing(audioStatus.analysis.duration, pacingPhotoCount, $recapperConfig)
    : undefined;
  $: trackTarget = soundtrackTarget(pacingPhotoCount, $recapperConfig, audioStatus?.analysis?.bpm);
  let showPhotoLimits = false;
  let beatPlan: BeatPreview | undefined;
  let planPending = false;
  let planFailed = false;
  let planRequest = 0;
  $: soundtrackLevels = audioStatus?.analysis?.waveform.map(bin => bin.rms);
  $: planDuration = pacing?.videoSeconds ?? audioStatus?.analysis?.duration;
  $: planStart = $recapperConfig.startPadding;
  $: planEnd = $recapperConfig.endPadding;
  $: limits = { fps: $recapperConfig.fps, min: $recapperConfig.minPhotoSecs ?? 0, max: $recapperConfig.maxPhotoSecs ?? 0 };
  $: beatBlocked = beatMode && (planPending || !!beatPlan?.conflict || soundtrackLoading ||
    (!!audioStatus?.analysis && pacingPhotoCount > 0 && !beatPlan && !planFailed));
  $: void refreshBeatPlan(beatMode ? audioStatus?.analysis : undefined, planDuration, pacingPhotoCount, planStart, planEnd, limits);

  async function refreshBeatPlan(analysis: AudioAnalysis | undefined, total: number | undefined, count: number, start: number, end: number, bounds: typeof limits) {
    const request = ++planRequest;
    planFailed = false;
    planPending = Boolean(analysis && total);
    // Keep the current guide mounted while filters change on the same soundtrack.
    if (!analysis || !total) {
      beatPlan = undefined;
      return;
    }
    await new Promise(resolve => setTimeout(resolve, 80));
    if (request !== planRequest) return;
    try {
      const plan = await previewBeatPlan(analysis, total, count, start, end, bounds);
      if (request === planRequest) beatPlan = plan;
    } catch {
      if (request === planRequest) {
        beatPlan = undefined;
        planFailed = true;
      }
    } finally {
      if (request === planRequest) planPending = false;
    }
  }

  function suggestions(plan: BeatPreview, bpm: number, count: number, start: number, end: number) {
    const held = Number(start > 0) + Number(end > 0);
    return [
      { label: 'Cinematic', beats: 4 },
      { label: 'Balanced', beats: 2 },
      { label: 'Energetic', beats: 1 },
      { label: 'Half beat', beats: 0.5 },
    ].map(item => ({
      ...item,
      interval: item.beats * 60 / bpm,
      music: start + end + Math.max(0, count - held) * item.beats * 60 / bpm,
      count: item.beats === 0.5 ? plan.halfCapacity
        : held + Math.max(1, Math.round((plan.capacity - held) / item.beats)),
    }));
  }

  $: paceOptions = beatPlan?.capacity && audioStatus?.analysis?.bpm
    ? suggestions(beatPlan, audioStatus.analysis.bpm, availableCount, planStart, planEnd) : [];

  function showPacing() {
    const current = document.querySelector<HTMLButtonElement>('#recap-pacing .speed-mode-card.active');
    current?.focus({ preventScroll: true });
    document.getElementById('recap-pacing')?.scrollIntoView({ block: 'center' });
  }

  async function handleFolderScan(path: string, force = false) {
    const request = ++folderRequest;
    retryFinished = false;
    const previous = get(folderScan);
    const retried = !force && path === previous.path && Boolean(previous.error);
    folderScan.set(retried
      ? { ...previous, pending: true }
      : { path, pending: Boolean(path.trim()), metadata: path === previous.path ? previous.metadata : undefined });
    if (!path.trim()) return;
    try {
      const demoArchive = !isTauri() && path === demoRecapInputFolder && isDemoExplicitlyRequested()
        ? get(currentArchive)
        : null;
      const meta: RecapSourceInfo = demoArchive
        ? { ...demoArchive, portraitFallbackCount: 0, landscapeFitCount: 0, unreadableCount: 0 }
        : await withDeadline(scanRecapFolder(path), 30000, "The folder scan is taking longer than expected.");
      if (request !== folderRequest) return;
      folderScan.set(meta.entryCount > 0
        ? { path, pending: false, metadata: meta, retried }
        : { path, pending: false, metadata: meta, error: 'empty', retried });
    } catch {
      if (request === folderRequest) folderScan.set({ path, pending: false, error: 'unreadable', retried });
    } finally {
      if (request === folderRequest) retryFinished = retried;
    }
  }

  $: scheduleFolderScan($recapPhotos.length ? "" : inputFolder, $recapFolderRefresh);

  function scheduleFolderScan(path: string, revision: number) {
    clearTimeout(folderDebounce);
    if (revision !== lastFolderRefresh) {
      lastFolderRefresh = revision;
      void handleFolderScan(path, true);
      return;
    }
    if (path === get(folderScan).path) return;
    if (!path.trim()) {
      void handleFolderScan(path);
      return;
    }
    folderDebounce = setTimeout(() => void handleFolderScan(path), 250);
  }

  let memoryScanRequest = 0;
  let memoryScanPending = false;
  let verifiedMemoryCount: { selection: RecapPhoto[]; count: number } | undefined;
  let memorySource: RecapSourceInfo | undefined;
  let memoryScanFailed = false;
  type LoadedPreview = { url: string; capturedAt?: string; fitLandscape?: boolean };
  let recapPhotoPreview: LoadedPreview | undefined;
  let folderPhotoPreview: LoadedPreview | undefined;
  let memoryPreviewPending = false;
  let folderPreviewPending = false;
  let folderPreviewRevision = 0;
  let lastFolderPreview: RecapSourceInfo['preview'];

  $: folderPreview = !$recapPhotos.length ? recapperArchiveMeta?.preview : undefined;
  $: void renderFolderPreview(folderPreview, folderLoading && !$recapPhotos.length);
  $: visiblePhotoPreview = $recapPhotos.length ? recapPhotoPreview : folderPhotoPreview;
  $: previewPending = $recapPhotos.length ? memoryPreviewPending : folderLoading || folderPreviewPending;
  $: previewTimestamp = visiblePhotoPreview ? visiblePhotoPreview.capturedAt : sampleDate.toISOString();

  async function decodePhotoPreview(url: string, preview?: RecapSourceInfo['preview']): Promise<LoadedPreview> {
    const image = new Image();
    image.src = url;
    await image.decode();
    return { url, capturedAt: preview?.capturedAt, fitLandscape: preview?.fitLandscape };
  }

  async function renderFolderPreview(preview: RecapSourceInfo['preview'], loading: boolean) {
    if (loading || !preview?.path) {
      folderPreviewRevision++;
      lastFolderPreview = undefined;
      folderPreviewPending = false;
      if (!loading) folderPhotoPreview = undefined;
      return;
    }
    if (preview === lastFolderPreview || !isTauri()) return;
    lastFolderPreview = preview;
    const request = ++folderPreviewRevision;
    folderPreviewPending = true;
    try {
      const sample = await renderPhotoPreview(preview.path, undefined, 'primary_only', preview.photoEdits);
      if (request !== folderPreviewRevision) return;
      const decoded = await decodePhotoPreview(sample.dataUrl, preview);
      if (request === folderPreviewRevision) folderPhotoPreview = decoded;
    } catch {
      if (request === folderPreviewRevision) folderPhotoPreview = undefined;
    } finally {
      if (request === folderPreviewRevision) folderPreviewPending = false;
    }
  }

  $: hasTwoCameras = $recapPhotos.some((photo) => photo.secondaryPath);
  $: selectedRecapPhotos = $recapSwapCameras
    ? $recapPhotos.map(reversePhoto)
    : $recapPhotos;
  $: void checkMemorySource(selectedRecapPhotos, $recapPhotos);

  function reversePhoto(photo: RecapPhoto): RecapPhoto {
    if (!photo.secondaryPath) return photo;
    const edits = photo.photoEdits ?? defaultPhotoEdits;
    return {
      ...photo, path: photo.secondaryPath, secondaryPath: photo.path,
      metadataPath: photo.path,
      photoEdits: { ...edits, primaryFlip: edits.secondaryFlip, secondaryFlip: edits.primaryFlip, primaryRotation: edits.secondaryRotation, secondaryRotation: edits.primaryRotation },
    };
  }

  async function checkMemorySource(photos: RecapPhoto[], selection: RecapPhoto[]) {
    const request = ++memoryScanRequest;
    memorySource = undefined;
    memoryScanPending = Boolean(photos.length);
    memoryPreviewPending = Boolean(photos.length);
    memoryScanFailed = false;
    if (!photos.length) {
      verifiedMemoryCount = undefined;
      recapPhotoPreview = undefined;
      return;
    }
    if (!isTauri()) {
      verifiedMemoryCount = { selection, count: photos.length };
      memorySource = { entryCount: photos.length, portraitFallbackCount: 0, landscapeFitCount: 0, unreadableCount: 0, monthlyHistogram: [] };
      recapPhotoPreview = { url: getSafeImageSrc(photos[0].path), capturedAt: photos[0].takenAt };
      memoryScanPending = false;
      memoryPreviewPending = false;
      return;
    }
    try {
      const source = await withDeadline(scanRecapSelection(photos), 30000, 'The selection check took too long.');
      if (request !== memoryScanRequest) return;
      verifiedMemoryCount = { selection, count: source.entryCount };
      memorySource = source;
      memoryScanPending = false;
      const preview = source.preview;
      const photo = preview && photos[preview.index];
      if (preview && photo) {
        const layout = preview.swapCameras ? reversePhoto(photo) : photo;
        const result = await renderPhotoPreview(layout.path, layout.secondaryPath, 'combined_pip', preview.photoEdits);
        if (request !== memoryScanRequest) return;
        const decoded = await decodePhotoPreview(result.dataUrl, preview);
        if (request === memoryScanRequest) recapPhotoPreview = { ...decoded, capturedAt: decoded.capturedAt || photo.takenAt };
      } else {
        recapPhotoPreview = undefined;
      }
    } catch {
      if (request !== memoryScanRequest) return;
      memoryScanPending = false;
      memoryScanFailed = !memorySource;
      recapPhotoPreview = undefined;
    } finally {
      if (request === memoryScanRequest) memoryPreviewPending = false;
    }
  }

  onDestroy(() => {
    clearTimeout(folderDebounce);
    memoryScanRequest++;
    folderPreviewRevision++;
  });

  $: void loadWaveform(soundtrackPath, beatMode);

  async function loadWaveform(path: string, beat: boolean, retry = false) {
    if (!retry && path === get(audioScan).path && beat === get(audioScan).beat && get(audioScan).pending) return;
    const request = ++audioRequest;
    audioScan.set({ path, beat, pending: Boolean(path) });
    if (!path) return;
    // Wait for manual path entry to settle before decoding. The request survives view changes.
    if (!retry) await new Promise(resolve => setTimeout(resolve, 200));
    if (request !== audioRequest) return;
    try {
      const analysis = beat ? await analyzeAudio(path, 500, true, progress => {
        if (request === audioRequest) audioScan.update(scan => scan.pending ? { ...scan, progress } : scan);
      }) : await withDeadline(analyzeAudio(path, 500), 30000, "Audio analysis is taking longer than expected.");
      if (!Number.isFinite(analysis.duration) || analysis.duration <= 0) throw new Error('Invalid soundtrack duration');
      if (request === audioRequest) audioScan.set({ path, beat, pending: false, analysis });
    } catch {
      if (request === audioRequest) audioScan.set({ path, beat, pending: false, failed: true });
    }
  }

  // Sample Preview Data
  const sampleDate = new Date('2026-08-24T12:00:00Z');
  const sampleLocation = 'Stratford-upon-Avon, United Kingdom';
  let previewUsedFallbackFont = false;

  function formatSampleDate(fmt: string): string {
    const months = [
      'January', 'February', 'March', 'April', 'May', 'June',
      'July', 'August', 'September', 'October', 'November', 'December'
    ];
    const shortMonths = [
      'Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun',
      'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'
    ];

    const d = sampleDate.getUTCDate();
    const m = sampleDate.getUTCMonth();
    const y = sampleDate.getUTCFullYear();

    let res = fmt || '%d %B %Y';
    res = res.replace(/%d/g, String(d).padStart(2, '0'));
    res = res.replace(/%B/g, months[m]);
    res = res.replace(/%b/g, shortMonths[m]);
    res = res.replace(/%m/g, String(m + 1).padStart(2, '0'));
    res = res.replace(/%Y/g, String(y));
    res = res.replace(/%y/g, String(y).slice(2));
    return res;
  }

  // Date format tokens helper
  const DATE_TOKENS = [
    { label: 'Day (01-31)', token: '%d' },
    { label: 'Month Name', token: '%B' },
    { label: 'Short Month', token: '%b' },
    { label: 'Month (01-12)', token: '%m' },
    { label: 'Year (YYYY)', token: '%Y' },
    { label: 'Year (YY)', token: '%y' },
    { label: 'Slash (/)', token: '/' },
    { label: 'Dash (-)', token: '-' },
    { label: 'Dot (.)', token: '.' },
    { label: 'Space', token: ' ' },
  ];

  const DATE_PRESETS = [
    { label: '24 August 2026', format: '%d %B %Y' },
    { label: 'Aug 24, 2026', format: '%b %d, %Y' },
    { label: '24/08/2026', format: '%d/%m/%Y' },
    { label: '2026-08-24', format: '%Y-%m-%d' },
    { label: 'August 24', format: '%B %d' },
  ];

  let customPatternInput: HTMLInputElement;

  function insertToken(token: string) {
    if (customPatternInput) {
      const start = customPatternInput.selectionStart ?? ($recapperConfig.dateFormat?.length || 0);
      const end = customPatternInput.selectionEnd ?? start;
      const current = $recapperConfig.dateFormat || '';
      $recapperConfig.dateFormat = current.slice(0, start) + token + current.slice(end);
      setTimeout(() => {
        customPatternInput.focus();
        const newPos = start + token.length;
        customPatternInput.setSelectionRange(newPos, newPos);
      }, 0);
    } else {
      $recapperConfig.dateFormat = ($recapperConfig.dateFormat || '') + token;
    }
  }

  function resetDateFormat() {
    $recapperConfig.dateFormat = '%d %B %Y';
  }

  const SPEED_MODES: { id: SpeedMode; name: string; desc: string }[] = [
    { id: 'Ramp', name: 'Ramp Curve', desc: 'Slow start & finale, fast dynamic middle' },
    { id: 'Even', name: 'Even Pace', desc: 'Equal constant duration across all photos' },
    { id: 'Accelerate', name: 'Accelerate', desc: 'Cinematic slow buildup speeding to finale' },
    { id: 'Decelerate', name: 'Decelerate', desc: 'High-energy start slowing to emotional finale' },
    { id: 'Wave', name: 'Rhythm Wave', desc: 'Pulsating rhythmic speed wave' },
    { id: 'Beat', name: 'Beat Sync', desc: 'Follows beats and half beats within your timing limits' },
  ];

  onMount(async () => {
    if (isTauri() && $recapPhotos.length && !$recapperConfig.outputPath) {
      const folder = await videoDir().catch(() => downloadDir()).catch(() => '');
      if (folder && !$recapperConfig.outputPath) $recapperConfig.outputPath = getSensibleRecapOutputPath(folder);
    }
    try {
      const status = await checkOfflineGeoDb();
      offlineGeoDbStatus.set(status);
    } catch (e) {
      console.warn('Failed to check offline geodb:', e);
    }
  });

  let geoError = '';
  const geoLifetime = new AbortController();
  onDestroy(() => geoLifetime.abort());
  async function handleDownloadGeoDb() {
    geoError = '';
    downloadGeoDbProgress.set(null);
    isDownloadingGeoDb.set(true);
    let unlisten: (() => void) | undefined;
    try {
      unlisten = await listenWithDeadline(onDownloadProgress(p => downloadGeoDbProgress.set(p)));
      await downloadOfflineGeoDb(geoLifetime.signal);
      offlineGeoDbStatus.set(await checkOfflineGeoDb());
    } catch (error) {
      if (geoLifetime.signal.aborted) return;
      geoError = 'Download interrupted. Offline locations are still available. Check your connection and retry.';
    } finally {
      unlisten?.();
      isDownloadingGeoDb.set(false);
    }
  }

  // Location position toggle helper: checked = AboveDate, unchecked = BelowDate
  $: locationAboveDate = $recapperConfig.locationPosition === 'AboveDate';
  function handleLocationPositionToggle(checked: boolean) {
    $recapperConfig.locationPosition = checked ? 'AboveDate' : 'BelowDate';
  }

  function selectToolkitFolder(sub: 'combined' | 'singles' | 'combined_reversed' | 'root') {
    if (!$toolkitConfig.outputPath) return;
    const sep = $toolkitConfig.outputPath.includes('\\') ? '\\' : '/';
    const base = $toolkitConfig.outputPath.replace(/[\\/]+$/, '');
    let target = base;
    if (sub !== 'root') {
      target = `${base}${sep}${sub}`;
    }
    $recapperConfig.inputFolder = target;
    if (!$recapperConfig.outputPath) {
      $recapperConfig.outputPath = getSensibleRecapOutputPath(target);
    }
  }

  // Auto-generate sensible default video destination whenever input folder changes if output path is empty
  $: if ($recapperConfig.inputFolder && !$recapperConfig.outputPath) {
    $recapperConfig.outputPath = getSensibleRecapOutputPath($recapperConfig.inputFolder);
  }

  let missingInputFolder = false;
  let missingMusicPath = false;
  let missingOutputPath = false;

  $: isConfigValid = Boolean(($recapPhotos.length || $recapperConfig.inputFolder.trim()) && $recapperConfig.musicPath && $recapperConfig.outputPath);
  $: sourceUnavailable = $recapPhotos.length
    ? memorySource?.entryCount === 0
    : folderStatus?.error === 'empty' && !folderStatus.pending;

  function formatDisplayDate(dStr?: string): string {
    if (!dStr) return '';
    try {
      const d = new Date(dStr);
      if (isNaN(d.getTime())) return dStr;
      return d.toLocaleDateString(undefined, { day: 'numeric', month: 'short', year: 'numeric' });
    } catch {
      return dStr;
    }
  }

  $: dateRangeLabel = (() => {
    if ($recapperConfig.dateRangeStart && $recapperConfig.dateRangeEnd) {
      return `${formatDisplayDate($recapperConfig.dateRangeStart)} – ${formatDisplayDate($recapperConfig.dateRangeEnd)}`;
    } else if ($recapperConfig.dateRangeStart) {
      return `From ${formatDisplayDate($recapperConfig.dateRangeStart)}`;
    } else if ($recapperConfig.dateRangeEnd) {
      return `Until ${formatDisplayDate($recapperConfig.dateRangeEnd)}`;
    }
    return 'Full Timeline';
  })();

  $: automaticName = automaticRecapPath($recapperConfig.outputPath);
  $: namingDates = $recapPhotos.length
    ? memorySource?.namingDates ?? selectedRecapPhotos.map(p => p.takenAt.slice(0, 10))
    : (recapperArchiveMeta?.namingDates ?? []).filter(day =>
        (!$recapperConfig.dateRangeStart || day >= $recapperConfig.dateRangeStart) &&
        (!$recapperConfig.dateRangeEnd || day <= $recapperConfig.dateRangeEnd));
  $: suggestedName = recapName(namingDates, soundtrackPath, audioStatus?.analysis?.title);
  $: videoPath = refreshRecapPath($recapperConfig.outputPath, suggestedName);
  $: waitingForName = automaticName && (soundtrackLoading || ($recapPhotos.length ? memoryScanPending : folderLoading));

  function selectVideoPath(path: string) {
    if (automaticName && path.split(/[\\/]/).at(-1) === suggestedName) {
      $recapperConfig.outputPath = path.slice(0, -suggestedName.length) + recapName();
    } else {
      $recapperConfig.outputPath = path;
    }
  }

  function handleStartRecapper() {
    if (waitingForName || sourceUnavailable || beatBlocked) return;
    missingInputFolder = !$recapPhotos.length && !$recapperConfig.inputFolder.trim();
    missingMusicPath = !$recapperConfig.musicPath || $recapperConfig.musicPath.trim() === '';
    missingOutputPath = !$recapperConfig.outputPath || $recapperConfig.outputPath.trim() === '';

    if (!isConfigValid) {
      const firstMissingId = missingInputFolder
        ? 'recapper-input-folder'
        : missingMusicPath
        ? 'recapper-music-path'
        : 'recapper-output-path';

      const el = document.getElementById(firstMissingId);
      if (el) {
        el.scrollIntoView({ behavior: 'smooth', block: 'center' });
        const inputEl = el.querySelector('input');
        if (inputEl) inputEl.focus();
      }
      return;
    }

    executeRecapperStart();
  }

  async function executeRecapperStart() {
    const config = { ...$recapperConfig, fontSize: normalizeRecapFontSize($recapperConfig.fontSize) };
    const finalOutputPath = videoPath;
    config.outputPath = finalOutputPath;
    const useAutomaticName = automaticName;
    const photos = choice?.photos ?? (selectedRecapPhotos.length ? selectedRecapPhotos : undefined);
    if (photos) config.inputFolder = "";
    const jobDateRange = photos ? undefined : dateRangeLabel;
    const recap = {
      soundtrack: config.musicPath.split(/[\\/]/).at(-1) || config.musicPath,
      resolution: config.resolution,
      fps: config.fps,
    };
    activeFeature.set('recapper');

    // Create Active Job
    const job = createActiveJob({
      type: 'recapper',
      title: 'Recap Video Generation',
      inputPath: photos ? `${photos.length} selected photos` : config.inputFolder,
      outputPath: finalOutputPath,
      dateRange: jobDateRange,
    });

    // Also update legacy single-job stores
    liveLogs.set([]);
    progressState.set({
      jobId: job.id,
      stage: 'Starting',
      current: 0,
      total: 0,
      percentage: 0,
    });
    isProcessing.set(true);

    // Targeted listeners
    let unlistenProgress: (() => void) | undefined;
    let unlistenLog: (() => void) | undefined;
    let unlistenPreview: (() => void) | undefined;
    let previewActive = true;

    currentView.set("processing");

    void (async () => {
      unlistenProgress = await listenWithDeadline(onJobProgress(job.id, (p) => {
        updateActiveJobProgress(job.id, p);
        if (get(progressState).jobId === job.id) progressState.set(p);
      }));

      unlistenLog = await listenWithDeadline(onJobLog(job.id, (l) => {
        appendActiveJobLog(job.id, l);
        if (get(progressState).jobId === job.id) liveLogs.update((logs) => [...logs.slice(-499), l]);
      }));

      unlistenPreview = await listenWithDeadline(onJobPreview(job.id, (preview) => {
        if (previewActive) recapRenderPreviews.update((previews) => ({ ...previews, [job.id]: preview }));
      })).catch(() => undefined);

      return startRecapper(config, job.id, photos, useAutomaticName);
    })()
      .then(async (res) => {
        completeActiveJob(job.id, res);
        recapperResult.set(res);
        recordActivity({
          type: 'recapper',
          title: 'Recap Video Generation',
          outputPath: res.outputPath,
          inputPath: job.inputPath,
          durationSecs: res.durationSecs,
          status: res.filesSkipped || res.errors.length ? 'warning' : 'success',
          itemCount: 1,
          memoriesCount: res.filesConverted,
          dateRange: jobDateRange,
          captureRange: res.captureRange,
          recap: { ...recap, videoDurationSecs: res.videoDurationSecs },
          details: `Video saved · ${res.filesSkipped} skipped · ${res.errors.length} errors`,
        });
        if (get(currentView) === 'processing' && get(progressState).jobId === job.id) {
          await animateJobResults(() => {
            if (get(currentView) !== 'processing' || get(progressState).jobId !== job.id) return;
            completion.set({ type: 'recapper', result: res, logs: get(liveLogs), recapPreview: get(recapRenderPreviews)[job.id] });
            currentView.set('complete');
          });
        }
      })
      .catch(async (e: unknown) => {
        if (String(e) === "Existing recap opened.") {
          cancelActiveJobById(job.id);
          if (get(currentView) === "processing" && get(progressState).jobId === job.id) currentView.set("recapper-config");
          return;
        }
        if (String(e) === JOB_CANCELLED) {
          cancelActiveJobById(job.id);
          recordActivity({
            type: 'recapper',
            title: job.title,
            outputPath: job.outputPath,
            inputPath: job.inputPath,
            durationSecs: (Date.now() - job.startTime) / 1000,
            status: 'cancelled',
            itemCount: 0,
            dateRange: jobDateRange,
            recap,
            details: 'Stopped before saving the video.',
          });
          if (get(currentView) === 'processing' && get(progressState).jobId === job.id) currentView.set('recapper-config');
          return;
        }
        errorActiveJob(job.id, String(e));
        const recoverable = String(e).includes('Remaining files are in');
        const recoveryPath = recoverable
          ? await withDeadline(listInterruptedJobs(), 2000, 'Recovery details are unavailable.')
              .then(jobs => jobs.find(entry => entry.id === job.id)?.staging)
              .catch(() => undefined)
          : undefined;
        recordActivity({
          type: 'recapper',
          title: job.title,
          inputPath: job.inputPath,
          outputPath: job.outputPath,
          status: 'error',
          itemCount: 0,
          dateRange: jobDateRange,
          recap,
          durationSecs: (Date.now() - job.startTime) / 1000,
          details: String(e),
          recoveryPath,
        }, job.id);
        if (get(currentView) === 'processing' && get(progressState).jobId === job.id) {
          currentView.set('recapper-config');
        }
        activeError.set({
          title: 'Recapper Error',
          message: 'An error occurred during Recap Video Generation.',
          details: String(e),
        });
      })
      .finally(() => {
        previewActive = false;
        recapRenderPreviews.update((previews) => {
          const remaining = { ...previews };
          delete remaining[job.id];
          return remaining;
        });
        clearCancellationRequest(job.id);
        if (get(progressState).jobId === job.id) isProcessing.set(false);
        unlistenProgress?.();
        unlistenLog?.();
        unlistenPreview?.();
      });

  }
</script>

<div class="config-view">
  <EditorHeader
    title="Recap Video"
    description="Set your music, style the overlays, and tune how quickly your memories play."
    background="#292333"
    onPreview={() => {
      previewPanel.focus({ preventScroll: true });
      previewPanel.scrollIntoView({ block: 'start' });
    }}
  />

  <div class="main-layout">
    <!-- Left Column: Settings Form -->
    <div class="form-column">
      <!-- 1. Input & Music Files -->
      <section class="card section-card" id="media-sources-section" aria-labelledby="media-sources-section-title">
        <div class="section-title-row">
          <Music size={18} class="text-purple-400" />
          <h2 id="media-sources-section-title" class="title-sm">Media sources</h2>
        </div>

        {#if $recapPhotos.length}
          <div class="memory-source" in:fade={{ duration: prefersReducedMotion.current ? 0 : 150 }}>
            <div class="memory-source-heading">
              <div class="folder-status-icon" aria-hidden="true"><Images size={17} /></div>
              <div class="memory-source-label">
                <strong>Memories selection</strong>
                <span>{$recapPhotos.length.toLocaleString()} selected</span>
              </div>
              <div class="memory-source-actions">
                <button type="button" class="btn btn-secondary btn-sm" on:click={() => currentView.set('memories')}>Edit selection</button>
                <button type="button" class="btn btn-ghost btn-sm" on:click={() => recapPhotos.set([])}>Use a folder</button>
              </div>
            </div>
            {#if hasTwoCameras}
              <div class="recap-camera-choice">
                <span>Camera layout</span>
                <PerspectiveSwitcher
                  variant="inline"
                  perspective={$recapSwapCameras ? 'secondary' : 'primary'}
                  onChange={(layout) => recapSwapCameras.set(layout === 'secondary')}
                />
              </div>
            {/if}
            <div class="memory-source-summary" role="status">
              {#if memoryScanPending}
                <span class="scan-label"><Loader2 size={14} class="motion-safe:animate-spin" aria-hidden="true" /> Checking selected photos…</span>
                <Skeleton width="min(55%, 200px)" />
              {:else if memoryScanFailed}
                Could not check the selected photos.
                <button type="button" class="btn btn-secondary btn-sm" on:click={() => checkMemorySource(selectedRecapPhotos, $recapPhotos)}>Check again</button>
              {:else if memorySource}
                {memorySource.entryCount.toLocaleString()} {memorySource.entryCount === 1 ? 'photo' : 'photos'} ready
                {#if memorySource.portraitFallbackCount} · {memorySource.portraitFallbackCount.toLocaleString()} using a portrait view{/if}
                {#if memorySource.landscapeFitCount} · {memorySource.landscapeFitCount.toLocaleString()} landscape fit to frame{/if}
                {#if memorySource.unreadableCount} · {memorySource.unreadableCount.toLocaleString()} unreadable{/if}
              {/if}
            </div>
          </div>
        {:else if $toolkitConfig.outputPath}
          <div class="toolkit-source-suggestion">
            <div class="suggestion-header">
              <div class="suggestion-left">
                <Sparkles size={13} class="text-purple-400" />
                <span class="suggestion-title">Processed photos found</span>
              </div>
              <span class="suggestion-path tabular-nums text-muted">{$toolkitConfig.outputPath}</span>
            </div>
            <div class="suggestion-actions">
              <span class="suggestion-label">Choose a folder</span>
              <button
                type="button"
                class="quick-pill-btn"
                class:active={$recapperConfig.inputFolder.endsWith('combined') && !$recapperConfig.inputFolder.endsWith('combined_reversed')}
                on:click={() => selectToolkitFolder('combined')}
                title="Use Picture-in-Picture composite photos"
              >
                combined/
              </button>
              <button
                type="button"
                class="quick-pill-btn"
                class:active={$recapperConfig.inputFolder.endsWith('singles')}
                on:click={() => selectToolkitFolder('singles')}
                title="Use single photos"
              >
                singles/
              </button>
              {#if $toolkitConfig.createReversed}
                <button
                  type="button"
                  class="quick-pill-btn"
                  class:active={$recapperConfig.inputFolder.endsWith('combined_reversed')}
                  on:click={() => selectToolkitFolder('combined_reversed')}
                  title="Use reversed perspective photos"
                >
                  combined_reversed/
                </button>
              {/if}
              <button
                type="button"
                class="quick-pill-btn"
                class:active={$recapperConfig.inputFolder === $toolkitConfig.outputPath}
                on:click={() => selectToolkitFolder('root')}
                title="Use root output folder (auto-discovers subfolders)"
              >
                Root Folder
              </button>
            </div>
          </div>
        {/if}

        {#if !$recapPhotos.length}
        <FilePicker
          id="recapper-input-folder"
          label="Input images folder"
          placeholder="Select folder containing your processed BeReal photos..."
          isDirectory={true}
          dialogTitle="Select processed images folder"
          required={true}
          accentColor="purple"
          isMissing={missingInputFolder}
          bind:value={$recapperConfig.inputFolder}
        />

        {#if $recapperConfig.inputFolder.trim()}
          <div class="folder-status" class:folder-warning={folderStatus?.error}
            class:folder-rechecked={retryFinished}>
            <div class="folder-status-icon" aria-hidden="true">
              {#if folderLoading}
                <Loader2 size={17} class="motion-safe:animate-spin" />
              {:else}
                <FolderSearch size={17} />
              {/if}
            </div>
            <div role="status" class="folder-status-copy">
              {#if folderLoading || !folderStatus}
                <strong>{folderStatus?.error ? 'Rechecking folder…' : 'Checking folder…'}</strong>
                <Skeleton width="min(60%, 180px)" />
                <Skeleton width="min(42%, 130px)" />
              {:else if folderStatus.error === 'empty'}
                <strong>No readable photos</strong>
                <span>Choose a folder containing photos.</span>
              {:else if folderStatus.error === 'unreadable'}
                <strong>{folderStatus.retried ? 'Folder still unavailable' : 'Could not read this folder'}</strong>
                <span>Check that the folder is available, or choose another folder.</span>
              {:else if folderStatus.metadata}
                <strong>{folderStatus.metadata.entryCount.toLocaleString()} {folderStatus.metadata.entryCount === 1 ? 'photo' : 'photos'} found</strong>
                {#if folderStatus.metadata.landscapeFitCount}
                  <span>{folderStatus.metadata.landscapeFitCount.toLocaleString()} landscape fit to frame</span>
                {/if}
                {#if folderStatus.metadata.unreadableCount}
                  <span>{folderStatus.metadata.unreadableCount.toLocaleString()} unreadable photos skipped</span>
                {/if}
              {/if}
            </div>
            <span class="sr-only" role="status">
              {#if retryFinished && !folderLoading}Folder check complete.{/if}
            </span>
            {#if !folderLoading && folderStatus?.error}
              <button type="button" class="btn btn-secondary btn-sm folder-retry"
                on:click={() => {
                  if (folderStatus?.error && !folderStatus.pending) void handleFolderScan($recapperConfig.inputFolder);
                }}>
                <span class="folder-retry-icon" aria-hidden="true">
                  <RefreshCw size={13} />
                </span>
                Check again
              </button>
            {/if}
          </div>
        {/if}

        {/if}

        <FilePicker
          id="recapper-music-path"
          label="Soundtrack audio file"
          placeholder="Select audio track (MP3, WAV, M4A, AAC, FLAC, OGG)..."
          isDirectory={false}
          fileExtensions={['mp3', 'wav', 'm4a', 'aac', 'flac', 'ogg']}
          dialogTitle="Select soundtrack audio"
          required={true}
          accentColor="purple"
          isMissing={missingMusicPath}
          bind:value={$recapperConfig.musicPath}
        />

        {#if trackTarget && !folderLoading && !memoryScanPending && !soundtrackLoading && (!soundtrackPath || (beatMode && !beatPlan?.capacity && (beatPlan || planFailed || !audioStatus?.analysis)))}
          <p class="track-target text-secondary text-sm" role="status">
            {#if trackTarget.exceedsLimit}
              At this pace, {pacingPhotoCount.toLocaleString()} photos need more than two hours. Try fewer photos or a faster pace.
            {:else}
              For {pacingPhotoCount.toLocaleString()} {pacingPhotoCount === 1 ? 'photo' : 'photos'}, aim for
              <strong>about {formatRecapDuration(trackTarget.seconds)} of music</strong>
              {#if trackTarget.tempo}
                at {trackTarget.tempo} BPM ({trackTarget.beats} {trackTarget.beats === 1 ? 'beat' : 'beats'} per photo).
              {:else}
                at one second per photo.
              {/if}
              {#if trackTarget.outsideRange}Adjust the video length limits to use this target.{/if}
            {/if}
          </p>
        {/if}

        {#if soundtrackPath}
          <div class="soundtrack-info text-sm">
            <SoundtrackWaveform analysis={audioStatus?.analysis} loading={soundtrackLoading} progress={beatMode ? audioStatus?.progress ?? 0 : undefined}>
              <div slot="error" class="soundtrack-error">
                <span role="status">Could not read this soundtrack.</span>
                <button type="button" class="btn btn-secondary btn-sm" on:click={() => loadWaveform(soundtrackPath, beatMode, true)}>Retry audio</button>
              </div>
            </SoundtrackWaveform>
            {#if beatMode && beatPlan && audioStatus?.analysis}
              {@const analysis = audioStatus.analysis}
              <section class="beat-guide" aria-busy={planPending} aria-label="Beat Sync photo suggestions">
                <div class="beat-summary">
                  <strong>{analysis.beatDetector ?? 'Beat Sync'}{analysis.bpm ? ' · ' + analysis.bpm + ' BPM' : ''}</strong>
                  {#if choice}
                    <button type="button" class="btn btn-secondary btn-sm" on:click={() => choice = undefined}>Use all {availableCount.toLocaleString()}</button>
                  {/if}
                </div>
                {#if beatPlan.capacity && analysis.bpm}
                  <p>{pacingPhotoCount.toLocaleString()} photos selected · {formatRecapDuration(planDuration ?? analysis.duration)} video</p>
                  <div class="beat-options">
                    {#each paceOptions as option}
                      <button type="button" class="btn btn-secondary btn-sm"
                        aria-pressed={pacingPhotoCount === option.count}
                        disabled={preparing || planPending || availableCount < option.count || option.count === pacingPhotoCount}
                        on:click={() => reviewPhotos(option.count)}>
                        <strong>{option.label} · {option.count.toLocaleString()} photos</strong>
                        <span>{option.beats === 0.5 ? '½' : option.beats} {option.beats > 1 ? 'beats' : 'beat'} · {option.interval.toFixed(2)} s/photo</span>
                        {#if availableCount > 2}<span>≈ {formatRecapDuration(option.music)} of music for all {availableCount.toLocaleString()}</span>{/if}
                      </button>
                    {/each}
                  </div>
                  <p>Estimates include both holds. Choose a smaller set to review it, or keep all photos with flexible cuts.</p>
                {/if}
                {#if availableCount >= 2}
                  <div class="beat-summary">
                    <button type="button" class="btn btn-secondary btn-sm" disabled={preparing}
                      on:click={() => reviewPhotos(pacingPhotoCount)}>{preparing ? 'Preparing photos…' : 'Review photos'}</button>
                    <span>{pacingPhotoCount.toLocaleString()} of {availableCount.toLocaleString()} selected</span>
                  </div>
                {/if}
                {#if reviewError}<p role="alert" class="beat-sync-warn">{reviewError}</p>{/if}
                {#if beatPlan.conflict || beatPlan.fallbackReason}<p class="beat-sync-warn">{beatPlan.conflict ?? beatPlan.fallbackReason}</p>{/if}
                <div class="beat-summary">
                  <span>Prefer a different pace for all photos?</span>
                  <button type="button" class="btn btn-secondary btn-sm" on:click={showPacing}>View pacing options ↓</button>
                </div>
              </section>
            {:else if beatMode && (soundtrackLoading || (audioStatus?.analysis && planDuration && !planFailed))}
              <BeatGuideLoading />
            {:else if hasPacingSource && !beatMode}
              <PhotoPace {pacing} count={pacingPhotoCount}
                loading={soundtrackLoading || folderLoading || memoryScanPending}
                longestTrack={Math.max(maxMinimumVideoLength, audioStatus?.analysis?.duration ?? 0)} />
            {/if}
          </div>
        {/if}

        <FilePicker
          id="recapper-output-path" saveAs
          label="Output video destination (.mp4)"
          placeholder="Choose destination path for the rendered MP4..."
          isDirectory={false}
          fileExtensions={['mp4']}
          dialogTitle="Save recap video"
          required={true}
          accentColor="purple"
          isMissing={missingOutputPath}
          value={videoPath} on:change={event => selectVideoPath(event.detail)}
        />
        <p class="text-secondary text-sm">Suggested names use photo dates and the soundtrack. Matching names get a number. Enter a custom name to keep it fixed.</p>
      </section>

      <!-- 2. Date Range & Timeline Filter -->
      {#if !$recapPhotos.length}
      <DateRangePicker
        title="Date range & timeline filter"
        loading={folderLoading}
        reserveTimeline={Boolean($recapperConfig.inputFolder.trim())}
        accentColor="purple"
        histogram={recapperArchiveMeta?.monthlyHistogram ?? []}
        minDate={recapperArchiveMeta?.earliestDate?.slice(0, 10) ?? ''}
        maxDate={recapperArchiveMeta?.latestDate?.slice(0, 10) ?? ''}
        totalCount={recapperArchiveMeta?.entryCount ?? 0}
        bind:startDate={$recapperConfig.dateRangeStart}
        bind:endDate={$recapperConfig.dateRangeEnd}
        bind:selectedCount={selectedMemoriesCount}
      />
      {/if}

      <!-- 3. Typography & Overlays -->
      <section class="card section-card" id="recap-overlays" aria-labelledby="recap-overlays-title">
        <div class="section-title-row">
          <Type size={18} class="text-purple-400" />
          <h2 id="recap-overlays-title" class="title-sm">Typography &amp; overlays</h2>
        </div>

        <div class="typography-grid">
          <div class="font-family-field">
            <FontPicker label="Font family" bind:selectedPath={$recapperConfig.fontPath} />
          </div>

          <FontSizePicker
            label="Maximum text size"
            bind:value={$recapperConfig.fontSize}
          />

          <Stepper showSlider
            label="Shadow offset"
            bind:value={$recapperConfig.shadowStrength}
            min={0}
            max={35}
            step={2}
            unit="px"
            presets={[
              { label: 'Off', value: 0 },
              { label: 'Low', value: 4 },
              { label: 'Med', value: 12 },
              { label: 'High', value: 24 },
            ]}
            accentColor="violet"
          />

          <div class="caption-colors">
            <CaptionColorPicker label="Text color" defaultValue={defaultRecapperConfig.textColor} bind:value={$recapperConfig.textColor} />
            <CaptionColorPicker label="Outline color" defaultValue={defaultRecapperConfig.outlineColor} bind:value={$recapperConfig.outlineColor} />
          </div>

          <Stepper showSlider
            label="Outline width"
            bind:value={$recapperConfig.outlineWidth}
            min={0}
            max={20}
            step={1}
            unit="px"
            presets={[
              { label: 'Off', value: 0 },
              { label: 'Thin', value: 4 },
              { label: 'Thick', value: 10 },
            ]}
            accentColor="violet"
          />
        </div>

        <div class="divider"></div>

        <!-- Date Overlay Section -->
        <div class="overlay-section">
          <Toggle
            label="Display date stamp"
            description="Overlays formatted capture timestamp onto recap slides"
            tooltip="Renders the authentic post capture date with custom typography on each photo frame."
            icon={Calendar}
            bind:checked={$recapperConfig.dateEnabled}
            accentColor="violet"
          />

          {#if $recapperConfig.dateEnabled}
            <div class="sub-options-box" transition:slide={{ duration: prefersReducedMotion.current ? 0 : 180 }}>
              <div class="overlay-options-grid date-options-grid">
                <div class="date-format-fields">
                  <!-- Format Presets -->
                  <div class="field-group">
                    <span class="label">Date format presets</span>
                    <div class="presets-wrap">
                      {#each DATE_PRESETS as p}
                        <button
                          type="button"
                          class="preset-pill"
                          class:active={$recapperConfig.dateFormat === p.format}
                          aria-pressed={$recapperConfig.dateFormat === p.format}
                          on:click={() => ($recapperConfig.dateFormat = p.format)}
                        >
                          {p.label}
                        </button>
                      {/each}
                    </div>
                  </div>

                  <!-- Token Inserters -->
                  <div class="field-group">
                    <div class="tokens-header">
                      <span class="label">Insert format tokens at the cursor</span>
                      <button type="button" class="btn-token-reset" on:click={resetDateFormat}>
                        <RotateCcw size={11} /> Reset Pattern
                      </button>
                    </div>
                    <div class="tokens-wrap">
                      {#each DATE_TOKENS as tok}
                        <button
                          type="button"
                          class="token-btn"
                          on:click={() => insertToken(tok.token)}
                          title="Insert {tok.token} at cursor position"
                        >
                          <Plus size={11} class="text-purple-400" />
                          <span>{tok.label}</span>
                          <code class="token-code">{tok.token}</code>
                        </button>
                      {/each}
                    </div>
                  </div>

                  <div class="field-group">
                    <label for="date-fmt-input" class="label">Custom pattern</label>
                    <input
                      id="date-fmt-input"
                      class:custom-pattern-active={!DATE_PRESETS.some((preset) => preset.format === $recapperConfig.dateFormat)}
                      type="text"
                      class="input-text tabular-nums"
                      bind:this={customPatternInput}
                      bind:value={$recapperConfig.dateFormat}
                      placeholder="%d %B %Y"
                    />
                    <div class="token-preview">
                      <Sparkles size={11} class="text-purple-400" />
                      <span>Preview: </span>
                      <strong class="text-purple-300 tabular-nums">{formatSampleDate($recapperConfig.dateFormat)}</strong>
                    </div>
                  </div>
                </div>

                <!-- Visual Screen position Selector -->
                <div class="field-group">
                  <span class="label">Screen position</span>
                  <div class="pos-visual-grid">
                    {#each [
                      { id: 'BottomCenter', label: 'Bottom Center', desc: 'Default baseline' },
                      { id: 'BottomLeft', label: 'Bottom Left', desc: 'Lower-left' },
                      { id: 'BottomRight', label: 'Bottom Right', desc: 'Lower-right' },
                      { id: 'TopRight', label: 'Top Right', desc: 'Header angle' },
                    ] as pos}
                      <button
                        type="button"
                        class="pos-card-btn"
                        class:active={$recapperConfig.datePosition === pos.id}
                        on:click={() => ($recapperConfig.datePosition = pos.id as import('$lib/types').TextPosition)}
                      >
                        <div class="pos-mini-screen">
                          <div class="screen-pip-hint"></div>
                          <div class="pos-screen-dot pos-dot-{pos.id.toLowerCase()}"></div>
                        </div>
                        <div class="pos-card-info">
                          <span class="pos-card-title">{pos.label}</span>
                          <span class="pos-card-desc">{pos.desc}</span>
                        </div>
                      </button>
                    {/each}
                  </div>
                </div>
              </div>
            </div>
          {/if}
        </div>

        <div class="divider"></div>

        <!-- Location Overlay Section -->
        <div class="overlay-section">
          <Toggle
            label="Display location"
            description="Reverse geocodes GPS coordinates into readable city and country names"
            tooltip="Looks up location coordinates from photo EXIF tags and displays formatted location text."
            icon={MapPin}
            bind:checked={$recapperConfig.locationEnabled}
            accentColor="emerald"
          />

          {#if $recapperConfig.locationEnabled}
            <div class="sub-options-box" transition:slide={{ duration: prefersReducedMotion.current ? 0 : 180 }}>
              <div class="overlay-options-grid location-options-grid">
                <!-- Visual Geocoding Engine Selector -->
                <div class="field-group">
                  <span class="label">Geocoding service</span>
                  <div class="geo-service-grid">
                    <button
                      type="button"
                      class="geo-service-btn"
                      class:active={$recapperConfig.geocodingMode === 'Nominatim'}
                      aria-pressed={$recapperConfig.geocodingMode === 'Nominatim'}
                      on:click={() => ($recapperConfig.geocodingMode = 'Nominatim')}
                    >
                      <div class="geo-icon-circle icon-cloud">
                        <Cloud size={16} />
                      </div>
                      <div class="geo-btn-titles">
                        <span class="geo-btn-title">Nominatim OpenStreetMap</span>
                        <span class="geo-btn-sub">Sends GPS coordinates to OpenStreetMap for neighborhood and street detail</span>
                      </div>
                    </button>

                    <button
                      type="button"
                      class="geo-service-btn"
                      class:active={$recapperConfig.geocodingMode === 'Offline'}
                      aria-pressed={$recapperConfig.geocodingMode === 'Offline'}
                      on:click={() => ($recapperConfig.geocodingMode = 'Offline')}
                    >
                      <div class="geo-icon-circle icon-db">
                        <Database size={16} />
                      </div>
                      <div class="geo-btn-titles">
                        <span class="geo-btn-title">Offline database</span>
                        <span class="geo-btn-sub">Finds the nearest known town or city locally</span>
                      </div>
                    </button>
                  </div>
                </div>

                <!-- Visual Stack Order Selector -->
                <div class="field-group">
                  <span class="label">Location order</span>
                  <div class="stack-order-grid">
                    <button
                      type="button"
                      class="stack-order-btn"
                      class:active={$recapperConfig.locationPosition === 'BelowDate'}
                      aria-pressed={$recapperConfig.locationPosition === 'BelowDate'}
                      on:click={() => ($recapperConfig.locationPosition = 'BelowDate')}
                    >
                      <div class="stack-preview-box">
                        <span class="stack-pill pill-date">25 August 2026</span>
                        <span class="stack-pill pill-loc">📍 London, United Kingdom</span>
                      </div>
                      <div class="stack-btn-titles">
                        <span class="stack-btn-title">Below date (default)</span>
                        <span class="stack-btn-sub">Date on top, location underneath</span>
                      </div>
                    </button>

                    <button
                      type="button"
                      class="stack-order-btn"
                      class:active={$recapperConfig.locationPosition === 'AboveDate'}
                      aria-pressed={$recapperConfig.locationPosition === 'AboveDate'}
                      on:click={() => ($recapperConfig.locationPosition = 'AboveDate')}
                    >
                      <div class="stack-preview-box">
                        <span class="stack-pill pill-loc">📍 London, United Kingdom</span>
                        <span class="stack-pill pill-date">25 August 2026</span>
                      </div>
                      <div class="stack-btn-titles">
                        <span class="stack-btn-title">Above date</span>
                        <span class="stack-btn-sub">Location on top, date underneath</span>
                      </div>
                    </button>
                  </div>
                </div>
              </div>

              {#if $recapperConfig.geocodingMode === 'Offline'}
                {#if geoError}<p class="text-sm text-secondary" role="status">{geoError}</p>{/if}
                <!-- Status & Download Card for Ultra Detailed Database -->
                {#if $isDownloadingGeoDb}
                  <div class="geo-download-card card">
                    <div class="geo-download-head">
                      <div class="geo-download-title-row">
                        <Loader2 size={16} class="animate-spin text-amber-400" />
                        <span class="font-bold text-white text-sm">Downloading offline location data…</span>
                      </div>
                      <span class="badge badge-yellow tabular-nums text-xs">
                        {$downloadGeoDbProgress ? `${$downloadGeoDbProgress.percentage.toFixed(2)}%` : 'Connecting...'}
                      </span>
                    </div>

                    <p class="text-xs text-secondary">
                      {$downloadGeoDbProgress?.status || 'Connecting to GeoNames server (~12.5 MB)...'}
                    </p>

                    <div class="geo-download-track">
                      <div
                        class="geo-download-fill"
                        style="width: {Math.min(Math.max($downloadGeoDbProgress?.percentage || 5, 0), 100)}%;"
                      ></div>
                    </div>

                    <div class="geo-download-meta tabular-nums text-xs text-muted">
                      {#if $downloadGeoDbProgress}
                        <span>{($downloadGeoDbProgress.bytesDownloaded / 1048576).toFixed(1)} MB / {($downloadGeoDbProgress.totalBytes / 1048576).toFixed(1)} MB</span>
                        <span>&bull;</span>
                        <span>{$downloadGeoDbProgress.speedMbps.toFixed(1)} MB/s</span>
                      {:else}
                        <span>Initializing stream...</span>
                      {/if}
                    </div>
                  </div>
                {:else if $offlineGeoDbStatus?.isInstalled}
                  <div class="geo-installed-card card">
                    <div class="installed-left">
                      <div class="installed-icon-circle">
                        <CheckCircle size={16} class="text-emerald-400" />
                      </div>
                      <div class="installed-titles">
                        <div class="installed-title-row">
                          <span class="font-bold text-white text-sm">Offline location data ready</span>
                          <span class="badge badge-success tabular-nums text-xs">200,000+ Towns &amp; Villages</span>
                        </div>
                        <span class="text-xs text-muted tabular-nums">
                          {((($offlineGeoDbStatus?.fileSizeBytes) || 0) / 1048576).toFixed(1)} MB on disk &bull; Sub-millisecond lookup &bull; 100% Offline
                        </span>
                      </div>
                    </div>
                    <button
                      type="button"
                      class="btn btn-ghost btn-xs text-muted hover:text-white"
                      on:click={handleDownloadGeoDb}
                      title="Update or re-download dataset"
                    >
                      <RotateCcw size={12} />
                      <span>Re-download</span>
                    </button>
                  </div>
                {:else}
                  <div class="geo-prompt-card card">
                    <div class="geo-prompt-left">
                      <div class="geo-prompt-icon-circle">
                        <HardDrive size={18} class="text-amber-400" />
                      </div>
                      <div class="geo-prompt-titles">
                        <div class="geo-prompt-title-row">
                          <span class="font-bold text-white text-sm">Offline location data required</span>
                          <span class="badge badge-yellow tabular-nums text-xs">~12.5 MB</span>
                        </div>
                        <p class="text-xs text-secondary">
                          Download the Ultra Detailed GeoNames dataset (200,000+ towns &amp; villages) for instant offline reverse geocoding.
                        </p>
                      </div>
                    </div>

                    <button
                      type="button"
                      class="btn btn-accent-yellow btn-sm flex-shrink-0"
                      on:click={handleDownloadGeoDb}
                    >
                      <Download size={14} />
                      <span>Download offline database (~12.5 MB)</span>
                    </button>
                  </div>
                {/if}
              {/if}

              <RuleEditor bind:rules={$recapperConfig.locationRules} />
            </div>
          {/if}
        </div>
      </section>

      <!-- 4. Pacing & Timing Settings -->
      <section class="card section-card" id="recap-pacing" aria-labelledby="recap-pacing-title">
        <div class="section-title-row">
          <Activity size={18} class="text-sky-400" />
          <h2 id="recap-pacing-title" class="title-sm">Speed &amp; pacing</h2>
        </div>

        <!-- Speed Mode Cards Grid with Inline Sparklines -->
        <div class="speed-modes-grid">
          {#each SPEED_MODES as m}
            <button
              type="button"
              class="speed-mode-card"
              class:active={$recapperConfig.speedMode === m.id}
              aria-pressed={$recapperConfig.speedMode === m.id}
              on:click={() => ($recapperConfig.speedMode = m.id)}
            >
              <div class="mode-head">
                <span class="mode-name">{m.name}</span>
                {#if $recapperConfig.speedMode === m.id}
                  <span class="active-dot" transition:fade={{ duration: prefersReducedMotion.current ? 0 : 140 }}></span>
                {/if}
              </div>
              <span class="mode-desc text-secondary">{m.desc}</span>
              <div class="mode-sparkline-wrap">
                <SpeedCurvePreview mode={m.id}
                  waveform={m.id === 'Beat' ? soundtrackLevels : undefined}
                  trackDuration={audioStatus?.analysis?.duration}
                  videoDuration={planDuration} />
              </div>
            </button>
          {/each}
        </div>

        <!-- Animated Timeline Preview for the Selected Mode with Start & End Padding -->
        <div class="timeline-preview-card">
          <SpeedCurvePreview
            mode={$recapperConfig.speedMode}
            animated={true}
            count={15}
            startPadding={planStart}
            endPadding={planEnd}
            trackDuration={audioStatus?.analysis?.duration}
            photoDurations={planPending ? undefined : beatPlan?.durations}
            paceName={paceOptions.find(option => option.count === pacingPhotoCount)?.label}
            bpm={beatPlan?.fallbackReason ? undefined : audioStatus?.analysis?.bpm}
            waveform={soundtrackLevels}
            videoDuration={planDuration}
          />
          {#if beatMode && soundtrackLoading}
            <BeatProgress value={audioStatus?.progress ?? 0} />
          {:else if beatMode}
            <p class="beat-sync-hint" class:beat-sync-warn={!!beatPlan?.fallbackReason || !!beatPlan?.conflict || planFailed} role="status">
              <Music size={14} aria-hidden="true" />
              <span>{planFailed ? 'Timing preview unavailable.'
                : beatPlan?.conflict ?? beatPlan?.fallbackReason ?? (beatPlan?.durations.length && pacingPhotoCount > 1
                  ? beatPlan.wholeCuts + ' on beat · ' + beatPlan.halfCuts + ' on half beats · ' + (pacingPhotoCount - 1 - beatPlan.wholeCuts - beatPlan.halfCuts) + ' other cuts'
                  : audioStatus?.analysis && pacingPhotoCount > 1 ? 'Updating timing…' : 'Choose a soundtrack and at least two photos to preview Beat Sync.')}</span>
            </p>
          {/if}
        </div>

        <div class="pacing-controls">
          <div class="pacing-fields">
            <Stepper showSlider
              label="Start hold duration"
              bind:value={$recapperConfig.startPadding}
              min={0}
              max={10}
              step={0.5}
              unit="s"
              presets={[
                { label: 'Off', value: 0 },
                { label: '1.5s', value: 1.5 },
                { label: '3s', value: 3 },
                { label: '5s', value: 5 },
              ]}
              accentColor="cyan"
            />

            <Stepper showSlider
              label="End hold duration"
              bind:value={$recapperConfig.endPadding}
              min={0}
              max={10}
              step={0.5}
              unit="s"
              presets={[
                { label: 'Off', value: 0 },
                { label: '1.5s', value: 1.5 },
                { label: '3s', value: 3 },
                { label: '5s', value: 5 },
              ]}
              accentColor="cyan"
            />
          </div>

          <div class="pacing-fields">
            <Stepper showSlider
              label="Minimum video length"
              bind:value={$recapperConfig.minDurationSecs}
              min={0}
              max={maxMinimumVideoLength}
              step={5}
              unit="s"
              presets={[
                { label: 'Auto', value: 0 },
                { label: '15s', value: 15 },
                { label: '30s', value: 30 },
                { label: '60s', value: 60 },
              ]}
              accentColor="violet"
            />

            <Stepper showSlider
              label="Maximum video length"
              bind:value={$recapperConfig.maxDurationSecs}
              min={0}
              max={600}
              step={5}
              unit="s"
              presets={[
                { label: 'Full Track', value: 0 },
                { label: '30s', value: 30 },
                { label: '60s', value: 60 },
                { label: '120s', value: 120 },
              ]}
              accentColor="violet"
            />
          </div>

          <div class="field-group">
            <span class="label">Framerate</span>
            <div class="fps-pills">
              {#each [24, 30, 60] as fpsVal}
                <button
                  type="button"
                  class="fps-pill"
                  class:active={$recapperConfig.fps === fpsVal}
                  aria-pressed={$recapperConfig.fps === fpsVal}
                  on:click={() => ($recapperConfig.fps = fpsVal)}
                >
                  {fpsVal} FPS
                </button>
              {/each}
            </div>
          </div>
        </div>

        {#if beatMode}
          <div class="photo-limits">
            <button type="button" class="limit-toggle" aria-expanded={showPhotoLimits}
              aria-controls="beat-photo-limits" on:click={() => showPhotoLimits = !showPhotoLimits}>
              <span>Photo length limits</span>
              <span class="limit-summary">
                {#if limits.min && limits.max}{limits.min}–{limits.max} s
                {:else if limits.min}Min {limits.min} s
                {:else if limits.max}Max {limits.max} s
                {:else}Off{/if}
              </span>
              <ChevronDown size={16} aria-hidden="true" />
            </button>
            <div id="beat-photo-limits" hidden={!showPhotoLimits}>
              <p>Limits apply between holds. Set either limit to zero to turn it off.</p>
              <div class="limit-fields">
                <Stepper showSlider label="Minimum photo length" bind:value={$recapperConfig.minPhotoSecs}
                  min={0} max={5} step={0.05} unit="s" presets={[{label:'Off', value:0}, {label:'0.25s', value:0.25}, {label:'0.5s', value:0.5}]} />
                <Stepper showSlider label="Maximum photo length" bind:value={$recapperConfig.maxPhotoSecs}
                  min={0} max={10} step={0.05} unit="s" presets={[{label:'Off', value:0}, {label:'1s', value:1}, {label:'2s', value:2}]} />
              </div>
            </div>
          </div>
        {/if}
      </section>
    </div>

    <!-- Right Column: Live Updating Preview Mockup -->
    <section class="preview-column" bind:this={previewPanel} tabindex="-1" aria-label="Recap preview">
      <div class="card preview-sticky-card">
        <div class="preview-header">
          <div>
            <div class="title-group">
              <span class="preview-dot"></span>
              <span class="title-sm font-semibold">Live preview</span>
            </div>
            <p class="bereal-preview-caption">{visiblePhotoPreview ? ($recapPhotos.length ? 'Sample from your selected photos' : 'First readable photo in the folder') : previewPending ? 'Loading preview…' : 'Caption and framing example'}{#if visiblePhotoPreview && $recapperConfig.locationEnabled} · Sample location{/if}</p>
          </div>
        </div>

        <div class="bereal-preview-frame" style:aspect-ratio={$recapperConfig.resolution.join(' / ')}>
          <div class="mockup-screen" aria-busy={previewPending}>
            <div class="simulated-photo">
              {#if visiblePhotoPreview}
                {#key visiblePhotoPreview.url}
                <img in:fade={{ duration: prefersReducedMotion.current ? 0 : 160 }} class="recap-source-preview" class:fit-landscape={visiblePhotoPreview.fitLandscape}
                  src={visiblePhotoPreview.url} alt="Recap sample" />
                {/key}
              {:else if previewPending}
                <Skeleton height="100%" />
                <span class="bereal-preview-inset pending-inset" aria-hidden="true"></span>
              {:else}
              <!-- Primary Background Camera Badge (dynamically positioned to avoid text overlay clipping) -->
              <div
                class="camera-badge badge-primary"
                class:badge-pos-top-right={$recapperConfig.datePosition !== 'TopRight'}
                class:badge-pos-bottom-left={$recapperConfig.datePosition === 'TopRight'}
                title="Landscape & Environment (Main Camera)"
              >
                <Mountain size={13} class="badge-icon text-sky-300" />
              </div>

              <!-- Secondary PIP in top-left -->
              <div class="simulated-pip bereal-preview-inset">
                <div class="pip-lens-circle"></div>
                <div class="camera-badge badge-secondary" title="Person Silhouette (Selfie)">
                  <User size={13} class="badge-icon text-purple-300" />
                </div>
              </div>

              {/if}
              {#if visiblePhotoPreview || !previewPending}
                <RecapTextPreview config={$recapperConfig} sampleTimestamp={previewTimestamp} location={sampleLocation}
                  bind:usedFallbackFont={previewUsedFallbackFont} />
              {/if}
            </div>
          </div>
        </div>

        {#if previewUsedFallbackFont}
          <p class="bereal-preview-caption" role="status">The selected font could not load. Captions will use Inter.</p>
        {/if}

        <!-- Generate Video Action Button -->
        <div class="action-footer preview-action-footer">
          <button
            type="button"
            class="btn btn-accent-violet btn-lg w-full"
            class:btn-disabled-look={!isConfigValid}
            disabled={waitingForName || sourceUnavailable || beatBlocked}
            on:click={handleStartRecapper}
          >
            <Play size={16} fill="currentColor" />
            <span>{waitingForName ? "Preparing filename…" : "Generate recap video"}</span>
          </button>
        </div>
      </div>
    </section>
  </div>
</div>


<BeatPhotoReview bind:open={reviewing} photos={candidates} initial={picked}
  apply={(photos) => {
    const selected = new Set(photos);
    picked = candidates.flatMap((photo, i) => selected.has(photo) ? [i] : []);
    choice = photos.length === availableCount ? undefined : { key: selectionKey, selection: $recapPhotos, photos, candidates, picked };
  }} />

<style>
  .custom-pattern-active {
    border-color: var(--accent-recap);
  }

  .beat-guide {
    display: grid;
    gap: 10px;
    padding: 14px;
    background: var(--bg-input);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-lg);
    color: var(--text-secondary);
    line-height: 1.5;
    font-variant-numeric: tabular-nums;
  }
  .beat-guide strong { color: var(--text-main); font-weight: 600; }
  .beat-summary { display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 8px; }
  .beat-options { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 8px; }
  .beat-options button:disabled { opacity: 1 !important; background: transparent !important; cursor: default !important; }
  .beat-options button:disabled:not([aria-pressed="true"]) strong { color: var(--text-secondary); }
  .beat-options button { text-align: center; min-width: 0; height: auto; flex-direction: column; gap: 2px; padding: 10px 6px; white-space: normal; }
  .beat-options button span { font-size: var(--text-xs); color: var(--text-secondary); font-weight: 400; }
  .beat-options button[aria-pressed="true"] { opacity: 1; border-color: var(--status-success) !important; }
  .beat-guide .beat-sync-warn { color: var(--status-warning); }

  .track-target {
    line-height: 1.5;
    font-variant-numeric: tabular-nums;
  }

  .track-target strong {
    color: var(--text-main);
    font-weight: 600;
  }

  .soundtrack-info {
    container-type: inline-size;
    display: grid;
    gap: 14px;
    font-variant-numeric: tabular-nums;
    min-width: 0;
  }

  .soundtrack-error, .scan-label {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: center;
    gap: 6px 10px;
  }

  .scan-label { justify-content: flex-start; }

  .memory-source-summary {
    min-block-size: 44px;
    align-content: center;
  }

  .memory-source-summary :global(.skeleton) { margin-top: 4px; }

  .config-view {
    --editor-accent: #e1c7ff;
    display: flex;
    flex-direction: column;
    gap: 14px;
    max-width: 1760px;
    margin-inline: auto;
    padding-bottom: 28px;
  }

  .main-layout {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(280px, min(34%, 400px));
    gap: var(--workspace-gap);
    align-items: start;
  }

  .form-column {
    display: flex;
    flex-direction: column;
    gap: 16px;
    min-width: 0;
  }

  .section-card {
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: clamp(15px, 2vw, 30px);
    background: #111116;
  }

  .section-title-row h2 { font-size: var(--type-section); }

  .memory-source {
    display: grid;
    gap: 12px;
    padding: 12px;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-md);
    background: #0d0d10;
  }

  .memory-source-heading,
  .memory-source-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 10px;
  }

  .memory-source-label {
    display: grid;
    flex: 1;
    gap: 2px;
    min-inline-size: 115px;
  }

  .memory-source-label span,
  .memory-source-summary {
    color: var(--text-secondary);
    font-size: var(--text-sm);
  }

  .recap-camera-choice {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 6px;
    color: var(--text-secondary);
    font-size: var(--text-sm);
  }

  .folder-status {
    display: flex;
    flex-wrap: wrap;
    align-content: center;
    align-items: center;
    gap: 8px 10px;
    min-block-size: 100px;
    margin-top: -6px;
    padding: 10px 12px;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-md);
    background: #0d0d10;
  }

  .folder-status-icon {
    display: grid;
    place-items: center;
    inline-size: 32px;
    block-size: 32px;
    flex: none;
    border-radius: var(--radius-sm);
    background: #1c1b22;
    color: var(--text-secondary);
  }

  .folder-status-copy {
    display: grid;
    gap: 2px;
    flex: 1 1 min(100% - 42px, 210px);
    min-inline-size: 0;
    font-size: var(--text-sm);
  }

  .folder-status-copy span {
    color: var(--text-secondary);
  }

  .folder-warning {
    border-color: rgb(251 191 36 / 22%);
    background: rgb(251 191 36 / 5%);
  }

  .folder-warning .folder-status-icon {
    background: rgb(251 191 36 / 12%);
    color: #fbbf24;
  }

  .folder-retry {
    margin-inline-start: auto;
  }

  .folder-retry-icon {
    display: grid;
    inline-size: 13px;
    place-items: center;
  }

  @media (prefers-reduced-motion: no-preference) {
    .folder-warning.folder-rechecked {
      animation: confirm-folder-check 750ms ease-out;
    }

  }

  @keyframes confirm-folder-check {
    from { border-color: rgb(251 191 36 / 52%); }
  }

  .section-title-row {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  #recap-overlays {
    container-type: inline-size;
  }

  .typography-grid,
  .overlay-options-grid {
    display: grid;
    gap: 16px;
    align-items: start;
  }

  .date-format-fields {
    display: grid;
    gap: 14px;
    min-width: 0;
  }

  .font-family-field {
    min-width: 0;
  }

  .caption-colors {
    display: flex;
    flex-wrap: wrap;
    gap: 12px 20px;
  }

  @container (570px <= width < 960px) {
    .overlay-options-grid .pos-visual-grid {
      grid-template-columns: repeat(4, minmax(0, 1fr));
    }
  }

  @container (min-width: 630px) {
    .typography-grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
      column-gap: 24px;
    }

    .font-family-field {
      grid-column: 1 / -1;
      max-inline-size: 560px;
    }
  }

  @container (min-width: 960px) {
    .typography-grid {
      grid-template-columns: minmax(0, 1.4fr) repeat(2, minmax(0, 1fr));
    }

    .font-family-field {
      grid-column: auto;
    }

    .date-options-grid {
      grid-template-columns: minmax(0, 1.5fr) minmax(0, 1fr);
    }

    .location-options-grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }

    .overlay-options-grid {
      column-gap: 24px;
    }

    .overlay-options-grid > .field-group:last-child {
      padding-inline-start: 24px;
      border-inline-start: 1px solid var(--border-medium);
    }

  }

  #recap-pacing {
    container-type: inline-size;
  }

  .photo-limits {
    border-top: 1px solid var(--border-subtle);
    padding-top: 10px;
  }

  .limit-toggle {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    padding: 8px 6px;
    border: none;
    border-radius: var(--radius-sm);
    color: var(--text-secondary);
    font-size: var(--type-control);
    font-weight: 500;
    background: transparent;
    cursor: pointer;
  }

  .limit-toggle:hover { background: var(--bg-input); color: var(--text-main); }
  .limit-toggle:focus-visible { outline: 2px solid var(--accent-recap); }
  .limit-toggle[aria-expanded="true"] :global(svg) { transform: rotate(180deg); }
  .limit-summary { margin-left: auto; color: var(--text-main); font-variant-numeric: tabular-nums; }
  #beat-photo-limits p { margin: 0 6px 14px; font-size: var(--type-caption); color: var(--text-secondary); }
  .limit-fields { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 300px), 1fr)); gap: 16px 24px; }
  .pacing-controls {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 300px), 1fr));
    gap: 16px 24px;
    align-items: start;
  }

  .pacing-fields {
    display: grid;
    gap: 12px;
    min-width: 0;
  }

  .pacing-controls > :not(:first-child) {
    padding-block-start: 12px;
    border-block-start: 1px solid var(--border-subtle);
  }

  @container (min-width: 624px) {
    .pacing-controls > :nth-child(2) {
      position: relative;
      align-self: stretch;
      padding-block-start: 0;
      border-block-start: 0;
    }

    .pacing-controls > :nth-child(2)::before {
      content: '';
      position: absolute;
      inset-block: 0;
      inset-inline-start: -12px;
      border-inline-start: 1px solid var(--border-subtle);
    }

    .pacing-controls > :last-child {
      grid-column: 1 / -1;
    }
  }

  @container (min-width: 948px) {
    .pacing-controls > :last-child {
      grid-column: auto;
      position: relative;
      align-self: stretch;
      align-content: start;
      padding-block-start: 0;
      border-block-start: 0;
    }

    .pacing-controls > :last-child::before {
      content: '';
      position: absolute;
      inset-block: 0;
      inset-inline-start: -12px;
      border-inline-start: 1px solid var(--border-subtle);
    }
  }

  .field-group {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .field-group .label {
    font-size: var(--type-control);
    font-weight: 500;
  }

  .align-center-toggle {
    justify-content: center;
    padding-top: 18px;
  }

  .sub-options-box {
    background: #0e0e11;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-md);
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .overlay-section {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  /* Date Tokens & Presets */
  .presets-wrap {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .preset-pill {
    padding: 5px 10px;
    font-size: var(--type-support);
    font-weight: 500;
    color: var(--text-secondary);
    background: #15151b;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    cursor: pointer;
    transition: all var(--transition-fast);
  }

  .preset-pill:active { transform: scale(0.97); }
  .bereal-preview-frame { transition: aspect-ratio 200ms ease-out; }
  .preset-pill:hover {
    color: var(--text-main);
    background: #1e1e26;
    border-color: var(--border-medium);
  }

  .preset-pill.active {
    background: rgba(139, 92, 246, 0.2);
    color: #c084fc;
    border-color: rgba(139, 92, 246, 0.4);
  }

  .tokens-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  .btn-token-reset {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    background: transparent;
    border: none;
    font-size: var(--type-support);
    color: var(--text-muted);
    cursor: pointer;
  }

  .btn-token-reset:hover {
    color: var(--text-main);
  }

  .tokens-wrap {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .token-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 4px 8px;
    background: #15151c;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    font-size: var(--type-support);
    color: var(--text-secondary);
    cursor: pointer;
    transition: all var(--transition-fast);
  }

  .token-btn:hover {
    background: #1f1f28;
    color: var(--text-main);
    border-color: rgba(139, 92, 246, 0.35);
  }

  .token-code {
    font-variant-numeric: tabular-nums;
    font-size: var(--type-caption);
    background: #09090b;
    padding: 1px 4px;
    border-radius: 3px;
    color: #c084fc;
  }

  .token-preview {
    display: flex;
    align-items: center;
    gap: 5px;
    font-size: var(--type-support);
    color: var(--text-muted);
    margin-top: 4px;
  }



  /* Offline Geocoding Dataset Cards */
  .geo-download-card {
    display: flex;
    flex-direction: column;
    gap: 10px;
    background: #14141d;
    border: 1px solid rgba(245, 158, 11, 0.35);
    padding: 14px 16px;
    border-radius: var(--radius-md);
    box-shadow: 0 4px 16px rgba(245, 158, 11, 0.08);
  }

  .geo-download-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  .geo-download-title-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .geo-download-track {
    width: 100%;
    height: 6px;
    background: #09090d;
    border-radius: 999px;
    overflow: hidden;
    border: 1px solid rgba(255, 255, 255, 0.05);
  }

  .geo-download-fill {
    height: 100%;
    background: linear-gradient(90deg, #f59e0b, #ffe600);
    border-radius: 999px;
    box-shadow: 0 0 10px rgba(255, 230, 0, 0.5);
    transition: width 0.15s ease;
  }

  .geo-download-meta {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .geo-installed-card {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    background: rgba(16, 185, 129, 0.06);
    border: 1px solid rgba(16, 185, 129, 0.25);
    padding: 12px 16px;
    border-radius: var(--radius-md);
  }

  .installed-left {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .installed-icon-circle {
    width: 32px;
    height: 32px;
    border-radius: 50%;
    background: rgba(16, 185, 129, 0.12);
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .installed-titles {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .installed-title-row {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .geo-prompt-card {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 16px;
    background: #14141c;
    border: 1px solid rgba(245, 158, 11, 0.3);
    padding: 14px 18px;
    border-radius: var(--radius-md);
    flex-wrap: wrap;
  }

  .geo-prompt-left {
    display: flex;
    align-items: center;
    gap: 14px;
    min-width: 0;
    flex: 1;
  }

  .geo-prompt-icon-circle {
    width: 38px;
    height: 38px;
    border-radius: var(--radius-sm);
    background: rgba(245, 158, 11, 0.12);
    border: 1px solid rgba(245, 158, 11, 0.25);
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .geo-prompt-titles {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .geo-prompt-title-row {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  /* Speed Modes Grid */
  .speed-modes-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 170px), 1fr));
    gap: 10px;
  }

  @container (min-width: 530px) and (max-width: 1069px) {
    .speed-modes-grid { grid-template-columns: repeat(3, minmax(0, 1fr)); }
  }

  .speed-mode-card {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-height: 104px;
    padding: 12px 14px;
    background: #0f0f13;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-md);
    cursor: pointer;
    text-align: left;
    transition: all var(--transition-fast);
  }

  .speed-mode-card:hover {
    background: #16161d;
    border-color: var(--border-medium);
  }

  .speed-mode-card.active {
    background: rgba(139, 92, 246, 0.12);
    border-color: rgba(139, 92, 246, 0.45);
    box-shadow: 0 0 12px rgba(139, 92, 246, 0.15);
  }

  .mode-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  .mode-name {
    font-size: var(--type-control);
    font-weight: 600;
    color: var(--text-main);
  }

  .mode-desc {
    font-size: var(--type-caption);
    line-height: 1.35;
    min-height: 28px;
  }

  .mode-sparkline-wrap {
    margin-top: auto;
    padding-top: 4px;
    display: flex;
    justify-content: flex-start;
  }

  .active-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: #c084fc;
  }

  .timeline-preview-card {
    background: #0b0b0f;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-md);
    padding: 12px 14px;
  }

  .beat-sync-hint {
    display: flex;
    align-items: flex-start;
    gap: 7px;
    margin: 10px 0 0;
    padding-top: 10px;
    border-top: 1px solid var(--border-subtle);
    color: var(--text-secondary);
    font-size: var(--type-caption);
    line-height: 1.4;
  }

  .beat-sync-hint.beat-sync-warn {
    color: #fbbf24;
  }

  .beat-sync-hint :global(svg) {
    flex: none;
    margin-top: 1px;
  }

  .beat-sync-hint span {
    min-width: 0;
  }

  /* Framerate Pills */
  .fps-pills {
    display: flex;
    gap: 6px;
  }

  .fps-pill {
    padding: 6px 16px;
    background: #15151c;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    color: var(--text-secondary);
    font-size: var(--type-control);
    font-weight: 600;
    cursor: pointer;
    transition: all var(--transition-fast);
  }

  .fps-pill:hover {
    background: #1e1e26;
    color: var(--text-main);
  }

  .fps-pill.active {
    background: rgba(139, 92, 246, 0.2);
    color: #c084fc;
    border-color: rgba(139, 92, 246, 0.4);
  }

  /* Preview column */
  .preview-column {
    position: sticky;
    top: 14px;
    scroll-margin-top: 14px;
    padding-block-end: 24px;
    min-width: 0;
    align-self: start;
  }

  .preview-sticky-card {
    display: flex;
    flex-direction: column;
    gap: 10px;
    background: #221c2c;
    padding: clamp(14px, 2vw, 28px);
    border-radius: var(--radius-lg);
  }

  .preview-action-footer {
    display: flex;
    width: 100%;
  }

  .preview-action-footer .w-full {
    width: 100%;
    justify-content: center;
    padding: 10px 16px;
    font-size: var(--type-control);
    font-weight: 700;
  }

  .preview-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  .preview-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: #a855f7;
  }

  .title-group {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .pending-inset {
    background: var(--bg-card);
    --bereal-preview-inset-fill: var(--border-medium);
  }

  .mockup-screen {
    width: 100%;
    height: 100%;
    position: relative;
  }

  .simulated-photo {
    width: 100%;
    height: 100%;
    background: linear-gradient(135deg, #1e293b 0%, #0f172a 100%);
    position: relative;
    display: flex;
    flex-direction: column;
  }

  .recap-source-preview {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .recap-source-preview.fit-landscape {
    object-fit: contain;
    background: #000;
  }

  .simulated-pip {
    z-index: 10;
  }

  .camera-badge {
    position: absolute;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    background: rgba(0, 0, 0, 0.72);
    backdrop-filter: blur(6px);
    border: 1px solid rgba(255, 255, 255, 0.15);
    border-radius: 4px;
    color: #ffffff;
    white-space: nowrap;
    user-select: none;
  }

  .badge-primary {
    padding: 3px 8px;
    font-size: var(--type-caption);
    font-weight: 500;
    z-index: 2;
    transition: all 0.3s cubic-bezier(0.16, 1, 0.3, 1);
  }

  .badge-primary.badge-pos-top-right {
    top: 14px;
    right: 14px;
    bottom: auto;
    left: auto;
  }

  .badge-primary.badge-pos-bottom-left {
    bottom: 14px;
    left: 14px;
    top: auto;
    right: auto;
  }

  .badge-secondary {
    top: 6px;
    left: 6px;
    padding: 2px 5px;
    font-size: var(--type-caption);
    font-weight: 700;
    z-index: 12;
  }

  .pip-lens-circle {
    position: absolute;
    top: 50%;
    left: 50%;
    transform: translate(-50%, -50%);
    width: 14px;
    height: 14px;
    border-radius: 50%;
    background: #0f172a;
    border: 1.5px solid #475569;
  }

  /* Visual Screen Position Grid */
  .pos-visual-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    max-inline-size: 600px;
    gap: 8px;
  }

  .pos-card-btn {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    background: #09090d;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-md);
    padding: 10px 8px;
    cursor: pointer;
    transition: all var(--transition-fast);
  }

  .pos-card-btn:hover {
    background: #14141c;
    border-color: rgba(255, 255, 255, 0.2);
  }

  .pos-card-btn.active {
    background: rgba(139, 92, 246, 0.12);
    border-color: #8b5cf6;
    box-shadow: 0 0 14px rgba(139, 92, 246, 0.2);
  }

  .pos-mini-screen {
    width: 32px;
    height: 48px;
    background: #181822;
    border: 1.5px solid #2e2e3e;
    border-radius: 4px;
    position: relative;
    box-shadow: inset 0 0 4px rgba(0, 0, 0, 0.5);
  }

  .screen-pip-hint {
    position: absolute;
    top: 3px;
    left: 3px;
    width: 8px;
    height: 11px;
    background: #3a3a4c;
    border-radius: 2px;
  }

  .pos-screen-dot {
    position: absolute;
    width: 14px;
    height: 3px;
    border-radius: 2px;
    background: #8b5cf6;
    box-shadow: 0 0 6px #8b5cf6;
  }

  .pos-dot-bottomcenter {
    bottom: 4px;
    left: 50%;
    transform: translateX(-50%);
  }

  .pos-dot-bottomleft {
    bottom: 4px;
    left: 4px;
    width: 10px;
  }

  .pos-dot-bottomright {
    bottom: 4px;
    right: 4px;
    width: 10px;
  }

  .pos-dot-topright {
    top: 4px;
    right: 4px;
    width: 10px;
  }

  .pos-card-info {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 2px;
  }

  .pos-card-title {
    font-size: var(--type-support);
    font-weight: 600;
    color: var(--text-main);
    text-align: center;
  }

  .pos-card-desc {
    font-size: var(--type-caption);
    color: var(--text-muted);
  }

  /* Geocoding Service Grid */
  .geo-service-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 210px), 1fr));
    max-inline-size: 640px;
    gap: 10px;
  }

  .geo-service-btn {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    min-height: 76px;
    padding: 12px 14px;
    background: #09090d;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-md);
    cursor: pointer;
    text-align: left;
    transition: all var(--transition-fast);
  }

  .geo-service-btn:hover {
    background: #14141c;
    border-color: rgba(255, 255, 255, 0.2);
  }

  .geo-service-btn.active {
    background: rgba(16, 185, 129, 0.1);
    border-color: #10b981;
    box-shadow: 0 0 14px rgba(16, 185, 129, 0.15);
  }

  .geo-btn-left {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }

  .geo-icon-circle {
    width: 32px;
    height: 32px;
    border-radius: 50%;
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .icon-cloud {
    background: rgba(56, 189, 248, 0.15);
    color: #38bdf8;
    border: 1px solid rgba(56, 189, 248, 0.3);
  }

  .icon-db {
    background: rgba(168, 85, 247, 0.15);
    color: #c084fc;
    border: 1px solid rgba(168, 85, 247, 0.3);
  }

  .geo-btn-titles {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .geo-btn-title {
    font-size: var(--type-control);
    font-weight: 600;
    color: var(--text-main);
  }

  .geo-btn-sub {
    font-size: var(--type-support);
    line-height: 1.4;
    color: var(--text-secondary);
  }

  /* Stack Order Grid */
  .stack-order-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 185px), 1fr));
    max-inline-size: 600px;
    gap: 10px;
  }

  .stack-order-btn {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px 14px;
    background: #09090d;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-md);
    cursor: pointer;
    text-align: left;
    transition: all var(--transition-fast);
  }

  .stack-order-btn:hover {
    background: #14141c;
    border-color: rgba(255, 255, 255, 0.2);
  }

  .stack-order-btn.active {
    background: rgba(56, 189, 248, 0.1);
    border-color: #38bdf8;
    box-shadow: 0 0 14px rgba(56, 189, 248, 0.15);
  }

  .stack-preview-box {
    display: flex;
    flex-direction: column;
    gap: 4px;
    background: #161620;
    border: 1px dashed rgba(255, 255, 255, 0.12);
    border-radius: var(--radius-sm);
    padding: 8px 10px;
  }

  .stack-pill {
    font-size: var(--type-caption);
    font-variant-numeric: tabular-nums;
    padding: 2px 6px;
    border-radius: 3px;
    text-align: center;
  }

  .pill-date {
    background: rgba(139, 92, 246, 0.2);
    color: #c084fc;
    border: 1px solid rgba(139, 92, 246, 0.4);
    font-weight: 600;
  }

  .pill-loc {
    background: rgba(16, 185, 129, 0.2);
    color: #34d399;
    border: 1px solid rgba(16, 185, 129, 0.4);
    font-weight: 500;
  }

  .stack-btn-titles {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .stack-btn-title {
    font-size: var(--type-control);
    font-weight: 600;
    color: var(--text-main);
  }

  .stack-btn-sub {
    font-size: var(--type-caption);
    color: var(--text-muted);
  }

  /* Photo Suite Output Suggestion Box */
  .toolkit-source-suggestion {
    display: flex;
    flex-direction: column;
    gap: 8px;
    background: #0d0d12;
    border: 1px solid rgba(168, 85, 247, 0.28);
    border-radius: var(--radius-md);
    padding: 10px 12px;
    box-shadow: 0 4px 16px rgba(168, 85, 247, 0.08);
  }

  .suggestion-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    flex-wrap: wrap;
  }

  .suggestion-left {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .suggestion-title {
    font-size: var(--type-support);
    font-weight: 600;
    color: #c084fc;
  }

  .suggestion-path {
    font-size: var(--type-caption);
    word-break: break-all;
    max-width: 100%;
  }

  .suggestion-actions {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }

  .suggestion-label {
    font-size: var(--type-caption);
    font-weight: 500;
    color: var(--text-secondary);
  }

  .quick-pill-btn {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 3px 9px;
    font-size: var(--type-caption);
    font-variant-numeric: tabular-nums;
    font-weight: 600;
    background: #14141c;
    border: 1px solid rgba(255, 255, 255, 0.1);
    border-radius: var(--radius-sm);
    color: var(--text-secondary);
    cursor: pointer;
    transition: all var(--transition-fast);
  }

  .quick-pill-btn:hover {
    color: var(--text-main);
    background: #1c1c28;
    border-color: rgba(255, 255, 255, 0.2);
  }

  .quick-pill-btn.active {
    background: rgba(168, 85, 247, 0.18);
    border-color: rgba(168, 85, 247, 0.45);
    color: #c084fc;
    box-shadow: 0 0 10px rgba(168, 85, 247, 0.15);
  }

  /* Font Class Bindings */



  @media (max-width: 860px), (max-height: 700px) {
    .main-layout {
      grid-template-columns: minmax(0, 1fr);
    }
    .preview-column {
      position: static;
      inline-size: min(100%, 480px);
      justify-self: center;
    }
  }
</style>
