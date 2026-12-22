<script lang="ts">
  import Skeleton from '../Skeleton.svelte';
  import LoaderCircle from 'lucide-svelte/icons/loader-circle';
  import AlertTriangle from 'lucide-svelte/icons/triangle-alert';

  export let title: string;
  export let detail: string;
  export let onRetry: (() => void) | undefined = undefined;
  export let onBrowse: () => void;
  let listHeight = 0;
  const lineWidths = [70, 54, 82, 62, 74, 52, 75];
</script>

<div class="map-status">
  {#if !onRetry}
    <div class="placeholder" aria-hidden="true">
      <div class="summary surface">
        <Skeleton width="80px" height="12px" />
        <Skeleton width="100px" height="10px" />
      </div>
      <div class="actions surface">
        {#each [104, 96, 116] as width}
          <Skeleton width={width + 'px'} height="34px" />
        {/each}
      </div>
      <div class="tools surface">
        <Skeleton height="32px" />
        <Skeleton height="32px" />
        <div class="split"><Skeleton height="32px" /><Skeleton height="32px" /></div>
        <Skeleton height="32px" />
      </div>
      <div class="legend surface">
        <Skeleton width="74%" height="10px" />
        <Skeleton height="7px" />
        <div><Skeleton width="28%" height="7px" /><Skeleton width="22%" height="7px" /></div>
      </div>
      <div class="credit surface"><Skeleton height="10px" /></div>
      <div class="results surface">
        <div class="heading">
          <div class="lines"><Skeleton width="103px" height="14px" /><Skeleton width="56px" height="10px" /></div>
          <Skeleton width="74px" height="32px" />
          <Skeleton width="26px" height="26px" />
        </div>
        <div class="tabs"><Skeleton height="30px" /><Skeleton height="30px" /></div>
        <div class="result-list" bind:clientHeight={listHeight}>
          {#each Array(Math.ceil(listHeight / (94 * 4 / 3 + 16))) as _, index}
            {@const width = lineWidths[index % lineWidths.length]}
            <div class="result">
              <div class="portrait"><Skeleton height="100%" /><span class="bereal-preview-inset"></span></div>
              <div class="lines">
                <Skeleton width="72%" height="12px" />
                <Skeleton width="42%" height="10px" />
                <Skeleton width={width + '%'} height="12px" />
              </div>
              <Skeleton width="14px" height="14px" />
            </div>
          {/each}
        </div>
      </div>
    </div>
  {/if}
  <div class="message" class:failed={!!onRetry}>
    <div class="status-content" role={onRetry ? 'alert' : 'status'}>
      <h3>
        {#if onRetry}<AlertTriangle size={19} aria-hidden="true" />
        {:else}<span class="loading-indicator" aria-hidden="true"><LoaderCircle size={18} /></span>{/if}
        {title}
      </h3>
      <p>{detail}</p>
    </div>
    <div class="status-actions">
      {#if onRetry}<button type="button" class="btn btn-primary btn-sm" on:click={onRetry}>Retry map</button>{/if}
      <button type="button" class="btn btn-secondary btn-sm" on:click={onBrowse}>Back to Memories</button>
    </div>
  </div>
</div>

<style>
  .map-status {
    container-type: size;
    position: relative;
    flex: 1;
    min-width: 0;
    min-height: 0;
    overflow: hidden;
    color: var(--text-main);
    background: var(--bg-input);
    border-radius: var(--radius-lg);
  }
  .placeholder {
    position: absolute;
    inset: 0;
    pointer-events: none;
    --skeleton-color: var(--border-subtle);
  }
  .surface {
    position: absolute;
    left: 16px;
    display: flex;
    align-items: center;
    gap: 3px;
    padding: 4px;
    background: var(--bg-card);
    border: 1px solid var(--border-medium);
    border-radius: var(--radius-md);
  }
  .summary { top: 16px; height: 38px; gap: 12px; padding: 0 12px; }
  .actions { top: 62px; }
  .tools { top: 116px; flex-direction: column; width: 64px; }
  .split, .tabs { display: grid; grid-template-columns: 1fr 1fr; width: 100%; gap: 5px; }
  .split { grid-template-columns: 1.5fr 1fr; gap: 2px; }
  .credit { bottom: max(42px, var(--credit-inset, 0px)); width: 210px; height: 26px; padding: 7px; }
  .legend { bottom: calc(max(42px, var(--credit-inset, 0px)) + 30px); width: 148px; height: 65px; padding: 10px; display: grid; gap: 8px; }
  .legend div { display: flex; justify-content: space-between; }
  .results {
    inset: 16px 16px 16px auto;
    width: var(--map-panel-width, clamp(300px, 36%, 420px));
    display: grid;
    grid-template-rows: auto auto minmax(0, 1fr);
    align-items: stretch;
    overflow: hidden;
    padding: 0 12px;
    border-radius: var(--radius-lg);
  }
  .heading, .result { display: flex; align-items: center; gap: 12px; }
  .heading { height: 69px; padding: 0 2px; }
  .lines { display: grid; gap: 7px; flex: 1; min-width: 0; }
  .tabs { padding: 4px; border-radius: var(--radius-md); margin-bottom: 10px; background: var(--bg-input); }
  .result { padding: 8px 24px 8px 8px; }
  .portrait { position: relative; width: 94px; aspect-ratio: 3 / 4; flex: none; }
  .portrait span { inset: 3.78% auto auto 3.78%; width: 42%; background: var(--bg-card); --bereal-preview-inset-fill: var(--border-medium); }
  .portrait span::before { inset: 2px; }
  .message {
    position: absolute;
    inset: 112px calc(var(--map-panel-width, clamp(300px, 36%, 420px)) + 24px) 110px var(--map-tool-left, 88px);
    overflow: auto;
    display: grid;
    align-content: safe center;
    justify-items: center;
    gap: 14px;
    padding: 8px;
    text-align: center;
    overscroll-behavior: contain;
  }
  .message.failed { inset: 0; }
  h3, .status-actions { display: flex; align-items: center; justify-content: center; gap: 8px; }
  h3 { margin: 0; font-size: 16px; font-weight: 650; }
  .status-actions { flex-wrap: wrap; }
  .failed h3 :global(svg) { color: var(--status-warning); }
  p { margin: 6px auto 0; min-height: 3em; max-width: 38ch; color: var(--text-secondary); font-size: var(--type-control); line-height: 1.5; }
  .loading-indicator { display: grid; color: var(--status-info); }
  @container (height < 530px) {
    .legend { display: none; }
    .message:not(.failed) { bottom: 50px; }
    .credit { width: 124px; }
  }
  @container (width < 705px) or (height < 340px) {
    .placeholder { display: none; }
    .message:not(.failed) { inset: 0; }
  }
  @keyframes spin { to { transform: rotate(360deg); } }
  @media (prefers-reduced-motion: no-preference) { .loading-indicator { animation: spin 1.2s linear infinite; } }
</style>
