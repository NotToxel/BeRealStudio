<script lang="ts">
  import { onDestroy, tick } from 'svelte';
  import Search from 'lucide-svelte/icons/search';
  import Download from 'lucide-svelte/icons/download';
  import FilterSelect from '$components/FilterSelect.svelte';
  import { pickFolder } from '$lib/tauri';
  import { saveRealmoji } from '$lib/saveRealmoji';
  import { currentView } from '$lib/stores';
  import { activeFeedMemory } from '$lib/memoriesStore';
  import { details, type Reaction } from '$lib/morphe';

  type Item = { reaction: Reaction; path?:string|null; key:object };
  export let entries: Item[];
  export let selected: Map<object,Item>;
  export let selecting: boolean;
  export let busy: boolean;
  export let blocked: boolean;
  export let demo: boolean;
  let find = false, query = '', hasDate = '', result = '';
  let exportedSelection: Map<object,Item> | undefined;
  $: if (selected !== exportedSelection) result = '';
  let search: HTMLInputElement;
  let task: AbortController | undefined;
  let done = 0, total = 0;
  onDestroy(()=>task?.abort());
  $: available = entries.filter(item=>item.path || item.reaction.url);
  $: term = query.trim().toLowerCase();
  $: matches = available.filter(({reaction:r,path}) =>
    (!hasDate || (hasDate==='dated')===!!r.postedAt) &&
    (!term || [r.emoji,r.username,r.postedAt,path?.split(/[\\/]/).pop()].join(' ').toLowerCase().includes(term)));
  function add(items: Item[]) {
    selecting = true;
    const next = new Map(selected);
    for (const item of items) next.set(item.key,item);
    selected = next;
    result = '';
  }
  async function showFind() {
    find = !find;
    if (find) { await tick(); search?.focus(); }
  }
  function clear() {
    selected = new Map();
    selecting = false;
    result = '';
  }
  function keys(e:KeyboardEvent) {
    if ($currentView!=='memories' || blocked || busy || $details || $activeFeedMemory || e.defaultPrevented ||
        document.querySelector('dialog[open], [aria-modal=true], [role=listbox]') ||
        (e.target as Element)?.closest?.('input,textarea,[contenteditable=true]')) return;
    if ((e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey) {
      if (e.key.toLowerCase()==='a') { e.preventDefault(); add(find ? matches : available); }
      if (e.key.toLowerCase()==='f') { e.preventDefault(); if (find) search.focus(); else void showFind(); }
    } else if (e.key==='Escape' && (selecting || find)) { if (find) find=false; else clear(); }
  }
  async function exportSelected() {
    if (busy || !selected.size) return;
    const items=[...selected.values()];
    const controller = task = new AbortController();
    total=items.length; done=0; busy=true; result='';
    const remaining=new Map(selected);
    let failed=0;
    try {
      const folder=await pickFolder('Export selected RealMojis');
      if (!folder || controller.signal.aborted) return;
      for (const item of items) {
        if (controller.signal.aborted) break;
        try {
          const output = await saveRealmoji(item.reaction, controller.signal, item.path, {folder,index:done+1});
          if (output) remaining.delete(item.key);
        } catch {
          if (controller.signal.aborted) break;
          failed++;
        }
        done++;
      }
      exportedSelection=remaining;
      selected=remaining;
      result=(controller.signal.aborted?'Stopped. ':'') + (total-remaining.size).toLocaleString()+' exported' +
        (failed ? ' · '+failed+' failed. Check for existing files or unavailable images.' : '');
    } catch { exportedSelection=selected; result='Could not open the destination folder.'; }
    finally { busy=false; task=undefined; }
  }
</script>

<svelte:window on:keydown={keys}/>
<div class="selection-tools">
  <div class="bar">
    <button class="btn btn-secondary btn-sm mode" aria-pressed={selecting} disabled={busy} on:click={()=>selecting ? clear() : selecting=true}>{selecting?'Done':'Select'}</button>
    <button class="btn btn-secondary btn-sm" aria-expanded={find} disabled={busy} on:click={showFind}><Search size={14}/>Find and select</button>
    <button class="btn btn-secondary btn-sm" disabled={busy || !available.length} on:click={()=>add(available)}>Select all</button>
    <button class="btn btn-secondary btn-sm" disabled={busy || !selected.size} on:click={clear}>Clear</button>
    <small class="status" role="status" title={result}>
      {#if busy}{done.toLocaleString()} / {total.toLocaleString()}
      {:else if result}{result}
      {:else}{selected.size.toLocaleString()} selected{/if}
    </small>
    {#if !demo}
      <button class="btn btn-accent-sky btn-sm export" disabled={!busy && !selected.size}
        title="Save dated RealMojis as JPEG with EXIF and undated photos in their original format. Existing files are never overwritten."
        on:click={() => busy ? task?.abort() : exportSelected()}>
        {#if busy}Stop export{:else}<Download size={14}/>Export selected…{/if}
      </button>
    {/if}
  </div>
  {#if find}
    <div class="bar">
      <input on:keydown={e=>{if(e.key==='Escape'){e.preventDefault();find=false;}}} type="search" bind:this={search} bind:value={query} disabled={busy} placeholder="Emoji, date or filename" aria-label="Find RealMojis" />
      <div class="pick"><FilterSelect label="Date availability" bind:value={hasDate} disabled={busy}
        options={[{value:'',label:'Any date'},{value:'dated',label:'With dates'},{value:'undated',label:'Without dates'}]}/></div>
      <button class="btn btn-secondary btn-sm" disabled={busy || !matches.length} on:click={()=>add(matches)}>Select {matches.length.toLocaleString()} matches</button>
    </div>
  {/if}

</div>
<style>
  .selection-tools { position:sticky; top:0; z-index:3; background:var(--bg-main); padding:10px 0; margin-bottom:10px; display:grid; gap:8px; }
  .bar { display:flex; flex-wrap:wrap; align-items:center; gap:8px; }
  .bar .mode { width:68px; }
  .mode[aria-pressed=true] { color:var(--status-info); border-color:currentColor; }
  .bar .export { width:155px; }
  .status { flex:1; min-width:98px; overflow:hidden; white-space:nowrap; text-overflow:ellipsis; font-variant-numeric:tabular-nums; }
  @container (max-width:700px) {
    .bar:first-child { display:grid; grid-template-columns:repeat(4,auto); }
    .status { grid-column:span 2; }
    .bar .export { grid-column:span 2; justify-self:end; }
  }
  small { color:var(--text-secondary);font-size:12px; }
  input { min-width:0;flex:1; min-height:36px; border:1px solid var(--border-medium);border-radius:var(--radius-sm);background:var(--bg-input);padding:8px 12px;font-size:13px; }
  input:focus { border-color:var(--status-info); }
  .pick { width:160px; }
</style>
