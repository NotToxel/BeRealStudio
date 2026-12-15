<script lang="ts">
  import { globalPerspective } from '$lib/memoriesStore';

  export let variant: 'floating-modal' | 'floating-window' | 'toolbar' | 'inline' = 'floating-modal';

  export let perspective: 'primary' | 'secondary' | undefined = undefined;
  export let onChange: ((value: 'primary' | 'secondary') => void) | undefined = undefined;

  $: selected = perspective ?? $globalPerspective;

  function setPerspective(value: 'primary' | 'secondary') {
    if (onChange) onChange(value);
    else globalPerspective.set(value);
  }
</script>

<div class="perspective-floating-pill variant-{variant}" role="group" aria-label="Toggle camera perspective">
  <!-- Primary / Standard Mode Button -->
  <button
    type="button"
    class="perspective-btn"
    class:is-active={selected === 'primary'}
    on:click={() => setPerspective('primary')}
    title="Standard View (Main / Back Camera)"
    aria-label={variant === 'inline' ? 'Combined' : 'Standard View (Main Camera Large)'}
    aria-pressed={selected === 'primary'}
  >
    <div class="pictogram-box standard-box">
      <div class="pictogram-canvas"></div>
      <div class="pictogram-pip pip-top-left"></div>
    </div>
    {#if variant === 'inline'}<span>Combined</span>{/if}
  </button>

  <div class="pill-divider"></div>

  <!-- Secondary / Reversed Mode Button -->
  <button
    type="button"
    class="perspective-btn"
    class:is-active={selected === 'secondary'}
    on:click={() => setPerspective('secondary')}
    title="Reversed View (Selfie / Front Camera)"
    aria-label={variant === 'inline' ? 'Reversed' : 'Reversed View (Selfie Camera Large)'}
    aria-pressed={selected === 'secondary'}
  >
    <div class="pictogram-box reversed-box">
      <div class="pictogram-canvas canvas-filled"></div>
      <div class="pictogram-pip pip-top-left pip-hollow"></div>
    </div>
    {#if variant === 'inline'}<span>Reversed</span>{/if}
  </button>
</div>

<style>
  .perspective-floating-pill {
    display: inline-flex;
    align-items: center;
    background: rgba(14, 14, 22, 0.94);
    backdrop-filter: blur(20px);
    border: 1px solid rgba(255, 255, 255, 0.2);
    border-radius: 14px;
    padding: 3px 4px;
    gap: 3px;
    box-shadow: 0 12px 36px rgba(0, 0, 0, 0.85), 0 0 0 1px rgba(255, 255, 255, 0.08);
    z-index: 100;
    user-select: none;
    pointer-events: auto;
    transition: transform var(--transition-fast), border-color var(--transition-fast);
  }

  .perspective-floating-pill.variant-floating-modal {
    position: absolute;
    bottom: 20px;
    left: 20px;
  }

  .perspective-floating-pill.variant-floating-window {
    position: fixed;
    bottom: 24px;
    left: 28px;
  }

  .perspective-floating-pill.variant-toolbar {
    padding: 1px;
    border-radius: 9px;
    box-shadow: none;
    backdrop-filter: none;
    transform: none;
    gap: 1px;
    z-index: auto;
  }
  .variant-toolbar .perspective-btn { width: 30px; height: 30px; border-radius: 7px; }
  .variant-toolbar .pictogram-box { transform: scale(.8); }

  .variant-inline {
    flex-wrap: wrap;
    align-self: flex-start;
    max-width: 100%;
    z-index: auto;
    box-shadow: none;
    backdrop-filter: none;
  }

  .perspective-floating-pill.variant-inline:hover { transform: none; }

  .variant-inline .perspective-btn {
    width: auto;
    gap: 7px;
    padding-inline: 9px;
    color: var(--text-main);
    font-size: var(--text-xs);
  }

  .variant-inline .perspective-btn.is-active {
    background: rgb(139 92 246 / 20%);
    box-shadow: inset 0 0 0 1px rgb(192 132 252 / 55%);
  }

  .perspective-floating-pill:hover {
    border-color: rgba(255, 255, 255, 0.3);
    transform: translateY(-2px);
  }

  .perspective-btn {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    width: 38px;
    height: 38px;
    padding: 0;
    background: transparent;
    border: none;
    border-radius: 10px;
    cursor: pointer;
    transition: background 0.15s ease, transform 0.15s ease;
  }

  .perspective-btn:hover {
    background: rgba(255, 255, 255, 0.08);
  }

  .perspective-btn.is-active {
    background: rgba(255, 255, 255, 0.18);
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.35);
  }

  .perspective-btn.is-active .pictogram-box {
    filter: drop-shadow(0 0 4px rgba(255, 255, 255, 0.5));
  }

  .pill-divider {
    width: 1px;
    height: 20px;
    background: rgba(255, 255, 255, 0.12);
  }

  /* Pictogram Box Styling matching official BeReal interface */
  .pictogram-box {
    position: relative;
    width: 20px;
    height: 26px;
    border: 1.75px solid #ffffff;
    border-radius: 4.5px;
    background: transparent;
    box-sizing: border-box;
    display: flex;
  }

  .pictogram-canvas {
    width: 100%;
    height: 100%;
    border-radius: 2.5px;
  }

  .canvas-filled {
    background: rgba(255, 255, 255, 0.35);
  }

  .pictogram-pip {
    position: absolute;
    width: 7px;
    height: 9px;
    background: #ffffff;
    border-radius: 2px;
  }

  .pip-top-left {
    top: 2px;
    left: 2px;
  }

  .pip-hollow {
    background: #000000;
    border: 1px solid #ffffff;
  }
</style>
