<script lang="ts">
  import ActivityActions from '$components/ActivityActions.svelte';
  import ActivityJobDetails from '$components/ActivityJobDetails.svelte';
  import ActivityStatus from '$components/ActivityStatus.svelte';
  import { requestJobCancellation } from '$lib/jobCancellation';
  import { processingStageLabel } from '$lib/processingStages';
  import NavigationState from '$components/NavigationState.svelte';
  import { slide, fade } from 'svelte/transition';
  import {
    currentView,
    activeJobs,
    cancellingJobs,
    removeActiveJob,
    activityHistory,
    clearActivityHistory,
    deleteActivityRecord,
    isProcessing,
    progressState,
    liveLogs,
    activeFeature,
  } from '$lib/stores';
  import { cancelToolkit, cancelRecapper } from '$lib/tauri';
  import Modal from '$components/Modal.svelte';
  import type { ActiveJob } from '$lib/types';
  import Archive from 'lucide-svelte/icons/archive';
  import Download from 'lucide-svelte/icons/download';
  import History from 'lucide-svelte/icons/history';
  import ExternalLink from 'lucide-svelte/icons/external-link';
  import Trash2 from 'lucide-svelte/icons/trash-2';
  import Film from 'lucide-svelte/icons/film';
  import Camera from 'lucide-svelte/icons/camera';
  import Calendar from 'lucide-svelte/icons/calendar';
  import ArrowLeft from 'lucide-svelte/icons/arrow-left';
  import Check from 'lucide-svelte/icons/check';
  import Clock from 'lucide-svelte/icons/clock';
  import AlertTriangle from 'lucide-svelte/icons/triangle-alert';
  import Loader2 from 'lucide-svelte/icons/loader-circle';
  import XCircle from 'lucide-svelte/icons/circle-x';
  import Terminal from 'lucide-svelte/icons/terminal';
  import ChevronDown from 'lucide-svelte/icons/chevron-down';
  import ChevronUp from 'lucide-svelte/icons/chevron-up';
  import Sparkles from 'lucide-svelte/icons/sparkles';
  import Layers from 'lucide-svelte/icons/layers';
  import Maximize2 from 'lucide-svelte/icons/maximize-2';

  let cancellationError = '';
  let showClearConfirm = false;
  let expandedLogs: Record<string, boolean> = {};
  let jobToCancel: ActiveJob | null = null;
  let showJobCancelModal = false;

  const archiveStatusLabels = {
    success: 'Archive Validated',
    warning: 'Archive Has Warnings',
    error: 'Validation Failed',
    cancelled: undefined,
  };

  function toggleLogs(id: string) {
    expandedLogs[id] = !expandedLogs[id];
  }

  function formatTime(isoStr: string): string {
    try {
      const d = new Date(isoStr);
      return d.toLocaleString(undefined, {
        day: 'numeric',
        month: 'short',
        year: 'numeric',
        hour: '2-digit',
        minute: '2-digit',
      });
    } catch {
      return isoStr;
    }
  }

  function getRelativeTime(isoStr: string | number): string {
    try {
      const timestamp = typeof isoStr === 'number' ? isoStr : new Date(isoStr).getTime();
      const diffMs = Date.now() - timestamp;
      const diffMins = Math.floor(diffMs / 60000);
      if (diffMins < 1) return 'Just now';
      if (diffMins < 60) return `${diffMins}m ago`;
      const diffHours = Math.floor(diffMins / 60);
      if (diffHours < 24) return `${diffHours}h ago`;
      const diffDays = Math.floor(diffHours / 24);
      return `${diffDays}d ago`;
    } catch {
      return '';
    }
  }

  function openHistoryDialog(dialog: HTMLDialogElement) {
    const trigger = document.activeElement;
    dialog.showModal();
    dialog.querySelector('button')?.focus();
    return {
      destroy() {
        dialog.close();
        if (trigger instanceof HTMLElement && trigger.isConnected) trigger.focus();
      },
    };
  }

  function handleClearAll() {
    clearActivityHistory();
    showClearConfirm = false;
  }

  async function handleCancelSpecificJob(job: ActiveJob) {
    cancellationError = '';
    if (job.type === 'recapper') {
      cancellationError = await requestJobCancellation(job.id, true);
    } else {
      jobToCancel = job;
      showJobCancelModal = true;
    }
  }

  async function handleConfirmJobCancel(deleteFiles: boolean) {
    if (!jobToCancel) return;
    const job = jobToCancel;
    showJobCancelModal = false;
    jobToCancel = null;
    cancellationError = await requestJobCancellation(job.id, deleteFiles);
  }

  async function handleCancelLegacy() {
    try {
      if ($activeFeature === 'toolkit') {
        await cancelToolkit();
      } else {
        await cancelRecapper();
      }
    } catch (e) {
      console.warn('Failed to cancel active task:', e);
    } finally {
      isProcessing.set(false);
    }
  }

  $: runningJobs = $activeJobs.filter((j) => j.status === 'running');
  $: recentJobs = $activeJobs.filter((j) => j.status !== 'running');
</script>

<NavigationState name="expanded-job-logs" bind:value={expandedLogs} initial={{}} layer={false} />

<NavigationState name="clear-history" bind:value={showClearConfirm} />
<NavigationState name="cancel-job-target" bind:value={jobToCancel} initial={null} layer={false} />

<div
  class="activity-view"
  class:has-task-column={$activityHistory.length > 0 && (runningJobs.length > 0 || recentJobs.length > 0 || $isProcessing)}
>
  <!-- Top Bar -->
  <div class="top-nav">
    <h1 class="title-md font-bold">Activity History</h1>
    <div class="history-actions">
      <button type="button" class="back-home btn btn-secondary btn-sm" on:click={() => currentView.set('home')}>
        <ArrowLeft size={14} />
        <span>Back to Home</span>
      </button>
      {#if $activityHistory.length > 0}
        <button
          type="button"
          class="clear-history btn btn-sm"
          on:click={() => (showClearConfirm = true)}
          title="Clear All Activity History"
        >
          <Trash2 size={13} />
          <span>Clear History</span>
        </button>
      {/if}
    </div>
  </div>

  {#if cancellationError}
    <p class="text-rose-400 text-sm" role="alert">{cancellationError}</p>
  {/if}

  {#if showClearConfirm}
    <dialog
      class="clear-history-dialog modal-card"
      aria-labelledby="clear-history-title"
      use:openHistoryDialog
      on:cancel|preventDefault={() => (showClearConfirm = false)}
    >
      <div class="modal-head">
        <AlertTriangle size={20} class="text-amber-400" />
        <h3 id="clear-history-title" class="title-sm font-bold text-white">Clear Activity History?</h3>
      </div>
      <p class="modal-body text-secondary text-sm">
        Clear all activity records? Output files will stay on disk.
      </p>
      <div class="modal-actions">
        <button type="button" class="btn btn-secondary btn-sm" on:click={() => (showClearConfirm = false)}>
          Cancel
        </button>
        <button type="button" class="btn btn-danger btn-sm" on:click={handleClearAll}>
          Yes, Clear History
        </button>
      </div>
    </dialog>
  {/if}

  <div class="activity-content">
  {#if runningJobs.length > 0 || recentJobs.length > 0 || $isProcessing}
  <div class="task-column">
  <!-- Active Concurrent Jobs Queue -->
  {#if runningJobs.length > 0}
    <div class="active-jobs-section">
      <div class="section-header">
        <div class="section-header-left">
          <Sparkles size={16} class="text-amber-400" />
          <h2 class="title-sm font-bold text-white">Running Jobs</h2>
          <ActivityStatus status="running" label={`${runningJobs.length} ${runningJobs.length === 1 ? 'Job Running' : 'Jobs Running'}`} />
        </div>
      </div>

      <div class="active-jobs-grid">
        {#each runningJobs as job (job.id)}
          <div class="active-job-card card">
            <div class="job-card-head">
              <div class="job-info-left">
                <div class="job-type-icon {job.type === 'toolkit' ? 'icon-yellow' : 'icon-violet'}">
                  {#if job.type === 'toolkit'}
                    <Camera size={16} />
                  {:else}
                    <Film size={16} />
                  {/if}
                </div>
                <div class="job-titles">
                  <div class="job-title-row">
                    <span class="job-title font-bold text-white">{job.title}</span>
                    <ActivityStatus status="running" label={processingStageLabel(job.stage)} />
                    {#if job.memoriesCount}
                      <span class="metadata-chip memories">
                        <Camera size={11} /> {job.memoriesCount} Memories
                      </span>
                    {/if}
                    {#if job.dateRange}
                      <span class="metadata-chip">
                        <Calendar size={11} /> {job.dateRange}
                      </span>
                    {/if}
                  </div>
                  <div class="job-meta-row text-xs text-muted">
                    <span>Started {getRelativeTime(job.startTime)}</span>
                    <span>&bull;</span>
                    <span class="tabular-nums">{job.current} / {job.total} items</span>
                    {#if job.currentFile}
                      <span class="job-current-file tabular-nums text-secondary" title={job.currentFile}>
                        {job.currentFile}
                      </span>
                    {/if}
                  </div>
                </div>
              </div>

              <div class="job-actions-right">
                <button
                  type="button"
                  class="btn btn-secondary btn-sm"
                  on:click={() => {
                    activeFeature.set(job.type);
                    isProcessing.set(true);
                    progressState.set({
                      jobId: job.id,
                      stage: job.stage,
                      current: job.current,
                      total: job.total,
                      percentage: job.percentage,
                      currentFile: job.currentFile,
                    });
                    liveLogs.set(job.logs);
                    currentView.set('processing');
                  }}
                  title="View Full-Screen Live Progress and Streaming Logs"
                >
                  <Maximize2 size={13} />
                  <span>Live View</span>
                </button>
                <button
                  type="button"
                  class="btn btn-ghost btn-sm"
                  on:click={() => toggleLogs(job.id)}
                  title="Toggle Live Log"
                >
                  <Terminal size={13} />
                  <span>Logs ({job.logs.length})</span>
                  {#if expandedLogs[job.id]}
                    <ChevronUp size={12} />
                  {:else}
                    <ChevronDown size={12} />
                  {/if}
                </button>
                <button
                  type="button"
                  class="btn btn-danger btn-sm"
                  disabled={$cancellingJobs.has(job.id)}
                  on:click={() => handleCancelSpecificJob(job)}
                >
                  <XCircle size={13} />
                  <span>{$cancellingJobs.has(job.id) ? 'Cancelling…' : 'Cancel'}</span>
                </button>
              </div>
            </div>

            <!-- Multi-Stage Progress Bar -->
            <div class="job-progress-wrap">
              <div class="job-progress-info">
                <span class="job-progress-label text-xs text-secondary font-medium">Progress</span>
                <span class="job-progress-pct tabular-nums font-bold text-amber-400">{job.percentage.toFixed(2)}%</span>
              </div>
              <div class="job-track">
                <div class="job-fill {job.type === 'toolkit' ? 'fill-yellow' : 'fill-violet'}" style="width: {Math.min(Math.max(job.percentage, 0), 100)}%;"></div>
              </div>
            </div>

            <!-- Expandable Live Terminal Console with Smooth Accordion Transition -->
            {#if expandedLogs[job.id]}
              <div class="job-logs-console" transition:slide={{ duration: 220 }}>
                <div class="logs-console-head">
                  <span class="logs-console-title tabular-nums text-xs text-muted">Live Events</span>
                  <span class="metadata-chip">{job.logs.length} events</span>
                </div>
                <div class="logs-scroll-area">
                  {#if job.logs.length === 0}
                    <div class="log-empty tabular-nums text-xs text-muted">Waiting for activity…</div>
                  {:else}
                    {#each job.logs as log}
                      <div class="log-line log-{log.level.toLowerCase()}">
                        <span class="log-ts tabular-nums">[{log.timestamp.slice(11, 19)}]</span>
                        <span class="log-lvl tabular-nums">[{log.level}]</span>
                        <span class="log-msg tabular-nums">{log.message}</span>
                      </div>
                    {/each}
                  {/if}
                </div>
              </div>
            {/if}
          </div>
        {/each}
      </div>
    </div>
  {/if}

  <!-- Single-Job Legacy Active Banner (if applicable) -->
  {#if $isProcessing && runningJobs.length === 0}
    <div class="active-task-banner card">
      <div class="active-task-head">
        <div class="active-task-left">
          <div class="active-task-spinner">
            <Loader2 size={20} class="animate-spin text-amber-400" />
          </div>
          <div class="active-task-titles">
            <div class="title-row">
              <span class="active-title font-bold text-white">
                {$activeFeature === 'toolkit' ? 'Photo Processing' : 'Recap Video Generator'}
              </span>
              <ActivityStatus status="running" label={processingStageLabel($progressState.stage)} />
            </div>
            <span class="active-desc text-secondary text-xs tabular-nums">
              {$progressState.current} of {$progressState.total} items completed &bull; <strong class="text-amber-300 tabular-nums">{$progressState.percentage.toFixed(2)}%</strong>
            </span>
          </div>
        </div>

        <div class="active-task-actions">
          <button type="button" class="btn btn-accent-yellow btn-sm" on:click={() => currentView.set('processing')}>
            <ExternalLink size={13} />
            <span>View Live Log</span>
          </button>
          <button type="button" class="btn btn-danger btn-sm" on:click={handleCancelLegacy}>
            <XCircle size={13} />
            <span>Cancel</span>
          </button>
        </div>
      </div>

      <div class="active-task-track">
        <div class="active-task-fill" style="width: {Math.min(Math.max($progressState.percentage, 0), 100)}%;"></div>
      </div>
    </div>
  {/if}

  <!-- Recent Session Results -->
  {#if recentJobs.length > 0}
    <div class="recent-session-section">
      <div class="section-header">
        <div class="section-header-left">
          <Layers size={16} class="text-sky-400" />
          <h2 class="title-sm font-bold text-white">Session Tasks</h2>
        </div>
      </div>

      <div class="recent-jobs-list">
        {#each recentJobs as job (job.id)}
          {@const result = job.result}
          {@const finishedWithIssues = Boolean(result?.errors.length || result?.filesSkipped)}
          <div class="recent-job-card card">
            <div class="recent-job-left">
              <div class="recent-job-titles">
                <span class="font-semibold text-white text-sm">{job.title}</span>
                {#if job.status === 'completed'}
                  <ActivityStatus status={finishedWithIssues || result?.entriesProcessed === 0 ? 'warning' : 'success'}
                    label={!finishedWithIssues && result?.entriesProcessed === 0 ? 'No Matching Memories' : undefined} />
                {:else}
                  <ActivityStatus status={job.status === 'cancelled' ? 'cancelled' : 'error'} />
                  {#if job.errorMessage}<span class="text-xs text-muted">{job.errorMessage}</span>{/if}
                {/if}
                <span class="text-xs text-muted tabular-nums">Started {getRelativeTime(job.startTime)}</span>
              </div>
            </div>

            <div class="recent-job-actions">
              {#if job.status === 'completed' && result}
                <ActivityActions activity={{
                  type: job.type,
                  title: job.title,
                  outputPath: result.outputPath,
                  itemCount: job.type === 'recapper' ? 1 : result.filesConverted + result.combinedCreated
                    + result.reversedCreated + result.motionPhotosCreated + (result.livePhotosCreated ?? 0),
                }} compact />
              {/if}
              <button
                type="button"
                class="btn-delete"
                title="Dismiss Task"
                on:click={() => removeActiveJob(job.id)}
              >
                <Trash2 size={13} />
              </button>
            </div>
          </div>
        {/each}
      </div>
    </div>
  {/if}

  </div>
  {/if}

  <!-- History Items List -->
  {#if $activityHistory.length === 0 && runningJobs.length === 0 && recentJobs.length === 0 && !$isProcessing}
    <div class="empty-state card">
      <div class="empty-icon-circle">
        <History size={28} class="text-secondary" />
      </div>
      <h2 class="title-sm font-semibold text-white">No Activity Yet</h2>
      <p class="empty-desc text-secondary text-sm">
        Archive imports, Memories exports, photo processing, and recap videos will appear here.
      </p>
      <div class="empty-actions">
        <button type="button" class="btn btn-accent-yellow btn-sm" on:click={() => currentView.set('toolkit-config')}>
          <Camera size={14} />
          <span>Process Photos</span>
        </button>
        <button type="button" class="btn btn-accent-violet btn-sm" on:click={() => currentView.set('recapper-config')}>
          <Film size={14} />
          <span>Create Recap Video</span>
        </button>
      </div>
    </div>
  {:else if $activityHistory.length > 0}
    <div class="history-list">
      {#if runningJobs.length || recentJobs.length || $isProcessing}
      <div class="section-header">
        <div class="section-header-left">
          <History size={16} class="text-secondary" />
          <h2 class="title-sm font-bold text-white">History</h2>
        </div>
      </div>

      {/if}
      {#each $activityHistory as item (item.id)}
        {@const format = item.type === 'memory-export' && item.details && /^[A-Z0-9]{2,6}$/.test(item.details) ? item.details : ''}
        <div class="activity-card card">
          <div class="activity-head">
            <div class="type-group">
              <div class="type-icon {item.type === 'recapper' ? 'icon-violet' : 'icon-yellow'}">
                {#if item.type === 'toolkit'}
                  <Camera size={16} />
                {:else if item.type === 'archive' || item.type === 'morphe'}
                  <Archive size={16} />
                {:else if item.type === 'memory-export'}
                  <Download size={16} />
                {:else}
                  <Film size={16} />
                {/if}
              </div>
              <div class="type-titles">
                <div class="flex items-center gap-2 flex-wrap">
                  <span class="activity-title font-semibold text-white" title={item.title}>{item.title}</span>
                  {#if (item.type === 'archive' || item.type === 'morphe') && item.memoriesCount !== undefined}
                    <span class="metadata-chip memories">
                      <Camera size={11} /> {item.memoriesCount.toLocaleString()} {item.memoriesCount === 1 ? 'Memory' : 'Memories'}
                    </span>
                  {/if}
                  {#if item.dateRange && item.type !== 'toolkit' && item.type !== 'recapper'}
                    <span class="metadata-chip">
                      <Calendar size={11} /> {item.dateRange}
                    </span>
                  {/if}
                  {#if format}<span class="metadata-chip">{format}</span>{/if}
                </div>
                <div class="time-row">
                  <Clock size={11} class="text-muted" />
                  <span class="time-text text-muted">{formatTime(item.timestamp)}</span>
                  <span class="rel-time text-muted tabular-nums">({getRelativeTime(item.timestamp)})</span>
                </div>
              </div>
            </div>

            <div class="head-right">
              <ActivityStatus status={item.status} label={item.type === 'archive' ? archiveStatusLabels[item.status] : undefined} />
              <button
                type="button"
                class="btn-delete"
                title="Remove from History"
                on:click={() => deleteActivityRecord(item.id)}
              >
                <Trash2 size={13} />
              </button>
            </div>
          </div>

          <ActivityJobDetails activity={item} />

          {#if item.details && !format}
            <div class="activity-details tabular-nums text-secondary">
              {item.details}
            </div>
          {/if}

          {#if item.warnings?.length}
            <ul class="activity-details activity-warnings text-secondary">
              {#each item.warnings as warning}
                <li>{warning}</li>
              {/each}
            </ul>
          {/if}

          {#if item.outputPath || item.inputPath}
            <div class="paths-box">
              {#if item.outputPath}
                <div class="path-row">
                  <span class="path-label">Output:</span>
                  <span class="path-val tabular-nums" title={item.outputPath}>{item.outputPath}</span>
                </div>
              {/if}
              {#if item.inputPath}
                <div class="path-row">
                  <span class="path-label">Source:</span>
                  <span class="path-val tabular-nums text-muted" title={item.inputPath}>{item.inputPath}</span>
                </div>
              {/if}
            </div>
          {/if}

          <ActivityActions activity={item} />
        </div>
      {/each}
    </div>
  {/if}

  </div>

  <Modal bind:open={showJobCancelModal} title="Cancel photo processing?" maxWidth="460px">
    <svelte:fragment slot="title">
      <div class="flex items-center gap-2">
        <AlertTriangle size={20} class="text-amber-400" />
        <h3 class="title-sm font-bold text-white">Cancel photo processing?</h3>
      </div>
    </svelte:fragment>

    <div class="py-2 flex flex-col gap-3">
      <p class="text-secondary text-sm">
        After processing stops, choose whether to keep the files generated by this job.
      </p>
      {#if jobToCancel}
        <div class="p-2 bg-black/40 border border-white/10 rounded tabular-nums text-xs text-muted break-all">
          {jobToCancel.outputPath}
        </div>
      {/if}
    </div>

    <svelte:fragment slot="footer">
      <div class="flex justify-end gap-2 flex-wrap">
        <button type="button" class="btn btn-secondary btn-sm" on:click={() => (showJobCancelModal = false)}>
          Continue processing
        </button>
        <button type="button" class="btn btn-secondary btn-sm text-amber-400" on:click={() => handleConfirmJobCancel(false)}>
          <Check size={13} />
          <span>Keep files and cancel</span>
        </button>
        <button type="button" class="btn btn-danger btn-sm" on:click={() => handleConfirmJobCancel(true)}>
          <Trash2 size={13} />
          <span>Delete files and cancel</span>
        </button>
      </div>
    </svelte:fragment>
  </Modal>
</div>

<style>
  .activity-view {
    min-width: 0;
    width: 100%;
    display: flex;
    flex-direction: column;
    max-width: 1160px;
    margin-inline: auto;
    gap: 24px;
    padding-bottom: 40px;
  }

  .top-nav h1 {
    font-size: clamp(30px, 3vw, 40px);
    line-height: 1.1;
    letter-spacing: -0.04em;
  }
  .section-header h2 { font-size: var(--type-section); }

  .top-nav, .history-actions {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 10px;
  }

  .top-nav { justify-content: space-between; gap: 16px; }

  .clear-history:hover { background: rgba(244,63,94,.17); border-color: rgba(244,63,94,.38); }
  .clear-history {
    color: #f7abb6;
    border: 1px solid rgba(244,63,94,.23);
    background: rgba(244,63,94,.09);
  }

  .activity-content { grid-template-columns: minmax(0, 1fr); }
  .activity-content,
  .task-column {
    display: grid;
    align-content: start;
    min-width: 0;
    gap: 24px;
  }

  @media (min-width: 1200px) {
    .activity-view.has-task-column {
      max-width: 1440px;
    }

    .has-task-column .activity-content {
      grid-template-columns: minmax(360px, 2fr) minmax(0, 3fr);
      align-items: start;
    }
  }

  .empty-state {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    gap: 14px;
    padding: 48px 24px;
    background: #111116;
  }

  .empty-icon-circle {
    width: 60px;
    height: 60px;
    border-radius: 50%;
    background: #181822;
    border: 1px solid var(--border-subtle);
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .empty-desc {
    max-width: min(440px, calc(100vw - 32px));
    line-height: 1.5;
  }

  .empty-actions {
    display: flex;
    gap: 10px;
    margin-top: 8px;
    flex-wrap: wrap;
  }

  .history-list {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .activity-card {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 16px;
    background: #111116;
    border: 1px solid var(--border-subtle);
    padding: 20px 24px;
    container-type: inline-size;
    border-radius: var(--radius-md);
  }

  .activity-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 16px;
  }

  .type-group, .type-titles { min-width: 0; flex: 1; }
  .type-group {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .type-icon {
    width: 36px;
    height: 36px;
    border-radius: var(--radius-sm);
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .icon-yellow {
    background: rgba(255, 230, 0, 0.12);
    color: #ffe600;
    border: 1px solid rgba(255, 230, 0, 0.25);
  }

  .icon-violet {
    background: rgba(139, 92, 246, 0.12);
    color: #c084fc;
    border: 1px solid rgba(139, 92, 246, 0.25);
  }

  .type-titles {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .activity-title {
    min-width: 0; max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
    font-size: 16px;
    line-height: 1.4;
  }

  .time-row {
    flex-wrap: wrap;
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .time-row, .type-titles .metadata-chip { font-size: var(--type-support); }
  .activity-card, .job-title { font-family: var(--font-ui); }

  @container (max-width: 540px) {
    .activity-head { flex-wrap: wrap; gap: 12px; }
    .type-group { flex-basis: 100%; }
    .activity-head .head-right { flex: 1; justify-content: space-between; }
  }

  .head-right {
    flex: none;
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .btn-delete {
    background: transparent;
    border: none;
    color: var(--text-muted);
    cursor: pointer;
    padding: 4px;
    border-radius: var(--radius-sm);
    display: flex;
    align-items: center;
    transition: all var(--transition-fast);
  }

  .btn-delete:hover {
    background: rgba(239, 68, 68, 0.15);
    color: #f87171;
  }

  .activity-details {
    font-size: var(--type-control);
    line-height: 1.55;
    overflow-wrap: anywhere;
  }

  .activity-warnings {
    list-style: disc;
    padding-inline-start: 24px;
    overflow-wrap: anywhere;
  }

  .paths-box {
    display: flex;
    flex-direction: column;
    gap: 8px;
    background: #0c0c10;
    border: 1px solid var(--border-subtle);
    padding: 12px 16px;
    border-radius: var(--radius-sm);
  }

  .path-row {
    display: flex;
    align-items: baseline;
    gap: 12px;
    font-size: var(--type-control);
  }

  .path-label {
    color: var(--text-secondary);
    font-weight: 500;
    width: 50px;
    flex-shrink: 0;
  }

  .path-val {
    color: var(--text-main);
    overflow-wrap: anywhere;
  }

  /* Active Task Banner */
  .active-task-banner {
    background: #15151c;
    border: 1px solid rgba(245, 158, 11, 0.4);
    border-radius: var(--radius-lg);
    padding: 18px 20px;
    display: flex;
    flex-direction: column;
    gap: 12px;
    box-shadow: 0 4px 24px rgba(245, 158, 11, 0.12);
  }

  .active-task-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 16px;
    flex-wrap: wrap;
  }

  .active-task-left {
    display: flex;
    align-items: center;
    gap: 14px;
    min-width: 0;
  }

  .active-task-spinner {
    width: 38px;
    height: 38px;
    border-radius: var(--radius-md);
    background: rgba(245, 158, 11, 0.12);
    border: 1px solid rgba(245, 158, 11, 0.3);
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .active-task-titles {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .title-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .active-title {
    font-size: 15px;
  }

  .active-task-actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .active-task-track {
    width: 100%;
    height: 6px;
    background: #09090c;
    border-radius: 999px;
    overflow: hidden;
  }

  .active-task-fill {
    height: 100%;
    background: linear-gradient(90deg, #f59e0b, #ffe600);
    border-radius: 999px;
    box-shadow: 0 0 10px rgba(255, 230, 0, 0.6);
    transition: width 0.18s ease;
  }

  /* Active Jobs Section */
  .active-jobs-section {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .section-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding-bottom: 2px;
  }

  .section-header-left {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 10px;
  }

  .active-jobs-grid {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .active-job-card {
    background: #14141c;
    border: 1px solid rgba(255, 255, 255, 0.1);
    border-radius: var(--radius-lg);
    padding: 20px 24px;
    display: flex;
    flex-direction: column;
    gap: 14px;
    box-shadow: 0 4px 20px rgba(0, 0, 0, 0.4);
    position: relative;
    overflow: hidden;
  }

  .active-job-card::before {
    content: '';
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    height: 2px;
    background: linear-gradient(90deg, #ffe600, #c084fc, #38bdf8);
  }

  .job-card-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 16px;
    flex-wrap: wrap;
  }

  .job-info-left {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    min-width: 0;
  }

  .job-type-icon {
    width: 36px;
    height: 36px;
    border-radius: var(--radius-sm);
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .job-titles {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: 0;
  }

  .job-title-row {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }

  .job-title {
    font-size: 16px;
  }

  .job-meta-row {
    font-size: var(--type-support);
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }

  .job-current-file {
    flex-basis: 100%;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .job-actions-right {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
  }

  .job-progress-wrap {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .job-progress-info {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  .job-track {
    width: 100%;
    height: 6px;
    background: #0a0a0e;
    border-radius: 999px;
    overflow: hidden;
    border: 1px solid rgba(255, 255, 255, 0.04);
  }

  .job-fill {
    height: 100%;
    border-radius: 999px;
    transition: width 0.15s ease;
  }

  .fill-yellow {
    background: linear-gradient(90deg, #f59e0b, #ffe600);
    box-shadow: 0 0 10px rgba(255, 230, 0, 0.5);
  }

  .fill-violet {
    background: linear-gradient(90deg, #8b5cf6, #c084fc);
    box-shadow: 0 0 10px rgba(192, 132, 252, 0.5);
  }

  /* Log Console inside Job Card */
  .job-logs-console {
    display: flex;
    flex-direction: column;
    gap: 8px;
    background: #09090d;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    padding: 10px 14px;
    margin-top: 2px;
  }

  .logs-console-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    border-bottom: 1px solid rgba(255, 255, 255, 0.05);
    padding-bottom: 6px;
  }

  .logs-scroll-area {
    display: flex;
    flex-direction: column;
    gap: 3px;
    max-height: 180px;
    overflow: auto;
  }

  .log-line {
    font-size: var(--type-caption);
    line-height: 1.4;
    display: flex;
    gap: 6px;
    white-space: pre;
    width: max-content;
  }

  .log-ts { color: #64748b; flex-shrink: 0; }
  .log-lvl { font-weight: 600; flex-shrink: 0; }
  .log-info { color: #94a3b8; }
  .log-info .log-lvl { color: #38bdf8; }
  .log-warn { color: #fde047; }
  .log-warn .log-lvl { color: #facc15; }
  .log-error { color: #f87171; }
  .log-error .log-lvl { color: #ef4444; }

  /* Recent Session Section */
  .recent-session-section {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .recent-jobs-list {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .recent-job-card {
    display: flex;
    justify-content: space-between;
    align-items: center;
    flex-wrap: wrap;
    padding: 12px 16px;
    background: #111116;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-md);
    gap: 12px;
  }

  .recent-job-left {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .recent-job-titles {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 6px;
    overflow-wrap: anywhere;
  }

  .recent-job-actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  /* Modal Backdrop */
  .clear-history-dialog {
    width: min(460px, calc(100vw - 32px));
    margin: auto;
    color: var(--text-primary);
  }

  .clear-history-dialog::backdrop {
    background: rgb(0 0 0 / 72%);
    backdrop-filter: blur(8px);
  }

  .modal-card {
    background: #131318;
    border: 1px solid var(--border-medium);
    border-radius: var(--radius-lg);
    padding: 24px;
    max-width: min(440px, calc(100vw - 32px));
    width: 100%;
    display: flex;
    flex-direction: column;
    gap: 14px;
    box-shadow: 0 16px 40px rgba(0, 0, 0, 0.6);
  }

  .modal-head {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .modal-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 6px;
  }
</style>
