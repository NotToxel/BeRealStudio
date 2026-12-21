<script lang="ts">
  import { onDestroy } from 'svelte';
  const lifetime = new AbortController();
  onDestroy(() => lifetime.abort());
  import { APP_VERSION } from '$lib/version';
  import {
    availableUpdate, checkingUpdates, checkUpdates, downloaded, downloading,
    lastChecked, updateBusy, updateMessage, updatePromptOpen,
  } from '$lib/updates';

  export let showHistory = false;
  $: checked = $lastChecked
    ? 'Last checked ' + new Date($lastChecked).toLocaleString(undefined, { dateStyle: 'short', timeStyle: 'short' })
    : 'No checks recorded yet';
</script>

<div class="update-controls">
  <div class="version-row">
    <span class="badge badge-yellow text-xs tabular-nums">v{APP_VERSION}</span>
    <button type="button" class="btn btn-secondary btn-sm check" disabled={$updateBusy}
      aria-busy={$checkingUpdates} on:click={() => checkUpdates(false, lifetime.signal)}>
      <span class:hidden-label={$checkingUpdates}>Check for updates</span>
      {#if $checkingUpdates}<span>Checking…</span>{/if}
    </button>
    <slot />
  </div>
  <div class="result text-xs text-secondary" role="status">
    {#if $availableUpdate}
      <button type="button" class="btn btn-primary btn-sm" on:click={() => $updatePromptOpen = true}>
        {$downloaded ? 'Ready to install' : $downloading ? 'Downloading' : 'View'} v{$availableUpdate}
      </button>
    {:else}
      <span>{$updateMessage || (showHistory ? 'Check GitHub for stable releases.' : checked)}</span>
    {/if}
  </div>
  {#if showHistory}<p class="text-xs text-secondary">{checked}</p>{/if}
</div>

<style>
  .update-controls { display: grid; gap: 4px; min-width: 0; }
  .version-row, .result { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .check { display: inline-grid; }
  .check span { grid-area: 1 / 1; }
  .hidden-label { visibility: hidden; }
  .result { contain: inline-size; min-height: 32px; line-height: 16px; }
</style>
