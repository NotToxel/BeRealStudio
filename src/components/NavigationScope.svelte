<script lang="ts">
  import { setContext } from 'svelte';
  import { navigationScope } from '$lib/navigation';
  export let name: string;
  setContext(navigationScope, name);
</script>

<slot />
