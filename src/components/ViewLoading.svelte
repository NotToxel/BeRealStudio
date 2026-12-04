<script lang="ts">
  export let name: string;
</script>

<div class="loading-view" role="status">
  <div class="camera-frame" aria-hidden="true">
    <span class="scan-line"></span>
    <span class="inset-frame"></span>
  </div>
  <p>Opening {name}…</p>
</div>

<style>
  .loading-view {
    display: grid;
    min-block-size: 100%;
    place-content: center;
    justify-items: center;
    gap: 1.5rem;
    padding: 2rem 1rem;
    text-align: center;
  }

  .camera-frame {
    position: relative;
    width: 5rem;
    height: 6rem;
    overflow: hidden;
    border: 1px solid var(--border-medium);
    border-radius: 14px;
    background: var(--bg-card);
  }

  .inset-frame {
    position: absolute;
    inset: 8px auto auto 8px;
    width: 24px;
    height: 30px;
    border: 1px solid var(--border-focus);
    border-radius: 6px;
    background: var(--bg-main);
  }

  .scan-line {
    position: absolute;
    inset: 50% 8px auto;
    height: 1px;
    background: var(--accent-yellow);
    animation: scan 1.8s ease-in-out infinite alternate;
  }

  .loading-view p {
    margin: 0;
    color: var(--text-main);
    font-size: 1rem;
    font-weight: 600;
  }

  @keyframes scan {
    from { transform: translateY(-34px); }
    to { transform: translateY(34px); }
  }

  @media (prefers-reduced-motion: reduce) {
    .scan-line { animation: none; }
  }
</style>
