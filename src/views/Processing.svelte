<script lang="ts">
  import { onMount } from "svelte";
  import { withDeadline } from "$lib/jobCancellation";
  import { requestJobCancellation } from '$lib/jobCancellation';
  import {
    currentView,
    activeFeature,
    progressState,
    liveLogs,
    isProcessing,
    toolkitConfig,
    recapperConfig,
    activeJobs,
    cancellingJobs,
    recapRenderPreviews,
  } from '$lib/stores';
  import { cancelToolkit, cancelRecapper, showInFolder } from '$lib/tauri';
  import Modal from '$components/Modal.svelte';
  import XCircle from 'lucide-svelte/icons/circle-x';
  import Loader2 from 'lucide-svelte/icons/loader-circle';
  import Minimize2 from 'lucide-svelte/icons/minimize-2';
  import FolderOpen from 'lucide-svelte/icons/folder-open';
  import ExternalLink from 'lucide-svelte/icons/external-link';
  import AlertTriangle from 'lucide-svelte/icons/triangle-alert';
  import Trash2 from 'lucide-svelte/icons/trash-2';
  import Check from 'lucide-svelte/icons/check';
  import ProgressBar from '$components/ProgressBar.svelte';
  import LogConsole from '$components/LogConsole.svelte';
  import JobWorkspace from '$components/JobWorkspace.svelte';
  import RecapPreview from '$components/RecapPreview.svelte';
  import { preloadView } from '$lib/viewLoaders';
  import { processingStageLabel } from '$lib/processingStages';

  $: job = $activeJobs.find(item => item.id === $progressState.jobId);
  $: pending = job ? $cancellingJobs.has(job.id) : false;
  $: isRecapper = (job?.type ?? $activeFeature) === 'recapper';
  $: currentOutputPath = job?.outputPath ?? (isRecapper ? $recapperConfig.outputPath : $toolkitConfig.outputPath);

  let showCancelModal = false;
  let now = Date.now();
  let lastProgressAt = now;
  $: if ($progressState) lastProgressAt = Date.now();
  onMount(() => {
    preloadView('complete');
    const timer = setInterval(() => now = Date.now(), 1000);
    return () => clearInterval(timer);
  });
  let cancellationError = '';

  function handleCancelClick() {
    cancellationError = '';
    if (isRecapper) {
      void handleConfirmCancel(true);
    } else {
      showCancelModal = true;
    }
  }

  async function handleConfirmCancel(deleteFiles: boolean) {
    showCancelModal = false;
    if (!$isProcessing) return;
    if (job) {
      cancellationError = await requestJobCancellation(job.id, deleteFiles);
      return;
    }
    try {
      await (isRecapper ? cancelRecapper() : cancelToolkit());
    } catch (e) {
      console.warn('Cancellation request failed:', e);
    }
  }

  function handleRunInBackground() {
    currentView.set(isRecapper ? 'recapper-config' : 'toolkit-config');
  }

  let outputActionError = "";

  async function handleOpenOutputFolder() {
    if (currentOutputPath) {
      try {
        outputActionError = "";
        await withDeadline(showInFolder(currentOutputPath), 5000, "The file manager did not respond.");
      } catch (e) {
        outputActionError = 'Could not open the destination. It may become available when saving finishes.';
        console.warn('Failed to open destination folder:', e);
      }
    }
  }
</script>

{#if outputActionError}
  <p class="text-rose-400 text-sm" role="alert">{outputActionError}</p>
{/if}

<JobWorkspace photoProcessing={!isRecapper}>
  <div class="header card">
    <div class="spinner-group">
      <div class="loader-wrap" class:loader-wrap-purple={isRecapper}>
        {#if $isProcessing}
          <Loader2 size={32} class="animate-spin {isRecapper ? 'text-purple-400' : 'text-amber-400'}" />
        {:else}
          <Check size={32} class={isRecapper ? 'text-purple-400' : 'text-amber-400'} />
        {/if}
      </div>
      <div class="title-info">
        <div class="stage-row">
          <h1 class="title-md font-bold text-white">
            {!$isProcessing ? 'No Operation Running' : $progressState.stage === 'Starting' ? 'Starting Job…' : $progressState.stage === 'Publishing' ? 'Saving Output…' : !isRecapper ? 'Processing Photos…' : 'Generating Recap Video…'}
          </h1>
          <span class="badge {isRecapper ? 'badge-purple' : 'badge-yellow'}" role="status">{processingStageLabel($progressState.stage)}</span>
        </div>
        {#if $progressState.total > 0}
          <p class="text-secondary text-sub">
            {$progressState.current} of {$progressState.total} {$progressState.stage === 'EncodingVideo' ? 'frames' : 'items'} processed
          </p>
        {/if}
      </div>
    </div>

    <div class="actions-group">
      <button type="button" class="btn btn-secondary btn-sm" on:click={handleRunInBackground} title="Continue working while processing runs in background">
        <Minimize2 size={14} />
        <span>{$isProcessing ? 'Run in Background' : 'Return to Configuration'}</span>
      </button>

      <button type="button" class="btn btn-danger btn-sm" on:click={handleCancelClick} disabled={!$isProcessing || pending || $progressState.stage === "Publishing" || $progressState.stage === "Starting"}>
        <XCircle size={14} />
        <span>{pending ? 'Cancelling…' : 'Cancel Operation'}</span>
      </button>
    </div>
  </div>

  {#if $isProcessing && (pending || now - lastProgressAt > 30000)}
    <p class="text-secondary text-sm" role="status">
      {pending ? 'Waiting for the current step to stop safely.' : 'No recent progress update. You can leave this screen while the job continues.'}
    </p>
  {/if}

  {#if cancellationError}
    <p class="text-rose-400 text-sm" role="alert">{cancellationError}</p>
  {/if}

  <Modal bind:open={showCancelModal} title="Cancel Photo Processing?" maxWidth="460px">
    <svelte:fragment slot="title">
      <div class="modal-head-row">
        <AlertTriangle size={20} class="text-amber-400" />
        <h3 class="title-sm font-bold text-white">Cancel Photo Processing?</h3>
      </div>
    </svelte:fragment>

    <div class="modal-body-content">
      <p class="text-secondary text-sm">
        After processing stops, choose whether to keep the files generated by this job.
      </p>
      <div class="dest-preview-box tabular-nums text-xs text-muted">
        {currentOutputPath}
      </div>
    </div>

    <svelte:fragment slot="footer">
      <div class="cancel-modal-actions">
        <button type="button" class="btn btn-secondary btn-sm" on:click={() => (showCancelModal = false)}>
          Continue Processing
        </button>
        <button type="button" class="btn btn-secondary btn-sm text-amber-400" on:click={() => handleConfirmCancel(false)}>
          <Check size={13} />
          <span>Keep Files and Cancel</span>
        </button>
        <button type="button" class="btn btn-danger btn-sm" disabled={!job} on:click={() => handleConfirmCancel(true)}>
          <Trash2 size={13} />
          <span>Delete Files and Cancel</span>
        </button>
      </div>
    </svelte:fragment>
  </Modal>

  {#if currentOutputPath}
    <div class="destination-bar card">
      <div class="dest-info">
        <FolderOpen size={16} class={isRecapper ? 'text-purple-400' : 'text-amber-400'} />
        <div class="dest-text-group">
          <span class="dest-label">Output Folder</span>
          <span class="dest-path tabular-nums text-muted">{currentOutputPath}</span>
        </div>
      </div>
      <button
        type="button"
        class="btn btn-secondary btn-xs"
        on:click={handleOpenOutputFolder}
        title="Open Destination Folder in system file explorer"
      >
        <ExternalLink size={12} />
        <span>Open Destination Folder</span>
      </button>
    </div>
  {/if}

  <ProgressBar
    feature={isRecapper ? "recapper" : "toolkit"}
    percentage={$progressState.percentage}
    stage={$progressState.stage}
    current={$progressState.current}
    total={$progressState.total}
    currentFile={$progressState.currentFile}
  />

  <svelte:fragment slot="aside">
    {#if isRecapper}
      <RecapPreview frame={$progressState.jobId ? $recapRenderPreviews[$progressState.jobId] : undefined} />
    {:else}
      <LogConsole logs={$liveLogs} maxHeight="clamp(240px, 48vh, 640px)" />
    {/if}
  </svelte:fragment>
  <svelte:fragment slot="footer">
    {#if isRecapper}
      <LogConsole logs={$liveLogs} />
    {/if}
  </svelte:fragment>
</JobWorkspace>

<style>
  .header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    flex-wrap: wrap;
    gap: 16px;
    background: #111116;
    border: 1px solid var(--border-subtle);
    padding: 20px 24px;
    border-radius: var(--radius-lg);
  }

  .spinner-group {
    display: flex;
    align-items: center;
    gap: 16px;
  }

  .loader-wrap {
    flex: none;
    width: 44px;
    height: 44px;
    background: rgba(255, 230, 0, 0.1);
    border: 1px solid rgba(255, 230, 0, 0.25);
    border-radius: var(--radius-md);
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .loader-wrap-purple {
    background: rgba(168, 85, 247, 0.12);
    border-color: rgba(168, 85, 247, 0.35);
  }

  .title-info {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .stage-row {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 10px;
  }

  .text-sub {
    font-size: var(--type-control);
    font-variant-numeric: tabular-nums;
  }

  .actions-group {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
  }

  .destination-bar {
    display: flex;
    justify-content: space-between;
    align-items: center;
    flex-wrap: wrap;
    gap: 12px;
    padding: 10px 16px;
    background: #0e0e13;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-md);
  }

  .dest-info {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }

  .dest-text-group {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    flex-wrap: wrap;
  }

  .dest-label {
    font-size: var(--type-support);
    font-weight: 600;
    color: var(--text-main);
  }

  .dest-path {
    font-family: var(--font-ui);
    font-size: var(--type-support);
    overflow-wrap: anywhere;
  }

  .modal-head-row {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .modal-body-content {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 6px 0;
  }

  .dest-preview-box {
    padding: 8px 12px;
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    word-break: break-all;
  }

  .cancel-modal-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    flex-wrap: wrap;
  }
</style>
