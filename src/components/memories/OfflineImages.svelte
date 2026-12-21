<script lang="ts">
  import { onDestroy } from 'svelte';
  import { explorerData } from '$lib/memoriesStore';
  import {
    cache,
    avatarJobs,
    downloads,
    cancelDownloads,
    imagePanel,
    imageSummary,
    libraryOwner,
    knownMissing,
    startImages,
    resetImages,
  } from '$lib/morphe';
  import { labels, retryable, type Task } from '$lib/imageQueue';
  import { safeInvoke } from '$lib/tauri';
  import { getSafeImageSrc } from '$lib/memoriesStore';
  import Modal from '$components/Modal.svelte';
  import Toggle from '$components/Toggle.svelte';
  import Smile from 'lucide-svelte/icons/smile';
  import Zap from 'lucide-svelte/icons/zap';
  import Users from 'lucide-svelte/icons/users';
  import Check from 'lucide-svelte/icons/check';
  import X from 'lucide-svelte/icons/x';
  import Cloud from 'lucide-svelte/icons/cloud-download';
  const categories = ['Standard', 'Instant', 'Profiles'] as const;
  const titles = ['Standard RealMojis', 'Instant RealMojis', 'Profile pictures'];
  const icons = [Smile, Zap, Users];
  let reviewing = false;
  let chosen: boolean[] = [false, false, false],
    refresh = false,
    includeMissing = false,
    confirmClear = false,
    error = '';
  let now = Date.now(),
    clock: ReturnType<typeof setInterval> | undefined;
  $: if ($downloads.running && !clock) {
    now = Date.now();
    clock = setInterval(() => (now = Date.now()), 500);
  } else if (!$downloads.running && clock) {
    clearInterval(clock);
    clock = undefined;
  }
  let panelWasOpen = false;
  let background = false;
  $: if ($imagePanel) {
    panelWasOpen = true;
    background = false;
  } else if (panelWasOpen) {
    panelWasOpen = false;
    if (!background && $downloads.running) cancelDownloads();
  }
  onDestroy(() => {
    clearInterval(clock);
    if (panelWasOpen && !background && $downloads.running) cancelDownloads();
  });
  $: lib = $explorerData?.enhanced;
  $: tasks = buildTasks(lib?.events || [], $explorerData?.userName || $libraryOwner);
  function buildTasks(events: import('$lib/morphe').Library['events'], me: string) {
    const unique = new Map<string, Task>();
    for (const s of events) {
      if (!s) continue;
      for (const r of s.realmojis) {
        if (r.url.startsWith('https://'))
          unique.set(r.url, { key: r.url, user: r.username, category: r.emoji === '⚡' ? 'Instant' : 'Standard' });
        if (r.username !== me)
          unique.set('@' + r.username, {
            key: '@' + r.username,
            user: r.username,
            category: 'Profiles',
            account: r.url.split('/Photos/')[1]?.split('/')[0],
          });
      }
      for (const c of s.comments)
        if (c.username !== me && !unique.has('@' + c.username))
          unique.set('@' + c.username, { key: '@' + c.username, user: c.username, category: 'Profiles' });
    }
    return [...unique.values()];
  }
  $: missing = new Set($knownMissing);
  $: groups = categories.map((name) => tasks.filter((t) => t.category === name));
  $: ready = groups.map((g) =>
    g.filter(
      (t) =>
        (!$cache[t.key] && (includeMissing || !missing.has(t.key))) ||
        (refresh && t.category === 'Profiles' && !!$cache[t.key]),
    ),
  );
  $: selection = ready.flatMap((g, i) => (chosen[i] ? g : []));
  $: remaining = ready.reduce((n, g) => n + g.length, 0);
  $: unavailable = tasks.filter((t) => missing.has(t.key) && !$cache[t.key]).length;
  $: cached = tasks.filter((t) => !!$cache[t.key]).length;
  $: d = $downloads;
  $: retry = d.failures.filter((f) => retryable(f.issue));
  $: skipped = d.failures.length - retry.length;
  $: seconds = Math.ceil((d.waitUntil - now) / 1000);
  $: percent = d.total ? Math.floor((d.done / d.total) * 100) : 100;
  $: heading = d.cancelled
    ? 'Download stopped'
    : !d.running
      ? retry.length
        ? 'Finished with issues'
        : d.unchanged && d.unchanged === d.total ? 'No change' : d.failures.length ? 'Check complete' : 'Download complete'
      : d.paused
        ? 'Paused'
        : seconds > 0
          ? 'Waiting ' + seconds + 's'
          : 'Saving images';
  $: counts = (d.saved || !d.unchanged ? d.saved + ' saved' : '') +
    (d.unchanged ? (d.saved ? ' · ' : '') + d.unchanged + ' unchanged' : '');
  let selected = new Set<string>();
  let clearing = false;
  let allLibraries = false;
  let review = false;
  let filter = '';
  $: saved = tasks.filter(t => $cache[t.key]);
  $: visible = saved.filter(t => t.user.toLowerCase().includes(filter.trim().toLowerCase().replace(/^@/, '')));
  function select(items: Task[], checked: boolean) {
    for (const t of items) checked ? selected.add(t.key) : selected.delete(t.key);
    selected = new Set(selected);
  }
  function chooseImages() {
    selected = new Set();
    filter = '';
    review = allLibraries = false;
    confirmClear = true;
  }
  $: if (!$imagePanel) {
    confirmClear = false;
    error = '';
  }
  function done() {
    imageSummary.set(false);
    imagePanel.set(false);
    chosen = [false, false, false];
    refresh = includeMissing = false;
  }
  async function clear() {
    if (clearing || $downloads.running || (!allLibraries && !selected.size)) return;
    clearing = true;
    error = '';
    try {
      if (allLibraries) {
        await safeInvoke('morphe_cache', { action: 'clear' });
        resetImages();
      } else {
        const remaining = await safeInvoke<Record<string,string>>('morphe_cache', {
          action: 'clear_selected', keys: [...selected]
        });
        cache.set(remaining);
        avatarJobs.update(j => Object.fromEntries(Object.entries(j).filter(([user]) => !selected.has('@' + user))));
      }
      confirmClear = false;
    } catch (e) {
      error = String(e);
    } finally {
      clearing = false;
    }
  }
</script>

{#if $imageSummary && !$imagePanel}
  <div class="dock" role="status">
    <button class="summary" on:click={() => imagePanel.set(true)}>
      {#if d.running}<span class="dial" style:--percent={percent + '%'}></span>{:else}<Cloud size={18} />{/if}
      <span
        >{heading}<small
          >{d.running ? d.done + ' / ' + d.total : counts}{retry.length
            ? ' · ' + retry.length + ' to review'
            : ''}</small
        ></span
      ></button
    >
    {#if !d.running}<button aria-label="Dismiss download summary" on:click={done}><X size={16} /></button>{/if}
  </div>
{/if}
<Modal bind:open={$imagePanel} title="Offline images" maxWidth="540px">
  <div class="body">
    {#if $imageSummary}
      <div class="hero" role="status">
        <span class="dial" style:--percent={percent + '%'}
          >{#if d.running || d.cancelled}{percent}%{:else if retry.length}{retry.length}{:else}<Check
              size={26}
            />{/if}</span
        >
        <div>
          <h3>{heading}</h3>
          <p>
            {d.running && seconds > 0
              ? d.waitReason
              : d.running
                ? d.current + ' · ' + d.done + ' of ' + d.total + ' checked'
                : counts + ' · ' + skipped + ' unavailable · ' + retry.length + ' to review'}
          </p>
        </div>
      </div>
      {#if d.running}
        <div
          class="track"
          role="progressbar"
          aria-label="Images checked"
          aria-valuenow={d.done}
          aria-valuemin={0}
          aria-valuemax={d.total}
        >
          <i style:width={percent + '%'}></i>
        </div>
      {:else if !retry.length && !d.cancelled}<p>
          {d.unchanged === d.total && d.total ? 'The saved images match the latest downloads.' : 'Saved images are ready in Memories.'}{skipped ? ' Initials and emoji will fill the gaps.' : ''}
        </p>{/if}
      {#if d.limited || d.retries}<p>{d.limited} rate limit responses · {d.retries} automatic retries</p>{/if}
      {#if d.failures.length}
        <details bind:open={reviewing}>
          <summary class="studio-disclosure">Review {d.failures.length} unavailable or failed images</summary>
          <div class="issues">
            {#each d.failures as f}
              <div>
                <span
                  ><strong>@{f.user}</strong> · {f.category}<small
                    >{f.issue.stage === 'profile' && f.issue.kind === 'missing'
                      ? 'Profile unavailable · possibly renamed or deleted'
                      : labels[f.issue.kind] || 'Unavailable'}{f.issue.status ? ' · HTTP ' + f.issue.status : ''} · {f
                      .issue.stage}</small
                  ></span
                >
                {#if !d.running && retryable(f.issue)}<button
                    class="btn btn-secondary btn-sm"
                    on:click={() => startImages([f], true, true)}>Retry</button
                  >{/if}
              </div>
            {/each}
          </div>
        </details>
      {/if}
      <footer>
        {#if d.running}
          <button class="btn btn-secondary" on:click={cancelDownloads}>Stop</button>
          <button class="btn btn-secondary" on:click={() => downloads.update((s) => ({ ...s, paused: !s.paused }))}
            >{d.paused ? 'Resume' : 'Pause'}</button
          >
          <button class="btn btn-primary" on:click={() => { background = true; imagePanel.set(false); }}>Run in background</button>
        {:else}
          {#if lib}<button on:click={() => imageSummary.set(false)}>Manage images</button>{/if}
          {#if retry.length}<button class="btn btn-secondary" on:click={() => startImages(retry, true, true)}
              >Retry {retry.length} failed</button
            >{/if}
          <button class="btn btn-primary" on:click={done}>Done</button>
        {/if}
      </footer>
    {:else if confirmClear}
      <div>
        <h3>{review ? 'Clear cached images?' : 'Choose images to clear'}</h3>
        <p>Original archives stay intact. Images are shared across libraries. Clearing a profile also removes its photo history.</p>
      </div>
      {#if review}
        <p>{allLibraries ? 'Remove all offline images from every library?' : 'Remove ' + selected.size + ' selected images from this device?'}</p>
        {#if error}<p role="alert">{error}</p>{/if}
        <footer>
          <button class="btn btn-secondary" disabled={clearing} on:click={() => review = false}>Back</button>
          <button class="btn btn-danger" disabled={clearing || d.running} on:click={clear}>{clearing ? 'Clearing…' : 'Clear images'}</button>
        </footer>
      {:else}
        <Toggle label="All images across all libraries" bind:checked={allLibraries} accentColor="rose"/>
        {#if !allLibraries}
          <input class="find" type="search" aria-label="Find cached images by username" placeholder="Find by username" bind:value={filter}/>
          <div class="cache-list">
            {#each groups as g, i}
              {@const items = visible.filter(t => t.category === categories[i])}
              {#if items.length}
                <Toggle label={titles[i] + ' · ' + items.length} checked={items.every(t => selected.has(t.key))}
                  onChange={v => select(items,v)} accentColor="cyan"/>
                {#each items as item, n (item.key)}
                  <button class="image-row" aria-pressed={selected.has(item.key)} on:click={() => select([item], !selected.has(item.key))}>
                    <img src={getSafeImageSrc($cache[item.key])} loading="lazy" alt="" />
                    <span>@{item.user} · {item.category} {n+1}</span>
                    {#if selected.has(item.key)}<Check size={17}/>{/if}
                  </button>
                {/each}
              {/if}
            {/each}
            {#if !visible.length}<p>No saved images match.</p>{/if}
          </div>
        {/if}
        <footer>
          <button class="btn btn-secondary" on:click={() => confirmClear = false}>Cancel</button>
          <button class="btn btn-primary" disabled={!allLibraries && !selected.size} on:click={() => review = true}>
            {allLibraries ? 'Review all images' : 'Review selection (' + selected.size + ')'}
          </button>
        </footer>
      {/if}
    {:else}
      <div>
        <h3>{cached.toLocaleString()} saved on this device</h3>
        <p>
          {remaining
            ? 'Choose what to save from BeReal. Downloads continue while you browse.'
            : 'All available images are saved.'}
        </p>
      </div>
      <div>
        {#each groups as g, i}
          <div class="choice">
            <svelte:component this={icons[i]} size={19} />
            <Toggle
              label={titles[i]}
              description={g.filter((t) => $cache[t.key]).length.toLocaleString() +
                ' of ' +
                g.length.toLocaleString() +
                ' saved' +
                (ready[i].length ? ' · ' + ready[i].length.toLocaleString() + ' to check' : '')}
              bind:checked={chosen[i]}
              disabled={!ready[i].length}
              accentColor="cyan"
            />
          </div>
        {/each}
      </div>
      {#if unavailable}<Toggle
          label={'Recheck ' + unavailable + ' unavailable images'}
          bind:checked={includeMissing}
          accentColor="cyan"
        />{/if}
      {#if groups[2].some((t) => $cache[t.key])}<Toggle
          label="Refresh saved profiles"
          bind:checked={refresh}
          accentColor="cyan"
          onChange={(v) => (chosen[2] = v)}
        />{/if}
      {#if chosen[2]}<p>Profile downloads look up usernames on public BeReal pages.</p>{/if}
      <footer>
          {#if Object.keys($cache).length}<button class="btn btn-secondary" on:click={chooseImages}>Clear cache…</button>{/if}
          <button class="btn btn-secondary" on:click={done}>{selection.length ? 'Later' : 'Done'}</button>
          {#if selection.length}<button class="btn btn-primary" on:click={() => startImages(selection, refresh)}
              >Download {selection.length.toLocaleString()} images</button
            >{/if}
      </footer>
    {/if}
  </div>
</Modal>

<style>
  .find { background:var(--bg-input); color:var(--text-main); border:1px solid var(--border-medium); border-radius:8px; padding:10px; }
  .cache-list { max-height:32vh; overflow:auto; overscroll-behavior:contain; padding-right:10px; }
  .image-row { display:flex; width:100%; align-items:center; gap:10px; padding:6px 10px; border-radius:8px; margin:4px 0; font-size:13px; }
  .image-row img { width:38px; height:38px; object-fit:cover; border-radius:50%; }
  .image-row span { flex:1; text-align:left; overflow-wrap:anywhere; }
  .image-row[aria-pressed=true] { background:#7dd3fc20; color:#9adeff; }

  .body {
    display: grid;
    gap: 20px;
    font-size: 14px;
    color: var(--text-main);
  }
  .choice,
  .hero,
  footer,
  .dock,
  .summary,
  .issues > div {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .choice {
    border-bottom: 1px solid var(--border-subtle);
    padding: 14px 0;
    color: #8cdcff;
  }
  .choice :global(.toggle-container) {
    flex: 1;
  }
  .hero {
    gap: 18px;
  }
  h3 {
    font-weight: 680;
    font-size: 20px;
    letter-spacing: -0.025em;
  }
  p,
  small,
  summary,
  footer > button:not(.btn) {
    color: #b4b5c1;
    font-size: 13px;
    line-height: 1.5;
  }
  p,
  small {
    display: block;
    margin-top: 4px;
  }
  button:not(.btn),
  summary {
    cursor: pointer;
    color: inherit;
  }
  button:not(.btn):hover {
    color: #7dd3fc;
  }
  .issues {
    max-height: 195px;
    overflow: auto;
  }
  .issues > div {
    justify-content: space-between;
    padding: 10px 3px;
    border-bottom: 1px solid var(--border-subtle);
  }
  .track {
    height: 7px;
    background: #303139;
    border-radius: 8px;
    overflow: hidden;
  }
  .track i {
    display: block;
    height: 100%;
    background: #70d5fd;
    transition: width 0.22s;
  }
  .dial {
    display: grid;
    place-items: center;
    position: relative;
    isolation: isolate;
    flex: none;
    width: 68px;
    aspect-ratio: 1;
    font-weight: 700;
    font-variant-numeric: tabular-nums;
  }
  .dial:before {
    content: '';
    position: absolute;
    inset: 0;
    border-radius: 50%;
    background: conic-gradient(#75d4fa var(--percent), #343542 0);
    mask: radial-gradient(transparent 57%, black 60%);
    z-index: -1;
  }
  .dock {
    position: fixed;
    right: 22px;
    bottom: 22px;
    z-index: 1000;
    background: #191a21;
    color: white;
    box-shadow: 0 8px 26px #0005;
    border: 1px solid var(--border-medium);
    padding: 12px 16px;
    border-radius: 14px;
  }
  .dock .dial {
    width: 34px;
  }
  .summary {
    text-align: left;
    font-weight: 600;
    font-size: 13px;
  }
  .summary small {
    font-weight: 400;
  }
  footer {
    justify-content: flex-end;
    flex-wrap: wrap;
  }
  footer > button:first-child:not(.btn) {
    margin-right: auto;
  }
</style>
