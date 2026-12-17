<script lang="ts">
  import { checkUpdates, checkingUpdates, availableUpdate, updateMessage } from '$lib/updates';
  import { APP_VERSION } from "$lib/version";
  import { openUrl } from "$lib/tauri";
  import Cpu from "lucide-svelte/icons/cpu";
  import Layers from "lucide-svelte/icons/layers";
  import Download from "lucide-svelte/icons/download";
  import Award from "lucide-svelte/icons/award";
  import ExternalLink from "lucide-svelte/icons/external-link";
  import Sparkles from "lucide-svelte/icons/sparkles";
  import Star from "lucide-svelte/icons/star";
  import Bug from "lucide-svelte/icons/bug";
  import Heart from "lucide-svelte/icons/heart";
  import Code2 from "lucide-svelte/icons/code-xml";
  import Scale from "lucide-svelte/icons/scale";
  import orientationModelLicense from '$lib/licenses/orientation-model.txt?raw';

  function openLink(url: string) {
    try {
      openUrl(url);
    } catch {
      window.open(url, "_blank");
    }
  }
</script>

<div class="about-view">
  <!-- Hero Section -->
  <div class="about-hero">
    <div class="logo-circle" aria-hidden="true">
      <span class="dot"></span>
    </div>
    <h1 class="font-bold">BeReal Studio</h1>
    <div class="update-row">
      <span class="version-tag">Version {APP_VERSION}</span>
      <button type="button" class="btn btn-secondary btn-sm" disabled={$checkingUpdates} on:click={checkUpdates}>
        {$checkingUpdates ? 'Checking…' : 'Check for updates'}
      </button>
      {#if $availableUpdate}
        <button type="button" class="btn btn-primary btn-sm" on:click={() => openLink('https://github.com/NotToxel/BeRealStudio/releases/latest')}>
          View v{$availableUpdate} <ExternalLink size={13} />
        </button>
      {/if}
      <span class="version-tag" role="status">{$updateMessage}</span>
    </div>
    <p class="subtitle text-secondary">
      The all-in-one, privacy-first desktop suite to restore, process,
      composite, and recap your personal BeReal GDPR archives.
    </p>
  </div>

  <div class="sections-list">
    <div class="guide-column">
      <!-- 3. GDPR Data Portability Guide -->
    <div class="card section-card">
      <div class="card-title-row">
        <Download size={20} class="text-sky-400" />
        <h2 class="title-sm">How to download your archive from BeReal</h2>
      </div>

      <ol class="gdpr-step-list text-secondary">
        <li>
          <span class="step-badge tabular-nums">1</span>
          <span
            >Open the <strong>BeReal</strong> mobile app and tap your
            <strong>Profile icon</strong> in the bottom-right corner.</span
          >
        </li>
        <li>
          <span class="step-badge tabular-nums">2</span>
          <span
            >Tap the <strong>Settings icon</strong> in the top-right corner.</span
          >
        </li>
        <li>
          <span class="step-badge tabular-nums">3</span>
          <span
            >Tap <strong>Help</strong> &rarr; Select
            <strong>Contact Us</strong>.</span
          >
        </li>
        <li>
          <span class="step-badge tabular-nums">4</span>
          <span
            >Select <strong>Ask a Question</strong> &rarr; Tap
            <strong>Troubleshooting</strong>
            &rarr; Select <strong>Other</strong>.</span
          >
        </li>
        <li>
          <span class="step-badge tabular-nums">5</span>
          <span
            >Tap <strong>Contact Us</strong> at the bottom of the article &rarr;
            Tap the <strong>Topic</strong> dropdown.</span
          >
        </li>
        <li>
          <span class="step-badge tabular-nums">6</span>
          <span
            >Select the topic: <strong
              >"I'd like to request a copy of my data"</strong
            >.</span
          >
        </li>
        <li>
          <span class="step-badge tabular-nums">7</span>
          <span
            >Type a short message with at least <strong>10 characters</strong>
            (e.g., <em>"Please provide a full copy of my account data"</em>) and
            submit your request.</span
          >
        </li>
        <li>
          <span class="step-badge tabular-nums">8</span>
          <span
            >BeReal support will email you a secure download link containing
            your raw archive ZIP with <code>posts.json</code> and all full-resolution
            memories.</span
          >
        </li>
      </ol>
    </div>

    <!-- 4. Credits & Acknowledgments -->
    <div class="card section-card">
      <div class="card-title-row">
        <Award size={20} class="text-amber-400" />
        <h2 class="title-sm">Credits and acknowledgments</h2>
      </div>

      <h3 class="title-sm">Projects that shaped BeReal Studio</h3>

      <div class="credits-list">
        <a
          href="https://github.com/theOneAndOnlyOne/BeReel"
          target="_blank"
          rel="noreferrer"
          class="credit-card-link"
        >
          <div class="credit-card-head">
            <div class="credit-brand-title">
              <svg
                class="github-icon"
                width="16"
                height="16"
                viewBox="0 0 24 24"
                fill="currentColor"
              >
                <path
                  d="M12 0C5.37 0 0 5.37 0 12c0 5.31 3.435 9.795 8.205 11.385.6.105.825-.255.825-.57 0-.285-.015-1.23-.015-2.235-3.015.555-3.795-.735-4.035-1.41-.135-.345-.72-1.41-1.23-1.695-.42-.225-1.02-.78-.015-.795.945-.015 1.62.87 1.845 1.23 1.08 1.815 2.805 1.305 3.495.99.105-.78.42-1.305.765-1.605-2.67-.3-5.46-1.335-5.46-5.925 0-1.305.465-2.385 1.23-3.225-.12-.3-.54-1.53.12-3.18 0 0 1.005-.315 3.3 1.23.96-.27 1.98-.405 3-.405s2.04.135 3 .405c2.295-1.56 3.3-1.23 3.3-1.23.66 1.65.24 2.88.12 3.18.765.84 1.23 1.905 1.23 3.225 0 4.605-2.805 5.625-5.475 5.925.435.375.81 1.095.81 2.22 0 1.605-.015 2.895-.015 3.3 0 .315.225.69.825.57A12.02 12.02 0 0024 12c0-6.63-5.37-12-12-12z"
                />
              </svg>
              <strong class="text-purple-300">BeReel</strong>
            </div>
            <ExternalLink size={13} class="text-secondary" />
          </div>
          <span class="text-secondary text-desc">
            The music-synced recap workflow draws on BeReel by
            <em>theOneAndOnlyOne</em>.
          </span>
          <span class="github-subtext tabular-nums text-purple-400"
            >github.com/theOneAndOnlyOne/BeReel &rarr;</span
          >
        </a>

        <a
          href="https://github.com/hatobi/bereal-gdpr-photo-toolkit"
          target="_blank"
          rel="noreferrer"
          class="credit-card-link"
        >
          <div class="credit-card-head">
            <div class="credit-brand-title">
              <svg
                class="github-icon"
                width="16"
                height="16"
                viewBox="0 0 24 24"
                fill="currentColor"
              >
                <path
                  d="M12 0C5.37 0 0 5.37 0 12c0 5.31 3.435 9.795 8.205 11.385.6.105.825-.255.825-.57 0-.285-.015-1.23-.015-2.235-3.015.555-3.795-.735-4.035-1.41-.135-.345-.72-1.41-1.23-1.695-.42-.225-1.02-.78-.015-.795.945-.015 1.62.87 1.845 1.23 1.08 1.815 2.805 1.305 3.495.99.105-.78.42-1.305.765-1.605-2.67-.3-5.46-1.335-5.46-5.925 0-1.305.465-2.385 1.23-3.225-.12-.3-.54-1.53.12-3.18 0 0 1.005-.315 3.3 1.23.96-.27 1.98-.405 3-.405s2.04.135 3 .405c2.295-1.56 3.3-1.23 3.3-1.23.66 1.65.24 2.88.12 3.18.765.84 1.23 1.905 1.23 3.225 0 4.605-2.805 5.625-5.475 5.925.435.375.81 1.095.81 2.22 0 1.605-.015 2.895-.015 3.3 0 .315.225.69.825.57A12.02 12.02 0 0024 12c0-6.63-5.37-12-12-12z"
                />
              </svg>
              <strong class="text-amber-300">BeReal-GDPR-Photo-Toolkit</strong>
            </div>
            <ExternalLink size={13} class="text-secondary" />
          </div>
          <span class="text-secondary text-desc">
            The toolkit by <em>hatobi</em> informed archive processing, metadata
            restoration, and picture-in-picture compositing.
          </span>
          <span class="github-subtext tabular-nums text-amber-400"
            >github.com/hatobi/bereal-gdpr-photo-toolkit &rarr;</span
          >
        </a>

        <a
          href="https://github.com/RhetTbull/makelive"
          target="_blank"
          rel="noreferrer"
          class="credit-card-link"
        >
          <div class="credit-card-head">
            <div class="credit-brand-title">
              <svg
                class="github-icon"
                width="16"
                height="16"
                viewBox="0 0 24 24"
                fill="currentColor"
              >
                <path
                  d="M12 0C5.37 0 0 5.37 0 12c0 5.31 3.435 9.795 8.205 11.385.6.105.825-.255.825-.57 0-.285-.015-1.23-.015-2.235-3.015.555-3.795-.735-4.035-1.41-.135-.345-.72-1.41-1.23-1.695-.42-.225-1.02-.78-.015-.795.945-.015 1.62.87 1.845 1.23 1.08 1.815 2.805 1.305 3.495.99.105-.78.42-1.305.765-1.605-2.67-.3-5.46-1.335-5.46-5.925 0-1.305.465-2.385 1.23-3.225-.12-.3-.54-1.53.12-3.18 0 0 1.005-.315 3.3 1.23.96-.27 1.98-.405 3-.405s2.04.135 3 .405c2.295-1.56 3.3-1.23 3.3-1.23.66 1.65.24 2.88.12 3.18.765.84 1.23 1.905 1.23 3.225 0 4.605-2.805 5.625-5.475 5.925.435.375.81 1.095.81 2.22 0 1.605-.015 2.895-.015 3.3 0 .315.225.69.825.57A12.02 12.02 0 0024 12c0-6.63-5.37-12-12-12z"
                />
              </svg>
              <strong class="text-rose-300">makelive</strong>
            </div>
            <ExternalLink size={13} class="text-secondary" />
          </div>
          <span class="text-secondary text-desc">
            The tool by <em>RhetTbull</em> served as a reference for pairing still
            photos and videos in Apple Live Photos.
          </span>
          <span class="github-subtext tabular-nums text-rose-400"
            >github.com/RhetTbull/makelive &rarr;</span
          >
        </a>
      </div>

      <h3 class="title-sm">Maps &amp; location data</h3>
      <ul class="map-credits text-secondary text-body">
        <li><a href="https://www.naturalearthdata.com/about/" target="_blank" rel="noreferrer">Natural Earth</a> — Country outlines for the offline map.</li>
        <li><a href="https://maplibre.org/maplibre-gl-js/docs/" target="_blank" rel="noreferrer">MapLibre GL JS</a> — Renders the interactive Memories map.</li>
        <li><a href="https://www.geonames.org/" target="_blank" rel="noreferrer">GeoNames</a> — Offline cities and region names, adapted from admin1CodesASCII under <a href="https://creativecommons.org/licenses/by/4.0/" target="_blank" rel="noreferrer">CC BY 4.0</a>.</li>
        <li><a href="https://www.maptiler.com/" target="_blank" rel="noreferrer">MapTiler</a> — Optional online street maps and place labels.</li>
        <li>
          <a href="https://nominatim.org/" target="_blank" rel="noreferrer">Nominatim</a> uses data from
          <a href="https://www.openstreetmap.org/copyright" target="_blank" rel="noreferrer">© OpenStreetMap contributors</a> for optional online location labels in recaps.
        </li>
      </ul>
    </div>

    </div>
    <aside class="project-column" aria-label="Project information">
      <!-- 0. Author & Official Repository Card -->
    <div class="card section-card author-highlight-card">
      <div class="author-card-header">
        <div class="author-info-left">
          <div class="repo-badge-icon">
            <svg
              class="github-icon"
              width="22"
              height="22"
              viewBox="0 0 24 24"
              fill="currentColor"
            >
              <path
                d="M12 0C5.37 0 0 5.37 0 12c0 5.31 3.435 9.795 8.205 11.385.6.105.825-.255.825-.57 0-.285-.015-1.23-.015-2.235-3.015.555-3.795-.735-4.035-1.41-.135-.345-.72-1.41-1.23-1.695-.42-.225-1.02-.78-.015-.795.945-.015 1.62.87 1.845 1.23 1.08 1.815 2.805 1.305 3.495.99.105-.78.42-1.305.765-1.605-2.67-.3-5.46-1.335-5.46-5.925 0-1.305.465-2.385 1.23-3.225-.12-.3-.54-1.53.12-3.18 0 0 1.005-.315 3.3 1.23.96-.27 1.98-.405 3-.405s2.04.135 3 .405c2.295-1.56 3.3-1.23 3.3-1.23.66 1.65.24 2.88.12 3.18.765.84 1.23 1.905 1.23 3.225 0 4.605-2.805 5.625-5.475 5.925.435.375.81 1.095.81 2.22 0 1.605-.015 2.895-.015 3.3 0 .315.225.69.825.57A12.02 12.02 0 0024 12c0-6.63-5.37-12-12-12z"
              />
            </svg>
          </div>
          <div class="author-text">
            <div class="repo-name-row">
              <strong class="text-white text-sm font-bold"
                >NotToxel / BeRealStudio</strong
              >
              <span class="badge badge-yellow text-xs tabular-nums"
                >v{APP_VERSION}</span
              >
            </div>
            <p class="text-secondary text-xs author-subline">
              Authored &amp; maintained by <button
                type="button"
                class="author-inline-link"
                on:click={() => openLink("https://github.com/NotToxel")}
                >NotToxel</button
              > &bull; GPL-3.0 Licensed
            </p>
          </div>
        </div>

        <div class="author-actions">
          <button
            type="button"
            class="btn btn-secondary btn-sm"
            on:click={() =>
              openLink("https://github.com/NotToxel/BeRealStudio")}
            title="Open Repository on GitHub"
          >
            <Star size={13} class="text-amber-400" />
            <span>Star on GitHub</span>
            <ExternalLink size={11} class="text-secondary" />
          </button>

          <button
            type="button"
            class="btn btn-secondary btn-sm"
            on:click={() =>
              openLink("https://github.com/NotToxel/BeRealStudio/issues")}
            title="Open Issue Tracker"
          >
            <Bug size={13} class="text-rose-400" />
            <span>Report an issue</span>
            <ExternalLink size={11} class="text-secondary" />
          </button>
        </div>
      </div>
    </div>
    <!-- 1. Tech Stack -->
    <div class="card section-card">
      <div class="card-title-row">
        <Cpu size={20} class="text-purple-400" />
        <h2 class="title-sm">Built with</h2>
      </div>

      <p class="text-secondary text-body">
        Tauri hosts the Svelte interface in a desktop window. Rust handles archive
        and media processing, and FFmpeg encodes recap videos.
      </p>

      <div class="tech-grid">
        <div class="tech-item">
          <strong>Local photo orientation</strong>
          <span class="text-secondary"><a href="https://github.com/duartebarbosadev/deep-image-orientation-detection" target="_blank" rel="noreferrer">Duarte Barbosa’s EfficientNetV2 orientation model</a> (MIT), running locally with ONNX Runtime (MIT) and ort (MIT / Apache-2.0).</span>
          <details><summary class="studio-disclosure">Model license</summary><pre class="model-license">{orientationModelLicense}</pre></details>
        </div>
        <div class="tech-item">
          <strong>Tauri v2 + Rust</strong>
          <span class="text-secondary"
            >Native window, file dialogs, and access to local archives</span
          >
        </div>
        <div class="tech-item">
          <strong>Svelte 5 + Tailwind CSS v4</strong>
          <span class="text-secondary"
            >Interface components and styling</span
          >
        </div>
        <div class="tech-item">
          <strong>Rayon Concurrency</strong>
          <span class="text-secondary"
            >Processes photos in parallel during batch exports</span
          >
        </div>
        <div class="tech-item">
          <strong>Symphonia Audio</strong>
          <span class="text-secondary"
            >Pure Rust multi-format audio decoding for exact music-synced
            transitions</span
          >
        </div>
        <div class="tech-item">
          <strong>img-parts EXIF Muxer</strong>
          <span class="text-secondary"
            >Lossless JPEG segment injection for timestamps, GPS, and IPTC
            captions</span
          >
        </div>
        <div class="tech-item">
          <strong>FFmpeg streaming pipe</strong>
          <span class="text-secondary"
            >Raw video frame streaming for H.264 recap video encoding</span
          >
        </div>
      </div>
    </div>

    <!-- 5. License & Open Source Manifesto -->
    <div class="card section-card">
      <div class="card-title-row">
        <Scale size={20} class="text-indigo-400" />
        <h2 class="title-sm">Free &amp; Open Source Software (GPL-3.0)</h2>
      </div>

      <p class="text-secondary text-body">
        BeReal Studio is free and open-source software licensed under the
        <strong
          >GNU General Public License v3.0 or later (GPL-3.0-or-later)</strong
        > &copy; 2026 NotToxel and BeReal Studio Contributors.
      </p>
      <p class="text-secondary text-body">
        You are free to use, run, study, modify, and redistribute this software.
        Any derivative works and modifications must remain open source under the
        same copyleft license terms.
      </p>

      <div class="license-action-row">
        <button
          type="button"
          class="btn btn-secondary btn-sm"
          on:click={() =>
            openLink(
              "https://github.com/NotToxel/BeRealStudio/blob/master/LICENSE",
            )}
          title="View Full GPL-3.0 License on GitHub"
        >
          <Scale size={13} class="text-indigo-400" />
          <span>View Full License (GPL-3.0)</span>
          <ExternalLink size={11} class="text-secondary" />
        </button>
      </div>
    </div>
    </aside>
  </div>
</div>

<style>
  .model-license { white-space: pre-wrap; overflow-wrap: anywhere; max-height: 240px; overflow: auto; color: var(--text-secondary); font-size: 11px; line-height: 1.6; margin-top: 10px; }
  .about-view {
    display: flex;
    flex-direction: column;
    max-width: 1740px;
    min-width: 0;
    overflow-wrap: anywhere;
    margin-inline: auto;
    gap: 28px;
    padding-bottom: 40px;
  }

  .about-hero {
    display: flex;
    flex-direction: column;
    align-items: start;
    justify-content: end;
    gap: 12px;
    position: relative;
    overflow: hidden;
    isolation: isolate;
    min-height: clamp(265px, 38vh, 430px);
    padding: clamp(28px, 5vw, 78px);
    border-radius: 16px;
    background: #292720;
    color: #f1e9d7;
  }

  .about-hero h1 {
    font-size: clamp(3rem, 7vw, 6rem);
    line-height: 0.95;
    letter-spacing: -0.04em;
  }

  .about-hero .subtitle { color: #d6cdb9; }
  .about-hero .version-tag { color: #d1c18c; }

  .logo-circle {
    position: absolute;
    z-index: -1;
    right: clamp(12px, 5vw, 90px);
    top: 50%;
    translate: 0 -50%;
    display: grid;
    place-items: center;
    width: clamp(116px, 24vw, 360px);
    aspect-ratio: 1;
    border: 1px solid #655c45;
    border-radius: 50%;
  }

  .dot {
    width: 45%;
    aspect-ratio: 1;
    border-radius: 50%;
    background: #8e7d4a;
  }

  @media (max-width: 920px) {
    .logo-circle { opacity: 0.35; }
  }

  @media (max-width: 860px) and (max-height: 680px) {
    .about-view { gap: 14px; }
    .about-hero { min-height: 180px; padding: 20px; }
    .about-hero h1 { font-size: clamp(30px, 6vw, 44px); }
  }

  .update-row { display: flex; flex-wrap: wrap; gap: 10px; align-items: center; }
  .version-tag {
    font-size: 11.5px;
    font-variant-numeric: tabular-nums;
    color: var(--text-muted);
  }

  .subtitle {
    font-size: 14px;
    max-width: 580px;
    line-height: 1.5;
  }

  .sections-list {
    display: grid;
    grid-template-columns: minmax(0, 1.6fr) minmax(0, 1fr);
    align-items: start;
    gap: clamp(16px, 2vw, 32px);
  }

  .guide-column,
  .project-column {
    min-width: 0;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 20px;
  }

  .guide-column .section-card {
    padding: clamp(20px, 3vw, 44px);
  }

  .guide-column .card-title-row h2 { font-size: clamp(20px, 2.2vw, 32px); }
  .guide-column .text-body { max-width: 68ch; }

  @media (max-width: 980px) {
    .sections-list { grid-template-columns: minmax(0, 1fr); }
  }

  .section-card {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .author-highlight-card {
    background: linear-gradient(
        135deg,
        rgba(255, 230, 0, 0.04) 0%,
        rgba(139, 92, 246, 0.04) 100%
      ),
      #111116;
    border: 1px solid rgba(255, 255, 255, 0.12);
    box-shadow: 0 4px 24px rgba(0, 0, 0, 0.4);
  }

  .author-card-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    flex-wrap: wrap;
  }

  .author-info-left {
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 14px;
  }

  .repo-badge-icon {
    width: 44px;
    height: 44px;
    border-radius: var(--radius-md);
    background: #181822;
    border: 1px solid rgba(255, 255, 255, 0.1);
    display: flex;
    align-items: center;
    justify-content: center;
    color: #ffe600;
    flex-shrink: 0;
    box-shadow: 0 2px 10px rgba(0, 0, 0, 0.3);
  }

  .author-text {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .repo-name-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }

  .author-subline {
    margin: 0;
    line-height: 1.4;
  }

  .author-inline-link {
    background: transparent;
    border: none;
    padding: 0;
    color: #ffe600;
    font-weight: 600;
    cursor: pointer;
    text-decoration: underline;
    text-underline-offset: 2px;
  }

  .author-inline-link:hover {
    color: #fff266;
  }

  .author-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }

  .card-title-row {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .text-body {
    font-size: 13px;
    line-height: 1.6;
  }

  .tech-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
  }

  .tech-item {
    background: #0e0e11;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-md);
    padding: 12px 14px;
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 13px;
  }

  .tech-item strong {
    color: var(--text-main);
  }

  .tech-item span {
    font-size: 11.5px;
    line-height: 1.4;
  }

  .gdpr-step-list {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 0;
    margin: 0;
    list-style: none;
  }

  .gdpr-step-list li {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    font-size: 13px;
    line-height: 1.55;
    color: var(--text-secondary);
  }

  .step-badge {
    width: 22px;
    height: 22px;
    border-radius: 50%;
    background: rgba(56, 189, 248, 0.14);
    color: #38bdf8;
    border: 1px solid rgba(56, 189, 248, 0.35);
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 11px;
    font-weight: 700;
    flex-shrink: 0;
    margin-top: 1px;
  }

  .map-credits {
    margin: 0;
    padding-inline-start: 1.25rem;
    list-style: disc;
  }

  .map-credits a,
  .tech-item a {
    color: var(--text-main);
    text-decoration: underline;
    text-underline-offset: 0.15em;
  }

  .credits-list {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 240px), 1fr));
    gap: 12px;
  }

  .credit-card-link {
    background: #0e0e11;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-md);
    padding: 14px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-size: 13px;
    text-decoration: none;
    transition: all var(--transition-fast);
  }

  .credit-card-link:hover {
    background: #14141a;
    border-color: rgba(255, 255, 255, 0.2);
    transform: translateY(-2px);
    box-shadow: 0 4px 16px rgba(0, 0, 0, 0.4);
  }

  .credit-card-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  .credit-brand-title {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .github-icon {
    color: var(--text-secondary);
    flex-shrink: 0;
  }

  .credit-card-head strong {
    color: var(--text-main);
  }

  .text-desc {
    font-size: 12px;
    line-height: 1.45;
  }

  .github-subtext {
    font-size: 11.5px;
    font-weight: 500;
    margin-top: 4px;
  }

  .license-action-row {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: 4px;
  }

  @media (max-width: 768px) {
    .tech-grid,
    .credits-list {
      grid-template-columns: 1fr;
    }
  }
</style>
