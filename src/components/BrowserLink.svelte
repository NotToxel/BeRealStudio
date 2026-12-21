<script lang="ts">
  import ExternalLink from 'lucide-svelte/icons/external-link';
  import { isTauri, openUrl } from '$lib/tauri';

  export let href: string;
  export let label: string;
  let failed = false;
  let offline = false;

  async function follow(event: MouseEvent) {
    offline = !navigator.onLine;
    if (offline) {
      event.preventDefault();
      event.stopPropagation();
      return;
    }
    if (!isTauri()) return;
    event.preventDefault();
    event.stopPropagation();
    failed = false;
    try {
      await openUrl(href);
    } catch {
      failed = true;
    }
  }
</script>

<a {href} target={isTauri() ? undefined : '_blank'} rel="noopener noreferrer" on:click={follow}>
  {label}<ExternalLink size={13} aria-hidden="true" />
</a>
{#if offline}<small role="status">Offline. Reconnect and try again.</small>{:else if failed}<small role="alert">Couldn’t open your browser. Copy the link to open it manually.</small>{/if}

<style>
  a { color: #90d5fa; font-weight: 600; overflow-wrap: anywhere; }
  a:hover, a:focus-visible { text-decoration: underline; text-underline-offset: 3px; }
  a :global(svg) { display: inline; margin-left: 4px; vertical-align: middle; }
  small { display: block; color: var(--text-secondary); }
</style>
