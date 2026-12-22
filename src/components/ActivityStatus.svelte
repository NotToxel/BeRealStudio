<script lang="ts">
  import Check from 'lucide-svelte/icons/check';
  import Clock from 'lucide-svelte/icons/clock';
  import Minus from 'lucide-svelte/icons/minus';
  import TriangleAlert from 'lucide-svelte/icons/triangle-alert';
  import CircleX from 'lucide-svelte/icons/circle-x';
  import type { ActivityRecord } from '$lib/types';

  type Status = ActivityRecord['status'] | 'running';

  let { status, label }: { status: Status; label?: string } = $props();

  const states = {
    success: { label: 'Completed', icon: Check },
    warning: { label: 'Finished with Issues', icon: TriangleAlert },
    error: { label: 'Failed', icon: CircleX },
    cancelled: { label: 'Cancelled', icon: Minus },
    running: { label: 'In Progress', icon: Clock },
  };
  let state = $derived(states[status]);
</script>

<span class="activity-status metadata-chip" data-status={status}>
  <state.icon size={14} strokeWidth={1.8} aria-hidden="true" />
  {label ?? state.label}
</span>

<style>
  .activity-status {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 7px;
    min-height: 26px;
    padding: 4px 10px;
    color: var(--text-secondary);
    font-size: 13px;
    font-weight: 500;
  }
  .activity-status :global(svg) { flex: none; }
  .activity-status[data-status='success'] { color: #b1d5bb; }
  .activity-status[data-status='warning'] { color: #e9cb8d; }
  .activity-status[data-status='error'] { color: #f2a6ab; }
  .activity-status[data-status='running'] { color: var(--accent-recap); }
</style>
