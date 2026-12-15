<script lang="ts">
  export let title: string;
  export let description: string;
  export let background: string;
  export let onPreview: () => void;
</script>

<header class="workspace-header" style:background>
  <h1>{title}</h1>
  <p>{description}</p>
  <button type="button" class="btn btn-secondary preview-shortcut" on:click={onPreview}>Preview &amp; export</button>
</header>

<style>
  .workspace-header {
    padding: clamp(18px, 3.2vw, 48px);
    border-radius: 16px;
    color: var(--editor-accent);
  }

  h1 {
    font-size: clamp(27px, 5vw, 66px);
    font-weight: 760;
    line-height: 1;
    letter-spacing: -0.04em;
  }

  p {
    margin-top: 9px;
    font-size: clamp(13px, 1.2vw, 16px);
    line-height: 1.5;
  }

  .preview-shortcut { display: none; }

  @media (max-width: 860px), (max-height: 700px) {
    .preview-shortcut { display: inline-flex; margin-top: 12px; }
  }

  @media (max-width: 640px) {
    p { min-block-size: 2lh; }
  }

  @media (max-width: 345px) {
    p { min-block-size: 3lh; }
  }
</style>
