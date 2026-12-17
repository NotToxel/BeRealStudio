<script lang="ts">
  import { memoryHeaderSettings } from '$lib/memoriesStore';
  import { details } from '$lib/morphe';
  import type { ExplorerMemory } from '$lib/types';
  import MessageCircle from 'lucide-svelte/icons/message-circle';
  import SocialAvatar from './SocialAvatar.svelte';
  export let memory: ExplorerMemory;
  export let hideReactionMark = false;
  export let compact = false;
  $: s = memory.social;
</script>

{#if s && $memoryHeaderSettings.showInteractions}
  <div class="stack" class:compact>
    {#if s.realmojis.length}
      <button
        aria-label="{s.realmojis.length} RealMojis"
        on:click|stopPropagation={() => details.set({ memory, tab: 'reactions' })}
      >
        {#each s.realmojis.slice(0, 3) as reaction, i}
          <span
            ><SocialAvatar
              {reaction}
              showReactionMark={!hideReactionMark}
              user={reaction.username}
              size={compact ? 22 : 32}
            />{#if i === 2 && s.realmojis.length > 3}<b>+{s.realmojis.length - 3}</b>{/if}</span
          >
        {/each}
      </button>
    {/if}
    {#if compact && s.music}<span title={s.music}>♫</span>{/if}
    {#if compact && s.comments.length}
      <button
        class="bubble"
        aria-label={s.comments.length === 1 ? "View comment" : "View all " + s.comments.length + " comments"}
        on:click|stopPropagation={() => details.set({ memory, tab: 'comments' })}><MessageCircle size={14} fill="currentColor" aria-hidden="true" /> {s.comments.length}</button
      >
    {/if}
  </div>
{/if}

<style>
  .stack {
    position: absolute;
    inset: auto 12px 14px;
    display: flex;
    align-items: center;
    gap: 8px;
    pointer-events: none;
    z-index: 5;
    color: white;
    text-shadow: 0 1px 4px black;
  }
  .stack:not(.compact) { right: auto; }
  .compact {
    inset: auto 9px 36px;
    font-size: 12px;
  }
  button {
    display: flex;
    align-items: center;
    pointer-events: auto;
    cursor: pointer;
    color: white;
  }
  button > span {
    position: relative;
    display: flex;
  }
  button > span + span {
    margin-left: -6px;
  }
  b {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    background: #101016aa;
    font-size: 11px;
    border-radius: 50%;
  }
  .bubble {
    gap: 5px;
    margin-left: auto;
    background: #101015bd;
    padding: 4px 8px;
    border-radius: 18px;
    font-size: 12px;
  }
</style>
