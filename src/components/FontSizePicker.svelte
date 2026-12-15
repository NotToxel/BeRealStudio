<script lang="ts">
  import Stepper from './Stepper.svelte';
  import { normalizeRecapFontSize } from '$lib/recapFontSize';

  export let value = 100;
  export let label = 'Font Size';

  const presets = [
    { label: 'S', value: 60 },
    { label: 'M', value: 80 },
    { label: 'L', value: 100 },
    { label: 'XL', value: 120 },
    { label: '2XL', value: 140 },
  ];
</script>

<Stepper
  {label}
  bind:value
  min={30}
  max={200}
  step={5}
  unit="px"
  {presets}
  accentColor="violet"
  normalize={normalizeRecapFontSize}
  help="Video pixels. Long captions shrink to fit."
/>
