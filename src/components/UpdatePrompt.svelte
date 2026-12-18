<script lang="ts">
  import Modal from './Modal.svelte';
  import ExternalLink from 'lucide-svelte/icons/external-link';
  import { installingUpdate, openUrl } from '$lib/tauri';
  import { APP_VERSION } from '$lib/version';
  import {
    availableUpdate, releasesUrl, setStartupUpdates, updatePromptOpen, releaseNotes,
    downloadUpdate, installUpdate, progress as transfer, downloading, downloaded, installable,
    restartBlocked, updateMessage, checkingUpdates, startupUpdates,
  } from '$lib/updates';

  let error = '';
  let queued = false;
  let timer: ReturnType<typeof setTimeout> | undefined;
  $: if (!$updatePromptOpen || !$downloaded) queued = false;
  $: {
    clearTimeout(timer);
    if (queued && !$restartBlocked && !$installingUpdate && !$checkingUpdates) {
      timer = setTimeout(() => {
        queued = false;
        void installUpdate();
      }, 3000);
    }
  }
  $: if (!$updatePromptOpen) error = '';
  $: percent = $transfer.total ? Math.min(100, Math.round(100 * $transfer.received / $transfer.total)) : 0;

  async function viewRelease() {
    try {
      await openUrl(releasesUrl);
    } catch {
      error = 'Couldn’t open GitHub. Try again from About.';
    }
  }

  function ignoreUpdates() {
    try {
      setStartupUpdates(false);
    } catch {
      error = 'Couldn’t save your update preference. Try again in Settings.';
    }
  }
</script>

<Modal bind:open={$updatePromptOpen} title="Update available" maxWidth="560px">
  <p>BeReal Studio <strong class="text-white">v{$availableUpdate}</strong> is available. You’re running v{APP_VERSION}.</p>
  {#if $releaseNotes}
    <section>
      <h4 class="text-sm text-white font-bold">What’s new</h4>
      <!-- svelte-ignore a11y_no_noninteractive_tabindex (keyboard scrolling for long release notes) -->
      <div class="notes text-sm" tabindex="0" role="region" aria-label="Release notes">{$releaseNotes}</div>
    </section>
  {/if}
  <div>
    <button class="btn btn-secondary btn-sm" disabled={$installingUpdate || queued} on:click={viewRelease}>
      View on GitHub <ExternalLink size={14} />
    </button>
  </div>
  <div role="status">
    {#if $installingUpdate}
      Installing the update and restarting Studio…
    {:else if $downloading}
      <progress aria-label="Update download" max="100" value={$transfer.total ? percent : undefined}></progress>
      Downloading and verifying · {($transfer.received / 1048576).toFixed(1)} MB
      {#if $transfer.total} of {($transfer.total / 1048576).toFixed(1)} MB ({percent}%){/if}
    {:else if $downloaded}
      {#if queued}
        {$restartBlocked ? 'Studio will restart when active work finishes.' : 'Restarting in 3 seconds…'} Closing this dialog cancels the restart.
      {:else}
        Update verified. {$restartBlocked ? 'Studio is busy. Wait for active work to finish or schedule a restart.' : 'Save your work before restarting.'}
      {/if}
    {:else if !$installable}
      Download the appropriate installer or standalone build from GitHub.
    {/if}
    {#if error || $updateMessage}<p class="text-rose-400">{error || $updateMessage}</p>{/if}
  </div>
  {#if $startupUpdates && !queued && !$installingUpdate}
    <p class="text-xs text-secondary">Ignoring all updates stops automatic checks and downloads until you enable them in Settings.</p>
  {/if}
  <div slot="footer" class="actions">
    {#if queued}
      <button class="btn btn-secondary btn-sm" on:click={() => queued = false}>Cancel restart</button>
    {:else if !$installingUpdate}
      {#if $startupUpdates}
        <button class="btn btn-ghost btn-sm" on:click={ignoreUpdates}>Ignore all updates</button>
      {/if}
      <button class="btn btn-secondary btn-sm" on:click={() => $updatePromptOpen = false}>Not now</button>
      {#if $downloaded}
        <button class="btn btn-primary btn-sm" disabled={$checkingUpdates} on:click={() => $restartBlocked ? queued = true : installUpdate()}>
          {$restartBlocked ? 'Install when finished' : 'Install and restart'}
        </button>
      {:else if $installable && !$downloading}
        <button class="btn btn-primary btn-sm" disabled={$checkingUpdates} on:click={() => downloadUpdate()}>Download update</button>
      {/if}
    {/if}
  </div>
</Modal>

<style>
  .notes { margin-top: 6px; max-height: min(25vh, 220px); overflow: auto; white-space: pre-wrap; overflow-wrap: anywhere; }
  progress { width: 100%; accent-color: var(--accent-yellow, #ffe600); display: block; }
  .actions { display: flex; flex-wrap: wrap; align-items: center; justify-content: flex-end; gap: 8px; width: 100%; }
  .actions .btn-ghost { margin-right: auto; }
</style>
