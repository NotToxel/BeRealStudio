<script lang="ts">
  import { activeError } from '$lib/stores';
  import { DropdownMenu } from 'bits-ui';
  import Ellipsis from 'lucide-svelte/icons/ellipsis';
  import ExternalLink from 'lucide-svelte/icons/external-link';
  import FolderOpen from 'lucide-svelte/icons/folder-open';
  import Play from 'lucide-svelte/icons/play';
  import { openFile, showInFolder } from '$lib/tauri';
  import type { ActivityRecord } from '$lib/types';

  type Activity = Pick<ActivityRecord, 'type' | 'title' | 'outputPath' | 'outputKind' | 'itemCount'>
    & Partial<Pick<ActivityRecord, 'inputPath' | 'details' | 'recoveryPath'>>;

  let { activity, compact = false }: { activity: Activity; compact?: boolean } = $props();

  type Action = { label: string; path: string; icon: typeof FolderOpen; run: (path: string) => Promise<void> };

  function getActions(item: Activity): Action[] {
    const actions: Action[] = [];

    if (item.outputPath && item.itemCount > 0) {
      // Older export records used the title and details to distinguish batches and Live Photos.
      const outputKind = item.outputKind ?? (item.type === 'recapper' ? 'file'
        : item.type !== 'memory-export' ? 'folder'
        : item.details === 'Apple Live Photo (JPG + MOV)' ? 'live-photo-pair'
        : item.details === 'Apple Live Photo (PVT)' ? 'folder'
        : item.title === 'Memories Export' && !item.details?.startsWith('ZIP · ') ? 'folder' : 'file');
      const path = outputKind === 'live-photo-pair'
        ? item.outputPath.replace(/(\.(?:jpe?g)) \+ [\s\S]*\.mov$/i, '$1')
        : item.outputPath;

      if (outputKind === 'file') {
        const video = item.type === 'recapper' || /\.(?:mp4|mov|m4v|webm|mkv|avi)$/i.test(path);
        actions.push({ label: video ? 'Play directly' : 'Open file', path, icon: video ? Play : ExternalLink, run: openFile });
      }
      actions.push({ label: 'Show in folder', path, icon: FolderOpen, run: showInFolder });
    }
    if (item.recoveryPath) {
      actions.push({ label: 'Open recovery folder', path: item.recoveryPath, icon: FolderOpen, run: showInFolder });
    }
    if (item.type === 'morphe' && item.inputPath) {
      actions.push({ label: 'Show backup in folder', path: item.inputPath, icon: FolderOpen, run: showInFolder });
    }
    if (item.type === 'archive' && item.inputPath) {
      actions.push({ label: 'Show archive in folder', path: item.inputPath, icon: FolderOpen, run: showInFolder });
    }
    return actions;
  }

  let actions = $derived(getActions(activity));

  async function runAction(action: Action) {
    try {
      await action.run(action.path);
    } catch (error) {
      activeError.set({
        title: 'Activity action failed',
        message: `Could not ${action.label.toLowerCase()}.\n${action.path}`,
        details: String(error),
      });
    }
  }
</script>

{#if actions.length}
  {#if compact}
    <DropdownMenu.Root>
      <DropdownMenu.Trigger class="btn btn-ghost btn-sm activity-actions-trigger" aria-label={`Actions for ${activity.title}`}>
        <span class="trigger-label">Actions</span>
        <Ellipsis size={17} aria-hidden="true" />
      </DropdownMenu.Trigger>
      <DropdownMenu.Portal>
        <DropdownMenu.Content class="activity-actions-menu" align="end" sideOffset={6} collisionPadding={10}>
          {#each actions as action (action.label)}
            <DropdownMenu.Item class="activity-actions-item" onSelect={() => void runAction(action)}>
              <action.icon size={15} aria-hidden="true" />
              {action.label}
            </DropdownMenu.Item>
          {/each}
        </DropdownMenu.Content>
      </DropdownMenu.Portal>
    </DropdownMenu.Root>
  {:else}
    <div class="action-buttons">
      {#each actions as action (action.label)}
        <button type="button" class="btn btn-secondary btn-sm" onclick={() => void runAction(action)}>
          <action.icon size={14} aria-hidden="true" />
          {action.label}
        </button>
      {/each}
    </div>
  {/if}
{/if}

<style>
  .action-buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  :global(.activity-actions-trigger) { min-width: 36px; min-height: 34px; }

  :global(.activity-actions-menu) {
    z-index: 100;
    min-width: 172px;
    padding: 4px;
    border: 1px solid var(--border-medium);
    border-radius: 12px;
    background: var(--bg-card-hover);
    color: var(--text-main);
  }

  :global(.activity-actions-item) {
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 8px 10px;
    border-radius: 8px;
    font-size: 13px;
    cursor: pointer;
  }

  :global(.activity-actions-item[data-highlighted]) { background: var(--border-medium); }

  @media (max-width: 600px) {
    .trigger-label { display: none; }
    :global(.activity-actions-trigger) { padding-inline: 8px; }
  }
</style>
