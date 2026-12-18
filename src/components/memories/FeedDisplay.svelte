<script lang="ts">
  import SlidersHorizontal from 'lucide-svelte/icons/sliders-horizontal';
  import { fade } from 'svelte/transition';
  import { prefersReducedMotion } from 'svelte/motion';
  import { memoryHeaderSettings } from '$lib/memoriesStore';
  import NavigationState from '../NavigationState.svelte';
  import Toggle from '../Toggle.svelte';

  let open = false;
  let root: HTMLDivElement;
  let trigger: HTMLButtonElement;
  function dismissOutside(event: Event) {
    if (!root.contains(event.target as Node)) open = false;
  }
  function restoreFocus(panel: HTMLElement) {
    return { destroy() {
      if (panel.contains(document.activeElement) || document.activeElement === document.body)
        trigger?.focus({ preventScroll: true });
    }};
  }
</script>

<NavigationState record={false} name="feed-display" bind:value={open} />
<svelte:window on:pointerdown={dismissOutside} on:focusin={dismissOutside} />
<div class="display" bind:this={root}>
  <button type="button" class="btn btn-ghost btn-sm" title="Display options" aria-label="Display options"
    bind:this={trigger} aria-expanded={open} on:click={() => open = !open}>
    <SlidersHorizontal size={16} />
  </button>
  {#if open}
    <section aria-label="Memory display" use:restoreFocus transition:fade={{ duration: prefersReducedMotion.current ? 0 : 120 }}>
      <h3>Memory display</h3>
      <Toggle label="BeReal feed style" description="Larger captions and header text" bind:checked={$memoryHeaderSettings.beRealFeedStyle} />
      <Toggle label="Location" bind:checked={$memoryHeaderSettings.showLocation} />
      <Toggle label="Time tag" bind:checked={$memoryHeaderSettings.showTimeTag} />
      <Toggle label="Weekdays in date details" bind:checked={$memoryHeaderSettings.showWeekdays} />
      <Toggle label="Late time" disabled={!$memoryHeaderSettings.showTimeTag} bind:checked={$memoryHeaderSettings.showLateAddition} />
      <Toggle label="Interactions" bind:checked={$memoryHeaderSettings.showInteractions} />
      <Toggle label="Comment icon on photo" disabled={!$memoryHeaderSettings.showInteractions} bind:checked={$memoryHeaderSettings.showFeedCommentIcon} />
      <Toggle label="Retakes in details" bind:checked={$memoryHeaderSettings.showRetakesInDetails} />
    </section>
  {/if}
</div>

<style>
  .display { position: relative; }
  button { padding: 7px; }
  section {
    position: absolute; top: calc(100% + 8px); right: 0;
    width: min(290px, calc(100vw - 32px));
    max-height: calc(100dvh - var(--titlebar-height, 38px) - 72px);
    overflow-y: auto; overscroll-behavior: contain;
    background: var(--bg-card); border: 1px solid var(--border-medium);
    border-radius: var(--radius-lg); padding: 14px;
    display: grid; gap: 12px; box-shadow: 0 12px 36px #0008;
  }
  h3 { font-size: 14px; color: var(--text-main); font-weight: 650; }
</style>
