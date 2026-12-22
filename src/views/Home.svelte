<script lang="ts">
  import ActivityActions from '$components/ActivityActions.svelte';
  import ActivityJobDetails from '$components/ActivityJobDetails.svelte';
  import ActivityStatus from '$components/ActivityStatus.svelte';
  import { explorerData, memoriesLoadError } from '$lib/memoriesStore';
  import {
    activeJobs,
    activityHistory,
    currentView,
    lastScannedArchivePath,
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
  import Download from 'lucide-svelte/icons/download';
  import History from 'lucide-svelte/icons/history';

  $: canResume = Boolean($explorerData || ($lastScannedArchivePath && !$memoriesLoadError));
  $: runningJobs = $activeJobs.filter((job) => job.status === 'running').length;
  $: recentActivity = $activityHistory.slice(0, 3);

  const activityIcons = {
    archive: Calendar,
    morphe: Calendar,
    toolkit: Images,
    recapper: Film,
    'memory-export': Download,
  };
  const activityDate = new Intl.DateTimeFormat(undefined, { dateStyle: 'medium', timeStyle: 'short' });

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
      title: 'Process Photos',
      description: 'Restore metadata, convert formats, and combine both camera angles.',
      icon: Images,
      tone: 'photos',
      open: openToolkit,
    },
    {
      title: 'Create a Recap',
      description: 'Turn your photos into a vertical video synced to music.',
      icon: Film,
      tone: 'recap',
      open: openRecapper,
    },
  ];
</script>

<div class="home-container">
  <header class="archive-panel">
    <Calendar class="archive-mark" size={260} strokeWidth={0.65} aria-hidden="true" />
    <div class="archive-copy">
      <h1>Your BeReal archive</h1>
      <p>
        {canResume
          ? 'Return to your feed, calendar, or map.'
          : 'Choose your BeReal export ZIP or extracted folder to start browsing.'}
      </p>
      {#if $explorerData}
        <p class="archive-count">{$explorerData.memories.length.toLocaleString()} memories in this archive</p>
      {/if}
      <button type="button" class="archive-action" onclick={openMemories}>
        {canResume ? 'Resume browsing' : 'Open an archive'}
        <ArrowRight size={16} aria-hidden="true" />
      </button>
    </div>
  </header>

  <div class="workflow-list">
    {#each workflows as { title, description, icon: Icon, tone, open } (tone)}
      <button type="button" class="workflow {tone}" onclick={open}>
        <span class="workflow-icon"><Icon size={36} strokeWidth={1.75} /></span>
        <span class="workflow-copy">
          <span class="workflow-title">{title}</span>
          <span class="workflow-description">{description}</span>
        </span>
        <span class="workflow-arrow"><ArrowRight size={19} /></span>
      </button>
    {/each}
  </div>

  {#if runningJobs || recentActivity.length}
    <section class="home-activity" aria-labelledby="home-activity-title">
      <div class="activity-heading">
        <div class="activity-heading-main">
          <h2 id="home-activity-title" class="title-md">Recent Activity</h2>
          {#if runningJobs}
            <span role="status"><ActivityStatus status="running" label={`${runningJobs} ${runningJobs === 1 ? 'Job Running' : 'Jobs Running'}`} /></span>
          {/if}
        </div>
        <button type="button" class="btn btn-ghost btn-sm" onclick={() => currentView.set('activity')}>
          View All Activity
          <ArrowRight size={14} aria-hidden="true" />
        </button>
      </div>
      {#if recentActivity.length}
        <ul class="activity-list">
          {#each recentActivity as item (item.id)}
            {@const date = item.timestamp ? new Date(item.timestamp) : null}
            {@const Icon = activityIcons[item.type] ?? History}
            {@const archiveName = /^[0-9a-f]{64}$/i.test(item.title) ? 'Morphe library' : item.title}
            <li class="activity-row">
              <span class="activity-icon" data-type={item.type}>
                <Icon size={18} strokeWidth={1.75} aria-hidden="true" />
              </span>
              <div class="activity-copy">
                <strong>{item.type === 'archive' ? `Archive Scan · ${archiveName}` : item.title}</strong>
                {#if (item.type === 'archive' || item.type === 'morphe') && item.memoriesCount !== undefined}
                  <span class="scan-count">· {item.memoriesCount.toLocaleString()} {item.memoriesCount === 1 ? 'memory' : 'memories'}</span>
                {/if}
                <ActivityJobDetails activity={item} compact />
                <div class="activity-meta">
                  <ActivityStatus status={item.status} />
                  {#if date && Number.isFinite(date.getTime())}
                    <time datetime={item.timestamp}>{activityDate.format(date)}</time>
                  {:else}
                    <span class="activity-date-unavailable">Time Unavailable</span>
                  {/if}
                </div>
              </div>
              <div class="activity-row-actions"><ActivityActions activity={item} compact /></div>
            </li>
          {/each}
        </ul>
      {/if}
    </section>
  {/if}
</div>

<style>
  .home-container {
    --board-gap: clamp(12px, 1.4vw, 24px);
    display: grid;
    grid-template-columns: minmax(0, 1.65fr) minmax(0, 1fr);
    gap: var(--board-gap);
    max-width: 1900px;
    margin-inline: auto;
    padding-block: clamp(8px, 2vh, 28px) 24px;
  }

  .archive-panel {
    display: flex;
    align-items: end;
    min-height: clamp(350px, 56vh, 660px);
    position: relative;
    isolation: isolate;
    overflow: hidden;
    padding: clamp(28px, 4vw, 84px);
    border-radius: 16px;
    background: #343522;
    color: #f5efcb;
  }

  .archive-panel :global(.archive-mark) {
    position: absolute;
    z-index: -1;
    inset: -5% -2% auto auto;
    width: clamp(190px, 33vw, 560px);
    height: auto;
    color: #b1a46b;
    opacity: 0.2;
    transform: rotate(14deg);
    pointer-events: none;
  }

  .archive-copy { max-width: 32rem; }

  h1 {
    font-size: clamp(3rem, 6.3vw, 6rem);
    font-weight: 780;
    letter-spacing: -0.04em;
    line-height: 0.94;
    text-wrap: balance;
  }

  .archive-copy p {
    max-width: 38ch;
    margin-top: 16px;
    color: #e0d8ad;
    font-size: clamp(15px, 1.25vw, 19px);
  }

  .archive-copy .archive-count {
    font-size: 14px;
    font-weight: 650;
  }

  .archive-action {
    display: inline-flex;
    align-items: center;
    gap: 18px;
    min-height: 46px;
    margin-top: 24px;
    padding: 0 20px;
    border-radius: 24px;
    background: #ded3a1;
    color: #292718;
    font-weight: 700;
    cursor: pointer;
  }

  .archive-action::after {
    content: '';
    position: absolute;
    inset: 0;
    border-radius: inherit;
  }

  .archive-panel:hover .archive-action { background: #efe6bc; }
  .archive-action:focus-visible { outline: none; }
  .archive-panel:has(.archive-action:focus-visible) { outline: 2px solid #f5efcb; outline-offset: -5px; }

  .workflow-list {
    display: grid;
    grid-auto-rows: 1fr;
    gap: var(--board-gap);
    min-width: 0;
  }

  .workflow {
    display: grid;
    grid-template-columns: 52px minmax(0, 1fr) auto;
    align-items: center;
    gap: clamp(12px, 1.8vw, 32px);
    padding: clamp(20px, 3vw, 60px);
    border-radius: 16px;
    background: var(--workflow-bg);
    color: var(--workflow-ink);
    text-align: start;
    cursor: pointer;
    transition: background var(--transition-fast);
  }

  .photos, .activity-icon[data-type='toolkit'] { --workflow-bg: #222b37; --workflow-ink: #d8edff; }
  .recap, .activity-icon[data-type='recapper'] { --workflow-bg: #30253e; --workflow-ink: #f0dfff; }
  .workflow:hover { background: color-mix(in srgb, var(--workflow-bg), var(--workflow-ink) 12%); }
  .workflow:focus-visible { outline: 2px solid var(--workflow-ink); outline-offset: -5px; }
  .workflow-copy { display: grid; gap: 6px; }
  .workflow-title { font-weight: 720; font-size: clamp(20px, 2.5vw, 38px); line-height: 1.08; }
  .workflow-description { max-width: 34ch; font-size: 14px; }
  .workflow-arrow { display: grid; place-items: center; }

  .home-activity {
    grid-column: 1 / -1;
    min-width: 0;
    padding: 14px clamp(12px, 2vw, 28px) 6px;
    border: 1px solid var(--border-subtle);
    border-radius: 16px;
    background: var(--bg-card);
    color: var(--text-secondary);
  }

  .activity-heading {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 8px 16px;
  }

  .activity-heading-main {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 16px;
  }

  .activity-list { margin-top: 6px; }
  .activity-row {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    align-items: center;
    gap: 4px 12px;
    padding-block: 10px;
    border-top: 1px solid var(--border-subtle);
    font-size: 14px;
  }
  .activity-icon {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: 10px;
    background: var(--workflow-bg, var(--bg-card-hover));
    color: var(--workflow-ink, var(--text-secondary));
  }
  .activity-icon[data-type='archive'], .activity-icon[data-type='memory-export'] {
    --workflow-bg: #343522;
    --workflow-ink: #f5efcb;
  }
  .home-activity h2, .activity-row strong { color: var(--text-main); }
  .activity-row strong { font-weight: 600; overflow-wrap: anywhere; }
  .activity-copy { min-width: 0; }
  .scan-count { font-size: 13px; color: var(--text-secondary); margin-left: 4px; }

  .activity-meta {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    margin-top: 4px;
    gap: 4px 10px;
    color: var(--text-secondary);
    font-size: 12px;
  }
  .activity-meta :global(.activity-status) {
    font-size: inherit;
    gap: 6px;
    min-height: 24px;
    padding: 3px 9px;
  }
  .activity-meta time, .activity-date-unavailable {
    border-left: 1px solid var(--border-medium);
    padding-left: 10px;
    font-variant-numeric: tabular-nums;
  }
  .activity-row-actions { justify-self: end; }

  @media (max-width: 980px) {
    .home-container { grid-template-columns: minmax(0, 1fr); }
    .archive-panel { min-height: 310px; }
    .workflow-list { grid-template-columns: repeat(2, minmax(0, 1fr)); }
    .workflow { grid-template-columns: minmax(0, 1fr) auto; }
    .workflow-icon { grid-column: 1 / -1; }
  }

  @media (max-width: 860px) and (max-height: 680px) {
    .archive-panel { min-height: 218px; padding: 20px; }
    h1 { font-size: clamp(30px, 6vw, 44px); }
    .archive-copy p { margin-top: 8px; }
    .archive-action { min-height: 38px; margin-top: 14px; }
    .workflow { gap: 8px; padding: 14px; }
    .workflow-icon :global(svg) { width: 23px; height: 23px; }
  }

  @media (max-width: 560px) {
    .workflow-list { grid-template-columns: minmax(0, 1fr); }
    .activity-icon, .activity-row-actions { align-self: start; }
  }
</style>
