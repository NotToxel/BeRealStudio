<script lang="ts">
  import NavigationState from '$components/NavigationState.svelte';
  import { onMount } from 'svelte';
  import {
    explorerData,
    isLoadingMemories,
    memoriesLoadProgress,
    memoriesLoadError,
    activeExplorerView,
    mapFocusMemory,
    activeFeedMemory,
    loadMemories,
  } from '$lib/memoriesStore';
  import { lastScannedArchivePath, currentArchive, toolkitConfig, currentView, activeFeature } from '$lib/stores';
  import { pickFile, pickFolder } from '$lib/tauri';
  import MemoriesGrid from '$components/memories/MemoriesGrid.svelte';
  import CalendarGrid from '$components/memories/CalendarGrid.svelte';
  import MemoryFilterBar from '$components/memories/MemoryFilterBar.svelte';
  import PerspectiveSwitcher from '$components/memories/PerspectiveSwitcher.svelte';
  import FilePicker from '$components/FilePicker.svelte';

  import Images from 'lucide-svelte/icons/images';
  import Calendar from 'lucide-svelte/icons/calendar';
  import Map from 'lucide-svelte/icons/map';
  import FolderOpen from 'lucide-svelte/icons/folder-open';
  import AlertTriangle from 'lucide-svelte/icons/triangle-alert';
  import RefreshCw from 'lucide-svelte/icons/refresh-cw';
  import Sparkles from 'lucide-svelte/icons/sparkles';
  import Loader2 from 'lucide-svelte/icons/loader-circle';
  import ArrowRight from 'lucide-svelte/icons/arrow-right';
  import FileCode from 'lucide-svelte/icons/file-code';
  import Camera from 'lucide-svelte/icons/camera';
  import ChevronDown from 'lucide-svelte/icons/chevron-down';
  import X from 'lucide-svelte/icons/circle-x';
  import { isDemoExplicitlyRequested, loadDemoExplorer } from '$lib/devMode';
  import { activePhotoArchive, orientationReviewOpen, orientationEditor } from '$lib/photoEdits';
  import Scan from 'lucide-svelte/icons/scan';

  $: activePhotoArchive.set($lastScannedArchivePath || 'demo');

  let selectedPathInput = $lastScannedArchivePath || $toolkitConfig.inputPath || '';
  let MemoriesMapComponent: typeof import('$components/memories/MemoriesMap.svelte').default | null = null;
  let isArchiveMenuOpen = false;

  function closeArchiveMenu() {
    isArchiveMenuOpen = false;
  }

  function handleProcessInToolkit() {
    if ($lastScannedArchivePath) {
      $toolkitConfig.inputPath = $lastScannedArchivePath;
    }
    activeFeature.set('toolkit');
    currentView.set('toolkit-config');
  }

  async function handlePickNewZip() {
    closeArchiveMenu();
    try {
      const selected = await pickFile('Select BeReal Archive (.zip)', ['zip']);
      if (selected) {
        await handleLoadArchive(selected);
      }
    } catch (e) {
      console.error('Failed to pick archive ZIP', e);
    }
  }

  async function handlePickNewFolder() {
    closeArchiveMenu();
    try {
      const selected = await pickFolder('Select Extracted BeReal Export Folder');
      if (selected) {
        await handleLoadArchive(selected);
      }
    } catch (e) {
      console.error('Failed to pick archive folder', e);
    }
  }

  function handleDisconnectArchive() {
    closeArchiveMenu();
    explorerData.set(null);
  }

  function getBasename(path: string): string {
    if (!path) return '';
    return path.split('\\').pop()?.split('/').pop() || path;
  }

  function showMap() {
    mapFocusMemory.set(null);
    activeExplorerView.set('map');
  }

  $: if ($activeExplorerView === 'map' && !MemoriesMapComponent) {
    import('$components/memories/MemoriesMap.svelte').then((module) => {
      MemoriesMapComponent = module.default;
    });
  }

  onMount(() => {
    if (isDemoExplicitlyRequested()) {
      return;
    }
    // Auto-load if we have an archive path and haven't loaded yet
    if ($lastScannedArchivePath && !$explorerData && !$isLoadingMemories) {
      loadMemories($lastScannedArchivePath);
    }
  });

  async function handleLoadArchive(path: string) {
    if (!path.trim() || $isLoadingMemories) return;
    const target = path.trim();
    selectedPathInput = target;
    lastScannedArchivePath.set(target);
    await loadMemories(target);
  }
</script>

<NavigationState name="archive-menu" bind:value={isArchiveMenuOpen} initial={false} layer={true} />

<div class="memories-view-container">
  <!-- Sticky Top Header & Filter Controls (Remains visible and accessible on scroll) -->
  <div class="memories-sticky-header">
    <div class="view-header-bar">
      <div class="header-left">
        <div class="view-title-pill">
          <Sparkles size={16} class="text-sky-400" />
          <span class="title-text">Memories Explorer</span>
        </div>

        <!-- Segmented View Tabs -->
        <div class="segmented-view-picker">
          <button
            type="button"
            class="segment-btn"
            class:active={$activeExplorerView === 'grid'}
            on:click={() => activeExplorerView.set('grid')}
          >
            <Images size={14} />
            <span>Memories</span>
          </button>

          <button
            type="button"
            class="segment-btn"
            class:active={$activeExplorerView === 'calendar'}
            on:click={() => activeExplorerView.set('calendar')}
          >
            <Calendar size={14} />
            <span>Calendar</span>
          </button>
          <button
            type="button"
            class="segment-btn"
            class:active={$activeExplorerView === 'map'}
            on:click={showMap}
          >
            <Map size={14} />
            <span>Map</span>
          </button>
        </div>
      </div>

      <div class="header-right">
        {#if $explorerData}
          <button type="button" class="header-action-btn" on:click={() => { orientationEditor.set(null); orientationReviewOpen.set(true); }} title="Review photo orientation and landscape layouts">
            <Scan size={13} /><span>Orientation</span>
          </button>
          <!-- Process Photos Shortcut -->
          <button
            type="button"
            class="header-action-btn action-toolkit"
            on:click={handleProcessInToolkit}
            title="Batch process this archive in Photo Suite (create PIP composites, Live Photos, EXIF timestamps)"
          >
            <Camera size={13} class="text-amber-400" />
            <span>Process Photos</span>
          </button>

          <!-- Switch / Manage Archive Dropdown -->
          <div class="archive-menu-container">
            <button
              type="button"
              class="archive-info-badge"
              class:is-active={isArchiveMenuOpen}
              on:click={() => (isArchiveMenuOpen = !isArchiveMenuOpen)}
              title="Active Archive: {$lastScannedArchivePath} (Click for switch options)"
            >
              <FolderOpen size={12} class="text-sky-400" />
              <span class="archive-name-text">{getBasename($lastScannedArchivePath)}</span>
              <ChevronDown size={11} class="chevron-icon {isArchiveMenuOpen ? 'rotate-180' : ''}" />
            </button>

            {#if isArchiveMenuOpen}
              <!-- Invisible backdrop to close dropdown on outer click -->
              <button
                type="button"
                class="archive-menu-backdrop"
                on:click={closeArchiveMenu}
                aria-label="Close archive menu"
              ></button>

              <div class="archive-dropdown-menu">
                <div class="archive-dropdown-header">
                  <span class="dropdown-label">Active Archive</span>
                  <span class="dropdown-path" title={$lastScannedArchivePath}>{$lastScannedArchivePath}</span>
                </div>

                <div class="archive-dropdown-divider"></div>

                <button
                  type="button"
                  class="archive-dropdown-item"
                  on:click={handlePickNewZip}
                >
                  <FileCode size={14} class="text-amber-400" />
                  <div class="item-text">
                    <span class="item-title">Open BeReal ZIP Archive…</span>
                    <span class="item-sub">Pick a new .zip export file</span>
                  </div>
                </button>

                <button
                  type="button"
                  class="archive-dropdown-item"
                  on:click={handlePickNewFolder}
                >
                  <FolderOpen size={14} class="text-sky-400" />
                  <div class="item-text">
                    <span class="item-title">Open Extracted Folder…</span>
                    <span class="item-sub">Pick an unzipped BeReal export folder</span>
                  </div>
                </button>

                <button
                  type="button"
                  class="archive-dropdown-item"
                  on:click={() => {
                    closeArchiveMenu();
                    handleLoadArchive($lastScannedArchivePath);
                  }}
                >
                  <RefreshCw size={14} class="text-emerald-400" />
                  <div class="item-text">
                    <span class="item-title">Reload Current Archive</span>
                    <span class="item-sub">Refresh cached media &amp; metadata</span>
                  </div>
                </button>

                <div class="archive-dropdown-divider"></div>

                <button
                  type="button"
                  class="archive-dropdown-item item-danger"
                  on:click={handleDisconnectArchive}
                >
                  <X size={14} class="text-rose-400" />
                  <div class="item-text">
                    <span class="item-title">Close Archive</span>
                    <span class="item-sub">Return to archive connection view</span>
                  </div>
                </button>
              </div>
            {/if}
          </div>
        {/if}
      </div>
    </div>

    <!-- Search & Filters Bar (Sticky with header) -->
    {#if $explorerData && !$isLoadingMemories}
      <MemoryFilterBar />
    {/if}
  </div>

  <!-- Loading State with Progress Bar -->
  {#if $isLoadingMemories}
    <div class="loading-state-card card">
      <div class="loading-content-box">
        <div class="loading-spinner-row">
          <Loader2 size={32} class="animate-spin text-sky-400" />
          <div class="loading-text-group">
            <h3 class="loading-title">Loading Your BeReal Memories...</h3>
            <p class="loading-subtitle">{$memoriesLoadProgress.stage}</p>
          </div>
          <span class="loading-pct-badge tabular-nums">{$memoriesLoadProgress.percentage}%</span>
        </div>

        <div class="loading-track">
          <div
            class="loading-bar-fill"
            style="width: {$memoriesLoadProgress.percentage}%;"
          ></div>
        </div>
      </div>
    </div>

  <!-- Error / Missing Archive Card -->
  {:else if $memoriesLoadError || !$explorerData}
    <div class="connect-archive-card card">
      <div class="connect-head">
        <div class="connect-icon-wrap">
          <Images size={28} class="text-sky-400" />
        </div>
        <div class="connect-text">
          <h2 class="title-md">Connect Your BeReal Archive</h2>
          <p class="text-secondary text-sm">
            Select your unextracted BeReal export <code>.zip</code> or photos folder to explore your memories grid, calendar, and map.
          </p>
        </div>
      </div>

      {#if $memoriesLoadError}
        <div class="error-banner">
          <AlertTriangle size={16} class="text-rose-400" />
          <span>{$memoriesLoadError}</span>
        </div>
      {/if}

      <div class="picker-section">
        <FilePicker
          label="Select BeReal ZIP or Folder"
          placeholder="Choose ZIP file or extracted folder..."
          isDirectory={false}
          allowBoth={true}
          fileExtensions={['zip']}
          accentColor="sky"
          bind:value={selectedPathInput}
          on:change={(e) => {
            selectedPathInput = e.detail;
          }}
          on:submit={() => {
            if (selectedPathInput.trim()) {
              handleLoadArchive(selectedPathInput);
            }
          }}
        />

        {#if $toolkitConfig.inputPath && selectedPathInput !== $toolkitConfig.inputPath}
          <div class="toolkit-suggestion-wrap">
            <button
              type="button"
              class="suggestion-pill"
              on:click={() => {
                selectedPathInput = $toolkitConfig.inputPath;
                handleLoadArchive(selectedPathInput);
              }}
              title="Use archive selected in Photo Processing tab"
            >
              <FolderOpen size={13} class="text-amber-400" />
              <span>Use archive from Photo Processing: <strong>{getBasename($toolkitConfig.inputPath)}</strong></span>
              <ArrowRight size={12} class="opacity-60" />
            </button>
          </div>
        {/if}

        <div class="load-actions-row">
          <div class="load-actions-left">
            <button
              type="button"
              class="btn btn-accent-sky load-archive-btn"
              disabled={!selectedPathInput.trim() || $isLoadingMemories}
              on:click={() => handleLoadArchive(selectedPathInput)}
              title={selectedPathInput.trim() ? `Load archive: ${selectedPathInput}` : 'Select a BeReal archive to proceed'}
            >
              {#if $isLoadingMemories}
                <Loader2 size={16} class="animate-spin" />
                <span>Loading Archive...</span>
              {:else if $memoriesLoadError && selectedPathInput === $lastScannedArchivePath}
                <RefreshCw size={16} />
                <span>Retry Loading Archive</span>
                <ArrowRight size={15} class="load-arrow" />
              {:else}
                <Sparkles size={16} />
                <span>Load Selected Archive</span>
                <ArrowRight size={15} class="load-arrow" />
              {/if}
            </button>

            {#if selectedPathInput.trim()}
              <div class="selected-file-badge" title={selectedPathInput}>
                <FileCode size={13} />
                <span>{getBasename(selectedPathInput)}</span>
              </div>
            {/if}
          </div>

          <div class="load-actions-right">
            <button
              type="button"
              class="demo-load-btn"
              on:click={() => loadDemoExplorer()}
              title="Preview Memories with sample BeReal data"
            >
              <Sparkles size={13} class="text-sky-400" />
              <span>Try Demo Archive</span>
            </button>
          </div>
        </div>
      </div>
    </div>

  <!-- Main Explorer View (Both Grid and Calendar retained in DOM for 0ms instant tab switching) -->
  {:else}
    <div class="explorer-content-layout">
      <!-- Active Grid or Calendar View -->
      <div class="active-view-frame">
        <div class="explorer-view-stage" class:is-active={$activeExplorerView === 'grid'} aria-hidden={$activeExplorerView !== 'grid'}>
          <MemoriesGrid />
        </div>
        <div class="explorer-view-stage" class:is-active={$activeExplorerView === 'calendar'} aria-hidden={$activeExplorerView !== 'calendar'}>
          <CalendarGrid />
        </div>
        {#if $activeExplorerView === 'map'}
          <div class="explorer-view-stage is-active map-stage">
            {#if MemoriesMapComponent}
              <svelte:component this={MemoriesMapComponent} />
            {:else}
              <div class="map-loading">Preparing map…</div>
            {/if}
          </div>
        {/if}
      </div>

      <!-- Floating Bottom-Left Perspective Toggle Pill -->
      {#if $activeExplorerView !== 'map'}<PerspectiveSwitcher variant="floating-window" />{/if}
    </div>
  {/if}
</div>

<style>
  .memories-view-container {
    display: flex;
    flex-direction: column;
    height: 100%;
    width: 100%;
    max-width: 1400px;
    margin: 0 auto;
    overflow: hidden;
    animation: viewFade 0.2s cubic-bezier(0.16, 1, 0.3, 1);
  }

  .explorer-content-layout {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    position: relative;
  }

  .active-view-frame {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    position: relative;
    overflow: hidden;
  }

  .explorer-view-stage {
    flex: 1;
    min-height: 0;
    display: none;
    flex-direction: column;
    position: relative;
    height: 100%;
    overflow: hidden;
  }

  .explorer-view-stage.is-active {
    display: flex;
  }

  @keyframes viewFade {
    from {
      opacity: 0;
      transform: translateY(6px);
    }
    to {
      opacity: 1;
      transform: translateY(0);
    }
  }

  .memories-sticky-header {
    position: sticky;
    top: -18px;
    z-index: 60;
    padding: 6px 0 10px;
    display: flex;
    flex-direction: column;
    gap: 9px;
    margin-bottom: 4px;
  }

  .view-header-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    flex-wrap: wrap;
  }

  .header-left {
    display: flex;
    align-items: center;
    gap: 16px;
    flex-wrap: wrap;
  }

  .view-title-pill {
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }

  .title-text {
    font-size: 20px;
    font-weight: 800;
    color: #ffffff;
    letter-spacing: -0.02em;
  }

  /* Segmented Pill Tabs (Memories | Calendar) */
  .segmented-view-picker {
    display: inline-flex;
    align-items: center;
    background: #101016;
    border: 1px solid var(--border-medium);
    border-radius: var(--radius-full);
    padding: 3px;
    gap: 2px;
  }

  .segment-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 6px 14px;
    background: transparent;
    border: none;
    border-radius: var(--radius-full);
    font-size: 12.5px;
    font-weight: 600;
    color: var(--text-secondary);
    cursor: pointer;
    transition: all var(--transition-fast);
  }

  .segment-btn:hover {
    color: #ffffff;
  }

  .segment-btn.active {
    background: #ffffff;
    color: #000000;
    font-weight: 700;
    box-shadow: 0 2px 8px rgba(0, 0, 0, 0.4);
  }

  .header-right {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    flex-wrap: wrap;
    gap: 6px;
    min-width: 0;
  }

  .header-action-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 5px 12px;
    border-radius: var(--radius-full);
    font-size: 11.5px;
    font-weight: 600;
    cursor: pointer;
    transition: all var(--transition-fast);
    border: 1px solid var(--border-subtle);
    background: #14141d;
    color: var(--text-secondary);
  }

  .header-action-btn:hover {
    color: #ffffff;
    border-color: var(--border-medium);
    background: #1a1a24;
  }

  .action-toolkit {
    background: rgba(255, 230, 0, 0.08);
    border-color: rgba(255, 230, 0, 0.28);
    color: #fef08a;
  }

  .action-toolkit:hover {
    background: rgba(255, 230, 0, 0.16);
    border-color: rgba(255, 230, 0, 0.5);
    color: #ffffff;
    transform: translateY(-1px);
  }

  .archive-menu-container {
    position: relative;
    display: inline-flex;
  }

  .archive-info-badge {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 5px 12px;
    background: #14141d;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-full);
    font-size: 11.5px;
    font-weight: 500;
    color: var(--text-secondary);
    cursor: pointer;
    transition: all var(--transition-fast);
  }

  .archive-name-text {
    max-width: clamp(100px, 17vw, 220px);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .archive-info-badge:hover,
  .archive-info-badge.is-active {
    color: #ffffff;
    border-color: rgba(56, 189, 248, 0.4);
    background: #181824;
  }

  :global(.chevron-icon) {
    color: var(--text-muted);
    transition: transform 0.2s ease;
  }

  .archive-menu-backdrop {
    position: fixed;
    inset: 0;
    z-index: 99;
    background: transparent;
    border: none;
    cursor: default;
    padding: 0;
    outline: none;
  }

  .archive-dropdown-menu {
    position: absolute;
    top: calc(100% + 8px);
    right: 0;
    width: min(290px, calc(100vw - 2 * var(--workspace-gutter)));
    background: #121218;
    border: 1px solid var(--border-medium);
    border-radius: var(--radius-md);
    box-shadow: 0 12px 36px rgba(0, 0, 0, 0.65), 0 0 1px rgba(255, 255, 255, 0.15);
    padding: 6px;
    display: flex;
    flex-direction: column;
    gap: 3px;
    z-index: 100;
    animation: menuFadeIn 0.15s cubic-bezier(0.16, 1, 0.3, 1);
  }

  @media (max-width: 760px) {
    .view-header-bar {
      gap: 8px;
    }

    .header-left {
      gap: 8px 12px;
    }

    .header-right {
      width: 100%;
    }

    .archive-menu-container {
      margin-inline-start: auto;
    }

    .segment-btn {
      padding-inline: 10px;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .memories-view-container,
    .archive-dropdown-menu {
      animation: none;
    }
  }

  @keyframes menuFadeIn {
    from {
      opacity: 0;
      transform: translateY(-4px) scale(0.98);
    }
    to {
      opacity: 1;
      transform: translateY(0) scale(1);
    }
  }

  .archive-dropdown-header {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 8px 10px;
  }

  .dropdown-label {
    font-size: 10px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--text-muted);
  }

  .dropdown-path {
    font-size: 11.5px;
    font-variant-numeric: tabular-nums;
    color: var(--text-secondary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .archive-dropdown-divider {
    height: 1px;
    background: rgba(255, 255, 255, 0.06);
    margin: 3px 0;
  }

  .archive-dropdown-item {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 10px;
    background: transparent;
    border: none;
    border-radius: var(--radius-sm);
    text-align: left;
    cursor: pointer;
    transition: all var(--transition-fast);
    width: 100%;
    color: var(--text-main);
  }

  .archive-dropdown-item:hover {
    background: #1a1a24;
  }

  .item-text {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
  }

  .item-title {
    font-size: 12.5px;
    font-weight: 600;
    color: #ffffff;
  }

  .item-sub {
    font-size: 11px;
    color: var(--text-muted);
  }

  .item-danger:hover {
    background: rgba(244, 63, 94, 0.12);
  }

  .item-danger:hover .item-title {
    color: #fda4af;
  }

  .explorer-content-layout {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: 16px;
    width: 100%;
  }

  .active-view-frame {
    width: 100%;
  }

  .explorer-view-stage {
    width: 100%;
    display: none;
  }

  .explorer-view-stage.is-active {
    display: block;
  }

  .explorer-view-stage.is-active.map-stage {
    display: flex;
  }

  .map-loading {
    flex: 1;
    display: grid;
    place-items: center;
    color: var(--text-secondary);
    font-size: 13px;
  }

  /* Connect Archive Card */
  .connect-archive-card {
    display: flex;
    flex-direction: column;
    gap: 20px;
    padding: 32px;
    background: #111116;
    border: 1px solid var(--border-medium);
    border-radius: var(--radius-lg);
  }

  .connect-head {
    display: flex;
    align-items: center;
    gap: 16px;
  }

  .connect-icon-wrap {
    width: 52px;
    height: 52px;
    border-radius: var(--radius-md);
    background: rgba(56, 189, 248, 0.1);
    border: 1px solid rgba(56, 189, 248, 0.25);
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .connect-text {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .error-banner {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 14px;
    background: rgba(244, 63, 94, 0.12);
    border: 1px solid rgba(244, 63, 94, 0.3);
    border-radius: var(--radius-md);
    color: #fda4af;
    font-size: 12px;
  }

  .picker-section {
    display: flex;
    flex-direction: column;
    gap: 14px;
    background: #0d0d12;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-md);
    padding: 20px;
  }

  .toolkit-suggestion-wrap {
    display: flex;
    align-items: center;
  }

  .suggestion-pill {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    padding: 6px 12px;
    background: rgba(255, 230, 0, 0.08);
    border: 1px solid rgba(255, 230, 0, 0.28);
    border-radius: var(--radius-full);
    font-size: 12px;
    color: #fef08a;
    cursor: pointer;
    transition: all var(--transition-fast);
  }

  .suggestion-pill:hover {
    background: rgba(255, 230, 0, 0.16);
    border-color: rgba(255, 230, 0, 0.5);
    color: #ffffff;
    transform: translateY(-1px);
  }

  .load-actions-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    flex-wrap: wrap;
    margin-top: 4px;
    padding-top: 14px;
    border-top: 1px solid rgba(255, 255, 255, 0.06);
  }

  .load-actions-left {
    display: flex;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
  }

  .load-actions-right {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .load-archive-btn {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 10px 22px;
    font-size: 13.5px;
    font-weight: 700;
    letter-spacing: -0.01em;
    border-radius: var(--radius-md);
    transition: all 0.2s cubic-bezier(0.16, 1, 0.3, 1);
  }

  .load-archive-btn:not(:disabled):hover :global(.load-arrow) {
    transform: translateX(3px);
  }

  :global(.load-arrow) {
    transition: transform 0.2s ease;
  }

  .selected-file-badge {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 5px 12px;
    background: rgba(56, 189, 248, 0.08);
    border: 1px solid rgba(56, 189, 248, 0.22);
    border-radius: var(--radius-full);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
    color: #38bdf8;
    max-width: 320px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .demo-load-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 8px 14px;
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid rgba(255, 255, 255, 0.1);
    border-radius: var(--radius-md);
    font-size: 12.5px;
    font-weight: 500;
    color: var(--text-secondary);
    cursor: pointer;
    transition: all var(--transition-fast);
  }

  .demo-load-btn:hover {
    background: rgba(255, 255, 255, 0.08);
    border-color: rgba(255, 255, 255, 0.2);
    color: #ffffff;
  }

  .loading-state-card {
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 80px 20px;
    background: #111116;
    border: 1px solid var(--border-medium);
    border-radius: var(--radius-lg);
  }

  .loading-content-box {
    display: flex;
    flex-direction: column;
    gap: 18px;
    width: 100%;
    max-width: 520px;
  }

  .loading-spinner-row {
    display: flex;
    align-items: center;
    gap: 16px;
  }

  .loading-text-group {
    display: flex;
    flex-direction: column;
    gap: 3px;
    flex: 1;
  }

  .loading-title {
    font-size: 16px;
    font-weight: 700;
    color: #ffffff;
    margin: 0;
  }

  .loading-subtitle {
    font-size: 12.5px;
    color: var(--text-secondary);
    margin: 0;
  }

  .loading-pct-badge {
    font-size: 13px;
    font-weight: 800;
    color: #38bdf8;
    background: rgba(56, 189, 248, 0.12);
    border: 1px solid rgba(56, 189, 248, 0.3);
    padding: 4px 10px;
    border-radius: var(--radius-full);
  }

  .loading-track {
    width: 100%;
    height: 7px;
    background: #09090e;
    border-radius: 999px;
    border: 1px solid rgba(255, 255, 255, 0.08);
    overflow: hidden;
  }

  .loading-bar-fill {
    height: 100%;
    background: linear-gradient(90deg, #0284c7, #38bdf8);
    border-radius: 999px;
    box-shadow: 0 0 14px rgba(56, 189, 248, 0.6);
    transition: width 0.22s ease-out;
  }
</style>
