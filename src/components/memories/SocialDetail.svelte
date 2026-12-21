<script lang="ts">
  import { createViewerLayout } from '$lib/viewerLayout';
  import { handleQuickDownload } from '$lib/downloadMemory';
  import ActivityIcon from './ActivityIcon.svelte';
  import MemoryMapThumbnail from './MemoryMapThumbnail.svelte';
  import { audienceLabel } from '$lib/morphe';
  import { filteredMemories, formatMemoryCaptureTime, memoryHeaderSettings } from '$lib/memoriesStore';
  import RotateCcw from 'lucide-svelte/icons/rotate-ccw';
  import MapPin from 'lucide-svelte/icons/map-pin';
  import Loader from 'lucide-svelte/icons/loader-circle';
  import Check from 'lucide-svelte/icons/check';
  import { cache, type Reaction } from '$lib/morphe';
  import { safeInvoke, transfer } from '$lib/tauri';
  import { save } from '@tauri-apps/plugin-dialog';
  import { exportModalState, showMemoryOnMap, memoryExportSavePath } from '$lib/memoriesStore';
  import { orientationReviewOpen } from '$lib/photoEdits';
  import MemoryActionMenu from './MemoryActionMenu.svelte';
  import Download from 'lucide-svelte/icons/download';
  import ChevronLeft from 'lucide-svelte/icons/chevron-left';
  import ChevronRight from 'lucide-svelte/icons/chevron-right';
  import Camera from 'lucide-svelte/icons/camera';
  import Send from 'lucide-svelte/icons/send';
  import { tick, onMount, onDestroy } from 'svelte';
  import { libraryOwner, details, stamp, delay, profile } from '$lib/morphe';
  import { explorerData, activeExplorerView, closeFeed } from '$lib/memoriesStore';
  import SocialAvatar from './SocialAvatar.svelte';
  import DualCameraFrame from './DualCameraFrame.svelte';
  import type { ExplorerMemory } from '$lib/types';
  const { forExport } = createViewerLayout();

  export let memory: ExplorerMemory;
  let lifetime = new AbortController();
  function changeReaction(_reaction?: Reaction) {
    lifetime.abort();
    lifetime = new AbortController();
  }
  $: changeReaction(current);
  onDestroy(() => lifetime.abort());
  let saving = false, saved = '', failure = '';
  async function downloadReaction(reaction: Reaction) {
    if (saving) return;
    const { signal } = lifetime;
    saving = true;
    failure = saved = '';
    try {
      const { username, emoji, postedAt, url } = reaction;
      const slug = username.replace(/[^\p{L}\p{N}._-]/gu, '_').slice(0, 64);
      const date = new Date(postedAt).toISOString().replaceAll(':', '-');
      const output = await save({
        defaultPath: await memoryExportSavePath(date + '_RealMoji_' + slug + '.jpg'),
        filters: [{ name: 'JPEG with EXIF', extensions: ['jpg', 'jpeg'] }],
      });
      if (!output || signal.aborted) return;
      if (!$cache[url]) {
        const path = await transfer<string>('download_morphe_image', { key: url }, signal);
        cache.update(c => ({ ...c, [url]: path }));
      }
      await safeInvoke('export_realmoji', { key: url, output, posted: postedAt, username, emoji });
      if (current === reaction) saved = output;
    } catch (e) {
      if (signal.aborted || current !== reaction) return;
      failure = typeof e === 'string' ? e : 'Could not save this RealMoji. Check your connection and destination, then retry.';
    } finally {
      saving = false;
    }
  }
  function galleryItems() {
    const ids = $details?.galleryIds;
    if (ids) {
      const lookup = new Map($explorerData?.memories.map(m => [m.id, m]));
      return ids.flatMap(id => lookup.get(id)?.social ? [lookup.get(id)!] : []);
    }
    const source = $filteredMemories.some(m => m.id === memory.id) ? $filteredMemories : $explorerData?.memories;
    return source?.filter(m => m.social) ?? [];
  }
  const gallery = galleryItems();
  let position = gallery.findIndex(m => m.id === memory.id);
  let previews: HTMLDivElement;
  // Keep the scrollbar full length while limiting media elements to a small window.
  const pitch = 56;
  const buffer = 8;
  let start = 0;
  let end = Math.min(36, gallery.length);
  function previewWindow(node: HTMLDivElement, selected: number) {
    function update() {
      const first = Math.floor(node.scrollLeft / pitch);
      const nextStart = Math.max(0, first - buffer);
      const nextEnd = Math.min(gallery.length, first + Math.ceil(node.clientWidth / pitch) + buffer + 1);
      if (node.contains(document.activeElement) && (position < nextStart || position >= nextEnd)) {
        node.focus({preventScroll:true});
      }
      start = nextStart;
      end = nextEnd;
    }
    function center(i: number) {
      node.scrollLeft = i * pitch + (pitch - 8 - node.clientWidth) / 2;
      update();
    }
    // The dialog can still be closed when the action mounts.
    let measured = node.clientWidth > 0;
    if (measured) center(selected);
    const observer = new ResizeObserver(() => {
      if (!node.clientWidth) return;
      if (measured) update();
      else {
        measured = true;
        center(position);
      }
    });
    observer.observe(node);
    node.addEventListener('scroll', update, {passive:true});
    return {
      update: center,
      destroy() {
        observer.disconnect();
        node.removeEventListener('scroll', update);
      },
    };
  }
  async function navigate(next: number) {
    if (!gallery[next]) return;
    const focusPreview = previews.contains(document.activeElement) ||
      ((next === 0 || next === gallery.length - 1) && document.activeElement?.matches('nav > button'));
    position = next;
    memory = gallery[next];
    dialog.scrollTop = 0;
    await tick();
    if (focusPreview) previews?.querySelector<HTMLButtonElement>('[aria-current=true]')?.focus({preventScroll:true});
  }
  $: s = memory.social!;
  $: reactions = s.realmojis;
  $: carousel = reactions.length > 1;
  $: comments = [...s.comments].sort((a, b) => Date.parse(a.postedAt) - Date.parse(b.postedAt));
  $: zone = memory.timezoneOverride || memory.timezone || undefined;
  $: localDay = (v: string) =>
    new Date(v).toLocaleDateString(undefined, { day: 'numeric', month: 'short', year: 'numeric', timeZone: zone });
  $: localTime = (v: string) => new Date(v).toLocaleTimeString(undefined, { timeZone: zone, hour12: false });
  $: gap = Date.parse(s.postedAt) - Date.parse(s.takenAt);
  let dialog: HTMLDialogElement, rail: HTMLDivElement, thread: HTMLElement;
  let index = -1,
    hidden = false;
  $: current = reactions[index];
  $: response = current ? Date.parse(current.postedAt) - Date.parse(s.postedAt) : 0;
  // Suspend the native modal while another editor owns focus. Clearing the
  // parent store here invalidates this component's memory prop mid-update.
  $: if (dialog && dialog.isConnected) {
    if ($exportModalState.isOpen || $orientationReviewOpen) {
      if (dialog.open) {
        dialog.querySelectorAll('video').forEach(video => video.pause());
        dialog.close();
      }
    } else if (!dialog.open) {
      dialog.showModal();
    }
  }
  $: postedTime = (v: string) => localTime(v).slice(0, 5);
  onMount(() => {
    const previous = document.activeElement as HTMLElement | null;
    const mounted = dialog;
    if (!$exportModalState.isOpen && !$orientationReviewOpen && !mounted.open) mounted.showModal();
    const outside = (e: MouseEvent) => {
      if (e.target !== dialog) return;
      const b = dialog.getBoundingClientRect();
      if (e.clientX < b.left || e.clientX > b.right || e.clientY < b.top || e.clientY > b.bottom)
        details.set(null);
    };
    dialog.addEventListener('click', outside);
    if ($details?.tab.startsWith('reaction-')) void select(Number($details.tab.slice(9)));
    if ($details?.tab === 'comments') thread?.scrollIntoView({ block: 'nearest' });
    return () => {
      mounted.removeEventListener('click', outside);
      mounted.close();
      if (previous?.isConnected) previous.focus({ preventScroll: true });
    };
  });
  function openMap(target: ExplorerMemory) {
    // Closing details clears the memory prop, so retain the displayed gallery item.
    details.set(null);
    closeFeed();
    showMemoryOnMap(target);
  }
  function person(name: string) {
    profile.set(name);
    activeExplorerView.set('people');
    details.set(null);
    closeFeed();
  }
  async function select(i: number) {
    if (!reactions[i]) return;
    saved = failure = '';
    dialog.querySelectorAll('video').forEach(video => video.pause());
    index = i;
    await tick();
    (rail?.children[i] as HTMLElement)?.focus({ preventScroll: true });
    rail?.children[i]?.scrollIntoView({ inline: 'center', block: 'nearest', behavior: 'smooth' });
  }
  function keys(e: KeyboardEvent) {
    e.stopPropagation();
    if ((e.target as HTMLElement)?.closest('input, textarea, select, [contenteditable="true"], [role="slider"]')) return;
    if (index >= 0 && e.key === 'Escape') {
      e.preventDefault();
      index = -1;
      dialog.querySelector('button')?.focus();
    }
    if (index < 0 && !e.altKey && !e.ctrlKey && !e.metaKey && ['ArrowLeft','ArrowRight'].includes(e.key)) {
      e.preventDefault();
      if (document.documentElement.dataset.focusModality === 'pointer' && document.activeElement?.matches('button')) {
        dialog.focus({ preventScroll: true });
      }
      navigate(position + (e.key === 'ArrowLeft' ? -1 : 1));
    }
    if (carousel && index >= 0 && ['ArrowLeft', 'ArrowRight'].includes(e.key)) {
      e.preventDefault();
      select((index + (e.key === 'ArrowLeft' ? -1 : 1) + reactions.length) % reactions.length);
    }
  }
  function scroll(e: WheelEvent) {
    const row = e.currentTarget as HTMLElement;
    if (e.ctrlKey || e.shiftKey || Math.abs(e.deltaX) >= Math.abs(e.deltaY)) return;
    if (row.scrollWidth > row.clientWidth && e.deltaY) {
      e.preventDefault();
      row.scrollLeft += e.deltaY * (e.deltaMode === 1 ? 16 : e.deltaMode === 2 ? row.clientWidth : 1);
    }
  }
  function drag(el: HTMLElement) {
    let x = 0,
      start = 0,
      moved = false;
    el.ondragstart = e => e.preventDefault();
    el.onpointerdown = (e) => {
      x = e.clientX;
      start = el.scrollLeft;
      moved = false;
    };
    el.onpointermove = (e) => {
      if (e.pointerType === 'touch' || e.buttons !== 1 || (!moved && Math.abs(e.clientX - x) < 5)) return;
      moved = true;
      el.setPointerCapture(e.pointerId);
      el.scrollLeft = start + x - e.clientX;
    };
    el.addEventListener(
      'click',
      (e) => {
        if (moved && e.detail) {
          e.stopPropagation();
          e.preventDefault();
        }
      },
      true,
    );
  }
</script>

<dialog
  bind:this={dialog}
  class:reactionView={!!current}
  aria-label={current ? "RealMojis" : "Memory details"}
  on:cancel|preventDefault={() => {
    if (current) index = -1;
    else details.set(null);
  }}
  on:keydown={keys}
>
  <header>
    <button
      on:click={() => {
        if (current) index = -1;
        else details.set(null);
      }}>← Back</button
    ><strong title={current ? undefined : formatMemoryCaptureTime(memory, $memoryHeaderSettings.showWeekdays)}>{current ? 'RealMojis' : memory.dateFormatted}</strong>
    <div class="actions">
      {#if !current}<button
          class="mode"
          role="switch"
          aria-checked={!hidden}
          aria-label="Interactions"
          on:click={() => (hidden = !hidden)}>Interactions <i></i></button
        >{/if}
      {#if current && !$explorerData?.demo}
        <button class="btn btn-sm btn-accent-sky save-reaction" class:saved={!!saved} aria-busy={saving} disabled={!current.url} aria-disabled={saving || !current.url} aria-label="Download RealMoji"
          title={$cache[current.url] ? 'Save as JPEG with EXIF' : 'Fetch this image and save as JPEG with EXIF'}
          on:click={() => downloadReaction(current)}>
          {#if saved}<Check size={16}/> Saved
          {:else if saving}<Loader size={16} class="animate-spin"/> Saving…
          {:else}<Download size={16}/> Download RealMoji{/if}
        </button>
      {:else if memory.primaryPath && !$explorerData?.demo}
        <button title="Download memory" aria-label="Download memory" on:click={() => handleQuickDownload(memory, forExport(memory.primaryPath))}
          ><Download size={17} /></button
        >
        <MemoryActionMenu {memory} />
      {/if}
      <button on:click={() => details.set(null)} aria-label="Close">✕</button>
    </div>
  </header>
  {#if current}
    <div class="large">
      <div class="line">
        {#if carousel}
        <button
          on:click={() => select((index + reactions.length - 1) % reactions.length)}
          aria-label="Previous reaction"><ChevronLeft size={24} /></button
        >
        {/if}
        <button class="portrait-link" aria-label={'View @' + current.username} on:click={() => person(current.username)}>
          <SocialAvatar user={current.username} reaction={current} size="min(48vh, 56vw, 500px)" />
        </button>
        {#if carousel}
        <button on:click={() => select((index + 1) % reactions.length)} aria-label="Next reaction"
          ><ChevronRight size={24} /></button
        >
        {/if}
      </div>
      <button class="reactor" on:click={() => person(current.username)}
        >@{current.username}<ChevronRight size={17} /></button
      >
      <div class="reaction-date">
        <time datetime={current.postedAt} title={stamp(current.postedAt, memory, $memoryHeaderSettings.showWeekdays)}
          >{localTime(current.postedAt)}</time
        >
        <span>{localDay(current.postedAt)}</span>
      </div>

      <small class="response"
        >{response === 0 ? 'At posting time' : response > 0 ? delay(response) + ' after posting' : 'Before recorded publication'}</small
      >
      <button type="button" class="btn btn-secondary btn-sm view-post"
        on:click={() => { hidden = false; index = -1; }}>
        <Camera size={15} /> View post <ChevronRight size={14} />
      </button>
      {#if failure}<p role="alert">{failure}</p>{/if}
      {#if carousel}
      <div class="rail" bind:this={rail} use:drag on:wheel|nonpassive={scroll}>
        {#each reactions as reaction, i}<button class:selected={i === index} on:click={() => select(i)}
            ><SocialAvatar user={reaction.username} {reaction} size="min(8.8vh, 11vw, 86px)" /></button
          >{/each}
      </div>
      {/if}
    </div>
  {/if}
  <div hidden={!!current}>
    {#key memory.id}
    <div class="layout" class:photoOnly={hidden}>
      <section>
        {#if memory.primaryPath || memory.secondaryPath}
          <DualCameraFrame
            primarySrc={memory.primaryPath || memory.secondaryPath}
            secondarySrc={memory.primaryPath ? memory.secondaryPath : undefined}
            btsSrc={memory.btsPath}
            isVideo={memory.isVideo}
            size="lg"
            interactive
            alt={memory.dateFormatted}
          />
        {:else}<p>Media unavailable. Relink the source folder to restore this photograph.</p>{/if}

        {#if hidden}<p class="hidden-time">
            Taken <b>{postedTime(s.takenAt)}</b>{#if gap > 0}
              · Posted {postedTime(s.postedAt)}{/if}
          </p>{/if}
      </section>
      <aside {hidden}>
        <div class="caption">
          {#if memory.caption?.trim()}
            <h2>{memory.caption}</h2>
          {/if}
          {#each s.visibility ?? [] as audience}
            {@const label = audienceLabel(audience)}
            <span title={label} aria-label={label} role="img"><ActivityIcon {label}/></span>
          {/each}
        </div>
        <div class="metadata">
          {#if memory.location}
            <button class="place" title="Show on map" on:click={() => openMap(memory)}>
              <MapPin size={14}/>{memory.locationName || [memory.city,memory.country].filter(Boolean).join(', ') || 'Show on map'}
            </button>
          {:else if memory.locationName}<span>{memory.locationName}</span>{/if}
          {#if $memoryHeaderSettings.showRetakesInDetails && (memory.retakeCounter ?? 0) > 0}
            <span class="retake-chip">
              <RotateCcw size={14} aria-hidden="true" />
              {memory.retakeCounter} {memory.retakeCounter === 1 ? 'retake' : 'retakes'}
            </span>
          {/if}
        </div>
        {#if s.music}<p>♫ {s.music}</p>{/if}
        <div class="times">
          <div title={stamp(s.takenAt, memory, $memoryHeaderSettings.showWeekdays)}>
            <small><Camera size={14} /> {gap ? "Taken" : "Taken and posted"}</small><time datetime={s.takenAt}>{localTime(s.takenAt)}</time>
            {#if localDay(s.takenAt) !== localDay(s.postedAt)}<p>{localDay(s.takenAt)}</p>{/if}
          </div>
          {#if gap}
            <small class="note" aria-label="Time to post" title="Time from capture to posting">
              {gap > 0 ? delay(gap) : 'Posted before capture'}
            </small>
            <div class="published" title={stamp(s.postedAt, memory, $memoryHeaderSettings.showWeekdays)}>
              <small><Send size={14} /> Posted</small><time datetime={s.postedAt}>{localTime(s.postedAt)}</time>
              {#if localDay(s.takenAt) !== localDay(s.postedAt)}<p>{localDay(s.postedAt)}</p>{/if}
            </div>{/if}
        </div>
        {#if [...reactions, ...comments].some((e) => Date.parse(e.postedAt) < Date.parse(s.postedAt))}<p>
            Some activity predates publication.
          </p>{/if}
        {#if reactions.length}<h3>RealMojis <small>{reactions.length}</small></h3>
          <div class="rail" use:drag on:wheel|nonpassive={scroll}>
            {#each reactions as reaction, i}<button
                on:click={() => select(i)}
                title={stamp(reaction.postedAt, memory, $memoryHeaderSettings.showWeekdays)}
                ><SocialAvatar user={reaction.username} {reaction} size="min(17cqw, 96px)" /><span>{reaction.username}</span
                ></button
              >{/each}
          </div>
        {/if}{#if comments.length}<h3 bind:this={thread}>Comments <small>{comments.length}</small></h3>
          {#each comments as c}
            <div class="comment">
              <button aria-label={'View @' + c.username} on:click={() => person(c.username)}
                ><SocialAvatar
                  user={c.username}
                  own={c.username === ($explorerData?.userName || $libraryOwner)
                    ? $explorerData?.profilePictureDataUrl
                    : undefined}
                /></button
              >
              <div class="comment-body">
                <div class="byline">
                  <button on:click={() => person(c.username)}><strong>{c.username}</strong></button>
                  <time datetime={c.postedAt} title={delay(Date.parse(c.postedAt) - Date.parse(s.postedAt)) + ' · ' + stamp(c.postedAt, memory, $memoryHeaderSettings.showWeekdays)}>
                    {localDay(c.postedAt)}, {postedTime(c.postedAt)}
                  </time>
                </div>
                <div class="text">{c.text}</div>
              </div>
            </div>
          {/each}
        {/if}
      </aside>
    </div>
    {/key}
    {#if gallery.length > 1 && position >= 0}
      <nav aria-label="Memory gallery">
        <button aria-label="Previous memory" disabled={position===0} on:click={() => navigate(position-1)}><ChevronLeft size={20}/></button>
        <div class="previews" role="group" aria-label="Memory previews" tabindex="-1"
          bind:this={previews} use:previewWindow={position} use:drag on:wheel|nonpassive={scroll}>
          <div class="track" style:width={gallery.length * pitch - 8 + 'px'}>
          {#each gallery.slice(start, end) as post, offset (post.id)}
            {@const i = start + offset}
            <button style:left={i * pitch + 'px'} aria-current={position===i} tabindex={position===i ? 0 : -1}
              title={[formatMemoryCaptureTime(post, $memoryHeaderSettings.showWeekdays), post.caption].filter(Boolean).join(' - ')}
              aria-label={'Memory ' + (i+1) + ', ' + post.dateFormatted + ' ' + post.timeFormatted}
              on:click={() => navigate(i)}>
              <MemoryMapThumbnail memory={post}/>
            </button>
          {/each}
          </div>
        </div>
        <button aria-label="Next memory" disabled={position===gallery.length-1} on:click={() => navigate(position+1)}><ChevronRight size={20}/></button>
      </nav>
    {/if}
  </div>
</dialog>

<style>
  nav, .previews { display:flex; align-items:center; gap:8px; }
  nav { border-top:1px solid var(--border-medium); padding-top:10px; margin-top:12px; position:sticky; bottom:-20px; background:#131419; }
  nav > button { display:grid; place-items:center; flex:none; width:34px; height:38px; background:var(--bg-input); border-radius:10px; }
  nav button:disabled { opacity:.35; cursor:default; }
  .previews {
    flex:1; min-width:0; overflow-x:auto; overscroll-behavior:contain; padding:3px 0 6px;
    scrollbar-width:thin; scrollbar-color:#657587 transparent; overflow-anchor:none;
    user-select:none; -webkit-user-select:none; cursor:grab;
  }
  .previews :global(img), .previews :global(video) { pointer-events:none; -webkit-user-drag:none; }
  .track { flex:none; position:relative; height:64px; margin-inline:auto; }
  .previews button { position:absolute; top:0; width:48px; cursor:pointer; height:64px; border-radius:8px; opacity:.65; border:2px solid transparent; --map-thumbnail-pip-radius:4px; --map-thumbnail-pip-border:1px; }
  .previews button[aria-current=true], .previews button:hover { opacity:1; border-color:#96dbff; }
  .previews button:focus-visible { outline:2px solid #96dbff; outline-offset:1px; }
  .previews:active, .previews:active button { cursor:grabbing; }
  dialog:has(nav) section { width:min(100%,max(200px,calc(70vh - 158px))); }
  @media (min-width:781px) {
    dialog:has(nav) aside { max-height:max(270px,calc(94vh - 210px)); }
  }
  @media (max-width:780px) {
    dialog:has(nav) section { width:min(100%,max(180px,calc(70vh - 186px))); }
    dialog:has(nav) { scroll-padding-bottom:100px; }
  }
  dialog,
  dialog button {
    font-family: var(--font-ui);
  }
  header strong,
  h3,
  .reactor,
  time {
    font-family: var(--font-ui);
  }
  h3,
  header strong {
    font-size: 17px;
    font-weight: 600;
  }
  .mode,
  .reactor,
  .view-post { display:inline-flex; align-items:center; gap:7px; margin-block: 6px; }
  .reaction-date {
    display: inline-flex;
    align-items: center;
    gap: 9px;
  }
  .reactor {
    font-size: 22px;
    overflow-wrap:anywhere;
    font-weight: 600;
  }
  .reaction-date span {
    max-width: none;
    font-size: 14px;
    color: #bac1cf;
  }
  .response {
    margin: -2px 0 6px;
    color: #91d9fa;
  }
  .mode i {
    width: 30px;
    padding: 3px;
    background: #484955;
    border-radius: 15px;
  }
  .mode i:before {
    content: '';
    display: block;
    width: 12px;
    height: 12px;
    background: white;
    border-radius: 50%;
    transition: transform 0.15s;
  }
  .mode[aria-checked='true'] i {
    background: #1388bf;
  }
  .mode[aria-checked='true'] i:before {
    transform: translateX(12px);
  }
  .hidden-time b {
    color: #f2f4fa;
    font-variant-numeric: tabular-nums;
  }
  .actions > button:not(.save-reaction):hover,
  .line button:not(.portrait-link):hover {
    background: #ffffff10;
    border-radius: 8px;
  }
  dialog {
    margin: auto;
    width: min(1080px, 95vw);
    max-height: 94vh;
    background: #131419;
    color: #f8f8fb;
    border: 1px solid #ffffff20;
    border-radius: 22px;
    padding: 20px;
    overflow: auto;
    font-size: 14px;
  }
  dialog::backdrop {
    background: #06070be8;
  }
  button {
    cursor: pointer;
    color: inherit;
  }
  button:hover {
    color: #9edcff;
  }
  header,
  .line {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 22px;
  }
  header {
    margin-bottom: 18px;
  }
  header button {
    padding: 6px;
  }
  .layout {
    display: grid;
    grid-template-columns: minmax(0, 1.3fr) minmax(0, 1fr);
    gap: 24px;
  }
  .layout.photoOnly {
    grid-template-columns: 1fr;
  }
  .actions,
  .times,
  .times small {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  h2 {
    font: 650 25px/1.2 var(--font-ui);
    overflow-wrap: anywhere;
  }
  .mode {
    font-size: 12px;
    color: #b6dae9;
  }
  .times {
    margin: 16px 0;
    padding: 14px 0;
    border-block: 1px solid var(--border-medium);
    gap: 12px;
  }
  time {
    font-variant-numeric: tabular-nums;
    font-weight: 650;
    font-size: 18px;
  }
  .times .note {
    color: #91d9fa;
    font-size: 12px;
    flex: 1;
    margin: 0;
    justify-content:center;
    text-align:center;
  }
  .note::before, .note::after {
    content:"";
    height:1px;
    background:var(--border-medium);
    flex:1;
  }
  .published { text-align:right }
  .published small { justify-content:flex-end;
  }
  .times small {
    font-weight: 520;
    color: var(--text-secondary);
  }
  .comment-body { min-width:0; overflow-wrap:anywhere }
  .byline { display:flex; flex-wrap:wrap; align-items:baseline; gap:2px 6px; margin-bottom:4px }
  .byline button { min-width:0; white-space:normal; text-align:left }
  .byline button:hover { text-decoration:underline }
  .byline time { font:400 12px var(--font-ui); color:var(--text-secondary); font-variant-numeric:tabular-nums }
  .byline time::before { content:'· '; }
  section {
    width: min(100%, 55vh);
    margin-inline: auto;
    align-self: start;
  }
  .photoOnly section {
    width: min(100%, 58vh);
  }
  .photoOnly aside {
    display: none;
  }
  @media (max-width: 560px) {
    header {
      flex-wrap: wrap;
      gap: 6px;
    }
    .actions {
      margin-left: auto;
    }
  }
  section {
    display: flex;
    flex-direction: column;
    align-items: center;
    min-width: 0;
    gap: 8px;
  }
  aside {
    max-height: 75vh;
    overflow: auto;
    min-width: 0;
  }
  h3 {
    margin: 22px 0 10px;
  }
  small,
  p {
    color: #a7abba;
    font-size: 13px;
    margin: 6px 0;
  }
  .rail {
    display: flex;
    align-items: center;
    gap: 7px;
    overflow: auto;
    padding: 6px 4px 12px;
    max-width: 100%;
    user-select: none;
    touch-action: pan-y;
  }
  .rail button {
    display: grid;
    justify-items: center;
    gap: 8px;
    padding: 4px;
    border: 2px solid transparent;
    border-radius: 16px;
  }
  .rail button.selected {
    border-color: #f2d382;
  }
  .rail span {
    overflow: hidden;
    text-overflow: ellipsis;
    font-size: 12px;
  }
  .large {
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: 0;
    gap: 8px;
  }
  .line button {
    font-size: 32px;
    padding: 10px;
  }
  .line {
    margin-bottom: min(3vh, 24px);
  }
  .comment {
    display: flex;
    align-items: start;
    gap: 12px;
    margin: 16px 0;
  }
  .text {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  @media (max-width: 780px) {
    .layout {
      display: block;
    }
    aside {
      max-height: none;
      margin-top: 22px;
    }
  }
  .caption, .place, .save-reaction { display:flex; align-items:center; gap:8px }
  .caption { align-items:flex-start; padding-inline-end:6px; height:52px }
  .caption h2 { min-width:0; flex:1; font-size:21px; line-height:26px; max-height:100%; overflow:auto; white-space:pre-wrap }
  .caption span { display:inline-flex; align-items:center; height:30px; flex:none }
  .caption span:first-of-type { margin-inline-start:auto }
  .caption span, .place { color:#adc1d3 }
  .metadata { display:flex; flex-wrap:wrap; align-items:center; gap:8px; font-size:13px; color:var(--text-secondary) }
  .metadata:not(:empty) { margin-top:8px }
  .metadata .retake-chip {
    gap: 8px;
    padding: 6px 12px;
    min-height: 30px;
    border-radius: var(--radius-full);
    font-size: var(--type-support);
    color: #adc1d3;
  }
  .place { display:flex; align-items:center; gap:6px; background:var(--bg-input); border-radius:20px; padding:6px 10px; font-size:13px }
  .place { min-width:0; max-width:100%; text-align:left; overflow-wrap:anywhere; white-space:normal }
  .place :global(svg) { flex:none }
  .place:hover { text-decoration:underline }
  aside { container-type:inline-size }
  aside .rail { gap: 2cqw }
  aside .rail button { flex:0 0 20cqw; min-width:0; padding:0; gap:10px }
  aside .rail span { max-width:19cqw; white-space:nowrap }
  .reactionView { width:min(95vw, 78vh, 820px); padding:16px 20px }
  .reactionView header { gap:8px; margin-bottom:16px }
  @media (min-height: 740px) and (min-width: 620px) {
    .reactionView header { display: grid; grid-template-columns: 1fr auto 1fr; }
    .reactionView header > button { justify-self:start; }
    .reactionView .actions { justify-self:end; }
  }
  .reactionView .rail { width:100%; border-top:1px solid #ffffff18; padding:12px 0 6px; justify-content:safe center; }
  .reactionView .rail button { flex:none; border-radius:50% }
  .line .portrait-link { padding:0; border-radius:50% }
  .line { width:100%; gap:0 }
  .line .portrait-link:hover, .line .portrait-link:focus-visible {
    outline: 2px solid #7dd3fc;
    outline-offset: 4px;
  }
  .line .portrait-link:only-child { margin-inline: auto; }
  .actions .save-reaction {
    min-height: 34px;
    min-width: 158px;
    justify-content: center;
    padding: 7px 12px;
    color: #09090b;
  }
  .save-reaction.saved { background: #90e5be; }
  .save-reaction:disabled { cursor: not-allowed; opacity: .6; }
  .save-reaction[aria-busy="true"] { cursor: progress; opacity: .86; }
  [role=alert] { color:#ffb1ab }
</style>
