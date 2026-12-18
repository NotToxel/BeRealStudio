<script lang="ts">
  import NavigationState from '$components/NavigationState.svelte';
  import { onMount } from 'svelte';
  import { listSystemFonts, pickFile } from '$lib/tauri';
  import { BUILTIN_FONT_OPTIONS } from '$lib/fonts';
  import type { FontInfo } from '$lib/types';
  import FolderOpen from 'lucide-svelte/icons/folder-open';
  import X from 'lucide-svelte/icons/circle-x';
  import ChevronDown from 'lucide-svelte/icons/chevron-down';
  import Check from 'lucide-svelte/icons/check';
  import Search from 'lucide-svelte/icons/search';
  import Type from 'lucide-svelte/icons/type';

  export let selectedPath: string = 'inter';
  export let label: string = 'Font family';

  let customFonts: FontInfo[] = [];
  let isOpen = false;
  let searchQuery = '';
  let pickerRef: HTMLElement;
  let trigger: HTMLButtonElement;
  let limit = 40;
  $: query = searchQuery.trim().toLowerCase();
  $: if (!isOpen) { searchQuery = ''; limit = 40; }

  function closeMenu() {
    isOpen = false;
    trigger?.focus({ preventScroll: true });
  }

  function placeMenu(panel: HTMLElement) {
    function position(event?: Event) {
      if (event?.target instanceof Node && panel.contains(event.target)) return;
      const rect = pickerRef.getBoundingClientRect();
      let top = 8, bottom = innerHeight - 8;
      for (let parent = pickerRef.parentElement; parent; parent = parent.parentElement) {
        if (!/(auto|scroll|hidden|clip)/.test(getComputedStyle(parent).overflowY)) continue;
        const bounds = parent.getBoundingClientRect();
        top = Math.max(top, bounds.top);
        bottom = Math.min(bottom, bounds.bottom);
      }
      if (rect.bottom <= top || rect.top >= bottom) { isOpen = false; return; }
      const above = rect.top - top - 6;
      const below = bottom - rect.bottom - 6;
      const flip = below < 280 && above > below;
      const width = Math.min(innerWidth - 16, rect.width);
      panel.style.width = width + 'px';
      panel.style.left = Math.max(8, Math.min(rect.left, innerWidth - width - 8)) + 'px';
      panel.style.top = flip ? 'auto' : rect.bottom + 6 + 'px';
      panel.style.bottom = flip ? innerHeight - rect.top + 6 + 'px' : 'auto';
      panel.style.maxHeight = Math.min(280, Math.max(0, flip ? above : below)) + 'px';
    }
    panel.showPopover();
    position();
    if (document.documentElement.dataset.focusModality === 'keyboard') panel.querySelector('input')?.focus({ preventScroll: true });
    window.addEventListener('scroll', position, true);
    window.addEventListener('resize', position);
    return { destroy() {
      window.removeEventListener('scroll', position, true);
      window.removeEventListener('resize', position);
      // Navigation can dismiss the popover in the capture phase before local key handlers.
      queueMicrotask(() => {
        if (document.activeElement === document.body && trigger?.isConnected) {
          trigger.focus({ preventScroll: true });
        }
      });
    }};
  }

  $: currentBuiltin = BUILTIN_FONT_OPTIONS.find(font => font.id === selectedPath);
  $: currentSystem = customFonts.find(font => font.path === selectedPath);
  $: isCustomFile = !currentBuiltin && !currentSystem && /[\\/]/.test(selectedPath);
  $: customFileName = isCustomFile ? selectedPath.split(/[/\\]/).pop() || selectedPath : '';

  $: filteredBuiltins = BUILTIN_FONT_OPTIONS.filter((f) =>
    f.name.toLowerCase().includes(query) ||
    f.category.toLowerCase().includes(query)
  );

  $: filteredSystemFonts = customFonts.filter((f) =>
    f.family.toLowerCase().includes(query)
  );

  async function handleBrowseCustomFont() {
    try {
      const file = await pickFile('Select Custom Font File', ['ttf', 'otf']);
      if (file) {
        selectedPath = file;
        isOpen = false;
      }
    } catch (e) {
      console.warn('Failed to pick custom font', e);
    }
  }

  function handleResetCustom() {
    selectedPath = 'inter';
  }

  function selectFont(idOrPath: string) {
    selectedPath = idOrPath;
    closeMenu();
  }

  function handleOutsideClick(e: MouseEvent) {
    if (isOpen && pickerRef && !pickerRef.contains(e.target as Node)) {
      isOpen = false;
    }
  }

  onMount(async () => {
    try {
      const all = await listSystemFonts();
      customFonts = all.filter((f) => !BUILTIN_FONT_OPTIONS.some((b) => b.id === f.path));
    } catch {
      // ignore
    }
    if (!selectedPath) {
      selectedPath = 'inter';
    }
  });
</script>

<NavigationState record={false} name="font:{label}" bind:value={isOpen} initial={false} layer={true} />

<svelte:window on:click={handleOutsideClick} />

<div class="font-picker-wrapper" bind:this={pickerRef}>
  <div class="header">
    <label class="label" for="font-trigger">{label}</label>
  </div>

  <div class="controls-row">
    {#if isCustomFile}
      <div class="custom-pill">
        <div class="custom-title-row">
          <Type size={14} class="text-amber-400" />
          <span class="font-name tabular-nums">{customFileName}</span>
        </div>
        <button type="button" class="btn-clear" title="Remove custom font" on:click={handleResetCustom}>
          <X size={13} />
        </button>
      </div>
    {:else}
      <!-- Custom Trigger Box -->
      <button
        id="font-trigger"
        bind:this={trigger}
        aria-haspopup="dialog"
        aria-expanded={isOpen}
        type="button"
        class="custom-font-trigger"
        class:is-open={isOpen}
        on:click|stopPropagation={() => (isOpen = !isOpen)}
      >
        <div class="trigger-left">
          <span class="font-preview-tag">
            {currentBuiltin ? currentBuiltin.name : currentSystem ? currentSystem.family : 'Select font'}
          </span>
          {#if currentBuiltin}
            <span class="category-badge">{currentBuiltin.category}</span>
          {/if}
        </div>
        <ChevronDown size={14} class="text-muted transition-transform {isOpen ? 'rotate-180' : ''}" />
      </button>
    {/if}

    <button
      type="button"
      class="btn btn-secondary btn-browse-font"
      title="Load a custom TTF or OTF font"
      on:click={handleBrowseCustomFont}
    >
      <FolderOpen size={14} class="text-amber-400" />
      <span>Load file…</span>
    </button>
  </div>

  <!-- Custom Popover Dropdown Menu -->
  {#if isOpen}
    <div
      class="custom-font-menu"
      popover="manual"
      use:placeMenu
      role="dialog"
      aria-label="Choose a font"
      tabindex="-1"
      on:click|stopPropagation
      on:keydown={(e) => { if (e.key === 'Escape') { e.stopPropagation(); closeMenu(); } }}
    >
      <div class="menu-search-box">
        <Search size={13} class="text-muted" />
        <input
          type="search"
          class="menu-search-input"
          placeholder="Search fonts…"
          aria-label="Search fonts"
          on:input={() => limit = 40}
          bind:value={searchQuery}
        />
        {#if searchQuery}
          <button type="button" aria-label="Clear font search" class="clear-search-btn" on:click={() => (searchQuery = '')}>
            <X size={11} />
          </button>
        {/if}
      </div>

      <div class="menu-scroll-area">
        {#if !filteredBuiltins.length && !filteredSystemFonts.length}
          <p role="status">No matching fonts</p>
        {/if}
        {#if filteredBuiltins.length}
          <div class="font-group">
            <span class="group-title">Built-in fonts</span>
            <div class="font-options-list">
              {#each filteredBuiltins as font}
                <button
                  type="button"
                  class="font-option-item"
                  class:active={selectedPath === font.id}
                  on:click={() => selectFont(font.id)}
                >
                  <div class="font-item-left">
                    <span class="font-item-name">{font.name}</span>
                  </div>

                  <div class="font-item-right">
                    <span class="badge badge-subtle">{font.category}</span>
                    {#if selectedPath === font.id}
                      <Check size={13} class="text-amber-400" />
                    {/if}
                  </div>
                </button>
              {/each}
            </div>
          </div>
        {/if}
        {#if filteredSystemFonts.length > 0}
          <div class="font-group">
            <span class="group-title">System fonts ({filteredSystemFonts.length})</span>
            <div class="font-options-list">
              {#each filteredSystemFonts.slice(0, limit) as font}
                <button
                  type="button"
                  class="font-option-item"
                  class:active={selectedPath === font.path}
                  on:click={() => selectFont(font.path)}
                >
                  <div class="font-item-left">
                    <span class="font-item-name">{font.family}</span>
                  </div>
                  {#if selectedPath === font.path}
                    <Check size={13} class="text-amber-400" />
                  {/if}
                </button>
              {/each}
              {#if filteredSystemFonts.length > limit}
                <button type="button" class="btn btn-secondary btn-sm" on:click={() => limit += 40}>Show more fonts</button>
              {/if}
            </div>
          </div>
        {/if}
      </div>
    </div>
  {/if}
</div>

<style>
  .font-picker-wrapper {
    display: flex;
    flex-direction: column;
    gap: 5px;
    width: 100%;
    position: relative;
  }

  .header {
    display: flex;
    align-items: center;
  }

  .label {
    font-size: var(--type-control);
    font-weight: 500;
    color: var(--text-main);
  }

  .controls-row {
    display: flex;
    gap: 8px;
    align-items: center;
    width: 100%;
  }

  .custom-font-trigger {
    min-width: 0;
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: space-between;
    background: #0e0e13;
    border: 1px solid var(--border-medium);
    border-radius: var(--radius-md);
    padding: 5px 10px;
    cursor: pointer;
    min-height: 32px;
    transition: all var(--transition-fast);
  }

  .custom-font-trigger:hover {
    border-color: rgba(255, 255, 255, 0.25);
    background: #14141c;
  }

  .custom-font-trigger.is-open {
    border-color: #8b5cf6;
    box-shadow: 0 0 10px rgba(139, 92, 246, 0.2);
  }

  .trigger-left {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }

  .font-preview-tag {
    font-size: var(--type-control);
    font-weight: 600;
    color: var(--text-main);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .category-badge {
    font-size: var(--type-caption);
    font-weight: 600;
    padding: 1px 5px;
    border-radius: 4px;
    background: #1e1e28;
    color: var(--text-secondary);
    border: 1px solid var(--border-subtle);
  }

  .btn-browse-font {
    white-space: nowrap;
    padding: 5px 10px;
    font-size: var(--type-support);
    min-height: 32px;
    flex-shrink: 0;
  }

  .custom-pill {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: space-between;
    background: #14141a;
    border: 1px solid rgba(245, 158, 11, 0.4);
    border-radius: var(--radius-md);
    padding: 5px 10px;
    min-height: 32px;
  }

  .custom-title-row {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }

  .font-name {
    font-size: var(--type-support);
    color: var(--text-main);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .btn-clear {
    background: transparent;
    border: none;
    color: var(--text-muted);
    cursor: pointer;
    display: flex;
    align-items: center;
    padding: 2px;
    border-radius: var(--radius-sm);
  }

  .btn-clear:hover {
    color: var(--status-error);
  }

  .custom-font-menu {
    position: fixed;
    inset: auto;
    margin: 0;
    background: #121218;
    border: 1px solid var(--border-medium);
    border-radius: var(--radius-md);
    box-shadow: 0 12px 32px rgba(0, 0, 0, 0.75);
    display: flex;
    flex-direction: column;
    max-height: 280px;
    overflow: hidden;
  }

  .menu-search-box {
    flex-shrink: 0;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 7px 10px;
    border-bottom: 1px solid var(--border-subtle);
    background: #0d0d12;
  }

  .menu-search-input {
    flex: 1;
    background: transparent;
    border: none;
    outline: none;
    font-size: var(--type-support);
    color: var(--text-main);
  }

  .clear-search-btn {
    background: transparent;
    border: none;
    color: var(--text-muted);
    cursor: pointer;
  }

  .menu-scroll-area p {
    padding: 14px;
    text-align: center;
    color: var(--text-secondary);
    font-size: var(--type-support);
  }

  .menu-scroll-area {
    overscroll-behavior: contain;
    scrollbar-gutter: stable;
    overflow-y: auto;
    padding: 5px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .font-group {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .group-title {
    font-size: var(--type-caption);
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--text-muted);
    padding: 3px 6px;
  }

  .font-options-list {
    display: flex;
    flex-direction: column;
    gap: 1px;
  }

  .font-option-item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 5px 8px;
    background: transparent;
    border: 1px solid transparent;
    border-radius: var(--radius-sm);
    cursor: pointer;
    text-align: left;
    transition: all var(--transition-fast);
  }

  .font-option-item:hover {
    background: #1c1c26;
  }

  .font-option-item.active {
    background: rgba(139, 92, 246, 0.15);
    border-color: rgba(139, 92, 246, 0.35);
  }

  .font-item-left {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .font-item-name {
    overflow-wrap: anywhere;
    font-size: var(--type-control);
    font-weight: 600;
    color: var(--text-main);
  }

  .font-option-item.active .font-item-name {
    color: #c084fc;
  }

  .font-item-right {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-shrink: 0;
  }

  .badge-subtle {
    background: #181822;
    color: var(--text-secondary);
    font-size: var(--type-caption);
    padding: 1px 5px;
    border-radius: 4px;
  }
</style>
