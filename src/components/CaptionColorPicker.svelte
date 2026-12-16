<script lang="ts">
  import ChevronDown from 'lucide-svelte/icons/chevron-down';
  import Check from 'lucide-svelte/icons/check';
  import RotateCcw from 'lucide-svelte/icons/rotate-ccw';

  export let label: string;
  export let value: string;
  export let defaultValue: string;

  const palette = [
    { name: 'White', color: '#ffffff' }, { name: 'Ivory', color: '#fff0d6' },
    { name: 'Gold', color: '#facc15' }, { name: 'Coral', color: '#fb7185' },
    { name: 'Lavender', color: '#c084fc' }, { name: 'Sky', color: '#7dd3fc' },
    { name: 'Mint', color: '#6ee7b7' }, { name: 'Black', color: '#000000' },
  ];
  const channels = ['Red', 'Green', 'Blue'];

  let panel: HTMLElement;
  let trigger: HTMLButtonElement;
  let pointer: number | undefined;
  let wheelColor = '';
  let hue = 0;
  let saturation = 0;
  let brightness = 1;

  $: id = 'color-' + label.toLowerCase().replace(/[^a-z]+/g, '-');
  $: color = /^#[\da-f]{6}$/i.test(value) ? value.toLowerCase() : defaultValue;
  $: rgb = channels.map((_, index) => parseInt(color.slice(1 + index * 2, 3 + index * 2), 16));
  $: syncWheel(color, rgb);
  $: wheelAngle = hue * Math.PI / 180;

  function position() {
    if (!panel?.matches(':popover-open')) return;
    const anchor = trigger.getBoundingClientRect();
    const bounds = panel.getBoundingClientRect();
    const below = anchor.bottom + 6;
    const above = anchor.top - bounds.height - 6;
    panel.style.left = Math.max(8, Math.min(anchor.left, window.innerWidth - bounds.width - 8)) + 'px';
    panel.style.top = Math.max(8, below + bounds.height + 8 <= window.innerHeight ? below : above) + 'px';
    panel.style.visibility = 'visible';
  }

  function toHex(components: number[]) {
    return '#' + components.map(channel => channel.toString(16).padStart(2, '0')).join('');
  }

  function syncWheel(hex: string, components: number[]) {
    if (wheelColor === hex) return;
    wheelColor = hex;
    const [red, green, blue] = components;
    const max = Math.max(red, green, blue);
    const range = max - Math.min(red, green, blue);
    brightness = max / 255;
    saturation = max ? range / max : 0;
    if (range) {
      const sector = max === red ? (green - blue) / range
        : max === green ? 2 + (blue - red) / range : 4 + (red - green) / range;
      hue = (sector * 60 + 360) % 360;
    }
  }

  function applyWheel() {
    const chroma = brightness * saturation;
    const sector = hue / 60;
    const intermediate = chroma * (1 - Math.abs(sector % 2 - 1));
    const components = [
      [chroma, intermediate, 0], [intermediate, chroma, 0], [0, chroma, intermediate],
      [0, intermediate, chroma], [intermediate, 0, chroma], [chroma, 0, intermediate],
    ][Math.floor(sector)];
    wheelColor = toHex(components.map(component => Math.round((component + brightness - chroma) * 255)));
    value = wheelColor;
  }

  function moveWheel(event: PointerEvent & { currentTarget: HTMLButtonElement }) {
    const rect = event.currentTarget.getBoundingClientRect();
    const x = (event.clientX - rect.left) / rect.width * 2 - 1;
    const y = (event.clientY - rect.top) / rect.height * 2 - 1;
    saturation = Math.min(1, Math.hypot(x, y));
    if (saturation > 0.005) hue = (Math.atan2(y, x) * 180 / Math.PI + 360) % 360;
    if (brightness === 0) brightness = 1;
    applyWheel();
  }

  function moveWheelWithKeys(event: KeyboardEvent) {
    const step = event.shiftKey ? 10 : 2;
    switch (event.key) {
      case 'ArrowLeft': hue = (hue - step + 360) % 360; break;
      case 'ArrowRight': hue = (hue + step) % 360; break;
      case 'ArrowUp': saturation = Math.min(1, saturation + step / 100); break;
      case 'ArrowDown': saturation = Math.max(0, saturation - step / 100); break;
      default: return;
    }
    event.preventDefault();
    if (brightness === 0) brightness = 1;
    applyWheel();
  }

  function commitChannel(index: number, event: Event & { currentTarget: HTMLInputElement }) {
    const input = event.currentTarget;
    const channel = Number.isFinite(input.valueAsNumber)
      ? Math.round(Math.min(255, Math.max(0, input.valueAsNumber))) : rgb[index];
    value = toHex(rgb.map((current, i) => i === index ? channel : current));
    input.value = String(channel);
  }

  function commitHex(event: Event & { currentTarget: HTMLInputElement }) {
    const hex = event.currentTarget.value.trim().replace(/^#/, '');
    if (/^[\da-f]{6}$/i.test(hex)) value = '#' + hex.toLowerCase();
    if (/^[\da-f]{3}$/i.test(hex)) value = '#' + Array.from(hex, char => char.repeat(2)).join('').toLowerCase();
    event.currentTarget.value = value;
  }

  function reset() {
    hue = 0;
    value = defaultValue;
  }
</script>

<svelte:window on:resize={position} />

<div class="color-field">
  <label for={id + '-trigger'}>{label}</label>
  <button id={id + '-trigger'} type="button" class="color-trigger" popovertarget={id} bind:this={trigger}>
    <span class="color-chip" style:--swatch={color}></span>
    <span class="tabular-nums">{color.toUpperCase()}</span>
    <ChevronDown size={13} />
  </button>
  <div {id} popover bind:this={panel} class="color-panel" role="group" aria-label={label}
    on:beforetoggle={(event) => {
      if (event.newState === 'closed') panel.style.visibility = 'hidden';
    }}
    on:toggle={position}>
    <div class="wheel-area">
      <button type="button" class="color-wheel" aria-label="Colour wheel" aria-describedby={id + '-wheel-help'}
        on:pointerdown={(event) => {
          if (event.button !== 0 || pointer !== undefined) return;
          pointer = event.pointerId;
          event.currentTarget.setPointerCapture(pointer);
          moveWheel(event);
        }}
        on:pointermove={(event) => { if (event.pointerId === pointer) moveWheel(event); }}
        on:lostpointercapture={() => (pointer = undefined)}
        on:keydown={moveWheelWithKeys}>
        <span class="wheel-marker"
          style:left={`${50 + 50 * saturation * Math.cos(wheelAngle)}%`}
          style:top={`${50 + 50 * saturation * Math.sin(wheelAngle)}%`}
          style:--swatch={color}></span>
      </button>
      <span id={id + '-wheel-help'} class="sr-only">Left and right change hue. Up and down change saturation.</span>
      <div class="wheel-controls">
        <span class="color-preview" style:--swatch={color} aria-hidden="true"></span>
        <label class="brightness">Brightness
          <input type="range" min="0" max="100" value={Math.round(brightness * 100)}
            on:input={(event) => {
              brightness = event.currentTarget.valueAsNumber / 100;
              applyWheel();
            }} />
        </label>
      </div>
    </div>
    <div class="swatches" role="group" aria-label="Preset colours">
      {#each palette as swatch}
        <button type="button" class="swatch" style:--swatch={swatch.color}
          aria-label={swatch.name} aria-pressed={color === swatch.color}
          title={swatch.name} on:click={() => (value = swatch.color)}>
          {#if color === swatch.color}<Check size={14} strokeWidth={3} />{/if}
        </button>
      {/each}
    </div>
    <div class="color-values">
      <label>Hex
        <input class="input-text tabular-nums" type="text" value={color} maxlength="7"
          spellcheck="false" on:change={commitHex} on:keydown={(event) => {
            if (event.key === 'Enter') commitHex(event);
          }} />
      </label>
      {#each channels as channel, index}
        <label>{channel}
          <input class="input-text tabular-nums" type="number" min="0" max="255" value={rgb[index]}
            on:change={(event) => commitChannel(index, event)} on:keydown={(event) => {
              if (event.key === 'Enter') commitChannel(index, event);
            }} />
        </label>
      {/each}
    </div>
    <button type="button" class="btn btn-ghost btn-sm reset-color" disabled={color === defaultValue}
      on:click={reset}><RotateCcw size={13} /> Reset to default</button>
  </div>
</div>

<style>
  .color-field {
    display: grid;
    gap: 6px;
    color: var(--text-secondary);
    font-size: var(--text-xs);
  }

  .color-trigger {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 36px;
    padding: 4px 8px;
    background: var(--bg-input);
    border: 1px solid var(--border-medium);
    border-radius: var(--radius-md);
    color: var(--text-main);
    cursor: pointer;
  }

  .color-chip, .swatch, .color-preview {
    background: var(--swatch);
    border: 1px solid rgb(255 255 255 / 24%);
    border-radius: 4px;
  }

  .color-chip { width: 20px; height: 20px; }

  .color-panel {
    position: fixed;
    inset: auto;
    visibility: hidden;
    margin: 0;
    box-sizing: border-box;
    width: min(304px, calc(100vw - 16px));
    max-height: calc(100vh - 16px);
    overflow: auto;
    padding: 16px;
    border: 1px solid var(--border-medium);
    border-radius: var(--radius-md);
    background: var(--bg-card, #16161e);
    color: var(--text-main);
    box-shadow: 0 8px 24px rgb(0 0 0 / 45%);
  }

  .wheel-area {
    display: grid;
    grid-template-columns: minmax(0, 144px) minmax(0, 1fr);
    align-items: center;
    gap: 16px;
    margin-bottom: 16px;
  }

  .color-wheel {
    position: relative;
    display: block;
    width: 100%;
    aspect-ratio: 1;
    border: 0;
    border-radius: 50%;
    background: radial-gradient(circle closest-side, white, transparent),
      conic-gradient(from 90deg, red, yellow, lime, cyan, blue, magenta, red);
    padding: 0;
    cursor: crosshair;
    touch-action: none;
  }

  .wheel-marker {
    position: absolute;
    width: 13px;
    height: 13px;
    translate: -50% -50%;
    border: 2px solid white;
    border-radius: 50%;
    box-shadow: 0 1px 4px #000;
    background: var(--swatch);
    pointer-events: none;
  }

  .wheel-controls, .brightness, .color-values label {
    display: grid;
    gap: 5px;
    min-width: 0;
  }

  .wheel-controls { gap: 10px; }
  .color-preview { height: 32px; }
  .brightness input { width: 100%; accent-color: var(--accent-recap); }

  .swatches {
    display: grid;
    grid-template-columns: repeat(8, minmax(0, 1fr));
    gap: 4px;
    margin-bottom: 12px;
  }

  .swatch {
    display: grid;
    place-items: center;
    min-height: 26px;
    padding: 0;
    color: #121217;
    cursor: pointer;
  }

  .swatch:last-child { color: #fff; }
  .swatch[aria-pressed="true"] { outline: 1px solid var(--accent-recap); outline-offset: 1px; }

  .color-values {
    display: grid;
    grid-template-columns: minmax(0, 1.65fr) repeat(3, minmax(0, 1fr));
    gap: 6px;
  }

  .color-values input {
    min-width: 0;
    width: 100%;
    padding-inline: 6px;
    font-size: var(--type-support);
    appearance: textfield;
  }

  .color-values input::-webkit-inner-spin-button { appearance: none; }
  .reset-color { margin-top: 8px; }
</style>
