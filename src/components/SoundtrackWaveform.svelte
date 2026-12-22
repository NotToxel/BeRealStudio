<script lang="ts">
  import BeatProgress from "./BeatProgress.svelte";
  import LoaderCircle from 'lucide-svelte/icons/loader-circle';
  import Skeleton from './Skeleton.svelte';
  import { formatRecapDuration } from '$lib/recapPacing';
  import type { AudioAnalysis, AudioWaveformBin } from '$lib/types';

  export let analysis: AudioAnalysis | undefined = undefined;
  export let progress: number | undefined = undefined;
  export let loading = false;

  function band(bins: AudioWaveformBin[], top: (bin: AudioWaveformBin) => number, bottom: (bin: AudioWaveformBin) => number) {
    if (!bins.length) return '';
    const upper = bins.map((bin, i) => `${i + 0.5},${top(bin)}`).join(' ');
    const lower = bins.map((bin, i) => `${bins.length - i - 0.5},${bottom(bins[bins.length - 1 - i])}`).join(' ');
    const first = bins[0];
    const last = bins[bins.length - 1];
    return `0,${top(first)} ${upper} ${bins.length},${top(last)} ${bins.length},${bottom(last)} ${lower} 0,${bottom(first)}`;
  }

  $: peaks = band(analysis?.waveform ?? [], (bin) => -bin.max, (bin) => -bin.min);
  $: rms = band(analysis?.waveform ?? [],
    (bin) => -Math.min(bin.rms, Math.max(0, bin.max)),
    (bin) => Math.min(bin.rms, Math.max(0, -bin.min)));
</script>

<figure class="soundtrack-waveform">
  <figcaption class="waveform-caption">
    <strong>Soundtrack waveform</strong>
    {#if analysis}
      <span title={analysis.beats?.length ? `Estimated from ${analysis.beats.length} beats across the main musical section` : undefined}>
        {analysis.bpm ? `≈ ${analysis.bpm} BPM` : progress !== undefined ? 'Tempo unavailable' : formatRecapDuration(analysis.duration)}
      </span>
    {:else if loading}
      <Skeleton width="56px" />
    {/if}
  </figcaption>
  {#if analysis}
    <svg class="waveform-plot" viewBox="0 -1 {Math.max(1, analysis.waveform.length)} 2" preserveAspectRatio="none"
      role="img" aria-label="Audio waveform across the entire track. The dark band shows peaks and the bright band shows average level.">
      <line x1="0" y1="0" x2={Math.max(1, analysis.waveform.length)} y2="0" />
      <polygon class="peaks" points={peaks} />
      <polygon class="rms" points={rms} />
    </svg>
  {:else}
    <div class="waveform-plot waveform-state">
      {#if loading && progress !== undefined}
        <BeatProgress value={progress} />
      {:else if loading}
        <div class="waveform-skeleton" aria-hidden="true">
          {#each [18, 27, 16, 35, 22, 38, 28, 19, 32, 21, 26, 14] as height}
            <Skeleton height={`${height}px`} />
          {/each}
        </div>
        <span class="status-message" role="status">
          <LoaderCircle size={15} class="motion-safe:animate-spin" aria-hidden="true" />
          Analyzing soundtrack…
        </span>
      {:else}
        <slot name="error" />
      {/if}
    </div>
  {/if}
  <div class="time-axis">
    {#if analysis}
      <span>0 s</span>
      <span>{formatRecapDuration(analysis.duration / 2)}</span>
      <span>{formatRecapDuration(analysis.duration)}</span>
    {:else if loading}
      <Skeleton width="20px" />
      <Skeleton width="30px" />
      <span class="end-tick"><Skeleton width="36px" /></span>
    {/if}
  </div>
</figure>

<style>
  .soundtrack-waveform {
    margin: 0;
    display: grid;
    gap: 5px;
    min-width: 0;
    color: var(--text-secondary);
  }

  .waveform-caption, .time-axis {
    display: flex;
    justify-content: space-between;
    gap: 6px 12px;
    align-items: baseline;
    flex-wrap: wrap;
  }

  .waveform-caption strong { color: var(--text-main); font-weight: 600; }
  .time-axis { display: grid; grid-template-columns: 1fr auto 1fr; font-size: var(--text-xs); }
  .time-axis span:last-child { text-align: right; }
  .time-axis .end-tick { justify-self: end; }
  .waveform-caption, .time-axis { align-items: center; }
  .time-axis { min-block-size: 1.5em; line-height: 1.5; }

  .waveform-plot {
    display: block;
    width: 100%;
    height: 76px;
    box-sizing: border-box;
    padding: 5px 6px;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    background: var(--bg-input);
    color: var(--accent-recap);
  }

  .waveform-state {
    position: relative;
    display: grid;
    place-items: center;
    color: var(--text-secondary);
  }

  .waveform-skeleton {
    position: absolute;
    inset: 0 8px;
    display: grid;
    grid-template-columns: repeat(12, minmax(0, 1fr));
    align-items: center;
    gap: 4px;
    opacity: 0.55;
  }

  .status-message {
    position: relative;
    display: flex;
    align-items: center;
    gap: 7px;
    padding: 5px 9px;
    color: var(--text-main);
    background: var(--bg-input);
    border-radius: var(--radius-sm);
  }

  line {
    stroke: currentColor;
    stroke-opacity: 0.26;
    vector-effect: non-scaling-stroke;
  }

  .peaks { fill: currentColor; fill-opacity: 0.38; }
  .rms { fill: currentColor; }
</style>
