<script lang="ts">
  import { tick } from 'svelte';
  import Modal from '$components/Modal.svelte';
  import TimezonePicker from '$components/TimezonePicker.svelte';
  import DualCameraFrame from './DualCameraFrame.svelte';
  import MemoryMapThumbnail from './MemoryMapThumbnail.svelte';
  import { updateMemoriesTimezones, memoryHeaderSettings } from '$lib/memoriesStore';
  import { suggestTravelTimezones, type TravelTimezoneSuggestion } from '$lib/memoryTimezones';
  import { listCommonTimezones } from '$lib/tauri';
  import { getSystemTimezone, withSystemTimezone } from '$lib/timezones';
  import type { ExplorerMemory, TimezoneOption } from '$lib/types';
  import ArrowRight from 'lucide-svelte/icons/arrow-right';
  import ChevronLeft from 'lucide-svelte/icons/chevron-left';
  import ChevronRight from 'lucide-svelte/icons/chevron-right';
  import Undo from 'lucide-svelte/icons/undo-2';
  import Redo from 'lucide-svelte/icons/redo-2';
  import MapPin from 'lucide-svelte/icons/map-pin';

  export let open = false;
  export let memories: ExplorerMemory[];
  export let homeTimezone: string;
  export let defaultSuggestions: TravelTimezoneSuggestion[];

  $: corrected = memories.filter(m => !!m.timezoneOverride);
  let savedDialog: HTMLDialogElement;
  let anchor: HTMLButtonElement | undefined;
  let draft = new Map<string,string>();
  type History = { undo:string[]; redo:string[] };
  let histories = new Map<string,History>();

  function openSaved() {
    draft = new Map();
    anchor = undefined;
    histories = new Map();
    savedDialog.showModal();
  }
  function dismissPicker() {
    anchor?.focus({ preventScroll:true });
    anchor = undefined;
  }
  function editZone(memory: ExplorerMemory, action:'change'|'undo'|'redo', zone = '') {
    const id = memory.id;
    const before = draft.get(id) ?? memory.timezoneOverride!;
    const {undo, redo} = histories.get(id) ?? {undo:[], redo:[]};
    const after = action === 'change' ? zone : (action === 'undo' ? undo : redo).at(-1);
    savedDialog.querySelector<HTMLButtonElement>(`.change-zone[data-id="${CSS.escape(id)}"]`)?.focus({preventScroll:true});
    anchor = undefined;
    if (after === undefined || before === after) return;
    histories.set(id, {
      undo: action === 'undo' ? undo.slice(0,-1) : [...undo, before],
      redo: action === 'undo' ? [...redo, before] : action === 'redo' ? redo.slice(0,-1) : [],
    });
    histories = histories;
    if (after === memory.timezoneOverride) draft.delete(id);
    else draft.set(id, after);
    draft = draft;
  }
  function saveOverrides() {
    result = updateMemoriesTimezones(draft);
    savedDialog.close();
  }

  let chosenHome = '';
  let timezones: TimezoneOption[] = [];
  let timezoneListRequested = false;
  let excluded = new Set<string>();
  let result: ReturnType<typeof updateMemoriesTimezones> | null = null;
  let closeButton: HTMLButtonElement;
  let queue: HTMLUListElement;
  let photoStage: HTMLDivElement;
  let activeId = '';
  let contextId = '';
  const currentZone = getSystemTimezone();
  const dateFormatters = new Map<string, Intl.DateTimeFormat>();
  const durationFormat = new Intl.NumberFormat(undefined, { style: 'unit', unit: 'hour', unitDisplay: 'short', maximumFractionDigits: 1 });
  const listDateFormat = new Intl.DateTimeFormat(undefined, { timeZone: currentZone, month: 'short', day: 'numeric', year: 'numeric' });

  $: if (!open) {
    chosenHome = '';
    excluded = new Set();
    result = null;
    activeId = '';
    contextId = '';
  }
  $: activeHome = chosenHome || homeTimezone;
  $: suggestions = chosenHome ? suggestTravelTimezones(memories, activeHome) : defaultSuggestions;
  $: selected = suggestions.filter(suggestion => !excluded.has(suggestion.id));
  $: byId = new Map(memories.map(memory => [memory.id, memory]));
  $: activeIndex = Math.max(0, suggestions.findIndex(suggestion => suggestion.id === activeId));
  $: active = suggestions[activeIndex];
  $: candidate = active && byId.get(active.id);
  $: context = active ? surroundingPosts(active, byId) : [];
  $: contextPreview = context.find(({ memory }) => memory.id === contextId);
  $: preview = contextPreview?.memory ?? candidate;
  $: homeOptions = timezones.some(option => option.value === activeHome)
    ? timezones
    : [{ value: activeHome, label: activeHome.replaceAll('_', ' ') }, ...timezones];

  $: if (open && !timezoneListRequested) void loadTimezones();

  async function loadTimezones() {
    timezoneListRequested = true;
    try {
      timezones = withSystemTimezone(await listCommonTimezones());
    } catch {
      timezones = withSystemTimezone([]);
    }
  }

  function captureTime(takenAt: string, zone: string) {
    if (!dateFormatters.has(zone)) {
      dateFormatters.set(zone, new Intl.DateTimeFormat(undefined, {
        timeZone: zone, month: 'short', day: 'numeric', year: 'numeric', hour: 'numeric', minute: '2-digit',
        timeZoneName: 'shortOffset',
      }));
    }
    return dateFormatters.get(zone)!.format(new Date(takenAt));
  }

  function zoneLabel(zone: string) {
    return zone.replaceAll('_', ' ');
  }

  function surroundingPosts(suggestion: TravelTimezoneSuggestion, memoriesById: ReadonlyMap<string, ExplorerMemory>) {
    const posts = [
      { id: suggestion.beforeAnchorId, label: 'GPS before', evidence: true },
      { id: suggestion.previousMemoryId, label: 'Previous BeReal', evidence: false },
      { id: suggestion.nextMemoryId, label: 'Next BeReal', evidence: false },
      { id: suggestion.afterAnchorId, label: 'GPS after', evidence: true },
    ];
    return posts.flatMap(({ id, label, evidence }) => {
      const memory = memoriesById.get(id);
      if (!memory || (!evidence && (id === suggestion.beforeAnchorId || id === suggestion.afterAnchorId))) return [];
      return [{ memory, label, evidence }];
    });
  }

  function contextTime(memory: ExplorerMemory, suggestion: TravelTimezoneSuggestion) {
    const hours = (Date.parse(memory.takenAt) - Date.parse(suggestion.takenAt)) / 3_600_000;
    if (hours === 0) return 'Same capture time';
    const duration = Math.abs(hours) < 0.1 ? 'Under 6 min' : durationFormat.format(Math.abs(hours));
    return hours < 0 ? duration + ' earlier' : duration + ' later';
  }

  function toggle(id: string, checked: boolean) {
    const next = new Set(excluded);
    if (checked) next.delete(id);
    else next.add(id);
    excluded = next;
  }

  function setHome(zone: string) {
    if (zone === activeHome) return;
    chosenHome = zone;
    excluded = new Set();
    result = null;
    selectSuggestion('');
  }

  function selectSuggestion(id: string) {
    activeId = id;
    contextId = '';
  }

  async function stepSuggestion(step: number) {
    const target = suggestions[activeIndex + step];
    if (!target) return;
    selectSuggestion(target.id);
    await tick();
    const row = queue?.querySelector('[aria-current="true"]');
    if (!row) return;
    const rowBounds = row.getBoundingClientRect();
    const queueBounds = queue.getBoundingClientRect();
    if (rowBounds.top < queueBounds.top) queue.scrollTop += rowBounds.top - queueBounds.top;
    if (rowBounds.bottom > queueBounds.bottom) queue.scrollTop += rowBounds.bottom - queueBounds.bottom;
  }

  async function toggleContext(id: string) {
    contextId = contextId === id ? '' : id;
    await tick();
    photoStage?.scrollIntoView({ block: 'nearest' });
  }

  async function returnToCandidate() {
    const contextButton = photoStage?.closest('.detail')?.querySelector<HTMLButtonElement>('.context-post[aria-pressed="true"]');
    contextId = '';
    await tick();
    contextButton?.focus({ preventScroll: true });
  }

  async function apply() {
    // Keep the current preview if it was skipped, or move to the next remaining suggestion.
    const remaining = suggestions.slice(activeIndex).find(({ id }) => excluded.has(id))
      ?? suggestions.find(({ id }) => excluded.has(id));
    selectSuggestion(remaining?.id ?? '');
    result = updateMemoriesTimezones(new Map(selected.map(({ id, timezone }) => [id, timezone])), true);
    await tick();
    const currentRow = queue?.querySelector<HTMLButtonElement>('[aria-current="true"]');
    (currentRow ?? closeButton)?.focus();
  }
</script>

<Modal bind:open title="Travel time zones" maxWidth={suggestions.length ? '1060px' : '600px'} withinView>
  <div class="review-intro">
    <p>Review photos without GPS whose surrounding geotags agree on a time zone away from home.</p>
    <div class="home-zone">
      <p>Home time zone</p>
      <TimezonePicker value={activeHome} timezones={homeOptions} label="Home time zone" variant="embedded" onChange={setHome} />
    </div>
  </div>

  {#if corrected.length}
    <button class="saved-trigger" type="button" aria-haspopup="dialog" on:click={openSaved}>
      <span>Saved time zone overrides</span><b>{corrected.length}</b><ChevronRight size={16}/>
    </button>
    <dialog class="saved-dialog" bind:this={savedDialog} aria-label="Saved time zone overrides"
      on:keydown={(event) => { if (event.key === 'Escape') {
          event.stopPropagation();
          event.preventDefault();
          if (anchor) dismissPicker();
          else savedDialog.close();
        } }}>
      <header>
        <h4>Saved time zone overrides · {corrected.length}</h4>
      </header>
      <div class="saved-list">
        {#each corrected as memory (memory.id)}
          {@const original = memory.timezone || currentZone}
          {@const saved = draft.get(memory.id) ?? memory.timezoneOverride!}
          <article class:pending={draft.has(memory.id)}>
            <span class="saved-photo"><MemoryMapThumbnail {memory} /></span>
            <div class="saved-meta">
              <h5>{memory.caption || memory.locationName || memory.dateFormatted}</h5>
              <div class="saved-times">
                <div><strong>Original · {zoneLabel(original)}</strong>
                  <time datetime={memory.takenAt} title={$memoryHeaderSettings.showWeekdays ? new Date(memory.takenAt).toLocaleDateString(undefined, { weekday: "long", timeZone: original }) : undefined}>{captureTime(memory.takenAt, original)}</time></div>
                <ArrowRight size={16} aria-hidden="true" />
                <div><strong>{!saved ? 'Restore original' : draft.has(memory.id) ? 'Pending' : 'Saved'} · {zoneLabel(saved || original)}</strong>
                  <time datetime={memory.takenAt} title={$memoryHeaderSettings.showWeekdays ? new Date(memory.takenAt).toLocaleDateString(undefined, { weekday: "long", timeZone: saved || original }) : undefined}>{captureTime(memory.takenAt, saved || original)}</time></div>
              </div>
              <div class="edit-actions">
                <button class="btn btn-secondary btn-sm change-zone" data-id={memory.id}
                  aria-expanded={anchor?.dataset.id === memory.id} aria-haspopup="listbox"
                  on:click={event => anchor = anchor === event.currentTarget ? undefined : event.currentTarget}>
                  Change zone
                </button>
                {#if anchor?.dataset.id === memory.id}
                  <TimezonePicker {anchor} dismiss={() => anchor = undefined} value={saved || original} {timezones}
                    label="Override time zone" variant="embedded" onChange={zone => editZone(memory, 'change', zone)} />
                {/if}
                <button class="btn btn-secondary btn-sm restore" disabled={!saved} on:click={() => editZone(memory, 'change')}>Restore original</button>
                <button class="btn btn-secondary btn-sm" aria-label="Undo" title="Undo" disabled={!histories.get(memory.id)?.undo.length} on:click={() => editZone(memory, 'undo')}><Undo size={15}/></button>
                <button class="btn btn-secondary btn-sm" aria-label="Redo" title="Redo" disabled={!histories.get(memory.id)?.redo.length} on:click={() => editZone(memory, 'redo')}><Redo size={15}/></button>
              </div>
            </div>
          </article>
        {/each}
      </div>
      <footer class="saved-actions">
        <span role="status">{draft.size ? draft.size + ' unsaved' : 'No unsaved changes'}</span>
        <button class="btn btn-secondary btn-sm" on:click={() => savedDialog.close()}>Cancel</button>
        <button class="btn btn-accent-sky btn-sm" disabled={!draft.size} on:click={saveOverrides}>Save</button>
      </footer>
    </dialog>
  {/if}
  {#if result}
    <p class="result" role="status">
      {#if result.count}
        Updated the capture time zone for {result.count} {result.count === 1 ? 'photo' : 'photos'}.
        {#if !result.persisted}The changes are available for this session only.{/if}
      {:else}
        No capture time zones were updated.
      {/if}
    </p>
  {/if}

  {#if active && candidate && preview}
    <div class="workspace">
      <section class="queue" aria-label="Suggested corrections">
        <div class="queue-toolbar">
          <h4>Suggested corrections</h4>
          <p class="selection-count" aria-live="polite">{selected.length} of {suggestions.length} selected</p>
          <div class="selection-actions">
            <button type="button" class="text-button" disabled={selected.length === suggestions.length} on:click={() => (excluded = new Set())}>Select all</button>
            <button type="button" class="text-button" disabled={!selected.length} on:click={() => (excluded = new Set(suggestions.map(({ id }) => id)))}>Clear selection</button>
          </div>
        </div>
        <ul class="suggestions" bind:this={queue}>
          {#each suggestions as suggestion, index (suggestion.id)}
            {@const date = listDateFormat.format(new Date(suggestion.takenAt))}
            <li class:current={suggestion.id === active.id}>
              <input type="checkbox" checked={!excluded.has(suggestion.id)}
                aria-label={'Include suggestion ' + (index + 1) + ', ' + date}
                on:change={(event) => toggle(suggestion.id, event.currentTarget.checked)} />
              <button type="button" class="preview-row" aria-current={suggestion.id === active.id ? 'true' : undefined}
                on:click={() => selectSuggestion(suggestion.id)}>
                <span class="row-date">{date} · {byId.get(suggestion.id)?.timeFormatted}</span>
                <span class="row-zone">{zoneLabel(suggestion.timezone)}</span>
              </button>
            </li>
          {/each}
        </ul>
      </section>

      <section class="detail" aria-label="Correction preview">
        <div class="preview-toolbar">
          <h4>Photo preview</h4>
          <div class="step-controls">
            <button type="button" class="btn btn-secondary btn-sm" aria-label="Previous suggestion" disabled={activeIndex === 0}
              on:click={() => stepSuggestion(-1)}><ChevronLeft size={16} /></button>
            <span>{activeIndex + 1} of {suggestions.length}</span>
            <button type="button" class="btn btn-secondary btn-sm" aria-label="Next suggestion" disabled={activeIndex + 1 === suggestions.length}
              on:click={() => stepSuggestion(1)}><ChevronRight size={16} /></button>
          </div>
        </div>

        <div class="preview-layout">
          <div class="photo-stage" bind:this={photoStage}>
            <div class="photo">
              {#key preview.id}
                <DualCameraFrame
                  primarySrc={preview.primaryPath || preview.secondaryPath}
                  secondarySrc={preview.primaryPath ? preview.secondaryPath : undefined}
                  isVideo={preview.isVideo}
                  alt={contextPreview ? contextPreview.label + ' BeReal' : 'BeReal with a suggested correction'}
                  interactive={false} size="md" previewMaxSize={600} showDebugBadge={false}
                />
              {/key}
            </div>
          </div>
          <div class="photo-details">
            <h5 aria-live="polite">{contextPreview?.label ?? 'Suggested correction'}</h5>
            {#if contextPreview}
              <p class="context-capture">{captureTime(preview.takenAt, preview.timezoneOverride ?? preview.timezone ?? currentZone)}</p>
              <p>{preview.locationName || (preview.location ? 'GPS location available' : 'No GPS location')}</p>
              {#if preview.caption}<p class="caption">{preview.caption}</p>{/if}
              <button class="btn btn-secondary btn-sm" type="button" on:click={returnToCandidate}>Back to suggested photo</button>
            {:else}
              <dl class="comparison">
                <div>
                  <dt>Current capture time</dt>
                  <dd>{captureTime(candidate.takenAt, currentZone)}</dd>
                  <dd class="zone-name">{zoneLabel(currentZone)}</dd>
                </div>
                <div class="suggested-time">
                  <dt><ArrowRight size={13} aria-hidden="true" /> Proposed capture time</dt>
                  <dd>{captureTime(candidate.takenAt, active.timezone)}</dd>
                  <dd class="zone-name">{zoneLabel(active.timezone)}</dd>
                </div>
              </dl>
              {#if candidate.caption}<p class="caption">{candidate.caption}</p>{/if}
            {/if}
          </div>
        </div>

        <section class="context" aria-label="Surrounding BeReals">
          <h5>Surrounding BeReals</h5>
          <p>Both GPS posts point to {zoneLabel(active.timezone)} and were taken within 72 hours of each other.</p>
          <div class="context-posts">
            {#each context as { memory, label, evidence } (memory.id)}
              <button type="button" class="context-post" aria-pressed={contextId === memory.id}
                on:click={() => toggleContext(memory.id)}>
                <span class="context-thumb"><MemoryMapThumbnail {memory} /></span>
                <span class="context-meta">
                  <strong>{#if evidence}<MapPin size={12} aria-hidden="true" />{/if}{label}</strong>
                  <span>{contextTime(memory, active)}</span>
                  {#if memory.locationName}<span class="place">{memory.locationName}</span>{/if}
                </span>
              </button>
            {/each}
          </div>
        </section>
      </section>
    </div>
  {:else if !result?.count}
    <div class="empty">
      <h4>No suggested corrections</h4>
      <p>A suggestion needs two GPS-tagged BeReals in the same away time zone within 72 hours.</p>
    </div>
  {/if}

  <svelte:fragment slot="footer">
    <button type="button" class="btn btn-secondary btn-sm" bind:this={closeButton} on:click={() => (open = false)}>Close</button>
    {#if suggestions.length}
      <button type="button" class="btn btn-accent-sky btn-sm" disabled={!selected.length} on:click={apply}>
        Apply to {selected.length} {selected.length === 1 ? 'photo' : 'photos'}
      </button>
    {/if}
  </svelte:fragment>
</Modal>

<style>
  .saved-trigger, .saved-dialog header {
    display:flex; align-items:center; gap:10px; color:var(--text-main); font-weight:650;
  }
  .saved-trigger {
    flex:none; padding:11px 14px; border:1px solid var(--border-medium); border-radius:var(--radius-md);
    background:var(--bg-card); font-size: var(--type-control); cursor:pointer;
  }
  .saved-trigger:hover, .saved-trigger:focus-visible { border-color:var(--status-info); background:#38bdf810; }
  .saved-trigger b { margin-left:auto; padding:2px 9px; border-radius:99px; color:#98d9ff; background:#38bdf819; }
  .saved-dialog {
    position:fixed; inset:0; margin:auto; width:min(820px,92vw); max-height:82vh;
    padding:0; background:var(--bg-card); color:var(--text-secondary); border:1px solid var(--border-medium);
    border-radius:var(--radius-lg); box-shadow:0 24px 72px #0009; overflow:hidden;
  }
  .saved-dialog[open] { display:flex; flex-direction:column; }
  .saved-dialog::backdrop { background:#03050abd; }
  .saved-dialog header { justify-content:space-between; padding:16px 20px; border-bottom:1px solid var(--border-medium); }
  .saved-actions, .edit-actions { display:flex; align-items:center; gap:8px; flex-wrap:wrap; }
  .saved-actions { padding:14px 20px; border-top:1px solid var(--border-medium); font-size: var(--type-control); }
  .saved-actions span { margin-right:auto; }
  .saved-meta .edit-actions { margin:12px 0 4px; }
  .saved-dialog header { flex-wrap:wrap; }
  .saved-dialog h4, .saved-meta h5 { color:var(--text-main); font-weight:650; }
  .saved-times div { background:var(--bg-input); padding:10px; border-radius:8px; }
  .saved-times div:last-child { background:#38bdf810; }
  .pending .saved-times div:last-child { box-shadow:inset 0 0 0 1px #38bdf875; }
  .saved-list { overflow:auto; overscroll-behavior:contain; scrollbar-gutter:stable; padding:0 16px; }
  .saved-list article {
    display:grid; grid-template-columns:108px minmax(0,1fr); align-items:center; gap:20px; padding:16px 0;
    contain-intrinsic-size:auto 170px;
  }
  .saved-list article + article { border-top:1px solid var(--border-subtle); }
  .saved-photo { aspect-ratio:3/4; border-radius:10px; overflow:hidden; }
  .saved-meta { overflow-wrap:anywhere; }
  .saved-meta h5 { font-size:15px; margin-bottom:12px; }
  .saved-times { display:grid; grid-template-columns:1fr auto 1fr; align-items:center; gap:12px; font-size: var(--type-support); }
  .saved-times strong, .saved-times time { display:block; }
  .saved-times time { color:var(--text-main); font-size: var(--type-control); margin-top:4px; font-variant-numeric:tabular-nums; }
  .saved-times div:last-child strong { color:var(--status-info); }
  @media(max-width:720px) {
    .saved-times { grid-template-columns:1fr; gap:8px; }
    .saved-times :global(svg) { display:none; }
    .saved-list article { grid-template-columns:84px minmax(0,1fr); gap:12px; }
  }
  p, h4, h5, dl, dd { margin: 0; }
  h4, h5, .home-zone p { color: var(--text-main); font-weight: 650; }
  h4 { font-size: 14px; }
  h5 { font-size: var(--type-control); }
  .review-intro {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 320px);
    align-items: start;
    gap: 12px 24px;
  }
  .review-intro > p { max-width: 62ch; padding-block: 5px; }
  .home-zone { display: grid; gap: 4px; }
  .workspace {
    display: grid;
    grid-template-columns: minmax(180px, 245px) minmax(0, 1fr);
    gap: 18px;
    align-items: start;
    padding-top: 12px;
    border-top: 1px solid var(--border-subtle);
  }
  .queue {
    min-width: 0;
    background: var(--bg-card-subtle);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-md);
  }
  .queue-toolbar { padding: 10px 12px 6px; }
  .selection-count, .row-zone, .zone-name, .context-meta > span { font-size: var(--type-support); }
  .selection-actions { display: flex; gap: 12px; }
  .text-button {
    padding: 5px 0;
    color: var(--status-info);
    font-size: var(--type-support);
    font-weight: 600;
    cursor: pointer;
  }
  .text-button:hover:not(:disabled) { text-decoration: underline; }
  .suggestions {
    list-style: none;
    margin: 0;
    padding: 0;
    max-height: min(49vh, 370px);
    overflow: auto;
    border-radius: 0 0 var(--radius-md) var(--radius-md);
  }
  .suggestions li {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    align-items: center;
    gap: 8px;
    padding-inline: 10px 2px;
    border-top: 1px solid var(--border-subtle);
  }
  .suggestions li:hover { background: var(--bg-input); }
  .suggestions li.current { background: color-mix(in srgb, var(--status-info) 11%, var(--bg-card-subtle)); }
  .suggestions input { inline-size: 16px; block-size: 16px; cursor: pointer; accent-color: var(--status-info); }
  .preview-row {
    display: grid;
    gap: 2px;
    padding: 8px 6px;
    text-align: start;
    color: var(--text-secondary);
    cursor: pointer;
  }
  .row-date { color: var(--text-main); font-weight: 650; }
  .row-zone, .zone-name { overflow-wrap: anywhere; }
  .preview-toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    margin-bottom: 8px;
  }
  .step-controls { display: flex; align-items: center; gap: 8px; white-space: nowrap; font-variant-numeric: tabular-nums; }
  .step-controls button { padding-inline: 7px; }
  .preview-layout {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(170px, .9fr);
    align-items: start;
    gap: 16px;
  }
  .photo-stage {
    display: grid;
    place-items: center;
    min-height: 240px;
    padding: 8px;
    background: var(--bg-input);
    border-radius: var(--radius-md);
  }
  .photo { width: min(100%, 190px); }
  .photo-details { display: grid; justify-items: start; gap: 8px; min-width: 0; padding-block: 5px; overflow-wrap: anywhere; }
  .comparison { width: 100%; }
  .comparison > div { padding: 7px 0; }
  .comparison dt { display: flex; align-items: center; gap: 5px; font-size: var(--type-support); }
  .comparison dd:not(.zone-name), .context-capture { color: var(--text-main); font-weight: 650; font-variant-numeric: tabular-nums; }
  .comparison .suggested-time { border-top: 1px solid var(--border-subtle); }
  .suggested-time dt { color: var(--status-info); }
  .caption { color: var(--text-main); max-height: 5em; overflow: auto; white-space: pre-wrap; }
  .context { margin-top: 12px; padding-top: 10px; border-top: 1px solid var(--border-subtle); }
  .context > p { margin: 2px 0 8px; }
  .context-posts { display: grid; grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); gap: 6px; }
  .context-post {
    display: grid;
    grid-template-columns: 40px minmax(0, 1fr);
    align-items: center;
    gap: 8px;
    padding: 5px;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    color: var(--text-secondary);
    text-align: start;
    cursor: pointer;
  }
  .context-post:hover { background: var(--bg-input); }
  .context-post[aria-pressed="true"] { border-color: var(--status-info); }
  .context-thumb {
    aspect-ratio: 3 / 4;
    border-radius: 4px;
    --map-thumbnail-pip-border: 1px;
    --map-thumbnail-pip-radius: 3px;
  }
  .context-meta { display: grid; gap: 1px; min-width: 0; }
  .context-meta strong { display: flex; align-items: center; gap: 4px; color: var(--text-main); font-size: var(--type-support); }
  .context-meta .place { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .preview-row:focus-visible, .context-post:focus-visible, .suggestions input:focus-visible, .text-button:focus-visible {
    outline: 2px solid var(--status-info);
    outline-offset: -2px;
  }
  .empty, .result { padding: 10px 12px; background: var(--bg-card-subtle); border-radius: var(--radius-sm); }
  .result { color: var(--text-main); }
  @media (max-width: 740px) {
    .workspace { grid-template-columns: minmax(0, 1fr); gap: 12px; }
    .suggestions { max-height: 140px; }
  }
  @media (max-width: 480px) {
    .review-intro, .preview-layout, .context-posts { grid-template-columns: minmax(0, 1fr); }
  }
</style>
