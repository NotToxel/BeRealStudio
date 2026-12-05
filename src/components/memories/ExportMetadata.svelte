<script lang="ts">
  import Toggle from '$components/Toggle.svelte';
  import FileText from 'lucide-svelte/icons/file-text';
  import MapPin from 'lucide-svelte/icons/map-pin';

  export let embedExif = true;
  export let embedGps = true;
  export let showExif = true;
  export let showGps = false;
  export let gpsDescription = 'Include the capture location';
  export let disabled = false;
</script>

<section class="metadata-options" aria-label="Metadata and location">
  <h3>Metadata &amp; location</h3>
  {#if showExif}
    <Toggle label="Embed EXIF metadata" description="Capture time and camera details"
      icon={FileText} accentColor="cyan" checked={embedExif} onChange={(checked) => embedExif = checked} {disabled} />
  {/if}
  {#if showGps}
    <Toggle label="Embed GPS coordinates" description={gpsDescription}
      icon={MapPin} accentColor="cyan" checked={embedGps} onChange={(checked) => embedGps = checked} {disabled} />
  {/if}
</section>

<style>
  .metadata-options {
    display: grid;
    gap: 3px;
    padding: 10px 12px;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
  }

  h3 {
    margin: 0 0 2px;
    color: var(--text-secondary);
    font-size: 11px;
    font-weight: 700;
    text-transform: uppercase;
  }
</style>
