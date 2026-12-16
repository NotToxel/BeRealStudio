<script module lang="ts">
  import { writable } from 'svelte/store';
  import type { ArchiveInfo } from '$lib/types';

  const photosScan = writable<{ path: string; pending: boolean; metadata: ArchiveInfo | null }>({
    path: '', pending: false, metadata: null,
  });
  let archiveRequest = 0;
  let previewPanel: HTMLElement;
</script>

<script lang="ts">
  import NavigationState from '$components/NavigationState.svelte';
  import { listenWithDeadline, withDeadline } from '$lib/jobCancellation';
  import { animateJobResults } from '$lib/viewLoaders';
  import { onDestroy, onMount } from 'svelte';
  import { cancelledOutputCount } from '$lib/jobCancellation';
  import { derived, get } from 'svelte/store';
  import {
    currentView,
    toolkitConfig,
    toolkitResult,
    archiveMetadata as sharedArchiveMetadata,
    lastScannedArchivePath,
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
    recordActivity,
  } from '$lib/stores';
  import { isDemoExplicitlyRequested } from '$lib/devMode';
  import {
    listInterruptedJobs,
    scanArchive,
    startToolkit,
    onToolkitProgress,
    onToolkitLog,
    onJobProgress,
    onJobLog,
    checkDestinationStatus,
    checkToolkitConflicts,
    listCommonTimezones,
  } from '$lib/tauri';
  import Modal from '$components/Modal.svelte';
  import FolderArchive from 'lucide-svelte/icons/folder-archive';
  import Sliders from 'lucide-svelte/icons/sliders';
  import Layers from 'lucide-svelte/icons/layers';
  import Play from 'lucide-svelte/icons/play';
  import Eye from 'lucide-svelte/icons/eye';
  import Camera from 'lucide-svelte/icons/camera';
  import Sparkles from 'lucide-svelte/icons/sparkles';
  import Repeat from 'lucide-svelte/icons/repeat';
  import CheckCircle from 'lucide-svelte/icons/circle-check';
  import AlertTriangle from 'lucide-svelte/icons/triangle-alert';
  import XCircle from 'lucide-svelte/icons/circle-x';
  import User from 'lucide-svelte/icons/circle-user';
  import Mountain from 'lucide-svelte/icons/mountain';
  import FileCode from 'lucide-svelte/icons/file-code';
  import HelpCircle from 'lucide-svelte/icons/circle-help';
  import ChevronDown from 'lucide-svelte/icons/chevron-down';
  import ChevronUp from 'lucide-svelte/icons/chevron-up';
  import LoaderCircle from 'lucide-svelte/icons/loader-circle';
  import Skeleton from '$components/Skeleton.svelte';
  import MapPin from 'lucide-svelte/icons/map-pin';
  import Clock from 'lucide-svelte/icons/clock';
  import MessageSquare from 'lucide-svelte/icons/message-square';
  import Clapperboard from 'lucide-svelte/icons/clapperboard';
  import Film from 'lucide-svelte/icons/film';
  import Smartphone from 'lucide-svelte/icons/smartphone';
  import HardDrive from 'lucide-svelte/icons/hard-drive';
  import Globe from 'lucide-svelte/icons/globe';
  import type { TimezoneOption } from '$lib/types';
  import Toggle from '$components/Toggle.svelte';
  import Slider from '$components/Slider.svelte';
  import Stepper from '$components/Stepper.svelte';
  import EditorHeader from '$components/EditorHeader.svelte';
  import FilePicker from '$components/FilePicker.svelte';
  import DateRangePicker from '$components/DateRangePicker.svelte';
  import TimezonePicker from '$components/TimezonePicker.svelte';

  let commonTimezones: TimezoneOption[] = [];
  $: scanning = !isDemoExplicitlyRequested() && Boolean($toolkitConfig.inputPath.trim())
    && ($photosScan.path !== $toolkitConfig.inputPath || $photosScan.pending);
  const archiveMetadata = derived(
    [photosScan, toolkitConfig, sharedArchiveMetadata],
    ([scan, config, demoMetadata]) => isDemoExplicitlyRequested()
      ? demoMetadata
      : scan.path === config.inputPath ? scan.metadata : null,
  );
  let showMissingDetails = false;
  let showJsonViewer = false;
  let selectedMemoriesCount = 0;
  let previewTab: 'standard' | 'reversed' | 'sidebyside' = 'standard';
  $: archiveSample = $archiveMetadata?.photoPreview;
  $: useReversedSample = compositePerspective === 'reversed_only'
    || (compositePerspective === 'both' && previewTab === 'reversed');
  $: compositeSample = archiveSample && (
    $toolkitConfig.combineMode === 'SideBySide'
      ? (useReversedSample ? archiveSample.reversedSideBySide : archiveSample.combinedSideBySide)
      : (useReversedSample ? archiveSample.reversedPip : archiveSample.combinedPip)
  );

  $: isCompositing = $toolkitConfig.createCombined || $toolkitConfig.createReversed;

  // ─── Filtered histogram / bounds for DateRangePicker ──────────────────────
  $: activeHistogram = (() => {
    if (!$archiveMetadata) return [];
    const filter = $toolkitConfig.mediaFilter ?? 'All';
    if (filter === 'PhotosOnly') return $archiveMetadata.photoMonthlyHistogram ?? $archiveMetadata.monthlyHistogram;
    if (filter === 'VideosOnly') return $archiveMetadata.videoMonthlyHistogram ?? [];
    return $archiveMetadata.monthlyHistogram;
  })();

  $: activeTotalCount = (() => {
    if (!$archiveMetadata) return 0;
    const filter = $toolkitConfig.mediaFilter ?? 'All';
    if (filter === 'PhotosOnly') return $archiveMetadata.primaryPhotoCount + $archiveMetadata.secondaryPhotoCount;
    if (filter === 'VideosOnly') return $archiveMetadata.primaryVideoCount + $archiveMetadata.secondaryVideoCount;
    return $archiveMetadata.entryCount;
  })();

  $: activeMinDate = (() => {
    if (!$archiveMetadata || activeHistogram.length === 0) return $archiveMetadata?.earliestDate ?? '';
    // First month in the filtered histogram
    return activeHistogram[0].month + '-01';
  })();

  $: activeMaxDate = (() => {
    if (!$archiveMetadata || activeHistogram.length === 0) return $archiveMetadata?.latestDate ?? '';
    // Last month in the filtered histogram
    const last = activeHistogram[activeHistogram.length - 1];
    return last.month + '-31';
  })();

  $: compositePerspective = (() => {
    if ($toolkitConfig.createCombined && $toolkitConfig.createReversed) return 'both';
    if ($toolkitConfig.createReversed && !$toolkitConfig.createCombined) return 'reversed_only';
    return 'standard';
  })();

  function setPerspective(mode: 'standard' | 'reversed_only' | 'both') {
    if (mode === 'standard') {
      $toolkitConfig.createCombined = true;
      $toolkitConfig.createReversed = false;
      previewTab = 'standard';
    } else if (mode === 'reversed_only') {
      $toolkitConfig.createCombined = false;
      $toolkitConfig.createReversed = true;
      previewTab = 'reversed';
    } else if (mode === 'both') {
      $toolkitConfig.createCombined = true;
      $toolkitConfig.createReversed = true;
      previewTab = 'standard';
    }
  }

  function handleCompositingToggle(enabled: boolean) {
    if (enabled) {
      $toolkitConfig.createCombined = true;
      $toolkitConfig.createReversed = false;
      previewTab = 'standard';
    } else {
      $toolkitConfig.createCombined = false;
      $toolkitConfig.createReversed = false;
    }
  }

  function formatDisplayDate(dStr?: string): string {
    if (!dStr) return '—';
    try {
      const d = new Date(dStr);
      if (isNaN(d.getTime())) return dStr;
      return d.toLocaleDateString('en-GB', { day: 'numeric', month: 'short', year: 'numeric' });
    } catch {
      return dStr;
    }
  }

  $: dateRangeLabel = (() => {
    if ($toolkitConfig.dateRangeStart && $toolkitConfig.dateRangeEnd) {
      return `${formatDisplayDate($toolkitConfig.dateRangeStart)} – ${formatDisplayDate($toolkitConfig.dateRangeEnd)}`;
    } else if ($toolkitConfig.dateRangeStart) {
      return `From ${formatDisplayDate($toolkitConfig.dateRangeStart)}`;
    } else if ($toolkitConfig.dateRangeEnd) {
      return `Until ${formatDisplayDate($toolkitConfig.dateRangeEnd)}`;
    }
    return 'All Dates';
  })();

  function formatBytes(bytes: number): string {
    if (bytes <= 0) return '0 B';
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(0)} KB`;
    if (bytes < 1024 * 1024 * 1024) {
      const mb = bytes / (1024 * 1024);
      return mb >= 100 ? `${mb.toFixed(0)} MB` : `${mb.toFixed(1)} MB`;
    }
    return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
  }

  // ─── Reactive Estimated Output Processing Size ─────────────────────────────
  $: outputSizeEstimate = (() => {
    // 1. Determine number of selected memories
    const totalEntries = $archiveMetadata?.entryCount || 100;
    const validPosts = $archiveMetadata?.validPostCount || totalEntries;
    const effectiveMemories = selectedMemoriesCount > 0
      ? selectedMemoriesCount
      : (activeTotalCount > 0 ? activeTotalCount : validPosts);

    // 2. Proportion of photos vs videos vs BTS
    const filter = $toolkitConfig.mediaFilter ?? 'All';
    let photoMemories = effectiveMemories;
    let videoMemories = 0;

    if ($archiveMetadata && $archiveMetadata.entryCount > 0) {
      const pCount = $archiveMetadata.primaryPhotoCount || 0;
      const vCount = ($archiveMetadata.primaryVideoCount || 0) + ($archiveMetadata.secondaryVideoCount || 0);
      const totalMedia = (pCount + vCount) || $archiveMetadata.entryCount;
      const photoFraction = pCount / Math.max(1, totalMedia);
      const videoFraction = vCount / Math.max(1, totalMedia);

      if (filter === 'PhotosOnly') {
        photoMemories = effectiveMemories;
        videoMemories = 0;
      } else if (filter === 'VideosOnly') {
        photoMemories = 0;
        videoMemories = effectiveMemories;
      } else {
        photoMemories = Math.round(effectiveMemories * photoFraction);
        videoMemories = Math.round(effectiveMemories * videoFraction);
      }
    } else {
      if (filter === 'VideosOnly') {
        photoMemories = 0;
        videoMemories = effectiveMemories;
      }
    }

    // 3. Number of photo output files per memory
    const isSBS = isCompositing && $toolkitConfig.combineMode === 'SideBySide';
    let photoFilesPerMemory = 1;
    if (!isCompositing) {
      photoFilesPerMemory = 2; // primary/ + secondary/
    } else if (compositePerspective === 'both') {
      photoFilesPerMemory = 2; // combined/ + combined_reversed/
    } else {
      photoFilesPerMemory = 1; // combined/ or combined_reversed/
    }

    const totalPhotoFiles = photoMemories * photoFilesPerMemory;

    // 4. Base photo byte size per image based on format and quality
    const format = $toolkitConfig.convertFormat;
    let basePhotoBytes = 1_250_000; // default 1.25 MB

    if (format === 'Jpeg') {
      const q = Math.max(50, Math.min(100, $toolkitConfig.quality || 90));
      // Calibrated empirical libjpeg compression curve for 1500x2000 BeReal photos
      const factor = q <= 90
        ? Math.pow(q / 90, 2.2) * 1_250_000
        : 1_250_000 + Math.pow((q - 90) / 10, 1.8) * 1_550_000;
      basePhotoBytes = Math.max(260_000, factor);
    } else if (format === 'WebP') {
      // High-quality lossless / 90% WebP
      basePhotoBytes = 900_000;
    } else if (format === 'Png') {
      // Lossless 24-bit RGB PNG
      basePhotoBytes = 5_200_000;
    }

    // Side-by-side doubles width to 3000x2000 (~1.85x compressed byte size)
    if (isSBS) {
      basePhotoBytes = Math.round(basePhotoBytes * 1.85);
    }

    // EXIF metadata adds ~6 KB
    if ($toolkitConfig.embedExif) {
      basePhotoBytes += 6_000;
    }

    const totalPhotoBytes = totalPhotoFiles * basePhotoBytes;

    // 5. Motion Photos & Live Photos
    const btsRatio = $archiveMetadata && $archiveMetadata.entryCount > 0
      ? ($archiveMetadata.btsCount || 0) / Math.max(1, $archiveMetadata.entryCount)
      : 0.65;
    const btsMemories = Math.round(photoMemories * btsRatio);
    const avgBtsBytes = 2_400_000; // ~2.4 MB average BTS clip

    let motionPhotoBytes = 0;
    let livePhotoBytes = 0;
    let livePhotoFiles = 0;

    if ($toolkitConfig.createMotionPhotos) {
      // Motion photos embeds BTS inside each photo
      motionPhotoBytes = btsMemories * photoFilesPerMemory * avgBtsBytes;
    }

    if ($toolkitConfig.createLivePhotos && format === 'Jpeg') {
      // Apple live photo writes a .mov file for each composite with BTS
      livePhotoFiles = btsMemories * photoFilesPerMemory;
      livePhotoBytes = livePhotoFiles * avgBtsBytes;
      if ($toolkitConfig.packageLivePhotos) {
        livePhotoBytes += livePhotoFiles * 4_000; // .plist metadata & folder structure
      }
    }

    // 6. Dual videos (if videos in archive)
    let dualVideoBytes = 0;
    let dualVideoFiles = 0;
    if (videoMemories > 0) {
      dualVideoFiles = videoMemories;
      dualVideoBytes = dualVideoFiles * 4_500_000; // ~4.5 MB per dual-video PIP overlay MP4
    }

    // Totals
    const totalBytes = totalPhotoBytes + motionPhotoBytes + livePhotoBytes + dualVideoBytes;
    const totalFiles = totalPhotoFiles + livePhotoFiles + dualVideoFiles;

    const resolutionText = isSBS
      ? '2160 × 1440 px'
      : '1080 × 1440 px';
    const aspectRatioText = isSBS ? '3:2 Split' : '3:4 Portrait';

    const motionOrLiveBytes = motionPhotoBytes + livePhotoBytes;

    return {
      totalBytes,
      formattedTotal: formatBytes(totalBytes),
      avgBytesPerPhoto: basePhotoBytes + (totalPhotoFiles > 0 ? Math.round(motionPhotoBytes / totalPhotoFiles) : 0),
      formattedAvgPerPhoto: formatBytes(basePhotoBytes + (totalPhotoFiles > 0 ? Math.round(motionPhotoBytes / totalPhotoFiles) : 0)),
      photoFileCount: totalPhotoFiles,
      videoFileCount: livePhotoFiles + dualVideoFiles,
      totalFileCount: totalFiles,
      resolutionText,
      aspectRatioText,
      hasExtraBreakdown: motionOrLiveBytes > 0 || dualVideoBytes > 0,
      breakdown: {
        photosBytes: totalPhotoBytes,
        photosFormatted: formatBytes(totalPhotoBytes),
        motionOrLiveBytes,
        motionOrLiveFormatted: formatBytes(motionOrLiveBytes),
        videosBytes: dualVideoBytes,
        videosFormatted: formatBytes(dualVideoBytes),
      },
    };
  })();

  const AVATAR_COLORS = [
    '#0088cc', // Cyan / Cerulean (Alex Enthoven / Hope Hui)
    '#4338ca', // Indigo / Deep Purple (Hannah Lay)
    '#dc2626', // Crimson Red (Zoe)
    '#881337', // Plum / Berry / Maroon (Chinese / non-Latin)
    '#059669', // Emerald Green
    '#d97706', // Warm Amber
    '#0891b2', // Deep Cyan
    '#7c3aed', // Bright Violet
  ];

  function getAvatarColor(name?: string): string {
    if (!name || name.trim().length === 0) return AVATAR_COLORS[0];
    let hash = 0;
    for (let i = 0; i < name.length; i++) {
      hash = (hash * 31 + name.charCodeAt(i)) & 0xffffffff;
    }
    return AVATAR_COLORS[Math.abs(hash) % AVATAR_COLORS.length];
  }

  function getInitials(fullname?: string, username?: string): string {
    const raw = (fullname && fullname.trim()) ? fullname.trim() : (username && username.trim()) ? username.trim() : '';
    if (!raw) return '?';
    const parts = raw.split(/\s+/).filter(Boolean);
    if (parts.length >= 2) {
      const first = Array.from(parts[0])[0];
      const last = Array.from(parts[parts.length - 1])[0];
      return (first + last).toUpperCase();
    }
    const chars = Array.from(raw);
    if (chars.length === 1) return chars[0].toUpperCase();
    if (chars.length > 1 && (!fullname || !fullname.trim())) {
      return (chars[0] + chars[1]).toUpperCase();
    }
    return chars[0].toUpperCase();
  }

  function getSensibleOutputPath(inputPath: string): string {
    const clean = inputPath.replace(/\\/g, '/');
    const lastSlash = clean.lastIndexOf('/');
    const parentDir = lastSlash !== -1 ? inputPath.slice(0, lastSlash) : '';
    const sep = inputPath.includes('\\') ? '\\' : '/';
    if (parentDir) {
      return `${parentDir}${sep}BeReal_Photos`;
    }
    return inputPath.endsWith('.zip')
      ? inputPath.replace(/\.zip$/i, '_processed')
      : `${inputPath}_processed`;
  }

  let debounceTimer: ReturnType<typeof setTimeout> | null = null;
  async function handleArchiveChange(path: string) {
    const request = ++archiveRequest;
    photosScan.set({ path, pending: Boolean(path.trim()), metadata: null });
    if (!path.trim()) {
      sharedArchiveMetadata.set(null);
      return;
    }
    showMissingDetails = false;
    try {
      const meta = await withDeadline(scanArchive(path, true), 30000, "The archive scan is taking longer than expected.");
      if (request !== archiveRequest) return;
      photosScan.set({ path, pending: false, metadata: meta });
      if (path !== get(toolkitConfig).inputPath) return;
      sharedArchiveMetadata.set(meta);
      if (meta.isValid) {
        lastScannedArchivePath.set(path);
        toolkitConfig.update(config => config.outputPath
          ? config
          : { ...config, outputPath: getSensibleOutputPath(path) });
      }
    } catch (error) {
      if (request !== archiveRequest) return;
      photosScan.set({ path, pending: false, metadata: null });
      if (path !== get(toolkitConfig).inputPath) return;
      sharedArchiveMetadata.set(null);
      activeError.set({
        title: 'Archive scan failed',
        message: 'Could not parse the provided BeReal data archive.',
        details: String(error),
      });
    }
  }

  onMount(() => {
    listCommonTimezones()
      .then((tzs) => {
        commonTimezones = tzs;
        if (!$toolkitConfig.fallbackTimezone && tzs.length > 0) {
          const london = tzs.find((t) => t.value === 'Europe/London');
          $toolkitConfig.fallbackTimezone = london ? london.value : tzs[0].value;
        }
      })
      .catch((e) => console.error('Failed to load timezones:', e));

  });

  $: scheduleArchiveScan($toolkitConfig.inputPath);

  function scheduleArchiveScan(path: string) {
    if (debounceTimer) clearTimeout(debounceTimer);
    if (isDemoExplicitlyRequested() || path === get(photosScan).path) return;
    if (!path.trim()) {
      void handleArchiveChange(path);
      return;
    }
    debounceTimer = setTimeout(() => void handleArchiveChange(path), 200);
  }

  onDestroy(() => {
    if (debounceTimer) clearTimeout(debounceTimer);
  });

  let missingInputPath = false;
  let missingOutputPath = false;

  $: isArchiveValid = Boolean($archiveMetadata && $archiveMetadata.isValid && $archiveMetadata.entryCount > 0);
  $: isConfigValid = Boolean($toolkitConfig.inputPath && $toolkitConfig.outputPath && isArchiveValid && !scanning);

  let showOverwriteModal = false;
  let overwriteFileCount = 0;

  let checkingDestination = false;

  async function handleStartProcessing() {
    if (checkingDestination) return;
    missingInputPath = !$toolkitConfig.inputPath || $toolkitConfig.inputPath.trim() === '';
    missingOutputPath = !$toolkitConfig.outputPath || $toolkitConfig.outputPath.trim() === '';

    if (missingInputPath || missingOutputPath) {
      activeError.set({
        title: 'Missing required folders',
        message:
          'Please specify both the BeReal GDPR source folder and the destination export directory before starting.',
      });

      const firstMissingId = missingInputPath
        ? 'toolkit-input-path'
        : 'toolkit-output-path';

      const el = document.getElementById(firstMissingId);
      if (el) {
        el.scrollIntoView({ behavior: 'smooth', block: 'center' });
        const inputEl = el.querySelector('input');
        if (inputEl) inputEl.focus();
      }
      return;
    }

    const checkedConfig = JSON.stringify($toolkitConfig);
    checkingDestination = true;
    try {
      const destStatus = await withDeadline(checkToolkitConflicts($toolkitConfig), 15000, "The destination check did not respond.");
      if (checkedConfig !== JSON.stringify($toolkitConfig)) {
        activeError.set({ title: 'Settings Changed', message: 'Check the current settings, then start again.' });
        return;
      }
      if (destStatus.exists && destStatus.fileCount > 0) {
        overwriteFileCount = destStatus.fileCount;
        showOverwriteModal = true;
        return;
      }
    } catch (error) {
      activeError.set({
        title: 'Could not check destination',
        message: 'Check that the destination is available, then try again.',
        details: String(error),
      });
      return;
    } finally {
      checkingDestination = false;
    }

    executeToolkitStart();
  }

  async function executeToolkitStart() {
    showOverwriteModal = false;
    const targetCount = selectedMemoriesCount || $archiveMetadata?.entryCount || 0;
    const config = { ...$toolkitConfig };
    const finalOutputPath = config.outputPath;
    const jobDateRange = dateRangeLabel;
    const { mediaFilter, convertFormat, quality, createCombined, combineMode, createReversed,
      createMotionPhotos, createLivePhotos, packageLivePhotos, embedExif, adjustTimezone,
      fallbackTimezone, keepOriginalFilename, cleanupIntermediates } = config;
    const settings = { mediaFilter, convertFormat, quality, createCombined, combineMode, createReversed,
      createMotionPhotos, createLivePhotos, packageLivePhotos, embedExif, adjustTimezone,
      fallbackTimezone, keepOriginalFilename, cleanupIntermediates };
    activeFeature.set('toolkit');

    // Create unique Active Job for parallel execution
    const job = createActiveJob({
      type: 'toolkit',
      title: 'Photo Processing',
      inputPath: $toolkitConfig.inputPath,
      outputPath: finalOutputPath,
      memoriesCount: targetCount,
      dateRange: jobDateRange,
    });

    liveLogs.set([]);
    progressState.set({
      jobId: job.id,
      stage: 'Starting',
      current: 0,
      total: targetCount,
      percentage: 0,
    });
    isProcessing.set(true);

    let unlistenProgress: (() => void) | undefined;
    let unlistenLog: (() => void) | undefined;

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
      return startToolkit(config, job.id);
    })()
      .then(async (res) => {
        completeActiveJob(job.id, res);
        toolkitResult.set(res);
        const savedCount = res.filesConverted + res.combinedCreated + res.reversedCreated
          + res.motionPhotosCreated + (res.livePhotosCreated ?? 0);
        recordActivity({
          type: 'toolkit',
          title: 'Photo Processing',
          outputPath: res.outputPath,
          inputPath: job.inputPath,
          durationSecs: res.durationSecs,
          status: res.filesSkipped || res.errors.length || !res.entriesProcessed ? 'warning' : 'success',
          itemCount: savedCount,
          memoriesCount: res.entriesProcessed,
          dateRange: jobDateRange,
          captureRange: res.captureRange,
          photoExport: { settings, photosExported: res.photosExported },
          details: `${savedCount} ${savedCount === 1 ? 'output' : 'outputs'} saved · ${res.filesSkipped} skipped · ${res.errors.length} errors`,
        });
        if (get(currentView) === 'processing' && get(progressState).jobId === job.id) {
          await animateJobResults(() => {
            if (get(currentView) !== 'processing' || get(progressState).jobId !== job.id) return;
            completion.set({ type: 'toolkit', result: res, logs: get(liveLogs), createCombined: config.createCombined });
            currentView.set('complete');
          });
        }
      })
      .catch(async (e: unknown) => {
        const keptFiles = cancelledOutputCount(e);
        if (keptFiles !== undefined) {
          cancelActiveJobById(job.id);
          recordActivity({
              type: 'toolkit',
              title: 'Photo Processing',
              outputPath: job.outputPath,
              inputPath: job.inputPath,
              durationSecs: (Date.now() - job.startTime) / 1000,
              status: 'cancelled',
              itemCount: keptFiles,
              dateRange: jobDateRange,
              photoExport: { settings },
              details: `${keptFiles} ${keptFiles === 1 ? 'file' : 'files'} kept`,
          });
          if (get(currentView) === 'processing' && get(progressState).jobId === job.id) currentView.set('toolkit-config');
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
          type: 'toolkit',
          title: job.title,
          inputPath: job.inputPath,
          outputPath: job.outputPath,
          status: 'error',
          itemCount: 0,
          dateRange: jobDateRange,
          photoExport: { settings },
          durationSecs: (Date.now() - job.startTime) / 1000,
          details: String(e),
          recoveryPath,
        }, job.id);
        if (get(currentView) === 'processing' && get(progressState).jobId === job.id) {
          currentView.set('toolkit-config');
        }
        activeError.set({
          title: 'Processing Failed',
          message: 'An error occurred during BeReal photo processing.',
          details: String(e),
        });
      })
      .finally(() => {
        clearCancellationRequest(job.id);
        if (get(progressState).jobId === job.id) isProcessing.set(false);
        unlistenProgress?.();
        unlistenLog?.();
      });

  }
</script>

<NavigationState name="missing-files" bind:value={showMissingDetails} initial={false} layer={true} />

<NavigationState group="photo-preview" name="photo-preview-tab" bind:value={previewTab} initial={'standard'} layer={false} />

<div class="config-view">
  <EditorHeader
    title="Photo processing"
    description="Convert your archive, restore metadata, and choose how to combine both cameras."
    background="#22282e"
    onPreview={() => {
      previewPanel.focus({ preventScroll: true });
      previewPanel.scrollIntoView({ block: 'start' });
    }}
  />

  <div class="main-layout">
    <!-- Left Column: Settings Form -->
    <div class="form-column">
      <!-- 1. Input / Output Targets -->
      <section class="card section-card" id="photo-sources" aria-labelledby="photo-sources-title">
        <div class="section-title-row">
          <FolderArchive size={18} class="text-amber-400" />
          <h2 id="photo-sources-title" class="title-sm">Archive &amp; output</h2>
        </div>

        <FilePicker
          id="toolkit-input-path"
          label="BeReal archive (ZIP file or extracted folder)"
          placeholder="Select your BeReal GDPR .zip or unzipped folder..."
          isDirectory={false}
          allowBoth={true}
          fileExtensions={['zip']}
          dialogTitle="Select BeReal data archive"
          required={true}
          isMissing={missingInputPath}
          bind:value={$toolkitConfig.inputPath}
        />

        <FilePicker
          id="toolkit-output-path"
          label="Output folder"
          placeholder="Select output folder for processed photos..."
          isDirectory={true}
          dialogTitle="Select output folder"
          required={true}
          isMissing={missingOutputPath}
          bind:value={$toolkitConfig.outputPath}
        />

        {#if scanning}
          <div class="diagnostic-card archive-scanning">
            <div class="diag-header">
              <div class="archive-scan-label" role="status">
                <LoaderCircle size={15} class="motion-safe:animate-spin" aria-hidden="true" />
                Scanning BeReal archive…
              </div>
              <div class="scan-profile-placeholder"><Skeleton width="128px" height="21px" /></div>
            </div>
            <div class="metadata-banner" aria-hidden="true">
              {#each ['Total memories', 'BTS videos', 'Dual videos', 'With GPS', 'With captions'] as label}
                <div class="meta-item">
                  <span class="meta-label">{label}</span>
                  <Skeleton width="38px" height="16px" />
                </div>
              {/each}
              <div class="meta-span-row">
                <Skeleton width="min(60%, 260px)" height="18px" />
                <span class="scan-retakes-placeholder"><Skeleton width="115px" height="13px" /></span>
              </div>
            </div>
          </div>
        {:else if $archiveMetadata}
          {#if $archiveMetadata.isValid}
            <!-- Valid Archive Diagnostic Card -->
            <div class="diagnostic-card valid-card">
              <div class="diag-header">
                <div class="badge-row">
                  <span class="status-pill status-pill-success">
                    <CheckCircle size={13} />
                    <span>Valid BeReal archive</span>
                  </span>
                  <span class="type-pill">
                    {$archiveMetadata.archiveType === 'Zip' ? 'ZIP archive' : $archiveMetadata.archiveType === 'ImageFolder' ? 'Images folder' : 'Extracted folder'}
                  </span>
                </div>
                {#if $archiveMetadata.userName}
                  <div class="user-pill">
                    {#if $archiveMetadata.profilePictureDataUrl}
                      <img
                        src={$archiveMetadata.profilePictureDataUrl}
                        alt="@{$archiveMetadata.userName}"
                        class="user-avatar-img"
                      />
                    {:else}
                      <div
                        class="user-avatar-initials"
                        style="background-color: {getAvatarColor($archiveMetadata.userFullname || $archiveMetadata.userName)};"
                      >
                        {getInitials($archiveMetadata.userFullname, $archiveMetadata.userName)}
                      </div>
                    {/if}
                    <span class="font-medium">@{$archiveMetadata.userName}</span>
                    {#if $archiveMetadata.userFullname}
                      <span class="text-muted text-xs">({$archiveMetadata.userFullname})</span>
                    {/if}
                  </div>
                {/if}
              </div>

              <div class="metadata-banner">
                <!-- 1. Total memories -->
                <div class="meta-item">
                  <div class="meta-icon-label">
                    <Camera size={12} class="text-amber-400" />
                    <span class="meta-label">Total memories</span>
                  </div>
                  <strong class="text-amber-400 tabular-nums">{$archiveMetadata.validPostCount}</strong>
                </div>

                <!-- 2. BTS videos -->
                <div class="meta-item">
                  <div class="meta-icon-label">
                    <Clapperboard size={12} class="text-sky-400" />
                    <span class="meta-label">BTS videos</span>
                  </div>
                  <strong class="text-sky-400 tabular-nums">{$archiveMetadata.btsCount}</strong>
                </div>

                <!-- 3. Dual videos -->
                <div class="meta-item">
                  <div class="meta-icon-label">
                    <Film size={12} class="text-indigo-400" />
                    <span class="meta-label">Dual videos</span>
                  </div>
                  <strong class="text-indigo-400 tabular-nums">
                    {$archiveMetadata.primaryVideoCount + $archiveMetadata.secondaryVideoCount}
                  </strong>
                </div>

                <!-- 4. GPS Location -->
                <div class="meta-item">
                  <div class="meta-icon-label">
                    <MapPin size={12} class="text-emerald-400" />
                    <span class="meta-label">With GPS</span>
                  </div>
                  <strong class="text-emerald-400 tabular-nums">{$archiveMetadata.withLocationCount}</strong>
                </div>

                <!-- 5. Captions -->
                <div class="meta-item">
                  <div class="meta-icon-label">
                    <MessageSquare size={12} class="text-purple-400" />
                    <span class="meta-label">With captions</span>
                  </div>
                  <strong class="text-purple-300 tabular-nums">{$archiveMetadata.withCaptionCount}</strong>
                </div>

                <!-- Span info full row -->
                <div class="meta-span-row">
                  <span class="meta-label">Date range</span>
                  <span class="meta-span-val tabular-nums">
                    {formatDisplayDate($archiveMetadata.earliestDate)} &rarr; {formatDisplayDate($archiveMetadata.latestDate)}
                  </span>
                  {#if $archiveMetadata.retakeStats && $archiveMetadata.retakeStats.max > 0}
                    <span class="meta-retake-pill">
                      Avg {$archiveMetadata.retakeStats.avg.toFixed(1)} retakes (max {$archiveMetadata.retakeStats.max})
                    </span>
                  {/if}
                </div>
              </div>

              {#if $archiveMetadata.warnings?.length}
                {@const missingFiles = $archiveMetadata.missingFilesSample ?? []}
                <section class="warning-callout" aria-label="Archive warnings">
                  <div class="warning-header">
                    <AlertTriangle size={16} class="archive-warning-icon" />
                    <div class="warning-messages">
                      {#each $archiveMetadata.warnings as warning}
                        <p>{warning}</p>
                      {/each}
                    </div>
                    {#if missingFiles.length}
                      <button
                        type="button"
                        class="btn btn-secondary btn-sm warning-toggle"
                        aria-expanded={showMissingDetails}
                        aria-controls="archive-missing-files"
                        on:click={() => showMissingDetails = !showMissingDetails}
                      >
                        {showMissingDetails ? 'Hide missing files' : 'Show missing files'}
                        {#if showMissingDetails}
                          <ChevronUp size={14} />
                        {:else}
                          <ChevronDown size={14} />
                        {/if}
                      </button>
                    {/if}
                  </div>
                  {#if missingFiles.length}
                    <div class="missing-files-details" id="archive-missing-files" hidden={!showMissingDetails}>
                      <p class="missing-files-title">
                        {missingFiles.length < $archiveMetadata.missingMediaCount
                          ? `Showing ${missingFiles.length} of ${$archiveMetadata.missingMediaCount.toLocaleString()} missing files`
                          : 'Missing files'}
                      </p>
                      <ul class="missing-files-list">
                        {#each missingFiles as sample}
                          <li class="missing-file-item">
                            <span class="mf-path">{sample.path}</span>
                            {#if sample.timestamp || sample.date || sample.cameraType}
                              <div class="mf-meta tabular-nums">
                                {#if sample.cameraType}
                                  <span class="mf-cam">{sample.cameraType}</span>
                                {/if}
                                {#if sample.timestamp || sample.date}
                                  <span class="mf-time">
                                    <Clock size={13} />
                                    {sample.timestamp || sample.date}
                                  </span>
                                {/if}
                              </div>
                            {/if}
                          </li>
                        {/each}
                      </ul>
                    </div>
                  {/if}
                </section>
              {/if}
            </div>
          {:else}
            <!-- Invalid Archive Diagnostic Card -->
            <div class="diagnostic-card invalid-card">
              <div class="diag-header">
                <div class="badge-row">
                  <span class="status-pill status-pill-error">
                    <XCircle size={13} />
                    <span>Invalid BeReal export</span>
                  </span>
                  <span class="type-pill">
                    {$archiveMetadata.archiveType === 'Zip' ? 'ZIP archive' : $archiveMetadata.archiveType === 'ImageFolder' ? 'Images folder' : 'Extracted folder'}
                  </span>
                </div>
              </div>

              <div class="error-callout-body">
                <div class="error-lead">
                  This archive cannot be processed because it is missing essential required BeReal export files:
                </div>
                <ul class="error-reasons-list">
                  {#each $archiveMetadata.validationErrors as errorMsg}
                    <li>
                      <AlertTriangle size={13} class="text-red-400 flex-shrink-0" />
                      <span>{errorMsg}</span>
                    </li>
                  {/each}
                </ul>

                <div class="gdpr-guide-tip">
                  <div class="gdpr-guide-head">
                    <HelpCircle size={15} class="text-sky-400 flex-shrink-0" />
                    <strong>How to download your archive from BeReal</strong>
                  </div>
                  <ol class="gdpr-step-list">
                    <li>
                      <span class="step-badge tabular-nums">1</span>
                      <span>Tap your <strong>Profile icon</strong> in the bottom-right corner.</span>
                    </li>
                    <li>
                      <span class="step-badge tabular-nums">2</span>
                      <span>Tap the <strong>Settings icon</strong> in the top-right corner.</span>
                    </li>
                    <li>
                      <span class="step-badge tabular-nums">3</span>
                      <span>Tap <strong>Help</strong> &rarr; Select <strong>Contact Us</strong>.</span>
                    </li>
                    <li>
                      <span class="step-badge tabular-nums">4</span>
                      <span>Select <strong>Ask a Question</strong> &rarr; <strong>Troubleshooting</strong> &rarr; <strong>Other</strong>.</span>
                    </li>
                    <li>
                      <span class="step-badge tabular-nums">5</span>
                      <span>Tap <strong>Contact Us</strong> at the bottom of the article.</span>
                    </li>
                    <li>
                      <span class="step-badge tabular-nums">6</span>
                      <span>Select Topic: <strong>"I'd like to request a copy of my data"</strong>.</span>
                    </li>
                    <li>
                      <span class="step-badge tabular-nums">7</span>
                      <span>Type a message with at least <strong>10 characters</strong> and submit your request.</span>
                    </li>
                    <li>
                      <span class="step-badge tabular-nums">8</span>
                      <span>BeReal will email you a secure download link containing your raw archive ZIP.</span>
                    </li>
                  </ol>
                </div>
              </div>
              <button type="button" class="btn btn-secondary btn-sm archive-retry"
                on:click={() => handleArchiveChange($toolkitConfig.inputPath)}>Check again</button>
            </div>
          {/if}
        {:else if $photosScan.path === $toolkitConfig.inputPath && $toolkitConfig.inputPath.trim()}
          <button type="button" class="btn btn-secondary btn-sm archive-retry"
            on:click={() => handleArchiveChange($toolkitConfig.inputPath)}>Check archive again</button>
        {/if}
      </section>

      <!-- 2. Date Range & Media Filtering -->
      {#if scanning || $archiveMetadata?.isValid}
        <div class="media-filter-row">
          <span class="media-filter-label">Media type</span>
          <div class="media-filter-pills">
            {#if scanning || !$archiveMetadata}
              <Skeleton width="58px" height="24px" />
              <Skeleton width="102px" height="24px" />
              <Skeleton width="93px" height="24px" />
            {:else}
            <button
              type="button"
              class="media-filter-pill"
              class:active={!$toolkitConfig.mediaFilter || $toolkitConfig.mediaFilter === 'All'}
              on:click={() => ($toolkitConfig.mediaFilter = 'All')}
            >
              <Sparkles size={11} />
              <span>All ({$archiveMetadata.entryCount})</span>
            </button>
            <button
              type="button"
              class="media-filter-pill"
              class:active={$toolkitConfig.mediaFilter === 'PhotosOnly'}
              on:click={() => ($toolkitConfig.mediaFilter = 'PhotosOnly')}
            >
              <Camera size={11} />
              <span>Photos only ({$archiveMetadata.primaryPhotoCount})</span>
            </button>
            {#if $archiveMetadata.primaryVideoCount > 0 || $archiveMetadata.secondaryVideoCount > 0}
              <button
                type="button"
                class="media-filter-pill"
                class:active={$toolkitConfig.mediaFilter === 'VideosOnly'}
                on:click={() => ($toolkitConfig.mediaFilter = 'VideosOnly')}
              >
                <Film size={11} />
                <span>Videos only ({$archiveMetadata.primaryVideoCount + $archiveMetadata.secondaryVideoCount})</span>
              </button>
            {/if}
            {/if}
          </div>
        </div>

        <DateRangePicker
          title="Date range &amp; timeline filter"
          accentColor="yellow"
          loading={scanning}
          reserveTimeline={true}
          histogram={activeHistogram}
          minDate={activeMinDate}
          maxDate={activeMaxDate}
          bind:startDate={$toolkitConfig.dateRangeStart}
          bind:endDate={$toolkitConfig.dateRangeEnd}
          totalCount={activeTotalCount}
          bind:selectedCount={selectedMemoriesCount}
        />
      {/if}

      <!-- 3. Image Formatting & Conversion -->
      <section class="card section-card" id="photo-format" aria-labelledby="photo-format-title">
        <div class="section-title-row">
          <Sliders size={18} class="text-sky-400" />
          <h2 id="photo-format-title" class="title-sm">Format &amp; metadata</h2>
        </div>

        <div class="options-grid">
          <div class="field-group format-field-group">
            <span class="label">Target format</span>
            <div class="custom-format-selector">
              <button
                type="button"
                class="format-pill"
                class:active={$toolkitConfig.convertFormat === 'Jpeg'}
                on:click={() => ($toolkitConfig.convertFormat = 'Jpeg')}
              >
                <span class="pill-name">JPEG</span>
                <span class="pill-ext">.jpg</span>
              </button>
              <button
                type="button"
                class="format-pill"
                class:active={$toolkitConfig.convertFormat === 'WebP'}
                on:click={() => ($toolkitConfig.convertFormat = 'WebP')}
              >
                <span class="pill-name">WebP</span>
                <span class="pill-ext">.webp</span>
              </button>
              <button
                type="button"
                class="format-pill"
                class:active={$toolkitConfig.convertFormat === 'Png'}
                on:click={() => ($toolkitConfig.convertFormat = 'Png')}
              >
                <span class="pill-name">PNG</span>
                <span class="pill-ext">.png</span>
              </button>
            </div>
          </div>

          {#if $toolkitConfig.convertFormat === 'Jpeg'}
            <Stepper
              label="JPEG quality"
              bind:value={$toolkitConfig.quality}
              min={50}
              max={100}
              step={5}
              unit="%"
              presets={[
                { label: '100%', value: 100 },
                { label: '90%', value: 90 },
                { label: '80%', value: 80 },
                { label: '70%', value: 70 },
              ]}
              accentColor="yellow"
            />
          {/if}
        </div>

        <!-- Live Format Footprint Preview Callout -->
        <div class="format-size-callout">
          <div class="callout-left">
            <HardDrive size={13} class="text-amber-400 flex-shrink-0" />
            <div class="callout-text">
              <span class="text-muted">Estimated size</span>
              <strong class="tabular-nums text-amber-300">~{outputSizeEstimate.formattedAvgPerPhoto}</strong>
              <span class="text-muted">/ photo</span>
              <span class="callout-sep">•</span>
              <span class="text-muted">Batch:</span>
              <strong class="tabular-nums text-amber-300">~{outputSizeEstimate.formattedTotal}</strong>
              <span class="text-muted text-xs">({outputSizeEstimate.photoFileCount} photos)</span>
            </div>
          </div>
          <span class="callout-pill tabular-nums text-xs">
            {outputSizeEstimate.resolutionText}
          </span>
        </div>

        <div class="divider"></div>

        <Toggle
          label="Embed EXIF and GPS metadata"
          description="Restores original capture date, GPS tags, and camera metadata"
          tooltip="Embeds authentic ISO capture timestamps, geolocation coordinates, and IPTC tags into JPEG/WebP photos."
          icon={MapPin}
          bind:checked={$toolkitConfig.embedExif}
          accentColor="emerald"
        />

        <Toggle
          label="Adjust capture time zone for daylight saving"
          description="Localizes timestamps and filenames using photo GPS coordinates and Daylight Saving Time"
          tooltip="Determines the exact timezone (e.g. BST vs GMT, EDT vs EST) from the photo's GPS coordinates, ensuring your exported photos and filenames align seamlessly with other camera photos in Apple Photos, Google Photos, and Lightroom."
          icon={Clock}
          bind:checked={$toolkitConfig.adjustTimezone}
          accentColor="yellow"
        />

        {#if $toolkitConfig.adjustTimezone}
          <div style="margin-top: -6px; margin-bottom: 6px;">
            <TimezonePicker
              bind:value={$toolkitConfig.fallbackTimezone}
              timezones={commonTimezones}
              variant="card"
              label="Fallback time zone without GPS"
              description="Applied to memories lacking location coordinates to calculate authentic local capture time and Daylight Saving Time (e.g. BST vs GMT, EDT vs EST)."
            />
          </div>
        {/if}

        <Toggle
          label="Live &amp; Motion Photos (Samsung / Google)"
          description="Embeds BTS micro-video clips into interactive moving photos"
          tooltip="Muxes BTS video clips into composite photos compatible with Samsung Gallery (SEFH) and Google Photos (GCamera XMP)."
          icon={Film}
          bind:checked={$toolkitConfig.createMotionPhotos}
          accentColor="cyan"
        />
        {#if $toolkitConfig.createMotionPhotos || $toolkitConfig.createLivePhotos}
          <p class="option-note">Saved orientation adjustments are paused for this run so stills match their moving clips. Turn off Motion and Live Photos to export adjusted still photos.</p>
        {/if}

        {#if $toolkitConfig.convertFormat !== 'Jpeg'}
          <p class="option-note">
            Apple Live Photos use a JPEG still paired with a video. Select <strong>JPEG</strong> under
            <strong>Target format</strong> to enable Apple Live Photos, then turn them on to enable .pvt packaging.
          </p>
        {/if}

        <Toggle
          label="Apple Live Photos"
          description="Exports .jpg + .mov files with matching Apple metadata"
          tooltip="Creates a JPEG and BTS MOV in live_photos/. For the tested Photos import path, also enable the .pvt package option. Requires JPEG output, a BTS clip, and FFmpeg."
          icon={Smartphone}
          disabled={$toolkitConfig.convertFormat !== 'Jpeg'}
          disabledReason={$toolkitConfig.convertFormat !== 'Jpeg' ? 'Select JPEG under Target format. The still image in each Live Photo is a JPEG.' : ''}
          bind:checked={$toolkitConfig.createLivePhotos}
          accentColor="rose"
        />
        <Toggle
          label="Package Apple Live Photos (.pvt)"
          description="Save each pair as a package for macOS Photos"
          tooltip="Creates an uncompressed .pvt folder containing JPEG, MOV, and metadata.plist. ZIP it for transfer, extract it on Mac, then open the .pvt in Finder. To use it on iPhone, sync from Mac Photos with iCloud Photos or AirDrop the Live Photo from Mac Photos."
          icon={Smartphone}
          disabled={$toolkitConfig.convertFormat !== 'Jpeg' || !$toolkitConfig.createLivePhotos}
          disabledReason={
            $toolkitConfig.convertFormat !== 'Jpeg'
              ? 'Select JPEG under Target format, then turn on Apple Live Photos to enable packaging.'
              : !$toolkitConfig.createLivePhotos
              ? 'Requires "Apple Live Photos" to be enabled above'
              : ''
          }
          bind:checked={$toolkitConfig.packageLivePhotos}
          accentColor="rose"
        />
      </section>

      <!-- 4. Compositing & Layout -->
      <section class="card section-card" id="photo-layout" aria-labelledby="photo-layout-title">
        <div class="section-title-row">
          <Layers size={18} class="text-purple-400" />
          <h2 id="photo-layout-title" class="title-sm">Camera compositing</h2>
        </div>

        <Toggle
          label="Dual-camera compositing"
          description="Merges primary and selfie cameras into unified memory photos"
          tooltip="Combines both camera views into single composite photos using Picture-in-Picture or Side-by-Side layout."
          icon={Layers}
          checked={isCompositing}
          onChange={handleCompositingToggle}
          accentColor="yellow"
        />

        {#if isCompositing}
          <div class="sub-options-box">
            <div class="field-group">
              <span class="label">Camera layout</span>
              <div class="combine-mode-segmented">
                <button
                  type="button"
                  class="combine-mode-btn"
                  class:active={$toolkitConfig.combineMode === 'PictureInPicture'}
                  aria-pressed={$toolkitConfig.combineMode === 'PictureInPicture'}
                  on:click={() => ($toolkitConfig.combineMode = 'PictureInPicture')}
                >
                  <div class="mini-diagram pip-mini">
                    <span class="mini-bg"></span>
                    <span class="mini-inset"></span>
                  </div>
                  <div class="mode-info">
                    <span class="mode-name">Picture-in-Picture</span>
                    <span class="mode-subtext">Authentic corner overlay</span>
                  </div>
                </button>

                <button
                  type="button"
                  class="combine-mode-btn"
                  class:active={$toolkitConfig.combineMode === 'SideBySide'}
                  aria-pressed={$toolkitConfig.combineMode === 'SideBySide'}
                  on:click={() => ($toolkitConfig.combineMode = 'SideBySide')}
                >
                  <div class="mini-diagram sbs-mini">
                    <span class="mini-left"></span>
                    <span class="mini-right"></span>
                  </div>
                  <div class="mode-info">
                    <span class="mode-name">Side-by-Side</span>
                    <span class="mode-subtext">Split dual view layout</span>
                  </div>
                </button>
              </div>
            </div>

            <div class="divider"></div>

            <div class="field-group">
              <div class="field-label-row">
                <span class="label">Camera perspective</span>
                <span class="badge badge-yellow text-xs tabular-nums">
                  {compositePerspective === 'reversed_only'
                    ? 'Reversed only'
                    : compositePerspective === 'both'
                    ? 'Both perspectives'
                    : 'Standard only'}
                </span>
              </div>

              <div class="perspective-segmented">
                <button
                  type="button"
                  class="perspective-btn"
                  class:active={compositePerspective === 'standard'}
                  aria-pressed={compositePerspective === 'standard'}
                  on:click={() => setPerspective('standard')}
                >
                  <div class="persp-head">
                    <Camera size={14} class="text-sky-400" />
                    <span class="persp-title">Standard only</span>
                  </div>
                  <span class="persp-desc">Main canvas + selfie inset</span>
                </button>

                <button
                  type="button"
                  class="perspective-btn active-rev"
                  class:active={compositePerspective === 'reversed_only'}
                  aria-pressed={compositePerspective === 'reversed_only'}
                  on:click={() => setPerspective('reversed_only')}
                >
                  <div class="persp-head">
                    <Repeat size={14} class="text-purple-400" />
                    <span class="persp-title">Reversed only</span>
                  </div>
                  <span class="persp-desc">Selfie canvas + main inset</span>
                </button>

                <button
                  type="button"
                  class="perspective-btn active-both"
                  class:active={compositePerspective === 'both'}
                  aria-pressed={compositePerspective === 'both'}
                  on:click={() => setPerspective('both')}
                >
                  <div class="persp-head">
                    <Sparkles size={14} class="text-yellow-400" />
                    <span class="persp-title">Both perspectives</span>
                  </div>
                  <span class="persp-desc">Exports standard &amp; reversed</span>
                </button>
              </div>
            </div>
          </div>
        {/if}
      </section>
    </div>

    <!-- Right Column: Live Output Preview Panel -->
    <section class="preview-column" bind:this={previewPanel} tabindex="-1" aria-label="Photo preview">
      <div class="card preview-sticky-card">
        <div class="preview-header">
          <div>
            <div class="title-group">
              <span class="preview-dot"></span>
              <span class="title-sm font-semibold">
                {isCompositing ? 'Layout preview' : 'Metadata preview'}
              </span>
            </div>
            {#if isCompositing}
              <div class="bereal-preview-caption">
                {$toolkitConfig.combineMode === 'PictureInPicture' ? 'Picture-in-Picture' : 'Side-by-Side Split'}
                · {archiveSample ? 'First readable photo' : 'Layout example'}
              </div>
            {/if}
          </div>
          <span class="badge badge-yellow format-badge tabular-nums">
            {$toolkitConfig.convertFormat === 'Jpeg'
              ? `JPEG ${$toolkitConfig.quality}%`
              : $toolkitConfig.convertFormat === 'Png'
              ? 'PNG Lossless'
              : 'WebP Lossless'}
          </span>
        </div>

        {#if isCompositing}
          <!-- Preview View Mode Selector (Standard vs Reversed) when Both perspectives enabled -->
          {#if compositePerspective === 'both'}
            <div class="preview-angle-tabs">
              <button
                type="button"
                class="angle-tab-btn"
                class:active={previewTab === 'standard'}
                on:click={() => (previewTab = 'standard')}
              >
                Standard Output
              </button>
              <button
                type="button"
                class="angle-tab-btn active-rev"
                class:active={previewTab === 'reversed'}
                on:click={() => (previewTab = 'reversed')}
              >
                <Repeat size={11} />
                <span>Reversed output</span>
              </button>
            </div>
          {:else if compositePerspective === 'reversed_only'}
            <div class="preview-single-angle-banner">
              <Repeat size={12} class="text-purple-400" />
              <span>Reversed Perspective (Selfie Canvas)</span>
            </div>
          {/if}

          <!-- Animated Morphing Canvas Frame -->
          <div class="bereal-preview-frame" class:is-sbs={$toolkitConfig.combineMode === 'SideBySide'}>
            {#if archiveSample}
              <img class="archive-preview-image" src={compositeSample ?? archiveSample.primary}
                alt={compositeSample ? 'Composited sample from your BeReal archive' : 'Sample from your BeReal archive'} />
            {:else}
            <div
              class="morph-stage"
              class:mode-pip={$toolkitConfig.combineMode === 'PictureInPicture'}
              class:mode-sbs={$toolkitConfig.combineMode === 'SideBySide'}
            >
              <!-- Primary Camera Layer (Environment / Landscape) -->
              <div
                class="cam-layer layer-primary"
                class:is-swapped={previewTab === 'reversed' || compositePerspective === 'reversed_only'}
              >
                <div class="camera-badge" title={previewTab === 'reversed' || compositePerspective === 'reversed_only' ? 'Selfie Camera (Front)' : 'Main Camera (Back / Landscape)'}>
                  {#if previewTab === 'reversed' || compositePerspective === 'reversed_only'}
                    <User size={14} class="badge-icon text-purple-300" />
                  {:else}
                    <Mountain size={14} class="badge-icon text-sky-300" />
                  {/if}
                </div>
              </div>

              <!-- Secondary / Selfie Camera Layer (Person Silhouette) -->
              <div
                class="cam-layer layer-secondary"
                class:bereal-preview-inset={$toolkitConfig.combineMode === 'PictureInPicture'}
                class:is-swapped={previewTab === 'reversed' || compositePerspective === 'reversed_only'}
              >
                <div class="pip-lens-circle"></div>
                <div class="camera-badge" title={previewTab === 'reversed' || compositePerspective === 'reversed_only' ? 'Main Camera (Back / Landscape)' : 'Selfie Camera (Front)'}>
                  {#if previewTab === 'reversed' || compositePerspective === 'reversed_only'}
                    <Mountain size={14} class="badge-icon text-sky-300" />
                  {:else}
                    <User size={14} class="badge-icon text-purple-300" />
                  {/if}
                </div>
              </div>
            </div>

            <!-- Dynamic Canvas Spec Overlay (Resolution & Aspect Ratio) -->
            <div class="canvas-spec-overlay tabular-nums" title="Reference dimensions for native BeReal photos">
              <span>{outputSizeEstimate.resolutionText}</span>
              <span class="spec-dot">•</span>
              <span>{outputSizeEstimate.aspectRatioText}</span>
            </div>
            {/if}
          </div>
          {#if archiveSample && !compositeSample}
            <p class="bereal-preview-caption">
              {archiveSample.secondary ? 'This sample has no preview for the selected layout.' : 'The sample has one readable camera image.'}
            </p>
          {/if}
        {:else}
          <!-- Standalone Individual Photos Canvas (No Combination) -->
          <div class="standalone-canvas-grid">
            <div class="standalone-photo-card">
              <div class="standalone-photo-bg primary-preview">
                {#if archiveSample}
                  <img class="archive-preview-image" src={archiveSample.primary} alt="Main camera sample" />
                {/if}
                <div class="camera-tag">
                  <Camera size={12} />
                  <span>primary/</span>
                </div>
                <div class="canvas-spec-overlay standalone-spec tabular-nums" title="Reference dimensions for native BeReal photos">
                  <span>{outputSizeEstimate.resolutionText}</span>
                </div>
              </div>
              <span class="photo-card-label">Primary photo (main)</span>
            </div>

            <div class="standalone-photo-card">
              <div class="standalone-photo-bg secondary-preview">
                {#if archiveSample?.secondary}
                  <img class="archive-preview-image" src={archiveSample.secondary} alt="Selfie camera sample" />
                {/if}
                <div class="camera-tag">
                  <Camera size={12} />
                  <span>secondary/</span>
                </div>
                <div class="canvas-spec-overlay standalone-spec tabular-nums" title="Reference dimensions for native BeReal photos">
                  <span>{outputSizeEstimate.resolutionText}</span>
                </div>
              </div>
              <span class="photo-card-label">Secondary photo (selfie)</span>
            </div>
          </div>
        {/if}

        <!-- Live Output Footprint & Processing Size Panel -->
        <div class="output-size-panel">
          <span class="size-hero-label">Estimated output size</span>
          <div class="size-summary tabular-nums">
            <span class="size-hero-val">~{outputSizeEstimate.formattedTotal}</span>
            <span class="size-file-count">{outputSizeEstimate.totalFileCount.toLocaleString()} {outputSizeEstimate.totalFileCount === 1 ? 'file' : 'files'}</span>
          </div>

          {#if outputSizeEstimate.hasExtraBreakdown}
            <div class="size-breakdown-bar">
              <div class="breakdown-chip tabular-nums text-xs">
                <span class="b-dot dot-yellow"></span>
                <span>Photos: ~{outputSizeEstimate.breakdown.photosFormatted}</span>
              </div>
              {#if outputSizeEstimate.breakdown.motionOrLiveBytes > 0}
                <div class="breakdown-chip tabular-nums text-xs">
                  <span class="b-dot dot-cyan"></span>
                  <span>Live / BTS: ~{outputSizeEstimate.breakdown.motionOrLiveFormatted}</span>
                </div>
              {/if}
              {#if outputSizeEstimate.breakdown.videosBytes > 0}
                <div class="breakdown-chip tabular-nums text-xs">
                  <span class="b-dot dot-purple"></span>
                  <span>Dual videos: ~{outputSizeEstimate.breakdown.videosFormatted}</span>
                </div>
              {/if}
            </div>
          {/if}
        </div>

        <!-- Structured Specifications & Active Options Box -->
        <div class="preview-info-box">
          <div class="info-row">
            <span class="info-label">Target folder</span>
            <code class="info-path-val tabular-nums">
              {#if isCompositing}
                {#if compositePerspective === 'reversed_only'}
                  combined_reversed/
                {:else if compositePerspective === 'both'}
                  combined/ &amp; combined_reversed/
                {:else}
                  combined/
                {/if}
              {:else}
                singles/ (primary/ &amp; secondary/)
              {/if}
            </code>
          </div>

          {#if $toolkitConfig.embedExif || $toolkitConfig.createMotionPhotos || $toolkitConfig.createLivePhotos}
            <ul class="active-features">
              {#if $toolkitConfig.embedExif}
                <li>
                  <MapPin size={14} class="feature-icon text-emerald-400" aria-hidden="true" />
                  <span>Restore capture dates and GPS</span>
                </li>
              {/if}
              {#if $toolkitConfig.createMotionPhotos}
                <li title="SEFH / XMP embedded video">
                  <Film size={14} class="feature-icon text-sky-400" aria-hidden="true" />
                  <span>Create Motion Photos for Samsung and Google</span>
                </li>
              {/if}
              {#if $toolkitConfig.createLivePhotos}
                <li>
                  <Smartphone size={14} class="feature-icon text-rose-400" aria-hidden="true" />
                  <span>Create Apple Live Photos ({$toolkitConfig.packageLivePhotos ? '.pvt packages' : '.jpg + .mov'})</span>
                </li>
              {/if}
            </ul>
          {/if}
        </div>

        <!-- Start Processing Button -->
        <div class="action-footer preview-action-footer">
          <button
            type="button"
            class="btn btn-accent-yellow btn-lg w-full"
            class:btn-disabled-look={!isConfigValid}
            disabled={checkingDestination}
            on:click={handleStartProcessing}
          >
            <Play size={16} fill="currentColor" />
            <span>{checkingDestination ? "Checking destination…" : "Start processing archive"}</span>
          </button>
        </div>
      </div>
    </section>
  </div>
</div>

<!-- Overwrite Confirmation Modal -->
<Modal
  bind:open={showOverwriteModal}
  title="Overwrite existing export?"
  maxWidth="460px"
>
  <div class="overwrite-modal-content">
    <div class="overwrite-modal-icon-wrap">
      <AlertTriangle size={26} class="text-amber-400" />
    </div>
    <div class="overwrite-modal-text">
      <p class="text-white font-semibold">
        The destination folder already contains <strong class="text-amber-400 tabular-nums">{overwriteFileCount}</strong> existing files:
      </p>
      <p class="text-secondary text-xs tabular-nums path-preview-box">
        {$toolkitConfig.outputPath}
      </p>
      <p class="text-muted text-xs">
        Would you like to overwrite and replace existing files with this new export?
      </p>
    </div>
  </div>

  <svelte:fragment slot="footer">
    <div class="modal-actions-row">
      <button type="button" class="btn btn-secondary btn-sm" on:click={() => (showOverwriteModal = false)}>
        Cancel
      </button>
      <button type="button" class="btn btn-accent-yellow btn-sm" on:click={executeToolkitStart}>
        <Repeat size={14} />
        <span>Overwrite existing files</span>
      </button>
    </div>
  </svelte:fragment>
</Modal>

<style>
  .option-note { color: var(--text-secondary); font-size: var(--type-support); line-height: 1.6; margin: 10px 0; }
  .config-view {
    --editor-accent: #b2d6ee;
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

  .section-title-row {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .options-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 300px), 1fr));
    max-inline-size: 720px;
    gap: 12px;
    align-items: start;
  }

  .field-group {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
  }

  .field-group .label {
    font-size: var(--type-control);
    font-weight: 500;
  }

  .format-field-group {
    max-width: 280px;
  }

  .custom-format-selector {
    display: flex;
    background: #0c0c10;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-md);
    padding: 3px;
    gap: 3px;
    min-height: 36px;
    flex-wrap: wrap;
    align-items: center;
  }

  .format-pill {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 4px;
    min-height: 28px;
    padding: 4px 6px;
    background: transparent;
    border: 1px solid transparent;
    border-radius: calc(var(--radius-sm) - 1px);
    cursor: pointer;
    transition: all var(--transition-fast);
    color: var(--text-secondary);
    font-size: var(--type-support);
    font-weight: 600;
  }

  .format-pill:hover {
    color: var(--text-main);
    background: #181822;
  }

  .format-pill.active {
    background: rgba(255, 230, 0, 0.16);
    color: #ffe600;
    border-color: rgba(255, 230, 0, 0.35);
    box-shadow: 0 0 10px rgba(255, 230, 0, 0.12);
  }

  .pill-name {
    font-size: var(--type-support);
  }

  .pill-ext {
    font-size: var(--type-caption);
    font-variant-numeric: tabular-nums;
    color: var(--text-muted);
  }

  .format-pill.active .pill-ext {
    color: rgba(255, 230, 0, 0.7);
  }

  /* ── Live Format Footprint Preview Callout in Section 2 ── */
  .format-size-callout {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 10px;
    background: rgba(255, 230, 0, 0.05);
    border: 1px solid rgba(255, 230, 0, 0.2);
    border-radius: var(--radius-md);
    padding: 8px 12px;
    margin-top: 10px;
    font-size: var(--type-support);
  }

  .callout-left {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }

  .callout-text {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    flex-wrap: wrap;
    color: var(--text-secondary);
  }

  .callout-sep {
    color: var(--border-medium);
    margin: 0 2px;
  }

  .callout-pill {
    background: #14141d;
    border: 1px solid var(--border-medium);
    padding: 2.5px 7px;
    border-radius: var(--radius-sm);
    color: #94a3b8;
    flex-shrink: 0;
    font-size: var(--type-caption);
  }

  .metadata-banner {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    background: #0d0d10;
    border: 1px solid var(--border-subtle);
    padding: 10px;
    border-radius: var(--radius-md);
  }

  .meta-item {
    min-block-size: 59px;
    flex: 1 1 min(100%, 112px);
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
    text-align: center;
    align-items: center;
    background: #111116;
    padding: 8px;
    border-radius: var(--radius-sm);
    border: 1px solid rgba(255, 255, 255, 0.03);
  }

  .meta-icon-label {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }

  .meta-label {
    font-size: var(--type-caption);
    color: var(--text-muted);
  }

  .meta-span-row {
    min-block-size: 26px;
    flex: 0 0 100%;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding-top: 6px;
    border-top: 1px solid rgba(255, 255, 255, 0.04);
    font-size: var(--type-support);
  }

  .meta-span-val {
    color: var(--text-main);
    font-weight: 500;
  }

  .meta-retake-pill {
    font-size: var(--type-caption);
    color: #fb923c;
    background: rgba(251, 146, 60, 0.1);
    border: 1px solid rgba(251, 146, 60, 0.25);
    padding: 1px 7px;
    border-radius: var(--radius-full);
  }

  .archive-scanning {
    border: 1px solid var(--border-subtle);
    background: var(--bg-input);
  }

  .archive-scan-label {
    display: flex;
    align-items: center;
    gap: 7px;
    color: var(--text-main);
    font-size: var(--text-sm);
  }

  .archive-scan-label :global(svg) { color: var(--accent); }

  .scan-profile-placeholder, .scan-retakes-placeholder { display: none; }

  @container (max-width: 425px) {
    :is(.archive-scanning, .valid-card) .diag-header {
      display: grid;
      grid-template-columns: minmax(0, 1fr);
      min-block-size: 64px;
    }

    .valid-card .user-pill { justify-self: start; }

    .meta-span-row {
      min-block-size: 52px;
      align-content: center;
    }

    .scan-profile-placeholder { display: block; }
    .scan-retakes-placeholder {
      display: grid;
      place-items: center;
      flex-basis: 100%;
    }
  }

  .diagnostic-card {
    container-type: inline-size;
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 14px;
    border-radius: var(--radius-md);
    transition: all var(--transition-fast);
  }

  .valid-card {
    background: rgba(16, 185, 129, 0.04);
    border: 1px solid rgba(16, 185, 129, 0.25);
  }

  .invalid-card {
    background: rgba(239, 68, 68, 0.06);
    border: 1px solid rgba(239, 68, 68, 0.35);
    box-shadow: 0 0 16px rgba(239, 68, 68, 0.08);
  }

  .diag-header {
    min-block-size: 30px;
    display: flex;
    justify-content: space-between;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
  }

  .archive-retry {
    align-self: flex-start;
  }

  .badge-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }

  .status-pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 3px 10px;
    border-radius: var(--radius-full);
    font-size: var(--type-support);
    font-weight: 600;
    letter-spacing: 0.01em;
  }

  .status-pill-success {
    background: rgba(16, 185, 129, 0.15);
    color: #34d399;
    border: 1px solid rgba(16, 185, 129, 0.35);
  }

  .status-pill-error {
    background: rgba(239, 68, 68, 0.18);
    color: #f87171;
    border: 1px solid rgba(239, 68, 68, 0.45);
  }

  .type-pill {
    font-size: var(--type-caption);
    padding: 2px 8px;
    border-radius: var(--radius-full);
    background: #181820;
    color: var(--text-secondary);
    border: 1px solid var(--border-subtle);
  }

  .user-pill {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    font-size: var(--type-control);
    background: #181820;
    padding: 3px 12px 3px 4px;
    border-radius: var(--radius-full);
    border: 1px solid var(--border-subtle);
  }

  .user-avatar-img {
    width: 22px;
    height: 22px;
    border-radius: 50%;
    object-fit: cover;
    display: inline-block;
    border: none;
    flex-shrink: 0;
  }

  .user-avatar-initials {
    width: 22px;
    height: 22px;
    border-radius: 50%;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: #ffffff;
    font-size: var(--type-caption);
    font-weight: 700;
    line-height: 1;
    letter-spacing: -0.2px;
    flex-shrink: 0;
    user-select: none;
    box-shadow: 0 1px 2px rgba(0, 0, 0, 0.4);
  }

  .warning-callout {
    background: color-mix(in srgb, var(--status-warning) 6%, var(--bg-card));
    border: 1px solid color-mix(in srgb, var(--status-warning) 28%, var(--border-subtle));
    padding: 12px 14px;
    border-radius: var(--radius-md);
  }

  .warning-header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 10px;
  }

  .warning-header :global(.archive-warning-icon) {
    color: var(--status-warning);
    flex-shrink: 0;
  }

  .warning-messages {
    flex: 1 1 240px;
    min-width: 0;
    color: var(--text-main);
    font-size: var(--type-control);
    font-weight: 600;
  }

  .warning-messages p + p {
    margin-top: 4px;
  }

  .warning-toggle {
    margin-inline-start: auto;
    white-space: nowrap;
  }

  .missing-files-details {
    margin-top: 12px;
    padding-top: 10px;
    border-top: 1px solid var(--border-medium);
  }

  .missing-files-title {
    color: var(--text-secondary);
    font-size: var(--type-support);
    font-weight: 600;
  }

  .missing-files-list {
    list-style: none;
    margin: 0;
    padding: 2px 0 0;
  }

  .missing-file-item {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 4px 16px;
    padding: 8px 0;
    font-size: var(--type-support);
  }

  .missing-file-item + .missing-file-item {
    border-top: 1px solid var(--border-subtle);
  }

  .missing-file-item:last-child {
    padding-bottom: 0;
  }

  .mf-path {
    flex: 1 1 360px;
    min-width: 0;
    overflow-wrap: anywhere;
    color: var(--text-main);
    user-select: text;
  }

  .mf-meta, .mf-time {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    color: var(--text-secondary);
  }

  .mf-meta {
    flex-wrap: wrap;
    gap: 6px 10px;
  }

  .mf-cam {
    padding: 2px 6px;
    border-radius: var(--radius-sm);
    background: var(--bg-card-hover);
    text-transform: capitalize;
    font-size: var(--type-caption);
    font-weight: 600;
  }

  .error-callout-body {
    display: flex;
    flex-direction: column;
    gap: 10px;
    font-size: var(--type-control);
  }

  .error-lead {
    color: #fca5a5;
    font-weight: 500;
  }

  .error-reasons-list {
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding-left: 0;
  }

  .error-reasons-list li {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    color: #fecaca;
    font-size: var(--type-support);
    line-height: 1.4;
  }

  .gdpr-guide-tip {
    display: flex;
    flex-direction: column;
    gap: 8px;
    background: rgba(56, 189, 248, 0.07);
    border: 1px solid rgba(56, 189, 248, 0.22);
    padding: 12px 14px;
    border-radius: var(--radius-md);
    font-size: var(--type-support);
    color: var(--text-secondary);
    line-height: 1.4;
  }

  .gdpr-guide-head {
    display: flex;
    align-items: center;
    gap: 7px;
    color: #e0f2fe;
    font-size: var(--type-support);
  }

  .gdpr-step-list {
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding-left: 0;
    margin: 0;
  }

  .gdpr-step-list li {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    color: var(--text-secondary);
  }

  .step-badge {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 17px;
    height: 17px;
    border-radius: 50%;
    background: rgba(56, 189, 248, 0.2);
    border: 1px solid rgba(56, 189, 248, 0.4);
    color: #38bdf8;
    font-size: var(--type-caption);
    font-weight: 700;
    flex-shrink: 0;
    margin-top: 1px;
  }

  .action-footer {
    display: flex;
    justify-content: flex-end;
    padding-top: 10px;
  }

  .preview-action-footer {
    display: flex;
    width: 100%;
    padding-top: 4px;
  }

  .preview-action-footer .w-full {
    width: 100%;
    justify-content: center;
    padding: 10px 16px;
    font-size: var(--type-control);
    font-weight: 700;
  }

  /* ── Right Column / Live Mockup ── */
  .preview-column {
    position: sticky;
    top: 14px;
    scroll-margin-top: 14px;
    padding-block-end: 24px;
    min-width: 0;
  }

  .preview-sticky-card {
    display: flex;
    flex-direction: column;
    gap: 10px;
    background: #181f27;
    padding: clamp(14px, 2vw, 28px);
    border-radius: var(--radius-lg);
    border: 1px solid var(--border-medium);
  }

  .preview-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
  }

  .preview-dot {
    width: 8px;
    height: 8px;
    background: #ffe600;
    border-radius: 50%;
    flex-shrink: 0;
  }

  .title-group {
    display: flex;
    align-items: center;
    gap: 8px;
    white-space: nowrap;
    min-width: 0;
  }

  .format-badge {
    white-space: nowrap;
    flex-shrink: 0;
  }

  /* ── Perspective Segmented Selector ── */
  .perspective-segmented {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 150px), 1fr));
    gap: 10px;
  }

  .perspective-btn {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    justify-content: center;
    min-height: 72px;
    padding: 10px 14px;
    background: #0e0e13;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-md);
    cursor: pointer;
    text-align: left;
    transition: all var(--transition-fast);
    gap: 3px;
  }

  .perspective-btn:hover {
    background: #15151e;
    border-color: rgba(255, 255, 255, 0.15);
  }

  .perspective-btn.active {
    background: rgba(56, 189, 248, 0.08);
    border-color: rgba(56, 189, 248, 0.4);
    box-shadow: 0 0 12px rgba(56, 189, 248, 0.1);
  }

  .perspective-btn.active-rev.active {
    background: rgba(168, 85, 247, 0.1);
    border-color: rgba(168, 85, 247, 0.45);
    box-shadow: 0 0 12px rgba(168, 85, 247, 0.15);
  }

  .perspective-btn.active-both.active {
    background: rgba(255, 230, 0, 0.08);
    border-color: rgba(255, 230, 0, 0.4);
    box-shadow: 0 0 12px rgba(255, 230, 0, 0.12);
  }

  .persp-head {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .persp-head :global(svg) {
    flex-shrink: 0;
  }

  .persp-title {
    font-size: var(--type-control);
    font-weight: 600;
    color: var(--text-main);
  }

  .persp-desc {
    font-size: var(--type-support);
    color: var(--text-secondary);
    line-height: 1.4;
  }

  .canvas-spec-overlay {
    position: absolute;
    bottom: 8px;
    right: 8px;
    background: rgba(0, 0, 0, 0.78);
    backdrop-filter: blur(8px);
    border: 1px solid rgba(255, 255, 255, 0.16);
    border-radius: var(--radius-sm);
    padding: 2.5px 8px;
    font-size: var(--type-caption);
    color: #e2e8f0;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    pointer-events: none;
    z-index: 10;
    box-shadow: 0 2px 8px rgba(0, 0, 0, 0.6);
  }

  .standalone-spec {
    position: static;
    margin-left: auto;
    background: rgba(0, 0, 0, 0.65);
    padding: 2px 6px;
    font-size: var(--type-caption);
  }

  .spec-dot {
    color: #ffe600;
    font-size: 9px;
  }

  /* ── Combine Mode Segmented Cards ── */
  .combine-mode-segmented {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 210px), 1fr));
    gap: 10px;
  }

  .combine-mode-btn {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 76px;
    padding: 12px 14px;
    background: #0e0e13;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-md);
    cursor: pointer;
    text-align: left;
    transition: all var(--transition-fast);
  }

  .combine-mode-btn:hover {
    background: #15151e;
    border-color: rgba(255, 255, 255, 0.15);
  }

  .combine-mode-btn.active {
    background: rgba(255, 230, 0, 0.08);
    border-color: rgba(255, 230, 0, 0.4);
    box-shadow: 0 0 14px rgba(255, 230, 0, 0.12);
  }

  .mini-diagram {
    width: 32px;
    height: 40px;
    background: #1c1c26;
    border: 1px solid rgba(255, 255, 255, 0.15);
    border-radius: 4px;
    position: relative;
    flex-shrink: 0;
    overflow: hidden;
  }

  .combine-mode-btn.active .mini-diagram {
    border-color: rgba(255, 230, 0, 0.6);
  }

  .pip-mini .mini-bg {
    position: absolute;
    inset: 0;
    background: #1e293b;
  }

  .pip-mini .mini-inset {
    position: absolute;
    top: 2px;
    left: 2px;
    width: 10px;
    height: 13px;
    background: #ffe600;
    border-radius: 2px;
    border: 1px solid #000000;
  }

  .sbs-mini {
    display: flex;
    gap: 1px;
    background: #000000;
  }

  .sbs-mini .mini-left {
    flex: 1;
    background: #334155;
    height: 100%;
  }

  .sbs-mini .mini-right {
    flex: 1;
    background: #ffe600;
    height: 100%;
  }

  .mode-info {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .mode-name {
    font-size: var(--type-control);
    font-weight: 600;
    color: var(--text-main);
  }

  .combine-mode-btn.active .mode-name {
    color: #ffe600;
  }

  .mode-subtext {
    font-size: var(--type-support);
    color: var(--text-secondary);
    line-height: 1.4;
  }

  /* ── Morphing Stage Canvas ── */
  .bereal-preview-frame {
    transition: aspect-ratio 0.45s cubic-bezier(0.16, 1, 0.3, 1), max-width 0.45s cubic-bezier(0.16, 1, 0.3, 1);
  }

  .bereal-preview-frame.is-sbs {
    aspect-ratio: 3 / 2;
    max-width: min(460px, 47dvh);
  }

  .archive-preview-image {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: contain;
    background: var(--bg-input);
  }

  .morph-stage {
    position: relative;
    width: 100%;
    height: 100%;
  }

  .cam-layer {
    position: absolute;
    box-sizing: border-box;
    overflow: hidden;
    transition: all 0.48s cubic-bezier(0.16, 1, 0.3, 1);
  }

  /* Mode: Picture-in-Picture */
  .morph-stage.mode-pip .layer-primary {
    top: 0;
    left: 0;
    width: 100%;
    height: 100%;
    border-radius: 0;
    border-right: none;
    z-index: 1;
    background: linear-gradient(135deg, #1e293b 0%, #0f172a 100%);
  }

  .morph-stage.mode-pip .layer-primary.is-swapped {
    background: linear-gradient(135deg, #312e81 0%, #1e1b4b 100%);
  }

  .morph-stage.mode-pip .layer-secondary {
    z-index: 10;
  }

  .morph-stage.mode-pip .layer-secondary.is-swapped {
    --bereal-preview-inset-fill: linear-gradient(135deg, #1e293b 0%, #0f172a 100%);
  }

  /* Mode: Side-by-Side */
  .morph-stage.mode-sbs .layer-primary {
    top: 0;
    left: 0;
    width: calc(50% - 1px);
    height: 100%;
    border-radius: 0;
    border-right: 2px solid rgba(0, 0, 0, 0.95);
    z-index: 1;
    background: linear-gradient(135deg, #1e293b 0%, #0f172a 100%);
  }

  .morph-stage.mode-sbs .layer-primary.is-swapped {
    background: linear-gradient(135deg, #312e81 0%, #1e1b4b 100%);
  }

  .morph-stage.mode-sbs .layer-secondary {
    top: 0;
    left: 50%;
    width: 50%;
    height: 100%;
    aspect-ratio: auto;
    border-radius: 0;
    border: none;
    box-shadow: none;
    z-index: 1;
    background: linear-gradient(135deg, #312e81 0%, #1e1b4b 100%);
  }

  .morph-stage.mode-sbs .layer-secondary.is-swapped {
    background: linear-gradient(135deg, #1e293b 0%, #0f172a 100%);
  }

  /* Smooth Unified Camera Badges (Icon-Only) */
  .camera-badge {
    position: absolute;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    background: rgba(0, 0, 0, 0.75);
    backdrop-filter: blur(6px);
    border: 1px solid rgba(255, 255, 255, 0.18);
    border-radius: var(--radius-sm);
    color: #ffffff;
    user-select: none;
    transition: all 0.48s cubic-bezier(0.16, 1, 0.3, 1);
  }

  .morph-stage.mode-pip .layer-primary .camera-badge {
    bottom: 10px;
    left: 10px;
    padding: 4px;
  }

  .morph-stage.mode-pip .layer-secondary .camera-badge {
    top: 6px;
    left: 6px;
    padding: 3px;
  }

  .morph-stage.mode-sbs .layer-primary .camera-badge,
  .morph-stage.mode-sbs .layer-secondary .camera-badge {
    bottom: 8px;
    left: 8px;
    padding: 4px;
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
    transition: opacity 0.35s ease, transform 0.45s cubic-bezier(0.16, 1, 0.3, 1);
  }

  .morph-stage.mode-sbs .pip-lens-circle {
    opacity: 0;
    transform: translate(-50%, -50%) scale(0.4);
    pointer-events: none;
  }

  /* ── Perspective Angle Tabs (Both Angles Mode) ── */
  .preview-angle-tabs {
    display: flex;
    background: #0d0d12;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-md);
    padding: 3px;
    gap: 3px;
  }

  .angle-tab-btn {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 5px;
    padding: 5px 8px;
    font-size: var(--type-caption);
    font-weight: 600;
    color: var(--text-muted);
    background: transparent;
    border: none;
    border-radius: var(--radius-sm);
    cursor: pointer;
    transition: all var(--transition-fast);
  }

  .angle-tab-btn:hover {
    color: var(--text-main);
  }

  .angle-tab-btn.active {
    background: rgba(255, 230, 0, 0.16);
    color: #ffe600;
  }

  .angle-tab-btn.active-rev.active {
    background: rgba(168, 85, 247, 0.2);
    color: #c084fc;
  }

  .preview-single-angle-banner {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    padding: 5px 10px;
    background: rgba(168, 85, 247, 0.1);
    border: 1px solid rgba(168, 85, 247, 0.25);
    border-radius: var(--radius-md);
    font-size: var(--type-caption);
    font-weight: 600;
    color: #d8b4fe;
  }

  /* ── Live Output Processing Size Widget ── */
  .output-size-panel {
    display: flex;
    flex-direction: column;
    gap: 8px;
    background: linear-gradient(180deg, #13131c 0%, #0c0c11 100%);
    border: 1px solid rgba(255, 230, 0, 0.22);
    border-radius: var(--radius-md);
    padding: 10px 12px;
    box-shadow: 0 4px 18px rgba(0, 0, 0, 0.45);
  }

  .size-summary {
    display: flex;
    align-items: baseline;
    flex-wrap: wrap;
    gap: 2px 10px;
  }

  .size-file-count {
    color: var(--text-secondary);
    font-size: var(--type-support);
  }

  .size-hero-label {
    font-size: var(--type-caption);
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--text-muted);
  }

  .size-hero-val {
    font-size: 20px;
    font-weight: 800;
    line-height: 1.15;
    color: #ffe600;
    letter-spacing: -0.02em;
    text-shadow: 0 0 16px rgba(255, 230, 0, 0.3);
  }

  .size-breakdown-bar {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 12px;
    padding-top: 7px;
    border-top: 1px solid rgba(255, 255, 255, 0.06);
  }

  .breakdown-chip {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    color: var(--text-secondary);
    font-size: var(--type-caption);
  }

  .b-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    flex-shrink: 0;
  }

  .b-dot.dot-yellow {
    background: #ffe600;
    box-shadow: 0 0 6px rgba(255, 230, 0, 0.8);
  }

  .b-dot.dot-cyan {
    background: #38bdf8;
    box-shadow: 0 0 6px rgba(56, 189, 248, 0.8);
  }

  .b-dot.dot-purple {
    background: #c084fc;
    box-shadow: 0 0 6px rgba(192, 132, 252, 0.8);
  }

  /* ── Structured Preview Info Box ── */
  .preview-info-box {
    display: flex;
    flex-direction: column;
    gap: 8px;
    background: #0d0d12;
    border: 1px solid var(--border-subtle);
    padding: 10px 12px;
    border-radius: var(--radius-md);
  }

  .info-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    font-size: var(--type-support);
  }

  .info-label {
    color: var(--text-secondary);
    font-weight: 500;
  }

  .info-path-val {
    font-family: var(--font-ui);
    font-size: var(--type-caption);
    color: #fbbf24;
    background: rgba(0, 0, 0, 0.35);
    padding: 2px 6px;
    border-radius: 4px;
    border: 1px solid rgba(251, 191, 36, 0.2);
  }

  .active-features {
    display: flex;
    flex-direction: column;
    gap: 6px;
    list-style: none;
    margin: 0;
    padding: 8px 0 0;
    border-top: 1px solid var(--border-subtle);
  }

  .active-features li {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: var(--type-support);
    color: var(--text-secondary);
  }

  .active-features :global(.feature-icon) {
    flex-shrink: 0;
  }

  /* Standalone Individual Photos Grid */
  .standalone-canvas-grid {
    margin-block-end: 10px;
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
    width: 100%;
  }

  .standalone-photo-card {
    display: flex;
    flex-direction: column;
    gap: 6px;
    align-items: center;
  }

  .standalone-photo-bg {
    position: relative;
    overflow: hidden;
    width: 100%;
    aspect-ratio: 3 / 4;
    border-radius: var(--radius-md);
    border: 1px solid var(--border-medium);
    display: flex;
    align-items: flex-end;
    padding: 8px;
    box-shadow: 0 4px 12px rgba(0, 0, 0, 0.5);
  }

  .primary-preview {
    background: linear-gradient(135deg, #1e293b 0%, #0f172a 100%);
  }

  .secondary-preview {
    background: linear-gradient(135deg, #312e81 0%, #1e1b4b 100%);
  }

  .photo-card-label {
    font-size: var(--type-caption);
    color: var(--text-secondary);
    font-weight: 500;
    text-align: center;
  }

  .overwrite-modal-content {
    display: flex;
    gap: 16px;
    align-items: flex-start;
  }

  .overwrite-modal-icon-wrap {
    width: 44px;
    height: 44px;
    border-radius: var(--radius-md);
    background: rgba(245, 158, 11, 0.12);
    border: 1px solid rgba(245, 158, 11, 0.3);
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .overwrite-modal-text {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: 0;
  }

  .path-preview-box {
    background: #09090d;
    padding: 8px 10px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border-subtle);
    word-break: break-all;
    max-height: 80px;
    overflow-y: auto;
  }

  .media-filter-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 8px 14px;
    background: rgba(255, 255, 255, 0.025);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-md);
    margin-bottom: -4px;
  }

  .media-filter-label {
    font-size: var(--type-support);
    font-weight: 600;
    color: var(--text-muted);
    text-transform: uppercase;
    letter-spacing: 0.05em;
  }

  .media-filter-pills {
    min-inline-size: 0;
    min-block-size: 26px;
    overflow-x: auto;
    scrollbar-width: none;
    display: flex;
    gap: 6px;
    align-items: center;
  }

  .media-filter-pill {
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 3.5px 9px;
    background: #14141d;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-full);
    font-size: var(--type-caption);
    font-weight: 500;
    color: var(--text-secondary);
    cursor: pointer;
    transition: all var(--transition-fast);
  }

  .media-filter-pill:hover {
    color: #ffffff;
    border-color: var(--border-medium);
    background: #1b1b26;
  }

  .media-filter-pill.active {
    background: rgba(255, 230, 0, 0.12);
    border-color: rgba(255, 230, 0, 0.5);
    color: #ffe600;
    font-weight: 600;
  }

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
