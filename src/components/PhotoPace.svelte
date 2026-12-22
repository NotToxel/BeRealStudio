<script lang="ts">
  import Skeleton from './Skeleton.svelte';
  import { formatRecapDuration, type getRecapPacing } from '$lib/recapPacing';
  import AlertTriangle from 'lucide-svelte/icons/triangle-alert';
  import CheckCircle from 'lucide-svelte/icons/circle-check';

  export let pacing: ReturnType<typeof getRecapPacing> | undefined;
  export let count: number;
  export let loading: boolean;
  export let longestTrack: number;


  const warnings = {
    frames: ['Skipped photos', 'Some photos will be skipped at this frame rate.'],
    fast: ['Fast pace', 'Photos may go by too quickly.'],
    slow: ['Slow pace', 'Photos may stay on screen too long.'],
  } as const;
  $: photos = pacing?.recommendedPhotoCount;
  $: length = pacing?.recommendedVideoLength;
  $: warning = pacing?.warning;
  $: status = !pacing ? loading ? 'Calculating…' : 'Unavailable'
    : warning ? warnings[warning][0] : 'On pace';
  $: average = pacing && pacing.secondsPerPhoto < 0.01 ? '<0.01' : pacing?.secondsPerPhoto.toFixed(2);
</script>

{#snippet metric(value: string, width: string)}
  <dd>{#if loading && !pacing}<Skeleton {width} />{:else}{value}{/if}</dd>
{/snippet}

<section class="pace-summary" aria-label="Photo pace" aria-busy={loading && !pacing}>
  <dl class="pace-stats">
    <div><dt>Photos</dt>{@render metric(count.toLocaleString(), '3em')}</div>
    <div><dt>Video length</dt>{@render metric(pacing ? formatRecapDuration(pacing.videoSeconds) : '—', '4em')}</div>
    <div title="Average time per photo, excluding opening and closing holds">
      <dt>Photo pace</dt>{@render metric(pacing ? average + ' s/photo' : '—', '5em')}
    </div>
  </dl>
  <div class="status" class:warn={!!warning} class:muted={!pacing} title={warning ? warnings[warning][1] : undefined}>
    {#if warning}<AlertTriangle size={15}/>{:else if pacing}<CheckCircle size={15}/>{/if}
    {status}
  </div>
  <div class="guide" aria-live="polite">
    <span>{#if photos}
      Use <strong>{photos.min.toLocaleString()}{#if photos.min !== photos.max}–{photos.max.toLocaleString()}{/if}</strong> {photos.max === 1 ? 'photo' : 'photos'}
    {:else if pacing}Shorten holds{:else}Aim for 0.5–2 s/photo{/if}</span>
    <span>{#if length}
      or {length.min > longestTrack ? 'add music for' : 'set length to'}
      <strong>{formatRecapDuration(length.min)}{#if formatRecapDuration(length.min) !== formatRecapDuration(length.max)}–{formatRecapDuration(length.max)}{/if}</strong>
    {:else if pacing}Stay under 2 hours{:else}Select photos to see suggestions{/if}</span>
  </div>
</section>

<style>
  .pace-summary { display:grid; grid-template-columns:1fr auto; align-items:center; gap:8px 14px; container-type:inline-size; padding:10px 14px; background:var(--bg-input); border:1px solid var(--border-subtle); border-radius:var(--radius-lg); }
  dl { flex:1; min-width:0; display:grid; grid-template-columns:0.85fr 1fr 1.2fr; gap:10px; margin:0; }
  dt,dd { white-space:nowrap; font-variant-numeric:tabular-nums; line-height:1.5; }
  dt { color:var(--text-secondary); font-size:var(--text-xs); }
  dd { margin:0; font-size:var(--text-sm); font-weight:650; min-height:1lh; display:flex; align-items:center; }
  .status { display:flex; gap:5px; align-items:center; font-size:var(--text-xs); font-weight:600; color:var(--status-success); }
  .status.warn { color:var(--status-warning); }
  .status.muted { color:var(--text-muted); }
  .guide { grid-column:1/-1; display:flex; gap:4px; border-top:1px solid var(--border-subtle); padding-top:7px; font-size:var(--text-xs); line-height:1.5; color:var(--text-secondary); }
  .guide strong { color:var(--text-primary); font-variant-numeric:tabular-nums; }
  @container (max-width: 400px) {
    .guide { flex-direction:column; gap:0; }
    .pace-stats { grid-column:1/-1; }
    .status { grid-column:1/-1; }
  }
</style>
