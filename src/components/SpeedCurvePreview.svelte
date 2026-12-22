<script lang="ts">
  import type { SpeedMode } from '$lib/types';
  import { photoChanges } from '$lib/recapPacing';
  import { onDestroy } from 'svelte';

  export let mode: SpeedMode;
  export let animated: boolean = false;
  export let count: number = 15;
  export let startPadding: number = 0;
  export let endPadding: number = 0;
  export let trackDuration: number | undefined = undefined;
  export let photoDurations: number[] | undefined = undefined;
  export let bpm: number | null | undefined = undefined;
  export let paceName: string | undefined = undefined;
  export let waveform: number[] | undefined = undefined;
  export let videoDuration: number | undefined = undefined;

  let plotWidth = 600;
  const sampleLevels = [2, 4, 7, 5, 10, 14, 9, 6, 8, 5, 3, 5, 8, 12, 10, 7, 9, 14, 11, 8, 5, 7, 4, 6, 3, 2];
  const sampleWave = sampleLevels.map((h, i) => `M${i + 0.5},${30 - h * 2}v${h * 4}`).join('');

  // Bin by time so long tracks stay legible. The audio remains visible even
  // without photos or while a new photo timing plan is being calculated.
  function beatTimeline(bins: number[], track: number, total: number, width: number) {
    if (!track || !total || !bins.length) return undefined;
    const columns = Math.max(1, Math.floor(width / 4));
    const levels = Array.from({ length: columns }, (_, i) => {
      const scale = bins.length * total / (columns * track);
      const from = Math.floor(i * scale);
      const to = Math.ceil((i + 1) * scale);
      return Math.max(0, ...bins.slice(from, to));
    });
    const peak = Math.max(...levels, 0.001);
    const wave = levels.map((level, i) => {
      const height = Math.max(0.8, 26 * level / peak);
      return `M${i + 0.5},${30 - height}v${height * 2}`;
    }).join('');

    return { wave, total, columns };
  }

  function cutMarkers(groups: { position: number; count: number }[], columns: number) {
    return groups.map(({ position, count }) => {
      const height = Math.min(11, 5 + 2 * Math.log2(count));
      return `M${position * columns},70v-${height}`;
    }).join('');
  }

  function timestamp(seconds: number) {
    const whole = Math.round(seconds);
    return Math.floor(whole / 60) + ':' + String(whole % 60).padStart(2, '0');
  }

  $: waveformMax = Math.max(...(waveform ?? []), 0.001);
  $: changes = photoChanges(photoDurations ?? [], plotWidth, startPadding, endPadding, bpm);
  $: timeline = mode === 'Beat'
    ? beatTimeline(waveform ?? [], trackDuration ?? 0, changes?.total ?? videoDuration ?? trackDuration ?? 0, animated ? plotWidth : 104)
    : undefined;

  // ─── Curve math (mirrors timing.rs exactly) ──────────────────────────────────

  function computeWeights(m: SpeedMode, n: number): number[] {
    if (n <= 1) return [1];
    const weights: number[] = [];
    for (let i = 0; i < n; i++) {
      const t = i / (n - 1);
      let w: number;
      switch (m) {
        case 'Ramp': {
          const x = -1 + 2 * t;
          w = 1 + 2 * x * x;
          break;
        }
        case 'Even':
          w = 1;
          break;
        case 'Accelerate':
          w = 1 + 2.5 * (1 - t) * (1 - t);
          break;
        case 'Decelerate':
          w = 1 + 2.5 * t * t;
          break;
        case 'Wave':
          w = 1 + Math.abs(Math.sin(Math.PI * 3 * t));
          break;
        case 'Beat':
        default:
          w = 1;
      }
      weights.push(w);
    }
    return weights;
  }

  // Group only the displayed bars. The marker still uses every export boundary.
  function columns(values: number[]) {
    if (values.length <= 100) return values;
    return Array.from({ length: 100 }, (_, i) => {
      const from = Math.floor(i * values.length / 100);
      const to = Math.floor((i + 1) * values.length / 100);
      return values.slice(from, to).reduce((sum, v) => sum + v, 0) / (to - from);
    });
  }

  const W = 104;
  const H = 32;

  function buildSparkline(m: SpeedMode): { path: string; fillPath: string } {
    const n = 60;
    const weights = computeWeights(m, n);
    const maxW = Math.max(...weights);
    const minW = Math.min(...weights);
    const range = maxW - minW || 1;

    const pts = weights.map((w, i) => {
      const x = (i / (n - 1)) * W;
      const y = H - 2 - ((w - minW) / range) * (H - 6);
      return [x, y];
    });

    const lineParts = pts.map(([x, y], i) => `${i === 0 ? 'M' : 'L'}${x.toFixed(1)},${y.toFixed(1)}`);
    const path = lineParts.join(' ');
    const fillPath = `${path} L${W},${H} L0,${H} Z`;

    return { path, fillPath };
  }

  // ─── Timeline Simulation with Padding ────────────────────────────────────────

  let animProgress = 0;
  let animFrame: number;
  let animStart: number | null = null;

  // ─── Proportional Visual Scaling for Hold Periods ─────────────────────────────
  const PHOTO_BASE_DUR = 7.0;
  $: totalSimDuration = Math.max(0.1, startPadding + PHOTO_BASE_DUR + endPadding);
  $: animDurationMs = Math.max(3000, Math.min(8000, totalSimDuration * 650));

  // Visual width percentages for the timeline blocks
  $: startPct = startPadding > 0 ? (startPadding / totalSimDuration) * 100 : 0;
  $: endPct = endPadding > 0 ? (endPadding / totalSimDuration) * 100 : 0;
  $: photoPct = Math.max(10, 100 - startPct - endPct);

  // Normalized time ratios
  $: startRatio = startPadding / totalSimDuration;
  $: endRatio = endPadding / totalSimDuration;
  $: photoRatio = PHOTO_BASE_DUR / totalSimDuration;

  function startAnimation() {
    if (!animated || typeof window === 'undefined') return;
    function tick(now: number) {
      if (animStart === null) animStart = now;
      const elapsed = (now - animStart) % animDurationMs;
      animProgress = elapsed / animDurationMs;
      animFrame = requestAnimationFrame(tick);
    }
    animFrame = requestAnimationFrame(tick);
  }

  function stopAnimation() {
    if (animFrame) cancelAnimationFrame(animFrame);
  }


  onDestroy(() => stopAnimation());

  $: if (animated) {
    stopAnimation();
    animStart = null;
    startAnimation();
  }

  $: weights = computeWeights(mode, count);
  $: bars = columns(weights);
  $: maxW = Math.max(...bars, 0.001);

  // Precise, smooth dot positioning matching proportional track layout
  $: dotX = (() => {
    if (mode === 'Beat') return animProgress;
    if (animProgress < startRatio && startRatio > 0) {
      // In Start Padding Hold
      const t = animProgress / startRatio;
      return t * (startPct / 100);
    } else if (animProgress > 1 - endRatio && endRatio > 0) {
      // In End Padding Hold
      const t = (animProgress - (1 - endRatio)) / endRatio;
      return (1 - endPct / 100) + t * (endPct / 100);
    } else {
      // In Photo Sequence
      const normProgress = startRatio > 0
        ? (animProgress - startRatio) / photoRatio
        : (animProgress / (1 - endRatio || 1));
      
      const total = weights.reduce((a, b) => a + b, 0);
      let cum = 0;
      let photoT = 0;
      for (let i = 0; i < weights.length; i++) {
        const next = cum + weights[i];
        if (normProgress <= next / total) {
          const t = (normProgress - cum / total) / (weights[i] / total);
          photoT = (i + t) / weights.length;
          break;
        }
        cum += weights[i];
      }

      const leftBound = startPct / 100;
      const rightBound = 1 - (endPct / 100);
      return leftBound + photoT * (rightBound - leftBound);
    }
  })();

  $: sparkline = buildSparkline(mode);

  const accentColors: Record<SpeedMode, string> = {
    Ramp: '#38bdf8',
    Even: '#a3e635',
    Accelerate: '#fb923c',
    Decelerate: '#c084fc',
    Wave: '#f472b6',
    Beat: '#fbbf24',
  };
  $: accent = accentColors[mode] ?? '#38bdf8';
</script>

{#if animated}
  <div class="timeline-wrap">
    {#if mode === 'Beat'}
      <div class="hold-labels">
        <span class="pad-badge pad-start" class:off={!startPadding}>
          Start hold · {startPadding ? startPadding.toFixed(1) + ' s' : 'Off'}
        </span>
        <span class="mode-badge" style:color={accent}>{paceName ?? 'Beat Sync'}</span>
        <span class="pad-badge pad-end" class:off={!endPadding}>
          End hold · {endPadding ? endPadding.toFixed(1) + ' s' : 'Off'}
        </span>
      </div>
    {:else}
      <div class="timeline-head">
        <span class="timeline-label">Timeline pacing and holds</span>
        <div class="timeline-badges">
          {#if startPadding > 0}
            <span class="pad-badge pad-start tabular-nums">Start Hold: {startPadding.toFixed(1)}s</span>
          {/if}
          <span class="mode-badge tabular-nums" style="color: {accent};">{mode} Curve</span>
          {#if endPadding > 0}
            <span class="pad-badge pad-end tabular-nums">End Hold: {endPadding.toFixed(1)}s</span>
          {/if}
        </div>
      </div>
    {/if}

    {#if mode === 'Beat'}
      {#if timeline}
        <div class="beat-track" bind:clientWidth={plotWidth}>
          <svg viewBox="0 0 {timeline.columns} 72" preserveAspectRatio="none" role="img"
            aria-label="Soundtrack waveform and planned photo changes">
            <path d={timeline.wave} stroke="#38bdf8" stroke-width="0.64" stroke-linecap="round" opacity="0.88" />
            {#if changes}
              <path class="photo-changes" d={cutMarkers(changes.groups, timeline.columns)} stroke={accent} stroke-width="1.5" vector-effect="non-scaling-stroke" />
            {/if}
          </svg>
          {#if startPadding > 0}
            <div class="hold-range opening" style:width={100 * (changes?.heldStart ?? startPadding) / timeline.total + '%'}></div>
          {/if}
          {#if endPadding > 0}
            <div class="hold-range closing" style:width={100 * (changes?.heldEnd ?? endPadding) / timeline.total + '%'}></div>
          {/if}
          <div class="playhead" style:left={animProgress * 100 + '%'}></div>
        </div>
        <div class="beat-key">
          <span>0:00</span>
          {#if changes}
            <span class="interval" title="Closely spaced changes share a taller marker. The average excludes opening and closing holds.">
              Photo changes{changes.cadence ? ' · ' + changes.cadence : ''}
            </span>
          {/if}
          <span>{timestamp(timeline.total)}</span>
        </div>
      {/if}
    {:else}
    <div class="timeline-track">
      <!-- Background Audio Waveform Layer -->
      {#if waveform && waveform.length > 0}
        <div class="audio-waveform-layer" title="Soundtrack average level">
          {#each waveform as peak}
            <div
              class="waveform-bar"
              style="height: {Math.max(peak * 30 / waveformMax, 2)}px;"
            ></div>
          {/each}
        </div>
      {/if}

      <!-- Start Padding Hold Block -->
      {#if startPadding > 0}
        <div
          class="padding-block start-pad-block"
          style="width: {startPct.toFixed(1)}%; min-width: {startPct > 15 ? '64px' : '44px'};"
          title="Start Hold: {startPadding.toFixed(1)}s holding first frame"
        >
          <div class="pad-block-content">
            <span class="pad-block-tag">START</span>
            <span class="pad-block-val tabular-nums">{startPadding.toFixed(1)}s</span>
          </div>
        </div>
      {/if}

      <!-- Main Photo Sequence Bars -->
      <div class="photo-sequence-track" style="width: {photoPct.toFixed(1)}%; flex: 1;">
        {#each bars as w}
          {@const barH = 6 + (w / maxW) * 16}
          <div
            class="slot-bar"
            style="
              height: {barH}px;
              background: {accent};
              opacity: {0.35 + (w / maxW) * 0.65};
            "
          ></div>
        {/each}
      </div>

      <!-- End Padding Hold Block -->
      {#if endPadding > 0}
        <div
          class="padding-block end-pad-block"
          style="width: {endPct.toFixed(1)}%; min-width: {endPct > 15 ? '64px' : '44px'};"
          title="End Hold: {endPadding.toFixed(1)}s holding final frame"
        >
          <div class="pad-block-content">
            <span class="pad-block-tag">END</span>
            <span class="pad-block-val tabular-nums">{endPadding.toFixed(1)}s</span>
          </div>
        </div>
      {/if}

      <!-- Glowing Animated Dot -->
      <div
        class="timeline-dot"
        style="
          left: calc({dotX * 100}% - 5px);
          background: {accent};
          box-shadow: 0 0 12px {accent}, 0 0 4px #ffffff;
        "
      ></div>
    </div>
    {/if}
  </div>
{:else if mode === 'Beat'}
  <svg class="sparkline" width={W} height={H} viewBox="0 0 {timeline?.columns ?? sampleLevels.length} 60"
    preserveAspectRatio="none" aria-hidden="true">
    <path d={timeline?.wave ?? sampleWave} stroke={accent} stroke-width="0.58" stroke-linecap="round" />
  </svg>
{:else}
  <svg
    class="sparkline"
    width={W}
    height={H}
    viewBox="0 0 {W} {H}"
    xmlns="http://www.w3.org/2000/svg"
    aria-label="{mode} speed curve"
  >
    <defs>
      <linearGradient id="grad-{mode}" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0%" stop-color={accent} stop-opacity="0.35" />
        <stop offset="100%" stop-color={accent} stop-opacity="0.02" />
      </linearGradient>
    </defs>
    <path d={sparkline.fillPath} fill="url(#grad-{mode})" />
    <path
      d={sparkline.path}
      fill="none"
      stroke={accent}
      stroke-width="1.5"
      stroke-linejoin="round"
      stroke-linecap="round"
    />
  </svg>
{/if}

<style>
  .sparkline {
    display: block;
    flex-shrink: 0;
  }

  .timeline-wrap {
    display: flex;
    flex-direction: column;
    gap: 8px;
    width: 100%;
  }

  .timeline-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
  }

  .timeline-label {
    font-size: 11px;
    color: var(--text-muted);
    letter-spacing: 0.01em;
  }

  .timeline-badges {
    flex-wrap: wrap;
    display: flex;
    align-items: center;
    gap: 5px;
  }

  .pad-badge {
    font-size: var(--type-caption);
    padding: 1px 5px;
    border-radius: 3px;
    background: rgba(255, 255, 255, 0.07);
    color: var(--text-secondary);
  }

  .pad-badge.pad-start {
    background: rgba(56, 189, 248, 0.12);
    border: 1px solid rgba(56, 189, 248, 0.25);
    color: #7dd3fc;
  }

  .pad-badge.pad-end {
    background: rgba(244, 114, 182, 0.12);
    border: 1px solid rgba(244, 114, 182, 0.25);
    color: #f472b6;
  }

  .mode-badge {
    font-size: var(--type-caption);
    font-weight: 600;
  }

  .hold-labels {
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    align-items: center;
    gap: 6px;
    font-variant-numeric: tabular-nums;
  }
  .hold-labels .pad-start { justify-self: start; }
  .hold-labels .pad-end { justify-self: end; }
  .hold-labels .off {
    color: var(--text-secondary);
    border-color: var(--border-subtle);
    background: transparent;
  }
  .hold-range {
    position: absolute;
    inset-block: 0;
    min-width: 2px;
    max-width: 100%;
    box-sizing: border-box;
    pointer-events: none;
  }
  .opening {
    left: 0;
    background: rgba(56, 189, 248, 0.22);
    border-right: 2px solid #7dd3fc;
  }
  .closing {
    right: 0;
    background: rgba(244, 114, 182, 0.22);
    border-left: 2px solid #f472b6;
  }

  .beat-track { position: relative; overflow: hidden; border-radius: var(--radius-sm); border: 1px solid var(--border-subtle); background: var(--bg-input); }
  .beat-track svg { display: block; width: 100%; height: 72px; }
  .playhead { position: absolute; inset-block: 0; width: 2px; background: white; box-shadow: 0 0 6px #fff; }
  @media (prefers-reduced-motion: reduce) { .playhead { display: none; } }
  .beat-key { display: flex; align-items: center; justify-content: space-between; gap: 8px; font-size: var(--type-caption); color: var(--text-secondary); font-variant-numeric: tabular-nums; }
  .interval { display: inline-flex; align-items: center; gap: 6px; }
  .interval::before { content: ''; width: 2px; height: 8px; background: #fbbf24; border-radius: 1px; }
  .timeline-track {
    position: relative;
    display: flex;
    align-items: flex-end;
    gap: 3px;
    height: 32px;
    padding: 0 4px;
    background: #07070a;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    overflow: hidden;
  }

  .audio-waveform-layer {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 4px;
    opacity: 0.65;
    pointer-events: none;
    z-index: 0;
  }

  .waveform-bar {
    flex: 1;
    min-width: 0;
    background: linear-gradient(180deg, #a855f7 0%, #38bdf8 100%);
    border-radius: 1px;
    transition: height 0.2s ease;
  }

  .padding-block {
    height: 24px;
    border-radius: 3px;
    display: flex;
    align-items: center;
    justify-content: center;
    margin-bottom: 3px;
    position: relative;
    overflow: hidden;
    transition: width 0.3s cubic-bezier(0.16, 1, 0.3, 1);
    box-sizing: border-box;
    padding: 0 4px;
    flex-shrink: 0;
  }

  .start-pad-block {
    background: rgba(56, 189, 248, 0.12);
    border: 1px dashed rgba(56, 189, 248, 0.45);
  }

  .end-pad-block {
    background: rgba(244, 114, 182, 0.12);
    border: 1px dashed rgba(244, 114, 182, 0.45);
  }

  .pad-block-content {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 4px;
    white-space: nowrap;
  }

  .pad-block-tag {
    font-size: 8px;
    font-variant-numeric: tabular-nums;
    font-weight: 700;
    letter-spacing: 0.04em;
  }

  .start-pad-block .pad-block-tag {
    color: #38bdf8;
  }

  .end-pad-block .pad-block-tag {
    color: #f472b6;
  }

  .pad-block-val {
    font-size: 9px;
    font-weight: 600;
    color: #ffffff;
  }

  .photo-sequence-track {
    display: flex;
    align-items: flex-end;
    gap: min(0.25%, 2px);
    height: 100%;
    min-width: 60px;
    transition: width 0.3s cubic-bezier(0.16, 1, 0.3, 1);
  }

  .slot-bar {
    flex: 1;
    border-radius: 2px 2px 0 0;
    transition: background 0.08s, height 0.25s cubic-bezier(0.16, 1, 0.3, 1);
    min-width: 0;
  }

  .timeline-dot {
    position: absolute;
    bottom: 2px;
    width: 10px;
    height: 10px;
    border-radius: 50%;
    transform: translateX(0);
    transition: left 0.016s linear;
    z-index: 10;
  }
</style>
