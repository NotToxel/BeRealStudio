<script lang="ts">
  import { dialogFocus } from "$lib/dialogFocus";
  import NavigationState from '$components/NavigationState.svelte';
  import { prefersReducedMotion } from 'svelte/motion';
  import { fade, scale } from 'svelte/transition';

  export let open: boolean = false;
  export let title: string = '';
  export let maxWidth: string = '480px';
  export let showCloseButton: boolean = true;
  export let trackNavigation = true;
  export let withinView = false;

  function handleBackdropClick(e: MouseEvent) {
    if (e.target === e.currentTarget) {
      open = false;
    }
  }

  function handleKeyDown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      open = false;
    }
  }
</script>

{#if trackNavigation}
  <NavigationState name="modal:{title}" bind:value={open} initial={false} layer={true} />
{/if}

<svelte:window on:keydown={handleKeyDown} />

{#if open}
  <div
    class="modal-backdrop"
    class:within-view={withinView}
    role="dialog"
    use:dialogFocus
    aria-label={title || "Dialog"}
    aria-modal="true"
    tabindex="-1"
    transition:fade={{ duration: prefersReducedMotion.current ? 0 : 160 }}
    on:click={handleBackdropClick}
    on:keydown={(e) => e.key === 'Escape' && (open = false)}
  >
    <div
      class="modal-card"
      style="max-width: {maxWidth};"
      transition:scale={{ duration: prefersReducedMotion.current ? 0 : 180, start: 0.975 }}
    >
      {#if title || showCloseButton}
        <div class="modal-header">
          <div class="modal-title-slot">
            <slot name="title">
              <h3 class="title-sm font-bold text-white">{title}</h3>
            </slot>
          </div>

          {#if showCloseButton}
            <button
              type="button"
              class="btn-modal-close"
              on:click={() => (open = false)}
              aria-label="Close dialog"
            >
              <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                <line x1="18" y1="6" x2="6" y2="18"></line>
                <line x1="6" y1="6" x2="18" y2="18"></line>
              </svg>
            </button>
          {/if}
        </div>
      {/if}

      <div class="modal-body">
        <slot />
      </div>

      {#if $$slots.footer}
        <div class="modal-footer">
          <slot name="footer" />
        </div>
      {/if}
    </div>
  </div>
{/if}

<style>
  .modal-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.72);
    backdrop-filter: blur(8px);
    display: flex;
    align-items: flex-start;
    justify-content: center;
    z-index: 999;
    padding: clamp(10px, 3vw, 24px);
    overflow: auto;
    overscroll-behavior: contain;
  }

  .modal-card {
    background: var(--bg-card);
    border: 1px solid var(--border-medium);
    border-radius: var(--radius-lg);
    padding: clamp(14px, 2.5vw, 22px);
    width: 100%;
    min-width: 0;
    margin-block: auto;
    display: flex;
    flex-direction: column;
    gap: 14px;
    box-shadow: 0 20px 48px rgba(0, 0, 0, 0.75);
  }

  .within-view { position: absolute; }
  .within-view .modal-card { max-height: 100%; }
  .within-view .modal-body { min-height: 0; overflow: auto; }
  .within-view :is(.modal-header, .modal-footer) { flex: none; }

  .modal-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }

  .modal-title-slot {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }

  .btn-modal-close {
    background: transparent;
    border: none;
    color: var(--text-secondary);
    padding: 6px;
    min-width: 32px;
    min-height: 32px;
    border-radius: var(--radius-sm);
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: center;
    transition: all var(--transition-fast);
  }

  .btn-modal-close:hover {
    color: var(--text-main);
    background: var(--border-subtle);
  }

  .modal-body {
    display: flex;
    flex-direction: column;
    gap: 12px;
    font-size: var(--type-control);
    color: var(--text-secondary);
    line-height: 1.5;
  }

  .modal-footer {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 4px;
    padding-top: 10px;
    border-top: 1px solid var(--border-subtle);
  }
</style>
