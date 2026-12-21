<script lang="ts">
  import { createViewerLayout } from '$lib/viewerLayout';
  import ReactionStack from './ReactionStack.svelte';
  import { onMount, onDestroy, tick } from 'svelte';
  import {
    filteredMemories,
    photoContentRanks,
    explorerData,
    openFeedAt,
    openContextMenu,
    memoryHeaderSettings,
    memoryWeekday,
    isFirstBeRealOfDay,
    rawMemoriesByDate,
    showMemoryOnMap,
    selectedMemoryIds,
    lastSelectedMemoryId,
    selectedCount,
    toggleMemorySelection,
    selectMemoryRange,
    toggleMonthSelection,
    selectAllFiltered,
    clearSelection,
  } from '$lib/memoriesStore';
  import type { ExplorerMemory } from '$lib/types';
  import DualCameraFrame from './DualCameraFrame.svelte';
  import Images from 'lucide-svelte/icons/images';
  import MapPin from 'lucide-svelte/icons/map-pin';
  import Calendar from 'lucide-svelte/icons/calendar';
  import MessageSquare from 'lucide-svelte/icons/message-square';
  import Clock from 'lucide-svelte/icons/clock';
  import Sparkles from 'lucide-svelte/icons/sparkles';
  import Check from 'lucide-svelte/icons/check';

  createViewerLayout();

  let scrollContainer: HTMLElement | null = null;
  let gridWidth = 0;
  function measureGrid(node: HTMLElement) {
    // Size the initial rows before paint. Only subsequent resizes need a frame.
    if (node.clientWidth) gridWidth = node.clientWidth;
    // Reflowing virtual rows can change the scrollbar and the observed width.
    // Apply that change outside ResizeObserver delivery, once per frame.
    let frame: number | undefined;
    const observer = new ResizeObserver(() => {
      if (frame !== undefined) return;
      frame = requestAnimationFrame(() => {
        frame = undefined;
        const width = node.clientWidth;
        // Preserve scroll geometry while Calendar or Map hides the grid.
        if (width > 0 && width !== gridWidth) gridWidth = width;
      });
    });
    observer.observe(node);
    return { destroy() {
      observer.disconnect();
      if (frame !== undefined) cancelAnimationFrame(frame);
    } };
  }
  let viewportWidth = 0;
  let visibleChunks = new Set<HTMLElement>();
  let chunkObserver: IntersectionObserver | undefined;
  let observerRoot: HTMLElement | null = null;
  $: gap = Math.min(16, Math.max(8, viewportWidth * 0.012));
  $: minColumn = Math.min(205, Math.max(134, viewportWidth * 0.17));
  $: columns = Math.max(1, Math.floor((gridWidth + gap) / (minColumn + gap)));
  // The virtual row reserves space for both the photo and its metadata strip.
  const metadataHeight = 26;
  $: rowHeight = Math.max(0, (gridWidth - gap * (columns - 1)) / columns * 4 / 3) + metadataHeight;

  function observeChunk(node: HTMLElement) {
    const root = node.closest<HTMLElement>('.memories-scroll-viewport');
    if (root !== observerRoot) {
      chunkObserver?.disconnect();
      observerRoot = root;
      chunkObserver = undefined;
    }
    chunkObserver ??= new IntersectionObserver((entries) => {
      // A hidden tab reports every chunk as offscreen. Keep the last viewport
      // mounted so the photos, captions and badges return in the same frame.
      if (!root?.clientWidth) return;
      let changed = false;
      for (const entry of entries) {
        const element = entry.target as HTMLElement;
        if (entry.isIntersecting === visibleChunks.has(element)) continue;
        if (entry.isIntersecting) visibleChunks.add(element);
        else visibleChunks.delete(element);
        changed = true;
      }
      if (changed) visibleChunks = new Set(visibleChunks);
    }, { root, rootMargin: '600px 0px' });
    if (node.dataset.firstMemory === $filteredMemories[0]?.id && root?.scrollTop === 0) {
      visibleChunks = new Set(visibleChunks).add(node);
    }
    chunkObserver.observe(node);
    return {
      destroy() {
        chunkObserver?.unobserve(node);
        if (visibleChunks.delete(node)) visibleChunks = new Set(visibleChunks);
        if (focusedChunk === node) focusedChunk = null;
      },
    };
  }

  $: visibleChunkKeys = new Set([...visibleChunks].map(node => node.dataset.firstMemory));
  let focusedChunk: HTMLElement | null = null;
  let scrubberTrackEl: HTMLElement | null = null;
  let activeScrubMonth = '';
  let activeScrubKey = '';
  let isDraggingScrubber = false;
  let dragFraction = 0;
  let dragMonthIndex: number | null = null;
  let scrollThumbTopPercent = 4;
  $: activeScrubIndex = Math.max(0, monthGroups.findIndex((group) => group.key === activeScrubKey));
  $: scrubberIndex = dragMonthIndex ?? activeScrubIndex;

  interface MonthGroup {
    key: string;
    title: string;
    memories: ExplorerMemory[];
  }

  $: monthGroups = (() => {
    if ($photoContentRanks && $filteredMemories.length) {
      return [{ key: 'photo-matches', title: 'Photo matches', memories: $filteredMemories }];
    }
    const groups: MonthGroup[] = [];
    const map = new Map<string, ExplorerMemory[]>();

    for (const mem of $filteredMemories) {
      const ym = mem.monthKey || 'Unknown';
      if (!map.has(ym)) {
        map.set(ym, []);
      }
      map.get(ym)!.push(mem);
    }

    for (const [ym, items] of map.entries()) {
      let title = ym;
      if (ym !== 'Unknown') {
        try {
          const [y, m] = ym.split('-').map(Number);
          const d = new Date(y, m - 1, 1);
          title = d.toLocaleDateString('en-US', { month: 'long', year: 'numeric' });
        } catch {
          title = ym;
        }
      }
      groups.push({ key: ym, title, memories: items });
    }
    return groups;
  })();

  $: chunkedGroups = monthGroups.map(group => ({
    ...group,
    chunks: Array.from({ length: Math.ceil(group.memories.length / (columns * 4)) }, (_, index) =>
      group.memories.slice(index * columns * 4, (index + 1) * columns * 4)),
  }));

  let calcPositionsTimer: ReturnType<typeof setTimeout> | null = null;

  function scheduleCalculateMonthPositions() {
    if (calcPositionsTimer) clearTimeout(calcPositionsTimer);
    calcPositionsTimer = setTimeout(() => {
      if (typeof requestAnimationFrame !== 'undefined') {
        requestAnimationFrame(() => {
          updateActiveMonth();
        });
      } else {
        updateActiveMonth();
      }
    }, 60);
  }

  $: if (monthGroups.length > 0) {
    scheduleCalculateMonthPositions();
  }

  let isShiftHeld = false;
  let hoveredMemoryId: string | null = null;

  // Index once per Shift gesture instead of scanning the archive on every pointer move.
  $: rangePositions = isShiftHeld && $lastSelectedMemoryId
    ? new Map($filteredMemories.map((memory, index) => [memory.id, index]))
    : null;

  $: previewRange = (() => {
    if (!isShiftHeld || !hoveredMemoryId || !$lastSelectedMemoryId) {
      return { memoryIds: new Set<string>(), isDeselect: false, count: 0 };
    }
    const list = $filteredMemories;
    const lastIdx = rangePositions?.get($lastSelectedMemoryId);
    const hoverIdx = rangePositions?.get(hoveredMemoryId);
    if (lastIdx === undefined || hoverIdx === undefined) {
      return { memoryIds: new Set<string>(), isDeselect: false, count: 0 };
    }
    const start = Math.min(lastIdx, hoverIdx);
    const end = Math.max(lastIdx, hoverIdx);
    const memoryIds = new Set<string>();
    let isDeselect = true;
    for (let index = start; index <= end; index++) {
      const id = list[index].id;
      memoryIds.add(id);
      if (!$selectedMemoryIds.has(id)) isDeselect = false;
    }
    return { memoryIds, isDeselect, count: end - start + 1 };
  })();

  function handleCardClick(memory: ExplorerMemory, e?: MouseEvent) {
    if (e?.ctrlKey || e?.metaKey) {
      e.preventDefault();
      e.stopPropagation();
      toggleMemorySelection(memory.id);
      return;
    }
    if (e?.shiftKey) {
      e.preventDefault();
      e.stopPropagation();
      selectMemoryRange(memory.id, $filteredMemories);
      return;
    }
    openFeedAt(memory);
  }

  function handleCheckboxClick(memoryId: string, e: MouseEvent) {
    e.stopPropagation();
    if (e.shiftKey) {
      selectMemoryRange(memoryId, $filteredMemories);
    } else {
      toggleMemorySelection(memoryId);
    }
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Shift') {
      isShiftHeld = true;
    }
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'a') {
      const activeEl = document.activeElement;
      if (activeEl && (activeEl.tagName === 'INPUT' || activeEl.tagName === 'TEXTAREA')) return;
      e.preventDefault();
      selectAllFiltered($filteredMemories);
    } else if (e.key === 'Escape' && $selectedCount > 0) {
      clearSelection();
    }
  }

  function handleKeyup(e: KeyboardEvent) {
    if (e.key === 'Shift') {
      isShiftHeld = false;
      hoveredMemoryId = null;
    }
  }

  let scrollRafPending = false;

  function updateActiveMonth() {
    if (!scrollContainer?.clientHeight || monthGroups.length === 0) return;
    const { scrollTop, scrollHeight, clientHeight } = scrollContainer;
    const maxScroll = Math.max(1, scrollHeight - clientHeight);

    // If at or near bottom (within 24px of maxScroll), lock to the last month
    if (scrollTop >= maxScroll - 24) {
      const last = monthGroups[monthGroups.length - 1];
      activeScrubMonth = last.title;
      activeScrubKey = last.key;
      scrollThumbTopPercent = 96;
      return;
    }

    // If at or near top (within 24px of top), lock to the first month
    if (scrollTop <= 24) {
      const first = monthGroups[0];
      activeScrubMonth = first.title;
      activeScrubKey = first.key;
      scrollThumbTopPercent = 4;
      return;
    }

    let activeIdx = 0;
    let nextFrac = 0;
    const vRect = scrollContainer.getBoundingClientRect();

    // The month sections are laid out in order. Find the current header
    // without measuring every month we have already scrolled past.
    let low = 0;
    let high = monthGroups.length - 1;
    while (low <= high) {
      const middle = Math.floor((low + high) / 2);
      const section = document.getElementById(`month-group-${monthGroups[middle].key}`);
      if (!section) return;
      if (section.getBoundingClientRect().top - vRect.top <= 50) {
        activeIdx = middle;
        low = middle + 1;
      } else {
        high = middle - 1;
      }
    }

    if (activeIdx < monthGroups.length - 1) {
      const curEl = document.getElementById(`month-group-${monthGroups[activeIdx].key}`);
      const nextEl = document.getElementById(`month-group-${monthGroups[activeIdx + 1].key}`);
      if (curEl && nextEl) {
        const curTop = curEl.getBoundingClientRect().top - vRect.top;
        const nextTop = nextEl.getBoundingClientRect().top - vRect.top;
        const span = Math.max(1, nextTop - curTop);
        nextFrac = Math.min(1, Math.max(0, -curTop / span));
      }
    }

    const currentGroup = monthGroups[activeIdx];
    if (currentGroup) {
      activeScrubMonth = currentGroup.title;
      activeScrubKey = currentGroup.key;
    }

    if (monthGroups.length > 1) {
      const stepPct = 92 / (monthGroups.length - 1);
      scrollThumbTopPercent = 4 + (activeIdx + nextFrac) * stepPct;
    } else {
      scrollThumbTopPercent = 50;
    }
  }

  function handleScroll() {
    if (!scrollRafPending) {
      scrollRafPending = true;
      requestAnimationFrame(() => {
        updateActiveMonth();
        scrollRafPending = false;
      });
    }
  }

  function scrubToMonth(index: number, behavior: 'instant' | 'smooth' = 'instant') {
    const targetIndex = Math.max(0, Math.min(monthGroups.length - 1, index));
    const targetGroup = monthGroups[targetIndex];
    if (!targetGroup) return;

    if (behavior === 'instant') {
      activeScrubMonth = targetGroup.title;
      activeScrubKey = targetGroup.key;
      scrollThumbTopPercent = monthGroups.length > 1
        ? 4 + 92 * targetIndex / (monthGroups.length - 1)
        : 50;
    }

    document.getElementById(`month-group-${targetGroup.key}`)
      ?.scrollIntoView({ behavior, block: 'start' });
  }

  function jumpToMonth(index: number) {
    const reduceMotion = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    scrubToMonth(index, reduceMotion ? 'instant' : 'smooth');
  }

  function handleTrackKeyDown(e: KeyboardEvent) {
    if (e.target !== scrubberTrackEl) return;
    let index = activeScrubIndex;
    switch (e.key) {
      case 'ArrowDown':
      case 'ArrowRight': index++; break;
      case 'ArrowUp':
      case 'ArrowLeft': index--; break;
      case 'Home': index = 0; break;
      case 'End': index = monthGroups.length - 1; break;
      default: return;
    }
    e.preventDefault();
    scrubToMonth(index);
  }

  let dragStartY = 0;
  let dragStartFraction = 0;
  let dragTravel = 0;

  function handleThumbPointerDown(e: PointerEvent) {
    if (e.button !== 0 || !e.isPrimary || !scrubberTrackEl || !scrollContainer) return;
    if (!(e.target instanceof HTMLElement) || !e.target.closest('.timeline-scrubber-thumb')) return;
    dragTravel = scrubberTrackEl.getBoundingClientRect().height * 0.92;
    if (!dragTravel) return;
    e.preventDefault();
    scrubberTrackEl.focus({ preventScroll: true });
    scrubberTrackEl.setPointerCapture(e.pointerId);
    dragStartY = e.clientY;
    dragStartFraction = (scrollThumbTopPercent - 4) / 92;
    dragFraction = dragStartFraction;
    isDraggingScrubber = true;
  }

  function handleTrackPointerMove(e: PointerEvent) {
    if (!isDraggingScrubber || !e.isPrimary) return;
    const distance = e.clientY - dragStartY;
    if (dragMonthIndex === null && Math.abs(distance) <= 3) return;
    dragFraction = Math.max(0, Math.min(1, dragStartFraction + distance / dragTravel));
    dragMonthIndex = Math.round(dragFraction * (monthGroups.length - 1));
  }

  function handleTrackPointerUp(e: PointerEvent) {
    if (!isDraggingScrubber || !e.isPrimary) return;
    if (e.type === 'pointerup') {
      handleTrackPointerMove(e);
      if (dragMonthIndex !== null) scrubToMonth(dragMonthIndex);
    }
    isDraggingScrubber = false;
    dragMonthIndex = null;
  }

  function handleTrackWheel(e: WheelEvent) {
    if (scrollContainer) scrollContainer.scrollTop += e.deltaY;
  }

  onMount(() => {
    updateActiveMonth();
    const resizeObserver = new ResizeObserver(updateActiveMonth);
    if (scrollContainer) {
      resizeObserver.observe(scrollContainer);
    }
    return () => {
      resizeObserver.disconnect();
    };
  });

  onDestroy(() => {
    if (calcPositionsTimer) clearTimeout(calcPositionsTimer);
    chunkObserver?.disconnect();
  });
</script>

<svelte:window
  bind:innerWidth={viewportWidth}
  on:keydown={handleKeydown}
  on:keyup={handleKeyup}
  on:blur={() => { isShiftHeld = false; hoveredMemoryId = null; }}
/>

<div class="memories-grid-wrapper">
  {#if $filteredMemories.length === 0}
    <div class="empty-memories-state">
      <div class="empty-icon-wrap">
        <Images size={28} class="text-muted" />
      </div>
      {#if $explorerData?.memories.length === 0}
        <h3 class="empty-title">This archive has no memories</h3>
        <p class="empty-desc">Use the archive menu to open a different BeReal export.</p>
      {:else}
        <h3 class="empty-title">No memories match your filters</h3>
        <p class="empty-desc">Try clearing your search query or adjusting your filters above.</p>
      {/if}
    </div>
  {:else}
    <div
      bind:this={scrollContainer}
      data-navigation-scroll="memories-grid"
      class="memories-scroll-viewport custom-thick-scrollbar"
      class:has-timeline={monthGroups.length >= 2}
      on:scroll={handleScroll}
    >
      <div class="memories-groups-container" use:measureGrid>
        {#each (gridWidth > 0 ? chunkedGroups : []) as group (group.key)}
          <section id="month-group-{group.key}" class="month-section">
            <!-- BeReal-Style Month Spacer Header -->
            <div class="month-section-header">
              <span class="month-header-title">{group.title}</span>
              <button
                type="button"
                class="month-select-btn"
                class:all-selected={group.memories.every(m => $selectedMemoryIds.has(m.id))}
                class:some-selected={group.memories.some(m => $selectedMemoryIds.has(m.id)) && !group.memories.every(m => $selectedMemoryIds.has(m.id))}
                on:click|stopPropagation={() => toggleMonthSelection(group.key, group.memories)}
                title={group.key === 'photo-matches' ? 'Select all photo matches' : `Select all memories in ${group.title}`}
                aria-pressed={group.memories.every(m => $selectedMemoryIds.has(m.id)) ? true : group.memories.some(m => $selectedMemoryIds.has(m.id)) ? 'mixed' : false}
              >
                <div class="month-check-box">
                  {#if group.memories.every(m => $selectedMemoryIds.has(m.id))}
                    <Check size={11} strokeWidth={3} />
                  {:else if group.memories.some(m => $selectedMemoryIds.has(m.id))}
                    <div class="indeterminate-bar"></div>
                  {/if}
                </div>
                <span>{group.memories.every(m => $selectedMemoryIds.has(m.id)) ? 'Deselect' : 'Select'} {group.key === 'photo-matches' ? 'Matches' : 'Month'}</span>
              </button>
              <div class="month-header-line"></div>
              <span class="month-count-pill">{group.memories.length}</span>
            </div>

            <!-- Grid of BeReals for this month -->
            {#each group.chunks as chunk, index (chunk[0].id)}
              {@const rows = Math.ceil(chunk.length / columns)}
              <div
                class="memories-grid"
                data-first-memory={chunk[0].id}
                use:observeChunk
                style:grid-template-columns="repeat({columns}, minmax(0, 1fr))"
                style:--metadata-height="{metadataHeight}px"
                style:grid-auto-rows="{rowHeight}px"
                style:height="{rows * rowHeight + (rows - 1) * gap}px"
                style:gap="{gap}px"
                style:margin-top={index === 0 ? undefined : `${gap - 14}px`}
                on:focusin={(event) => { focusedChunk = event.currentTarget; }}
                on:focusout={(event) => {
                  if (!event.currentTarget.contains(event.relatedTarget as Node)) focusedChunk = null;
                }}
              >
              {#if visibleChunkKeys.has(chunk[0].id) || focusedChunk?.dataset.firstMemory === chunk[0].id}
              {#each chunk as memory (memory.id)}
                {@const isFirst = isFirstBeRealOfDay(memory, $rawMemoriesByDate)}
                {@const isLateFirst = memory.isLate && isFirst}
                <div
                  class="grid-card-wrap"
                  data-feed-source={memory.id}
                  class:is-selected={$selectedMemoryIds.has(memory.id)}
                  class:is-range-preview={previewRange.memoryIds.has(memory.id) && !previewRange.isDeselect}
                  class:is-range-deselect-preview={previewRange.memoryIds.has(memory.id) && previewRange.isDeselect}
                  role="button"
                  tabindex="0"
                  on:mouseenter={() => { hoveredMemoryId = memory.id; }}
                  on:mouseleave={() => { if (hoveredMemoryId === memory.id) hoveredMemoryId = null; }}
                  on:click={(e) => handleCardClick(memory, e)}
                  on:contextmenu={(e) => openContextMenu(e, memory)}
                  on:keydown={(e) => e.target === e.currentTarget && (e.key === 'Enter' || e.key === ' ') && handleCardClick(memory, e as any)}
                  aria-label="BeReal from {memory.dateFormatted} at {memory.timeFormatted || 'unknown time'}"
                >
                  <!-- Selection Checkbox -->
                  <button
                    type="button"
                    class="card-select-checkbox"
                    class:is-checked={$selectedMemoryIds.has(memory.id)}
                    class:force-visible={$selectedCount > 0 || isShiftHeld}
                    class:is-preview-select={previewRange.memoryIds.has(memory.id) && !previewRange.isDeselect}
                    class:is-preview-deselect={previewRange.memoryIds.has(memory.id) && previewRange.isDeselect}
                    on:click|stopPropagation={(e) => handleCheckboxClick(memory.id, e)}
                    title={$selectedMemoryIds.has(memory.id) ? "Deselect photo (Shift-click to range deselect)" : "Select photo (Shift-click to range select)"}
                    aria-label={$selectedMemoryIds.has(memory.id) ? "Deselect photo" : "Select photo"}
                    aria-pressed={$selectedMemoryIds.has(memory.id)}
                  >
                    {#if $selectedMemoryIds.has(memory.id)}
                      <Check size={12} strokeWidth={3} />
                    {:else if previewRange.memoryIds.has(memory.id) && !previewRange.isDeselect}
                      <Check size={12} strokeWidth={2.5} class="preview-check" />
                    {/if}
                  </button>

                  {#if hoveredMemoryId === memory.id && previewRange.memoryIds.size > 1 && previewRange.memoryIds.has(memory.id)}
                    <div class="grid-range-preview-pill">
                      <span>{previewRange.isDeselect ? '− Deselect' : '+ Select'} {previewRange.count} {previewRange.count === 1 ? 'photo' : 'photos'}</span>
                    </div>
                  {/if}
                  <DualCameraFrame thumbnail
                    primarySrc={memory.primaryPath}
                    secondarySrc={memory.secondaryPath}
                    primaryAspect={memory.width && memory.height ? memory.width / memory.height : undefined}
                    btsSrc={memory.btsPath}
                    isVideo={memory.isVideo}
                    alt="BeReal {memory.dateFormatted}"
                    dayNumberOverlay={memory.dayNumber}
                    badgeText={memory.btsPath ? 'BTS' : ''}
                    size="md"
                    interactive={false}
                    allowPreviewSwap={true}
                    isLate={isLateFirst}
                    lateDuration={isLateFirst ? memory.lateDuration : undefined}
                    lateExact={isLateFirst ? memory.lateExact : undefined}
                    takenAt={memory.takenAt}
                    rawJson={memory.rawJson}
                    debugInfo={memory.debugInfo}
                  />

                  <div class="card-overlays">
                    {#if memory.caption?.trim()}
                      <div class="card-caption-hover-bubble" role="tooltip">
                        <span class="caption-bubble-text">{memory.caption}</span>
                      </div>
                    {/if}
                    {#if memory.social}<ReactionStack {memory} compact/>{/if}
                  </div>

                  <!-- Hover Overlay Subtext info -->
                  <div class="card-caption-strip">
                    <div class="card-date-wrap">
                      <span class="card-date-text">{memory.dateFormatted}</span>
                      {#if memory.caption}
                        <span class="card-caption-dot" title="Has caption" aria-label="Has caption"></span>
                      {/if}
                      
                      <!-- Rich Date & Time Tooltip Popover -->
                      <div class="date-rich-tooltip" role="tooltip">
                        {#if $memoryHeaderSettings.showWeekdays}
                          <span class="tooltip-time-val">{memoryWeekday(memory)}</span>
                        {/if}
                        <div class="tooltip-row">
                          <Clock size={11} class="text-sky-400" />
                          <span class="tooltip-time-val">{memory.timeFormatted || 'Unknown time'}</span>
                        </div>
                        {#if isLateFirst || !isFirst}
                          <div class="tooltip-subtag" class:is-late={isLateFirst}>
                            {isLateFirst ? (memory.lateExact || memory.lateDuration || 'Late') : 'Bonus BeReal'}
                          </div>
                        {/if}
                        <div class="tooltip-tip-arrow"></div>
                      </div>
                    </div>

                    <div class="card-meta-right">
                      {#if isLateFirst && ($memoryHeaderSettings.showLatePillsInGrid ?? true)}
                        <div class="card-late-wrap">
                          <span class="card-late-pill">
                            {memory.lateDuration || 'Late'}
                          </span>
                          <!-- Rich Late Tooltip Popover -->
                          <div class="late-rich-tooltip" role="tooltip">
                            <div class="late-tooltip-title">Posted late</div>
                            <div class="late-tooltip-desc">{memory.lateExact || memory.lateDuration || 'Posted after BeReal alert'}</div>
                            <div class="tooltip-tip-arrow"></div>
                          </div>
                        </div>
                      {/if}

                      {#if memory.locationName || memory.location}
                        <div class="card-loc-wrap">
                          {#if memory.location}
                            <button type="button" class="card-loc-pill is-link" aria-label="Show {memory.locationName || memory.city || 'this memory'} on map" on:click|stopPropagation={() => showMemoryOnMap(memory)}>
                              <MapPin size={10} class="flex-shrink-0" />
                              <span class="card-loc-text">{memory.city || memory.locationName || 'Location'}</span>
                            </button>
                          {:else}
                            <span class="card-loc-pill">
                              <MapPin size={10} class="flex-shrink-0" />
                              <span class="card-loc-text">{memory.city || memory.locationName}</span>
                            </span>
                          {/if}
                          <!-- Rich Location Tooltip Popover -->
                          <div class="loc-rich-tooltip" role="tooltip">
                            <div class="loc-tooltip-title">{memory.locationName || 'Location'}</div>
                            {#if memory.location}
                              <div class="loc-tooltip-coords tabular-nums">
                                {memory.location.latitude.toFixed(4)}°, {memory.location.longitude.toFixed(4)}°
                              </div>
                              <div class="loc-tooltip-action">Click to view on map</div>
                            {/if}
                            <div class="tooltip-tip-arrow"></div>
                          </div>
                        </div>
                      {/if}
                    </div>
                  </div>
                </div>
              {/each}
              {:else}
                <!-- Paint the reserved slots before the observer mounts the photo cards. -->
                {#each chunk as memory (memory.id)}
                  <div class="grid-card-placeholder" aria-hidden="true"></div>
                {/each}
              {/if}
              </div>
            {/each}
          </section>
        {/each}
      </div>
    </div>

    <!-- Scrollbar for the retained timeline grid -->
    {#if monthGroups.length >= 2}
      <div
        bind:this={scrubberTrackEl}
        class="timeline-scrubber-track"
        class:is-dragging={isDraggingScrubber}
        role="slider"
        tabindex="0"
        aria-label="Timeline Month Scrubber"
        aria-orientation="vertical"
        aria-valuemin={1}
        aria-valuemax={monthGroups.length}
        aria-valuenow={Math.min(scrubberIndex + 1, monthGroups.length)}
        aria-valuetext={monthGroups[scrubberIndex]?.title ?? activeScrubMonth}
        on:keydown={handleTrackKeyDown}
        on:pointerdown={handleThumbPointerDown}
        on:pointermove={handleTrackPointerMove}
        on:pointerup={handleTrackPointerUp}
        on:pointercancel={handleTrackPointerUp}
        on:lostpointercapture={handleTrackPointerUp}
        on:wheel|passive={handleTrackWheel}
      >
        <div class="timeline-line-rail"></div>

        <!-- Dynamic Drag Thumb Indicator -->
        <div
          class="timeline-scrubber-thumb"
          style:top="{isDraggingScrubber ? 4 + dragFraction * 92 : scrollThumbTopPercent}%"
        >
          {#if isDraggingScrubber && monthGroups[scrubberIndex]}
            <span class="month-hover-tooltip" aria-hidden="true">
              <span class="month-tooltip-title">{monthGroups[scrubberIndex].title}</span>
              <span class="tooltip-arrow"></span>
            </span>
          {/if}
        </div>

        {#each monthGroups as group, index (group.key)}
          {#if group.key !== (activeScrubKey || monthGroups[0].key)}
            <button
              type="button"
              class="timeline-month-dot"
              style:top="{4 + (index / (monthGroups.length - 1)) * 92}%"
              tabindex="-1"
              aria-label="Jump to {group.title}"
              on:click={() => jumpToMonth(index)}
            >
              <span class="dot-inner-core"></span>
              <span class="month-hover-tooltip" aria-hidden="true">
                <span class="month-tooltip-title">{group.title}</span>
                <span class="month-tooltip-badge">
                  {group.memories.length} {group.memories.length === 1 ? 'post' : 'posts'}
                </span>
                <span class="tooltip-arrow"></span>
              </span>
            </button>
          {/if}
        {/each}
      </div>
    {/if}
  {/if}
</div>

<style>
  .memories-grid-wrapper {
    position: relative;
    width: 100%;
    height: 100%;
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .memories-scroll-viewport {
    flex: 1;
    min-height: 0;
    width: 100%;
    height: 100%;
    overflow-y: auto;
    overflow-x: hidden;
    padding-bottom: 24px;
    position: relative;
    scroll-behavior: auto;
    overscroll-behavior-y: contain;
    -webkit-overflow-scrolling: touch;
  }

  .memories-scroll-viewport.has-timeline {
    padding-right: 42px;
    scrollbar-width: none;
  }

  .memories-scroll-viewport.has-timeline::-webkit-scrollbar {
    display: none;
    width: 0;
    height: 0;
  }

  .memories-groups-container {
    display: flex;
    flex-direction: column;
    gap: 32px;
    width: 100%;
    padding-bottom: 60px;
  }

  .month-section {
    display: flex;
    flex-direction: column;
    gap: 14px;
    width: 100%;
  }

  /* BeReal Style Month Spacers / Divider */
  .month-section-header {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 6px 0 2px 0;
  }

  .month-header-title {
    font-size: 15px;
    font-weight: 800;
    color: #f4f4f5;
    letter-spacing: -0.01em;
    white-space: nowrap;
  }

  .month-header-line {
    flex: 1;
    height: 1px;
    background: linear-gradient(90deg, rgba(255, 255, 255, 0.15) 0%, rgba(255, 255, 255, 0.03) 100%);
  }

  .month-count-pill {
    font-size: 11px;
    font-weight: 700;
    color: var(--text-muted);
    background: rgba(255, 255, 255, 0.06);
    padding: 2px 8px;
    border-radius: var(--radius-full);
  }

  .memories-grid {
    display: grid;
    flex: none;
    width: 100%;
  }

  .grid-card-placeholder {
    margin-bottom: var(--metadata-height);
    border-radius: 16px;
    background: var(--bg-card-hover);
  }

  .grid-card-wrap {
    --selection-accent: color-mix(in srgb, var(--accent-yellow) 45%, white);
    position: relative;
    cursor: pointer;
    border-radius: 18px;
    transition: transform 0.22s cubic-bezier(0.34, 1.56, 0.64, 1);
    outline: none;
    min-height: 0;
  }

  .grid-card-wrap:hover {
    --thumbnail-outline: 1px solid var(--border-focus);
    --thumbnail-outline-offset: -1px;
    z-index: 5;
  }

  .grid-card-wrap > :global(.bereal-frame-container) {
    max-height: calc(100% - var(--metadata-height));
    outline: var(--thumbnail-outline, none);
    outline-offset: var(--thumbnail-outline-offset, 0);
  }

  .grid-card-wrap:active {
    transform: scale(0.96);
    transition: transform 0.08s ease;
  }

  .grid-card-wrap.is-selected {
    --thumbnail-outline: 2px solid var(--selection-accent);
    --thumbnail-outline-offset: -2px;
  }

  .grid-card-wrap.is-selected > :global(.bereal-frame-container) {
    transform: perspective(900px) rotateX(5deg) scale(0.96);
  }

  @media (prefers-reduced-motion: no-preference) {
    .grid-card-wrap > :global(.bereal-frame-container) {
      transition: transform 0.15s ease-out;
    }
  }

  .grid-card-wrap.is-range-preview {
    --thumbnail-outline: 1px dashed var(--selection-accent);
    --thumbnail-outline-offset: -1px;
    transform: translateY(-2px) scale(1.01);
    z-index: 8;
  }

  .grid-card-wrap.is-range-deselect-preview {
    --thumbnail-outline: 1px dashed var(--selection-accent);
    --thumbnail-outline-offset: -1px;
    opacity: 0.72;
    transform: scale(0.98);
    z-index: 8;
  }

  :global(html[data-focus-modality="pointer"]) .grid-card-wrap:focus-visible {
    outline: none;
  }

  :global(html[data-focus-modality="keyboard"]) .grid-card-wrap:focus-visible {
    --thumbnail-outline: 2px solid var(--selection-accent);
    --thumbnail-outline-offset: -3px;
  }

  .card-select-checkbox {
    position: absolute;
    top: 8px;
    left: 8px;
    z-index: 25;
    width: 24px;
    height: 24px;
    border-radius: 50%;
    background: rgba(0, 0, 0, 0.55);
    border: 2px solid rgba(255, 255, 255, 0.7);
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

  .card-select-checkbox::after {
    content: '';
    position: absolute;
    inset: -6px;
  }

  .grid-card-wrap:hover .card-select-checkbox,
  .card-select-checkbox:focus-visible,
  .card-select-checkbox.force-visible,
  .card-select-checkbox.is-checked {
    opacity: 1;
    transform: scale(1);
  }

  .card-select-checkbox:hover {
    border-color: #ffffff;
    background: rgba(0, 0, 0, 0.8);
    transform: scale(1.08);
  }

  .card-select-checkbox.is-checked {
    background: var(--selection-accent);
    border-color: transparent;
    box-shadow: 0 2px 8px rgba(0, 0, 0, 0.5);
  }

  .card-select-checkbox.is-preview-select,
  .card-select-checkbox.is-preview-deselect {
    opacity: 1;
    border: 2px dashed var(--selection-accent);
    background: rgba(0, 0, 0, 0.75);
    color: var(--selection-accent);
    transform: scale(1);
  }

  .card-select-checkbox.is-preview-deselect {
    opacity: 0.65;
  }

  .grid-range-preview-pill {
    position: absolute;
    bottom: 34px;
    left: 50%;
    transform: translateX(-50%);
    background: var(--selection-accent);
    color: #15151f;
    font-size: var(--type-caption);
    font-weight: 700;
    padding: 3px 8px;
    border-radius: var(--radius-full);
    box-shadow: 0 4px 12px rgba(0, 0, 0, 0.6);
    pointer-events: none;
    white-space: nowrap;
    z-index: 40;
    animation: gridRangePillFadeIn 0.15s ease-out;
  }

  @keyframes gridRangePillFadeIn {
    from {
      opacity: 0;
      transform: translateX(-50%) translateY(4px);
    }
    to {
      opacity: 1;
      transform: translateX(-50%) translateY(0);
    }
  }

  .month-select-btn {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 2.5px 8px;
    border-radius: var(--radius-full);
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid rgba(255, 255, 255, 0.08);
    color: var(--text-muted);
    font-size: var(--type-caption);
    font-weight: 500;
    cursor: pointer;
    opacity: 0.55;
    transition: opacity 0.15s ease, background-color 0.15s ease, border-color 0.15s ease, color 0.15s ease;
    margin-left: 6px;
  }

  .month-section-header:hover .month-select-btn,
  .month-select-btn:focus-visible,
  .month-select-btn:hover {
    opacity: 1;
    background: rgba(255, 255, 255, 0.08);
    border-color: rgba(255, 255, 255, 0.16);
    color: #e4e4e7;
  }

  .month-select-btn.all-selected {
    opacity: 0.95;
    background: rgba(56, 189, 248, 0.1);
    border-color: rgba(56, 189, 248, 0.45);
    color: #38bdf8;
  }

  .month-select-btn.some-selected {
    opacity: 0.8;
    background: rgba(56, 189, 248, 0.05);
    border-color: rgba(56, 189, 248, 0.25);
    color: #38bdf8;
  }

  .month-check-box {
    width: 13px;
    height: 13px;
    border-radius: 3px;
    border: 1px solid rgba(255, 255, 255, 0.25);
    display: flex;
    align-items: center;
    justify-content: center;
    transition: background-color 0.15s ease, border-color 0.15s ease;
  }

  .month-select-btn.all-selected .month-check-box {
    background: #38bdf8;
    border-color: #38bdf8;
    color: #09090b;
  }

  .month-select-btn.some-selected .month-check-box {
    border-color: #38bdf8;
  }

  .indeterminate-bar {
    width: 5px;
    height: 2px;
    background: #38bdf8;
    border-radius: 1px;
  }

  /* Sleek & High-Performance Caption Floating Overlay on Photo Hover */
  .card-overlays {
    position: absolute;
    inset: auto 9px calc(var(--metadata-height) + 8px);
    display: grid;
    gap: 8px;
    pointer-events: none;
    z-index: 15;
  }
  .card-overlays :global(.stack.compact) { position: static; }
  .card-caption-hover-bubble {
    min-width: 0;
    overflow-wrap: anywhere;
    background: rgba(10, 10, 14, 0.84);
    backdrop-filter: blur(10px);
    border-radius: 9px;
    padding: 7px 9px;
    opacity: 0;
    visibility: hidden;
    transform: translateY(4px);
    pointer-events: none;
    transition: opacity 0.16s ease, transform 0.16s cubic-bezier(0.16, 1, 0.3, 1), visibility 0.16s ease;
    z-index: 15;
    text-align: left;
  }

  .grid-card-wrap:hover .card-caption-hover-bubble,
  :global(html[data-focus-modality="keyboard"]) .grid-card-wrap:focus-visible .card-caption-hover-bubble {
    opacity: 1;
    visibility: visible;
    transform: translateY(0);
  }

  .caption-bubble-text {
    font-size: 12px;
    font-weight: 550;
    color: #f1f5f9;
    line-height: 1.4;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .card-caption-strip {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 4px;
    box-sizing: border-box;
    height: var(--metadata-height);
    padding: 5px 2px 2px;
    font-size: 11px;
    line-height: 14px;
    color: var(--text-secondary);
    min-width: 0;
  }

  /* Rich Date & Time Tooltip Popover */
  .card-date-wrap {
    position: relative;
    display: inline-flex;
    align-items: center;
    cursor: default;
    min-width: 0;
    flex: 1 1 auto;
    overflow: hidden;
  }

  .card-caption-dot {
    display: inline-block;
    width: 4px;
    height: 4px;
    border-radius: 50%;
    background: #38bdf8;
    margin-left: 4px;
    flex-shrink: 0;
    box-shadow: 0 0 3px rgba(56, 189, 248, 0.6);
    opacity: 0.85;
  }

  .date-rich-tooltip,
  .late-rich-tooltip,
  .loc-rich-tooltip {
    position: absolute;
    bottom: calc(100% + 8px);
    left: 50%;
    transform: translateX(-50%) translateY(4px);
    background: rgba(13, 13, 20, 0.96);
    border: 1px solid rgba(255, 255, 255, 0.15);
    border-radius: 10px;
    padding: 6px 10px;
    display: flex;
    flex-direction: column;
    gap: 4px;
    white-space: nowrap;
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.85);
    opacity: 0;
    visibility: hidden;
    pointer-events: none;
    transition: opacity 0.16s ease, transform 0.16s cubic-bezier(0.16, 1, 0.3, 1), visibility 0.16s ease;
    z-index: 50;
  }

  .card-date-wrap:hover .date-rich-tooltip,
  .card-late-wrap:hover .late-rich-tooltip,
  .card-loc-wrap:hover .loc-rich-tooltip {
    opacity: 1;
    visibility: visible;
    transform: translateX(-50%) translateY(0);
  }

  .card-loc-wrap:focus-within .loc-rich-tooltip {
    opacity: 1;
    visibility: visible;
  }

  /* Align right-hand meta tooltips to the right edge to avoid screen overflow */
  .card-meta-right .loc-rich-tooltip,
  .card-meta-right .late-rich-tooltip {
    left: auto;
    right: 0;
    transform: translateY(4px);
  }

  .card-meta-right .card-late-wrap:hover .late-rich-tooltip,
  .card-meta-right .card-loc-wrap:hover .loc-rich-tooltip {
    transform: translateY(0);
  }

  .card-meta-right .tooltip-tip-arrow {
    left: auto;
    right: 12px;
    transform: rotate(45deg);
  }

  .tooltip-tip-arrow {
    position: absolute;
    bottom: -4px;
    left: 50%;
    transform: translateX(-50%) rotate(45deg);
    width: 8px;
    height: 8px;
    background: #0d0d14;
    border-bottom: 1px solid rgba(255, 255, 255, 0.15);
    border-right: 1px solid rgba(255, 255, 255, 0.15);
  }

  .tooltip-row {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .tooltip-time-val {
    font-size: 11.5px;
    font-weight: 700;
    color: #ffffff;
    font-variant-numeric: tabular-nums;
  }

  .tooltip-subtag {
    font-size: var(--type-caption);
    font-weight: 700;
    padding: 1px 6px;
    border-radius: 999px;
  }

  .tooltip-subtag.is-late {
    background: rgba(239, 68, 68, 0.15);
    color: #f87171;
    border: 1px solid rgba(239, 68, 68, 0.3);
  }

  .late-tooltip-title {
    font-size: 11px;
    font-weight: 700;
    color: #f87171;
  }

  .late-tooltip-desc {
    font-size: var(--type-caption);
    color: var(--text-secondary);
  }

  .loc-tooltip-title {
    font-size: 11px;
    font-weight: 700;
    color: #ffffff;
  }

  .loc-tooltip-coords {
    font-size: var(--type-caption);
    font-variant-numeric: tabular-nums;
    color: #38bdf8;
  }

  .loc-tooltip-action {
    color: var(--text-secondary);
    font-size: var(--type-caption);
    font-weight: 700;
  }

  .card-late-wrap {
    position: relative;
    display: inline-flex;
    align-items: center;
    flex-shrink: 0;
  }

  .card-loc-wrap {
    position: relative;
    display: inline-flex;
    align-items: center;
    min-width: 0;
    max-width: 100%;
    flex-shrink: 1;
  }

  .card-date-text {
    font-weight: 600;
    color: var(--text-main);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    min-width: 0;
    font-size: var(--type-caption);
  }

  .card-meta-right {
    display: flex;
    align-items: center;
    gap: 4px;
    margin-left: auto;
    flex-shrink: 0;
    max-width: 55%;
  }

  .card-late-pill {
    display: inline-flex;
    align-items: center;
    padding: 1px 5px;
    background: rgba(239, 68, 68, 0.12);
    border: 1px solid rgba(239, 68, 68, 0.3);
    color: #f87171;
    font-size: 9.5px;
    font-weight: 700;
    border-radius: var(--radius-full);
    white-space: nowrap;
    cursor: help;
    transition: background-color 0.15s ease, border-color 0.15s ease, color 0.15s ease, transform 0.15s ease;
  }

  .card-late-pill:hover {
    background: rgba(239, 68, 68, 0.22);
    border-color: #ef4444;
    color: #ffffff;
    transform: scale(1.05);
  }

  .card-loc-pill {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    font-size: var(--type-caption);
    color: var(--text-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 72px;
    border: 0;
    padding: 0;
    background: none;
    font-family: inherit;
  }

  .card-loc-pill.is-link {
    color: var(--text-muted);
    cursor: pointer;
    text-decoration: underline;
    text-decoration-color: transparent;
    text-underline-offset: 2px;
    transition: color 0.16s ease, text-decoration-color 0.16s ease;
  }

  .card-loc-pill.is-link:hover,
  .card-loc-pill.is-link:focus-visible {
    color: var(--text-main);
    text-decoration-color: var(--text-secondary);
  }

  .card-loc-pill.is-link:focus-visible {
    outline: 2px solid #7dd3fc;
    outline-offset: 3px;
    border-radius: 2px;
  }

  .card-loc-text {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    min-width: 0;
  }

  /* Fixed Vertical Timeline Fast Scrubber Track */
  .timeline-scrubber-track {
    position: absolute;
    right: 6px;
    top: 14px;
    bottom: 24px;
    width: 24px;
    display: flex;
    align-items: center;
    justify-content: center;
    touch-action: none;
    user-select: none;
    z-index: 30;
  }

  .timeline-scrubber-track.is-dragging,
  .timeline-scrubber-track.is-dragging .timeline-scrubber-thumb {
    cursor: grabbing;
  }

  .timeline-scrubber-track:focus-visible {
    outline: 2px solid var(--border-focus);
    outline-offset: -2px;
    border-radius: var(--radius-full);
  }

  .timeline-line-rail {
    position: absolute;
    top: 4%;
    bottom: 4%;
    width: 3px;
    background: rgba(255, 255, 255, 0.16);
    border-radius: 999px;
    transition: background 0.15s ease;
  }

  .timeline-scrubber-track:hover .timeline-line-rail {
    background: rgba(255, 255, 255, 0.32);
  }

  .timeline-scrubber-thumb {
    position: absolute;
    left: 50%;
    transform: translate(-50%, -50%);
    width: 10px;
    height: 22px;
    background: #bae6fd;
    border-radius: var(--radius-full);
    box-shadow: 0 2px 6px rgba(0, 0, 0, 0.55);
    cursor: grab;
    transition: background 0.15s ease;
    z-index: 35;
  }

  .timeline-scrubber-thumb::before {
    content: '';
    position: absolute;
    inset: -4px -7px;
  }

  .timeline-scrubber-track.is-dragging .timeline-scrubber-thumb,
  .timeline-scrubber-thumb:hover,
  .timeline-scrubber-track:focus-visible .timeline-scrubber-thumb {
    background: #7dd3fc;
  }

  .timeline-month-dot {
    position: absolute;
    left: 50%;
    transform: translate(-50%, -50%);
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: transparent;
    border: none;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    padding: 0;
    z-index: 32;
    transition: transform 0.15s ease;
  }

  .timeline-month-dot:hover {
    transform: translate(-50%, -50%) scale(1.35);
    z-index: 34;
  }

  /* Sleek Hover Tooltip Popover for Month Dots */
  .month-hover-tooltip {
    position: absolute;
    right: calc(100% + 12px);
    top: 50%;
    transform: translateY(-50%) translateX(6px) scale(0.95);
    background: rgba(14, 14, 22, 0.96);
    border: 1px solid rgba(56, 189, 248, 0.35);
    backdrop-filter: blur(12px);
    -webkit-backdrop-filter: blur(12px);
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.8), 0 0 12px rgba(56, 189, 248, 0.15);
    border-radius: var(--radius-full);
    padding: 5px 12px;
    display: inline-flex;
    align-items: center;
    gap: 8px;
    white-space: nowrap;
    opacity: 0;
    pointer-events: none;
    transition: opacity 0.16s ease, transform 0.16s cubic-bezier(0.16, 1, 0.3, 1);
    z-index: 100;
  }

  .timeline-scrubber-track:not(.is-dragging) .timeline-month-dot:hover .month-hover-tooltip,
  .timeline-scrubber-thumb .month-hover-tooltip {
    opacity: 1;
    transform: translateY(-50%) translateX(0) scale(1);
  }

  .month-tooltip-title {
    font-size: 12px;
    font-weight: 700;
    color: #ffffff;
    letter-spacing: -0.01em;
  }

  .month-tooltip-badge {
    font-size: var(--type-caption);
    font-weight: 700;
    color: #38bdf8;
    background: rgba(56, 189, 248, 0.14);
    padding: 1px 6px;
    border-radius: var(--radius-full);
    border: 1px solid rgba(56, 189, 248, 0.25);
  }

  .tooltip-arrow {
    position: absolute;
    right: -4px;
    top: 50%;
    transform: translateY(-50%) rotate(45deg);
    width: 7px;
    height: 7px;
    background: #0e0e16;
    border-top: 1px solid rgba(56, 189, 248, 0.35);
    border-right: 1px solid rgba(56, 189, 248, 0.35);
  }

  .dot-inner-core {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: rgba(255, 255, 255, 0.4);
    border: 1px solid rgba(0, 0, 0, 0.5);
    transition: background-color 0.18s ease, transform 0.18s ease;
  }

  .timeline-month-dot:hover .dot-inner-core {
    background: #ffffff;
    transform: scale(1.2);
  }

  .empty-memories-state {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    padding: 70px 20px;
    text-align: center;
    background: #0d0d13;
    border: 1px dashed var(--border-medium);
    border-radius: var(--radius-xl);
  }

  .empty-icon-wrap {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 60px;
    height: 60px;
    border-radius: 50%;
    background: #15151f;
    margin-bottom: 16px;
  }

  .empty-title {
    font-size: 16px;
    font-weight: 700;
    color: var(--text-main);
    margin-bottom: 6px;
  }

  .empty-desc {
    font-size: 13px;
    color: var(--text-secondary);
    max-width: 360px;
  }
</style>
