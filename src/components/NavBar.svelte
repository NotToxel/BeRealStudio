<script lang="ts">
  import { availableUpdate } from '$lib/updates';
  import { preloadView } from "$lib/viewLoaders";
  import { processingStageLabel } from '$lib/processingStages';
  import { goBack, goForward, navigationStatus } from '$lib/navigation';
  import ArrowLeft from 'lucide-svelte/icons/arrow-left';
  import ArrowRight from 'lucide-svelte/icons/arrow-right';
  import { onMount } from 'svelte';
  import { APP_DISPLAY_VERSION } from '$lib/version';
  import { currentView, isProcessing, progressState, activeJobs, unreadActivityCount, currentArchive } from '$lib/stores';
  import { isDev } from '$lib/developer';
  import type { ViewMode } from '$lib/types';
  import Home from 'lucide-svelte/icons/house';
  import Images from 'lucide-svelte/icons/images';
  import Film from 'lucide-svelte/icons/film';
  import Calendar from 'lucide-svelte/icons/calendar';
  import History from 'lucide-svelte/icons/history';
  import Settings from 'lucide-svelte/icons/settings';
  import Info from 'lucide-svelte/icons/info';
  import Loader2 from 'lucide-svelte/icons/loader-circle';
  import Sparkles from 'lucide-svelte/icons/sparkles';

  function navigate(mode: ViewMode) {
    currentView.set(mode);
  }

  async function handleKeydown(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && e.key === ',') {
      e.preventDefault();
      navigate('settings');
      return;
    }
    if (isDev && e.ctrlKey && e.shiftKey && e.key.toLowerCase() === 'd') {
      e.preventDefault();
      const { clearAllDemoData, loadAllDemoData } = await import('$lib/devMode');
      if ($currentArchive) {
        clearAllDemoData();
      } else {
        loadAllDemoData();
      }
    }
  }

  $: runningJobs = $activeJobs.filter((j) => j.status === 'running');
</script>

<svelte:window on:keydown={handleKeydown} />

<header class="app-header" data-tauri-drag-region>
  <div class="header-inner" data-tauri-drag-region>
    <!-- Zone 1 (Left): Brand identity & Quick Home -->
    <div class="nav-zone-left" data-tauri-drag-region>
      <div class="history-nav" role="group" aria-label="Navigation History">
        <button type="button" class="aux-nav-item" on:click={goBack} disabled={!$navigationStatus.canBack} aria-label="Go Back" title="Back (Alt+Left; Cmd+[ on Mac)"><ArrowLeft size={16} /></button>
        <button type="button" class="aux-nav-item" on:click={goForward} disabled={!$navigationStatus.canForward} aria-label="Go Forward" title="Forward (Alt+Right; Cmd+] on Mac)"><ArrowRight size={16} /></button>
      </div>
      <button
        type="button"
        class="brand-btn"
        on:click={() => navigate('home')}
        title="Return to Home Dashboard"
        aria-label="Return to Home Dashboard"
      >
        <div class="logo-mark">
          <span class="logo-dot"></span>
        </div>
        <div class="brand-text">
          <span class="brand-title">BeReal Studio</span>
          <span class="brand-ver">{APP_DISPLAY_VERSION}</span>
        </div>
      </button>
    </div>

    <!-- Zone 2 (Center): Prominent Core Workflows -->
    <div class="nav-zone-center" data-tauri-drag-region>
      <div class="primary-nav-group" role="navigation" aria-label="Workflows">
        <button
          type="button"
          class="core-nav-btn photos-btn"
          class:active={$currentView === 'toolkit-config'}
          aria-current={$currentView === 'toolkit-config' ? 'page' : undefined}
          on:pointerenter={() => preloadView('toolkit-config')}
          on:focus={() => preloadView('toolkit-config')}
          on:click={() => navigate('toolkit-config')}
          title="Photos"
        >
          <Images size={15} />
          <span class="core-btn-label">Photos</span>
        </button>

        <button
          type="button"
          class="core-nav-btn memories-btn"
          class:active={$currentView === 'memories'}
          aria-current={$currentView === 'memories' ? 'page' : undefined}
          on:pointerenter={() => preloadView('memories')}
          on:focus={() => preloadView('memories')}
          on:click={() => navigate('memories')}
          title="Memories Explorer"
        >
          <Calendar size={15} />
          <span class="core-btn-label">Memories</span>
        </button>

        <button
          type="button"
          class="core-nav-btn recap-btn"
          class:active={$currentView === 'recapper-config'}
          aria-current={$currentView === 'recapper-config' ? 'page' : undefined}
          on:pointerenter={() => preloadView('recapper-config')}
          on:focus={() => preloadView('recapper-config')}
          on:click={() => navigate('recapper-config')}
          title="Recap"
        >
          <Film size={15} />
          <span class="core-btn-label">Recap</span>
        </button>
      </div>
    </div>

    <!-- Zone 3 (Right): Auxiliary Navigation & Background Queue Pill -->
    <div class="nav-zone-right" data-tauri-drag-region>
      {#if runningJobs.length > 1}
        <button
          type="button"
          class="bg-queue-pill multi-jobs"
          class:active={$currentView === 'activity'}
          on:click={() => currentView.set('activity')}
          title="{runningJobs.length} Operations Running in Parallel — Click to Manage Queue"
        >
          <Sparkles size={13} class="text-amber-400 animate-pulse" />
          <div class="queue-text">
            <span class="queue-stage">{runningJobs.length} Parallel Jobs</span>
            <span class="queue-pct tabular-nums">Running</span>
          </div>
        </button>
      {:else if runningJobs.length === 1}
        <button
          type="button"
          class="bg-queue-pill"
          class:active={$currentView === 'activity' || $currentView === 'processing'}
          on:click={() => currentView.set('activity')}
          title="Background Task in Progress — Click to Manage in Activity"
        >
          <Loader2 size={13} class="animate-spin text-amber-400" />
          <div class="queue-text">
            <span class="queue-stage">{processingStageLabel(runningJobs[0].stage)}</span>
            <span class="queue-pct tabular-nums">{runningJobs[0].percentage.toFixed(2)}%</span>
          </div>
        </button>
      {:else if $isProcessing}
        <button
          type="button"
          class="bg-queue-pill"
          class:active={$currentView === 'processing'}
          on:click={() => currentView.set('processing')}
          title="Background Task in Progress — Click to View Live Operation"
        >
          <Loader2 size={13} class="animate-spin text-amber-400" />
          <div class="queue-text">
            <span class="queue-stage">{processingStageLabel($progressState.stage)}</span>
            <span class="queue-pct tabular-nums">{$progressState.percentage.toFixed(2)}%</span>
          </div>
        </button>
      {/if}

      <div class="aux-nav-group" role="navigation" aria-label="Other Pages">
        <button
          type="button"
          class="aux-nav-item"
          class:active={$currentView === 'home'}
          aria-current={$currentView === 'home' ? 'page' : undefined}
          on:click={() => navigate('home')}
          title="Home"
        >
          <Home size={15} />
          <span class="aux-label">Home</span>
        </button>

        <button
          type="button"
          class="aux-nav-item"
          class:active={$currentView === 'activity'}
          aria-current={$currentView === 'activity' ? 'page' : undefined}
          on:pointerenter={() => preloadView('activity')}
          on:focus={() => preloadView('activity')}
          on:click={() => navigate('activity')}
          title="Activity & History"
        >
          <History size={15} />
          <span class="aux-label">Activity</span>
          {#if $unreadActivityCount > 0}
            <span class="nav-count-badge">{$unreadActivityCount}</span>
          {/if}
        </button>

        <button
          type="button"
          class="aux-nav-item"
          class:active={$currentView === 'settings'}
          aria-current={$currentView === 'settings' ? 'page' : undefined}
          on:pointerenter={() => preloadView('settings')}
          on:focus={() => preloadView('settings')}
          on:click={() => navigate('settings')}
          title="Settings"
        >
          <Settings size={15} />
          <span class="aux-label">Settings</span>
        </button>

        <button
          type="button"
          class="aux-nav-item"
          class:active={$currentView === 'about'}
          aria-current={$currentView === 'about' ? 'page' : undefined}
          on:pointerenter={() => preloadView('about')}
          on:focus={() => preloadView('about')}
          on:click={() => navigate('about')}
          title={$availableUpdate ? 'Update Available · v' + $availableUpdate : 'About & Privacy'}
        >
          <Info size={15} />
          {#if $availableUpdate}<span class="update-dot" aria-label="Update Available" role="img"></span>{/if}
          <span class="aux-label">About</span>
        </button>
      </div>
    </div>
  </div>
</header>

<style>
  .update-dot { width: 7px; height: 7px; border-radius: 50%; background: var(--status-info); }
  .app-header {
    flex: none;
    z-index: 100;
    background: var(--bg-card);
    border-bottom: 1px solid var(--border-subtle);
  }

  .header-inner {
    display: grid;
    grid-template-columns: minmax(max-content, 1fr) auto minmax(max-content, 1fr);
    align-items: center;
    gap: 12px;
    width: 100%;
    padding: 6px var(--workspace-gutter);
  }

  .nav-zone-left,
  .nav-zone-right,
  .history-nav,
  .primary-nav-group,
  .aux-nav-group {
    display: flex;
    align-items: center;
    gap: 3px;
  }

  .nav-zone-right {
    justify-content: flex-end;
    gap: 7px;
  }

  .brand-btn,
  .core-nav-btn,
  .aux-nav-item,
  .bg-queue-pill {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    min-height: 34px;
    border: 1px solid transparent;
    border-radius: var(--radius-sm);
    white-space: nowrap;
    color: var(--text-secondary);
    cursor: pointer;
    transition: background var(--transition-fast), color var(--transition-fast);
  }

  .brand-btn:hover,
  .core-nav-btn:hover,
  .aux-nav-item:hover:not(:disabled) {
    color: var(--text-main);
    background: var(--bg-card-hover);
  }

  .brand-btn {
    padding-inline: 6px;
  }

  .logo-mark {
    display: grid;
    place-items: center;
    width: 21px;
    height: 17px;
    border: 1px solid var(--accent-yellow);
    border-radius: 4px;
  }

  .logo-dot {
    width: 8px;
    height: 7px;
    margin: 0 2px 2px 0;
    justify-self: end;
    align-self: end;
    border-radius: 2px;
    background: var(--accent-yellow);
  }

  .brand-text {
    display: flex;
    align-items: baseline;
    gap: 7px;
  }

  .brand-title {
    font-size: 13px;
    font-weight: 680;
    color: var(--text-main);
  }

  .brand-ver {
    color: var(--text-muted);
    font-size: 10px;
    font-variant-numeric: tabular-nums;
  }

  .core-nav-btn {
    padding-inline: 12px;
    font-size: 13px;
    font-weight: 600;
  }

  .photos-btn { --nav-accent: var(--accent-yellow); }
  .memories-btn { --nav-accent: #7dd3fc; }
  .recap-btn { --nav-accent: var(--accent-recap); }

  .core-nav-btn.active {
    color: var(--nav-accent);
    border-color: var(--border-medium);
    background: var(--bg-card-hover);
  }

  .aux-nav-item {
    min-width: 34px;
    padding-inline: 7px;
    font-size: 12px;
  }

  .aux-nav-item.active {
    color: var(--text-main);
    background: var(--bg-card-hover);
    border-color: var(--border-medium);
  }

  .aux-nav-item:disabled {
    opacity: 0.35;
    cursor: not-allowed;
  }

  .bg-queue-pill {
    padding-inline: 8px;
    color: var(--status-warning);
    background: #242016;
    border-color: #574324;
  }

  .bg-queue-pill:hover,
  .bg-queue-pill.active {
    background: #342818;
    border-color: #87652b;
  }

  .queue-text {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
  }

  .queue-pct {
    font-weight: 650;
    font-variant-numeric: tabular-nums;
  }

  .nav-count-badge {
    padding-inline: 4px;
    border-radius: var(--radius-sm);
    background: #192c38;
    color: #7dd3fc;
    font-size: 10px;
    font-weight: 650;
    font-variant-numeric: tabular-nums;
  }

  @media (max-width: 1300px) {
    .aux-label { display: none; }
  }

  @media (max-width: 1100px) {
    .brand-ver { display: none; }
  }

  @media (max-width: 980px) {
    .brand-text { display: none; }
    .core-nav-btn { padding-inline: 9px; }
  }

  @media (max-width: 980px) {
    .header-inner {
      grid-template-columns: auto minmax(0, 1fr);
      gap: 5px 8px;
    }

    .nav-zone-center {
      grid-column: 1 / -1;
      grid-row: 2;
    }

    .nav-zone-right {
      grid-column: 2;
      grid-row: 1;
    }

    .primary-nav-group { width: 100%; }
    .core-nav-btn { flex: 1; }
  }

  @media (max-width: 420px) {
    .queue-stage { display: none; }
    .brand-btn { display: none; }
    .header-inner { padding-inline: 8px; }
  }
</style>
