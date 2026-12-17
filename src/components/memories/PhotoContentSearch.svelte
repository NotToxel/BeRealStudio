<script lang="ts">
  import WorkProgress from "./WorkProgress.svelte";
  import { slide } from "svelte/transition";
  import { prefersReducedMotion } from "svelte/motion";
  import { onDestroy, tick } from 'svelte';
  import Loader from 'lucide-svelte/icons/loader-circle';
  import Download from 'lucide-svelte/icons/download';
  import Lock from 'lucide-svelte/icons/lock';
  import { explorerFilter, visualQuery, photoSearchMatches } from '$lib/memoriesStore';
  import { getPhotoSearchStatus, pausePhotoSearch, photoSearchSetup, startPhotoSearch, type SetupStatus } from '$lib/photoSearchSetup';
  import { safeInvoke } from '$lib/tauri';
  import type { ExplorerMemory } from '$lib/types';

  function searchMessage(error: string) {
    if (/database is (?:locked|busy)/i.test(error)) return 'Photo search is busy updating. Try again in a moment.';
    if (/prepare photo search/i.test(error)) return 'Set up photo search for this archive before searching.';
    if (/model setup failed|download|network/i.test(error)) return 'Couldn’t set up the search model. Check your connection and try again.';
    if (/disk full|no space/i.test(error)) return 'Free up some disk space and try again.';
    return 'Photo search couldn’t finish. Try again or reopen this archive.';
  }

  export let archiveKey: string;
  export let memories: ExplorerMemory[];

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

  export let open = false;
  let status: SetupStatus | undefined;
  let checking = false;
  let querying = false;
  let queued = false;
  let searching = false;
  let searchError = '';
  export let input: HTMLInputElement | undefined;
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
  $: hasModel = progress?.stage === 'indexing' || (status && status.downloaded >= status.total);
  $: downloadSize = Math.ceil((status ? status.total - status.downloaded : 156_000_000) / 1_000_000);
  $: resumable = phase === 'paused' || phase === 'error' || (status?.savedIndex && !status.completedIndex)
    || (status && status.downloaded > 0 && !status.baseReady);
  $: indexId = open && indexed > 0 ? setup?.id : undefined;
  $: schedule(indexId, open && $visualQuery ? JSON.stringify($visualQuery) : '', indexed, complete);
  $: if (open) void readStatus(true);
  $: if (phase === 'paused' || phase === 'error' || phase === 'done') void readStatus(false);

  async function readStatus(restore: boolean) {
    if (checking) return;
    checking = true;
    try {
      const next = await getPhotoSearchStatus(archiveKey);
      if (disposed) return;
      status = next;
      if (restore && open && !otherBusy && next.completedIndex && next.baseReady
          && $photoSearchSetup?.archiveKey !== archiveKey) {
        startPhotoSearch(archiveKey, memories, false);
      }
    } catch {
      // Setup can still verify and install the model if the status read fails.
    } finally {
      checking = false;
    }
  }

  async function enable() {
    startPhotoSearch(archiveKey, memories);
    await tick();
    input?.focus();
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
      searching = false;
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
      searching = false;
      return;
    }
    searching = true;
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
      } else if (target?.id === request.id && target.phrase === request.phrase) {
        searching = false;
      }
    }
  }

  async function tryExample(example: string) {
    explorerFilter.update(filter => ({ ...filter, searchQuery: example }));
    if (!busy && !complete && indexed === 0) return;
    await tick();
    void runQuery();
    input?.focus();
  }

  const mb = (bytes: number) => (bytes / 1_000_000).toLocaleString(undefined, { maximumFractionDigits: 1 });

  onDestroy(() => {
    disposed = true;
    clearInterval(rotation);
    clearTimeout(timer);
    photoSearchMatches.set(null);
  });
</script>

{#if open}
    <section transition:slide={{ duration: prefersReducedMotion.current ? 0 : 220 }} id="photo-content-search" aria-label="Photo content search" class="content">
      {#if !complete && !busy && indexed === 0}
        <div class="setup-row">
          <div>
            <h3>Search by what’s in the photo</h3>
            <p>Search scenes, captions, comments and places together.</p>
            <p class="privacy"><Lock size={12} /> Photos and searches stay on this device.</p>
          </div>
          <button type="button" class="btn btn-primary btn-sm" disabled={checking && !status && !resumable} on:click={enable}>
            {#if !hasModel}<Download size={14} />{/if}
            {#if resumable}Resume setup{:else if hasModel}Index this archive{:else if status?.baseReady}Download GPU model · {downloadSize} MB{:else}Download models and index · {downloadSize} MB{/if}
          </button>
        </div>
        {#if otherBusy}
          <p class="hint">Starting here pauses setup for the other archive.</p>
        {:else if $explorerFilter.searchQuery}
          <p class="hint">Your search will start when the first photos are ready.</p>
        {:else if !hasModel && !resumable}
          <p class="hint">One-time download. You can keep browsing while your photos are indexed.</p>
        {/if}
      {/if}

      {#if (phase === 'paused' || phase === 'error') && indexed > 0}
        <button type="button" class="btn btn-secondary btn-sm" on:click={enable}>{phase === 'paused' ? 'Resume indexing' : 'Retry indexing'}</button>
      {:else if complete || searching}
        <p class="status" role="status">
          {#if searching}Searching indexed photos…
          {:else if indexed}{indexed.toLocaleString()} memories indexed{#if setup?.summary?.skipped} · {setup.summary.skipped.toLocaleString()} unavailable{/if}
          {:else}No readable photos were found in this archive.{/if}
        </p>
        {#if complete && !searching && status?.baseReady && downloadSize > 0}
          <button type="button" class="btn btn-secondary btn-sm gpu-upgrade" on:click={enable}>
            <Download size={14} /> Download GPU model · {downloadSize} MB
          </button>
        {/if}
      {/if}
      {#if preview}
        <div class="examples" transition:slide={{ duration: prefersReducedMotion.current ? 0 : 160 }}>
          <span>Try searching</span>
          {#each examples as example}
            <button type="button" on:click={() => tryExample(example)}>{example}</button>
          {/each}
        </div>
      {/if}

      {#if busy}
        <div class="index-progress">
          <div>
            <p class="progress-label" role="status">
              {#if phase === 'pausing'}Pausing setup…
              {:else if progress?.stage === 'downloading'}Downloading model · {mb(progress.completed)} of {mb(progress.total)} MB
              {:else if progress?.stage === 'indexing'}Indexing photos · {progress.completed.toLocaleString()} of {progress.total.toLocaleString()} memories{progress.device ? " · " + progress.device.toUpperCase() : ""}
              {:else}<span class="preparing"><Loader size={16} /> Preparing photo search…</span>{/if}
            </p>
            {#if progress}
              <WorkProgress label="Photo search setup progress" stage={progress.stage} fresh={progress.stage === 'indexing' ? progress : undefined} done={progress.completed} total={progress.total} unit={progress.stage === 'downloading' ? 'bytes left' : 'memories left'} />
            {/if}
          </div>
          <button type="button" class="btn btn-secondary btn-sm" disabled={phase === 'pausing' || !setup}
            on:click={() => setup && pausePhotoSearch(setup.id)}>Pause</button>
        </div>
        <p class="hint">
          {#if indexed > 0}
            {indexed.toLocaleString()} memories searchable so far. Results update as indexing continues.
          {:else if $explorerFilter.searchQuery}
            Your search will start when the first photos are ready.
          {:else}
            You can close this panel and keep browsing.
          {/if}
        </p>
      {:else if phase === 'paused'}
        <p class="hint" role="status">
          Progress saved. {#if progress?.stage === 'indexing'}{progress.total - progress.completed} memories left.{/if}{#if indexed > 0} You can search {indexed.toLocaleString()} indexed memories while paused.{/if}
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
    width: 100%;
    padding: 12px 14px;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-md);
    background: var(--bg-main);
  }
  .setup-row, .examples, .index-progress {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px 12px;
  }
  .setup-row { justify-content: space-between; }
  .gpu-upgrade { justify-self: start; }
  h3 { margin: 0 0 4px; color: var(--text-main); font-size: 0.94rem; }
  p { margin: 0; }
  .setup-row p { color: var(--text-secondary); font-size: 0.8125rem; }
  .setup-row .privacy { display: flex; align-items: center; gap: 6px; margin-top: 5px; font-size: 0.75rem; }
  .examples { gap: 6px; color: var(--text-secondary); font-size: 0.75rem; }
  .examples button {
    min-height: 26px;
    padding: 2px 8px;
    border: 1px solid var(--border-medium);
    border-radius: var(--radius-full);
    color: var(--text-main);
  }
  .examples button:hover { background: var(--bg-card-hover); }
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
