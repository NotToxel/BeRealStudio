<script lang="ts">
  export let music: string;
  export let hasMetadata: boolean;
  let flipped = false;
  let manual = false;
  let visible = false;
  function observe(el: HTMLElement) {
    const o = new IntersectionObserver(([e]) => (visible = e.isIntersecting));
    o.observe(el);
    return { destroy: () => o.disconnect() };
  }
</script>

<button
  use:observe
  class:flipped
  class:manual
  class:visible
  class:solo={!hasMetadata}
  title={music}
  on:click={(e) => {
    const el = e.currentTarget;
    flipped = el.firstElementChild!.getBoundingClientRect().top >= el.getBoundingClientRect().top - 9;
    manual = true;
  }}
>
  <span><slot /></span><span><i aria-hidden="true"></i>{music}</span>
</button>

<style>
  button {
    display: block;
    max-width: 100%;
    height: 19px;
    text-align: left;
    color: #abaeb8;
    font-size: 13px;
    overflow: hidden;
  }
  span {
    display: block;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    height: 19px;
    line-height: 19px;
    animation: roll 8.6s ease infinite paused;
  }
  i {
    display: inline-block;
    vertical-align: -2px;
    margin-right: 5px;
    width: 14px;
    height: 14px;
    border-radius: 50%;
    background:
      radial-gradient(circle, #141419 17%, transparent 19%), conic-gradient(#777, #fff, #80818a, #ddd, #777);
    animation: spin 3s linear infinite paused;
  }
  .visible span,
  .visible i {
    animation-play-state: running;
  }
  .manual span {
    animation: none;
    transform: none;
  }
  .flipped span,
  .solo span {
    animation: none;
    transform: translateY(-100%);
  }
  @keyframes roll {
    0%,
    46%,
    100% {
      transform: translateY(0);
    }
    50%,
    96% {
      transform: translateY(-100%);
    }
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    span,
    i {
      animation: none;
    }
    button:not(.manual) span {
      transform: translateY(-100%);
    }
  }
</style>
