<script lang="ts">
  import NavigationState from '$components/NavigationState.svelte';
  let isOpen = false;
  let trigger: HTMLButtonElement | null = null;
  import { Select } from 'bits-ui';
  import ChevronDown from 'lucide-svelte/icons/chevron-down';
  import Check from 'lucide-svelte/icons/check';
  export let value = '';
  export let disabled = false;
  export let label = '';
  export let onValueChange: ((nextValue: string) => void) | undefined = undefined;
  export let options: Array<{ value: string; label: string }> = [];
</script>

<NavigationState record={false} name="select:{label}" bind:value={isOpen} />

<Select.Root type="single" bind:open={isOpen} bind:value items={options} {disabled} {onValueChange}>
  <Select.Trigger bind:ref={trigger} class="filter-select-trigger" aria-label={label}>
    <span>{options.find(option => option.value === value)?.label || label}</span><ChevronDown size={14} />
  </Select.Trigger>
  <Select.Portal to={trigger?.closest('dialog') || undefined}>
  <Select.Content class="filter-select-menu" sideOffset={5} align="start" collisionBoundary={trigger?.closest('dialog') || undefined} collisionPadding={10}>
    {#each options as option}
      <Select.Item value={option.value} label={option.label} class="filter-select-option">
        <span>{option.label}</span>{#if value === option.value}<Check size={14} />{/if}
      </Select.Item>
    {/each}
  </Select.Content>
  </Select.Portal>
</Select.Root>

<style>
  :global(.filter-select-trigger) { display: flex; justify-content: space-between; align-items: center; gap: 8px; width: 100%; min-width: 0; min-height: 36px; padding: 8px 10px; border: 1px solid var(--border-medium); border-radius: var(--radius-sm); background: var(--bg-main); color: var(--text-main); font-family: var(--font-ui); font-size: var(--type-support); font-weight: 500; line-height: 1.4; cursor: pointer; text-align: left; }
  :global(.filter-select-trigger > span) { min-width: 0; flex: 1; }
  :global(.filter-select-trigger > svg), :global(.filter-select-option > svg) { flex-shrink: 0; }
  :global(.filter-select-trigger:disabled) { opacity: .45; cursor: default; }
  :global(.filter-select-trigger:hover:not(:disabled)), :global(.filter-select-trigger[data-state="open"]) { border-color: var(--border-focus); background: var(--bg-card-hover); }
  :global(.filter-select-trigger:focus-visible) { outline: 2px solid var(--status-info); outline-offset: 2px; }
  :global(.filter-select-menu) { z-index: 20; width: var(--bits-select-anchor-width); max-height: var(--bits-select-content-available-height); overflow: auto; padding: 4px; border: 1px solid var(--border-medium); border-radius: var(--radius-sm); background: var(--bg-main); color: var(--text-main); font-family: var(--font-ui); font-size: var(--type-support); font-weight: 500; line-height: 1.4; box-shadow: 0 8px 24px rgba(0, 0, 0, .3); }
  :global(.filter-select-option) { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 8px 9px; min-height: 34px; border-radius: 4px; font-size: var(--type-support); cursor: pointer; outline: none; }
  :global(.filter-select-option[data-highlighted]) { background: var(--bg-card-hover); }
  :global(.filter-select-option[data-selected]) { color: var(--status-info); }
</style>
