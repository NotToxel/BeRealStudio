<script lang="ts">
  import { exportStamp } from '$lib/exportDefaults';
  import { withDeadline } from "$lib/jobCancellation";
  import type { ProcessingResult } from '$lib/types';
  import {
    currentView,
    activeError,
    activeFeature,
    recapperConfig,
    recapPhotos,
    startNewRecap,
    recapFolderRefresh,
    completion,
    getPreferredRecapInputFolder,
    getSensibleRecapOutputPath,
  } from '$lib/stores';
  import { convertFileSrc, exportDebugLog, isTauri, showInFolder, openFile } from '$lib/tauri';
  import AlertTriangle from 'lucide-svelte/icons/triangle-alert';
  import CheckCircle from 'lucide-svelte/icons/circle-check';
  import FolderOpen from 'lucide-svelte/icons/folder-open';
  import Play from 'lucide-svelte/icons/play';
  import RotateCcw from 'lucide-svelte/icons/rotate-ccw';
  import Download from 'lucide-svelte/icons/download';
  import Film from 'lucide-svelte/icons/film';
  import Camera from 'lucide-svelte/icons/camera';
  import History from 'lucide-svelte/icons/history';
  import LogConsole from '$components/LogConsole.svelte';
  import JobWorkspace from '$components/JobWorkspace.svelte';
  import RecapPreview from '$components/RecapPreview.svelte';

  $: result = $completion?.result;
  $: isRecapper = $completion?.type === 'recapper';
  $: hasIssues = Boolean(result?.errors.length || result?.filesSkipped);
  $: hasOutput = Boolean(result && (isRecapper
    ? result.entriesProcessed
    : result.filesConverted + result.combinedCreated + result.reversedCreated
      + (result.motionPhotosCreated ?? 0) + (result.livePhotosCreated ?? 0)));
  $: outputPath = hasOutput ? result?.outputPath : undefined;
  $: previewUrl = isRecapper && outputPath
    ? (isTauri() ? convertFileSrc(outputPath) : outputPath)
    : undefined;

  let outputActionError = "";

  async function handleOpenOutput() {
    if (outputPath) {
      try {
        outputActionError = "";
        await withDeadline(showInFolder(outputPath), 5000, "The file manager did not respond.");
      } catch (e) {
        outputActionError = 'Could not open the output folder. Check that it still exists.';
        console.error('Failed to open output path:', e);
      }
    }
  }

  async function handlePlayVideo() {
    if (outputPath) {
      try {
        outputActionError = "";
        await withDeadline(openFile(outputPath), 5000, "The video player did not respond.");
      } catch (e) {
        console.error('Failed to launch video player:', e);
        outputActionError = 'Could not play the video. Opening its folder instead.';
        try {
          await withDeadline(showInFolder(outputPath), 5000, "The file manager did not respond.");
        } catch {
          outputActionError = 'Could not open the video or its folder. Check whether the output was moved.';
        }
      }
    }
  }

  let logPath = '';
  let exporting = false;
  async function handleExportLogs() {
    if (exporting) return;
    exporting = true;
    logPath = '';
    try {
      const defaultName = `BeReal_Studio_Debug_${exportStamp()}.log`;
      logPath = await exportDebugLog(defaultName);
    } catch (e) {
      activeError.set({ title: 'Log export failed', message: 'Could not save the diagnostic log.', details: String(e) });
    } finally {
      exporting = false;
    }
  }

  function handleOpenRecapper() {
    startNewRecap();
    recapPhotos.set([]);
    if (outputPath && result) {
      $recapperConfig.inputFolder = getPreferredRecapInputFolder(outputPath, result.combinedCreated > 0, result.reversedCreated > 0);
      $recapperConfig.dateRangeStart = undefined;
      $recapperConfig.dateRangeEnd = undefined;
      if (!$recapperConfig.outputPath) {
        $recapperConfig.outputPath = getSensibleRecapOutputPath($recapperConfig.inputFolder);
      }
      recapFolderRefresh.update((revision) => revision + 1);
    }
    activeFeature.set('recapper');
    currentView.set('recapper-config');
  }
</script>

{#if outputActionError}
  <p class="text-rose-400 text-sm" role="alert">{outputActionError}</p>
{/if}

<JobWorkspace finished={Boolean(result)} showAside={Boolean(result)}>
  {#if !result}
    <div class="card celebration-card">
      <div class="celebrate-text">
        <h1 class="title-lg font-bold text-white">No completed job</h1>
        <p class="text-secondary subtitle">Open Activity to see your recent jobs and exports.</p>
      </div>
      <button type="button" class="btn btn-secondary btn-sm" on:click={() => currentView.set('activity')}>
        <History size={14} />
        <span>View Activity</span>
      </button>
    </div>
  {:else}
  <div class="card celebration-card" class:celebration-card-purple={isRecapper} class:celebration-card-warning={hasIssues || !hasOutput}>
    <div class="badge-icon-wrap" class:badge-icon-purple={isRecapper}>
      {#if hasIssues || !hasOutput}
        <AlertTriangle size={36} class="text-amber-400" />
      {:else}
        <CheckCircle size={36} class={isRecapper ? 'text-purple-400' : 'text-emerald-400'} />
      {/if}
    </div>

    <div class="celebrate-text">
      <h1 class="title-lg font-bold text-white">
        {hasIssues ? 'Processing finished with issues' : !hasOutput ? 'No files generated' : isRecapper ? 'Recap Video Generated' : 'Photo Processing Complete'}
      </h1>
      <p class="text-secondary subtitle">
        {#if hasIssues}
          {result.filesSkipped} skipped · {result.errors.length} {result.errors.length === 1 ? 'error' : 'errors'}
        {:else if !hasOutput}
          No files matched the selected filters.
        {:else if result.unchanged}
          {result.outputsWritten ?? 0} saved · {result.unchanged} unchanged
        {:else if isRecapper}
          Your recap MP4 is ready to play.
        {:else}
          Your photo exports are ready to open.
        {/if}
      </p>
    </div>

    <div class="actions-row">
      {#if isRecapper}
        {#if outputPath}
        <button type="button" class="btn btn-accent-violet btn-sm" on:click={handlePlayVideo}>
          <Play size={14} />
          <span>Open in video player</span>
        </button>

        <button type="button" class="btn btn-secondary btn-sm" on:click={handleOpenOutput}>
          <FolderOpen size={14} />
          <span>Show in folder</span>
        </button>

        {/if}
        <button type="button" class="btn btn-secondary btn-sm" on:click={() => currentView.set('recapper-config')}>
          <RotateCcw size={14} />
          <span>Create another recap</span>
        </button>
      {:else}
        {#if outputPath}
        <button type="button" class="btn btn-primary btn-sm" on:click={handleOpenOutput}>
          <FolderOpen size={14} />
          <span>Open output folder</span>
        </button>

        <button type="button" class="btn btn-accent-violet btn-sm" on:click={handleOpenRecapper}>
          <Film size={14} />
          <span>Create recap video</span>
        </button>

        {/if}
        <button type="button" class="btn btn-secondary btn-sm" on:click={() => currentView.set('toolkit-config')}>
          <Camera size={14} />
          <span>Process more photos</span>
        </button>
      {/if}

      <button type="button" class="btn btn-secondary btn-sm" on:click={() => currentView.set('activity')}>
        <History size={14} />
        <span>View activity history</span>
      </button>

      <button type="button" class="btn btn-secondary btn-sm" on:click={() => currentView.set('home')}>
        <RotateCcw size={14} />
        <span>Return to Home</span>
      </button>

      <button type="button" class="btn btn-ghost btn-sm" disabled={exporting} on:click={handleExportLogs}>
        <Download size={14} />
        <span>{exporting ? 'Exporting…' : 'Export log'}</span>
      </button>
    </div>
    {#if logPath}<p class="log-path" role="status">Log saved to {logPath}</p>{/if}
  </div>

  {#if !previewUrl}
    {@render summaryMetrics(result)}
  {/if}
  {/if}
  <svelte:fragment slot="aside">
    {#if previewUrl}
      {#key previewUrl}
        <RecapPreview videoUrl={previewUrl} frame={$completion?.recapPreview} />
      {/key}
    {:else if result}
      <LogConsole logs={$completion?.logs ?? []} maxHeight="clamp(240px, 48vh, 640px)" />
    {/if}
  </svelte:fragment>
  <svelte:fragment slot="footer">
    {#if previewUrl && result}
      {@render summaryMetrics(result)}
      <LogConsole logs={$completion?.logs ?? []} />
    {/if}
  </svelte:fragment>
</JobWorkspace>

{#snippet summaryMetrics(result: ProcessingResult)}
  <div class="metrics-grid">
    <div class="metric-card card">
      <div class="metric-head">
        <Camera size={16} class="text-amber-400" />
        <span class="text-secondary">{isRecapper ? 'Source images' : 'Processed memories'}</span>
      </div>
      <strong class="metric-val">{result.entriesProcessed}</strong>
    </div>

    {#if !isRecapper}
      <div class="metric-card card">
        <div class="metric-head">
          <Camera size={16} class="text-amber-400" />
          <span class="text-secondary">{result.outputsWritten == null ? 'Files converted' : 'Outputs saved'}</span>
        </div>
        <strong class="metric-val">{result.outputsWritten ?? result.filesConverted}</strong>
        {#if result.unchanged}
          <span class="text-muted text-xs">{result.unchanged} unchanged</span>
        {:else if result.combinedCreated || result.reversedCreated}
          <span class="text-muted text-xs">{result.combinedCreated + result.reversedCreated} composites</span>
        {/if}
      </div>
    {/if}

    {#if outputPath}
      <div class="metric-card output-metric card">
        <div class="metric-head">
          <FolderOpen size={16} class="text-sky-400" />
          <span class="text-secondary">{isRecapper ? 'Video file' : 'Output folder'}</span>
        </div>
        <strong class="metric-val path-val text-sky-400" title={outputPath}>{outputPath}</strong>
      </div>
    {/if}
  </div>

  {#if result.errors.length}
    <details class="metric-card card">
      <summary class="studio-disclosure">Processing errors ({result.errors.length})</summary>
      <ul class="text-secondary">
        {#each result.errors as error}
          <li>{error}</li>
        {/each}
      </ul>
    </details>
  {/if}
{/snippet}

<style>
  .celebration-card {
    display: flex;
    align-items: center;
    gap: 20px;
    background: #111116;
    border: 1px solid rgba(52, 211, 153, 0.3);
    padding: 24px 28px;
    border-radius: var(--radius-lg);
    flex-wrap: wrap;
  }

  .celebration-card-purple {
    border-color: rgba(168, 85, 247, 0.35);
  }

  .celebration-card-warning {
    border-color: rgb(245 158 11 / 32%);
  }

  .log-path { overflow-wrap: anywhere; user-select: text; font-size: var(--type-support); }
  details ul {
    max-height: min(32vh, 280px);
    overflow: auto;
    overscroll-behavior: contain;
    user-select: text;
    margin: 8px 0 0;
    padding-left: 20px;
    overflow-wrap: anywhere;
  }

  .badge-icon-wrap {
    width: 60px;
    height: 60px;
    border-radius: 50%;
    background: rgba(52, 211, 153, 0.12);
    border: 1px solid rgba(52, 211, 153, 0.3);
    display: flex;
    align-items: center;
    justify-content: center;
    flex: none;
  }

  .badge-icon-purple {
    background: rgba(168, 85, 247, 0.15);
    border-color: rgba(168, 85, 247, 0.4);
    box-shadow: 0 0 20px rgba(168, 85, 247, 0.25);
  }

  .celebrate-text {
    display: flex;
    flex-direction: column;
    gap: 6px;
    flex: 1;
    min-width: min(100%, 220px);
  }



  .subtitle {
    font-size: var(--type-control);
    line-height: 1.5;
  }

  .actions-row {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }

  .metrics-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 16px;
  }

  .metric-card {
    display: flex;
    flex-direction: column;
    gap: 8px;
    background: #111116;
    padding: 16px 20px;
  }

  .output-metric {
    grid-column: 1 / -1;
  }

  .metric-head {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: var(--type-support);
    font-weight: 500;
  }

  .metric-val {
    font-size: 22px;
    font-variant-numeric: tabular-nums;
  }

  .path-val {
    font-size: var(--type-control);
    overflow-wrap: anywhere;
  }

  .text-xs {
    font-size: var(--type-caption);
  }

  @media (max-width: 768px) {
    .metrics-grid {
      grid-template-columns: 1fr;
    }
  }
</style>
