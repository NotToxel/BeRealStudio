# BeReal Studio — Agent Instructions & Knowledge Base (AGENTS.md)

## 📌 Project Overview
**BeReal Studio** is a unified, cross-platform desktop application built with **Tauri v2 (Rust backend)** and **Svelte 5 + Vite (Frontend)**. It provides an all-in-one suite to import, parse, process, composite, restore metadata on, and create music-synchronized recap videos from personal BeReal GDPR data archives.

---

## 🏗️ Architecture & Directory Structure

```
BeRealStudio/
├── src/                                    # Frontend (SvelteKit SPA + TypeScript)
│   ├── app.html                            # Root HTML & Inter font imports
│   ├── styles/global.css                   # Custom dark design system tokens & font-faces
│   ├── lib/
│   │   ├── types.ts                        # TypeScript models & IPC interfaces
│   │   ├── tauri.ts                        # Tauri IPC bridge & typed event listeners
│   │   ├── stores.ts                       # Svelte reactive state stores
│   │   └── fonts.ts                        # Curated built-in font definitions
│   ├── components/                         # Reusable UI components
│   │   ├── NavBar.svelte                   # Top navigation bar (Home, Photos, Recap, Settings, About)
│   │   ├── Toggle.svelte                   # Animated on/off switch
│   │   ├── Slider.svelte                   # Value range slider with value pill
│   │   ├── FilePicker.svelte               # Native folder & file dialog wrapper
│   │   ├── DateRangePicker.svelte          # Dual date pickers with monthly density histogram
│   │   ├── ProgressBar.svelte              # Streaming progress indicator
│   │   ├── LogConsole.svelte               # Color-coded live terminal log
│   │   ├── ErrorModal.svelte               # Categorized error overlay
│   │   ├── FontPicker.svelte               # Curated 7-font dropdown selector
│   │   └── RuleEditor.svelte               # Geocoded location rules editor
│   ├── views/                              # Primary Application Views
│   │   ├── Home.svelte                     # Main dashboard with hero & feature cards
│   │   ├── ToolkitConfig.svelte            # Photo processing configuration view
│   │   ├── RecapperConfig.svelte           # Recap video configuration view with live preview
│   │   ├── Processing.svelte               # Real-time progress & live streaming log view
│   │   ├── Complete.svelte                 # Summary metrics, output opener & log exporter
│   │   ├── Settings.svelte                 # Global defaults, FFmpeg detection & reset
│   │   └── About.svelte                    # Privacy manifesto, GDPR guide & open source credits
│   └── routes/+page.svelte                 # SPA root page router & settings sync
│
├── src-tauri/                              # Rust Backend (Tauri v2)
│   ├── Cargo.toml                          # Native dependencies (image, img-parts, symphonia, rayon, etc.)
│   ├── tauri.conf.json                     # Desktop window & plugin configuration
│   ├── capabilities/default.json           # Tauri v2 security capabilities
│   └── src/
│       ├── main.rs & lib.rs                # Tauri entry & command registration
│       ├── state.rs                        # Global state, ProgressEmitter & log buffer
│       ├── assets/fonts/                   # 7 Embedded TTF fonts (Inter, Roboto, Outfit, Bebas, etc.)
│       ├── commands/                       # IPC Command Handlers
│       │   ├── archive.rs                  # scan_archive, extract_zip
│       │   ├── toolkit.rs                  # start_toolkit, cancel_toolkit (Rayon multi-core)
│       │   ├── recapper.rs                 # start_recapper, cancel_recapper
│       │   ├── settings.rs                 # load_settings, save_settings, reset_settings
│       │   ├── system.rs                   # check_ffmpeg, list_system_fonts
│       │   └── debug.rs                    # export_debug_log, get_debug_logs
│       ├── pipeline/                       # Photo Processing Logic
│       │   ├── parser.rs                   # JSON parsing & monthly distribution histogram
│       │   ├── image_ops.rs                # Format conversion, PIP & Side-by-Side compositing
│       │   ├── exif_writer.rs              # Lossless EXIF & IPTC JPEG segment injection
│       │   ├── motion_photo.rs             # Samsung SEFH/SEFT binary muxer & GCamera XMP
│       │   ├── video_ops.rs                # FFmpeg dual-video PIP overlay
│       │   ├── date_filter.rs              # Range filtering & density distribution
│       │   └── cleanup.rs                  # Intermediate artifact cleanup
│       └── recapper/                       # Recap Video Engine
│           ├── audio.rs                    # Symphonia audio decoding & duration
│           ├── timing.rs                   # Quadratic ramp / even timing curves
│           ├── geocoder.rs                 # Nominatim reverse geocoding with cache
│           ├── location_rules.rs           # Country-specific location formatting engine
│           ├── font_resolver.rs            # Built-in font resolver & disk loader
│           ├── frame_renderer.rs           # Image resize & text overlay with shadows
│           └── video_encoder.rs            # Raw RGB frame piping to FFmpeg stdin
│
├── static/fonts/                           # Static font files for browser preview parity
├── archive/                                # Legacy Python scripts & specifications (git-ignored)
├── package.json                            # App manifest & dependencies (v0.1.0)
└── README.md                               # User documentation & GDPR guide
```

---

## 🚦 Semantic Versioning & Commit Protocol

1. **Explicit Confirmation Required:**
   - **DO NOT** create git commits automatically or proactively.
   - Only execute `git commit` when given **explicit confirmation / instruction** by the user.

2. **When Confirmation is Given:**
   - **Semantic Version Bump:** Increment the version number in `package.json`, `src-tauri/Cargo.toml`, and `src-tauri/tauri.conf.json` in accordance with SemVer:
     - `PATCH` (`1.0.0` &rarr; `1.0.1`): Bug fixes, UI polish, minor styling updates.
     - `MINOR` (`1.0.0` &rarr; `1.1.0`): New features, major UI additions, new pipeline capabilities.
     - `MAJOR` (`1.0.0` &rarr; `2.0.0`): Breaking architectural shifts or milestone releases.
   - **Clean & Readable Commit Message:** Follow a structured, human-readable format:
     ```
     <type>(<scope>): <concise summary in present imperative tense>

     - Overview: <1-2 sentence high-level summary>
     - Backend (Rust):
       - <Concise bullet points for core logic / commands / crates>
     - Frontend (Svelte):
       - <Concise bullet points for UI, stores, and components>
     ```
     *(Avoid verbose logs, raw command dumps, or test verification outputs).*

3. **Release Branch & CI Verification Protocol:**
   - **Branch Isolation:** Prepare releases on a dedicated release branch (e.g. `release/vX.X.X`) branched off `dev`.
   - **Preflight Checks:** Always run and pass `node scripts/preflight.js` (manifest sync, `svelte-check`, production build, `cargo test`, `cargo check --release`).
   - **Wait for Complete CI & Build Success:** **NEVER merge release branches to `master` until all CI build matrix jobs (Windows, macOS Universal, Linux) have completed and passed with 100% success.**
   - **Merge & Tag:** Only once all release artifacts and checks are verified 100% green, merge into `master`, push tags, and publish.

---

## Studio interface conventions

- Start with the nearest finished Studio view and the tokens in `src/styles/global.css`. Reuse shared components, Inter type styles, surface colors, radii, borders, focus rings, and the existing Lucide icon scale. Style headings, supporting text, numbers, and empty states explicitly.
- Use Studio pickers, buttons, toggles, and dialogs. Avoid browser-default selects, disclosure triangles, unstyled text actions, and bare form controls. Keep semantic HTML, accessible names, keyboard operation, visible focus, and disabled states.
- Place actions beside the content they affect or in a consistent header, toolbar, or footer. Keep related controls aligned and grouped. Reserve floating controls for overlays with a clear anchor and purpose.
- Opening a picker or reviewing a long list should preserve the surrounding viewport and scroll position. Fit menus to the nearest clipping container and the window. Keep the scrollbar, checkmarks, and count badges visible at both edges. Scroll long content inside the surface.
- Use the shared dual-camera rendering and portrait proportions for BeReals. Keep captions and dates associated with their photo. Show the originating post from a reaction and make linked archive sources clear. Filter badges count distinct posts per option.
- Keep map previews anchored while panning. Let them pass behind floating controls and partially cross the viewport edge. Keep controls legible and clickable.
- Check affected states in a headless browser at compact and wide sizes. Exercise long labels, open menus at the right edge, scrolling, keyboard dismissal, empty results, and populated views as relevant.

## 🛠️ Development & Build Commands (Powered by Bun)

- **Development Server:** `bun run tauri dev`
- **Frontend Check / Build:** `bun run build`
- **Backend Tests:** `cargo test` (run in `src-tauri/`)
- **Production Installer Build:** `bun run tauri build`
