<script lang="ts">
  import Slider from './Slider.svelte';
  import Minus from 'lucide-svelte/icons/minus';
  import Plus from 'lucide-svelte/icons/plus';

  export let showSlider = false;
  export let label: string;
  export let value: number;
  export let min: number = 0;
  export let max: number = 100;
  export let step: number = 1;
  export let unit: string = '';
  export let presets: { label: string; value: number }[] = [];
  export let accentColor: 'yellow' | 'violet' | 'emerald' | 'cyan' = 'yellow';

  export let help = '';
  export let normalize: (input: number) => number = (input) =>
    Number.isFinite(input) ? Math.min(Math.max(+input.toFixed(2), min), max) : min;

  $: isCustom = presets.length > 0 && !presets.some((preset) => preset.value === value);

  function increment() {
    value = Math.min(+(value + step).toFixed(2), max);
  }

  function decrement() {
    value = Math.max(+(value - step).toFixed(2), min);
  }

</script>

<div class="stepper-component accent-{accentColor}">
  <span class="label" aria-hidden="true">{label}</span>

  <div class="controls-row">
    {#if presets.length > 0}
      <div class="presets-group">
        {#each presets as p}
          <button
            type="button"
            class="preset-pill"
            class:active={value === p.value}
            aria-pressed={value === p.value}
            on:click={() => (value = p.value)}
          >
            {p.label}
          </button>
        {/each}
      </div>
    {/if}

    <div class="stepper-box" class:custom={isCustom}>
      <button
        type="button"
        class="btn-step"
        on:click={decrement}
        aria-label="Decrease {label}"
        disabled={value <= min}
      >
        <Minus size={11} />
      </button>

      <div class="input-wrap">
        <input
          type="number"
          aria-label={label}
          class="num-input tabular-nums"
          value={value}
          on:change={(event) => {
            value = normalize(event.currentTarget.valueAsNumber);
            event.currentTarget.value = String(value);
          }}
          {min}
          {max}
          {step}
        />
        {#if unit}
          <span class="unit-badge tabular-nums">{unit}</span>
        {/if}
      </div>

      <button
        type="button"
        class="btn-step"
        on:click={increment}
        aria-label="Increase {label}"
        disabled={value >= max}
      >
        <Plus size={11} />
      </button>
    </div>
  </div>
  {#if showSlider}
    <Slider compact {label} bind:value {min} {max} {step} {unit} {accentColor} disabled={max <= min} />
  {/if}
  {#if help}<p class="stepper-help">{help}</p>{/if}
</div>

<style>
  .stepper-component {
    display: flex;
    flex-direction: column;
    gap: 6px;
    width: 100%;
    min-width: 0;
    box-sizing: border-box;
  }

  .label {
    font-size: var(--type-control);
    font-weight: 500;
    color: var(--text-secondary);
  }

  .controls-row {
    display: flex;
    gap: 8px;
    align-items: center;
    flex-wrap: wrap;
    width: 100%;
    box-sizing: border-box;
  }

  /* Segmented Presets Control */
  .presets-group {
    display: flex;
    background: linear-gradient(180deg, #101015 0%, #0a0a0e 100%);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-md);
    padding: 2px;
    gap: 1px;
    min-height: 36px;
    align-items: center;
    flex-wrap: wrap;
    max-width: 100%;
    min-width: 0;
    box-shadow: inset 0 1px 2px rgba(0, 0, 0, 0.4);
    box-sizing: border-box;
  }

  .preset-pill {
    min-width: 36px;
    padding: 4px 7px;
    font-size: var(--type-caption);
    font-weight: 600;
    color: var(--text-muted);
    background: transparent;
    border: 1px solid transparent;
    border-radius: calc(var(--radius-sm) - 1px);
    cursor: pointer;
    transition: color 120ms ease, background 120ms ease, border-color 120ms ease;
    white-space: nowrap;
    min-height: 30px;
    display: flex;
    align-items: center;
    justify-content: center;
    box-sizing: border-box;
  }

  .preset-pill:hover {
    color: var(--text-main);
    background: rgba(255, 255, 255, 0.05);
  }

  .accent-yellow .preset-pill.active {
    background: rgba(255, 230, 0, 0.16);
    color: #ffe600;
    border-color: rgba(255, 230, 0, 0.35);
    box-shadow: 0 0 8px rgba(255, 230, 0, 0.15);
  }

  .accent-violet .preset-pill.active {
    background: rgba(139, 92, 246, 0.2);
    color: #c084fc;
    border-color: rgba(139, 92, 246, 0.4);
    box-shadow: 0 0 8px rgba(139, 92, 246, 0.18);
  }

  .accent-cyan .preset-pill.active {
    background: rgba(56, 189, 248, 0.2);
    color: #38bdf8;
    border-color: rgba(56, 189, 248, 0.4);
    box-shadow: 0 0 8px rgba(56, 189, 248, 0.18);
  }

  .accent-emerald .preset-pill.active {
    background: rgba(16, 185, 129, 0.2);
    color: #34d399;
    border-color: rgba(16, 185, 129, 0.4);
    box-shadow: 0 0 8px rgba(16, 185, 129, 0.18);
  }

  /* Custom Value Stepper Box */
  .stepper-box {
    display: flex;
    align-items: center;
    background: linear-gradient(180deg, #121218 0%, #0c0c10 100%);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-md);
    padding: 2px;
    height: 36px;
    flex-shrink: 0;
    width: max-content;
    max-width: 100%;
    box-sizing: border-box;
    transition: border-color 120ms ease, box-shadow 120ms ease;
    box-shadow: inset 0 1px 2px rgba(0, 0, 0, 0.3);
  }

  .stepper-box:hover {
    border-color: var(--border-medium);
  }

  .accent-yellow :is(.stepper-box:focus-within, .stepper-box.custom) {
    border-color: rgba(255, 230, 0, 0.5);
    box-shadow: 0 0 10px rgba(255, 230, 0, 0.2);
  }

  .accent-violet :is(.stepper-box:focus-within, .stepper-box.custom) {
    border-color: rgba(139, 92, 246, 0.55);
    box-shadow: 0 0 10px rgba(139, 92, 246, 0.22);
  }

  .accent-cyan :is(.stepper-box:focus-within, .stepper-box.custom) {
    border-color: rgba(56, 189, 248, 0.55);
    box-shadow: 0 0 10px rgba(56, 189, 248, 0.22);
  }

  .accent-emerald :is(.stepper-box:focus-within, .stepper-box.custom) {
    border-color: rgba(16, 185, 129, 0.55);
    box-shadow: 0 0 10px rgba(16, 185, 129, 0.22);
  }

  .btn-step {
    width: 27px;
    height: 28px;
    padding: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    background: transparent;
    border: 1px solid transparent;
    color: var(--text-muted);
    cursor: pointer;
    border-radius: calc(var(--radius-sm) - 1px);
    transition: all 100ms ease;
    flex-shrink: 0;
    box-sizing: border-box;
  }

  .btn-step:hover:not(:disabled) {
    background: #1e1e28;
    color: var(--text-main);
    border-color: rgba(255, 255, 255, 0.08);
  }

  .btn-step:active:not(:disabled) {
    transform: scale(0.92);
  }

  .btn-step:disabled {
    opacity: 0.25;
    cursor: not-allowed;
  }

  .input-wrap {
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 0 1px;
    gap: 2px;
    flex: 1;
  }

  .num-input {
    width: 5ch;
    box-sizing: content-box;
    background: transparent;
    border: none;
    color: var(--text-main);
    text-align: right;
    font-size: var(--type-control);
    font-weight: 700;
    outline: none;
    appearance: textfield;
    -moz-appearance: textfield;
    padding: 0;
  }

  .num-input::-webkit-inner-spin-button,
  .num-input::-webkit-outer-spin-button {
    -webkit-appearance: none;
    margin: 0;
  }

  .stepper-help {
    color: var(--text-secondary);
    font-size: var(--text-xs);
    line-height: 1.4;
  }

  .unit-badge {
    font-size: var(--type-caption);
    font-weight: 700;
    color: var(--text-muted);
    background: rgba(255, 255, 255, 0.06);
    padding: 1px 3px;
    border-radius: 3px;
    white-space: nowrap;
  }
</style>
