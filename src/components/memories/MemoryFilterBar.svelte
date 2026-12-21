<script lang="ts">
  import { audiences } from "$lib/morphe";
  import ActivityIcon from "./ActivityIcon.svelte";
  import { fade, slide } from 'svelte/transition';
  import { prefersReducedMotion } from 'svelte/motion';
  import NavigationState from '$components/NavigationState.svelte';
  import {
    explorerFilter,
    explorerData,
    filteredMemories,
    photoSearchMode,
    explorerFilterCounts,
    citiesByCountry,
    resetFilters,
    setLocationFilter,
    setBtsFilter,
    setMediaFilter,
    setCaptionFilter,
  } from '$lib/memoriesStore';
  import { countryLabel, getCountryIsoCode } from '$lib/countryFlags';
  import ArrowDownAZ from 'lucide-svelte/icons/arrow-down-a-z';
  import ArrowDownWideNarrow from 'lucide-svelte/icons/arrow-down-wide-narrow';
  import CountryFlag from '../common/CountryFlag.svelte';
  import Search from 'lucide-svelte/icons/search';
  import ScanSearch from 'lucide-svelte/icons/scan-search';
  import X from 'lucide-svelte/icons/circle-x';
  import MapPin from 'lucide-svelte/icons/map-pin';
  import Film from 'lucide-svelte/icons/film';
  import Clapperboard from 'lucide-svelte/icons/clapperboard';
  import MessageSquare from 'lucide-svelte/icons/message-square';
  import Music from 'lucide-svelte/icons/music';
  import Smile from 'lucide-svelte/icons/smile';
  import CircleMinus from 'lucide-svelte/icons/circle-minus';
  import Filter from 'lucide-svelte/icons/filter';
  import RotateCcw from 'lucide-svelte/icons/rotate-ccw';
  import ChevronDown from 'lucide-svelte/icons/chevron-down';
  import Check from 'lucide-svelte/icons/check';
  import Globe from 'lucide-svelte/icons/globe';
  import Building from 'lucide-svelte/icons/building';
  import { weekdays } from '$lib/memorySearch';
  import Star from 'lucide-svelte/icons/star';
  import Plus from 'lucide-svelte/icons/plus';
  import CalendarDays from 'lucide-svelte/icons/calendar-days';
  import Clock from 'lucide-svelte/icons/clock';
  import Calendar from 'lucide-svelte/icons/calendar';
  import PhotoContentSearch from './PhotoContentSearch.svelte';
  import { isTauri } from '$lib/tauri';

  let showAdvanced = false;
  let filterBar: HTMLElement;
  let searchInput: HTMLInputElement;

  function focusSearch(event: KeyboardEvent) {
    if (event.defaultPrevented || event.isComposing || event.altKey || event.shiftKey ||
        !(event.ctrlKey || event.metaKey) || event.key.toLowerCase() !== 'f') return;
    if (!searchInput?.getClientRects().length || searchInput.closest('[inert]') ||
        document.querySelector('dialog[open], [aria-modal="true"], [role="menu"]')) return;
    event.preventDefault();
    closeDropdowns();
    searchInput.focus({ preventScroll: true });
    searchInput.select();
  }

  function dismissOutside(event: PointerEvent) {
    if (aiPanel && !aiAnchor?.contains(event.target as Node)) aiPanel = false;
    if (showAdvanced && !filterBar.contains(event.target as Node)) {
      closeDropdowns();
      showAdvanced = false;
    }
  }
  let preview = '';
  let acceptedSuggestion = false;
  let aiLabel = 'AI Search';
  let aiReady = false;
  let aiPanel = false;
  let aiSearch: { toggle(): void; submit(): void };
  let aiAnchor: HTMLElement;
  const tabHintKey = 'studio.aiSearch.tabUsed';
  let usedSearch = false;
  try { usedSearch = localStorage.getItem(tabHintKey) === '1'; } catch { /* Storage may be disabled. */ }
  $: if (!usedSearch && $photoSearchMode && aiReady && $explorerFilter.searchQuery.trim()) {
    usedSearch = true;
    try { localStorage.setItem(tabHintKey, '1'); } catch { /* Keep the in-session flag. */ }
  }
  $: placeholder = $explorerData?.demo ? 'Try “sunset in London”, “cat” or “coffee”…'
    : $photoSearchMode ? preview || 'Search scenes, places and dates…'
    : library ? 'Search captions, @people, places or dates…' : 'Search captions, places or dates…';
  import { assets, libraryOwner, matching, socialFilter, type Social, type SocialFilters } from '$lib/morphe';

  type Dropdown = keyof SocialFilters | 'country' | 'city' | 'suburb' | 'year' | 'month' | 'selectedRetakes' | 'selectedHour' | 'selectedWeekday' | 'location' | 'media' | 'bts' | 'caption';
  let activeOpenDropdown: Dropdown | null = null;
  let term = '';
  let byFrequency: Partial<Record<Dropdown, boolean>> = {};
  const alphabet = new Intl.Collator(undefined, { numeric:true, sensitivity:'base' });
  function compare(frequency:boolean | undefined, a:string, b:string, countA:number, countB:number) {
    return (frequency && countB - countA) || alphabet.compare(a,b);
  }
  function sortedPlaces(counts:Map<string,number>, frequency?:boolean) {
    return Array.from(counts.keys()).sort((a,b) => compare(frequency, a, b, counts.get(a)!, counts.get(b)!));
  }
  function sortedOptions(group:Group, counts:Map<string,number>, frequency?:boolean) {
    if (group.key === 'post' || group.key === 'audience') return group.options;
    return [...group.options].sort(([a,left],[b,right]) =>
      compare(frequency,left,right,counts.get(a) ?? 0,counts.get(b) ?? 0));
  }
  $: countryCount = activeOpenDropdown === 'country' ? new Set($explorerData?.uniqueCountries.map(countryLabel)).size : 0;
  $: countryOptions = activeOpenDropdown === 'country' ? sortedPlaces(counts.byCountry, byFrequency.country) : [];
  $: suburbOptions = activeOpenDropdown === 'suburb' ? sortedPlaces(counts.bySuburb, byFrequency.suburb) : [];
  $: cityGroups = activeOpenDropdown === 'city' ? $citiesByCountry.map(group => ({
    ...group,
    cities: [...group.cities].sort((a,b) => compare(byFrequency.city,a.name,b.name,a.count,b.count)),
  })).sort((a,b) => compare(byFrequency.city,a.country,b.country,a.totalPosts,b.totalPosts)) : [];

  const normalize = (text: string) => text.toLowerCase().normalize('NFD').replace(/\p{M}/gu, '');
  $: needle = normalize(term.trim());
  $: library = $explorerData?.enhanced;
  $: people = showAdvanced && library ? Array.from(assets(library, $explorerData?.userName || $libraryOwner).people.keys()) : [];
  $: emojis = showAdvanced && library
    ? [...new Set(library.events.flatMap(event => event?.realmojis.map(r => r.emoji) ?? []))]
    : [];
  type Group = { key: keyof SocialFilters; label: string; all: string; options: string[][] };
  // Only evaluate the open facet. Substitute one option at a time so the other
  // filters still apply, including person-specific emoji and activity matches.
  function countOptions(events: (Social | undefined)[], filter: SocialFilters, group?: Group) {
    const totals = new Map<string, number>();
    if (!group) return totals;
    const key = group.key;
    const values = group.options.map(([value]) => value);
    for (const event of events) {
      const options = key === 'person' ? new Set([...(event?.comments ?? []), ...(event?.realmojis ?? [])].map(item => item.username))
        : key === 'emoji' ? new Set(event?.realmojis.length ? event.realmojis.map(item => item.emoji) : ['none'])
        : values;
      for (const value of options) {
        if (matching(event, { ...filter, [key]: value })) totals.set(value, (totals.get(value) ?? 0) + 1);
      }
    }
    return totals;
  }
  $: groups = [
    { key: 'person', label: 'People', all: 'All people', options: people.map(user => [user, '@' + user]) },
    { key: 'activity', label: 'Activity', all: 'Any activity', options: [['none', 'No activity'], ['comments','With comments'], ['reactions','With RealMojis'], ['music','With music']] },
    { key: 'emoji', label: 'RealMojis', all: 'Any reaction', options: [['none', 'No RealMojis'], ...emojis.map(e => [e, e + ' reactions'])] },
    { key: 'post', label: 'Post type', all: 'All posts', options: [['main','Main posts'], ['extra','Bonus posts']] },
    { key: 'audience', label: 'Audience', all: 'All audiences', options: Array.from(audiences) },
  ] satisfies Group[];
  $: advancedCount = Number(!!$explorerFilter.lateOnly) + Object.values($socialFilter).filter(Boolean).length +
    [$explorerFilter.selectedRetakes ?? 'all', $explorerFilter.selectedWeekday ?? 'all', $explorerFilter.selectedHour ?? 'all', $explorerFilter.selectedYear, $explorerFilter.selectedMonth, $explorerFilter.selectedCountry,
      $explorerFilter.selectedCity, $explorerFilter.selectedSuburb].filter(value => value !== 'all').length;

  function fitMenu(menu: HTMLElement) {
    function fit() {
      const bar = menu.closest('.filter-bar-container')!.getBoundingClientRect();
      const anchor = menu.parentElement!.getBoundingClientRect();
      const left = Math.max(12, bar.left + 8);
      const right = Math.min(window.innerWidth - 12, bar.right - 8);
      menu.style.maxWidth = (right - left) + 'px';
      menu.style.left = Math.max(left - anchor.left, Math.min(0, right - anchor.left - menu.offsetWidth)) + 'px';
      const below = window.innerHeight - anchor.bottom - 16;
      const above = anchor.top - 16;
      const flip = below < 210 && above > below;
      menu.style.top = flip ? 'auto' : 'calc(100% + 4px)';
      menu.style.bottom = flip ? 'calc(100% + 4px)' : 'auto';
      menu.style.maxHeight = Math.min(520, flip ? above : below) + 'px';
    }
    function dismiss(event: KeyboardEvent) {
      if (event.key !== 'Escape') return;
      event.stopPropagation();
      event.preventDefault();
      menu.parentElement?.querySelector<HTMLButtonElement>('.custom-select-trigger, .filter-chip')?.focus({ preventScroll: true });
      aiPanel = false;
      closeDropdowns();
    }
    window.addEventListener('keydown', dismiss, true);
    const observer = new ResizeObserver(fit);
    observer.observe(menu.parentElement!);
    fit();
    window.addEventListener('resize', fit);
    return { destroy: () => { observer.disconnect(); window.removeEventListener('keydown', dismiss, true); window.removeEventListener('resize', fit); } };
  }

  function toggleDropdown(name: Dropdown, e?: MouseEvent) {
    aiPanel = false;
    term = '';
    e?.stopPropagation();
    activeOpenDropdown = activeOpenDropdown === name ? null : name;
  }

  function closeDropdowns() {
    activeOpenDropdown = null;
  }

  function clearChipFilter(name: 'location' | 'media' | 'bts' | 'caption', e: MouseEvent) {
    e.stopPropagation();
    if (name === 'location') setLocationFilter('all');
    if (name === 'media') setMediaFilter('all');
    if (name === 'bts') setBtsFilter('all');
    if (name === 'caption') setCaptionFilter('all');
    if (activeOpenDropdown === name) activeOpenDropdown = null;
  }

  function values<T extends number|string>(value: T | T[] | 'all' | undefined): T[] {
    return Array.isArray(value) ? value : value === undefined || value === 'all' || value === '' ? [] : [value];
  }
  function toggle<T extends number|string>(current: T | T[] | 'all', value: T | 'all'): T | T[] | 'all' {
    if (value === 'all') return 'all';
    const choices = current === 'all' ? [] : values<T>(current);
    const next = choices.includes(value) ? choices.filter(v => v !== value) : [...choices, value];
    return next.length > 1 ? next : next[0] ?? 'all';
  }
  function choose(key: keyof SocialFilters, value?:string) {
    const next = value ? toggle($socialFilter[key] || '', value) : 'all';
    $socialFilter[key] = next === 'all' ? '' : next;
    if (!value) closeDropdowns();
  }
  function labelFor(value:string|number|string[]|number[]) {
    return Array.isArray(value) ? value.length + ' selected' : value;
  }
  function selectCountry(value: string) {
    $explorerFilter.selectedCountry = toggle($explorerFilter.selectedCountry, value);
    if (value === 'all') closeDropdowns();
  }
  function selectCity(value: string) {
    $explorerFilter.selectedCity = toggle($explorerFilter.selectedCity, value);
    if (value === 'all') closeDropdowns();
  }
  function selectSuburb(value: string) {
    $explorerFilter.selectedSuburb = toggle($explorerFilter.selectedSuburb, value);
    if (value === 'all') closeDropdowns();
  }
  $: numericFilters = [
    { key: 'selectedRetakes', label: 'Retakes', counts: 'byRetakes',
      options: [...new Set([...counts.byRetakes.keys(), ...values<number>($explorerFilter.selectedRetakes)])].sort((a,b) => a - b),
      format: (n: number) => n + (n === 1 ? ' retake' : ' retakes') },
    { key: 'selectedWeekday', label: 'Weekday', counts: 'byWeekday', options: [1, 2, 3, 4, 5, 6, 0],
      format: (day: number) => weekdays[day] },
    { key: 'selectedHour', label: 'Hour', counts: 'byHour', options: Array.from({ length: 24 }, (_, hour) => hour),
      format: (hour: number) => String(hour).padStart(2, '0') + ':00' },
  ] as const;
  function selectNumber(key: typeof numericFilters[number]['key'], value: number | 'all') {
    $explorerFilter[key] = toggle<number>($explorerFilter[key] ?? 'all', value);
    if (value === 'all') closeDropdowns();
  }
  function selectMonth(value: string) {
    $explorerFilter.selectedMonth = toggle($explorerFilter.selectedMonth, value);
    if (value === 'all') closeDropdowns();
  }
  function selectYear(value: number | 'all') {
    $explorerFilter.selectedYear = toggle<number>($explorerFilter.selectedYear, value);
    if (value === 'all') closeDropdowns();
  }
  $: isFiltered =
    !!$explorerFilter.activity ||
    $explorerFilter.searchQuery !== '' ||
    advancedCount > 0 ||
    $explorerFilter.locationFilter !== 'all' ||
    $explorerFilter.btsFilter !== 'all' ||
    $explorerFilter.mediaFilter !== 'all' ||
    $explorerFilter.captionFilter !== 'all';

  $: totalMemories = $explorerData?.totalCount ?? 0;
  export let calendarLayout = false;

  $: countShown = $filteredMemories.length;
  $: counts = $explorerFilterCounts;
  $: socialCounts = countOptions(counts.socialCandidates, $socialFilter, groups.find(g => g.key === activeOpenDropdown));
</script>

<NavigationState record={false} name="filter-menu" bind:value={activeOpenDropdown} initial={null} layer={true} />
<NavigationState record={false} name="advanced-filters" bind:value={showAdvanced} initial={false} layer={true} />

<svelte:window on:keydown={focusSearch} on:click={closeDropdowns} on:pointerdown|capture={dismissOutside} />

{#snippet findOption(key: Dropdown, label = '')}
  <div class="option-search">
    {#if label}
      <Search size={15} />
      <input type="search" aria-label={label} placeholder={label} bind:value={term} />
    {:else}
      <span>Sort by</span>
    {/if}
    <div class="order" role="group" aria-label="Sort options">
      {#each [false,true] as frequency}
        <button type="button" aria-pressed={!!byFrequency[key] === frequency}
          aria-label={frequency ? 'Sort by frequency' : 'Sort alphanumerically'}
          title={frequency ? 'Most memories first' : 'Alphabetical order'}
          on:click={event => {
            byFrequency[key] = frequency;
            event.currentTarget.closest('.custom-popover-menu')?.scrollTo(0,0);
          }}>
          {#if frequency}<ArrowDownWideNarrow size={15}/>{:else}<ArrowDownAZ size={15}/>{/if}
        </button>
      {/each}
    </div>
  </div>
{/snippet}

{#snippet mark(checked: boolean)}
  <span class="choice-mark" aria-hidden="true">{#if checked}<Check size={12}/>{/if}</span>
{/snippet}

<div class="filter-bar-container" bind:this={filterBar}>
  <div class="main-filter-row">
    <!-- Search Input -->
    <div class="search-input-wrap">
      <div class="search-field">
        <Search size={15} class="search-icon text-muted" />
        <input
          type="text"
          bind:this={searchInput}
          aria-keyshortcuts="Control+f Meta+f"
          class="search-input"
          class:autofilled={acceptedSuggestion}
          on:blur={() => acceptedSuggestion = false}
          aria-label="Search memories"
          title="Filter by capture time with weekday:Friday or hour:18, alone or alongside search terms."
          on:keydown={event => {
            if (event.key === 'Enter' && $photoSearchMode) aiSearch?.submit();
            if (preview && event.key === 'Tab' && !event.shiftKey) {
              event.preventDefault();
              acceptedSuggestion = true;
              $explorerFilter.searchQuery = preview;
            }
          }}
          bind:value={$explorerFilter.searchQuery}
        />
        {#if !$explorerFilter.searchQuery}
          <div class="search-placeholder" aria-hidden="true">
            {#key preview}
              <span transition:fade={{ duration: prefersReducedMotion.current ? 0 : 160 }}>{placeholder}</span>
            {/key}
            {#if preview && !usedSearch}<kbd>Tab</kbd>{/if}
          </div>
        {/if}
        {#if $explorerFilter.searchQuery}
          <button
            type="button"
            class="clear-search-btn"
            on:click={() => ($explorerFilter.searchQuery = '')}
            title="Clear search"
            aria-label="Clear search input"
          >
            <X size={13} />
          </button>
        {/if}
      </div>
      {#if isTauri() && !$explorerData?.demo && $explorerData?.memories.length}
        <div class="popover-anchor" bind:this={aiAnchor}>
          <button type="button" class="filter-chip visual-toggle" class:active={$photoSearchMode}
            aria-pressed={$photoSearchMode} aria-expanded={aiReady ? undefined : aiPanel}
            title="Search photo contents with places and dates"
            on:click={() => { closeDropdowns(); aiSearch.toggle(); }}>
            {#if aiReady && $photoSearchMode}<Check size={14} />{:else}<ScanSearch size={14} />{/if}
            <span>{aiLabel}</span>
          </button>
          {#key $explorerData.mediaBasePath}
            <PhotoContentSearch bind:this={aiSearch} bind:preview bind:label={aiLabel} bind:ready={aiReady}
              bind:panel={aiPanel} {fitMenu} archive={$explorerData} />
          {/key}
        </div>
      {/if}
    </div>

    <!-- Toggle Quick Filter Chips (with Live Dynamic Compound Counts) -->
    <!-- Clearable Popover Filter Chips (Alternative 1) -->
    <div class="quick-chips-row">
      <!-- Location Popover Chip -->
      <div class="popover-anchor">
        <button
          type="button"
          class="filter-chip chip-location"
          class:active={$explorerFilter.locationFilter !== 'all'}
          class:is-exclude={$explorerFilter.locationFilter === 'exclude'}
          aria-expanded={activeOpenDropdown === 'location'}
          on:click={(e) => toggleDropdown('location', e)}
          title="Filter by GPS location"
        >
          <MapPin size={12} />
          {#if $explorerFilter.locationFilter === 'all'}
            <span>Location</span>
            {#if counts.locationWithCount > 0}
              <span class="chip-count-badge">{counts.locationWithCount}</span>
            {/if}
            <ChevronDown size={10} class={'chip-caret chevron-arrow' + (activeOpenDropdown === 'location' ? ' rotated' : '')} />
          {:else if $explorerFilter.locationFilter === 'include'}
            <span>With location</span>
            <span class="chip-count-badge">{counts.locationWithCount}</span>
            <span
              role="button"
              tabindex="0"
              class="chip-clear-x"
              on:click={(e) => clearChipFilter('location', e)}
              on:keydown={(e) => { if (e.key === 'Enter') clearChipFilter('location', e as any); }}
              title="Clear Location filter"
            >
              <X size={11} />
            </span>
          {:else}
            <span>No location</span>
            <span class="chip-count-badge">{counts.locationWithoutCount}</span>
            <span
              role="button"
              tabindex="0"
              class="chip-clear-x"
              on:click={(e) => clearChipFilter('location', e)}
              on:keydown={(e) => { if (e.key === 'Enter') clearChipFilter('location', e as any); }}
              title="Clear Location filter"
            >
              <X size={11} />
            </span>
          {/if}
        </button>

        {#if activeOpenDropdown === 'location'}
          <div use:fitMenu transition:fade={{ duration: prefersReducedMotion.current ? 0 : 115 }} class="popover-menu" role="dialog" aria-label="Location Filter" tabindex="-1" on:click|stopPropagation on:keydown|stopPropagation>
            <button
              type="button"
              class="popover-item"
              class:selected={$explorerFilter.locationFilter === 'all'}
              on:click={() => { setLocationFilter('all'); closeDropdowns(); }}
            >
              <span class="radio-circle"></span>
              <span class="item-text">Any location</span>
            </button>
            <button
              type="button"
              class="popover-item"
              class:selected={$explorerFilter.locationFilter === 'include'}
              on:click={() => { setLocationFilter('include'); closeDropdowns(); }}
            >
              <span class="radio-circle"></span>
              <span class="item-text">With location</span>
              <span class="item-count">{counts.locationWithCount}</span>
            </button>
            <button
              type="button"
              class="popover-item"
              class:selected={$explorerFilter.locationFilter === 'exclude'}
              on:click={() => { setLocationFilter('exclude'); closeDropdowns(); }}
            >
              <span class="radio-circle"></span>
              <span class="item-text">No location</span>
              <span class="item-count">{counts.locationWithoutCount}</span>
            </button>
          </div>
        {/if}
      </div>

      <!-- Media Popover Chip -->
      <div class="popover-anchor">
        <button
          type="button"
          class="filter-chip chip-video"
          class:active={$explorerFilter.mediaFilter !== 'all'}
          class:is-exclude={$explorerFilter.mediaFilter === 'exclude'}
          aria-expanded={activeOpenDropdown === 'media'}
          on:click={(e) => toggleDropdown('media', e)}
          title="Filter by media type (photos / videos)"
        >
          <Clapperboard size={12} />
          {#if $explorerFilter.mediaFilter === 'all'}
            <span>Media</span>
            <ChevronDown size={10} class={'chip-caret chevron-arrow' + (activeOpenDropdown === 'media' ? ' rotated' : '')} />
          {:else if $explorerFilter.mediaFilter === 'include'}
            <span>Videos</span>
            <span class="chip-count-badge">{counts.videoCount}</span>
            <span
              role="button"
              tabindex="0"
              class="chip-clear-x"
              on:click={(e) => clearChipFilter('media', e)}
              on:keydown={(e) => { if (e.key === 'Enter') clearChipFilter('media', e as any); }}
              title="Clear Media filter"
            >
              <X size={11} />
            </span>
          {:else}
            <span>Photos</span>
            <span class="chip-count-badge">{counts.photoCount}</span>
            <span
              role="button"
              tabindex="0"
              class="chip-clear-x"
              on:click={(e) => clearChipFilter('media', e)}
              on:keydown={(e) => { if (e.key === 'Enter') clearChipFilter('media', e as any); }}
              title="Clear Media filter"
            >
              <X size={11} />
            </span>
          {/if}
        </button>

        {#if activeOpenDropdown === 'media'}
          <div use:fitMenu transition:fade={{ duration: prefersReducedMotion.current ? 0 : 115 }} class="popover-menu" role="dialog" aria-label="Media Filter" tabindex="-1" on:click|stopPropagation on:keydown|stopPropagation>
            <button
              type="button"
              class="popover-item"
              class:selected={$explorerFilter.mediaFilter === 'all'}
              on:click={() => { setMediaFilter('all'); closeDropdowns(); }}
            >
              <span class="radio-circle"></span>
              <span class="item-text">Any media</span>
            </button>
            <button
              type="button"
              class="popover-item"
              class:selected={$explorerFilter.mediaFilter === 'include'}
              on:click={() => { setMediaFilter('include'); closeDropdowns(); }}
            >
              <span class="radio-circle"></span>
              <span class="item-text">Videos only</span>
              <span class="item-count">{counts.videoCount}</span>
            </button>
            <button
              type="button"
              class="popover-item"
              class:selected={$explorerFilter.mediaFilter === 'exclude'}
              on:click={() => { setMediaFilter('exclude'); closeDropdowns(); }}
            >
              <span class="radio-circle"></span>
              <span class="item-text">Photos only</span>
              <span class="item-count">{counts.photoCount}</span>
            </button>
          </div>
        {/if}
      </div>

      <!-- BTS Popover Chip -->
      <div class="popover-anchor">
        <button
          type="button"
          class="filter-chip chip-bts"
          class:active={$explorerFilter.btsFilter !== 'all'}
          class:is-exclude={$explorerFilter.btsFilter === 'exclude'}
          aria-expanded={activeOpenDropdown === 'bts'}
          on:click={(e) => toggleDropdown('bts', e)}
          title="Filter by Behind-the-Scenes video clips"
        >
          <Film size={12} />
          {#if $explorerFilter.btsFilter === 'all'}
            <span>BTS clips</span>
            {#if counts.btsWithCount > 0}
              <span class="chip-count-badge">{counts.btsWithCount}</span>
            {/if}
            <ChevronDown size={10} class={'chip-caret chevron-arrow' + (activeOpenDropdown === 'bts' ? ' rotated' : '')} />
          {:else if $explorerFilter.btsFilter === 'include'}
            <span>With BTS</span>
            <span class="chip-count-badge">{counts.btsWithCount}</span>
            <span
              role="button"
              tabindex="0"
              class="chip-clear-x"
              on:click={(e) => clearChipFilter('bts', e)}
              on:keydown={(e) => { if (e.key === 'Enter') clearChipFilter('bts', e as any); }}
              title="Clear BTS filter"
            >
              <X size={11} />
            </span>
          {:else}
            <span>No BTS</span>
            <span class="chip-count-badge">{counts.btsWithoutCount}</span>
            <span
              role="button"
              tabindex="0"
              class="chip-clear-x"
              on:click={(e) => clearChipFilter('bts', e)}
              on:keydown={(e) => { if (e.key === 'Enter') clearChipFilter('bts', e as any); }}
              title="Clear BTS filter"
            >
              <X size={11} />
            </span>
          {/if}
        </button>

        {#if activeOpenDropdown === 'bts'}
          <div use:fitMenu transition:fade={{ duration: prefersReducedMotion.current ? 0 : 115 }} class="popover-menu" role="dialog" aria-label="Behind the Scenes Filter" tabindex="-1" on:click|stopPropagation on:keydown|stopPropagation>
            <button
              type="button"
              class="popover-item"
              class:selected={$explorerFilter.btsFilter === 'all'}
              on:click={() => { setBtsFilter('all'); closeDropdowns(); }}
            >
              <span class="radio-circle"></span>
              <span class="item-text">Any BTS</span>
            </button>
            <button
              type="button"
              class="popover-item"
              class:selected={$explorerFilter.btsFilter === 'include'}
              on:click={() => { setBtsFilter('include'); closeDropdowns(); }}
            >
              <span class="radio-circle"></span>
              <span class="item-text">With BTS clips</span>
              <span class="item-count">{counts.btsWithCount}</span>
            </button>
            <button
              type="button"
              class="popover-item"
              class:selected={$explorerFilter.btsFilter === 'exclude'}
              on:click={() => { setBtsFilter('exclude'); closeDropdowns(); }}
            >
              <span class="radio-circle"></span>
              <span class="item-text">Without BTS clips</span>
              <span class="item-count">{counts.btsWithoutCount}</span>
            </button>
          </div>
        {/if}
      </div>

      <!-- Captions Popover Chip -->
      <div class="popover-anchor">
        <button
          type="button"
          class="filter-chip chip-captions"
          class:active={$explorerFilter.captionFilter !== 'all'}
          class:is-exclude={$explorerFilter.captionFilter === 'exclude'}
          aria-expanded={activeOpenDropdown === 'caption'}
          on:click={(e) => toggleDropdown('caption', e)}
          title="Filter by captions"
        >
          <MessageSquare size={12} />
          {#if $explorerFilter.captionFilter === 'all'}
            <span>Captions</span>
            {#if counts.captionWithCount > 0}
              <span class="chip-count-badge">{counts.captionWithCount}</span>
            {/if}
            <ChevronDown size={10} class={'chip-caret chevron-arrow' + (activeOpenDropdown === 'caption' ? ' rotated' : '')} />
          {:else if $explorerFilter.captionFilter === 'include'}
            <span>With caption</span>
            <span class="chip-count-badge">{counts.captionWithCount}</span>
            <span
              role="button"
              tabindex="0"
              class="chip-clear-x"
              on:click={(e) => clearChipFilter('caption', e)}
              on:keydown={(e) => { if (e.key === 'Enter') clearChipFilter('caption', e as any); }}
              title="Clear Caption filter"
            >
              <X size={11} />
            </span>
          {:else}
            <span>No caption</span>
            <span class="chip-count-badge">{counts.captionWithoutCount}</span>
            <span
              role="button"
              tabindex="0"
              class="chip-clear-x"
              on:click={(e) => clearChipFilter('caption', e)}
              on:keydown={(e) => { if (e.key === 'Enter') clearChipFilter('caption', e as any); }}
              title="Clear Caption filter"
            >
              <X size={11} />
            </span>
          {/if}
        </button>

        {#if activeOpenDropdown === 'caption'}
          <div use:fitMenu transition:fade={{ duration: prefersReducedMotion.current ? 0 : 115 }} class="popover-menu" role="dialog" aria-label="Caption Filter" tabindex="-1" on:click|stopPropagation on:keydown|stopPropagation>
            <button
              type="button"
              class="popover-item"
              class:selected={$explorerFilter.captionFilter === 'all'}
              on:click={() => { setCaptionFilter('all'); closeDropdowns(); }}
            >
              <span class="radio-circle"></span>
              <span class="item-text">Any caption</span>
            </button>
            <button
              type="button"
              class="popover-item"
              class:selected={$explorerFilter.captionFilter === 'include'}
              on:click={() => { setCaptionFilter('include'); closeDropdowns(); }}
            >
              <span class="radio-circle"></span>
              <span class="item-text">With caption</span>
              <span class="item-count">{counts.captionWithCount}</span>
            </button>
            <button
              type="button"
              class="popover-item"
              class:selected={$explorerFilter.captionFilter === 'exclude'}
              on:click={() => { setCaptionFilter('exclude'); closeDropdowns(); }}
            >
              <span class="radio-circle"></span>
              <span class="item-text">Without caption</span>
              <span class="item-count">{counts.captionWithoutCount}</span>
            </button>
          </div>
        {/if}
      </div>

      <div class="chips-divider"></div>

      <button
        type="button"
        class="filter-chip advanced-toggle"
        class:active={showAdvanced || advancedCount > 0} aria-expanded={showAdvanced}
        on:click={() => (showAdvanced = !showAdvanced)}
        title="More filters"
      >
        <Filter size={12} />
        <span>Filters{advancedCount ? ` (${advancedCount})` : ''}</span>
      </button>

      {#if isFiltered || calendarLayout}
        <button
          type="button"
          class="filter-chip reset-chip"
          class:reserve-space={!isFiltered}
          on:click={resetFilters}
          title="Reset all filters"
        >
          <RotateCcw size={11} />
          <span>Reset</span>
        </button>
      {/if}
    </div>

    <!-- Count Pill with Smooth Micro-Glow Indicator -->
    <div class="count-pill" class:is-active-filter={isFiltered}>
      {#if isFiltered}
        <span class="count-badge-tag">Filtered</span>
      {/if}
      <span class="count-bold">{countShown}</span>
      <span class="count-total">/ {totalMemories}</span>
    </div>
  </div>
  {#if $explorerFilter.activity}
    <button class="filter-chip active insight" title="Clear activity filter"
      on:click={() => $explorerFilter.activity = undefined}>
      <span>Activity · {$explorerFilter.activity.label}</span><X size={14}/>
    </button>
  {/if}
  <!-- Advanced Custom Dropdowns (Country with flags, Grouped Cities, Suburbs, Years, Months) -->
  {#if showAdvanced && $explorerData}
    <div transition:slide={{ duration: prefersReducedMotion.current ? 0 : 145 }} class="advanced-filter-drawer" role="presentation" on:click|stopPropagation>
      <div class="place-date-row">
      <!-- Country Dropdown -->
      {#if $explorerData.uniqueCountries.length > 0}
        <div class="custom-select-group">
          <span class="custom-select-label">Country</span>
          {#if $explorerFilter.selectedCountry !== 'all'}<button class="clear-one" aria-label="Clear Country filter" on:click={() => selectCountry('all')}><X size={13}/>Clear</button>{/if}
          <button
            type="button"
            class="custom-select-trigger"
            class:is-selected={$explorerFilter.selectedCountry !== 'all'}
            aria-expanded={activeOpenDropdown === 'country'}
            on:click={(e) => toggleDropdown('country', e)}
          >
            <div class="trigger-left-content">
              {#if $explorerFilter.selectedCountry !== 'all'}
                <CountryFlag country={values($explorerFilter.selectedCountry)[0]} size="sm" />
                <span class="trigger-label-text">{labelFor($explorerFilter.selectedCountry)}</span>
              {:else}
                <Globe size={13} class="text-secondary" />
                <span class="trigger-label-text text-secondary">All countries</span>
              {/if}
            </div>
            <ChevronDown size={13} class={'chevron-arrow' + (activeOpenDropdown === 'country' ? ' rotated' : '')} />
          </button>

          {#if activeOpenDropdown === 'country'}
            <div use:fitMenu transition:fade={{ duration: prefersReducedMotion.current ? 0 : 115 }} class="custom-popover-menu">
              {@render findOption('country', 'Search countries')}
              <button
                type="button"
                class="popover-item"
                class:active={$explorerFilter.selectedCountry === 'all'}
                on:click={() => selectCountry('all')}
              >
                <div class="popover-item-left">
                  <Globe size={14} class="text-secondary" />
                  <span>All countries</span>
                </div>
                <span class="item-count-badge">{countryCount}</span>
              </button>

              <div class="popover-divider"></div>

              {#each countryOptions.filter(c => normalize(c).includes(needle) || getCountryIsoCode(c) === needle) as country (country)}
                {@const cnt = counts.byCountry.get(country) || 0}
                <button
                  type="button"
                  class="popover-item"
                  class:active={values($explorerFilter.selectedCountry).includes(country)}
                  aria-pressed={values($explorerFilter.selectedCountry).includes(country)}
                  on:click={() => selectCountry(country)}
                >
                  <div class="popover-item-left">
                    {@render mark(values($explorerFilter.selectedCountry).includes(country))}
                    <CountryFlag {country} size="sm" />
                    <span class="popover-item-title">{country}</span>
                  </div>
                  <span class="item-count-badge">{cnt}</span>
                </button>
              {:else}
                <span class="no-options">No matches</span>
              {/each}
            </div>
          {/if}
        </div>
      {/if}

      <!-- City Dropdown (Grouped by Country with Flags) -->
      <div class="custom-select-group">
          <span class="custom-select-label">City</span>
          {#if $explorerFilter.selectedCity !== 'all'}<button class="clear-one" aria-label="Clear City filter" on:click={() => selectCity('all')}><X size={13}/>Clear</button>{/if}
          <button
            type="button"
            class="custom-select-trigger"
            class:is-selected={$explorerFilter.selectedCity !== 'all'}
            aria-expanded={activeOpenDropdown === 'city'}
            on:click={(e) => toggleDropdown('city', e)}
          >
            <div class="trigger-left-content">
              {#if $explorerFilter.selectedCity !== 'all'}
                <Building size={13} class="text-sky-400" />
                <span class="trigger-label-text">{labelFor($explorerFilter.selectedCity)}</span>
              {:else}
                <Building size={13} class="text-secondary" />
                <span class="trigger-label-text text-secondary">All cities</span>
              {/if}
            </div>
            <ChevronDown size={13} class={'chevron-arrow' + (activeOpenDropdown === 'city' ? ' rotated' : '')} />
          </button>

          {#if activeOpenDropdown === 'city'}
            <div use:fitMenu transition:fade={{ duration: prefersReducedMotion.current ? 0 : 115 }} class="custom-popover-menu">
              {@render findOption('city', 'Search cities')}
              <button
                type="button"
                class="popover-item"
                class:active={$explorerFilter.selectedCity === 'all'}
                on:click={() => selectCity('all')}
              >
                <div class="popover-item-left">
                  <Building size={14} class="text-secondary" />
                  <span>All cities</span>
                </div>
                <span class="item-count-badge">{$explorerData.uniqueCities.length}</span>
              </button>

              {#each cityGroups.filter(g => g.cities.some(c => c.count > 0 && normalize(c.name).includes(needle))) as group (group.country)}
                <div class="city-group">
                  <div class="popover-group-header">
                    <CountryFlag country={group.country} size="sm" />
                    <span class="group-country-name">{group.country}</span>
                    <span class="group-total-badge">{group.totalPosts}</span>
                  </div>

                  {#each group.cities.filter((c) => c.count > 0 && normalize(c.name).includes(needle)) as cityItem}
                    <button
                      type="button"
                      class="popover-item sub-item"
                      class:active={values($explorerFilter.selectedCity).includes(cityItem.name)}
                  aria-pressed={values($explorerFilter.selectedCity).includes(cityItem.name)}
                      on:click={() => selectCity(cityItem.name)}
                    >
                      <div class="popover-item-left">
                    {@render mark(values($explorerFilter.selectedCity).includes(cityItem.name))}
                        <span class="popover-item-title">{cityItem.name}</span>
                      </div>
                      <span class="item-count-badge">{cityItem.count}</span>
                    </button>
                  {/each}
                </div>
              {:else}
                <span class="no-options">No matches</span>
              {/each}
            </div>
          {/if}
        </div>

      {#if $explorerData.uniqueSuburbs && $explorerData.uniqueSuburbs.length > 0}
        <div class="custom-select-group">
          <span class="custom-select-label">Area or suburb</span>
          {#if $explorerFilter.selectedSuburb !== 'all'}<button class="clear-one" aria-label="Clear Suburb filter" on:click={() => selectSuburb('all')}><X size={13}/>Clear</button>{/if}
          <button
            type="button"
            class="custom-select-trigger"
            class:is-selected={$explorerFilter.selectedSuburb !== 'all'}
            aria-expanded={activeOpenDropdown === 'suburb'}
            on:click={(e) => toggleDropdown('suburb', e)}
          >
            <div class="trigger-left-content">
              {#if $explorerFilter.selectedSuburb !== 'all'}
                <MapPin size={13} class="text-emerald-400" />
                <span class="trigger-label-text">{labelFor($explorerFilter.selectedSuburb)}</span>
              {:else}
                <MapPin size={13} class="text-secondary" />
                <span class="trigger-label-text text-secondary">All areas</span>
              {/if}
            </div>
            <ChevronDown size={13} class={'chevron-arrow' + (activeOpenDropdown === 'suburb' ? ' rotated' : '')} />
          </button>

          {#if activeOpenDropdown === 'suburb'}
            <div use:fitMenu transition:fade={{ duration: prefersReducedMotion.current ? 0 : 115 }} class="custom-popover-menu">
              {@render findOption('suburb', 'Search suburbs')}
              <button
                type="button"
                class="popover-item"
                class:active={$explorerFilter.selectedSuburb === 'all'}
                on:click={() => selectSuburb('all')}
              >
                <span>All areas</span>
                <span class="item-count-badge">{$explorerData.uniqueSuburbs.length}</span>
              </button>

              <div class="popover-divider"></div>

              {#each suburbOptions.filter(s => normalize(s).includes(needle)) as suburb (suburb)}
                {@const cnt = counts.bySuburb.get(suburb) || 0}
                <button
                  type="button"
                  class="popover-item"
                  class:active={values($explorerFilter.selectedSuburb).includes(suburb)}
                  aria-pressed={values($explorerFilter.selectedSuburb).includes(suburb)}
                  on:click={() => selectSuburb(suburb)}
                >
                  <div class="popover-item-left">
                    {@render mark(values($explorerFilter.selectedSuburb).includes(suburb))}
                    <svelte:component this={MapPin} size={13} opacity={0.75}/>
                    <span class="popover-item-title">{suburb}</span>
                  </div>
                  <span class="item-count-badge">{cnt}</span>
                </button>
              {:else}
                <span class="no-options">No matches</span>
              {/each}
            </div>
          {/if}
        </div>
      {/if}

      <!-- Year Dropdown -->
      {#if $explorerData.uniqueYears.length > 0}
        <div class="custom-select-group">
          <span class="custom-select-label">Year</span>
          {#if $explorerFilter.selectedYear !== 'all'}<button class="clear-one" aria-label="Clear Year filter" on:click={() => selectYear('all')}><X size={13}/>Clear</button>{/if}
          <button
            type="button"
            class="custom-select-trigger"
            class:is-selected={$explorerFilter.selectedYear !== 'all'}
            aria-expanded={activeOpenDropdown === 'year'}
            on:click={(e) => toggleDropdown('year', e)}
          >
            <div class="trigger-left-content">
              <Calendar size={13} class={$explorerFilter.selectedYear !== 'all' ? 'text-amber-400' : 'text-secondary'} />
              <span class="trigger-label-text">
                {$explorerFilter.selectedYear !== 'all' ? labelFor($explorerFilter.selectedYear) : 'All years'}
              </span>
            </div>
            <ChevronDown size={13} class={'chevron-arrow' + (activeOpenDropdown === 'year' ? ' rotated' : '')} />
          </button>

          {#if activeOpenDropdown === 'year'}
            <div use:fitMenu transition:fade={{ duration: prefersReducedMotion.current ? 0 : 115 }} class="custom-popover-menu">
              <button
                type="button"
                class="popover-item"
                class:active={$explorerFilter.selectedYear === 'all'}
                on:click={() => selectYear('all')}
              >
                <span>All years</span>
              </button>

              <div class="popover-divider"></div>

              {#each $explorerData.uniqueYears.filter((y) => (counts.byYear.get(y) || 0) > 0) as yr}
                {@const cnt = counts.byYear.get(yr) || 0}
                <button
                  type="button"
                  class="popover-item"
                  class:active={values($explorerFilter.selectedYear).includes(yr)}
                  aria-pressed={values($explorerFilter.selectedYear).includes(yr)}
                  on:click={() => selectYear(yr)}
                >
                  <div class="popover-item-left">
                    {@render mark(values($explorerFilter.selectedYear).includes(yr))}
                    <svelte:component this={Calendar} size={13} opacity={0.75}/>
                    <span class="popover-item-title">{yr}</span>
                  </div>
                  <span class="item-count-badge">{cnt}</span>
                </button>
              {:else}
                <span class="no-options">No matches</span>
              {/each}
            </div>
          {/if}
        </div>
      {/if}

      <!-- Month Dropdown -->
      {#if $explorerData.uniqueMonths.length > 0}
        <div class="custom-select-group">
          <span class="custom-select-label">Month</span>
          {#if $explorerFilter.selectedMonth !== 'all'}<button class="clear-one" aria-label="Clear Month filter" on:click={() => selectMonth('all')}><X size={13}/>Clear</button>{/if}
          <button
            type="button"
            class="custom-select-trigger"
            class:is-selected={$explorerFilter.selectedMonth !== 'all'}
            aria-expanded={activeOpenDropdown === 'month'}
            on:click={(e) => toggleDropdown('month', e)}
          >
            <div class="trigger-left-content">
              <Calendar size={13} class={$explorerFilter.selectedMonth !== 'all' ? 'text-amber-400' : 'text-secondary'} />
              <span class="trigger-label-text">
                {#if Array.isArray($explorerFilter.selectedMonth)}{labelFor($explorerFilter.selectedMonth)}{:else if $explorerFilter.selectedMonth !== 'all'}
                  {@const [y, m] = $explorerFilter.selectedMonth.split('-')}
                  {@const mName = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'][parseInt(m) - 1]}
                  {mName} {y}
                {:else}
                  All months
                {/if}
              </span>
            </div>
            <ChevronDown size={13} class={'chevron-arrow' + (activeOpenDropdown === 'month' ? ' rotated' : '')} />
          </button>

          {#if activeOpenDropdown === 'month'}
            <div use:fitMenu transition:fade={{ duration: prefersReducedMotion.current ? 0 : 115 }} class="custom-popover-menu">
              <button
                type="button"
                class="popover-item"
                class:active={$explorerFilter.selectedMonth === 'all'}
                on:click={() => selectMonth('all')}
              >
                <span>All months</span>
              </button>

              <div class="popover-divider"></div>

              {#each $explorerData.uniqueMonths.filter((mo) => (counts.byMonth.get(mo) || 0) > 0) as mo}
                {@const cnt = counts.byMonth.get(mo) || 0}
                {@const y = parseInt(mo.slice(0, 4))}
                {@const m = parseInt(mo.slice(5, 7))}
                {@const mName = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'][m - 1] || mo}
                <button
                  type="button"
                  class="popover-item"
                  class:active={values($explorerFilter.selectedMonth).includes(mo)}
                  aria-pressed={values($explorerFilter.selectedMonth).includes(mo)}
                  on:click={() => selectMonth(mo)}
                >
                  <div class="popover-item-left">
                    {@render mark(values($explorerFilter.selectedMonth).includes(mo))}
                    <svelte:component this={CalendarDays} size={13} opacity={0.75}/>
                    <span class="popover-item-title">{mName} {y}</span>
                  </div>
                  <span class="item-count-badge">{cnt}</span>
                </button>
              {:else}
                <span class="no-options">No matches</span>
              {/each}
            </div>
          {/if}
        </div>
      {/if}
      {#each numericFilters as facet}
        {@const selected = values<number>($explorerFilter[facet.key])}
        {@const all = facet.key === 'selectedRetakes' ? 'Any count' : 'All ' + facet.label.toLowerCase() + 's'}
        <div class="custom-select-group">
          <span class="custom-select-label">{facet.label}</span>
          {#if selected.length}<button class="clear-one" aria-label={'Clear ' + facet.label + ' filter'} on:click={() => selectNumber(facet.key, 'all')}><X size={13}/>Clear</button>{/if}
          <button type="button" class="custom-select-trigger" class:is-selected={selected.length > 0}
            aria-expanded={activeOpenDropdown === facet.key} on:click={e => toggleDropdown(facet.key, e)}>
            <div class="trigger-left-content">
              <svelte:component this={facet.key === 'selectedRetakes' ? RotateCcw : facet.key === 'selectedHour' ? Clock : Calendar} size={13} class={selected.length ? 'text-amber-400' : 'text-secondary'} />
              <span class="trigger-label-text">{selected.length > 1 ? labelFor(selected) : selected.length ? facet.format(selected[0]) : all}</span>
            </div>
            <ChevronDown size={13} class={'chevron-arrow' + (activeOpenDropdown === facet.key ? ' rotated' : '')} />
          </button>
          {#if activeOpenDropdown === facet.key}
            <div use:fitMenu transition:fade={{ duration: prefersReducedMotion.current ? 0 : 115 }} class="custom-popover-menu">
              <button type="button" class="popover-item" class:active={!selected.length} on:click={() => selectNumber(facet.key, 'all')}>{all}</button>
              <div class="popover-divider"></div>
              {#each facet.options.filter(option => counts[facet.counts].has(option) || selected.includes(option)) as option}
                <button type="button" class="popover-item" class:active={selected.includes(option)} aria-pressed={selected.includes(option)} on:click={() => selectNumber(facet.key, option)}>
                  <div class="popover-item-left">
                    {@render mark(selected.includes(option))}
                    <svelte:component this={facet.key === 'selectedRetakes' ? RotateCcw : facet.key === 'selectedHour' ? Clock : CalendarDays} size={13} opacity={0.75}/>
                    <span class="popover-item-title">{facet.format(option)}</span>
                  </div>
                  <span class="item-count-badge">{counts[facet.counts].get(option) ?? 0}</span>
                </button>
              {:else}<span class="no-options">No matches</span>{/each}
            </div>
          {/if}
        </div>
      {/each}
        <button type="button" class="filter-chip late-filter" class:active={$explorerFilter.lateOnly}
          aria-pressed={!!$explorerFilter.lateOnly} on:click={() => $explorerFilter.lateOnly = !$explorerFilter.lateOnly}>
          <Clock size={14} /> Late
          {#if $explorerFilter.lateOnly}<Check size={13} />{/if}
        </button>
      </div>
      {#if library}
        <div class="social-row">
          {#each groups as group}
            {@const selected = values($socialFilter[group.key])}
            <div class="custom-select-group">
              <span class="custom-select-label">{group.label}</span>
              {#if selected.length}<button class="clear-one" aria-label={'Clear ' + group.label + ' filter'} on:click={() => choose(group.key)}><X size={13}/>Clear</button>{/if}
              <button type="button" class="custom-select-trigger" class:is-selected={!!selected.length}
                aria-expanded={activeOpenDropdown === group.key} on:click={(e) => toggleDropdown(group.key, e)}>
                <span class="trigger-label-text">{selected.length > 1 ? labelFor(selected) : group.options.find(([value]) => value === selected[0])?.[1] ?? group.all}</span>
                <ChevronDown size={14} class={'chevron-arrow' + (activeOpenDropdown === group.key ? ' rotated' : '')} />
              </button>
              {#if activeOpenDropdown === group.key}
                <div use:fitMenu transition:fade={{ duration: prefersReducedMotion.current ? 0 : 115 }} class="custom-popover-menu">
                  {#if group.key !== 'post' && group.key !== 'audience'}
                    {@render findOption(group.key, group.key === 'person' ? 'Search people' : '')}
                  {/if}
                  <button class="popover-item" class:active={!selected.length}
                    on:click={() => choose(group.key)}>{group.all}</button>
                  {#each sortedOptions(group, socialCounts, byFrequency[group.key]).filter(([, label]) => group.key !== 'person' || normalize(label).includes(needle)) as [value, label] (value)}
                    <button class="popover-item multi-option" class:active={selected.includes(value)}
                      aria-pressed={selected.includes(value)}
                      title="Shift-click to select just this option"
                      on:click={(event) => {
                        if (event.shiftKey) {
                          $socialFilter[group.key] = value;
                          closeDropdowns();
                        } else choose(group.key, value);
                      }}>
                      <div class="popover-item-left">
                        {@render mark(selected.includes(value))}
                        {#if group.key === 'audience'}<ActivityIcon {label} />
                        {:else if group.key === 'activity'}
                          <svelte:component this={value === 'none' ? CircleMinus : value === 'comments' ? MessageSquare : value === 'music' ? Music : Smile} size={16} aria-hidden="true" />
                        {:else if group.key === 'post'}<svelte:component this={value === 'main' ? Star : Plus} size={13} opacity={0.75}/>{/if}
                        <span class="popover-item-title">{label}</span>
                      </div>
                      <span class="item-count-badge">{socialCounts.get(value) ?? 0}</span>
                    </button>
                  {:else}
                    <span class="no-options">No matches</span>
                  {/each}
                </div>
              {/if}
            </div>
          {/each}
        </div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .insight { align-self:flex-start; max-width:100%; }
  .insight span { overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
  .filter-bar-container {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: 10px;
    background: var(--bg-card);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-lg);
    padding: 10px 14px;
  }

  .main-filter-row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto auto;
    grid-template-areas: 'search chips count';
    align-items: center;
    gap: 8px 12px;
  }

  .count-pill { grid-area: count; white-space: nowrap; }
  .reset-chip.reserve-space { display: none; }
  @media (max-width: 1160px) {
    .main-filter-row {
      grid-template-columns: minmax(0, 1fr) auto;
      grid-template-areas: 'search count' 'chips chips';
    }
  }

  .search-input-wrap {
    position: relative;
    display: flex;
    align-items: center;
    grid-area: search;
    min-width: 0;
    height: 40px;
    padding-right: 4px;
    background: var(--bg-input);
    border: 1px solid var(--border-medium);
    border-radius: var(--radius-md);
    transition: border-color 180ms ease;
  }

  .search-input-wrap:has(.search-input:focus) {
    border-color: #8ac9ee99;
  }

  :global(html[data-focus-modality="keyboard"]) .search-input-wrap:has(.search-input:focus-visible:not(.autofilled)) {
    outline: 2px solid var(--accent-yellow);
    outline-offset: 2px;
  }

  .search-field { position:relative; display:flex; align-items:center; flex:1; min-width:0; }
  .search-placeholder {
    position:absolute; inset-inline:35px 12px; display:grid; grid-template-columns:minmax(0,1fr) auto;
    align-items:center; gap:6px; color:var(--text-muted); pointer-events:none; font-size:var(--type-control);
  }
  .search-placeholder span { grid-area:1 / 1; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
  .search-placeholder kbd {
    padding:2px 5px; border:1px solid var(--border-medium); border-radius:5px; font:inherit; font-size:11px;
  }
  .late-filter { align-self:flex-end; }
  .search-field > :global(.search-icon) {
    position: absolute;
    left: 12px;
    pointer-events: none;
  }

  .search-input {
    min-width: 0;
    width: 100%;
    height: 38px;
    padding: 0 34px 0 34px;
    background: transparent;
    border: none;
    border-radius: var(--radius-md);
    color: var(--text-main);
    font-size: var(--type-control);
  }

  .search-input-wrap .search-field .search-input:focus {
    outline: none;
  }

  .clear-search-btn {
    position:absolute;
    right:8px;
    display: flex;
    align-items: center;
    justify-content: center;
    width: 20px;
    height: 20px;
    border-radius: 50%;
    background: rgba(255, 255, 255, 0.1);
    border: none;
    color: #ffffff;
    cursor: pointer;
  }

  .search-input-wrap .visual-toggle {
    height: 30px;
    padding: 0 9px;
    white-space: nowrap;
    font-size: 12px;
    border-radius: calc(var(--radius-md) - 4px);
  }
  .late-filter.active, .search-input-wrap .visual-toggle:is(:hover, [aria-expanded="true"]) {
    background: color-mix(in srgb, var(--accent-yellow) 13%, var(--bg-input));
    border-color: color-mix(in srgb, var(--accent-yellow) 45%, var(--border-medium));
    color: var(--accent-yellow);
  }

  .quick-chips-row {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
    grid-area: chips;
    justify-content: flex-end;
  }

  .filter-chip {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 5px 10px;
    background: #181822;
    height: 40px;
    border: 1px solid var(--border-medium);
    border-radius: var(--radius-sm);
    color: var(--text-secondary);
    font-size: var(--type-support);
    font-weight: 500;
    cursor: pointer;
    transition: color var(--transition-fast), background-color var(--transition-fast), border-color var(--transition-fast), box-shadow var(--transition-fast);
  }

  .filter-chip:hover {
    color: #ffffff;
    border-color: var(--border-medium);
    background: #20202d;
  }

  .filter-chip.active {
    font-weight: 700;
    box-shadow: 0 2px 8px rgba(0, 0, 0, 0.4);
  }

  .search-input-wrap .visual-toggle.active {
    background: var(--accent-yellow);
    border-color: var(--accent-yellow);
    color: #09090b;
    box-shadow: none;
  }

  .filter-chip.chip-location.active {
    background: rgba(16, 185, 129, 0.16);
    border-color: #10b981;
    color: #34d399;
    box-shadow: 0 2px 10px rgba(16, 185, 129, 0.25);
  }

  .filter-chip.chip-video.active {
    background: rgba(236, 72, 153, 0.16);
    border-color: #ec4899;
    color: #f472b6;
    box-shadow: 0 2px 10px rgba(236, 72, 153, 0.25);
  }

  .filter-chip.chip-bts.active {
    background: rgba(245, 158, 11, 0.16);
    border-color: #f59e0b;
    color: #fbbf24;
    box-shadow: 0 2px 10px rgba(245, 158, 11, 0.25);
  }

  .filter-chip.chip-captions.active {
    background: rgba(56, 189, 248, 0.16);
    border-color: #38bdf8;
    color: #38bdf8;
    box-shadow: 0 2px 10px rgba(56, 189, 248, 0.25);
  }

  .filter-chip.advanced-toggle.active {
    background: rgba(139, 92, 246, 0.18);
    border-color: #8b5cf6;
    color: #a78bfa;
    box-shadow: 0 2px 10px rgba(139, 92, 246, 0.25);
  }

  .chips-divider {
    width: 1px;
    height: 20px;
    background: var(--border-subtle);
    margin: 0 2px;
  }

  .chip-count-badge, .item-count-badge, .group-total-badge, .item-count {
    flex: none;
    font-size: var(--type-caption);
    font-weight: 500;
    padding: 1px 6px;
    border-radius: var(--radius-full);
    background: rgba(255, 255, 255, 0.065);
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
  }
  .filter-chip.active .chip-count-badge, .popover-item.active[aria-pressed] .item-count-badge,
  .popover-item.selected .item-count, .city-group:has(.sub-item.active) .group-total-badge {
    background: rgba(56, 189, 248, 0.13);
    color: #a3ddff;
  }

  .reset-chip {
    background: rgba(244, 63, 94, 0.12);
    border-color: rgba(244, 63, 94, 0.4);
    color: #fda4af;
  }

  .reset-chip:hover {
    background: #f43f5e;
    color: #ffffff;
    border-color: #f43f5e;
    box-shadow: 0 2px 10px rgba(244, 63, 94, 0.4);
  }

  .count-pill {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 5px 12px;
    background: #181824;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-full);
    font-size: var(--type-support);
    margin-left: auto;
    transition: color 0.2s ease, background-color 0.2s ease, border-color 0.2s ease, box-shadow 0.2s ease;
  }

  .count-pill.is-active-filter {
    background: rgba(56, 189, 248, 0.1);
    border-color: rgba(56, 189, 248, 0.5);
    color: #38bdf8;
    box-shadow: 0 2px 10px rgba(56, 189, 248, 0.2);
  }

  .count-bold {
    color: #ffffff;
    font-weight: 700;
  }

  .advanced-filter-drawer {
    display: grid;
    gap: 12px;
    position: absolute;
    inset: calc(100% + 6px) 0 auto;
    padding: 12px 14px;
    background: var(--bg-card);
    border: 1px solid var(--border-medium);
    border-radius: var(--radius-lg);
    box-shadow: 0 12px 28px #0008;
  }
  .place-date-row, .social-row {
    display: flex;
    flex-wrap: wrap;
    gap: 10px 12px;
  }
  .custom-select-group { min-width: 0; flex: 1 1 132px; }
  .place-date-row .custom-select-group:first-child,
  .social-row .custom-select-group:first-child { flex-grow: 1.5; }
  .place-date-row .custom-select-group:nth-child(2) { flex-grow: 1.7; }
  .place-date-row .custom-select-group:nth-last-child(2) { flex-grow: .7; }
  .social-row .custom-select-group:last-child { flex-grow: 1.2; }

  @media (max-width: 840px) {
    .advanced-filter-drawer { padding: 10px; gap: 8px; }
    .place-date-row, .social-row { gap: 6px; }
    .custom-select-group { flex-basis: 110px; }
    .advanced-filter-drawer .custom-select-trigger { padding-inline: 6px; }
    .custom-select-group:has(.clear-one) .custom-select-label {
      margin-right: 44px;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }
  }


  .custom-select-group {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .custom-select-label {
    font-size: var(--type-caption);
    font-weight: 700;
    color: var(--text-muted);
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }

  .custom-select-trigger {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    height: 40px;
    padding: 0 12px;
    background: #09090e;
    border: 1px solid var(--border-medium);
    border-radius: var(--radius-sm);
    color: #ffffff;
    font-size: var(--type-support);
    cursor: pointer;
    transition: color 0.15s ease, background-color 0.15s ease, border-color 0.15s ease, box-shadow 0.15s ease;
    width: 100%;
    text-align: left;
  }

  .custom-select-trigger:hover {
    background: #14141c;
    border-color: var(--border-strong);
  }

  .custom-select-trigger.is-selected {
    background: rgba(56, 189, 248, 0.08);
    border-color: #38bdf8;
    color: #38bdf8;
    font-weight: 600;
    box-shadow: 0 2px 8px rgba(56, 189, 248, 0.18);
  }

  .trigger-left-content {
    display: flex;
    align-items: center;
    gap: 6px;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    flex: 1;
  }

  .trigger-label-text {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .filter-bar-container :global(.chevron-arrow.rotated) { transform: rotate(180deg); }
  :global(.chevron-arrow) {
    color: var(--text-muted);
    flex-shrink: 0;
    transition: transform 0.15s ease;
  }

  /* Custom Popover Glass Menu */
  .custom-popover-menu {
    position: absolute;
    top: calc(100% + 4px);
    left: 0;
    width: min(90vw, clamp(320px, 26vw, 440px));
    background: #12121a;
    border: 1px solid rgba(255, 255, 255, 0.12);
    border-radius: var(--radius-md);
    box-shadow: 0 12px 32px rgba(0, 0, 0, 0.85);
    padding: 6px;
    z-index: 120;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .custom-popover-menu, .popover-menu {
    scrollbar-gutter: stable;
    box-sizing: border-box;
    overflow-y: auto;
    overscroll-behavior: contain;
  }
  .custom-popover-menu > *, .popover-menu > * { flex-shrink: 0; }
  .custom-popover-menu { --tools-height:44px; }
  .custom-popover-menu:has(.option-search) { scroll-padding-top:var(--tools-height); }
  .custom-popover-menu:has(.city-group) { scroll-padding-top:calc(var(--tools-height) + 32px); }
  .option-search {
    height:var(--tools-height);
    box-sizing:border-box;
    font-size: var(--type-control);
    color:var(--text-secondary);
    position: sticky;
    top: -6px;
    z-index: 2;
    background: #12121a;
    padding: 10px;
    display: flex;
    align-items: center;
    gap: 10px;
    border-bottom: 1px solid var(--border-medium);
  }
  .order {
    display:flex; flex:none; margin-left:auto; padding:2px; gap:2px;
    border-radius:8px; background:var(--bg-input);
  }
  .order button {
    display:grid; place-items:center; width:30px; height:26px; border-radius:6px;
    color:var(--text-secondary); cursor:pointer;
  }
  .order button:hover { color:var(--text-main); }
  .order button[aria-pressed=true] { color:#9cdbff; background:#38bdf823; }
  .order button:focus-visible { outline:2px solid #90d5fa; outline-offset:-2px; }
  .option-search input {
    min-width:0;
    width: 100%;
    background: transparent;
    color: white;
    border: 0;
    font-size: 14px;
    outline: none;
  }
  .option-search:focus-within { border-color: #38bdf8; }
  .no-options { padding: 14px; color: var(--text-muted); }
  .custom-popover-menu .popover-item, .popover-menu .popover-item {
    min-height: 38px;
    font-size: var(--type-control);
  }


  .popover-item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 6px 10px;
    background: transparent;
    border: none;
    border-radius: var(--radius-sm);
    color: #f4f4f5;
    font-size: var(--type-support);
    cursor: pointer;
    text-align: left;
    transition: color 0.12s ease, background-color 0.12s ease, border-color 0.12s ease, box-shadow 0.12s ease;
    width: 100%;
  }

  .popover-item:hover:not(:disabled) {
    background: rgba(255, 255, 255, 0.08);
    color: #ffffff;
  }

  .popover-item.active {
    background: rgba(56, 189, 248, 0.15);
    color: #38bdf8;
    font-weight: 700;
  }

  .popover-item:disabled {
    opacity: 0.28;
    cursor: not-allowed;
    pointer-events: none;
    filter: grayscale(80%);
  }

  .popover-item.sub-item {
    padding-left: 18px;
  }

  .popover-item-left :global(svg) { flex-shrink: 0; }
  .popover-item-left {
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 6px;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .popover-item-title {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .item-count-badge { margin-left: auto; }

  .city-group { display:flex; flex-direction:column; gap:2px; }
  .popover-group-header {
    position:sticky;
    top:calc(var(--tools-height) - 6px);
    z-index:1;
    background:#191921;
    box-shadow:0 1px var(--border-subtle);
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 8px 10px 4px 8px;
    font-size: var(--type-caption);
    font-weight: 700;
    color: #a1a1aa;
    text-transform: uppercase;
    letter-spacing: 0.03em;
    border-top: 1px solid rgba(255, 255, 255, 0.06);
    margin-top: 4px;
  }

  .group-country-name {
    flex: 1;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .group-total-badge {
    font-size: 10px;
    color: var(--text-muted);
  }

  .popover-divider {
    height: 1px;
    background: rgba(255, 255, 255, 0.06);
    margin: 4px 0;
  }

  .popover-anchor {
    position: relative;
    display: inline-flex;
  }

  :global(.chip-caret) {
    opacity: 0.6;
    margin-left: -2px;
  }

  .chip-clear-x {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 14px;
    height: 14px;
    border-radius: 50%;
    background: rgba(255, 255, 255, 0.2);
    border: none;
    color: inherit;
    cursor: pointer;
    margin-left: 3px;
    padding: 0;
    transition: background 0.15s ease, transform 0.15s ease;
  }

  .chip-clear-x:hover {
    background: rgba(255, 255, 255, 0.4);
    transform: scale(1.1);
  }

  .filter-chip.is-exclude {
    background: rgba(245, 158, 11, 0.16) !important;
    border-color: #f59e0b !important;
    color: #fbbf24 !important;
    box-shadow: 0 2px 10px rgba(245, 158, 11, 0.25) !important;
  }

  .popover-menu {
    position: absolute;
    top: calc(100% + 6px);
    left: 0;
    z-index: 100;
    width: min(90vw, clamp(260px, 20vw, 340px));
    background: #14141e;
    border: 1px solid var(--border-medium);
    border-radius: 10px;
    padding: 5px;
    box-shadow: 0 10px 25px rgba(0, 0, 0, 0.6), 0 0 0 1px rgba(255, 255, 255, 0.05);
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .popover-item {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 10px;
    border-radius: 6px;
    background: transparent;
    border: none;
    color: var(--text-secondary);
    font-size: var(--type-support);
    cursor: pointer;
    text-align: left;
    width: 100%;
    transition: color 0.15s ease, background-color 0.15s ease, border-color 0.15s ease, box-shadow 0.15s ease;
  }

  .popover-item:hover {
    background: rgba(255, 255, 255, 0.08);
    color: #ffffff;
  }

  .popover-item.selected {
    background: rgba(255, 230, 0, 0.12);
    color: #ffe600;
    font-weight: 600;
  }

  .radio-circle {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    border: 1.5px solid var(--text-muted);
    transition: color 0.15s ease, background-color 0.15s ease, border-color 0.15s ease, box-shadow 0.15s ease;
    flex-shrink: 0;
  }

  .popover-item.selected .radio-circle {
    border-color: #ffe600;
    background: #ffe600;
  }

  .item-text {
    flex: 1;
    white-space: nowrap;
  }

  .popover-item.multi-option { justify-content: flex-start; padding-block: 8px; }
  .choice-mark {
    display: grid;
    place-items: center;
    width: 15px;
    height: 15px;
    flex: none;
    border-radius: 4px;
    border: 1px solid var(--border-medium);
  }
  .active .choice-mark { color: #09111a; background: #81d2ff; border-color: transparent; }
  .clear-one { display:flex; align-items:center; gap:4px; position:absolute; right:0; top:-3px; color:#97d9ff; cursor:pointer; font-size: var(--type-caption); padding:2px }
  .clear-one:hover { color:white }
  .custom-select-label { min-height:16px }

</style>
