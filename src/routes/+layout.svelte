<script lang="ts">
  import '../styles/global.css';
  import { onMount, tick } from 'svelte';
  import { page } from '$app/state';
  import { pushState, replaceState } from '$app/navigation';
  import { withDeadline } from '$lib/jobCancellation';
  import { navigation } from '$lib/navigation';
  let pageScrolling = false;
  let scrollIdleTimer: ReturnType<typeof setTimeout> | undefined;
  const styledScrollbarViews = ['toolkit-config', 'recapper-config', 'settings', 'about', 'activity'];
  $: hasStyledScrollbar = styledScrollbarViews.includes($currentView);

  function handleMainScroll() {
    if (!hasStyledScrollbar) return;
    pageScrolling = true;
    clearTimeout(scrollIdleTimer);
    scrollIdleTimer = setTimeout(() => { pageScrolling = false; }, 700);
  }

  onMount(() => {
    const root = document.documentElement;
    const pointer = () => { root.dataset.focusModality = 'pointer'; };
    const keyboard = (event: KeyboardEvent) => {
      if (event.key === 'Tab') root.dataset.focusModality = 'keyboard';
    };
    // Capture before dialogs and popovers handle their own keyboard events.
    window.addEventListener('keydown', keyboard, true);
    window.addEventListener('pointerdown', pointer, true);
    window.dispatchEvent(new Event('bereal-app-mounted'));
    let cleanup: (() => void) | undefined;
    let mounted = true;
    void tick().then(() => {
      if (!mounted) return;
      cleanup = navigation.start(window, {
        push: (url, state) => pushState(url, { ...page.state, ...state }),
        replace: (url, state) => replaceState(url, { ...page.state, ...state }),
        // Read the event's immutable payload, rather than page state which may
        // still describe the page being left when popstate listeners run.
        read: event => Object.values(event.state || {})
          .map(value => (value as { berealNavigation?: { session: string; index: number } } | null)?.berealNavigation)
          .find(Boolean),
      });
    });
    return () => {
      window.removeEventListener('keydown', keyboard, true);
      window.removeEventListener('pointerdown', pointer, true);
      delete root.dataset.focusModality;
      mounted = false;
      clearTimeout(scrollIdleTimer);
      cleanup?.();
    };
  });
  import { currentView } from '$lib/stores';
  import TitleBar from '$components/TitleBar.svelte';
  import ImportProgress from '$components/memories/ImportProgress.svelte';
  import OfflineImages from '$components/memories/OfflineImages.svelte';
  import {experimentalMorpheImport} from '$lib/morphe';
  import NavBar from '$components/NavBar.svelte';
  import ErrorModal from '$components/ErrorModal.svelte';
  import { activeFeedMemory, contextMenuState, exportModalState } from '$lib/memoriesStore';

  // Keep overlays mounted after first use so navigation and closing transitions survive tab changes.
  function loadMemoryTools() {
    return withDeadline(import('$components/memories/MemoryTools.svelte'), 15000, 'Memory tools did not load.');
  }
  let memoryTools: ReturnType<typeof loadMemoryTools> | undefined;
  $: if (!memoryTools && ($currentView === 'memories' || $activeFeedMemory || $contextMenuState.isOpen || $exportModalState.isOpen)) {
    memoryTools = loadMemoryTools();
  }
  import { orientationReviewOpen, scanningArchive, activePhotoArchive } from '$lib/photoEdits';
</script>

<svelte:window on:contextmenu={(e) => e.preventDefault()} />

<div class="app-container">
  <TitleBar />
  <NavBar />
  <main
    class="main-content"
    data-navigation-scroll="main"
    class:is-memories-view={$currentView === 'memories'}
    data-page-scrollbar={hasStyledScrollbar ? $currentView : undefined}
    class:is-page-scrolling={hasStyledScrollbar && pageScrolling}
    on:scroll={handleMainScroll}
  >
    <slot />
  </main>
</div>

<ErrorModal />
{#if memoryTools}
  {#await memoryTools then tools}
    <svelte:component this={tools.default} />
  {:catch}
    <p class="orientation-status" role="alert">
      Could not open memory tools.
      <button type="button" class="btn btn-secondary btn-sm" on:click={() => memoryTools = loadMemoryTools()}>Retry</button>
    </p>
  {/await}
{/if}
{#if $experimentalMorpheImport}<OfflineImages/><ImportProgress/>{/if}
{#if $orientationReviewOpen || $scanningArchive === $activePhotoArchive}
  {#await withDeadline(import('$components/memories/OrientationReview.svelte'), 15000, 'Orientation review did not load.')}
    <p class="orientation-status" role="status">Opening orientation review…</p>
  {:then view}
    <svelte:boundary>
      <svelte:component this={view.default} />
      {#snippet failed(_error, reset)}
        <p class="orientation-status" role="alert">
          Could not display orientation review.
          <button type="button" class="btn btn-secondary btn-sm" on:click={reset}>Retry</button>
          <button type="button" class="btn btn-secondary btn-sm" on:click={() => orientationReviewOpen.set(false)}>Close</button>
        </p>
      {/snippet}
    </svelte:boundary>
  {:catch}
    <p class="orientation-status" role="alert">
      Could not open orientation review.
      <button type="button" class="btn btn-secondary btn-sm" on:click={() => orientationReviewOpen.set(false)}>Close</button>
    </p>
  {/await}
{/if}

<style>
  .orientation-status {
    position: fixed;
    inset: auto 1rem 1rem auto;
    z-index: 100;
    padding: 1rem;
    background: var(--bg-card, #18181b);
    border-radius: var(--radius-md);
  }

  :global(body) {
    background-color: #0a0a0c;
  }
</style>
