# Desktop compatibility matrix

| Platform | Changes and expected behavior | Native checks still needed |
| --- | --- | --- |
| Windows | DirectML stays enabled. The log includes ONNX Runtime's DmlExecutionProvider name. Open and reveal use the Tauri opener. | Test Explorer selection, a locked model file, DirectML inference and CPU retry on a machine without a usable adapter. |
| macOS | Both architectures enable CoreML. Finder launches can locate FFmpeg and FFprobe in Homebrew and MacPorts directories. Reveal selects a file or opens its parent. | Launch the universal app from Finder on Apple silicon and Intel. Check CoreML registration, real inference, the CPU path, permissions for Photos and external volumes, and WKWebView input. |
| Linux | CPU is the default. The optional linux-cuda feature selects the CUDA runtime and copies its shared libraries for local builds. Reveal falls back to opening the parent directory. | Run the default build on a CPU-only host. Test the CUDA variant with and without usable NVIDIA drivers and libraries. Check WebKitGTK on Wayland and X11, including a desktop without FileManager1. |

## What changed across platforms

- The shared ONNX loader probes the platform provider, requests strict registration, logs the selected provider and rebuilds a CPU session on initialization failure. Vision and orientation retry failed accelerated inference on CPU. Text encoding uses the CPU. An enabled provider can still assign individual operations to CPU. Provider enumeration alone cannot confirm a usable GPU.
- Imports normalize Windows ZIP separators before validating relative paths. Folder metadata lookup prefers exact names, accepts a unique case variant and avoids guessing between ambiguous variants. Toolkit extraction uses a temporary directory scoped to the job. Verified model files replace their siblings with one rename. A failed replacement leaves the existing file in place.
- Video metadata uses an explicit UTC offset. File timestamps are applied after remuxing. The Rust image build includes JPEG, PNG and WebP. HEIC has no dedicated decoder in this build. Convert HEIC inputs before import. Recap rendering uses seven embedded fonts.
- Memories supports Ctrl+F or Cmd+F for search and Ctrl+C or Cmd+C for image copying inside a memory action menu. Editing already handles Ctrl+Z and Cmd+Z. Determinate progress bars have explicit WebKit styling. Production CSS targets Safari 15 for prefixing.

## Windows verification on 18 December 2026

`node scripts/preflight.js` completed all five stages with exit code 0 on Windows.

| Stage | Result |
| --- | --- |
| Manifest checks | Passed for v2.24.0 |
| Frontend diagnostics | Svelte reported 0 errors and 0 warnings. All 86 Bun tests passed. |
| Production frontend | Vite and the SvelteKit static adapter built successfully. |
| Rust tests | 95 unit tests and 4 benchmark tests passed. 10 tests were ignored. The import roundtrip also passed five consecutive standalone runs. |
| Rust release check | `cargo check --release` passed. |

The avatar timeout fixture in `import_roundtrip` could reply immediately after accepting the connection. A loopback probe reproduced Hyper's `UnexpectedMessage` error before the client read the body. The fixture now reads through the end of the HTTP headers before sending one byte and stalling. The original 300 ms read timeout and the assertion requiring a timeout are unchanged. Production error handling is unchanged.

WebKit reported a ResizeObserver loop when a width update reflowed the virtual grid and changed scrollbar visibility. The grid now measures once per animation frame, ignores zero width while hidden and cancels pending measurements on teardown.

Headless WebKit and Chromium ran the production demo on Windows. Both completed four alternating passes at 960 × 460 and 1520 × 960, followed by 12 rapid resizes each, with no page errors or ResizeObserver warnings. Each pass checked search focus, empty results, grid restoration, right-edge menu bounds, End scrolling and Escape dismissal. A first WebKit run timed out waiting three seconds for the menu during concurrent builds. The repeat used a 15-second test wait. Native WKWebView and WebKitGTK checks remain open.

## Build and check locally

Run commands from the repository root with Bun, Node.js, stable Rust and the native Tauri build prerequisites installed. Use PowerShell on Windows and a POSIX shell on macOS or Linux. The preflight script checks manifest versions, Svelte, script tests, the production frontend, Rust tests and the Rust release profile.

### Windows

Use the MSVC toolchain with the Windows SDK and WebView2.

```powershell
bun install --frozen-lockfile
node scripts/preflight.js
bun run tauri build --bundles nsis
$env:RUST_LOG = "info"
bun run tauri dev
```

### macOS

Use Xcode command line tools. The Homebrew line installs the external media tools.

```sh
brew install ffmpeg exiftool
rustup target add aarch64-apple-darwin x86_64-apple-darwin
bun install --frozen-lockfile
node scripts/preflight.js
bun run tauri build --target universal-apple-darwin --bundles dmg,app
lipo src-tauri/target/universal-apple-darwin/release/bereal-studio -verify_arch arm64 x86_64
RUST_LOG=info bun run tauri dev
```

### Linux

These package names follow the Ubuntu 22.04 CI environment.

```sh
sudo apt-get update
sudo apt-get install -y build-essential pkg-config libssl-dev libwebkit2gtk-4.1-dev \
  libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev patchelf libsoup-3.0-dev \
  libjavascriptcoregtk-4.1-dev libfontconfig1-dev libfreetype6-dev libfuse2 \
  libglib2.0-dev squashfs-tools curl wget file ca-certificates xdg-utils \
  ffmpeg libimage-exiftool-perl gstreamer1.0-libav gstreamer1.0-plugins-good
bun install --frozen-lockfile
node scripts/preflight.js
bun run tauri build --bundles deb,appimage
RUST_LOG=info bun run tauri dev
```

For the optional Linux x86_64 CUDA build, stop the first development server and run the following separately. The pinned ort-sys distribution targets CUDA 12. Check the installed package on a clean machine for required ONNX shared libraries before distributing it. CPU retry requires that the base runtime can load.

```sh
cargo test --locked --manifest-path src-tauri/Cargo.toml --features linux-cuda
cargo check --locked --release --manifest-path src-tauri/Cargo.toml --features linux-cuda
bun run tauri build --features linux-cuda --bundles deb,appimage
RUST_LOG=info bun run tauri dev --features linux-cuda
```

## Native acceptance checks

1. Start orientation review and index photos. Inspect the ONNX log for the provider or CPUExecutionProvider. Repeat without a usable accelerator and confirm the same photos complete. With BEREAL_CLIP_TEST_MODELS pointing at verified model files and desk.jpg, portrait.jpg and scene.jpg in src-tauri/target/orientation-test, run `cargo test --manifest-path src-tauri/Cargo.toml accelerator_ranks_the_same_fixture_as_cpu -- --ignored --nocapture` on Windows or macOS. On Linux add `--features linux-cuda` before the test name. Confirm the test actually ran.
2. Import a folder and ZIP containing mixed-case metadata, Unicode filenames and spaces. Test a read-only source, denied output, a canceled extraction, repeated model installation and a second reader during indexing. Check app data under enhanced/<library-id>/library.sqlite, enhanced/images/cache.sqlite and photo-search/<version>. SQLite uses WAL for writes and a five-second busy timeout. Check that lock and permission errors preserve the prior data.
3. Test JPEG, WebP, MOV and MP4 thumbnails, playback and recap export, including a machine missing FFmpeg. Compare a daylight-saving transition and a non-hour offset across the UI, exported metadata and filesystem timestamps. Check the embedded fonts with accented captions.
4. At compact and wide sizes, open the last card's menu, scroll to its final item, press Escape, and verify scroll position. Exercise the sticky filters, progress bars, long labels, keyboard search, image paste into another app, editing undo and modal dismissal. Check a real trackpad and context click.
5. Open a bere.al link in the default browser. Test MapTiler style, tiles and fonts from the packaged WebView origin, including key restrictions and CORS. Geocoding and model downloads use native reqwest, so verify platform certificate trust, interrupted downloads and offline recovery separately. Keep TLS verification enabled.
