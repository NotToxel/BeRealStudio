<script lang="ts">
  import { onDestroy } from 'svelte';
  import { isTauri, renderRecapOverlays } from '$lib/tauri';
  import type { RecapperConfig } from '$lib/types';

  export let config: RecapperConfig;
  export let sampleTimestamp: string | undefined;
  export let location: string;
  export let usedFallbackFont = false;

  let overlay: { image: string; caption: string; timestamp: string | undefined } | undefined;
  let errorMessage = '';
  let timer: ReturnType<typeof setTimeout>;
  let revision = 0;
  let lastKey: string | undefined;
  const native = isTauri();

  function renderPreview(config: RecapperConfig, sampleTimestamp: string | undefined, location: string) {
    const dateEnabled = config.dateEnabled && Boolean(sampleTimestamp);
    const key = JSON.stringify([
      config.resolution, dateEnabled, config.dateFormat, config.datePosition, config.dateOffset,
      config.locationEnabled, config.locationPosition, config.locationOffset, config.fontPath,
      config.fontSize, config.textColor, config.outlineColor, config.outlineWidth,
      config.shadowStrength, sampleTimestamp, location,
    ]);
    if (key === lastKey || !native) return;
    lastKey = key;
    const request = ++revision;
    clearTimeout(timer);
    errorMessage = '';
    if (!dateEnabled && !config.locationEnabled) {
      overlay = undefined;
      usedFallbackFont = false;
      return;
    }

    timer = setTimeout(async () => {
      try {
        const result = await renderRecapOverlays({ ...config, dateEnabled }, sampleTimestamp ?? '', location);
        if (request !== revision) return;
        const image = new Image();
        image.src = result.image;
        await image.decode();
        if (request === revision) {
          overlay = { image: result.image, caption: result.caption, timestamp: sampleTimestamp };
          usedFallbackFont = result.usedFallbackFont;
        }
      } catch (error) {
        if (request === revision) {
          errorMessage = typeof error === 'string' ? error : 'Text preview could not load.';
        }
      }
    }, 100);
  }

  $: renderPreview(config, sampleTimestamp, location);

  onDestroy(() => {
    clearTimeout(timer);
    revision++;
  });
</script>

{#if overlay && overlay.timestamp === sampleTimestamp}
  <img class="recap-text-preview" src={overlay.image} alt={overlay.caption} />
{/if}
{#if ((config.dateEnabled && sampleTimestamp) || config.locationEnabled) && (!native || errorMessage)}
  <p class="preview-message" role="status">
    {errorMessage || 'Open the desktop app to preview video text.'}
  </p>
{/if}

<style>
  .recap-text-preview {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    z-index: 15;
    pointer-events: none;
  }

  .preview-message {
    position: absolute;
    inset: auto 12px 12px;
    color: #e2e8f0;
    text-align: center;
    font-size: var(--text-xs);
    z-index: 15;
  }
</style>
