<script lang="ts">
  import { DEFAULT_IMAGE_QUALITY } from '$lib/exportDefaults';
  import { viewerLayout } from '$lib/viewerLayout';
  import { getSystemTimezone } from '$lib/timezones';
  import NavigationState from '$components/NavigationState.svelte';
  import { exportMedia } from '$lib/downloadMemory';
  import { openOrientationEditor } from "$lib/photoEdits";
  import RotateCw from "lucide-svelte/icons/rotate-cw";
  import { fade } from 'svelte/transition';
  import type { ExplorerMemory } from '$lib/types';
  import { isMemoryVideo, isFirstBeRealOfDay, openExportModal, getFormattedExportFilename, formatMemoryCaptureTime, memoryExportSavePath } from '$lib/memoriesStore';
  import { exportSingleMemory, revealInFolder, renderPhotoPreview } from '$lib/tauri';
  import { save } from '@tauri-apps/plugin-dialog';
  import MoreHorizontal from 'lucide-svelte/icons/ellipsis';
  import FolderOpen from 'lucide-svelte/icons/folder-open';
  import Download from 'lucide-svelte/icons/download';
  import Camera from 'lucide-svelte/icons/camera';
  import User from 'lucide-svelte/icons/circle-user';
  import Film from 'lucide-svelte/icons/film';
  import Sparkles from 'lucide-svelte/icons/sparkles';
  import Copy from 'lucide-svelte/icons/copy';
  import Check from 'lucide-svelte/icons/check';
  import ChevronRight from 'lucide-svelte/icons/chevron-right';
  import SlidersHorizontal from 'lucide-svelte/icons/sliders-horizontal';
  import Clock from 'lucide-svelte/icons/clock';
  import Share2 from 'lucide-svelte/icons/share-2';
  import MapPin from 'lucide-svelte/icons/map-pin';
  import FileText from 'lucide-svelte/icons/file-text';
  import Music from 'lucide-svelte/icons/music';

  export let memory: ExplorerMemory;

  const { forExport } = viewerLayout();
  let isOpen = false;
  let isExporting = false;
  let copiedInfo: { label: string; text: string } | null = null;

  let trigger: HTMLButtonElement;

  function timestamps(post: ExplorerMemory) {
    const zone = post.timezoneOverride || post.timezone || getSystemTimezone();
    const taken = new Date(post.takenAt);
    const posted = new Date(post.social?.postedAt || '');
    try {
      const date = new Intl.DateTimeFormat(undefined, { timeZone: zone, dateStyle: 'medium' });
      const clock = new Intl.DateTimeFormat(undefined, { timeZone: zone, timeStyle: 'medium', hourCycle: 'h23' });
      const offset = new Intl.DateTimeFormat(undefined, { timeZone: zone, timeZoneName: 'longOffset' })
        .formatToParts(taken).find(part => part.type === 'timeZoneName')?.value;
      const day = date.format(taken);
      return {
        zone, offset, day, time: clock.format(taken),
        posted: Number.isFinite(+posted) && +posted !== +taken
          ? (date.format(posted) === day ? '' : date.format(posted) + ' · ') + clock.format(posted) : '',
      };
    } catch {
      return { zone, offset: '', day: post.dateFormatted, time: post.timeFormatted, posted: '' };
    }
  }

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

  const canShareImage = typeof navigator !== 'undefined' && !!navigator.share &&
    navigator.canShare?.({ files: [new File(['x'], 'BeReal.png', { type: 'image/png' })] });

  async function imageFile(mem: ExplorerMemory, path: string) {
    const kind = mem.secondaryPath ? 'combined_pip' : 'primary_only';
    const media = exportMedia(mem, path, kind, forExport(path));
    const { dataUrl } = await renderPhotoPreview(media.primaryPath, media.secondaryPath,
      kind, media.photoEdits, media.pipCorner, true);
    const bytes = Uint8Array.from(atob(dataUrl.split(',')[1]), c => c.charCodeAt(0));
    return new File([bytes], 'BeReal.png', { type: 'image/png' });
  }

  async function sendImage(action: 'copy' | 'share') {
    closeMenu();
    if (!memory.primaryPath || isExporting) return;
    isExporting = true;
    try {
      if (action === 'share') {
        const file = await imageFile(memory, memory.primaryPath);
        await navigator.share({ files: [file] });
      } else {
        // Start the clipboard write during the click, while user activation is live.
        await navigator.clipboard.write([new ClipboardItem({
          'image/png': imageFile(memory, memory.primaryPath),
        })]);
        showFeedback('Copied image');
      }
    } catch (err) {
      if (!(err instanceof DOMException && err.name === 'AbortError')) {
        showFeedback(action === 'copy' ? 'Couldn’t copy image' : 'Couldn’t share image');
        console.error(err);
      }
    } finally {
      isExporting = false;
    }
  }

  async function handleExport(exportType: 'combined_pip' | 'combined_sidebyside' | 'primary_only' | 'secondary_only' | 'bts_only' | 'motion_photo' | 'apple_live_photo' | 'apple_live_photo_pvt') {
    closeMenu();
    if (!memory.primaryPath) return;

    try {
      isExporting = true;
      const media = exportMedia(memory, memory.primaryPath, exportType, forExport(memory.primaryPath));
      const isVideo = isMemoryVideo(memory) || exportType === 'bts_only';
      const ext = isVideo ? 'mp4' : exportType === 'apple_live_photo_pvt' ? 'pvt' : 'jpg';
      const defaultFilename = getFormattedExportFilename(memory, exportType, ext);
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
        memoryIndex: memory.index,
        ...media,
        btsPath: memory.btsPath,
        outputPath: savePath,
        exportType,
        format: 'Jpeg',
        quality: DEFAULT_IMAGE_QUALITY,
        embedExif: true,
        takenAt: memory.takenAt,
        fallbackTimezone: memory.timezoneOverride,
        latitude: memory.location?.latitude,
        longitude: memory.location?.longitude,
        caption: memory.caption,
      });

      isExporting = false;
    } catch (err) {
      console.error('Failed to export single memory:', err);
      isExporting = false;
    }
  }

  async function performWriteToClipboard(text: string): Promise<boolean> {
    try {
      if (navigator.clipboard && window.isSecureContext) {
        await navigator.clipboard.writeText(text);
        return true;
      }
    } catch (e) {
      console.warn('Standard clipboard write failed, trying fallback:', e);
    }

    try {
      const textarea = document.createElement('textarea');
      textarea.value = text;
      textarea.style.position = 'fixed';
      textarea.style.left = '-999999px';
      textarea.style.top = '-999999px';
      document.body.appendChild(textarea);
      textarea.focus();
      textarea.select();
      const success = document.execCommand('copy');
      document.body.removeChild(textarea);
      return success;
    } catch (err) {
      console.error('Fallback clipboard copy failed:', err);
      return false;
    }
  }

  async function copyToClipboard(text: string, label: string) {
    closeMenu();
    if (!text) return;
    const success = await performWriteToClipboard(text);
    if (success) showFeedback(`Copied ${label}`, text);
  }

  let feedbackTimer: ReturnType<typeof setTimeout>;
  function showFeedback(label: string, text = '') {
    clearTimeout(feedbackTimer);
    copiedInfo = { label, text };
    feedbackTimer = setTimeout(() => copiedInfo = null, 2500);
  }
</script>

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
    {@const captureTime = formatMemoryCaptureTime(memory)}
    {@const song = memory.social?.music?.trim()}
    {@const stamp = timestamps(memory)}
    {@const main = memory.social?.isMain ?? isFirstBeRealOfDay(memory)}
    <div class="menu-popover" popover="manual" use:positionMenu role="dialog" aria-label="Memory actions" tabindex="-1"
      on:click|stopPropagation on:keydown|stopPropagation={(e) => {
        if (e.key === 'Escape') { e.preventDefault(); closeMenu(); trigger.focus({ preventScroll: true }); }
      }}>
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
            <button type="button" class="menu-item" disabled={isExporting} on:click={() => sendImage('copy')}>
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
          {#if memory.secondaryPath}
            <button type="button" class="menu-item" on:click={() => handleExport('combined_sidebyside')}>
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
            on:click={() => copyToClipboard(getFormattedExportFilename(memory, 'combined_pip', isMemoryVideo(memory) ? 'mp4' : 'jpg'), 'Filename')}
            title="Copy standard output filename"
          >
            <FileText size={12} />
            <span>Filename</span>
          </button>
        </div>
      </div>
    </div>
  {/if}

  <!-- Live Toast Indicator with Copy Preview -->
  {#if copiedInfo}
    <div class="toast-preview-card" transition:fade={{ duration: 150 }}>
      <div class="toast-preview-header">
        {#if copiedInfo.text}<Check size={13} />{/if}
        <span class="toast-preview-title">{copiedInfo.label}</span>
      </div>
      {#if copiedInfo.text}
      <div class="toast-preview-snippet" title={copiedInfo.text}>
        <code>{copiedInfo.text.length > 36 ? copiedInfo.text.slice(0, 36) + '...' : copiedInfo.text}</code>
      </div>
      {/if}
    </div>
  {/if}
</div>

<style>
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
  .capture strong { font-size: 14px; margin-bottom: 2px; }
  .capture strong, .capture time { color: var(--text-main); font-weight: 600; }
  .capture .zone { font-size: var(--type-caption); color: var(--text-muted); overflow-wrap: anywhere; }
  .zone span:last-child { white-space: nowrap; }
  .state { color: var(--status-success); font-size: var(--type-caption); font-weight: 600; padding: 1px 7px; border-radius: var(--radius-full); background: color-mix(in srgb, currentColor 11%, transparent); }
  .late { color: var(--status-warning); }
  .extra { color: var(--status-info); }
  .menu-divider { border-top: 1px solid var(--border-subtle); margin: 4px; }

  @keyframes popoverIn {
    from {
      opacity: 0;
      transform: translateY(-4px) scale(0.97);
    }
    to {
      opacity: 1;
      transform: translateY(0) scale(1);
    }
  }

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
  .menu-popover :is(button, summary):hover { background: var(--border-subtle); }
  .menu-popover :is(button, summary):focus-visible, .menu-trigger-btn:focus-visible {
    outline: 2px solid var(--status-info);
    outline-offset: -2px;
  }
  .menu-item:disabled { opacity: .5; cursor: wait; }

  .toast-preview-card {
    position: absolute;
    top: calc(100% + 8px);
    right: 0;
    z-index: 250;
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 8px 12px;
    background: rgba(12, 12, 18, 0.96);
    backdrop-filter: blur(16px);
    border: 1px solid rgba(16, 185, 129, 0.5);
    border-radius: var(--radius-md);
    box-shadow: 0 12px 32px rgba(0, 0, 0, 0.85);
    white-space: nowrap;
    min-width: 170px;
    max-width: 280px;
    animation: popoverIn 0.15s cubic-bezier(0.16, 1, 0.3, 1);
  }

  .toast-preview-header {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: var(--type-support);
    font-weight: 700;
    color: #34d399;
  }

  .toast-preview-snippet {
    font-size: var(--type-caption);
    font-variant-numeric: tabular-nums;
    color: #cbd5e1;
    background: rgba(0, 0, 0, 0.45);
    padding: 3px 6px;
    border-radius: 4px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
