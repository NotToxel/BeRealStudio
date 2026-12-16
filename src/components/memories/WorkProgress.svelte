<script lang="ts">
  export let label: string;
  export let done: number;
  export let total: number;
  export let stage: string;
  export let unit = 'left';
  let previous = '';
  let count = 0;
  let time = 0;
  let rate = 0;
  function estimate(key: string, value: number, max: number) {
    const now = performance.now();
    if (previous !== key || value < count) {
      previous = key;
      count = value;
      time = now;
      rate = 0;
    } else if (value > count && now - time >= 300) {
      const sample = (value - count) * 1000 / (now - time);
      rate = rate ? rate * 0.75 + sample * 0.25 : sample;
      time = now;
      count = value;
    }
    if (!rate || value >= max) return '';
    const seconds = Math.ceil((max - value) / rate);
    return seconds < 60 ? ' · ~' + seconds + 's' : ' · ~' + Math.ceil(seconds / 60) + ' min';
  }
  $: eta = estimate(stage, done, total);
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
