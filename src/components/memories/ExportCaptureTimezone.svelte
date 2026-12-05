<script lang="ts">
  import { onMount } from 'svelte';
  import TimezonePicker from '$components/TimezonePicker.svelte';
  import { listCommonTimezones } from '$lib/tauri';
  import { getSystemTimezone, withSystemTimezone } from '$lib/timezones';
  import type { TimezoneOption } from '$lib/types';

  export let value = getSystemTimezone();
  export let description: string;
  let timezones: TimezoneOption[] = withSystemTimezone([{ value: 'UTC', label: 'UTC' }]);

  onMount(async () => {
    try { timezones = withSystemTimezone(await listCommonTimezones()); }
    catch { /* The system zone and UTC are still available. */ }
  });
</script>

<section class="capture-zone" aria-label="Capture time zone">
  <div>
    <h4>Capture time zone</h4>
    <p>{description}</p>
  </div>
  <TimezonePicker {value} {timezones} label="Fallback capture time zone" variant="embedded" onChange={(zone) => value = zone} />
</section>

<style>
  .capture-zone {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    min-width: 0;
    gap: 8px;
    padding: 12px;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
  }
  h4 { margin: 0; font-size: 13px; }
  p { margin: 3px 0 0; font-size: 12px; line-height: 1.4; color: var(--text-secondary); }
</style>
