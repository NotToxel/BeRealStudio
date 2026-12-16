<script lang="ts">
  import RotateCw from 'lucide-svelte/icons/rotate-cw';
  import CircleAlert from 'lucide-svelte/icons/circle-alert';
  import { currentView } from '$lib/stores';

  export let message: string;
  export let retry: (() => void) | undefined = undefined;
</script>

<section aria-label="Recovery options">
  <CircleAlert size={36} color="var(--status-error)" aria-hidden="true" />
  <h1 role="alert">{message}</h1>
  <p>{retry ? 'Try opening this view again. If that fails, reload the app.' : 'Reload the app to try again.'}</p>
  <div>
    {#if retry}
      <button type="button" class="btn btn-primary btn-md" on:click={retry}>Try again</button>
      {#if $currentView !== 'home'}
        <button type="button" class="btn btn-secondary btn-md" on:click={() => currentView.set('home')}>Go to Home</button>
      {/if}
    {/if}
    <button type="button" class="btn btn-md" class:btn-primary={!retry} class:btn-secondary={!!retry} on:click={() => window.location.reload()}>
      <RotateCw size={17} aria-hidden="true" /> Reload app
    </button>
  </div>
</section>

<style>
  section {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    min-height: 75%;
    padding: 36px 20px;
    text-align: center;
  }
  h1 { margin: 18px 0 8px; font-size: 24px; letter-spacing: -.025em; }
  p { color: var(--text-secondary); text-wrap: balance; }
  div { display: flex; flex-wrap: wrap; justify-content: center; gap: 10px; margin-top: 24px; }
  button { min-height: 44px; }
</style>
