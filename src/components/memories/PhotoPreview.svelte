<script lang="ts">
  import { withDeadline } from "$lib/jobCancellation";
  import { createEventDispatcher, onDestroy, onMount } from 'svelte';
  import { getSafeImageSrc, getMediaDataUrl } from '$lib/memoriesStore';
  import { isTauri, renderPhotoPreview } from '$lib/tauri';
  import { defaultPhotoEdits } from '$lib/photoEdits';
  import type { PhotoEdits, PipCorner } from '$lib/types';

  export let reviewSources: Map<string, Promise<HTMLImageElement>> | undefined = undefined;
  export let primaryPath = '';
  export let secondaryPath: string | undefined = undefined;
  export let edits: PhotoEdits = { ...defaultPhotoEdits };
  export let corner: PipCorner = 'top-left';
  export let kind = 'combined_pip';
  export let native = true;
  export let maxSize = 900;
  export let fill = false;
  export let crop = false;
  export let expectedAspect: number | undefined = undefined;
  export let alt = 'Photo export preview';
  export let separateInset = false;
  export let showSwapTooltip = true;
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
  const corners: PipCorner[] = ['top-left', 'top-right', 'bottom-left', 'bottom-right'];
  let inset = { x: 0, y: 0, w: 0, h: 0 };
  let dragStart: { id: number; x: number; y: number; left: number; top: number; width: number; height: number } | undefined;
  let dragPosition: { x: number; y: number } | undefined;
  let suppressInsetClick = false;
  let aspect = 3 / 4;
  let snapCorner: PipCorner | undefined;
  $: insetPosition = separateInset ? positionInset(edits.pipCorner || corner, inset) : inset;
  $: snapCorner = dragPosition ? nearestCorner(dragPosition, inset) : undefined;
  $: skeletonAspect = expectedAspect ?? (dataUrl ? aspect : 3 / 4);
  $: hasSkeletonInset = !!secondaryPath && kind === 'combined_pip';
  let sourceKey = '';
  let renderKey = '';
  const sources = new Map<string, Promise<HTMLImageElement>>();

  onMount(() => {
    if (reviewSources) { visible = true; return; }
    const observer = new IntersectionObserver(entries => {
      if (entries.some(e => e.isIntersecting)) { visible = true; observer.disconnect(); }
    });
    observer.observe(host);
    return () => observer.disconnect();
  });
  onDestroy(() => { request++; clearTimeout(timer); });

  $: schedule(primaryPath, secondaryPath, kind, edits, corner, visible, native, maxSize, separateInset);
  function schedule(p: string, s: string | undefined, k: string, e: PhotoEdits, c: PipCorner, show: boolean, useNative: boolean, _maxSize: number, split: boolean) {
    if (!show) return;
    if (!p) {
      request++;
      clearTimeout(timer);
      dataUrl = '';
      insetUrl = '';
      loading = false;
      error = 'This memory has no photo to preview.';
      sourceKey = '';
      renderKey = '';
      return;
    }
    const bakedCorner = split ? undefined : e.pipCorner || c;
    const nextRenderKey = JSON.stringify([p, s, k, e.primaryRotation, e.secondaryRotation, e.primaryFlip, e.secondaryFlip, e.frame, bakedCorner, useNative, _maxSize, split]);
    if (nextRenderKey === renderKey) return;
    renderKey = nextRenderKey;
    const id = ++request;
    clearTimeout(timer);
    const nextKey = JSON.stringify([p, s]);
    if (nextKey !== sourceKey) { dataUrl = ''; sourceKey = nextKey; }
    loading = true;
    error = '';
    if (reviewSources) {
      void renderReview(p, s, e, id);
      return;
    }
    timer = setTimeout(async () => {
      try {
        const result = await withDeadline(renderPreview(p, s, k, e, c, useNative, split), 15000, "Preview is taking too long.");
        if (id !== request) return;
        // Keep the skeleton until the replacement pixels can be displayed.
        const rendered = new Image();
        rendered.src = result.dataUrl;
        await withDeadline(rendered.decode(), 10000, "Could not decode the preview in time.");
        if (id !== request) return;
        dataUrl = result.dataUrl;
        insetUrl = result.pip?.dataUrl ?? '';
        inset = result.pip?.bounds ?? { x: 0, y: 0, w: 0, h: 0 };
        aspect = result.width / result.height;
        dispatch('dimensions', { width: result.width, height: result.height });
      } catch (err) {
        if (id === request) {
          console.warn('Could not render photo preview:', err);
          error = dataUrl ? 'Could not update the preview. Showing the previous version.' : 'Photo preview unavailable.';
        }
      } finally { if (id === request) loading = false; }
    }, 25);
  }

  // CSS turns the decoded source pixels without encoding a JPEG for every change.
  async function renderReview(p: string, s: string | undefined, e: PhotoEdits, id: number) {
    try {
      const [main, small] = await withDeadline(Promise.all([load(p), s ? load(s) : null]), 15000, 'Preview timed out');
      if (id !== request) return;
      const ratio = (img: HTMLImageElement, turn: number) => turn % 180
        ? img.naturalHeight / img.naturalWidth : img.naturalWidth / img.naturalHeight;
      aspect = e.frame === 'auto' ? ratio(main, e.primaryRotation) : e.frame === 'portrait' ? 3 / 4 : 4 / 3;
      dataUrl = main.src;
      insetUrl = small?.src ?? '';
      if (small) {
        const r = ratio(small, e.secondaryRotation);
        const scale = Math.min(1, aspect) / 1080 * 100;
        inset = { x: 29.75 * scale / aspect, y: 29.75 * scale,
          w: (428 * Math.min(1, r) + 8) * scale / aspect, h: (428 * Math.min(1, 1 / r) + 8) * scale };
      }
      dispatch('dimensions', { width: aspect, height: 1 });
    } catch {
      if (id === request) error = 'Photo preview unavailable.';
    } finally { if (id === request) loading = false; }
  }

  async function renderPreview(p: string, s: string | undefined, k: string, e: PhotoEdits, c: PipCorner, useNative: boolean, split: boolean) {
    if (useNative && isTauri() && !split) {
      try {
        return { ...await renderPhotoPreview(p, s, k, e, c), pip: undefined };
      } catch (error) {
        if (!/\brender_photo_preview\b.*\bnot found\b/i.test(String(error))) throw error;
      }
    }
    return browserPreview(p, s, k, e, c, split);
  }

  function positionInset(target: PipCorner, bounds: typeof inset) {
    return {
      x: target.endsWith('left') ? bounds.x : 100 - bounds.w - bounds.x,
      y: target.startsWith('top') ? bounds.y : 100 - bounds.h - bounds.y,
    };
  }

  function nearestCorner(position: { x: number; y: number }, bounds: typeof inset): PipCorner {
    const vertical = position.y + bounds.h / 2 < 50 ? 'top' : 'bottom';
    const horizontal = position.x + bounds.w / 2 < 50 ? 'left' : 'right';
    return `${vertical}-${horizontal}`;
  }

  function startInsetDrag(event: PointerEvent) {
    suppressInsetClick = false;
    if (!onInsetMove || !dataUrl || loading || !event.isPrimary || event.button !== 0) return;
    event.stopPropagation();
    const { width, height } = host.getBoundingClientRect();
    dragStart = { width, height, id: event.pointerId, x: event.clientX, y: event.clientY, left: insetPosition.x, top: insetPosition.y };
    (event.currentTarget as HTMLButtonElement).setPointerCapture(event.pointerId);
  }

  function moveInsetDrag(event: PointerEvent) {
    if (dragStart?.id !== event.pointerId) return;
    const dx = event.clientX - dragStart.x;
    const dy = event.clientY - dragStart.y;
    if (!dragPosition && Math.hypot(dx, dy) < 5) return;
    const { width, height } = dragStart;
    dragPosition = {
      x: Math.min(100 - inset.w, Math.max(0, dragStart.left + dx / width * 100)),
      y: Math.min(100 - inset.h, Math.max(0, dragStart.top + dy / height * 100)),
    };
  }

  function finishInsetDrag(event: PointerEvent) {
    if (dragStart?.id !== event.pointerId) return;
    if (event.type === 'pointerup') moveInsetDrag(event);
    if (dragPosition) {
      suppressInsetClick = true;
      if (event.type === 'pointerup') {
        onInsetMove?.(nearestCorner(dragPosition, inset));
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
    const cache = reviewSources ?? sources;
    const existing = cache.get(path);
    if (existing) return existing;
    while (cache.size >= (reviewSources ? 6 : 2)) cache.delete(cache.keys().next().value!);
    const pending = decodeSource(path).catch(error => { if (cache.get(path) === pending) cache.delete(path); throw error; });
    cache.set(path, pending);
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
  function rotated(img: HTMLImageElement, angle: number, flip = false) {
    const c = document.createElement('canvas');
    const odd = angle === 90 || angle === 270;
    const scale = Math.min(1, maxSize / Math.max(img.naturalWidth, img.naturalHeight));
    const w = Math.max(1, Math.round(img.naturalWidth * scale));
    const h = Math.max(1, Math.round(img.naturalHeight * scale));
    c.width = odd ? h : w; c.height = odd ? w : h;
    const ctx = c.getContext('2d')!;
    ctx.translate(c.width / 2, c.height / 2);
    if (flip) ctx.scale(-1, 1);
    ctx.rotate(angle * Math.PI / 180);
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
    let primary = rotated(pImg, e.primaryRotation, e.primaryFlip);
    const secondary = sImg ? rotated(sImg, e.secondaryRotation, e.secondaryFlip) : null;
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
        const position = split ? 'top-left' : e.pipCorner || c;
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

<div class="photo-preview" class:direct={!!reviewSources} class:fill class:crop class:loading bind:this={host} style:aspect-ratio={fill ? undefined : loading || !dataUrl ? skeletonAspect : aspect} aria-busy={loading}>
  {#if dataUrl && reviewSources}
    <div class="review-media" class:animate-zoom={animateZoom} style:transform={mediaTransform}>
      <img class:quarter={edits.primaryRotation % 180 !== 0} src={dataUrl} {alt} draggable="false" style:transform={edits.primaryFlip ? edits.primaryRotation % 180 ? 'scaleY(-1)' : 'scaleX(-1)' : undefined} style:rotate={edits.primaryRotation + 'deg'} />
    </div>
  {:else if dataUrl}<img src={dataUrl} {alt} class="preview-image" class:animate-zoom={animateZoom} style:transform={mediaTransform} draggable="false" />{/if}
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
  {#if error}<span class="preview-message" class:previous-preview={Boolean(dataUrl)} role="status">{error}</span>{/if}
  {#if insetUrl && !onInsetClick && !loading && dataUrl}
    <img class="static-inset" src={insetUrl} alt="" style:left="{insetPosition.x}%" style:top="{insetPosition.y}%" style:width="{inset.w}%" style:height={crop ? undefined : `${inset.h}%`} />
  {/if}
  {#if separateInset && snapCorner && !loading}
    {#each corners as target}
      {@const position = positionInset(target, inset)}
      <span class="snap-target" class:active={target === snapCorner} aria-hidden="true"
        style:left="{position.x}%" style:top="{position.y}%" style:width="{inset.w}%" style:height="{inset.h}%"></span>
    {/each}
  {/if}
  {#if onInsetClick && secondaryPath && (!native || separateInset) && inset.w > 0 && !loading && dataUrl}
    <button
      type="button"
      class="inset-hit"
      class:draggable={!!onInsetMove}
      class:split-inset={separateInset}
      class:dragging={!!dragPosition}
      style:left="0"
      style:top="0"
      style:transform={`translate3d(${(dragPosition ?? insetPosition).x * 100 / inset.w}%, ${(dragPosition ?? insetPosition).y * 100 / inset.h}%, 0)`}
      style:width="{inset.w}%"
      style:height="{inset.h}%"
      on:pointerdown={startInsetDrag}
      on:pointermove={moveInsetDrag}
      on:pointerup={finishInsetDrag}
      on:pointercancel={finishInsetDrag}
      on:lostpointercapture={finishInsetDrag}
      on:click={clickInset}
      aria-label="Swap camera views"
      title={showSwapTooltip ? (onInsetMove ? 'Drag to snap to a corner · Click to swap cameras' : 'Swap camera views') : undefined}
    >
      {#if insetUrl}
        <img class="inset-image" class:quarter={!!reviewSources && edits.secondaryRotation % 180 !== 0} style:transform={reviewSources && edits.secondaryFlip ? edits.secondaryRotation % 180 ? 'scaleY(-1)' : 'scaleX(-1)' : undefined} style:rotate={reviewSources ? edits.secondaryRotation + "deg" : undefined} src={insetUrl} alt="" draggable="false" />
      {:else if dragPosition}
        <span
          class="inset-drag-image"
          aria-hidden="true"
          style:background-image={`url("${dataUrl}")`}
          style:background-size="${10000 / inset.w}% ${10000 / inset.h}%"
          style:background-position="${100 * inset.x / (100 - inset.w)}% ${100 * inset.y / (100 - inset.h)}%"
        ></span>
      {/if}
    </button>
  {/if}
</div>

<style>
  .photo-preview { position: relative; width: 100%; background: black; overflow: hidden; }
  .review-media, .direct .inset-hit { display: grid; place-items: center; grid-template: 100% / 100%; container-type: size; }
  .review-media { width: 100%; height: 100%; }
  .direct { container-type: size; }
  .direct .inset-hit { overflow: hidden; border: max(1px, .37cqmin) solid black; border-radius: 3.06cqmin; }
  .direct img.quarter { max-width: none; max-height: none; width: 100cqh; height: 100cqw; }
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
  .crop .preview-image { object-fit: cover; }
  .crop .static-inset { height: auto; }
  .static-inset { position: absolute; pointer-events: none; }
  .static-inset, .inset-image { object-fit: fill; }
  .inset-image { pointer-events: none; }
  .previous-preview.preview-message { inset: auto 0 0; padding: 8px; }
  .preview-message { background: var(--bg-card, #18181b); position: absolute; inset: 0; display: flex; align-items: center; justify-content: center; padding: 20px; color: var(--text-secondary); font-size: 12px; text-align: center; }
  .inset-hit { position: absolute; background: transparent; border: 0; border-radius: 8px; cursor: pointer; }
  .inset-hit:has(.inset-image) { padding: 0; }
  .inset-hit.draggable { cursor: grab; touch-action: none; }
  .inset-hit.dragging { cursor: grabbing; z-index: 2; }
  .inset-drag-image { display: block; width: 100%; height: 100%; border-radius: inherit; box-shadow: 0 2px 8px #0008; pointer-events: none; }
  .snap-target {
    position: absolute;
    box-sizing: border-box;
    border: 1px dashed rgb(255 255 255 / 75%);
    border-radius: 8px;
    background: rgb(0 0 0 / 22%);
    pointer-events: none;
  }
  .snap-target.active {
    border: 2px solid white;
    background: rgb(255 255 255 / 22%);
  }
  @media (prefers-reduced-motion: no-preference) {
    .split-inset:not(.dragging) {
      transition: transform 150ms cubic-bezier(0.16, 1, 0.3, 1);
    }
  }
  .inset-hit:focus-visible { outline: 2px solid var(--status-info); outline-offset: 2px; }
</style>
