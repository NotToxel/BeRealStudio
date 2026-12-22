<script lang="ts">
  import { currentView } from '$lib/stores';
  import { mainPost } from '../../lib/memoryDays';
  import NavigationState from '$components/NavigationState.svelte';
  import { DropdownMenu } from 'bits-ui';
  import {
    explorerData,
    activeExplorerView,
    calendarCurrentMonth,
    memoriesByDate,
    rawMemoriesByDate,
    openFeedAt,
    showMemoryOnMap,
    openContextMenu,
    activeFeedMemory,
    explorerFilterCounts,
    activeFilterCount,
    resetFilters,
    showMemoryDebugBadges,
    memoryHeaderSettings,
    memoryWeekday,
    formatMemoryCaptureTime,
    formatMemoryLocation,
    isLateBeReal,
    selectedMemoryIds,
    selectedCount,
    lastSelectedCalendarDate,
    toggleMemorySelection,
    selectMemoryRange,
    selectCalendarDateRange,
    getDatesBetween,
    toggleMonthSelection,
    toggleDateSelection,
    selectAllFiltered,
    clearSelection,
    filteredMemories,
    visualQuery,
    explorerFilter,
  } from '$lib/memoriesStore';
  import ReactionStack from './ReactionStack.svelte';
  import SocialAvatar from './SocialAvatar.svelte';
  import { details, libraryOwner, socialFilter, stamp } from '$lib/morphe';
  import DualCameraFrame from './DualCameraFrame.svelte';
  import type { ExplorerMemory } from '$lib/types';
  import ChevronLeft from 'lucide-svelte/icons/chevron-left';
  import ChevronRight from 'lucide-svelte/icons/chevron-right';
  import ChevronDown from 'lucide-svelte/icons/chevron-down';
  import CalendarIcon from 'lucide-svelte/icons/calendar';
  import Sparkles from 'lucide-svelte/icons/sparkles';
  import RotateCcw from 'lucide-svelte/icons/rotate-ccw';
  import MapPin from 'lucide-svelte/icons/map-pin';
  import Clock from 'lucide-svelte/icons/clock';
  import Film from 'lucide-svelte/icons/film';
  import MessageSquare from 'lucide-svelte/icons/message-square';
  import Check from 'lucide-svelte/icons/check';
  import LocateFixed from 'lucide-svelte/icons/locate-fixed';
  import PanelRight from 'lucide-svelte/icons/panel-right';

  const weekdays = ['MON', 'TUE', 'WED', 'THU', 'FRI', 'SAT', 'SUN'];
  const monthNames = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];

  let isPickerOpen = false;
  let isSelectionMenuOpen = false;
  let workspaceWidth = 0;
  let selectedDate: string | null = null;
  let selectedPreviewId: string | null = null;
  let dayPreviewEnabled = true;
  $: canShowDayPreview = workspaceWidth >= 1310;
  $: showDayPreview = canShowDayPreview && dayPreviewEnabled;

  // Parse active month key "YYYY-MM"
  $: yearMonth = $calendarCurrentMonth || ($explorerData?.uniqueMonths && $explorerData.uniqueMonths.length > 0 ? $explorerData.uniqueMonths[$explorerData.uniqueMonths.length - 1] : '2024-08');
  $: currentYear = parseInt(yearMonth.slice(0, 4), 10) || new Date().getFullYear();
  $: currentMonthNum = parseInt(yearMonth.slice(5, 7), 10) || (new Date().getMonth() + 1); // 1-12

  // Selected year inside picker popover
  let pickerYear = 2024;
  $: if (currentYear) pickerYear = currentYear;

  // Month Title e.g. "August 2024"
  $: monthTitle = (() => {
    try {
      const d = new Date(currentYear, currentMonthNum - 1, 1);
      return d.toLocaleDateString('en-US', { month: 'long', year: 'numeric' });
    } catch {
      return yearMonth;
    }
  })();

  // Days in current month
  $: daysInMonth = new Date(currentYear, currentMonthNum, 0).getDate();

  // First day of month weekday offset (0 = Monday, 6 = Sunday)
  $: startDayOffset = (() => {
    const firstDay = new Date(currentYear, currentMonthNum - 1, 1).getDay();
    // JS getDay(): 0 = Sunday, 1 = Monday. We want Monday = 0
    return firstDay === 0 ? 6 : firstDay - 1;
  })();

  const weekCount = 6;
  $: previousMonthDays = new Date(currentYear, currentMonthNum - 1, 0).getDate();

  // Available months & years from dataset
  $: availableMonths = $explorerData?.uniqueMonths ?? [];
  $: uniqueYears = $explorerData?.uniqueYears ?? [currentYear];
  $: availableYears = [...new Set(availableMonths.map((m) => parseInt(m.slice(0, 4), 10)))].sort((a, b) => a - b);
  $: hasPrevYear = availableYears.some((y) => y < pickerYear);
  $: hasNextYear = availableYears.some((y) => y > pickerYear);
  $: currentMonthIdx = availableMonths.indexOf(yearMonth);
  $: hasPrevMonth = currentMonthIdx > 0;
  $: hasNextMonth = currentMonthIdx < availableMonths.length - 1;

  $: activeFilters = $activeFilterCount;
  $: isFiltering = activeFilters > 0;

  // All dates with matching memories across the entire archive sorted chronologically
  $: allMatchingDates = (() => {
    const dates: string[] = [];
    for (const [dateStr, posts] of $memoriesByDate.entries()) {
      if (posts.length > 0) {
        dates.push(dateStr);
      }
    }
    dates.sort();
    return dates;
  })();

  // When filters change and current month has 0 matches, automatically jump to the latest matching month
  let lastFilterKey = '';
  $: filterKey = JSON.stringify([$visualQuery !== null, $explorerFilter, $socialFilter]);

  $: if (!isFiltering) lastFilterKey = '';
  $: if (isFiltering && allMatchingDates.length && filterKey !== lastFilterKey) {
    lastFilterKey = filterKey;
    if (allMatchingDates.length > 0) {
      const currentMonthHasMatch = allMatchingDates.some((d) => d.startsWith(yearMonth));
      if (!currentMonthHasMatch) {
        const latestMatchingDate = allMatchingDates[allMatchingDates.length - 1];
        const targetMonth = latestMatchingDate.slice(0, 7);
        calendarCurrentMonth.set(targetMonth);
      }
    }
  }

  let calendarContainerEl: HTMLElement | null = null;
  let calendarHeaderEl: HTMLDivElement;
  let calendarWorkspaceEl: HTMLDivElement;
  let lateTooltip: { x: number; y: number; below: boolean; detail: string } | null = null;

  $: if (yearMonth && calendarContainerEl) {
    calendarContainerEl.scrollTop = 0;
    cardDate = null;
    lateTooltip = null;
  }

  function fitMonthPicker(panel: HTMLElement) {
    const container = calendarContainerEl;
    if (!container) return;
    function fit() {
      const bounds = container!.getBoundingClientRect();
      const top = panel.getBoundingClientRect().top;
      panel.style.maxHeight = Math.max(0, Math.min(bounds.bottom, window.innerHeight) - top - 12) + 'px';
    }
    const observer = new ResizeObserver(fit);
    observer.observe(container);
    observer.observe(calendarHeaderEl);
    fit();
    return { destroy: () => observer.disconnect() };
  }

  let cardDate: string | null = null;
  $: if ($details || $activeFeedMemory || $activeExplorerView !== 'calendar' || isPickerOpen || isSelectionMenuOpen) {
    cardDate = null;
    lateTooltip = null;
  }

  function repositionCard() {
    lateTooltip = null;
    if (!cardDate) return;
    const cell = document.getElementById('calendar-day-' + cardDate);
    if (cell && cell.matches(':hover, :focus-within')) placeDayCard(cell, cardDate);
    else cardDate = null;
  }

  function placeDayCard(cell: HTMLElement, date: string) {
    if ($details || $activeFeedMemory || isPickerOpen || isSelectionMenuOpen) return;
    cardDate = date;
    const card = cell.querySelector<HTMLElement>('.calendar-day-hover-card');
    const header = cell.closest('.calendar-view-container')?.querySelector('.weekdays-grid');
    if (!card || !header || !calendarContainerEl) return;
    const tile = cell.getBoundingClientRect();
    const bounds = calendarContainerEl.getBoundingClientRect();
    const top = header.getBoundingClientRect().bottom + 6;
    const bottom = bounds.top + calendarContainerEl.clientHeight - 6;
    const left = bounds.left + calendarContainerEl.clientLeft + 6;
    const right = left + calendarContainerEl.clientWidth - 12;
    const gap = 8;
    card.style.maxWidth = Math.max(0, right - left) + 'px';
    card.style.maxHeight = Math.max(0, bottom - top) + 'px';
    const { offsetWidth: width, offsetHeight: height } = card;
    const above = tile.top - top >= height + gap;
    const beside = !above && bottom - tile.bottom < height + gap;
    const toRight = right - tile.right > tile.left - left;
    const x = beside
      ? toRight ? tile.right + gap : tile.left - width - gap
      : tile.left + (tile.width - width) / 2;
    const y = beside
      ? tile.top + (tile.height - height) / 2
      : above ? tile.top - height - gap : tile.bottom + gap;
    card.style.left = Math.max(left, Math.min(right - width, x)) - tile.left + 'px';
    card.style.top = Math.max(top, Math.min(bottom - height, y)) - tile.top + 'px';
    card.dataset.side = beside ? (toRight ? 'right' : 'left') : above ? 'above' : 'below';
  }

  function showLateTooltip(anchor: Element | null, memory: ExplorerMemory) {
    if (!anchor || !calendarWorkspaceEl) return;
    const badge = anchor.getBoundingClientRect();
    const workspace = calendarWorkspaceEl.getBoundingClientRect();
    const y = badge.top - workspace.top;
    lateTooltip = {
      x: Math.max(98, Math.min(workspace.width - 98, badge.left + badge.width / 2 - workspace.left)),
      y: y < 70 ? badge.bottom - workspace.top + 8 : y - 8,
      below: y < 70,
      detail: memory.lateExact || memory.lateDuration || 'Posted after BeReal alert',
    };
  }

  let focusedMatchingDate: string | null = null;
  let focusedDateTimer: any = null;

  function jumpToNextMatchingPost() {
    if (allMatchingDates.length === 0) return;
    const currentRef = matchingNavigationDate ?? `${yearMonth}-00`;
    const targetDate = allMatchingDates.find((date) => date > currentRef) ?? allMatchingDates[0];
    jumpToSpecificDate(targetDate);
  }

  function jumpToPrevMatchingPost() {
    if (allMatchingDates.length === 0) return;
    const currentRef = matchingNavigationDate ?? `${yearMonth}-32`;
    const firstDateAtOrAfter = allMatchingDates.findIndex((date) => date >= currentRef);
    const targetDate = firstDateAtOrAfter > 0 ? allMatchingDates[firstDateAtOrAfter - 1] : allMatchingDates[allMatchingDates.length - 1];
    jumpToSpecificDate(targetDate);
  }

  function jumpToSpecificDate(targetDate: string) {
    const targetMonth = targetDate.slice(0, 7);
    if (targetMonth !== yearMonth) {
      calendarCurrentMonth.set(targetMonth);
    }
    if (targetDate !== previewDate) selectedPreviewId = null;
    selectedDate = targetDate;
    focusedMatchingDate = targetDate;
    clearTimeout(focusedDateTimer);
    focusedDateTimer = setTimeout(() => {
      focusedMatchingDate = null;
    }, 3200);

    setTimeout(() => {
      const el = document.getElementById(`calendar-day-${targetDate}`);
      if (el && calendarContainerEl) {
        const containerRect = calendarContainerEl.getBoundingClientRect();
        const elRect = el.getBoundingClientRect();
        const stickyHeight = getComputedStyle(calendarHeaderEl).position === 'sticky' ? calendarHeaderEl.offsetHeight : 0;
        const top = calendarContainerEl.scrollTop + elRect.top - containerRect.top - stickyHeight - 8;
        const left = calendarContainerEl.scrollLeft + Math.min(0, elRect.left - containerRect.left - 8)
          + Math.max(0, elRect.right - containerRect.left - calendarContainerEl.clientWidth + 8);
        calendarContainerEl.scrollTo({ top, left, behavior: 'smooth' });
      }
    }, 60);
  }

  // Month matching statistics
  $: monthStats = (() => {
    let totalInMonth = 0;
    let matchInMonth = 0;
    for (let day = 1; day <= daysInMonth; day++) {
      const dStr = `${currentYear}-${String(currentMonthNum).padStart(2, '0')}-${String(day).padStart(2, '0')}`;
      const raw = $rawMemoriesByDate.get(dStr) || [];
      const match = $memoriesByDate.get(dStr) || [];
      if (raw.length > 0) totalInMonth += raw.length;
      if (match.length > 0) matchInMonth += match.length;
    }
    return { total: totalInMonth, matches: matchInMonth };
  })();

  function prevMonth() {
    if (hasPrevMonth) {
      calendarCurrentMonth.set(availableMonths[currentMonthIdx - 1]);
    }
  }

  function nextMonth() {
    if (hasNextMonth) {
      calendarCurrentMonth.set(availableMonths[currentMonthIdx + 1]);
    }
  }

  function selectMonthFromPicker(mIdx: number) {
    const targetMonthKey = `${pickerYear}-${String(mIdx + 1).padStart(2, '0')}`;
    if (!availableMonths.includes(targetMonthKey)) return;
    calendarCurrentMonth.set(targetMonthKey);
    isPickerOpen = false;
  }

  function jumpToLatestMonth() {
    if (availableMonths.length > 0) {
      calendarCurrentMonth.set(availableMonths[availableMonths.length - 1]);
    }
    isPickerOpen = false;
  }

  function getMonthPosts(byDate: Map<string, ExplorerMemory[]>, month: string) {
    return [...byDate.entries()].flatMap(([date, posts]) => date.startsWith(month) ? posts : []);
  }

  $: monthMemories = getMonthPosts($rawMemoriesByDate, yearMonth);
  $: matchingMonthMemories = getMonthPosts($memoriesByDate, yearMonth);
  $: hasSeparateMatchingScope = isFiltering && matchingMonthMemories.length > 0 && matchingMonthMemories.length < monthMemories.length;
  $: if (!hasSeparateMatchingScope) isSelectionMenuOpen = false;
  $: selectionScope = isFiltering ? matchingMonthMemories : monthMemories;
  $: allInScopeSelected = selectionScope.length > 0 && selectionScope.every(post => $selectedMemoryIds.has(post.id));

  $: defaultPreviewDate = [...$memoriesByDate.keys()].filter((date) => date.startsWith(yearMonth)).sort().at(-1);
  $: previewDate = selectedDate?.startsWith(yearMonth) && $rawMemoriesByDate.has(selectedDate)
    ? selectedDate
    : defaultPreviewDate;
  $: matchingNavigationDate = selectedDate?.startsWith(yearMonth) ? selectedDate : showDayPreview ? previewDate : undefined;
  $: matchedDayPosts = previewDate ? $memoriesByDate.get(previewDate) : undefined;
  $: previewPosts = matchedDayPosts?.length ? matchedDayPosts : (previewDate && $rawMemoriesByDate.get(previewDate)) || [];
  $: previewMemory = previewPosts.find((memory) => memory.id === selectedPreviewId) ?? previewPosts[0];
  $: previewComments = showDayPreview && $memoryHeaderSettings.showInteractions && previewMemory?.social
    ? [...previewMemory.social.comments].sort((a,b) => Date.parse(a.postedAt) - Date.parse(b.postedAt)) : [];
  $: previewLocation = previewMemory && $memoryHeaderSettings.showLocation
    ? formatMemoryLocation(previewMemory, $memoryHeaderSettings) || (previewMemory.location ? 'Show on map' : '')
    : '';
  $: previewIndex = previewPosts.findIndex((memory) => memory.id === previewMemory?.id);
  $: previewColumns = previewPosts.length <= 5 ? previewPosts.length : Math.min(5, Math.ceil(previewPosts.length / 2));
  $: previewTimeCounts = previewPosts.reduce((counts, memory) => {
    counts.set(memory.timeFormatted, (counts.get(memory.timeFormatted) ?? 0) + 1);
    return counts;
  }, new Map<string, number>());

  function cycleDayPreview() {
    if (previewPosts.length < 2) return;
    const nextIndex = (previewIndex + 1) % previewPosts.length;
    selectedPreviewId = previewPosts[nextIndex].id;
  }

  let isShiftHeld = false;
  let hoveredDateStr: string | null = null;

  $: previewRange = (() => {
    if (!isShiftHeld || !hoveredDateStr || !$lastSelectedCalendarDate) {
      return { dates: new Set<string>(), isDeselect: false, count: 0 };
    }
    const dateList = getDatesBetween($lastSelectedCalendarDate, hoveredDateStr);
    const dateSet = new Set(dateList);

    // Check if all memories in this range are selected -> isDeselect preview!
    const rangeMemories: any[] = [];
    for (const d of dateList) {
      const posts = isFiltering ? ($memoriesByDate.get(d) || []) : ($memoriesByDate.get(d) || $rawMemoriesByDate.get(d) || []);
      for (const p of posts) rangeMemories.push(p);
    }
    const isDeselect = rangeMemories.length > 0 && rangeMemories.every((m) => $selectedMemoryIds.has(m.id));

    return { dates: dateSet, isDeselect, count: rangeMemories.length };
  })();

  function handleDayCardClick(memory: ExplorerMemory, posts: ExplorerMemory[], dateStr: string, e: MouseEvent | KeyboardEvent) {
    if (e.target instanceof Element && e.target.closest('button')) return;
    if (e.ctrlKey || e.metaKey) {
      e.preventDefault();
      e.stopPropagation();
      toggleDateSelection(dateStr, posts);
      return;
    }
    if (e.shiftKey) {
      e.preventDefault();
      e.stopPropagation();
      selectCalendarDateRange(dateStr, isFiltering ? $memoriesByDate : ($memoriesByDate.size > 0 ? $memoriesByDate : $rawMemoriesByDate), isFiltering ? undefined : $rawMemoriesByDate);
      return;
    }
    e.preventDefault();
    if (showDayPreview) {
      selectedDate = dateStr;
      if (dateStr === previewDate) {
        cycleDayPreview();
      } else {
        selectedPreviewId = memory.id;
      }
    } else {
      openFeedAt(memory);
    }
  }

  function handleDayCheckboxClick(dateStr: string, posts: ExplorerMemory[], e: MouseEvent) {
    e.stopPropagation();
    if (e.shiftKey) {
      selectCalendarDateRange(dateStr, isFiltering ? $memoriesByDate : ($memoriesByDate.size > 0 ? $memoriesByDate : $rawMemoriesByDate), isFiltering ? undefined : $rawMemoriesByDate);
    } else {
      toggleDateSelection(dateStr, posts);
    }
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Shift') {
      isShiftHeld = true;
    }
    if ($currentView !== 'memories' || $activeExplorerView !== 'calendar' || $details || $activeFeedMemory || isSelectionMenuOpen || e.defaultPrevented) return;
    if (e.key === 'Escape' && cardDate) {
      cardDate = null;
      lateTooltip = null;
      return;
    }
    const tag = (e.target as HTMLElement)?.tagName?.toLowerCase();
    if (tag === 'input' || tag === 'textarea' || tag === 'select') return;

    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'a') {
      e.preventDefault();
      selectAllFiltered($filteredMemories);
      return;
    }
    if (e.key === 'Escape' && $selectedCount > 0) {
      e.preventDefault();
      clearSelection();
      return;
    }

    if (e.key === 'ArrowLeft') {
      if (hasPrevMonth) {
        e.preventDefault();
        prevMonth();
      }
    } else if (e.key === 'ArrowRight') {
      if (hasNextMonth) {
        e.preventDefault();
        nextMonth();
      }
    }
  }

  function handleKeyup(e: KeyboardEvent) {
    if (e.key === 'Shift') {
      isShiftHeld = false;
      hoveredDateStr = null;
    }
  }
</script>

<NavigationState record={false} name="calendar-picker" bind:value={isPickerOpen} initial={false} layer={true} />
<NavigationState record={false} group="calendar-picker" name="calendar-picker-year" bind:value={pickerYear} initial={2024} layer={false} />
<NavigationState record={false} name="calendar-selection-menu" bind:value={isSelectionMenuOpen} />

<svelte:window
  on:keydown={handleKeydown}
  on:keyup={handleKeyup}
  on:resize={repositionCard}
  on:blur={() => { isShiftHeld = false; hoveredDateStr = null; cardDate = null; }}
/>

<div class="calendar-workspace" bind:this={calendarWorkspaceEl} bind:clientWidth={workspaceWidth}>
{#snippet monthSelection(posts: ExplorerMemory[], scope: string)}
  {@const allSelected = posts.length > 0 && posts.every(post => $selectedMemoryIds.has(post.id))}
  {@const label = `${allSelected ? 'Deselect' : 'Select'} ${scope}`}
  <DropdownMenu.Item
    class="calendar-selection-item"
    disabled={posts.length === 0}
    textValue={label}
    onSelect={() => toggleMonthSelection(yearMonth, posts)}
  >
    <span>{label}</span>
    <span class="calendar-selection-count" aria-label={`${posts.length} memories`}>{posts.length}</span>
  </DropdownMenu.Item>
{/snippet}

<div class="calendar-layout" class:with-day-preview={showDayPreview}>
<div
  class="calendar-view-container"
  class:has-selection={$selectedCount > 0}
  bind:this={calendarContainerEl}
  on:scroll={repositionCard}
  data-navigation-scroll="calendar"
>
  <!-- Sticky Top Header containing BOTH Month Navigation and Weekday Headers in a solid opaque header -->
  <div class="calendar-sticky-topbar" bind:this={calendarHeaderEl}>
    <!-- Month Switcher Header with Centered Nav Cluster -->
    <div class="calendar-header-bar">
      <div class="calendar-nav-cluster">
        <button
          type="button"
          class="month-nav-btn prev-btn"
          disabled={!hasPrevMonth}
          on:click={prevMonth}
          title="Previous Month (or scroll up)"
          aria-label="Previous month"
        >
          <ChevronLeft size={16} />
        </button>

        <div class="month-title-group">
          <button
            type="button"
            class="month-picker-trigger-btn"
            class:is-active={isPickerOpen}
            on:click={() => (isPickerOpen = !isPickerOpen)}
            title="Click to open Month & Year picker"
            aria-expanded={isPickerOpen}
          >
            <CalendarIcon size={16} class="text-sky-400" />
            <span class="month-title-text">{monthTitle}</span>
            <ChevronDown size={14} class="picker-chevron {isPickerOpen ? 'rotate-180' : ''}" />
          </button>

          <!-- Rich Month / Year Popover -->
          {#if isPickerOpen}
            <div class="month-picker-popover" use:fitMonthPicker>
              <div class="picker-year-row">
                <button
                  type="button"
                  class="picker-nav-btn"
                  disabled={!hasPrevYear}
                  on:click={() => hasPrevYear && pickerYear--}
                  title={hasPrevYear ? "Previous Year" : "No memories in earlier years"}
                >
                  <ChevronLeft size={14} />
                </button>
                <span class="picker-year-title">{pickerYear}</span>
                <button
                  type="button"
                  class="picker-nav-btn"
                  disabled={!hasNextYear}
                  on:click={() => hasNextYear && pickerYear++}
                  title={hasNextYear ? "Next Year" : "No memories in later years"}
                >
                  <ChevronRight size={14} />
                </button>
              </div>

              <div class="picker-months-grid">
                {#each monthNames as mName, mIdx}
                  {@const mKey = `${pickerYear}-${String(mIdx + 1).padStart(2, '0')}`}
                  {@const isCurrent = mKey === yearMonth}
                  {@const hasData = availableMonths.includes(mKey)}
                  {@const cnt = $explorerFilterCounts?.byMonth.get(mKey) || 0}

                  <button
                    type="button"
                    class="picker-month-btn"
                    class:is-selected={isCurrent}
                    class:has-memories={hasData}
                    disabled={!hasData}
                    on:click={() => hasData && selectMonthFromPicker(mIdx)}
                    title={hasData ? `${mName} ${pickerYear}: ${cnt} BeReals` : `No memories in ${mName} ${pickerYear}`}
                  >
                    <span class="month-name-text">{mName}</span>
                    {#if cnt > 0}
                      <span class="month-count-tag">{cnt}</span>
                    {:else if hasData}
                      <span class="month-data-dot"></span>
                    {/if}
                  </button>
                {/each}
              </div>

              <div class="picker-footer-row">
                <button
                  type="button"
                  class="picker-today-btn"
                  on:click={jumpToLatestMonth}
                >
                  <Sparkles size={12} class="text-amber-400" />
                  <span>Latest month</span>
                </button>
              </div>
            </div>
          {/if}
        </div>

        <button
          type="button"
          class="month-nav-btn next-btn"
          disabled={!hasNextMonth}
          on:click={nextMonth}
          title="Next Month (Right arrow)"
          aria-label="Next month"
        >
          <ChevronRight size={16} />
        </button>
      </div>

      <div class="calendar-header-actions">
        <div class="calendar-match-tools" class:is-hidden={!isFiltering}>
          <span class="calendar-match-count" role="status">
            {#if allMatchingDates.length === 0}
              No matching days
            {:else}
              <strong>{allMatchingDates.length}</strong> matching {allMatchingDates.length === 1 ? 'day' : 'days'}
            {/if}
          </span>

          {#if allMatchingDates.length === 1}
            <div class="calendar-match-navigation">
              <button
                type="button"
                on:click={() => jumpToSpecificDate(allMatchingDates[0])}
                title="Go to matching day"
                aria-label="Go to matching day"
              >
                <LocateFixed size={15} aria-hidden="true" />
              </button>
            </div>
          {:else if allMatchingDates.length > 1}
            <div class="calendar-match-navigation" role="group" aria-label="Browse matching days">
              <button
                type="button"
                on:click={jumpToPrevMatchingPost}
                title="Previous matching day"
                aria-label="Previous matching day"
              >
                <ChevronLeft size={16} aria-hidden="true" />
              </button>
              <button
                type="button"
                on:click={jumpToNextMatchingPost}
                title="Next matching day"
                aria-label="Next matching day"
              >
                <ChevronRight size={16} aria-hidden="true" />
              </button>
            </div>
          {/if}
        </div>
        <div class="calendar-selection" role="group" aria-label="Selection for {monthTitle}">
          <button type="button" class="calendar-select-action" disabled={selectionScope.length === 0}
            on:click={() => toggleMonthSelection(yearMonth, selectionScope)}>
            {allInScopeSelected ? 'Deselect' : 'Select'} {hasSeparateMatchingScope ? 'matches' : 'month'}
          </button>
          {#if hasSeparateMatchingScope}
            <DropdownMenu.Root bind:open={isSelectionMenuOpen}>
              <DropdownMenu.Trigger class="calendar-selection-trigger" aria-label="More month selection actions">
                <ChevronDown size={14} aria-hidden="true" />
              </DropdownMenu.Trigger>
              <DropdownMenu.Portal>
                <DropdownMenu.Content class="calendar-selection-menu" align="end" sideOffset={5} collisionPadding={8}>
                  {@render monthSelection(monthMemories, 'entire month')}
                </DropdownMenu.Content>
              </DropdownMenu.Portal>
            </DropdownMenu.Root>
          {/if}
        </div>
        {#if canShowDayPreview}
          <button type="button" class="calendar-preview-toggle" aria-pressed={dayPreviewEnabled}
            aria-label="Day preview" title={dayPreviewEnabled ? 'Hide day preview' : 'Show day preview'}
            on:click={() => (dayPreviewEnabled = !dayPreviewEnabled)}>
            <PanelRight size={17} aria-hidden="true" />
          </button>
        {/if}
      </div>
    </div>

    <!-- Weekday Headers -->
    <div class="weekdays-grid">
      {#each weekdays as day}
        <div class="weekday-header-cell">
          <span>{day}</span>
        </div>
      {/each}
    </div>
  </div>

  <!-- Calendar Days Grid (Smooth transitions on filter toggles) -->
  {#key yearMonth}
    <div class="days-matrix-grid month-fade-in">
      <!-- Adjacent days keep the six-week grid legible across month changes. -->
      {#each Array(startDayOffset) as _, i}
        <div class="day-cell adjacent-month-day" aria-hidden="true">{previousMonthDays - startDayOffset + i + 1}</div>
      {/each}

      <!-- Actual month days -->
      {#each Array(daysInMonth) as _, i}
        {@const dayNum = i + 1}
        {@const dateStr = `${currentYear}-${String(currentMonthNum).padStart(2, '0')}-${String(dayNum).padStart(2, '0')}`}
        {@const dayPosts = $memoriesByDate.get(dateStr) || []}
        {@const rawPosts = $rawMemoriesByDate.get(dateStr) || []}
        {@const primaryPost = mainPost(rawPosts)}
        {@const hasRawPost = !!primaryPost}
        {@const openPost = dayPosts.find(p => p.id === primaryPost?.id) ?? dayPosts[0] ?? primaryPost}
        {@const hasMatchingPost = dayPosts.length > 0}
        {@const isFilteredOut = isFiltering && hasRawPost && !hasMatchingPost}
        {@const isFilterMatch = isFiltering && hasMatchingPost}
        {@const isFocusedMatch = focusedMatchingDate === dateStr}
        {@const isLate = primaryPost ? isLateBeReal(primaryPost) : false}
        {@const hasSelectedPost = rawPosts.some(post => $selectedMemoryIds.has(post.id))}
        {@const targetPosts = !isFiltering ? rawPosts
          : isFilteredOut && hasSelectedPost ? rawPosts.filter(post => $selectedMemoryIds.has(post.id))
          : dayPosts}
        {@const isDaySelected = targetPosts.length > 0 && targetPosts.every(m => $selectedMemoryIds.has(m.id))}
        {@const isDaySomeSelected = targetPosts.some(m => $selectedMemoryIds.has(m.id)) && !isDaySelected}

        <div
          id="calendar-day-{dateStr}"
          class="day-cell"
          data-feed-source={primaryPost?.id}
          class:has-memory={hasRawPost}
          class:show-card={cardDate === dateStr}
          class:is-filtered-out={isFilteredOut}
          class:is-filter-match={isFilterMatch}
          class:is-focused-match={isFocusedMatch}
          class:is-selected={hasSelectedPost}
          class:is-preview-day={showDayPreview && previewDate === dateStr}
          class:is-range-preview={hasRawPost && previewRange.dates.has(dateStr) && !previewRange.isDeselect}
          class:is-range-deselect-preview={hasRawPost && previewRange.dates.has(dateStr) && previewRange.isDeselect}
          role="button"
          tabindex={hasRawPost ? 0 : -1}
          on:mouseenter={(event) => { if (hasRawPost) { hoveredDateStr = dateStr; placeDayCard(event.currentTarget, dateStr); } }}
          on:focusin={(event) => {
            if ((event.target as Element).matches(':focus-visible')) placeDayCard(event.currentTarget, dateStr);
          }}
          on:focusout={(event) => {
            if (cardDate === dateStr && !event.currentTarget.contains(event.relatedTarget as Node)) cardDate = null;
          }}
          on:mouseleave={() => { if (hoveredDateStr === dateStr) hoveredDateStr = null; if (cardDate === dateStr) cardDate = null; }}
          on:focus={(event) => {
            if (primaryPost && isLate && event.currentTarget.matches(':focus-visible')) {
              showLateTooltip(event.currentTarget.querySelector('.day-late-badge'), primaryPost);
            }
          }}
          on:blur={() => (lateTooltip = null)}
          on:click={(e) => hasRawPost && openPost && handleDayCardClick(openPost, targetPosts, dateStr, e)}
          on:contextmenu={(e) => {
            if (!openPost) return;
            cardDate = null;
            lateTooltip = null;
            openContextMenu(e, openPost, { date: dateStr, memories: targetPosts });
          }}
          on:keydown={(e) => hasRawPost && primaryPost && (e.key === 'Enter' || e.key === ' ') && handleDayCardClick(dayPosts.find(p => p.id === primaryPost.id) ?? dayPosts[0] ?? primaryPost, targetPosts, dateStr, e)}
          aria-current={showDayPreview && previewDate === dateStr ? 'date' : undefined}
          aria-label={hasRawPost && primaryPost ? `BeReal from ${primaryPost.dateFormatted}${isLate ? ', posted late' : ''}` : `Day ${dayNum}`}
        >
          {#if hasRawPost && primaryPost}
            {@const place = formatMemoryLocation(primaryPost, $memoryHeaderSettings)}
            <div class="active-day-card">
              <!-- Subtle Day Select Checkbox Button -->
              <button
                type="button"
                class="cal-day-select-checkbox"
                disabled={targetPosts.length === 0}
                class:is-checked={isDaySelected}
                class:is-some-checked={isDaySomeSelected}
                class:force-visible={$selectedCount > 0 || isShiftHeld}
                class:is-preview-select={previewRange.dates.has(dateStr) && !previewRange.isDeselect}
                class:is-preview-deselect={previewRange.dates.has(dateStr) && previewRange.isDeselect}
                on:click={(e) => handleDayCheckboxClick(dateStr, targetPosts, e)}
                title={isDaySelected ? `Deselect photos on ${dateStr} (Shift-click to range deselect)` : `Select photos on ${dateStr} (Shift-click to range select)`}
                aria-label={isDaySelected ? `Deselect photos on ${dateStr}` : `Select photos on ${dateStr}`}
                aria-pressed={isDaySelected ? true : isDaySomeSelected ? 'mixed' : false}
              >
                <span class="cal-day-select-circle" aria-hidden="true">
                  {#if isDaySelected}
                    <Check size={11} strokeWidth={3} />
                  {:else if isDaySomeSelected}
                    <span class="indeterminate-bar"></span>
                  {:else if previewRange.dates.has(dateStr) && !previewRange.isDeselect}
                    <Check size={11} strokeWidth={2.5} class="preview-check" />
                  {/if}
                </span>
              </button>
              <DualCameraFrame thumbnail
                primarySrc={primaryPost.primaryPath}
                secondarySrc={primaryPost.secondaryPath}
                primaryAspect={primaryPost.width && primaryPost.height ? primaryPost.width / primaryPost.height : undefined}
                btsSrc={primaryPost.btsPath}
                isVideo={primaryPost.isVideo}
                alt="BeReal {primaryPost.dateFormatted}"
                dayNumberOverlay={String(dayNum)}
                size="sm"
                fillTile
                previewMaxSize={320}
                interactive={false}
                isLate={isLate}
                lateDuration={isLate ? primaryPost.lateDuration : undefined}
                lateExact={isLate ? primaryPost.lateExact : undefined}
                takenAt={primaryPost.takenAt}
                rawJson={primaryPost.rawJson}
                debugInfo={primaryPost.debugInfo}
              />

              <!-- Late indicator badge if isLate is true -->
              {#if isLate && ($memoryHeaderSettings.showLatePillsInCalendar ?? true)}
                <div
                  class="day-late-badge"
                  role="presentation"
                  on:mouseenter={(event) => showLateTooltip(event.currentTarget, primaryPost)}
                  on:mouseleave={() => (lateTooltip = null)}
                >
                  <span>{primaryPost.lateDuration || 'Late'}</span>
                </div>
              {/if}

              <!-- Top-right corner BeReal count badge -->
              {#if isFilterMatch && dayPosts.length > 1}
                <div class="day-count-badge is-matching-badge">
                  {dayPosts.length}
                </div>
              {:else if !isFiltering && rawPosts.length > 1}
                <div class="day-count-badge">
                  {rawPosts.length}
                </div>
              {/if}

              <!-- Subtle caption indicator dot if has caption -->
              {#if primaryPost.caption}
                <div class="day-caption-dot" title="Has caption" aria-label="Has caption"></div>
              {/if}

              <!-- Filtered Out Ghost Tag -->
              {#if isFilteredOut}
                <div class="filtered-out-indicator">
                  <span>Filtered</span>
                </div>
              {/if}

              <!-- Rich Day Hover Popover (Visible on hover/focus) -->
              <div class="calendar-day-hover-card">
                <div class="cal-hover-top">
                  <span class="cal-hover-date-val">
                    {#if $memoryHeaderSettings.showWeekdays}<small>{memoryWeekday(primaryPost)}</small>{/if}
                    {primaryPost.dateFormatted}
                  </span>
                  <div class="cal-hover-time-tag">
                    <Clock size={10} class="text-sky-400" />
                    <span>{primaryPost.timeFormatted || 'Unknown time'}</span>
                  </div>
                </div>

                <div class="cal-hover-details">
                  {#if primaryPost.caption?.trim()}
                    <p class="cal-hover-caption-text">{primaryPost.caption}</p>
                  {/if}
                  {#if primaryPost.location && $memoryHeaderSettings.showLocation}
                    <button class="cal-hover-loc-row map-link" title="Show on map"
                      on:click|stopPropagation={() => showMemoryOnMap(primaryPost)}>
                      <MapPin size={13}/><span class="cal-hover-loc-text">{place || 'Show on map'}</span>
                    </button>
                  {:else if place}
                    <div class="cal-hover-loc-row">
                      <MapPin size={13}/><span class="cal-hover-loc-text">{place}</span>
                    </div>
                  {/if}
                  {#if isLate || ($memoryHeaderSettings.showRetakesInCalendar && (primaryPost.retakeCounter ?? 0) > 0)}
                    <div class="cal-hover-badges">
                      {#if isLate}
                        <div class="cal-hover-status-pill">{primaryPost.lateExact || primaryPost.lateDuration || 'Late'}</div>
                      {/if}
                      {#if $memoryHeaderSettings.showRetakesInCalendar && (primaryPost.retakeCounter ?? 0) > 0}
                        <div class="retake-chip"><RotateCcw size={13}/> {primaryPost.retakeCounter} {primaryPost.retakeCounter === 1 ? 'retake' : 'retakes'}</div>
                      {/if}
                    </div>
                  {/if}

                  {#if rawPosts.length > 1}
                    <div class="cal-hover-multi-tag">
                      <span>{rawPosts.length} BeReals on this day</span>
                    </div>
                  {/if}
                  {#if $memoryHeaderSettings.showInteractions && primaryPost.social?.comments.length}
                    {@const count = primaryPost.social.comments.length}
                    <button type="button" class="cal-comments"
                      on:click|stopPropagation={() => details.set({memory:primaryPost, tab:'comments'})}>
                      <MessageSquare size={14}/>
                      {count} {count === 1 ? 'comment' : 'comments'}
                      <ChevronRight size={14}/>
                    </button>
                  {/if}
                </div>
              </div>
            </div>
          {:else}
            <div class="empty-day-box">
              <span class="empty-day-number">{dayNum}</span>
            </div>
          {/if}
        </div>
      {/each}
      {#each Array(weekCount * 7 - startDayOffset - daysInMonth) as _, i}
        <div class="day-cell adjacent-month-day" aria-hidden="true">{i + 1}</div>
      {/each}
    </div>
  {/key}

</div>
{#if hoveredDateStr && previewRange.dates.size > 1}
  <div class="calendar-range-preview-pill" class:is-deselect={previewRange.isDeselect}>
    {previewRange.isDeselect ? 'Deselect' : 'Select'} {previewRange.count} {previewRange.count === 1 ? 'memory' : 'memories'} across {previewRange.dates.size} days
  </div>
{/if}

{#if showDayPreview}
  <aside class="day-preview" aria-label="Selected day" on:scroll={() => (lateTooltip = null)}>
    {#if previewMemory}
      <header class="day-preview-header">
        <h2 title={formatMemoryCaptureTime(previewMemory, $memoryHeaderSettings.showWeekdays)}>{previewMemory.dateFormatted}</h2>
        {#if previewPosts.length > 1}
          <div class="day-preview-picker" role="group" aria-label="Memories on this day" style:--preview-columns={previewColumns}>
            {#each previewPosts as memory, index (memory.id)}
              <button
                type="button"
                aria-pressed={memory.id === previewMemory.id}
                title={`BeReal ${index + 1} of ${previewPosts.length} · ${formatMemoryCaptureTime(memory, $memoryHeaderSettings.showWeekdays)}`}
                aria-label={`Memory ${index + 1} of ${previewPosts.length}, ${memory.timeFormatted}`}
                on:click={() => (selectedPreviewId = memory.id)}
              >
                <span>{memory.timeFormatted}</span>
                {#if (previewTimeCounts.get(memory.timeFormatted) ?? 0) > 1}
                  <small aria-hidden="true">{index + 1} of {previewPosts.length}</small>
                {/if}
              </button>
            {/each}
          </div>
        {:else}
          <time class="day-preview-time" datetime={previewMemory.takenAt} title={formatMemoryCaptureTime(previewMemory, $memoryHeaderSettings.showWeekdays)}>{previewMemory.timeFormatted}</time>
        {/if}
      </header>
      <div class="day-preview-action">
        <button type="button" class="btn btn-primary" on:click={() => openFeedAt(previewMemory)}>Open memory <ChevronRight size={16} aria-hidden="true" /></button>
      </div>
      <div class="day-preview-body">
        <div class="day-preview-image" data-feed-source={previewMemory.id} class:can-advance={previewPosts.length > 1}>
          {#key previewMemory.id}
          <DualCameraFrame thumbnail
            primarySrc={previewMemory.primaryPath}
            secondarySrc={previewMemory.secondaryPath}
            primaryAspect={previewMemory.width && previewMemory.height ? previewMemory.width / previewMemory.height : undefined}
            isVideo={previewMemory.isVideo}
            alt="BeReal from {previewMemory.dateFormatted}"
            size="md"
            previewMaxSize={900}
            interactive={false}
            separatePhotoInset
            showSwapTooltip={false}
            onPreviewClick={previewPosts.length > 1 ? cycleDayPreview : undefined}
          />
          {#if previewMemory.social}<ReactionStack memory={previewMemory} compact/>{/if}
          {/key}
          {#if previewPosts.length > 1}
            <span class="day-preview-count">{previewIndex + 1} / {previewPosts.length}</span>
            <button type="button" class="day-preview-next" aria-label="Next memory. Showing {previewIndex + 1} of {previewPosts.length}" on:click={cycleDayPreview}>
              <span class="day-preview-next-label" aria-hidden="true">Next memory <ChevronRight size={15} /></span>
            </button>
          {/if}
        </div>
        {#if previewMemory.caption?.trim()}
          <p class="day-preview-caption">{previewMemory.caption}</p>
        {/if}
        <ul class="day-preview-facts" aria-label="Memory details">
          {#if previewLocation && previewMemory.location}
            <li><button class="memory-tag tag-location map-link" title="Show on map" on:click={() => showMemoryOnMap(previewMemory)}>
              <MapPin size={13} aria-hidden="true" /><span>{previewLocation}</span>
            </button></li>
          {:else if previewLocation}<li class="memory-tag tag-location"><MapPin size={13} aria-hidden="true" /> <span>{previewLocation}</span></li>{/if}
          {#if isLateBeReal(previewMemory)}
            <li
              class="memory-tag tag-late"
              on:mouseenter={(event) => showLateTooltip(event.currentTarget, previewMemory)}
              on:mouseleave={() => (lateTooltip = null)}
            ><Clock size={13} aria-hidden="true" /> {previewMemory.lateDuration || 'Late'}</li>
          {/if}
          {#if $memoryHeaderSettings.showRetakesInCalendar && (previewMemory.retakeCounter ?? 0) > 0}
            <li class="retake-chip"><RotateCcw size={13} aria-hidden="true" /> {previewMemory.retakeCounter} {previewMemory.retakeCounter === 1 ? 'retake' : 'retakes'}</li>
          {/if}
          {#if previewMemory.btsPath}<li class="memory-tag tag-media"><Film size={13} aria-hidden="true" /> Behind-the-scenes clip</li>{/if}
          {#if previewMemory.isVideo}<li class="memory-tag tag-media"><Film size={13} aria-hidden="true" /> Video</li>{/if}
        </ul>
        {#if previewComments.length}
          <button class="day-comments" aria-label="Open comments ({previewComments.length})"
            on:click={() => details.set({ memory:previewMemory, tab:'comments' })}>
            <span class="thread-title">Comments <small>{previewComments.length}</small><ChevronRight size={15}/></span>
            {#each previewComments.slice(-3) as comment}
              <span class="excerpt">
                <SocialAvatar user={comment.username} size={30}
                  own={comment.username === ($explorerData?.userName || $libraryOwner) ? $explorerData?.profilePictureDataUrl : undefined}/>
                <span><strong>{comment.username}</strong> <time datetime={comment.postedAt} title={stamp(comment.postedAt, previewMemory, $memoryHeaderSettings.showWeekdays)}>{stamp(comment.postedAt, previewMemory)}</time>
                  <span class="message">{comment.text}</span>
                </span>
              </span>
            {/each}
          </button>
        {/if}
      </div>
    {:else}
      <h2>Selected day</h2>
      <p>No matching memories this month.</p>
    {/if}
  </aside>
{/if}
</div>
{#if lateTooltip}
  <div class="calendar-late-tooltip" class:below={lateTooltip.below} style:left={`${lateTooltip.x}px`} style:top={`${lateTooltip.y}px`} role="tooltip">
    <strong>Posted late</strong>
    <span>{lateTooltip.detail}</span>
  </div>
{/if}
</div>

<style>
  .calendar-workspace { position: relative; height: 100%; min-height: 0; container-type: size; }
  .calendar-late-tooltip {
    position: absolute;
    z-index: 45;
    display: grid;
    gap: 4px;
    width: max-content;
    max-width: 180px;
    padding: 8px 10px;
    border: 1px solid var(--border-medium);
    border-radius: 9px;
    background: #0d0d14;
    color: var(--text-secondary);
    box-shadow: 0 6px 18px #0008;
    font-size: 11px;
    transform: translate(-50%, -100%);
    pointer-events: none;
  }
  .calendar-late-tooltip.below { transform: translateX(-50%); }
  .calendar-late-tooltip strong { color: #f87171; }

  .calendar-layout {
    --calendar-cell-gap: 4px;
    --calendar-edge-space: 8px;
    --tile-width: 120px;
    --calendar-month-width: calc(7 * var(--tile-width) + 6 * var(--calendar-cell-gap));
    --calendar-pane-width: calc(var(--calendar-month-width) + 46px);
    height: 100%;
    min-height: 0;
    max-width: var(--calendar-pane-width);
    margin-inline: auto;
  }

  .calendar-layout.with-day-preview {
    --preview-width: 360px;
    display: grid;
    grid-template-columns: minmax(0, 1fr) var(--preview-width);
    gap: 20px;
    max-width: calc(var(--calendar-pane-width) + var(--preview-width) + 20px);
  }

  .day-preview {
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-width: 0;
    min-height: 0;
    overflow: auto;
    padding: 16px;
    scrollbar-gutter: stable both-edges;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-lg);
    background: var(--bg-card);
  }

  .day-preview h2 { color: var(--text-main); font-size: 20px; font-weight: 700; }
  .day-preview p { color: var(--text-secondary); overflow-wrap: anywhere; }
  .day-preview-header { flex: none; }
  .day-preview-time,
  .day-preview-picker { margin-top: 6px; }
  .day-preview-picker {
    display: grid;
    grid-template-columns: repeat(var(--preview-columns), minmax(0, 1fr));
    gap: 6px;
  }
  .day-preview-time,
  .day-preview-picker button {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    min-width: 0;
    min-height: 34px;
    padding: 4px 2px;
    border: 1px solid var(--border-medium);
    border-radius: 7px;
    background: var(--bg-main);
    color: var(--text-main);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
    line-height: 1.15;
  }
  .day-preview-picker button { cursor: pointer; }
  .day-preview-picker button:hover { border-color: var(--border-focus); background: var(--bg-card-hover); }
  .day-preview-time,
  .day-preview-picker button[aria-pressed="true"] { border-color: #5694af; color: #c6edff; background: #1c303d; }
  .day-preview-picker small { font-size: 10px; color: var(--text-secondary); }
  .day-preview-body {
    flex: none;
  }
  .day-preview-image { position: relative; width: 100%; border-radius: 12px; }
  .day-preview-image:not(.can-advance) :global(.stack.compact) { bottom: 10px; }
  .day-preview-image :global(.bereal-frame-container) { border-radius: inherit; box-shadow: none; animation: studio-enter var(--transition-normal); }
  .day-preview-image.can-advance :global(.large-canvas-wrap) { cursor: pointer; }
  .day-preview-image :global(.inset-hit:hover),
  .day-preview-image :global(.pip-frame:hover) { outline: 2px solid #7dd3fc; outline-offset: 2px; }
  .day-preview-next {
    position: absolute;
    inset: auto 8px 8px auto;
    z-index: 30;
    border-radius: 7px;
    cursor: pointer;
  }
  .day-preview-count { position: absolute; inset: auto auto 8px 8px; z-index: 30; pointer-events: none; }
  .day-preview-next:focus-visible { outline: 2px solid #7dd3fc; outline-offset: -3px; }
  .day-preview-count,
  .day-preview-next-label {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    padding: 4px 8px;
    border-radius: 7px;
    background: #161821;
    color: #fff;
    font-size: 12px;
    font-weight: 650;
    font-variant-numeric: tabular-nums;
  }
  .day-preview-next:hover .day-preview-next-label,
  .day-preview-next:focus-visible .day-preview-next-label,
  .day-preview-image.can-advance:has(:global(.large-canvas-wrap:hover)):not(:has(:global(.inset-hit:hover), :global(.pip-frame:hover))) .day-preview-next-label {
    background: #fff;
    color: #161821;
  }
  .day-preview .day-preview-caption {
    margin: 10px 0 0;
    color: var(--text-main);
    font-size: 15px;
    font-weight: 600;
    line-height: 1.45;
    text-wrap: pretty;
    white-space: pre-wrap;
  }
  .day-preview-action { flex: none; }
  .day-preview-action button { width: 100%; min-height: 42px; justify-content: space-between; }
  .day-preview-facts:empty { display: none; }
  .day-preview-facts {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 12px;
    color: var(--text-secondary);
    font-size: 12px;
  }

  .day-preview .memory-tag {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    min-height: 27px;
    padding: 3px 9px;
    border: 1px solid color-mix(in srgb, var(--tag-ink, var(--text-secondary)) 28%, transparent);
    border-radius: var(--radius-full);
    background: color-mix(in srgb, var(--tag-ink, var(--text-secondary)) 9%, var(--bg-main));
    color: var(--tag-ink, var(--text-secondary));
    font-size: 12px;
    font-weight: 600;
  }

  .memory-tag :global(svg) { flex: none; }
  .memory-tag span { min-width: 0; overflow-wrap: anywhere; }
  .tag-location { --tag-ink: #a6d9f5; }
  .map-link, .day-comments { cursor:pointer; text-align:left }
  .map-link:hover, .day-comments:hover .thread-title { text-decoration:underline }
  .map-link:focus-visible, .day-comments:focus-visible { outline:2px solid #7dd3fc; outline-offset:2px }
  .day-comments { display:grid; width:100%; gap:12px; margin-top:14px; padding:14px 3px 4px; border-top:1px solid var(--border-medium); color:var(--text-primary); font-size:13px; white-space:normal }
  .thread-title { display:flex; align-items:center; gap:6px; font-weight:650; font-size:14px }
  .thread-title small, .excerpt time { color:var(--text-secondary); font-size:11px }
  .excerpt { display:grid; grid-template-columns:30px minmax(0,1fr); gap:9px; overflow-wrap:anywhere }
  .message { display:-webkit-box; -webkit-box-orient:vertical; -webkit-line-clamp:2; line-clamp:2; overflow:hidden; margin-top:3px; white-space:pre-wrap }
  .tag-late { --tag-ink: #ebc085; }
  .tag-media { --tag-ink: #d9c5fa; }
  .day-cell.is-preview-day::after {
    position: absolute;
    inset: 0;
    z-index: 12;
    border-radius: inherit;
    border: 2px solid #7dd3fc;
    content: '';
    pointer-events: none;
  }

  .calendar-view-container {
    --calendar-inset: clamp(6px, 1vw, 14px);
    --month-width: var(--calendar-month-width);
    display: flex;
    flex-direction: column;
    gap: var(--calendar-edge-space);
    background: #0d0d12;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-lg);
    padding: 0 var(--calendar-inset) var(--calendar-edge-space);
    height: 100%;
    overflow: auto;
    scrollbar-gutter: stable both-edges;
    container-type: inline-size;
    position: relative;
  }

  .calendar-view-container.has-selection { padding-block-end: 60px; }

  @media (max-width: 900px) {
    .calendar-view-container.has-selection { padding-block-end: 100px; }
  }

  .calendar-sticky-topbar {
    position: sticky;
    top: 0;
    flex: none;
    z-index: 35;
    background: #0d0d12;
    padding: 14px var(--calendar-inset) 8px;
    margin-inline: calc(-1 * var(--calendar-inset));
    min-width: calc(var(--month-width) + 2 * var(--calendar-inset));
    border-bottom: 1px solid rgba(255, 255, 255, 0.08);
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  @container (max-height: 220px) {
    .calendar-sticky-topbar { position: relative; }
  }

  .calendar-header-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    position: sticky;
    inset-inline-start: var(--calendar-inset);
    width: min(100cqw, var(--month-width));
    margin-inline-start: max(0px, calc((100cqw - var(--month-width)) / 2));
    flex-wrap: wrap;
  }

  .calendar-header-actions { display: flex; align-items: center; gap: 8px; }

  @media (max-height: 680px) {
    .calendar-sticky-topbar { padding-block: 6px 4px; gap: 4px; }
  }

  .weekdays-grid {
    display: grid;
    grid-template-columns: repeat(7, minmax(0, 1fr));
    gap: var(--calendar-cell-gap);
    width: var(--month-width);
    margin-inline: auto;
    padding: 4px 0 0 0;
  }

  .weekday-header-cell {
    text-align: center;
    font-size: 10.5px;
    font-weight: 700;
    color: var(--text-muted);
    letter-spacing: 0.06em;
  }

  .calendar-nav-cluster {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .month-title-group {
    position: relative;
  }

  .month-picker-trigger-btn {
    display: grid;
    grid-template-columns: 16px 1fr 14px;
    width: 232px;
    align-items: center;
    gap: 10px;
    padding: 6px 14px;
    background: #14141d;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-full);
    cursor: pointer;
    transition: all 0.2s cubic-bezier(0.16, 1, 0.3, 1);
  }

  .month-picker-trigger-btn:hover,
  .month-picker-trigger-btn.is-active {
    background: #1a1a26;
    border-color: rgba(56, 189, 248, 0.5);
    box-shadow: 0 4px 16px rgba(56, 189, 248, 0.15);
  }

  .month-title-text {
    text-align: center;
    white-space: nowrap;
    font-size: 16px;
    font-weight: 800;
    color: #ffffff;
    letter-spacing: -0.01em;
  }

  .month-picker-trigger-btn :global(.picker-chevron) {
    color: var(--text-secondary);
    transition: transform 0.2s ease;
  }

  :global(.rotate-180) {
    transform: rotate(180deg);
  }

  /* Popover Dialog Matrix */
  .month-picker-popover {
    position: absolute;
    top: calc(100% + 8px);
    left: 0;
    width: min(280px, calc(100cqw - 40px));
    overflow-y: auto;
    overscroll-behavior: contain;
    scrollbar-width: thin;
    background: #101017;
    border: 1px solid var(--border-medium);
    border-radius: var(--radius-md);
    box-shadow: 0 16px 40px rgba(0, 0, 0, 0.85);
    padding: 14px;
    z-index: 100;
    display: flex;
    flex-direction: column;
    gap: 12px;
    animation: popoverScaleIn 0.18s cubic-bezier(0.16, 1, 0.3, 1);
  }

  @keyframes popoverScaleIn {
    from {
      opacity: 0;
      transform: translateY(-6px) scale(0.96);
    }
    to {
      opacity: 1;
      transform: translateY(0) scale(1);
    }
  }

  .month-picker-popover > div { flex:none }
  .picker-year-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-bottom: 8px;
    border-bottom: 1px solid var(--border-subtle);
  }

  .picker-year-title {
    font-size: 14px;
    font-weight: 800;
    color: #ffffff;
  }

  .picker-nav-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 26px;
    height: 26px;
    border-radius: var(--radius-sm);
    background: #181824;
    border: 1px solid var(--border-subtle);
    color: var(--text-main);
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .picker-nav-btn:hover:not(:disabled) {
    background: #242436;
    border-color: var(--border-medium);
  }

  .picker-nav-btn:disabled {
    opacity: 0.25;
    cursor: not-allowed;
    background: transparent;
    border-color: transparent;
  }

  .picker-months-grid {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 6px;
  }

  .picker-month-btn {
    position: relative;
    padding: 8px 4px;
    border-radius: var(--radius-sm);
    background: #151520;
    border: 1px solid transparent;
    color: var(--text-secondary);
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
    transition: all 0.15s ease;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 4px;
  }

  .picker-month-btn:hover:not(:disabled) {
    background: #1f1f2e;
    color: #ffffff;
  }

  .picker-month-btn:disabled {
    opacity: 0.22;
    cursor: not-allowed;
    background: transparent;
    border-color: transparent;
    color: var(--text-muted);
  }

  .picker-month-btn.has-memories {
    color: #ffffff;
    font-weight: 700;
  }

  .picker-month-btn.is-selected {
    background: #38bdf8;
    color: #09090b;
    font-weight: 800;
    box-shadow: 0 2px 10px rgba(56, 189, 248, 0.4);
  }

  .month-data-dot {
    width: 4px;
    height: 4px;
    border-radius: 50%;
    background: #38bdf8;
  }

  .picker-month-btn.is-selected .month-data-dot {
    background: #09090b;
  }

  .picker-footer-row {
    display: flex;
    justify-content: center;
    padding-top: 4px;
    border-top: 1px solid var(--border-subtle);
  }

  .picker-today-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 5px 12px;
    background: transparent;
    border: none;
    color: var(--text-secondary);
    font-size: 11px;
    font-weight: 600;
    cursor: pointer;
    border-radius: var(--radius-full);
    transition: all 0.15s ease;
  }

  .picker-today-btn:hover {
    color: #ffffff;
    background: #181824;
  }

  .month-nav-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    border-radius: var(--radius-sm);
    background: #181824;
    border: 1px solid var(--border-subtle);
    color: #ffffff;
    cursor: pointer;
    transition: all var(--transition-fast);
  }

  .month-nav-btn:hover:not(:disabled) {
    background: #242436;
    border-color: var(--border-medium);
  }

  .month-nav-btn:disabled {
    opacity: 0.3;
    cursor: not-allowed;
  }


  .weekday-header-cell {
    font-size: 11px;
    font-weight: 700;
    color: var(--text-muted);
    letter-spacing: 0.06em;
    padding: 4px 0;
  }

  .month-count-tag {
    font-size: 9.5px;
    font-weight: 700;
    padding: 1px 5px;
    border-radius: var(--radius-full);
    background: rgba(255, 255, 255, 0.12);
    color: var(--text-secondary);
  }

  .picker-month-btn.is-selected .month-count-tag {
    background: rgba(0, 0, 0, 0.2);
    color: #000000;
  }

  .month-fade-in {
    animation: monthFadeIn 0.22s cubic-bezier(0.16, 1, 0.3, 1) forwards;
  }

  @keyframes monthFadeIn {
    from {
      opacity: 0;
      background: #000000;
    }
    to {
      opacity: 1;
      background: transparent;
    }
  }

  .days-matrix-grid {
    display: grid;
    grid-template-columns: repeat(7, minmax(0, 1fr));
    flex: none;
    gap: var(--calendar-cell-gap);
    width: var(--month-width);
    margin-inline: auto;
  }

  @container (width < 864px) {
    .days-matrix-grid {
      box-sizing: content-box;
      padding-inline-end: var(--calendar-inset);
    }
  }

  .day-cell {
    position: relative;
    isolation: isolate;
    width: 100%;
    aspect-ratio: 3 / 4;
    min-height: 0;
    border-radius: 8px;
    overflow: hidden;
  }

  .day-cell.has-memory {
    cursor: pointer;
    border: none;
    outline: none;
    box-sizing: border-box;
    transition: transform 0.25s cubic-bezier(0.34, 1.56, 0.64, 1), box-shadow 0.25s ease, border-color 0.25s ease, opacity 0.25s ease, filter 0.25s ease;
  }

  .day-cell.has-memory:focus-visible {
    outline: 2px solid var(--accent-yellow);
    outline-offset: 1px;
  }

  /* Filtered-out ghost state: soft dimming preserving calendar shape & context */
  .day-cell.has-memory.is-filtered-out {
    opacity: 0.28;
    filter: grayscale(85%) contrast(85%);
    border-color: rgba(255, 255, 255, 0.04);
    box-shadow: none;
  }

  .day-cell.has-memory.is-filtered-out.is-selected {
    opacity: 0.9;
    filter: none;
  }

  .day-cell.has-memory.is-filtered-out:not(.is-selected):hover {
    opacity: 0.75;
    filter: grayscale(25%);
    z-index: 6;
  }

  .day-cell.is-filter-match::before,
  .day-cell.is-focused-match::before {
    position: absolute;
    inset: 0;
    z-index: 11;
    border: 2px solid #38bdf8;
    border-radius: inherit;
    content: '';
    pointer-events: none;
  }

  .day-cell.has-memory.show-card {
    overflow:visible;
    z-index:5;
  }
  .day-cell.has-memory:hover {
    outline: 2px solid var(--border-focus);
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.8);
    z-index: 5;
  }

  .day-cell.has-memory:active:not(:has(.calendar-day-hover-card:hover)) {
    transform: scale(0.96);
    transition: transform 0.08s ease;
  }

  .active-day-card {
    position: relative;
    width: 100%;
    height: 100%;
  }

  /* Top Right White Pill Badge with Black Text */
  .day-count-badge {
    position: absolute;
    top: 6px;
    right: 6px;
    min-width: 19px;
    height: 19px;
    padding: 0 5px;
    border-radius: var(--radius-full);
    background: #ffffff;
    color: #000000;
    font-size: 11px;
    font-weight: 800;
    letter-spacing: -0.02em;
    display: flex;
    align-items: center;
    justify-content: center;
    box-shadow: 0 2px 8px rgba(0, 0, 0, 0.7);
    z-index: 10;
  }

  .day-count-badge.is-matching-badge {
    background: #38bdf8;
    color: #000000;
    box-shadow: 0 2px 8px rgba(56, 189, 248, 0.6);
  }

  /* Bottom-right late badge on day cell */
  .day-late-badge {
    position: absolute;
    bottom: 5px;
    right: 5px;
    padding: 1px 5px;
    border-radius: var(--radius-full);
    background: rgba(0, 0, 0, 0.82);
    backdrop-filter: blur(6px);
    border: 1px solid rgba(255, 255, 255, 0.25);
    color: #f4f4f5;
    font-size: 8.5px;
    font-weight: 700;
    letter-spacing: -0.01em;
    display: flex;
    align-items: center;
    justify-content: center;
    box-shadow: 0 2px 6px rgba(0, 0, 0, 0.6);
    z-index: 10;
    transition: transform 0.15s ease, background 0.15s ease, border-color 0.15s ease;
  }

  .day-late-badge:hover {
    background: rgba(0, 0, 0, 0.95);
    border-color: #38bdf8;
    transform: scale(1.08);
  }

  .day-caption-dot {
    position: absolute;
    bottom: 5px;
    left: 5px;
    width: 4px;
    height: 4px;
    border-radius: 50%;
    background: #38bdf8;
    box-shadow: 0 0 4px rgba(56, 189, 248, 0.7);
    pointer-events: none;
    z-index: 10;
    opacity: 0.85;
  }

  .filtered-out-indicator {
    position: absolute;
    bottom: 6px;
    left: 50%;
    transform: translateX(-50%);
    padding: 1px 6px;
    border-radius: var(--radius-full);
    background: rgba(0, 0, 0, 0.75);
    backdrop-filter: blur(4px);
    border: 1px solid rgba(255, 255, 255, 0.15);
    color: #a1a1aa;
    font-size: 8.5px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    pointer-events: none;
    z-index: 10;
  }

  /* Rich Day Hover Popover */
  .calendar-day-hover-card {
    position: absolute;
    top: 0;
    left: 0;
    background: var(--bg-card);
    backdrop-filter: blur(16px);
    -webkit-backdrop-filter: blur(16px);
    border: 1px solid rgba(255, 255, 255, 0.16);
    border-radius: 12px;
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    width: 252px;
    visibility: hidden;
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.4);
    opacity: 0;
    pointer-events: none;
    z-index: 60;
  }

  /* Bridge the pointer gap without covering the day buttons. */
  .calendar-day-hover-card::after { content: ''; position: absolute; }
  .calendar-day-hover-card:global([data-side="above"])::after { inset: 100% 0 -10px; }
  .calendar-day-hover-card:global([data-side="below"])::after { inset: -10px 0 100%; }
  .calendar-day-hover-card:global([data-side="right"])::after { inset: 0 100% 0 -10px; }
  .calendar-day-hover-card:global([data-side="left"])::after { inset: 0 -10px 0 100%; }
  .calendar-day-hover-card button { color:#a6d9f5 }
  .day-cell.show-card .calendar-day-hover-card {
    visibility: visible;
    pointer-events: auto;
    opacity: 1;
    animation: reveal-card 130ms ease-out;
  }
  @keyframes reveal-card { from { opacity: 0; translate: 0 3px; } }
  .cal-comments {
    display: flex;
    align-items: center;
    gap: 7px;
    padding: 7px 9px;
    margin: 3px 0 0;
    background: #7dd3fc14;
    border-radius: 7px;
    font: 600 12px var(--font-ui);
    cursor: pointer;
  }
  .cal-comments :global(svg:last-child) { margin-left: auto; }
  .cal-comments:hover, .cal-comments:focus-visible { background: #7dd3fc2b; color: white; }

  .cal-hover-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding-bottom: 4px;
    border-bottom: 1px solid rgba(255, 255, 255, 0.08);
  }

  .cal-hover-date-val {
    text-align: left;
    font-size: 13px;
    font-weight: 700;
    color: #ffffff;
    white-space: nowrap;
  }
  .cal-hover-date-val small { display: block; font-size: 11px; font-weight: 500; color: var(--text-secondary); }

  .cal-hover-time-tag {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 12px;
    font-variant-numeric: tabular-nums;
    color: #38bdf8;
    white-space: nowrap;
  }

  .cal-hover-details {
    overflow: auto;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .cal-hover-details:empty { display: none; }
  .cal-hover-badges { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; }

  .cal-hover-details > * { flex: none; }
  .cal-hover-status-pill {
    align-self: flex-start;
    font-size: 11px;
    font-weight: 700;
    padding: 1px 6px;
    border-radius: 999px;
  }

  .cal-hover-status-pill {
    background: rgba(239, 68, 68, 0.15);
    color: #f87171;
    border: 1px solid rgba(239, 68, 68, 0.3);
  }

  .cal-hover-loc-row {
    display: flex;
    align-items: flex-start;
    gap: 5px;
    font-size: 12px;
    line-height: 1.3;
  }

  .cal-hover-loc-row :global(svg) { flex: none; }
  .cal-hover-loc-text {
    overflow-wrap: anywhere;
    font-weight: 500;
  }

  .cal-hover-caption-text {
    color: var(--text-main);
    margin: 0;
    font-size: 14px;
    line-height: 1.4;
    font-weight: 600;
    text-align: left;
    overflow-wrap: anywhere;
    display: -webkit-box;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .cal-hover-multi-tag {
    font-size: 11px;
    font-weight: 600;
    color: #a1a1aa;
    padding-top: 2px;
  }



  .day-cell.is-focused-match::before {
    z-index: 13;
    border: 3px solid var(--accent-yellow);
  }

  .calendar-match-tools {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 6px;
    width: 171px;
    min-height: 34px;
  }

  .calendar-match-tools.is-hidden { visibility: hidden; }

  .calendar-match-count {
    font-size: 11.5px;
    color: var(--text-secondary);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  .calendar-match-count strong { color: var(--text-main); }

  .calendar-match-navigation {
    display: flex;
    border: 1px solid var(--border-medium);
    border-radius: var(--radius-sm);
    background: var(--bg-card);
  }

  .calendar-match-navigation button {
    display: grid;
    place-items: center;
    width: 28px;
    height: 30px;
    color: var(--text-secondary);
    cursor: pointer;
  }

  .calendar-match-navigation button + button { border-inline-start: 1px solid var(--border-medium); }
  .calendar-match-navigation button:first-child { border-start-start-radius: inherit; border-end-start-radius: inherit; }
  .calendar-match-navigation button:last-child { border-start-end-radius: inherit; border-end-end-radius: inherit; }
  .calendar-match-navigation button:hover { background: var(--bg-card-hover); color: var(--text-main); }
  .calendar-match-navigation button:focus-visible { outline: 2px solid var(--status-info); outline-offset: -2px; }

  .empty-day-box {
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    background: #111118;
    border: 1px solid rgba(255, 255, 255, 0.03);
    border-radius: 12px;
  }

  .empty-day-number {
    font-size: 14px;
    font-weight: 600;
    color: #4b4b5a;
  }

  .adjacent-month-day {
    display: grid;
    place-items: center;
    border: 1px solid var(--border-subtle);
    color: var(--text-muted);
    font-size: 12px;
    opacity: 0.48;
  }

  .cal-day-select-checkbox:disabled { display: none; }

  .calendar-selection {
    display: flex;
    width: 146px;
    border-radius: var(--radius-sm);
    background: var(--bg-card);
    border: 1px solid var(--border-medium);
  }

  .calendar-select-action,
  :global(.calendar-selection-trigger) {
    display: grid;
    place-items: center;
    min-height: 32px;
    color: var(--text-secondary);
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
  }

  .calendar-select-action { flex: 1; padding-inline: 8px; border-radius: inherit; white-space: nowrap; }
  .calendar-selection:has(:global(.calendar-selection-trigger)) .calendar-select-action { border-start-end-radius: 0; border-end-end-radius: 0; }
  :global(.calendar-selection-trigger) { width: 28px; border-inline-start: 1px solid var(--border-medium); border-radius: 0 var(--radius-sm) var(--radius-sm) 0; }

  .calendar-select-action:hover:not(:disabled),
  :global(.calendar-selection-trigger:hover:not(:disabled)),
  :global(.calendar-selection-trigger[data-state="open"]) {
    background: var(--bg-card-hover);
    color: var(--text-main);
  }

  .calendar-select-action:focus-visible,
  :global(.calendar-selection-trigger:focus-visible) { outline: 2px solid var(--status-info); outline-offset: -2px; }
  .calendar-select-action:disabled { cursor: default; opacity: 0.6; }

  :global(.calendar-selection-menu) {
    z-index: 80;
    min-width: 210px;
    max-height: var(--bits-dropdown-menu-content-available-height);
    overflow: auto;
    padding: 4px;
    border: 1px solid var(--border-medium);
    border-radius: var(--radius-md);
    background: var(--bg-card);
    color: var(--text-main);
    box-shadow: 0 8px 20px #0006;
  }

  :global(.calendar-selection-item) {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    min-height: 36px;
    padding: 6px 9px;
    border-radius: var(--radius-sm);
    font-size: 12px;
    outline: none;
    cursor: pointer;
  }

  :global(.calendar-selection-item[data-highlighted]) { background: var(--bg-card-hover); }
  :global(.calendar-selection-item[data-disabled]) { color: var(--text-muted); cursor: default; }
  .calendar-selection-count { color: var(--text-secondary); font-variant-numeric: tabular-nums; }

  .calendar-preview-toggle {
    display: grid;
    place-items: center;
    width: 34px;
    height: 34px;
    border: 1px solid var(--border-medium);
    border-radius: var(--radius-sm);
    color: var(--text-secondary);
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
  }

  .calendar-preview-toggle:hover { background: var(--bg-card-hover); }
  .calendar-preview-toggle[aria-pressed="true"] { color: #b9e9ff; background: #1c303d; }

  .cal-day-select-checkbox {
    position: absolute;
    inset: 0 auto auto 0;
    z-index: 25;
    display: grid;
    place-items: center;
    width: min(36px, 48%);
    height: min(36px, 48%);
    border-radius: 8px;
    cursor: pointer;
  }

  .cal-day-select-circle {
    display: grid;
    place-items: center;
    width: 20px;
    height: 20px;
    border: 1px solid #dfdfe6;
    border-radius: 50%;
    background: #191b23;
    color: #121219;
    opacity: 0;
    pointer-events: none;
  }

  .day-cell:hover .cal-day-select-circle,
  .cal-day-select-checkbox:focus-visible .cal-day-select-circle,
  .cal-day-select-checkbox.force-visible .cal-day-select-circle,
  .cal-day-select-checkbox.is-checked .cal-day-select-circle,
  .cal-day-select-checkbox.is-some-checked .cal-day-select-circle {
    opacity: 1;
  }

  .cal-day-select-checkbox:hover .cal-day-select-circle { border-width: 2px; }
  .cal-day-select-checkbox.is-checked .cal-day-select-circle { background: #ffe600; border-color: #ffe600; }
  .cal-day-select-checkbox.is-some-checked .cal-day-select-circle { border-color: #ffe600; }
  .cal-day-select-checkbox.is-preview-select .cal-day-select-circle { border-color: #7dd3fc; background: #24516a; color: #fff; }
  .cal-day-select-checkbox.is-preview-deselect .cal-day-select-circle { border-color: #fda4af; background: #642837; color: #fff; }

  .indeterminate-bar {
    width: 5px;
    height: 2px;
    background: #38bdf8;
    border-radius: 1px;
  }

  .day-cell.is-selected {
    box-shadow: 0 0 0 2px #ffe600, 0 4px 16px rgba(255, 230, 0, 0.25) !important;
  }

  .day-cell.is-range-preview {
    box-shadow: 0 0 0 2.5px #38bdf8, 0 4px 16px rgba(56, 189, 248, 0.35) !important;
    transform: scale(1.02);
    z-index: 8;
  }

  .day-cell.is-range-deselect-preview {
    box-shadow: 0 0 0 2.5px #f43f5e, 0 4px 16px rgba(244, 63, 94, 0.35) !important;
    opacity: 0.72;
    transform: scale(0.98);
    z-index: 8;
  }

  .calendar-range-preview-pill {
    position: absolute;
    bottom: 14px;
    left: 50%;
    z-index: 40;
    transform: translateX(-50%);
    max-width: calc(100% - 20px);
    background: #15384c;
    color: #f0f9ff;
    font-size: 12px;
    font-weight: 700;
    padding: 3px 8px;
    border-radius: var(--radius-full);
    box-shadow: 0 4px 12px rgba(0, 0, 0, 0.6);
    pointer-events: none;
    white-space: nowrap;
    z-index: 40;
    animation: rangePillFadeIn 0.15s ease-out;
  }

  .calendar-range-preview-pill.is-deselect {
    background: #642837;
  }

  @keyframes rangePillFadeIn {
    from {
      opacity: 0;
      transform: translateX(-50%) translateY(4px);
    }
    to {
      opacity: 1;
      transform: translateX(-50%) translateY(0);
    }
  }

</style>
