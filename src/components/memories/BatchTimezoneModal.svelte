<script lang="ts">
  import { onMount } from 'svelte';
  import {
    selectedMemoryIds,
    selectedMemories,
    updateMemoriesTimezone,
  } from '$lib/memoriesStore';
  import { listCommonTimezones } from '$lib/tauri';
  import { getSystemTimezone, withSystemTimezone } from '$lib/timezones';
  import { canSetMemoryTimezone } from '$lib/memoryTimezones';
  import type { TimezoneOption } from '$lib/types';
  import X from 'lucide-svelte/icons/circle-x';
  import Globe from 'lucide-svelte/icons/globe';
  import Check from 'lucide-svelte/icons/check';
  import Search from 'lucide-svelte/icons/search';

  export let isOpen = false;
  export let onClose: () => void;

  let timezones: TimezoneOption[] = [];
  let selectedTz = getSystemTimezone();
  let searchQuery = '';
  let isSaving = false;

  $: eligible = $selectedMemories.filter(canSetMemoryTimezone);
  $: count = eligible.length;
  $: gpsCount = $selectedMemories.length - count;
  $: if (isOpen) {
    const current = eligible[0]?.timezoneOverride;
    selectedTz = current && eligible.every((memory) => memory.timezoneOverride === current)
      ? current
      : getSystemTimezone();
    searchQuery = '';
  }

  $: filteredTzList = timezones.filter((tz) => {
    if (!searchQuery) return true;
    const q = searchQuery.toLowerCase();
    return tz.label.toLowerCase().includes(q) || tz.value.toLowerCase().includes(q);
  });

  onMount(async () => {
    try {
      timezones = withSystemTimezone(await listCommonTimezones());
    } catch (e) {
      console.error('Failed to load timezones:', e);
    }
  });

  function handleApply() {
    if (!count) return;
    isSaving = true;
    updateMemoriesTimezone($selectedMemoryIds, selectedTz);
    isSaving = false;
    onClose();
  }
</script>

{#if isOpen}
  <!-- Backdrop -->
  <div class="modal-backdrop" on:click={onClose} role="presentation">
    <div class="modal-card" on:click|stopPropagation on:keydown|stopPropagation role="dialog" aria-modal="true" tabindex="-1">
      <!-- Header -->
      <div class="modal-header">
        <div class="header-icon-wrap">
          <Globe size={18} class="text-amber-400" />
        </div>
        <div class="header-titles">
          <h2 class="modal-title">Set capture time zone</h2>
          <p class="modal-subtitle">
            {count} selected {count === 1 ? 'photo needs' : 'photos need'} a fallback time zone.
            {#if gpsCount > 0}
              {gpsCount} {gpsCount === 1 ? 'photo has' : 'photos have'} GPS data or an existing capture time zone.
            {/if}
          </p>
        </div>
        <button type="button" class="close-modal-btn" on:click={onClose} title="Close" aria-label="Close dialog">
          <X size={18} />
        </button>
      </div>

      <!-- Search Input -->
      <div class="search-box">
        <Search size={14} class="search-icon" />
        <input
          type="text"
          class="tz-search-input"
          placeholder="Filter timezones (e.g. London, New York, Tokyo)..."
          bind:value={searchQuery}
        />
      </div>

      <!-- Timezone List -->
      <div class="tz-list-container custom-thick-scrollbar">
        {#each filteredTzList as tz (tz.value)}
          <button
            type="button"
            class="tz-item-row"
            class:is-active={selectedTz === tz.value}
            on:click={() => (selectedTz = tz.value)}
          >
            <div class="tz-radio" class:is-checked={selectedTz === tz.value}>
              {#if selectedTz === tz.value}
                <div class="radio-dot"></div>
              {/if}
            </div>
            <div class="tz-info">
              <span class="tz-value-tag tabular-nums">{tz.value}</span>
              <span class="tz-label-text">{tz.label}</span>
            </div>
          </button>
        {/each}
        {#if filteredTzList.length === 0}
          <div class="no-tz-found">No timezones match "{searchQuery}"</div>
        {/if}
      </div>

      <!-- Actions -->
      <div class="modal-footer">
        <button type="button" class="btn-cancel" on:click={onClose}>
          Cancel
        </button>
        <button type="button" class="btn-apply" on:click={handleApply} disabled={isSaving || !count}>
          <Check size={14} />
          <span>Apply to {count} {count === 1 ? 'Photo' : 'Photos'}</span>
        </button>
      </div>
    </div>
  </div>
{/if}

<style>
  .modal-backdrop {
    position: fixed;
    inset: 0;
    z-index: 1000;
    background: rgba(0, 0, 0, 0.75);
    backdrop-filter: blur(6px);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 20px;
    animation: fadeIn 0.15s ease-out;
  }

  .modal-card {
    width: 100%;
    max-width: 520px;
    background: #12121a;
    border: 1px solid var(--border-medium);
    border-radius: 16px;
    box-shadow: 0 20px 50px rgba(0, 0, 0, 0.8), 0 0 0 1px rgba(255, 255, 255, 0.08);
    display: flex;
    flex-direction: column;
    overflow: hidden;
    animation: slideUp 0.18s cubic-bezier(0.16, 1, 0.3, 1);
  }

  .modal-header {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 16px 20px;
    border-bottom: 1px solid var(--border-subtle);
  }

  .header-icon-wrap {
    width: 36px;
    height: 36px;
    border-radius: 10px;
    background: rgba(245, 158, 11, 0.12);
    border: 1px solid rgba(245, 158, 11, 0.3);
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .header-titles {
    flex: 1;
    min-width: 0;
  }

  .modal-title {
    font-size: 15px;
    font-weight: 700;
    color: #ffffff;
    margin: 0;
  }

  .modal-subtitle {
    font-size: 12px;
    color: var(--text-secondary);
    margin: 2px 0 0 0;
  }

  .close-modal-btn {
    background: transparent;
    border: none;
    color: var(--text-muted);
    cursor: pointer;
    padding: 4px;
    border-radius: 6px;
    display: flex;
    align-items: center;
    justify-content: center;
    transition: color 0.15s ease;
  }

  .close-modal-btn:hover {
    color: #ffffff;
  }

  .search-box {
    position: relative;
    padding: 12px 20px 8px 20px;
  }

  .search-box > :global(.search-icon) {
    position: absolute;
    left: 32px;
    top: 50%;
    transform: translateY(-50%);
    color: var(--text-muted);
    pointer-events: none;
  }

  .tz-search-input {
    width: 100%;
    height: 36px;
    padding: 0 12px 0 32px;
    background: #09090d;
    border: 1px solid var(--border-medium);
    border-radius: 8px;
    color: #ffffff;
    font-size: 12px;
    outline: none;
    transition: border-color 0.15s ease;
  }

  .tz-search-input:focus {
    border-color: #ffe600;
  }

  .tz-list-container {
    max-height: 280px;
    overflow-y: auto;
    padding: 4px 14px 12px 14px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .tz-item-row {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 12px;
    border-radius: 8px;
    background: transparent;
    border: 1px solid transparent;
    cursor: pointer;
    text-align: left;
    transition: all 0.15s ease;
  }

  .tz-item-row:hover {
    background: rgba(255, 255, 255, 0.05);
  }

  .tz-item-row.is-active {
    background: rgba(255, 230, 0, 0.1);
    border-color: rgba(255, 230, 0, 0.35);
  }

  .tz-radio {
    width: 16px;
    height: 16px;
    border-radius: 50%;
    border: 1.5px solid var(--text-muted);
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    transition: border-color 0.15s ease;
  }

  .tz-radio.is-checked {
    border-color: #ffe600;
  }

  .radio-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: #ffe600;
  }

  .tz-info {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .tz-value-tag {
    font-size: 12px;
    font-weight: 600;
    color: #ffffff;
  }

  .tz-label-text {
    font-size: 11px;
    color: var(--text-secondary);
  }

  .no-tz-found {
    padding: 20px;
    text-align: center;
    color: var(--text-muted);
    font-size: 12px;
  }

  .modal-footer {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 10px;
    padding: 14px 20px;
    border-top: 1px solid var(--border-subtle);
    background: #0e0e15;
  }

  .btn-cancel {
    padding: 7px 14px;
    border-radius: 8px;
    background: transparent;
    border: 1px solid var(--border-subtle);
    color: var(--text-secondary);
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .btn-cancel:hover {
    color: #ffffff;
    border-color: var(--border-medium);
  }

  .btn-apply {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 7px 16px;
    border-radius: 8px;
    background: #ffe600;
    border: none;
    color: #000000;
    font-size: 12px;
    font-weight: 700;
    cursor: pointer;
    transition: transform 0.15s ease, box-shadow 0.15s ease;
  }

  .btn-apply:hover:not(:disabled) {
    transform: translateY(-1px);
    box-shadow: 0 4px 14px rgba(255, 230, 0, 0.4);
  }

  @keyframes fadeIn {
    from { opacity: 0; }
    to { opacity: 1; }
  }

  @keyframes slideUp {
    from { transform: translateY(12px) scale(0.98); opacity: 0; }
    to { transform: translateY(0) scale(1); opacity: 1; }
  }
</style>
