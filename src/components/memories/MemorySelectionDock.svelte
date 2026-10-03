<script lang="ts">
  import {
    selectedMemoryIds,
    selectedCount,
    selectedMemories,
    filteredMemories,
    clearSelection,
    selectAllFiltered,
  } from '$lib/memoriesStore';
  import { currentView, recapperConfig } from '$lib/stores';
  import BatchExportModal from '$components/memories/BatchExportModal.svelte';
  import BatchTimezoneModal from '$components/memories/BatchTimezoneModal.svelte';

  import CheckCircle2 from 'lucide-svelte/icons/circle-check';
  import X from 'lucide-svelte/icons/circle-x';
  import Download from 'lucide-svelte/icons/download';
  import FileArchive from 'lucide-svelte/icons/file-archive';
  import Globe from 'lucide-svelte/icons/globe';
  import Sparkles from 'lucide-svelte/icons/sparkles';
  import CheckCheck from 'lucide-svelte/icons/check-check';

  let isExportModalOpen = false;
  let isZipExport = false;
  let isTimezoneModalOpen = false;

  $: count = $selectedCount;
  $: totalFiltered = $filteredMemories.length;
  $: isAllSelected = count > 0 && count === totalFiltered;

  function handleExportSelected() {
    isZipExport = false;
    isExportModalOpen = true;
  }

  function handleExportZip() {
    isZipExport = true;
    isExportModalOpen = true;
  }

  function handleSetTimezone() {
    isTimezoneModalOpen = true;
  }

  function handleCreateRecap() {
    isZipExport = false;
    isExportModalOpen = true;
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape' && count > 0 && !isExportModalOpen && !isTimezoneModalOpen) {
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
        class="dock-btn btn-secondary"
        on:click={handleSetTimezone}
        title="Assign capture timezone to selected photos lacking GPS or needing correction"
      >
        <Globe size={13} class="text-amber-400" />
        <span>Timezone</span>
      </button>

      <!-- Export to ZIP -->
      <button
        type="button"
        class="dock-btn btn-secondary"
        on:click={handleExportZip}
        title="Bundle selected memories into a single ZIP archive"
      >
        <FileArchive size={13} class="text-purple-400" />
        <span>Export ZIP</span>
      </button>

      <!-- Create Recap Video -->
      <button
        type="button"
        class="dock-btn btn-accent"
        on:click={handleCreateRecap}
        title="Export selected memories and launch Recap Video Studio"
      >
        <Sparkles size={13} class="text-amber-300" />
        <span>Recap Video</span>
      </button>

      <!-- Export Selected Photos -->
      <button
        type="button"
        class="dock-btn btn-primary"
        on:click={handleExportSelected}
        title="Export selected memories to folder with custom format and layout"
      >
        <Download size={13} />
        <span>Export…</span>
      </button>
    </div>
  </aside>
{/if}

<!-- Modals mounted for Dock triggers -->
<BatchExportModal
  bind:isOpen={isExportModalOpen}
  onClose={() => (isExportModalOpen = false)}
  defaultAsZip={isZipExport}
/>

<BatchTimezoneModal
  bind:isOpen={isTimezoneModalOpen}
  onClose={() => (isTimezoneModalOpen = false)}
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
    padding: 6px 8px 6px 12px;
    background: rgba(14, 14, 20, 0.94);
    backdrop-filter: blur(24px);
    -webkit-backdrop-filter: blur(24px);
    border: 1px solid rgba(255, 255, 255, 0.16);
    border-radius: 9999px;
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
    font-size: 12px;
    font-weight: 600;
  }

  :global(.badge-icon) {
    color: #38bdf8;
  }

  .badge-count {
    font-family: var(--font-mono, monospace);
    font-weight: 700;
    color: #ffffff;
  }

  .badge-label {
    color: #bae6fd;
    font-size: 11.5px;
  }

  .btn-text-action {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    background: transparent;
    border: none;
    color: var(--text-secondary, #94a3b8);
    font-size: 11px;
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
    font-family: var(--font-mono, monospace);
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

  .dock-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 6px 12px;
    border-radius: 9999px;
    font-size: 11.5px;
    font-weight: 600;
    cursor: pointer;
    transition: all 0.16s cubic-bezier(0.16, 1, 0.3, 1);
    white-space: nowrap;
    border: 1px solid transparent;
    box-sizing: border-box;
  }

  .btn-secondary {
    background: rgba(255, 255, 255, 0.08);
    color: #f1f5f9;
    border-color: rgba(255, 255, 255, 0.12);
  }

  .btn-secondary:hover {
    background: rgba(255, 255, 255, 0.14);
    border-color: rgba(255, 255, 255, 0.22);
    transform: translateY(-1px);
    box-shadow: 0 4px 12px rgba(0, 0, 0, 0.3);
  }

  .btn-accent {
    background: linear-gradient(135deg, rgba(245, 158, 11, 0.2), rgba(217, 119, 6, 0.3));
    color: #fde68a;
    border-color: rgba(245, 158, 11, 0.4);
  }

  .btn-accent:hover {
    background: linear-gradient(135deg, rgba(245, 158, 11, 0.3), rgba(217, 119, 6, 0.45));
    border-color: rgba(245, 158, 11, 0.6);
    color: #ffffff;
    transform: translateY(-1px);
    box-shadow: 0 4px 14px rgba(245, 158, 11, 0.25);
  }

  .btn-primary {
    background: linear-gradient(135deg, #0284c7, #0ea5e9);
    color: #ffffff;
    border-color: rgba(56, 189, 248, 0.45);
    box-shadow: 0 2px 8px rgba(14, 165, 233, 0.35);
  }

  .btn-primary:hover {
    background: linear-gradient(135deg, #0369a1, #0284c7);
    border-color: rgba(56, 189, 248, 0.7);
    transform: translateY(-1px);
    box-shadow: 0 4px 16px rgba(14, 165, 233, 0.5);
  }

  /* Responsive 2-tier card layout on smaller windows */
  @media (max-width: 900px) {
    .selection-dock {
      flex-direction: column;
      align-items: stretch;
      border-radius: 16px;
      padding: 8px 12px;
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
      justify-content: center;
      padding: 6px 8px;
      font-size: 11px;
      border-radius: 8px;
    }
  }

  @media (max-width: 520px) {
    .dock-actions {
      grid-template-columns: repeat(2, 1fr);
    }
  }
</style>
