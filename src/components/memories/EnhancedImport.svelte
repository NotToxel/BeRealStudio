<script lang="ts">
  import { explorerData, isLoadingMemories } from '$lib/memoriesStore';
  import { pickFolder, safeInvoke } from '$lib/tauri';
  import { imagePanel, downloads } from '$lib/morphe';
  import { inspectLibrary, stage, importPanel } from '$lib/libraryManager';
  import { onMount } from 'svelte';
  export let close: () => void;
  import Link from 'lucide-svelte/icons/link-2';
  import Refresh from 'lucide-svelte/icons/refresh-cw';
  import Cloud from 'lucide-svelte/icons/cloud-download';
  let hint = '';
  let check = 0;
  async function checkFolder(folder?:string, stamp?:string) {
    const run = ++check;
    hint = '';
    if (!folder || !stamp) return;
    try {
      const changed = await safeInvoke<boolean>('metadata_changed', {folder,stamp});
      if (run === check) hint = changed ? 'Folder changes detected' : 'No file changes detected';
    } catch {
      if (run === check) hint = 'Folder unavailable';
    }
  }
  onMount(() => { void checkFolder(lib?.folder, lib?.folderStamp); });
  $: lib = $explorerData?.enhanced;
  async function inspect(folder?: string) {
    if ($stage) {
      close();
      importPanel.set(true);
      return;
    }
    const path = folder || (await pickFolder('Select Morphe metadata folder'));
    if (!path) return;
    close();
    await inspectLibrary(true, path);
  }
</script>

<div class="enhanced">
  <button type="button" title={lib?.folder} disabled={$isLoadingMemories} on:click={() => inspect()}>
    <Link size={18} />{lib ? 'Change metadata folder…' : 'Link Morphe metadata…'}
  </button>
  {#if lib}
    <button type="button" disabled={$isLoadingMemories} on:click={() => inspect(lib?.folder)}>
      <Refresh size={18} />Refresh metadata
      {#if hint}<small role="status">{hint}</small>{/if}
    </button>
    <button type="button" on:click={() => { close(); imagePanel.set(true); }}>
      <Cloud size={18} />Offline images
      {#if $downloads.running}<small>{$downloads.done} / {$downloads.total}</small>{/if}
    </button>
  {/if}
</div>

<style>
  .enhanced { display: grid; grid-template-columns:minmax(0,1fr); gap: 2px; }
  button {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 10px;
    min-height: 36px;
    text-align: left;
    color: var(--text-main);
    border-radius: var(--radius-sm);
    font: 600 var(--type-control) var(--font-ui);
    cursor: pointer;
  }
  button:hover:enabled { background: var(--bg-card-hover); }
  button :global(svg) { flex:none; color: var(--archive-blue, var(--text-secondary)); }
  small {
    margin-left: auto;
    padding: 3px 7px;
    border-radius: 20px;
    background: var(--bg-card);
    color: var(--text-secondary);
    font: 500 var(--type-caption) var(--font-ui);
    text-align: center;
    font-variant-numeric: tabular-nums;
  }
</style>
