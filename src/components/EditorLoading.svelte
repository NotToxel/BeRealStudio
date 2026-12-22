<script lang="ts">
  import { toolkitConfig, recapperConfig, recapPhotos } from '$lib/stores';
  import Skeleton from './Skeleton.svelte';
  import BeatGuideLoading from './BeatGuideLoading.svelte';

  export let photos: boolean;
  $: selection = !photos && $recapPhotos.length > 0;
  $: source = (photos ? $toolkitConfig.inputPath : $recapperConfig.inputFolder).trim();
  $: composite = $toolkitConfig.createCombined || $toolkitConfig.createReversed;
  $: split = photos && $toolkitConfig.combineMode === 'SideBySide';
</script>

{#snippet picker(label: string, archive = false)}
  <div class="picker">
    <Skeleton width={label} height="15px" />
    <div class="row">
      <Skeleton height="40px" />
      {#if archive}<Skeleton width="76px" height="40px" />{/if}
      <Skeleton width="86px" height="40px" />
    </div>
  </div>
{/snippet}

{#snippet title(width: string)}
  <div class="row title"><Skeleton width="18px" height="18px" /><Skeleton {width} height="var(--type-section)" /></div>
{/snippet}

<div class="editor-header" class:photos aria-hidden="true">
  <Skeleton width={photos ? '8em' : '6em'} height="1em" />
  <div class="description"><Skeleton width="38em" height="1.5em" /></div>
  <div class="shortcut"><Skeleton width="160px" height="40px" /></div>
</div>
<div class="editor-layout" class:photos aria-hidden="true">
  <div class="form">
    <div class="card sources">
      {@render title(photos ? '9em' : '7em')}
      {#if selection}
        <div class="panel"><Skeleton width="60%" height="36px" /><Skeleton width="80%" /></div>
      {:else}
        {#if !photos && $toolkitConfig.outputPath}
          <div class="panel suggestion"><Skeleton width="64%" /><div class="row"><Skeleton width="100px" /><Skeleton width="90px" height="26px" /></div></div>
        {/if}
        {@render picker(photos ? '290px' : '158px', photos)}
        {#if !photos && source}
          <div class="panel folder"><Skeleton width="45%" /><Skeleton width="68%" /><Skeleton width="55%" /></div>
        {/if}
      {/if}
      {#if !photos}
        {@render picker('142px')}
        {#if (source || selection) && (!$recapperConfig.musicPath.trim() || $recapperConfig.speedMode === 'Beat')}
          <Skeleton width="72%" height="18px" />
        {/if}
        {#if $recapperConfig.musicPath.trim()}
          <div class="soundtrack">
            <div class="row spread"><Skeleton width="115px" /><Skeleton width="52px" /></div>
            <div class="row waveform">
              {#each [26,44,30,56,36,24,48,36,54,42,28,18] as bar}<Skeleton height={bar + 'px'} />{/each}
            </div>
            <div class="row spread"><Skeleton width="24px" /><Skeleton width="32px" /><Skeleton width="32px" /></div>
            {#if $recapperConfig.speedMode === 'Beat'}
              <BeatGuideLoading />
            {:else if source || selection}
              <div class="panel pace">
                <div class="row">{#each Array(3) as _}<Skeleton height="32px" />{/each}<Skeleton width="80px" /></div>
                <Skeleton width="75%" />
              </div>
            {/if}
          </div>
        {/if}
      {/if}
      {@render picker('120px')}
      {#if photos && source}
        <div class="panel diagnostics">
          <div class="row spread"><Skeleton width="148px" height="22px" /><Skeleton width="112px" /></div>
          <div class="stats">
            {#each Array(5) as _}<div><Skeleton width="90%" /><Skeleton width="42px" height="18px" /></div>{/each}
          </div>
          <Skeleton width="62%" height="18px" />
        </div>
      {:else if !photos}
        <div class="hint"><Skeleton width="min(100%, 730px)" /></div>
      {/if}
    </div>
    {#if photos && source}
      <div class="row card media"><Skeleton width="84px" /><Skeleton width="60px" height="26px" /><Skeleton width="110px" height="26px" /><Skeleton width="100px" height="26px" /></div>
    {/if}
    {#if !selection && (!photos || source)}
      <div class="card dates">
        {@render title('12em')}
        <div class="row">{#each Array(5) as _}<Skeleton height="32px" />{/each}</div>
        {#if source}<Skeleton height="163px" />{/if}
        <div class="row"><Skeleton height="38px" /><Skeleton height="38px" /></div>
      </div>
    {/if}
    <div class="card">
      {@render title(photos ? '10em' : '11em')}
      <div class="options">
        <div class="picker">
          <Skeleton width="112px" height="15px" />
          <div class="row">{#each Array(photos ? 3 : 1) as _}<Skeleton height="40px" />{/each}</div>
        </div>
        {#if !photos || $toolkitConfig.convertFormat === 'Jpeg'}
          <div class="picker"><Skeleton width="84px" height="15px" /><div class="row"><Skeleton height="6px" /><Skeleton width="64px" height="40px" /></div></div>
        {/if}
      </div>
      <Skeleton height="44px" />
      {#each Array(5) as _}
        <div class="row spread"><div class="copy"><Skeleton width="40%" /><Skeleton width="80%" /></div><Skeleton width="44px" height="24px" /></div>
      {/each}
    </div>
  </div>
  <div class="card preview-panel">
    <div class="preview-heading">
      <div class="row spread"><Skeleton width="45%" height="18px" />{#if photos}<Skeleton width="96px" height="24px" />{/if}</div>
      {#if !photos || composite}<Skeleton width="72%" />{/if}
    </div>
    {#if photos && $toolkitConfig.createReversed}<Skeleton height="36px" />{/if}
    {#if photos && !composite}
      <div class="panel">{#each Array(6) as _}<Skeleton height="26px" />{/each}</div>
    {:else}
      <div class="bereal-preview-frame" class:split style:aspect-ratio={photos ? undefined : $recapperConfig.resolution.join(' / ')}>
        <Skeleton height="100%" />
        {#if split}<Skeleton height="100%" />{:else}<span class="bereal-preview-inset"></span>{/if}
      </div>
    {/if}
    {#if photos}
      <div class="panel estimate"><Skeleton width="45%" /><Skeleton width="76%" height="20px" /></div>
      <div class="panel details"><div class="row spread"><Skeleton width="35%" /><Skeleton width="40%" /></div><Skeleton width="78%" /></div>
    {/if}
    <Skeleton height={photos ? '46px' : '42px'} />
  </div>
</div>

<style>
  .editor-header {
    display: grid;
    padding: clamp(18px, 3.2vw, 48px);
    border-radius: 16px;
    background: #292333;
    --skeleton-color: var(--border-medium);
    font-size: var(--type-page);
  }
  .editor-header.photos { background: #22282e; }
  .description { margin-top: 9px; font-size: clamp(13px, 1.2vw, 16px); }
  .shortcut { display: none; margin-top: 12px; }
  .editor-layout { display: grid; grid-template-columns: minmax(0, 1fr) minmax(280px, min(34%, 400px)); gap: var(--workspace-gap); align-items: start; }
  .form, .card, .picker, .panel, .copy, .soundtrack, .stats > div, .preview-heading { display: grid; grid-template-columns: minmax(0, 1fr); gap: 10px; }
  .form { gap: 16px; }
  .card { padding: clamp(15px, 2vw, 30px); gap: 14px; background: #111116; }
  .sources { container-type: inline-size; }
  .row { display: flex; align-items: center; gap: 8px; }
  .spread { justify-content: space-between; }
  .title { font-size: var(--type-section); height: 1.5em; }
  .panel { padding: 12px; border-radius: var(--radius-md); background: var(--bg-input); align-content: space-evenly; }
  .suggestion { height: 73px; }
  .folder { height: 100px; margin-top: -6px; }
  .soundtrack { gap: 6px; }
  .waveform { height: 76px; gap: 4px; padding: 8px; background: var(--bg-input); }
  .pace { height: 104px; }
  .hint { height: 18px; display: grid; align-items: center; }
  .diagnostics { min-height: 189px; }
  .stats { display: grid; grid-template-columns: repeat(5, 1fr); gap: 12px; }
  .media { padding: 8px 14px; }
  .media :global(.skeleton:first-child) { margin-right: auto; }
  .dates { padding: 16px 18px; }
  .options { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 300px), 1fr)); gap: 14px; }
  .copy { flex: 1; padding-block: 10px; }
  .preview-panel { padding: clamp(14px, 2vw, 28px); gap: 10px; background: #221c2c; --skeleton-color: var(--border-medium); }
  .photos .preview-panel { background: #181f27; }
  .preview-heading { height: 42px; align-content: center; }
  .photos .preview-heading { height: 46px; }
  .bereal-preview-frame { background: var(--bg-input); }
  .bereal-preview-inset { --bereal-preview-inset-fill: var(--border-medium); background: var(--bg-card); }
  .split { display: flex; gap: 2px; aspect-ratio: 3 / 2; max-width: min(460px, 47dvh); }
  .estimate { height: 70px; }
  .details { height: 80px; }
  @container (max-width: 730px) {
    .hint { height: 35px; }
  }
  @container (max-width: 643px) {
    .diagnostics { min-height: 273px; }
    .stats { grid-template-columns: repeat(3, 1fr); }
  }
  @media (max-width: 860px), (max-height: 700px) {
    .shortcut { display: block; }
    .editor-layout { grid-template-columns: minmax(0, 1fr); }
    .preview-panel { display: none; }
  }
  @media (max-width: 640px) { .description { min-height: 3em; } }
  @media (max-width: 345px) { .description { min-height: 4.5em; } }
</style>
