<script lang="ts">
  import { cache, type Reaction } from '$lib/morphe';
  import { getSafeImageSrc } from '$lib/memoriesStore';
  export let user: string;
  export let showReactionMark = true;
  export let reaction: Reaction | undefined = undefined;
  export let size: number | string = 36;
  export let own: string | undefined = undefined;
  let broken = '';
  let fallback = '';
  let request = 0;
  import { readMediaFileDataUrl } from '$lib/tauri';
  $: reset(path, own);
  function reset(_path?: string, _own?: string) {
    request++;
    broken = '';
    fallback = '';
  }
  async function recover() {
    if (fallback.startsWith('data:') || !path) {
      broken = src;
      return;
    }
    const id = ++request;
    try {
      const full = getSafeImageSrc(path);
      if (src !== full) {
        fallback = full;
        return;
      }
      const data = await readMediaFileDataUrl(path);
      if (request === id) fallback = data;
    } catch {
      if (request === id) broken = src;
    }
  }
  $: path = $cache[reaction?.url || '@' + user];
  $: src = fallback || own || getSafeImageSrc(typeof size === 'number' && size < 100 ? path?.replace(/\.webp$/, '.thumb.webp') : path);
</script>

<span class="portrait" style:--size={typeof size === 'number' ? size + 'px' : size} title={user}>
  {#if src && broken !== src}<img {src} loading="lazy" alt={user} on:error={recover} />
  {:else}{reaction?.emoji || user.slice(0, 2).toUpperCase()}{/if}
  {#if showReactionMark && reaction && src && broken !== src}<span class="reaction-mark">{reaction.emoji}</span>{/if}
</span>

<style>
  .portrait {
    display: inline-grid;
    position: relative;
    place-items: center;
    vertical-align: middle;
    width: var(--size);
    height: var(--size);
    flex: none;
    border-radius: 50%;
    background: #30333f;
    color: #efefed;
    font-weight: 650;
    font-size: clamp(10px, calc(var(--size) * 0.48), 160px);
    box-shadow: 0 0 0 1px #121217;
  }
  img {
    width: 100%;
    height: 100%;
    position: absolute;
    inset: 0;
    object-fit: cover;
    border-radius: 50%;
  }
  .reaction-mark {
    position: absolute;
    right: -6%;
    bottom: -7%;
    font-size: max(10px, calc(var(--size) * .405));
    font-family: "Apple Color Emoji", "Segoe UI Emoji", "Noto Color Emoji", sans-serif;
    line-height: 1.1;
    filter: drop-shadow(0 1px 2px #15151c);
  }
</style>
