<script lang="ts">
  export let compact = false;
  export let label: string;
  export let value: number;
  export let min: number = 0;
  export let max: number = 100;
  export let step: number = 1;
  export let unit: string = '';
  export let disabled: boolean = false;
  export let accentColor: 'yellow' | 'violet' | 'emerald' | 'cyan' = 'yellow';

  $: percent = max <= min ? 0 : Math.min(Math.max(((value - min) / (max - min)) * 100, 0), 100);
</script>

<div class="slider-group" class:disabled class:compact>
  {#if !compact}
  <div class="header">
    <span class="label">{label}</span>
    <span class="value-badge badge-{accentColor}">{value}{unit}</span>
  </div>

  {/if}
  <div class="slider-track-container">
    <div
      class="slider-fill fill-{accentColor}"
      style="width: {percent}%;"
    ></div>
    <input
      aria-label={compact ? label + ' slider' : label}
      aria-valuetext={unit ? value + unit : undefined}
      type="range"
      class="range-input input-{accentColor}"
      bind:value
      {min}
      {max}
      {step}
      {disabled}
    />
  </div>
</div>

<style>
  .slider-group {
    display: flex;
    flex-direction: column;
    gap: 8px;
    width: 100%;
  }

  .slider-group.disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }

  .header {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  .label {
    font-size: var(--type-control);
    font-weight: 500;
    color: var(--text-main);
  }

  .value-badge {
    font-size: var(--type-caption);
    font-variant-numeric: tabular-nums;
    font-weight: 600;
    padding: 2px 8px;
    border-radius: var(--radius-full);
    transition: all 0.2s cubic-bezier(0.16, 1, 0.3, 1);
  }

  .slider-track-container {
    position: relative;
    height: 8px;
    background: #1c1c24;
    border-radius: var(--radius-full);
    display: flex;
    align-items: center;
    border: 1px solid rgba(255, 255, 255, 0.05);
    transition: border-color 0.2s ease;
  }

  .slider-track-container:hover {
    border-color: rgba(255, 255, 255, 0.15);
  }

  .slider-fill {
    position: absolute;
    left: 0;
    top: 0;
    height: 100%;
    border-radius: var(--radius-full);
    pointer-events: none;
    transition: width 190ms cubic-bezier(0.2, 0.8, 0.2, 1);
  }

  .compact { padding: 8px 7px; }
  .compact .slider-track-container { height: 6px; }
  .slider-fill::after {
    content: ''; position: absolute; right: 0; top: 50%; transform: translate(50%, -50%);
    width: 13px; height: 13px; border-radius: 50%; background: var(--text-main);
    box-shadow: 0 1px 4px #0009;
  }
  .slider-track-container:has(input:active) .slider-fill { transition: none; }
  :global(html[data-focus-modality="keyboard"]) .slider-track-container:focus-within {
    outline: 2px solid var(--accent-yellow); outline-offset: 5px;
  }

  .fill-yellow {
    background: linear-gradient(90deg, #f59e0b 0%, #ffe600 100%);
    box-shadow: 0 0 8px rgba(255, 230, 0, 0.4);
  }
  .fill-violet {
    background: linear-gradient(90deg, #6366f1 0%, #a78bfa 100%);
    box-shadow: 0 0 8px rgba(139, 92, 246, 0.4);
  }
  .fill-emerald {
    background: linear-gradient(90deg, #059669 0%, #34d399 100%);
    box-shadow: 0 0 8px rgba(52, 211, 153, 0.4);
  }
  .fill-cyan {
    background: linear-gradient(90deg, #0284c7 0%, #38bdf8 100%);
    box-shadow: 0 0 8px rgba(56, 189, 248, 0.4);
  }

  .range-input {
    position: absolute;
    left: -7px;
    width: calc(100% + 14px);
    height: 22px;
    opacity: 0;
    cursor: pointer;
    margin: 0;
    z-index: 2;
  }
</style>
