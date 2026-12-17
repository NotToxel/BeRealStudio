<script lang="ts">
  import NavigationState from '$components/NavigationState.svelte';
  import { onMount, tick } from 'svelte';
  import { listCommonTimezones } from '$lib/tauri';
  import type { TimezoneOption } from '$lib/types';
  import Globe from 'lucide-svelte/icons/globe';
  import ChevronDown from 'lucide-svelte/icons/chevron-down';
  import Check from 'lucide-svelte/icons/check';
  import Search from 'lucide-svelte/icons/search';
  import X from 'lucide-svelte/icons/circle-x';
  import Sparkles from 'lucide-svelte/icons/sparkles';

  export let value: string = 'Europe/London';
  export let timezones: TimezoneOption[] = [];
  export let label: string = 'Default Capture Timezone (Missing GPS)';
  export let description: string = 'Applied automatically to memories lacking location coordinates to calculate authentic local capture time and Daylight Saving Time (e.g. BST vs GMT, EDT vs EST).';
  export let variant: 'card' | 'inline' | 'compact' | 'embedded' = 'card';
  export let onChange: ((tz: string) => void) | undefined = undefined;

  export let anchor: HTMLButtonElement | undefined = undefined;
  export let dismiss: (() => void) | undefined = undefined;
  let isOpen = false;

  function floatMenu(panel: HTMLDivElement) {
    if (!anchor) return;
    const trigger = anchor;
    const list = trigger.closest('.saved-list');
    function position() {
      const rect = trigger.getBoundingClientRect();
      const bounds = list?.getBoundingClientRect();
      if (bounds && (rect.bottom < bounds.top || rect.top > bounds.bottom)) {
        dismiss?.();
        return;
      }
      const below = window.innerHeight - rect.bottom - 16;
      const above = rect.top - 16;
      const flip = below < 280 && above > below;
      panel.style.maxHeight = Math.max(0, flip ? above : below) + 'px';
      panel.style.left = Math.max(10, Math.min(rect.left, window.innerWidth - panel.offsetWidth - 10)) + 'px';
      panel.style.top = flip ? 'auto' : rect.bottom + 6 + 'px';
      panel.style.bottom = flip ? window.innerHeight - rect.top + 6 + 'px' : 'auto';
    }
    panel.showPopover();
    position();
    panel.querySelector('input')?.focus({ preventScroll:true });
    list?.addEventListener('scroll', position);
    window.addEventListener('resize', position);
    return { destroy() {
      list?.removeEventListener('scroll', position);
      window.removeEventListener('resize', position);
    }};
  }
  let searchQuery = '';
  let containerRef: HTMLElement | null = null;
  let searchInputEl: HTMLInputElement | null = null;
  let inlinePopover: HTMLDivElement;

  $: selectedTz = timezones.find((t) => t.value === value) || (timezones.length > 0 ? timezones[0] : null);

  let activeRegionFilter: string = 'all';

  const regionTabs = [
    { id: 'all', label: 'All' },
    { id: 'Europe', label: 'Europe' },
    { id: 'America', label: 'Americas' },
    { id: 'Asia', label: 'Asia' },
    { id: 'Australia', label: 'Oceania' },
    { id: 'Africa', label: 'Africa' },
  ];

  $: filteredTimezones = timezones.filter((tz) => {
    if (activeRegionFilter !== 'all') {
      if (activeRegionFilter === 'Australia') {
        if (!tz.value.startsWith('Australia/') && !tz.value.startsWith('Pacific/')) return false;
      } else if (!tz.value.startsWith(activeRegionFilter + '/')) {
        return false;
      }
    }
    if (!searchQuery.trim()) return true;
    const q = searchQuery.toLowerCase().trim();
    return tz.label.toLowerCase().includes(q) || tz.value.toLowerCase().includes(q);
  });

  const popularHubs = [
    { label: 'London', query: 'Europe/London' },
    { label: 'New York', query: 'America/New_York' },
    { label: 'Los Angeles', query: 'America/Los_Angeles' },
    { label: 'Chicago', query: 'America/Chicago' },
    { label: 'Toronto', query: 'America/Toronto' },
    { label: 'Paris', query: 'Europe/Paris' },
    { label: 'Berlin', query: 'Europe/Berlin' },
    { label: 'Madrid', query: 'Europe/Madrid' },
    { label: 'Dubai', query: 'Asia/Dubai' },
    { label: 'Tokyo', query: 'Asia/Tokyo' },
    { label: 'Singapore', query: 'Asia/Singapore' },
    { label: 'Sydney', query: 'Australia/Sydney' },
    { label: 'Auckland', query: 'Pacific/Auckland' },
    { label: 'Cairo', query: 'Africa/Cairo' },
    { label: 'São Paulo', query: 'America/Sao_Paulo' },
    { label: 'UTC', query: 'UTC' },
  ];

  onMount(async () => {
    if (!timezones || timezones.length === 0) {
      try {
        timezones = await listCommonTimezones();
      } catch (e) {
        console.error('Failed to load timezones:', e);
      }
    }
    if (!value && timezones.length > 0) {
      const london = timezones.find((t) => t.value === 'Europe/London');
      value = london ? london.value : timezones[0].value;
      if (onChange) onChange(value);
    }
  });

  async function toggleDropdown() {
    isOpen = !isOpen;
    if (isOpen) {
      searchQuery = '';
      await tick();
      if (variant === 'embedded') {
        inlinePopover?.scrollIntoView({ block: 'nearest' });
        searchInputEl?.focus({ preventScroll: true });
      } else {
        searchInputEl?.focus();
      }
    }
  }

  function handleSelect(tzVal: string) {
    value = tzVal;
    isOpen = false;
    searchQuery = '';
    activeRegionFilter = 'all';
    if (onChange) onChange(tzVal);
  }

  function handleOutsideClick(e: MouseEvent) {
    if (anchor && !anchor.contains(e.target as Node) && !containerRef?.contains(e.target as Node)) dismiss?.();
    if (isOpen && containerRef && !containerRef.contains(e.target as Node)) {
      isOpen = false;
      searchQuery = '';
      activeRegionFilter = 'all';
    }
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape' && isOpen) {
      isOpen = false;
      searchQuery = '';
      activeRegionFilter = 'all';
    }
  }
</script>

{#if !anchor}<NavigationState record={false} name="timezone:{label}" bind:value={isOpen} initial={false} layer={true} />{/if}

<svelte:window on:click={handleOutsideClick} on:keydown={handleKeydown} />

{#if variant === 'card'}
  <div class="tz-card-wrapper card" class:is-open={isOpen} bind:this={containerRef}>
    <div class="tz-card-left">
      <div class="tz-card-icon">
        <Globe size={18} class="text-amber-400" />
      </div>

      <div class="tz-card-info">
        <div class="tz-title-row">
          <span class="tz-title font-bold text-white text-sm">{label}</span>
          <span class="badge badge-yellow tabular-nums text-xs">DST-aware</span>
          <span class="badge badge-sky tabular-nums text-xs">EXIF OffsetTime</span>
        </div>

        {#if description}
          <span class="text-xs text-secondary tz-desc">{description}</span>
        {/if}

        <div class="tz-meta-row tabular-nums text-xs">
          <span class="text-muted">Active:</span>
          <span class="active-tz-pill">{selectedTz?.value || value || 'Europe/London'}</span>
          <span class="active-tz-label text-secondary">&bull; {selectedTz?.label || 'London (GMT/BST)'}</span>
        </div>
      </div>
    </div>

    <div class="tz-card-right">
      <div class="tz-trigger-wrapper">
        <button
          type="button"
          class="tz-trigger-btn"
          class:is-active={isOpen}
          on:click={toggleDropdown}
          aria-haspopup="listbox"
          aria-expanded={isOpen}
          title="Click to change default capture timezone"
        >
          <div class="tz-trigger-content">
            <Globe size={14} class="text-amber-400" />
            <span class="tabular-nums text-xs font-bold text-white">{selectedTz?.value || value}</span>
          </div>
          <ChevronDown size={14} class="chevron-icon {isOpen ? 'rotate-180' : ''}" />
        </button>

        {#if isOpen}
          <div class="tz-popover" role="listbox">
            <!-- Search header -->
            <div class="tz-popover-search">
              <Search size={14} class="search-icon" />
              <input
                bind:this={searchInputEl}
                type="text"
                class="tz-search-field tabular-nums"
                placeholder="Search city, region or UTC..."
                bind:value={searchQuery}
              />
              {#if searchQuery}
                <button type="button" class="btn-clear-search" on:click={() => (searchQuery = '')} aria-label="Clear search">
                  <X size={12} />
                </button>
              {/if}
            </div>

            <!-- Region Filter Tabs -->
            <div class="tz-region-tabs">
              {#each regionTabs as tab}
                <button
                  type="button"
                  class="region-tab-btn"
                  class:is-active={activeRegionFilter === tab.id}
                  on:click={() => (activeRegionFilter = tab.id)}
                >
                  {tab.label}
                </button>
              {/each}
              <span class="tz-count-pill">{filteredTimezones.length}</span>
            </div>

            <!-- Quick Hub Pills -->
            <div class="tz-quick-hubs">
              {#each popularHubs as hub}
                <button
                  type="button"
                  class="hub-chip"
                  class:is-active={value === hub.query}
                  on:click={() => handleSelect(hub.query)}
                >
                  {hub.label}
                </button>
              {/each}
            </div>

            <!-- Timezone List -->
            <div class="tz-options-list custom-thick-scrollbar">
              {#each filteredTimezones as tz (tz.value)}
                {@const isSelected = value === tz.value}
                <button
                  type="button"
                  class="tz-option-item"
                  class:is-selected={isSelected}
                  on:click={() => handleSelect(tz.value)}
                  role="option"
                  aria-selected={isSelected}
                >
                  <div class="option-left">
                    <div class="check-box" class:checked={isSelected}>
                      {#if isSelected}
                        <Check size={11} strokeWidth={3} />
                      {/if}
                    </div>
                    <div class="option-meta">
                      <span class="option-id tabular-nums text-xs">{tz.value}</span>
                      <span class="option-label text-secondary">{tz.label}</span>
                    </div>
                  </div>
                  {#if isSelected}
                    <span class="current-badge">Selected</span>
                  {/if}
                </button>
              {/each}

              {#if filteredTimezones.length === 0}
                <div class="tz-empty-msg">
                  <span>No timezones match "{searchQuery}"</span>
                </div>
              {/if}
            </div>

            <!-- Footer -->
            <div class="tz-popover-footer">
              <span class="footer-hint text-muted">
                <Sparkles size={11} class="text-amber-400" />
                <span>DST offset is computed automatically per memory date</span>
              </span>
              <button type="button" class="btn-close-popover" on:click={() => (isOpen = false)}>
                Close
              </button>
            </div>
          </div>
        {/if}
      </div>
    </div>
  </div>
{:else}
  <!-- Inline / Compact Variant -->
  <div class="tz-inline-wrapper" class:is-compact={variant === 'compact'} class:is-embedded={variant === 'embedded'} class:is-open={isOpen} bind:this={containerRef}>
    {#if !anchor}
    <button
      type="button"
      class="tz-trigger-btn inline-btn"
      class:is-active={isOpen}
      on:click={toggleDropdown}
      aria-haspopup="listbox"
      aria-expanded={isOpen}
      aria-label={variant === 'embedded' ? `${label}: ${value}` : undefined}
      title="Click to select timezone"
    >
      <div class="tz-trigger-content">
        <Globe size={13} class="text-amber-400" />
        <span class="tabular-nums text-xs text-white">{selectedTz?.value || value}</span>
      </div>
      <ChevronDown size={13} class="chevron-icon {isOpen ? 'rotate-180' : ''}" />
    </button>

    {/if}
    {#if isOpen || anchor}
      <div class="tz-popover inline-popover" role="listbox" aria-label={label} bind:this={inlinePopover}
        popover={anchor ? 'manual' : undefined} use:floatMenu>
        <!-- Search header -->
        <div class="tz-popover-search">
          <Search size={14} class="search-icon" />
          <input
            bind:this={searchInputEl}
            type="text"
            class="tz-search-field tabular-nums"
            placeholder="Search city or timezone..."
            bind:value={searchQuery}
          />
          {#if searchQuery}
            <button type="button" class="btn-clear-search" on:click={() => (searchQuery = '')} aria-label="Clear search">
              <X size={12} />
            </button>
          {/if}
        </div>

        <!-- Region Filter Tabs -->
        <div class="tz-region-tabs">
          {#each regionTabs as tab}
            <button
              type="button"
              class="region-tab-btn"
              class:is-active={activeRegionFilter === tab.id}
              on:click={() => (activeRegionFilter = tab.id)}
            >
              {tab.label}
            </button>
          {/each}
          <span class="tz-count-pill">{filteredTimezones.length}</span>
        </div>

        <!-- Quick Hub Pills -->
        <div class="tz-quick-hubs">
          {#each popularHubs as hub}
            <button
              type="button"
              class="hub-chip"
              class:is-active={value === hub.query}
              on:click={() => handleSelect(hub.query)}
            >
              {hub.label}
            </button>
          {/each}
        </div>

        <!-- Timezone List -->
        <div class="tz-options-list custom-thick-scrollbar">
          {#each filteredTimezones as tz (tz.value)}
            {@const isSelected = value === tz.value}
            <button
              type="button"
              class="tz-option-item"
              class:is-selected={isSelected}
              on:click={() => handleSelect(tz.value)}
              role="option"
              aria-selected={isSelected}
            >
              <div class="option-left">
                <div class="check-box" class:checked={isSelected}>
                  {#if isSelected}
                    <Check size={11} strokeWidth={3} />
                  {/if}
                </div>
                <div class="option-meta">
                  <span class="option-id tabular-nums text-xs">{tz.value}</span>
                  <span class="option-label text-secondary">{tz.label}</span>
                </div>
              </div>
            </button>
          {/each}

          {#if filteredTimezones.length === 0}
            <div class="tz-empty-msg">
              <span>No timezones match "{searchQuery}"</span>
            </div>
          {/if}
        </div>
      </div>
    {/if}
  </div>
{/if}

<style>
  .tz-card-wrapper {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 14px 18px;
    background: #0f0f15;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-md);
    transition: all 0.2s ease;
  }

  .tz-card-wrapper:hover,
  .tz-card-wrapper.is-open {
    background: #14141d;
    border-color: rgba(245, 158, 11, 0.4);
    box-shadow: 0 4px 20px rgba(0, 0, 0, 0.4);
  }

  .tz-card-left {
    display: flex;
    align-items: flex-start;
    gap: 14px;
    min-width: 0;
    flex: 1;
  }

  .tz-card-icon {
    width: 36px;
    height: 36px;
    border-radius: 50%;
    background: rgba(245, 158, 11, 0.12);
    border: 1px solid rgba(245, 158, 11, 0.25);
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    margin-top: 2px;
  }

  .tz-card-info {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }

  .tz-title-row {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .tz-title {
    font-size: var(--type-control);
    letter-spacing: -0.01em;
  }

  .tz-desc {
    line-height: 1.4;
    color: var(--text-secondary);
  }

  .tz-meta-row {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 2px;
    flex-wrap: wrap;
  }

  .active-tz-pill {
    padding: 1px 6px;
    border-radius: var(--radius-sm);
    background: rgba(245, 158, 11, 0.15);
    color: #fbbf24;
    font-weight: 700;
    border: 1px solid rgba(245, 158, 11, 0.3);
  }

  .active-tz-label {
    font-size: var(--type-caption);
  }

  .tz-card-right {
    flex-shrink: 0;
  }

  /* Trigger Button */
  .tz-trigger-wrapper,
  .tz-inline-wrapper {
    position: relative;
  }

  .tz-trigger-btn {
    display: inline-flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 7px 14px;
    background: #181824;
    border: 1px solid var(--border-medium);
    border-radius: var(--radius-sm);
    color: #ffffff;
    cursor: pointer;
    transition: all 0.18s cubic-bezier(0.16, 1, 0.3, 1);
    min-width: 220px;
  }

  .tz-trigger-btn:hover,
  .tz-trigger-btn.is-active {
    background: #202030;
    border-color: rgba(245, 158, 11, 0.5);
    box-shadow: 0 4px 14px rgba(245, 158, 11, 0.15);
  }

  .tz-trigger-btn.inline-btn {
    min-width: 190px;
    padding: 5px 10px;
    background: #12121a;
  }

  .tz-trigger-content {
    display: flex;
    align-items: center;
    gap: 8px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  :global(.chevron-icon) {
    color: var(--text-muted);
    transition: transform 0.2s ease;
    flex-shrink: 0;
  }

  :global(.rotate-180) {
    transform: rotate(180deg);
  }

  /* Popover */
  .tz-popover {
    position: absolute;
    top: calc(100% + 8px);
    right: 0;
    width: 380px;
    max-width: 90vw;
    background: #111118;
    border: 1px solid var(--border-medium);
    border-radius: var(--radius-md);
    box-shadow: 0 16px 40px rgba(0, 0, 0, 0.9), 0 0 0 1px rgba(255, 255, 255, 0.08);
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    z-index: 200;
    animation: popoverFadeIn 0.16s cubic-bezier(0.16, 1, 0.3, 1);
  }

  .tz-popover.inline-popover {
    left: 0;
    right: auto;
  }

  .is-embedded { min-width: 0; }
  .is-embedded .inline-btn { width: 100%; min-width: 0; }
  .is-embedded .inline-popover {
    position: static;
    box-sizing: border-box;
    width: 100%;
    max-width: none;
    margin-top: 6px;
    padding: 8px;
    gap: 6px;
    box-shadow: none;
    animation: none;
  }
  .is-embedded:has(.inline-popover[popover]) { display:contents; }
  .is-embedded .inline-popover[popover] {
    position:fixed; margin:0; width:min(420px,calc(100vw - 20px)); color:var(--text-main);
    box-shadow:0 12px 38px #0009; overflow:auto; overscroll-behavior:contain;
  }
  .inline-popover[popover] .tz-options-list { min-height:60px; overscroll-behavior:contain; }
  .is-embedded .tz-region-tabs { flex-wrap: wrap; }
  .is-embedded .tz-quick-hubs { display: none; }
  .is-embedded .tz-options-list { max-height: min(160px, 28vh); }
  .is-embedded .tz-option-item { min-width: 0; padding: 4px 6px; }
  .is-embedded .option-meta { min-width: 0; overflow-wrap: anywhere; }

  @keyframes popoverFadeIn {
    from {
      opacity: 0;
      transform: translateY(-6px) scale(0.97);
    }
    to {
      opacity: 1;
      transform: translateY(0) scale(1);
    }
  }

  .tz-popover-search {
    position: relative;
    display: flex;
    align-items: center;
  }

  .tz-popover-search > :global(.search-icon) {
    position: absolute;
    left: 10px;
    color: var(--text-muted);
    pointer-events: none;
  }

  .tz-search-field {
    width: 100%;
    padding: 7px 30px 7px 32px;
    background: #09090e;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    color: #ffffff;
    font-size: var(--type-support);
    outline: none;
    transition: border-color 0.15s ease, box-shadow 0.15s ease;
  }

  .tz-search-field:focus {
    border-color: #fbbf24;
    box-shadow: 0 0 0 2px rgba(245, 158, 11, 0.2);
  }

  .btn-clear-search {
    position: absolute;
    right: 8px;
    background: transparent;
    border: none;
    color: var(--text-muted);
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .btn-clear-search:hover {
    color: #ffffff;
  }

  .tz-region-tabs {
    display: flex;
    align-items: center;
    gap: 3px;
    padding-bottom: 2px;
    overflow-x: auto;
    scrollbar-width: none;
  }

  .tz-region-tabs::-webkit-scrollbar {
    display: none;
  }

  .region-tab-btn {
    padding: 2px 7px;
    border-radius: var(--radius-sm, 5px);
    background: transparent;
    border: none;
    color: var(--text-muted, #94a3b8);
    font-size: var(--type-caption);
    font-weight: 600;
    cursor: pointer;
    white-space: nowrap;
    transition: all 0.15s ease;
  }

  .region-tab-btn:hover {
    color: #ffffff;
    background: #181824;
  }

  .region-tab-btn.is-active {
    color: #fbbf24;
    background: rgba(245, 158, 11, 0.15);
    font-weight: 700;
  }

  .tz-count-pill {
    margin-left: auto;
    font-size: var(--type-caption);
    font-variant-numeric: tabular-nums;
    color: var(--text-muted, #94a3b8);
    padding: 1px 5px;
    border-radius: var(--radius-full, 9999px);
    background: #151520;
    flex-shrink: 0;
  }

  .tz-quick-hubs {
    display: flex;
    align-items: center;
    gap: 4px;
    overflow-x: auto;
    padding-bottom: 2px;
    scrollbar-width: none;
  }

  .tz-quick-hubs::-webkit-scrollbar {
    display: none;
  }

  .hub-chip {
    padding: 2px 7px;
    border-radius: var(--radius-full);
    background: #181822;
    border: 1px solid var(--border-subtle);
    color: var(--text-muted);
    font-size: var(--type-caption);
    font-weight: 600;
    cursor: pointer;
    white-space: nowrap;
    transition: all 0.12s ease;
  }

  .hub-chip:hover {
    background: #242436;
    color: #ffffff;
    border-color: var(--border-medium);
  }

  .hub-chip.is-active {
    background: rgba(245, 158, 11, 0.15);
    color: #fbbf24;
    border-color: rgba(245, 158, 11, 0.4);
  }

  .tz-options-list {
    max-height: 220px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 3px;
    padding-right: 4px;
  }

  .tz-option-item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 6px 8px;
    border-radius: var(--radius-sm);
    background: transparent;
    border: 1px solid transparent;
    cursor: pointer;
    text-align: left;
    transition: all 0.12s ease;
  }

  .tz-option-item:hover {
    background: #1a1a28;
    border-color: rgba(255, 255, 255, 0.08);
  }

  .tz-option-item.is-selected {
    background: rgba(245, 158, 11, 0.12);
    border-color: rgba(245, 158, 11, 0.35);
  }

  .option-left {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }

  .check-box {
    width: 14px;
    height: 14px;
    border-radius: 3px;
    border: 1px solid var(--text-muted);
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    transition: all 0.12s ease;
  }

  .check-box.checked {
    background: #fbbf24;
    border-color: #fbbf24;
    color: #09090b;
  }

  .option-meta {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .option-id {
    color: #ffffff;
    font-weight: 600;
  }

  .option-label {
    font-size: var(--type-caption);
    line-height: 1.2;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .current-badge {
    font-size: var(--type-caption);
    font-weight: 700;
    color: #fbbf24;
    background: rgba(245, 158, 11, 0.15);
    padding: 1px 5px;
    border-radius: var(--radius-full);
    flex-shrink: 0;
  }

  .tz-empty-msg {
    text-align: center;
    padding: 18px 10px;
    font-size: var(--type-caption);
    color: var(--text-muted);
  }

  .tz-popover-footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-top: 6px;
    border-top: 1px solid rgba(255, 255, 255, 0.06);
  }

  .footer-hint {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: var(--type-caption);
  }

  .btn-close-popover {
    font-size: var(--type-caption);
    font-weight: 600;
    color: var(--text-muted);
    background: transparent;
    border: none;
    cursor: pointer;
    padding: 2px 6px;
    border-radius: var(--radius-sm);
  }

  .btn-close-popover:hover {
    color: #ffffff;
    background: #181822;
  }

  @media (max-width: 680px) {
    .tz-card-wrapper {
      flex-direction: column;
      align-items: stretch;
    }
    .tz-trigger-btn {
      width: 100%;
    }
    .tz-popover {
      width: 100%;
      right: 0;
      left: 0;
    }
  }
</style>
