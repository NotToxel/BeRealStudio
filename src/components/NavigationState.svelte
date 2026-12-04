<script lang="ts">
  import { getContext, onMount } from 'svelte';
  import { navigation, navigationScope } from '$lib/navigation';

  export let name: string;
  export let value: any;
  export let initial: any = false;
  export let layer = true;
  export let record = true;
  export let group: string | undefined = undefined;
  const scope = getContext<string>(navigationScope) || 'app';
  let registered = false;
  onMount(() => {
    const unregister = navigation.register(`${scope}:${name}`, layer ? initial : value, next => value = next, layer, group ? `${scope}:${group}` : undefined);
    registered = true;
    // Replayed values also flow through the owner's bind:value when remounting.
    return () => { registered = false; unregister(); };
  });
  $: if (registered) navigation.change(`${scope}:${name}`, value, record);
</script>
