<script lang="ts">
  export let value = 0;
  $: phase = !value ? 'Waiting for analysis' : value < 20 ? 'Reading soundtrack' : value < 99 ? 'Finding beats and bar starts' : 'Finishing beat map';
</script>

<div class="analysis">
  <div class="label"><span>{phase}</span><strong>{value}%</strong></div>
  <div role="progressbar" aria-label="Beat Sync analysis" aria-valuemin="0" aria-valuemax="100" aria-valuenow={value}>
    <div class="fill" style:width={value + '%'}></div>
  </div>
</div>

<style>
  .analysis { width: 100%; padding: 0 10px; display: grid; gap: 8px; }
  .label { display: flex; align-items: center; justify-content: space-between; gap: 6px; color: var(--text-secondary); font-size: var(--text-xs); }
  strong { font-variant-numeric: tabular-nums; color: var(--text-main); }
  [role="progressbar"] { height: 6px; background: var(--border-medium); border-radius: 6px; overflow: hidden; }
  .fill { background: var(--accent-recap); height: 100%; border-radius: inherit; }
  @media (prefers-reduced-motion: no-preference) { .fill { transition: width 180ms ease; } }
</style>
