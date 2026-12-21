<script lang="ts">
  import { getSystemTimezone, withSystemTimezone } from '$lib/timezones';
  import NavigationState from '$components/NavigationState.svelte';
  import { onMount } from 'svelte';
  import { listCommonTimezones } from '$lib/tauri';
  import type { TimezoneOption } from '$lib/types';
  import Globe from 'lucide-svelte/icons/globe';
  import ChevronDown from 'lucide-svelte/icons/chevron-down';
  import Check from 'lucide-svelte/icons/check';
  import Search from 'lucide-svelte/icons/search';
  import X from 'lucide-svelte/icons/circle-x';
  import { pickerPopover } from '$lib/pickerPopover';

  export let value: string = getSystemTimezone();
  export let timezones: TimezoneOption[] = [];
  export let label: string = 'Default Capture Timezone (Missing GPS)';
  export let description: string = 'For memories without GPS, Studio uses this time zone and adjusts for daylight saving on the capture date.';
  export let variant: 'card' | 'inline' | 'compact' | 'embedded' = 'card';
  export let onChange: ((tz: string) => void) | undefined = undefined;

  export let anchor: HTMLButtonElement | undefined = undefined;
  export let dismiss: (() => void) | undefined = undefined;
  let isOpen = false;

  let trigger: HTMLButtonElement;
  let searchQuery = '';
  let containerRef: HTMLElement;
  let results: HTMLDivElement;
  let activeRegionFilter: string = 'all';

  const regionTabs = [
    { id: 'all', label: 'All' },
    { id: 'Europe', label: 'Europe' },
    { id: 'America', label: 'Americas' },
    { id: 'Asia', label: 'Asia' },
    { id: 'Australia', label: 'Oceania' },
    { id: 'Africa', label: 'Africa' },
  ];

  $: filteredTimezones = options.filter((tz) => {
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

  $: if (results && filteredTimezones) results.scrollTop = 0;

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

  // Keep the quick choices searchable when the desktop list is unavailable.
  $: options = timezones.length ? withSystemTimezone(timezones) : popularHubs.map(hub => ({ value: hub.query, label: hub.label }));
  $: selectedTz = options.find(tz => tz.value === value);

  onMount(async () => {
    if (!timezones || timezones.length === 0) {
      try {
        timezones = (await listCommonTimezones()) ?? [];
      } catch (e) {
        console.error('Failed to load timezones:', e);
      }
    }
    if (!value && timezones.length > 0) {
      value = getSystemTimezone();
      if (onChange) onChange(value);
    }
  });

  function closeMenu() {
    isOpen = false;
    if (anchor) dismiss?.();
  }

  $: if (!isOpen && !anchor) {
    searchQuery = '';
    activeRegionFilter = 'all';
  }

  function handleSelect(tzVal: string) {
    value = tzVal;
    isOpen = false;
    if (onChange) onChange(tzVal);
  }

  function handleOutsideClick(e: MouseEvent) {
    if (!anchor?.contains(e.target as Node) && !containerRef?.contains(e.target as Node)) closeMenu();
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape' && (isOpen || anchor)) closeMenu();
  }
</script>

{#if !anchor}<NavigationState record={false} name="timezone:{label}" bind:value={isOpen} initial={false} layer={true} />{/if}

<svelte:window on:click={handleOutsideClick} on:keydown={handleKeydown} />

<div class="timezone-picker" class:tz-card-wrapper={variant === 'card'} class:embedded={variant === 'embedded'} class:anchored={anchor} bind:this={containerRef}>
  {#if variant === 'card'}
    <div class="tz-info">
      <strong>{label}</strong>
      {#if description}<p>{description}</p>{/if}
    </div>
  {/if}
  {#if !anchor}
    <button type="button" class="tz-trigger-btn" bind:this={trigger} aria-expanded={isOpen}
      aria-label="{label}: {value}" title={selectedTz?.label || value}
      on:click={() => isOpen = !isOpen}>
      <Globe size={15} />
      <span>{value || 'Choose time zone'}</span>
      <ChevronDown size={14} />
    </button>
  {/if}
  {#if isOpen || anchor}
    <div class="tz-popover" popover="manual"
      use:pickerPopover={{ trigger: anchor || trigger, close: closeMenu, alignEnd: variant === 'card', rowPicker: !!anchor }}>
      <div class="tz-search">
        <Search size={15} />
        <input type="search" class="tz-search-field" aria-label="Search time zones" placeholder="Search city or time zone" bind:value={searchQuery} />
        {#if searchQuery}
          <button type="button" aria-label="Clear search" on:click={() => searchQuery = ''}><X size={14} /></button>
        {/if}
        <span class="tz-count-pill badge badge-neutral">{filteredTimezones.length}</span>
      </div>
      <div class="tz-region-tabs">
        {#each regionTabs as tab}
          <button type="button" aria-pressed={activeRegionFilter === tab.id}
            on:click={() => activeRegionFilter = tab.id}>{tab.label}</button>
        {/each}
      </div>
      <div class="tz-options-list" bind:this={results}>
        {#each filteredTimezones as tz (tz.value)}
          <button type="button" class="tz-option-item" aria-pressed={tz.value === value}
            on:click={() => handleSelect(tz.value)}>
            <span>
              <strong>{tz.value}</strong>
              <small>{tz.label}</small>
            </span>
            {#if tz.value === value}<Check size={16} />{/if}
          </button>
        {:else}
          <p role="status">No matching time zones. Try another city or region.</p>
        {/each}
      </div>
    </div>
  {/if}
</div>

<style>
  .timezone-picker { min-width: 0; }
  .anchored { display: contents; }
  .tz-card-wrapper {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px;
    background: var(--bg-input);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-md);
    padding: 14px 16px;
  }
  .tz-info { flex: 1 1 240px; }
  strong { display: block; color: var(--text-main); font: 600 var(--type-control) var(--font-ui); }
  p { margin: 4px 0 0; color: var(--text-secondary); font-size: var(--type-support); line-height: 1.5; }
  button {
    display: flex;
    align-items: center;
    gap: 8px;
    font: 500 var(--type-support) var(--font-ui);
    color: var(--text-secondary);
    cursor: pointer;
    border-radius: var(--radius-sm);
  }
  button:hover { color: var(--text-main); background: var(--bg-card-hover); }
  button :global(svg) { flex: none; }
  .tz-trigger-btn, .tz-search {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 10px;
    min-height: 36px;
    background: var(--bg-card);
    border: 1px solid var(--border-medium);
    border-radius: var(--radius-sm);
    color: var(--text-secondary);
  }
  .tz-trigger-btn { max-width: 100%; min-width: 0; }
  .tz-card-wrapper .tz-trigger-btn { flex: 1 1 196px; }
  .embedded .tz-trigger-btn { width: 100%; }
  .tz-trigger-btn span {
    flex: 1;
    text-align: left;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--text-main);
  }
  .tz-trigger-btn[aria-expanded=true], .tz-search:focus-within { border-color: var(--accent-yellow); }
  .tz-search-field::-webkit-search-cancel-button { display: none; }
  .tz-popover {
    position: fixed;
    inset: auto;
    margin: 0;
    width: 396px;
    padding: 10px;
    color: var(--text-main);
    background: var(--bg-card);
    border: 1px solid var(--border-medium);
    border-radius: var(--radius-md);
    box-shadow: 0 12px 38px #0009;
    overflow: auto;
    overscroll-behavior: contain;
  }
  .tz-popover:popover-open { display: flex; flex-direction: column; gap: 8px; }
  .tz-search { flex: none; background: var(--bg-input); }
  .tz-search-field { flex: 1; min-width: 0; color: var(--text-main); font: 400 var(--type-support) var(--font-ui); }
  .tz-count-pill { flex: none; font-variant-numeric: tabular-nums; }
  .tz-region-tabs { display: flex; flex-wrap: wrap; gap: 2px; }
  .tz-region-tabs button { flex: auto; justify-content: center; padding: 6px; font-size: var(--type-caption); }
  button[aria-pressed=true] { background: color-mix(in srgb, var(--accent-yellow) 10%, transparent); color: var(--accent-yellow); }
  .tz-options-list {
    min-height: 60px;
    max-height: 240px;
    overflow-y: auto;
    overscroll-behavior: contain;
    scrollbar-gutter: stable;
    padding: 3px;
  }
  .tz-option-item { width: 100%; text-align: left; justify-content: space-between; padding: 8px; overflow-wrap: anywhere; }
  .tz-option-item strong { font-size: var(--type-support); color: var(--text-main); }
  small { display: block; margin-top: 3px; font-size: var(--type-caption); color: var(--text-secondary); }
  .tz-options-list p { padding: 10px; text-align: center; }
</style>
