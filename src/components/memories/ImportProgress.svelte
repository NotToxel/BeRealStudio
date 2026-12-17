<script lang="ts">
  import Modal from '$components/Modal.svelte';
  import {
    stage,
    progress,
    importPanel,
    report,
    finished,
    importError,
    applyLibrary,
    retryImport,
    dismissImport,
  } from '$lib/libraryManager';
  import Loader from 'lucide-svelte/icons/loader-circle';
  import Folder from 'lucide-svelte/icons/folder-open';
  $: percent = $progress.total ? Math.round(($progress.current * 100) / $progress.total) : 0;
  $: heading = $stage || ($importError ? 'Import needs attention' : $finished ? 'Library ready' : 'Review import');
</script>

{#if !$importPanel && ($stage || $report || $finished || $importError)}
  <button class="dock" on:click={() => importPanel.set(true)}
    ><Folder size={17} />{heading}
    {#if $stage && $progress.total}{percent}%{/if}</button
  >
{/if}
<Modal bind:open={$importPanel} title="Import metadata" maxWidth="540px">
  <div class="body">
    {#if $stage}
      <div class="status" role="status">
        <Loader class="animate-spin" size={21} />
        <h2>{$stage}</h2>
      </div>
      {#if $progress.total}<div class="track"><i style:width={percent + '%'}></i></div>
        <p>{$progress.current.toLocaleString()} of {$progress.total.toLocaleString()} sidecars · {percent}%</p>
      {:else}<p>{$stage === 'Opening memories' ? 'Preparing your timeline…' : 'Reading archive metadata…'}</p>{/if}
      <button class="btn btn-secondary" on:click={() => importPanel.set(false)}>Run in background</button>
    {:else}
      {#if $report}
        {#if $report.unchanged}
          <div class="unchanged" role="status"><h2>✓ Up to date</h2>No changes since the last import.</div>
        {:else if $report.newPosts !== undefined}
          <h2>Changes since last import</h2>
          <strong>{$report.newPosts} added · {$report.changed} updated · {$report.removed} removed</strong>
          <p>Net change · {($report.reactionsDelta ?? 0) > 0 ? '+' : ''}{$report.reactionsDelta} RealMojis · {($report.commentsDelta ?? 0) > 0 ? '+' : ''}{$report.commentsDelta} comments</p>
          {#if $report.changes?.length}
            <details><summary class="studio-disclosure">Review affected posts</summary>
              {#each $report.changes as [date, change]}<p>{new Date(date).toLocaleString()} · {change}</p>{/each}
            </details>
          {:else}<p>Source, profile or media information changed.</p>{/if}
        {/if}
        <h2>{$report.total.toLocaleString()} memories</h2>
        <p>{$report.reactions.toLocaleString()} RealMojis · {$report.comments.toLocaleString()} comments</p>
        <p>{$report.matched} matched · {$report.added} from sidecars · {$report.retained} GDPR only</p>
        <p>{$report.duplicates} duplicates · {$report.missing} missing camera pairs</p>
        {#if $report.removed || $report.changed}<strong
            >Refresh will replace {$report.changed} changed records and remove social data for {$report.removed} absent
            posts. Sidecar-only posts absent from this folder will leave the library.</strong
          >{/if}
        {#if $report.missing}<p>
            Posts without media remain available for browsing interactions. Select the folder containing the photos
            and refresh to restore missing files.
          </p>{/if}
        {#if $report.issues.length}<details>
            <summary class="studio-disclosure">{$report.issues.length} skipped files</summary>{#each $report.issues as issue}<p>
                {issue}
              </p>{/each}
          </details>{/if}
        <p>Keep the source folders in place. No images will be downloaded during import.</p>
      {:else if $finished}<h2>Library saved</h2>
        <p>Your library is available in the Archive menu.</p>{/if}
      {#if $importError}<p role="alert">{$importError}</p>{/if}
      <footer>
        <button class="btn btn-secondary" on:click={dismissImport}>{$importError ? 'Dismiss' : $report && !$report.unchanged ? 'Cancel' : 'Done'}</button>
        {#if $importError}
          <button class="btn btn-primary" on:click={retryImport}>Retry</button>
        {:else if ($report && !$report.unchanged) || $finished}<button class="btn btn-primary" on:click={applyLibrary}
            >{$finished ? 'Open library' : 'Import and open'}</button
          >{/if}
      </footer>
    {/if}
  </div></Modal
>

<style>
  .unchanged { padding:16px; background:#14433266; border:1px solid #50c89d66; border-radius:12px; color:#a2f0d4 }
  .body {
    display: grid;
    gap: 14px;
    line-height: 1.55;
    font: 14px/1.55 var(--font-ui);
    overflow-wrap: anywhere;
  }
  h2 {
    font: 600 22px var(--font-ui);
    color: #fafbff;
  }
  p,
  details {
    color: #b8bfcc;
  }
  details {
    max-height: 150px;
    overflow: auto;
  }
  summary {
    cursor: pointer;
  }
  .status,
  footer,
  .dock {
    display: flex;
    gap: 12px;
    align-items: center;
  }
  footer {
    justify-content: flex-end;
  }
  .track {
    height: 6px;
    background: #ffffff12;
    border-radius: 4px;
    overflow: hidden;
  }
  .track i {
    display: block;
    height: 100%;
    background: #77d2ff;
    transition: width 0.18s;
  }
  .dock {
    position: fixed;
    bottom: 106px;
    right: 24px;
    z-index: 120;
    padding: 14px 20px;
    border: 1px solid #435164;
    border-radius: 15px;
    background: #151920;
    color: #bde7ff;
    font: 600 13px var(--font-ui);
    box-shadow: 0 10px 25px #0006;
  }
</style>
