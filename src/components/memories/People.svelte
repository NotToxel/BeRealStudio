<script lang="ts">
  import { prefersReducedMotion } from 'svelte/motion';
  import { fade } from 'svelte/transition';
  import NavigationState from '$components/NavigationState.svelte';
  import { navigation } from '$lib/navigation';
  import { getLocatedMemories } from '$lib/memoriesMap';
  import { explorerData, filteredMemories, explorerFilter, mapFocusMemory, activeExplorerView, resetFilters, openFeedAt } from '$lib/memoriesStore';
  import { libraryOwner, chooseOwner, profile, delay, stamp, type Reaction } from '$lib/morphe';
  import PersonalActivity from './PersonalActivity.svelte';
  import RealmojiSelection from './RealmojiSelection.svelte';
  import { loadMore } from '$lib/loadMore';
  import Check from 'lucide-svelte/icons/check';
  import { saveRealmoji } from '$lib/saveRealmoji';
  import ActivityBreakdown from './ActivityBreakdown.svelte';
  import RotateCcw from 'lucide-svelte/icons/rotate-ccw';
  import { friendDirectory, timeline, groupBy, publication, summary, median, type Interaction } from '$lib/interactionStats';
  import ProfilePhoto from './ProfilePhoto.svelte';
  import MemoryMapThumbnail from './MemoryMapThumbnail.svelte';
  import SocialAvatar from './SocialAvatar.svelte';
  import FilterSelect from '$components/FilterSelect.svelte';
  import DateRangePicker from '$components/DateRangePicker.svelte';
  import Modal from '$components/Modal.svelte';
  import Toggle from '$components/Toggle.svelte';
  import ArrowLeft from 'lucide-svelte/icons/arrow-left';
  import ChevronRight from 'lucide-svelte/icons/chevron-right';
  import { onDestroy } from 'svelte';
  import { currentView } from '$lib/stores';
  let avatarRequest = new AbortController();
  function resetAvatarRequest(_user: string, _view: string) {
    avatarRequest.abort();
    avatarRequest = new AbortController();
  }
  $: resetAvatarRequest($profile, $currentView);
  onDestroy(() => avatarRequest.abort());
  import { demoPortraitUrl } from '$lib/demoSidecar';
  import BrowserLink from '$components/BrowserLink.svelte';
  import Loader from 'lucide-svelte/icons/loader-circle';
  import Refresh from 'lucide-svelte/icons/refresh-cw';
  import Download from 'lucide-svelte/icons/download';
  import Search from 'lucide-svelte/icons/search';
  import Calendar from 'lucide-svelte/icons/calendar';
  import { labels } from '$lib/imageQueue';
  import { downloads, cache, avatarJobs, assets, fetchAvatar, details } from '$lib/morphe';
  import ArrowUp from 'lucide-svelte/icons/arrow-up';
  import ArrowDown from 'lucide-svelte/icons/arrow-down';
  import ArrowUpDown from 'lucide-svelte/icons/arrow-up-down';
  import { audienceLabel } from '$lib/morphe';
  export let standalone = false;
  const data = $explorerData!;
  $: me = observed.get((data.userName || $libraryOwner).toLowerCase()) || data.userName || $libraryOwner;
  let mine = false,
    search = '',
    query = '',
    from = '',
    to = '',
    kind = '',
    ascending = !data.enhanced,
    group = 'month',
    bucket = '',
    limit = 60;
  let layout: 'timeline' | 'log' = 'timeline';
  try { if (localStorage.getItem('studio-person-activity') === 'log') layout = 'log'; } catch {}
  function setLayout(value: typeof layout) {
    layout = value;
    try { localStorage.setItem('studio-person-activity', value); } catch {}
  }
  const intervals = ['Day', 'Week', 'Month', 'Year'] as const;
  type Interval = typeof intervals[number];
  let interval: Interval = 'Day';
  let collapsed = new Set<string>();
  let cardLimit = 20;
  let rowLimits: Record<string, number> = {};
  const pageSize = 30;
  const localDates = new Map<string | undefined, Intl.DateTimeFormat>();

  function periodKey(row: Interaction, unit: Interval) {
    const timeZone = row.memory.timezoneOverride || row.memory.timezone || undefined;
    let format = localDates.get(timeZone);
    if (!format) {
      format = new Intl.DateTimeFormat('sv-SE', { timeZone, year: 'numeric', month: '2-digit', day: '2-digit' });
      localDates.set(timeZone, format);
    }
    if (!Number.isFinite(row.time)) return 'Unknown';
    const day = format.format(row.time);
    if (unit === 'Year') return day.slice(0, 4);
    if (unit === 'Month') return day.slice(0, 7);
    if (unit === 'Day') return day;
    // Do calendar arithmetic on the local date so DST never shifts a week boundary.
    const monday = new Date(day);
    monday.setUTCDate(monday.getUTCDate() - (monday.getUTCDay() + 6) % 7);
    return monday.toISOString().slice(0, 10);
  }

  function groupedActivity(rows: Interaction[], unit: Interval) {
    const date = new Intl.DateTimeFormat(undefined, {
      timeZone: 'UTC', year: 'numeric', month: unit === 'Month' ? 'long' : 'short',
      day: unit === 'Month' ? undefined : 'numeric',
    });
    return groupBy(rows, row => periodKey(row, unit)).map(([key, items]) => {
      const label = key === 'Unknown' || unit === 'Year' ? key
        : (unit === 'Week' ? 'Week of ' : '') + date.format(new Date(key));
      const emojis = items.flatMap(row => 'emoji' in row.event ? [row.event.emoji] : []);
      const topEmojis = groupBy(emojis, value => value)
        .sort((a, b) => b[1].length - a[1].length).slice(0, 3);
      return {
        key, label, items, topEmojis, reactions: emojis.length, comments: items.length - emojis.length,
        posts: new Set(items.map(row => row.memory.id)).size,
        actors: [...new Set(items.map(row => row.user))],
      };
    });
  }

  // Preserve interaction order even when a later comment revisits an older post.
  function consecutivePosts(items: Interaction[]) {
    const runs: Interaction[][] = [];
    for (const row of items) {
      const last = runs.at(-1);
      if (last?.[0].memory.id === row.memory.id) last.push(row);
      else runs.push([row]);
    }
    return runs;
  }

  function responseDelay(ms: number) {
    if (ms < 86_400_000) return delay(ms);
    const days = Math.floor(ms / 86_400_000);
    const hours = Math.floor(ms / 3_600_000) % 24;
    return days.toLocaleString() + 'd' + (hours ? ' ' + hours + 'h' : '');
  }

  function previewMode(unit: Interval, individual: boolean) {
    if (individual && (unit === 'Day' || unit === 'Week')) return 'paired';
    if (individual ? unit === 'Month' : unit === 'Week') return 'strip';
    return 'shared';
  }
  $: preview = previewMode(interval, !!$profile);
  let highlightedPost = '';

  function toggleCard(key: string) {
    if (collapsed.has(key)) collapsed.delete(key);
    else collapsed.add(key);
    collapsed = new Set(collapsed);
  }

  const all = timeline(data.memories);
  const accounts = data.enhanced ? assets(data.enhanced).people : new Map<string,string>();
  const friends = friendDirectory(data.enhanced?.friends ?? data.friends);
  const friendOf = (user: string) => friends.get(user.toLowerCase());
  const observed = new Map<string,string>();
  for (const r of all) {
    const key = r.user.toLowerCase();
    if (!observed.has(key)) observed.set(key, r.user);
    r.user = observed.get(key)!;
  }
  const roster = [...new Set([...observed.values(), ...Array.from(friends, ([key,f]) => observed.get(key) || f.username)])];
  const exported = data.ownRealmojis ?? [];
  const dated = exported.filter((item): item is typeof item & { createdAt: string } => !!item.createdAt)
    .sort((a,b) => Date.parse(b.createdAt) - Date.parse(a.createdAt));
  const undated = exported.filter(item => !item.createdAt);
  const comments = data.ownComments ?? [];
  const hasPersonal = !!(exported.length || comments.length);
  const personalTab = 'My interactions';
  const ownerDates = [...dated.map(item => item.createdAt), ...comments.flatMap(c => c.postedAt ? [c.postedAt] : [])]
    .sort((a,b) => Date.parse(b)-Date.parse(a)).map(postedAt => ({event:{postedAt}}));
  let section = exported.length ? 'RealMojis' : 'Comments';
  let commentSearch = '';
  let commentLimit = 60;
  $: self = !!$profile && $profile === me;
  $: personal = tab === personalTab || (self && hasPersonal);
  $: personalSection = self && personal ? tab : section;
  $: personalInsights = personal && personalSection === 'Insights';
  $: dateRows = personal ? ownerDates : all.filter(r => $profile ? r.user === $profile : mine || r.user !== me);
  $: personalComments = comments.filter(c => (!from && !to) || !!c.postedAt &&
    (!from || c.postedAt.slice(0,10)>=from) && (!to || c.postedAt.slice(0,10)<=to));
  $: commentMatches = personalComments.filter(c => (c.text+' '+(c.postId || '')).toLowerCase().includes(commentSearch.trim().toLowerCase()));
  $: if (commentMatches) commentLimit = 60;
  const ownSections = ['Insights','RealMojis','Comments'];
  $: histogram = groupBy(dateRows, r => r.event.postedAt.slice(0,7))
    .map(([month, list]) => ({ month, count: list.length })).reverse();
  const options = (items: Record<string, string>) =>
    Object.entries(items).map(([value, label]) => ({ value, label }));
  const columns = [
    ['name','Person'], ['since','Friends since'], ['total','Total'], ['reactions','RealMojis'],
    ['comments','Comments'], ['posts','Memories'], ['first','First seen'], ['last','Last interaction'],
  ] as const;
  type Column = typeof columns[number][0];
  let order: Column = data.enhanced ? 'total' : 'name';
  function sortBy(key: Column) {
    ascending = key === order ? !ascending : key === 'name';
    order = key;
  }
  const types = options({ '': 'All activity', reactions: 'RealMojis', comments: 'Comments' });
  let photoDates = 'all';
  const photoDateOptions = options({ all: 'All photos', dated: 'Dated', undated: 'Undated' });
  function changePhotoDates(value: string) {
    if (value === 'undated') from = to = '';
    photoDates = value || 'all';
  }
  $: if ((from || to) && photoDates === 'undated') photoDates = 'all';
  let tab = '',
    datesOpen = false,
    emoji = 'all';
  $: tabs = standalone ? [personalTab] : $profile
    ? self && hasPersonal ? ownSections : data.enhanced ? ['Insights', 'Collection'] : ['Directory']
    : data.enhanced ? ['Directory','Insights'] : ['Directory', ...(hasPersonal ? [personalTab] : [])];
  $: if (!tabs.includes(tab)) tab = tabs[0];
  $: lifetime = summary(all.filter((r) => r.user === $profile));
  const covered = data.memories.filter((m) => m.social);
  const eligible = (user: string) => new Set(all.filter((r) => r.user !== user).map((r) => r.memory.id));
  $: active = mine ? new Set(all.map((r) => r.memory.id)) : eligible(me);
  $: inactive = covered.filter((m) => !active.has(m.id));
  const names = [...new Set(all.map((e) => e.user))].sort();

  let identityOpen = false,
    identityQuery = '';
  let unique = true;
  const matchesName = (n: string, q: string) =>
    [n, friendOf(n)?.name].join(' ').toLowerCase().includes(q.trim().replace(/^@/, '').toLowerCase());
  $: identities = names.filter((name) => matchesName(name, identityQuery));
  function identify(n: string) {
    chooseOwner(data.mediaBasePath, n);
    identityQuery = '';
    identityOpen = false;
  }
  function eventDate(r: Interaction, time: boolean) {
    const date = new Date(r.event.postedAt),
      timeZone = r.memory.timezoneOverride || r.memory.timezone || undefined;
    return time
      ? date.toLocaleTimeString(undefined, { hour: '2-digit', minute: '2-digit', timeZone })
      : date.toLocaleDateString(undefined, { day: 'numeric', month: 'short', year: 'numeric', timeZone });
  }
  const format = (n?: number) => (n === undefined ? '—' : new Date(n).toLocaleDateString());
  function groupKey(row: Interaction, by: string) {
    const { event, memory } = row;
    switch (by) {
      case 'year':
        return event.postedAt.slice(0,4);
      case 'emoji':
        return 'emoji' in event ? event.emoji : 'Comments';
      case 'hour':
        return event.postedAt.slice(11, 13) + ':00';
      case 'weekday':
        return ['Sun','Mon','Tue','Wed','Thu','Fri','Sat'][new Date(row.time).getUTCDay()];
      case 'place':
        return [memory.city, memory.country].filter(Boolean).join(', ') || 'Unknown';
      case 'type':
        return memory.social?.isMain == null ? 'Unknown' : memory.social.isMain ? 'Main' : 'Additional';
      case 'visibility':
        return memory.social?.visibility?.map(audienceLabel).join(', ') || 'Unknown';
      case 'late':
        return memory.isLate ? 'Late' : 'On time';
      case 'music':
        return memory.social?.music?.trim() || 'No music';
      case 'post':
        return memory.id;
      default:
        return event.postedAt.slice(0, 7);
    }
  }
  // Reset the breakdown before deriving rows and groups for the new profile.
  let displayedProfile = $profile;
  $: if (displayedProfile !== $profile) resetPerson($profile);
  function resetPerson(user: string) {
    displayedProfile = user;
    commentSearch = '';
    if (user === me || personal) from = to = '';
    // History restores the tab, filters and scroll position together with the profile.
    if (navigation.isRestoring()) return;
    tab = user && data.enhanced ? 'Insights' : 'Directory';
    kind = '';
    emoji = 'all';
    photoDates = 'all';
    unique = true;
    group = 'month';
    limit = 60;
    bucket = '';
    query = '';
    document.getElementById('people-scroll')?.scrollTo(0, 0);
  }
  $: owner = me;
  $: reactionsOnly = tab === 'Insights' && group === 'emoji';
  $: rows = all.filter(
    (r) =>
      (!$profile ? r.user !== owner || mine : r.user === $profile) &&
      (!from || r.event.postedAt.slice(0, 10) >= from) &&
      (!to || r.event.postedAt.slice(0, 10) <= to) &&
      (!reactionsOnly || 'emoji' in r.event) &&
      (!kind || (kind === 'comments' ? 'text' in r.event : 'emoji' in r.event)) &&
      (!query ||
        matchesName(r.user, query) ||
        ('emoji' in r.event && r.event.emoji.includes(query)) ||
        ('text' in r.event && r.event.text.toLowerCase().includes(query.toLowerCase()))),
  );
  // Reuse the ranking while switching breakdowns. A new event selection invalidates it.
  function breakdownFor(events: Interaction[]) {
    let rankedPosts: [string, Interaction[]][] | undefined;
    return (by: string) => {
      if (by === 'post' && rankedPosts) return rankedPosts;
      const result = groupBy(events, r => groupKey(r, by)).sort((a, b) =>
        ['month', 'year', 'hour'].includes(by) ? a[0].localeCompare(b[0]) : b[1].length - a[1].length,
      );
      if (by === 'post') rankedPosts = result;
      return result;
    };
  }
  $: breakdown = breakdownFor(rows);
  $: groups = breakdown(group);
  $: if (bucket && !groups.some(([key]) => key === bucket)) bucket = '';
  $: filtered = bucket ? rows.filter((e) => groupKey(e, group) === bucket) : rows;
  $: cards = tab === 'Insights' ? groupedActivity(filtered, interval) : [];
  $: if (cards) {
    collapsed = new Set(interval === 'Year' ? cards.map(card => card.key) : []);
    rowLimits = {};
    cardLimit = 20;
  }
  $: stats = summary(filtered);
  $: matchingPosts = [...new Map(filtered.map(r => [r.memory.id, r.memory])).values()];
  $: canMap = group === 'place' && bucket && bucket !== 'Unknown' && getLocatedMemories(matchingPosts).length > 0;
  $: selectionLabel = [
    !$profile && !mine && me && 'Incoming',
    $profile && '@' + $profile, kind === 'comments' ? 'Comments' : kind ? 'RealMojis' : '',
    query, (from || to) && (from || 'Start') + ' – ' + (to || 'Today'),
    group === 'post' && bucket ? matchingPosts[0]?.dateFormatted : bucket || (reactionsOnly && !kind ? 'RealMojis' : '')
  ].filter(Boolean).join(' · ') || (mine || !me ? 'All interactions' : 'Incoming interactions');

  function browse(posts: typeof matchingPosts, label: string, view: 'grid' | 'map' = 'grid') {
    resetFilters();
    $explorerFilter.activity = { label, ids: posts.map(m => m.id) };
    mapFocusMemory.set(null);
    activeExplorerView.set(view);
  }
  $: byUser = new Map(groupBy(filtered, r => r.user));
  $: users = data.enhanced && me && hasPersonal && !roster.includes(me) ? [me,...roster] : roster;
  $: people = users.filter(user => (mine || user !== me) && (!(from || to) || byUser.has(user) || (user === me && hasPersonal && (personalItems.length || personalComments.length))))
    .map(user => {
      const items = byUser.get(user) || [];
      if (user === me && hasPersonal) {
        const dates = ownerDates.filter(({event}) => (!from || event.postedAt.slice(0,10)>=from) && (!to || event.postedAt.slice(0,10)<=to));
        return { user, friend: undefined, total: personalItems.length + personalComments.length,
          reactions:personalItems.length, comments:personalComments.length, posts:undefined,
          first:dates.length ? Date.parse(dates[dates.length-1].event.postedAt) : undefined,
          last:dates.length ? Date.parse(dates[0].event.postedAt) : undefined };
      }
      return {user, friend: friendOf(user), total:items.length, ...summary(items)};
    })
    .sort((a, b) => {
      const tie = a.user.localeCompare(b.user);
      if (order === 'name') {
        return ((a.friend?.name || a.user).localeCompare(b.friend?.name || b.user) || tie) * (ascending ? 1 : -1);
      }
      const left = order === 'since' ? a.friend?.since : a[order];
      const right = order === 'since' ? b.friend?.since : b[order];
      if (left == null || right == null) return Number(left == null) - Number(right == null) || tie;
      return (left - right) * (ascending ? 1 : -1) || tie;
    });
  // A saved RealMoji can appear on multiple posts with the same image URL.
  type Entry = { key:object; memory?: Interaction['memory']; reaction: Reaction; path?: string | null };
  let collection: Entry[];
  $: personalItems = from || to
    ? dated.filter(item => (!from || item.createdAt.slice(0,10) >= from) && (!to || item.createdAt.slice(0,10) <= to))
    : [...dated, ...undated];
  $: collection = personal ? personalItems.map(item => ({
      key:item, path: item.path,
      reaction: { username: me || 'You', postedAt: item.createdAt ?? '', emoji: item.emoji, url: '' }
    }))
    : filtered.flatMap(row => 'emoji' in row.event ? [{ key:row, memory: row.memory, reaction: row.event }] : []);
  let gallery = false;
  let position = 0;
  $: current = shown[position];
  $: stripStart = Math.max(0, Math.min(position - 3, shown.length - 7));
  let saveRequest = new AbortController();
  let saveState = '';
  function resetDownload(_open: boolean, _index: number) {
    saveRequest.abort();
    saveRequest = new AbortController();
    saveState = '';
  }
  $: resetDownload(gallery, position);
  onDestroy(() => saveRequest.abort());
  async function downloadCurrent() {
    const { signal } = saveRequest;
    saveState = 'Saving…';
    try {
      const output = await saveRealmoji(current.reaction, signal, current.path);
      if (!signal.aborted) saveState = output ? 'Saved' : '';
    } catch (error) {
      if (!signal.aborted) saveState = typeof error === 'string' ? error : 'Could not save this RealMoji.';
    }
  }
  let lastScroll = -Infinity;
  function scrollGallery(event: WheelEvent) {
    if (event.ctrlKey || shown.length < 2) return;
    const delta = Math.abs(event.deltaX) > Math.abs(event.deltaY) ? event.deltaX : event.deltaY;
    if (!delta) return;
    event.preventDefault();
    if (event.timeStamp - lastScroll < 160) return;
    lastScroll = event.timeStamp;
    step(Math.sign(delta));
  }
  function step(delta: number) {
    position = (position + delta + shown.length) % shown.length;
  }
  function galleryKeys(event: KeyboardEvent) {
    if (!gallery || !shown.length) return;
    if (event.key === 'ArrowLeft') step(-1);
    if (event.key === 'ArrowRight') step(1);
  }
  $: byEmoji = emoji === 'all' ? collection : collection.filter(({ reaction }) => (reaction.emoji || 'unknown') === emoji);
  $: uses = personal && personalSection === 'RealMojis' && photoDates !== 'all'
    ? byEmoji.filter(({ reaction }) => Boolean(reaction.postedAt) === (photoDates === 'dated'))
    : byEmoji;
  $: distinct = personal ? [] : groupBy(uses, ({reaction}) =>
    reaction.emoji + '|' + ($cache[reaction.url] || reaction.url || (reaction.emoji === '⚡' ? reaction.postedAt : ''))
  ).map(([, entries]) => ({ ...entries[0], count: entries.length }));
  $: shown = unique && !personal ? distinct : uses.map(entry => ({ ...entry, count: 1 }));
  let selected = new Map<object, Entry>();
  let selecting = false, busy = false;
  let anchor: object | undefined;
  let collectionLimit = 60;
  // Downloading a friend’s image updates the cache, but must not reset the scroll window.
  $: resetWindow($profile, tab, personalSection, emoji, photoDates, unique, from, to);
  function resetWindow(..._filters: unknown[]) {
    collectionLimit = 60;
    anchor = undefined;
  }
  $: resetSelection($profile, personalSection, tab);
  function resetSelection(_user:string, _section:string, _tab:string) {
    busy = false;
    selected = new Map();
    selecting = false;
  }
  function toggleEntry(index:number, range:boolean) {
    if (busy) return;
    const item = shown[index];
    if (!item.path && !item.reaction.url) return;
    selecting = true;
    const start = range ? shown.findIndex(e => e.key===anchor) : -1;
    if (start>=0) {
      for (const e of shown.slice(Math.min(start,index),Math.max(start,index)+1)) {
        if (e.path || e.reaction.url) selected.set(e.key,e);
      }
    } else {
      if (selected.has(item.key)) selected.delete(item.key);
      else selected.set(item.key,item);
      anchor=item.key;
    }
    selected = new Map(selected);
  }
  function previewEntry(index:number) { position=index; gallery=true; }
  function inspect(memory: Interaction['memory'], reaction: Reaction) {
    details.set({ memory, tab: 'reaction-' + memory.social!.realmojis.indexOf(reaction) });
  }
  $: friend = friendOf($profile);
  const published = publication(data.memories);
  const responseBins = [['Under 5 min',0,5],['5–60 min',5,60],['1–24 hours',60,1440],['24 hours or more',1440,Infinity]] as const;
  $: firstResponses = groupBy(
    filtered.filter((r) => r.delay >= 0),
    (r) => r.memory.id,
  ).map(([, items]) => Math.min(...items.map((r) => r.delay)));
  $: firstMedian = median(firstResponses);
  import { memoryHeaderSettings } from '$lib/memoriesStore';
  import { safeInvoke as invokeHistory } from '$lib/tauri';
  $: avatarJob = $avatarJobs[$profile];
  $: checkingPhoto = avatarJob === 'Checking…';
  $: currentPhoto = data.demo ? undefined : $cache['@' + $profile];
  $: portraits = $profile && currentPhoto
    ? invokeHistory<{path:string;seen:number|null}[]>('profile_history', {username:$profile}).catch(() => [])
    : Promise.resolve([]);
  function openPost(memory: Interaction['memory']) {
    gallery = false;
    if (!$filteredMemories.some(item => item.id === memory.id)) resetFilters();
    openFeedAt(memory);
  }
</script>

<NavigationState name="people-tab" bind:value={tab} layer={false}/>
<NavigationState name="people-breakdown" bind:value={group} layer={false}/>
<NavigationState name="people-bucket" bind:value={bucket} layer={false}/>
<NavigationState name="people-kind" bind:value={kind} layer={false}/>
<NavigationState name="people-search" bind:value={query} layer={false} group="people-query"/>
<NavigationState name="people-from" bind:value={from} layer={false}/>
<NavigationState name="people-to" bind:value={to} layer={false}/>
<NavigationState name="people-mine" bind:value={mine} layer={false}/>
<div class="people" id="people-scroll" data-navigation-scroll="people">
  <div class="page">
    {#if standalone}
      <button class="back btn btn-secondary btn-sm" on:click={() => activeExplorerView.set('grid')}><ArrowLeft size={16} /> Back to memories</button>
      <h2>My interactions</h2>
    {:else if $profile}
      <button class="back btn btn-secondary btn-sm" on:click={() => profile.set('')}><ArrowLeft size={16} /> Back to All People</button>
      <div class="person">
        <ProfilePhoto user={$profile} size={92} own={$profile === me ? data.profilePictureDataUrl : data.demo ? demoPortraitUrl($profile) : undefined} />
        <div class="identity">
          {#if self}<h2>My interactions</h2>{:else if friend?.name}<h2>{friend.name}</h2>{/if}
          <svelte:element this={self || friend?.name ? 'p' : 'h2'} class="handle">
            {#if data.demo}@{$profile}{:else}<BrowserLink href={'https://bere.al/' + encodeURIComponent($profile)} label={'@' + $profile} />{/if}
          </svelte:element>
          {#if friend?.since}<p>Friends since {format(friend.since)}</p>{/if}
        </div>
        {#if data.enhanced && !data.demo && !self}<div class="avatarAction">
          <button
            class="btn btn-secondary btn-sm"
            disabled={$downloads.running}
            on:click={() => fetchAvatar($profile, accounts.get($profile), avatarRequest.signal)}
          >
            {#if checkingPhoto}
              <Loader class="animate-spin" size={14} /> Checking profile…
            {:else if avatarJob === 'no_photo'}
              <Refresh size={14} /> Check again
            {:else if currentPhoto}
              <Refresh size={14} /> Refresh photo
            {:else}
              <Download size={14} /> Download photo
            {/if}
          </button>
          <small role="status">
            {#if checkingPhoto}Looking for a public photo
            {:else if avatarJob === 'no_photo'}{currentPhoto ? 'No public photo found. Saved photo kept.' : 'No public profile photo available.'}
            {:else if avatarJob === 'No change'}Photo is up to date
            {:else if avatarJob === 'Saved'}Photo saved
            {:else if avatarJob}{labels[avatarJob] || avatarJob}{/if}
          </small>
        </div>{/if}
      </div>
      {#await portraits then photos}
        {#if photos?.length}
          <details class="history">
            <summary class="studio-disclosure">Previous profile photos · {photos.length}</summary>
            <div>{#each photos as photo}
              <figure><ProfilePhoto user={$profile} size={112} previous={photo.path}/>
                <figcaption>{photo.seen ? new Date(photo.seen).toLocaleDateString() : 'Earlier photo'}</figcaption></figure>
            {/each}</div>
          </details>
        {/if}
      {/await}
      {#if data.enhanced && !personal}<div class="dates">
        <span>First interaction <b>{format(lifetime.first)}</b></span><span
          >Most recent <b>{format(lifetime.last)}</b></span
        >
      </div>{/if}
    {:else}
      <div class="heading">
        <div>
          <h2>People</h2>
          <p>{people.length.toLocaleString()} people · {people.filter(p => p.friend).length.toLocaleString()} listed in the friend export{#if data.enhanced} · {stats.posts.toLocaleString()} memories with activity{/if}</p>
        </div>
        <div class="tools">
          {#if data.enhanced && me && hasPersonal}
            <button class="btn btn-secondary btn-sm" on:click={() => profile.set(me)}>
              <SocialAvatar user={me} size={24} own={data.profilePictureDataUrl}/> My profile
            </button>
          {/if}
          {#if data.enhanced && !data.userName}
            <button class="identify" on:click={() => (identityOpen = true)}
              >{#if me}<SocialAvatar user={me} size={25} /> @{me}{:else}<Search size={16} /> Find my profile{/if}<ChevronRight
                size={14}
              /></button
            >{/if}
          {#if data.enhanced && me && (observed.has(me.toLowerCase()) || hasPersonal)}<Toggle label="Include me" bind:checked={mine} accentColor="cyan" />{/if}
        </div>
      </div>
    {/if}
    {#if data.enhanced || standalone || hasPersonal && !$profile}<nav aria-label="People sections">
      {#each standalone ? [] : tabs as t}<button
          class:active={tab === t}
          aria-pressed={tab === t}
          on:click={() => {
            if (!self && (personal || t === personalTab)) from = to = '';
            tab = t;
            emoji = 'all';
            group = 'month';
            if (t === 'Collection' || t === 'Directory') kind = '';
            limit = 60;
            bucket = '';
            query = '';
          }}>{t}</button
        >{/each}
      {#if (personal ? ownerDates.length : data.enhanced)}<button class="date" on:click={() => (datesOpen = true)}
        ><Calendar size={15} />{from || to ? (from || 'Start') + ' – ' + (to || 'Today') : 'All dates'}</button
      >
      {#if from || to}<button aria-label="Clear dates" on:click={() => (from = to = '')}>×</button>{/if}
      {/if}
    </nav>{/if}
    {#if !standalone && !data.enhanced && $profile}
      <p class="empty">This archive contains friendship details. Link Morphe metadata to explore interactions.</p>
    {:else if tab === 'Directory'}
      <div class="controls">
        <label class="search"
          ><Search size={16} /><input type="search"
            placeholder="Find a person"
            aria-label="Search people"
            bind:value={search}
          /></label
        >
      </div>
      <div class="directory" class:friendsOnly={!data.enhanced}>
        <div class="row columns">
          {#each columns.slice(0, data.enhanced ? columns.length : 2) as [key,label]}
            <button on:click={() => sortBy(key)} class:sorted={order === key}
              aria-label={label + (order === key ? ascending ? ', ascending' : ', descending' : ', sort')}
              title={key === 'total' ? 'Total interactions' : 'Sort by ' + label}>
              {label}
              <svelte:component this={order !== key ? ArrowUpDown : ascending ? ArrowUp : ArrowDown} size={13} />
            </button>
          {/each}
          <span></span>
        </div>
        {#each people.filter(p => matchesName(p.user, search)) as p (p.user)}
          <button class="row" class:owner-row={p.user===me} disabled={!data.enhanced} on:click={() => profile.set(p.user)}>
            <div class="name">
              <SocialAvatar user={p.user} size={44} own={p.user === me ? data.profilePictureDataUrl : undefined} />
              <div>
                <strong class:handle={!p.friend?.name}>{p.friend?.name || '@' + p.user}{p.user===me ? ' (You)' : ''}</strong>
                <small>{p.user===me ? 'Your profile' : p.friend?.name ? '@' + p.user : p.friend ? 'In friend export' : 'Seen in activity'}</small>
              </div>
            </div>
            <span data-label="Friends since" class:listed={p.friend}>
              {p.friend ? p.friend.since !== undefined ? format(p.friend.since) : 'Listed' : '—'}
            </span>
            {#if data.enhanced}
              <span data-label="Total">{p.total.toLocaleString()}</span>
              <span data-label="RealMojis" class="reaction-count">{p.reactions.toLocaleString()}</span>
              <span data-label="Comments" class="comment-count">{p.comments.toLocaleString()}</span>
              <span data-label="Memories">{p.posts?.toLocaleString() ?? '—'}</span>
              <span data-label="First seen">{format(p.first)}</span>
              <span data-label="Last interaction">{format(p.last)}</span>
            {/if}
            {#if data.enhanced}<ChevronRight size={15} />{/if}
          </button>
        {:else}<p class="empty">No people match these filters.</p>{/each}
      </div>
    {:else if personal || tab === 'Collection'}
      {#if personal && !self}
        <div class="controls">
          {#if !standalone}<h3>My interactions</h3>{/if}
          <div class="modes" role="group" aria-label="My interactions view">
            {#each ownSections as mode}
              <button aria-pressed={section===mode} on:click={()=>{section=mode; emoji='all';}}>{mode}</button>
            {/each}
          </div>
        </div>
      {/if}
      {#if personalInsights}
        <PersonalActivity reactions={shown} comments={personalComments} open={previewEntry}/>
      {:else if personal && personalSection === 'Comments'}
        <div class="controls activity-controls">
          <label class="search"><Search size={16}/><input type="search" placeholder="Search comments or post IDs" aria-label="Search my comments" bind:value={commentSearch}/></label>
          <small>{commentMatches.length.toLocaleString()} comments</small>
        </div>
        {#if comments.some(c=>!c.postedAt)}<p>Comments without timestamps appear only with All dates selected.</p>{/if}
        <div class="own-comments">
          {#each commentMatches.slice(0,commentLimit) as comment}
            <article>
              <p>{comment.text}</p>
              <small>{comment.postedAt ? new Date(comment.postedAt).toLocaleString() : 'Date unavailable'}{comment.postId ? ' · Post ID ' + comment.postId : ''}</small>
            </article>
          {:else}<p class="empty">No comments in this selection.</p>{/each}
          {#if commentMatches.length>commentLimit}{#key commentLimit}<div use:loadMore={()=>commentLimit+=60}></div>{/key}{/if}
        </div>
      {:else}
      <div class="controls">
        <h3>RealMoji collection</h3>
        {#if personal}<small>{shown.length.toLocaleString()} RealMojis</small>{:else}
        <div class="modes">
          <button aria-pressed={unique} on:click={() => { unique = true; limit = 60; }}>Unique · {distinct.length}</button>
          <button aria-pressed={!unique} on:click={() => { unique = false; limit = 60; }}>Every use · {uses.length}</button>
        </div>{/if}
        {#if personal}
          <div class="pick photo-dates">
            <FilterSelect label="RealMoji date availability" value={photoDates}
              options={photoDateOptions} onValueChange={changePhotoDates}/>
          </div>
        {/if}
        <div class="pick">
          <FilterSelect
            label="Reaction type"
            bind:value={emoji}
            options={[
              { value: 'all', label: 'All reactions' },
              ...Array.from(new Set(collection.map(({ reaction }) => reaction.emoji))).map((v) => ({
                value: v || 'unknown',
                label: !v ? 'Unknown emoji' : v === '⚡' ? '⚡ Instant' : v,
              })),
            ]}
          />
        </div>
      </div>
      <RealmojiSelection entries={shown} bind:selected bind:selecting bind:busy blocked={gallery || datesOpen} demo={!!data.demo}/>
      <div class="collection">
        {#each shown.slice(0,collectionLimit) as { key, path, reaction, count }, index (key)}
          <article class:chosen={selected.has(key)}>
            <button class="reaction-preview" title={reaction.postedAt}
              aria-label={`${selecting ? 'Select' : 'Open'} RealMoji ${index+1}${reaction.postedAt ? ' · '+new Date(reaction.postedAt).toLocaleString() : ''}`}
              aria-pressed={selecting ? selected.has(key) : undefined} on:click={e => {
              if (selecting || e.ctrlKey || e.metaKey || e.shiftKey) toggleEntry(index,e.shiftKey);
              else previewEntry(index);
            }}>
              <SocialAvatar user={reaction.username} {reaction} localImage={path} size={94} />
              {#if personal && !reaction.postedAt}<strong>Date unavailable</strong><small>RealMoji photo</small>
              {:else if personal && !path}<strong>Image unavailable</strong><small>{format(Date.parse(reaction.postedAt))}</small>
              {:else if unique && count > 1}
                <strong>{count.toLocaleString() + ' uses'}</strong>
                <small>Last used {format(Date.parse(reaction.postedAt))}</small>
              {:else}
                <strong>{format(Date.parse(reaction.postedAt))}</strong>
                <small>{new Date(reaction.postedAt).toLocaleTimeString([], {hour:'2-digit', minute:'2-digit'})}</small>
              {/if}
            </button>
            <button class="select-entry" class:visible={selecting} aria-label={'Select RealMoji '+(index+1)}
              aria-pressed={selected.has(key)} disabled={busy || !(path || reaction.url)}
              on:click={e => toggleEntry(index,e.shiftKey)}>
              {#if selected.has(key)}<Check size={14}/>{/if}
            </button>
          </article>
        {:else}<p class="empty">No reactions in this selection.</p>{/each}
      </div>
      {#if shown.length > collectionLimit}{#key collectionLimit}<div use:loadMore={()=>collectionLimit+=60}></div>{/key}{/if}
      {/if}
    {:else}
      <div class="controls activity-controls">
        <div class="pick"><FilterSelect label="Interaction type" bind:value={kind} options={types} /></div>
        <label class="search"
          ><Search size={16} /><input type="search"
            placeholder="Search people, comments or emoji"
            aria-label="Search people, comments or emoji"
            bind:value={query}
          /></label
        >
        <button class="btn btn-secondary btn-sm clear-activity" disabled={!kind && !query && !bucket}
          on:click={() => (kind = query = bucket = '')}><RotateCcw size={14}/>Clear filters</button>
      </div>
      {#if tab === 'Insights'}
        <dl class="stats">
          {#each [['RealMojis', stats.reactions.toLocaleString()], ['Comments', stats.comments.toLocaleString()], ['Memories', stats.posts.toLocaleString()], ['Median response', stats.median === undefined ? '—' : responseDelay(stats.median)]] as metric}
            <div>
              <dt>{metric[0]}</dt>
              <dd>{metric[1]}</dd>
            </div>{/each}
        </dl>
      {/if}
      {#if tab === 'Insights'}
        <ActivityBreakdown individual={!!$profile} bind:group bind:bucket {groups} />
      {/if}
      {#if matchingPosts.length}
        <div class="browse">
          <button class="btn btn-primary btn-sm" on:click={() => browse(matchingPosts, selectionLabel)}>
            View {stats.posts.toLocaleString()} {stats.posts === 1 ? 'memory' : 'memories'} <ChevronRight size={15}/>
          </button>
          {#if canMap}
            <button class="btn btn-secondary btn-sm" on:click={() => browse(matchingPosts, selectionLabel, 'map')}>View on map</button>
          {/if}
        </div>
      {/if}
      {#if tab === 'Insights'}
        <section class="coverage">
          <h3>Response timing <small>{firstResponses.length.toLocaleString()} {firstResponses.length === 1 ? 'memory' : 'memories'} by first response</small></h3>
          {#if firstResponses.length}
            <div class="timing">
              {#each responseBins as [label,min,max]}
                {@const n = firstResponses.filter(ms => ms >= min*60000 && ms < max*60000).length}
                <div><span>{label}</span><b>{n.toLocaleString()}</b><div class="meter"><i style:width={100*n/firstResponses.length+'%'}></i></div></div>
              {/each}
            </div>
          {/if}
          <dl class="facts">
            <div>
              <dt>First response</dt>
              <dd>{firstMedian === undefined ? '—' : responseDelay(firstMedian)}</dd>
              <small>Median per memory</small>
            </div>
            <div>
              <dt>Instant reactions</dt>
              <dd>
                {stats.reactions
                  ? Math.round(
                      (1000 * filtered.filter((r) => 'emoji' in r.event && r.event.emoji === '⚡').length) /
                        stats.reactions,
                    ) /
                      10 +
                    '%'
                  : '—'}
              </dd>
              <small>Of all RealMojis</small>
            </div>
            <div>
              <dt>Interactions</dt>
              <dd>{stats.posts ? (filtered.length / stats.posts).toFixed(2) : '—'}</dd>
              <small>Per active memory</small>
            </div>
          </dl>
          {#if stats.excluded}<small
              >{stats.excluded.toLocaleString()} events before publication excluded from response times</small
            >{/if}
        </section>
        {#if !$profile}
        <section class="coverage">
            <h3>Library coverage <small>All dates</small></h3>
            <div class="coverageLine">
              <b>{covered.length ? ((100 * active.size) / covered.length).toFixed(1) : 0}%</b><span
                >with {mine || !me ? '' : 'incoming '}activity<small
                  >{active.size.toLocaleString()} of {covered.length.toLocaleString()} indexed memories</small
                ></span
              >
            </div>
            {#if inactive.length}
              {@const label = mine || !me ? 'Without activity' : 'Without incoming activity'}
              <button class="btn btn-secondary btn-sm" on:click={() => browse(inactive,label)}>
                {label} · {inactive.length.toLocaleString()} <ChevronRight size={15}/>
              </button>
            {/if}
            <div class="meter"><i style:width={(100 * active.size) / Math.max(1, covered.length) + '%'}></i></div>
            <dl class="facts">
              <div>
                <dt>Social data</dt>
                <dd>{published.covered.toLocaleString()} <em>/ {data.memories.length.toLocaleString()}</em></dd>
              </div>
              <div>
                <dt>Median publishing delay</dt>
                <dd>{published.median === undefined ? '—' : delay(published.median)}</dd>
              </div>
              <div>
                <dt>Unknown delay</dt>
                <dd>{published.unknown.toLocaleString()}</dd>
              </div>
            </dl>
        </section>
        {/if}
        <small>Filters use UTC. Activity times use each memory’s local time.</small>
      {/if}
      <div class="activity-heading">
        <h3>Activity <small>{filtered.length.toLocaleString()} interactions</small></h3>
        <div class="activity-controls">
          {#if layout === 'timeline'}
            <div class="interval" role="group" aria-label="Group activity by">
              {#each intervals as unit}
                <button type="button" aria-pressed={interval === unit} on:click={() => interval = unit}>{unit}</button>
              {/each}
            </div>
            <div class="bulk">
              <button class="btn btn-secondary btn-sm" disabled={collapsed.size === cards.length}
                on:click={() => collapsed = new Set(cards.map(card => card.key))}>Collapse all</button>
              <button class="btn btn-secondary btn-sm" disabled={!collapsed.size}
                on:click={() => collapsed = new Set()}>Expand all</button>
            </div>
          {/if}
          <div class="modes" role="group" aria-label="Activity layout">
            <button aria-pressed={layout === 'timeline'} on:click={() => setLayout('timeline')}>Timeline</button>
            <button aria-pressed={layout === 'log'} on:click={() => setLayout('log')}>Log</button>
          </div>
        </div>
      </div>
      {#snippet interaction(row: Interaction)}
        {@const comment = 'text' in row.event}
        {@const instant = 'emoji' in row.event && row.event.emoji === '⚡'}
        {@const elapsed = row.delay < 0 ? 'Before publication' : responseDelay(row.delay) + ' after posting'}
        <button type="button" class="event" class:highlighted={layout === 'timeline' && preview === 'strip' && highlightedPost === row.memory.id} on:click={() => openPost(row.memory)}>
          <SocialAvatar user={row.user} reaction={'emoji' in row.event ? row.event : undefined}
            showReactionMark={false} size={layout === 'log' ? 28 : 40} />
          {#if layout === 'timeline' && preview === 'paired'}
            <span class="post-preview"><MemoryMapThumbnail memory={row.memory}/></span>
          {/if}
          <span class="event-copy">
            <strong class="actor" title={'@'+row.user}>@{row.user}</strong>
            <span class="event-body">
              <span class="event-kind" class:comment class:instant>{comment ? 'Commented' : instant ? 'RealMoji' : 'Reacted'}</span>
              <span class="message">{'text' in row.event ? (layout === 'log' ? `“${row.event.text}”` : row.event.text) : row.event.emoji}</span>
            </span>
            <span class="memory-date">{layout === 'log' ? 'Post from ' : ''}{row.memory.dateFormatted}</span>
          </span>
          <time datetime={row.event.postedAt} title={stamp(row.event.postedAt, row.memory, $memoryHeaderSettings.showWeekdays)}>
            {layout === 'log' || interval !== 'Day' ? eventDate(row, false) + ' · ' : ''}{eventDate(row, true)}
            <small>{elapsed}</small>
          </time>
        </button>
      {/snippet}
      <div class="event-stack">
        {#key layout}
          <div class="events" class:paired={layout === 'timeline' && preview === 'paired'} class:timeline={layout === 'timeline'} class:log={layout === 'log'} class:card={layout === 'log'}
            in:fade={{duration: prefersReducedMotion.current ? 0 : 160}}
            out:fade={{duration: prefersReducedMotion.current ? 0 : 110}}>
            {#if !filtered.length}<p class="empty">No activity in this selection.</p>
            {:else if layout === 'timeline'}
              {#each cards.slice(0, cardLimit) as card (card.key)}
                {@const expanded = !collapsed.has(card.key)}
                {@const visible = rowLimits[card.key] ?? pageSize}
                <section class="day">
                  <h4>
                    <button class="summary-toggle" aria-expanded={expanded} on:click={() => toggleCard(card.key)}>
                      <span class="period"><ChevronRight size={15} />{card.label}</span>
                      <span class="counts">
                        <span>{card.reactions} {card.reactions === 1 ? 'RealMoji' : 'RealMojis'}</span>
                        <span>{card.comments} {card.comments === 1 ? 'comment' : 'comments'}</span>
                        <span>{card.posts} {card.posts === 1 ? 'post' : 'posts'}</span>
                      </span>
                      <span class="participants">
                        {#each card.topEmojis as [mark, uses]}<span>{mark} {uses.length}</span>{/each}
                        <span class="faces">
                          {#each card.actors.slice(0, 4) as user}<SocialAvatar {user} size={24} />{/each}
                        </span>
                        {#if card.actors.length > 4}+{card.actors.length - 4}{/if}
                      </span>
                    </button>
                  </h4>
                  {#if expanded}
                    {@const shown = card.items.slice(0, visible)}
                    {#if preview === 'shared'}
                      {#each consecutivePosts(shown) as run}
                        {@const first = run[0]}
                        <div class="post-run">
                          <div>{#each run as row}{@render interaction(row)}{/each}</div>
                          <button class="source-post" on:click={() => openPost(first.memory)} aria-label={'Open BeReal from '+first.memory.dateFormatted}>
                            <span class="post-preview"><MemoryMapThumbnail memory={first.memory}/></span>
                            <span><b>BeReal</b>{first.memory.dateFormatted}</span>
                          </button>
                        </div>
                      {/each}
                    {:else}
                      {#if preview === 'strip'}
                        <div class="post-strip">
                          {#each groupBy(shown, row => row.memory.id) as [id, entries] (id)}
                            {@const first = entries[0]}
                            <button class="post-preview" title={first.memory.dateFormatted + ' · ' + first.memory.timeFormatted}
                              aria-label={'Open BeReal from '+first.memory.dateFormatted+' at '+first.memory.timeFormatted}
                              on:mouseenter={() => highlightedPost = id} on:mouseleave={() => highlightedPost = ''}
                              on:focus={() => highlightedPost = id} on:blur={() => highlightedPost = ''}
                              on:click={() => openPost(first.memory)}>
                              <MemoryMapThumbnail memory={first.memory}/>
                            </button>
                          {/each}
                        </div>
                      {/if}
                      {#each shown as row}{@render interaction(row)}{/each}
                    {/if}
                    {#if card.items.length > visible}
                      {#key visible}<div use:loadMore={()=>rowLimits[card.key]=visible+pageSize}></div>{/key}
                    {/if}
                  {/if}
                </section>
              {/each}
            {:else}
              {#each filtered.slice(0, limit) as row}{@render interaction(row)}{/each}
            {/if}
          </div>
        {/key}
      </div>
      {#if layout === 'timeline' && cards.length > cardLimit}
        {#key cardLimit}<div use:loadMore={()=>cardLimit+=20}></div>{/key}
      {:else if layout === 'log' && filtered.length > limit}
        {#key limit}<div use:loadMore={()=>limit+=60}></div>{/key}
      {/if}
    {/if}
  </div>
</div>
<Modal bind:open={identityOpen} title="Find my profile" maxWidth="450px">
  <label class="search identity-search"
    ><Search size={16} /><input type="search"
      placeholder="Search name or @username"
      aria-label="Search profiles"
      bind:value={identityQuery}
      on:keydown={(e) => {
        if (e.key === 'Enter' && identities.length === 1) identify(identities[0]);
      }}
    /></label
  >
  <div class="identities">
    {#each identities as name}
      <button class="identity-row" aria-pressed={me === name} on:click={() => identify(name)}
        ><SocialAvatar user={name} size={38} /><span
          ><strong>{friendOf(name)?.name || '@' + name}</strong
          >{#if friendOf(name)?.name}<small>@{name}</small>{/if}</span
        >{#if me === name}<em>You</em>{/if}</button
      >
    {:else}<p class="empty">No matching profiles</p>{/each}
  </div>
  {#if me}<button class="btn btn-secondary btn-sm" on:click={() => identify('')}>Clear my selection</button>{/if}
</Modal>
<svelte:window on:keydown={galleryKeys} />
<Modal bind:open={gallery} title="RealMoji gallery" maxWidth="540px">
  {#if current}
    <div class="gallery" on:wheel|nonpassive={scrollGallery}>
      {#if !personal}<strong>@{current.reaction.username}</strong>{/if}
      <SocialAvatar user={current.reaction.username} reaction={current.reaction} localImage={current.path} size="min(320px, 55vw, 44vh)" />
      {#if personal && !current.path}<small>Image unavailable in this export</small>{/if}
      <strong>{current.reaction.postedAt ? new Date(current.reaction.postedAt).toLocaleString() : 'Date unavailable'}</strong>
      {#if shown.length > 1}
        <div class="reaction-strip" role="group" aria-label="Nearby RealMojis">
          {#each shown.slice(stripStart, stripStart+7) as item, i}
            <button aria-label={'RealMoji ' + (stripStart+i+1)} aria-current={position === stripStart+i}
              on:click={() => position = stripStart+i}>
              <SocialAvatar user={item.reaction.username} reaction={item.reaction} localImage={item.path} showReactionMark={false} size="min(9vw, 48px)" />
            </button>
          {/each}
        </div>
      {/if}
      <div class="gallery-actions">
      {#if !data.demo && (current.path || current.reaction.url)}
        <button class="btn btn-sm btn-accent-sky" aria-label="Download RealMoji"
          disabled={saveState === 'Saving…'} on:click={downloadCurrent}
          title={current.reaction.postedAt ? 'Save as JPEG with EXIF' : 'Save the original image without adding a date'}>
          <Download size={15}/>{saveState === 'Saving…' || saveState === 'Saved' ? saveState : current.reaction.postedAt ? 'Download RealMoji' : 'Download original'}
        </button>
      {/if}
      {#if current.memory}
        {@const source = current.memory}
        <button class="btn btn-secondary btn-sm view-post" on:click={() => openPost(source)}>View in feed</button>
        <button class="btn btn-secondary btn-sm post-details" on:click={() => {
          gallery = false;
          inspect(source, current.reaction);
        }}>View post details</button>
      {/if}
      </div>
      {#if saveState && !['Saving…','Saved'].includes(saveState)}<p role="alert">{saveState}</p>{/if}
    </div>
  {/if}
  <svelte:fragment slot="footer">
    <button class="btn btn-secondary btn-sm" disabled={shown.length < 2} on:click={() => step(-1)}>Previous</button>
    <span aria-live="polite">{position + 1} / {shown.length}</span>
    <button class="btn btn-secondary btn-sm" disabled={shown.length < 2} on:click={() => step(1)}>Next</button>
  </svelte:fragment>
</Modal>
<Modal bind:open={datesOpen} title="Filter by interaction date" maxWidth={histogram.length > 24 ? '1440px' : '1000px'}>
  {#if dateRows.length}
  <DateRangePicker activity
    title="Interactions by month · UTC"
    {histogram}
    minDate={dateRows.at(-1)?.event.postedAt.slice(0, 10) || ''}
    maxDate={dateRows[0]?.event.postedAt.slice(0, 10) || ''}
    bind:startDate={from}
    bind:endDate={to}
  />
  {#if personal && undated.length}<p class="date-count">{undated.length.toLocaleString()} photos without dates appear only with All dates selected.</p>{/if}
  <p class="date-count">{dateRows.filter(r => (!from || r.event.postedAt.slice(0,10) >= from) && (!to || r.event.postedAt.slice(0,10) <= to)).length.toLocaleString()} interactions in this range</p>
  {:else}<p>No interactions recorded.</p>{/if}
  <svelte:fragment slot="footer">
    <button class="btn btn-secondary" on:click={() => (from = to = '')}>All dates</button><button
      class="btn btn-primary"
      on:click={() => (datesOpen = false)}>Done</button
    >
  </svelte:fragment>
</Modal>

<style>
  .history { padding:12px 0; color:#c3d4e4; font-size:13px }
  .history summary { cursor:pointer }
  .history div { display:flex; gap:20px; padding:16px 4px; overflow-x:auto; text-align:center }
  .history figcaption { margin-top:8px }
  .people {
    height: 100%;
    width: 100%;
    overflow: auto;
    container-type: inline-size;
    color: var(--text-main);
    font-size: 14px;
    line-height: 1.45;
    font-variant-numeric: tabular-nums;
  }
  .page {
    max-width: 1320px;
    margin: auto;
    padding: 18px 24px 96px;
  }
  .heading,
  .person,
  .name,
  .tools,
  .controls,
  nav,
  .date,
  .back,
  .event,
  .search,
  .dates {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .heading,
  .person,
  .controls,
  nav,
  .dates,
  .tools {
    flex-wrap: wrap;
  }
  .heading,
  .person {
    padding: 8px 0 20px;
    gap: 20px;
  }
  .tools,
  .avatarAction,
  .date {
    margin-left: auto;
  }
  .tools {
    justify-content: flex-end;
  }
  .dates {
    gap: 12px 24px;
    color: var(--text-secondary);
    font-size: 13px;
    margin-bottom: 22px;
  }
  .dates b {
    margin-left: 5px;
    color: #e5e7ed;
    font-weight: 520;
  }
  .avatarAction {
    text-align: right;
  }
  .avatarAction small { display: block; min-height: 1.5em; margin-top: 5px; color: var(--text-secondary); font-size: 13px; }
  @media (prefers-reduced-motion: no-preference) {
    .avatarAction :global(.animate-spin) { animation: checking 1s linear infinite; }
  }
  @keyframes checking { to { transform: rotate(360deg); } }
  .identity {
    flex: 1;
    min-width: min(180px, 100%);
    overflow-wrap: anywhere;
  }
  h2 {
    font-size: clamp(23px, 3cqw, 30px);
    font-weight: 720;
    line-height: 1.18;
    letter-spacing: -0.035em;
  }
  .handle {
    color: #90d5fa;
    font-size: 15px;
  }
  h2.handle { font-size: 18px; letter-spacing: normal; overflow-wrap: anywhere; }
  .directory .name strong.handle { font-size: 14px; }
  h3 {
    font-size: 17px;
    font-weight: 660;
    margin: 15px 0;
  }
  h3 small {
    display: inline;
    margin-left: 6px;
    font-weight: 450;
  }
  p,
  small {
    color: #aeb0bd;
    font-size: 13px;
    margin-top: 4px;
  }
  small {
    display: block;
    font-size: 12px;
  }
  button:not(.btn),
  summary {
    cursor: pointer;
    color: inherit;
  }
  button:not(.btn):hover:not(:disabled),
  summary:hover,
  .back {
    color: #95deff;
  }
  .back {
    font-size: 13px;
    gap: 5px;
    margin-bottom: 14px;
  }
  nav {
    border-bottom: 1px solid var(--border-subtle);
    gap: 22px;
  }
  nav button {
    color: #adaeb9;
    padding: 12px 0;
    font-size: 13px;
    font-weight: 550;
    border-bottom: 2px solid transparent;
  }
  nav .active {
    color: #eeeef4;
    border-color: #82d0fa;
  }
  .date {
    gap: 6px;
  }
  .controls {
    margin: 18px 0;
    justify-content: space-between;
  }
  .search {
    padding: 8px 12px;
    gap: 9px;
    background: var(--bg-input);
    border: 1px solid var(--border-medium);
    border-radius: 8px;
    color: #a8aaba;
    width: min(340px, 100%);
    min-height: 38px;
  }
  .search:focus-within {
    border-color: #82d0fa;
  }
  input {
    color: white;
    outline: none;
    background: none;
    min-width: 0;
    width: 100%;
    font-size: 13px;
  }
  .pick {
    width: 180px;
  }
  .photo-dates { width:140px; margin-left:auto; }
  .activity-controls { justify-content:flex-start; }
  .activity-controls .search { flex:1; max-width:480px; }
  .clear-activity { margin-left:auto; min-height:38px; }
  .directory { border:1px solid var(--border-subtle); border-radius:var(--radius-lg); overflow:hidden; background:var(--bg-card); }
  .directory .row { font-size:13px; color:var(--text-secondary); }
  .directory .name strong { font-size:15px; color:var(--text-main); }
  .directory .listed { color:#abe3ce; }
  .directory .reaction-count, .directory .comment-count { font-size:15px; font-weight:650; color:#9cdbff; }
  .directory .comment-count { color:#cbb9ff; }
  .directory button.row:hover:enabled { background:#83cfff0e; }
  .directory button.row:focus-visible { outline:2px solid #83cfff; outline-offset:-2px; }
  .directory.friendsOnly .row { grid-template-columns:1fr 148px 16px; }
  .row {
    display: grid;
    align-items: center;
    width: 100%;
    grid-template-columns: minmax(156px, 2fr) 105px 54px repeat(3, minmax(86px, 1fr)) 90px 118px 16px;
    text-align: right;
    gap: 10px;
    padding: 11px 12px;
    border-bottom: 1px solid var(--border-subtle);
  }
  .row > :first-child {
    text-align: left;
  }
  .name > div,
  .name strong,
  .name small {
    display: block;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .row small {
    margin-top: 1px;
  }
  .directory .columns { font-size:12px; padding-block:6px; }
  .columns button {
    display:flex; align-items:center; justify-content:flex-end; gap:4px;
    padding-block:6px; border-radius:6px; font-weight:600; color:inherit;
  }
  .columns button:first-child { justify-content:flex-start; }
  .columns button :global(svg) { opacity:.5; flex:none; }
  .columns button:hover, .columns button.sorted { color:#9cdbff; }
  .columns button.sorted :global(svg) { opacity:1; }
  .columns {
    font-size: 12px;
    color: #aeb0bd;
    font-weight: 550;
    background: #15151b;
    border-radius: 8px;
  }
  .row:hover:not(.columns):not(:disabled),
  .event:hover,
  .collection button:hover {
    background: #19191f;
  }
  .stats {
    display: flex;
    gap: 18px 44px;
    justify-content:space-between;
    flex-wrap: wrap;
    margin: 24px 0 30px;
  }
  dt {
    font-size: 12px;
    color: #b2b4bf;
  }
  dd {
    font-weight: 620;
    font-size: 22px;
  }
  .directory .row:disabled { opacity:1; cursor:default; }
  .directory .row.owner-row { background:color-mix(in srgb, var(--status-info) 9%, var(--bg-card)); }
  .directory .owner-row .name strong { color:var(--status-info); }
  .own-comments { display:grid; gap:8px; margin-top:14px; }
  .own-comments article { padding:14px 18px; background:var(--bg-card); border:1px solid var(--border-medium); border-radius:var(--radius-lg); overflow-wrap:anywhere; }
  .own-comments article p { color:var(--text-main); margin:0; white-space:pre-wrap; font-size:14px; }
  .collection article { position:relative; content-visibility:auto; contain-intrinsic-size:auto 175px; }
  .collection article.chosen { border-color:var(--status-info); background:color-mix(in srgb,var(--status-info) 9%,var(--bg-card)); }
  .collection .select-entry { position:absolute; top:8px; left:8px; display:grid; place-items:center; width:22px; height:22px; border-radius:6px; background:var(--bg-input); border:1px solid var(--border-focus); opacity:0; }
  .collection article:hover .select-entry, .collection .select-entry:focus-visible, .collection .select-entry.visible { opacity:1; }
  .collection .chosen .select-entry { background:var(--status-info); color:var(--bg-main); }
  @media (hover:none) { .collection .select-entry { opacity:1; } }
  .gallery-actions, .reaction-strip { display:flex; align-items:center; justify-content:center; gap:8px; }
  .gallery-actions { flex-wrap:wrap; }
  .reaction-strip button { border-radius:50%; display:grid; padding:0; }
  .reaction-strip button[aria-current=true] { box-shadow:0 0 0 2px var(--status-info); }
  .gallery { display:grid; justify-items:center; gap:16px; text-align:center; }
  .collection {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
    gap: 20px 8px;
    padding: 4px 0 24px;
  }
  .collection article { background:var(--bg-card); border:1px solid var(--border-medium); border-radius:var(--radius-lg); overflow:hidden; }
  :is(.modes, .interval) { display:flex; align-items:center; gap:4px; font-size:12px; }
  :is(.modes, .interval) { background:var(--bg-input); padding:4px; border-radius:10px; }
  :is(.modes, .interval) button { display:flex; align-items:center; padding:8px 10px; border-radius:7px; font-weight:600; }
  :is(.modes, .interval) button[aria-pressed=true] { background:#80ccee22; color:#a9e1ff; }
  .collection strong { margin-top:14px; font-size:14px; }
  .collection .reaction-preview {
    display:flex; flex-direction:column; align-items:center; width:100%;
    padding: 12px 4px;
    border-radius: 12px;
  }
  .collection small { margin-top:4px; font-size:11px; }
  i {
    height: 8px;
    background: #80ccee;
    min-width: 3px;
    border-radius: 6px;
  }
  .people,
  .people button,
  .identities button,
  .identity-search input {
    font-family: var(--font-ui);
  }
  .people h2,
  .people h3,
  .people dd,
  .people time,
  .coverageLine b {
    font-family: var(--font-ui);
  }
  .people h3 {
    font-size: 20px;
    letter-spacing: -0.02em;
  }
  .people dd {
    font-size: 24px;
    line-height: 1.35;
    margin-top: 4px;
    color: #f3f6fb;
  }
  .stats {
    padding: 6px 0 20px;
    border-bottom: 1px solid #ffffff16;
    margin-bottom: 20px;
  }
  .identify,
  .identity-row,
  .coverageLine {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .identify {
    border: 1px solid #ffffff1c;
    background: #ffffff05;
    border-radius: 12px;
    padding: 10px 14px;
    font: 550 13px var(--font-ui);
  }
  .identify {
    color: #afdfff;
  }
  .identities {
    max-height: 48vh;
    overflow: auto;
    margin: 14px 0;
  }
  .identity-search {
    width: 100%;
  }
  .identity-row {
    width: 100%;
    padding: 9px;
    text-align: left;
    border-radius: 9px;
    font-size: 14px;
  }
  .identity-row:hover,
  .identity-row[aria-pressed='true'] {
    background: #85cffd12;
  }
  em {
    font: 500 12px var(--font-ui);
    color: #9edcff;
  }
  .identity-row em {
    margin-left: auto;
  }
  .coverage {
    padding: 1px 20px 20px;
    background: #13161c;
    border-radius: 15px;
    margin: 24px 0 12px;
  }
  .coverage h3 {
    margin: 20px 0 14px;
  }
  .facts {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 200px), 1fr));
    gap: 15px;
  }
  .facts {
    padding: 0 0 14px;
  }
  .coverageLine b {
    font-size: 32px;
    color: #8bdbff;
  }
  .meter {
    background: #303642;
    border-radius: 6px;
    margin: 12px 0 18px;
    overflow: hidden;
  }
  .meter i {
    display: block;
    background: #83d6f8;
    min-width: 0;
  }
  .browse { padding-block: 2px; align-items: center; display:flex; gap:10px; flex-wrap:wrap; margin:14px 0; }
  .timing { display:grid; grid-template-columns:repeat(auto-fit,minmax(min(100%,175px),1fr)); gap:8px 20px; color:var(--text-secondary); font-size:13px; }
  .timing b { float:right; color:var(--text-main); }
  .coverageLine { flex-wrap:wrap; margin-bottom:12px; }
  .date-count { margin-top:12px; color:var(--text-secondary); font:500 14px var(--font-ui); }
  .activity-heading { display:flex; align-items:center; justify-content:space-between; gap:10px; flex-wrap:wrap; margin:24px 0 12px; }
  .activity-heading h3 { margin:0; }
  .activity-controls { display:flex; flex-wrap:wrap; gap:10px; align-items:center; }
  .bulk { display:flex; gap:5px; flex-wrap:wrap; }
  .event-stack { display:grid; grid-template-columns:minmax(0,1fr); align-items:start; }
  .events { grid-area:1 / 1; min-width:0; margin-bottom:14px; font-size:14px; }
  .events .event { font-size:inherit; }
  @container (min-width: 820px) {
    .people .events { font-size:15px; }
    .events .summary-toggle { padding:13px 16px; font-size:15px; }
    .events.log .event { padding:12px 16px; }
    .events .event time, .events .memory-date { font-size:13px; }
  }
  .timeline { width:100%; font-size:14px; }
  .day { border:1px solid var(--border-subtle); border-radius:var(--radius-lg); }
  .day + .day { margin-top:12px; }
  .day h4 { position:sticky; top:0; z-index:2; margin:0; border-radius:inherit; background:var(--bg-card); }
  .summary-toggle, .period, .counts, .participants, .faces { display:flex; align-items:center; gap:8px; }
  .summary-toggle { width:100%; padding:10px 12px; gap:8px 16px; flex-wrap:wrap; color:var(--text-main); border-radius:inherit; font-size:14px; font-weight:600; }
  .summary-toggle:hover { background:var(--bg-card-hover); }
  .summary-toggle[aria-expanded=true] .period :global(svg) { transform:rotate(90deg); }
  .participants, .counts { font-size:var(--type-support); font-weight:500; color:var(--text-secondary); flex-wrap:wrap; }
  .participants { margin-left:auto; }
  .faces { gap:0; }
  .faces :global(.portrait + .portrait) { margin-left:-5px; }
  .events .event { position:relative; display:grid; width:100%; text-align:left; gap:6px 10px; padding:12px; }
  .event > :global(.portrait) { grid-area:avatar; }
  .timeline .event {
    align-items:start;
    grid-template-columns:40px minmax(0,1fr) auto;
    grid-template-areas:'avatar content time';
  }
  .timeline .day .event:not(:last-child)::after { content:''; position:absolute; top:52px; bottom:-12px; left:31px; width:1px; background:var(--border-medium); }
  .post-preview {
    display:block; width:33px; aspect-ratio:3/4; border-radius:6px; flex:none;
    --map-thumbnail-pip-radius:3px; --map-thumbnail-pip-border:1px;
    box-shadow:0 0 0 1px var(--border-medium);
  }
  .timeline.paired .event { grid-template-columns:68px minmax(0,1fr) auto; align-items:center; }
  .paired .event .post-preview { grid-area:avatar; margin-left:30px; }
  .paired .event > :global(.portrait) { z-index:1; box-shadow:0 0 0 3px var(--bg-main); }
  .post-run { display:grid; grid-template-columns:minmax(0,1fr) 195px; align-items:center; }
  .post-run + .post-run { border-top:1px solid var(--border-subtle); }
  .source-post {
    display:flex; gap:10px; align-items:center; padding:0 12px; margin:8px 0;
    text-align:left; color:var(--text-secondary); font:500 12px/1.5 var(--font-ui);
    border-left:1px solid var(--border-medium);
  }
  .source-post span:last-child { color:var(--text-secondary); font-weight:500; }
  .source-post b { display:block; color:var(--text-main); }
  .source-post .post-preview { width:42px; }
  .source-post:hover b { color:#95d9ff; }
  .post-run .event .memory-date { display:none; }
  .post-run .event { align-items:center; }
  .post-strip { display:flex; gap:9px; overflow-x:auto; padding:10px 14px; border-bottom:1px solid var(--border-subtle); }
  .post-strip button:hover,.post-strip button:focus-visible { outline:2px solid #95d9ff; }
  .highlighted { background:#82cfff12; }
  @container (max-width:720px) {
    .post-run { grid-template-columns:minmax(0,1fr) 68px; }
    .source-post span:last-child { display:none; }
    .post-run .event .memory-date { display:block; }
  }
  .timeline .event-copy { grid-area:content; line-height:1.5; overflow-wrap:anywhere; }
  .timeline .memory-date { display:block; margin-top:2px; }
  .actor { color:var(--text-main); }
  .event-kind { color:#c4b5fd; font-weight:600; font-size:var(--type-support); }
  .event-kind.comment { color:#7dd3fc; }
  .message { overflow-wrap:anywhere; color:var(--text-main); }
  .memory-date { grid-area:date; color:var(--text-secondary); font-size:12px; }
  .event time { grid-area:time; text-align:right; font-variant-numeric:tabular-nums; font-weight:500; }
  .event time small { display:block; margin-top:3px; font:400 12px var(--font-ui); color:var(--text-secondary); }
  .events.log { background:var(--bg-card); border:1px solid var(--border-subtle); border-radius:var(--radius-lg); padding:0; overflow:hidden; }
  .log .event {
    padding:9px 12px;
    gap:10px;
    align-items:center;
    grid-template-columns:28px minmax(0,1fr) auto;
    grid-template-areas:'avatar content time';
  }
  .log .event-copy { grid-area:content; min-width:0; line-height:1.5; }
  .log .event-body { margin-left:3px; }
  .log .event-kind:not(.instant) { text-transform:lowercase; }
  .log .memory-date { display:block; }
  .log .event-copy, .memory-date { min-width:0; white-space:nowrap; text-overflow:ellipsis; overflow:hidden; }
  .log .event + .event { border-top:1px solid var(--border-subtle); }
  .log time { font-size:12px; }
  @container (max-width:540px) {
    .log .event { grid-template-columns:28px minmax(0,1fr); grid-template-areas:'avatar content' '. time'; row-gap:3px; }
    .log time { text-align:left; }
    .log time small { display:inline; }
    .log time small::before { content:' · '; }
  }
  .empty {
    padding: 30px 0;
    text-align: center;
  }
  @container (max-width:980px) {
    .directory .columns { display:flex; flex-wrap:wrap; gap:4px; }
    .columns button { padding:7px; background:var(--bg-input); }
    .directory button.row, .directory.friendsOnly button.row {
      grid-template-columns:repeat(3,minmax(0,1fr)); gap:14px; text-align:left; padding:16px;
      position:relative;
    }
    .row .name { grid-column:1/-1; padding-right:20px; }
    .row > :global(svg) { position:absolute; right:16px; top:30px; }
    .row [data-label]::before { content:attr(data-label); display:block; color:var(--text-secondary); font-size:11px; font-weight:500; margin-bottom:4px; }
  }
  @container (max-width:760px) {
    .page {
      padding-inline: 6px;
    }
    .controls {
      gap: 8px;
    }
    .search {
      flex: 1;
      min-width: 170px;
    }
    .avatarAction {
      margin: 0;
    }
    .date {
      margin: 0;
    }
  }
</style>
