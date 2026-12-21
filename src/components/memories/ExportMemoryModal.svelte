<script lang="ts">
  import { DEFAULT_IMAGE_QUALITY } from '$lib/exportDefaults';
  import {
    exportModalState,
    closeExportModal,
    photoExportPreferences,
    videoExportPreferences,
    btsExportPreferences,
    isMemoryVideo,
    getSafeImageSrc,
    globalPerspective,
    type VideoExportPreferences,
    getFormattedExportFilename,
    memoryExportSavePath,
  } from '$lib/memoriesStore';
  import { saveWithFeedback } from '$lib/downloadMemory';
  import type { PhotoEdits, PipCorner } from '$lib/types';
  import { save } from '@tauri-apps/plugin-dialog';
  import X from 'lucide-svelte/icons/circle-x';
  import Download from 'lucide-svelte/icons/download';
  import Layers from 'lucide-svelte/icons/layers';
  import Columns2 from 'lucide-svelte/icons/columns-2';
  import Camera from 'lucide-svelte/icons/camera';
  import User from 'lucide-svelte/icons/circle-user';
  import Film from 'lucide-svelte/icons/film';
  import Sparkles from 'lucide-svelte/icons/sparkles';
  import Loader2 from 'lucide-svelte/icons/loader-circle';
  import CircleHelp from 'lucide-svelte/icons/circle-help';
  import ArrowLeftRight from 'lucide-svelte/icons/arrow-left-right';
  import RotateCw from 'lucide-svelte/icons/rotate-cw';
  import Undo2 from 'lucide-svelte/icons/undo-2';
  import SlidersHorizontal from 'lucide-svelte/icons/sliders-horizontal';
  import PhotoPreview from './PhotoPreview.svelte';
  import ExportImageFormat from './ExportImageFormat.svelte';
  import ExportMetadata from './ExportMetadata.svelte';
  import Toggle from '$components/Toggle.svelte';
  import ExportCaptureTimezone from './ExportCaptureTimezone.svelte';
  import { getSystemTimezone } from '$lib/timezones';
  import { defaultPhotoEdits, getPhotoEdits, getSavedPhotoEdit, openOrientationEditor, savedPhotoEdits } from '$lib/photoEdits';

  let isExporting = false;
  let exportError = '';

  $: state = $exportModalState;
  $: memory = state?.memory;
  $: isVideo = isMemoryVideo(memory);
  $: primaryIsVideo = !!memory?.isVideo || isVideoPreviewPath(memory?.primaryPath);
  $: secondaryIsVideo = isVideoPreviewPath(memory?.secondaryPath);

  function isVideoPreviewPath(path?: string) {
    return !!path && (/\.(mp4|mov|m4v|webm)([?#]|$)/i.test(path) || path.startsWith('data:video/'));
  }

  type AnyExportType = 'combined_pip' | 'combined_sidebyside' | 'primary_only' | 'secondary_only' | 'bts_only' | 'motion_photo' | 'apple_live_photo' | 'apple_live_photo_pvt';

  let selectedType: AnyExportType = 'combined_pip';
  let selectedFormat: 'Jpeg' | 'Png' | 'WebP' = 'Jpeg';
  let selectedCorner: PipCorner = 'top-left';
  let frameOverride: PhotoEdits['frame'] | null = null;
  import ChevronDown from 'lucide-svelte/icons/chevron-down';
  let rotationOpen = false;
  let primaryRotationOffset = 0;
  let secondaryRotationOffset = 0;
  let imageQuality: number = DEFAULT_IMAGE_QUALITY;
  let embedExif = true;
  let embedGps = true;
  let fallbackTimezone = getSystemTimezone();
  let makeDefault = false;
  let initializedMemoryId: string | undefined;

  const cornerLabels: Record<PipCorner, string> = {
    'top-left': 'Top-Left (Default)',
    'top-right': 'Top-Right',
    'bottom-left': 'Bottom-Left',
    'bottom-right': 'Bottom-Right',
  };

  $: isPipApplicable = (selectedType === 'combined_pip' || selectedType === 'motion_photo' || selectedType === 'apple_live_photo' || selectedType === 'apple_live_photo_pvt') && !!memory?.secondaryPath;
  $: isEditablePhoto = !isVideo && ['combined_pip', 'combined_sidebyside', 'primary_only', 'secondary_only'].includes(selectedType);
  $: photoEdits = $savedPhotoEdits && memory ? getPhotoEdits(memory.primaryPath || '') : { ...defaultPhotoEdits };
  let swapOverride: boolean | undefined;
  $: exportSwapped = isEditablePhoto && !!memory?.secondaryPath && (swapOverride ?? ($globalPerspective === 'secondary'));
  $: exportPrimaryPath = exportSwapped ? memory?.secondaryPath : memory?.primaryPath;
  $: exportSecondaryPath = exportSwapped ? memory?.primaryPath : memory?.secondaryPath;
  $: primaryRotation = (photoEdits.primaryRotation + primaryRotationOffset) % 360;
  $: secondaryRotation = (photoEdits.secondaryRotation + secondaryRotationOffset) % 360;
  $: effectivePhotoEdits = {
    primaryFlip: exportSwapped ? photoEdits.secondaryFlip : photoEdits.primaryFlip,
      secondaryFlip: exportSwapped ? photoEdits.primaryFlip : photoEdits.secondaryFlip,
      primaryRotation: exportSwapped ? secondaryRotation : primaryRotation,
    secondaryRotation: exportSwapped ? primaryRotation : secondaryRotation,
    frame: frameOverride ?? photoEdits.frame,
    pipCorner: selectedCorner,
  };
  $: hasLayoutEdits = photoEdits.primaryFlip || photoEdits.secondaryFlip || exportSwapped || primaryRotation !== 0 || secondaryRotation !== 0 ||
    effectivePhotoEdits.frame !== 'auto' || selectedCorner !== 'top-left';
  $: if (state?.isOpen && memory && $savedPhotoEdits) {
    const savedCorner = getSavedPhotoEdit(memory.primaryPath || '')?.edits.pipCorner;
    if (!isVideo && savedCorner && !state.initialCorner) selectedCorner = savedCorner;
  }

  // Sync state when modal is opened for a specific memory
  $: if (!state?.isOpen) initializedMemoryId = undefined;
  $: if (state?.isOpen && memory && initializedMemoryId !== memory.id) {
    initializedMemoryId = memory.id;
    exportError = '';
    isExporting = false;
    frameOverride = null;
    rotationOpen = false;
    primaryRotationOffset = 0;
    secondaryRotationOffset = 0;
    fallbackTimezone = getSystemTimezone();
    swapOverride = state.initialSwapped;
    const initialCorner = state.initialCorner;
    const savedCorner = getSavedPhotoEdit(memory.primaryPath || '')?.edits.pipCorner;
    if (initialCorner) {
      selectedCorner = initialCorner;
    } else if (!isVideo && savedCorner) {
      selectedCorner = savedCorner;
    } else if (isVideo) {
      selectedCorner = $videoExportPreferences.pipCorner || 'top-left';
    } else {
      selectedCorner = $photoExportPreferences.pipCorner || 'top-left';
    }

    if (isVideo) {
      selectedType = $videoExportPreferences.exportType || 'combined_pip';
      embedGps = $videoExportPreferences.embedGps ?? true;
      makeDefault = $videoExportPreferences.isDefaultSet ?? false;
    } else {
      selectedType = $photoExportPreferences.exportType || 'combined_pip';
      selectedFormat = $photoExportPreferences.format || 'Jpeg';
      imageQuality = $photoExportPreferences.quality || DEFAULT_IMAGE_QUALITY;
      embedExif = $photoExportPreferences.embedExif ?? true;
      embedGps = $photoExportPreferences.embedGps ?? true;
      makeDefault = $photoExportPreferences.isDefaultSet ?? false;
    }
  }

  $: if (memory && !memory.secondaryPath && (selectedType === 'combined_pip' || selectedType === 'combined_sidebyside' || selectedType === 'secondary_only')) {
    selectedType = 'primary_only';
  }

  $: if (memory && isVideo && (selectedType === 'motion_photo' || selectedType === 'apple_live_photo' || selectedType === 'apple_live_photo_pvt')) {
    selectedType = 'combined_pip';
  }

  $: if (memory && !memory.btsPath && (selectedType === 'bts_only' || selectedType === 'motion_photo' || selectedType === 'apple_live_photo' || selectedType === 'apple_live_photo_pvt')) {
    selectedType = 'combined_pip';
  }

  // Force JPEG for motion photos and Apple Live Photos
  $: if (selectedType === 'motion_photo' || selectedType === 'apple_live_photo' || selectedType === 'apple_live_photo_pvt') {
    if (selectedFormat !== 'Jpeg') {
      selectedFormat = 'Jpeg';
    }
  }

  function swapExportCameras() {
    if (memory?.primaryPath && memory.secondaryPath) {
      swapOverride = !exportSwapped;
    }
  }

  function rotateExportCamera(view: 'primary' | 'secondary') {
    if ((view === 'secondary') !== exportSwapped) {
      secondaryRotationOffset = (secondaryRotationOffset + 90) % 360;
    } else {
      primaryRotationOffset = (primaryRotationOffset + 90) % 360;
    }
  }

  function resetPhotoLayout() {
    primaryRotationOffset = (360 - photoEdits.primaryRotation) % 360;
    secondaryRotationOffset = (360 - photoEdits.secondaryRotation) % 360;
    frameOverride = 'auto';
    selectedCorner = 'top-left';
    if (exportSwapped && memory?.primaryPath) {
      swapOverride = false;
    }
  }

  async function handleConfirmExport() {
    if (!memory || !exportPrimaryPath) return;
    const session = state;
    const editsSnapshot = { ...effectivePhotoEdits };
    const primaryPath = exportPrimaryPath;
    const secondaryPath = exportSecondaryPath;

    try {
      isExporting = true;
      exportError = '';

      const isVideoExport = isVideo || selectedType === 'bts_only';
      const ext = selectedType === 'apple_live_photo_pvt' ? 'pvt' : isVideoExport ? 'mp4' : selectedFormat.toLowerCase() === 'png' ? 'png' : selectedFormat.toLowerCase() === 'webp' ? 'webp' : 'jpg';
      const captureZone = memory.timezoneOverride ?? memory.timezone ?? fallbackTimezone;
      const defaultFilename = getFormattedExportFilename({ ...memory, timezoneOverride: captureZone }, selectedType, ext, exportSwapped);

      const filters = isVideoExport
        ? [{ name: 'MP4 Video', extensions: ['mp4'] }]
        : selectedType === 'apple_live_photo_pvt'
          ? [{ name: 'Apple Live Photo package (.pvt)', extensions: ['pvt'] }]
        : selectedType === 'apple_live_photo'
          ? [{ name: 'Apple Live Photo (.jpg + .mov)', extensions: ['jpg'] }]
          : [{ name: `${selectedFormat} Image`, extensions: [ext] }];

      const savePath = await save({
        defaultPath: await memoryExportSavePath(defaultFilename),
        filters,
      });

      if (state !== session) return;
      if (!savePath) {
        isExporting = false;
        return;
      }

      await saveWithFeedback({
        memoryIndex: memory.index,
        primaryPath,
        secondaryPath,
        btsPath: memory.btsPath,
        outputPath: savePath,
        exportType: selectedType,
        format: isVideoExport ? 'Jpeg' : selectedFormat,
        quality: imageQuality,
        embedExif: isVideoExport ? true : embedExif,
        takenAt: memory.takenAt,
        fallbackTimezone: captureZone,
        latitude: (isVideoExport || embedExif) && embedGps && memory.location ? memory.location.latitude : undefined,
        longitude: (isVideoExport || embedExif) && embedGps && memory.location ? memory.location.longitude : undefined,
        caption: embedExif ? memory.caption : undefined,
        pipCorner: editsSnapshot.pipCorner,
        photoEdits: editsSnapshot,
      }, 'export');

      if (state !== session) return;
      // A cancelled or failed save must not change one-click download defaults.
      // Keep a viewer-only corner local unless the user explicitly makes it a default.
      if (selectedType === 'bts_only') {
        btsExportPreferences.set({ exportType: 'bts_only', isDefaultSet: makeDefault });
      } else if (isVideo) {
        videoExportPreferences.set({
          exportType: makeDefault ? selectedType as VideoExportPreferences['exportType'] : $videoExportPreferences.exportType,
          embedGps: makeDefault ? embedGps : $videoExportPreferences.embedGps, isDefaultSet: makeDefault,
          pipCorner: makeDefault ? selectedCorner : $videoExportPreferences.pipCorner,
        });
      } else {
        photoExportPreferences.set({
          exportType: makeDefault ? selectedType : $photoExportPreferences.exportType, format: makeDefault ? selectedFormat : $photoExportPreferences.format,
          quality: makeDefault ? imageQuality : $photoExportPreferences.quality,
          embedExif: makeDefault ? embedExif : $photoExportPreferences.embedExif,
          embedGps: makeDefault ? embedGps : $photoExportPreferences.embedGps, isDefaultSet: makeDefault,
          pipCorner: makeDefault ? selectedCorner : $photoExportPreferences.pipCorner,
        });
      }
      closeExportModal();
    } catch (err) {
      if (state !== session) return;
      console.error('Failed to export memory:', err);
      exportError = `Export failed: ${err instanceof Error ? err.message : String(err)}`;
    } finally {
      if (state === session) isExporting = false;
    }
  }
</script>

{#if state.isOpen && memory}
  <div
    class="modal-backdrop"
    on:click={(e) => e.target === e.currentTarget && closeExportModal()}
    role="presentation"
  >
    <div class="modal-card">
      <!-- Header -->
      <div class="modal-header">
        <div class="header-title-group">
          <div class="icon-wrap">
            <Download size={18} class="text-sky-400" />
          </div>
          <div>
            <h3 class="modal-title">Export BeReal memory</h3>
            <p class="modal-subtitle">{memory.dateFormatted} • {memory.timeFormatted}</p>
          </div>
        </div>

        <button
          type="button"
          class="close-btn"
          on:click={closeExportModal}
          title="Close export dialog"
        >
          <X size={16} />
        </button>
      </div>

      <!-- Body: Export Types Matrix -->
      <div class="modal-body">
        <div class="section-label">SELECT EXPORT FORMAT</div>

        <div class="format-options-grid">
          <!-- Option: Combined PIP -->
          <label
            class="format-option-card"
            class:selected={selectedType === 'combined_pip'}
            class:disabled={!memory.secondaryPath}
          >
            <input
              type="radio"
              name="exportType"
              value="combined_pip"
              bind:group={selectedType}
              disabled={!memory.secondaryPath}
            />
            <div class="option-icon-box">
              <Layers size={18} />
            </div>
            <div class="option-text">
              <span class="option-name">{isVideo ? 'PIP Video' : 'Picture-in-Picture'}</span>
              <span class="option-desc">{isVideo ? 'Main video with selfie inset (.mp4)' : 'Main photo + selfie camera inset'}</span>
            </div>
          </label>

          <!-- Option: Side-by-Side -->
          <label
            class="format-option-card"
            class:selected={selectedType === 'combined_sidebyside'}
            class:disabled={!memory.secondaryPath}
          >
            <input
              type="radio"
              name="exportType"
              value="combined_sidebyside"
              bind:group={selectedType}
              disabled={!memory.secondaryPath}
            />
            <div class="option-icon-box">
              <Columns2 size={18} />
            </div>
            <div class="option-text">
              <span class="option-name">{isVideo ? 'Side-by-Side Video' : 'Side-by-Side'}</span>
              <span class="option-desc">{isVideo ? 'Both video angles side by side' : 'Both cameras side by side'}</span>
            </div>
          </label>

          <!-- Option: Main Camera -->
          <label
            class="format-option-card"
            class:selected={selectedType === 'primary_only'}
          >
            <input
              type="radio"
              name="exportType"
              value="primary_only"
              bind:group={selectedType}
            />
            <div class="option-icon-box">
              <Camera size={18} />
            </div>
            <div class="option-text">
              <span class="option-name">{isVideo ? 'Main Video Only' : 'Main Camera Only'}</span>
              <span class="option-desc">{isVideo ? 'Primary camera video clip (.mp4)' : 'High-res primary photo'}</span>
            </div>
          </label>

          <!-- Option: Selfie Camera -->
          <label
            class="format-option-card"
            class:selected={selectedType === 'secondary_only'}
            class:disabled={!memory.secondaryPath}
          >
            <input
              type="radio"
              name="exportType"
              value="secondary_only"
              bind:group={selectedType}
              disabled={!memory.secondaryPath}
            />
            <div class="option-icon-box">
              <User size={18} />
            </div>
            <div class="option-text">
              <span class="option-name">{isVideo ? 'Selfie Video Only' : 'Selfie Camera Only'}</span>
              <span class="option-desc">{isVideo ? 'Front-facing selfie video (.mp4)' : 'Front-facing camera photo'}</span>
            </div>
          </label>

          <!-- Option: BTS clip (if available) -->
          {#if memory.btsPath}
            <label
              class="format-option-card"
              class:selected={selectedType === 'bts_only'}
            >
              <input
                type="radio"
                name="exportType"
                value="bts_only"
                bind:group={selectedType}
              />
              <div class="option-icon-box text-amber-400">
                <Film size={18} />
              </div>
              <div class="option-text">
                <span class="option-name">BTS clip</span>
                <span class="option-desc">Behind-the-scenes clip (.mp4)</span>
              </div>
            </label>

            <!-- Option: Motion Photo (Samsung & Google) (Only for photo memories) -->
            {#if !isVideo}
              <label
                class="format-option-card"
                class:selected={selectedType === 'motion_photo'}
              >
                <input
                  type="radio"
                  name="exportType"
                  value="motion_photo"
                  bind:group={selectedType}
                />
                <div class="option-icon-box text-emerald-400">
                  <Sparkles size={18} />
                </div>
                <div class="option-text">
                  <span class="option-name">Motion Photo (Android)</span>
                  <span class="option-desc">Samsung SEFH &amp; Google XMP</span>
                </div>
              </label>

              <!-- Option: Apple Live Photo (Pair) -->
              <label
                class="format-option-card"
                class:selected={selectedType === 'apple_live_photo'}
              >
                <input
                  type="radio"
                  name="exportType"
                  value="apple_live_photo"
                  bind:group={selectedType}
                />
                <div class="option-icon-box text-sky-400">
                  <Sparkles size={18} />
                </div>
                <div class="option-text">
                  <span class="option-name">Apple Live Photo (iOS)</span>
                  <span class="option-desc">JPG + MOV with matching Apple metadata</span>
                </div>
              </label>

              <label
                class="format-option-card"
                class:selected={selectedType === 'apple_live_photo_pvt'}
              >
                <input
                  type="radio"
                  name="exportType"
                  value="apple_live_photo_pvt"
                  bind:group={selectedType}
                />
                <div class="option-icon-box text-sky-400">
                  <Sparkles size={18} />
                </div>
                <div class="option-text">
                  <span class="option-name">Apple Live Photo package</span>
                  <span class="option-desc">Transfer .pvt folder, then open on Mac</span>
                </div>
              </label>
            {/if}
          {/if}
        </div>

        {#if selectedType === 'apple_live_photo' || selectedType === 'apple_live_photo_pvt'}
          <details class="apple-import-help">
            <summary><CircleHelp size={14} /> How to import on Mac or iPhone</summary>
            <div class="apple-import-steps">
              {#if selectedType === 'apple_live_photo_pvt'}
                <p><strong>Mac:</strong> If you transferred a ZIP, extract it. Double-click the .pvt folder in Finder, then check for one Live Photo in Photos.</p>
              {:else}
                <p><strong>Mac:</strong> Import the JPG and MOV together in Photos. For the tested transfer route, choose the .pvt package above.</p>
              {/if}
              <p><strong>iPhone:</strong> Sync the imported Live Photo from Mac Photos with iCloud Photos, or AirDrop it from Mac Photos.</p>
            </div>
          </details>
        {/if}

        <!-- Secondary Camera Corner Selection (Only for PIP-based layouts) -->
        {#if isEditablePhoto && exportPrimaryPath}
          <div class="orientation-export-preview">
            <div class="export-preview-frame">
              <PhotoPreview fill primaryPath={exportPrimaryPath} secondaryPath={exportSecondaryPath} kind={selectedType} edits={effectivePhotoEdits} />
            </div>
            <div class="export-preview-actions" role="group" aria-label="Camera controls">
              {#if memory.secondaryPath}
                <button type="button" on:click={swapExportCameras} aria-pressed={exportSwapped} disabled={isExporting}><ArrowLeftRight size={14} /> Swap cameras</button>
              {/if}
              <button type="button" aria-expanded={rotationOpen} disabled={isExporting} on:click={() => rotationOpen = !rotationOpen}>
                <RotateCw size={14} /> Rotation <ChevronDown size={14} />
              </button>
            </div>
            {#if rotationOpen}
              <div class="export-preview-actions rotation-options" role="group" aria-label="Rotate clockwise by 90 degrees">
                {#if selectedType === 'primary_only' || selectedType === 'secondary_only'}
                  <button type="button" on:click={() => rotateExportCamera(selectedType === 'secondary_only' ? 'secondary' : 'primary')} disabled={isExporting}><RotateCw size={14} /> Rotate photo</button>
                {:else}
                  <button type="button" on:click={() => rotateExportCamera('primary')} disabled={isExporting}><RotateCw size={14} /> Rotate main</button>
                  {#if exportSecondaryPath}
                    <button type="button" on:click={() => rotateExportCamera('secondary')} disabled={isExporting}><RotateCw size={14} /> {selectedType === 'combined_pip' ? 'Rotate inset' : 'Rotate second'}</button>
                  {/if}
                {/if}
              </div>
            {/if}
            <div class="export-frame-picker" role="group" aria-label="Export frame"><span>Frame</span>{#each ['auto', 'portrait', 'landscape'] as frame}<button type="button" class:chosen={effectivePhotoEdits.frame === frame} on:click={() => frameOverride = frame as PhotoEdits['frame']}>{frame === 'auto' ? 'Auto' : frame === 'portrait' ? 'Portrait' : 'Landscape'}</button>{/each}</div>
            <div class="export-preview-actions" role="group" aria-label="Photo layout">
              <button type="button" on:click={() => openOrientationEditor(memory)} disabled={isExporting}><SlidersHorizontal size={14} /> Edit…</button>
              <button type="button" on:click={resetPhotoLayout} disabled={isExporting || !hasLayoutEdits}><Undo2 size={14} /> Reset photo layout</button>
            </div>
          </div>
        {:else if !isVideo && (photoEdits.primaryFlip || photoEdits.secondaryFlip || photoEdits.primaryRotation || photoEdits.secondaryRotation || photoEdits.frame !== 'auto')}
          <p class="orientation-export-note">Photo orientation adjustments apply to still-photo exports. Motion and Live Photos keep their original layout to match the video.</p>
        {/if}
        {#if isPipApplicable}
          <div class="corner-selection-section" class:photo-corners={isEditablePhoto}>
            <div class="section-label-row">
              <span class="section-label">SECONDARY VIEW PLACEMENT</span>
              <span class="format-req-badge">{cornerLabels[selectedCorner]}</span>
            </div>

            <div class="corner-selector-container">
              <!-- Interactive Visual Mini Canvas -->
              <div class="mini-canvas-card">
                {#if exportPrimaryPath}
                  {@render cornerPreviewMedia(exportPrimaryPath, primaryIsVideo, 'mini-primary-media')}
                {:else}
                  <div class="mini-empty-bg"></div>
                {/if}

                {#each [
                  { corner: 'top-left', label: 'top left', arrow: '↖' },
                  { corner: 'top-right', label: 'top right', arrow: '↗' },
                  { corner: 'bottom-left', label: 'bottom left', arrow: '↙' },
                  { corner: 'bottom-right', label: 'bottom right', arrow: '↘' },
                ] as { corner, label, arrow }}
                  <button
                    type="button"
                    class="mini-corner-quadrant {corner}"
                    class:active={selectedCorner === corner}
                    aria-pressed={selectedCorner === corner}
                    aria-label="Place secondary in {label}"
                    on:click={() => (selectedCorner = corner as PipCorner)}
                    title="Place secondary in {label}"
                  >
                    {#if selectedCorner === corner}
                      <div class="mini-pip-preview">
                        {#if exportSecondaryPath}
                          {@render cornerPreviewMedia(exportSecondaryPath, secondaryIsVideo)}
                        {/if}
                      </div>
                    {:else}
                      <span class="quadrant-hint" aria-hidden="true">{arrow}</span>
                    {/if}
                  </button>
                {/each}
              </div>

              <!-- 2x2 Button Controls -->
              <div class="corner-buttons-grid" role="group" aria-label="Secondary view placement">
                <button
                  type="button"
                  class="corner-btn"
                  class:is-active={selectedCorner === 'top-left'}
                  aria-pressed={selectedCorner === 'top-left'}
                  on:click={() => (selectedCorner = 'top-left')}
                >
                  <div class="corner-btn-header">
                    <span class="corner-arrow">↖</span>
                    <span class="corner-name">Top-Left</span>
                  </div>
                  <span class="corner-subtext">BeReal Classic</span>
                </button>

                <button
                  type="button"
                  class="corner-btn"
                  class:is-active={selectedCorner === 'top-right'}
                  aria-pressed={selectedCorner === 'top-right'}
                  on:click={() => (selectedCorner = 'top-right')}
                >
                  <div class="corner-btn-header">
                    <span class="corner-arrow">↗</span>
                    <span class="corner-name">Top-Right</span>
                  </div>
                  <span class="corner-subtext">Upper opposite</span>
                </button>

                <button
                  type="button"
                  class="corner-btn"
                  class:is-active={selectedCorner === 'bottom-left'}
                  aria-pressed={selectedCorner === 'bottom-left'}
                  on:click={() => (selectedCorner = 'bottom-left')}
                >
                  <div class="corner-btn-header">
                    <span class="corner-arrow">↙</span>
                    <span class="corner-name">Bottom-Left</span>
                  </div>
                  <span class="corner-subtext">Lower inset</span>
                </button>

                <button
                  type="button"
                  class="corner-btn"
                  class:is-active={selectedCorner === 'bottom-right'}
                  aria-pressed={selectedCorner === 'bottom-right'}
                  on:click={() => (selectedCorner = 'bottom-right')}
                >
                  <div class="corner-btn-header">
                    <span class="corner-arrow">↘</span>
                    <span class="corner-name">Bottom-Right</span>
                  </div>
                  <span class="corner-subtext">Lower opposite</span>
                </button>
              </div>
            </div>
          </div>
        {/if}

        <!-- Format & Quality Section -->
        {#if isVideo || selectedType === 'bts_only'}
          <div class="format-quality-section">
            <div class="section-label-row">
              <span class="section-label">VIDEO OUTPUT FORMAT</span>
              <span class="format-req-badge">H.264 video • AAC audio</span>
            </div>

            <div class="video-format-banner">
              <div class="video-format-icon">
                <Film size={16} class="text-sky-400" />
              </div>
              <div class="video-format-info">
                <span class="video-format-title">MP4 video format</span>
                <span class="video-format-desc">Native high-definition video with original audio synchronization</span>
              </div>
            </div>
          </div>
        {:else}
          <div class="format-quality-section">
            <div class="section-label-row">
              <span class="section-label">OUTPUT FORMAT &amp; QUALITY</span>
              {#if selectedType === 'motion_photo' || selectedType === 'apple_live_photo' || selectedType === 'apple_live_photo_pvt'}
                <span class="format-req-badge">JPEG required for live media</span>
              {/if}
            </div>

            <ExportImageFormat
              bind:format={selectedFormat}
              bind:quality={imageQuality}
              jpegOnly={selectedType === 'motion_photo' || selectedType === 'apple_live_photo' || selectedType === 'apple_live_photo_pvt'}
            />
          </div>
        {/if}

        <ExportMetadata bind:embedExif bind:embedGps showGps={!!memory.location}
          gpsDescription={memory.location ? `${memory.location.latitude.toFixed(3)}, ${memory.location.longitude.toFixed(3)}` : undefined}
          disabled={isExporting} />

        {#if !memory.timezone && !memory.timezoneOverride}
          <ExportCaptureTimezone bind:value={fallbackTimezone} description="This memory has no capture time zone. Choose the zone to use for its export." />
        {/if}

        <!-- Remember as Default Option -->
        <div class="default-preference-row">
          <Toggle label="Use for one-click downloads" description="Save these defaults for future downloads and skip this dialog. Otherwise changes apply once."
            accentColor="cyan" bind:checked={makeDefault} disabled={isExporting} />
        </div>
      </div>

      {#if exportError}
        <div class="export-error" role="alert">{exportError}</div>
      {/if}

      <!-- Footer Buttons -->
      <div class="modal-footer">
        <button
          type="button"
          class="btn-cancel"
          on:click={closeExportModal}
          disabled={isExporting}
        >
          Cancel
        </button>

        <button
          type="button"
          class="btn-confirm"
          on:click={handleConfirmExport}
          disabled={isExporting}
        >
          {#if isExporting}
            <Loader2 size={15} class="animate-spin" />
            <span>Exporting...</span>
          {:else}
            <Download size={15} />
            <span>Export &amp; Save...</span>
          {/if}
        </button>
      </div>
    </div>
  </div>
{/if}

{#snippet cornerPreviewMedia(path: string, video: boolean, mediaClass = '')}
  {#if video}
    <video class={mediaClass} src={getSafeImageSrc(path)} muted playsinline preload="auto" aria-hidden="true">
      <track kind="captions" />
    </video>
  {:else}
    <img class={mediaClass} src={getSafeImageSrc(path)} alt="" draggable="false" />
  {/if}
{/snippet}

<style>
  .orientation-export-preview { max-width: 330px; margin: 20px auto; text-align: center; }
  .export-preview-frame { aspect-ratio: 1; }
  .orientation-export-note { color: var(--text-secondary); font-size: var(--type-caption); line-height: 1.6; margin-top: 8px; }
  .export-frame-picker { display: flex; flex-wrap: wrap; gap: 4px; justify-content: center; align-items: center; margin-top: 12px; font-size: var(--type-caption); color: var(--text-secondary); }
  .export-frame-picker button { padding: 5px 8px; border: 1px solid var(--border-subtle); border-radius: var(--radius-sm); color: var(--text-secondary); cursor: pointer; }
  .export-frame-picker button.chosen { color: var(--text-main); border-color: var(--border-focus); background: var(--bg-card-hover); }
  .photo-corners .mini-canvas-card { display: none; }
  .photo-corners .corner-selector-container { grid-template-columns: minmax(0, 1fr); }
  .export-preview-actions { display: flex; justify-content: center; flex-wrap: wrap; gap: 6px; margin-top: 10px; }
  .export-preview-actions button {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 6px 8px;
    border: 1px solid var(--border-medium);
    border-radius: var(--radius-sm);
    color: var(--text-primary);
    background: var(--bg-card);
    font-size: var(--type-caption);
    cursor: pointer;
  }
  .rotation-options { padding: 10px; background: var(--bg-card-hover); border-radius: 10px; }
  .export-preview-actions button[aria-expanded='true'] :global(svg:last-child) { transform: rotate(180deg); }
  .export-preview-actions button[aria-expanded='true'],
  .export-preview-actions button:hover,
  .export-preview-actions button[aria-pressed='true'] { border-color: var(--border-focus); background: var(--bg-card-hover); }
  .export-preview-actions button:disabled { opacity: .55; cursor: default; }
  .modal-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.82);
    backdrop-filter: blur(16px);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 1100;
    padding: 16px;
    animation: fadeIn 0.16s ease-out;
  }

  @keyframes fadeIn {
    from { opacity: 0; }
    to { opacity: 1; }
  }

  .modal-card {
    width: 100%;
    max-width: 540px;
    background: #111118;
    border: 1px solid var(--border-medium);
    border-radius: var(--radius-lg);
    box-shadow: 0 24px 60px rgba(0, 0, 0, 0.9);
    display: flex;
    flex-direction: column;
    overflow: hidden;
    animation: scaleIn 0.2s cubic-bezier(0.16, 1, 0.3, 1);
  }

  @keyframes scaleIn {
    from {
      opacity: 0;
      transform: scale(0.95);
    }
    to {
      opacity: 1;
      transform: scale(1);
    }
  }

  .modal-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 16px 20px;
    border-bottom: 1px solid var(--border-subtle);
  }

  .header-title-group {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .icon-wrap {
    width: 36px;
    height: 36px;
    border-radius: var(--radius-md);
    background: rgba(56, 189, 248, 0.12);
    border: 1px solid rgba(56, 189, 248, 0.25);
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .modal-title {
    font-size: 15px;
    font-weight: 700;
    color: #ffffff;
  }

  .modal-subtitle {
    font-size: var(--type-support);
    color: var(--text-secondary);
  }

  .close-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 28px;
    border-radius: var(--radius-full);
    background: transparent;
    border: none;
    color: var(--text-muted);
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .close-btn:hover {
    background: #1e1e2c;
    color: #ffffff;
  }

  .modal-body {
    padding: 16px 20px;
    display: flex;
    flex-direction: column;
    gap: 14px;
    max-height: 70vh;
    overflow-y: auto;
  }

  .section-label-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .section-label {
    font-size: 10px;
    font-weight: 800;
    color: var(--text-muted);
    letter-spacing: 0.08em;
  }

  .format-req-badge {
    font-size: var(--type-caption);
    font-weight: 700;
    padding: 2px 7px;
    border-radius: var(--radius-full);
    background: rgba(56, 189, 248, 0.12);
    border: 1px solid rgba(56, 189, 248, 0.3);
    color: #38bdf8;
  }

  .format-options-grid {
    display: grid;
    grid-template-columns: repeat(2, 1fr);
    gap: 8px;
  }

  .format-option-card {
    position: relative;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 12px;
    background: #161622;
    border: 1.5px solid var(--border-subtle);
    border-radius: var(--radius-md);
    cursor: pointer;
    transition: all 0.16s ease;
  }

  .format-option-card input {
    position: absolute;
    opacity: 0;
    pointer-events: none;
  }

  .format-option-card:hover:not(.disabled) {
    background: #1c1c2c;
    border-color: var(--border-medium);
  }

  .format-option-card.selected {
    background: rgba(56, 189, 248, 0.12);
    border-color: #38bdf8;
    box-shadow: 0 0 0 1px #38bdf8;
  }

  .format-option-card.disabled {
    opacity: 0.35;
    cursor: not-allowed;
  }

  .option-icon-box {
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--text-secondary);
    flex-shrink: 0;
  }

  .format-option-card.selected .option-icon-box {
    color: #38bdf8;
  }

  .option-text {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .option-name {
    font-size: var(--type-support);
    font-weight: 700;
    color: #ffffff;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .option-desc {
    font-size: var(--type-caption);
    color: var(--text-muted);
    line-height: 1.3;
    white-space: normal;
  }

  .format-quality-section {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding-top: 6px;
    border-top: 1px solid var(--border-subtle);
  }

  .video-format-banner {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 14px;
    background: #14141e;
    border: 1px solid rgba(56, 189, 248, 0.25);
    border-radius: var(--radius-md);
  }

  .video-format-icon {
    width: 32px;
    height: 32px;
    border-radius: var(--radius-sm);
    background: rgba(56, 189, 248, 0.12);
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .video-format-info {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .video-format-title {
    font-size: var(--type-support);
    font-weight: 700;
    color: #ffffff;
  }

  .video-format-desc {
    font-size: var(--type-caption);
    color: var(--text-secondary);
  }

  /* Corner Selection Section */
  .corner-selection-section {
    display: flex;
    flex-direction: column;
    gap: 10px;
    background: rgba(14, 14, 20, 0.55);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-md);
    padding: 14px;
    backdrop-filter: blur(8px);
  }

  .corner-selector-container {
    display: grid;
    grid-template-columns: 80px 1fr;
    gap: 14px;
    align-items: center;
  }

  .mini-canvas-card {
    position: relative;
    width: 80px;
    height: 106px;
    border-radius: 8px;
    overflow: hidden;
    background: #09090d;
    border: 1.5px solid rgba(255, 255, 255, 0.12);
    box-shadow: 0 4px 12px rgba(0, 0, 0, 0.5);
    display: grid;
    grid-template-columns: 1fr 1fr;
    grid-template-rows: 1fr 1fr;
  }

  .mini-primary-media {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    opacity: 0.65;
    pointer-events: none;
  }

  .mini-empty-bg {
    position: absolute;
    inset: 0;
    background: #181822;
  }

  .mini-corner-quadrant {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 2px;
    background: transparent;
    border: none;
    cursor: pointer;
    z-index: 2;
    transition: background 0.15s ease;
  }

  .mini-corner-quadrant:hover:not(.active) {
    background: rgba(56, 189, 248, 0.18);
  }

  .mini-corner-quadrant.active {
    background: rgba(56, 189, 248, 0.08);
  }

  .quadrant-hint {
    font-size: var(--type-caption);
    color: rgba(255, 255, 255, 0.4);
    transition: all 0.15s ease;
  }

  .mini-corner-quadrant:hover .quadrant-hint {
    color: #38bdf8;
    transform: scale(1.2);
  }

  .mini-pip-preview {
    width: 28px;
    height: 38px;
    border-radius: 4px;
    overflow: hidden;
    border: 1.5px solid #38bdf8;
    box-shadow: 0 2px 6px rgba(0, 0, 0, 0.8), 0 0 8px rgba(56, 189, 248, 0.4);
    background: #000;
  }

  .mini-pip-preview :is(img, video) {
    display: block;
    pointer-events: none;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .corner-buttons-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 8px;
  }

  .corner-btn {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    padding: 7px 10px;
    border-radius: var(--radius-sm);
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid var(--border-subtle);
    color: var(--text-secondary);
    cursor: pointer;
    transition: all 0.15s ease;
    text-align: left;
  }

  .corner-btn:hover {
    background: rgba(255, 255, 255, 0.08);
    border-color: rgba(255, 255, 255, 0.18);
    color: var(--text-primary);
  }

  .corner-btn.is-active {
    background: rgba(56, 189, 248, 0.12);
    border-color: #38bdf8;
    color: #ffffff;
    box-shadow: 0 0 10px rgba(56, 189, 248, 0.18);
  }

  .corner-btn-header {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .corner-arrow {
    font-size: var(--type-control);
    font-weight: 700;
    color: #38bdf8;
  }

  .corner-name {
    font-size: var(--type-support);
    font-weight: 600;
  }

  .corner-subtext {
    font-size: 10px;
    color: var(--text-muted);
    margin-top: 2px;
  }

  .default-preference-row {
    padding-top: 8px;
    border-top: 1px solid var(--border-subtle);
  }

  .modal-footer {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 10px;
    padding: 14px 20px;
    background: #0d0d14;
    border-top: 1px solid var(--border-subtle);
  }

  .apple-import-help {
    margin-top: -6px;
    font-size: var(--type-caption);
    line-height: 1.5;
    color: var(--text-secondary);
  }

  .apple-import-help summary {
    display: flex;
    align-items: center;
    gap: 6px;
    width: fit-content;
    color: #7dd3fc;
    font-weight: 600;
    cursor: pointer;
    list-style: none;
  }

  .apple-import-help summary::-webkit-details-marker {
    display: none;
  }

  .apple-import-help summary:focus-visible {
    outline: 2px solid #7dd3fc;
    outline-offset: 3px;
    border-radius: 2px;
  }

  .apple-import-steps {
    display: grid;
    gap: 5px;
    margin-top: 8px;
    max-width: 65ch;
  }

  .apple-import-steps strong {
    color: var(--text-primary);
  }

  .export-error {
    margin: 0 20px 12px;
    padding: 10px 12px;
    border-radius: 8px;
    background: rgba(244, 63, 94, 0.12);
    color: #fecdd3;
    font-size: var(--type-support);
    line-height: 1.5;
    overflow-wrap: anywhere;
  }

  .btn-cancel {
    padding: 8px 16px;
    background: transparent;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-full);
    color: var(--text-secondary);
    font-size: var(--type-control);
    font-weight: 600;
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .btn-cancel:hover:not(:disabled) {
    background: #181824;
    color: #ffffff;
  }

  .btn-confirm {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    padding: 8px 20px;
    background: #38bdf8;
    border: none;
    border-radius: var(--radius-full);
    color: #09090b;
    font-size: var(--type-control);
    font-weight: 700;
    cursor: pointer;
    transition: all 0.2s ease;
    box-shadow: 0 2px 10px rgba(56, 189, 248, 0.35);
  }

  .btn-confirm:hover:not(:disabled) {
    background: #7dd3fc;
    box-shadow: 0 4px 16px rgba(56, 189, 248, 0.45);
    transform: translateY(-1px);
  }

  :global(.animate-spin) {
    animation: spin 1s linear infinite;
  }

  @keyframes spin {
    from { transform: rotate(0deg); }
    to { transform: rotate(360deg); }
  }
</style>
