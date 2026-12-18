<script lang="ts">
  export let full: string;
  export let short: string;
  export let time: string;
  export let timeTitle: string;
  export let openMap: (() => void) | undefined;

  let available = 0;
  let needed = 0;
  // Measure the full line even when shortened, so it can expand again.
  $: place = available && needed > available && short ? short : full;
</script>

<span class="user-subtitle-row" bind:clientWidth={available}>
  <span class="measurement" aria-hidden="true"><span bind:offsetWidth={needed}>{full}{full && time ? ' • ' : ''}{time}</span></span>
  {#if full}
    {#if openMap}
      <button type="button" class="value" title={full} aria-label="Show {full} on map" on:click={openMap}>{place}</button>
    {:else}
      <span class="value" title={full}>{place}</span>
    {/if}
  {/if}
  {#if time}
    <span class="time-text" title={timeTitle}>{full ? ' • ' : ''}{time}</span>
  {/if}
</span>

<style>
  .user-subtitle-row {
    display: flex;
    position: relative;
    white-space: pre;
    color: var(--text-secondary);
    font-size: var(--feed-subtitle-size, 11.5px);
    line-height: 19px;
    letter-spacing: -0.01em;
  }
  .measurement { position: absolute; inset: 0; overflow: hidden; visibility: hidden; }
  .measurement span { display: block; width: max-content; }
  .time-text, .value { min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .time-text { flex: none; max-width: 100%; }
  button { font: inherit; letter-spacing: inherit; white-space: inherit; cursor: pointer; }
  button:hover, button:focus-visible { color: var(--text-main); text-decoration: underline; }
  button:focus-visible::after {
    content: attr(title);
    position: absolute;
    top: calc(100% + 4px);
    left: 0;
    z-index: 40;
    max-width: 100%;
    white-space: normal;
    overflow-wrap: anywhere;
    background: var(--bg-card);
    border: 1px solid var(--border-medium);
    border-radius: var(--radius-md);
    padding: 6px 10px;
  }
</style>
