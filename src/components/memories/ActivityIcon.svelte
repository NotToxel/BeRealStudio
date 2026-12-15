<script lang="ts">
  import Earth from 'lucide-svelte/icons/earth';
  import Camera from 'lucide-svelte/icons/camera';
  import ImagePlus from 'lucide-svelte/icons/image-plus';
  import Clock from 'lucide-svelte/icons/clock';
  import AlarmClockCheck from 'lucide-svelte/icons/alarm-clock-check';
  import CircleHelp from 'lucide-svelte/icons/circle-help';
  export let label: string;
  export let size = 17;
</script>

{#if label === 'Friends' || label === 'Friends of Friends'}
  <svg width={size} height={size} viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
    {#if label === 'Friends'}
      <circle cx="6" cy="8" r="3"/><circle cx="16" cy="7" r="3.5"/>
      <path d="M1 19a6 6 0 0 1 9-5.2A8 8 0 0 0 8 20H2a1 1 0 0 1-1-1M9 19a7 7 0 0 1 14 0q0 1-1 1H10q-1 0-1-1"/>
    {:else}
      <path d="M4 13q-1.8-1.8 0-2.7.8-.4 1.7.5l3.4 3.4.7-.7-5.6-5.6Q2.5 6 4.4 5.3q.8-.3 1.6.5l5.6 5.6.7-.7-6-6Q4.6 3 6.5 2.2q.8-.3 1.6.5l6 6 .7-.7-4.2-4.2q-1.5-1.7.2-2.5.8-.3 1.7.6l6.2 6.2-.7-3q-.4-2 1.4-2 .9 0 1.2 1.3l1.6 7Q24 19 17 22q-4.4 1.6-8-2z"/>
    {/if}
  </svg>
{:else}
  <svelte:component this={label === 'Public' ? Earth : label === 'Main' ? Camera : label === 'Additional' ? ImagePlus : label === 'On time' ? AlarmClockCheck : label === 'Late' ? Clock : CircleHelp} {size} />
{/if}
