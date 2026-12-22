<p align="center">
  <img src="src-tauri/icons/128x128.png" width="88" alt="" />
</p>

<h1 align="center">BeReal Studio</h1>

<p align="center">
  Browse your BeReal archive, restore photo dates and locations, and make a recap set to your music.<br />
  Free and open source for Windows, macOS and Linux.
</p>

<p align="center">
  <a href="https://github.com/NotToxel/BeRealStudio/releases/latest"><img src="https://img.shields.io/github/v/release/NotToxel/BeRealStudio?label=release&amp;color=3478c8" alt="Latest release" /></a>
  <a href="https://github.com/NotToxel/BeRealStudio/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/NotToxel/BeRealStudio/ci.yml?label=build" alt="Build status" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL-7655b5" alt="GNU GPL license" /></a>
  <a href="#privacy"><img src="https://img.shields.io/badge/local--first-22755e" alt="Local-first" /></a>
  <br />
  <a href="#installation"><img src="https://img.shields.io/badge/Windows-0078D4" alt="Windows" /></a>
  <a href="#installation"><img src="https://img.shields.io/badge/macOS-222222?logo=apple&amp;logoColor=white" alt="macOS" /></a>
  <a href="#installation"><img src="https://img.shields.io/badge/Linux-353535?logo=linux&amp;logoColor=FCC624" alt="Linux" /></a>
  <a href="#development"><img src="https://img.shields.io/badge/built_with-Tauri-206b80?logo=tauri&amp;logoColor=white" alt="Built with Tauri" /></a>
</p>

<p align="center">
  <strong><a href="https://github.com/NotToxel/BeRealStudio/releases/latest">Download BeReal Studio</a></strong> ·
  <a href="#features">Features</a> ·
  <a href="#installation">Installation</a> ·
  <a href="#open-your-archive">Open your archive</a> ·
  <a href="CHANGELOG.md">Changelog</a> ·
  <a href="https://github.com/NotToxel/BeRealStudio/issues">Report a bug</a>
</p>

![Memories grid showing both cameras, dates and locations for posts from August 2024](docs/screenshots/memories.jpg)

*Screenshots use a demo archive.*

## Features

### Find a memory, even without a caption

Remember a dog in the park but not the date? Turn on **AI Search** and try `dog in London in summer`. Narrow the results by camera, retakes or time of day. For a specific time, use `weekday:Friday hour:18` to see Friday posts taken between 6 and 7 pm.

Switch between the grid, calendar and map without losing your filters. Preview every post from a day, open a group of photos on the map or draw a boundary around a neighborhood.

| Calendar · switch between posts from the same day | Map · explore photos around a street or landmark |
| :---: | :---: |
| ![August calendar with two photos from the selected Saturday and a day preview](docs/screenshots/calendar.jpg) | ![Detailed London street map with a pin and six nearby BeReals](docs/screenshots/streets.jpg) |

### See both cameras and the conversation

Open a post to swap cameras, move the selfie inset or play a behind-the-scenes clip. Save the view you like, put both cameras side by side or export each shot separately.

With [Morphe metadata](docs/experimental-import.md), you can also read comments and see RealMojis alongside the photo. Open **People** to browse a friend’s reactions and jump back to the post that prompted one.

| A post in the feed | The same post ready to export |
| :---: | :---: |
| ![Flower market BeReal with a selfie inset, reactions and comments](docs/screenshots/feed.jpg) | ![Export dialog showing the flower market and selfie side by side](docs/screenshots/export.jpg) |

### Bring your photos back to your camera roll

Restore capture dates, captions and GPS coordinates from the archive so photos appear in the right place on your timeline. Review suggested rotations, mirror either camera and undo edits on individual posts.

Export a month or your entire archive to a folder or ZIP. Save multiple layouts in one pass, choose how files are named and follow progress in **Activity**. With a behind-the-scenes clip, you can also create Samsung or Google motion photos and Apple Live Photo packages for Mac Photos.

Repeat batch exports leave identical files untouched. When a filename matches but the contents differ, choose **Keep both** for numbered copies or **Replace existing** for the listed files.

### Make a recap that fits your music

Start with selected memories or a folder of photos. Choose a track and use the waveform and average time per photo to plan the cut. Keep a steady pace, build speed through the middle or linger on the first and last shots. Preview dates and place names before exporting an MP4.

Studio suggests a filename from the photo dates and song title. If you’ve already made the same recap, you can open it or render a new copy.

| Photos · preview the layout before a batch export | Recap · adjust the pace to your soundtrack |
| :---: | :---: |
| ![Photo processing with an archive summary and picture-in-picture preview](docs/screenshots/photos.jpg) | ![Recap timing curves, soundtrack timeline and portrait preview](docs/screenshots/recap.jpg) |

<details>
<summary>More screenshots — People and Activity</summary>

| People · explore interactions by month | Activity · follow exports and reopen results |
| :---: | :---: |
| ![Monthly interactions, comments and RealMoji counts in People](docs/screenshots/insights.jpg) | ![Photo batch in progress alongside completed jobs](docs/screenshots/activity.jpg) |

</details>

## Beat Sync

Choose photos or a folder in Recap to see a suggested soundtrack length. Select **Beat Sync** and add a track to see how many photos fit on whole beats. Cinematic, Balanced, Energetic and Half beat aim for four, two, one and half a beat per photo respectively. Each shows the approximate music length for the full selection. Scroll through **Review photos** to adjust the count for this recap. **Use all** restores the original selection.

New recaps start on Ramp Curve. Only Beat Sync runs beat analysis. Studio runs [Beat This! Small](https://github.com/danigb/beat-this-rs) locally and keeps the last six analyses in memory. It falls back to Studio's built-in detector when the model cannot find a reliable pulse. The planner favors bar starts and adjusts pacing using average energy across four bars. Beat Sync reserves nonzero holds for the first and last photos. Optional minimum and maximum photo lengths apply to the remaining photos. Studio fits cuts to whole beats, half beats or intermediate frames as needed. With no usable beats it spaces photos evenly. If the timing cannot fit all photos, adjust the limits or selection before exporting. The gold marks below the waveform show planned photo changes. Taller marks group closely spaced cuts. The average beats per photo excludes opening and closing holds.

The bundled [model files](src-tauri/models/beat-this) include the Small model and mel spectrogram frontend from the Rust port. The standalone Windows EXE uses Studio’s built-in detector when those files are absent. The [MIT notice](src-tauri/models/beat-this/LICENSE.txt) is also available offline under **About → Libraries and model licenses**.

## Installation

Open the [latest release](https://github.com/NotToxel/BeRealStudio/releases/latest) and choose a file under **Assets**.

- **Windows x64** — Run the installer ending in `x64-setup.exe`, or download `bereal-studio.exe` for a portable copy.
- **macOS** — Open the universal `.dmg` for Apple silicon and Intel. Drag **BeReal Studio** into **Applications** and launch it from there. [Blocked by macOS?](#if-macos-cannot-verify-the-developer)
- **Linux x64** — Download the `.AppImage`, allow it to run as a program in file properties and open it. On Debian or Ubuntu, you can also open the `.deb` in your software installer.

### If macOS cannot verify the developer

After copying BeReal Studio from the [official release](https://github.com/NotToxel/BeRealStudio/releases/latest) into **Applications**, open **Terminal** and run these two commands to remove the quarantine flag for this app and launch it.

```sh
xattr -d com.apple.quarantine "/Applications/BeReal Studio.app"
open "/Applications/BeReal Studio.app"
```

## Open your archive

1. **Request your data.** In BeReal, go to **Profile → ⋯ → Help → Contact us** and request a copy of your account data. If the menus differ, see [BeReal Support](https://help.bereal.com/hc/en-us/articles/7285146266269-Contact-us).
2. **Download the ZIP** from the link BeReal sends you. Keep a copy of the original archive.
3. On the Studio home screen, click **Open an archive**. Select the ZIP or its extracted folder, then open a photo in **Memories** to see both cameras.

Already have an Android Morphe backup? Enable **Settings → Experimental → Morphe backup support** and follow the [experimental import guide](docs/experimental-import.md).

### Video and metadata tools

Browsing and basic photo exports work without extra tools. Install **FFmpeg** for recaps, video compositing and Apple Live Photos. Live Photos also require a behind-the-scenes clip and JPEG output. **ExifTool** is optional for additional metadata fields.

<details>
<summary>Install commands for Windows, macOS and Linux</summary>

Run the first command for FFmpeg and the second if you also want ExifTool.

**Windows · WinGet**

```powershell
winget install Gyan.FFmpeg
winget install OliverBetz.ExifTool
```

**macOS · Homebrew**

```sh
brew install ffmpeg
brew install exiftool
```

**Debian or Ubuntu**

```sh
sudo apt install ffmpeg
sudo apt install libimage-exiftool-perl
```

</details>

Restart Studio and check **Settings → System & encoders** to confirm detection.

## Privacy

Studio reads your archive and processes photos and videos on your computer. AI Search and automatic orientation review download models once, then run locally.

- **Maps and labels.** Optional MapTiler street maps reveal the viewed area and your IP address to MapTiler. Online place labels for recaps send coordinates to Nominatim.
- **People.** Fetching missing profile pictures or reactions contacts BeReal. Profile lookups send the selected usernames.
- **Updates.** Studio checks GitHub for releases by default. Change this in **Settings → App updates**. Installation requires your approval.

See [network requests and offline behavior](docs/offline.md) for details.

## Development

Install [Tauri prerequisites](https://tauri.app/start/prerequisites/) for your platform, stable [Rust](https://rustup.rs/), [Node.js with npm](https://nodejs.org/) and [Bun](https://bun.sh/).

```sh
git clone https://github.com/NotToxel/BeRealStudio.git
cd BeRealStudio
bun install
bun run tauri dev
```

<details>
<summary>Developer tools, checks and build outputs</summary>

Start with `bun run tauri dev -- -- --developer` to show developer tools in Settings. Run `node scripts/preflight.js` for version checks, frontend diagnostics, tests, the production web build and Rust release checks.

Build for the current platform with `bun run tauri build`. For a universal Mac build, install both Rust targets with `rustup target add aarch64-apple-darwin x86_64-apple-darwin` and run `bun run tauri build --target universal-apple-darwin` on macOS.

```text
src-tauri/target/release/bundle/nsis/
src-tauri/target/universal-apple-darwin/release/bundle/dmg/
src-tauri/target/release/bundle/deb/
src-tauri/target/release/bundle/appimage/
```

See [signed updates](docs/updater.md) for release configuration.

</details>

## Credits and license

[NotToxel](https://github.com/NotToxel) maintains BeReal Studio under the [GNU General Public License](LICENSE).

Beat Sync uses [Beat This!](https://github.com/CPJKU/beat_this) by Francesco Foscarin, Jan Schlüter and Gerhard Widmer at JKU Linz, via [danigb’s Rust port](https://github.com/danigb/beat-this-rs). The [MIT license and copyright notices](src-tauri/models/beat-this/LICENSE.txt) cover the original code, published model weights and Rust port.

Thanks to [BeReel](https://github.com/theOneAndOnlyOne/BeReel) for the recap idea, [BeReal GDPR Photo Toolkit](https://github.com/hatobi/bereal-gdpr-photo-toolkit) for archive processing and [makelive](https://github.com/RhetTbull/makelive) for Live Photo pairing guidance.

Maps use [MapLibre](https://maplibre.org/maplibre-gl-js/docs/), [Natural Earth](https://www.naturalearthdata.com/about/) and optional [MapTiler](https://www.maptiler.com/) tiles. [Nominatim](https://nominatim.org/) uses data from [© OpenStreetMap contributors](https://www.openstreetmap.org/copyright). AI Search uses [CLIP](https://huggingface.co/Xenova/clip-vit-base-patch32). See the [orientation model and runtime notices](src/lib/licenses/orientation-model.txt) for Duarte Barbosa’s model and ONNX Runtime.
