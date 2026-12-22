<script lang="ts">
  import Skeleton from './Skeleton.svelte';
</script>

<div class="guide" aria-hidden="true">
  <Skeleton width="38%" height="18px" />
  <Skeleton width="65%" height="18px" />
  <div class="choices">
    {#each Array(4) as _}<Skeleton height="60px" />{/each}
  </div>
  <Skeleton width="84%" height="18px" />
</div>

<style>
  .guide {
    display: grid;
    gap: 10px;
    padding: 14px;
    background: var(--bg-input);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-lg);
  }
  .choices {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 8px;
  }
</style>
