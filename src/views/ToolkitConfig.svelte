<script lang="ts">
  import NavigationState from '$components/NavigationState.svelte';
  import { onMount } from 'svelte';
  import { cancelledOutputCount } from '$lib/jobCancellation';
  import { get } from 'svelte/store';
  import {
    currentView,
    toolkitConfig,
    toolkitResult,
    archiveMetadata,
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
  import RefreshCw from 'lucide-svelte/icons/refresh-cw';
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
  import FilePicker from '$components/FilePicker.svelte';
  import DateRangePicker from '$components/DateRangePicker.svelte';
  import TimezonePicker from '$components/TimezonePicker.svelte';

  let commonTimezones: TimezoneOption[] = [];
  let scanning = false;
  let showMissingDetails = false;
  let showJsonViewer = false;
  let selectedMemoriesCount = 0;
  let previewTab: 'standard' | 'reversed' | 'sidebyside' = 'standard';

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

    // 6. Dual Videos (if videos in archive)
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
      ? '3000 × 2000 px'
      : '1500 × 2000 px';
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
  let activeScanPath = '';

  async function handleArchiveChange(path: string, force: boolean = false) {
    if (!path || path.trim().length === 0) {
      archiveMetadata.set(null);
      $lastScannedArchivePath = '';
      activeScanPath = '';
      return;
    }
    // Skip re-scan if in demo mode or if already scanned
    if (isDemoExplicitlyRequested() && $archiveMetadata && $archiveMetadata.isValid && $archiveMetadata.entryCount > 0) {
      activeScanPath = path;
      return;
    }
    if (!force && path === activeScanPath && $archiveMetadata && $archiveMetadata.isValid && $archiveMetadata.entryCount > 0) {
      return;
    }
    activeScanPath = path;
    $lastScannedArchivePath = path;
    scanning = true;
    showMissingDetails = false;
    try {
      const meta = await scanArchive(path);
      archiveMetadata.set(meta);

      if (meta.isValid && !$toolkitConfig.outputPath) {
        $toolkitConfig.outputPath = getSensibleOutputPath(path);
      }
    } catch (e: any) {
      archiveMetadata.set(null);
      activeError.set({
        title: 'Archive Scan Failed',
        message: 'Could not parse the provided BeReal data archive.',
        details: String(e),
      });
    } finally {
      scanning = false;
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

    if (isDemoExplicitlyRequested()) {
      if ($toolkitConfig.inputPath) activeScanPath = $toolkitConfig.inputPath;
      return;
    }
    if ($toolkitConfig.inputPath) {
      handleArchiveChange($toolkitConfig.inputPath);
    }
  });

  let prevInputPath = '';
  $: if (!isDemoExplicitlyRequested() && ($toolkitConfig.inputPath !== prevInputPath || (!$archiveMetadata && $toolkitConfig.inputPath))) {
    prevInputPath = $toolkitConfig.inputPath;
    if (debounceTimer) clearTimeout(debounceTimer);
    if (!$toolkitConfig.inputPath || $toolkitConfig.inputPath.trim().length === 0) {
      archiveMetadata.set(null);
      $lastScannedArchivePath = '';
      activeScanPath = '';
    } else {
      debounceTimer = setTimeout(() => {
        handleArchiveChange($toolkitConfig.inputPath);
      }, 200);
    }
  }

  let missingInputPath = false;
  let missingOutputPath = false;

  $: isArchiveValid = Boolean($archiveMetadata && $archiveMetadata.isValid && $archiveMetadata.entryCount > 0);
  $: isConfigValid = Boolean($toolkitConfig.inputPath && $toolkitConfig.outputPath && isArchiveValid && !scanning);

  let showOverwriteModal = false;
  let overwriteFileCount = 0;

  async function handleStartProcessing() {
    missingInputPath = !$toolkitConfig.inputPath || $toolkitConfig.inputPath.trim() === '';
    missingOutputPath = !$toolkitConfig.outputPath || $toolkitConfig.outputPath.trim() === '';

    if (missingInputPath || missingOutputPath) {
      activeError.set({
        title: 'Missing Required Folder Paths',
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

    try {
      const destStatus = await checkToolkitConflicts($toolkitConfig);
      if (destStatus.exists && destStatus.fileCount > 0) {
        overwriteFileCount = destStatus.fileCount;
        showOverwriteModal = true;
        return;
      }
    } catch (e) {
      console.warn('Toolkit conflict check error:', e);
    }

    executeToolkitStart();
  }

  async function executeToolkitStart() {
    showOverwriteModal = false;
    const targetCount = selectedMemoriesCount || $archiveMetadata?.entryCount || 0;
    const config = { ...$toolkitConfig };
    const finalOutputPath = config.outputPath;
    const jobDateRange = dateRangeLabel;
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
      stage: 'Scanning',
      current: 0,
      total: targetCount,
      percentage: 0,
    });
    isProcessing.set(true);

    const unlistenProgress = await onJobProgress(job.id, (p) => {
      updateActiveJobProgress(job.id, p);
      if (get(progressState).jobId === job.id) progressState.set(p);
    });

    const unlistenLog = await onJobLog(job.id, (l) => {
      appendActiveJobLog(job.id, l);
      if (get(progressState).jobId === job.id) liveLogs.update((logs) => [...logs.slice(-499), l]);
    });

    startToolkit(config, job.id)
      .then((res) => {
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
          details: `${savedCount} ${savedCount === 1 ? 'output' : 'outputs'} saved · ${res.filesSkipped} skipped · ${res.errors.length} errors`,
        });
        if (get(currentView) === 'processing' && get(progressState).jobId === job.id) {
          completion.set({ type: 'toolkit', result: res, logs: get(liveLogs), createCombined: config.createCombined });
          currentView.set('complete');
        }
      })
      .catch((e: unknown) => {
        const keptFiles = cancelledOutputCount(e);
        if (keptFiles !== undefined) {
          cancelActiveJobById(job.id);
          if (keptFiles > 0) {
            recordActivity({
              type: 'toolkit',
              title: 'Photo Processing',
              outputPath: job.outputPath,
              inputPath: job.inputPath,
              durationSecs: (Date.now() - job.startTime) / 1000,
              status: 'cancelled',
              itemCount: keptFiles,
              dateRange: jobDateRange,
              details: `${keptFiles} ${keptFiles === 1 ? 'file' : 'files'} kept`,
            });
          }
          if (get(currentView) === 'processing' && get(progressState).jobId === job.id) currentView.set('toolkit-config');
          return;
        }
        errorActiveJob(job.id, String(e));
        activeError.set({
          title: 'Processing Failed',
          message: 'An error occurred during BeReal photo processing.',
          details: String(e),
        });
        if (get(currentView) === 'processing' && get(progressState).jobId === job.id) {
          currentView.set('toolkit-config');
        }
      })
      .finally(() => {
        clearCancellationRequest(job.id);
        if (get(progressState).jobId === job.id) isProcessing.set(false);
        unlistenProgress();
        unlistenLog();
      });

    currentView.set('processing');
  }
  let previewPanel: HTMLElement;
</script>

<NavigationState name="missing-files" bind:value={showMissingDetails} initial={false} layer={true} />

<NavigationState group="photo-preview" name="photo-preview-tab" bind:value={previewTab} initial={'standard'} layer={false} />

<div class="config-view">
  <!-- Top Bar -->
  <div class="top-nav">
    <div class="header-titles">
      <h1 class="title-md font-bold">Photo Processing Suite</h1>
      <span class="badge badge-yellow">Live Preview</span>
    </div>
    <button
      type="button"
      class="btn btn-secondary btn-sm preview-shortcut"
      on:click={() => {
        previewPanel.focus({ preventScroll: true });
        previewPanel.scrollIntoView({ block: 'start' });
      }}
    >Preview &amp; export</button>
  </div>

  <div class="main-layout">
    <!-- Left Column: Settings Form -->
    <div class="form-column">
      <!-- 1. Input / Output Targets -->
      <div class="card section-card">
        <div class="section-title-row">
          <FolderArchive size={18} class="text-amber-400" />
          <h2 class="title-sm">1. Select Archive &amp; Output</h2>
        </div>

        <FilePicker
          id="toolkit-input-path"
          label="BeReal Archive (ZIP File or Extracted Folder)"
          placeholder="Select your BeReal GDPR .zip or unzipped folder..."
          isDirectory={false}
          allowBoth={true}
          fileExtensions={['zip']}
          dialogTitle="Select BeReal Data Archive"
          required={true}
          isMissing={missingInputPath}
          bind:value={$toolkitConfig.inputPath}
        />

        <FilePicker
          id="toolkit-output-path"
          label="Output Destination Directory"
          placeholder="Select output folder for processed photos..."
          isDirectory={true}
          dialogTitle="Select Output Directory"
          required={true}
          isMissing={missingOutputPath}
          bind:value={$toolkitConfig.outputPath}
        />

        {#if scanning}
          <div class="status-box-scanning">
            <span class="spinner-icon flex items-center">
              <RefreshCw size={16} class="text-amber-400" />
            </span>
            <span>Scanning archive and verifying BeReal export integrity...</span>
          </div>
        {:else if $archiveMetadata}
          {#if $archiveMetadata.isValid}
            <!-- Valid Archive Diagnostic Card -->
            <div class="diagnostic-card valid-card">
              <div class="diag-header">
                <div class="badge-row">
                  <span class="status-pill status-pill-success">
                    <CheckCircle size={13} />
                    <span>Valid BeReal Archive</span>
                  </span>
                  <span class="type-pill">
                    {$archiveMetadata.archiveType === 'Zip' ? 'ZIP Archive' : 'Extracted Folder'}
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
                <!-- 1. Total Memories -->
                <div class="meta-item">
                  <div class="meta-icon-label">
                    <Camera size={12} class="text-amber-400" />
                    <span class="meta-label">Total Memories</span>
                  </div>
                  <strong class="text-amber-400 tabular-nums">{$archiveMetadata.validPostCount}</strong>
                </div>

                <!-- 2. BTS Videos -->
                <div class="meta-item">
                  <div class="meta-icon-label">
                    <Clapperboard size={12} class="text-sky-400" />
                    <span class="meta-label">BTS Videos</span>
                  </div>
                  <strong class="text-sky-400 tabular-nums">{$archiveMetadata.btsCount}</strong>
                </div>

                <!-- 3. Dual Videos -->
                <div class="meta-item">
                  <div class="meta-icon-label">
                    <Film size={12} class="text-indigo-400" />
                    <span class="meta-label">Dual Videos</span>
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
                    <span class="meta-label">With Captions</span>
                  </div>
                  <strong class="text-purple-300 tabular-nums">{$archiveMetadata.withCaptionCount}</strong>
                </div>

                <!-- Span info full row -->
                <div class="meta-span-row">
                  <span class="meta-label">Date Span:</span>
                  <span class="meta-span-val tabular-nums">
                    {formatDisplayDate($archiveMetadata.earliestDate)} &rarr; {formatDisplayDate($archiveMetadata.latestDate)}
                  </span>
                  {#if $archiveMetadata.retakeStats}
                    <span class="meta-retake-pill">
                      Avg {$archiveMetadata.retakeStats.avg.toFixed(1)} retakes (max {$archiveMetadata.retakeStats.max})
                    </span>
                  {/if}
                </div>
              </div>

              {#if $archiveMetadata.warnings && $archiveMetadata.warnings.length > 0}
                <div class="warning-callout">
                  <button type="button" class="warning-header-btn" on:click={() => showMissingDetails = !showMissingDetails}>
                    <div class="warning-title">
                      <AlertTriangle size={14} class="text-amber-400" />
                      <span>{$archiveMetadata.warnings[0]}</span>
                    </div>
                    {#if $archiveMetadata.missingFilesSample && $archiveMetadata.missingFilesSample.length > 0}
                      <span class="btn-toggle-details">
                        <span>{showMissingDetails ? 'Hide details' : 'Show missing files'}</span>
                        {#if showMissingDetails}
                          <ChevronUp size={12} />
                        {:else}
                          <ChevronDown size={12} />
                        {/if}
                      </span>
                    {/if}
                  </button>
                  {#if showMissingDetails && $archiveMetadata.missingFilesSample && $archiveMetadata.missingFilesSample.length > 0}
                    <div class="missing-files-list">
                      <div class="missing-files-title">Sample missing files &amp; associated timestamps:</div>
                      {#each $archiveMetadata.missingFilesSample as sample}
                        <div class="missing-file-item tabular-nums">
                          {#if sample.timestamp}
                            <span class="mf-time" title="Capture Timestamp">
                              <Clock size={11} />
                              <span>{sample.timestamp}</span>
                            </span>
                          {:else if sample.date}
                            <span class="mf-date">[{sample.date}]</span>
                          {/if}
                          {#if sample.cameraType}
                            <span class="mf-cam">[{sample.cameraType}]</span>
                          {/if}
                          <span class="mf-path" title={sample.path}>{sample.path}</span>
                        </div>
                      {/each}
                    </div>
                  {/if}
                </div>
              {/if}
            </div>
          {:else}
            <!-- Invalid Archive Diagnostic Card -->
            <div class="diagnostic-card invalid-card">
              <div class="diag-header">
                <div class="badge-row">
                  <span class="status-pill status-pill-error">
                    <XCircle size={13} />
                    <span>Invalid BeReal Export</span>
                  </span>
                  <span class="type-pill">
                    {$archiveMetadata.archiveType === 'Zip' ? 'ZIP Archive' : 'Extracted Folder'}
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
                    <strong>How to Download Your Authentic Archive from BeReal:</strong>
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
            </div>
          {/if}
        {/if}
      </div>

      <!-- 2. Date Range & Media Filtering -->
      {#if $archiveMetadata && $archiveMetadata.isValid && $archiveMetadata.monthlyHistogram.length > 0}
        <div class="media-filter-row">
          <span class="media-filter-label">Media Type:</span>
          <div class="media-filter-pills">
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
              <span>Photos Only ({$archiveMetadata.primaryPhotoCount})</span>
            </button>
            {#if $archiveMetadata.primaryVideoCount > 0 || $archiveMetadata.secondaryVideoCount > 0}
              <button
                type="button"
                class="media-filter-pill"
                class:active={$toolkitConfig.mediaFilter === 'VideosOnly'}
                on:click={() => ($toolkitConfig.mediaFilter = 'VideosOnly')}
              >
                <Film size={11} />
                <span>Videos Only ({$archiveMetadata.primaryVideoCount + $archiveMetadata.secondaryVideoCount})</span>
              </button>
            {/if}
          </div>
        </div>

        <DateRangePicker
          title="2. Date Range &amp; Timeline Filter"
          accentColor="yellow"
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
      <div class="card section-card">
        <div class="section-title-row">
          <Sliders size={18} class="text-sky-400" />
          <h2 class="title-sm">2. Image Format &amp; Metadata</h2>
        </div>

        <div class="options-grid">
          <div class="field-group format-field-group">
            <span class="label">Target Format</span>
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
              label="JPEG Quality"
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
              <span class="text-muted">Est. Size:</span>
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
          label="Embed EXIF &amp; GPS Metadata"
          description="Restores original capture date, GPS tags, and camera metadata"
          tooltip="Embeds authentic ISO capture timestamps, geolocation coordinates, and IPTC tags into JPEG/WebP photos."
          icon={MapPin}
          bind:checked={$toolkitConfig.embedExif}
          accentColor="emerald"
        />

        <Toggle
          label="Capture Timezone Adjustment (DST-Aware)"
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
              label="Fallback Capture Timezone (Missing GPS)"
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
            <strong>Target Format</strong> to enable Apple Live Photos, then turn them on to enable .pvt packaging.
          </p>
        {/if}

        <Toggle
          label="Apple Live Photos"
          description="Exports .jpg + .mov files with matching Apple metadata"
          tooltip="Creates a JPEG and BTS MOV in live_photos/. For the tested Photos import path, also enable the .pvt package option. Requires JPEG output, a BTS clip, and FFmpeg."
          icon={Smartphone}
          disabled={$toolkitConfig.convertFormat !== 'Jpeg'}
          disabledReason={$toolkitConfig.convertFormat !== 'Jpeg' ? 'Select JPEG under Target Format. The still image in each Live Photo is a JPEG.' : ''}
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
              ? 'Select JPEG under Target Format, then turn on Apple Live Photos to enable packaging.'
              : !$toolkitConfig.createLivePhotos
              ? 'Requires "Apple Live Photos" to be enabled above'
              : ''
          }
          bind:checked={$toolkitConfig.packageLivePhotos}
          accentColor="rose"
        />
      </div>

      <!-- 4. Compositing & Layout -->
      <div class="card section-card">
        <div class="section-title-row">
          <Layers size={18} class="text-purple-400" />
          <h2 class="title-sm">3. Camera Compositing &amp; Layout</h2>
        </div>

        <Toggle
          label="Dual-Camera Compositing"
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
              <span class="label">Dual-Camera Combination Mode</span>
              <div class="combine-mode-segmented">
                <button
                  type="button"
                  class="combine-mode-btn"
                  class:active={$toolkitConfig.combineMode === 'PictureInPicture'}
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
                <span class="label">Perspective Output</span>
                <span class="badge badge-yellow text-xs tabular-nums">
                  {compositePerspective === 'reversed_only'
                    ? 'Reversed Only'
                    : compositePerspective === 'both'
                    ? 'Both Perspectives'
                    : 'Standard Only'}
                </span>
              </div>

              <div class="perspective-segmented">
                <button
                  type="button"
                  class="perspective-btn"
                  class:active={compositePerspective === 'standard'}
                  on:click={() => setPerspective('standard')}
                >
                  <div class="persp-head">
                    <Camera size={14} class="text-sky-400" />
                    <span class="persp-title">Standard Only</span>
                  </div>
                  <span class="persp-desc">Main canvas + selfie inset</span>
                </button>

                <button
                  type="button"
                  class="perspective-btn active-rev"
                  class:active={compositePerspective === 'reversed_only'}
                  on:click={() => setPerspective('reversed_only')}
                >
                  <div class="persp-head">
                    <Repeat size={14} class="text-purple-400" />
                    <span class="persp-title">Reversed Only</span>
                  </div>
                  <span class="persp-desc">Selfie canvas + main inset</span>
                </button>

                <button
                  type="button"
                  class="perspective-btn active-both"
                  class:active={compositePerspective === 'both'}
                  on:click={() => setPerspective('both')}
                >
                  <div class="persp-head">
                    <Sparkles size={14} class="text-yellow-400" />
                    <span class="persp-title">Both Angles</span>
                  </div>
                  <span class="persp-desc">Exports standard &amp; reversed</span>
                </button>
              </div>
            </div>
          </div>
        {/if}
      </div>
    </div>

    <!-- Right Column: Live Output Preview Panel -->
    <section class="preview-column" bind:this={previewPanel} tabindex="-1" aria-label="Photo preview">
      <div class="card preview-sticky-card">
        <div class="preview-header">
          <div class="title-group">
            <span class="preview-dot"></span>
            <span class="title-sm font-semibold">
              {isCompositing ? 'Compositing Preview' : 'Metadata Preview'}
            </span>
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
          <!-- Preview View Mode Selector (Standard vs Reversed) when Both Angles enabled -->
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
                <span>Reversed Output</span>
              </button>
            </div>
          {:else if compositePerspective === 'reversed_only'}
            <div class="preview-single-angle-banner">
              <Repeat size={12} class="text-purple-400" />
              <span>Reversed Perspective (Selfie Canvas)</span>
            </div>
          {/if}

          <!-- Animated Morphing Canvas Frame -->
          <div class="mockup-frame" class:is-sbs={$toolkitConfig.combineMode === 'SideBySide'}>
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
            <div class="canvas-spec-overlay tabular-nums">
              <span>{outputSizeEstimate.resolutionText}</span>
              <span class="spec-dot">•</span>
              <span>{outputSizeEstimate.aspectRatioText}</span>
            </div>
          </div>
        {:else}
          <!-- Standalone Individual Photos Canvas (No Combination) -->
          <div class="standalone-canvas-grid">
            <div class="standalone-photo-card">
              <div class="standalone-photo-bg primary-preview">
                <div class="camera-tag">
                  <Camera size={12} />
                  <span>primary/</span>
                </div>
                <div class="canvas-spec-overlay standalone-spec tabular-nums">
                  <span>{outputSizeEstimate.resolutionText}</span>
                </div>
              </div>
              <span class="photo-card-label">Primary Photo (Main)</span>
            </div>

            <div class="standalone-photo-card">
              <div class="standalone-photo-bg secondary-preview">
                <div class="camera-tag">
                  <Camera size={12} />
                  <span>secondary/</span>
                </div>
                <div class="canvas-spec-overlay standalone-spec tabular-nums">
                  <span>{outputSizeEstimate.resolutionText}</span>
                </div>
              </div>
              <span class="photo-card-label">Secondary Photo (Selfie)</span>
            </div>
          </div>
        {/if}

        <!-- Live Output Footprint & Processing Size Panel -->
        <div class="output-size-panel">
          <div class="size-panel-header">
            <div class="size-hero">
              <span class="size-hero-label">Estimated Output Size</span>
              <span class="size-hero-val tabular-nums">~{outputSizeEstimate.formattedTotal}</span>
              <span class="size-hero-avg tabular-nums text-muted">
                (~{outputSizeEstimate.formattedAvgPerPhoto} / photo)
              </span>
            </div>
            <div class="size-pill-stack">
              <div class="spec-mini-pill">
                <span class="pill-k">Files</span>
                <span class="pill-v tabular-nums">{outputSizeEstimate.totalFileCount}</span>
              </div>
              <div class="spec-mini-pill">
                <span class="pill-k">Canvas</span>
                <span class="pill-v tabular-nums">{outputSizeEstimate.resolutionText}</span>
              </div>
            </div>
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
                  <span>Dual Videos: ~{outputSizeEstimate.breakdown.videosFormatted}</span>
                </div>
              {/if}
            </div>
          {/if}
        </div>

        <!-- Structured Specifications & Active Options Box -->
        <div class="preview-info-box">
          <div class="info-row">
            <span class="info-label">Target Folder:</span>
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

          <div class="info-row">
            <span class="info-label">Compositing Mode:</span>
            <span class="text-secondary text-xs font-medium">
              {#if !isCompositing}
                Individual Files Only
              {:else if $toolkitConfig.combineMode === 'PictureInPicture'}
                Picture-in-Picture ({compositePerspective === 'both' ? 'Dual Angles' : compositePerspective === 'reversed_only' ? 'Reversed' : 'Standard'})
              {:else}
                Side-by-Side Split ({compositePerspective === 'both' ? 'Dual Angles' : compositePerspective === 'reversed_only' ? 'Reversed' : 'Standard'})
              {/if}
            </span>
          </div>

          <!-- Rich Feature Identity Cards -->
          {#if $toolkitConfig.embedExif || $toolkitConfig.createMotionPhotos || $toolkitConfig.createLivePhotos}
            <div class="active-features-cards">
              {#if $toolkitConfig.embedExif}
                <div class="feature-status-card status-exif">
                  <div class="feature-status-icon icon-emerald">
                    <MapPin size={14} />
                  </div>
                  <div class="feature-status-body">
                    <div class="feature-status-head">
                      <strong class="feature-status-title">EXIF &amp; GPS Injected</strong>
                      <span class="feature-status-dot dot-emerald"></span>
                    </div>
                    <span class="feature-status-desc">Restores capture dates &amp; coordinates</span>
                  </div>
                </div>
              {/if}

              {#if $toolkitConfig.createMotionPhotos}
                <div class="feature-status-card status-motion">
                  <div class="feature-status-icon icon-cyan">
                    <Film size={14} />
                  </div>
                  <div class="feature-status-body">
                    <div class="feature-status-head">
                      <strong class="feature-status-title">Live &amp; Motion Photos</strong>
                      <span class="feature-status-badge">Samsung + Google</span>
                    </div>
                    <span class="feature-status-desc">SEFH / XMP micro-video muxed</span>
                  </div>
                </div>
              {/if}

              {#if $toolkitConfig.createLivePhotos}
                <div class="feature-status-card status-live">
                  <div class="feature-status-icon icon-rose">
                    <Smartphone size={14} />
                  </div>
                  <div class="feature-status-body">
                    <div class="feature-status-head">
                      <strong class="feature-status-title">Apple Live Photos</strong>
                      <span class="feature-status-badge badge-rose">
                        {$toolkitConfig.packageLivePhotos ? '.pvt Package' : '.jpg + .mov'}
                      </span>
                    </div>
                    <span class="feature-status-desc">
                      {$toolkitConfig.packageLivePhotos
                        ? 'Uncompressed .pvt packages for macOS Photos'
                        : 'Matching asset identifier & quicktime metadata'}
                    </span>
                  </div>
                </div>
              {/if}
            </div>
          {/if}
        </div>

        <!-- Start Processing Button -->
        <div class="action-footer preview-action-footer">
          <button
            type="button"
            class="btn btn-accent-yellow btn-lg w-full"
            class:btn-disabled-look={!isConfigValid}
            on:click={handleStartProcessing}
          >
            <Play size={16} fill="currentColor" />
            <span>Start Processing Archive &rarr;</span>
          </button>
        </div>
      </div>
    </section>
  </div>
</div>

<!-- Overwrite Confirmation Modal -->
<Modal
  bind:open={showOverwriteModal}
  title="Overwrite Existing Export?"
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
        <span>Overwrite Existing Files</span>
      </button>
    </div>
  </svelte:fragment>
</Modal>

<style>
  .option-note { color: var(--text-secondary); font-size: 12px; line-height: 1.6; margin: 10px 0; }
  .config-view {
    display: flex;
    flex-direction: column;
    gap: 20px;
    padding-bottom: 40px;
  }

  .top-nav {
    display: flex;
    justify-content: space-between;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px 12px;
  }

  .header-titles {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .preview-shortcut {
    display: none;
  }

  .main-layout {
    display: grid;
    grid-template-columns: minmax(0, 1fr) clamp(272px, 29vw, 352px);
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
    background: #111116;
  }

  .section-title-row {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .options-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 200px), 1fr));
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
    font-size: 13px;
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
    height: 34px;
    align-items: center;
  }

  .format-pill {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 4px;
    padding: 3px 6px;
    background: transparent;
    border: 1px solid transparent;
    border-radius: calc(var(--radius-sm) - 1px);
    cursor: pointer;
    transition: all var(--transition-fast);
    color: var(--text-secondary);
    font-size: 12px;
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
    font-size: 12px;
  }

  .pill-ext {
    font-size: 10px;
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
    font-size: 11.5px;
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
    font-size: 10px;
  }

  .metadata-banner {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(130px, 1fr));
    gap: 8px;
    background: #0d0d10;
    border: 1px solid var(--border-subtle);
    padding: 10px;
    border-radius: var(--radius-md);
  }

  .meta-item {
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
    font-size: 10.5px;
    color: var(--text-muted);
  }

  .meta-span-row {
    grid-column: 1 / -1;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding-top: 6px;
    border-top: 1px solid rgba(255, 255, 255, 0.04);
    font-size: 11.5px;
  }

  .meta-span-val {
    color: var(--text-main);
    font-weight: 500;
  }

  .meta-retake-pill {
    font-size: 10.5px;
    color: #fb923c;
    background: rgba(251, 146, 60, 0.1);
    border: 1px solid rgba(251, 146, 60, 0.25);
    padding: 1px 7px;
    border-radius: var(--radius-full);
  }

  .missing-files-list {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin-top: 8px;
    max-height: 180px;
    overflow-y: auto;
  }

  .missing-files-title {
    font-size: 11px;
    color: var(--text-muted);
    font-weight: 600;
    margin-bottom: 2px;
  }

  .missing-file-item {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    background: rgba(0, 0, 0, 0.35);
    padding: 3px 8px;
    border-radius: var(--radius-sm);
    border: 1px solid rgba(239, 68, 68, 0.15);
    word-break: break-all;
  }

  .mf-date {
    color: #38bdf8;
    font-size: 10px;
    flex-shrink: 0;
  }

  .mf-cam {
    color: #fb923c;
    font-size: 10px;
    flex-shrink: 0;
  }

  .mf-path {
    color: #fca5a5;
  }

  .status-box-scanning {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 10px;
    background: rgba(255, 230, 0, 0.05);
    border: 1px dashed rgba(255, 230, 0, 0.3);
    padding: 14px;
    border-radius: var(--radius-md);
    font-size: 13px;
    color: var(--text-main);
  }

  .spinner-icon {
    animation: spin 1s linear infinite;
  }

  @keyframes spin {
    from { transform: rotate(0deg); }
    to { transform: rotate(360deg); }
  }

  .diagnostic-card {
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
    display: flex;
    justify-content: space-between;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
  }

  .badge-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .status-pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 3px 10px;
    border-radius: var(--radius-full);
    font-size: 11.5px;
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
    font-size: 11px;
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
    font-size: 12.5px;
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
    font-size: 10px;
    font-weight: 700;
    line-height: 1;
    letter-spacing: -0.2px;
    flex-shrink: 0;
    user-select: none;
    box-shadow: 0 1px 2px rgba(0, 0, 0, 0.4);
  }

  .warning-callout {
    display: flex;
    flex-direction: column;
    gap: 8px;
    background: rgba(245, 158, 11, 0.08);
    border: 1px solid rgba(245, 158, 11, 0.25);
    padding: 10px 12px;
    border-radius: var(--radius-sm);
    font-size: 12px;
  }

  .warning-header-btn {
    display: flex;
    justify-content: space-between;
    align-items: center;
    cursor: pointer;
    background: transparent;
    border: none;
    width: 100%;
    text-align: left;
    padding: 0;
    font-family: inherit;
    color: inherit;
  }

  .warning-title {
    display: flex;
    align-items: center;
    gap: 6px;
    color: #fbbf24;
    font-weight: 500;
  }

  .btn-toggle-details {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    background: transparent;
    border: none;
    color: #fbbf24;
    font-size: 11px;
    cursor: pointer;
    opacity: 0.85;
    transition: opacity 0.15s;
  }

  .btn-toggle-details:hover {
    opacity: 1;
    text-decoration: underline;
  }

  .missing-files-list {
    display: flex;
    flex-direction: column;
    gap: 4px;
    background: rgba(0, 0, 0, 0.3);
    padding: 8px 10px;
    border-radius: var(--radius-sm);
    max-height: 120px;
    overflow-y: auto;
  }

  .missing-files-title {
    font-size: 11px;
    color: var(--text-muted);
  }

  .missing-file-item {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    color: #fca5a5;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .mf-time {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    padding: 1px 5px;
    background: rgba(245, 158, 11, 0.15);
    border: 1px solid rgba(245, 158, 11, 0.3);
    color: #fbbf24;
    border-radius: 3px;
    font-size: 10px;
    font-weight: 600;
    flex-shrink: 0;
  }

  .mf-date {
    color: #f59e0b;
    flex-shrink: 0;
  }

  .mf-cam {
    color: #c084fc;
    background: rgba(168, 85, 247, 0.15);
    padding: 1px 4px;
    border-radius: 3px;
    font-size: 10px;
    flex-shrink: 0;
  }

  .mf-path {
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .error-callout-body {
    display: flex;
    flex-direction: column;
    gap: 10px;
    font-size: 12.5px;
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
    font-size: 12px;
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
    font-size: 11.5px;
    color: var(--text-secondary);
    line-height: 1.4;
  }

  .gdpr-guide-head {
    display: flex;
    align-items: center;
    gap: 7px;
    color: #e0f2fe;
    font-size: 12px;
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
    font-size: 10px;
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
    font-size: 13px;
    font-weight: 700;
  }

  /* ── Right Column / Live Mockup ── */
  .preview-column {
    position: sticky;
    top: 14px;
    min-width: 0;
    scroll-margin-top: 14px;
  }

  .preview-sticky-card {
    display: flex;
    flex-direction: column;
    gap: 10px;
    background: #111115;
    padding: 14px 16px;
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
    grid-template-columns: repeat(3, 1fr);
    gap: 6px;
  }

  .perspective-btn {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    padding: 8px 10px;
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

  .persp-title {
    font-size: 11.5px;
    font-weight: 600;
    color: var(--text-main);
  }

  .persp-desc {
    font-size: 10px;
    color: var(--text-muted);
    line-height: 1.25;
  }

  .mockup-frame {
    width: 100%;
    aspect-ratio: 3 / 4;
    background: #000000;
    border-radius: var(--radius-lg);
    border: 2px solid var(--border-medium);
    overflow: hidden;
    position: relative;
    box-shadow: 0 12px 32px rgba(0, 0, 0, 0.7);
  }

  .mockup-frame.is-sbs {
    aspect-ratio: 4 / 3;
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
    font-size: 10px;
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
    font-size: 9.5px;
  }

  .spec-dot {
    color: #ffe600;
    font-size: 9px;
  }

  /* ── Combine Mode Segmented Cards ── */
  .combine-mode-segmented {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }

  .combine-mode-btn {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 9px 12px;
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
    width: 26px;
    height: 32px;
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
    font-size: 12.5px;
    font-weight: 600;
    color: var(--text-main);
  }

  .combine-mode-btn.active .mode-name {
    color: #ffe600;
  }

  .mode-subtext {
    font-size: 11px;
    color: var(--text-muted);
    line-height: 1.25;
  }

  /* ── Morphing Stage Canvas ── */
  .mockup-frame {
    width: 100%;
    max-width: min(220px, 28vh);
    margin: 0 auto;
    aspect-ratio: 3 / 4;
    background: #000000;
    border-radius: var(--radius-lg);
    border: 2px solid var(--border-medium);
    overflow: hidden;
    position: relative;
    box-shadow: 0 12px 32px rgba(0, 0, 0, 0.7);
    transition: aspect-ratio 0.45s cubic-bezier(0.16, 1, 0.3, 1), max-width 0.45s cubic-bezier(0.16, 1, 0.3, 1);
  }

  .mockup-frame.is-sbs {
    aspect-ratio: 3 / 2;
    max-width: min(290px, 32vh);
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
    top: 2.08333%;
    left: 2.77778%;
    width: 30.37037%;
    aspect-ratio: 82 / 109;
    border-radius: 10.06% / 7.57%;
    border: 1px solid #000000;
    box-shadow: none;
    z-index: 10;
    background: linear-gradient(135deg, #312e81 0%, #1e1b4b 100%);
  }

  .morph-stage.mode-pip .layer-secondary.is-swapped {
    background: linear-gradient(135deg, #1e293b 0%, #0f172a 100%);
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
    font-size: 11px;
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
    font-size: 11px;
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

  .size-panel-header {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: 8px 12px;
  }

  .size-hero {
    display: flex;
    flex-direction: column;
    flex: 1 0 auto;
    gap: 4px;
    max-width: 100%;
  }

  .size-hero-label {
    font-size: 10px;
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

  .size-hero-avg {
    font-size: 11px;
  }

  .size-pill-stack {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .spec-mini-pill {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 2px;
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid rgba(255, 255, 255, 0.08);
    padding: 2.5px 7px;
    border-radius: var(--radius-sm);
  }

  .pill-k {
    font-size: 9px;
    text-transform: uppercase;
    color: var(--text-muted);
    font-weight: 600;
    line-height: 1.1;
  }

  .pill-v {
    font-size: 10.5px;
    font-weight: 600;
    color: var(--text-main);
    line-height: 1.2;
    white-space: nowrap;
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
    font-size: 10.5px;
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
    font-size: 11.5px;
  }

  .info-label {
    color: var(--text-secondary);
    font-weight: 500;
  }

  .info-path-val {
    font-size: 11px;
    color: #fbbf24;
    background: rgba(0, 0, 0, 0.35);
    padding: 2px 6px;
    border-radius: 4px;
    border: 1px solid rgba(251, 191, 36, 0.2);
  }

  /* ── Active Features Rich Visual Identity Cards ── */
  .active-features-cards {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding-top: 6px;
    border-top: 1px solid rgba(255, 255, 255, 0.06);
  }

  .feature-status-card {
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 7px 10px;
    border-radius: var(--radius-md);
    transition: all var(--transition-fast);
  }

  .status-exif {
    background: rgba(16, 185, 129, 0.08);
    border: 1px solid rgba(16, 185, 129, 0.3);
  }

  .status-motion {
    background: rgba(6, 182, 212, 0.08);
    border: 1px solid rgba(6, 182, 212, 0.3);
  }

  .status-live {
    background: rgba(244, 63, 94, 0.08);
    border: 1px solid rgba(244, 63, 94, 0.3);
  }

  .feature-status-icon {
    width: 26px;
    height: 26px;
    border-radius: var(--radius-sm);
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .icon-emerald {
    background: rgba(16, 185, 129, 0.18);
    color: #34d399;
    border: 1px solid rgba(16, 185, 129, 0.35);
    box-shadow: 0 0 10px rgba(16, 185, 129, 0.2);
  }

  .icon-cyan {
    background: rgba(6, 182, 212, 0.18);
    color: #38bdf8;
    border: 1px solid rgba(6, 182, 212, 0.35);
    box-shadow: 0 0 10px rgba(6, 182, 212, 0.2);
  }

  .icon-rose {
    background: rgba(244, 63, 94, 0.18);
    color: #fb7185;
    border: 1px solid rgba(244, 63, 94, 0.35);
    box-shadow: 0 0 10px rgba(244, 63, 94, 0.2);
  }

  .feature-status-body {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
    flex: 1;
  }

  .feature-status-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
  }

  .feature-status-title {
    font-size: 11.5px;
    font-weight: 600;
  }

  .status-exif .feature-status-title {
    color: #34d399;
  }

  .status-motion .feature-status-title {
    color: #38bdf8;
  }

  .status-live .feature-status-title {
    color: #fb7185;
  }

  .feature-status-dot.dot-emerald {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: #34d399;
    box-shadow: 0 0 6px rgba(52, 211, 153, 0.9);
  }

  .feature-status-badge {
    font-size: 9.5px;
    font-variant-numeric: tabular-nums;
    font-weight: 700;
    padding: 1px 4px;
    border-radius: 3px;
    background: rgba(6, 182, 212, 0.2);
    color: #38bdf8;
    border: 1px solid rgba(6, 182, 212, 0.35);
  }

  .feature-status-badge.badge-rose {
    background: rgba(244, 63, 94, 0.2);
    color: #fda4af;
    border: 1px solid rgba(244, 63, 94, 0.35);
  }

  .feature-status-desc {
    font-size: 10px;
    color: var(--text-muted);
    line-height: 1.25;
  }

  /* Standalone Individual Photos Grid */
  .standalone-canvas-grid {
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
    font-size: 11px;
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
    font-size: 11.5px;
    font-weight: 600;
    color: var(--text-muted);
    text-transform: uppercase;
    letter-spacing: 0.05em;
  }

  .media-filter-pills {
    display: flex;
    gap: 6px;
    align-items: center;
  }

  .media-filter-pill {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 3.5px 9px;
    background: #14141d;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-full);
    font-size: 11px;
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

  @media (max-height: 700px) {
    .preview-column {
      position: static;
    }
  }

  @media (max-width: 860px) {
    .preview-shortcut {
      display: inline-flex;
    }
    .main-layout {
      grid-template-columns: minmax(0, 1fr);
    }
    .preview-column {
      position: static;
    }
  }
</style>
