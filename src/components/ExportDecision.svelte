<script lang="ts">
  import { onMount } from 'svelte';
  import { listen, emit } from '@tauri-apps/api/event';
  import { isTauri, openFile } from '$lib/tauri';
  import Modal from './Modal.svelte';

  type Question = {
    id: string;
    kind: 'conflict' | 'recap';
    path: string;
    conflicts: string[];
    new: number;
    unchanged: number;
  };

  let queue: Question[] = [];
  let open = false;
  let busy = false;
  let error = '';
  $: current = queue[0];
  $: recap = current?.kind === 'recap';
  $: if (current && !open && !busy) answer('cancel');

  onMount(() => {
    if (!isTauri()) return;
    const stop = listen<Question>('export-question', ({ payload }) => {
      queue = [...queue, payload];
      open = true;
    });
    return () => { void stop.then(unlisten => unlisten()); };
  });

  async function answer(choice: string) {
    if (!current || busy) return;
    busy = true;
    error = '';
    try {
      if (choice === 'open') await openFile(current.path);
      await emit('export-answer-' + current.id, choice);
      queue = queue.slice(1);
      open = queue.length > 0;
    } catch (err) {
      error = String(err);
      open = true;
    } finally {
      busy = false;
    }
  }
</script>

{#if current}
  {#key current.id}
    <div class="export-decision">
      <Modal trackNavigation={false} bind:open title={recap ? 'This recap already exists' : 'Files with the same name'} maxWidth="510px">
        <p class="text-secondary text-sm">
          {#if recap}
            The photos, music and settings match a saved video. Rendering again will create a separate copy.
          {:else}
            {current.conflicts.length === 1 ? 'One output differs' : current.conflicts.length + ' outputs differ'} from the existing files.
            Keep both to save numbered copies, or replace the listed files.
          {/if}
        </p>
        {#if !recap}
          <p class="counts">{current.new} new · {current.unchanged} unchanged · {current.conflicts.length} different</p>
        {/if}
        <ul>
          {#each recap ? [current.path] : current.conflicts as path}
            <li>{path}</li>
          {/each}
        </ul>
        {#if error}<p role="alert" class="text-rose-400">{error}</p>{/if}
        <svelte:fragment slot="footer">
          <div class="actions">
            <button class="btn btn-secondary btn-sm" disabled={busy} on:click={() => answer('cancel')}>Cancel</button>
            {#if recap}
              <button class="btn btn-secondary btn-sm" disabled={busy} on:click={() => answer('again')}>Render again</button>
              <button class="btn btn-accent-violet btn-sm" disabled={busy} on:click={() => answer('open')}>Open existing</button>
            {:else}
              <button class="btn btn-secondary btn-sm text-rose-400" disabled={busy} on:click={() => answer('replace')}>Replace existing</button>
              <button class="btn btn-primary btn-sm" disabled={busy} on:click={() => answer('keep')}>Keep both</button>
            {/if}
          </div>
        </svelte:fragment>
      </Modal>
    </div>
  {/key}
{/if}

<style>
  .export-decision :global(.modal-backdrop) { z-index: 10010; }
  .counts { margin-top: 12px; font-weight: 600; font-size: var(--type-support); }
  ul { margin: 12px 0 0; padding: 8px 12px; background: var(--bg-card-subtle); border: 1px solid var(--border-subtle); border-radius: var(--radius-sm); max-height: 28vh; overflow: auto; list-style: none; }
  li { overflow-wrap: anywhere; font-size: var(--type-support); padding: 4px 0; }
  .actions { display: flex; gap: 8px; flex-wrap: wrap; justify-content: flex-end; }
</style>
