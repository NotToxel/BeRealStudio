<script lang="ts">
  import WorkProgress from "./WorkProgress.svelte";
  import { prefersReducedMotion } from "svelte/motion";
  import { onDestroy, onMount } from 'svelte';
  import Loader from 'lucide-svelte/icons/loader-circle';
  import Download from 'lucide-svelte/icons/download';
  import Lock from 'lucide-svelte/icons/lock';
  import { explorerFilter, visualQuery, photoSearchMatches, photoSearchMode } from '$lib/memoriesStore';
  import { getPhotoSearchStatus, pausePhotoSearch, photoSearchSetup, startPhotoSearch, type SetupStatus } from '$lib/photoSearchSetup';
  import { safeInvoke } from '$lib/tauri';
  import { currentView } from '$lib/stores';
  import type { ExplorerData } from '$lib/types';

  function searchMessage(error: string) {
    if (/database is (?:locked|busy)/i.test(error)) return 'Photo search is busy updating. Try again in a moment.';
    if (/prepare photo search/i.test(error)) return 'Set up photo search for this archive before searching.';
    if (/model setup failed|download|network/i.test(error)) return 'Couldn’t set up the search model. Check your connection and try again.';
    if (/disk full|no space/i.test(error)) return 'Free up some disk space and try again.';
    return 'Photo search couldn’t finish. Try again or reopen this archive.';
  }

  export let archive: ExplorerData;
  $: archiveKey = archive.mediaBasePath;

  export let preview = '';
  let cycle = 0;
  let rotation: ReturnType<typeof setInterval>;
  $: examples = complete && indexed ? setup?.summary?.suggestions ?? [] : [];
  $: preview = open && !$explorerFilter.searchQuery && examples.length ? examples[cycle % examples.length] : '';
  $: {
    clearInterval(rotation);
    if (open && examples.length && !prefersReducedMotion.current) rotation = setInterval(() => cycle++, 5000);
  }

  interface Query {
    id: string;
    phrase: string;
    indexed: number;
    complete: boolean;
  }

  export let label = 'AI Search';
  export let panel = false;
  export let ready = false;
  export let fitMenu: (menu: HTMLElement) => { destroy: () => void };
  $: open = $photoSearchMode;
  let status: SetupStatus | undefined;
  let checking = false;
  let querying = false;
  let queued = false;
  let searchError = '';
  let timer: ReturnType<typeof setTimeout>;
  let target: Query | undefined;
  let lastSent: Query | undefined;
  let lastRefresh = 0;
  let disposed = false;
  let cachedId = '';
  const results = new Map<string, ReadonlyMap<string, number>>();

  $: setup = $photoSearchSetup?.archiveKey === archiveKey ? $photoSearchSetup : null;
  $: phase = setup?.phase;
  $: otherBusy = !setup && ['starting', 'running', 'pausing'].includes($photoSearchSetup?.phase ?? '');
  $: progress = setup?.progress;
  $: busy = phase === 'starting' || phase === 'running' || phase === 'pausing';
  $: complete = phase === 'done';
  $: indexed = setup?.summary?.indexed ?? (progress?.stage === 'indexing' ? progress.indexed : 0);
  $: hasModel = progress?.stage === 'indexing' || status?.baseReady;
  $: downloadSize = Math.ceil((status ? status.total - status.downloaded : 156_000_000) / 1_000_000);
  $: resumable = phase === 'paused' || phase === 'error' || (status?.savedIndex && !status.completedIndex)
    || (status && status.downloaded > 0 && !status.baseReady);
  $: indexId = open && (indexed > 0 || setup?.metadataReady) ? setup?.id : undefined;
  $: schedule(indexId, open && $visualQuery ? JSON.stringify($visualQuery) : '', indexed, complete);
  $: ready = complete && indexed > 0;
  $: percent = progress?.total ? Math.round(100 * progress.completed / progress.total) : 0;
  $: label = ready || (!phase && status?.completedIndex && status.baseReady) ? 'AI Search'
    : busy ? (progress?.stage === 'downloading' || (!progress && !hasModel) ? 'Downloading' : 'Indexing') + ' · ' + percent + '%'
    : resumable ? 'AI Search · Resume' : status?.baseReady ? 'AI Search · Index' : 'AI Search · Setup';
  $: if ((!panel || $currentView !== 'memories') && setup && phase === 'running' && progress?.stage === 'downloading') {
    pausePhotoSearch(setup.id);
  }
  $: if (ready && !searchError) panel = false;
  $: if (searchError) panel = true;
  onMount(() => { void readStatus(true); });
  $: if (phase === 'paused' || phase === 'error' || phase === 'done') void readStatus(false);

  async function readStatus(restore: boolean) {
    if (checking) return;
    checking = true;
    try {
      const next = await getPhotoSearchStatus(archiveKey);
      if (disposed) return;
      status = next;
      if (restore && panel && next.baseReady && !otherBusy && !next.savedIndex && !setup) {
        enable();
      } else if (restore && open && !otherBusy && next.completedIndex && next.baseReady
          && $photoSearchSetup?.archiveKey !== archiveKey) {
        startPhotoSearch(archive, false);
      }
    } catch {
      // Setup can still verify and install the model if the status read fails.
    } finally {
      checking = false;
    }
  }

  export function toggle() {
    if (ready) {
      panel = false;
      photoSearchMode.update(value => !value);
      return;
    }
    panel = !panel;
    if (panel && !busy && status?.baseReady && !otherBusy && !resumable) {
      enable();
    }
  }

  function enable() {
    photoSearchMode.set(true);
    startPhotoSearch(archive, !status?.baseReady);
  }

  export function submit() {
    if (target) void runQuery();
  }

  function schedule(id: string | undefined, query: string, count: number, isComplete: boolean) {
    clearTimeout(timer);
    const phrase = query;
    const changed = target?.phrase !== phrase || target?.id !== id;
    if (changed) {
      searchError = '';
    }
    if (!id || !phrase) {
      target = undefined;
      lastSent = undefined;
      photoSearchMatches.set(null);
      return;
    }
    if (cachedId !== id) {
      cachedId = id;
      results.clear();
    }
    target = { id, phrase, indexed: count, complete: isComplete };
    const cached = isComplete ? results.get(phrase) : undefined;
    if (cached) {
      lastSent = target;
      photoSearchMatches.set({ archive: archiveKey, phrase, ranks: cached });
      return;
    }
    timer = setTimeout(runQuery, changed ? 110 : isComplete ? 0 : Math.max(0, 850 - (performance.now() - lastRefresh)));
  }

  async function runQuery() {
    clearTimeout(timer);
    if (querying) {
      queued = true;
      return;
    }
    const request = target;
    if (!request || (lastSent?.id === request.id && lastSent.phrase === request.phrase
        && lastSent.indexed === request.indexed && lastSent.complete === request.complete)) return;

    lastSent = request;
    lastRefresh = performance.now();
    querying = true;
    try {
      const filters = JSON.parse(request.phrase);
      const ids = await safeInvoke<string[]>('search_photo_content', { id: request.id, query: filters.phrase, filters });
      if (disposed || target?.id !== request.id || target.phrase !== request.phrase) return;
      const ranked = new Map(ids.map((id, rank) => [id, rank]));
      if (request.complete) {
        if (results.size >= 20) {
          const oldest = results.keys().next();
          if (!oldest.done) results.delete(oldest.value);
        }
        results.set(request.phrase, ranked);
      }
      photoSearchMatches.set({ archive: archiveKey, phrase: request.phrase, ranks: ranked });
      searchError = '';
    } catch (error) {
      if (!disposed && target?.id === request.id && target.phrase === request.phrase) {
        searchError = String(error);
        lastSent = undefined;
        photoSearchMatches.set(null);
      }
    } finally {
      querying = false;
      if (!disposed && queued) {
        queued = false;
        void runQuery();
      }
    }
  }

  const mb = (bytes: number) => (bytes / 1_000_000).toLocaleString(undefined, { maximumFractionDigits: 1 });

  onDestroy(() => {
    disposed = true;
    if (setup && busy && progress?.stage !== 'indexing') pausePhotoSearch(setup.id);
    clearInterval(rotation);
    clearTimeout(timer);
    photoSearchMatches.set(null);
  });
</script>

{#if panel}
    <section use:fitMenu id="photo-content-search" aria-label="Photo content search" class="content">
      {#if !complete && !busy && indexed === 0}
        <div class="setup-row">
          <div>
            <h3>Search by what’s in the photo</h3>
            <p>Search scenes, captions, comments and places together.</p>
            <p class="privacy"><Lock size={12} /> Photos and searches stay on this device.</p>
          </div>
          <button type="button" class="btn btn-primary btn-sm" disabled={checking && !status && !resumable} on:click={enable}>
            {#if !hasModel}<Download size={14} />{/if}
            {#if phase === 'error'}Retry setup{:else if resumable}Resume setup{:else if hasModel}Index this archive{:else}Download models and index · {downloadSize} MB{/if}
          </button>
        </div>
        {#if otherBusy}
          <p class="hint">Starting here pauses setup for the other archive.</p>
        {:else if $explorerFilter.searchQuery}
          <p class="hint">Text and filters work locally. Visual matches appear as photos are indexed.</p>
        {:else if !hasModel && !resumable}
          <p class="hint">One-time download. You can keep browsing while your photos are indexed.</p>
        {/if}
      {/if}

      {#if (phase === 'paused' || phase === 'error') && indexed > 0}
        <button type="button" class="btn btn-secondary btn-sm" on:click={enable}>{phase === 'paused' ? 'Resume indexing' : 'Retry indexing'}</button>
      {:else if complete && !indexed}
        <p class="status" role="status">
          No readable photos were found in this archive.
        </p>
      {/if}

      {#if busy || phase === 'paused' && progress}
        <div class="index-progress">
          <div>
            <p class="progress-label" role="status">
              {#if phase === 'paused'}Setup paused
              {:else if phase === 'pausing'}Pausing setup…
              {:else if progress?.stage === 'downloading'}Downloading model · {mb(progress.completed)} of {mb(progress.total)} MB
              {:else if progress?.stage === 'indexing'}Indexing photos · {progress.completed.toLocaleString()} of {progress.total.toLocaleString()} memories{progress.device ? " · " + progress.device.toUpperCase() : ""}
              {:else}<span class="preparing"><Loader size={16} /> Preparing photo search…</span>{/if}
            </p>
            {#if progress}
              <WorkProgress label="Photo search setup progress" stage={progress.stage} fresh={progress.stage === 'indexing' ? progress : undefined} done={progress.completed} total={progress.total} unit={progress.stage === 'downloading' ? 'bytes left' : 'memories left'} />
            {/if}
          </div>
          {#if busy}
            <button type="button" class="btn btn-secondary btn-sm" disabled={phase === 'pausing' || !setup}
              on:click={() => setup && pausePhotoSearch(setup.id)}>Pause</button>
          {/if}
        </div>
        <p class="hint">
          {#if phase === 'paused'}Progress saved. Resume when you’re ready.
          {:else if indexed > 0}
            {indexed.toLocaleString()} memories searchable so far. Results update as indexing continues.
          {:else if $explorerFilter.searchQuery}
            Text and filters work locally. Visual matches appear as photos are indexed.
          {:else}
            {progress?.stage === 'downloading' ? 'Closing this panel pauses the download.' : 'You can close this panel and keep browsing.'}
          {/if}
        </p>
      {/if}
      {#if setup?.error || searchError}
        <p class="error" role="alert">{searchMessage(setup?.error || searchError)}</p>
      {/if}
    </section>
{/if}

<style>
  .content {
    display: grid;
    gap: 10px;
    position: absolute;
    z-index: 100;
    width: 370px;
    overflow: auto;
    overscroll-behavior: contain;
    box-shadow: 0 10px 25px #0008;
    padding: 12px 14px;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-md);
    background: var(--bg-main);
  }
  .setup-row, .index-progress {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px 12px;
  }
  .setup-row { justify-content: space-between; }
  h3 { margin: 0 0 4px; color: var(--text-main); font-size: 0.94rem; }
  p { margin: 0; }
  .setup-row p { color: var(--text-secondary); font-size: 0.8125rem; }
  .setup-row .privacy { display: flex; align-items: center; gap: 6px; margin-top: 5px; font-size: 0.75rem; }
  .status, .hint, .progress-label, .error { font-size: 0.75rem; }
  .status, .hint { color: var(--text-secondary); }
  .preparing { display: inline-flex; align-items: center; gap: 9px; font-weight: 600; }
  .preparing :global(svg) { color: var(--status-info); }
  @media (prefers-reduced-motion: no-preference) {
    .preparing :global(svg) { animation: spin 900ms linear infinite; }
  }
  @keyframes spin { to { transform: rotate(360deg); } }
  .progress-label { color: var(--text-main); }
  .index-progress { padding: 12px; background: var(--bg-card); border-radius: var(--radius-md); gap: 16px; }
  .index-progress > div { flex: 1 1 260px; }
  .content .btn { justify-self: start; align-self: center; justify-content: center; min-height: 36px; padding: 8px 14px; width: fit-content; }
  .progress-label { font-size: 14px; line-height: 1.5; font-variant-numeric: tabular-nums; }
  .error { color: var(--status-error); }
</style>
