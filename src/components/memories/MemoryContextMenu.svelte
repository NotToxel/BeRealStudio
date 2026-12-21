<script lang="ts">
  import MemoryActionMenu from './MemoryActionMenu.svelte';
  import { memoryNotice, notifyMemory } from '$lib/memoryNotice';
  import { revealInFolder } from '$lib/tauri';
  import Loader from 'lucide-svelte/icons/loader-circle';
  import {
    contextMenuState,
    closeContextMenu,
    openFeedAt,
    selectedMemoryIds,
    selectedCount,
    toggleMemorySelection,
    toggleDateSelection,
    toggleMemoryGroup,
    lastSelectedMemoryId,
    clearSelection,
    openBatchExport,
    openBatchTimezone,
  } from '$lib/memoriesStore';
  import Download from 'lucide-svelte/icons/download';
  import Check from 'lucide-svelte/icons/check';
  import Eye from 'lucide-svelte/icons/eye';
  import Square from 'lucide-svelte/icons/square';
  import SquareCheck from 'lucide-svelte/icons/square-check';
  import Globe from 'lucide-svelte/icons/globe';
  import X from 'lucide-svelte/icons/circle-x';

  let viewportWidth = 0;
  let viewportHeight = 0;
  let actions: MemoryActionMenu;
  let menuWidth = 0;
  let menuHeight = 0;
  const edgeGap = 8;

  $: menuState = $contextMenuState;
  $: memory = menuState.memory;
  $: place = menuState.place;
  $: placeSelected = place?.memories.every(item => $selectedMemoryIds.has(item.id));
  $: day = menuState.day;
  $: isSelected = day ? day.memories.every(item => $selectedMemoryIds.has(item.id))
    : memory ? $selectedMemoryIds.has(memory.id) : false;
  $: left = Math.max(edgeGap, Math.min(menuState.x, viewportWidth - menuWidth - edgeGap));
  $: top = menuState.y + menuHeight <= viewportHeight - edgeGap
    ? Math.max(edgeGap, menuState.y)
    : Math.max(edgeGap, menuState.y - menuHeight);

  function focusMenu(node: HTMLElement) {
    const frame = requestAnimationFrame(() => node.focus({ preventScroll: true }));
    return { destroy: () => cancelAnimationFrame(frame) };
  }

  function navigateMenu(event: KeyboardEvent & { currentTarget: HTMLElement }) {
    actions?.copyShortcut(event);
    if (!['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(event.key)) return;
    const controls = Array.from(event.currentTarget.querySelectorAll<HTMLElement>('button:enabled, summary'))
      .filter(item => item.getClientRects().length);
    if (!controls.length) return;
    event.preventDefault();
    event.stopPropagation();
    const index = controls.indexOf(event.target as HTMLElement);
    const next = event.key === 'Home' ? 0 : event.key === 'End' ? controls.length - 1
      : event.key === 'ArrowDown' ? (index + 1) % controls.length
      : index <= 0 ? controls.length - 1 : index - 1;
    const control = controls[next];
    control.focus({ preventScroll: true });
    // WebKit may focus an offscreen button without scrolling the menu.
    const menu = event.currentTarget;
    const bounds = menu.getBoundingClientRect();
    const item = control.getBoundingClientRect();
    if (item.bottom > bounds.bottom - edgeGap) menu.scrollTop += item.bottom - bounds.bottom + edgeGap;
    else if (item.top < bounds.top + edgeGap) menu.scrollTop += item.top - bounds.top - edgeGap;
  }

  function handleToggleSelection() {
    if (place) {
      toggleMemoryGroup(place.memories);
      lastSelectedMemoryId.set(place.memories[0].id);
    } else if (day) {
      toggleDateSelection(day.date, day.memories);
    } else if (memory) {
      toggleMemorySelection(memory.id);
    }
    closeContextMenu();
  }

  function handleOpenBatchExport() {
    closeContextMenu();
    openBatchExport(false);
  }

  function handleOpenBatchTimezone() {
    closeContextMenu();
    openBatchTimezone();
  }

  function handleClearSelection() {
    closeContextMenu();
    clearSelection();
  }

  function handleOpenFeed() {
    closeContextMenu();
    if (memory) {
      openFeedAt(memory);
    }
  }

  async function reveal(path: string) {
    try {
      await revealInFolder(path);
    } catch {
      notifyMemory({ kind: 'error', title: 'Couldn’t show file in folder', text: path });
    }
  }

  function showNotice(node: HTMLElement) {
    // Keep the notice interactive when a native detail dialog is open.
    document.querySelector('dialog:modal')?.append(node);
    node.showPopover();
    return { destroy: () => node.remove() };
  }
</script>

<svelte:window
  bind:innerWidth={viewportWidth}
  bind:innerHeight={viewportHeight}
  on:click={closeContextMenu}
  on:keydown={(e) => e.key === 'Escape' && closeContextMenu()}
/>

{#if menuState.isOpen && (memory || place)}
  <!-- Floating Context Menu Overlay -->
  <div
    class="custom-context-menu"
    use:focusMenu
    bind:offsetWidth={menuWidth}
    bind:offsetHeight={menuHeight}
    style:left="{left}px"
    style:top="{Math.min(top, Math.max(edgeGap, viewportHeight - menuHeight - edgeGap))}px"
    style:visibility={menuWidth && menuHeight ? 'visible' : 'hidden'}
    role="menu"
    aria-label={place ? "Place actions" : "Memory actions"}
    tabindex="-1"
    on:click|stopPropagation
    on:keydown={navigateMenu}
  >
    {#if place}
      <div class="menu-section-label place-label">{place.name}</div>
      <button type="button" class="menu-item" on:click={handleToggleSelection}>
        {#if placeSelected}<SquareCheck size={16} />{:else}<Square size={16} />{/if}
        <span>{placeSelected ? 'Deselect' : 'Select'} all {place.memories.length} {place.memories.length === 1 ? 'photo' : 'photos'}</span>
      </button>
    {:else if memory}
    <MemoryActionMenu bind:this={actions} {memory} context={{ close: closeContextMenu }}>
      <!-- Selection Action -->
      {#if !day || day.memories.length}
        <button type="button" class="menu-item" on:click={handleToggleSelection}>
          {#if isSelected}
            <SquareCheck size={16} class="menu-item-icon text-amber-400" />
          {:else}
            <Square size={16} class="menu-item-icon text-muted" />
          {/if}
          <span>{isSelected ? 'Deselect' : 'Select'} {day && day.memories.length > 1 ? `all ${day.memories.length} photos on this day` : 'photo'}</span>
        </button>
      {/if}

      {#if $selectedCount > 1}
        <div class="menu-divider"></div>
        <div class="menu-section-label">BATCH SELECTION ({$selectedCount})</div>
        <button type="button" class="menu-item" on:click={handleOpenBatchExport}>
          <Download size={16} class="menu-item-icon text-amber-400" />
          <span>Export selection ({$selectedCount})…</span>
        </button>
        <button type="button" class="menu-item" on:click={handleOpenBatchTimezone}>
          <Globe size={16} class="menu-item-icon text-sky-400" />
          <span>Set time zone ({$selectedCount})…</span>
        </button>
        <button type="button" class="menu-item" on:click={handleClearSelection}>
          <X size={16} class="menu-item-icon text-rose-400" />
          <span>Clear selection</span>
        </button>
      {/if}

      <div class="menu-divider"></div>

      <!-- Quick View -->
      <button type="button" class="menu-item" on:click={handleOpenFeed}>
        <Eye size={16} class="menu-item-icon text-sky-400" />
        <span>View in feed</span>
      </button>
      <div class="menu-divider"></div>
    </MemoryActionMenu>
    {/if}
  </div>
{/if}

{#if $memoryNotice}
  {@const notice = $memoryNotice}
  <div class="notice" popover="manual" use:showNotice>
    <div role={notice.kind === 'error' ? 'alert' : 'status'}>
      <strong>
        {#if notice.kind === 'error'}
          <X size={17} color="var(--status-error)" />
        {:else if notice.kind === 'pending'}
          <Loader size={17} class="animate-spin" />
        {:else}
          <Check size={17} color="var(--status-success)" />
        {/if}
        {notice.title}
      </strong>
      {#if notice.text}<span title={notice.path ?? notice.text}>{notice.text}</span>{/if}
    </div>
    {#if notice.path}
      {@const path = notice.path}
      <button type="button" class="btn btn-secondary btn-sm" on:click={() => reveal(path)}>Show in folder</button>
    {/if}
  </div>
{/if}

<style>
  .notice {
    position: fixed;
    inset: auto 16px 16px auto;
    margin: 0;
    max-width: min(340px, calc(100vw - 32px));
    padding: 12px 16px;
    background: var(--bg-card-subtle);
    border: 1px solid var(--border-medium);
    border-radius: var(--radius-md);
    box-shadow: 0 8px 24px #0008;
    color: var(--text-main);
    font: var(--type-control) var(--font-ui);
    pointer-events: none;
  }
  .notice strong { display: flex; align-items: center; gap: 7px; font-weight: 600; }
  .notice span {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    overflow: hidden;
    overflow-wrap: anywhere;
    margin-top: 4px;
    color: var(--text-secondary);
    font-size: var(--type-support);
  }
  .notice button { pointer-events: auto; margin-top: 8px; }

  .custom-context-menu {
    position: fixed;
    box-sizing: border-box;
    width: 278px;
    color: var(--text-main);
    max-width: calc(100vw - 16px);
    max-height: calc(100vh - 16px);
    overflow: auto;
    overscroll-behavior: contain;
    background: var(--bg-card-subtle);
    -webkit-backdrop-filter: blur(24px);
    backdrop-filter: blur(24px);
    border: 1px solid var(--border-medium);
    border-radius: var(--radius-lg);
    box-shadow: 0 12px 32px #0009;
    padding: 6px;
    z-index: 1000;
    display: flex;
    flex-direction: column;
    gap: 2px;
    animation: menuFadeIn 0.14s cubic-bezier(0.16, 1, 0.3, 1);
  }

  .custom-context-menu > :global(*) {
    flex-shrink: 0;
  }

  @keyframes menuFadeIn {
    from {
      opacity: 0;
      transform: scale(0.95);
    }
    to {
      opacity: 1;
      transform: scale(1);
    }
  }

  .menu-section-label {
    font-size: var(--type-caption);
    font-weight: 600;
    color: var(--text-muted);
    letter-spacing: 0.08em;
    padding: 4px 8px 2px 8px;
  }

  .place-label { overflow-wrap: anywhere; color: var(--text-main); letter-spacing: normal; }

  .menu-divider {
    height: 1px;
    background: rgba(255, 255, 255, 0.07);
    margin: 3px 0;
  }

  .menu-item {
    display: flex;
    align-items: center;
    gap: 9px;
    width: 100%;
    min-height: 30px;
    padding: 6px 8px;
    background: transparent;
    border: none;
    border-radius: var(--radius-sm);
    color: var(--text-secondary);
    font-size: var(--type-support);
    font-weight: 500;
    text-align: left;
    cursor: pointer;
    transition: all 0.12s ease;
  }

  .menu-item :global(svg) { flex: none; opacity: .85; }
  .menu-item :global(.lucide-download) { color: var(--status-success); }
  .menu-item:focus-visible, .menu-item:hover:not(:disabled) {
    background: var(--border-subtle);
    color: #ffffff;
  }

  .menu-item:disabled {
    opacity: 0.35;
    cursor: not-allowed;
  }
</style>
