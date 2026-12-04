<script lang="ts">
  import ArrowLeftRight from 'lucide-svelte/icons/arrow-left-right';
  import { createEventDispatcher, onDestroy, onMount } from 'svelte';
  import { getSafeImageSrc, getMediaDataUrl } from '$lib/memoriesStore';
  import { isTauri, renderPhotoPreview } from '$lib/tauri';
  import { defaultPhotoEdits } from '$lib/photoEdits';
  import type { PhotoEdits, PipCorner } from '$lib/types';

  export let primaryPath = '';
  export let secondaryPath: string | undefined = undefined;
  export let edits: PhotoEdits = { ...defaultPhotoEdits };
  export let corner: PipCorner = 'top-left';
  export let kind = 'combined_pip';
  export let native = true;
  export let maxSize = 900;
  export let fill = false;
  export let expectedAspect: number | undefined = undefined;
  export let alt = 'Photo export preview';
  export let separateInset = false;
  export let mediaTransform: string | undefined = undefined;
  export let animateZoom = false;
  export let onInsetClick: ((event: MouseEvent) => void) | undefined = undefined;
  export let onInsetMove: ((corner: PipCorner) => void) | undefined = undefined;
  const dispatch = createEventDispatcher<{ dimensions: { width: number; height: number } }>();
  let host: HTMLDivElement;
  let visible = false;
  let dataUrl = '';
  let insetUrl = '';
  let error = '';
  let loading = false;
  let request = 0;
  let timer: ReturnType<typeof setTimeout>;
  let inset = { x: 0, y: 0, w: 0, h: 0 };
  let dragStart: { id: number; x: number; y: number } | undefined;
  let dragPosition: { x: number; y: number } | undefined;
  let suppressInsetClick = false;
  let aspect = 3 / 4;
  $: skeletonAspect = expectedAspect ?? (dataUrl ? aspect : 3 / 4);
  $: hasSkeletonInset = !!secondaryPath && kind === 'combined_pip';
  let sourceKey = '';
  let renderKey = '';
  const sources = new Map<string, Promise<HTMLImageElement>>();

  onMount(() => {
    const observer = new IntersectionObserver(entries => {
      if (entries.some(e => e.isIntersecting)) { visible = true; observer.disconnect(); }
    });
    observer.observe(host);
    return () => observer.disconnect();
  });
  onDestroy(() => { request++; clearTimeout(timer); });

  $: schedule(primaryPath, secondaryPath, kind, edits, corner, visible, native, maxSize, separateInset);
  function schedule(p: string, s: string | undefined, k: string, e: PhotoEdits, c: PipCorner, show: boolean, useNative: boolean, _maxSize: number, split: boolean) {
    if (!show || !p) return;
    const nextRenderKey = JSON.stringify([p, s, k, e.primaryRotation, e.secondaryRotation, e.frame, e.pipCorner, c, useNative, _maxSize, split]);
    if (nextRenderKey === renderKey) return;
    renderKey = nextRenderKey;
    const id = ++request;
    clearTimeout(timer);
    const nextKey = JSON.stringify([p, s]);
    if (nextKey !== sourceKey) { dataUrl = ''; sourceKey = nextKey; }
    loading = true;
    error = '';
    timer = setTimeout(async () => {
      try {
        const result = useNative && isTauri() && !split
          ? { ...await renderPhotoPreview(p, s, k, e, c), pip: undefined }
          : await browserPreview(p, s, k, e, c, split);
        if (id !== request) return;
        // Keep the skeleton until the replacement pixels can be displayed.
        const rendered = new Image();
        rendered.src = result.dataUrl;
        await rendered.decode();
        if (id !== request) return;
        dataUrl = result.dataUrl;
        insetUrl = result.pip?.dataUrl ?? '';
        inset = result.pip?.bounds ?? { x: 0, y: 0, w: 0, h: 0 };
        aspect = result.width / result.height;
        dispatch('dimensions', { width: result.width, height: result.height });
      } catch (err) {
        if (id === request) { error = `Preview unavailable: ${String(err)}`; dataUrl = ''; }
      } finally { if (id === request) loading = false; }
    }, 25);
  }

  function startInsetDrag(event: PointerEvent) {
    suppressInsetClick = false;
    if (!onInsetMove || !dataUrl || loading || !event.isPrimary || event.button !== 0) return;
    event.stopPropagation();
    dragStart = { id: event.pointerId, x: event.clientX, y: event.clientY };
    (event.currentTarget as HTMLButtonElement).setPointerCapture(event.pointerId);
  }

  function moveInsetDrag(event: PointerEvent) {
    if (dragStart?.id !== event.pointerId) return;
    const dx = event.clientX - dragStart.x;
    const dy = event.clientY - dragStart.y;
    if (!dragPosition && Math.hypot(dx, dy) < 5) return;
    const { width, height } = host.getBoundingClientRect();
    dragPosition = {
      x: Math.min(100 - inset.w, Math.max(0, inset.x + dx / width * 100)),
      y: Math.min(100 - inset.h, Math.max(0, inset.y + dy / height * 100)),
    };
  }

  function finishInsetDrag(event: PointerEvent) {
    if (dragStart?.id !== event.pointerId) return;
    if (dragPosition) {
      suppressInsetClick = true;
      if (event.type === 'pointerup') {
        const vertical = dragPosition.y + inset.h / 2 < 50 ? 'top' : 'bottom';
        const horizontal = dragPosition.x + inset.w / 2 < 50 ? 'left' : 'right';
        onInsetMove?.(`${vertical}-${horizontal}`);
      }
    }
    dragStart = undefined;
    dragPosition = undefined;
  }

  function clickInset(event: MouseEvent) {
    event.stopPropagation();
    if (!suppressInsetClick || event.detail === 0) onInsetClick?.(event);
  }

  function load(path: string): Promise<HTMLImageElement> {
    const existing = sources.get(path);
    if (existing) return existing;
    while (sources.size >= 2) sources.delete(sources.keys().next().value!);
    const pending = decodeSource(path).catch(error => { sources.delete(path); throw error; });
    sources.set(path, pending);
    return pending;
  }
  async function decodeSource(path: string): Promise<HTMLImageElement> {
    const attempt = (src: string) => new Promise<HTMLImageElement>((resolve, reject) => {
      const img = new Image();
      img.crossOrigin = 'anonymous';
      img.onload = () => resolve(img);
      img.onerror = () => reject(new Error('Cannot load photo'));
      img.src = src;
    });
    try { return await attempt(getSafeImageSrc(path)); }
    catch (err) {
      if (!isTauri()) throw err;
      const fallback = await getMediaDataUrl(path);
      if (!fallback) throw err;
      return attempt(fallback);
    }
  }
  function rotated(img: HTMLImageElement, angle: number) {
    const c = document.createElement('canvas');
    const odd = angle === 90 || angle === 270;
    const scale = Math.min(1, maxSize / Math.max(img.naturalWidth, img.naturalHeight));
    const w = Math.max(1, Math.round(img.naturalWidth * scale));
    const h = Math.max(1, Math.round(img.naturalHeight * scale));
    c.width = odd ? h : w; c.height = odd ? w : h;
    const ctx = c.getContext('2d')!;
    ctx.translate(c.width / 2, c.height / 2); ctx.rotate(angle * Math.PI / 180);
    ctx.drawImage(img, -w / 2, -h / 2, w, h);
    ctx.resetTransform();
    return c;
  }
  function framed(img: HTMLCanvasElement, frame: PhotoEdits['frame']) {
    if (frame === 'auto') return img;
    const c = document.createElement('canvas');
    const long = Math.max(img.width, img.height, 4), short = Math.round(long * 0.75);
    c.width = frame === 'landscape' ? long : short;
    c.height = frame === 'landscape' ? short : long;
    const ctx = c.getContext('2d')!;
    ctx.fillStyle = 'black'; ctx.fillRect(0, 0, c.width, c.height);
    const scale = Math.min(c.width / img.width, c.height / img.height);
    const w = Math.round(img.width * scale), h = Math.round(img.height * scale);
    ctx.drawImage(img, Math.floor((c.width - w) / 2), Math.floor((c.height - h) / 2), w, h);
    return c;
  }
  async function browserPreview(p: string, s: string | undefined, k: string, e: PhotoEdits, c: PipCorner, split: boolean) {
    const [pImg, sImg] = await Promise.all([load(p), s && k !== 'primary_only' ? load(s) : Promise.resolve(null)]);
    let primary = rotated(pImg, e.primaryRotation);
    const secondary = sImg ? rotated(sImg, e.secondaryRotation) : null;
    let canvas: HTMLCanvasElement;
    let pip: { dataUrl: string; bounds: typeof inset } | undefined;
    if (k === 'secondary_only') {
      if (!secondary) throw new Error('No secondary photo available');
      canvas = framed(secondary, e.frame);
    } else if (k === 'combined_sidebyside' && secondary) {
      canvas = document.createElement('canvas');
      const sw = Math.max(1, Math.floor(secondary.width * primary.height / secondary.height));
      canvas.width = primary.width + sw; canvas.height = primary.height;
      const ctx = canvas.getContext('2d')!;
      ctx.drawImage(primary, 0, 0); ctx.drawImage(secondary, primary.width, 0, sw, primary.height);
      canvas = framed(canvas, e.frame);
    } else {
      canvas = framed(primary, e.frame);
      if (secondary && k !== 'primary_only') {
        const scale = Math.min(canvas.width, canvas.height) / 1080;
        const margin = 29.75 * scale, border = 4 * scale, radius = 33 * scale;
        const ratio = 428 * scale / Math.max(secondary.width, secondary.height);
        const w = secondary.width * ratio + border * 2, h = secondary.height * ratio + border * 2;
        const position = e.pipCorner || c;
        const x = position.endsWith('left') ? margin : canvas.width - w - margin;
        const y = position.startsWith('top') ? margin : canvas.height - h - margin;
        const insetCanvas = split ? document.createElement('canvas') : canvas;
        if (split) {
          insetCanvas.width = Math.ceil(w);
          insetCanvas.height = Math.ceil(h);
        }
        const ctx = insetCanvas.getContext('2d')!;
        ctx.save();
        if (split) ctx.translate(-x, -y);
        ctx.fillStyle = 'black'; ctx.beginPath(); ctx.roundRect(x, y, w, h, radius); ctx.fill();
        ctx.save(); ctx.beginPath(); ctx.roundRect(x + border, y + border, w - 2 * border, h - 2 * border, radius - border); ctx.clip();
        ctx.drawImage(secondary, x + border, y + border, w - 2 * border, h - 2 * border); ctx.restore();
        ctx.restore();
        pip = {
          dataUrl: split ? insetCanvas.toDataURL('image/png') : '',
          bounds: { x: x / canvas.width * 100, y: y / canvas.height * 100, w: w / canvas.width * 100, h: h / canvas.height * 100 },
        };
      }
    }
    return { dataUrl: canvas.toDataURL('image/jpeg', 0.92), width: canvas.width, height: canvas.height, pip };
  }
</script>

<div class="photo-preview" class:fill class:loading bind:this={host} style:aspect-ratio={fill ? undefined : loading || !dataUrl ? skeletonAspect : aspect} aria-busy={loading}>
  {#if dataUrl}<img src={dataUrl} {alt} class:animate-zoom={animateZoom} style:transform={mediaTransform} draggable="false" />{/if}
  {#if (loading || !dataUrl) && !error}
    <div class="preview-skeleton" role="status" aria-label="Loading photo preview" style:--skeleton-ratio={skeletonAspect}>
      <div class="skeleton-photo" aria-hidden="true">
        {#if hasSkeletonInset}
          <span
            class="skeleton-inset"
            class:inset-right={(edits.pipCorner || corner).endsWith('right')}
            class:inset-bottom={(edits.pipCorner || corner).startsWith('bottom')}
            style:--inset-ratio={edits.secondaryRotation % 180 ? 4 / 3 : 3 / 4}
          ></span>
        {/if}
      </div>
    </div>
  {/if}
  {#if error}<span class="preview-message" role="status">{error}</span>{/if}
  {#if insetUrl && !onInsetClick && !loading && dataUrl}
    <img class="static-inset" src={insetUrl} alt="" style:left="{inset.x}%" style:top="{inset.y}%" style:width="{inset.w}%" style:height="{inset.h}%" />
  {/if}
  {#if onInsetClick && secondaryPath && (!native || separateInset) && inset.w > 0 && !loading && dataUrl}
    <button
      type="button"
      class="inset-hit"
      class:draggable={!!onInsetMove}
      class:dragging={!!dragPosition}
      style:left="{dragPosition?.x ?? inset.x}%"
      style:top="{dragPosition?.y ?? inset.y}%"
      style:width="{inset.w}%"
      style:height="{inset.h}%"
      on:pointerdown={startInsetDrag}
      on:pointermove={moveInsetDrag}
      on:pointerup={finishInsetDrag}
      on:pointercancel={finishInsetDrag}
      on:lostpointercapture={finishInsetDrag}
      on:click={clickInset}
      aria-label="Swap camera views"
      title={onInsetMove ? 'Drag to snap to a corner · Click to swap cameras' : 'Swap camera views'}
    >
      {#if insetUrl}
        <img class="inset-image" src={insetUrl} alt="" draggable="false" />
      {:else if dragPosition}
        <span
          class="inset-drag-image"
          aria-hidden="true"
          style:background-image={`url("${dataUrl}")`}
          style:background-size="${10000 / inset.w}% ${10000 / inset.h}%"
          style:background-position="${100 * inset.x / (100 - inset.w)}% ${100 * inset.y / (100 - inset.h)}%"
        ></span>
      {/if}
      {#if onInsetMove && !dragPosition}
        <span class="inset-swap-hint" aria-hidden="true"><ArrowLeftRight size={16} /></span>
      {/if}
    </button>
  {/if}
</div>

<style>
  .photo-preview { position: relative; width: 100%; background: black; overflow: hidden; }
  .photo-preview.fill { height: 100%; container-type: size; background: transparent; }
  .loading img { visibility: hidden; }
  .preview-skeleton { position: absolute; inset: 0; display: grid; place-items: center; container-type: size; }
  .skeleton-photo { position: relative; width: min(100cqw, calc(100cqh * var(--skeleton-ratio))); aspect-ratio: var(--skeleton-ratio); max-height: 100%; container-type: size; overflow: hidden; background: var(--bg-card-hover); }
  .skeleton-photo::after { content: ''; position: absolute; inset: 0; background: linear-gradient(100deg, transparent 25%, var(--border-medium) 50%, transparent 75%); transform: translateX(-100%); animation: preview-shimmer 1.5s ease-in-out infinite; }
  .skeleton-inset {
    --inset-margin: 2.75cqmin;
    position: absolute;
    top: var(--inset-margin);
    left: var(--inset-margin);
    width: calc(39.63cqmin * min(1, var(--inset-ratio)) + .74cqmin);
    height: calc(39.63cqmin / max(1, var(--inset-ratio)) + .74cqmin);
    border: 1px solid var(--border-medium);
    border-radius: 3.06cqmin;
    background: var(--bg-input);
  }
  .skeleton-inset.inset-right { left: auto; right: var(--inset-margin); }
  .skeleton-inset.inset-bottom { top: auto; bottom: var(--inset-margin); }
  @keyframes preview-shimmer { to { transform: translateX(100%); } }
  @media (prefers-reduced-motion: reduce) { .skeleton-photo::after { animation: none; transform: none; opacity: .25; } }
  img { display: block; width: 100%; height: 100%; object-fit: contain; }
  @media (prefers-reduced-motion: no-preference) {
    .animate-zoom { transition: transform 200ms cubic-bezier(0.16, 1, 0.3, 1); }
  }
  .static-inset { position: absolute; pointer-events: none; }
  .static-inset, .inset-image { object-fit: fill; }
  .inset-image { pointer-events: none; }
  .preview-message { position: absolute; inset: 0; display: flex; align-items: center; justify-content: center; padding: 20px; color: var(--text-secondary); font-size: 12px; text-align: center; }
  .inset-hit { position: absolute; background: transparent; border: 0; border-radius: 8px; cursor: pointer; }
  .inset-hit:has(.inset-image) { padding: 0; }
  .inset-hit.draggable { cursor: grab; touch-action: none; }
  .inset-hit.dragging { cursor: grabbing; z-index: 2; }
  .inset-drag-image { display: block; width: 100%; height: 100%; border-radius: inherit; box-shadow: 0 2px 8px #0008; pointer-events: none; }
  .inset-swap-hint {
    position: absolute;
    top: 50%;
    left: 50%;
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    border-radius: var(--radius-sm);
    background: var(--bg-overlay);
    color: var(--text-main);
    transform: translate(-50%, -50%);
    opacity: 0;
    pointer-events: none;
  }
  .inset-hit:hover .inset-swap-hint,
  .inset-hit:focus-visible .inset-swap-hint { opacity: 1; }
  .inset-hit:focus-visible { outline: 2px solid var(--status-info); outline-offset: 2px; }
</style>
