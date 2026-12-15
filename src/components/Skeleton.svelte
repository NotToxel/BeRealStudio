<script lang="ts">
  export let width = '100%';
  export let height = '0.8em';
</script>

<span class="skeleton" aria-hidden="true" style:inline-size={width} style:block-size={height}></span>

<style>
  .skeleton {
    display: block;
    max-inline-size: 100%;
    border-radius: var(--radius-sm);
    background: var(--skeleton-color, #292831);
  }

  @media (prefers-reduced-motion: no-preference) {
    .skeleton { animation: pulse 1.8s ease-in-out infinite alternate; }

    @keyframes pulse {
      from { opacity: 0.55; }
      to { opacity: 1; }
    }
  }
</style>
