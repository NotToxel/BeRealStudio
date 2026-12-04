<script lang="ts">
  import NavigationState from '$components/NavigationState.svelte';
  import {
    explorerData,
    calendarCurrentMonth,
    memoriesByDate,
    rawMemoriesByDate,
    openFeedAt,
    openContextMenu,
    activeExplorerView,
    activeFeedMemory,
    explorerFilterCounts,
    activeFilterCount,
    resetFilters,
    showMemoryDebugBadges,
    memoryHeaderSettings,
    selectedMemoryIds,
    lastSelectedMemoryId,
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
    explorerFilter,
  } from '$lib/memoriesStore';
  import DualCameraFrame from './DualCameraFrame.svelte';
  import ChevronLeft from 'lucide-svelte/icons/chevron-left';
  import ChevronRight from 'lucide-svelte/icons/chevron-right';
  import ChevronDown from 'lucide-svelte/icons/chevron-down';
  import CalendarIcon from 'lucide-svelte/icons/calendar';
  import Grid from 'lucide-svelte/icons/layout-grid';
  import Sparkles from 'lucide-svelte/icons/sparkles';
  import RotateCcw from 'lucide-svelte/icons/rotate-ccw';
  import MapPin from 'lucide-svelte/icons/map-pin';
  import Clock from 'lucide-svelte/icons/clock';
  import MessageSquare from 'lucide-svelte/icons/message-square';
  import Check from 'lucide-svelte/icons/check';

  const weekdays = ['MON', 'TUE', 'WED', 'THU', 'FRI', 'SAT', 'SUN'];
  const monthNames = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];

  let isPickerOpen = false;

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
  $: filterKey = `${$explorerFilter.searchQuery}|${$explorerFilter.selectedCountry}|${$explorerFilter.selectedCity}|${$explorerFilter.selectedSuburb}|${$explorerFilter.locationFilter}|${$explorerFilter.btsFilter}|${$explorerFilter.mediaFilter}|${$explorerFilter.captionFilter}|${$explorerFilter.selectedYear}|${$explorerFilter.selectedMonth}`;

  $: if (isFiltering && filterKey !== lastFilterKey) {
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

  $: if (yearMonth && calendarContainerEl) {
    calendarContainerEl.scrollTop = 0;
  }

  let focusedMatchingDate: string | null = null;
  let focusedDateTimer: any = null;

  function jumpToNextMatchingPost() {
    if (allMatchingDates.length === 0) return;
    const currentRef = focusedMatchingDate || `${currentYear}-${String(currentMonthNum).padStart(2, '0')}-01`;
    const nextDates = allMatchingDates.filter((d) => d > currentRef);
    const targetDate = nextDates.length > 0 ? nextDates[0] : allMatchingDates[0];
    jumpToSpecificDate(targetDate);
  }

  function jumpToPrevMatchingPost() {
    if (allMatchingDates.length === 0) return;
    const currentRef = focusedMatchingDate || `${currentYear}-${String(currentMonthNum).padStart(2, '0')}-31`;
    const prevDates = allMatchingDates.filter((d) => d < currentRef);
    const targetDate = prevDates.length > 0 ? prevDates[prevDates.length - 1] : allMatchingDates[allMatchingDates.length - 1];
    jumpToSpecificDate(targetDate);
  }

  function jumpToSpecificDate(targetDate: string) {
    const targetMonth = targetDate.slice(0, 7);
    if (targetMonth !== yearMonth) {
      calendarCurrentMonth.set(targetMonth);
    }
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
        const targetScroll = calendarContainerEl.scrollTop + (elRect.top - containerRect.top) - 120;
        calendarContainerEl.scrollTo({ top: Math.max(0, targetScroll), behavior: 'smooth' });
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

  $: monthMemories = (() => {
    const list: any[] = [];
    for (let d = 1; d <= daysInMonth; d++) {
      const dateStr = `${currentYear}-${String(currentMonthNum).padStart(2, '0')}-${String(d).padStart(2, '0')}`;
      const dayPosts = $memoriesByDate.get(dateStr) || [];
      const rawPosts = $rawMemoriesByDate.get(dateStr) || [];
      const posts = dayPosts.length > 0 ? dayPosts : rawPosts;
      for (const p of posts) list.push(p);
    }
    return list;
  })();

  function handleDayClick(dayNum: number) {
    const dateStr = `${currentYear}-${String(currentMonthNum).padStart(2, '0')}-${String(dayNum).padStart(2, '0')}`;
    const raw = $rawMemoriesByDate.get(dateStr);
    const posts = $memoriesByDate.get(dateStr);
    if (posts && posts.length > 0) {
      openFeedAt(posts[0]);
    } else if (raw && raw.length > 0) {
      openFeedAt(raw[0]);
    }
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

  function handleDayCardClick(dayNum: number, memory: any, posts: any[], dateStr: string, e: MouseEvent) {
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
    handleDayClick(dayNum);
  }

  function handleDayCheckboxClick(dateStr: string, posts: any[], e: MouseEvent) {
    e.stopPropagation();
    if (e.shiftKey) {
      selectCalendarDateRange(dateStr, isFiltering ? $memoriesByDate : ($memoriesByDate.size > 0 ? $memoriesByDate : $rawMemoriesByDate), isFiltering ? undefined : $rawMemoriesByDate);
    } else {
      toggleDateSelection(dateStr, posts);
    }
  }

  function handleDayContextMenu(dateStr: string, primaryPost: any, targetPosts: any[], e: MouseEvent) {
    e.preventDefault();
    e.stopPropagation();

    if (!targetPosts || targetPosts.length === 0) {
      if (primaryPost) openContextMenu(e, primaryPost);
      return;
    }

    if (e.shiftKey) {
      selectCalendarDateRange(dateStr, isFiltering ? $memoriesByDate : ($memoriesByDate.size > 0 ? $memoriesByDate : $rawMemoriesByDate), isFiltering ? undefined : $rawMemoriesByDate);
    } else if (e.ctrlKey || e.metaKey) {
      toggleDateSelection(dateStr, targetPosts);
    } else {
      // If none of this day's posts are selected, select all target posts on this day!
      const anySelected = targetPosts.some((m) => $selectedMemoryIds.has(m.id));
      if (!anySelected) {
        selectedMemoryIds.update((ids) => {
          const next = new Set(ids);
          for (const m of targetPosts) next.add(m.id);
          return next;
        });
        lastSelectedCalendarDate.set(dateStr);
        if (targetPosts.length > 0) {
          lastSelectedMemoryId.set(targetPosts[0].id);
        }
      }
    }

    if (primaryPost) {
      openContextMenu(e, primaryPost);
    }
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Shift') {
      isShiftHeld = true;
    }
    if ($activeFeedMemory) return;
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

<NavigationState name="calendar-picker" bind:value={isPickerOpen} initial={false} layer={true} />
<NavigationState group="calendar-picker" name="calendar-picker-year" bind:value={pickerYear} initial={2024} layer={false} />

<svelte:window
  on:keydown={handleKeydown}
  on:keyup={handleKeyup}
  on:blur={() => { isShiftHeld = false; hoveredDateStr = null; }}
/>

<div class="calendar-view-container" bind:this={calendarContainerEl} data-navigation-scroll="calendar">
  <!-- Sticky Top Header containing BOTH Month Navigation and Weekday Headers in a solid opaque header -->
  <div class="calendar-sticky-topbar">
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

          {#if monthMemories.length > 0}
            <button
              type="button"
              class="cal-month-select-btn"
              class:all-selected={monthMemories.every(m => $selectedMemoryIds.has(m.id))}
              class:some-selected={monthMemories.some(m => $selectedMemoryIds.has(m.id)) && !monthMemories.every(m => $selectedMemoryIds.has(m.id))}
              on:click|stopPropagation={() => toggleMonthSelection(yearMonth, monthMemories)}
              title="Select all memories in {monthTitle}"
            >
              <div class="cal-month-check-box">
                {#if monthMemories.every(m => $selectedMemoryIds.has(m.id))}
                  <Check size={11} strokeWidth={3} />
                {:else if monthMemories.some(m => $selectedMemoryIds.has(m.id))}
                  <div class="indeterminate-bar"></div>
                {/if}
              </div>
              <span>{monthMemories.every(m => $selectedMemoryIds.has(m.id)) ? "Deselect Month" : "Select Month"}</span>
            </button>
          {/if}

          <!-- Rich Month / Year Popover -->
          {#if isPickerOpen}
            <div class="month-picker-popover">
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
                  <span>Latest Month</span>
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

      <!-- Right Side: Filter Quick Control Panel or Key Hint -->
      {#if isFiltering}
        <div class="calendar-filter-control-panel">
          <div class="filter-panel-meta">
            <span class="filter-sparkle">✦</span>
            <span class="filter-stats-text">
              <strong>{allMatchingDates.length}</strong> matching {allMatchingDates.length === 1 ? 'day' : 'days'}
            </span>
          </div>

          <div class="filter-nav-btn-group">
            <button
              type="button"
              class="filter-step-btn"
              disabled={allMatchingDates.length <= 1}
              on:click={jumpToPrevMatchingPost}
              title="Jump to Previous Matching BeReal"
              aria-label="Previous matching post"
            >
              <ChevronLeft size={12} />
              <span>Prev</span>
            </button>

            <button
              type="button"
              class="filter-step-btn next-step-btn"
              disabled={allMatchingDates.length <= 1}
              on:click={jumpToNextMatchingPost}
              title="Jump to Next Matching BeReal"
              aria-label="Next matching post"
            >
              <span>Next</span>
              <ChevronRight size={12} />
            </button>
          </div>
        </div>
      {:else}
        <!-- Arrow Keys Navigation Hint Badge -->
        <div class="scroll-hint-tag" title="Use Left / Right arrow keys to change months">
          <span>← / → to flip months</span>
        </div>
      {/if}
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
      <!-- Empty offset cells before 1st of month -->
      {#each Array(startDayOffset) as _, i}
        <div class="day-cell empty-offset-cell"></div>
      {/each}

      <!-- Actual month days -->
      {#each Array(daysInMonth) as _, i}
        {@const dayNum = i + 1}
        {@const dateStr = `${currentYear}-${String(currentMonthNum).padStart(2, '0')}-${String(dayNum).padStart(2, '0')}`}
        {@const rawPosts = $rawMemoriesByDate.get(dateStr) || []}
        {@const dayPosts = $memoriesByDate.get(dateStr) || []}
        {@const hasRawPost = rawPosts.length > 0}
        {@const hasMatchingPost = dayPosts.length > 0}
        {@const isFilteredOut = isFiltering && hasRawPost && !hasMatchingPost}
        {@const isFilterMatch = isFiltering && hasMatchingPost}
        {@const isFocusedMatch = focusedMatchingDate === dateStr}
        {@const primaryPost = hasMatchingPost ? dayPosts[0] : (hasRawPost ? rawPosts[0] : null)}
        {@const isOnTime = hasRawPost && primaryPost ? !primaryPost.isLate : false}
        {@const isLate = hasRawPost && primaryPost ? primaryPost.isLate : false}
        {@const lateTooltip = primaryPost ? (primaryPost.lateExact ? `${primaryPost.lateExact} (${primaryPost.timeFormatted})` : (primaryPost.lateDuration ? `${primaryPost.lateDuration} (${primaryPost.timeFormatted})` : 'Posted late')) : ''}
        {@const targetPosts = isFiltering ? dayPosts : rawPosts}
        {@const isDaySelected = targetPosts.length > 0 && targetPosts.every(m => $selectedMemoryIds.has(m.id))}
        {@const isDaySomeSelected = targetPosts.some(m => $selectedMemoryIds.has(m.id)) && !isDaySelected}

        <div
          id="calendar-day-{dateStr}"
          class="day-cell"
          class:has-memory={hasRawPost}
          class:is-on-time={isOnTime}
          class:is-filtered-out={isFilteredOut}
          class:is-filter-match={isFilterMatch}
          class:is-focused-match={isFocusedMatch}
          class:is-selected={targetPosts.some(m => $selectedMemoryIds.has(m.id))}
          class:is-range-preview={hasRawPost && previewRange.dates.has(dateStr) && !previewRange.isDeselect}
          class:is-range-deselect-preview={hasRawPost && previewRange.dates.has(dateStr) && previewRange.isDeselect}
          role="button"
          tabindex={hasRawPost ? 0 : -1}
          on:mouseenter={() => { if (hasRawPost) hoveredDateStr = dateStr; }}
          on:mouseleave={() => { if (hoveredDateStr === dateStr) hoveredDateStr = null; }}
          on:click={(e) => hasRawPost && primaryPost && handleDayCardClick(dayNum, primaryPost, targetPosts, dateStr, e)}
          on:contextmenu={(e) => hasRawPost && primaryPost && handleDayContextMenu(dateStr, primaryPost, targetPosts, e)}
          on:keydown={(e) => hasRawPost && primaryPost && (e.key === 'Enter' || e.key === ' ') && handleDayCardClick(dayNum, primaryPost, targetPosts, dateStr, e as any)}
          aria-label={hasRawPost && primaryPost ? `BeReal from ${primaryPost.dateFormatted}, ${isOnTime ? 'On Time' : 'Late'}` : `Day ${dayNum}`}
        >
          {#if hasRawPost && primaryPost}
            <div class="active-day-card">
              <!-- Subtle Day Select Checkbox Button -->
              <button
                type="button"
                class="cal-day-select-checkbox"
                class:is-checked={isDaySelected}
                class:is-some-checked={isDaySomeSelected}
                class:force-visible={$selectedCount > 0 || isShiftHeld}
                class:is-preview-select={previewRange.dates.has(dateStr) && !previewRange.isDeselect}
                class:is-preview-deselect={previewRange.dates.has(dateStr) && previewRange.isDeselect}
                on:click={(e) => handleDayCheckboxClick(dateStr, targetPosts, e)}
                title={isDaySelected ? `Deselect photos on ${dateStr} (Shift-click to range deselect)` : `Select photos on ${dateStr} (Shift-click to range select)`}
                aria-label={isDaySelected ? `Deselect photos on ${dateStr}` : `Select photos on ${dateStr}`}
              >
                {#if isDaySelected}
                  <Check size={11} strokeWidth={3} />
                {:else if isDaySomeSelected}
                  <div class="indeterminate-bar"></div>
                {:else if previewRange.dates.has(dateStr) && !previewRange.isDeselect}
                  <Check size={11} strokeWidth={2.5} class="preview-check" />
                {/if}
              </button>

              {#if hoveredDateStr === dateStr && previewRange.dates.size > 1 && previewRange.dates.has(dateStr)}
                <div class="calendar-range-preview-pill" class:is-deselect={previewRange.isDeselect}>
                  <span>{previewRange.isDeselect ? '− Deselect' : '+ Select'} {previewRange.dates.size} days ({previewRange.count} {previewRange.count === 1 ? 'photo' : 'photos'})</span>
                </div>
              {/if}
              <DualCameraFrame
                primarySrc={primaryPost.primaryPath}
                secondarySrc={primaryPost.secondaryPath}
                primaryAspect={primaryPost.width && primaryPost.height ? primaryPost.width / primaryPost.height : undefined}
                btsSrc={primaryPost.btsPath}
                isVideo={primaryPost.isVideo}
                alt="BeReal {primaryPost.dateFormatted}"
                dayNumberOverlay={String(dayNum)}
                size="sm"
                interactive={false}
                isLate={primaryPost.isLate}
                lateDuration={primaryPost.lateDuration}
                lateExact={primaryPost.lateExact}
                takenAt={primaryPost.takenAt}
                rawJson={primaryPost.rawJson}
                debugInfo={primaryPost.debugInfo}
              />

              <!-- Late indicator badge if isLate is true -->
              {#if isLate && ($memoryHeaderSettings.showLatePillsInCalendar ?? true)}
                <div class="day-late-badge">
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
              <div class="calendar-day-hover-card" role="tooltip">
                <div class="cal-hover-top">
                  <span class="cal-hover-date-val">{primaryPost.dateFormatted}</span>
                  <div class="cal-hover-time-tag">
                    <Clock size={10} class="text-sky-400" />
                    <span>{primaryPost.timeFormatted || 'Unknown time'}</span>
                  </div>
                </div>

                <div class="cal-hover-details">
                  <div class="cal-hover-status-pill" class:is-late={primaryPost.isLate} class:is-ontime={!primaryPost.isLate}>
                    {primaryPost.isLate ? `⚠️ ${primaryPost.lateDuration || 'Late'} (${primaryPost.lateExact || 'Late'})` : '✓ On Time'}
                  </div>

                  {#if primaryPost.city || primaryPost.locationName}
                    <div class="cal-hover-loc-row">
                      <MapPin size={10} class="text-rose-400 flex-shrink-0" />
                      <span class="cal-hover-loc-text">{primaryPost.city || primaryPost.locationName}</span>
                    </div>
                  {:else}
                    <div class="cal-hover-loc-row no-loc">
                      <MapPin size={10} class="text-muted opacity-40 flex-shrink-0" />
                      <span class="cal-hover-loc-text text-muted">No GPS coordinates</span>
                    </div>
                  {/if}

                  {#if primaryPost.caption}
                    <div class="cal-hover-caption-row">
                      <span class="cal-hover-caption-text">{primaryPost.caption}</span>
                    </div>
                  {/if}

                  {#if rawPosts.length > 1}
                    <div class="cal-hover-multi-tag">
                      <span>{rawPosts.length} BeReals on this day</span>
                    </div>
                  {/if}
                </div>
                <div class="cal-hover-tip-arrow"></div>
              </div>
            </div>
          {:else}
            <div class="empty-day-box">
              <span class="empty-day-number">{dayNum}</span>
            </div>
          {/if}
        </div>
      {/each}
    </div>
  {/key}

  <!-- Explore Memories Outline Box Button -->
  <div class="calendar-footer-actions">
    <button
      type="button"
      class="explore-memories-outline-btn"
      on:click={() => activeExplorerView.set('grid')}
      title="Switch to full memories photo grid"
    >
      <Grid size={15} />
      <span>Explore All Memories</span>
    </button>
  </div>
</div>

<style>
  .calendar-view-container {
    --calendar-inset: clamp(8px, 1.6vw, 18px);
    display: flex;
    flex-direction: column;
    gap: 14px;
    background: #0d0d12;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-lg);
    padding: 0 var(--calendar-inset) 24px;
    height: 100%;
    overflow-y: auto;
    overflow-x: hidden;
    position: relative;
  }

  .calendar-sticky-topbar {
    position: sticky;
    top: 0;
    z-index: 35;
    background: #0d0d12;
    padding: 14px var(--calendar-inset) 8px;
    margin-inline: calc(-1 * var(--calendar-inset));
    border-bottom: 1px solid rgba(255, 255, 255, 0.08);
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .calendar-header-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 6px;
    position: relative;
  }

  .weekdays-grid {
    display: grid;
    grid-template-columns: repeat(7, 1fr);
    gap: 8px;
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
    gap: 10px;
  }

  .scroll-hint-tag {
    font-size: 11px;
    font-weight: 500;
    color: var(--text-muted);
    background: #14141d;
    padding: 4px 10px;
    border-radius: var(--radius-full);
    border: 1px solid var(--border-subtle);
    user-select: none;
  }

  .month-title-group {
    position: relative;
  }

  .month-picker-trigger-btn {
    display: inline-flex;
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
    font-size: 16px;
    font-weight: 800;
    color: #ffffff;
    letter-spacing: -0.01em;
  }

  :global(.picker-chevron) {
    color: var(--text-muted);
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
    width: 260px;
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

  .weekdays-grid {
    display: grid;
    grid-template-columns: repeat(7, 1fr);
    gap: 8px;
    text-align: center;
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
    gap: clamp(4px, 0.8vw, 8px);
    border-radius: 14px;
  }

  .day-cell {
    position: relative;
    width: 100%;
    aspect-ratio: 3 / 4;
    border-radius: 12px;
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

  /* Crisp white outline for On-Time BeReals ONLY */
  .day-cell.has-memory.is-on-time {
    border: 2px solid #ffffff;
    box-shadow: 0 0 10px rgba(255, 255, 255, 0.35);
  }

  /* Late BeReals have NO border outline */
  .day-cell.has-memory:not(.is-on-time):not(.is-filter-match) {
    border: none;
    box-shadow: none;
  }

  /* Filtered-out ghost state: soft dimming preserving calendar shape & context */
  .day-cell.has-memory.is-filtered-out {
    opacity: 0.28;
    filter: grayscale(85%) contrast(85%);
    transform: scale(0.96);
    border-color: rgba(255, 255, 255, 0.04);
    box-shadow: none;
  }

  .day-cell.has-memory.is-filtered-out:hover {
    opacity: 0.75;
    filter: grayscale(25%);
    transform: scale(1.02);
    z-index: 6;
  }

  /* Filter-matching highlighted state */
  .day-cell.has-memory.is-filter-match {
    border: 2px solid #38bdf8;
    box-shadow: 0 0 16px rgba(56, 189, 248, 0.4);
    transform: scale(1.01);
  }

  .day-cell.has-memory.is-filter-match:hover {
    transform: scale(1.06);
    box-shadow: 0 8px 24px rgba(56, 189, 248, 0.55);
    z-index: 6;
  }

  .day-cell.has-memory:hover {
    transform: scale(1.05);
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.8);
    z-index: 5;
  }

  .day-cell.has-memory:active {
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
    bottom: calc(100% + 10px);
    left: 50%;
    transform: translateX(-50%) translateY(6px);
    background: rgba(12, 12, 18, 0.96);
    backdrop-filter: blur(16px);
    -webkit-backdrop-filter: blur(16px);
    border: 1px solid rgba(255, 255, 255, 0.16);
    border-radius: 12px;
    padding: 8px 12px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 170px;
    max-width: 220px;
    box-shadow: 0 12px 32px rgba(0, 0, 0, 0.9), 0 0 16px rgba(0, 0, 0, 0.5);
    opacity: 0;
    pointer-events: none;
    transition: all 0.18s cubic-bezier(0.16, 1, 0.3, 1);
    z-index: 60;
  }

  .day-cell.has-memory:hover .calendar-day-hover-card,
  .day-cell.has-memory:focus-visible .calendar-day-hover-card {
    opacity: 1;
    transform: translateX(-50%) translateY(0);
  }

  .cal-hover-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding-bottom: 4px;
    border-bottom: 1px solid rgba(255, 255, 255, 0.08);
  }

  .cal-hover-date-val {
    font-size: 11px;
    font-weight: 700;
    color: #ffffff;
    white-space: nowrap;
  }

  .cal-hover-time-tag {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 10.5px;
    font-variant-numeric: tabular-nums;
    color: #38bdf8;
    white-space: nowrap;
  }

  .cal-hover-details {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .cal-hover-status-pill {
    align-self: flex-start;
    font-size: 9.5px;
    font-weight: 700;
    padding: 1px 6px;
    border-radius: 999px;
  }

  .cal-hover-status-pill.is-ontime {
    background: rgba(16, 185, 129, 0.15);
    color: #34d399;
    border: 1px solid rgba(16, 185, 129, 0.3);
  }

  .cal-hover-status-pill.is-late {
    background: rgba(239, 68, 68, 0.15);
    color: #f87171;
    border: 1px solid rgba(239, 68, 68, 0.3);
  }

  .cal-hover-loc-row,
  .cal-hover-caption-row {
    display: flex;
    align-items: flex-start;
    gap: 5px;
    font-size: 10.5px;
    line-height: 1.3;
  }

  .cal-hover-loc-text {
    color: #f4f4f5;
    font-weight: 500;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .cal-hover-caption-text {
    color: #e4e4e7;
    font-style: italic;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .cal-hover-multi-tag {
    font-size: 9.5px;
    font-weight: 600;
    color: #a1a1aa;
    padding-top: 2px;
  }

  .cal-hover-tip-arrow {
    position: absolute;
    bottom: -5px;
    left: 50%;
    transform: translateX(-50%) rotate(45deg);
    width: 9px;
    height: 9px;
    background: #0c0c12;
    border-bottom: 1px solid rgba(255, 255, 255, 0.16);
    border-right: 1px solid rgba(255, 255, 255, 0.16);
  }

  /* Focused Match Pulse State when stepping with Prev/Next */
  .day-cell.has-memory.is-focused-match {
    border: 3px solid #ffe600;
    box-shadow: 0 0 24px rgba(255, 230, 0, 0.7);
    transform: scale(1.08);
    z-index: 20;
    animation: matchPulse 0.4s ease-out;
  }

  @keyframes matchPulse {
    0% { transform: scale(1); box-shadow: 0 0 0 rgba(255, 230, 0, 0); }
    50% { transform: scale(1.12); box-shadow: 0 0 30px rgba(255, 230, 0, 0.9); }
    100% { transform: scale(1.08); box-shadow: 0 0 24px rgba(255, 230, 0, 0.7); }
  }

  /* Calendar Filter Quick Jump Control Panel in header */
  .calendar-filter-control-panel {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 4px 8px 4px 12px;
    background: rgba(18, 18, 26, 0.95);
    border: 1px solid rgba(56, 189, 248, 0.4);
    border-radius: var(--radius-full);
    box-shadow: 0 4px 16px rgba(0, 0, 0, 0.6);
    animation: fadeIn 0.18s ease-out;
  }

  .filter-panel-meta {
    display: flex;
    align-items: center;
    gap: 5px;
  }

  .filter-stats-text {
    font-size: 11.5px;
    color: #38bdf8;
    white-space: nowrap;
  }

  .filter-stats-text strong {
    color: #ffffff;
  }

  .filter-nav-btn-group {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .filter-step-btn {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    padding: 3px 8px;
    border-radius: var(--radius-sm);
    background: #181826;
    border: 1px solid var(--border-subtle);
    color: #ffffff;
    font-size: 11px;
    font-weight: 700;
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .filter-step-btn:hover:not(:disabled) {
    background: #38bdf8;
    color: #09090b;
    border-color: #38bdf8;
    box-shadow: 0 2px 8px rgba(56, 189, 248, 0.35);
  }

  .filter-step-btn:disabled {
    opacity: 0.3;
    cursor: not-allowed;
  }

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

  .empty-offset-cell {
    background: transparent;
    border: none;
  }

  /* Explore Memories Outline Button */
  .calendar-footer-actions {
    display: flex;
    justify-content: center;
    padding-top: 14px;
    border-top: 1px solid rgba(255, 255, 255, 0.06);
    margin-top: 6px;
  }

  .explore-memories-outline-btn {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 10px 24px;
    background: rgba(56, 189, 248, 0.08);
    border: 1.5px solid rgba(56, 189, 248, 0.4);
    border-radius: var(--radius-full);
    color: #38bdf8;
    font-size: 13px;
    font-weight: 700;
    cursor: pointer;
    transition: all 0.2s cubic-bezier(0.16, 1, 0.3, 1);
    box-shadow: 0 2px 8px rgba(0, 0, 0, 0.4);
  }

  .explore-memories-outline-btn:hover {
    background: #38bdf8;
    color: #09090b;
    border-color: #38bdf8;
    transform: translateY(-1px);
    box-shadow: 0 4px 16px rgba(56, 189, 248, 0.35);
  }

  .cal-month-select-btn {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 2.5px 8px;
    border-radius: var(--radius-full);
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid rgba(255, 255, 255, 0.08);
    color: var(--text-muted);
    font-size: 10.5px;
    font-weight: 500;
    cursor: pointer;
    opacity: 0.55;
    transition: all 0.15s ease;
    margin-left: 6px;
  }

  .month-title-group:hover .cal-month-select-btn,
  .cal-month-select-btn:hover {
    opacity: 1;
    background: rgba(255, 255, 255, 0.08);
    border-color: rgba(255, 255, 255, 0.16);
    color: #e4e4e7;
  }

  .cal-month-select-btn.all-selected {
    opacity: 0.95;
    background: rgba(56, 189, 248, 0.1);
    border-color: rgba(56, 189, 248, 0.45);
    color: #38bdf8;
  }

  .cal-month-select-btn.some-selected {
    opacity: 0.8;
    background: rgba(56, 189, 248, 0.05);
    border-color: rgba(56, 189, 248, 0.25);
    color: #38bdf8;
  }

  .cal-month-check-box {
    width: 13px;
    height: 13px;
    border-radius: 3px;
    border: 1px solid rgba(255, 255, 255, 0.25);
    display: flex;
    align-items: center;
    justify-content: center;
    transition: all 0.15s ease;
  }

  .cal-month-select-btn.all-selected .cal-month-check-box {
    background: #38bdf8;
    border-color: #38bdf8;
    color: #09090b;
  }

  .cal-month-select-btn.some-selected .cal-month-check-box {
    border-color: #38bdf8;
  }

  .cal-day-select-checkbox {
    position: absolute;
    top: 5px;
    left: 5px;
    z-index: 25;
    width: 20px;
    height: 20px;
    border-radius: 50%;
    background: rgba(0, 0, 0, 0.6);
    border: 1.5px solid rgba(255, 255, 255, 0.7);
    color: #000000;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    opacity: 0;
    transform: scale(0.85);
    transition: opacity 0.15s ease, transform 0.15s ease, background 0.15s ease, border-color 0.15s ease;
    backdrop-filter: blur(4px);
  }

  .day-cell:hover .cal-day-select-checkbox,
  .cal-day-select-checkbox.force-visible,
  .cal-day-select-checkbox.is-checked,
  .cal-day-select-checkbox.is-some-checked {
    opacity: 1;
    transform: scale(1);
  }

  .cal-day-select-checkbox:hover {
    border-color: #ffffff;
    background: rgba(0, 0, 0, 0.85);
    transform: scale(1.08);
  }

  .cal-day-select-checkbox.is-checked {
    background: #ffe600;
    border-color: #ffe600;
    box-shadow: 0 2px 6px rgba(0, 0, 0, 0.5);
  }

  .cal-day-select-checkbox.is-some-checked {
    border-color: #ffe600;
    background: rgba(0, 0, 0, 0.7);
  }

  .cal-day-select-checkbox.is-preview-select {
    opacity: 1 !important;
    border-color: #38bdf8 !important;
    background: rgba(56, 189, 248, 0.3) !important;
    color: #ffffff !important;
    transform: scale(1) !important;
  }

  .cal-day-select-checkbox.is-preview-deselect {
    opacity: 1 !important;
    border-color: #f43f5e !important;
    background: rgba(244, 63, 94, 0.35) !important;
    color: #ffffff !important;
    transform: scale(1) !important;
  }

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
    bottom: 8px;
    left: 50%;
    transform: translateX(-50%);
    background: rgba(14, 165, 233, 0.95);
    color: #ffffff;
    font-size: 10px;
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
    background: rgba(225, 29, 72, 0.95);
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

  @media (max-width: 600px) {
    .days-matrix-grid,
    .weekdays-grid {
      gap: 4px;
    }
  }
</style>
