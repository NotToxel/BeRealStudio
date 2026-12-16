<script lang="ts">
  import { DEFAULT_IMAGE_QUALITY } from '$lib/exportDefaults';
  import { exportMedia } from '$lib/downloadMemory';
  import { onDestroy } from 'svelte';
  import { openOrientationEditor } from "$lib/photoEdits";
  import { isMemoryVideo } from "$lib/memoriesStore";
  import RotateCw from "lucide-svelte/icons/rotate-cw";
  import {
    contextMenuState,
    closeContextMenu,
    openFeedAt,
    openExportModal,
    selectedMemoryIds,
    selectedCount,
    toggleMemorySelection,
    clearSelection,
    openBatchExport,
    openBatchTimezone,
    getFormattedExportFilename,
    memoryExportSavePath,
    formatMemoryCaptureTime,
  } from '$lib/memoriesStore';
  import { exportSingleMemory, revealInFolder, isTauri } from '$lib/tauri';
  import { save } from '@tauri-apps/plugin-dialog';
  import FolderOpen from 'lucide-svelte/icons/folder-open';
  import Download from 'lucide-svelte/icons/download';
  import Camera from 'lucide-svelte/icons/camera';
  import User from 'lucide-svelte/icons/circle-user';
  import Film from 'lucide-svelte/icons/film';
  import Sparkles from 'lucide-svelte/icons/sparkles';
  import Copy from 'lucide-svelte/icons/copy';
  import Check from 'lucide-svelte/icons/check';
  import Layers from 'lucide-svelte/icons/layers';
  import Eye from 'lucide-svelte/icons/eye';
  import SlidersHorizontal from 'lucide-svelte/icons/sliders-horizontal';
  import Square from 'lucide-svelte/icons/square';
  import SquareCheck from 'lucide-svelte/icons/square-check';
  import Globe from 'lucide-svelte/icons/globe';
  import X from 'lucide-svelte/icons/circle-x';

  let copyToast: { title: string; text?: string } | null = null;
  let copyToastTimer: ReturnType<typeof setTimeout>;
  let copyAttempt = 0;
  let isExporting = false;
  let viewportWidth = 0;
  let viewportHeight = 0;
  let menuWidth = 0;
  let menuHeight = 0;
  const edgeGap = 8;

  $: menuState = $contextMenuState;
  $: memory = menuState.memory;
  $: isSelected = memory ? $selectedMemoryIds.has(memory.id) : false;
  $: left = Math.max(edgeGap, Math.min(menuState.x, viewportWidth - menuWidth - edgeGap));
  $: top = menuState.y + menuHeight <= viewportHeight - edgeGap
    ? Math.max(edgeGap, menuState.y)
    : Math.max(edgeGap, menuState.y - menuHeight);

  function handleToggleSelection() {
    if (memory) {
      toggleMemorySelection(memory.id);
    }
    closeContextMenu();
  }

  function handleOpenBatchExport() {
    closeContextMenu();
    openBatchExport(false);
  }

  function handleOpenBatchTimezone() {
    closeContextMenu();
    openBatchTimezone();
  }

  function handleClearSelection() {
    closeContextMenu();
    clearSelection();
  }

  async function handleOpenExplorer() {
    closeContextMenu();
    if (memory?.primaryPath) {
      await revealInFolder(memory.primaryPath);
    }
  }

  function handleOpenFeed() {
    closeContextMenu();
    if (memory) {
      openFeedAt(memory);
    }
  }

  function handleOpenExportDialog() {
    closeContextMenu();
    if (memory) {
      openExportModal(memory);
    }
  }

  async function handleExport(exportType: 'combined_pip' | 'combined_sidebyside' | 'primary_only' | 'secondary_only' | 'bts_only' | 'motion_photo' | 'apple_live_photo' | 'apple_live_photo_pvt') {
    const post = memory;
    closeContextMenu();
    if (!post || !post.primaryPath) return;

    try {
      isExporting = true;
      const media = exportMedia(post, post.primaryPath, exportType);
      const isVideo = isMemoryVideo(post) || exportType === 'bts_only';
      const ext = isVideo ? 'mp4' : exportType === 'apple_live_photo_pvt' ? 'pvt' : 'jpg';
      const defaultFilename = getFormattedExportFilename(post, exportType, ext);
      const filters = isVideo
        ? [{ name: 'MP4 Video', extensions: ['mp4'] }]
        : exportType === 'apple_live_photo_pvt'
          ? [{ name: 'Apple Live Photo package', extensions: ['pvt'] }]
          : [{ name: 'JPEG Image', extensions: ['jpg', 'jpeg'] }];

      const savePath = await save({
        defaultPath: await memoryExportSavePath(defaultFilename),
        filters,
      });

      if (!savePath) {
        isExporting = false;
        return;
      }

      await exportSingleMemory({
        memoryIndex: post.index,
        ...media,
        btsPath: post.btsPath,
        outputPath: savePath,
        exportType,
        format: 'Jpeg',
        quality: DEFAULT_IMAGE_QUALITY,
        embedExif: true,
        takenAt: post.takenAt,
        fallbackTimezone: post.timezoneOverride,
        latitude: post.location ? post.location.latitude : undefined,
        longitude: post.location ? post.location.longitude : undefined,
        caption: post.caption,
      });
    } catch (err) {
      console.error('Failed to export post from context menu:', err);
    } finally {
      isExporting = false;
    }
  }

  onDestroy(() => {
    copyAttempt += 1;
    clearTimeout(copyToastTimer);
  });

  async function handleCopy(text: string, label: string) {
    if (!text) return;
    const attempt = ++copyAttempt;
    let toast: NonNullable<typeof copyToast>;
    try {
      await navigator.clipboard.writeText(text);
      toast = { title: `Copied ${label}`, text };
    } catch {
      toast = { title: `Couldn’t copy ${label}` };
    }

    if (attempt !== copyAttempt) return;
    clearTimeout(copyToastTimer);
    copyToast = toast;
    copyToastTimer = setTimeout(() => {
      copyToast = null;
    }, 3500);
  }
</script>

<svelte:window
  bind:innerWidth={viewportWidth}
  bind:innerHeight={viewportHeight}
  on:click={closeContextMenu}
  on:keydown={(e) => e.key === 'Escape' && closeContextMenu()}
/>

{#if menuState.isOpen && memory}
  <!-- Floating Context Menu Overlay -->
  <div
    class="custom-context-menu"
    bind:offsetWidth={menuWidth}
    bind:offsetHeight={menuHeight}
    style:left="{left}px"
    style:top="{Math.min(top, Math.max(edgeGap, viewportHeight - menuHeight - edgeGap))}px"
    style:visibility={menuWidth && menuHeight ? 'visible' : 'hidden'}
    role="menu"
    tabindex="-1"
    on:click|stopPropagation
    on:keydown={(e) => e.key === 'Escape' && closeContextMenu()}
  >
    <!-- Menu Header with Date -->
    <div class="menu-header">
      <span class="menu-header-time">{formatMemoryCaptureTime(memory)}</span>
    </div>

    <div class="menu-divider"></div>

    {#if memory && !isMemoryVideo(memory)}
      <button type="button" class="menu-item" on:click={() => { closeContextMenu(); openOrientationEditor(memory); }}><RotateCw size={16} /><span>Edit…</span></button>
    {/if}
    <!-- Selection Action -->
    <button type="button" class="menu-item" on:click={handleToggleSelection}>
      {#if isSelected}
        <SquareCheck size={16} class="menu-item-icon text-amber-400" />
        <span>Deselect photo</span>
      {:else}
        <Square size={16} class="menu-item-icon text-muted" />
        <span>Select photo</span>
      {/if}
    </button>

    {#if $selectedCount > 1}
      <div class="menu-divider"></div>
      <div class="menu-section-label">BATCH SELECTION ({$selectedCount})</div>
      <button type="button" class="menu-item" on:click={handleOpenBatchExport}>
        <Download size={16} class="menu-item-icon text-amber-400" />
        <span>Export selection ({$selectedCount})…</span>
      </button>
      <button type="button" class="menu-item" on:click={handleOpenBatchTimezone}>
        <Globe size={16} class="menu-item-icon text-sky-400" />
        <span>Set time zone ({$selectedCount})…</span>
      </button>
      <button type="button" class="menu-item" on:click={handleClearSelection}>
        <X size={16} class="menu-item-icon text-rose-400" />
        <span>Clear selection</span>
      </button>
    {/if}

    <div class="menu-divider"></div>

    <!-- Quick View -->
    <button type="button" class="menu-item" on:click={handleOpenFeed}>
      <Eye size={16} class="menu-item-icon text-sky-400" />
      <span>View in feed</span>
    </button>

    <!-- Reveal in File Explorer -->
    <button type="button" class="menu-item" on:click={handleOpenExplorer}>
      <FolderOpen size={16} class="menu-item-icon text-amber-400" />
      <span>Show in folder</span>
    </button>

    <!-- Custom Export Dialog -->
    <button type="button" class="menu-item" on:click={handleOpenExportDialog}>
      <SlidersHorizontal size={16} class="menu-item-icon text-sky-400" />
      <span>Export options…</span>
    </button>

    <div class="menu-divider"></div>

    <!-- Export Group -->
    <div class="menu-section-label">QUICK EXPORT</div>

    <button
      type="button"
      class="menu-item"
      disabled={isExporting || !memory.secondaryPath}
      on:click={() => handleExport('combined_pip')}
    >
      <Layers size={16} class="menu-item-icon text-yellow-400" />
      <span>Save picture in picture</span>
    </button>

    <button
      type="button"
      class="menu-item"
      disabled={isExporting || !memory.secondaryPath}
      on:click={() => handleExport('combined_sidebyside')}
    >
      <Download size={16} class="menu-item-icon text-emerald-400" />
      <span>Save side by side</span>
    </button>

    <button
      type="button"
      class="menu-item"
      disabled={isExporting || !memory.primaryPath}
      on:click={() => handleExport('primary_only')}
    >
      <Camera size={16} class="menu-item-icon text-sky-400" />
      <span>Save main camera only</span>
    </button>

    {#if memory.secondaryPath}
      <button
        type="button"
        class="menu-item"
        disabled={isExporting}
        on:click={() => handleExport('secondary_only')}
      >
        <User size={16} class="menu-item-icon text-violet-400" />
        <span>Save selfie camera only</span>
      </button>
    {/if}

    {#if memory.btsPath}
      <button
        type="button"
        class="menu-item"
        disabled={isExporting}
        on:click={() => handleExport('bts_only')}
      >
        <Film size={16} class="menu-item-icon text-amber-400" />
        <span>Save BTS video (.mp4)</span>
      </button>

      <button
        type="button"
        class="menu-item"
        disabled={isExporting}
        on:click={() => handleExport('motion_photo')}
      >
        <Sparkles size={16} class="menu-item-icon text-emerald-400" />
        <span>Save Motion Photo (Android)</span>
      </button>

      <button
        type="button"
        class="menu-item"
        disabled={isExporting}
        on:click={() => handleExport('apple_live_photo')}
      >
        <Sparkles size={16} class="menu-item-icon text-sky-400" />
        <span>Save Apple Live Photo (iOS)</span>
      </button>
      <button
        type="button"
        class="menu-item"
        disabled={isExporting}
        on:click={() => handleExport('apple_live_photo_pvt')}
      >
        <Sparkles size={16} class="menu-item-icon text-sky-400" />
        <span>Save Apple Live Photo package (.pvt)</span>
      </button>
    {/if}

    <div class="menu-divider"></div>

    <!-- Copy Group -->
    <div class="menu-section-label">COPY INFO</div>

    {#if memory.social?.music?.trim()}
      <button
        type="button"
        class="menu-item"
        on:click={() => handleCopy(memory?.social?.music?.trim() || '', 'song')}
      >
        <Copy size={16} class="menu-item-icon" />
        <span>Copy song</span>
      </button>
    {/if}

    {#if memory.caption}
      <button
        type="button"
        class="menu-item"
        on:click={() => handleCopy(memory?.caption || '', 'caption')}
      >
        <Copy size={16} class="menu-item-icon" />
        <span>Copy caption</span>
      </button>
    {/if}

    <button
      type="button"
      class="menu-item"
      on:click={() => handleCopy(`${memory?.dateFormatted} ${memory?.timeFormatted}`, 'date & time')}
    >
      <Copy size={16} class="menu-item-icon" />
      <span>Copy date and time</span>
    </button>

    {#if memory.location}
      <button
        type="button"
        class="menu-item"
        on:click={() => handleCopy(`${memory?.location?.latitude}, ${memory?.location?.longitude}`, 'GPS coordinates')}
      >
        <Copy size={16} class="menu-item-icon" />
        <span>Copy GPS coordinates</span>
      </button>
    {/if}
  </div>
{/if}

<div class="copy-toast-region" class:align-left={left + menuWidth / 2 > viewportWidth / 2} role="status">
  {#if copyToast}
    <div class="copy-toast">
      <div class="copy-toast-title">
        {#if copyToast.text}
          <Check size={14} class="text-emerald-400" />
        {:else}
          <X size={14} class="text-red-400" />
        {/if}
        {copyToast.title}
      </div>
      {#if copyToast.text}
        <div class="copy-toast-value">{copyToast.text}</div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .copy-toast-region {
    position: fixed;
    right: 16px;
    bottom: 16px;
    z-index: 1001;
    pointer-events: none;
    max-width: min(320px, calc(100vw - 32px));
  }

  .copy-toast-region.align-left {
    right: auto;
    left: 16px;
  }

  .copy-toast {
    padding: 10px 14px;
    background: #14141d;
    border: 1px solid var(--border-medium);
    border-radius: var(--radius-md);
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.55);
    color: #f1f5f9;
    font-size: var(--type-control);
  }

  .copy-toast-title {
    display: flex;
    align-items: center;
    gap: 6px;
    font-weight: 600;
  }

  .copy-toast-value {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 4;
    line-clamp: 4;
    overflow: hidden;
    overflow-wrap: anywhere;
    white-space: pre-wrap;
    margin-top: 4px;
    color: #cbd5e1;
  }

  .custom-context-menu {
    position: fixed;
    box-sizing: border-box;
    width: 256px;
    max-width: calc(100vw - 16px);
    max-height: calc(100vh - 16px);
    overflow: auto;
    overscroll-behavior: contain;
    background: var(--bg-card-subtle);
    backdrop-filter: blur(24px);
    border: 1px solid var(--border-medium);
    border-radius: var(--radius-lg);
    box-shadow: 0 12px 32px #0009;
    padding: 6px;
    z-index: 1000;
    display: flex;
    flex-direction: column;
    gap: 2px;
    animation: menuFadeIn 0.14s cubic-bezier(0.16, 1, 0.3, 1);
  }

  .custom-context-menu > :global(*) {
    flex-shrink: 0;
  }

  @keyframes menuFadeIn {
    from {
      opacity: 0;
      transform: scale(0.95);
    }
    to {
      opacity: 1;
      transform: scale(1);
    }
  }

  .menu-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 6px 8px 4px 8px;
    font-size: var(--type-caption);
    font-weight: 700;
    color: #ffffff;
  }

  .menu-header-time {
    color: var(--text-muted);
    font-size: var(--type-caption);
    font-weight: 600;
  }

  .menu-section-label {
    font-size: var(--type-caption);
    font-weight: 600;
    color: var(--text-muted);
    letter-spacing: 0.08em;
    padding: 4px 8px 2px 8px;
  }

  .menu-divider {
    height: 1px;
    background: rgba(255, 255, 255, 0.07);
    margin: 3px 0;
  }

  .menu-item {
    display: flex;
    align-items: center;
    gap: 9px;
    width: 100%;
    min-height: 30px;
    padding: 6px 8px;
    background: transparent;
    border: none;
    border-radius: var(--radius-sm);
    color: var(--text-secondary);
    font-size: var(--type-support);
    font-weight: 500;
    text-align: left;
    cursor: pointer;
    transition: all 0.12s ease;
  }

  .menu-item :global(svg) { flex: none; opacity: .85; }
  .menu-item :global(.lucide-rotate-cw) { color: var(--status-info); }
  .menu-item :global(.lucide-download) { color: var(--status-success); }
  .menu-item:focus-visible, .menu-item:hover:not(:disabled) {
    background: var(--border-subtle);
    color: #ffffff;
  }

  .menu-item:disabled {
    opacity: 0.35;
    cursor: not-allowed;
  }
</style>
