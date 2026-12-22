<script lang="ts">
  import ActivityCalendar from './ActivityCalendar.svelte';
  import { groupBy } from '$lib/interactionStats';
  import type { Reaction } from '$lib/morphe';
  import { loadMore } from '$lib/loadMore';
  import SocialAvatar from './SocialAvatar.svelte';
  import type { ExplorerData } from '$lib/types';

  export let reactions: { reaction: Reaction; path?: string | null }[];
  export let comments: NonNullable<ExplorerData['ownComments']>;
  export let open: (index: number) => void;
  const sections = ['Month','Year','Hour','Weekday','Reaction'];
  const days = ['Sun','Mon','Tue','Wed','Thu','Fri','Sat'];
  const hours = Array.from({length:24}, (_,i) => String(i).padStart(2,'0') + ':00');
  let section = 'Month', bucket = '', limit = 60;
  const stamp = new Intl.DateTimeFormat(undefined,{timeZone:'UTC',dateStyle:'medium',timeStyle:'short'});
  type Row = { user:string; index:number; event:Reaction | {text:string; postedAt:string; username:string} };
  function key({event}:Row, mode:string) {
    const time = new Date(event.postedAt);
    switch (mode) {
      case 'Year': return event.postedAt.slice(0,4);
      case 'Hour': return hours[time.getUTCHours()];
      case 'Weekday': return days[time.getUTCDay()];
      case 'Reaction': return 'emoji' in event ? event.emoji || 'Unknown emoji' : '';
      default: return event.postedAt.slice(0,7);
    }
  }
  $: dated = reactions.flatMap(({reaction},index) => reaction.postedAt ? [{event:reaction,index,user:reaction.username}] : []);
  $: notes = comments.flatMap(c => c.postedAt ? [{event:{text:c.text,postedAt:c.postedAt,username:'You'},index:-1,user:'You'}] : []);
  $: rows = (section === 'Reaction' ? dated : [...dated,...notes]).sort((a,b)=>b.event.postedAt.localeCompare(a.event.postedAt));
  $: groups = groupBy<Row>(rows, r => key(r,section));
  $: counts = new Map(groups.map(([k,list]) => [k,list.length]));
  $: keys = section==='Hour' ? hours : section==='Weekday' ? [...days.slice(1),days[0]] : [...counts.keys()].sort((a,b)=>counts.get(b)!-counts.get(a)!);
  $: peak = Math.max(1,...counts.values());
  $: if (bucket && !counts.has(bucket)) bucket='';
  $: visible = bucket ? rows.filter(r=>key(r,section)===bucket) : rows;
  $: if (visible) limit=60;
</script>

<div class="stats">
  <div>RealMojis with dates<strong>{dated.length.toLocaleString()}</strong></div>
  <div>Undated photos<strong>{(reactions.length-dated.length).toLocaleString()}</strong></div>
  <div>Comments<strong>{comments.length.toLocaleString()}</strong></div>
</div>
<h3>Activity by</h3>
<div class="sections">
  {#each sections as name}
    <button class="btn btn-sm btn-secondary" aria-pressed={section===name} on:click={()=>{section=name;bucket=''}}>{name}</button>
  {/each}
</div>
<p>Only dated interactions appear here. Times are in UTC.</p>
{#if groups.length}
  {#if section==='Month' || section==='Year'}
    <ActivityCalendar personal={!notes.length} individual {groups} yearly={section==='Year'} bind:bucket />
  {:else}
    <div class="cells" class:hour={section==='Hour'} class:week={section==='Weekday'}>
      {#each keys as label}
        {@const n=counts.get(label) || 0}
        <button disabled={!n} aria-pressed={bucket===label} style:--level={n/peak}
          style:--intensity={.05 + .38 * n / peak}
          on:click={()=>bucket=bucket===label?'':label}><span>{label}</span><strong>{n.toLocaleString()}</strong></button>
      {/each}
    </div>
  {/if}
  <div class="sections">
    <h3>Timeline · {visible.length.toLocaleString()}</h3>
    {#if bucket}<button class="btn btn-secondary btn-sm" on:click={()=>bucket=''}>Clear {bucket} ×</button>{/if}
  </div>
  {#each visible.slice(0,limit) as row}
    {#if 'emoji' in row.event}
      <button class="item" on:click={()=>open(row.index)}>
        <SocialAvatar user={row.user} reaction={row.event} localImage={reactions[row.index].path} size={42}/>
        {row.event.emoji || 'RealMoji'} <time datetime={row.event.postedAt}>{stamp.format(Date.parse(row.event.postedAt))}</time>
      </button>
    {:else}
      <div class="item">{row.event.text}<time datetime={row.event.postedAt}>{stamp.format(Date.parse(row.event.postedAt))}</time></div>
    {/if}
  {/each}
  {#if visible.length>limit}{#key limit}<div use:loadMore={()=>limit+=60}></div>{/key}{/if}
{:else}<p>No dated activity in this selection.</p>{/if}
<style>
  .stats,.sections,.item { display:flex; align-items:center; gap:10px; flex-wrap:wrap; }
  .stats { margin-top:18px; gap:16px clamp(24px, 4vw, 48px); color:var(--text-secondary); font-size:13px; }
  strong { display:block; color:var(--text-main); font-size:18px; margin-top:4px; }
  .stats strong { margin-top:6px; font-size:22px; line-height:1.25; font-variant-numeric:tabular-nums; }
  h3 { margin:20px 0 12px; font-size:16px; }
  p,time { color:var(--text-secondary); font-size:13px; margin:12px 0; }
  .cells { display:grid; grid-template-columns:repeat(auto-fit,minmax(90px,1fr)); gap:8px; }
  .cells.hour { grid-template-columns:repeat(12,minmax(0,1fr)); }
  .cells.week { grid-template-columns:repeat(7,minmax(0,1fr)); }
  .cells button,.item { padding:12px; border-radius:var(--radius-md); border:1px solid var(--border-medium); background:var(--bg-card); }
  .cells button { background:rgba(56,189,248,calc(.03 + .26 * var(--level))); }
  .cells.hour button,.cells.week button {
    display:grid; gap:7px; justify-items:start; text-align:left; padding:10px 7px; font-size:12px;
    border-color:var(--border-subtle); background:rgb(89 184 245 / var(--intensity));
  }
  .cells.hour button strong,.cells.week button strong { margin-top:0; }
  button[aria-pressed=true],button:hover:enabled { color:#a9e1ff; border-color:var(--status-info); }
  .cells.hour button[aria-pressed=true],.cells.hour button:hover:enabled,
  .cells.week button[aria-pressed=true],.cells.week button:hover:enabled { color:#b7e6ff; border-color:#81c9f675; background:#7dd3fc18; }
  button:disabled { opacity:.5; }
  .cells.hour button:disabled,.cells.week button:disabled { opacity:.55; }
  @container (max-width:900px) {
    .cells.hour { grid-template-columns:repeat(6,minmax(0,1fr)); }
    .cells.week { grid-template-columns:repeat(auto-fit,minmax(85px,1fr)); }
  }
  .item { width:100%; text-align:left; margin-top:6px; overflow-wrap:anywhere; gap:18px; }
  time { margin:0 0 0 auto; }
</style>
