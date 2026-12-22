<script lang="ts">
  import { getSystemTimezone, withSystemTimezone } from '$lib/timezones';
  import BrowserLink from '$components/BrowserLink.svelte';
  import MessageSquare from 'lucide-svelte/icons/message-square';
  import { listenWithDeadline } from "$lib/jobCancellation";
  import { onMount, onDestroy } from 'svelte';
  import { readTextFile, writeTextFile } from '@tauri-apps/plugin-fs';
  import Modal from '$components/Modal.svelte';
  import { experimentalMorpheImport, setting, resetImages } from '$lib/morphe';
  import { safeInvoke } from '$lib/tauri';
  import { refreshLibraries, resolveLibrary } from '$lib/libraryManager';
  import { loadMemories, memoriesLoadError, explorerData as socialData, activeExplorerView as socialView, closeFeed as closeSocialFeed, leaveMemoriesLoad as stopLoading } from '$lib/memoriesStore';
  import { lastScannedArchivePath as lastSocialPath } from '$lib/stores';
  import Flask from 'lucide-svelte/icons/flask-conical';
  import UpdateControls from '$components/UpdateControls.svelte';
  import { startupUpdates, setStartupUpdates, autoDownload, setAutoDownload } from '$lib/updates';
  import Toggle from '$components/Toggle.svelte';
  import { APP_VERSION } from '$lib/version';
  import { isDev } from '$lib/devMode';
  import {
    toolkitConfig,
    processingSettingsSaveStatus,
    recapperConfig,
    liveLogs,
    ffmpegInfo,
    defaultToolkitConfig,
    defaultRecapperConfig,
    restoredRecapMode,
    offlineGeoDbStatus,
    isDownloadingGeoDb,
    downloadGeoDbProgress,
    hwInfoStore,
    exiftoolStore,
  } from '$lib/stores';
  import {
    detectFfmpeg,
    checkExiftool,
    checkHardwareAcceleration,
    isTauri,
    clearDebugLogs,
    saveFilePicker,
    pickFile,
    pickFolder,
    checkOfflineGeoDb,
    downloadOfflineGeoDb,
    deleteOfflineGeoDb,
    onDownloadProgress,
    listCommonTimezones,
  } from '$lib/tauri';
  import type { HardwareAccelerationInfo, TimezoneOption } from '$lib/types';
  import Cpu from 'lucide-svelte/icons/cpu';
  import Sparkles from 'lucide-svelte/icons/sparkles';
  import RotateCcw from 'lucide-svelte/icons/rotate-ccw';
  import Trash2 from 'lucide-svelte/icons/trash-2';
  import CheckCircle from 'lucide-svelte/icons/circle-check';
  import AlertTriangle from 'lucide-svelte/icons/triangle-alert';
  import RefreshCw from 'lucide-svelte/icons/refresh-cw';
  import ShieldCheck from 'lucide-svelte/icons/shield-check';
  import Download from 'lucide-svelte/icons/download';
  import Upload from 'lucide-svelte/icons/upload';
  import Sliders from 'lucide-svelte/icons/sliders';
  import Database from 'lucide-svelte/icons/database';
  import Loader2 from 'lucide-svelte/icons/loader-circle';
  import Camera from 'lucide-svelte/icons/camera';
  import Eye from 'lucide-svelte/icons/eye';
  import Clock from 'lucide-svelte/icons/clock';
  import MapPin from 'lucide-svelte/icons/map-pin';
  import Copy from 'lucide-svelte/icons/copy';
  import Globe from 'lucide-svelte/icons/globe';
  import Bug from 'lucide-svelte/icons/bug';
  import VolumeIcon from '$components/common/VolumeIcon.svelte';
  import Images from 'lucide-svelte/icons/images';
  import Calendar from 'lucide-svelte/icons/calendar';
  import TimezonePicker from '$components/TimezonePicker.svelte';

  let timezones: TimezoneOption[] = [];
  import {
    memoryHeaderSettings, defaultMemoryHeaderSettings, DEFAULT_AUDIO_SETTINGS,
    memoryExportFolders,
    photoExportPreferences, defaultPhotoPreferences,
    videoExportPreferences, defaultVideoPreferences,
    btsExportPreferences, defaultBtsPreferences,
    directSavePreferences, directSaveDefaults,
    globalAudioSettings,
    showMemoryDebugBadges,
    replaceLocationPlaceholders,
    replaceTimeTagPlaceholders,
    formatMemoryLocation,
    formatMemoryTimeTag,
  } from '$lib/memoriesStore';
  import type { ExplorerMemory } from '$lib/types';

  import Slider from '$components/Slider.svelte';
  import { exportNaming, defaultNaming, mediaStem } from '$lib/exportDefaults';
  let resetExports = false;
  let resetAppearance = false;
  let resetPlayback = false;
  function restoreExports() {
    photoExportPreferences.set({ ...defaultPhotoPreferences });
    videoExportPreferences.set({ ...defaultVideoPreferences });
    btsExportPreferences.set({ ...defaultBtsPreferences });
    directSavePreferences.set({ ...directSaveDefaults });
    memoryExportFolders.set({ individual: '', group: '' });
    exportNaming.set({ ...defaultNaming });
    resetExports = false;
    showToast('Export defaults restored.');
  }

  const memoryExportDestinations = [
    { key: 'individual', label: 'Individual exports' },
    { key: 'group', label: 'Group exports' },
  ] as const;

  async function chooseMemoryExportFolder(key: keyof typeof $memoryExportFolders, label: string) {
    try {
      const folder = await pickFolder(label, $memoryExportFolders[key] || undefined);
      if (folder) $memoryExportFolders = { ...$memoryExportFolders, [key]: folder };
    } catch (error) {
      showToast(`Could not choose a destination: ${error}`, false);
    }
  }

  const samplePreviewMemory: ExplorerMemory = {
    id: 'sample-preview',
    index: 0,
    takenAt: '2024-08-26T14:20:00.000Z',
    dateFormatted: '26 August 2024',
    dayNumber: '26',
    monthKey: '2024-08',
    year: 2024,
    month: 8,
    day: 26,
    timeFormatted: '14:20',
    isLate: true,
    lateDuration: '45m late',
    lateExact: '45 min late',
    lateInSeconds: 2700,
    retakeCounter: 0,
    caption: 'Great afternoon!',
    location: { latitude: 51.5136, longitude: -0.1365 },
    locationName: 'Soho, London, England',
    suburb: 'Soho',
    city: 'London',
    country: 'England',
    isVideo: false,
  };

  let statusMessage = '';
  let isSuccessStatus = true;
  let showResetModal = false;
  let checkingExiftool = false;
  let checkingHwInfo = false;

  async function handleCopyDiagnostics() {
    const hw = $hwInfoStore;
    const ff = $ffmpegInfo;
    const exif = $exiftoolStore;
    const text = [
      `=== BeReal Studio System Diagnostics ===`,
      `App Version: ${APP_VERSION}`,
      `CPU Cores: ${hw?.cpuCores ?? 'Unknown'} (Threads: ${hw?.parallelThreads ?? 'Unknown'})`,
      `Hardware GPU Acceleration: ${hw?.isGpuAccelerated ? 'Yes (' + hw.encoderName + ')' : 'CPU Only'}`,
      `FFmpeg Path: ${ff.path ?? 'Not Detected'}`,
      `ExifTool Path: ${exif.path ?? 'Using Native Rust EXIF Engine'}`,
      `Offline GeoDB: ${$offlineGeoDbStatus?.isInstalled ? 'Ultra Detailed (GeoNames)' : 'Not installed'}`,
    ].join('\n');
    try {
      await navigator.clipboard.writeText(text);
      showToast('System diagnostics copied to clipboard!');
    } catch {
      showToast('Failed to copy to clipboard', false);
    }
  }

  async function handleClearThumbnailCache() {
    try {
      if (typeof window !== 'undefined') {
        localStorage.removeItem('bereal_studio_media_cache');
      }
      showToast('Media and explorer cache cleared successfully.');
    } catch (e) {
      showToast(`Clear cache failed: ${e}`, false);
    }
  }

  async function detectHwInfo(force = false) {
    if (!force && $hwInfoStore) return;
    checkingHwInfo = true;
    try {
      const info = await checkHardwareAcceleration();
      hwInfoStore.set(info);
    } catch (e) {
      console.warn('Failed to detect hardware acceleration:', e);
      hwInfoStore.set({
        gpuName: 'Standard Multi-Core CPU',
        encoderName: 'libx264 (Software CPU)',
        isGpuAccelerated: false,
        cpuCores: typeof navigator !== 'undefined' ? (navigator.hardwareConcurrency || 8) : 8,
        parallelThreads: typeof navigator !== 'undefined' ? (navigator.hardwareConcurrency || 8) : 8,
      });
    } finally {
      checkingHwInfo = false;
    }
  }

  async function detectExiftoolHandler(force = false) {
    if (!force && $exiftoolStore.checked) return;
    checkingExiftool = true;
    try {
      const p = await checkExiftool();
      exiftoolStore.set({ path: p, checked: true });
    } catch {
      exiftoolStore.set({ path: null, checked: true });
    } finally {
      checkingExiftool = false;
    }
  }

  onMount(() => {
    listCommonTimezones()
      .then((tzs) => {
        timezones = withSystemTimezone(tzs);
        if (!$toolkitConfig.fallbackTimezone && tzs.length > 0) {
          $toolkitConfig.fallbackTimezone = getSystemTimezone();
        }
      })
      .catch((e) => console.warn('Failed to list timezones:', e));

    // Run diagnostics asynchronously without blocking component lifecycle
    Promise.allSettled([
      !$ffmpegInfo.checked ? detectFfmpeg() : Promise.resolve(null),
      !$exiftoolStore.checked ? detectExiftoolHandler() : Promise.resolve(),
      !$hwInfoStore ? detectHwInfo() : Promise.resolve(),
      !$offlineGeoDbStatus
        ? checkOfflineGeoDb()
            .then((dbStatus) => offlineGeoDbStatus.set(dbStatus))
            .catch((e) => console.warn('Failed to check offline geodb:', e))
        : Promise.resolve(),
    ]);
  });

  const geoLifetime = new AbortController();
  onDestroy(() => geoLifetime.abort());
  async function handleDownloadGeoDb() {
    downloadGeoDbProgress.set(null);
    isDownloadingGeoDb.set(true);
    let unlisten: (() => void) | undefined;
    try {
      unlisten = await listenWithDeadline(onDownloadProgress(p => downloadGeoDbProgress.set(p)));
      await downloadOfflineGeoDb(geoLifetime.signal);
      offlineGeoDbStatus.set(await checkOfflineGeoDb());
      showToast("Offline geocoding database installed successfully.");
    } catch (error) {
      if (geoLifetime.signal.aborted) return;
      showToast("Could not set up the offline database. Try again. " + String(error), false);
    } finally {
      unlisten?.();
      isDownloadingGeoDb.set(false);
    }
  }

  async function handleDeleteGeoDb() {
    try {
      const status = await deleteOfflineGeoDb();
      offlineGeoDbStatus.set(status);
      showToast('Offline geocoding database deleted.');
    } catch (e) {
      showToast(`Delete failed: ${e}`, false);
    }
  }

  function showToast(msg: string, success = true) {
    statusMessage = msg;
    isSuccessStatus = success;
    setTimeout(() => (statusMessage = ''), 4000);
  }

  let backupInput: HTMLInputElement;

  async function handleExportSettings() {
    try {
      const filename = 'BeReal_Studio_Settings.json';
      const contents = JSON.stringify({
        version: APP_VERSION,
        exportedAt: new Date().toISOString(),
        toolkit: $toolkitConfig,
        recapper: $recapperConfig,
      }, null, 2);

      if (isTauri()) {
        const path = await saveFilePicker('Export BeReal Studio Settings', filename, ['json']);
        if (!path) return;
        await writeTextFile(path, contents);
        showToast('Settings exported.');
      } else {
        const url = URL.createObjectURL(new Blob([contents], { type: 'application/json' }));
        const link = document.createElement('a');
        link.href = url;
        link.download = filename;
        link.click();
        setTimeout(() => URL.revokeObjectURL(url), 1000);
      }
    } catch (error) {
      showToast(`Export failed: ${error}`, false);
    }
  }

  function applyBackup(contents: string) {
    const parsed = JSON.parse(contents);
    const toolkit = parsed?.toolkit;
    const recapper = parsed?.recapper;
    const isSection = (value: unknown) =>
      value !== null && typeof value === 'object' && !Array.isArray(value);
    if ((!toolkit && !recapper) ||
        (toolkit !== undefined && !isSection(toolkit)) ||
        (recapper !== undefined && !isSection(recapper))) {
      throw new Error('Choose a BeReal Studio settings backup.');
    }
    if (toolkit) toolkitConfig.update((current) => ({ ...current, ...toolkit }));
    if (recapper) recapperConfig.update((current) => ({ ...current, ...recapper, speedMode: restoredRecapMode(recapper.speedMode ?? current.speedMode) }));
    showToast('Backup applied.');
  }

  async function handleImportSettings() {
    if (!isTauri()) {
      backupInput.click();
      return;
    }
    try {
      const path = await pickFile('Import BeReal Studio Settings', ['json']);
      if (path) applyBackup(await readTextFile(path));
    } catch (error) {
      showToast(`Import failed: ${error}`, false);
    }
  }

  async function importBrowserBackup(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;
    try {
      applyBackup(await file.text());
    } catch (error) {
      showToast(`Import failed: ${error}`, false);
    }
  }

  let removing=false;
  let savingExperimental=false;
  const previousLibraryKey = 'bereal-previous-morphe-library';
  async function changeExperimental(value:boolean) {
    savingExperimental=true;
    try {
      const current = $lastSocialPath;
      const linked = $socialData?.enhanced;
      const indexed = (p:string) => /[\\/]enhanced[\\/][a-f0-9]{64}$/i.test(p);
      const source = linked?.original || '';
      await setting(value);
      if (!value) {
        stopLoading();
        if (linked || indexed(current)) {
          localStorage.setItem(previousLibraryKey, current);
          closeSocialFeed();
          socialView.set('grid');
          socialData.set(null);
          lastSocialPath.set(source);
          if (source && !(await loadMemories(source))) throw Error($memoriesLoadError || 'Could not reopen archive.');
        }
        if (indexed($toolkitConfig.inputPath)) $toolkitConfig.inputPath = source;
      } else {
        const list = await refreshLibraries();
        if ($lastSocialPath !== current) return;
        const previous = list.find(l => l.path === localStorage.getItem(previousLibraryKey));
        const match = current ? resolveLibrary(current, previous ? [previous, ...list] : list) : previous;
        if (match) {
          stopLoading();
          closeSocialFeed();
          if (!(await loadMemories(match.path))) throw Error($memoriesLoadError || 'Could not restore linked library.');
        }
      }
    } catch(e){showToast(String(e),false)}
    finally {savingExperimental=false}
  }
  async function removeLibraries(){
    await changeExperimental(false);
    if($experimentalMorpheImport)return;
    try {await safeInvoke('morphe_cache',{action:'remove'});resetImages();
      localStorage.removeItem(previousLibraryKey);
      for (const key of Object.keys(localStorage)) {
        if(key.startsWith('bereal-owner-')) localStorage.removeItem(key);
      }
      removing=false;showToast('Experimental libraries removed.')}
    catch(e){showToast(String(e),false)}
  }
  function handleConfirmReset() {
    void changeExperimental(false);
    showResetModal = false;
    toolkitConfig.set({ ...defaultToolkitConfig });
    recapperConfig.set({ ...defaultRecapperConfig });
  }

  async function handleClearLogs() {
    try {
      await clearDebugLogs();
      liveLogs.set([]);
      showToast('Debug and live logs cleared.');
    } catch (e) {
      showToast(`Clear failed: ${e}`, false);
    }
  }
  const settingSections = [
    { id: 'memories', label: 'Memories', icon: Eye },
    { id: 'playback', label: 'Playback', icon: VolumeIcon },
    { id: 'exports', label: 'Export defaults', icon: Download },
    { id: 'system', label: 'System & encoders', icon: Sliders },
    { id: 'location', label: 'Offline location data', icon: Globe },
    { id: 'maintenance', label: 'Backups & privacy', icon: ShieldCheck },
    { id: 'experimental', label: 'Experimental', icon: Flask },
    ...(isDev ? [{ id: 'developer', label: 'Developer tools', icon: Bug }] : []),
  ];
  let activeSection = 'memories';
</script>

<div class="settings-view">
  <div class="view-header">
    <h1 class="title-lg font-bold">Settings</h1>
    <p class="subtitle text-secondary" role="status">
      {#if $processingSettingsSaveStatus === 'saving'}
        Saving photo and recap settings…
      {:else if $processingSettingsSaveStatus === 'saved'}
        Photo and recap settings saved.
      {:else if $processingSettingsSaveStatus === 'error' || $processingSettingsSaveStatus === 'cached'}
        <span class="status-error">
          {$processingSettingsSaveStatus === 'cached'
            ? 'Changes are saved locally. The settings file has not been updated.'
            : 'Could not read or save photo and recap settings.'}
        </span>
      {:else}
        Photo and recap settings save automatically.
      {/if}
    </p>
    {#if $processingSettingsSaveStatus === 'error' || $processingSettingsSaveStatus === 'cached'}
      <button type="button" class="btn btn-secondary btn-sm"
        on:click={() => window.dispatchEvent(new Event('retry-processing-settings'))}>
        Retry save
      </button>
    {/if}
  </div>

  {#if statusMessage}
    <div class="status-banner {isSuccessStatus ? 'status-success' : 'status-error'}">
      <CheckCircle size={14} />
      <span>{statusMessage}</span>
    </div>
  {/if}

  <div class="settings-workspace">
    <nav class="settings-nav" aria-label="Settings sections">
      {#each settingSections as { id, label, icon: Icon } (id)}
        <button type="button" aria-pressed={activeSection === id} on:click={() => (activeSection = id)}>
          <span aria-hidden="true"><svelte:component this={Icon} size={18} /></span>
          <span>{label}</span>
        </button>
      {/each}
    </nav>

  <div class="sections-list">
    <!-- Memories -->
    <div class="card section-card" hidden={activeSection !== 'memories'}>
      <div class="card-head">
        <div class="head-title">
          <Eye size={18} class="text-sky-400" />
          <h2 class="title-sm">Memories</h2>
        </div>
        <button class="btn btn-secondary btn-sm" on:click={() => resetAppearance = true}>Reset appearance…</button>
      </div>

      <p class="text-secondary text-desc">
        Choose what appears above photos and on memory cards.
      </p>

      <div class="settings-grid-2col">
        <!-- Show location Toggle & Rich Format Selector -->
        <div class="setting-item-box">
          <Toggle
            label="Show location"
            description="Choose how to display place names."
            icon={MapPin}
            accentColor="emerald"
            bind:checked={$memoryHeaderSettings.showLocation}
          />

          <div class="format-choice-list" inert={!$memoryHeaderSettings.showLocation}>
            <label class="format-choice-card" class:selected={$memoryHeaderSettings.locationFormat === 'city_country'}>
              <input type="radio" name="locFormat" value="city_country" bind:group={$memoryHeaderSettings.locationFormat} />
              <div class="choice-text">
                <span class="choice-title">City, country</span>
                <span class="choice-sample">London, England</span>
              </div>
            </label>

            <label class="format-choice-card" class:selected={$memoryHeaderSettings.locationFormat === 'suburb_city_country'}>
              <input type="radio" name="locFormat" value="suburb_city_country" bind:group={$memoryHeaderSettings.locationFormat} />
              <div class="choice-text">
                <span class="choice-title">Area, city, country</span>
                <span class="choice-sample">Soho, London, England</span>
              </div>
            </label>

            <label class="format-choice-card" class:selected={$memoryHeaderSettings.locationFormat === 'suburb_city'}>
              <input type="radio" name="locFormat" value="suburb_city" bind:group={$memoryHeaderSettings.locationFormat} />
              <div class="choice-text">
                <span class="choice-title">Area, city</span>
                <span class="choice-sample">Soho, London</span>
              </div>
            </label>

            <label class="format-choice-card" class:selected={$memoryHeaderSettings.locationFormat === 'city_only'}>
              <input type="radio" name="locFormat" value="city_only" bind:group={$memoryHeaderSettings.locationFormat} />
              <div class="choice-text">
                <span class="choice-title">City only</span>
                <span class="choice-sample">London</span>
              </div>
            </label>

            <label class="format-choice-card" class:selected={$memoryHeaderSettings.locationFormat === 'country_only'}>
              <input type="radio" name="locFormat" value="country_only" bind:group={$memoryHeaderSettings.locationFormat} />
              <div class="choice-text">
                <span class="choice-title">Country only</span>
                <span class="choice-sample">United Kingdom</span>
              </div>
            </label>

            <label class="format-choice-card" class:selected={$memoryHeaderSettings.locationFormat === 'custom'}>
              <input type="radio" name="locFormat" value="custom" bind:group={$memoryHeaderSettings.locationFormat} />
              <div class="choice-text">
                <span class="choice-title">Custom location text</span>
                <span class="choice-sample">Display custom text everywhere</span>
              </div>
            </label>

            {#if $memoryHeaderSettings.locationFormat === 'custom'}
              <div class="custom-header-input-wrap">
                <input
                  type="text"
                  class="input custom-text-field"
                  aria-label="Custom location text"
                  placeholder="e.g. {'{suburb}'}, {'{city}'} or {'{city}'}, {'{country}'}"
                  bind:value={$memoryHeaderSettings.customLocationText}
                />
                <div class="placeholder-chips-row">
                  <span class="placeholder-label">Insert:</span>
                  <button type="button" class="placeholder-chip" on:click={() => ($memoryHeaderSettings.customLocationText = ($memoryHeaderSettings.customLocationText || '') + '{suburb}')}>{'{suburb}'}</button>
                  <button type="button" class="placeholder-chip" on:click={() => ($memoryHeaderSettings.customLocationText = ($memoryHeaderSettings.customLocationText || '') + '{city}')}>{'{city}'}</button>
                  <button type="button" class="placeholder-chip" on:click={() => ($memoryHeaderSettings.customLocationText = ($memoryHeaderSettings.customLocationText || '') + '{country}')}>{'{country}'}</button>
                  <button type="button" class="placeholder-chip" on:click={() => ($memoryHeaderSettings.customLocationText = ($memoryHeaderSettings.customLocationText || '') + '{location}')}>{'{location}'}</button>
                  <button type="button" class="placeholder-chip" on:click={() => ($memoryHeaderSettings.customLocationText = ($memoryHeaderSettings.customLocationText || '') + '{lat}')}>{'{lat}'}</button>
                  <button type="button" class="placeholder-chip" on:click={() => ($memoryHeaderSettings.customLocationText = ($memoryHeaderSettings.customLocationText || '') + '{lng}')}>{'{lng}'}</button>
                </div>
              </div>
            {/if}
          </div>
        </div>

        <!-- Time & Late Tag Toggle & Rich Format Selector -->
        <div class="setting-item-box">
          <Toggle
            label="Show date and time"
            description="Choose a format for the subtitle."
            icon={Clock}
            accentColor="yellow"
            bind:checked={$memoryHeaderSettings.showTimeTag}
          />

          <div class="format-choice-list" inert={!$memoryHeaderSettings.showTimeTag}>
            <label class="format-choice-card" class:selected={$memoryHeaderSettings.timeTagFormat === 'late_duration'}>
              <input type="radio" name="timeFormat" value="late_duration" bind:group={$memoryHeaderSettings.timeTagFormat} />
              <div class="choice-text">
                <span class="choice-title">Automatic (recommended)</span>
                <span class="choice-sample">26 Aug • 14:20 (or full date for past years)</span>
              </div>
            </label>

            <label class="format-choice-card" class:selected={$memoryHeaderSettings.timeTagFormat === 'datetime'}>
              <input type="radio" name="timeFormat" value="datetime" bind:group={$memoryHeaderSettings.timeTagFormat} />
              <div class="choice-text">
                <span class="choice-title">Date and time</span>
                <span class="choice-sample">26 Aug • 14:20</span>
              </div>
            </label>

            <label class="format-choice-card" class:selected={$memoryHeaderSettings.timeTagFormat === 'date_only'}>
              <input type="radio" name="timeFormat" value="date_only" bind:group={$memoryHeaderSettings.timeTagFormat} />
              <div class="choice-text">
                <span class="choice-title">Date only</span>
                <span class="choice-sample">26 Aug (or 26 Aug 2024)</span>
              </div>
            </label>

            <label class="format-choice-card" class:selected={$memoryHeaderSettings.timeTagFormat === 'time_only'}>
              <input type="radio" name="timeFormat" value="time_only" bind:group={$memoryHeaderSettings.timeTagFormat} />
              <div class="choice-text">
                <span class="choice-title">Time only</span>
                <span class="choice-sample">14:20</span>
              </div>
            </label>

            <label class="format-choice-card" class:selected={$memoryHeaderSettings.timeTagFormat === 'custom'}>
              <input type="radio" name="timeFormat" value="custom" bind:group={$memoryHeaderSettings.timeTagFormat} />
              <div class="choice-text">
                <span class="choice-title">Custom subtitle text</span>
                <span class="choice-sample">Use placeholders like {'{late}'} • {'{date}'}</span>
              </div>
            </label>

            {#if $memoryHeaderSettings.timeTagFormat === 'custom'}
              <div class="custom-header-input-wrap">
                <input
                  type="text"
                  class="input custom-text-field"
                  aria-label="Custom subtitle text"
                  placeholder="e.g. {'{late}'} • {'{date}'} or {'{time}'} • {'{date}'}"
                  bind:value={$memoryHeaderSettings.customTimeTagText}
                />
                <div class="placeholder-chips-row">
                  <span class="placeholder-label">Insert:</span>
                  <button type="button" class="placeholder-chip" on:click={() => ($memoryHeaderSettings.customTimeTagText = ($memoryHeaderSettings.customTimeTagText || '') + '{date}')}>{'{date}'}</button>
                  <button type="button" class="placeholder-chip" on:click={() => ($memoryHeaderSettings.customTimeTagText = ($memoryHeaderSettings.customTimeTagText || '') + '{time}')}>{'{time}'}</button>
                  <button type="button" class="placeholder-chip" on:click={() => ($memoryHeaderSettings.customTimeTagText = ($memoryHeaderSettings.customTimeTagText || '') + '{late}')}>{'{late}'}</button>
                  <button type="button" class="placeholder-chip" on:click={() => ($memoryHeaderSettings.customTimeTagText = ($memoryHeaderSettings.customTimeTagText || '') + '{late_exact}')}>{'{late_exact}'}</button>
                  <button type="button" class="placeholder-chip" on:click={() => ($memoryHeaderSettings.customTimeTagText = ($memoryHeaderSettings.customTimeTagText || '') + '{full_date}')}>{'{full_date}'}</button>
                  <button type="button" class="placeholder-chip" on:click={() => ($memoryHeaderSettings.customTimeTagText = ($memoryHeaderSettings.customTimeTagText || '') + '{year}')}>{'{year}'}</button>
                </div>
              </div>
            {/if}
          </div>
        </div>
      </div>

      <section class="memory-indicators" aria-labelledby="memory-details-title">
        <h3 class="title-sm" id="memory-details-title">Memory details</h3>
        <div class="settings-grid-2col">
          <div class="setting-item-box">
            <Toggle label="BeReal feed style" description="Use larger captions and header text in the feed"
              icon={Images} accentColor="cyan" bind:checked={$memoryHeaderSettings.beRealFeedStyle} />
          </div>
          <div class="setting-item-box">
            <Toggle label="Comment icon on photo" description="Show a white comment count over feed photos"
              icon={MessageSquare} accentColor="cyan" disabled={!$memoryHeaderSettings.showInteractions}
              bind:checked={$memoryHeaderSettings.showFeedCommentIcon} />
          </div>
        </div>
        <div class="settings-grid-2col">
          <div class="setting-item-box indicator-group">
            <h4>Activity and retakes</h4>
            <Toggle label="Interactions" description="Reactions and comments on memory cards"
              icon={MessageSquare} accentColor="cyan" bind:checked={$memoryHeaderSettings.showInteractions} />
            <Toggle label="Retakes in memory details" description="Show the count when a photo was retaken"
              icon={RotateCcw} accentColor="cyan" bind:checked={$memoryHeaderSettings.showRetakesInDetails} />
            <Toggle label="Retakes in the calendar" description="Day cards and previews"
              icon={Calendar} accentColor="cyan" bind:checked={$memoryHeaderSettings.showRetakesInCalendar} />
          </div>
          <div class="setting-item-box indicator-group">
            <h4>Dates and late posts</h4>
            <Toggle label="Weekdays in date details" description="Include the day of the week in timestamp tooltips and calendar previews on hover"
              icon={Calendar} accentColor="cyan" bind:checked={$memoryHeaderSettings.showWeekdays} />
            <Toggle label="Late time in the header" description="Next to the capture time"
              icon={Clock} accentColor="yellow" bind:checked={$memoryHeaderSettings.showLateAddition} />
            <Toggle label="Late badges in the grid" description="On individual memory cards"
              icon={Images} accentColor="yellow" bind:checked={$memoryHeaderSettings.showLatePillsInGrid} />
            <Toggle label="Late badges in the calendar" description="On each day’s cover photo"
              icon={Calendar} accentColor="yellow" bind:checked={$memoryHeaderSettings.showLatePillsInCalendar} />
          </div>
        </div>
      </section>

      <!-- Live Header Preview -->
      <div class="header-live-preview-box">
        <span class="preview-box-label">LIVE HEADER PREVIEW</span>
        <div class="preview-header-row">
          <div class="preview-avatar">
            <span>N</span>
          </div>
          <div class="preview-text-col">
            <span class="preview-username">nottoxel</span>
            <div class="preview-subtitle">
              {#if $memoryHeaderSettings.showLocation}
                <span class="preview-loc">
                  {formatMemoryLocation(samplePreviewMemory, $memoryHeaderSettings) || 'London, England'}
                </span>
              {/if}
              {#if $memoryHeaderSettings.showLocation && $memoryHeaderSettings.showTimeTag}
                <span class="preview-bullet">•</span>
              {/if}
              {#if $memoryHeaderSettings.showTimeTag}
                <span class="preview-time">
                  {formatMemoryTimeTag(samplePreviewMemory, $memoryHeaderSettings) || '14:20'}
                </span>
              {/if}
            </div>
          </div>
        </div>
      </div>
    </div>

    <div class="card section-card" hidden={activeSection !== 'exports'}>
      <div class="head-title">
        <Download size={18} class="text-sky-400" />
        <h2 class="title-sm">Default export folders</h2>
      </div>
      <p class="text-secondary text-desc">Choose where Memories exports start. You can change the destination for any export.</p>
      <div class="settings-grid-2col">
        {#each memoryExportDestinations as { key, label }}
          <div class="setting-item-box export-folder-setting">
            <h3 class="title-sm">{label}</h3>
            <p class="text-secondary text-desc export-folder-path" title={$memoryExportFolders[key]}>{$memoryExportFolders[key] || 'No default folder'}</p>
            <div class="btn-actions-row">
              <button type="button" class="btn btn-secondary btn-sm" aria-label={`Choose folder for ${label.toLowerCase()}`} on:click={() => chooseMemoryExportFolder(key, label)}>Choose folder</button>
              {#if $memoryExportFolders[key]}
                <button type="button" class="btn btn-secondary btn-sm" aria-label={`Clear folder for ${label.toLowerCase()}`} on:click={() => $memoryExportFolders = { ...$memoryExportFolders, [key]: '' }}>Clear</button>
              {/if}
            </div>
          </div>
        {/each}
      </div>
    </div>

    {#if activeSection === 'exports'}
      <div class="card section-card">
        <div class="head-title"><Sliders size={18} /><h2 class="title-sm">Memories exports</h2></div>
        <p class="text-secondary text-desc">Individual and batch exports start with these values. In the individual dialog, enabling one-click downloads also saves your choices here.</p>
        <div class="settings-grid-2col">
          <div class="setting-item-box">
            <h3 class="title-sm">Individual &amp; batch</h3>
            <Slider label="JPEG quality" min={50} unit="%" accentColor="cyan" bind:value={$photoExportPreferences.quality} />
            <Toggle label="Embed EXIF metadata" accentColor="cyan" bind:checked={$photoExportPreferences.embedExif} />
            <Toggle label="Include GPS coordinates" accentColor="cyan" bind:checked={$photoExportPreferences.embedGps} />
          </div>
          <div class="setting-item-box">
            <h3 class="title-sm">Direct saves</h3>
            <p class="text-secondary text-desc">Applies to JPEG saves from the memory action menu, including main and selfie cameras.</p>
            <Slider label="Direct save JPEG quality" min={50} unit="%" accentColor="cyan" bind:value={$directSavePreferences.quality} />
            <Toggle label="Embed EXIF metadata" description="Include capture time and caption when available" accentColor="cyan" bind:checked={$directSavePreferences.embedExif} />
            <Toggle label="Include GPS coordinates" description="Add location to the JPEG metadata when available" accentColor="cyan" disabled={!$directSavePreferences.embedExif} bind:checked={$directSavePreferences.embedGps} />
          </div>
        </div>
        <p class="text-secondary text-desc">These controls govern metadata Studio adds to images. Original video clips can retain existing metadata. Apple Live Photos require pairing metadata.</p>
        <div class="setting-item-box">
          <h3 class="title-sm">Photos archive processing</h3>
          <p class="text-secondary text-desc">Changes here also update the Photos screen. Studio remembers this quality separately.</p>
          <Slider label="Photos JPEG quality" min={50} unit="%" accentColor="cyan" bind:value={$toolkitConfig.quality} />
        </div>
      </div>
      <div class="card section-card">
        <h2 class="title-sm">Photo and video names</h2>
        <p class="text-secondary text-desc">Applies to Memories and Photos. Motion Photos and Apple Live Photos use the camera layout name. Paired JPEG and MOV files share a name.</p>
        <div class="settings-grid-2col">
          <div class="setting-item-box">
            <Toggle label="Start names with BeReal_" accentColor="cyan" bind:checked={$exportNaming.branded} />
            <Toggle label="Compact timestamp" description="Remove hyphens from the capture date and time" accentColor="cyan" bind:checked={$exportNaming.compact} />
            <Toggle label="Use main and selfie" description="Replace primary and secondary in camera names" accentColor="cyan" bind:checked={$exportNaming.cameraLabels} />
          </div>
          <div class="setting-item-box">
            <h3 class="title-sm">Example filenames</h3>
            {#each ['primary_only', 'secondary_only', 'combined_pip', 'combined_sidebyside', 'bts_only'] as kind}
              <code class="export-example">{mediaStem('2024-07-14T18-32-05', kind, false, $exportNaming)}.{kind === 'bts_only' ? 'mp4' : 'jpg'}</code>
            {/each}
          </div>
        </div>
        <label class="title-sm" for="photos-folder-name">Suggested Photos folder name</label>
        <input id="photos-folder-name" class="input" maxlength="80" value={$exportNaming.folder}
          on:change={(event) => {
            const name = event.currentTarget.value.trim();
            if (/^[\p{L}\p{N}_ -]+$/u.test(name) && !/^(con|prn|aux|nul|com[1-9]|lpt[1-9])$/i.test(name)) $exportNaming.folder = name;
            else { event.currentTarget.value = $exportNaming.folder; showToast('Use a valid folder name with letters, numbers, spaces, underscores or hyphens.', false); }
          }} />
        <p class="text-secondary text-desc">Used when Photos suggests a new destination beside the archive. Existing paths stay unchanged.</p>
        <div class="btn-actions-row"><button class="btn btn-secondary btn-sm" on:click={() => resetExports = true}>Reset export defaults…</button></div>
      </div>
    {/if}

    <!-- Playback -->
    <div class="card section-card" hidden={activeSection !== 'playback'}>
      <div class="head-title">
        <VolumeIcon size={18} className="text-sky-400" />
        <h2 class="title-sm">Playback</h2>
      </div>

      <p class="text-secondary text-desc">
        Set how video previews play and how loud BeReal videos and behind-the-scenes clips sound.
      </p>

      <div class="settings-grid-2col">
        <!-- Column 1: Autoplay Sound Mode -->
        <div class="setting-item-box">
          <Toggle
            label="Autoplay on hover"
            description="Play video previews when you hover over a memory tile"
            accentColor="cyan"
            bind:checked={$globalAudioSettings.autoplayOnHover}
          />

          <Toggle
            label="Mute autoplay"
            description="Start BeReal videos and behind-the-scenes clips muted"
            icon={VolumeIcon}
            accentColor="cyan"
            bind:checked={$globalAudioSettings.defaultMuted}
          />

          <div class="format-choice-list mt-3">
            <label class="format-choice-card" class:selected={$globalAudioSettings.defaultMuted}>
              <input
                type="radio"
                name="muteMode"
                value={true}
                checked={$globalAudioSettings.defaultMuted}
                on:change={() => ($globalAudioSettings.defaultMuted = true)}
              />
              <div class="choice-text">
                <span class="choice-title">Start muted (recommended)</span>
                <span class="choice-sample">Use the playback controls to unmute</span>
              </div>
            </label>

            <label class="format-choice-card" class:selected={!$globalAudioSettings.defaultMuted}>
              <input
                type="radio"
                name="muteMode"
                value={false}
                checked={!$globalAudioSettings.defaultMuted}
                on:change={() => ($globalAudioSettings.defaultMuted = false)}
              />
              <div class="choice-text">
                <span class="choice-title">Start with sound</span>
                <span class="choice-sample">Play audio at the default volume</span>
              </div>
            </label>
          </div>
        </div>

        <!-- Column 2: Master Volume with Vertical Fader -->
        <div class="setting-item-box volume-fader-box">
          <div class="volume-card-header">
            <div class="volume-title-group">
              <span class="volume-title">Master playback volume</span>
              <span class="volume-subtitle">Adjust output gain for all video files &amp; BTS audio</span>
            </div>
            <span class="volume-level-badge tabular-nums">
              {Math.round($globalAudioSettings.volume * 100)}%
            </span>
          </div>

          <div class="vertical-fader-container">
            <!-- Vertical Range Slider -->
            <div class="vertical-slider-track-wrap">
              <input
                type="range"
                min="0"
                max="1"
                step="0.01"
                class="vertical-range-fader"
                bind:value={$globalAudioSettings.volume}
                aria-label="Master audio volume level"
              />
            </div>

            <!-- Visual Scale Labels & Quick Jump Buttons -->
            <div class="fader-scale-column">
              <button
                type="button"
                class="fader-level-btn"
                class:active={$globalAudioSettings.volume >= 0.95}
                on:click={() => ($globalAudioSettings.volume = 1.0)}
              >
                <span>100%</span>
                <span class="level-desc">Maximum volume</span>
              </button>

              <button
                type="button"
                class="fader-level-btn"
                class:active={$globalAudioSettings.volume >= 0.75 && $globalAudioSettings.volume < 0.95}
                on:click={() => ($globalAudioSettings.volume = 0.8)}
              >
                <span>80%</span>
                <span class="level-desc">Default</span>
              </button>

              <button
                type="button"
                class="fader-level-btn"
                class:active={$globalAudioSettings.volume >= 0.45 && $globalAudioSettings.volume < 0.75}
                on:click={() => ($globalAudioSettings.volume = 0.5)}
              >
                <span>50%</span>
                <span class="level-desc">Half</span>
              </button>

              <button
                type="button"
                class="fader-level-btn"
                class:active={$globalAudioSettings.volume > 0.05 && $globalAudioSettings.volume < 0.45}
                on:click={() => ($globalAudioSettings.volume = 0.25)}
              >
                <span>25%</span>
                <span class="level-desc">Quiet</span>
              </button>

              <button
                type="button"
                class="fader-level-btn fader-mute-btn"
                class:active={$globalAudioSettings.volume <= 0.05}
                on:click={() => ($globalAudioSettings.volume = 0.0)}
              >
                <span>0%</span>
                <span class="level-desc">Mute</span>
              </button>
            </div>
          </div>
        </div>
      </div>
      <div class="btn-actions-row"><button class="btn btn-secondary btn-sm" on:click={() => resetPlayback = true}>Reset playback…</button></div>
    </div>

    <!-- System diagnostics -->
    <div class="card section-card" hidden={activeSection !== 'system'}>
      <div class="card-head">
        <div class="head-title">
          <Cpu size={18} class="text-sky-400" />
          <h2 class="title-sm">System &amp; encoders</h2>
        </div>
        <div class="head-actions-row">
          <button
            type="button"
            class="btn btn-secondary btn-sm"
            on:click={handleCopyDiagnostics}
            title="Copy full hardware, encoder, and dependency info to clipboard"
          >
            <Copy size={13} />
            <span>Copy diagnostics</span>
          </button>
          <button
            type="button"
            class="btn btn-secondary btn-sm"
            on:click={handleClearThumbnailCache}
            title="Clear cached thumbnails & geocoded index"
          >
            <Trash2 size={13} />
            <span>Clear cache</span>
          </button>
        </div>
      </div>

      <div class="setting-item-box">
        <h3 class="title-sm">App updates</h3>
        <Toggle label="Check for updates on startup" icon={RefreshCw} accentColor="cyan"
          description="Check GitHub at most once every 24 hours after a successful check. Manual checks are always available."
          bind:checked={$startupUpdates} onChange={(enabled) => {
            try { setStartupUpdates(enabled); }
            catch { startupUpdates.set(!enabled); showToast('Couldn’t save the update preference.', false); }
          }} />
        <Toggle label="Download updates automatically" icon={RefreshCw} accentColor="cyan"
          description="Download and verify supported updates in the background. Studio asks before installing."
          disabled={!$startupUpdates} disabledReason="Enable startup checks first."
          bind:checked={$autoDownload} onChange={(enabled) => {
            try { setAutoDownload(enabled); }
            catch { autoDownload.set(!enabled); showToast('Couldn’t save the download preference.', false); }
          }} />
        <UpdateControls showHistory />
      </div>

      <div class="dependency-status">
        <div class="dep-icon" class:found={Boolean($ffmpegInfo.path)}>
          {#if $ffmpegInfo.checking && !$ffmpegInfo.checked}
            <RefreshCw size={18} class="animate-spin text-sky-400" />
          {:else if $ffmpegInfo.path}
            <CheckCircle size={18} />
          {:else}
            <AlertTriangle size={18} />
          {/if}
        </div>

        <div class="dep-info">
          <div class="dep-name">
            <strong>FFmpeg video engine</strong>
            {#if $ffmpegInfo.checking && !$ffmpegInfo.checked}
              <span class="badge badge-info">Detecting...</span>
            {:else if $ffmpegInfo.path}
              <span class="badge badge-success">Detected</span>
            {:else}
              <span class="badge badge-warning">Not found on PATH</span>
            {/if}
          </div>
          <p class="dep-path text-secondary">
            {#if $ffmpegInfo.checking && !$ffmpegInfo.checked}
              Scanning system PATH for FFmpeg...
            {:else}
              {$ffmpegInfo.path || 'FFmpeg is required to generate recap slideshows and video PIP overlays.'}
            {/if}
          </p>
        </div>
      </div>

      <div class="dependency-status" style="margin-top: 10px;">
        <div class="dep-icon" class:found={Boolean($exiftoolStore.path)}>
          {#if checkingExiftool}
            <RefreshCw size={18} class="animate-spin text-sky-400" />
          {:else if $exiftoolStore.path}
            <CheckCircle size={18} />
          {:else}
            <AlertTriangle size={18} />
          {/if}
        </div>

        <div class="dep-info">
          <div class="dep-name">
            <strong>ExifTool metadata sidecar</strong>
            {#if checkingExiftool}
              <span class="badge badge-info">Detecting...</span>
            {:else if $exiftoolStore.path}
              <span class="badge badge-success">Detected</span>
            {:else}
              <span class="badge badge-warning">Using built-in EXIF support</span>
            {/if}
          </div>
          <p class="dep-path text-secondary">
            {#if checkingExiftool}
              Scanning system for ExifTool binary...
            {:else}
              {$exiftoolStore.path || 'Using built-in native Rust EXIF/IPTC engine. Install ExifTool for enhanced multi-tag synchronization.'}
            {/if}
          </p>
        </div>
      </div>

      <!-- Hardware Acceleration Card (Statically rendered with loading indicator) -->
      <div class="dependency-status" style="margin-top: 10px;">
        <div class="dep-icon" class:found={Boolean($hwInfoStore?.isGpuAccelerated)}>
          {#if !$hwInfoStore && checkingHwInfo}
            <RefreshCw size={18} class="animate-spin text-sky-400" />
          {:else if $hwInfoStore}
            <Sparkles size={18} class={$hwInfoStore.isGpuAccelerated ? 'text-emerald-400' : 'text-sky-400'} />
          {:else}
            <RefreshCw size={18} class="animate-spin text-sky-400" />
          {/if}
        </div>

        <div class="dep-info">
          <div class="dep-name">
            <strong>Hardware acceleration and parallelism</strong>
            {#if !$hwInfoStore}
              <span class="badge badge-info">Detecting...</span>
            {:else if $hwInfoStore.isGpuAccelerated}
              <span class="badge badge-success">GPU accelerated</span>
            {:else}
              <span class="badge badge-info">Multi-Core CPU ({$hwInfoStore.cpuCores} Threads)</span>
            {/if}
          </div>
          <p class="dep-path text-secondary">
            {#if !$hwInfoStore}
              Probing GPU video encoder (NVENC / QuickSync / AMF / VideoToolbox)...
            {:else}
              Video Encoder: <strong class="text-white">{$hwInfoStore.encoderName}</strong> &bull; Rayon Parallelism: <strong class="text-white">{$hwInfoStore.parallelThreads} Active CPU Worker Threads</strong>
            {/if}
          </p>
        </div>
      </div>
    </div>

    <!-- Offline location data -->
    <div class="card section-card" hidden={activeSection !== 'location'}>
      <div class="card-head">
        <div class="head-title">
          <Database size={18} class="text-amber-400" />
          <h2 class="title-sm">Offline location data</h2>
        </div>
      </div>

      <p class="text-secondary text-desc">
        Download the Ultra Detailed GeoNames dataset (200,000+ towns &amp; villages) to enable sub-millisecond reverse geocoding with 100% offline privacy.
      </p>

      <div class="geodb-settings">
        <div class="geodb-setting-row card" class:active={$offlineGeoDbStatus?.isInstalled}>
          <div class="geodb-setting-left">
            <div class="geodb-setting-icon" class:installed={$offlineGeoDbStatus?.isInstalled}>
              {#if $offlineGeoDbStatus?.isInstalled}
                <CheckCircle size={16} class="text-emerald-400" />
              {:else}
                <Download size={16} class="text-muted" />
              {/if}
            </div>

            <div class="geodb-setting-info">
              <div class="geodb-setting-title-row">
                <span class="font-bold text-white text-sm">Detailed location data (GeoNames)</span>
                {#if $offlineGeoDbStatus?.isInstalled}
                  <span class="badge badge-success tabular-nums text-xs">Installed and active</span>
                {:else}
                  <span class="badge badge-yellow tabular-nums text-xs">~12.5 MB</span>
                {/if}
              </div>
              <span class="text-xs text-secondary">Villages &amp; Towns (&gt;500 Pop) &bull; 200,000+ Towns &amp; Villages</span>
              <span class="text-xs text-muted tabular-nums">
                {#if $offlineGeoDbStatus?.isInstalled}
                  Disk size: {(($offlineGeoDbStatus.fileSizeBytes || 0) / (1024 * 1024)).toFixed(2)} MB · {$offlineGeoDbStatus.version}{#if $offlineGeoDbStatus.isStale} · Update recommended{/if}
                {:else}
                  Download: ~12.5 MB (uncompressed TSV index)
                {/if}
              </span>
            </div>
          </div>

          <div class="geodb-setting-actions">
            {#if $offlineGeoDbStatus?.isInstalled}
              <button
                type="button"
                class="btn btn-ghost btn-xs text-muted hover:text-white"
                on:click={handleDownloadGeoDb}
                disabled={$isDownloadingGeoDb}
                title="Update or re-download dataset"
              >
                <RefreshCw size={11} class={$isDownloadingGeoDb ? 'animate-spin' : ''} />
                <span>Update</span>
              </button>
              <button
                type="button"
                class="btn btn-danger btn-xs"
                on:click={handleDeleteGeoDb}
                disabled={$isDownloadingGeoDb}
                title="Delete dataset file from disk"
              >
                <Trash2 size={11} />
                <span>Delete</span>
              </button>
            {:else}
              <button
                type="button"
                class="btn btn-accent-yellow btn-xs"
                on:click={handleDownloadGeoDb}
                disabled={$isDownloadingGeoDb}
              >
                <Download size={11} />
                <span>Download (~12.5 MB)</span>
              </button>
            {/if}
          </div>
        </div>
      </div>

      {#if $isDownloadingGeoDb}
        <div class="geo-download-card card" style="margin-top: 8px;">
          <div class="geo-download-head">
            <div class="geo-download-title-row">
              <Loader2 size={16} class="animate-spin text-amber-400" />
              <span class="font-bold text-white text-sm">Downloading location data…</span>
            </div>
            <span class="badge badge-yellow tabular-nums text-xs">
              {$downloadGeoDbProgress ? `${$downloadGeoDbProgress.percentage.toFixed(2)}%` : 'Streaming...'}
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
        </div>
      {/if}

      <!-- Default Capture Timezone for Photos without GPS -->
      <div style="margin-top: 14px;">
        <TimezonePicker
          bind:value={$toolkitConfig.fallbackTimezone}
          {timezones}
          label="Default time zone without GPS"
          variant="card"
        />
      </div>
    </div>

    <!-- Backups -->
    <div class="card section-card" hidden={activeSection !== 'maintenance'}>
      <div class="card-head">
        <div class="head-title">
          <Sliders size={18} class="text-sky-400" />
          <h2 class="title-sm">Backups</h2>
        </div>
      </div>

      <p class="text-secondary text-desc">
        Export photo processing and recap preferences, including location rules, to a JSON file. Import a backup to restore the preferences it contains.
      </p>

      <div class="btn-actions-row">
        <button type="button" class="btn btn-secondary btn-sm" on:click={handleExportSettings}>
          <Download size={13} />
          <span>Export settings</span>
        </button>

        <button type="button" class="btn btn-secondary btn-sm" on:click={handleImportSettings}>
          <Upload size={13} />
          <span>Import settings</span>
        </button>
        <input type="file" accept=".json,application/json" bind:this={backupInput} on:change={importBrowserBackup} hidden />
      </div>
    </div>

    <div class="card section-card" hidden={activeSection !== 'experimental'}>
      <h2 class="title-sm">Experimental features</h2>
      <p class="text-secondary text-sm">Experimental imports may miss posts or details when the backup format changes. Keep a copy of your original files.</p>
      <Toggle label="Morphe backup support" checked={$experimentalMorpheImport} disabled={savingExperimental}
        onChange={changeExperimental} description="Open a Morphe backup in Memories or add comments and RealMojis to an existing BeReal archive. Profile and reaction photos download separately." />
      <section class="setting-item-box backup-guide">
        <h3 class="title-sm">Create a Morphe backup</h3>
        <p>Creating a backup requires Android. You can use an Android phone or an Android emulator on your computer.</p>
        <ol>
          <li>Download <BrowserLink label="Morphe Manager" href="https://github.com/MorpheApp/morphe-manager/releases" /> and the <BrowserLink label="HX Reborn patches" href="https://github.com/hxreborn/morphe-patches/releases" />. In Morphe Manager, apply the patches to BeReal and install the patched app.</li>
          <li>Open the patched BeReal app and go to <strong>Settings → HX Reborn patches → Backup</strong>. Select <strong>Backup Memories</strong> and wait for it to finish.</li>
          <li>Copy all JSON files and photos from <strong>Downloads/BeReal</strong> and <strong>Pictures/BeReal</strong> into one folder on your computer. Keep the original file names.</li>
          <li>Enable Morphe backup support above. In <strong>Memories</strong>, open the folder or choose <strong>Link Morphe metadata</strong> from an existing archive.</li>
        </ol>
      </section>
      <p class="text-secondary text-sm">Turning support off leaves the local index and downloaded images on this device. Removing them keeps your original files intact.</p>
      {#if removing}
        <p>Remove all experimental indexes and downloaded images from this device?</p>
        <button class="btn btn-secondary" on:click={()=>removing=false}>Cancel</button>
        <button class="btn btn-danger" on:click={removeLibraries}>Remove libraries</button>
      {:else}
        <button class="btn btn-secondary btn-sm" on:click={()=>removing=true}>Remove experimental data…</button>
      {/if}
    </div>
    <!-- Privacy and reset -->
    <div class="card section-card" hidden={activeSection !== 'maintenance'}>
      <div class="head-title">
        <ShieldCheck size={18} class="text-emerald-400" />
        <h2 class="title-sm">Privacy &amp; reset</h2>
      </div>

      <p class="text-secondary text-desc">
        Archive processing and exports run on this device. If you enable online location labels for recaps, GPS coordinates are sent to Nominatim. Optional MapTiler street maps send requests for the area you view.
      </p>

      <div class="btn-actions-row">
        <button type="button" class="btn btn-secondary btn-sm" on:click={handleClearLogs}>
          <Trash2 size={13} />
          <span>Clear debug logs</span>
        </button>

        <button type="button" class="btn btn-danger btn-sm" on:click={() => (showResetModal = true)}>
          <RotateCcw size={13} />
          <span>Reset photo, recap and experimental settings…</span>
        </button>
      </div>
    </div>

    {#if isDev}
      <!-- Developer tools -->
      <div class="card section-card" hidden={activeSection !== 'developer'}>
        <div class="head-title">
          <Bug size={18} class="text-amber-400" />
          <h2 class="title-sm">Developer tools</h2>
        </div>

        <p class="text-secondary text-desc">
          Inspect memory metadata and timing for troubleshooting.
        </p>

        <div class="settings-grid-2col">
          <div class="setting-item-box">
            <Toggle
              label="Memory timing and metadata inspector"
              description="Display interactive badges on memory cards with live BeReal moment alerts, timing offsets, and JSON inspector tooltips"
              icon={Bug}
              accentColor="cyan"
              bind:checked={$showMemoryDebugBadges}
            />
          </div>
        </div>
      </div>
    {/if}
  </div>

  </div>

  <Modal bind:open={resetAppearance} title="Reset Memories appearance?" maxWidth="440px">
    <p class="text-secondary text-desc">Restore header, feed and calendar display options, including custom text.</p>
    <div class="btn-actions-row">
      <button class="btn btn-secondary btn-sm" on:click={() => resetAppearance = false}>Cancel</button>
      <button class="btn btn-danger btn-sm" on:click={() => { $memoryHeaderSettings = { ...defaultMemoryHeaderSettings }; resetAppearance = false; }}>Reset appearance</button>
    </div>
  </Modal>
  <Modal bind:open={resetPlayback} title="Reset playback?" maxWidth="440px">
    <p class="text-secondary text-desc">Restore hover autoplay, muted playback and 80% volume.</p>
    <div class="btn-actions-row">
      <button class="btn btn-secondary btn-sm" on:click={() => resetPlayback = false}>Cancel</button>
      <button class="btn btn-danger btn-sm" on:click={() => { $globalAudioSettings = { ...DEFAULT_AUDIO_SETTINGS }; resetPlayback = false; }}>Reset playback</button>
    </div>
  </Modal>
  <Modal bind:open={resetExports} title="Reset export defaults?" maxWidth="440px">
    <p class="text-secondary text-desc">Clear Memories export folders and one-click choices, and restore direct saves, naming and Memories quality defaults. Photos processing settings and previously saved files stay unchanged.</p>
    <div class="btn-actions-row">
      <button class="btn btn-secondary btn-sm" on:click={() => resetExports = false}>Cancel</button>
      <button class="btn btn-danger btn-sm" on:click={restoreExports}>Reset export defaults</button>
    </div>
  </Modal>
  <Modal bind:open={showResetModal} title="Reset photo, recap and experimental settings?" maxWidth="440px">
    <svelte:fragment slot="title">
      <div class="modal-head">
        <AlertTriangle size={20} class="text-rose-400" />
        <h3 class="title-sm font-bold text-white">Reset photo, recap and experimental settings?</h3>
      </div>
    </svelte:fragment>

    <p class="text-secondary text-xs">
      This disables experimental import and restores photo processing and recap preferences to their defaults, including saved processing paths, quality options, and location rules. Your archives, exports, Memories display and playback preferences, downloaded location data, and logs stay on this device.
    </p>

    <svelte:fragment slot="footer">
      <button type="button" class="btn btn-secondary btn-sm" on:click={() => (showResetModal = false)}>
        Cancel
      </button>
      <button type="button" class="btn btn-danger btn-sm" on:click={handleConfirmReset}>
        <RotateCcw size={13} />
        <span>Reset settings</span>
      </button>
    </svelte:fragment>
  </Modal>
</div>

<style>
  .export-example { display: block; color: var(--text-secondary); font-size: 12px; overflow-wrap: anywhere; }
  .export-folder-setting { min-width: 0; }
  .export-folder-path { overflow-wrap: anywhere; }
  .settings-view {
    display: flex;
    flex-direction: column;
    max-width: 1600px;
    margin-inline: auto;
    gap: 24px;
    padding-bottom: 40px;
  }

  .view-header {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding-block: 10px 14px;
    border-bottom: 1px solid var(--border-subtle);
  }

  .view-header h1 {
    font-size: var(--type-page);
    line-height: 1;
    letter-spacing: -0.04em;
  }

  .view-header .btn { align-self: start; }

  .settings-workspace {
    display: grid;
    grid-template-columns: clamp(210px, 21vw, 300px) minmax(0, 1fr);
    align-items: start;
    gap: clamp(16px, 3vw, 54px);
  }

  .settings-nav {
    display: grid;
    gap: 4px;
    padding: 8px;
    border: 1px solid var(--border-subtle);
    border-radius: 16px;
    background: var(--bg-card);
  }

  .settings-nav button {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 44px;
    padding: 8px 12px;
    border-radius: 9px;
    color: var(--text-secondary);
    font-weight: 600;
    text-align: start;
    cursor: pointer;
  }

  .settings-nav button:hover { background: var(--bg-card-hover); }
  .settings-nav button[aria-pressed="true"] { background: #f4e762; color: #211f10; }
  .section-card[hidden] { display: none; }
  .section-card h2 { font-size: var(--type-section); }

  @media (max-width: 920px) {
    .settings-workspace { grid-template-columns: minmax(0, 1fr); }
    .settings-nav { grid-template-columns: repeat(auto-fit, minmax(min(100%, 150px), 1fr)); }
  }

  @media (max-width: 860px) and (max-height: 680px) {
    .settings-view { gap: 12px; }
    .settings-workspace { gap: 12px; }
    .settings-nav { padding: 5px; }
    .settings-nav button { min-height: 36px; padding: 5px 8px; }
  }

  .subtitle {
    font-size: var(--type-control);
  }

  .status-banner {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 14px;
    border-radius: var(--radius-md);
    font-size: var(--type-control);
    font-weight: 500;
  }

  .status-success {
    background: rgba(52, 211, 153, 0.12);
    border: 1px solid rgba(52, 211, 153, 0.3);
    color: #34d399;
  }

  .status-error {
    background: rgba(239, 68, 68, 0.12);
    border: 1px solid rgba(239, 68, 68, 0.3);
    color: #f87171;
  }

  .sections-list {
    display: flex;
    flex-direction: column;
    gap: 20px;
  }

  .section-card {
    display: flex;
    flex-direction: column;
    gap: 16px;
    background: #111116;
  }

  .card-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
  }

  .head-actions-row {
    display: flex;
    gap: 8px;
    align-items: center;
    flex-wrap: wrap;
  }

  .head-title {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .dependency-status {
    display: flex;
    align-items: center;
    gap: 14px;
    background: #0e0e11;
    border: 1px solid var(--border-subtle);
    padding: 12px 16px;
    border-radius: var(--radius-md);
  }

  .dep-icon {
    width: 32px;
    height: 32px;
    border-radius: 50%;
    background: var(--status-error-bg);
    color: var(--status-error);
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .dep-icon.found {
    background: rgba(52, 211, 153, 0.15);
    color: #34d399;
  }

  .dep-info {
    display: flex;
    flex-direction: column;
    gap: 2px;
    overflow: hidden;
  }

  .dep-name {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: var(--type-control);
  }

  .dep-path {
    font-size: var(--type-support);
    font-variant-numeric: tabular-nums;
    word-break: break-all;
  }

  .text-desc {
    font-size: var(--type-control);
    line-height: 1.5;
  }

  .btn-actions-row {
    display: flex;
    gap: 10px;
    flex-wrap: wrap;
  }

  /* Ultra Detailed Database */
  .geodb-settings {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .geodb-setting-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 14px;
    background: #0e0e12;
    border: 1px solid var(--border-subtle);
    padding: 12px 16px;
    border-radius: var(--radius-md);
    flex-wrap: wrap;
    transition: all var(--transition-fast);
  }

  .geodb-setting-row:hover {
    background: #13131a;
  }

  .geodb-setting-row.active {
    border-color: rgba(16, 185, 129, 0.4);
    background: rgba(16, 185, 129, 0.04);
  }

  .geodb-setting-left {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
    flex: 1;
  }

  .geodb-setting-icon {
    width: 32px;
    height: 32px;
    border-radius: 50%;
    background: #181822;
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .geodb-setting-icon.installed {
    background: rgba(16, 185, 129, 0.12);
  }

  .geodb-setting-info {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .geodb-setting-title-row {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .geodb-setting-actions {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-shrink: 0;
  }

  .geo-download-card {
    display: flex;
    flex-direction: column;
    gap: 8px;
    background: #14141d;
    border: 1px solid rgba(245, 158, 11, 0.35);
    padding: 12px 16px;
    border-radius: var(--radius-md);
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

  /* Memories Header Settings Styles */
  .settings-grid-2col {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 280px), 1fr));
    gap: 16px;
  }

  .setting-item-box {
    display: flex;
    flex-direction: column;
    gap: 10px;
    background: #09090e;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-md);
    padding: 14px;
  }

  .memory-indicators { margin-top: 16px; }
  .memory-indicators h3 { margin-bottom: 12px; }
  .indicator-group h4 { font-size: 14px; font-weight: 650; }
  .indicator-group :global(.toggle-container) { border-top: 1px solid var(--border-subtle); padding-top: 12px; }
  .backup-guide { color: var(--text-secondary); font-size: 14px; line-height: 1.6; }
  .backup-guide h3, .backup-guide strong { color: var(--text-main); }
  .backup-guide ol { display: grid; gap: 10px; margin: 0; padding-left: 22px; list-style: decimal; }
  .backup-guide li { padding-left: 6px; }
  .backup-guide li::marker { color: var(--accent-yellow); font-weight: 650; }

  .format-choice-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin-top: 4px;
  }

  .format-choice-list[inert] { opacity: 0.48; }
  :global(html[data-focus-modality="keyboard"]) .format-choice-card:focus-within {
    outline: 2px solid var(--accent-yellow);
    outline-offset: 2px;
  }

  .format-choice-card {
    position: relative;
    display: flex;
    align-items: flex-start;
    gap: 8px;
    padding: 8px 10px;
    background: #14141d;
    border: 1.5px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    cursor: pointer;
    transition: background-color var(--transition-fast), border-color var(--transition-fast);
  }

  .format-choice-card input {
    margin-top: 3px;
    accent-color: #38bdf8;
  }

  .format-choice-card:hover {
    background: #1c1c28;
    border-color: var(--border-medium);
  }

  .format-choice-card.selected {
    background: rgba(56, 189, 248, 0.1);
    border-color: #38bdf8;
  }

  .choice-text {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .choice-title {
    font-size: var(--type-support);
    font-weight: 700;
    color: #ffffff;
  }

  .choice-sample {
    font-size: var(--type-caption);
    color: var(--text-secondary);
    font-variant-numeric: tabular-nums;
  }

  .custom-header-input-wrap {
    margin-top: 4px;
    padding: 0 4px;
  }

  .custom-text-field {
    width: 100%;
    padding: 6px 10px;
    font-size: var(--type-support);
    background: #14141d;
    border: 1px solid rgba(56, 189, 248, 0.4);
    border-radius: var(--radius-sm);
    color: #ffffff;
  }

  .custom-text-field:focus {
    border-color: #38bdf8;
    box-shadow: 0 0 0 2px rgba(56, 189, 248, 0.2);
    outline: none;
  }

  .placeholder-chips-row {
    display: flex;
    align-items: center;
    gap: 4px;
    flex-wrap: wrap;
    margin-top: 6px;
  }

  .placeholder-label {
    font-size: var(--type-caption);
    font-weight: 600;
    color: var(--text-muted);
  }

  .placeholder-chip {
    padding: 2px 6px;
    background: #181824;
    border: 1px solid rgba(56, 189, 248, 0.25);
    border-radius: 4px;
    font-variant-numeric: tabular-nums;
    font-size: var(--type-caption);
    color: #38bdf8;
    cursor: pointer;
    transition: all var(--transition-fast);
  }

  .placeholder-chip:hover {
    background: rgba(56, 189, 248, 0.15);
    border-color: #38bdf8;
    transform: scale(1.04);
  }

  .header-live-preview-box {
    display: flex;
    flex-direction: column;
    gap: 8px;
    background: #09090d;
    border: 1px solid var(--border-medium);
    border-radius: var(--radius-md);
    padding: 14px 16px;
    position: relative;
  }

  .preview-box-label {
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.08em;
    color: var(--text-muted);
  }

  .preview-header-row {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 12px;
    background: #000000;
    border-radius: var(--radius-md);
    border: 1px solid rgba(255, 255, 255, 0.08);
  }

  .preview-avatar {
    width: 36px;
    height: 36px;
    border-radius: 999px;
    background: linear-gradient(135deg, #0ea5e9, #6366f1);
    display: flex;
    align-items: center;
    justify-content: center;
    color: #ffffff;
    font-weight: 700;
    font-size: 14px;
  }

  .preview-text-col {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .preview-username {
    font-size: 14.5px;
    font-weight: 700;
    color: #ffffff;
    letter-spacing: -0.01em;
  }

  .preview-subtitle {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: var(--type-control);
    color: #a1a1aa;
    font-weight: 500;
  }

  .preview-loc {
    color: #d4d4d8;
  }

  .preview-bullet {
    color: #71717a;
    font-size: 10px;
  }

  .preview-time {
    color: #a1a1aa;
  }

  /* Audio & Video Playback Section Overhaul */
  .volume-fader-box {
    display: flex;
    flex-direction: column;
    gap: 14px;
    background: #0d0d12;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-md);
    padding: 16px 18px;
  }

  .volume-card-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding-bottom: 10px;
    border-bottom: 1px solid rgba(255, 255, 255, 0.06);
  }

  .volume-title-group {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .volume-title {
    font-size: var(--type-control);
    font-weight: 700;
    color: #ffffff;
  }

  .volume-subtitle {
    font-size: var(--type-support);
    color: var(--text-secondary);
  }

  .volume-level-badge {
    font-size: var(--type-control);
    font-weight: 800;
    color: #38bdf8;
    background: rgba(56, 189, 248, 0.12);
    border: 1px solid rgba(56, 189, 248, 0.3);
    padding: 3px 10px;
    border-radius: var(--radius-full);
    letter-spacing: -0.02em;
  }

  .vertical-fader-container {
    display: flex;
    align-items: center;
    gap: 20px;
    padding: 10px 6px 6px 6px;
    min-height: 180px;
  }

  .vertical-slider-track-wrap {
    display: flex;
    align-items: center;
    justify-content: center;
    height: 170px;
    width: 44px;
    background: #14141d;
    border: 1px solid rgba(255, 255, 255, 0.1);
    border-radius: 22px;
    padding: 12px 0;
    box-shadow: inset 0 2px 8px rgba(0, 0, 0, 0.6);
  }

  .vertical-range-fader {
    writing-mode: vertical-lr;
    direction: rtl;
    width: 8px;
    height: 140px;
    appearance: none;
    background: #0a0a0f;
    border-radius: 999px;
    outline: none;
    cursor: pointer;
    margin: 0;
  }

  .vertical-range-fader::-webkit-slider-runnable-track {
    width: 8px;
    height: 140px;
    background: linear-gradient(to top, rgba(56, 189, 248, 0.2), #38bdf8);
    border-radius: 999px;
    border: 1px solid rgba(255, 255, 255, 0.08);
  }

  .vertical-range-fader::-webkit-slider-thumb {
    appearance: none;
    width: 24px;
    height: 24px;
    border-radius: 50%;
    background: #ffffff;
    border: 3px solid #38bdf8;
    box-shadow: 0 0 12px rgba(56, 189, 248, 0.8), 0 2px 6px rgba(0, 0, 0, 0.8);
    cursor: grab;
    transition: transform 0.12s ease, box-shadow 0.12s ease;
    margin-left: -8px;
  }

  .vertical-range-fader::-webkit-slider-thumb:active {
    cursor: grabbing;
    transform: scale(1.15);
    box-shadow: 0 0 18px rgba(56, 189, 248, 1), 0 2px 8px rgba(0, 0, 0, 0.9);
  }

  .fader-scale-column {
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    height: 170px;
    flex: 1;
    gap: 4px;
  }

  .fader-level-btn {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 6px 12px;
    background: #12121a;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    color: var(--text-secondary);
    font-size: var(--type-support);
    font-weight: 600;
    cursor: pointer;
    transition: all var(--transition-fast);
  }

  .fader-level-btn:hover {
    background: #181824;
    border-color: rgba(255, 255, 255, 0.2);
    color: #ffffff;
  }

  .fader-level-btn.active {
    background: rgba(56, 189, 248, 0.14);
    border-color: rgba(56, 189, 248, 0.4);
    color: #38bdf8;
    font-weight: 700;
  }

  .fader-level-btn .level-desc {
    font-size: var(--type-caption);
    font-weight: 400;
    color: var(--text-muted);
  }

  .fader-level-btn.active .level-desc {
    color: #7dd3fc;
  }
</style>
