<script lang="ts">
  import Film from 'lucide-svelte/icons/film';
  import type { RecapRenderPreview } from '$lib/types';
  import { formatRecapDuration } from '$lib/recapPacing';

  export let frame: RecapRenderPreview | undefined = undefined;
  export let videoUrl: string | undefined = undefined;

  let failed = false;
  $: if (videoUrl) failed = false;
</script>

<section class="card recap-preview" aria-label={videoUrl ? 'Exported recap' : 'Render preview'}>
  <div class="preview-heading">
    <h2 class="title-sm">{videoUrl ? 'Exported recap' : 'Render preview'}</h2>
    {#if frame && !videoUrl}
      <span class="text-secondary text-xs tabular-nums">{formatRecapDuration(frame.positionSecs)} into recap</span>
    {/if}
  </div>
  <div class="preview-stage">
    {#if videoUrl && !failed}
      <!-- svelte-ignore a11y_media_has_caption: Recaps contain photos and a user-selected soundtrack. -->
      <video src={videoUrl} poster={frame?.imageUrl} controls playsinline preload="metadata" aria-label="Play exported recap" on:error={() => failed = true}></video>
    {:else if frame && !videoUrl}
      <img src={frame.imageUrl} alt="Frame from the recap as it is being encoded" />
    {:else}
      <div class="preview-placeholder text-secondary">
        <Film size={24} />
        {#if failed}
          <p role="status">Inline playback is unavailable. Use Open in Video Player to watch the export.</p>
        {:else}
          <p>The first frame will appear when encoding starts.</p>
        {/if}
      </div>
    {/if}
  </div>
</section>

<style>
  .recap-preview {
    overflow: hidden;
    padding: 0;
    view-transition-name: recap-preview;
  }

  .preview-heading {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 8px;
    padding: 14px 16px;
  }

  .preview-stage {
    display: grid;
    place-items: center;
    aspect-ratio: 4 / 5;
    width: 100%;
    max-height: 62vh;
    min-height: 160px;
    background: #09090c;
  }

  img, video {
    display: block;
    grid-area: 1 / 1;
    width: 100%;
    height: 100%;
    min-height: 0;
    object-fit: contain;
  }

  .preview-placeholder {
    display: grid;
    justify-items: center;
    gap: 12px;
    padding: 24px;
    max-width: 33ch;
    text-align: center;
    font-size: 13px;
  }

  @media (max-height: 700px) {
    .preview-stage { max-height: 40vh; }
  }
</style>
