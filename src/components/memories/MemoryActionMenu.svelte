<script lang="ts">
  import { viewerLayout } from '$lib/viewerLayout';
  import NavigationState from '$components/NavigationState.svelte';
  import { openOrientationEditor } from "$lib/photoEdits";
  import RotateCw from "lucide-svelte/icons/rotate-cw";
  import { notifyMemory } from '$lib/memoryNotice';
  import type { ExplorerMemory } from '$lib/types';
  import { directSavePreferences, globalPerspective, memoryHeaderSettings, isMemoryVideo, isFirstBeRealOfDay, openExportModal, getFormattedExportFilename, formatMemoryCaptureTime } from '$lib/memoriesStore';
  import { revealInFolder } from '$lib/tauri';
  import MoreHorizontal from 'lucide-svelte/icons/ellipsis';
  import FolderOpen from 'lucide-svelte/icons/folder-open';
  import Download from 'lucide-svelte/icons/download';
  import Camera from 'lucide-svelte/icons/camera';
  import User from 'lucide-svelte/icons/circle-user';
  import Film from 'lucide-svelte/icons/film';
  import Sparkles from 'lucide-svelte/icons/sparkles';
  import Copy from 'lucide-svelte/icons/copy';
  import ChevronRight from 'lucide-svelte/icons/chevron-right';
  import SlidersHorizontal from 'lucide-svelte/icons/sliders-horizontal';
  import Clock from 'lucide-svelte/icons/clock';
  import Share2 from 'lucide-svelte/icons/share-2';
  import MapPin from 'lucide-svelte/icons/map-pin';
  import FileText from 'lucide-svelte/icons/file-text';
  import Music from 'lucide-svelte/icons/music';

  import { canShareImage, imageFile, performWriteToClipboard, saveMemory, timestamps } from '$lib/memoryMenuActions';
  import type { ExportSinglePostOptions } from '$lib/types';
  import { type Snippet } from 'svelte';

  export let memory: ExplorerMemory;
  export let children: Snippet | undefined = undefined;
  export let context: { close: () => void } | undefined = undefined;

  const { forExport } = viewerLayout();
  let isOpen = false;
  let isExporting = false;

  let trigger: HTMLButtonElement;

  function positionMenu(node: HTMLElement) {
    // The top layer escapes the feed's scrolling cards and the native detail dialog.
    node.showPopover();
    function place() {
      const rect = trigger.getBoundingClientRect();
      const below = innerHeight - rect.bottom - 14;
      const above = rect.top - 14;
      const flip = below < 440 && above > below;
      node.style.maxHeight = Math.max(0, flip ? above : below) + 'px';
      node.style.left = Math.max(8, Math.min(innerWidth - 8, rect.right) - node.offsetWidth) + 'px';
      node.style.top = flip ? 'auto' : rect.bottom + 6 + 'px';
      node.style.bottom = flip ? innerHeight - rect.top + 6 + 'px' : 'auto';
    }
    function outside(event: Event) {
      const target = event.target as Node;
      if (!node.contains(target) && !trigger.contains(target)) closeMenu();
    }
    place();
    node.focus({ preventScroll: true });
    window.addEventListener('resize', place);
    window.addEventListener('scroll', outside, true);
    window.addEventListener('pointerdown', outside, true);
    window.addEventListener('focusin', outside);
    return { destroy() {
      window.removeEventListener('resize', place);
      window.removeEventListener('scroll', outside, true);
      window.removeEventListener('pointerdown', outside, true);
      window.removeEventListener('focusin', outside);
      if (node.contains(document.activeElement)) trigger?.focus({ preventScroll: true });
    } };
  }

  function toggleMenu(e: MouseEvent) {
    e.stopPropagation();
    isOpen = !isOpen;
  }

  function closeMenu() {
    context?.close();
    isOpen = false;
  }

  function handleOpenExportDialog() {
    closeMenu();
    const layout = forExport(memory.primaryPath);
    openExportModal(memory, layout.corner, layout.swapped);
  }

  async function handleReveal(filePath?: string) {
    closeMenu();
    if (filePath) {
      await revealInFolder(filePath);
    }
  }

  export function copyShortcut(event: KeyboardEvent) {
    if (event.defaultPrevented || event.altKey || event.shiftKey || event.isComposing ||
        !(event.ctrlKey || event.metaKey) || event.key.toLowerCase() !== 'c' ||
        !memory.primaryPath || isMemoryVideo(memory) || window.getSelection()?.toString()) return;
    event.preventDefault();
    void sendImage('copy');
  }

  async function sendImage(action: 'copy' | 'share') {
    closeMenu();
    if (!memory.primaryPath || isExporting) return;
    isExporting = true;
    try {
      if (action === 'share') {
        const file = await imageFile(memory, memory.primaryPath, forExport(memory.primaryPath));
        await navigator.share({ files: [file] });
      } else {
        // Start the clipboard write during the click, while user activation is live.
        await navigator.clipboard.write([new ClipboardItem({
          'image/png': imageFile(memory, memory.primaryPath, forExport(memory.primaryPath)),
        })]);
        notifyMemory({ kind: 'success', title: 'Copied image' });
      }
    } catch (err) {
      if (!(err instanceof DOMException && err.name === 'AbortError')) {
        notifyMemory({ kind: 'error', title: action === 'copy' ? 'Couldn’t copy image' : 'Couldn’t share image' });
        console.error(err);
      }
    } finally {
      isExporting = false;
    }
  }

  async function handleExport(exportType: ExportSinglePostOptions['exportType']) {
    if (isExporting) return;
    closeMenu();
    isExporting = true;
    try {
      await saveMemory(memory, exportType, forExport(memory.primaryPath));
    } catch (err) {
      notifyMemory({ kind: 'error', title: 'Couldn’t save BeReal', text: String(err) });
      console.error(err);
    } finally {
      isExporting = false;
    }
  }

  async function copyToClipboard(text: string, label: string) {
    closeMenu();
    if (!text) return;
    const success = await performWriteToClipboard(text);
    notifyMemory(success
      ? { kind: 'success', title: `Copied ${label}`, text }
      : { kind: 'error', title: `Couldn’t copy ${label}` });
  }
</script>

{#snippet actions()}
  {@const captureTime = formatMemoryCaptureTime(memory)}
  {@const song = memory.social?.music?.trim()}
  {@const stamp = timestamps(memory, $memoryHeaderSettings.showWeekdays)}
  {@const main = memory.social?.isMain ?? isFirstBeRealOfDay(memory)}
  <div class="capture">
    <div><strong>{stamp.day}</strong>
      <span class="state" class:late={main && memory.isLate} class:extra={!main} title={main ? memory.lateExact : undefined}>
        {!main ? 'Bonus' : memory.isLate ? memory.lateDuration || 'Late' : 'On time'}
      </span>
    </div>
    <div>Captured <time datetime={memory.takenAt}>{stamp.time}</time></div>
    {#if stamp.posted}<div>Posted <time datetime={memory.social?.postedAt}>{stamp.posted}</time></div>{/if}
    <div class="zone"><span>{stamp.zone}</span><span>{stamp.offset}</span></div>
  </div>
  <div class="menu-divider"></div>
  {@render children?.()}
  <div class="menu-section">
    {#if memory.primaryPath}
      <button type="button" class="menu-item" disabled={isExporting}
        on:click={() => handleExport(memory.secondaryPath ? 'combined_pip' : 'primary_only')}>
        <Download size={16} />
        <span>Save BeReal</span>
      </button>
      <button type="button" class="menu-item" on:click={handleOpenExportDialog}>
        <SlidersHorizontal size={16} />
        <span>Export…</span>
      </button>
      {#if !isMemoryVideo(memory)}
        <button type="button" class="menu-item" aria-keyshortcuts="Control+c Meta+c" disabled={isExporting} on:click={() => sendImage('copy')}>
          <Copy size={16} />
          <span>Copy image</span>
        </button>
        {#if canShareImage}
          <button type="button" class="menu-item" disabled={isExporting} on:click={() => sendImage('share')}>
            <Share2 size={16} />
            <span>Share…</span>
          </button>
        {/if}
      {/if}
    {/if}

    {#if memory.primaryPath && !isMemoryVideo(memory)}
      <button type="button" class="menu-item" on:click={() => { closeMenu(); openOrientationEditor(memory); }}>
        <RotateCw size={16} /><span>Edit…</span>
      </button>
    {/if}
  </div>
  {#if memory.primaryPath && (memory.secondaryPath || memory.btsPath)}
    <details class="quick-save">
      <summary class="menu-item"><ChevronRight size={16} />Quick save</summary>
      {#if !isMemoryVideo(memory)}
        <div class="direct-info">
          JPEG {$directSavePreferences.quality}% · EXIF {$directSavePreferences.embedExif ? 'on' : 'off'} · GPS {$directSavePreferences.embedExif && $directSavePreferences.embedGps && memory.location ? 'on' : 'off'}
        </div>
      {/if}
      {#if memory.secondaryPath}
        <button type="button" class="menu-item" disabled={isExporting} on:click={() => handleExport('combined_sidebyside')}>
          <SlidersHorizontal size={14} />
          <span>Save side by side</span>
        </button>
        <button type="button" class="menu-item" on:click={() => handleExport('primary_only')}>
          <Camera size={14} />
          <span>Save main camera</span>
        </button>

        <button type="button" class="menu-item" on:click={() => handleExport('secondary_only')}>
          <User size={14} />
          <span>Save selfie camera</span>
        </button>
      {/if}

      {#if memory.btsPath}
        <button type="button" class="menu-item" on:click={() => handleExport('bts_only')}>
          <Film size={14} />
          <span>Save BTS video (.mp4)</span>
        </button>
        <button type="button" class="menu-item" on:click={() => handleExport('motion_photo')}>
          <Sparkles size={14} />
          <span>Save Motion Photo (Android)</span>
        </button>
        <button type="button" class="menu-item" on:click={() => handleExport('apple_live_photo')}>
          <Sparkles size={14} />
          <span>Save Apple Live Photo (iOS)</span>
        </button>
        <button type="button" class="menu-item" on:click={() => handleExport('apple_live_photo_pvt')}>
          <Sparkles size={14} />
          <span>Save Apple Live Photo package (.pvt)</span>
        </button>
      {/if}
    </details>
  {/if}

  <div class="menu-divider"></div>
  {#if memory.primaryPath || memory.secondaryPath || memory.btsPath}
    <div class="inline-reveal-row">
      <span class="inline-reveal-label">
        <FolderOpen size={13} />
        <span>Reveal in folder</span>
      </span>
      <div class="inline-reveal-buttons">
        {#if memory.primaryPath}
          <button
            type="button"
            class="inline-pill-btn"
            on:click={() => handleReveal(memory.primaryPath)}
            title="Reveal Main Camera photo in file explorer"
          >
            <Camera size={11} />
            <span>Main</span>
          </button>
        {/if}

        {#if memory.secondaryPath}
          <button
            type="button"
            class="inline-pill-btn"
            on:click={() => handleReveal(memory.secondaryPath)}
            title="Reveal Selfie Camera photo in file explorer"
          >
            <User size={11} />
            <span>Selfie</span>
          </button>
        {/if}

        {#if memory.btsPath}
          <button
            type="button"
            class="inline-pill-btn"
            on:click={() => handleReveal(memory.btsPath)}
            title="Reveal BTS Video in file explorer"
          >
            <Film size={11} />
            <span>BTS</span>
          </button>
        {/if}
      </div>
    </div>
  {/if}

  <!-- Copy metadata -->
  <div class="menu-section">
    <span class="menu-header">Copy</span>

    <div class="copy-compact-grid">
      <button
        type="button"
        class="copy-grid-btn"
        on:click={() => copyToClipboard(captureTime, 'Date & Time')}
        title="Copy capture date, time and time zone"
      >
        <Clock size={12} />
        <span>Date</span>
      </button>

      {#if memory.primaryPath}
        <button
          type="button"
          class="copy-grid-btn"
          on:click={() => copyToClipboard(memory.primaryPath || '', 'File Path')}
          title="Copy absolute file path"
        >
          <FolderOpen size={12} />
          <span>Path</span>
        </button>
      {/if}

      {#if memory.locationName || memory.location}
        <button
          type="button"
          class="copy-grid-btn"
          on:click={() =>
            copyToClipboard(
              memory.locationName || `${memory.location?.latitude.toFixed(6)}, ${memory.location?.longitude.toFixed(6)}`,
              'Location'
            )}
          title="Copy location / GPS coordinates"
        >
          <MapPin size={12} />
          <span>Location</span>
        </button>
      {/if}

      {#if song}
        <button
          type="button"
          class="copy-grid-btn"
          on:click={() => copyToClipboard(song, 'Song')}
          title={`Copy song: ${song}`}
        >
          <Music size={12} />
          <span>Song</span>
        </button>
      {/if}

      {#if memory.caption}
        <button
          type="button"
          class="copy-grid-btn"
          on:click={() => copyToClipboard(memory.caption || '', 'Caption')}
          title="Copy caption text"
        >
          <FileText size={12} />
          <span>Caption</span>
        </button>
      {/if}

      <button
        type="button"
        class="copy-grid-btn"
        on:click={() => copyToClipboard(getFormattedExportFilename(memory, 'combined_pip', isMemoryVideo(memory) ? 'mp4' : 'jpg', !isMemoryVideo(memory) && (forExport(memory.primaryPath).swapped ?? $globalPerspective === 'secondary')), 'Filename')}
        title="Copy standard output filename"
      >
        <FileText size={12} />
        <span>Filename</span>
      </button>
    </div>
  </div>
{/snippet}

{#if context}
  {@render actions()}
{:else}
  <NavigationState record={false} name="memory-menu:{memory.id}" bind:value={isOpen} initial={false} layer={true} />

  <div class="action-menu-wrap">
    <button
      type="button"
      bind:this={trigger}
      aria-haspopup="dialog"
      aria-expanded={isOpen}
      class="menu-trigger-btn"
      class:active={isOpen}
      on:click={toggleMenu}
      title="Memory options"
      aria-label="Memory options"
    >
      <MoreHorizontal size={18} />
    </button>

    {#if isOpen}
      <div class="menu-popover" popover="manual" use:positionMenu role="dialog" aria-label="Memory actions" tabindex="-1"
        on:click|stopPropagation on:keydown|stopPropagation={(e) => {
          copyShortcut(e);
          if (e.key === 'Escape') { e.preventDefault(); closeMenu(); trigger.focus({ preventScroll: true }); }
        }}>
        {@render actions()}
      </div>
    {/if}
  </div>
{/if}

<style>
  .direct-info { padding: 4px 12px 6px; font-size: 12px; color: var(--text-secondary); }
  .action-menu-wrap {
    position: relative;
    display: inline-block;
  }

  .menu-trigger-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    border-radius: 50%;
    background: transparent;
    border: none;
    color: var(--text-secondary);
    cursor: pointer;
    transition: all var(--transition-fast);
  }

  .menu-trigger-btn:hover,
  .menu-trigger-btn.active {
    background: var(--border-subtle);
    color: #ffffff;
  }

  .menu-popover {
    position: fixed;
    inset: auto;
    margin: 0;
    width: min(278px, calc(100vw - 16px));
    overflow-y: auto;
    overscroll-behavior: contain;
    background: var(--bg-card-subtle);
    color: var(--text-main);
    font-family: var(--font-ui);
    border: 1px solid var(--border-medium);
    border-radius: var(--radius-lg);
    box-shadow: 0 12px 32px #0009;
    padding: 6px;
    outline: none;
  }
  .capture { padding: 5px 8px; font-size: var(--type-support); color: var(--text-secondary); font-variant-numeric: tabular-nums; }
  .capture div { display: flex; align-items: center; justify-content: space-between; gap: 8px; line-height: 1.65; }
  .capture strong { min-width: 0; overflow-wrap: anywhere; font-size: 14px; margin-bottom: 2px; }
  .capture strong, .capture time { color: var(--text-main); font-weight: 600; }
  .capture .zone { font-size: var(--type-caption); color: var(--text-muted); overflow-wrap: anywhere; }
  .zone span:last-child { white-space: nowrap; }
  .state { flex: none; white-space: nowrap; color: var(--status-success); font-size: var(--type-caption); font-weight: 600; padding: 1px 7px; border-radius: var(--radius-full); background: color-mix(in srgb, currentColor 11%, transparent); }
  .late { color: var(--status-warning); }
  .extra { color: var(--status-info); }
  .menu-divider { border-top: 1px solid var(--border-subtle); margin: 4px; }

  .menu-header, .inline-reveal-label {
    display: flex;
    gap: 6px;
    align-items: center;
    padding: 4px 6px;
    font-size: var(--type-caption);
    font-weight: 600;
    color: var(--text-secondary);
  }
  .menu-item, .inline-pill-btn, .copy-grid-btn {
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 6px 8px;
    font-size: var(--type-support);
    font-weight: 500;
    min-height: 30px;
    border-radius: var(--radius-sm);
    text-align: left;
    cursor: pointer;
  }
  .menu-item { width: 100%; }
  .menu-item :global(svg) { color: var(--text-secondary); flex: none; }
  .menu-item:first-child :global(.lucide-download) { color: var(--status-success); }
  .quick-save[open] summary :global(svg) { transform: rotate(90deg); }
  .quick-save[open] summary { color: var(--status-info); }
  .quick-save button { padding-left: 22px; }
  summary::-webkit-details-marker { display: none; }
  .copy-compact-grid, .inline-reveal-buttons {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 4px;
    padding: 2px;
  }
  .inline-reveal-buttons { grid-template-columns: repeat(auto-fit, minmax(70px, 1fr)); }
  .inline-pill-btn, .copy-grid-btn {
    justify-content: center;
    gap: 4px;
    padding: 4px 2px;
    min-height: 27px;
    font-size: var(--type-caption);
    background: var(--bg-card-hover);
    border: 1px solid var(--border-medium);
  }
  :is(.menu-item, .inline-pill-btn, .copy-grid-btn):hover { background: var(--border-subtle); }
  :is(.menu-item, .inline-pill-btn, .copy-grid-btn):focus-visible, .menu-trigger-btn:focus-visible {
    outline: 2px solid var(--status-info);
    outline-offset: -2px;
  }
  .menu-item:disabled { opacity: .5; cursor: wait; }
</style>
