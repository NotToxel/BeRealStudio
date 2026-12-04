<script lang="ts">
  import { normalizeRecapFontSize } from '$lib/recapFontSize';
  import { onDestroy, onMount } from 'svelte';
  import { currentView, toolkitConfig, recapperConfig, activityHistory, processingSettingsSaveStatus, registerNativeActivitySync } from '$lib/stores';
  import { isTauri, loadSettings, saveSettings, detectFfmpeg, loadActivityHistory, saveActivityHistory, clearNativeActivityHistory } from '$lib/tauri';
  import NavigationScope from '$components/NavigationScope.svelte';
  import ViewLoading from '$components/ViewLoading.svelte';
  import Home from '../views/Home.svelte';

  const viewLoaders = {
    'toolkit-config': () => import('../views/ToolkitConfig.svelte'),
    'recapper-config': () => import('../views/RecapperConfig.svelte'),
    processing: () => import('../views/Processing.svelte'),
    complete: () => import('../views/Complete.svelte'),
    activity: () => import('../views/Activity.svelte'),
    settings: () => import('../views/Settings.svelte'),
    about: () => import('../views/About.svelte'),
  };

  type DeferredView = keyof typeof viewLoaders;
  const viewLabels: Record<DeferredView, string> = {
    'toolkit-config': 'Photos',
    'recapper-config': 'Recap',
    processing: 'Processing',
    complete: 'Results',
    activity: 'Activity',
    settings: 'Settings',
    about: 'About',
  };
  type ViewComponent = Awaited<ReturnType<(typeof viewLoaders)[DeferredView]>>['default'];
  const loadedViews: Partial<Record<DeferredView, ViewComponent>> = {};

  function loadView(view: DeferredView) {
    return viewLoaders[view]().then(({ default: component }) => {
      loadedViews[view] = component;
      return component;
    });
  }

  let memoriesView: ReturnType<typeof loadMemoriesView> | undefined;
  function loadMemoriesView() {
    return import('../views/MemoriesView.svelte');
  }

  $: if ($currentView === 'memories' && !memoriesView) {
    memoriesView = loadMemoriesView();
  }

  let isHydrated = false;
  let saveTimer: ReturnType<typeof setTimeout> | undefined;
  let settingsRevision = 0;
  let pendingWrite = Promise.resolve();

  function persistSettingsNow() {
    if (!isHydrated || !$toolkitConfig || !$recapperConfig) return;
    const payload = {
      toolkit: $toolkitConfig,
      recapper: $recapperConfig,
      lastInputPath: $toolkitConfig.inputPath,
      lastOutputPath: $toolkitConfig.outputPath,
    };
    clearTimeout(saveTimer);
    saveTimer = undefined;
    const revision = ++settingsRevision;
    const snapshot = JSON.stringify(payload);
    processingSettingsSaveStatus.set('saving');

    let cacheSaved = false;
    try {
      localStorage.setItem('bereal_studio_live_settings', snapshot);
      cacheSaved = true;
    } catch {}

    pendingWrite = pendingWrite.then(async () => {
      if (revision !== settingsRevision) return;
      try {
        if (isTauri()) {
          await saveSettings(JSON.parse(snapshot));
        } else if (!cacheSaved) {
          throw new Error('Local settings storage is unavailable.');
        }
        if (revision === settingsRevision) processingSettingsSaveStatus.set('saved');
      } catch (error) {
        console.warn('Could not save processing settings:', error);
        if (revision === settingsRevision) processingSettingsSaveStatus.set('error');
      }
    });
  }

  onDestroy(() => {
    flushScheduledSettings();
    if (typeof window !== 'undefined') {
      window.removeEventListener('retry-processing-settings', persistSettingsNow);
    }
  });

  onMount(async () => {
    window.addEventListener('retry-processing-settings', persistSettingsNow);
    // Immediate hydration from fast browser storage
    try {
      const cached = localStorage.getItem('bereal_studio_live_settings');
      if (cached) {
        const parsed = JSON.parse(cached);
        if (parsed.toolkit) toolkitConfig.update((c) => ({ ...c, ...parsed.toolkit }));
        if (parsed.recapper) recapperConfig.update((c) => ({ ...c, ...parsed.recapper, fontSize: normalizeRecapFontSize(parsed.recapper.fontSize ?? c.fontSize) }));
      }
    } catch {}

    // Register native dual-layer disk persistence for activity history
    registerNativeActivitySync(saveActivityHistory, clearNativeActivityHistory);

    // Hydrate native settings from disk if available
    try {
      const savedSettings = await loadSettings();
      if (savedSettings) {
        if (savedSettings.toolkit) {
          toolkitConfig.update((current) => ({ ...current, ...savedSettings.toolkit }));
        }
        if (savedSettings.recapper) {
          recapperConfig.update((current) => ({ ...current, ...savedSettings.recapper, fontSize: normalizeRecapFontSize(savedSettings.recapper.fontSize ?? current.fontSize) }));
        }
      }
    } catch (e) {
      console.warn('Could not load native settings:', e);
    } finally {
      isHydrated = true;
    }

    // Hydrate native activity history from disk if available
    try {
      const diskHistory = await loadActivityHistory();
      if (diskHistory && diskHistory.length > 0) {
        activityHistory.update((local) => {
          const ids = new Set(local.map((r) => r.id));
          const merged = [...local];
          for (const item of diskHistory) {
            if (!ids.has(item.id)) {
              merged.push(item);
              ids.add(item.id);
            }
          }
          return merged.sort((a, b) => new Date(b.timestamp).getTime() - new Date(a.timestamp).getTime()).slice(0, 50);
        });
      }
    } catch (e) {
      console.warn('Could not load native activity history:', e);
    }

    // URL-based view routing and demo loading for automated screenshot captures
    if (typeof window !== 'undefined') {
      const urlParams = new URLSearchParams(window.location.search);
      if (urlParams.get('demo') === '1') {
        const { loadAllDemoData } = await import('$lib/devMode');
        loadAllDemoData();
      }
    }
  });

  function scheduleSettingsSave() {
    settingsRevision++;
    processingSettingsSaveStatus.set('saving');
    clearTimeout(saveTimer);
    saveTimer = setTimeout(persistSettingsNow, 200);
  }

  function flushScheduledSettings() {
    if (saveTimer !== undefined) persistSettingsNow();
  }

  // Coalesce rapid updates and serialize native writes.
  $: if (isHydrated && $toolkitConfig && $recapperConfig) {
    scheduleSettingsSave();
  }
</script>

<svelte:window on:beforeunload={flushScheduledSettings} />

<!-- Retain Memories after its first visit so switching tabs keeps the grid and scroll position. -->
{#if memoriesView}
  <div class="retained-view-stage" class:is-active={$currentView === 'memories'} aria-hidden={$currentView !== 'memories'} inert={$currentView !== 'memories'}>
    <NavigationScope name="memories">
      {#await memoriesView}
        <ViewLoading name="Memories" />
      {:then view}
        <svelte:component this={view.default} />
      {:catch}
        <p class="view-status" role="alert">Could not load Memories.</p>
      {/await}
    </NavigationScope>
  </div>
{/if}

{#if $currentView === 'home'}
  <NavigationScope name="home"><Home /></NavigationScope>
{:else if $currentView !== 'memories'}
  {#key $currentView}
    <NavigationScope name={$currentView}>
      {#if loadedViews[$currentView]}
        <svelte:component this={loadedViews[$currentView]} />
      {:else}
        {#await loadView($currentView)}
          <ViewLoading name={viewLabels[$currentView]} />
        {:then component}
          <svelte:component this={component} />
        {:catch}
          <p class="view-status" role="alert">Could not load this view.</p>
        {/await}
      {/if}
    </NavigationScope>
  {/key}
{/if}

<style>
  .retained-view-stage {
    width: 100%;
    height: 100%;
    position: absolute;
    top: 0;
    left: 0;
    visibility: hidden;
    pointer-events: none;
    z-index: 0;
    opacity: 0;
  }

  .retained-view-stage.is-active {
    position: relative;
    visibility: visible;
    pointer-events: auto;
    z-index: 1;
    opacity: 1;
  }

  .view-status {
    padding: 1rem;
    color: var(--text-muted);
  }
</style>
