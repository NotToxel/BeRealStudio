<script lang="ts">
  import { activeExplorerView } from '$lib/memoriesStore';
  import { currentView } from '$lib/stores';
  import MemoryContextMenu from './MemoryContextMenu.svelte';
  import ExportMemoryModal from './ExportMemoryModal.svelte';
  import MemoryFeedModal from './MemoryFeedModal.svelte';
  import MemorySelectionDock from './MemorySelectionDock.svelte';
</script>

<MemoryContextMenu />
<ExportMemoryModal />
<MemoryFeedModal />
{#if $currentView === 'memories' && $activeExplorerView !== 'people' && $activeExplorerView !== 'realmojis'}
  <MemorySelectionDock />
{/if}
