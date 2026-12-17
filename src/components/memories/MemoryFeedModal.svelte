<script lang="ts">
  import { createViewerLayout } from '$lib/viewerLayout';
  import { tick, onDestroy } from 'svelte';
  import { fade } from 'svelte/transition';
  import { prefersReducedMotion } from 'svelte/motion';
  import { cubicOut } from 'svelte/easing';
  import type { ExplorerMemory } from '$lib/types';
  import {
    exportModalState,
    globalPerspective,
    activeExplorerView,
    activeFeedMemory,
    activeFeedIndex,
    closeFeed,
    filteredMemories,
    explorerData,
    memoryHeaderSettings,
    showMemoryDebugBadges,
    formatMemoryLocation,
    formatMemoryTimeTag,
    isLateBeReal,
    formatMemoryCaptureTime,
    showMemoryOnMap,
  } from '$lib/memoriesStore';
  import { handleQuickDownload } from '$lib/downloadMemory';
  import { details, libraryOwner, profile } from '$lib/morphe';
  import MusicLine from './MusicLine.svelte';
  import FeedDisplay from './FeedDisplay.svelte';
  import ReactionStack from './ReactionStack.svelte';
  import DualCameraFrame from './DualCameraFrame.svelte';
  import MemoryActionMenu from './MemoryActionMenu.svelte';
  import PerspectiveSwitcher from './PerspectiveSwitcher.svelte';
  import ArrowLeft from 'lucide-svelte/icons/arrow-left';
  import Info from 'lucide-svelte/icons/info';
  import MessageSquare from 'lucide-svelte/icons/message-square';
  import Download from 'lucide-svelte/icons/download';

  const { layouts, perspective, forExport } = createViewerLayout();

  const gap = 18;
  let measured = new Map<string, number>();
  let feedWidth = 0;
  $: showInteractions = $memoryHeaderSettings.showInteractions;
  // Keep measurements when stepping between cards in the same feed.
  $: { feedWidth; showInteractions; $filteredMemories; measured = new Map(); }
  $: offsets = cardOffsets($filteredMemories, measured, showInteractions);
  function cardOffsets(items: ExplorerMemory[], heights: Map<string, number>, show: boolean) {
    const positions = [0];
    for (const item of items) {
      const comments = show ? Math.min(item.social?.comments.length || 0, 3) : 0;
      const estimate = 735 + (comments ? 35 + comments * 23 : 0);
      positions.push(positions[positions.length - 1] + (heights.get(item.id) ?? estimate) + gap);
    }
    return positions;
  }
  function measure(node: HTMLElement, id: string) {
    const observer = new ResizeObserver(() => {
      const height = node.offsetHeight;
      if (height && measured.get(id) !== height) measured = measured.set(id, height);
    });
    observer.observe(node);
    return { destroy: () => observer.disconnect() };
  }
  function center(idx:number, vh:number) {
    return Math.max(0, offsets[idx] - Math.max(0, (vh - (offsets[idx + 1] - offsets[idx])) / 2));
  }

  let scrollContainer: HTMLElement | null = null;
  let activeIndex = 0;
  let lastJumpedId: string | null = null;
  let isJumping = false;

  // Windowed virtual rendering: Render 2 items before and 2 items ahead (max 5 cards in DOM)
  $: windowStart = Math.max(0, activeIndex - 2);
  $: windowEnd = Math.min($filteredMemories.length, activeIndex + 3);
  $: visibleSlice = $filteredMemories.slice(windowStart, windowEnd);

  $: topSpacerHeight = offsets[windowStart] || 0;
  $: bottomSpacerHeight = Math.max(0, offsets[offsets.length - 1] - offsets[windowEnd] - gap);

  $: currentMemory = $filteredMemories[activeIndex] || $activeFeedMemory;

  // Trigger jump only once per memory opening to avoid recursive loops
  $: if ($activeFeedMemory && scrollContainer && $activeFeedMemory.id !== lastJumpedId) {
    lastJumpedId = $activeFeedMemory.id;
    const targetIdx = $filteredMemories.findIndex((m) => m.id === $activeFeedMemory?.id);
    if (targetIdx !== -1) {
      activeIndex = targetIdx;
      jumpToActiveMemory(targetIdx);
    }
  }

  async function jumpToActiveMemory(targetIdx: number) {
    isJumping = true;
    await tick();
    if (!scrollContainer) return;

    // Approximate initial scroll position
    const vh = scrollContainer.clientHeight || 750;
    const targetScroll = center(targetIdx, vh);
    scrollContainer.scrollTop = targetScroll;

    // Ensure DOM is fully mounted, then compute exact pixel-perfect vertical centering
    await tick();
    const targetMem = $filteredMemories[targetIdx];
    if (targetMem && scrollContainer) {
      const cardEl = document.getElementById(`feed-card-${targetMem.id}`);
      if (cardEl) {
        const containerRect = scrollContainer.getBoundingClientRect();
        const cardRect = cardEl.getBoundingClientRect();
        const currentCardTopRelativeToContainer = cardRect.top - containerRect.top + scrollContainer.scrollTop;
        const perfectCenterScroll = Math.max(0, currentCardTopRelativeToContainer - (containerRect.height - cardRect.height) / 2);
        scrollContainer.scrollTop = perfectCenterScroll;
      }
    }

    setTimeout(() => {
      isJumping = false;
    }, 80);
  }

  function handleScroll(e: Event) {
    const el = e.currentTarget as HTMLElement;
    if (!el) return;
    if (!isJumping) {
      const middle = el.scrollTop + el.clientHeight / 2;
      let newIdx = 0, hi = offsets.length - 2;
      while (newIdx < hi) {
        const mid = (newIdx + hi) >> 1;
        if (offsets[mid + 1] <= middle) newIdx = mid + 1;
        else hi = mid;
      }
      if (newIdx !== activeIndex) {
        activeIndex = newIdx;
      }
    }
  }

  function scrollToIndex(idx: number) {
    if (idx < 0 || idx >= $filteredMemories.length || !scrollContainer) return;
    activeFeedMemory.set($filteredMemories[idx]);
    activeFeedIndex.set($filteredMemories[idx].index);
    activeIndex = idx;
    const targetMem = $filteredMemories[idx];
    if (targetMem) {
      const cardEl = document.getElementById(`feed-card-${targetMem.id}`);
      if (cardEl && scrollContainer) {
        const containerRect = scrollContainer.getBoundingClientRect();
        const cardRect = cardEl.getBoundingClientRect();
        const currentCardTopRelativeToContainer = cardRect.top - containerRect.top + scrollContainer.scrollTop;
        const perfectCenterScroll = Math.max(0, currentCardTopRelativeToContainer - (containerRect.height - cardRect.height) / 2);
        scrollContainer.scrollTo({ top: perfectCenterScroll, behavior: prefersReducedMotion.current ? 'instant' : 'smooth' });
        return;
      }
    }
    const vh = scrollContainer.clientHeight || 750;
    const targetScroll = center(idx, vh);
    scrollContainer.scrollTo({ top: targetScroll, behavior: prefersReducedMotion.current ? 'instant' : 'smooth' });
  }

  function handleKeydown(e: KeyboardEvent) {
    if (!$activeFeedMemory || $details || $exportModalState.isOpen) return;
    if ((e.target as HTMLElement)?.closest('.top-actions, button') && e.key === ' ') return;
    if (e.defaultPrevented || e.altKey || e.ctrlKey || e.metaKey || (e.target as HTMLElement)?.closest('input, textarea, select, [contenteditable="true"], [role="slider"]')) return;
    if (e.key.startsWith('Arrow') && document.documentElement.dataset.focusModality === 'pointer'
        && document.activeElement?.closest('.feed-modal-shell button')) {
      scrollContainer?.focus({ preventScroll: true });
    }
    if (e.key === 'Escape') {
      handleClose();
    } else if (e.key === 'ArrowUp' || e.key === 'ArrowLeft' || e.key === 'k') {
      e.preventDefault();
      if (activeIndex > 0) {
        scrollToIndex(activeIndex - 1);
      }
    } else if (e.key === 'ArrowDown' || e.key === 'ArrowRight' || e.key === 'j' || e.key === ' ') {
      e.preventDefault();
      if (activeIndex < $filteredMemories.length - 1) {
        scrollToIndex(activeIndex + 1);
      }
    }
  }

  function handleClose() {
    lastJumpedId = null;
    closeFeed();
  }

  $: if (!$activeFeedMemory) {
    lastJumpedId = null;
    layouts.clear();
    perspective.set(undefined);
  }

  // Move toward the selected photo without scaling the virtual feed's measured heights.
  function revealFeed(_node: HTMLElement) {
    if (prefersReducedMotion.current) return { duration: 0 };
    const id = CSS.escape($activeFeedMemory?.id ?? '');
    const source = document.querySelector(
      '.explorer-view-stage.is-active .day-preview-image[data-feed-source="' + id + '"]'
    ) ?? document.querySelector('.explorer-view-stage.is-active [data-feed-source="' + id + '"]');
    const rect = source?.getBoundingClientRect();
    const x = rect ? (rect.left + rect.width / 2 - innerWidth / 2) * 0.12 : 0;
    const y = rect ? (rect.top + rect.height / 2 - innerHeight / 2) * 0.12 : 12;
    return {
      duration: 220,
      easing: cubicOut,
      css: (_t: number, u: number) => 'transform: translate(' + x * u + 'px,' + y * u + 'px)',
    };
  }

  function handleShowOnMap(memory: ExplorerMemory) {
    handleClose();
    showMemoryOnMap(memory);
  }

  $: userName = $explorerData?.userName || ($explorerData?.enhanced ? $libraryOwner || 'You' : 'toxel');
  $: profilePic = $explorerData?.profilePictureDataUrl || '';
</script>

<svelte:window on:keydown={handleKeydown} />

{#if $activeFeedMemory && currentMemory}
  <div
    class="feed-modal-backdrop"
    transition:fade={{ duration: prefersReducedMotion.current ? 0 : 160, easing: cubicOut }}
    role="dialog"
    aria-modal="true"
    tabindex="-1"
    on:click={(e) => e.target === e.currentTarget && handleClose()}
    on:keydown={(e) => e.key === 'Escape' && handleClose()}
  >
    <div
      class="feed-modal-shell"
      transition:revealFeed
      role="document"
    >
      <!-- Sticky Top Header -->
      <div class="feed-top-bar">
        <button
          type="button"
          class="back-nav-btn"
          on:click={handleClose}
          title="Back to Memories Explorer (Esc)"
          aria-label="Close feed"
        >
          <ArrowLeft size={16} />
          <span>Memories</span>
        </button>

        <div class="top-date-indicator">
          <span class="top-date-text">{currentMemory.dateFormatted}</span>
          <span class="top-index-text">{activeIndex + 1} of {$filteredMemories.length}
            {#if $explorerData?.enhanced?.original}
              {@const library = $explorerData.enhanced}
              <!-- Import keeps GDPR rows in place and appends sidecar-only posts. -->
              {#if library.matched != null && library.retained != null}
                · {currentMemory.index >= library.matched + library.retained ? 'Morphe only' : currentMemory.social ? 'GDPR + Morphe' : 'GDPR only'}
              {/if}
            {/if}
          </span>
        </div>

        <div class="top-actions">
          <PerspectiveSwitcher variant="toolbar" perspective={$perspective ?? $globalPerspective} onChange={perspective.set} />
          <FeedDisplay />
        </div>
      </div>

      <!-- High-Performance Windowed Infinite Scroll Viewport -->
      <div
        bind:this={scrollContainer}
        tabindex="-1"
        bind:clientWidth={feedWidth}
        data-navigation-scroll="memory-feed"
        class="feed-scroll-viewport custom-thick-scrollbar"
        on:scroll={handleScroll}
      >
        <!-- Top Virtual Spacer (preserves scroll position without rendering off-screen DOM nodes) -->
        {#if topSpacerHeight > 0}
          <div class="virtual-spacer" style="height: {topSpacerHeight}px;"></div>
        {/if}

        <div class="feed-cards-container" style:gap={gap + "px"}>
          {#each visibleSlice as memory (memory.id)}
            {@const locText = formatMemoryLocation(memory, $memoryHeaderSettings)}
            {@const timeText = formatMemoryTimeTag(memory, $memoryHeaderSettings)}
            {@const isLate = isLateBeReal(memory)}

            <article id="feed-card-{memory.id}" class="feed-post-card" use:measure={memory.id}>
              <!-- Post Header Row with Avatar, Name, Location/Time, Download & Action Menu -->
              <div class="post-header-row">
                <div class="user-avatar-wrap">
                  {#if profilePic}
                    <img src={profilePic} alt={userName} class="user-avatar-img" />
                  {:else}
                    <div class="user-avatar-placeholder">
                      <span>{userName.charAt(0).toUpperCase()}</span>
                    </div>
                  {/if}
                </div>

                <div class="user-meta-column">
                  <div class="user-name-row">
                    <span class="user-name">{userName}</span>
                  </div>

                  {#if memory.social?.music}
                    <MusicLine music={memory.social.music} location={[locText,timeText].filter(Boolean).join(' · ')}/>
                  {:else if locText || timeText}
                    <div class="user-subtitle-row">
                      {#if locText}
                        {#if memory.location}
                          <button type="button" class="location-text location-link" title="Show on map" aria-label="Show {locText} on map" on:click={() => handleShowOnMap(memory)}>{locText}</button>
                        {:else}
                          <span class="location-text">{locText}</span>
                        {/if}
                      {/if}
                      {#if locText && timeText}
                        <span class="subtitle-bullet">•</span>
                      {/if}
                      {#if timeText}
                        <span
                          class="time-text"
                          title={`Taken ${formatMemoryCaptureTime(memory)}${isLate
                            ? ` · ${memory.lateExact || memory.lateDuration || 'Posted late'}`
                            : ''}`}
                        >
                          {timeText}
                        </span>
                      {/if}
                    </div>
                  {/if}
                </div>

                <!-- Action Buttons directly on each memory post -->
                <div class="post-header-actions">
                  {#if memory.social}
                    <button class="quick-download-btn" aria-label="Memory details" title="Memory details" on:click={()=>details.set({memory,tab:'details'})}><Info size={15}/></button>
                  {/if}
                  <button
                    type="button"
                    class="quick-download-btn"
                    on:click|stopPropagation={() => handleQuickDownload(memory, forExport(memory.primaryPath))}
                    title="Export / Download this memory"
                    aria-label="Download memory"
                  >
                    <Download size={14} />
                  </button>
                  <MemoryActionMenu {memory} />
                </div>
              </div>

              <!-- Caption -->
              {#if memory.caption}
                <div class="post-header-caption-wrap">
                  <p class="post-header-caption-text">{memory.caption}</p>
                </div>
              {/if}

              <!-- BeReal Dual Camera Frame (Full size) -->
              <div class="dual-frame-wrapper">
                <DualCameraFrame
                  primarySrc={memory.primaryPath}
                  secondarySrc={memory.secondaryPath}
                  btsSrc={memory.btsPath}
                  isVideo={memory.isVideo}
                  alt="BeReal {memory.dateFormatted}"
                  size="lg"
                  interactive={true}
                  {isLate}
                  lateDuration={isLate ? memory.lateDuration : undefined}
                  lateExact={isLate ? memory.lateExact : undefined}
                  takenAt={memory.takenAt}
                  rawJson={memory.rawJson}
                  debugInfo={memory.debugInfo}
                />
                {#if memory.social?.realmojis.length}<ReactionStack {memory} hideReactionMark />{/if}
              </div>
              {#if memory.social?.comments.length && $memoryHeaderSettings.showInteractions}
                <div class="interaction-row">
                  <button type="button" class="thread-link btn btn-secondary btn-sm" on:click={() => details.set({memory, tab: 'comments'})}>
                    <MessageSquare size={16} fill="currentColor" aria-hidden="true" />
                    {#if memory.social.comments.length === 1}View comment{:else}View all {memory.social.comments.length} comments{/if}
                  </button>
                </div>
                <div class="thread">
                  {#each [...memory.social.comments].sort((a,b)=>Date.parse(a.postedAt)-Date.parse(b.postedAt)).slice(-3) as c}
                    <p>
                      <button class="author" title={c.username} on:click={() => {
                        profile.set(c.username);
                        activeExplorerView.set('people');
                        closeFeed();
                      }}>{c.username}</button>
                      <button class="comment-text" on:click={() => details.set({memory, tab: 'comments'})}>{c.text}</button>
                    </p>
                  {/each}
                </div>
              {/if}

              <!-- Dev Debug JSON & Extraction Inspector (Hidden behind $showMemoryDebugBadges flag) -->
              {#if $showMemoryDebugBadges && (memory.rawJson || memory.debugInfo)}
                <details class="feed-dev-debug-accordion">
                  <summary class="debug-accordion-summary">
                    {#if isLate}<span class="debug-tag is-late">{memory.lateDuration || 'Late'}</span>{/if}
                    <span class="debug-summary-title">🐞 Dev Debug JSON &amp; Extraction</span>
                  </summary>
                  <div class="debug-accordion-body">
                    <div class="debug-fields-grid">
                      <div><span class="field-k">isLate:</span> <span class="field-v">{String(memory.isLate)}</span></div>
                      <div><span class="field-k">lateDuration:</span> <span class="field-v">{memory.lateDuration || 'None'}</span></div>
                      <div><span class="field-k">lateInSeconds:</span> <span class="field-v">{memory.lateInSeconds ?? 'None'}</span></div>
                      <div><span class="field-k">takenAt:</span> <span class="field-v">{memory.takenAt}</span></div>
                      <div><span class="field-k">location:</span> <span class="field-v">{memory.location ? `${memory.location.latitude.toFixed(4)}, ${memory.location.longitude.toFixed(4)}` : 'None'}</span></div>
                      {#if memory.debugInfo}
                        <div class="full-w"><span class="field-k">debugInfo:</span> <span class="field-v">{memory.debugInfo}</span></div>
                      {/if}
                    </div>
                    {#if memory.rawJson}
                      <div class="debug-raw-json-wrap">
                        <span class="raw-json-heading">Raw archive JSON</span>
                        <pre class="raw-json-pre"><code>{(() => { try { return JSON.stringify(JSON.parse(memory.rawJson), null, 2); } catch { return memory.rawJson; } })()}</code></pre>
                      </div>
                    {/if}
                  </div>
                </details>
              {/if}

              <!-- Clean Spacing & Divider between items in infinite scroll -->
              <div class="feed-card-divider"></div>
            </article>
          {/each}
        </div>

        <!-- Bottom Virtual Spacer -->
        {#if bottomSpacerHeight > 0}
          <div class="virtual-spacer" style="height: {bottomSpacerHeight}px;"></div>
        {/if}
      </div>


    </div>
  </div>
{/if}

<style>
  .feed-modal-backdrop, .feed-scroll-viewport { overscroll-behavior: contain; }
  :global(html[data-focus-modality="pointer"]) .feed-scroll-viewport:focus { outline: none; }
  .feed-modal-backdrop {
    position: fixed;
    top: var(--titlebar-height, 38px);
    left: 0;
    right: 0;
    bottom: 0;
    background: rgba(0, 0, 0, 0.94);
    backdrop-filter: blur(24px);
    display: flex;
    align-items: stretch;
    justify-content: center;
    padding: 0;
    z-index: 1050;
    box-sizing: border-box;
  }

  .feed-modal-shell {
    position: relative;
    width: 100%;
    max-width: 540px;
    height: 100%;
    max-height: 100%;
    display: flex;
    flex-direction: column;
    background: #000000;
    border-left: 1px solid var(--border-medium);
    border-right: 1px solid var(--border-medium);
    border-top: none;
    border-bottom: none;
    border-radius: 0;
    overflow: hidden;
    box-shadow: 0 0 64px rgba(0, 0, 0, 0.95);
    box-sizing: border-box;
  }

  @media (min-width: 1200px) {
    .feed-modal-shell {
      max-width: 560px;
    }
  }

  .feed-top-bar {
    position: sticky;
    top: 0;
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    align-items: center;
    padding: 8px 16px;
    min-height: 48px;
    height: 48px;
    background: #0a0a0f;
    border-bottom: 1px solid rgba(255, 255, 255, 0.12);
    z-index: 60;
    flex-shrink: 0;
    box-sizing: border-box;
  }

  .feed-scroll-viewport {
    flex: 1;
    overflow-y: auto;
    overflow-x: hidden;
    scroll-behavior: auto;
    padding: 20px 16px 48px 16px;
  }

  .virtual-spacer {
    width: 100%;
    flex-shrink: 0;
  }

  .feed-cards-container {
    display: flex;
    flex-direction: column;
    align-items: center;
    width: 100%;
  }

  .feed-post-card {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 12px;
    width: 100%;
    max-width: 480px;
    box-sizing: border-box;
  }

  .feed-card-divider {
    height: 1px;
    background: rgba(255, 255, 255, 0.08);
    margin-top: 4px;
    width: 100%;
  }

  .back-nav-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    background: transparent;
    border: none;
    color: #ffffff;
    font-size: 13px;
    font-weight: 600;
    cursor: pointer;
    padding: 6px 10px;
    border-radius: var(--radius-full);
    transition: background var(--transition-fast);
  }

  .back-nav-btn:hover {
    background: rgba(255, 255, 255, 0.12);
  }

  .top-date-indicator {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 2px;
    line-height: 1.2;
  }

  .top-date-text {
    font-size: 13.5px;
    font-weight: 700;
    color: #ffffff;
    line-height: 1.2;
    letter-spacing: -0.01em;
  }

  .top-index-text {
    font-size: 11px;
    font-weight: 500;
    color: var(--text-muted);
    line-height: 1.2;
  }

  .back-nav-btn { justify-self: start; }
  .top-actions {
    justify-self: end;
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .post-header-actions {
    margin-left: auto;
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .quick-download-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    border-radius: 50%;
    background: transparent;
    border: none;
    color: var(--text-secondary);
    cursor: pointer;
    transition: all var(--transition-fast);
  }

  .quick-download-btn:hover {
    background: rgba(255, 255, 255, 0.12);
    color: #ffffff;
  }

  .post-header-row {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
  }

  .user-avatar-wrap {
    width: 38px;
    height: 38px;
    border-radius: 50%;
    overflow: hidden;
    background: #181824;
    border: 1px solid var(--border-subtle);
    flex-shrink: 0;
  }

  .user-avatar-img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .user-avatar-placeholder {
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    background: linear-gradient(135deg, #2a2a3c, #161622);
    color: #ffffff;
    font-weight: 700;
    font-size: 14px;
  }

  .user-meta-column {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
  }

  .user-name {
    font-size: 13.5px;
    font-weight: 700;
    color: #ffffff;
    letter-spacing: -0.01em;
  }

  .user-subtitle-row {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
    color: var(--text-secondary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .location-link {
    min-width: 0;
    padding: 0;
    border: 0;
    background: none;
    color: var(--text-secondary);
    font: inherit;
    text-align: left;
    cursor: pointer;
    overflow: hidden;
    text-overflow: ellipsis;
    text-decoration: underline;
    text-decoration-color: transparent;
    text-underline-offset: 2px;
  }

  .location-link:hover,
  .location-link:focus-visible {
    color: var(--text-main);
    text-decoration-color: var(--text-secondary);
  }

  .location-link:focus-visible {
    outline: 2px solid #7dd3fc;
    outline-offset: 2px;
    border-radius: 2px;
  }

  .subtitle-bullet {
    opacity: 0.5;
  }

  .post-header-caption-wrap {
    flex: none;
    margin-block: -4px 2px;
    overflow-wrap: anywhere;
    width: 100%;
    padding: 0 4px;
  }

  .post-header-caption-text {
    margin: 0;
    font-size: 14px;
    font-weight: 500;
    color: #f4f4f5;
    line-height: 1.4;
    word-break: break-word;
  }

  .thread { width: 100%; min-width: 0; padding-inline: 8px; font-size: 14px; line-height: 23px; text-align: left; }
  .interaction-row { width: 100%; display: flex; align-items: center; flex-wrap: wrap; justify-content: flex-start; gap: 8px; padding-inline: 8px; }
  .thread-link { min-height: 32px; gap: 7px; }
  .thread button:hover, .thread button:focus-visible { color: var(--text-main); }
  .thread p { display: flex; gap: 5px; margin: 0; }
  .thread p button { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; text-align: left; line-height: inherit; cursor: pointer; }
  .author { max-width: 45%; font-weight: 700; }
  .author:hover, .author:focus-visible { text-decoration: underline; }
  .comment-text { flex: 1; min-width: 0; }
  .dual-frame-wrapper {
    position:relative;
    width: 100%;
    display: flex;
    justify-content: center;
  }

  /* Dev Debug Accordion Card on Feed */
  .feed-dev-debug-accordion {
    width: 100%;
    margin-top: 8px;
    background: rgba(18, 18, 26, 0.95);
    border: 1px dashed rgba(255, 255, 255, 0.2);
    border-radius: var(--radius-md);
    overflow: hidden;
    font-size: 11.5px;
  }

  .debug-accordion-summary {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 7px 12px;
    cursor: pointer;
    background: rgba(255, 255, 255, 0.04);
    user-select: none;
    transition: background 0.15s ease;
  }

  .debug-accordion-summary:hover {
    background: rgba(255, 255, 255, 0.08);
  }

  .debug-tag {
    padding: 2px 7px;
    border-radius: var(--radius-full);
    font-size: 9.5px;
    font-weight: 800;
  }

  .debug-tag.is-late {
    background: rgba(239, 68, 68, 0.25);
    border: 1px solid #ef4444;
    color: #fca5a5;
  }


  .debug-summary-title {
    color: var(--text-secondary);
    font-weight: 600;
  }

  .debug-accordion-body {
    padding: 10px 12px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    border-top: 1px solid rgba(255, 255, 255, 0.08);
  }

  .debug-fields-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 4px 12px;
    font-variant-numeric: tabular-nums;
    font-size: var(--type-caption);
  }

  .debug-fields-grid .full-w {
    grid-column: 1 / -1;
  }

  .field-k {
    color: var(--text-muted);
    font-weight: 600;
  }

  .field-v {
    color: #38bdf8;
  }

  .debug-raw-json-wrap {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin-top: 4px;
  }

  .raw-json-heading {
    font-size: var(--type-caption);
    font-weight: 700;
    text-transform: uppercase;
    color: var(--text-muted);
  }

  .raw-json-pre {
    background: #09090d;
    padding: 8px 10px;
    border-radius: 6px;
    border: 1px solid var(--border-subtle);
    max-height: 180px;
    overflow-y: auto;
    font-variant-numeric: tabular-nums;
    font-size: var(--type-caption);
    color: #cbd5e1;
    white-space: pre-wrap;
    word-break: break-all;
  }
</style>
