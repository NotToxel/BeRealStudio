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
    <Link size={15} />{lib ? 'Change metadata folder…' : 'Link Morphe metadata…'}
  </button>
  {#if lib}
    <button type="button" disabled={$isLoadingMemories} on:click={() => inspect(lib?.folder)}>
      <Refresh size={15} />Refresh metadata
      {#if hint}<small role="status">{hint}</small>{/if}
    </button>
    <button type="button" on:click={() => { close(); imagePanel.set(true); }}>
      <Cloud size={15} />Offline images
      {#if $downloads.running}<small>{$downloads.done} / {$downloads.total}</small>{/if}
    </button>
  {/if}
</div>

<style>
  .enhanced { display: grid; gap: 2px; }
  button {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 9px 10px;
    color: var(--text-main);
    border-radius: var(--radius-sm);
    font: 600 12.5px var(--font-ui);
    cursor: pointer;
  }
  button:hover { background: var(--bg-card-hover); }
  button :global(svg) { color: var(--accent-sky, #7dd3fc); }
  small { margin-left: auto; color: var(--text-secondary); font: 11px var(--font-ui); }
</style>
