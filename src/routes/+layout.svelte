<script lang="ts">
  import '../styles/global.css';
  import { onMount, tick } from 'svelte';
  import { page } from '$app/state';
  import { pushState, replaceState } from '$app/navigation';
  import { navigation } from '$lib/navigation';
  onMount(() => {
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
    return () => { mounted = false; cleanup?.(); };
  });
  import { currentView } from '$lib/stores';
  import TitleBar from '$components/TitleBar.svelte';
  import NavBar from '$components/NavBar.svelte';
  import ErrorModal from '$components/ErrorModal.svelte';
  import MemoryContextMenu from '$components/memories/MemoryContextMenu.svelte';
  import ExportMemoryModal from '$components/memories/ExportMemoryModal.svelte';
  import MemoryFeedModal from '$components/memories/MemoryFeedModal.svelte';
  import MemorySelectionDock from '$components/memories/MemorySelectionDock.svelte';
  import { orientationReviewOpen } from '$lib/photoEdits';
</script>

<svelte:window on:contextmenu={(e) => e.preventDefault()} />

<div class="app-container">
  <TitleBar />
  <NavBar />
  <main class="main-content" data-navigation-scroll="main" class:is-memories-view={$currentView === 'memories'}>
    <slot />
  </main>
</div>

<ErrorModal />
<MemoryContextMenu />
<ExportMemoryModal />
<MemoryFeedModal />
{#if $orientationReviewOpen}
  {#await import('$components/memories/OrientationReview.svelte') then view}
    <svelte:component this={view.default} />
  {/await}
{/if}
{#if $currentView === 'memories'}
  <MemorySelectionDock />
{/if}

<style>
  :global(body) {
    background-color: #0a0a0c;
  }
</style>
