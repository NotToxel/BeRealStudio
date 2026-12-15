<script lang="ts">
  export let finished = false;
  export let showAside = true;
  export let photoProcessing = false;
</script>

<div class="job-workspace" class:with-aside={$$slots.aside && showAside} class:finished class:photo-processing={photoProcessing}>
  <div class="job-main">
    <slot />
  </div>
  {#if $$slots.aside && showAside}
    <div class="job-aside">
      <slot name="aside" />
    </div>
  {/if}
  {#if $$slots.footer}
    <div class="job-footer">
      <slot name="footer" />
    </div>
  {/if}
</div>

<style>
  .job-workspace {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 20px;
    width: 100%;
    max-width: 760px;
    margin-inline: auto;
    padding-bottom: 32px;
  }

  .job-main, .job-aside {
    display: flex;
    flex-direction: column;
    gap: 16px;
    min-width: 0;
  }

  .job-footer {
    grid-column: 1 / -1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .job-footer:empty { display: none; }

  @media (min-width: 861px) and (min-height: 701px) {
    .with-aside {
      max-width: 1320px;
      grid-template-columns: minmax(0, 1.35fr) minmax(0, 1fr);
      grid-template-rows: auto 1fr;
    }

    .with-aside.photo-processing {
      max-width: 1560px;
      grid-template-columns: minmax(0, 1.15fr) minmax(0, 1fr);
    }

    .job-aside {
      position: sticky;
      top: 0;
      align-self: start;
      grid-area: 1 / 2 / span 2;
    }

    .with-aside .job-footer {
      grid-column: 1;
    }
  }

  @supports not (view-transition-name: recap-preview) {
    .finished {
      animation: show-results 220ms ease-out both;
    }
  }

  @keyframes show-results {
    from { opacity: 0.65; }
    to { opacity: 1; }
  }

  @media (prefers-reduced-motion: reduce) {
    .finished { animation-duration: 100ms; }
  }
</style>
