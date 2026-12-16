<script lang="ts">
  import { tick } from 'svelte';
  import ActivityIcon from './ActivityIcon.svelte';
  import { details, delay } from '$lib/morphe';
  import { summary, type Interaction } from '$lib/interactionStats';
  import MemoryMapThumbnail from './MemoryMapThumbnail.svelte';
  import Minus from 'lucide-svelte/icons/minus';
  import Plus from 'lucide-svelte/icons/plus';
  import Music from 'lucide-svelte/icons/music';
  import X from 'lucide-svelte/icons/x';

  export let group: string;
  export let bucket: string;
  export let groups: [string,Interaction[]][];
  const sections = [
    ['month','Month'], ['hour','Hour'], ['weekday','Weekday'], ['emoji','Reaction'],
    ['place','Place'], ['post','Most active memories'], ['visibility','Visibility'],
    ['type','Post type'], ['late','Timing'], ['music','Music'],
  ];
  const weekdays = ['Mon','Tue','Wed','Thu','Fri','Sat','Sun'];
  const hours = Array.from({length:24}, (_,i) => String(i).padStart(2,'0') + ':00');
  const monthNames = 'Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec'.split(' ');
  let horizontal = true;
  let postLimit = 12;
  $: selectedIndex = group === 'post' && bucket ? groups.findIndex(([key]) => key === bucket) : -1;
  $: postGroups = group === 'post' ? groups.slice(0, Math.max(postLimit, selectedIndex+1)) : groups;
  // A missing month is a zero, not a break in the date axis.
  function monthlySeries(items: typeof stats) {
    if (!items.length) return [];
    const cursor = new Date(items[0].key + '-01T00:00:00Z');
    const end = new Date(items[items.length-1].key + '-01T00:00:00Z');
    const lookup = new Map(items.map(item => [item.key, item]));
    const months = [];
    while (cursor <= end) {
      const key = cursor.toISOString().slice(0,7);
      months.push({ key, count:lookup.get(key)?.count ?? 0 });
      cursor.setUTCMonth(cursor.getUTCMonth()+1);
    }
    return months;
  }
  let zoom = 100;
  let rail: HTMLDivElement;
  $: stats = postGroups.map(([key,items]) => {
    const posts = new Set(items.map(r => r.memory.id)).size;
    const reactions = items.filter(r => 'emoji' in r.event).length;
    const memory = items[0].memory;
    const label = group === 'post' ? memory.dateFormatted + ' · ' + memory.timeFormatted : key;
    return { key, label, count:items.length, posts, reactions, comments:items.length-reactions, memory };
  });
  $: months = group === 'month' ? monthlySeries(stats) : [];
  $: byKey = new Map(stats.map(item => [item.key, item]));
  $: total = stats.reduce((n,item) => n + item.count,0);
  $: max = Math.max(1,...stats.map(item => item.count));
  $: songs = group !== 'music' ? [] : stats.filter(item => item.key !== 'No music').sort((a,b) => b.posts-a.posts || b.count-a.count);
  $: tracks = songs.reduce((n,item) => n + item.posts,0);
  $: selected = byKey.get(bucket);

  const count = (n:number, unit:string) => n.toLocaleString() + ' ' + (n === 1 ? unit : unit === 'memory' ? 'memories' : unit+'s');
  function choose(key:string) {
    bucket = bucket === key ? '' : key;
  }
  async function resize(value:number) {
    const ratio = horizontal
      ? (rail.scrollTop + rail.clientHeight / 2) / rail.scrollHeight
      : (rail.scrollLeft + rail.clientWidth / 2) / rail.scrollWidth;
    zoom = value;
    await tick();
    if (horizontal) rail.scrollTop = ratio * rail.scrollHeight - rail.clientHeight / 2;
    else rail.scrollLeft = ratio * rail.scrollWidth - rail.clientWidth / 2;
  }
  function wheel(event:WheelEvent) {
    const row = event.currentTarget as HTMLElement;
    if (event.ctrlKey || row.scrollWidth <= row.clientWidth) return;
    event.preventDefault();
    const delta = Math.abs(event.deltaX) > Math.abs(event.deltaY) ? event.deltaX : event.deltaY;
    row.scrollLeft += delta * (event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? row.clientWidth : 1);
  }
</script>

<section class="breakdown" aria-label="Activity by">
  <h3>Activity by</h3>
  <div class="sections">
    {#each sections as [key,label]}
      <button aria-pressed={group === key} on:click={() => {
        if (group !== key) { postLimit=12; group=key; bucket=''; horizontal=true; zoom=100; }
      }}>{label}</button>
    {/each}
  </div>
  {#if total && ['weekday','place','music'].includes(group)}
    <div class="legend"><span>RealMojis</span><span>Comments</span></div>
  {/if}
  {#if !total}
    <p>No {group === 'emoji' ? 'RealMojis' : 'interactions'} match these filters.</p>
  {:else if group === 'month'}
    <div class="toolbar">
      <div class="modes">
        <button aria-pressed={horizontal} on:click={() => { horizontal=true; rail.scrollLeft=0; }}>Bars</button>
        <button aria-pressed={!horizontal} on:click={() => { horizontal=false; rail.scrollTop=0; }}>Columns</button>
      </div>
      <div class="zoom">
        <button aria-label="Zoom out" disabled={zoom<=75} on:click={() => resize(zoom-25)}><Minus size={15}/></button>
        <button aria-label="Reset zoom" on:click={() => resize(100)}>{zoom}%</button>
        <button aria-label="Zoom in" disabled={zoom>=250} on:click={() => resize(zoom+25)}><Plus size={15}/></button>
      </div>
    </div>
    <div class="bars" class:horizontal bind:this={rail} on:wheel|nonpassive={wheel}
      style:--column={zoom*.78+'px'} style:--height={zoom*.36+'px'}>
      {#each months as item, i}
        {@const year = item.key.slice(0,4)}
        {@const month = monthNames[Number(item.key.slice(5))-1]}
        {@const startYear = !i || item.key.endsWith('-01')}
        <button class:year-start={startYear && !horizontal} disabled={!item.count} title={item.key+' · '+count(item.count,'interaction')} aria-pressed={bucket===item.key} on:click={() => choose(item.key)}>
          {#if !horizontal && startYear}<b>{year}</b>{/if}
          <strong>{item.count.toLocaleString()}</strong>
          <i style:--rate={item.count/max}></i>
          <span>{month}{horizontal ? ' ' + year : ''}</span>
        </button>
      {/each}
    </div>
  {:else if group === 'hour' || group === 'weekday'}
    <p>{group === 'hour' ? 'Interactions by hour in UTC. Darker cells have less activity.' : 'RealMojis and comments by day in UTC'}</p>
    <div class="calendar" class:week={group === 'weekday'}>
      {#each group === 'hour' ? hours : weekdays as key}
        {@const item = byKey.get(key)}
        <button disabled={!item} aria-pressed={bucket===key} on:click={() => choose(key)}
          style:--intensity={group==='hour' ? .05 + .38*(item?.count || 0)/max : .06}>
          <span>{key}</span><strong>{(item?.count || 0).toLocaleString()}</strong>
          {#if group==='weekday'}
            <div class="stack"><i style:width={(item?.reactions || 0)/max*100+'%'}></i><i style:width={(item?.comments || 0)/max*100+'%'}></i></div>
            <small>{item?.reactions || 0} / {item?.comments || 0}</small>
          {/if}
        </button>
      {/each}
    </div>
  {:else if group === 'emoji'}
    <div class="cards emoji">
      {#each stats as item}
        <button aria-pressed={bucket===item.key} on:click={() => choose(item.key)}>
          <span>{item.key}</span><strong>{count(item.count,'use')}</strong><small>{count(item.posts,'memory')}</small>
        </button>
      {/each}
    </div>
  {:else if group === 'post'}
    <div class="strip" on:wheel|nonpassive={wheel}>
      {#each stats as item}
        <article>
          <button class="open-memory" on:click={() => details.set({memory:item.memory, tab:'details', galleryIds:groups.map(([key]) => key)})}
            title={item.memory.caption || item.label}>
            <span class="photo"><MemoryMapThumbnail memory={item.memory}/></span>
            <strong>{count(item.count,'interaction')}</strong>
            <small>{item.label}</small>
            {#if item.memory.caption}<span class="truncate">{item.memory.caption}</span>{/if}
          </button>
          <button class="filter-post" aria-pressed={bucket===item.key} on:click={() => choose(item.key)}>Filter activity</button>
        </article>
      {/each}
      {#if postGroups.length < groups.length}
        <button class="more" on:click={() => postLimit=postGroups.length+12}>Show more</button>
      {/if}
    </div>
  {:else if group === 'music' || group === 'place'}
    {#if group === 'music'}
      <p>{count(songs.length,'track')} across {tracks.toLocaleString()} active {tracks===1 ? 'memory' : 'memories'} · {byKey.get('No music')?.posts || 0} without music</p>
    {:else}
      <p>Places ranked by interactions on memories taken there</p>
    {/if}
    <div class="ranking">
      {#each group === 'music' ? songs : stats as item, n}
        <button aria-pressed={bucket===item.key} on:click={() => choose(item.key)}>
          {#if group === 'music'}<Music size={17}/>{:else}<b>{n+1}</b>{/if}
          <strong>{item.label}</strong>
          <span class="stack"><i style:width={100*item.reactions/max+'%'}></i><i style:width={100*item.comments/max+'%'}></i></span>
          <small>{count(item.posts,'memory')}</small><span>{count(item.count,'interaction')}</span>
        </button>
      {/each}
    </div>
    {#if group==='music' && byKey.has('No music')}
      <button class="no-music" aria-pressed={bucket==='No music'} on:click={() => choose('No music')}>Without music · {byKey.get('No music')?.count} interactions</button>
    {/if}
  {:else}
    <p>{group==='visibility' ? 'Share of interactions by audience' : group==='late' ? 'Response speed on late and on-time memories' : 'Interactions per memory by post type'}</p>
    <div class="cards">
      {#each stats as item}
        <button aria-pressed={bucket===item.key} on:click={() => choose(item.key)}>
          <span class="category">
            {#each item.label.split(', ') as label}
              <span class="symbol" class:warm={label==='Late' || label==='Public'} class:mint={label==='On time' || label==='Friends'}><ActivityIcon {label} size={20}/></span>
              {label}
            {/each}
          </span>
          {#if group === 'visibility'}
            <strong>{(100*item.count/total).toFixed(1)}%</strong>
            <div class="stack"><i style:width={100*item.count/total+'%'}></i></div>
          {:else if group === 'type'}
            <strong>{(item.count/item.posts).toFixed(1)} per memory</strong>
          {:else}
            {@const typical = summary(groups.find(([key]) => key === item.key)![1]).median}
            <strong>{typical === undefined ? '—' : delay(typical)} median</strong>
          {/if}
          <small>{count(item.count,'interaction')} · {count(item.posts,'memory')}</small>
        </button>
      {/each}
    </div>
  {/if}
  {#if selected}
    <button class="selection" on:click={() => bucket=''}>{selected.label} · {count(selected.count,'interaction')} <X size={14}/></button>
  {:else if total && group !== 'post'}<p>Select a result to filter activity and response times.</p>{/if}
</section>

<style>
  .breakdown { color:var(--text-main); min-width:0; font:500 13px var(--font-ui); }
  h3 { font:650 20px var(--font-ui); margin-bottom:14px; }
  button { color:var(--text-secondary); background:var(--bg-card); font:inherit; cursor:pointer; border-radius:var(--radius-md); border:1px solid var(--border-subtle); padding:9px 12px; }
  button:disabled { opacity:.55; cursor:default; }
  button:hover:not(:disabled),button[aria-pressed=true], .selection { color:#b7e6ff; border-color:#81c9f675; background:#7dd3fc18; }
  button:focus-visible { outline:2px solid #90d5fa; outline-offset:-2px; }
  .sections,.toolbar,.modes,.zoom,.selection,.ranking button { display:flex; align-items:center; gap:6px; }
  .sections,.toolbar { flex-wrap:wrap; margin-bottom:14px; }
  .sections button { font-size:12px; }
  .toolbar { justify-content:space-between; }
  .modes,.zoom { background:var(--bg-input); border-radius:10px; padding:3px; gap:2px; }
  .modes button,.zoom button { border:0; padding:7px 10px; font-size:12px; display:grid; place-items:center; }
  p,small { color:var(--text-secondary); font-size:12px; line-height:1.5; }
  p { margin:12px 0; }
  .selection,.no-music { margin-top:12px; max-width:100%; overflow-wrap:anywhere; }
  .bars,.strip,.ranking { overflow:auto; scrollbar-color:#80afd0 var(--bg-input); overscroll-behavior-x:contain; padding:3px 2px 10px; }
  .strip { display:flex; gap:8px; }
  .strip .more { align-self:center; flex:none; }
  .bars { display:flex; background:var(--bg-input); border-radius:var(--radius-md); padding:10px; }
  .bars button { display:flex; flex:1 0 var(--column); padding:6px 0; min-width:0; flex-direction:column; justify-content:flex-end; align-items:center; gap:8px; font-size:12px; border:none; border-radius:0; background:transparent; }
  .bars:not(.horizontal) { min-height:250px; }
  .bars:not(.horizontal) button { position:relative; background-image:repeating-linear-gradient(to top, #ffffff14 0 1px, transparent 1px 36.25px); background-size:100% 146px; background-position:center bottom 32px; background-repeat:no-repeat; }
  .bars button.year-start { border-left:1px solid var(--border-medium); }
  .bars button b { position:absolute; top:0; left:8px; color:var(--text-secondary); font-size:12px; }
  .bars button:disabled { opacity:.38; }
  .bars strong { font-variant-numeric:tabular-nums; }
  .bars i { width:64%; height:calc(145px * var(--rate)); background:#82d1fc; border-radius:3px 3px 0 0; }
  .bars button:enabled i { min-height:3px; }
  .horizontal { display:grid; grid-auto-rows:max(34px,var(--height)); row-gap:4px; }
  .horizontal button { display:grid; grid-template-columns:clamp(80px,14%,108px) minmax(0,1fr) minmax(7ch,auto); grid-template-areas:'label bar count'; padding:5px 8px; }
  .horizontal span { text-align:left; white-space:nowrap; grid-area:label; }
  .horizontal strong { grid-area:count; text-align:right; }
  .horizontal i { grid-area:bar; width:calc(100% * var(--rate)); height:52%; border-radius:0 3px 3px 0; }
  .horizontal button:enabled i { min-width:3px; }
  .bars button[aria-pressed=true] i { background:#ffe28d; }
  .ranking .stack { width:30%; }
  .calendar,.cards { display:grid; gap:8px; grid-template-columns:repeat(12,minmax(0,1fr)); }
  .calendar button,.cards button,.strip button { display:grid; gap:7px; justify-items:start; text-align:left; min-width:0; overflow-wrap:anywhere; }
  .calendar button { background:rgb(89 184 245 / var(--intensity)); padding:10px 7px; font-size:12px; }
  .calendar button[aria-pressed=true] { border-color:#91ddff; }
  .week { grid-template-columns:repeat(7,minmax(0,1fr)); }
  .legend { display:flex; gap:16px; font-size:12px; }
  .legend span::before { content:''; display:inline-block; width:9px; height:9px; background:#95d9ff; margin-right:5px; border-radius:3px; }
  .legend span+span::before { background:#cbb9ff; }
  .stack { display:flex; height:6px; width:100%; background:#ffffff14; border-radius:6px; overflow:hidden; }
  .stack i { background:#95d9ff; }
  .stack i+i { background:#cbb9ff; }
  .cards { grid-template-columns:repeat(auto-fit,minmax(min(100%,200px),1fr)); }
  .cards button { padding:16px; grid-template-columns:1fr auto; align-items:center; }
  .cards small,.cards .stack { grid-column:1/-1; }
  strong { color:var(--text-main); }
  .cards strong,.calendar strong { font-size:18px; }
  .emoji { grid-template-columns:repeat(auto-fit,minmax(135px,1fr)); }
  .emoji button { grid-template-columns:auto 1fr; }
  .emoji span { font-size:28px; }
  .strip article { flex:0 0 172px; min-width:0; display:flex; flex-direction:column; gap:4px; }
  .strip .open-memory { flex:1; align-content:start; padding:9px; grid-template-columns:minmax(0,1fr); }
  .strip .filter-post { justify-items:center; font-size:12px; padding:7px; }
  .category { display:flex; flex-wrap:wrap; align-items:center; gap:8px; color:var(--text-main); }
  .symbol { display:grid; place-items:center; width:34px; height:34px; border-radius:10px; color:#b4ceff; background:#82aaff1c; }
  .symbol.mint { color:#96e6c7; background:#62deb51c; }
  .symbol.warm { color:#ffc38d; background:#ffac631c; }
  .photo { display:block; width:100%; aspect-ratio:3/4; overflow:hidden; border-radius:8px; }
  .truncate { width:100%; overflow:hidden; white-space:nowrap; text-overflow:ellipsis; }
  .ranking { max-height:310px; }
  .ranking button { gap:14px; width:100%; margin:4px 0; text-align:left; }
  .ranking strong { flex:1; min-width:0; overflow-wrap:anywhere; }
  .ranking b { color:#94d8ff; width:26px; }
  @container (max-width:900px) {
    .calendar:not(.week) { grid-template-columns:repeat(6,minmax(0,1fr)); }
    .week { grid-template-columns:repeat(auto-fit,minmax(85px,1fr)); }
    .ranking button { flex-wrap:wrap; gap:8px; }
  }
</style>
