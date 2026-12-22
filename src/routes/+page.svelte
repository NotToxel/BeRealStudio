<script lang="ts">
  import ExportDecision from "$components/ExportDecision.svelte";
  import UpdatePrompt from '$components/UpdatePrompt.svelte';
  import { initializeUpdates } from '$lib/updates';
  import ViewRecovery from '$components/ViewRecovery.svelte';
  import { withDeadline } from "$lib/jobCancellation";
  import { normalizeRecapFontSize } from '$lib/recapFontSize';
  import { onDestroy, onMount } from 'svelte';
  import { setting } from '$lib/morphe';
  import { currentView, toolkitConfig, recapperConfig, restoredRecapMode, activityHistory, processingSettingsSaveStatus, registerNativeActivitySync } from '$lib/stores';
  import { isTauri, loadSettings, saveSettings, detectFfmpeg, loadActivityHistory, saveActivityHistory, clearNativeActivityHistory, listInterruptedJobs } from '$lib/tauri';
  import NavigationScope from '$components/NavigationScope.svelte';
  import ViewLoading from '$components/ViewLoading.svelte';
  import { loadedViews, loadView, type DeferredView } from '$lib/viewLoaders';
  import Home from '../views/Home.svelte';

  const viewLabels: Record<DeferredView, string> = {
    'toolkit-config': 'Photos',
    'recapper-config': 'Recap',
    processing: 'Processing',
    complete: 'Results',
    activity: 'Activity',
    settings: 'Settings',
    about: 'About',
    memories: 'Memories',
  };
  let viewAttempt = 0;
  function retryView() {
    if ($currentView === "memories") memoriesView = loadView("memories");
    else viewAttempt++;
  }
  let memoriesView: ReturnType<typeof loadView> | undefined;

  $: if ($currentView === 'memories' && !memoriesView) {
    memoriesView = loadView('memories');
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
      localStorage.setItem('bereal_studio_settings_pending', snapshot);
      cacheSaved = true;
    } catch {}

    const slow = setTimeout(() => {
      if (revision === settingsRevision) processingSettingsSaveStatus.set(cacheSaved ? 'cached' : 'error');
    }, 8000);
    pendingWrite = pendingWrite.then(async () => {
      if (revision !== settingsRevision) return;
      try {
        if (isTauri()) {
          await saveSettings(JSON.parse(snapshot));
        } else if (!cacheSaved) {
          throw new Error('Local settings storage is unavailable.');
        }
        if (revision === settingsRevision) {
          try { localStorage.removeItem('bereal_studio_settings_pending'); } catch {}
          processingSettingsSaveStatus.set('saved');
        }
      } catch (error) {
        console.warn('Could not save processing settings:', error);
        if (revision === settingsRevision) processingSettingsSaveStatus.set(cacheSaved ? 'cached' : 'error');
      }
    }).finally(() => clearTimeout(slow));
  }

  onDestroy(() => {
    flushScheduledSettings();
    if (typeof window !== 'undefined') {
      window.removeEventListener('retry-processing-settings', persistSettingsNow);
    }
  });

  onMount(async () => {
    initializeUpdates();
    window.addEventListener('retry-processing-settings', persistSettingsNow);
    let pendingSnapshot = false;
    // Immediate hydration from fast browser storage
    try {
      pendingSnapshot = Boolean(localStorage.getItem('bereal_studio_settings_pending'));
      const cached = localStorage.getItem('bereal_studio_live_settings');
      if (cached) {
        const parsed = JSON.parse(cached);
        if (parsed.toolkit) toolkitConfig.update((c) => ({ ...c, ...parsed.toolkit }));
        if (parsed.recapper) recapperConfig.update((c) => ({
          ...c,
          ...parsed.recapper,
          speedMode: restoredRecapMode(parsed.recapper.speedMode),
          fontSize: normalizeRecapFontSize(parsed.recapper.fontSize ?? c.fontSize),
          geocodingMode: parsed.recapper.geocodingMode === 'Nominatim' ? 'Nominatim' : 'Offline',
        }));
      }
    } catch {}

    void setting().catch(()=>{});
    // Register native dual-layer disk persistence for activity history
    registerNativeActivitySync(saveActivityHistory, clearNativeActivityHistory);

    const initialToolkit = JSON.stringify($toolkitConfig);
    const initialRecap = JSON.stringify($recapperConfig);
    let editedDuringHydration = false;
    // Hydrate native settings from disk if available
    try {
      const savedSettings = isTauri()
        ? await withDeadline(loadSettings(), 5000, 'Native settings did not respond.')
        : undefined;

      editedDuringHydration = JSON.stringify($toolkitConfig) !== initialToolkit || JSON.stringify($recapperConfig) !== initialRecap;
      if (savedSettings && !pendingSnapshot) {
        if (savedSettings.toolkit && initialToolkit === JSON.stringify($toolkitConfig)) {
          toolkitConfig.update((current) => ({ ...current, ...savedSettings.toolkit, fallbackTimezone: savedSettings.toolkit.fallbackTimezone || current.fallbackTimezone }));
        }
        if (savedSettings.recapper && initialRecap === JSON.stringify($recapperConfig)) {
          recapperConfig.update((current) => ({ ...current, ...savedSettings.recapper, speedMode: restoredRecapMode(savedSettings.recapper.speedMode), fontSize: normalizeRecapFontSize(savedSettings.recapper.fontSize ?? current.fontSize) }));
        }
      }
    } catch (e) {
      editedDuringHydration = JSON.stringify($toolkitConfig) !== initialToolkit || JSON.stringify($recapperConfig) !== initialRecap;
      processingSettingsSaveStatus.set('error');
      console.warn('Could not load native settings:', e);
    } finally {
      const changed = editedDuringHydration;
      isHydrated = true;
      lastObservedSettings = JSON.stringify([$toolkitConfig, $recapperConfig]);
      if (pendingSnapshot || changed) scheduleSettingsSave();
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

    try {
      const interrupted = await listInterruptedJobs();
      activityHistory.update(history => {
        const ids = new Set(history.map(entry => entry.id));
        const recovered = interrupted.filter(job => !ids.has(job.id)).map(job => ({
          id: job.id,
          type: job.feature === 'recapper' ? 'recapper' as const : 'toolkit' as const,
          title: job.feature === 'recapper' ? 'Recap interrupted' : 'Photo processing interrupted',
          timestamp: new Date().toISOString(),
          outputPath: job.destination,
          recoveryPath: job.staging || undefined,
          inputPath: job.input,
          durationSecs: 0,
          status: 'error' as const,
          itemCount: 0,
          details: job.staging
            ? 'The app closed before the job finished. Open the recovery folder to check remaining files.'
            : 'The app closed before the final result was recorded. Check the output destination before retrying.',
        }));
        const updated = history.map(item => {
          const job = interrupted.find(job => job.id === item.id);
          return job?.staging ? { ...item, recoveryPath: job.staging } : item;
        });
        return [...recovered, ...updated].slice(0, 50);
      });
    } catch (error) {
      console.warn('Could not check for interrupted jobs:', error);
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
  let lastObservedSettings = '';
  $: if (isHydrated && $toolkitConfig && $recapperConfig) {
    const snapshot = JSON.stringify([$toolkitConfig, $recapperConfig]);
    if (snapshot !== lastObservedSettings) {
      lastObservedSettings = snapshot;
      scheduleSettingsSave();
    }
  }
</script>

<svelte:window on:beforeunload={flushScheduledSettings} />

{#snippet viewRecovery(message: string, retry: () => void)}
  <ViewRecovery {message} {retry} />
{/snippet}

<!-- Retain Memories after its first visit so switching tabs keeps the grid and scroll position. -->
{#if memoriesView}
  <div class="retained-view-stage" class:is-active={$currentView === 'memories'} aria-hidden={$currentView !== 'memories'} inert={$currentView !== 'memories'}>
    <svelte:boundary>
    {#snippet failed(_error, reset)}
      {@render viewRecovery('Memories could not be displayed.', reset)}
    {/snippet}
    <NavigationScope name="memories">
      {#await memoriesView}
        <ViewLoading name="Memories" />
      {:then component}
        <svelte:component this={component} />
      {:catch}
        {@render viewRecovery('Could not open Memories.', retryView)}
      {/await}
    </NavigationScope>
    </svelte:boundary>
  </div>
{/if}

{#if $currentView === 'home'}
  <svelte:boundary>
    <NavigationScope name="home"><Home /></NavigationScope>
    {#snippet failed(_error, reset)}
      {@render viewRecovery('Home could not be displayed.', reset)}
    {/snippet}
  </svelte:boundary>
{:else if $currentView !== 'memories'}
  {#key $currentView + ":" + viewAttempt}
    <svelte:boundary>
    {#snippet failed(_error, reset)}
      {@render viewRecovery('This view could not be displayed.', reset)}
    {/snippet}
    <NavigationScope name={$currentView}>
      {#if loadedViews[$currentView]}
        <svelte:component this={loadedViews[$currentView]} />
      {:else}
        {#await loadView($currentView)}
          <ViewLoading name={viewLabels[$currentView]} />
        {:then component}
          <svelte:component this={component} />
        {:catch}
          {@render viewRecovery('Could not open this view.', retryView)}
        {/await}
      {/if}
    </NavigationScope>
    </svelte:boundary>
  {/key}
{/if}

<UpdatePrompt />
<ExportDecision />

<style>
  /* Animate incoming roots without retaining two sets of navigation handlers. */
  @media (prefers-reduced-motion: no-preference) {
    :global(.main-content:not(.is-memories-view) > :not(.retained-view-stage, .modal-backdrop)) {
      animation: view-enter 175ms ease-out;
    }
  }
  @keyframes view-enter {
    from { opacity: 0; translate: 0 4px; }
    to { opacity: 1; translate: 0 0; }
  }

  .retained-view-stage {
    /* The hidden stage is positioned against the app, outside main's padding.
       Preserve its grid width so leaving Memories doesn't regroup every row. */
    width: calc(100% - 2 * var(--workspace-gutter));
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
    width: 100%;
    position: relative;
    visibility: visible;
    pointer-events: auto;
    z-index: 1;
    opacity: 1;
  }

</style>
