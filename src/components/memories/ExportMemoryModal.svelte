<script lang="ts">
  import {
    exportModalState,
    closeExportModal,
    photoExportPreferences,
    videoExportPreferences,
    btsExportPreferences,
    isMemoryVideo,
    getSafeImageSrc,
    type PhotoExportPreferences,
    type VideoExportPreferences,
    type BtsExportPreferences,
    getFormattedExportFilename,
  } from '$lib/memoriesStore';
  import { exportSingleMemory } from '$lib/tauri';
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
  import Check from 'lucide-svelte/icons/check';
  import Loader2 from 'lucide-svelte/icons/loader-circle';
  import Lock from 'lucide-svelte/icons/lock';
  import CircleHelp from 'lucide-svelte/icons/circle-help';
  import PhotoPreview from './PhotoPreview.svelte';
  import { defaultPhotoEdits, getPhotoEdits, getSavedPhotoEdit, openOrientationEditor, savedPhotoEdits } from '$lib/photoEdits';

  let isExporting = false;
  let exportSuccess = false;
  let exportError = '';

  $: state = $exportModalState;
  $: memory = state?.memory;
  $: isVideo = isMemoryVideo(memory);

  type AnyExportType = 'combined_pip' | 'combined_sidebyside' | 'primary_only' | 'secondary_only' | 'bts_only' | 'motion_photo' | 'apple_live_photo' | 'apple_live_photo_pvt';

  let selectedType: AnyExportType = 'combined_pip';
  let selectedFormat: 'Jpeg' | 'Png' | 'WebP' = 'Jpeg';
  let selectedCorner: PipCorner = 'top-left';
  let frameOverride: PhotoEdits['frame'] | null = null;
  let previewAspect = 3 / 4;
  let imageQuality: number = 95;
  let embedExif = true;
  let embedGps = true;
  let makeDefault = false;
  let initializedState: object | null = null;

  const cornerLabels: Record<PipCorner, string> = {
    'top-left': 'Top-Left (Default)',
    'top-right': 'Top-Right',
    'bottom-left': 'Bottom-Left',
    'bottom-right': 'Bottom-Right',
  };

  $: isPipApplicable = (selectedType === 'combined_pip' || selectedType === 'motion_photo' || selectedType === 'apple_live_photo' || selectedType === 'apple_live_photo_pvt') && !!memory?.secondaryPath;
  $: isEditablePhoto = !isVideo && ['combined_pip', 'combined_sidebyside', 'primary_only', 'secondary_only'].includes(selectedType);
  $: photoEdits = $savedPhotoEdits && memory ? getPhotoEdits(memory.primaryPath || '') : { ...defaultPhotoEdits };
  $: effectivePhotoEdits = { ...photoEdits, frame: frameOverride ?? photoEdits.frame, pipCorner: selectedCorner };
  $: if (state?.isOpen && memory && $savedPhotoEdits) {
    const savedCorner = getSavedPhotoEdit(memory.primaryPath || '')?.edits.pipCorner;
    if (!isVideo && savedCorner) selectedCorner = savedCorner;
  }

  // Sync state when modal is opened for a specific memory
  $: if (!state?.isOpen) initializedState = null;
  $: if (state?.isOpen && memory && initializedState !== state) {
    initializedState = state;
    frameOverride = null;
    const savedCorner = getSavedPhotoEdit(memory.primaryPath || '')?.edits.pipCorner;
    if (!isVideo && savedCorner) {
      selectedCorner = savedCorner;
    } else if (state.initialCorner) {
      selectedCorner = state.initialCorner;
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
      imageQuality = $photoExportPreferences.quality || 95;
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

  async function handleConfirmExport() {
    if (!memory || !memory.primaryPath) return;
    const editsSnapshot = { ...effectivePhotoEdits };

    try {
      isExporting = true;
      exportSuccess = false;
      exportError = '';

      // Save preference partitioned specifically by media kind
      if (selectedType === 'bts_only') {
        btsExportPreferences.set({
          exportType: 'bts_only',
          isDefaultSet: makeDefault,
        });
      } else if (isVideo) {
        videoExportPreferences.set({
          exportType: selectedType as any,
          embedGps,
          isDefaultSet: makeDefault,
          pipCorner: selectedCorner,
        });
      } else {
        photoExportPreferences.set({
          exportType: selectedType as any,
          format: selectedFormat,
          quality: imageQuality,
          embedExif,
          embedGps,
          isDefaultSet: makeDefault,
          pipCorner: selectedCorner,
        });
      }

      const isVideoExport = isVideo || selectedType === 'bts_only';
      const ext = selectedType === 'apple_live_photo_pvt' ? 'pvt' : isVideoExport ? 'mp4' : selectedFormat.toLowerCase() === 'png' ? 'png' : selectedFormat.toLowerCase() === 'webp' ? 'webp' : 'jpg';
      const defaultFilename = getFormattedExportFilename(memory, selectedType, ext);

      const filters = isVideoExport
        ? [{ name: 'MP4 Video', extensions: ['mp4'] }]
        : selectedType === 'apple_live_photo_pvt'
          ? [{ name: 'Apple Live Photo package (.pvt)', extensions: ['pvt'] }]
        : selectedType === 'apple_live_photo'
          ? [{ name: 'Apple Live Photo (.jpg + .mov)', extensions: ['jpg'] }]
          : [{ name: `${selectedFormat} Image`, extensions: [ext] }];

      const savePath = await save({
        defaultPath: defaultFilename,
        filters,
      });

      if (!savePath) {
        isExporting = false;
        return;
      }

      await exportSingleMemory({
        memoryIndex: memory.index,
        primaryPath: memory.primaryPath,
        secondaryPath: memory.secondaryPath,
        btsPath: memory.btsPath,
        outputPath: savePath,
        exportType: selectedType,
        format: isVideoExport ? 'Jpeg' : selectedFormat,
        quality: imageQuality,
        embedExif: isVideoExport ? true : embedExif,
        takenAt: memory.takenAt,
        fallbackTimezone: memory.timezoneOverride,
        latitude: embedGps && memory.location ? memory.location.latitude : undefined,
        longitude: embedGps && memory.location ? memory.location.longitude : undefined,
        caption: memory.caption,
        pipCorner: selectedCorner,
        photoEdits: editsSnapshot,
      });

      exportSuccess = true;
      setTimeout(() => {
        closeExportModal();
        exportSuccess = false;
      }, 600);
    } catch (err) {
      console.error('Failed to export memory:', err);
      exportError = `Export failed: ${err instanceof Error ? err.message : String(err)}`;
    } finally {
      isExporting = false;
    }
  }
</script>

<svelte:window on:keydown={(e) => e.key === 'Escape' && closeExportModal()} />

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
            <h3 class="modal-title">Export BeReal Memory</h3>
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

          <!-- Option: BTS Micro-Video (if available) -->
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
                <span class="option-name">BTS Micro-Video</span>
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
        {#if isEditablePhoto && memory.primaryPath}
          <div class="orientation-export-preview">
            <PhotoPreview primaryPath={memory.primaryPath} secondaryPath={memory.secondaryPath} kind={selectedType} edits={effectivePhotoEdits} on:dimensions={(event) => previewAspect = event.detail.width / event.detail.height} />
            <div class="export-frame-picker" role="group" aria-label="Export frame"><span>Frame</span>{#each ['auto', 'portrait', 'landscape'] as frame}<button type="button" class:chosen={effectivePhotoEdits.frame === frame} on:click={() => frameOverride = frame as PhotoEdits['frame']}>{frame === 'auto' ? 'Auto' : frame === 'portrait' ? 'Portrait' : 'Landscape'}</button>{/each}</div>
            {#if previewAspect > 1 && effectivePhotoEdits.frame === 'auto' && selectedType !== 'combined_sidebyside'}<p class="export-landscape-hint">This BeReal may suit a landscape frame. <button type="button" on:click={() => frameOverride = 'landscape'}>Preview landscape</button></p>{/if}
            <button type="button" class="orientation-edit-link" on:click={() => openOrientationEditor(memory)}>Adjust orientation & layout</button>
            <p>Saved camera rotations apply to this photo export.</p>
          </div>
        {:else if !isVideo && (photoEdits.primaryRotation || photoEdits.secondaryRotation || photoEdits.frame !== 'auto')}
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
                {#if memory.primaryPath}
                  <img src={getSafeImageSrc(memory.primaryPath)} alt="Primary view" class="mini-primary-img" />
                {:else}
                  <div class="mini-empty-bg"></div>
                {/if}

                <!-- Clickable Corner Quadrants -->
                <button
                  type="button"
                  class="mini-corner-quadrant top-left"
                  class:active={selectedCorner === 'top-left'}
                  on:click={() => (selectedCorner = 'top-left')}
                  title="Place secondary in Top-Left"
                >
                  {#if selectedCorner === 'top-left'}
                    <div class="mini-pip-preview">
                      {#if memory.secondaryPath}
                        <img src={getSafeImageSrc(memory.secondaryPath)} alt="Secondary view" />
                      {/if}
                    </div>
                  {:else}
                    <span class="quadrant-hint">↖</span>
                  {/if}
                </button>

                <button
                  type="button"
                  class="mini-corner-quadrant top-right"
                  class:active={selectedCorner === 'top-right'}
                  on:click={() => (selectedCorner = 'top-right')}
                  title="Place secondary in Top-Right"
                >
                  {#if selectedCorner === 'top-right'}
                    <div class="mini-pip-preview">
                      {#if memory.secondaryPath}
                        <img src={getSafeImageSrc(memory.secondaryPath)} alt="Secondary view" />
                      {/if}
                    </div>
                  {:else}
                    <span class="quadrant-hint">↗</span>
                  {/if}
                </button>

                <button
                  type="button"
                  class="mini-corner-quadrant bottom-left"
                  class:active={selectedCorner === 'bottom-left'}
                  on:click={() => (selectedCorner = 'bottom-left')}
                  title="Place secondary in Bottom-Left"
                >
                  {#if selectedCorner === 'bottom-left'}
                    <div class="mini-pip-preview">
                      {#if memory.secondaryPath}
                        <img src={getSafeImageSrc(memory.secondaryPath)} alt="Secondary view" />
                      {/if}
                    </div>
                  {:else}
                    <span class="quadrant-hint">↙</span>
                  {/if}
                </button>

                <button
                  type="button"
                  class="mini-corner-quadrant bottom-right"
                  class:active={selectedCorner === 'bottom-right'}
                  on:click={() => (selectedCorner = 'bottom-right')}
                  title="Place secondary in Bottom-Right"
                >
                  {#if selectedCorner === 'bottom-right'}
                    <div class="mini-pip-preview">
                      {#if memory.secondaryPath}
                        <img src={getSafeImageSrc(memory.secondaryPath)} alt="Secondary view" />
                      {/if}
                    </div>
                  {:else}
                    <span class="quadrant-hint">↘</span>
                  {/if}
                </button>
              </div>

              <!-- 2x2 Button Controls -->
              <div class="corner-buttons-grid">
                <button
                  type="button"
                  class="corner-btn"
                  class:is-active={selectedCorner === 'top-left'}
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
                  on:click={() => (selectedCorner = 'top-right')}
                >
                  <div class="corner-btn-header">
                    <span class="corner-arrow">↗</span>
                    <span class="corner-name">Top-Right</span>
                  </div>
                  <span class="corner-subtext">Upper Opposite</span>
                </button>

                <button
                  type="button"
                  class="corner-btn"
                  class:is-active={selectedCorner === 'bottom-left'}
                  on:click={() => (selectedCorner = 'bottom-left')}
                >
                  <div class="corner-btn-header">
                    <span class="corner-arrow">↙</span>
                    <span class="corner-name">Bottom-Left</span>
                  </div>
                  <span class="corner-subtext">Lower Inset</span>
                </button>

                <button
                  type="button"
                  class="corner-btn"
                  class:is-active={selectedCorner === 'bottom-right'}
                  on:click={() => (selectedCorner = 'bottom-right')}
                >
                  <div class="corner-btn-header">
                    <span class="corner-arrow">↘</span>
                    <span class="corner-name">Bottom-Right</span>
                  </div>
                  <span class="corner-subtext">Lower Opposite</span>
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
              <span class="format-req-badge">H.264 Video • AAC Audio</span>
            </div>

            <div class="video-format-banner">
              <div class="video-format-icon">
                <Film size={16} class="text-sky-400" />
              </div>
              <div class="video-format-info">
                <span class="video-format-title">MP4 Video Format</span>
                <span class="video-format-desc">Native high-definition video with original audio synchronization</span>
              </div>
            </div>
          </div>
        {:else}
          <div class="format-quality-section">
            <div class="section-label-row">
              <span class="section-label">OUTPUT FORMAT &amp; QUALITY</span>
              {#if selectedType === 'motion_photo' || selectedType === 'apple_live_photo' || selectedType === 'apple_live_photo_pvt'}
                <span class="format-req-badge">JPEG Required for Live Media</span>
              {/if}
            </div>

            <div class="format-pills-row">
              <button
                type="button"
                class="format-pill-btn"
                class:active={selectedFormat === 'Jpeg'}
                on:click={() => (selectedFormat = 'Jpeg')}
              >
                JPEG
              </button>
              <button
                type="button"
                class="format-pill-btn"
                class:active={selectedFormat === 'WebP'}
                disabled={selectedType === 'motion_photo' || selectedType === 'apple_live_photo' || selectedType === 'apple_live_photo_pvt'}
                title={selectedType === 'motion_photo' || selectedType === 'apple_live_photo' || selectedType === 'apple_live_photo_pvt' ? 'WebP format is not supported for Live & Motion Photos (JPEG required)' : 'WebP image'}
                on:click={() => (selectedFormat = 'WebP')}
              >
                <span>WEBP</span>
                {#if selectedType === 'motion_photo' || selectedType === 'apple_live_photo' || selectedType === 'apple_live_photo_pvt'}
                  <Lock size={11} class="lock-icon" />
                {/if}
              </button>
              <button
                type="button"
                class="format-pill-btn"
                class:active={selectedFormat === 'Png'}
                disabled={selectedType === 'motion_photo' || selectedType === 'apple_live_photo' || selectedType === 'apple_live_photo_pvt'}
                title={selectedType === 'motion_photo' || selectedType === 'apple_live_photo' || selectedType === 'apple_live_photo_pvt' ? 'PNG format is not supported for Live & Motion Photos (JPEG required)' : 'Lossless PNG'}
                on:click={() => (selectedFormat = 'Png')}
              >
                <span>PNG</span>
                {#if selectedType === 'motion_photo' || selectedType === 'apple_live_photo' || selectedType === 'apple_live_photo_pvt'}
                  <Lock size={11} class="lock-icon" />
                {/if}
              </button>
            </div>

            {#if selectedFormat === 'Jpeg'}
              <div class="quality-number-row">
                <span class="quality-label">JPEG Quality</span>
                <div class="number-stepper">
                  <button
                    type="button"
                    class="stepper-btn"
                    on:click={() => (imageQuality = Math.max(50, imageQuality - 5))}
                    disabled={imageQuality <= 50}
                  >-</button>
                  <input
                    type="number"
                    min="50"
                    max="100"
                    step="1"
                    bind:value={imageQuality}
                    class="quality-number-input"
                  />
                  <button
                    type="button"
                    class="stepper-btn"
                    on:click={() => (imageQuality = Math.min(100, imageQuality + 5))}
                    disabled={imageQuality >= 100}
                  >+</button>
                  <span class="unit-text">%</span>
                </div>
              </div>
            {/if}
          </div>
        {/if}

          <!-- Metadata & Location Options -->
          <div class="metadata-section">
            <div class="section-label">METADATA &amp; LOCATION</div>

            <div class="checkbox-row">
              <label class="toggle-label">
                <input type="checkbox" bind:checked={embedExif} />
                <span>Embed full EXIF timestamps &amp; camera profile</span>
              </label>

              {#if memory.location}
                <label class="toggle-label">
                  <input type="checkbox" bind:checked={embedGps} />
                  <span>Embed GPS coordinates ({memory.location.latitude.toFixed(3)}, {memory.location.longitude.toFixed(3)})</span>
                </label>
              {/if}
            </div>
          </div>

        <!-- Remember as Default Option -->
        <div class="default-preference-row">
          <label class="toggle-label make-default-label">
            <input type="checkbox" bind:checked={makeDefault} />
            <span>Always use these settings for 1-click downloads (don't ask again)</span>
          </label>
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
          {:else if exportSuccess}
            <Check size={15} class="text-emerald-400" />
            <span>Saved!</span>
          {:else}
            <Download size={15} />
            <span>Export &amp; Save...</span>
          {/if}
        </button>
      </div>
    </div>
  </div>
{/if}

<style>
  .orientation-export-preview { max-width: 330px; margin: 20px auto; text-align: center; }
  .orientation-edit-link { margin-top: 10px; color: var(--status-info); font-size: 12px; text-decoration: underline; text-underline-offset: 3px; cursor: pointer; }
  .orientation-export-preview p, .orientation-export-note { color: var(--text-secondary); font-size: 11px; line-height: 1.6; margin-top: 8px; }
  .export-frame-picker { display: flex; flex-wrap: wrap; gap: 4px; justify-content: center; align-items: center; margin-top: 12px; font-size: 11px; color: var(--text-secondary); }
  .export-frame-picker button { padding: 5px 8px; border: 1px solid var(--border-subtle); border-radius: var(--radius-sm); color: var(--text-secondary); cursor: pointer; }
  .export-frame-picker button.chosen { color: var(--text-main); border-color: var(--border-focus); background: var(--bg-card-hover); }
  .export-landscape-hint button { color: var(--status-info); text-decoration: underline; text-underline-offset: 3px; cursor: pointer; }
  .photo-corners .mini-canvas-card { display: none; }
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
    font-size: 11.5px;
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
    font-size: 9.5px;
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
    font-size: 12px;
    font-weight: 700;
    color: #ffffff;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .option-desc {
    font-size: 10.5px;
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
    font-size: 12px;
    font-weight: 700;
    color: #ffffff;
  }

  .video-format-desc {
    font-size: 10.5px;
    color: var(--text-secondary);
  }

  .format-pills-row {
    display: flex;
    gap: 8px;
  }

  .format-pill-btn {
    flex: 1;
    padding: 7px 12px;
    background: #161622;
    border: 1.5px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    color: var(--text-secondary);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 5px;
    font-size: 12px;
    font-weight: 700;
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .format-pill-btn:hover:not(:disabled) {
    background: #1f1f2e;
    color: #ffffff;
  }

  .format-pill-btn.active {
    background: rgba(56, 189, 248, 0.15);
    border-color: #38bdf8;
    color: #38bdf8;
  }

  .format-pill-btn:disabled {
    opacity: 0.28;
    cursor: not-allowed;
    background: rgba(14, 14, 20, 0.4);
    border: 1.5px dashed rgba(255, 255, 255, 0.08);
    color: var(--text-muted);
    text-decoration: line-through;
    pointer-events: none;
  }

  :global(.lock-icon) {
    color: var(--text-muted);
    opacity: 0.7;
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

  .mini-primary-img {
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
    font-size: 11px;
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

  .mini-pip-preview img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .corner-buttons-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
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
    font-size: 13px;
    font-weight: 700;
    color: #38bdf8;
  }

  .corner-name {
    font-size: 12px;
    font-weight: 600;
  }

  .corner-subtext {
    font-size: 10px;
    color: var(--text-muted);
    margin-top: 2px;
  }

  .quality-number-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    background: #14141e;
    padding: 8px 12px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border-subtle);
  }

  .quality-label {
    font-size: 12px;
    font-weight: 600;
    color: #ffffff;
  }

  .number-stepper {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .stepper-btn {
    width: 26px;
    height: 26px;
    border-radius: 6px;
    background: rgba(255, 255, 255, 0.08);
    border: 1px solid var(--border-subtle);
    color: #ffffff;
    font-weight: 700;
    font-size: 14px;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .stepper-btn:hover:not(:disabled) {
    background: rgba(56, 189, 248, 0.2);
    border-color: #38bdf8;
    color: #38bdf8;
  }

  .stepper-btn:disabled {
    opacity: 0.3;
    cursor: not-allowed;
  }

  .quality-number-input {
    width: 48px;
    height: 26px;
    background: #09090e;
    border: 1px solid var(--border-medium);
    border-radius: 6px;
    color: #38bdf8;
    font-weight: 700;
    font-size: 13px;
    text-align: center;
    outline: none;
    appearance: textfield;
    -moz-appearance: textfield;
  }

  .quality-number-input::-webkit-outer-spin-button,
  .quality-number-input::-webkit-inner-spin-button {
    -webkit-appearance: none;
    margin: 0;
  }

  .unit-text {
    font-size: 12px;
    font-weight: 700;
    color: var(--text-muted);
  }

  .metadata-section {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding-top: 6px;
    border-top: 1px solid var(--border-subtle);
  }

  .checkbox-row {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .toggle-label {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    color: var(--text-secondary);
    cursor: pointer;
  }

  .toggle-label input[type="checkbox"] {
    accent-color: #38bdf8;
    cursor: pointer;
  }

  .default-preference-row {
    padding-top: 8px;
    border-top: 1px solid var(--border-subtle);
  }

  .make-default-label {
    font-weight: 600;
    color: #38bdf8;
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
    font-size: 11px;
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
    font-size: 12px;
    line-height: 1.5;
    overflow-wrap: anywhere;
  }

  .btn-cancel {
    padding: 8px 16px;
    background: transparent;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-full);
    color: var(--text-secondary);
    font-size: 12.5px;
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
    font-size: 12.5px;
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
