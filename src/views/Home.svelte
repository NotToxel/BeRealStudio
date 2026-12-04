<script lang="ts">
  import {
    currentView,
    activeFeature,
    toolkitConfig,
    recapperConfig,
    getPreferredRecapInputFolder,
    getSensibleRecapOutputPath,
  } from '$lib/stores';
  import Images from 'lucide-svelte/icons/images';
  import Film from 'lucide-svelte/icons/film';
  import Calendar from 'lucide-svelte/icons/calendar';
  import ArrowRight from 'lucide-svelte/icons/arrow-right';

  function openToolkit() {
    activeFeature.set('toolkit');
    currentView.set('toolkit-config');
  }

  function openMemories() {
    currentView.set('memories');
  }

  function openRecapper() {
    if (!$recapperConfig.inputFolder && $toolkitConfig.outputPath) {
      $recapperConfig.inputFolder = getPreferredRecapInputFolder($toolkitConfig.outputPath, $toolkitConfig.createCombined);
      if (!$recapperConfig.outputPath) {
        $recapperConfig.outputPath = getSensibleRecapOutputPath($recapperConfig.inputFolder);
      }
    }
    activeFeature.set('recapper');
    currentView.set('recapper-config');
  }

  const workflows = [
    {
      title: 'Explore memories',
      description: 'Browse your feed, calendar, and map, or search captions.',
      icon: Calendar,
      tone: 'memories',
      open: openMemories,
    },
    {
      title: 'Process photos',
      description: 'Restore metadata, convert formats, and combine both camera angles.',
      icon: Images,
      tone: 'photos',
      open: openToolkit,
    },
    {
      title: 'Create a recap',
      description: 'Turn your photos into a vertical video synced to music.',
      icon: Film,
      tone: 'recap',
      open: openRecapper,
    },
  ];
</script>

<div class="home-container">
  <header class="home-intro">
    <h1>Your BeReal archive<span>.</span></h1>
    <p>Revisit the everyday moments you captured, from both sides of the camera.</p>
  </header>

  <div class="workflow-list">
    {#each workflows as { title, description, icon: Icon, tone, open } (tone)}
      <button type="button" class="workflow {tone}" onclick={open}>
        <span class="workflow-icon"><Icon size={21} strokeWidth={1.75} /></span>
        <span class="workflow-copy">
          <span class="workflow-title">{title}</span>
          <span class="workflow-description">{description}</span>
        </span>
        <span class="workflow-arrow"><ArrowRight size={19} /></span>
      </button>
    {/each}
  </div>
</div>

<style>
  .home-container {
    max-width: 840px;
    margin-inline: auto;
    padding-block: clamp(16px, 6vh, 72px) 32px;
  }

  .home-intro {
    margin-bottom: clamp(20px, 4vh, 40px);
  }

  h1 {
    font-size: clamp(32px, 5vw, 56px);
    font-weight: 700;
    letter-spacing: -0.035em;
    line-height: 1.1;
    text-wrap: balance;
  }

  h1 span {
    color: var(--accent-yellow);
  }

  .home-intro p {
    margin-top: 12px;
    max-width: 65ch;
    font-size: 15px;
    color: var(--text-secondary);
  }

  .workflow-list {
    display: grid;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-lg);
    background: var(--bg-card);
  }

  .workflow {
    display: grid;
    grid-template-columns: 42px minmax(0, 1fr) auto;
    align-items: center;
    gap: clamp(10px, 2vw, 22px);
    padding: 16px clamp(12px, 2.4vw, 24px);
    text-align: start;
    cursor: pointer;
    transition: background var(--transition-fast);
  }

  .workflow + .workflow {
    border-top: 1px solid var(--border-subtle);
  }

  .workflow:first-child {
    border-radius: var(--radius-lg) var(--radius-lg) 0 0;
  }

  .workflow:last-child {
    border-radius: 0 0 var(--radius-lg) var(--radius-lg);
  }

  .workflow:hover,
  .workflow:focus-visible {
    background: var(--bg-card-hover);
  }

  .workflow:focus-visible {
    outline-offset: -3px;
  }

  .memories { --workflow-color: #7dd3fc; }
  .photos { --workflow-color: var(--accent-yellow); }
  .recap { --workflow-color: #c4b5fd; }

  .workflow-icon {
    display: grid;
    place-items: center;
    width: 42px;
    height: 42px;
    border-radius: var(--radius-md);
    background: var(--bg-card-subtle);
    color: var(--workflow-color);
  }

  .workflow-copy {
    display: grid;
    gap: 2px;
  }

  .workflow-title {
    font-weight: 650;
    font-size: 16px;
  }

  .workflow-description {
    color: var(--text-secondary);
  }

  .workflow-arrow {
    display: grid;
    place-items: center;
    width: 30px;
    color: var(--text-muted);
  }

  .workflow:hover .workflow-arrow,
  .workflow:focus-visible .workflow-arrow {
    color: var(--workflow-color);
  }

</style>
