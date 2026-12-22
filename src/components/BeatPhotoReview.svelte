<script lang="ts">
  import Modal from './Modal.svelte';
  import DualCameraFrame from './memories/DualCameraFrame.svelte';
  import Check from 'lucide-svelte/icons/check';
  import type { RecapPhoto } from '$lib/types';

  export let open = false;
  export let photos: RecapPhoto[];
  export let initial: number[];
  export let apply: (photos: RecapPhoto[]) => void;

  // Reserve the tile dimensions, mounting dual-camera previews only near the viewport.
  let visible = new Set<number>();
  let observer: IntersectionObserver | undefined;
  function observe(node: HTMLElement) {
    observer ??= new IntersectionObserver(entries => {
      for (const entry of entries) {
        const index = Number((entry.target as HTMLElement).dataset.index);
        if (entry.isIntersecting) visible.add(index);
        else visible.delete(index);
      }
      visible = visible;
    }, { root: node.parentElement, rootMargin: '350px' });
    observer.observe(node);
    return { destroy() { observer?.unobserve(node); } };
  }
  $: if (!open) {
    observer?.disconnect();
    observer = undefined;
    visible = new Set();
  }
  let picked = new Set<number>();
  $: if (open) picked = new Set(initial);

  function toggle(index: number) {
    const next = new Set(picked);
    if (!next.delete(index)) next.add(index);
    picked = next;
  }

  function caption(photo: RecapPhoto) {
    const date = new Date(photo.takenAt);
    if (!Number.isFinite(date.getTime())) return photo.path.split(/[\\/]/).at(-1);
    return date.toLocaleDateString(undefined, { day: 'numeric', month: 'short', year: 'numeric' });
  }
</script>

<Modal bind:open title="Review Beat Sync photos" maxWidth="680px">
  <div class="review">
    <p role="status"><strong>{picked.size.toLocaleString()} of {photos.length.toLocaleString()} selected</strong>
      · Suggested {initial.length.toLocaleString()}. Add or remove photos to fine-tune the pace.
    </p>
    <div class="photos">
      {#each photos as photo, index (index)}
        <button type="button" class="photo" use:observe data-index={index} aria-pressed={picked.has(index)}
          aria-label={`Photo ${index + 1}, ${caption(photo)}`} on:click={() => toggle(index)}>
          <span class="frame">
            {#if visible.has(index)}
              <DualCameraFrame primarySrc={photo.path} secondarySrc={photo.secondaryPath}
              reviewEdits={photo.photoEdits ?? undefined} interactive={false} forceSwapped={false}
              size="sm" fillTile thumbnail allowPreviewSwap={false} showDebugBadge={false} />
            {/if}
          </span>
          {#if picked.has(index)}<span class="check"><Check size={14} /></span>{/if}
          <span class="caption">{caption(photo)}</span>
        </button>
      {/each}
    </div>

  </div>
  <svelte:fragment slot="footer">
    <button type="button" class="btn btn-secondary" on:click={() => open = false}>Cancel</button>
    <button type="button" class="btn btn-primary" disabled={picked.size < 2}
      on:click={() => { apply(photos.filter((_, i) => picked.has(i))); open = false; }}>
      Use {picked.size.toLocaleString()} photos
    </button>
  </svelte:fragment>
</Modal>

<style>
  .review { display: grid; gap: 12px; font-size: var(--text-sm); color: var(--text-secondary); }
  strong { color: var(--text-main); }
  .photos { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 8px; max-height: min(52vh, calc(100vh - 260px)); scrollbar-gutter: stable; overscroll-behavior: contain; overflow-y: auto; padding: 4px; }
  .photo { min-width: 0; position: relative; padding: 3px; border: 2px solid transparent; border-radius: var(--radius-md); background: var(--bg-input); color: var(--text-secondary); cursor: pointer; }
  .photo:hover { border-color: var(--border-medium); }
  .photo[aria-pressed="true"] { border-color: var(--status-success); color: var(--text-main); }
  .frame { display: block; aspect-ratio: 3/4; overflow: hidden; border-radius: var(--radius-sm); pointer-events: none; }
  .check { position: absolute; top: 8px; right: 8px; border-radius: 50%; background: var(--status-success); color: var(--bg-input); display: grid; place-items: center; width: 22px; height: 22px; }
  .caption { display: block; padding: 6px 0 3px; font-size: var(--text-xs); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .photo:focus-visible { outline: 2px solid var(--accent-recap); outline-offset: 1px; }
  @media (max-width: 560px) { .photos { grid-template-columns: repeat(3, minmax(0, 1fr)); } }
</style>
