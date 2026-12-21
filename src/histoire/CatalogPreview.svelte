<script lang="ts">
  import { onMount } from 'svelte';
  import { mockIPC, mockWindows, clearMocks } from '@tauri-apps/api/mocks';
  export let componentPath: string;
  export let state = 'Default';
  const modules = import.meta.glob(['../components/**/*.svelte', '../views/*.svelte', '!../components/**/*.story.svelte']);
  const name = componentPath.split('/').at(-1)!.replace('.svelte', '');
  let Component: any;
  let props: any = {};
  let error = '';
  let ready = false;
  let contextOpen = false;
  let NavBar: any;
  const screen = componentPath.startsWith('views/');

  onMount(() => {
    let active = true;
    (async () => {
      try {
        const fixtures = await import('./fixtures');
        if (!active) return;
        mockIPC(fixtures.nativeResponse, { shouldMockEvents: true });
        mockWindows('main');
        fixtures.seedPreview(name, state);
        const module = await modules[`../${componentPath}`]() as { default: any };
        if (!active) return;
        props = fixtures.propsFor(name, state);
        if (screen) NavBar = (await import('../components/NavBar.svelte')).default;
        Component = module.default;
        ready = true;
      } catch (cause) {
        if (active) error = String(cause);
      }
    })();
    return () => { active = false; clearMocks(); };
  });
</script>

<div class="catalog-preview" class:screen data-catalog-path={componentPath} data-catalog-state={state} data-preview-ready={ready}>
  {#if error}
    <div class="preview-error" role="alert" data-preview-error>{error}</div>
  {:else if Component}
    <svelte:boundary onerror={(cause) => { error = String(cause); }}>
      {#snippet failed(cause)}<div role="alert" data-preview-error>{String(cause)}</div>{/snippet}
      {#if screen && NavBar}<svelte:component this={NavBar} />{/if}
      <div class="preview-content" class:screen-content={screen}>
        {#if name === 'Modal'}
          <svelte:component this={Component} {...props}>
            <p class="sample-copy">Export 18 memories with their original capture dates and locations.</p>
            <button class="btn btn-primary" on:click={() => props = { ...props, open: false }}>Done</button>
          </svelte:component>
          <button class="btn btn-secondary" on:click={() => props = { ...props, open: true }}>Open dialog</button>
        {:else if name === 'JobWorkspace'}
          <svelte:component this={Component}>
            <div class="card sample-card"><h2>Photo processing</h2><p>18 summer memories ready to export.</p></div>
            <div slot="aside" class="card sample-card"><h2>Export summary</h2><p>JPEG · Original capture dates</p></div>
            <div slot="footer"><button class="btn btn-primary">Export photos</button></div>
          </svelte:component>
        {:else if name === 'NavigationScope'}
          <svelte:component this={Component} {...props}><p class="sample-copy">This component provides a named navigation context to its children. It has no visible interface.</p></svelte:component>
        {:else if name === 'NavigationState'}
          <svelte:component this={Component} {...props} bind:value={contextOpen} />
          <button class="btn btn-secondary" on:click={() => contextOpen = !contextOpen}>Toggle tracked state</button>
          <p class="sample-copy">Current state {contextOpen ? 'open' : 'closed'}</p>
        {:else}
          <svelte:component this={Component} {...props} />
        {/if}
      </div>
    </svelte:boundary>
  {:else}
    <p role="status" class="sample-copy">Loading preview…</p>
  {/if}
  <p class="preview-note">Local sample data. Native dialogs, processing, and file actions are simulated.</p>
</div>

<style>
  .catalog-preview { min-height: 320px; width: 100%; min-width: 0; padding: 24px; background: var(--bg-main); color: var(--text-main); font-family: var(--font-ui); position: relative; }
  .catalog-preview.screen { padding: 0; min-height: 100vh; }
  .preview-content { min-width: 0; max-width: 100%; }
  .screen-content { padding: 24px; }
  .preview-note { margin: 24px 0 0; color: var(--text-muted, #8b8b96); font-size: 11px; line-height: 1.5; }
  .screen > .preview-note { padding: 0 24px 16px; }
  .sample-copy, .sample-card p { font-size: 14px; line-height: 1.6; color: var(--text-secondary, #b4b4bf); margin: 0 0 16px; }
  .sample-card { padding: 24px; }
  .sample-card h2 { font-size: 20px; margin: 0 0 12px; font-weight: 700; }
  .preview-error { padding: 20px; color: #fda4af; font-size: 14px; overflow-wrap: anywhere; }
  @media (max-width: 600px) { .catalog-preview, .screen-content { padding: 16px; } .catalog-preview.screen { padding: 0; } }
</style>
