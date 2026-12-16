<script lang="ts">
  import Skeleton from '../Skeleton.svelte';
  import MapPin from 'lucide-svelte/icons/map-pin';
  import LoaderCircle from 'lucide-svelte/icons/loader-circle';
  import AlertTriangle from 'lucide-svelte/icons/triangle-alert';

  export let title: string;
  export let detail: string;
  export let onRetry: (() => void) | undefined = undefined;
  export let onBrowse: () => void;
</script>

<div class="map-status">
  {#if !onRetry}
    <div class="placeholder" aria-hidden="true">
      <div class="tools">
        <Skeleton width="140px" height="36px" />
        <Skeleton width="220px" height="34px" />
      </div>
      <div class="results">
        <Skeleton width="45%" height="20px" />
        {#each [70, 54, 82, 62, 74] as width}
          <div class="result">
            <Skeleton width="56px" height="70px" />
            <div>
              <Skeleton width={width + '%'} height="14px" />
              <Skeleton width="42%" height="10px" />
            </div>
          </div>
        {/each}
      </div>
    </div>
  {/if}
  <div class="message" class:failed={!!onRetry}>
    <div class="status-content" role={onRetry ? 'alert' : 'status'}>
      <div class="status-icon" aria-hidden="true">
        {#if onRetry}<AlertTriangle size={23} />{:else}<MapPin size={23} />{/if}
      </div>
      <h3>{title}</h3>
      <p>{detail}</p>
    </div>
    <div class="status-actions">
      {#if onRetry}
        <button type="button" class="btn btn-primary btn-sm" on:click={onRetry}>Retry map</button>
      {:else}
        <span class="loading-indicator" aria-hidden="true"><LoaderCircle size={16} /></span>
      {/if}
      <button type="button" class="btn btn-secondary btn-sm" on:click={onBrowse}>Back to Memories</button>
    </div>
  </div>
</div>

<style>
  .map-status {
    position: relative;
    overflow: auto;
    overscroll-behavior: contain;
    display: grid;
    flex: 1;
    place-content: safe center;
    justify-items: center;
    gap: 16px;
    min-width: 0;
    min-height: 0;
    padding: 24px;
    text-align: center;
    color: #f7f9fc;
    background: #121b2b;
    border-radius: 14px;
  }
  .placeholder {
    --skeleton-color: #273a50;
    position: absolute;
    inset: 16px;
    display: flex;
    justify-content: space-between;
    pointer-events: none;
  }
  .tools, .result > div { display: grid; align-content: start; gap: 10px; }
  .results {
    width: 420px;
    padding: 20px;
    overflow: hidden;
    background: #101923;
    border: 1px solid #57718855;
    border-radius: var(--radius-lg);
  }
  .result {
    display: grid;
    grid-template-columns: 56px 1fr;
    gap: 14px;
    align-items: center;
    margin-top: 22px;
  }
  .message {
    position: relative;
    display: grid;
    gap: 16px;
    justify-items: center;
    margin-right: 420px;
  }
  .message.failed { margin-right: 0; }
  .status-content { width: min(36ch, 100%); }
  .status-content p { min-height: 3em; }
  @media (max-width: 1100px) {
    .results { width: 360px; }
    .message { margin-right: 360px; }
  }
  @media (max-width: 840px), (max-height: 660px) {
    .placeholder { display: none; }
    .message { margin-right: 0; }
  }
  .status-icon {
    display: grid;
    place-items: center;
    width: 46px;
    height: 46px;
    margin: 0 auto 12px;
    border: 1px solid #345069;
    border-radius: var(--radius-md);
    color: #b8e8ff;
    background: #18283b;
  }
  h3 { margin: 0; font-size: 16px; }
  p { margin: 6px 0 0; color: #beccdb; font-size: var(--type-control); line-height: 1.5; }
  .status-actions { display: flex; flex-wrap: wrap; align-items: center; justify-content: center; gap: 8px; }
  .loading-indicator { display: grid; place-items: center; color: #b8e8ff; animation: spin 1.2s linear infinite; }
  @media (max-height: 660px) {
    .map-status { padding: 10px; }
    .message { gap: 8px; }
    .status-icon { display: none; }
    .status-content { width: min(52ch, 100%); }
  }
  @keyframes spin { to { transform: rotate(360deg); } }
  @media (prefers-reduced-motion: reduce) { .loading-indicator { animation: none; } }
</style>
