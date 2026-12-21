<script lang="ts">
  import FolderOpen from 'lucide-svelte/icons/folder-open';
  import FileCode from 'lucide-svelte/icons/file-code';
  import AlertCircle from 'lucide-svelte/icons/alert-circle';
  import { createEventDispatcher } from 'svelte';
  import { pickFolder, pickFile, saveFilePicker } from '$lib/tauri';

  const dispatch = createEventDispatcher<{
    change: string;
    submit: string;
    keydown: KeyboardEvent;
  }>();

  export let label: string;
  export let value: string = '';
  export let placeholder: string = 'Select a path...';
  export let saveAs = false;
  export let isDirectory: boolean = true;
  export let allowBoth: boolean = false;
  export let fileExtensions: string[] = ['zip'];
  export let dialogTitle: string = 'Choose Path';
  export let required: boolean = false;
  export let disabled: boolean = false;
  export let isMissing: boolean = false;
  export let id: string = '';
  export let accentColor: 'yellow' | 'purple' | 'sky' | 'blue' = 'yellow';

  async function handleBrowse(folderMode: boolean = isDirectory) {
    if (disabled) return;
    isMissing = false;
    try {
      const selected = folderMode
        ? await pickFolder(dialogTitle)
        : saveAs ? await saveFilePicker(dialogTitle, value, fileExtensions)
        : await pickFile(dialogTitle, fileExtensions);
      if (selected) {
        value = selected;
        dispatch('change', selected);
      }
    } catch (e) {
      console.error('Failed to open file dialog', e);
    }
  }

  function handleInput(e: Event) {
    isMissing = false;
    dispatch('change', (e.currentTarget as HTMLInputElement).value);
  }

  function handleKeyDown(e: KeyboardEvent) {
    dispatch('keydown', e);
    if (e.key === 'Enter') {
      e.preventDefault();
      dispatch('submit', value);
    }
  }

  function handleFocus() {
    isMissing = false;
  }
</script>

<div {id} class="picker-group theme-{accentColor}" class:has-missing-error={isMissing}>
  <div class="header">
    <label class="label" for={id ? `${id}-input` : 'path-input'}>{label}</label>
    {#if isMissing}
      <span class="missing-alert-tag">
        <AlertCircle size={11} /> Please select this {allowBoth ? 'file or folder' : isDirectory ? 'folder' : 'file'}
      </span>
    {:else if required && !value}
      <span class="required-tag">Required</span>
    {/if}
  </div>

  <div class="input-row">
    <input
      id={id ? `${id}-input` : 'path-input'}
      type="text"
      class="input-text file-path"
      class:input-missing={isMissing}
      bind:value
      {placeholder}
      {disabled}
      on:focus={handleFocus}
      on:input={handleInput}
      on:keydown={handleKeyDown}
      spellcheck="false"
    />
    {#if allowBoth}
      <button
        type="button"
        class="btn btn-secondary btn-sm-pick"
        class:btn-missing={isMissing}
        on:click={() => handleBrowse(false)}
        {disabled}
        title="Select a BeReal ZIP file"
      >
        <FileCode size={14} class="text-amber-400" />
        <span>ZIP</span>
      </button>
      <button
        type="button"
        class="btn btn-secondary btn-sm-pick"
        class:btn-missing={isMissing}
        on:click={() => handleBrowse(true)}
        {disabled}
        title="Select an extracted BeReal folder"
      >
        <FolderOpen size={14} class="text-sky-400" />
        <span>Folder</span>
      </button>
    {:else}
      <button
        type="button"
        class="btn btn-secondary"
        class:btn-missing={isMissing}
        on:click={() => handleBrowse(isDirectory)}
        {disabled}
      >
        {#if isDirectory}
          <FolderOpen size={14} class={accentColor === 'purple' ? 'text-purple-400' : 'text-amber-400'} />
        {:else}
          <FileCode size={14} class={accentColor === 'purple' ? 'text-purple-400' : 'text-sky-400'} />
        {/if}
        <span>Browse</span>
      </button>
    {/if}
  </div>
</div>

<style>
  .picker-group {
    display: flex;
    flex-direction: column;
    gap: 6px;
    width: 100%;
    transition: transform 0.2s ease;
  }

  .header {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  .label {
    font-size: var(--type-control);
    font-weight: 500;
    color: var(--text-main);
  }

  .required-tag {
    font-size: var(--type-caption);
    color: var(--status-warning);
    font-weight: 600;
  }

  .theme-purple .required-tag {
    color: #c084fc;
  }

  .theme-purple .input-text:focus {
    border-color: rgba(168, 85, 247, 0.65) !important;
    box-shadow: 0 0 0 3px rgba(168, 85, 247, 0.15) !important;
  }

  .theme-sky .required-tag,
  .theme-blue .required-tag {
    color: #38bdf8;
  }

  .theme-sky .input-text:focus,
  .theme-blue .input-text:focus {
    border-color: rgba(56, 189, 248, 0.65) !important;
    box-shadow: 0 0 0 3px rgba(56, 189, 248, 0.15) !important;
  }

  .missing-alert-tag {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: var(--type-support);
    color: #f87171;
    font-weight: 600;
    animation: fadeIn 0.2s ease-in;
  }

  @keyframes fadeIn {
    from { opacity: 0; transform: translateY(-2px); }
    to { opacity: 1; transform: translateY(0); }
  }

  .input-row {
    display: flex;
    gap: 8px;
    width: 100%;
  }

  .input-text {
    flex: 1;
    min-width: 0;
    font-family: var(--font-ui);
    font-variant-numeric: tabular-nums;
    font-size: var(--type-control);
    transition: border-color var(--transition-normal), box-shadow var(--transition-normal), background var(--transition-normal);
  }

  @keyframes shake {
    0%, 100% { transform: translateX(0); }
    20%, 60% { transform: translateX(-5px); }
    40%, 80% { transform: translateX(5px); }
  }

  .has-missing-error {
    animation: shake 0.35s ease-in-out;
  }

  .input-missing {
    border-color: rgba(239, 68, 68, 0.75) !important;
    background: rgba(239, 68, 68, 0.05) !important;
    box-shadow: 0 0 12px rgba(239, 68, 68, 0.25) !important;
  }

  .btn-missing {
    border-color: rgba(239, 68, 68, 0.6) !important;
  }

  .btn-sm-pick {
    padding: 0 10px;
    font-size: var(--type-support);
    gap: 4px;
    white-space: nowrap;
  }
</style>
