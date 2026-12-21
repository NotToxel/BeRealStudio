<script lang="ts">
  import MarkdownIt from 'markdown-it';
  import { openUrl } from '$lib/tauri';
  import { releasesUrl } from '$lib/updates';

  export let expanded = false;
  export let notes: string;
  export let base = releasesUrl;
  let error = '';
  const markdown = new MarkdownIt({ html: false, linkify: true, breaks: true });
  $: renderedNotes = markdown.render(notes);

  async function openNotesLink(event: MouseEvent) {
    const link = (event.target as Element).closest('a');
    if (!link) return;
    event.preventDefault();
    try {
      const url = new URL(link.getAttribute('href') || '', base);
      if (url.protocol === 'https:' || url.protocol === 'http:') await openUrl(url.href);
    } catch {
      error = 'Couldn’t open this link. Try viewing the release on GitHub.';
    }
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex a11y_click_events_have_key_events a11y_no_noninteractive_element_interactions (scrollable region delegates native link activation) -->
<div class="notes text-sm" class:expanded tabindex="0" role="region" aria-label="Release notes" on:click={openNotesLink}>{@html renderedNotes}</div>
{#if error}<p role="alert" class="text-rose-400">{error}</p>{/if}

<style>
  .notes { margin-top: 8px; max-height: min(35vh, 300px); overflow: auto; overflow-wrap: anywhere; padding: 14px 16px; background: var(--bg-card-subtle); border: 1px solid var(--border-subtle); border-radius: var(--radius-md); color: var(--text-secondary); line-height: 1.6; user-select: text; }
  .notes :global(h1), .notes :global(h2), .notes :global(h3), .notes :global(h4) { color: var(--text-main); font-size: 14px; font-weight: 700; line-height: 1.35; margin: 16px 0 8px; }
  .notes :global(> :first-child) { margin-top: 0; }
  .notes :global(p), .notes :global(ul), .notes :global(ol), .notes :global(pre), .notes :global(blockquote) { margin: 8px 0; }
  .notes :global(ul), .notes :global(ol) { padding-left: 20px; list-style: revert; }
  .notes :global(li + li) { margin-top: 5px; }
  .notes :global(strong) { color: var(--text-main); font-weight: 600; }
  .notes :global(a) { color: var(--accent-yellow); text-decoration: underline; text-underline-offset: 3px; }
  .notes :global(code) { background: var(--bg-input); border-radius: var(--radius-sm); padding: 2px 4px; }
  .notes :global(pre) { overflow: auto; padding: 10px; background: var(--bg-input); border-radius: var(--radius-sm); }
  .notes :global(blockquote) { padding: 8px 12px; background: var(--bg-input); border-radius: var(--radius-sm); }

  .notes.expanded {
    margin-top: 0;
    max-height: min(78vh, calc(100dvh - 144px));
    padding: clamp(18px, 2.4vw, 34px);
    font-size: clamp(14px, 1.1vw, 16px);
    line-height: 1.65;
    scrollbar-gutter: stable;
    overscroll-behavior: contain;
  }
  .expanded :global(h2) { font-size: 1.35em; margin-bottom: 16px; }
  .expanded :global(h2:not(:first-child)) {
    margin-top: 28px;
    padding-top: 24px;
    border-top: 1px solid var(--border-medium);
  }
  .expanded :global(h3) { font-size: 1.08em; margin-top: 20px; }
  .expanded :global(li + li) { margin-top: 10px; }
</style>
