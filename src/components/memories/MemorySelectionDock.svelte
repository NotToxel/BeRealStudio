<script lang="ts">
  import {
    isMemoryVideo,
    selectedCount,
    selectedMemories,
    filteredMemories,
    clearSelection,
    selectAllFiltered,
    isBatchExportModalOpen,
    isBatchZipExport,
    isBatchTimezoneModalOpen,
    openBatchExport,
    openExportModal,
    closeBatchExport,
    openBatchTimezone,
    closeBatchTimezone,
  } from '$lib/memoriesStore';
  import { currentView, startNewRecap, recapPhotos, recapSwapCameras } from '$lib/stores';
  import { getPhotoEdits } from '$lib/photoEdits';
  import BatchExportModal from '$components/memories/BatchExportModal.svelte';
  import BatchTimezoneModal from '$components/memories/BatchTimezoneModal.svelte';

  import CheckCircle2 from 'lucide-svelte/icons/circle-check';
  import X from 'lucide-svelte/icons/circle-x';
  import Download from 'lucide-svelte/icons/download';
  import FileArchive from 'lucide-svelte/icons/file-archive';
  import Globe from 'lucide-svelte/icons/globe';
  import Sparkles from 'lucide-svelte/icons/sparkles';
  import CheckCheck from 'lucide-svelte/icons/check-check';

  $: count = $selectedCount;
  $: totalFiltered = $filteredMemories.length;
  $: isAllSelected = count > 0 && count === totalFiltered;

  function handleExportSelected() {
    if ($selectedMemories.length === 1) {
      openExportModal($selectedMemories[0]);
      return;
    }
    openBatchExport(false);
  }

  function handleExportZip() {
    openBatchExport(true);
  }

  function handleSetTimezone() {
    openBatchTimezone();
  }

  $: selectedPhotos = $selectedMemories.filter(
    (memory) => memory.primaryPath && !isMemoryVideo(memory),
  );

  function handleCreateRecap() {
    if (!selectedPhotos.length) return;
    startNewRecap();
    recapSwapCameras.set(false);
    recapPhotos.set(selectedPhotos.map((memory) => ({
      path: memory.primaryPath!,
      secondaryPath: memory.secondaryPath,
      takenAt: memory.takenAt,
      photoEdits: getPhotoEdits(memory.primaryPath!),
      timezone: memory.timezoneOverride ?? memory.timezone,
      location: memory.location,
    })));
    currentView.set('recapper-config');
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape' && count > 0 && !$isBatchExportModalOpen && !$isBatchTimezoneModalOpen) {
      clearSelection();
    }
  }
</script>

<svelte:window on:keydown={handleKeydown} />

{#if count > 0}
  <aside class="selection-dock" role="region" aria-label="Selection Actions Bar">
    <!-- Left Section: Selection Info & Deselect -->
    <div class="dock-info">
      <div class="selection-badge">
        <CheckCircle2 size={14} class="badge-icon" />
        <span class="badge-count">{count}</span>
        <span class="badge-label">selected</span>
      </div>

      {#if !isAllSelected && totalFiltered > count}
        <button
          type="button"
          class="btn-text-action"
          on:click={() => selectAllFiltered($filteredMemories)}
          title="Select all {totalFiltered} filtered photos (Ctrl+A)"
        >
          <CheckCheck size={12} />
          <span>All ({totalFiltered})</span>
        </button>
      {/if}

      <button
        type="button"
        class="btn-text-action btn-deselect"
        on:click={clearSelection}
        title="Deselect all (Escape)"
      >
        <X size={12} />
        <span>Clear</span>
        <kbd class="key-hint">Esc</kbd>
      </button>
    </div>

    <div class="dock-divider"></div>

    <!-- Right Section: Batch Actions -->
    <div class="dock-actions">
      <!-- Set Timezone Override -->
      <button
        type="button"
        class="btn btn-secondary btn-sm dock-btn"
        on:click={handleSetTimezone}
        title="Set a fallback time zone for photos without a GPS-derived zone"
      >
        <Globe size={13} class="text-amber-400" />
        <span>Timezone</span>
      </button>

      <!-- Export to ZIP -->
      <button
        type="button"
        class="btn btn-secondary btn-sm dock-btn"
        on:click={handleExportZip}
        title="Bundle selected memories into a single ZIP archive"
      >
        <FileArchive size={13} class="text-purple-400" />
        <span>Export ZIP</span>
      </button>

      <!-- Create recap video -->
      <button
        type="button"
        class="btn btn-secondary btn-sm dock-btn"
        on:click={handleCreateRecap}
        disabled={!selectedPhotos.length}
        title={selectedPhotos.length ? 'Create a recap from selected photos' : 'Select at least one photo to create a recap'}
      >
        <Sparkles size={13} class="text-violet-300" />
        <span>Recap video</span>
      </button>

      <!-- Export Selected Photos -->
      <button
        type="button"
        class="btn btn-accent-sky btn-sm dock-btn"
        on:click={handleExportSelected}
        title={count === 1 ? 'Export this BeReal memory' : 'Export selected memories with custom formats and layouts'}
      >
        <Download size={13} />
        <span>Export…</span>
      </button>
    </div>
  </aside>
{/if}

<!-- Modals mounted for Dock triggers -->
{#if $isBatchExportModalOpen}
  <BatchExportModal
    isOpen
    onClose={closeBatchExport}
    defaultAsZip={$isBatchZipExport}
  />
{/if}

<BatchTimezoneModal
  isOpen={$isBatchTimezoneModalOpen}
  onClose={() => closeBatchTimezone()}
/>

<style>
  .selection-dock {
    position: fixed;
    bottom: 22px;
    left: 50%;
    transform: translateX(-50%);
    z-index: 120;
    display: flex;
    align-items: center;
    gap: 10px;
    width: max-content;
    padding: 8px 12px;
    background: rgba(14, 14, 20, 0.94);
    backdrop-filter: blur(24px);
    -webkit-backdrop-filter: blur(24px);
    border: 1px solid rgba(255, 255, 255, 0.16);
    border-radius: var(--radius-lg);
    box-shadow:
      0 16px 42px rgba(0, 0, 0, 0.8),
      0 0 0 1px rgba(255, 255, 255, 0.08),
      0 4px 16px rgba(56, 189, 248, 0.16);
    animation: dockSlideUp 0.2s cubic-bezier(0.16, 1, 0.3, 1);
    max-width: calc(100vw - 32px);
    box-sizing: border-box;
    user-select: none;
  }

  @keyframes dockSlideUp {
    from {
      opacity: 0;
      transform: translate(-50%, 14px) scale(0.97);
    }
    to {
      opacity: 1;
      transform: translate(-50%, 0) scale(1);
    }
  }

  .dock-info {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-shrink: 0;
  }

  .selection-badge {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 3.5px 8px;
    background: rgba(56, 189, 248, 0.14);
    border: 1px solid rgba(56, 189, 248, 0.3);
    border-radius: 9999px;
    color: #38bdf8;
    font-size: var(--type-support);
    font-weight: 600;
  }

  :global(.badge-icon) {
    color: #38bdf8;
  }

  .badge-count {
    font-variant-numeric: tabular-nums;
    font-weight: 700;
    color: #ffffff;
  }

  .badge-label {
    color: #bae6fd;
    font-size: var(--type-support);
  }

  .btn-text-action {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    background: transparent;
    border: none;
    color: var(--text-secondary, #94a3b8);
    font-size: var(--type-caption);
    font-weight: 500;
    padding: 3.5px 7px;
    border-radius: 6px;
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .btn-text-action:hover {
    color: #ffffff;
    background: rgba(255, 255, 255, 0.08);
  }

  .btn-deselect:hover {
    color: #fda4af;
    background: rgba(244, 63, 94, 0.12);
  }

  .key-hint {
    padding: 1px 3.5px;
    background: rgba(255, 255, 255, 0.1);
    border: 1px solid rgba(255, 255, 255, 0.15);
    border-radius: 3px;
    font-size: 9px;
    font-variant-numeric: tabular-nums;
    color: var(--text-muted, #64748b);
  }

  .dock-divider {
    width: 1px;
    height: 20px;
    background: rgba(255, 255, 255, 0.12);
    flex-shrink: 0;
  }

  .dock-actions {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-shrink: 0;
  }

  /* Responsive 2-tier card layout on smaller windows */
  @media (max-width: 900px) {
    .selection-dock {
      flex-direction: column;
      align-items: stretch;
      gap: 8px;
      bottom: 16px;
      width: min(520px, calc(100vw - 28px));
    }

    .dock-divider {
      display: none;
    }

    .dock-info {
      width: 100%;
      justify-content: space-between;
    }

    .dock-actions {
      display: grid;
      grid-template-columns: repeat(4, 1fr);
      gap: 6px;
      width: 100%;
    }

    .dock-btn {
      padding-inline: 8px;
      font-size: var(--type-caption);
    }
  }

  @media (max-width: 520px) {
    .dock-actions {
      grid-template-columns: repeat(2, 1fr);
    }
  }
</style>
