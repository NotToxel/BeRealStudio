<script lang="ts">
  import { onMount } from 'svelte';
  import type { Map as StudioMap, LngLat } from 'maplibre-gl';
  import { selectedMemoryIds } from '$lib/memoriesStore';
  import { zoneContains, type LocatedMemory, type ZonePoint } from '$lib/memoriesMap';
  import Undo from 'lucide-svelte/icons/undo-2';

  export let map: StudioMap;
  export let items: LocatedMemory[];
  export let enclosedClusters: (stroke: ZonePoint[]) => Promise<LocatedMemory[]>;
  export let drawing: boolean;
  export let count: number | null;

  let stroke: ZonePoint[] = [];
  let pointer: number | null = null;
  let outline: LngLat[] = [];
  let projected: ZonePoint[] = [];
  let added = new Set<string>();
  let snapshot: Set<string> | null = null;
  let hint = '';

  function clearOutline() {
    outline = [];
    projected = [];
    added.clear();
    snapshot = null;
    count = null;
  }

  // After an independent edit the individual checks are authoritative.
  $: if (snapshot && snapshot !== $selectedMemoryIds) clearOutline();
  $: if (!drawing) {
    pointer = null;
    stroke = [];
    hint = '';
  }
  $: path = (drawing ? stroke : projected).map(p => `${p.x},${p.y}`).join(' ');

  function projectOutline() {
    if (!outline.length) return;
    const shift = 360 * Math.round((map.getCenter().lng - outline[0].lng) / 360);
    projected = outline.map(p => map.project([p.lng + shift, p.lat]));
  }

  onMount(() => {
    map.on('move', projectOutline);
    return () => { map.off('move', projectOutline); };
  });

  function sample(event: PointerEvent) {
    if (event.pointerId !== pointer) return;
    const rect = map.getContainer().getBoundingClientRect();
    const x = event.clientX - rect.left, y = event.clientY - rect.top;
    const last = stroke[stroke.length - 1];
    if (!last || Math.hypot(last.x - x, last.y - y) >= 3) {
      stroke.push({ x, y });
      stroke = stroke;
    }
  }

  function start(event: PointerEvent) {
    if (event.button !== 0 || pointer !== null) return;
    map.stop();
    pointer = event.pointerId;
    (event.currentTarget as Element).setPointerCapture(pointer);
    stroke = [];
    hint = '';
    sample(event);
  }

  function withoutZone() {
    const ids = new Set($selectedMemoryIds);
    for (const id of added) ids.delete(id);
    return ids;
  }

  async function finish(event: PointerEvent) {
    if (event.pointerId !== pointer) return;
    sample(event);
    pointer = null;
    const xs = stroke.map(p => p.x), ys = stroke.map(p => p.y);
    const left = Math.min(...xs), right = Math.max(...xs);
    const top = Math.min(...ys), bottom = Math.max(...ys);
    if (stroke.length < 3 || right - left < 5 || bottom - top < 5) {
      stroke = [];
      hint = 'Drag around an area to select photos';
      return;
    }

    const completed = stroke;
    const selection = $selectedMemoryIds;
    const locations = items;
    const center = map.unproject([(left + right) / 2, (top + bottom) / 2]).lng;
    const hits = new Set<string>();
    // Inspect original locations, including points hidden by clustering or pin layout.
    for (const { longitude, latitude, memory } of items) {
      const lng = longitude + 360 * Math.round((center - longitude) / 360);
      const p = map.project([lng, latitude]);
      if (p.x >= left && p.x <= right && p.y >= top && p.y <= bottom && zoneContains(stroke, p)) {
        hits.add(memory.id);
      }
    }
    try {
      const members = await enclosedClusters(completed);
      if (stroke !== completed || selection !== $selectedMemoryIds || locations !== items || !drawing) return;
      for (const { memory } of members) hits.add(memory.id);
    } catch {
      if (stroke === completed) {
        stroke = [];
        hint = 'Could not load cluster photos. Draw again';
      }
      return;
    }
    const next = withoutZone();
    if (!hits.size) {
      stroke = [];
      hint = 'No photos here. Draw another zone';
      return;
    }
    added = new Set([...hits].filter(id => !next.has(id)));
    for (const id of hits) next.add(id);
    outline = stroke.map(p => map.unproject([p.x, p.y]));
    projectOutline();
    count = hits.size;
    snapshot = next;
    selectedMemoryIds.set(next);
    drawing = false;
  }

  function undo() {
    const next = withoutZone();
    clearOutline();
    selectedMemoryIds.set(next);
  }
</script>

{#if drawing || path}
  <svg class="zone" class:drawing aria-hidden="true"
    on:pointerdown={start} on:pointermove={sample} on:pointerup={finish}
    on:pointercancel={() => drawing = false} on:contextmenu|preventDefault>
    {#if path}
      <polygon points={path} fill="rgba(56,189,248,.18)" fill-rule="evenodd" />
      <polyline points={path} stroke="#091727" stroke-width="6" />
      <polyline points={path} stroke="var(--status-info)" stroke-width="3" />
      {#if drawing}
        <line x1={stroke[0].x} y1={stroke[0].y} x2={stroke[stroke.length-1].x} y2={stroke[stroke.length-1].y}
          stroke="var(--status-info)" stroke-width="2" stroke-dasharray="5 5" />
      {:else}
        <polygon points={path} stroke="var(--status-info)" stroke-width="3" />
      {/if}
    {/if}
  </svg>
  <div class="zone-info" role="status">
    {#if drawing}
      {hint || 'Drag around photos · Esc to cancel'}
    {:else}
      {count} in zone
      <button type="button" on:click={undo} title="Undo zone selection"><Undo size={14} /> Undo</button>
    {/if}
  </div>
{/if}

<style>
  .zone { position:absolute; inset:0; width:100%; height:100%; z-index:1; pointer-events:none; fill:none; stroke-linejoin:round; stroke-linecap:round; }
  .zone.drawing { pointer-events:auto; touch-action:none; cursor:crosshair; z-index:4; }
  .zone-info { position:absolute; z-index:3; top:116px; left:var(--map-tool-left, 66px); display:flex; align-items:center; gap:10px; padding:8px 12px; color:var(--text-main); font-size:var(--type-support); font-weight:600; background:var(--bg-card); border:1px solid var(--border-medium); border-radius:var(--radius-md); pointer-events:none; }
  .zone-info button { display:flex; align-items:center; gap:5px; color:var(--status-info); cursor:pointer; pointer-events:auto; }
  .zone-info button:focus-visible { outline:2px solid var(--status-info); }
  @container (width < 670px) { .zone-info { top:155px; } }
</style>
