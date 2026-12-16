<script lang="ts">
  import { DEFAULT_IMAGE_QUALITY } from '$lib/exportDefaults';
  import type { PhotoExportPreferences } from '$lib/memoriesStore';

  export let format: PhotoExportPreferences['format'] = 'Jpeg';
  export let quality = DEFAULT_IMAGE_QUALITY;
  export let jpegOnly = false;
  export let showJpegQuality = false;

  const formats = [
    { value: 'Jpeg', label: 'JPEG', description: 'Compressed image with EXIF metadata' },
    { value: 'WebP', label: 'WebP', description: 'Modern compressed image' },
    { value: 'Png', label: 'PNG', description: 'Lossless image' },
  ] as const;

  function setQuality(value: number) {
    quality = Math.min(100, Math.max(50, value));
  }

  function commitQuality(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    if (Number.isFinite(input.valueAsNumber)) setQuality(Math.round(input.valueAsNumber));
    input.value = String(quality);
  }
</script>

<div class="image-format-picker">
  <div class="format-pills-row" role="group" aria-label="Image format">
    {#each formats as option}
      <button
        type="button"
        class="format-pill-btn"
        aria-pressed={(jpegOnly ? 'Jpeg' : format) === option.value}
        disabled={jpegOnly && option.value !== 'Jpeg'}
        title={option.description}
        on:click={() => format = option.value}
      >{option.label}</button>
    {/each}
  </div>

  {#if jpegOnly || showJpegQuality || format === 'Jpeg'}
    <div class="quality-number-row">
      <span class="quality-label">JPEG quality</span>
      <div class="number-stepper">
        <button type="button" class="stepper-btn" aria-label="Decrease JPEG quality" disabled={quality <= 50} on:click={() => setQuality(quality - 5)}>−</button>
        <input type="number" class="quality-number-input" aria-label="JPEG quality" min="50" max="100" step="1" value={quality} on:change={commitQuality} />
        <button type="button" class="stepper-btn" aria-label="Increase JPEG quality" disabled={quality >= 100} on:click={() => setQuality(quality + 5)}>+</button>
        <span class="unit-text" aria-hidden="true">%</span>
      </div>
    </div>
  {/if}
</div>

<style>
  .image-format-picker { display: grid; gap: 8px; }
  .format-pill-btn:focus-visible, .stepper-btn:focus-visible, .quality-number-input:focus-visible {
    outline: 2px solid var(--border-focus);
    outline-offset: 2px;
  }

  .format-pills-row {
    display: flex;
    gap: 8px;
  }

  .format-pill-btn {
    flex: 1;
    padding: 7px 12px;
    background: #161622;
    border: 1.5px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    color: var(--text-secondary);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 5px;
    font-size: 12px;
    font-weight: 700;
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .format-pill-btn:hover:not(:disabled) {
    background: #1f1f2e;
    color: #ffffff;
  }

  .format-pill-btn[aria-pressed='true'] {
    background: rgba(56, 189, 248, 0.15);
    border-color: #38bdf8;
    color: #38bdf8;
  }

  .format-pill-btn:disabled {
    opacity: 0.28;
    cursor: not-allowed;
    background: rgba(14, 14, 20, 0.4);
    border: 1.5px dashed rgba(255, 255, 255, 0.08);
    color: var(--text-muted);
    text-decoration: line-through;
  }

  .quality-number-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    background: #14141e;
    padding: 8px 12px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border-subtle);
  }

  .quality-label {
    font-size: 12px;
    font-weight: 600;
    color: #ffffff;
  }

  .number-stepper {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .stepper-btn {
    width: 26px;
    height: 26px;
    border-radius: 6px;
    background: rgba(255, 255, 255, 0.08);
    border: 1px solid var(--border-subtle);
    color: #ffffff;
    font-weight: 700;
    font-size: 14px;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .stepper-btn:hover:not(:disabled) {
    background: rgba(56, 189, 248, 0.2);
    border-color: #38bdf8;
    color: #38bdf8;
  }

  .stepper-btn:disabled {
    opacity: 0.3;
    cursor: not-allowed;
  }

  .quality-number-input {
    width: 48px;
    height: 26px;
    background: #09090e;
    border: 1px solid var(--border-medium);
    border-radius: 6px;
    color: #38bdf8;
    font-weight: 700;
    font-size: 13px;
    text-align: center;
    outline: none;
    appearance: textfield;
    -moz-appearance: textfield;
  }

  .quality-number-input::-webkit-outer-spin-button,
  .quality-number-input::-webkit-inner-spin-button {
    -webkit-appearance: none;
    margin: 0;
  }

  .unit-text {
    font-size: 12px;
    font-weight: 700;
    color: var(--text-muted);
  }

</style>
