# BeReal Studio changelog

This page highlights changes people will notice when using BeReal Studio. For the full story behind a release, see its [release notes](docs/releases/).

## 3.0.0 — Search, offline browsing and export controls

- **Find a BeReal faster.** Combine photo and text search with dates, places, camera choices and retake counts.
- **Explore your connections.** See interactions in People and jump from a reaction to the original post.
- **Review photos at your own pace.** Resume orientation reviews, mirror either camera and undo changes for individual posts.
- **Follow your exports.** Browse Activity by month or open the detailed log for a job.
- **Check for updates in Studio.** Review release notes and verify signed update packages before installation.
- **Browse offline.** Open the local map and keep exploring when detailed tiles are unavailable.
- **Choose export names.** Use compact dates and camera labels across photo formats.

[Read the complete v3.0.0 release notes](docs/releases/v3.0.0.md)

## 2.9.0 — Calendar previews, flexible exports & refreshed workflows

- Preview a selected day in the Memories calendar and switch between posts from that day.
- Export several camera compositions in one batch, directly to a folder or into a ZIP.
- Find format, metadata, and camera controls in the reorganized Photo Toolkit. Recap configuration groups media sources, text overlays, and pacing.

[Read the complete v2.9.0 release notes](docs/releases/v2.9.0.md)

## 2.8.0 — Photo corrections, archive reopening & export activity

- Rotate either camera in a still photo, adjust the composition, and review locally generated orientation suggestions. Photo edits carry through supported exports.
- Reopen previously indexed archives faster, with automatic index refresh when a ZIP is replaced.
- Restore views and dialogs with Back and Forward, and export or import app preferences in Settings.
- Follow running jobs on Home and find completed outputs and warnings in Activity. Choose whether to keep generated files when cancelling a Photo Toolkit job.
- Recap font sizes, timezone choices, and Memories selection controls are easier to use.

[Read the complete v2.8.0 release notes](docs/releases/v2.8.0.md) · [See all changes since v2.7.1](https://github.com/NotToxel/BeRealStudio/compare/v2.7.1...v2.8.0)

## 2.7.1 — Multi-selection, parallel batch export & local timezone attribution

### Select and export memories in bulk

- **Multi-Selection Dock:** Select multiple memories across your gallery or calendar. A floating dock at the bottom displays selected counts with instant actions to Export Selection, Export as ZIP, Adjust Timezones, or create recaps.
- **Visual Shift-Range Selection:** Hold Shift and hover over photo cards or calendar dates to see real-time range previews with blue selection or rose deselection highlights and count badges (`+ Select X photos` / `- Deselect X photos`).
- **Parallel Batch Export Engine:** Multi-threaded parallel processing powered by Rayon. Batch export selected memories in Picture-in-Picture, Side-by-Side, Primary only, Secondary only, BTS clip, Motion Photo, or Apple Live Photo formats directly to a destination directory or compressed ZIP archive.
- **Customizable Picture-in-Picture Corner:** In individual and batch exports, choose which corner the secondary camera inset appears in (Top-Left, Top-Right, Bottom-Left, or Bottom-Right). Bulk archive processing in Toolkit remains faithfully locked to native BeReal Top-Left positioning.
- **Clean File Naming:** Saved Picture-in-Picture images and videos now default to `YYYY-MM-DD_combined.<ext>` without redundant suffixes.

### Authentic capture times and timezone attribution

- **Location-Based Timezone Attribution:** High-performance offline reverse geocoding matches GPS coordinates to exact IANA timezones and local Daylight Saving Time rules (e.g. BST vs GMT, EDT vs EST). Capture dates and times accurately reflect the local wall-clock time where the BeReal was taken.
- **EXIF Timezone Metadata:** Automatically embeds `OffsetTime`, `OffsetTimeOriginal`, and `OffsetTimeDigitized` tags into exported JPEGs.
- **Unified TimezonePicker:** A reusable, searchable dropdown component with quick-selection pills for popular international hubs (London, New York, Tokyo, Paris, Sydney, Los Angeles, UTC). Integrated into Settings, ToolkitConfig fallback, and Batch Export modals.

### Smarter filtering and navigation

- **Inverted Filter Toggles:** Quickly find photos lacking specific attributes (*No Location*, *No BTS*, *No Caption*, or *Photos Only*) directly in the filter bar without clearing other search parameters.
- **Calendar & Grid Selection Parity:** Selecting or deselecting a date on the calendar selects or deselects all matching posts for that day. When filters match memories in another month, the calendar automatically jumps to the latest matching month.
- **Context Menu Actions:** Right-click any memory card or calendar day to toggle its selection, export the current batch, or update timezones.

[Read the complete v2.7.1 release notes](docs/releases/v2.7.1.md) · [See all changes since v2.6.0](https://github.com/NotToxel/BeRealStudio/compare/v2.6.0...v2.7.1)

## 2.6.0 — Memories across the map

### Find memories by place

- A new **Map** view shows memories with saved locations as photo pins. Nearby posts gather into clusters, and a soft glow helps show where you have taken the most BeReals.
- Browse from country to city to suburb, then open the memories from a place in a gallery or the familiar feed.
- The map follows your existing search and filters. Its nearby list changes as you move around, so it is easier to explore one area at a time.
- Place names on memory cards and in the feed can take you straight to the matching spot on the map.
- The included world overview works offline. If you want streets and place labels, you can add your own MapTiler key and switch detailed maps on or off.
- Map controls, pin counts, and location jumps have been refined so crowded places are easier to explore.

### Save and share photos more easily

- **Apple Live Photo package** is a new export choice for a BeReal with a behind-the-scenes clip. It makes a `.pvt` folder containing a photo, a short movie, and the information macOS Photos needs to pair them.
- Apple Live Photo exports now report missing clips or FFmpeg problems instead of quietly leaving an incomplete pair.
- Batch photo processing can create the same packages when Apple Live Photos are enabled.
- Picture-in-picture exports more closely match the position, border, and rounded corners of an original BeReal. The on-screen preview has been adjusted to match.
- Export menus make it easier to find the Apple Live Photo package option and explain how to bring it into Photos.

### Everyday improvements

- Search understands more forms of dates and times, as well as captions and place names.
- Moving between a memory and its map location is more direct. Photo cards, feed controls, and map controls have received small navigation and layout improvements.
- The release checks now keep build examples in the README aligned with the app version while leaving download links pointed at the most recently published release.

### Before you use these features

- A memory needs a saved location to appear on the map. Memories without one remain available in the grid, calendar, and feed.
- Detailed street maps need an internet connection and your own MapTiler key. The offline world view and your memory locations work without one.
- Apple Live Photo export needs a behind-the-scenes clip, JPEG output, and FFmpeg. For the tested Mac import route, transfer the `.pvt` folder, then open it in Finder. To get the Live Photo onto iPhone, sync it from Mac Photos or AirDrop the Photos asset.

[Read the complete v2.6.0 release notes](docs/releases/v2.6.0.md) · [See all changes since v2.3.2](https://github.com/NotToxel/BeRealStudio/compare/v2.3.2...v2.6.0)

## 2.3.2 — Performance polish and smoother navigation

The previous release made the app reopen its existing window when launched twice, refined timeline browsing, improved the full-screen memory feed, and strengthened handling of unusual archives and recap settings. [Read the v2.3.2 release notes](docs/releases/v2.3.2.md).

## Earlier releases

- **[2.3.0](docs/releases/v2.3.0.md):** Added video BeReal playback and dual-camera video exports, smoother photo zooming, separate quick-save choices for different kinds of media, and easier calendar browsing.
- **2.2.0:** Improved speed, layout, and the day-to-day feel of the Memories view.
- **2.1.0:** Refined stability and export choices.
- **[2.0.0](docs/releases/v2.0.0.md):** Introduced the Memories explorer, calendar, continuous feed, and interactive dual-camera photo view.
- **1.0.0:** The first unified desktop release.
