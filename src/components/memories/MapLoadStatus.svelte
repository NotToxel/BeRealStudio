<script lang="ts">
  import MapPin from 'lucide-svelte/icons/map-pin';
  import LoaderCircle from 'lucide-svelte/icons/loader-circle';
  import AlertTriangle from 'lucide-svelte/icons/triangle-alert';

  export let title: string;
  export let detail: string;
  export let onRetry: (() => void) | undefined = undefined;
  export let onBrowse: () => void;
</script>

<div class="map-status">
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
    <button type="button" class="btn btn-secondary btn-sm" on:click={onBrowse}>Back to memories</button>
  </div>
</div>

<style>
  .map-status {
    display: grid;
    flex: 1;
    place-content: center;
    justify-items: center;
    gap: 16px;
    min-width: 0;
    min-height: 200px;
    padding: 24px;
    text-align: center;
    color: #f7f9fc;
    background: #121b2b;
    border-radius: 14px;
  }
  .status-content { max-width: 36ch; }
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
  p { margin: 6px 0 0; color: #beccdb; font-size: 13px; line-height: 1.5; }
  .status-actions { display: flex; flex-wrap: wrap; align-items: center; justify-content: center; gap: 8px; }
  .loading-indicator { display: grid; place-items: center; color: #b8e8ff; animation: spin 1.2s linear infinite; }
  @keyframes spin { to { transform: rotate(360deg); } }
  @media (prefers-reduced-motion: reduce) { .loading-indicator { animation: none; } }
</style>
