<script lang="ts">
  import { fade, scale } from 'svelte/transition';
  import { prefersReducedMotion } from 'svelte/motion';
  import WorkProgress from "./WorkProgress.svelte";
  import NavigationState from '$components/NavigationState.svelte';
  import Toggle from '$components/Toggle.svelte';
  import { onDestroy, onMount, tick } from 'svelte';
  import { explorerData, isMemoryVideo, getSafeImageSrc, memoryHeaderSettings, formatMemoryCaptureTime } from '$lib/memoriesStore';
  import { scanPhotoOrientations, cancelOrientationScan, inspectPhotoPaths, isTauri, getOrientationModelStatus, downloadOrientationModel, onOrientationModelProgress } from '$lib/tauri';
  import { pairedHalfTurn, buildOrientationSuggestion, buildOrientationReviewSuggestion, matchesOrientationConfidence, isOrientationCandidate, rotationLabel } from '$lib/orientationSuggestions';
  import { hasVisualEdit, scanningArchive, activePhotoArchive, defaultPhotoEdits, getPhotoEdits, photoEditKey, orientationEditor, orientationReviewOpen, photoEditStorageError, orientationScan, photoInspections, savedPhotoEdits, savePhotoEdit, applyBatchPhotoEdits, undoBatchPhotoEdits, readContentDetectionPreference, saveContentDetectionPreference } from '$lib/photoEdits';
  import type { ExplorerMemory, PhotoEdits, PhotoInspection, PipCorner } from '$lib/types';
  import type { PhotoEditUndo } from '$lib/photoEdits';
  import FilterSelect from '../FilterSelect.svelte';
  import DualCameraFrame from './DualCameraFrame.svelte';
  import X from 'lucide-svelte/icons/circle-x';
  import RotateCcw from 'lucide-svelte/icons/rotate-ccw';
  import RotateCw from 'lucide-svelte/icons/rotate-cw';
  import Scan from 'lucide-svelte/icons/scan';
  import Check from 'lucide-svelte/icons/check';
  import Undo2 from 'lucide-svelte/icons/undo-2';
  import Search from 'lucide-svelte/icons/search';
  import SlidersHorizontal from 'lucide-svelte/icons/sliders-horizontal';
  import ChevronDown from 'lucide-svelte/icons/chevron-down';
  import RectangleHorizontal from 'lucide-svelte/icons/rectangle-horizontal';
  import RectangleVertical from 'lucide-svelte/icons/rectangle-vertical';
  import Maximize2 from 'lucide-svelte/icons/maximize-2';
  import ChevronLeft from 'lucide-svelte/icons/chevron-left';
  import ChevronRight from 'lucide-svelte/icons/chevron-right';
  import Keyboard from 'lucide-svelte/icons/keyboard';
  import PanelLeft from 'lucide-svelte/icons/panel-left';
  import PanelRight from 'lucide-svelte/icons/panel-right';
  import Eye from 'lucide-svelte/icons/eye';

  let dialog: HTMLDialogElement;
  let memory: ExplorerMemory | null = null;
  let draft: PhotoEdits = { ...defaultPhotoEdits };
  let target: 'primary' | 'secondary' | 'both' = 'primary';
  let comparing = false;
  let expanded = false;
  let showSidebar = false;
  let showControls = false;
  let showShortcuts = true;
  let reviewMode = false;
  const reviewSources = new Map<string, Promise<HTMLImageElement>>();
  let decisionHistory: Array<{ memory: ExplorerMemory; key: string; archive: string; before: typeof selectedDecision; after: typeof selectedDecision }> = [];
  $: frameRatio = (() => {
    if (draft.frame === 'portrait') return 3 / 4;
    if (draft.frame === 'landscape') return 4 / 3;
    const photo = $photoInspections[memory?.primaryPath || ''];
    if (!photo?.width || !photo?.height) return 3 / 4;
    return draft.primaryRotation % 180 ? photo.height / photo.width : photo.width / photo.height;
  })();
  $: insetRatio = (() => {
    const photo = $photoInspections[memory?.secondaryPath || ''];
    const w = photo?.width || 3, h = photo?.height || 4;
    return draft.secondaryRotation % 180 ? h / w : w / h;
  })();
  $: insetGeometry = (() => {
    // Match the rendered inset: size it against the frame's short edge,
    // preserve the secondary photo's shape, and include its black border.
    const scale = Math.min(frameRatio, 1) / 1080;
    return {
      width: (428 * Math.min(1, insetRatio) + 8) * scale / frameRatio * 100,
      height: (428 * Math.min(1, 1 / insetRatio) + 8) * scale * 100,
      marginX: 29.75 * scale / frameRatio * 100,
      marginY: 29.75 * scale * 100,
    };
  })();
  let tutorial = true;
  let noSuggestion = false;
  let badgeTimer: ReturnType<typeof setTimeout>;
  let scanning = false;
  let completed = 0;
  let fresh: { uncachedDone: number; uncachedTotal: number; freshBatches: number } | undefined;
  let total = 0;
  let scanRun = 0;
  let nativeScanId = '';
  let stopping = false;
  let scanPhase: 'waiting' | 'metadata' | 'content' = 'metadata';
  let cachedResults = 0;
  let scanSeconds = 0;
  let listLimit = 200;
  let scanError = '';
  let scanned = !!$orientationScan?.finished;
  let useContent = readContentDetectionPreference();
  let scanWithContent = $orientationScan?.content ?? false;
  let modelState: 'checking' | 'missing' | 'downloading' | 'ready' | 'unavailable' | 'error' = 'checking';
  let modelError = '';
  let downloadPercentage = 0;
  let alive = true;
  let confidenceFilter = 'all';
  let confidenceLevel = 'all';
  const statusOptions = [
    { value: 'unreviewed', label: 'Unreviewed photos' }, { value: 'all', label: 'All photos' },
    { value: 'modified', label: 'Changed from original' },
    { value: 'adjusted', label: 'Saved adjustments' }, { value: 'keep', label: 'Kept as-is' },
  ];
  const confidenceOptions = [
    { value: 'all', label: 'All confidence levels' }, { value: 'verified', label: 'Verified rotations · 90%+' },
    { value: '95', label: 'Verified rotations · 95%+' }, { value: '99', label: 'Verified rotations · 99%+' },
    { value: 'uncertain', label: 'Uncertain rotations' }, { value: 'layout', label: 'Layout / metadata only' },
  ];
  let onlyCandidates = !!$orientationScan?.completed.size && !$orientationEditor;
  let cameraFilter = 'any';
  let statusFilter = 'unreviewed';
  let query = '';
  let notice = '';
  let undoBatch: PhotoEditUndo | null = null;
  const corners: PipCorner[] = ['top-left', 'top-right', 'bottom-left', 'bottom-right'];
  $: photos = ($explorerData?.memories || []).filter(m => !isMemoryVideo(m) && !!m.primaryPath);
  $: visible = photos.filter(m => {
    const p = $photoInspections[m.primaryPath || ''], s = $photoInspections[m.secondaryPath || ''];
    const manual = pairedHalfTurn(p, s);
    const matches = (photo?: PhotoInspection) => manual
      ? (confidenceLevel === 'all' || confidenceLevel === 'uncertain') && confidenceFilter !== 'strong'
      : flagged(photo) && matchesOrientationConfidence(photo, confidenceLevel) && (confidenceFilter === 'all' || (confidenceFilter === 'strong' ? photo?.content?.confident && photo.content.rotation !== 0 : photo?.content?.candidate && !photo.content.confident));
    const primaryFlag = matches(p), secondaryFlag = matches(s);
    const cameraMatches = cameraFilter === 'any' ? primaryFlag || secondaryFlag : cameraFilter === 'primary' ? primaryFlag : cameraFilter === 'secondary' ? secondaryFlag : primaryFlag && secondaryFlag;
    const saved = $savedPhotoEdits[photoEditKey(m.primaryPath || '', $activePhotoArchive)];
    const status = saved?.status;
    const edits = saved?.edits;
    const modified = !!edits && hasVisualEdit(edits);
    return ((!onlyCandidates && confidenceLevel === 'all') || cameraMatches) &&
      (statusFilter === 'all' || (statusFilter === 'modified' ? modified : statusFilter === 'unreviewed' ? !status : status === statusFilter)) &&
      (!query || `${m.dateFormatted} ${m.takenAt} ${m.caption || ''}`.toLowerCase().includes(query.toLowerCase()));
  });
  $: candidates = photos.filter(m => flagged($photoInspections[m.primaryPath || '']) || flagged($photoInspections[m.secondaryPath || '']));
  $: failed = photos.filter(m => $photoInspections[m.primaryPath || '']?.error || $photoInspections[m.secondaryPath || '']?.error).length;
  $: contentFailed = photos.filter(m => $photoInspections[m.primaryPath || '']?.contentError || $photoInspections[m.secondaryPath || '']?.contentError).length;
  $: if ($orientationEditor) select($orientationEditor);
  $: batchCandidates = visible.filter(m => suggestion(m) !== null);
  $: availableSuggestions = draftChanged ? batchCandidates.filter(m => m.id !== memory?.id) : batchCandidates;
  $: { query; cameraFilter; statusFilter; confidenceFilter; confidenceLevel; onlyCandidates; listLimit = 200; }
  $: selectedDecision = memory ? $savedPhotoEdits[photoEditKey(memory.primaryPath || '', $activePhotoArchive)] : undefined;
  $: draftChanged = !!memory && !!($savedPhotoEdits && hasDraftChanges(draft, memory));
  $: currentSuggestion = memory && !selectedDecision && $photoInspections && reviewSuggestion(memory);
  $: doubleTurn = memory && pairedHalfTurn($photoInspections[memory.primaryPath || ''], $photoInspections[memory.secondaryPath || '']);
  $: showingSuggestion = !!currentSuggestion && sameLayout(draft, currentSuggestion);
  $: originalLayout = sameLayout(draft, defaultPhotoEdits);
  function sameLayout(a: PhotoEdits, b: PhotoEdits) {
    return !!a.primaryFlip === !!b.primaryFlip && !!a.secondaryFlip === !!b.secondaryFlip && a.primaryRotation === b.primaryRotation && a.secondaryRotation === b.secondaryRotation &&
      a.frame === b.frame && (a.pipCorner ?? 'top-left') === (b.pipCorner ?? 'top-left');
  }


  $: if (dialog && $orientationReviewOpen && !dialog.open) dialog.showModal();

  onMount(async () => {

    try {
      tutorial = !localStorage.getItem('studio-editing-intro');
      localStorage.setItem('studio-editing-intro', 'seen');
    } catch { /* Storage is optional. */ }
    if ($orientationEditor) { statusFilter = 'all'; expanded = false; showControls = true; }
    // Selecting the initial preview is part of opening the dialog.
    if (!memory && photos[0]) select(visible[0] || photos[0], false);
    await tick();
    dialog?.querySelector<HTMLElement>('.preview-pane')?.focus();
    const initial = $orientationEditor;
    await refreshDetector();
    if (initial && alive && memory?.id === initial.id) await checkSelected(initial);
  });

  async function checkSelected(item: ExplorerMemory) {
    const paths = [item.primaryPath, item.secondaryPath].filter((p): p is string => !!p);
    const content = useContent && modelState === 'ready';
    const pending = paths.filter(p => content ? !$photoInspections[p]?.content : !$photoInspections[p]);
    if (scanning) return;
    try {
      if (pending.length && isTauri()) {
        await scanPhotoOrientations(pending, content, crypto.randomUUID(), progress => {
          if (!alive || (content && progress.phase !== 'content')) return;
          photoInspections.update(all => ({ ...all, ...Object.fromEntries(progress.results.map(p => [p.path, p])) }));
        }, () => alive && !scanning);
      } else if (pending.length) await loadSelectedDimensions(item);
      if (!alive || memory?.id !== item.id || paths.some(p => !$photoInspections[p] || $photoInspections[p].error ||
          (content && !$photoInspections[p].content) || flagged($photoInspections[p]))) return;
      noSuggestion = true;
      clearTimeout(badgeTimer);
      badgeTimer = setTimeout(() => noSuggestion = false, 2800);
    } catch (error) { if (alive) scanError = String(error); }
  }
  const lifetime = new AbortController();
  onDestroy(() => {
    lifetime.abort();
    clearTimeout(badgeTimer);
    scanRun++; alive = false; scanningArchive.set(null);
    if (nativeScanId) void cancelOrientationScan(nativeScanId).catch(() => {});
  });

  function close() { orientationReviewOpen.set(false); orientationEditor.set(null); }
  function select(next: ExplorerMemory, record = true) {
    noSuggestion = false;
    memory = next;
    if (record && $orientationEditor?.id !== next.id) orientationEditor.set(next);
    void loadSelectedDimensions(next);
    draft = getPhotoEdits(next.primaryPath || '');
    target = 'primary'; notice = '';
    if (reviewMode) draft = reviewSuggestion(next) || draft;
    const index = visible.findIndex(item => item.id === next.id);
    if (index >= listLimit) listLimit = index + 1;
    void focusPreview();
  }
  async function loadSelectedDimensions(selected: ExplorerMemory) {
    const paths = [selected.primaryPath, selected.secondaryPath].filter((path): path is string => !!path && !$photoInspections[path]);
    if (!paths.length) return;
    try {
      const results = isTauri() ? await inspectPhotoPaths(paths) : await Promise.all(paths.map(inspectBrowser));
      if (!alive) return;
      photoInspections.update(all => {
        const next = { ...all };
        // A concurrent scan may already have published richer results.
        for (const result of results) if (!next[result.path]) next[result.path] = result;
        return next;
      });
    } catch { /* Rendering still reports failures; scanning can retry metadata. */ }
  }
  // Pointer holds mirror keyboard repeat. Leave normal clicks (including
  // assistive technology clicks) to the native button.
  function holdBrowse(button: HTMLButtonElement, delta: number) {
    let timer: ReturnType<typeof setTimeout>;
    let repeated = false;
    function stop() { clearTimeout(timer); }
    function start(event: PointerEvent) {
      if (!event.isPrimary || event.button !== 0) return;
      repeated = false;
      button.setPointerCapture(event.pointerId);
      function repeat() {
        if (button.disabled) return;
        repeated = true;
        navigate(delta);
        timer = setTimeout(repeat, 120);
      }
      timer = setTimeout(repeat, 380);
    }
    function click(event: MouseEvent) {
      if (!repeated || event.detail === 0) navigate(delta);
      repeated = false;
    }
    button.addEventListener('pointerdown', start);
    button.addEventListener('lostpointercapture', stop);
    button.addEventListener('click', click);
    window.addEventListener('blur', stop);
    return { destroy() {
      stop();
      button.removeEventListener('pointerdown', start);
      button.removeEventListener('lostpointercapture', stop);
      button.removeEventListener('click', click);
      window.removeEventListener('blur', stop);
    } };
  }
  function navigate(delta: number) {
    const index = visible.findIndex(item => item.id === memory?.id);
    const next = visible[index + delta];
    if (next) select(next);
  }
  async function focusPreview() {
    await tick();
    if (alive) dialog?.querySelector<HTMLElement>('.preview-pane')?.focus();
  }
  function toggleGallery() {
    expanded = !expanded;
    reviewMode = expanded;
    if (expanded) comparing = true;
    void focusPreview();
  }
  async function startReview() {
    onlyCandidates = true; statusFilter = 'unreviewed';
    await tick();
    const first = visible[0];
    if (!first) { notice = 'No unreviewed photos match your filters.'; return; }
    reviewMode = true; expanded = true; comparing = true;
    select(first);
    void focusPreview();
  }
  $: currentKey = photoEditKey(memory?.primaryPath || '', $activePhotoArchive);
  $: undoIndex = decisionHistory.map(entry => entry.key === currentKey && entry.after === selectedDecision).lastIndexOf(true);
  function undoDecision() {
    if (undoIndex < 0) return;
    const [last] = decisionHistory.splice(undoIndex, 1);
    decisionHistory = [...decisionHistory];
    savedPhotoEdits.update(all => {
      if (all[last.key] !== last.after) return all;
      const next = { ...all };
      if (last.before) next[last.key] = last.before; else delete next[last.key];
      return next;
    });
    draft = getPhotoEdits(last.memory.primaryPath!);
    notice = 'Decision undone. Review this photo again.';
    void focusPreview();
  }
  function keyboard(event: KeyboardEvent) {
    if ((event.target as HTMLElement).closest('input, select, textarea, [contenteditable="true"], [role="combobox"], [role="listbox"], [role="option"], summary')) return;
    if (event.defaultPrevented || event.altKey || (event.repeat && !['ArrowLeft', 'ArrowRight'].includes(event.key))) return;
    const key = event.key.toLowerCase();
    if ((event.ctrlKey || event.metaKey) && key === 'z') { event.preventDefault(); undoDecision(); return; }
    if (event.ctrlKey || event.metaKey) return;
    if (event.key === 'ArrowLeft') { event.preventDefault(); navigate(-1); }
    else if (event.key === 'ArrowRight') { event.preventDefault(); navigate(1); }
    else {
      if (key === 'g') { event.preventDefault(); toggleGallery(); }
      else if (key === 'c') { event.preventDefault(); comparing = !comparing; }
      else if (key === '[' || key === ']') { event.preventDefault(); rotate(key === '[' ? -90 : 90); }
      else if (key === '1' || (memory?.secondaryPath && (key === '2' || key === '3'))) { event.preventDefault(); target = key === '1' ? 'primary' : key === '2' ? 'secondary' : 'both'; }
      else if (event.key === 'Enter' && !(event.target as HTMLElement).closest('button')) { event.preventDefault(); save('adjusted', true); }
      else if (key === 'a') { event.preventDefault(); applySuggestion(); }
      else if (key === 's') { event.preventDefault(); save(); }
      else if (key === 'r') { event.preventDefault(); save('keep', true); }
      else if (key === 'z') { event.preventDefault(); undoDecision(); }
    }
    if (event.defaultPrevented) void focusPreview();
  }
  function flagged(p?: PhotoInspection) { return isOrientationCandidate(p); }
  function hasDraftChanges(edits: PhotoEdits, selected: ExplorerMemory) {
    const saved = getPhotoEdits(selected.primaryPath || '');
    return !sameLayout(edits, saved);
  }
  function cameraReason(p?: PhotoInspection) {
    if (!p) return 'Not scanned';
    if (p.error) return 'Could not read photo';
    const orientation = p.exifOrientation === 3 ? '180° correction in metadata' : p.exifOrientation !== 1 ? 'Orientation correction in metadata' : '';
    const content = p.contentError ? 'Content check failed' : !p.content ? '' : p.content.reason ? p.content.reason : p.content.confident ? p.content.rotation ? `Content suggests ${rotationLabel(p.content.rotation)} — strong suggestion` : 'Content appears upright' : p.content.candidate ? `Possibly ${rotationLabel(p.content.rotation)} — review manually` : 'Content is inconclusive';
    return [p.width > p.height ? 'Landscape image' : 'Portrait or square image', orientation, content].filter(Boolean).join(' · ');
  }
  function suggestion(m: ExplorerMemory): PhotoEdits | null {
    if ($savedPhotoEdits[photoEditKey(m.primaryPath || '', $activePhotoArchive)]) return null;
    const all = $photoInspections;
    const p = all[m.primaryPath || ''], s = all[m.secondaryPath || ''];
    if (scanWithContent && (!p?.content || (m.secondaryPath && !s?.content))) return null;
    return buildOrientationSuggestion(p, s);
  }
  function reviewSuggestion(item: ExplorerMemory) {
    if ($savedPhotoEdits[photoEditKey(item.primaryPath || '', $activePhotoArchive)]) return null;
    const primary = $photoInspections[item.primaryPath || ''], secondary = $photoInspections[item.secondaryPath || ''];
    if (scanWithContent && (!primary?.content || (item.secondaryPath && !secondary?.content))) return null;
    return buildOrientationReviewSuggestion(primary, secondary);
  }
  function modelScore(score: number) {
    return score > .999 ? '>99.9%' : Math.floor(Math.max(0, score) * 1000) / 10 + '%';
  }
  function confidenceLabel(photo?: PhotoInspection, manual = false) {
    if (!photo?.content) {
      if (photo?.error) return 'Unreadable';
      if (photo?.contentError) return 'Detection failed';
      if (!photo) return 'Pending';
      if (photo.exifOrientation !== 1) return 'EXIF corrected';
      return photo.width > photo.height ? 'Landscape' : photo.width === photo.height ? 'Square' : 'Portrait';
    }
    const content = photo.content;
    const score = modelScore(content.score);
    return `${content.candidate ? `${content.rotation}°` : content.rotation === 0 && content.confident ? 'Upright' : 'Uncertain'} · ${score}${content.candidate ? content.confident && !manual ? ' · verified' : ' · review' : ''}`;
  }
  async function refreshDetector() {
    if (!isTauri()) { modelState = 'unavailable'; return; }
    modelState = 'checking'; modelError = '';
    try {
      const status = await getOrientationModelStatus();
      if (alive) modelState = status.installed ? 'ready' : 'missing';
    } catch (error) {
      if (alive) { modelState = 'error'; modelError = `Could not check the detector: ${String(error)}`; }
    }
  }
  function restoreOriginalLayout() {
    draft = { ...defaultPhotoEdits };
    notice = '';
  }
  async function installDetector(force = false) {
    modelState = 'downloading'; modelError = ''; downloadPercentage = 0;
    let unlisten: (() => void) | undefined;
    try {
      unlisten = await onOrientationModelProgress(progress => { if (alive) downloadPercentage = Math.round(progress.downloaded / progress.total * 100); });
      await downloadOrientationModel(lifetime.signal, force);
      if (alive) { modelState = 'ready'; useContent = true; saveContentDetectionPreference(true); }
    } catch (e) {
      if (alive) {
        await refreshDetector();
        modelError = `Download failed: ${String(e)}${modelState === 'ready' ? ' The installed detector is still available.' : ' You can retry or scan metadata only.'}`;
      }
    }
    finally { unlisten?.(); }
  }
  function rotate(delta: number) {
    if (target !== 'secondary') draft = { ...draft, primaryRotation: (draft.primaryRotation + delta + 360) % 360 };
    if (target !== 'primary' && memory?.secondaryPath) draft = { ...draft, secondaryRotation: (draft.secondaryRotation + delta + 360) % 360 };
    notice = '';
  }
  $: canReset = (target !== 'secondary' && !!(draft.primaryRotation || draft.primaryFlip)) ||
    (target !== 'primary' && !!(draft.secondaryRotation || draft.secondaryFlip));
  function flip() {
    if (target !== 'secondary') draft = { ...draft, primaryFlip: !draft.primaryFlip };
    if (target !== 'primary') draft = { ...draft, secondaryFlip: !draft.secondaryFlip };
    notice = '';
  }
  function resetCamera() {
    if (target !== 'secondary') draft = { ...draft, primaryFlip: false, primaryRotation: 0 };
    if (target !== 'primary') draft = { ...draft, secondaryFlip: false, secondaryRotation: 0 };
    notice = '';
  }
  function clearFilters() { query = ''; onlyCandidates = false; cameraFilter = 'any'; confidenceFilter = 'all'; confidenceLevel = 'all'; statusFilter = 'all'; }
  function rowReason(item: ExplorerMemory) {
    const primary = $photoInspections[item.primaryPath || ''], secondary = $photoInspections[item.secondaryPath || ''];
    if (primary?.error || secondary?.error) return 'Photo could not be read';
    const cameras = [flagged(primary) ? 'Primary' : '', flagged(secondary) ? 'Secondary' : ''].filter(Boolean).join(' + ');
    const turns = [primary, secondary].some(photo => photo?.content?.confident && photo.content.rotation !== 0);
    const uncertain = [primary, secondary].some(photo => photo?.content?.candidate && !photo.content.confident);
    return cameras ? `${cameras} · ${turns ? 'Rotation suggested' : uncertain ? 'Check rotation' : 'Check layout'}` : primary ? 'No orientation issue found' : item.timeFormatted;
  }
  function save(status: 'adjusted' | 'keep' = 'adjusted', next = false) {
    if (!memory?.primaryPath || (status === 'adjusted' && !draftChanged && !(reviewMode && next))) return;
    const index = visible.indexOf(memory);
    const following = visible[index + 1] || visible[index - 1];
    const key = photoEditKey(memory.primaryPath, $activePhotoArchive);
    const before = $savedPhotoEdits[key];
    savePhotoEdit(memory.primaryPath, status === 'keep' ? getPhotoEdits(memory.primaryPath) : draft, status);
    decisionHistory = [...decisionHistory, { memory, key, archive: $activePhotoArchive, before, after: $savedPhotoEdits[key] }];
    if (status === 'keep') { draft = getPhotoEdits(memory.primaryPath); }
    undoBatch = null;
    notice = status === 'keep' ? 'Kept as-is.' : 'Photo adjustments saved.';
    if (next && following) select(following);
    else if (next && reviewMode) notice = 'Review complete for this filter. Undo a decision or return to the editor.';
    void focusPreview();
  }
  function applySuggestion() {
    if (!memory || showingSuggestion) return;
    const suggested = reviewSuggestion(memory);
    if (suggested) { draft = suggested; comparing = true; notice = ''; }
  }
  function applyBatch() {
    const keepDraft = memory && hasDraftChanges(draft, memory);
    const items = availableSuggestions.flatMap(item => {
      const edits = suggestion(item);
      return edits && item.primaryPath ? [{ path: item.primaryPath, edits }] : [];
    });
    const undo = applyBatchPhotoEdits(items);
    undoBatch = undo.changes.length ? undo : null;
    if (memory && !keepDraft) draft = getPhotoEdits(memory.primaryPath!);
    notice = `Applied verified rotation, layout or metadata suggestions to ${undo.changes.length} memories.`;
  }
  function undoSuggestions() {
    if (!undoBatch) return;
    const keepDraft = memory && hasDraftChanges(draft, memory);
    const count = undoBatchPhotoEdits(undoBatch);
    undoBatch = null;
    if (memory && !keepDraft) draft = getPhotoEdits(memory.primaryPath!);
    notice = `Undid ${count} batch suggestions. Later manual decisions were preserved.`;
  }
  async function inspectBrowser(path: string): Promise<PhotoInspection> {
    try {
      const img = new Image(); img.crossOrigin = 'anonymous';
      await new Promise<void>((resolve, reject) => { img.onload = () => resolve(); img.onerror = reject; img.src = getSafeImageSrc(path); });
      return { path, width: img.naturalWidth, height: img.naturalHeight, exifOrientation: 1 };
    } catch { return { path, width: 0, height: 0, exifOrientation: 1, error: 'Cannot read photo' }; }
  }
  async function scan() {
    const run = ++scanRun; scanningArchive.set($activePhotoArchive);
    fresh = undefined; scanning = true; stopping = false; scanned = false; scanError = ''; completed = 0; cachedResults = 0; scanSeconds = 0; scanPhase = 'metadata';
    const allPaths = [...new Set(photos.flatMap(m => [m.primaryPath, m.secondaryPath].filter((p): p is string => !!p)))];
    const content = useContent && modelState === 'ready';
    const previous = $orientationScan;
    const session = previous && !previous.finished && previous.content === content
      ? previous : { content, finished: false, completed: new Set<string>() };
    orientationScan.set(session);
    const paths = allPaths.filter(path => !session.completed.has(path));
    total = paths.length;
    function publish(results: PhotoInspection[], final: boolean) {
      if (final) for (const photo of results) session.completed.add(photo.path);
      photoInspections.update(all => Object.assign(all, Object.fromEntries(results.map(photo => [photo.path, photo]))));
    }
    scanWithContent = content;
    onlyCandidates = true;
    if (!content) { confidenceFilter = 'all'; confidenceLevel = 'all'; }
    try {
      if (isTauri()) {
        nativeScanId = crypto.randomUUID();
        const result = await scanPhotoOrientations(paths, content, nativeScanId, progress => {
          if (run !== scanRun || !alive) return;
          fresh = progress; scanPhase = progress.phase; completed = progress.completed; total = progress.total; cachedResults = progress.cached;
          // Publish one batch without cloning every earlier inspection, and
          // keep the selected draft independent of incoming scan results.
          if (progress.results.length) publish(progress.results, !content || progress.phase === 'content');
        }, () => alive && run === scanRun && !stopping);
        if (run !== scanRun || !alive) return;
        cachedResults = result.cached; scanSeconds = result.elapsedMs / 1000;
        notice = result.stopped ? 'Scan stopped. Resume to check the remaining photos.' : '';
      } else {
        for (let i = 0; i < paths.length; i += 32) {
          const result = await Promise.all(paths.slice(i, i + 32).map(inspectBrowser));
          if (run !== scanRun) return;
          publish(result, true);
          completed = Math.min(total, i + result.length);
        }
      }
      session.finished = allPaths.every(path => session.completed.has(path));
      orientationScan.set(session);
      scanned = session.finished; onlyCandidates = true;
    } catch (e) { if (run === scanRun) scanError = `Scan failed. Try again: ${String(e)}`; }
    finally { if (run === scanRun) { scanning = false; stopping = false; nativeScanId = ''; scanningArchive.set(null); } }
  }
  async function stopScan() {
    stopping = true;
    if (nativeScanId) {
      try { await cancelOrientationScan(scanPhase === 'waiting' ? undefined : nativeScanId); }
      catch (error) { scanError = `Could not stop the scan: ${String(error)}`; stopping = false; }
    } else { scanRun++; scanningArchive.set(null); scanning = false; stopping = false; }
  }
</script>

<NavigationState name="orientation-expanded" bind:value={expanded} initial={false} layer={false} />
<NavigationState name="orientation-review-mode" bind:value={reviewMode} initial={false} layer={false} />
{#if $orientationReviewOpen}
<dialog bind:this={dialog} class="review-backdrop" aria-labelledby="orientation-title"
  on:cancel|preventDefault={close} on:keydown|stopPropagation={keyboard}
  on:outroend={() => { if (!$orientationReviewOpen) dialog?.close(); }}
  transition:fade|global={{ duration: prefersReducedMotion.current ? 0 : 160 }}>
  <div transition:scale|global={{ duration: prefersReducedMotion.current ? 0 : 180, start: 0.975 }} class="orientation-dialog" class:expanded class:hide-sidebar={expanded && !showSidebar} class:hide-controls={expanded && !showControls} class:review-mode={reviewMode}>
  <header class="dialog-header">
    {#if expanded}
      <button type="button" aria-expanded={showSidebar} on:click={() => showSidebar = !showSidebar}><PanelLeft size={15}/>{showSidebar ? 'Hide sidebar' : 'Show sidebar'}</button>
    {/if}
    <div class="header-copy"><h2 id="orientation-title">{expanded ? 'Editing gallery' : 'Editing'}</h2>
    </div>
    <button type="button" aria-expanded={showShortcuts} on:click={() => showShortcuts = !showShortcuts}><Keyboard size={16}/>Shortcuts</button>
    {#if expanded}
      <button type="button" aria-expanded={showControls} on:click={() => showControls = !showControls}><PanelRight size={15}/>{showControls ? 'Hide controls' : 'Show controls'}</button>
    {/if}
    <button type="button" data-close class="icon-button" on:click={close} aria-label="Close orientation review"><X size={20} /></button>
    {#if tutorial}
      <div class="intro">
        <span>Choose a camera, rotate or flip it, then compare and save. Edits are non-destructive and never change the original image. Use Saved edits to revisit changes.</span>
        <button type="button" on:click={() => tutorial = false}>Got it</button>
      </div>
    {:else if showShortcuts}
      <div class="keyboard-hints" aria-label="Keyboard shortcuts">
        <span title="Previous / next photo"><kbd>←</kbd><kbd>→</kbd> Browse</span>
        <span title="Primary / secondary / both cameras"><kbd>1</kbd><kbd>2</kbd><kbd>3</kbd> Camera</span>
        <span title="Rotate the selected camera 90 degrees left / right"><kbd>[</kbd><kbd>]</kbd> Rotate</span>
        <span><kbd>C</kbd> Compare</span><span><kbd>G</kbd> Large gallery</span>
        <span><kbd>A</kbd> Suggestion</span><span><kbd>S</kbd> Save</span>
        <span><kbd>Enter</kbd> Save + next</span><span><kbd>R</kbd> Keep + next</span><span><kbd>Z</kbd> Undo</span>
      </div>
    {/if}
  </header>
  <div class="workbench">
    <aside aria-label="Find and review photos">
      <div class="scan-section">
        <div class="section-heading"><h3>Find photos to review</h3><Scan size={16} /></div>
        <p>Check both cameras for sideways, upside-down or landscape photos.</p>
        <button type="button" class="scan-button" disabled={scanning || !photos.length || modelState === 'checking'} on:click={scan}><Scan size={16} /> {scanning ? scanPhase === 'waiting' ? 'Stopping previous scan…' : scanPhase === 'metadata' ? 'Checking metadata…' : 'Checking photo content…' : scanned ? 'Scan again' : $orientationScan && $orientationScan.content === (useContent && modelState === 'ready') ? 'Resume scan' : 'Scan photos'}</button>
        {#if scanning}
          <WorkProgress label="Scan progress" {fresh} stage={scanPhase} {total} done={completed} />
          <small>Close Editing to continue in the background.</small>
          <div class="scan-progress"><span>{completed.toLocaleString()} / {total.toLocaleString()} camera images</span><button type="button" class="text-button" disabled={stopping} on:click={stopScan}>{stopping ? 'Stopping…' : 'Stop'}</button></div>
        {:else if scanned}<p class="scan-summary" role="status">{candidates.length} possible matches{failed ? ` · ${failed} unreadable` : ''}</p>
        {/if}
        {#if $orientationScan && !$orientationScan.finished && $orientationScan.completed.size}
          <small>{$orientationScan.completed.size.toLocaleString()} camera images processed{!scanning ? ' · resume to finish' : ''}</small>
        {/if}
        {#if cachedResults || scanSeconds}<small class="scan-timing">{cachedResults ? `${cachedResults.toLocaleString()} previous results reused` : 'Analysis complete'}{scanSeconds ? ` · ${scanSeconds.toFixed(1)}s` : ''}</small>{/if}
        {#if modelState === 'ready'}
          <Toggle label="Analyze photo content" description="Private, on-device detection. Previous results are reused."
            accentColor="cyan" bind:checked={useContent} onChange={saveContentDetectionPreference} disabled={scanning} />
        {:else if modelState === 'downloading'}
          <p role="status">Downloading detector… {downloadPercentage}%</p><progress aria-label="Detector download" max="100" value={downloadPercentage}></progress>
        {:else if modelState === 'missing'}
          <button type="button" class="download-button" disabled={scanning} on:click={() => installDetector()}>{modelError ? 'Retry download' : 'Enable content detection · 81 MB'}</button>
          <small>One-time download to detect rotation from the photo itself. You can scan image dimensions without it.</small>
        {:else if modelState === 'error'}<button type="button" disabled={scanning} on:click={refreshDetector}>Check detector again</button>
        {:else if modelState === 'checking'}<small role="status">Checking the local detector…</small>
        {:else}<small>Content detection runs in the desktop app. This preview checks image dimensions.</small>{/if}
        {#if modelError}<p class="error" role="alert">{modelError}</p>{/if}
        {#if contentFailed}<p class="error" role="status">{contentFailed} photos could not be analyzed. Scan again to retry those photos.</p>{/if}
        {#if scanError}<p class="error" role="alert">{scanError}</p>{/if}
      </div>
      <div class="review-filters">
        <button type="button" class="review-button" disabled={!candidates.length} on:click={startReview}><Eye size={15} /> Review suggestions</button>
        <button type="button" class="review-button" on:click={async () => {
          clearFilters(); statusFilter = 'modified'; reviewMode = false;
          await tick(); if (visible[0]) select(visible[0]);
        }}>Saved edits</button>
        <div class="section-heading"><h3>Photos to review</h3><span class="result-count">{visible.length.toLocaleString()}</span></div>
        <label class="search-field"><Search size={15} /><input class="search" type="search" bind:value={query} placeholder="Search date or caption" aria-label="Search orientation review" /></label>
        <div class="status-filter"><span>Show</span><FilterSelect label="Review status" bind:value={statusFilter} options={statusOptions} /></div>
        <div class="confidence-filter"><span>Detector confidence</span><FilterSelect label="Detector confidence" bind:value={confidenceLevel} options={confidenceOptions} /></div>
        <details class="filters-panel">
          <summary><SlidersHorizontal size={14} /> More filters <ChevronDown size={14} /></summary>
          <div class="filter-options">
            <Toggle label="Possible matches only" accentColor="cyan" bind:checked={onlyCandidates} />
            <div class="filter-field"><span>Camera</span><FilterSelect label="Camera filter" bind:value={cameraFilter} disabled={!onlyCandidates} options={[{ value: 'any', label: 'Either camera' }, { value: 'primary', label: 'Primary' }, { value: 'secondary', label: 'Secondary' }, { value: 'both', label: 'Both cameras' }]} /></div>
            <div class="filter-field"><span>Suggestion type</span><FilterSelect label="Suggestion type" bind:value={confidenceFilter} disabled={!onlyCandidates} options={[{ value: 'all', label: 'All suggestions' }, { value: 'strong', label: 'Strong rotations' }, { value: 'uncertain', label: 'Uncertain rotations' }]} /></div>
          </div>
        </details>
      </div>
      <div class="memory-list" aria-label="Photos to review">
        {#each visible.slice(0, listLimit) as item (item.id)}
          {@const manual = pairedHalfTurn($photoInspections[item.primaryPath || ''], $photoInspections[item.secondaryPath || ''])}
          {@const edits = $savedPhotoEdits[photoEditKey(item.primaryPath || '', $activePhotoArchive)]?.edits}
          <button type="button" class="memory-row" class:selected={memory?.id === item.id} aria-pressed={memory?.id === item.id} on:click={() => select(item)}>
            <span class="row-date">{item.dateFormatted}{#if $savedPhotoEdits[photoEditKey(item.primaryPath || '', $activePhotoArchive)]}<Check size={13} aria-label="Reviewed" />{/if}</span>
            {#if edits && statusFilter === 'modified'}
              <small>Primary {edits.primaryRotation}°{edits.primaryFlip ? ' flipped' : ''} · Secondary {edits.secondaryRotation}°{edits.secondaryFlip ? ' flipped' : ''} · {edits.frame} {edits.pipCorner || ''}</small>
            {:else}<small>{rowReason(item)}</small>{/if}
            {#if $photoInspections[item.primaryPath || '']?.content?.candidate}<small class="row-confidence">Primary {confidenceLabel($photoInspections[item.primaryPath || ''], manual)}</small>{/if}
            {#if $photoInspections[item.secondaryPath || '']?.content?.candidate}<small class="row-confidence">Secondary {confidenceLabel($photoInspections[item.secondaryPath || ''], manual)}</small>{/if}
          </button>
        {:else}<div class="empty-list"><p>{query ? 'No photos match your search.' : scanning ? 'Results will appear as photos are checked.' : 'No photos match these filters.'}</p><button type="button" class="text-button" on:click={clearFilters}>Show all photos</button></div>{/each}
        {#if visible.length > listLimit}<button type="button" class="show-more" on:click={() => listLimit += 200}>Show more ({visible.length - listLimit} remaining)</button>{/if}
      </div>
      {#if availableSuggestions.length || undoBatch}
        <div class="batch-actions">
          {#if availableSuggestions.length}<button type="button" class="batch-button" on:click={applyBatch}>Apply {availableSuggestions.length} {availableSuggestions.length === 1 ? 'suggestion' : 'suggestions'}</button><small>Applies to the filtered, unreviewed photos. Uncertain rotations stay for manual review.</small>{/if}
          {#if undoBatch}<button type="button" class="text-button" on:click={undoSuggestions}><Undo2 size={14} /> Undo batch</button>{/if}
        </div>
      {/if}
    </aside>
    <section class="editor" aria-label="Photo adjustments">
      {#if memory}
        <div class="editor-heading">
          <div class="photo-title"><h3>{memory.dateFormatted}</h3><time datetime={memory.takenAt} title={formatMemoryCaptureTime(memory, $memoryHeaderSettings.showWeekdays)}>{memory.timeFormatted}</time><span class="decision-status" class:unsaved={draftChanged}>{draftChanged ? 'Unsaved changes' : selectedDecision ? selectedDecision.status === 'keep' ? 'Kept as-is' : 'Saved' : 'Not reviewed'}</span></div>
          <div class="view-actions">
          <button type="button" class:active={expanded} aria-pressed={expanded} aria-keyshortcuts="g" title="Open or close the large gallery (G)" on:click={toggleGallery}><Maximize2 size={15} />{expanded ? 'Back to editor' : 'Large gallery'}</button>
          <button type="button" class="compare-button" class:active={comparing} aria-pressed={comparing} on:click={() => comparing = !comparing}><Eye size={15} />{comparing ? 'Single preview' : 'Compare original'}</button></div>
        </div>
        <div class="editor-content">
          <div class="preview-pane" tabindex="-1" role="region" aria-label="Orientation suggestion preview">
            <div class="preview-pair" class:comparing>
              {#if comparing}
                <div class="preview-stage original-stage">
                  <span class="preview-caption">Original</span>
                  <div class="preview-boundary"><DualCameraFrame size="lg" {reviewSources} primarySrc={memory.primaryPath} secondarySrc={memory.secondaryPath} reviewEdits={defaultPhotoEdits} alt="Original photo layout" /></div>
                </div>
              {/if}
              <div class="preview-stage">
                <span class="preview-caption">{showingSuggestion ? 'Suggested result' : 'Edited result'}</span>
                <div class="preview-boundary"><DualCameraFrame size="lg" {reviewSources} primarySrc={memory.primaryPath} secondarySrc={memory.secondaryPath} reviewEdits={draft} onReviewCorner={pipCorner => draft = { ...draft, pipCorner }} alt="Edited photo layout" /></div>
              </div>
            </div>
            <div class="preview-navigation"><button type="button" aria-label="Previous photo" disabled={visible.findIndex(item => item.id === memory?.id) <= 0} use:holdBrowse={-1}><ChevronLeft size={16} /></button><span>{visible.findIndex(item => item.id === memory?.id) >= 0 ? `${visible.findIndex(item => item.id === memory?.id) + 1} / ${visible.length}` : 'Reviewed photo'}</span><button type="button" aria-label="Next photo" disabled={visible.findIndex(item => item.id === memory?.id) < 0 || visible.findIndex(item => item.id === memory?.id) >= visible.length - 1} use:holdBrowse={1}><ChevronRight size={16} /></button></div>
            {#if noSuggestion}<span class="no-suggestion" role="status">No changes suggested</span>{/if}
            <div class="confidence-readout">
              {#each [memory.primaryPath, memory.secondaryPath] as path, i}
                {#if path}
                  {@const photo = $photoInspections[path]}
                  {@const prediction = photo?.content}
                  <div class="camera-score" title={(i ? 'Secondary is the original inset camera. ' : 'Primary is the original main camera. ') + 'Confidence estimates how certain the detector is about this camera’s rotation. ' + cameraReason(photo)}>
                    <strong>{i ? 'Secondary' : 'Primary'}</strong>
                    {#if prediction}
                      <span class:manual={doubleTurn || !prediction.confident}>
                        {prediction.candidate ? prediction.rotation + '°' : prediction.confident ? 'Upright' : 'Unclear'}
                        {prediction.candidate ? doubleTurn || !prediction.confident ? ' · Review' : ' · Verified' : ''}
                      </span>
                      <b title="Model score, not a guarantee of correct orientation">{prediction.score ? modelScore(prediction.score) : '—'}</b>
                    {:else}<span>{confidenceLabel(photo)}</span>{/if}
                  </div>
                {/if}
              {/each}
            </div>
            <div class="recommendation-slot" aria-label="Suggested adjustments">
              <button type="button" class="suggestion" disabled={!currentSuggestion || showingSuggestion} on:click={applySuggestion}><Eye size={15}/>Preview suggestion</button>
              <button type="button" disabled={originalLayout} on:click={restoreOriginalLayout}><Undo2 size={14}/>Restore original photo</button>
            </div>
          </div>
          <div class="edit-controls">
            <fieldset><legend>Rotate camera</legend>
              <div class="segmented camera-tabs">{#each ['primary', 'secondary', 'both'] as camera}<button type="button" class:active={target === camera} aria-pressed={target === camera} disabled={camera !== 'primary' && !memory.secondaryPath} on:click={() => target = camera as typeof target}>{camera === 'primary' ? 'Primary' : camera === 'secondary' ? 'Secondary' : 'Both'}</button>{/each}</div>
              <p class="target-help">{target === 'primary' ? 'Main camera in the original.' : target === 'secondary' ? 'Inset camera in the original.' : 'Turn each camera by the same amount.'}</p>
              <div class="rotation-buttons"><button type="button" on:click={() => rotate(-90)}><RotateCcw size={16} /> Left 90°</button><button type="button" on:click={() => rotate(90)}><RotateCw size={16} /> Right 90°</button></div>
              <small class="rotation-readout">Primary {draft.primaryRotation}°{memory.secondaryPath ? ` · Secondary ${draft.secondaryRotation}°` : ''}</small>
              <div class="rotation-extras"><button type="button" on:click={() => rotate(180)}>180°</button><button type="button" on:click={flip} aria-pressed={target === 'primary' ? !!draft.primaryFlip : target === 'secondary' ? !!draft.secondaryFlip : !!draft.primaryFlip && !!draft.secondaryFlip}>Flip</button><button type="button" disabled={!canReset} on:click={resetCamera} title="Reset the selected camera">Reset</button></div>
            </fieldset>
            <fieldset class="frame-field"><legend>Export layout</legend>
              <div class="frame-options">{#each ['auto', 'portrait', 'landscape'] as frame}<button type="button" class:active={draft.frame === frame} aria-pressed={draft.frame === frame} on:click={() => { draft = { ...draft, frame: frame as PhotoEdits['frame'] }; }}>{#if frame === 'auto'}<Maximize2 size={18} />{:else if frame === 'portrait'}<RectangleVertical size={18} />{:else}<RectangleHorizontal size={18} />{/if}{frame === 'auto' ? 'Auto' : frame === 'portrait' ? 'Portrait' : 'Landscape'}</button>{/each}</div>
              <small>{draft.frame === 'auto' ? 'Original photo proportions.' : draft.frame === 'portrait' ? '3:4 · full photo with padding.' : '4:3 · full photo with padding.'}</small>
            </fieldset>
            <fieldset class="corner-field"><legend>Inset position</legend>
              <div class="corner-grid">{#each corners as corner}<button type="button" class:active={(draft.pipCorner || 'top-left') === corner} aria-pressed={(draft.pipCorner || 'top-left') === corner} disabled={!memory.secondaryPath} aria-label={corner.replace('-', ' ')} title={corner.replace('-', ' ')} on:click={() => { draft = { ...draft, pipCorner: corner }; }}><span class="corner-frame" style:width="{Math.min(38, 40 * frameRatio)}px" style:height="{Math.min(40, 38 / frameRatio)}px" style:--inset-x="{insetGeometry.marginX}%" style:--inset-y="{insetGeometry.marginY}%" aria-hidden="true"><span class="corner-mark {corner}" style:width="{insetGeometry.width}%" style:height="{insetGeometry.height}%"></span></span></button>{/each}</div>
              <small>{memory.secondaryPath ? 'Position the secondary photo.' : 'This BeReal has no secondary photo.'}</small>
            </fieldset>
          </div>
        </div>
        <footer>
          {#if $photoEditStorageError}<p class="error" role="alert">{$photoEditStorageError}</p>{/if}
          {#if notice}<p class="notice" role="status">{notice}</p>{/if}
          <div class="footer-actions">
            <div>
              <button type="button" disabled={undoIndex < 0} on:click={undoDecision}><Undo2 size={14} /> Undo decision</button>
              <button type="button" disabled={!draftChanged} on:click={() => save()}><Check size={15} /> Save</button>
            </div>
            <div>
              <button type="button" on:click={() => save('keep', true)}>{reviewMode ? 'Reject & next' : 'Keep as-is & next'}</button>
              <button type="button" class="primary-button" disabled={!draftChanged && !reviewMode} on:click={() => save('adjusted', true)}>{reviewMode ? 'Approve & next' : 'Save & next'}</button>
            </div>
          </div>
        </footer>
      {:else}<div class="no-photo"><h3>No photos to review</h3><p>Import a BeReal archive to adjust its photo exports.</p></div>{/if}
    </section>
  </div>
  </div>
</dialog>
{/if}

<style>
  .orientation-dialog { width: min(1480px, calc(100vw - 40px)); max-width: none; height: min(1020px, calc(100dvh - 24px)); max-height: none; margin: auto; padding: 0; border: 1px solid var(--border-medium); border-radius: var(--radius-lg); background: var(--bg-main); color: var(--text-main); overflow: hidden; }
  .review-backdrop {
    position: fixed; inset: 0; padding: 0; margin: 0; border: 0;
    width: 100%; height: 100%; max-width: none; max-height: none;
    background: rgba(0,0,0,0.72); backdrop-filter: blur(8px); overflow: hidden;
  }
  .review-backdrop[open] { display: grid; place-items: center; }
  .review-backdrop::backdrop { background: transparent; }
  .orientation-dialog { display: grid; grid-template-rows: auto minmax(0, 1fr); }
  .dialog-header { display: flex; align-items: center; justify-content: space-between; gap: 20px; padding: 12px 20px; border-bottom: 1px solid var(--border-subtle); }
  h2 { font-size: 21px; font-weight: 650; letter-spacing: -.02em; margin: 0; } h3 { font-size: 13px; font-weight: 600; margin: 0; }
  p { color: var(--text-secondary); font-size: 12px; line-height: 1.6; margin: 5px 0 0; }
  small { display: block; color: var(--text-secondary); font-size: 12px; line-height: 1.55; }
  button { display: inline-flex; gap: 6px; align-items: center; justify-content: center; border: 1px solid var(--border-medium); border-radius: var(--radius-sm); background: var(--bg-card); color: var(--text-main); padding: 8px 10px; font-size: 12px; font-weight: 500; cursor: pointer; transition: background var(--transition-fast), border-color var(--transition-fast); }
  button:hover:not(:disabled) { background: var(--bg-card-hover); border-color: var(--border-focus); } button:disabled { opacity: .45; cursor: default; }
  button:focus-visible, input:focus-visible, summary:focus-visible { outline: 2px solid var(--status-info); outline-offset: 3px; }
  .icon-button { border: 0; background: transparent; padding: 8px; color: var(--text-secondary); }
  .text-button { border: 0; padding: 3px 0; background: transparent; color: var(--text-secondary); font-size: 12px; }
  .text-button:hover:not(:disabled) { background: transparent; color: var(--text-main); }
  .workbench { display: grid; grid-template-columns: 288px minmax(0, 1fr); min-height: 0; }
  aside { display: flex; flex-direction: column; min-height: 0; overflow: auto; border-right: 1px solid var(--border-subtle); background: var(--bg-input); }
  .scan-section { display: grid; gap: 8px; padding: 18px; border-bottom: 1px solid var(--border-subtle); max-height: 46%; overflow: auto; flex-shrink: 0; }
  .section-heading { display: flex; align-items: center; justify-content: space-between; gap: 8px; } .section-heading > :global(svg) { color: var(--text-secondary); }
  .scan-section > p { margin: 0; } .scan-button { width: 100%; background: var(--text-main); border-color: var(--text-main); color: var(--text-inverse); margin: 3px 0; }
  .scan-button:hover:not(:disabled) { color: var(--text-main); }
  .scan-summary { color: var(--text-main); font-weight: 500; } .scan-timing { font-variant-numeric: tabular-nums; }
  .download-button { font-size: 12px; }
  progress { --progress-color: var(--status-info); width: 100%; height: 5px; accent-color: var(--status-info); border: 0; border-radius: 3px; }
  .scan-progress { display: flex; align-items: center; justify-content: space-between; gap: 6px; font-size: 12px; color: var(--text-secondary); font-variant-numeric: tabular-nums; }
  .review-filters { padding: 16px 18px 10px; flex-shrink: 0; }
  .result-count { font-size: 12px; color: var(--text-secondary); font-variant-numeric: tabular-nums; }
  .search-field { position: relative; display: flex; align-items: center; margin-top: 12px; } .search-field > :global(svg) { position: absolute; left: 9px; color: var(--text-secondary); pointer-events: none; }
  label { font-size: 12px; color: var(--text-secondary); }
  .search { width: 100%; padding: 8px; background: var(--bg-main); color: var(--text-main); border: 1px solid var(--border-medium); border-radius: var(--radius-sm); font-size: 12px; }
  .search { padding-left: 30px; } .search::placeholder { color: var(--text-secondary); }
  .filter-field { display: grid; gap: 6px; color: var(--text-secondary); font-size: 12px; }
  .confidence-filter { display: grid; gap: 6px; margin-top: 12px; font-size: 12px; color: var(--text-secondary); }
  .row-confidence { color: var(--status-info); }
  .header-copy { min-width: 0; } .keyboard-hints { display: flex; flex-wrap: wrap; align-items: center; gap: 6px 8px; margin-top: 9px; color: var(--text-secondary); font-size: 12px; } .keyboard-hints > span { display: inline-flex; align-items: center; gap: 4px; white-space: nowrap; }
  .keyboard-hints kbd { padding: 1px 3px; }
  kbd { font: inherit; color: var(--text-main); background: var(--bg-input); border: 1px solid var(--border-medium); border-radius: 3px; padding: 1px 5px; }
  .preview-pane:focus-visible { outline: 1px solid var(--border-medium); outline-offset: -1px; }
  .status-filter { display: grid; gap: 6px; margin-top: 12px; font-size: 12px; color: var(--text-secondary); } .status-filter :global(.filter-select-trigger) { flex: 1; }
  summary { display: flex; align-items: center; gap: 7px; list-style: none; cursor: pointer; color: var(--text-secondary); font-size: 12px; } summary::-webkit-details-marker { display: none; } summary > :global(svg:last-child) { margin-left: auto; transition: transform var(--transition-fast); } details[open] > summary > :global(svg:last-child) { transform: rotate(180deg); }
  .filters-panel { margin-top: 12px; } .filter-options { display: grid; gap: 10px; margin-top: 12px; }
  .memory-list { flex: 1 0 120px; min-height: 80px; overflow: auto; padding: 0 8px 10px; }
  .memory-row { display: flex; align-items: stretch; flex-direction: column; gap: 5px; width: 100%; text-align: left; background: transparent; border: 1px solid transparent; padding: 11px 10px; margin: 2px 0; }
  .row-date { display: flex; align-items: center; justify-content: space-between; font-size: 12px; } .row-date > :global(svg) { color: var(--status-success); }
  .memory-row small { font-size: 12px; } .memory-row.selected { background: var(--bg-card-hover); border-color: var(--border-medium); } .memory-row.selected .row-date { color: var(--status-info); }
  .empty-list { padding: 12px 10px; } .empty-list .text-button { margin-top: 8px; color: var(--status-info); } .show-more { width: 100%; }
  .batch-actions { padding: 12px 18px; border-top: 1px solid var(--border-subtle); display: grid; gap: 7px; flex-shrink: 0; } .batch-button { width: 100%; } .batch-actions small { font-size: 12px; }
  .editor { display: grid; grid-template-rows: auto minmax(0, 1fr) auto; min-width: 0; min-height: 0; }
  .editor-heading { display: flex; justify-content: space-between; align-items: center; gap: 12px; padding: 16px 20px; }
  .photo-title { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 12px; } .photo-title h3 { font-size: 14px; } .photo-title > span { font-size: 12px; color: var(--text-secondary); }
  .photo-title .decision-status { border-left: 1px solid var(--border-medium); padding-left: 12px; } .photo-title .unsaved { color: var(--status-warning); } .compare-button { flex-shrink: 0; font-size: 12px; }
  .editor-content { display: grid; grid-template-columns: minmax(0, 1fr) 268px; min-height: 0; }
  .preview-pane { display: flex; flex-direction: column; gap: 12px; min-width: 0; min-height: 0; padding: 0 18px 16px 20px; overflow: auto; }
  .preview-pair { display: grid; grid-template-columns: minmax(0, 1fr); flex: 1; min-height: 220px; gap: 12px; }
  .preview-pair.comparing { grid-template-columns: repeat(2, minmax(0, 1fr)); }
  .preview-stage { position: relative; container-type: size; flex: 1; min-height: 160px; display: flex; justify-content: center; align-items: center; background: var(--bg-card); border-radius: var(--radius-md); padding: 32px 12px 12px; }
  .preview-caption { font-weight: 600; position: absolute; top: 10px; left: 12px; color: var(--text-secondary); font-size: 12px; } .comparing .preview-stage:not(.original-stage) .preview-caption { color: var(--status-info); }
  .preview-pane { gap: 8px; scrollbar-gutter: stable; }
  .preview-pair { min-height: 160px; }
  .preview-boundary { display: grid; place-items: center; container-type: size; width: 100%; height: 100%; min-height: 0; min-width: 0; }
  .recommendation-slot { display: flex; justify-content: center; gap: 6px; flex: none; }
  .recommendation-slot button { padding-inline: 8px; }
  .suggestion:not(:disabled) { color: var(--status-info); }
  .preview-navigation button { touch-action: none; user-select: none; }
  .dialog-header { flex-wrap: wrap; gap: 8px; }
  .dialog-header .header-copy { flex: 1; }
  .dialog-header .keyboard-hints { flex-basis: 100%; margin-top: 0; }
  .footer-actions { flex-wrap: wrap; }
  .photo-title { display: grid; grid-template-columns: minmax(0, max-content) auto; gap: 2px 10px; min-width: 0; flex: 1; }
  .photo-title time { color: var(--status-info); font-size: 15px; font-weight: 550; font-variant-numeric: tabular-nums; }
  .photo-title h3 { font-size: 16px; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  .photo-title .decision-status { grid-column: 1 / -1; height: 18px; border-left: 0; padding-left: 0; }
  .editor-heading { min-height: 64px; padding-top: 10px; padding-bottom: 10px; }
  .view-actions button { min-width: 124px; }
  .notice { height: 32px; overflow: auto; line-height: 16px; }
  .preview-navigation { height: 34px; flex: 0 0 34px; }
  .preview-navigation > span { min-width: 86px; text-align: center; }
  .footer-actions > div:last-child > button:last-child { min-width: 110px; }
  .edit-controls { padding: 0 18px 18px; border-left: 1px solid var(--border-subtle); overflow: auto; }
  fieldset { border: 0; padding: 0; margin: 0; min-width: 0; } fieldset + fieldset { margin-top: 18px; padding-top: 14px; border-top: 1px solid var(--border-subtle); }
  legend { float: left; width: 100%; font-size: 12px; font-weight: 600; margin-bottom: 8px; } legend + * { clear: both; }
  .segmented { display: flex; gap: 2px; padding: 3px; background: var(--bg-input); border-radius: var(--radius-sm); }
  .segmented button { flex: 1; background: transparent; border-color: transparent; padding: 6px 5px; font-size: 12px; }
  button.active { background: var(--bg-card-hover); border-color: var(--border-focus); color: var(--text-main); }
  .target-help { font-size: 12px; margin-top: 8px; min-height: 18px; }
  .rotation-buttons { display: grid; grid-template-columns: 1fr 1fr; gap: 6px; margin: 10px 0 8px; } .rotation-buttons button { padding: 9px 4px; font-size: 12px; }
  .rotation-readout { font-size: 12px; font-variant-numeric: tabular-nums; } .rotation-extras { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 6px; margin-top: 9px; } .rotation-extras button { min-height: 34px; padding: 7px 4px; gap: 4px; font-size: 12px; white-space: nowrap; }
  .frame-options { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 5px; } .frame-options button { flex-direction: column; gap: 7px; padding: 10px 2px; font-size: 12px; } .frame-field small, .corner-field small { margin-top: 7px; font-size: 12px; }
  .corner-grid { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 5px; } .corner-grid button { padding: 6px 4px; height: 56px; min-height: 56px; }
  .corner-frame { position: relative; flex-shrink: 0; border: 1px solid var(--text-secondary); border-radius: 3px; } .corner-mark { position: absolute; box-sizing: border-box; border: 1px solid currentColor; background: var(--text-secondary); border-radius: 2px; } .corner-grid button.active .corner-mark { background: var(--status-info); border-color: var(--status-info); }
  .top-left { top: var(--inset-y); left: var(--inset-x); } .top-right { top: var(--inset-y); right: var(--inset-x); } .bottom-left { bottom: var(--inset-y); left: var(--inset-x); } .bottom-right { bottom: var(--inset-y); right: var(--inset-x); }
  .error { color: var(--status-error); } footer { padding: 10px 20px 16px; border-top: 1px solid var(--border-subtle); background: var(--bg-main); } .notice { font-size: 12px; margin: 0 0 10px; min-height: 18px; }
  .footer-actions { display: flex; justify-content: space-between; align-items: center; gap: 10px; } .footer-actions > div { display: flex; flex-wrap: wrap; gap: 6px; }
  .primary-button { color: var(--text-inverse); background: var(--status-info); border-color: var(--status-info); } .primary-button:hover:not(:disabled) { background: #7dd3fc; color: var(--text-inverse); border-color: #7dd3fc; }
  .no-photo { padding: 24px; }
  .view-actions { flex-shrink: 0; display: flex; flex-wrap: wrap; gap: 6px; }
  .view-actions button { font-size: 12px; }
  .review-button { width: 100%; margin-bottom: 16px; }
  .preview-navigation { display: flex; justify-content: center; align-items: center; gap: 16px; font-size: 12px; color: var(--text-secondary); font-variant-numeric: tabular-nums; }
  .orientation-dialog.expanded { width: calc(100vw - 24px); height: calc(100dvh - 24px); }
  .hide-controls .editor-content { grid-template-columns: minmax(0, 1fr); }
  .hide-controls .edit-controls { display: none; }
  .expanded .preview-pane { padding-right: 20px; }
  .memory-row:nth-child(n+12) { content-visibility: auto; contain-intrinsic-size: auto 57px; }
  .confidence-readout { display: grid; grid-auto-flow: column; grid-auto-columns: 1fr; gap: 8px; flex: 0 0 54px; }
  .camera-score { display: grid; grid-template-columns: 1fr auto; align-items: center; gap: 2px 6px; padding: 7px 12px; background: var(--bg-card); border-radius: var(--radius-sm); font-size: 13px; }
  .camera-score strong { font-weight: 600; }
  .camera-score span { grid-row: 2; color: var(--text-secondary); }
  .camera-score .manual { color: var(--status-warning); }
  .camera-score b { grid-area: 1 / 2 / 3; font-size: 16px; color: var(--status-info); font-variant-numeric: tabular-nums; }
  .hide-sidebar .workbench { grid-template-columns: minmax(0,1fr); }
  .hide-sidebar aside { display: none; }
  @media (min-width: 1100px) {
  .expanded .confidence-readout { flex-basis: 36px; }
  .expanded .preview-caption { font-size: 14px; }
  .expanded .camera-score { grid-template-columns: auto 1fr auto; gap: 10px; }
  .expanded .camera-score span { grid-area: 1 / 2; }
  .expanded .camera-score b { grid-area: 1 / 3; }
  }
  .scan-section, .review-filters, .batch-actions { padding: 12px 14px; }
  .review-button { margin-bottom: 10px; }
  .scan-section > p:first-of-type { display: none; }
  .status-filter, .confidence-filter, .search-field, .filters-panel { margin-top: 8px; }
  .notice { height: auto; margin-bottom: 6px; }
  footer { padding: 8px 16px 12px; }
  @media (max-width: 1120px) {
    .keyboard-hints { gap: 4px; }
    .keyboard-hints > span { gap: 2px; }
    .camera-score { padding: 6px; font-size: 12px; }
    .camera-score b { font-size: 13px; }
    .footer-actions button { font-size: 12px; padding: 8px 6px; }
    .rotation-extras button, .frame-options button { font-size: 11px; }
    .rotation-extras button :global(svg) { display: none; }
    .view-actions button { min-width: auto; }
  }
  @media (max-width: 760px) { .preview-pair.comparing { min-height: 300px; } .preview-stage { padding-left: 6px; padding-right: 6px; } }
  @media (max-width: 1050px) { .workbench { grid-template-columns: 238px minmax(0, 1fr); } .editor-content { grid-template-columns: minmax(0, 1fr) 216px; } .edit-controls { padding: 0 12px 0; } fieldset + fieldset { margin-top: 8px; padding-top: 6px; } .preview-pane { padding-left: 16px; padding-right: 12px; } .editor-heading { padding: 10px 16px; } .scan-section, .review-filters, .batch-actions { padding-left: 14px; padding-right: 14px; } }
  @media (max-width: 760px) { .orientation-dialog { width: calc(100vw - 16px); height: calc(100dvh - 24px); } .workbench { grid-template-columns: 210px minmax(0, 1fr); } .editor-content { display: flex; flex-direction: column; overflow: auto; } .preview-pane { overflow: visible; flex-shrink: 0; min-height: 320px; } .preview-stage { min-height: 220px; } .edit-controls { overflow: visible; border-left: 0; padding: 16px; } .editor-heading, .photo-title { align-items: flex-start; } .editor-heading { flex-direction: column; } .footer-actions { align-items: flex-start; } footer { padding: 10px 12px; } }
  @media (max-width: 960px) {
    .recommendation-slot button { padding-inline: 4px; font-size: 11px; }
    .recommendation-slot button :global(svg) { display: none; }
    .camera-score { grid-template-columns: 1fr; }
    .camera-score b { grid-area: auto; }
    .confidence-readout { flex-basis: auto; }
  }
  .intro { display: flex; align-items: center; gap: 14px; flex-basis: 100%; font-size: 13px; color: var(--text-secondary); }
  .intro button { flex-shrink: 0; }
  .preview-pane { position: relative; }
  .no-suggestion { position: absolute; top: 14px; z-index: 4; align-self: center; border-radius: 7px; background: var(--bg-card); padding: 7px 12px; font-size: 13px; animation: fade-away 2.8s forwards; }
  @keyframes fade-away { 80% { opacity: 1; } 100% { opacity: 0; } }
  .preview-pane .confidence-readout { display: flex; flex-wrap: wrap; justify-content: center; align-self: center; flex: 0 0 auto; }
  .confidence-readout .camera-score { display: inline-flex; gap: 5px; font-size: 11px; padding: 3px 6px; cursor: help; }
  .confidence-readout .camera-score b { font-size: 12px; }
  .rotation-extras button[aria-pressed="true"] { color: var(--status-info); }
</style>
