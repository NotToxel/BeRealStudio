<script lang="ts">
  import { onMount } from 'svelte';
  import {
    selectedMemoryIds,
    selectedMemories,
    clearSelection,
  } from '$lib/memoriesStore';
  import {
    pickFolder,
    saveFilePicker,
    showInFolder,
    listCommonTimezones,
    exportSelectedMemories,
    exportSelectedMemoriesZip,
  } from '$lib/tauri';
  import type { TimezoneOption, BatchExportItem, BatchExportResult, PipCorner } from '$lib/types';
  import X from 'lucide-svelte/icons/circle-x';
  import Download from 'lucide-svelte/icons/download';
  import Folder from 'lucide-svelte/icons/folder';
  import FileArchive from 'lucide-svelte/icons/file-archive';
  import Check from 'lucide-svelte/icons/check';
  import Loader from 'lucide-svelte/icons/loader';
  import Globe from 'lucide-svelte/icons/globe';
  import Sparkles from 'lucide-svelte/icons/sparkles';
  import { currentView, recapperConfig } from '$lib/stores';

  export let isOpen = false;
  export let onClose: () => void;
  export let defaultAsZip = false;

  let outputMode: 'folder' | 'zip' = defaultAsZip ? 'zip' : 'folder';
  let outputFolder = '';
  let outputZipPath = '';
  let exportType: 'combined_pip' | 'combined_sidebyside' | 'primary_only' | 'secondary_only' | 'bts_only' | 'motion_photo' | 'apple_live_photo' = 'combined_pip';
  let pipCorner: PipCorner = 'top-left';
  let format: 'Jpeg' | 'WebP' | 'Png' = 'Jpeg';
  let quality = 95;
  let embedExif = true;
  let fallbackTimezone = 'Europe/London';
  let timezones: TimezoneOption[] = [];

  const cornerLabels: Record<PipCorner, string> = {
    'top-left': 'Top-Left (Default)',
    'top-right': 'Top-Right',
    'bottom-left': 'Bottom-Left',
    'bottom-right': 'Bottom-Right',
  };

  let isExporting = false;
  let exportResult: BatchExportResult | null = null;
  let errorMessage: string | null = null;

  $: count = $selectedMemoryIds.size;
  $: hasMissingGps = $selectedMemories.some((m) => !m.location);

  onMount(async () => {
    try {
      timezones = await listCommonTimezones();
      if (timezones.length > 0) {
        const hasLondon = timezones.find((t) => t.value === 'Europe/London');
        fallbackTimezone = hasLondon ? hasLondon.value : timezones[0].value;
      }
    } catch (e) {
      console.error('Failed to load timezones:', e);
    }
  });

  async function handlePickFolder() {
    const chosen = await pickFolder('Select Destination Directory for BeReal Export');
    if (chosen) outputFolder = chosen;
  }

  async function handlePickZip() {
    const chosen = await saveFilePicker('Save BeReal Export ZIP Archive', 'bereal_memories_export.zip', ['zip']);
    if (chosen) outputZipPath = chosen;
  }

  async function handleStartExport() {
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
    exportResult = null;

    const items: BatchExportItem[] = $selectedMemories.map((m) => ({
      id: m.id,
      primaryPath: m.primaryPath || '',
      secondaryPath: m.secondaryPath,
      btsPath: m.btsPath,
      takenAt: m.takenAt,
      latitude: m.location?.latitude,
      longitude: m.location?.longitude,
      caption: m.caption,
      timezoneOverride: m.timezone,
    }));

    try {
      if (outputMode === 'zip') {
        const res = await exportSelectedMemoriesZip({
          items,
          outputZipPath,
          exportType,
          format,
          quality,
          embedExif,
          fallbackTimezone,
          pipCorner,
        });
        exportResult = res;
      } else {
        const res = await exportSelectedMemories({
          items,
          outputDir: outputFolder,
          exportType,
          format,
          quality,
          embedExif,
          fallbackTimezone,
          pipCorner,
        });
        exportResult = res;
      }
    } catch (e: any) {
      errorMessage = String(e?.message || e);
    } finally {
      isExporting = false;
    }
  }

  function handleOpenOutput() {
    const target = outputMode === 'zip' ? outputZipPath : outputFolder;
    if (target) {
      showInFolder(target);
    }
  }

  function handleCreateRecapFromExport() {
    if (outputFolder) {
      recapperConfig.update((cfg) => ({
        ...cfg,
        inputFolder: outputFolder,
      }));
      currentView.set('recapper-config');
      onClose();
    }
  }
</script>

{#if isOpen}
  <!-- Backdrop -->
  <div class="modal-backdrop" on:click={onClose} role="presentation">
    <div class="modal-card" on:click|stopPropagation on:keydown|stopPropagation role="dialog" aria-modal="true" tabindex="-1">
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
          <h2 class="modal-title">Export Selected Memories</h2>
          <p class="modal-subtitle">
            Exporting {count} selected {count === 1 ? 'BeReal memory' : 'BeReal memories'}
          </p>
        </div>
        <button type="button" class="close-modal-btn" on:click={onClose} title="Close" aria-label="Close dialog">
          <X size={18} />
        </button>
      </div>

      {#if exportResult}
        <!-- Export Complete State -->
        <div class="modal-body complete-body">
          <div class="complete-success-icon">
            <Check size={28} strokeWidth={3} />
          </div>
          <h3 class="complete-title">Export Complete!</h3>
          <p class="complete-stats">
            Successfully exported {exportResult.successCount} of {exportResult.totalRequested} items.
            {#if exportResult.errorCount > 0}
              <span class="text-rose-400">({exportResult.errorCount} failed)</span>
            {/if}
          </p>

          <div class="complete-actions">
            {#if outputMode === 'folder' && outputFolder}
              <button type="button" class="btn-create-recap" on:click={handleCreateRecapFromExport}>
                <Sparkles size={14} class="text-amber-300" />
                <span>Create Recap Video</span>
              </button>
            {/if}
            <button type="button" class="btn-open-folder" on:click={handleOpenOutput}>
              <Folder size={14} />
              <span>Reveal in File Manager</span>
            </button>
            <button type="button" class="btn-done" on:click={onClose}>
              Done
            </button>
          </div>
        </div>
      {:else}
        <!-- Config Body -->
        <div class="modal-body custom-thick-scrollbar">
          <!-- Target Mode Tabs -->
          <div class="config-section">
            <span class="section-label">Export Destination Format</span>
            <div class="target-mode-tabs">
              <button
                type="button"
                class="mode-tab-btn"
                class:is-active={outputMode === 'folder'}
                on:click={() => (outputMode = 'folder')}
              >
                <Folder size={14} />
                <span>Export to Folder</span>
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
              {outputMode === 'zip' ? 'Save ZIP Archive To' : 'Output Folder'}
            </span>
            <div class="path-picker-row">
              <input
                type="text"
                class="path-input font-mono"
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

          <!-- Composition / Export Type -->
          <div class="config-section">
            <span class="section-label">Composition Style</span>
            <div class="types-grid">
              <button
                type="button"
                class="type-btn"
                class:is-active={exportType === 'combined_pip'}
                on:click={() => (exportType = 'combined_pip')}
              >
                <span class="type-name">Picture-in-Picture (PIP)</span>
                <span class="type-desc">Native BeReal overlay frame</span>
              </button>
              <button
                type="button"
                class="type-btn"
                class:is-active={exportType === 'combined_sidebyside'}
                on:click={() => (exportType = 'combined_sidebyside')}
              >
                <span class="type-name">Side-by-Side</span>
                <span class="type-desc">Both cameras side by side</span>
              </button>
              <button
                type="button"
                class="type-btn"
                class:is-active={exportType === 'primary_only'}
                on:click={() => (exportType = 'primary_only')}
              >
                <span class="type-name">Main Camera Only</span>
                <span class="type-desc">Front-facing scene</span>
              </button>
              <button
                type="button"
                class="type-btn"
                class:is-active={exportType === 'secondary_only'}
                on:click={() => (exportType = 'secondary_only')}
              >
                <span class="type-name">Selfie Camera Only</span>
                <span class="type-desc">Secondary camera capture</span>
              </button>
              <button
                type="button"
                class="type-btn"
                class:is-active={exportType === 'apple_live_photo'}
                on:click={() => (exportType = 'apple_live_photo')}
              >
                <span class="type-name">Apple Live Photo</span>
                <span class="type-desc">JPEG + synced QuickTime .mov</span>
              </button>
              <button
                type="button"
                class="type-btn"
                class:is-active={exportType === 'motion_photo'}
                on:click={() => (exportType = 'motion_photo')}
              >
                <span class="type-name">Motion Photo</span>
                <span class="type-desc">Embedded Samsung/Google binary</span>
              </button>
            </div>
          </div>

          <!-- PIP Corner Placement (when PIP is applicable) -->
          {#if exportType === 'combined_pip' || exportType === 'apple_live_photo' || exportType === 'motion_photo'}
            <div class="config-section">
              <div class="section-label-row">
                <span class="section-label">Secondary View Corner</span>
                <span class="section-badge">{cornerLabels[pipCorner]}</span>
              </div>
              <div class="corner-pills-row">
                <button
                  type="button"
                  class="corner-pill-btn"
                  class:is-active={pipCorner === 'top-left'}
                  on:click={() => (pipCorner = 'top-left')}
                >
                  <span class="corner-arrow">↖</span>
                  <span>Top-Left</span>
                </button>
                <button
                  type="button"
                  class="corner-pill-btn"
                  class:is-active={pipCorner === 'top-right'}
                  on:click={() => (pipCorner = 'top-right')}
                >
                  <span class="corner-arrow">↗</span>
                  <span>Top-Right</span>
                </button>
                <button
                  type="button"
                  class="corner-pill-btn"
                  class:is-active={pipCorner === 'bottom-left'}
                  on:click={() => (pipCorner = 'bottom-left')}
                >
                  <span class="corner-arrow">↙</span>
                  <span>Bottom-Left</span>
                </button>
                <button
                  type="button"
                  class="corner-pill-btn"
                  class:is-active={pipCorner === 'bottom-right'}
                  on:click={() => (pipCorner = 'bottom-right')}
                >
                  <span class="corner-arrow">↘</span>
                  <span>Bottom-Right</span>
                </button>
              </div>
            </div>
          {/if}

          <!-- Format & EXIF -->
          <div class="config-row-2col">
            <div class="config-section">
              <span class="section-label">Image Format</span>
              <select class="settings-select" bind:value={format}>
                <option value="Jpeg">JPEG (Full EXIF & IPTC parity)</option>
                <option value="WebP">WebP (Modern compressed)</option>
                <option value="Png">PNG (Lossless)</option>
              </select>
            </div>

            <div class="config-section">
              <span class="section-label">Quality ({quality}%)</span>
              <input type="range" min="80" max="100" class="quality-slider" bind:value={quality} />
            </div>
          </div>

          <!-- Fallback Timezone Selector -->
          <div class="config-section">
            <div class="label-with-hint">
              <span class="section-label">Capture Timezone (for photos lacking GPS)</span>
              {#if hasMissingGps}
                <span class="hint-tag text-amber-400">Missing GPS detected</span>
              {/if}
            </div>
            <div class="tz-select-wrap">
              <Globe size={13} class="tz-icon" />
              <select class="settings-select with-icon" bind:value={fallbackTimezone}>
                {#each timezones as tz}
                  <option value={tz.value}>{tz.label}</option>
                {/each}
              </select>
            </div>
          </div>

          {#if errorMessage}
            <div class="error-banner">
              {errorMessage}
            </div>
          {/if}
        </div>

        <!-- Footer -->
        <div class="modal-footer">
          <button type="button" class="btn-cancel" on:click={onClose} disabled={isExporting}>
            Cancel
          </button>
          <button
            type="button"
            class="btn-start"
            on:click={handleStartExport}
            disabled={isExporting}
          >
            {#if isExporting}
              <Loader size={14} class="animate-spin" />
              <span>Exporting {count} Items...</span>
            {:else}
              <Download size={14} />
              <span>Export {count} {count === 1 ? 'Memory' : 'Memories'}</span>
            {/if}
          </button>
        </div>
      {/if}
    </div>
  </div>
{/if}

<style>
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
    font-size: 12px;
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
    font-size: 11.5px;
    font-weight: 600;
    color: var(--text-secondary);
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }

  .label-with-hint {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .hint-tag {
    font-size: 10.5px;
    font-weight: 600;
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
    font-size: 12px;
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
    font-size: 11.5px;
    outline: none;
  }

  .btn-choose {
    padding: 0 14px;
    background: #1f1f2e;
    border: 1px solid var(--border-medium);
    border-radius: 8px;
    color: #ffffff;
    font-size: 12px;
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
    font-size: 12px;
    font-weight: 600;
    color: #ffffff;
  }

  .type-btn.is-active .type-name {
    color: #ffe600;
  }

  .type-desc {
    font-size: 10.5px;
    color: var(--text-muted);
    margin-top: 2px;
  }

  .section-label-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  .section-badge {
    font-size: 11px;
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
    font-size: 11.5px;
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
    font-size: 12px;
    font-weight: 700;
  }

  .config-row-2col {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }

  .settings-select {
    width: 100%;
    height: 36px;
    padding: 0 10px;
    background: #09090d;
    border: 1px solid var(--border-medium);
    border-radius: 8px;
    color: #ffffff;
    font-size: 12px;
    outline: none;
  }

  .tz-select-wrap {
    position: relative;
    display: flex;
    align-items: center;
  }

  :global(.tz-icon) {
    position: absolute;
    left: 10px;
    color: var(--text-muted);
    pointer-events: none;
  }

  .settings-select.with-icon {
    padding-left: 30px;
  }

  .quality-slider {
    width: 100%;
    height: 36px;
    accent-color: #ffe600;
  }

  .error-banner {
    padding: 10px 14px;
    border-radius: 8px;
    background: rgba(244, 63, 94, 0.15);
    border: 1px solid rgba(244, 63, 94, 0.4);
    color: #fda4af;
    font-size: 12px;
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
    font-size: 12px;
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
    font-size: 12px;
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
    font-size: 13px;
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
    font-size: 12px;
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
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
  }

  .btn-done {
    padding: 8px 20px;
    background: #ffe600;
    border: none;
    border-radius: 8px;
    color: #000000;
    font-size: 12px;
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
