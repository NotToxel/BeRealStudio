<script lang="ts">
  import { loadMore } from '$lib/loadMore';
  import ActivityIcon from './ActivityIcon.svelte';
  import { details, delay } from '$lib/morphe';
  import { summary, type Interaction } from '$lib/interactionStats';
  import MemoryMapThumbnail from './MemoryMapThumbnail.svelte';
  import ActivityCalendar from './ActivityCalendar.svelte';
  import Music from 'lucide-svelte/icons/music';
  import X from 'lucide-svelte/icons/x';

  export let individual = false;
  export let group: string;
  export let bucket: string;
  export let groups: [string,Interaction[]][];
  const sections = [
    ['month','Month'], ['year','Year'], ['hour','Hour'], ['weekday','Weekday'], ['emoji','Reaction'],
    ['place','Place'], ['post','Most active memories'], ['visibility','Visibility'],
    ['type','Post type'], ['late','Timing'], ['music','Music'],
  ];
  const weekdays = ['Mon','Tue','Wed','Thu','Fri','Sat','Sun'];
  const hours = Array.from({length:24}, (_,i) => String(i).padStart(2,'0') + ':00');
  let postLimit = 12;
  $: selectedIndex = group === 'post' && bucket ? groups.findIndex(([key]) => key === bucket) : -1;
  $: postGroups = group === 'post' ? groups.slice(0, Math.max(postLimit, selectedIndex+1)) : groups;
  $: stats = postGroups.map(([key,items]) => {
    const posts = new Set(items.map(r => r.memory.id)).size;
    const reactions = items.filter(r => 'emoji' in r.event).length;
    const memory = items[0].memory;
    const label = group === 'post' ? memory.dateFormatted + ' · ' + memory.timeFormatted : key;
    return { key, label, count:items.length, posts, reactions, comments:items.length-reactions, memory };
  });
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
        if (group !== key) { postLimit=12; group=key; bucket=''; }
      }}>{label}</button>
    {/each}
  </div>
  {#if total && ['weekday','place','music'].includes(group)}
    <div class="legend"><span>RealMojis</span><span>Comments</span></div>
  {/if}
  {#if !total}
    <p>No {group === 'emoji' ? 'RealMojis' : 'interactions'} match these filters.</p>
  {:else if group === 'month' || group === 'year'}
    <ActivityCalendar {groups} {individual} yearly={group === 'year'} bind:bucket />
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
        {#key postGroups.length}<span class="more" use:loadMore={() => postLimit = postGroups.length + 12}></span>{/key}
      {/if}
    </div>
  {:else if group === 'music' || group === 'place'}
    {#if group === 'music'}
      <p>{count(songs.length,'track')} across {tracks.toLocaleString()} active {tracks===1 ? 'memory' : 'memories'} · {byKey.get('No music')?.posts || 0} without music</p>
    {:else}
      <p>Places ranked by interactions on memories taken there</p>
    {/if}
    <div class="ranking">
      <div class="rank-head"><span>{group === 'music' ? 'Track' : 'Place'}</span><span>Memories</span><span>Interactions</span></div>
      {#each group === 'music' ? songs : stats as item, n}
        <button aria-pressed={bucket===item.key} on:click={() => choose(item.key)}
          aria-label={item.label + ', ' + count(item.posts,'memory') + ', ' + count(item.count,'interaction')}>
          {#if group === 'music'}<Music size={17}/>{:else}<b>{n+1}</b>{/if}
          <strong>{item.label}</strong>
          <span class="stack"><i style:width={100*item.reactions/max+'%'}></i><i style:width={100*item.comments/max+'%'}></i></span>
          <small>{item.posts.toLocaleString()}</small><span>{item.count.toLocaleString()}</span>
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
  .sections,.selection { display:flex; align-items:center; gap:6px; }
  .sections { flex-wrap:wrap; margin-bottom:14px; }
  .sections button { font-size:12px; }
  p,small { color:var(--text-secondary); font-size:12px; line-height:1.5; }
  p { margin:12px 0; }
  .selection,.no-music { margin-top:12px; max-width:100%; overflow-wrap:anywhere; }
  .strip,.ranking { overflow:auto; scrollbar-color:#80afd0 var(--bg-input); overscroll-behavior-x:contain; padding:3px 2px 10px; }
  .strip { display:flex; gap:8px; }
  .strip .more { flex:0 0 1px; }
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
  .ranking { max-height:330px; padding-top:0; scroll-padding-top:34px; }
  .ranking button,.rank-head {
    display:grid; grid-template-columns:28px minmax(120px,1fr) minmax(90px,1fr) 84px 96px;
    width:100%; gap:12px; align-items:center; text-align:right; font-variant-numeric:tabular-nums;
  }
  .rank-head {
    position:sticky; top:0; z-index:1; padding:8px 13px; color:var(--text-secondary);
    background:var(--bg-main); font-size:12px;
  }
  .rank-head span:first-child { grid-column:1/4; text-align:left; }
  .ranking button { margin:4px 0; }
  .ranking button span:last-child { color:var(--text-main); font-weight:600; }
  .ranking strong,.ranking b { text-align:left; }
  .ranking strong { flex:1; min-width:0; overflow-wrap:anywhere; }
  .ranking b { color:#94d8ff; width:26px; }
  @container (max-width:900px) {
    .calendar:not(.week) { grid-template-columns:repeat(6,minmax(0,1fr)); }
    .week { grid-template-columns:repeat(auto-fit,minmax(85px,1fr)); }

  }
  @container (max-width:610px) {
    .rank-head,.ranking button { grid-template-columns:22px minmax(0,1fr) 74px 82px; gap:7px; }
    .rank-head span:first-child { grid-column:1/3; }
    .ranking .stack { grid-area:2/2/3/-1; }
  }
</style>
