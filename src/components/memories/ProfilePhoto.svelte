<script lang="ts">
  import SocialAvatar from './SocialAvatar.svelte';
  import { cache } from '$lib/morphe';
  import { explorerData, getSafeImageSrc } from '$lib/memoriesStore';
  import { readMediaFileDataUrl } from '$lib/tauri';
  import { boundedImage } from '$lib/network';
  import Minus from 'lucide-svelte/icons/minus';
  import Plus from 'lucide-svelte/icons/plus';
  import X from 'lucide-svelte/icons/x';

  export let user: string;
  export let size: number;
  export let own: string | undefined = undefined;
  export let previous: string | undefined = undefined;
  $: path = previous || (!$explorerData?.demo ? $cache['@' + user] : undefined);
  $: photo = previous ? getSafeImageSrc(previous) : own;
  $: source = photo && !(photo.startsWith('http') && path) ? photo : getSafeImageSrc(path);
  let dialog: HTMLDialogElement;
  let visible = false; let zoom = 1;
  let x = 0, y = 0;
  let drag: { x: number; y: number } | undefined;
  let fallback = '';
  let failed = false;

  function scale(value: number) {
    zoom = Math.max(1, Math.min(5, value));
    const limit = (zoom - 1) / 2;
    x = Math.max(-limit, Math.min(limit, x));
    y = Math.max(-limit, Math.min(limit, y));
  }

  async function recover() {
    if (!path || fallback) { failed = true; return; }
    const original = source;
    try {
      const data = await readMediaFileDataUrl(path);
      if (original === source) fallback = data;
    } catch { if (original === source) failed = true; }
  }
</script>

{#if source}
  <button class="expand" aria-label={'Expand profile photo of @' + user}
    on:click={() => { scale(1); failed = false; fallback = ''; visible = true; dialog.showModal(); }}>
    <SocialAvatar {user} {size} own={photo}/>
  </button>
  <dialog bind:this={dialog} aria-label={'Profile photo of @' + user} on:close={() => { visible = false; drag = undefined; }}>
    
    <div role="group" aria-label="Photo preview" class="frame" class:enlarged={zoom > 1}
      on:wheel|preventDefault={(e) => scale(zoom - Math.sign(e.deltaY) * .25)}
      on:pointerdown|preventDefault={(e) => {
        if (zoom <= 1 || e.button !== 0) return;
        e.currentTarget.setPointerCapture(e.pointerId);
        drag = { x: e.clientX - x * e.currentTarget.clientWidth, y: e.clientY - y * e.currentTarget.clientHeight };
      }}
      on:lostpointercapture={() => drag = undefined}
      on:pointermove={(e) => {
        if (!drag) return;
        x = (e.clientX - drag.x) / e.currentTarget.clientWidth;
        y = (e.clientY - drag.y) / e.currentTarget.clientHeight;
        scale(zoom);
      }}>
      {#if failed}Photo unavailable
      {:else if visible}
        <img use:boundedImage={fallback || source} alt={'@' + user} draggable="false"
          style:transform={'translate('+x*100+'%, '+y*100+'%) scale('+zoom+')'} on:error={recover}/>
      {/if}
    </div>
    <footer>
      <button class="btn btn-secondary btn-sm" disabled={zoom <= 1} aria-label="Zoom out" on:click={() => scale(zoom-.5)}><Minus size={16}/></button>
      <button class="btn btn-secondary btn-sm" aria-label="Reset zoom" on:click={() => scale(1)}>{zoom*100}%</button>
      <button class="btn btn-secondary btn-sm" disabled={zoom >= 5} aria-label="Zoom in" on:click={() => scale(zoom+.5)}><Plus size={16}/></button>
      <button class="btn btn-secondary btn-sm" aria-label="Close photo" on:click={() => dialog.close()}><X size={16}/></button>
    </footer>
  </dialog>
{:else}
  <SocialAvatar {user} {size} own={photo}/>
{/if}

<style>
  .expand { display:flex; flex:none; padding:0; border:0; border-radius:50%; background:none; cursor:zoom-in; }
  dialog { user-select:none; -webkit-user-select:none; -webkit-tap-highlight-color:transparent; margin:auto; padding:0; border:1px solid var(--border-color, #33333e); border-radius:16px; background:var(--bg-main); color:inherit; }
  dialog::backdrop { background:#000b; }
  .frame { display:grid; place-items:center; width:min(88vw, 72vh, 680px); height:min(88vw, 72vh, 680px); grid-template:100% / 100%; overflow:hidden; touch-action:none; }
  .enlarged { cursor:grab; }
  .enlarged:active { cursor:grabbing; }
  img { width:100%; height:100%; min-height:0; object-fit:contain; pointer-events:none; }
  footer { display:flex; justify-content:center; gap:8px; padding:12px; }
</style>
