<script lang="ts">
  export let label: string;
  export let done: number;
  export let total: number;
  export let stage: string;
  export let unit = 'left';
  export let fresh: { uncachedDone: number; uncachedTotal: number; freshBatches: number } | undefined = undefined;
  let previous = '';
  let count = 0;
  let start = 0;
  let samples = 0;
  let initial = 0;

  function estimate(key: string, value: number, max: number, batches?: number) {
    const now = performance.now();
    if (previous !== key || value < count || !value) {
      previous = key;
      start = now;
      initial = value;
      samples = 0;
    } else if (value > count) {
      samples++;
    }
    count = value;
    if (value >= max) return '';
    const elapsed = (now - start) / 1000;
    if ((batches ?? samples) < 3 || value <= initial || elapsed <= 0) {
      return ' · Calculating time remaining…';
    }
    const freshRate = (value - initial) / elapsed;
    const seconds = Math.ceil((max - value) / freshRate);
    const minutes = Math.floor(seconds / 60);
    const rest = seconds % 60;
    return ' · ~' + [minutes && minutes + 'm', rest && rest + 's'].filter(Boolean).join(' ');
  }
  $: eta = estimate(stage, fresh?.uncachedDone ?? done, fresh?.uncachedTotal ?? total, fresh?.freshBatches);
  $: percent = total ? Math.min(100, done * 100 / total) : 0;
</script>

<div class="track" role="progressbar" aria-label={label} aria-valuenow={Math.round(percent)}>
  <div style:transform={'scaleX(' + percent / 100 + ')'}></div>
</div>
<small>{Math.floor(percent)}% · {Math.max(0, total - done).toLocaleString()} {unit}{eta}</small>

<style>
  .track { height: 6px; margin: 8px 0 4px; border-radius: 6px; overflow: hidden; background: var(--border-medium); }
  .track div { height: 100%; background: var(--status-info); transform-origin: left; }
  @media (prefers-reduced-motion: no-preference) { .track div { transition: transform 240ms linear; } }
  small { color: var(--text-secondary); font-size: 12px; font-variant-numeric: tabular-nums; }
</style>
