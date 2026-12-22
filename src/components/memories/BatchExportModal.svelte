<script lang="ts">
  import { photoExportPreferences } from '$lib/memoriesStore';
  import { dialogFocus } from "$lib/dialogFocus";
  import { withDeadline } from "$lib/jobCancellation";
  import {
    selectedMemoryIds,
    selectedMemories,
    clearSelection,
    isMemoryVideo,
    memoryExportFolders,
    memoryExportSavePath,
  } from '$lib/memoriesStore';
  import {
    cancelJob,
    pickFolder,
    saveFilePicker,
    showInFolder,
    exportSelectedMemories,
    exportSelectedMemoriesZip,
  } from '$lib/tauri';
  import type { BatchExportItem, BatchExportOptions, BatchExportResult, ExplorerMemory, PipCorner } from '$lib/types';
  import X from 'lucide-svelte/icons/circle-x';
  import Download from 'lucide-svelte/icons/download';
  import Folder from 'lucide-svelte/icons/folder';
  import FileArchive from 'lucide-svelte/icons/file-archive';
  import Check from 'lucide-svelte/icons/check';
  import Loader from 'lucide-svelte/icons/loader';
  import Globe from 'lucide-svelte/icons/globe';
  import Sparkles from 'lucide-svelte/icons/sparkles';
  import Camera from 'lucide-svelte/icons/camera';
  import CircleUser from 'lucide-svelte/icons/circle-user';
  import Columns2 from 'lucide-svelte/icons/columns-2';
  import Film from 'lucide-svelte/icons/film';
  import Layers from 'lucide-svelte/icons/layers';
  import { currentView, startNewRecap, recapperConfig, recapFolderRefresh, recapPhotos } from '$lib/stores';
  import ExportImageFormat from './ExportImageFormat.svelte';
  import ExportMetadata from './ExportMetadata.svelte';
  import ExportCaptureTimezone from './ExportCaptureTimezone.svelte';
  import { getSystemTimezone } from '$lib/timezones';

  export let isOpen = false;
  export let onClose: () => void;
  export let defaultAsZip = false;

  let outputMode: 'folder' | 'zip' = defaultAsZip ? 'zip' : 'folder';
  let outputFolder = $memoryExportFolders.group;
  let outputZipPath = '';
  type Composition = BatchExportOptions['exportType'];
  const compositions: { value: Composition; label: string; description: string; icon: typeof Camera }[] = [
    { value: 'combined_pip', label: 'Picture-in-Picture', description: 'Secondary camera inset', icon: Layers },
    { value: 'combined_sidebyside', label: 'Side-by-Side', description: 'Both cameras in one frame', icon: Columns2 },
    { value: 'primary_only', label: 'Main Camera Only', description: 'Main camera capture', icon: Camera },
    { value: 'secondary_only', label: 'Selfie Camera Only', description: 'Secondary camera capture', icon: CircleUser },
    { value: 'bts_only', label: 'Behind the Scenes', description: 'Original BTS video clip', icon: Film },
    { value: 'motion_photo', label: 'Motion Photo', description: 'JPEG with embedded video', icon: Film },
    { value: 'apple_live_photo', label: 'Apple Live Photo', description: 'JPEG and MOV pair', icon: Sparkles },
    { value: 'apple_live_photo_pvt', label: 'Apple Live Photo Package', description: 'Importable .pvt package', icon: FileArchive },
  ];
  const liveCompositions: Composition[] = ['motion_photo', 'apple_live_photo', 'apple_live_photo_pvt'];
  const preferred = $photoExportPreferences.exportType;
  const initialType = $selectedMemories.some(memory => memory.secondaryPath) ? 'combined_pip' : 'primary_only';
  let exportTypes: Composition[] = [$photoExportPreferences.isDefaultSet &&
    $selectedMemories.every(memory => supportsComposition(memory, preferred)) ? preferred : initialType];
  let pipCorner: PipCorner = $photoExportPreferences.pipCorner ?? 'top-left';
  let format: 'Jpeg' | 'WebP' | 'Png' = $photoExportPreferences.format;
  let quality = $photoExportPreferences.quality;
  let embedExif = $photoExportPreferences.embedExif;
  let embedGps = $photoExportPreferences.embedGps;
  let fallbackTimezone = getSystemTimezone();

  function supportsComposition(memory: ExplorerMemory, composition: Composition) {
    if (!memory.primaryPath) return false;
    if (liveCompositions.includes(composition)) return !!memory.btsPath && !isMemoryVideo(memory);
    if (composition === 'bts_only') return !!memory.btsPath;
    return composition === 'primary_only' || !!memory.secondaryPath;
  }

  function toggleComposition(composition: Composition) {
    exportTypes = exportTypes.includes(composition)
      ? exportTypes.filter(value => value !== composition)
      : [...exportTypes, composition];
  }

  $: availableCounts = new Map(compositions.map(({ value }) => [
    value, $selectedMemories.filter(memory => supportsComposition(memory, value)).length,
  ]));
  $: outputCount = exportTypes.reduce((total, value) => total + (availableCounts.get(value) ?? 0), 0);
  $: includesLive = exportTypes.some(value => liveCompositions.includes(value));
  $: includesStill = exportTypes.some(value => !liveCompositions.includes(value) && value !== 'bts_only' &&
    $selectedMemories.some(memory => !isMemoryVideo(memory) && supportsComposition(memory, value)));
  $: needsCorner = exportTypes.includes('combined_pip') || includesLive;

  const cornerLabels: Record<PipCorner, string> = {
    'top-left': 'Top-Left',
    'top-right': 'Top-Right',
    'bottom-left': 'Bottom-Left',
    'bottom-right': 'Bottom-Right',
  };

  const cornerChoices: { value: PipCorner; arrow: string }[] = [
    { value: 'top-left', arrow: '↖' },
    { value: 'top-right', arrow: '↗' },
    { value: 'bottom-left', arrow: '↙' },
    { value: 'bottom-right', arrow: '↘' },
  ];

  let isExporting = false;
  let exportId = '';
  let exportingMode: 'folder' | 'zip' = 'folder';
  let finishedItems = 0;
  let requestedItems = 0;
  let writingZip = false;
  let cancelling = false;

  function updateExportProgress(completed: number | null) {
    if (completed === null) writingZip = true;
    else finishedItems = Math.max(finishedItems, completed);
  }

  async function handleCancelExport() {
    if (cancelling || !isExporting) return;
    const id = exportId;
    cancelling = true;
    try {
      const confirmed = await withDeadline(cancelJob(id, exportingMode === 'zip'), 5000, 'The export did not acknowledge cancellation.');
      if (!confirmed && exportId === id) {
        errorMessage = 'The export may already be finishing.';
        cancelling = false;
      }
    } catch {
      if (exportId === id) {
        errorMessage = 'Could not confirm cancellation. The export may still be running.';
        cancelling = false;
      }
    }
  }
  let exportResult: BatchExportResult | null = null;
  let errorMessage: string | null = null;

  $: count = $selectedMemoryIds.size;
  $: fallbackCount = $selectedMemories.filter(memory => !memory.timezone && !memory.timezoneOverride).length;
  $: hasLocation = $selectedMemories.some(memory => !!memory.location);

  async function handlePickFolder() {
    const chosen = await pickFolder('Select Destination Directory for BeReal Export', outputFolder || undefined);
    if (chosen) outputFolder = chosen;
  }

  async function handlePickZip() {
    const defaultPath = outputZipPath || await memoryExportSavePath('BeReal_Memories.zip', 'group');
    const chosen = await saveFilePicker('Save BeReal Export ZIP Archive', defaultPath, ['zip']);
    if (chosen) outputZipPath = chosen;
  }

  async function handleStartExport() {
    if (isExporting || !outputCount) return;
    if (outputMode === 'folder' && !outputFolder) {
      errorMessage = 'Please select a destination folder.';
      return;
    }
    if (outputMode === 'zip' && !outputZipPath) {
      errorMessage = 'Please specify a ZIP archive file destination.';
      return;
    }

    errorMessage = null;
    isExporting = true;
    exportingMode = outputMode;
    exportId = crypto.randomUUID();
    finishedItems = 0;
    requestedItems = outputCount;
    writingZip = false;
    cancelling = false;
    exportResult = null;

    const items: BatchExportItem[] = $selectedMemories.map((m) => ({
      id: m.id,
      primaryPath: m.primaryPath || '',
      secondaryPath: m.secondaryPath,
      btsPath: m.btsPath,
      takenAt: m.takenAt,
      latitude: (embedExif || isMemoryVideo(m)) && embedGps ? m.location?.latitude : undefined,
      longitude: (embedExif || isMemoryVideo(m)) && embedGps ? m.location?.longitude : undefined,
      caption: embedExif ? m.caption : undefined,
      timezoneOverride: m.timezoneOverride ?? m.timezone,
    }));

    try {
      if (outputMode === 'zip') {
        const res = await exportSelectedMemoriesZip({
          items,
          outputZipPath,
          exportType: exportTypes[0],
          exportTypes,
          format,
          quality,
          embedExif,
          fallbackTimezone,
          pipCorner,
        }, exportId, updateExportProgress);
        exportResult = res;
      } else {
        const res = await exportSelectedMemories({
          items,
          outputDir: outputFolder,
          exportType: exportTypes[0],
          exportTypes,
          format,
          quality,
          embedExif,
          fallbackTimezone,
          pipCorner,
        }, exportId, updateExportProgress);
        exportResult = res;
      }
    } catch (e: any) {
      errorMessage = String(e) === 'Job cancelled.' ? 'Export cancelled. No files were replaced.' : String(e?.message || e);
    } finally {
      isExporting = false;
      exportId = "";
      cancelling = false;
    }
  }

  function handleOpenOutput() {
    const target = exportingMode === 'zip' ? exportResult?.exportedPaths[0] ?? outputZipPath : outputFolder;
    if (target) {
      showInFolder(target);
    }
  }

  function handleCreateRecapFromExport() {
    if (outputFolder) {
      startNewRecap();
      recapPhotos.set([]);
      recapperConfig.update((cfg) => ({
        ...cfg,
        inputFolder: outputFolder,
        dateRangeStart: undefined,
        dateRangeEnd: undefined,
      }));
      recapFolderRefresh.update((revision) => revision + 1);
      currentView.set('recapper-config');
      onClose();
    }
  }
</script>

{#if isOpen}
  <!-- Backdrop -->
  <div class="modal-backdrop" on:click={() => { if (!isExporting) onClose(); }} role="presentation">
    <div class="modal-card" on:click|stopPropagation on:keydown|stopPropagation role="dialog" aria-label="Export selected memories" aria-modal="true" use:dialogFocus tabindex="-1">
      <!-- Header -->
      <div class="modal-header">
        <div class="header-icon-wrap">
          {#if outputMode === 'zip'}
            <FileArchive size={18} class="text-amber-400" />
          {:else}
            <Download size={18} class="text-sky-400" />
          {/if}
        </div>
        <div class="header-titles">
          <h2 class="modal-title">Export selected memories</h2>
          <p class="modal-subtitle">
            Exporting {count} selected {count === 1 ? 'BeReal memory' : 'BeReal memories'}
          </p>
        </div>
        <button type="button" class="close-modal-btn" on:click={onClose} disabled={isExporting} title="Close" aria-label="Close dialog">
          <X size={18} />
        </button>
      </div>

      {#if exportResult}
        <!-- Export Complete State -->
        <div class="modal-body complete-body">
          <div class="complete-success-icon">
            <Check size={28} strokeWidth={3} />
          </div>
          <h3 class="complete-title">{exportResult.cancelled ? 'Export stopped' : !exportResult.successCount ? 'No files exported' : exportResult.errorCount ? 'Export finished with issues' : 'Export complete'}</h3>
          <p class="complete-stats">
            Saved {exportResult.successCount - (exportResult.unchanged ?? 0)} of {exportResult.totalRequested} items.
            {#if exportResult.unchanged}{exportResult.unchanged} unchanged.{/if}
            {#if exportResult.errorCount > 0}
              <span class="text-rose-400">({exportResult.errorCount} failed)</span>
            {/if}
          </p>

          {#if exportResult.errors.length}
            <details>
              <summary class="studio-disclosure">View export errors</summary>
              <ul>{#each exportResult.errors as error}<li>{error}</li>{/each}</ul>
            </details>
          {/if}
          <div class="complete-actions">
            {#if exportResult.successCount > 0 && exportingMode === 'folder' && outputFolder}
              <button type="button" class="btn-create-recap" on:click={handleCreateRecapFromExport}>
                <Sparkles size={14} class="text-amber-300" />
                <span>Create recap video</span>
              </button>
            {/if}
            {#if exportResult.successCount > 0}
            <button type="button" class="btn-open-folder" on:click={handleOpenOutput}>
              <Folder size={14} />
              <span>Show in folder</span>
            </button>
            {/if}
            <button type="button" class="btn-done" on:click={onClose}>
              Done
            </button>
          </div>
        </div>
      {:else}
        <!-- Config Body -->
        <div class="modal-body custom-thick-scrollbar">
          <div class="config-section">
            <span class="section-label">Composition styles</span>
            <p class="export-help">Choose one or more styles. Each memory is exported in the selected styles it supports.</p>
            <div class="types-grid" role="group" aria-label="Composition styles">
              {#each compositions as option}
                {@const available = availableCounts.get(option.value) ?? 0}
                <button type="button" class="type-btn" class:is-active={exportTypes.includes(option.value)}
                  aria-pressed={exportTypes.includes(option.value)} disabled={isExporting || !available}
                  on:click={() => toggleComposition(option.value)}>
                  <span class="type-name"><svelte:component this={option.icon} size={14} aria-hidden="true" /> {option.label}</span>
                  <span class="type-desc">{available ? option.description : 'Unavailable for this selection'}</span>
                  {#if available && available < count}<span class="type-desc">{available} of {count} memories</span>{/if}
                </button>
              {/each}
            </div>
          </div>

          <p class="saved-orientation-note">Still-photo exports use each memory’s saved camera rotations, frame and inset corner. The corner below is the default for memories without a saved placement. Motion and Live Photos keep their original layout to match the video.</p>

          {#if needsCorner}
            <div class="config-section">
              <div class="section-label-row">
                <span class="section-label">Secondary view placement</span>
                <span class="section-badge">{cornerLabels[pipCorner]}</span>
              </div>
              <div class="corner-pills-row" role="group" aria-label="Secondary view placement">
                {#each cornerChoices as { value, arrow }}
                  <button type="button" class="corner-pill-btn" class:is-active={pipCorner === value}
                    aria-pressed={pipCorner === value} on:click={() => pipCorner = value}>
                    <span class="corner-arrow" aria-hidden="true">{arrow}</span>
                    <span>{cornerLabels[value]}</span>
                  </button>
                {/each}
              </div>
            </div>
          {/if}

          {#if includesStill || includesLive}
            <div class="config-section">
              <span class="section-label">Image format</span>
              {#if includesLive}<p class="export-help">Live and Motion Photos always use JPEG.</p>{/if}
              <ExportImageFormat bind:format bind:quality jpegOnly={!includesStill} showJpegQuality={includesLive} />
            </div>
          {/if}

          {#if includesStill || includesLive || hasLocation}
            <ExportMetadata bind:embedExif bind:embedGps showExif={includesStill || includesLive}
              showGps={hasLocation} disabled={isExporting} />
          {/if}

          {#if fallbackCount}
            <ExportCaptureTimezone bind:value={fallbackTimezone}
              description={fallbackCount === 1 ? 'One selected memory has no capture time zone. This zone applies to that memory.' : `${fallbackCount} selected memories have no capture time zone. This zone applies to those memories.`} />
          {/if}

          <div class="config-section">
            <span class="section-label">Export destination</span>
            <div class="target-mode-tabs">
              <button
                type="button"
                class="mode-tab-btn"
                class:is-active={outputMode === 'folder'}
                on:click={() => (outputMode = 'folder')}
              >
                <Folder size={14} />
                <span>Export to folder</span>
              </button>
              <button
                type="button"
                class="mode-tab-btn"
                class:is-active={outputMode === 'zip'}
                on:click={() => (outputMode = 'zip')}
              >
                <FileArchive size={14} />
                <span>Bundle into ZIP</span>
              </button>
            </div>
          </div>

          <!-- Destination Picker -->
          <div class="config-section">
            <span class="section-label">
              {outputMode === 'zip' ? 'Save ZIP archive to' : 'Output folder'}
            </span>
            <div class="path-picker-row">
              <input
                type="text"
                class="path-input tabular-nums"
                readonly
                placeholder={outputMode === 'zip' ? 'Click Choose to pick .zip save location...' : 'Click Choose to select destination directory...'}
                value={outputMode === 'zip' ? outputZipPath : outputFolder}
              />
              <button
                type="button"
                class="btn-choose"
                on:click={outputMode === 'zip' ? handlePickZip : handlePickFolder}
              >
                Choose...
              </button>
            </div>
          </div>

          {#if isExporting}
            <p role="status">
              {cancelling ? 'Stopping export…' : writingZip ? 'Writing ZIP archive…' : 'Processed ' + finishedItems + ' of ' + requestedItems + ' versions'}
            </p>
          {/if}
          {#if errorMessage}
            <div class="error-banner" role="alert">
              {errorMessage}
            </div>
          {/if}
        </div>

        <!-- Footer -->
        <div class="modal-footer">
          <button type="button" class="btn-cancel" on:click={isExporting ? handleCancelExport : onClose} disabled={cancelling}>
            {isExporting ? 'Stop export' : 'Cancel'}
          </button>
          <button
            type="button"
            class="btn-start"
            on:click={handleStartExport}
            disabled={isExporting || !outputCount}
          >
            {#if isExporting}
              <Loader size={14} class="animate-spin" />
              <span>Exporting {outputCount}…</span>
            {:else}
              <Download size={14} />
              <span>Export {outputCount} {outputCount === 1 ? 'version' : 'versions'}</span>
            {/if}
          </button>
        </div>
      {/if}
    </div>
  </div>
{/if}

<style>
  .export-help { margin: 0; color: var(--text-secondary); font-size: var(--type-support); }
  .type-btn:disabled { opacity: .5; cursor: default; }
  .type-name { display: flex; align-items: center; gap: 6px; }
  .type-name :global(svg) { flex: none; color: var(--status-info); }

  .saved-orientation-note { color: var(--text-secondary); font-size: var(--type-support); line-height: 1.6; margin-bottom: 20px; }
  .modal-backdrop {
    position: fixed;
    inset: 0;
    z-index: 1000;
    background: rgba(0, 0, 0, 0.75);
    backdrop-filter: blur(6px);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 20px;
    animation: fadeIn 0.15s ease-out;
  }

  .modal-card {
    width: 100%;
    max-width: 580px;
    background: #12121a;
    border: 1px solid var(--border-medium);
    border-radius: 16px;
    box-shadow: 0 20px 50px rgba(0, 0, 0, 0.8), 0 0 0 1px rgba(255, 255, 255, 0.08);
    display: flex;
    flex-direction: column;
    overflow: hidden;
    max-height: 90vh;
    animation: slideUp 0.18s cubic-bezier(0.16, 1, 0.3, 1);
  }

  .modal-header {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 16px 20px;
    border-bottom: 1px solid var(--border-subtle);
  }

  .header-icon-wrap {
    width: 36px;
    height: 36px;
    border-radius: 10px;
    background: rgba(56, 189, 248, 0.12);
    border: 1px solid rgba(56, 189, 248, 0.3);
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .header-titles {
    flex: 1;
    min-width: 0;
  }

  .modal-title {
    font-size: 15px;
    font-weight: 700;
    color: #ffffff;
    margin: 0;
  }

  .modal-subtitle {
    font-size: var(--type-support);
    color: var(--text-secondary);
    margin: 2px 0 0 0;
  }

  .close-modal-btn {
    background: transparent;
    border: none;
    color: var(--text-muted);
    cursor: pointer;
    padding: 4px;
    border-radius: 6px;
    display: flex;
    align-items: center;
    justify-content: center;
    transition: color 0.15s ease;
  }

  .close-modal-btn:hover {
    color: #ffffff;
  }

  .modal-body {
    padding: 16px 20px;
    display: flex;
    flex-direction: column;
    gap: 16px;
    overflow-y: auto;
  }

  .config-section {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .section-label {
    font-size: var(--type-support);
    font-weight: 600;
    color: var(--text-secondary);
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }

  .target-mode-tabs {
    display: flex;
    gap: 8px;
  }

  .mode-tab-btn {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 9px 14px;
    background: #181824;
    border: 1px solid var(--border-subtle);
    border-radius: 8px;
    color: var(--text-secondary);
    font-size: var(--type-support);
    font-weight: 600;
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .mode-tab-btn:hover {
    background: #202030;
    color: #ffffff;
  }

  .mode-tab-btn.is-active {
    background: rgba(56, 189, 248, 0.15);
    border-color: #38bdf8;
    color: #38bdf8;
  }

  .path-picker-row {
    display: flex;
    gap: 8px;
  }

  .path-input {
    flex: 1;
    height: 36px;
    padding: 0 12px;
    background: #09090d;
    border: 1px solid var(--border-medium);
    border-radius: 8px;
    color: #ffffff;
    font-size: var(--type-support);
    outline: none;
  }

  .btn-choose {
    padding: 0 14px;
    background: #1f1f2e;
    border: 1px solid var(--border-medium);
    border-radius: 8px;
    color: #ffffff;
    font-size: var(--type-support);
    font-weight: 600;
    cursor: pointer;
    transition: background 0.15s ease;
  }

  .btn-choose:hover {
    background: #2b2b3e;
  }

  .types-grid {
    display: grid;
    grid-template-columns: repeat(2, 1fr);
    gap: 8px;
  }

  .type-btn {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    padding: 8px 12px;
    background: #181824;
    border: 1px solid var(--border-subtle);
    border-radius: 8px;
    cursor: pointer;
    text-align: left;
    transition: all 0.15s ease;
  }

  .type-btn:hover {
    background: #202030;
  }

  .type-btn.is-active {
    background: rgba(255, 230, 0, 0.1);
    border-color: #ffe600;
  }

  .type-name {
    font-size: var(--type-support);
    font-weight: 600;
    color: #ffffff;
  }

  .type-btn.is-active .type-name {
    color: #ffe600;
  }

  .type-desc {
    font-size: var(--type-caption);
    color: var(--text-muted);
    margin-top: 2px;
  }

  .section-label-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  .section-badge {
    font-size: var(--type-caption);
    font-weight: 600;
    color: #38bdf8;
    background: rgba(56, 189, 248, 0.12);
    padding: 2px 8px;
    border-radius: var(--radius-full);
  }

  .corner-pills-row {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 8px;
  }

  .corner-pill-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    padding: 8px 10px;
    background: #181824;
    border: 1px solid var(--border-subtle);
    border-radius: 8px;
    color: var(--text-secondary);
    font-size: var(--type-support);
    font-weight: 600;
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .corner-pill-btn:hover {
    background: #202030;
    color: #ffffff;
  }

  .corner-pill-btn.is-active {
    background: rgba(56, 189, 248, 0.15);
    border-color: #38bdf8;
    color: #38bdf8;
  }

  .corner-arrow {
    font-size: var(--type-support);
    font-weight: 700;
  }

  .error-banner {
    padding: 10px 14px;
    border-radius: 8px;
    background: rgba(244, 63, 94, 0.15);
    border: 1px solid rgba(244, 63, 94, 0.4);
    color: #fda4af;
    font-size: var(--type-support);
  }

  .modal-footer {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 10px;
    padding: 14px 20px;
    border-top: 1px solid var(--border-subtle);
    background: #0e0e15;
  }

  .btn-cancel {
    padding: 7px 14px;
    border-radius: 8px;
    background: transparent;
    border: 1px solid var(--border-subtle);
    color: var(--text-secondary);
    font-size: var(--type-support);
    font-weight: 600;
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .btn-cancel:hover:not(:disabled) {
    color: #ffffff;
    border-color: var(--border-medium);
  }

  .btn-start {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 7px 16px;
    border-radius: 8px;
    background: #ffe600;
    border: none;
    color: #000000;
    font-size: var(--type-support);
    font-weight: 700;
    cursor: pointer;
    transition: transform 0.15s ease, box-shadow 0.15s ease;
  }

  .btn-start:hover:not(:disabled) {
    transform: translateY(-1px);
    box-shadow: 0 4px 14px rgba(255, 230, 0, 0.4);
  }

  .btn-start:disabled {
    opacity: 0.6;
    cursor: not-allowed;
  }

  /* Complete State */
  .complete-body {
    align-items: center;
    text-align: center;
    padding: 30px 20px;
  }

  .complete-success-icon {
    width: 56px;
    height: 56px;
    border-radius: 50%;
    background: rgba(16, 185, 129, 0.15);
    border: 2px solid #10b981;
    color: #10b981;
    display: flex;
    align-items: center;
    justify-content: center;
    margin-bottom: 8px;
  }

  .complete-title {
    font-size: 18px;
    font-weight: 700;
    color: #ffffff;
    margin: 0;
  }

  .complete-stats {
    font-size: var(--type-control);
    color: var(--text-secondary);
    margin: 4px 0 16px 0;
  }

  .complete-actions {
    display: flex;
    gap: 10px;
    align-items: center;
  }

  .btn-create-recap {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 8px 16px;
    background: linear-gradient(135deg, rgba(245, 158, 11, 0.2), rgba(217, 119, 6, 0.35));
    border: 1px solid rgba(245, 158, 11, 0.4);
    border-radius: 8px;
    color: #fde68a;
    font-size: var(--type-support);
    font-weight: 600;
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .btn-create-recap:hover {
    background: linear-gradient(135deg, rgba(245, 158, 11, 0.3), rgba(217, 119, 6, 0.48));
    border-color: rgba(245, 158, 11, 0.6);
    color: #ffffff;
    transform: translateY(-1px);
  }

  .btn-open-folder {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 8px 16px;
    background: #20202e;
    border: 1px solid var(--border-medium);
    border-radius: 8px;
    color: #ffffff;
    font-size: var(--type-support);
    font-weight: 600;
    cursor: pointer;
  }

  .btn-done {
    padding: 8px 20px;
    background: #ffe600;
    border: none;
    border-radius: 8px;
    color: #000000;
    font-size: var(--type-support);
    font-weight: 700;
    cursor: pointer;
  }

  @keyframes fadeIn {
    from { opacity: 0; }
    to { opacity: 1; }
  }

  @keyframes slideUp {
    from { transform: translateY(12px) scale(0.98); opacity: 0; }
    to { transform: translateY(0) scale(1); opacity: 1; }
  }
</style>
