<script lang="ts">
  import { formatRecapDuration } from '$lib/recapPacing';
  import type { ActivityRecord, PhotoExportSettings } from '$lib/types';

  let { activity, compact = false }: { activity: ActivityRecord; compact?: boolean } = $props();

  const captureDate = new Intl.DateTimeFormat(undefined, { dateStyle: 'medium', timeZone: 'UTC' });
  const dateText = (date: string) => captureDate.format(new Date(date + 'T00:00:00Z'));
  const count = (value: number, singular: string, plural = singular + 's') =>
    `${value.toLocaleString()} ${value === 1 ? singular : plural}`;
  const imageFormat = (settings: PhotoExportSettings) => settings.convertFormat === 'WebP'
    ? 'WebP'
    : settings.convertFormat === 'Jpeg' ? `JPEG · ${settings.quality}% quality` : 'PNG';
  const onOff = (enabled?: boolean) => enabled ? 'On' : 'Off';

  function factsFor(item: ActivityRecord) {
    const facts: { label: string; value: string }[] = [];
    if (item.type === 'recapper') {
      if (item.itemCount > 0 && item.outputPath) facts.push({ label: 'Video', value: item.outputPath.split(/[\\/]/).at(-1) || item.outputPath });
      if (item.recap?.videoDurationSecs) facts.push({ label: 'Video length', value: formatRecapDuration(item.recap.videoDurationSecs) });
      if (item.memoriesCount !== undefined) facts.push({ label: 'Photos included', value: count(item.memoriesCount, 'photo') });
      if (item.recap?.soundtrack) facts.push({ label: 'Soundtrack', value: item.recap.soundtrack });
      if (!compact && item.recap && item.itemCount > 0) {
        facts.push({ label: 'Video format', value: `${item.recap.resolution.join(' × ')} · ${item.recap.fps} fps` });
      }
    } else if (item.type === 'toolkit') {
      if (item.memoriesCount !== undefined) facts.push({ label: 'Processed', value: count(item.memoriesCount, 'memory', 'memories') + ' processed' });
      if (item.photoExport?.photosExported !== undefined) facts.push({ label: 'Individual photos saved', value: count(item.photoExport.photosExported, 'photo') + ' saved' });
      if (item.itemCount > 0) facts.push({ label: 'Total output', value: count(item.itemCount, 'output') });
      if (item.photoExport) facts.push({ label: 'Image format', value: imageFormat(item.photoExport.settings) });
    } else {
      return facts;
    }
    if (item.captureRange) {
      const { start, end } = item.captureRange;
      facts.push({ label: 'Capture dates', value: start === end ? dateText(start) : `${dateText(start)} – ${dateText(end)}` });
    }
    if (item.dateRange && (!compact || !item.captureRange && !['All Dates', 'Full Timeline'].includes(item.dateRange))) {
      facts.push({ label: 'Date filter', value: compact ? `Filter · ${item.dateRange}` : item.dateRange });
    }
    if (!compact && item.durationSecs > 0) facts.push({ label: 'Processing time', value: formatRecapDuration(item.durationSecs) });
    return facts;
  }

  function exportSettings(settings: PhotoExportSettings) {
    return [
      { label: 'Media', value: settings.mediaFilter === 'PhotosOnly' ? 'Photos only' : settings.mediaFilter === 'VideosOnly' ? 'Videos only' : 'Photos and videos' },
      { label: 'Combine photos', value: settings.createCombined ? (settings.combineMode === 'SideBySide' ? 'Side by side' : 'Picture in picture') : 'Off' },
      { label: 'Reversed combinations', value: onOff(settings.createReversed) },
      { label: 'Motion Photos', value: onOff(settings.createMotionPhotos) },
      { label: 'Apple Live Photos', value: settings.createLivePhotos ? (settings.packageLivePhotos ? 'PVT packages' : 'JPG + MOV') : 'Off' },
      { label: 'Restore metadata', value: onOff(settings.embedExif) },
      { label: 'Adjust capture timezone', value: settings.adjustTimezone ? settings.fallbackTimezone || 'On' : 'Off' },
      { label: 'Keep original names', value: onOff(settings.keepOriginalFilename) },
      { label: 'Remove intermediate files', value: onOff(settings.cleanupIntermediates) },
    ];
  }

  let facts = $derived(factsFor(activity));
</script>

{#if facts.length}
  {#if compact}
    <ul class="compact-facts" aria-label="Job summary">
      {#each facts as fact (fact.label)}
        <li><span class="sr-only">{fact.label} </span><span class:metadata-chip={fact.label.endsWith('format')}>{fact.value}</span></li>
      {/each}
    </ul>
  {:else}
    <dl class="job-facts">
      {#each facts as fact (fact.label)}
        <div>
          <dt>{fact.label}</dt>
          <dd><span class:metadata-chip={fact.label.endsWith('format')}>{fact.value}</span></dd>
        </div>
      {/each}
    </dl>
    {#if activity.photoExport}
      <details class="export-settings">
        <summary class="studio-disclosure">Export settings</summary>
        <dl class="job-facts">
          {#each exportSettings(activity.photoExport.settings) as setting (setting.label)}
            <div>
              <dt>{setting.label}</dt>
              <dd>{setting.value}</dd>
            </div>
          {/each}
        </dl>
      </details>
    {/if}
  {/if}
{/if}

<style>
  .compact-facts {
    display: flex;
    flex-wrap: wrap;
    gap: 3px 11px;
    margin-top: 3px;
    color: var(--text-secondary);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
    overflow-wrap: anywhere;
  }
  .compact-facts li + li { display: flex; align-items: baseline; gap: 7px; }
  .compact-facts li + li::before {
    content: '';
    width: 3px;
    height: 3px;
    flex: none;
    border-radius: 50%;
    transform: translateY(-2px);
    background: var(--text-muted);
  }
  .job-facts {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 120px), 1fr));
    gap: 10px 16px;
    padding-block: 10px;
    border-block: 1px solid var(--border-subtle);
    font-size: 13px;
    overflow-wrap: anywhere;
  }
  .job-facts dt { color: var(--text-secondary); font-size: 12px; }
  .job-facts dd { margin: 2px 0 0; font-variant-numeric: tabular-nums; }
  .export-settings summary {
    width: fit-content;
    padding: 4px 0;
    cursor: pointer;
    font-size: 13px;
    color: var(--text-secondary);
  }
  .export-settings .job-facts { margin-top: 6px; }

  @media (max-width: 560px) {
    .compact-facts li + li::before { display: none; }
    .compact-facts { column-gap: 12px; }
  }
</style>
