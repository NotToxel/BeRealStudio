<script lang="ts">
  import CircleCheck from "lucide-svelte/icons/circle-check";
  import { experimentalMorpheImport, details, profile } from '$lib/morphe';
  import { libraries, refreshLibraries, resolveLibrary, inspectLibrary, stage,report,finished } from '$lib/libraryManager';
  import {setting,downloads} from '$lib/morphe';
  import Modal from '$components/Modal.svelte';
  import Trash from 'lucide-svelte/icons/trash-2';
  import {isTauri,safeInvoke, showInFolder} from '$lib/tauri';
  import EnhancedImport from '$components/memories/EnhancedImport.svelte';
  import People from '$components/memories/People.svelte';
  import SocialDetail from '$components/memories/SocialDetail.svelte';
  import Users from 'lucide-svelte/icons/users';
  import NavigationState from '$components/NavigationState.svelte';
  import { onMount } from 'svelte';
  import {
    explorerData,
    isLoadingMemories,
    leaveMemoriesLoad,
    memoriesLoadError,
    activeExplorerView,
    activeFilterCount,
    mapFocusMemory,
    activeFeedMemory,
    loadMemories,
  } from '$lib/memoriesStore';
  import { lastScannedArchivePath, activityHistory, toolkitConfig } from '$lib/stores';
  import { pickFile, pickFolder } from '$lib/tauri';
  import MemoriesGrid from '$components/memories/MemoriesGrid.svelte';
  import CalendarGrid from '$components/memories/CalendarGrid.svelte';
  import MemoryFilterBar from '$components/memories/MemoryFilterBar.svelte';
  import MapLoadStatus from '$components/memories/MapLoadStatus.svelte';
  import PerspectiveSwitcher from '$components/memories/PerspectiveSwitcher.svelte';
  import TravelTimezoneReview from '$components/memories/TravelTimezoneReview.svelte';

  import Images from 'lucide-svelte/icons/images';
  import Calendar from 'lucide-svelte/icons/calendar';
  import Map from 'lucide-svelte/icons/map';
  import FolderOpen from 'lucide-svelte/icons/folder-open';
  import AlertTriangle from 'lucide-svelte/icons/triangle-alert';
  import RefreshCw from 'lucide-svelte/icons/refresh-cw';
  import Sparkles from 'lucide-svelte/icons/sparkles';
  import ViewLoading from '$components/ViewLoading.svelte';
  import ArrowRight from 'lucide-svelte/icons/arrow-right';
  import FileCode from 'lucide-svelte/icons/file-code';
  import ChevronDown from 'lucide-svelte/icons/chevron-down';
  import X from 'lucide-svelte/icons/circle-x';
  import { isDemoExplicitlyRequested, loadDemoExplorer } from '$lib/devMode';
  import { activePhotoArchive, orientationReviewOpen, orientationEditor } from '$lib/photoEdits';
  import Scan from 'lucide-svelte/icons/scan';
  import ListChecks from 'lucide-svelte/icons/list-checks';
  import Clock from 'lucide-svelte/icons/clock';
  import { inferHomeTimezone, suggestTravelTimezones } from '$lib/memoryTimezones';
  import { getSystemTimezone } from '$lib/timezones';

  $: activePhotoArchive.set($lastScannedArchivePath || 'demo');

  let selectedPathInput = $lastScannedArchivePath || $toolkitConfig.inputPath || '';
  let MemoriesMapComponent: typeof import('$components/memories/MemoriesMap.svelte').default | null = null;
  let mapModuleLoading = false;
  let mapModuleFailed = false;
  let isArchiveMenuOpen = false;
  let isReviewMenuOpen = false;
  $: if (!isArchiveMenuOpen) findSource = '';
  let calendarFiltersOpen = false;
  let travelTimezoneOpen = false;

  $: archiveMemories = $explorerData?.memories ?? [];
  $: homeTimezone = inferHomeTimezone(archiveMemories, $toolkitConfig.fallbackTimezone || getSystemTimezone());
  $: travelSuggestions = suggestTravelTimezones(archiveMemories, homeTimezone);

  function closeArchiveMenu() {
    isArchiveMenuOpen = false;
  }

  async function handlePickNewZip() {
    closeArchiveMenu();
    try {
      const selected = await pickFile('Select BeReal Archive (.zip)', ['zip']);
      if (selected) {
        await handleLoadArchive(selected);
      }
    } catch (e) {
      console.error('Failed to pick archive ZIP', e);
    }
  }

  async function handlePickNewFolder() {
    closeArchiveMenu();
    try {
      const selected = await pickFolder('Select export or metadata folder');
      if (selected) {
        await handleLoadArchive(selected);
      }
    } catch (e) {
      console.error('Failed to pick archive folder', e);
    }
  }

  function handleDisconnectArchive() {
    closeArchiveMenu();
    activeExplorerView.set("grid");
    details.set(null);
    memoriesLoadError.set(null);
    explorerData.set(null);
    lastScannedArchivePath.set('');
  }

  function sourceName(path: string) {
    if (/[/\\]enhanced[/\\][a-f0-9]{64}$/i.test(path)) return 'Morphe library';
    const name = path.split(/[\\/]/).filter(Boolean).at(-1);
    if (name && name.length <= 32 && !/[a-z0-9_-]{24}/i.test(name)) return name;
    return /\.zip$/i.test(path) ? 'BeReal ZIP' : 'BeReal folder';
  }

  import { friendDirectory } from '$lib/interactionStats';
  $: library = $explorerData?.enhanced;
  $: hasPeople = library ? $experimentalMorpheImport : friendDirectory($explorerData?.friends).size > 0;
  $: activePath = $explorerData ? $lastScannedArchivePath : '';
  $: history = $activityHistory.filter(item => !item.id.startsWith('demo_') && ['success','warning'].includes(item.status));
  $: archives = history.filter(item => item.type === 'archive');
  $: links = $experimentalMorpheImport ? $libraries : [];

  $: sources = [...new Set([activePath,...links.map(l=>l.path),$toolkitConfig.inputPath,...archives.map(item=>item.inputPath)])]
    .filter(path => path && (sourceName(path)!=='Morphe library' || links.some(l=>l.path===path)) && !links.some(l=>l.original===path && path!==activePath));
  let removing='', removeOpen=false, removeError='', deleting=false, findSource='';
  let removedNotice = '';
  $: targetLink = links.find(l => l.path === removing);
  $: removeBlocked = $stage || $report || $finished || $downloads.running;
  function requestRemove(path:string){
    closeArchiveMenu();
    removing=path;
    removeError=removedNotice='';
    removeOpen=true;
  }
  async function removeLocal(){
    if(!removing||deleting||removeBlocked)return;
    deleting=true;
    const path=removing;
    const original=links.find(l=>l.path===path)?.original;
    try{
      await safeInvoke('remove_studio_archive',{path});
      if(path===activePath || path===$lastScannedArchivePath)handleDisconnectArchive();
      const remove=(v:string)=>v===path||v===original;
      activityHistory.update(items=>items.filter(item=>item.type!=='archive'||!remove(item.inputPath)));
      if(remove($toolkitConfig.inputPath)) $toolkitConfig.inputPath='';
      if(remove(selectedPathInput))selectedPathInput='';
      localStorage.removeItem('bereal-owner-'+path);
      libraries.update(list=>list.filter(l=>l.path!==path));
      removedNotice = sourceName(targetLink?.original || targetLink?.folder || path);
      removeOpen=false;
      findSource='';
    }catch(e){removeError=String(e)}finally{deleting=false}
  }
  $: outputs = [...new Set(history.filter(item => item.type !== 'archive').map(item => item.outputPath).filter(Boolean))].slice(0, 3);
  let outputError = '';

  async function reveal(path: string) {
    outputError = '';
    try {
      await showInFolder(path);
      closeArchiveMenu();
    } catch {
      outputError = 'Could not find this export. It may have moved.';
    }
  }

  function showMap() {
    mapFocusMemory.set(null);
    activeExplorerView.set('map');
  }

  async function loadMapView() {
    if (MemoriesMapComponent || mapModuleLoading) return;
    mapModuleLoading = true;
    mapModuleFailed = false;
    try {
      const module = await import('$components/memories/MemoriesMap.svelte');
      MemoriesMapComponent = module.default;
    } catch {
      mapModuleFailed = true;
    } finally {
      mapModuleLoading = false;
    }
  }

  $: if ($explorerData && $activeExplorerView === 'map') void loadMapView();

  // Measure after Svelte updates the selected button. ResizeObserver also
  // handles changes to the labels, window width and loaded fonts.
  function trackSelection(nav: HTMLElement) {
    function align() {
      const selected = nav.querySelector<HTMLElement>('.segment-btn.active');
      if (!selected || !selected.offsetWidth) return;
      nav.style.setProperty('--pill-x', selected.offsetLeft + 'px');
      nav.style.setProperty('--pill-width', selected.offsetWidth + 'px');
      nav.style.setProperty('--pill-height', selected.offsetHeight + 'px');
    }
    const observer = new ResizeObserver(align);
    observer.observe(nav);
    const changes = new MutationObserver(align);
    changes.observe(nav, { subtree: true, attributes: true, attributeFilter: ['class'], childList: true });
    align();
    return { destroy() { observer.disconnect(); changes.disconnect(); } };
  }

  let restoringArchive = !isDemoExplicitlyRequested() && !!$lastScannedArchivePath && !$explorerData;
  $: opening = restoringArchive || $isLoadingMemories;

  onMount(() => {
    if (isDemoExplicitlyRequested()) {
      return;
    }
    let mounted=true;
    void (async()=>{
      if(isTauri()) await setting().catch(()=>{});
      if(!mounted)return;
      if ($lastScannedArchivePath && !$explorerData && !$isLoadingMemories) {
        await handleLoadArchive($lastScannedArchivePath, false);
      }else if($experimentalMorpheImport)await refreshLibraries().catch(e=>outputError=String(e));
    })().finally(() => { restoringArchive = false; });
    return ()=>{mounted=false};
  });

  async function handleLoadArchive(path: string, recordImport = true) {
    if (!path.trim() || $isLoadingMemories) return;
    const target = path.trim();
    selectedPathInput = target;
    try {
      if ($experimentalMorpheImport){
        const list=await refreshLibraries();
        const saved=resolveLibrary(target,list);
        if(saved){await loadMemories(saved.path,recordImport);return;}
      }
      if ($experimentalMorpheImport && await safeInvoke<boolean>('is_morphe_folder', { folder: target })) {
        await inspectLibrary(false, target);
        return;
      }
      await loadMemories(target, recordImport);
    } catch (error) {
      memoriesLoadError.set(String(error));
    }
  }
  function fitHeaderMenu(menu: HTMLElement) {
    const anchor = menu.parentElement!;
    const view = menu.closest('.memories-view-container')!;
    function fit() {
      const bounds = view.getBoundingClientRect();
      const button = anchor.getBoundingClientRect();
      const left = Math.max(0, bounds.left) + 8;
      const right = Math.min(window.innerWidth, bounds.right) - 8;
      menu.style.maxWidth = Math.max(0, right - left) + 'px';
      const edge = Math.min(right, Math.max(button.right, left + menu.offsetWidth));
      menu.style.right = (button.right - edge) + 'px';
      const space = Math.min(window.innerHeight, bounds.bottom) - button.bottom - 16;
      menu.style.maxHeight = Math.max(0, Math.min(680, space)) + 'px';
    }
    const observer = new ResizeObserver(fit);
    observer.observe(view);
    observer.observe(anchor);
    observer.observe(anchor.closest('.view-header-bar')!);
    window.addEventListener('resize', fit);
    fit();
    return { destroy() {
      observer.disconnect();
      window.removeEventListener('resize', fit);
    }};
  }
</script>

{#snippet recent()}
        {#if sources.length}
          <div class="source-library">
          <div class="library-title">Your archives <small>{sources.length}</small></div>
          {#if sources.length>4}<input class="find-source" placeholder="Search archives" aria-label="Search archives" bind:value={findSource}/>{/if}
          {#each sources.filter(path=>[path,links.find(l=>l.path===path)?.original,links.find(l=>l.path===path)?.folder].join(' ').toLowerCase().includes(findSource.toLowerCase())) as path}
            {@const record = archives.find(item => item.inputPath === path)}
            {@const link=links.find(l=>l.path===path)}
            {@const label=sourceName(link?.original||link?.folder||path)}
            <div class="source-row" class:current={path===activePath}>
            <button disabled={path===activePath||deleting} class="source-open" title={link?[link.original,link.folder].filter(Boolean).join(' + '):path} on:click={() => {closeArchiveMenu();handleLoadArchive(path)}}>
              {#if path===activePath}<CircleCheck size={17}/>{:else}<FolderOpen size={17}/>{/if}
              <span><b>{label}</b>
              <small>{link?.original?'Linked to '+sourceName(link.folder):link?'Morphe metadata':path.toLowerCase().endsWith('.zip')?'ZIP archive':'Folder'}{#if link||record} · {(link?.total||record?.memoriesCount||0).toLocaleString()} memories{/if}</small>
              <small class="source-path">{link?.original||link?.folder||path}</small></span>
              <span class="opened">{path===activePath ? 'Current' : 'Open'}</span>
            </button>
            <button class="remove-source" aria-label={'Remove '+label+' from Studio'} disabled={deleting} title="Remove from Studio…" on:click={()=>requestRemove(path)}><Trash size={15}/></button>
            </div>
          {:else}<p>No matching archives</p>{/each}
          </div>
        {/if}
        {#if outputs.length}
          <span class="dropdown-label">Recent exports · Show in folder</span>
          {#each outputs as path}
            <button class="archive-dropdown-item" title={path} on:click={() => reveal(path)}>
              <ArrowRight size={14} /><span class="item-title">{path.split(/[\\/]/).pop() || path}</span>
            </button>
          {/each}
          {#if outputError}<span role="alert">{outputError}</span>{/if}
        {/if}
{/snippet}

<Modal bind:open={removeOpen} title="Remove from Studio?" maxWidth="460px">
 <div class="remove-copy">
 <strong>{sourceName(links.find(l=>l.path===removing)?.original||links.find(l=>l.path===removing)?.folder||removing)}</strong>
 <p class="target">{targetLink?.original || targetLink?.folder || removing}</p>
 {#if targetLink?.original}<p class="target">Metadata · {targetLink.folder}</p>{/if}
 <p>{removing === activePath ? 'Close this archive and remove' : 'Remove'} its entry from Studio and the recent archives list.</p>
 {#if targetLink}<p>Studio will delete its local metadata index. Reimport the metadata folder to rebuild it.</p>{/if}
 {#if (targetLink?.original || removing).toLowerCase().endsWith('.zip')}<p>Studio will delete the extracted ZIP cache if no other linked library uses it.</p>{/if}
 <p>Your original files, exports, offline images and profile photo history will stay on disk.</p>
 {#if removeBlocked}<p role="alert">Finish or dismiss the current import or image download before removing an archive.</p>{/if}
 {#if removeError}<p role="alert">{removeError}</p>{/if}
 <footer><button class="btn btn-secondary" disabled={deleting} on:click={()=>removeOpen=false}>Cancel</button><button class="btn btn-danger" disabled={deleting || !!removeBlocked} on:click={removeLocal}>{deleting?'Removing…':'Remove from Studio'}</button></footer>
 </div>
</Modal>
<NavigationState record={false} name="archive-menu" bind:value={isArchiveMenuOpen} initial={false} layer={true} />
<NavigationState record={false} name="review-menu" bind:value={isReviewMenuOpen} initial={false} layer={true} />

<div class="memories-view-container" inert={!!$activeFeedMemory} class:calendar-active={$activeExplorerView === 'calendar'}>
  {#if removedNotice}
    <div class="removed">
      <CircleCheck size={20} />
      <div role="status"><strong>{removedNotice} removed from BeReal Studio</strong>
        <span>Your original files are still on disk.</span>
      </div>
      <button class="btn btn-secondary btn-sm" on:click={() => removedNotice = ''}>Dismiss</button>
    </div>
  {/if}
  <!-- Sticky Top Header & Filter Controls (Remains visible and accessible on scroll) -->
  <div class="memories-sticky-header" class:opening>
    {#if $explorerData}
    <div class="view-header-bar">
      <div class="header-left">
        <h1>Memories Explorer</h1>

        <!-- Segmented View Tabs -->
        <nav class="segmented-view-picker" aria-label="Memories views" use:trackSelection>
          <button
            type="button"
            class="segment-btn"
            class:active={$activeExplorerView === 'grid'} aria-pressed={$activeExplorerView === 'grid'}
            on:click={() => activeExplorerView.set('grid')}
          >
            <Images size={14} />
            <span>Memories</span>
          </button>

          <button
            type="button"
            class="segment-btn"
            class:active={$activeExplorerView === 'calendar'} aria-pressed={$activeExplorerView === 'calendar'}
            on:click={() => activeExplorerView.set('calendar')}
          >
            <Calendar size={14} />
            <span>Calendar</span>
          </button>
          <button
            type="button"
            class="segment-btn"
            class:active={$activeExplorerView === 'map'} aria-pressed={$activeExplorerView === 'map'}
            on:click={showMap}
          >
            <Map size={14} />
            <span>Map</span>
          </button>
          {#if hasPeople}
            <button type="button" class="segment-btn" class:active={$activeExplorerView==='people'} aria-pressed={$activeExplorerView==='people'} on:click={()=>{profile.set('');activeExplorerView.set('people')}}><Users size={14}/> People</button>
          {/if}
        </nav>
      </div>

      <div class="header-right">
        {#if $explorerData && !$isLoadingMemories && $activeExplorerView === 'calendar'}
          <button
            type="button"
            class="btn btn-secondary btn-sm compact-calendar-filters"
            aria-expanded={calendarFiltersOpen}
            aria-controls="explorer-filters"
            on:click={() => (calendarFiltersOpen = !calendarFiltersOpen)}
          >Filters{#if $activeFilterCount} ({$activeFilterCount}){/if}</button>
        {/if}
        {#if $explorerData}
          <div class="archive-menu-container">
            <button type="button" class="btn btn-secondary btn-sm review-trigger" class:is-active={isReviewMenuOpen}
              aria-expanded={isReviewMenuOpen} on:click={() => { closeArchiveMenu(); isReviewMenuOpen = !isReviewMenuOpen; }}>
              <ListChecks size={15}/>Review
              {#if travelSuggestions.length}<span class="review-count">{travelSuggestions.length}</span>{/if}
              <ChevronDown size={11} class="chevron-icon {isReviewMenuOpen ? 'rotate-180' : ''}" />
            </button>
            {#if isReviewMenuOpen}
              <button type="button" tabindex="-1" class="archive-menu-backdrop" aria-label="Close review menu"
                on:click={() => isReviewMenuOpen = false}></button>
              <div class="archive-dropdown-menu review-menu" use:fitHeaderMenu>
                <button type="button" class="archive-dropdown-item" disabled={$isLoadingMemories}
                  on:click={() => { isReviewMenuOpen = false; travelTimezoneOpen = true; }}>
                  <Clock size={15} class="text-sky-400"/>
                  <span class="item-text">
                    <span class="item-title">Travel time zones</span>
                    <span class="item-sub">Check local times on trips</span>
                  </span>
                  {#if travelSuggestions.length}<span class="review-count">{travelSuggestions.length}</span>{/if}
                </button>
                <button type="button" class="archive-dropdown-item" title="Review photo orientation and landscape layouts"
                  on:click={() => { isReviewMenuOpen = false; orientationEditor.set(null); orientationReviewOpen.set(true); }}>
                  <Scan size={15} class="text-sky-400"/>
                  <span class="item-text">
                    <span class="item-title">Editing</span>
                    <span class="item-sub">Review orientation and layouts</span>
                  </span>
                </button>
              </div>
            {/if}
          </div>
          <!-- Switch / Manage Archive Dropdown -->
          <div class="archive-menu-container">
            <button
              type="button"
              class="btn btn-secondary btn-sm archive-info-badge"
              class:is-active={isArchiveMenuOpen}
              on:click={() => { isReviewMenuOpen = false; isArchiveMenuOpen = !isArchiveMenuOpen; }}
              aria-expanded={isArchiveMenuOpen} title="Switch archive or manage the current archive"
            >
              <FolderOpen size={14} />
              <span class="archive-name-text">{library?.original ? "GDPR + Morphe" : "Archive"}</span>
              <ChevronDown size={11} class="chevron-icon {isArchiveMenuOpen ? 'rotate-180' : ''}" />
            </button>

            {#if isArchiveMenuOpen}
              <!-- Invisible backdrop to close dropdown on outer click -->
              <button
                type="button"
                class="archive-menu-backdrop"
                tabindex="-1"
                on:click={closeArchiveMenu}
                aria-label="Close archive menu"
              ></button>

              <div class="archive-dropdown-menu" use:fitHeaderMenu>
                <div class="archive-dropdown-header">
                  <strong>{$explorerData.memories.length.toLocaleString()} memories</strong>
                  {#if library?.original || !library}
                    <span class="dropdown-path" title={library?.original || activePath}><b>GDPR archive</b><span>{library?.original || activePath || 'Demo'}</span></span>
                  {/if}
                  {#if library}
                    <span class="dropdown-path" title={library.folder}><b>Morphe sidecars</b><span>{library.folder}</span></span>
                    {#if library.matched != null && library.retained != null && library.added != null}
                      <div class="merge-counts">
                        <span><b>{library.matched.toLocaleString()}</b>Matched</span>
                        <span><b>{library.retained.toLocaleString()}</b>GDPR only</span>
                        <span><b>{library.added.toLocaleString()}</b>Morphe only</span>
                      </div>
                    {/if}
                  {/if}
                </div>

                {#if $experimentalMorpheImport}
                  <div class="archive-dropdown-divider"></div>
                  <span class="dropdown-label">Metadata &amp; sidecars</span>
                  <EnhancedImport close={closeArchiveMenu} />
                {/if}
                {#if sources.length || outputs.length}
                  <div class="archive-dropdown-divider"></div>
                  {@render recent()}
                {/if}
                <div class="archive-dropdown-divider"></div>
                <span class="dropdown-label">Switch or manage</span>

                <button
                  type="button"
                  class="archive-dropdown-item"
                  on:click={handlePickNewZip}
                >
                  <FileCode size={14} class="text-amber-400" />
                  <div class="item-text">
                    <span class="item-title">Open BeReal ZIP archive…</span>
                    <span class="item-sub">Pick a new .zip export file</span>
                  </div>
                </button>

                <button
                  type="button"
                  class="archive-dropdown-item"
                  on:click={handlePickNewFolder}
                >
                  <FolderOpen size={14} class="text-sky-400" />
                  <div class="item-text">
                    <span class="item-title">Open folder…</span>
                    <span class="item-sub">{ $experimentalMorpheImport ? 'BeReal export or Morphe metadata' : 'Extracted BeReal export' }</span>
                  </div>
                </button>

                <button
                  type="button"
                  class="archive-dropdown-item"
                  on:click={() => {
                    closeArchiveMenu();
                    handleLoadArchive($lastScannedArchivePath);
                  }}
                >
                  <RefreshCw size={14} class="text-emerald-400" />
                  <div class="item-text">
                    <span class="item-title">Reload current archive</span>
                    <span class="item-sub">Reopen the saved index and photos</span>
                  </div>
                </button>

                <div class="archive-dropdown-divider"></div>

                <button
                  type="button"
                  class="archive-dropdown-item item-danger"
                  on:click={handleDisconnectArchive}
                >
                  <X size={14} class="text-rose-400" />
                  <div class="item-text">
                    <span class="item-title">Close archive</span>
                    <span class="item-sub">Return to archive connection view</span>
                  </div>
                </button>
              </div>
            {/if}
          </div>
        {/if}
      </div>
    </div>

    {/if}
    <!-- Search & Filters Bar (Sticky with header) -->
    {#if $explorerData && !$isLoadingMemories && $activeExplorerView!=='people'}
      <div id="explorer-filters"  class:calendar-filters-open={calendarFiltersOpen}>
        <MemoryFilterBar calendarLayout={$activeExplorerView === 'calendar'} />
      </div>
    {/if}
  </div>

  {#if !$isLoadingMemories && $explorerData && $memoriesLoadError}
    <div class="error-banner" role="alert">
      Could not open the new archive. Your previous archive is still open.
      <button type="button" class="btn btn-secondary btn-sm" on:click={() => handleLoadArchive(selectedPathInput)}>Retry import</button>
      <button type="button" class="btn btn-secondary btn-sm" on:click={() => memoriesLoadError.set(null)}>Dismiss</button>
    </div>
  {/if}
  {#if opening}
    <ViewLoading name="Memories" detail="Reading photos and indexing your archive."
      leave={$isLoadingMemories ? leaveMemoriesLoad : undefined} />
  {:else if !$explorerData}
    <div class="connect-archive-card card">
      <div class="connect-head">
        <div class="connect-icon-wrap">
          <Images size={28} class="text-sky-400" />
        </div>
        <div class="connect-text">
          <h2 class="title-md">Open your memories</h2>
          <p class="text-secondary text-sm">
            Choose a BeReal ZIP or extracted folder. {#if $experimentalMorpheImport}Morphe metadata folders are detected automatically.{/if}
          </p>
        </div>
      </div>

      {#if $memoriesLoadError}
        <div class="error-banner" role="alert">
          <AlertTriangle size={16} class="text-rose-400" />
          <span>{$memoriesLoadError}</span>
        </div>
      {/if}

      <div class="source-actions">
        <button class="btn btn-accent-sky" on:click={handlePickNewZip}><FileCode size={17}/>Open ZIP</button>
        <button class="btn btn-secondary" on:click={handlePickNewFolder}><FolderOpen size={17}/>Open folder</button>
        <button class="btn btn-secondary btn-sm" on:click={() => loadDemoExplorer()}><Sparkles size={13}/>Try demo archive</button>
      </div>
      {#if $memoriesLoadError && selectedPathInput}
        <button class="btn btn-secondary" on:click={() => handleLoadArchive(selectedPathInput)}>Retry import</button>
      {/if}
      <div class="recent-list">{@render recent()}</div>
    </div>

  <!-- Main Explorer View (Both Grid and Calendar retained in DOM for 0ms instant tab switching) -->
  {:else}
    <div class="explorer-content-layout">
      <!-- Active Grid or Calendar View -->
      <div class="active-view-frame">
        <div class="explorer-view-stage" class:is-active={$activeExplorerView === 'grid'} aria-hidden={$activeExplorerView !== 'grid'}>
          <MemoriesGrid />
        </div>
        <div class="explorer-view-stage" class:is-active={$activeExplorerView === 'calendar'} aria-hidden={$activeExplorerView !== 'calendar'}>
          <CalendarGrid />
        </div>
        {#if $activeExplorerView==='people' && hasPeople}
          <div class="explorer-view-stage is-active">{#key $explorerData}<People/>{/key}</div>
        {/if}
        {#if $activeExplorerView === 'map'}
          <div class="explorer-view-stage is-active map-stage">
            {#if MemoriesMapComponent}
              <svelte:component this={MemoriesMapComponent} />
            {:else if mapModuleFailed}
              <MapLoadStatus title="Could not open the map" detail="The map viewer failed to load."
                onRetry={loadMapView} onBrowse={() => activeExplorerView.set('grid')} />
            {:else}
              <MapLoadStatus title="Opening the map" detail="Loading the map viewer and its local resources."
                onBrowse={() => activeExplorerView.set('grid')} />
            {/if}
          </div>
        {/if}
      </div>

      <!-- Floating Bottom-Left Perspective Toggle Pill -->
      {#if $activeExplorerView !== 'map' && $activeExplorerView !== 'people'}<PerspectiveSwitcher variant="floating-window" />{/if}
    </div>
  {/if}
</div>

{#if $explorerData && !$isLoadingMemories}
  {#if $details && $explorerData.enhanced}{#key $details.memory.id}<SocialDetail memory={$details.memory}/>{/key}{/if}
  <TravelTimezoneReview bind:open={travelTimezoneOpen} memories={archiveMemories} {homeTimezone} defaultSuggestions={travelSuggestions} />
{/if}

<style>
  .source-library{padding:8px;display:grid;gap:5px;font:13px var(--font-ui);min-width:0}
  .library-title{display:flex;gap:10px;align-items:center;font:600 19px var(--font-ui);padding:5px}
  .library-title small,.source-open small{color:#a6b4c8;font:12px var(--font-ui)}
  .source-row,.source-open,.remove-copy footer{display:flex;align-items:center;gap:10px}
  .source-row{padding:9px;border-radius:10px;min-width:0}
  .source-open{flex:1;min-width:0;text-align:left;color:#ecf3ff}
  .source-open span:not(.opened){min-width:0;flex:1}
  .archive-dropdown-menu .source-library{padding:0;gap:2px;grid-template-columns:minmax(0,1fr)}
  .archive-dropdown-menu .library-title{padding:6px 10px 4px;font:700 10px var(--font-ui);letter-spacing:.05em;text-transform:uppercase;color:var(--text-muted)}
  .archive-dropdown-menu .library-title small{font-size:var(--type-caption)}
  .archive-dropdown-menu .source-row{padding:6px 4px 6px 10px;gap:4px;border-radius:var(--radius-sm)}
  .source-open:disabled{opacity:1;cursor:default}
  .source-open .opened{flex:none;width:55px;text-align:center;font-weight:600}
  .current .opened,.review-count{background:#86caff18;color:var(--status-info);border-radius:20px;padding:3px 6px}
  .review-count{margin-left:auto;font:600 var(--type-caption) var(--font-ui);font-variant-numeric:tabular-nums}
  .source-open b,.source-open small{display:block;text-overflow:ellipsis;overflow:hidden;white-space:nowrap;line-height:1.6}
  .source-open .source-path{font-size: var(--type-caption);direction:rtl;text-align:left}
  .source-row.current,.source-row:hover{background:#86caff12}
  .opened,.source-open :global(svg){color:#8ad7ff;font-size: var(--type-caption)}
  .remove-source{padding:8px;color:#b4bac4;border-radius:7px}
  .remove-source:hover{color:#ffa6a6;background:#ff666619}
  .find-source{background:#090b10;color:white;padding:9px 12px;border-radius:9px;border:1px solid #ffffff24}
  .remove-copy{display:grid;gap:16px;font:14px/1.55 var(--font-ui)}
  .remove-copy footer{justify-content:end}
  .remove-copy p{color:#bdc6d6}

  .memories-view-container[inert] :global([data-navigation-scroll]),
  .memories-view-container[inert] :global(.people) {
    overflow: hidden;
    overscroll-behavior: none;
  }

  .memories-view-container {
    display: flex;
    flex-direction: column;
    height: 100%;
    width: 100%;
    overflow: hidden;

  }

  .explorer-content-layout {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    position: relative;
  }

  .active-view-frame {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    position: relative;
    overflow: hidden;
  }

  .explorer-view-stage {
    flex: 1;
    min-height: 0;
    display: none;
    flex-direction: column;
    position: relative;
    height: 100%;
    overflow: hidden;
  }

  .explorer-view-stage.is-active {
    display: flex;
  }

  .explorer-view-stage.is-active, .connect-archive-card {
    animation: studio-enter var(--transition-normal);
  }

  .memories-sticky-header.opening, .memories-sticky-header:empty { display: none; }
  .memories-sticky-header {
    position: sticky;
    top: -18px;
    z-index: 60;
    padding: 6px 0 10px;
    display: flex;
    flex-direction: column;
    gap: 9px;
    margin-bottom: 4px;
  }

  .view-header-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    flex-wrap: wrap;
  }

  .header-left h1 { position: absolute; width:1px; height:1px; overflow:hidden; clip-path:inset(50%); }
  .header-left {
    display: flex;
    align-items: center;
    gap: 16px;
    flex-wrap: wrap;
  }

  /* Segmented Pill Tabs (Memories | Calendar) */
  .segmented-view-picker {
    position: relative;
    isolation: isolate;
    display: inline-flex;
    align-items: center;
    background: #101016;
    border: 1px solid var(--border-medium);
    border-radius: var(--radius-full);
    padding: 3px;
    gap: 2px;
  }

  .segmented-view-picker::before {
    content: '';
    transform: translateX(var(--pill-x, 0px));
    width: var(--pill-width, 0px);
    height: var(--pill-height, 0px);
    position: absolute;
    left: 0;
    z-index: -1;
    background: white;
    border-radius: inherit;
    pointer-events: none;
    box-shadow: 0 2px 8px #0006;
    transition: transform var(--transition-normal), width var(--transition-normal);
  }

  .segment-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 6px 14px;
    background: transparent;
    border: none;
    border-radius: var(--radius-full);
    font-size: var(--type-control);
    font-weight: 600;
    color: var(--text-secondary);
    cursor: pointer;
    transition: color var(--transition-fast);
  }

  .segment-btn:hover {
    color: #ffffff;
  }

  .segment-btn.active {
    color: #000;
  }

  .header-right {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    flex-wrap: wrap;
    gap: 6px;
    min-width: 0;
  }

  .archive-menu-container {
    position: relative;
    display: inline-flex;
  }

  .header-right > .btn, .archive-menu-container > .btn { height: 40px; border: 1px solid var(--border-medium); border-radius: var(--radius-sm); white-space: nowrap; }
  .archive-menu-container > .btn.is-active { border-color: var(--border-focus); }
  .archive-dropdown-menu.review-menu { width: 308px; scrollbar-gutter:auto; }
  .review-menu .item-sub,.archive-dropdown-menu .item-title { overflow:hidden; white-space:nowrap; text-overflow:ellipsis; }
  .archive-dropdown-menu > :global(*) { flex-shrink: 0; }
  :global(.chevron-icon) {
    color: var(--text-muted);
    transition: transform 0.2s ease;
  }

  .archive-menu-backdrop {
    position: fixed;
    inset: 0;
    z-index: 99;
    background: transparent;
    border: none;
    cursor: default;
    padding: 0;
    outline: none;
  }

  .archive-dropdown-menu {
    position: absolute;
    top: calc(100% + 8px);
    right: 0;
    max-height: min(680px, 65vh);
    overflow-y: auto;
    overscroll-behavior: contain;
    scrollbar-gutter: stable;
    width: min(435px, calc(100vw - 2 * var(--workspace-gutter)));
    background: #121218;
    border: 1px solid var(--border-medium);
    border-radius: var(--radius-md);
    box-shadow: 0 12px 36px rgba(0, 0, 0, 0.65), 0 0 1px rgba(255, 255, 255, 0.15);
    padding: 6px;
    display: flex;
    flex-direction: column;
    gap: 3px;
    z-index: 100;
    animation: menuFadeIn 0.15s cubic-bezier(0.16, 1, 0.3, 1);
  }

  @media (max-width: 1120px) {
    .view-header-bar { gap: 8px; }
    .header-right { flex: 1 1 auto; }
  }

  @media (max-width: 760px) {
    .view-header-bar {
      gap: 8px;
    }

    .header-left {
      gap: 8px 12px;
    }

    .header-right {
      width: 100%;
    }

    .segment-btn {
      padding-inline: 10px;
    }
  }

  .compact-calendar-filters { display: none; }

  @media (max-height: 680px) {
    .calendar-active .memories-sticky-header { padding-block: 2px 6px; margin-bottom: 0; }
    .calendar-active .view-header-bar { gap: 6px 12px; }
    .calendar-active .header-right { width: auto; }
    .calendar-active .compact-calendar-filters { display: inline-flex; }
    .calendar-active #explorer-filters:not(.calendar-filters-open) { display: none; }
  }

  @media (prefers-reduced-motion: reduce) {
    .memories-view-container,
    .archive-dropdown-menu {
      animation: none;
    }
  }

  @keyframes menuFadeIn {
    from {
      opacity: 0;
      transform: translateY(-4px) scale(0.98);
    }
    to {
      opacity: 1;
      transform: translateY(0) scale(1);
    }
  }

  .archive-dropdown-header {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 8px 10px;
  }

  .dropdown-label {
    font-size: 10px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--text-muted);
  }

  .archive-dropdown-header strong { font:600 15px var(--font-ui);color:var(--text-main);margin-bottom:5px; }
  .merge-counts { display:grid; grid-template-columns:repeat(3,1fr); margin-top:8px; background:var(--bg-card); border:1px solid var(--border-medium); border-radius:var(--radius-sm); }
  .merge-counts span { padding:5px 2px; text-align:center; font-size: var(--type-caption); color:var(--text-secondary); }
  .merge-counts span + span { border-left:1px solid var(--border-medium); }
  .merge-counts b { display:block; font-size:14px; color:var(--text-main); font-variant-numeric:tabular-nums; }
  .dropdown-path b { color:var(--text-secondary); font-weight:600; }
  .dropdown-path span { overflow:hidden; white-space:nowrap; text-overflow:ellipsis; }
  .dropdown-path {
    display:grid;
    grid-template-columns: 108px minmax(0,1fr);
    gap:6px;
    font-size: var(--type-support);
    font-variant-numeric: tabular-nums;
    color: var(--text-muted);
  }

  .archive-dropdown-divider {
    height: 1px;
    background: rgba(255, 255, 255, 0.06);
    margin: 3px 0;
  }

  .archive-dropdown-item {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 10px;
    background: transparent;
    border: none;
    border-radius: var(--radius-sm);
    text-align: left;
    cursor: pointer;
    transition: all var(--transition-fast);
    width: 100%;
    color: var(--text-main);
  }

  .archive-dropdown-item:hover {
    background: #1a1a24;
  }

  .item-text {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
  }

  .item-title {
    font-size: var(--type-control);
    font-weight: 600;
    color: #ffffff;
  }

  .item-sub {
    font-size: var(--type-caption);
    color: var(--text-muted);
  }

  .item-danger:hover {
    background: rgba(244, 63, 94, 0.12);
  }

  .item-danger:hover .item-title {
    color: #fda4af;
  }

  .explorer-content-layout {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: 16px;
    width: 100%;
  }

  .active-view-frame {
    width: 100%;
  }

  .explorer-view-stage {
    width: 100%;
    display: none;
  }

  .explorer-view-stage.is-active {
    display: block;
  }

  .explorer-view-stage.is-active.map-stage {
    display: flex;
  }

  /* Connect Archive Card */
  .connect-archive-card {
    width: min(1020px, 96%);
    max-height: 94%;
    margin: auto;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 20px;
    padding: 32px;
    background: #111116;
    border: 1px solid var(--border-medium);
    border-radius: var(--radius-lg);
  }

  .target { overflow-wrap:anywhere; font-size: var(--type-support) }
  .removed {
    display:flex; align-items:center; gap:12px; padding:12px 16px; border-radius:var(--radius-md);
    color:#8ce2bc; background:#143329; border:1px solid #8ce2bc40; font-size: var(--type-control);
  }
  .removed div { min-width:0; flex:1; overflow-wrap:anywhere; }
  .removed span { display:block; color:#bbd6cb; margin-top:3px; font-size: var(--type-support); }
  .connect-text h2 { font-size:clamp(24px, 3vw, 36px); line-height:1.2 }
  .recent-list .source-row { padding:16px; background:#ffffff05; border:1px solid #ffffff0c }
  .recent-list .source-open b { font-size:16px }
  .recent-list .source-open small { font-size: var(--type-control) }
  .connect-head {
    display: flex;
    align-items: center;
    gap: 16px;
  }

  .connect-icon-wrap {
    width: 52px;
    height: 52px;
    border-radius: var(--radius-md);
    background: rgba(56, 189, 248, 0.1);
    border: 1px solid rgba(56, 189, 248, 0.25);
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .connect-text {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .error-banner {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 14px;
    background: rgba(244, 63, 94, 0.12);
    border: 1px solid rgba(244, 63, 94, 0.3);
    border-radius: var(--radius-md);
    color: #fda4af;
    font-size: var(--type-support);
  }

  .source-actions { display: flex; gap: 10px; flex-wrap: wrap; }
  .recent-list { display: grid; gap: 4px; }
  .recent-list:empty { display: none; }
  .dropdown-label { display: block; padding: 6px 10px 4px; }
  .archive-dropdown-item { overflow-wrap: anywhere; flex-shrink: 0; }

</style>
