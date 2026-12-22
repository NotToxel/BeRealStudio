<script lang="ts">
  import type { ImportPreview } from '$lib/tauri';
  import { memoryGridLayout, metadataHeight } from '$lib/memoryGrid';
  import EditorLoading from './EditorLoading.svelte';
  import Skeleton from './Skeleton.svelte';
  import LoaderCircle from 'lucide-svelte/icons/loader-circle';
  export let immediate = false;
  export let name: string;
  export let previews: ImportPreview[] = [];
  export let detail = '';
  export let leave: (() => void) | undefined = undefined;
  $: memories = name === 'Memories';
  $: editor = name === 'Photos' || name === 'Recap';
  let viewportWidth = 0;
  let gridWidth = 0;
  let gridHeight = 0;
  $: layout = memoryGridLayout(gridWidth, viewportWidth);
  $: rows = Math.ceil(gridHeight / (layout.rowHeight + layout.gap));
</script>

<svelte:window bind:innerWidth={viewportWidth} />

<div class="loading-view" class:memories class:editor class:immediate>
  {#if memories}
    <div class="explorer-header" aria-hidden="true">
      <div class="explorer-actions">
        <div class="views">
          {#each [110, 104, 74, 90] as width}<Skeleton width={width + 'px'} height="30px" />{/each}
        </div>
        <div class="archive-actions"><Skeleton width="110px" height="40px" /><Skeleton width="146px" height="40px" /></div>
      </div>
      <div class="filters">
        <Skeleton height="40px" />
        <div class="filter-chips">
          {#each [130, 86, 105, 134, 82] as width}<Skeleton width={width + 'px'} height="40px" />{/each}
        </div>
        <Skeleton width="68px" height="28px" />
      </div>
    </div>
  {:else if editor}
    <EditorLoading photos={name === 'Photos'} />
  {/if}
  <div class="loading-content">
    {#if memories || previews.length}
      <div class="preview-strip" bind:clientWidth={gridWidth} bind:clientHeight={gridHeight}
        style:grid-template-columns={memories ? 'repeat(' + layout.columns + ', minmax(0, 1fr))' : undefined}
        style:gap={memories ? layout.gap + 'px' : undefined}
        style:--metadata-height={metadataHeight + 'px'} aria-label="Archive previews">
        {#each Array(memories ? layout.columns * rows : 4) as _, index}
          {@const item = previews[index]}
          <figure>
            <div class="preview-photo">
              {#if item}
                <img src={item.photo} alt="BeReal" />
              {:else}
                <Skeleton height="100%" />
                <span class="bereal-preview-inset" aria-hidden="true"></span>
              {/if}
            </div>
            <figcaption>{#if item}{item.date}{:else}<Skeleton width="64%" height="10px" />{/if}</figcaption>
          </figure>
        {/each}
      </div>
    {:else if !editor}
      <div class="camera-frame" aria-hidden="true">
        <span class="scan-line"></span>
        <span class="bereal-preview-inset"></span>
      </div>
    {/if}
    <div class="progress">
      {#if memories}<Skeleton width="135px" height="18px" /><div class="divider"></div>{/if}
      <div role="status">
        <p>{#if memories}<span class="spinner" aria-hidden="true"><LoaderCircle size={18} /></span>{/if}Opening {name}…</p>
        {#if detail}<span class="detail">{detail}</span>{/if}
      </div>
      {#if leave}<button type="button" class="btn btn-secondary btn-sm" on:click={leave}>Leave import</button>{/if}
    </div>
  </div>
</div>

<style>
  .loading-view {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
    overflow: auto;
    animation: reveal-loader 150ms ease-out 180ms backwards;
  }
  .loading-content {
    display: grid;
    flex: 1;
    place-content: safe center;
    justify-items: center;
    gap: 1.5rem;
    padding: 2rem 1rem;
    text-align: center;
  }

  .loading-view.immediate { animation: none; }

  .memories {
    --skeleton-color: var(--border-subtle);
    background: var(--bg-main);
  }
  .explorer-header { display: grid; grid-template-columns:minmax(0, 1fr); gap: 9px; padding: 6px 0 14px; flex:none; }
  .explorer-actions, .archive-actions, .views, .filter-chips { display: flex; align-items: center; gap: 8px; }
  .explorer-actions { justify-content: space-between; }
  .views, .filters { background: var(--bg-card); border: 1px solid var(--border-subtle); }
  .views { padding: 3px; gap: 3px; border-radius: var(--radius-full); }
  .views :global(.skeleton) { border-radius: var(--radius-full); }
  .filters {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto auto;
    align-items: center;
    gap: 8px 12px;
    padding: 10px 14px;
    border-radius: var(--radius-lg);
  }
  @media (max-width: 1160px) {
    .filters { grid-template-columns: minmax(0, 1fr) auto; }
    .filter-chips { grid-area: 2 / 1 / auto / -1; justify-content: flex-end; }
  }
  .views, .archive-actions { max-width:100%; }
  .filter-chips { flex-wrap:wrap; gap:6px; }
  @media (max-width: 760px) {
    .explorer-actions { flex-direction:column; align-items:start; }
    .archive-actions { align-self:end; }
  }
  @media (max-height: 500px) {
    .explorer-header { display: none; }
  }
  .memories, .editor { overflow: hidden; }
  .memories .loading-content {
    display:flex; flex-direction:column; justify-content:flex-start; gap:14px;
    padding:0 42px 0 0; min-height:0; overflow:hidden;
  }
  .memories .preview-strip { flex:1; min-height:0; width:100%; align-content:start; overflow:hidden; }
  .memories figcaption { margin:0; height:var(--metadata-height); }
  .memories .progress { order:-1; height:32px; flex:none; display:flex; align-items:center; gap:14px; }
  .divider { flex:1; height:1px; background:var(--border-subtle); }
  .memories [role=status] { display:flex; position:static; padding:0; align-items:center; gap:10px; }
  .memories .detail { margin:0; }
  .loading-view.memories p { font-size:var(--type-control); }
  @media(max-width:850px) { .memories .detail, .memories .progress :global(.skeleton) { display:none; } }
  .editor { max-width:1760px; margin-inline:auto; gap:14px; position:relative; }
  .editor .loading-content { position:absolute; width:1px; height:1px; padding:0; overflow:hidden; clip-path:inset(50%); }
  .memories p { display: flex; align-items: center; justify-content: center; gap: 8px; }
  .spinner { display: grid; color: var(--status-info); }
  @media (prefers-reduced-motion: no-preference) { .spinner { animation: spin 1.2s linear infinite; } }
  @keyframes spin { to { transform: rotate(360deg); } }

  @keyframes reveal-loader {
    from { opacity: 0; visibility: hidden; }
  }

  .preview-strip {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    width: min(72vw, 90vh, 660px);
    gap: 12px;
  }

  figure { margin: 0; }
  .preview-photo {
    position: relative;
    aspect-ratio: 3 / 4;
    border-radius: var(--radius-md);
    overflow: hidden;
    background: var(--bg-card);
    box-shadow: 0 0 0 1px var(--border-medium);
  }
  .preview-photo .bereal-preview-inset {
    background: var(--bg-card);
    --bereal-preview-inset-fill: var(--border-medium);
  }
  .preview-photo .bereal-preview-inset::before { inset: 2px; }
  .preview-photo img { display: block; width: 100%; height: 100%; object-fit: cover; }
  figcaption {
    display: grid;
    place-items: center;
    margin-top: 8px;
    line-height: 1.5;
    min-height: 1.5em;
    font-size: var(--type-caption);
    color: var(--text-secondary);
    font-variant-numeric: tabular-nums;
  }

  .detail {
    display: block;
    margin-top: 6px;
    color: var(--text-secondary);
    font-size: var(--type-control);
  }

  .camera-frame {
    position: relative;
    width: 4.5rem;
    aspect-ratio: 3 / 4;
    overflow: hidden;
    box-shadow: 0 0 0 1px var(--border-focus);
    border-radius: 9px;
    background: var(--bg-card);
  }

  .camera-frame .bereal-preview-inset {
    --bereal-preview-inset-fill: var(--bg-main);
    background: var(--text-secondary);
  }

  .camera-frame .bereal-preview-inset::before {
    inset: 1px;
  }

  .scan-line {
    position: absolute;
    inset: 50% 4px auto;
    height: 1px;
    background: var(--accent-yellow);
    animation: scan 1.8s ease-in-out infinite alternate;
  }

  .loading-view p {
    margin: 0;
    color: var(--text-main);
    font-size: 1rem;
    font-weight: 600;
  }

  @keyframes scan {
    from { transform: translateY(-2.5rem); }
    to { transform: translateY(2.5rem); }
  }

  @media (prefers-reduced-motion: reduce) {
    .loading-view, .scan-line { animation: none; }
  }
</style>
