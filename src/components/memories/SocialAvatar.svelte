<script lang="ts">
  import { demoPortraitUrl } from '$lib/demoSidecar';
  import { boundedImage } from '$lib/network';
  import { cache, libraryOwner, type Reaction } from '$lib/morphe';
  import { avatarColor, initials } from '$lib/avatars';
  import { avatarProfiles, explorerData, getSafeImageSrc } from '$lib/memoriesStore';
  export let user: string;
  export let localImage: string | null = null;
  export let showReactionMark = true;
  export let reaction: Reaction | undefined = undefined;
  export let size: number | string = 36;
  export let own: string | undefined = undefined;
  export let archiveOwner: { userFullname?: string } | undefined = undefined;
  $: key = user.trim().toLowerCase();
  $: profile = $avatarProfiles.get(key);
  $: isOwner = !!archiveOwner || key === ($explorerData?.userName || $libraryOwner)?.toLowerCase();
  $: fullName = archiveOwner ? archiveOwner.userFullname : (isOwner && $explorerData?.userFullname) || profile?.name;
  $: color = isOwner ? avatarColor(user) : profile?.color ?? avatarColor(user);
  $: photo = own || (!archiveOwner && !reaction && isOwner ? $explorerData?.profilePictureDataUrl : undefined);
  let broken = '';
  let fallback = '';
  let request = 0;
  import { readMediaFileDataUrl } from '$lib/tauri';
  $: reset(path, photo);
  function reset(_path?: string, _own?: string) {
    request++;
    broken = '';
    fallback = '';
  }
  async function recover() {
    if (fallback.startsWith('data:') || !path) {
      broken = src;
      return;
    }
    const id = ++request;
    try {
      const full = getSafeImageSrc(path);
      if (src !== full) {
        fallback = full;
        return;
      }
      const data = await readMediaFileDataUrl(path);
      if (request === id) fallback = data;
    } catch {
      if (request === id) broken = src;
    }
  }
  $: demoPhoto = $explorerData?.demo ? demoPortraitUrl(user, reaction?.url) : undefined;
  $: path = localImage || (archiveOwner || $explorerData?.demo ? undefined : $cache[reaction?.url || '@' + user]);
  $: src = demoPhoto || fallback || (photo?.startsWith('http') && path ? getSafeImageSrc(path) : photo) || getSafeImageSrc(!localImage && typeof size === 'number' && size < 100 ? path?.replace(/\.webp$/, '.thumb.webp') : path);
</script>

<span class="portrait" class:missing={!reaction && (!src || broken === src)} style:--color={color} style:--size={typeof size === 'number' ? size + 'px' : size} title={user}>
  {#if src && broken !== src}<img use:boundedImage={src} loading="lazy" alt={user} on:error={recover} />
  {:else}{reaction?.emoji || initials(fullName, user)}{/if}
  {#if showReactionMark && reaction && src && broken !== src}<span class="reaction-mark">{reaction.emoji}</span>{/if}
</span>

<style>
  .portrait {
    display: inline-grid;
    position: relative;
    place-items: center;
    vertical-align: middle;
    width: var(--size);
    height: var(--size);
    flex: none;
    border-radius: 50%;
    background: #30333f;
    color: #efefed;
    font-weight: 650;
    font-size: clamp(10px, calc(var(--size) * 0.48), 160px);
    box-shadow: 0 0 0 1px #121217;
  }
  .missing {
    background: var(--color);
    color: white;
    font: 600 max(10px, calc(var(--size) * .32))/1 var(--font-ui);
    box-shadow: inset 0 0 0 1px rgb(255 255 255 / 14%);
  }
  img {
    width: 100%;
    height: 100%;
    position: absolute;
    inset: 0;
    object-fit: cover;
    border-radius: 50%;
  }
  .reaction-mark {
    position: absolute;
    right: -6%;
    bottom: -7%;
    font-size: max(10px, calc(var(--size) * .405));
    font-family: "Apple Color Emoji", "Segoe UI Emoji", "Noto Color Emoji", sans-serif;
    line-height: 1.1;
    filter: drop-shadow(0 1px 2px #15151c);
  }
</style>
