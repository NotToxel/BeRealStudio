<script lang="ts">
  import type { Interaction } from '$lib/interactionStats';
  import SocialAvatar from './SocialAvatar.svelte';

  export let groups: [string, Pick<Interaction, 'event' | 'user'>[]][];
  export let personal = false;
  export let individual: boolean;
  export let yearly: boolean;
  export let bucket: string;

  const months = 'Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec'.split(' ');
  function calendar(items: typeof groups) {
    const years = new Map<string, { total: number; reactions: number }>();
    const counts = new Map<string, number>();
    let peak = 0;
    for (const [key, events] of items) {
      const year = key.slice(0,4);
      const row = years.get(year) ?? { total:0, reactions:0 };
      row.total += events.length;
      for (const { event } of events) if ('emoji' in event) row.reactions++;
      years.set(year, row);
      counts.set(key, events.length);
      peak = Math.max(peak, events.length);
    }
    return { years: [...years], counts, peak };
  }
  function leaders(items: typeof groups, selected: string, reactionsOnly: boolean) {
    const counts = new Map<string,number>();
    let total = 0;
    for (const [key, events] of items) {
      if (selected && key !== selected) continue;
      for (const {user,event} of events) {
        const name = reactionsOnly ? ('emoji' in event ? event.emoji : '') : user;
        if (!name) continue;
        counts.set(name, (counts.get(name) ?? 0) + 1);
        total++;
      }
    }
    return { total, entries:[...counts].sort((a,b) => b[1]-a[1]).slice(0,4) };
  }
  $: data = calendar(groups);
  $: top = leaders(groups, bucket, individual);
</script>

<div class="overview">
  <section>
    <header>
      <strong>{yearly ? 'Yearly totals' : 'Monthly activity'}</strong>
      {#if yearly && !personal}
        <span class="legend">RealMojis</span><span class="legend comments">Comments</span>
      {:else}
        <span>Peak · {data.peak.toLocaleString()} {personal ? 'RealMojis' : data.peak === 1 ? 'interaction' : 'interactions'}</span>
      {/if}
    </header>
    <div class="scroll">
      {#if !yearly}
        <div class="matrix labels"><span></span>{#each months as month}<span>{month}</span>{/each}<span>Total</span></div>
      {/if}
      {#each data.years as [year, row]}
        {#if yearly}
          <button class="annual" aria-pressed={bucket===year} on:click={() => bucket = bucket===year ? '' : year}
            aria-label={year + ', ' + row.reactions + ' RealMojis' + (personal ? '' : ', ' + (row.total-row.reactions) + ' comments')}>
            {year}
            <span class="track"><i style:width={100*row.reactions/data.peak+'%'}></i><i style:width={100*(row.total-row.reactions)/data.peak+'%'}></i></span>
            <b>{row.total.toLocaleString()}</b>
          </button>
        {:else}
          <div class="matrix">
            <b>{year}</b>
            {#each months as month, index}
              {@const key = year + '-' + String(index+1).padStart(2,'0')}
              {@const n = data.counts.get(key) ?? 0}
              <button disabled={!n} aria-pressed={key===bucket} class:bright={n/data.peak > .76}
                style:--strength={.05 + .78 * (n/data.peak)**1.7}
                aria-label={month+' '+year+', '+n+(personal ? ' RealMojis' : ' interactions')}
                on:click={() => bucket = key===bucket ? '' : key}>{n ? n.toLocaleString() : '–'}</button>
            {/each}
            <b>{row.total.toLocaleString()}</b>
          </div>
        {/if}
      {/each}
    </div>
  </section>
  <section>
    <header><strong>{individual ? 'Most used RealMojis' : 'Most active people'}</strong>{individual ? 'Uses' : 'Interactions'}</header>
    {#each top.entries as [name,n]}
      <div class="entry">
        {#if individual}
          <span class="emoji">{name}</span>{Math.round(100*n/top.total)}%
          <span class="track"><i style:width={100*n/top.entries[0][1]+'%'}></i></span>
        {:else}
          <SocialAvatar user={name} size={25}/><span class="handle" title={'@'+name}>@{name}</span>
        {/if}
        <b>{n.toLocaleString()}</b>
      </div>
    {:else}
      <p>No RealMojis in this selection.</p>
    {/each}
  </section>
</div>

<style>
  .overview { display:grid; grid-template-columns:minmax(0,1fr) minmax(280px,25%); gap:14px; font-size:12px; }
  section { min-width:0; background:var(--bg-input); border:1px solid var(--border-subtle); border-radius:var(--radius-lg); padding:18px; }
  header,.entry,.annual { display:flex; align-items:center; gap:12px; }
  header { flex-wrap:wrap; margin-bottom:14px; color:var(--text-secondary); }
  strong { margin-right:auto; font-size:14px; color:var(--text-main); }
  .scroll { overflow:auto; max-height:320px; scroll-padding-top:27px; }
  .matrix { display:grid; grid-template-columns:42px repeat(12,minmax(40px,1fr)) 54px; min-width:641px; align-items:center; gap:5px; margin-top:5px; text-align:center; }
  .labels { position:sticky; top:0; z-index:1; margin:0; padding-bottom:4px; background:var(--bg-input); }
  .labels,p,.entry { color:var(--text-secondary); }
  b,.handle { color:var(--text-main); }
  b:first-child { text-align:left; }
  b:last-child { text-align:right; margin-left:auto; }
  button { font:600 12px var(--font-ui); color:#fff; border-radius:6px; padding:10px 0; cursor:pointer; }
  .matrix button { background:rgb(121 203 255 / var(--strength)); }
  .bright { color:#060d14; }
  button:disabled { cursor:default; color:var(--text-secondary); background:#ffffff08; }
  button:enabled:hover,button:focus-visible,button[aria-pressed=true] { outline:2px solid #95d9ff; outline-offset:-2px; }
  button[aria-pressed=true] { box-shadow:inset 0 0 0 3px #112733; }
  .annual { width:100%; padding:12px 8px; }
  .annual b { min-width:54px; }
  .track { flex:1; display:flex; height:6px; overflow:hidden; border-radius:6px; background:#ffffff10; }
  .annual .track { height:16px; }
  .legend::before { content:''; display:inline-block; width:9px; height:9px; margin-right:5px; border-radius:3px; }
  i,.legend::before { background:#95d9ff; }
  i+i,.comments::before { background:#cbb9ff; }
  .entry { min-height:35px; }
  .handle { overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
  .emoji { font-size:18px; }
  @container (max-width:1050px) { .overview { grid-template-columns:minmax(0,1fr); } }
</style>
