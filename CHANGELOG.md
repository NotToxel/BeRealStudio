# BeReal Studio changelog

[Download the latest release](https://github.com/NotToxel/BeRealStudio/releases/latest) · [All release notes](docs/releases/)

## 3.0.0 — Rediscover your BeReals

1. **AI Search** finds scenes and colors in either camera and combines visual matches with archive text. Search locally after a one-time model download.
2. **Beat Sync** analyzes music locally with [Beat This!](https://github.com/CPJKU/beat_this) via [danigb’s Rust port](https://github.com/danigb/beat-this-rs) when the model is available. Preview cuts at four speeds, review the selection and set photo duration limits. [MIT notice](src-tauri/models/beat-this/LICENSE.txt)
3. **My interactions** brings your comments, RealMojis and personal insights into Studio from a standard export. Browse undated reactions and save selected images.
4. **People and Insights** link friends’ comments and RealMojis to original posts. Explore reaction collections, response times and trends by month, place or song.
5. **Experimental Morphe support** opens an Android backup on its own or links it to a BeReal export to restore conversations in Memories.
6. **Feed and calendar** keep extra posts after midnight with their original BeReal day. Customize captions and choose which post details appear in the feed.
7. **Maps** spread previews around nearby pins and keep them anchored while panning. Offline labels and the overview map remain available without street tiles.
8. **Recap** accepts handpicked memories across dates. Preview the soundtrack waveform, pacing curves, camera choice, fonts, outlines and place labels before rendering.
9. **Photo review** lets you resume work, rotate or mirror either camera and undo individual changes. Preview layouts and compare neighboring posts before correcting travel time zones.
10. **Saved libraries** let you switch archives, preview duplicates and missing files, and inspect changes before refreshing an import.
11. **Search filters** combine location, weekday, hour, lateness and retakes. Option counts reflect distinct posts, and Studio preserves retake counts and corrects late-post timing.
12. **Background scans** reuse earlier results and support hardware acceleration on compatible computers. Resume interrupted reviews and search indexed photos while processing continues.
13. **Offline profile photos and reactions** lets you download profile photos, standard reactions and Instant RealMojis separately. Pause downloads and keep previously saved profile pictures.
14. **App updates** can download in the background on installed Windows, macOS and Linux AppImage builds. The Windows installer offers repair and clean reinstall options.

[Full release notes](docs/releases/v3.0.0.md)

## 2.9.0 — Calendar previews and flexible exports

- Preview a day in the calendar and switch between posts from that day.
- Save several camera layouts in one batch, directly to a folder or ZIP.

[Full release notes](docs/releases/v2.9.0.md)

## 2.8.0 — Photo corrections and faster reopening

- Review suggested rotations, correct either camera and keep those edits in exports.
- Reopen indexed archives faster. Studio refreshes the index when you replace a ZIP.
- Export or import preferences, track running jobs and choose whether to keep files when cancelling a batch.

[Full release notes](docs/releases/v2.8.0.md)

## 2.7.1 — Batch exports and local capture times

- Select a range of posts in the grid or calendar to export, adjust time zones or make a recap.
- Choose the selfie inset corner for individual and batch exports.
- Use saved locations to restore local capture times, including daylight saving time, in exported JPEGs.

[Full release notes](docs/releases/v2.7.1.md)

## 2.6.0 — Maps and Apple Live Photos

- Browse photo pins and clusters, explore a place by country or city and jump from a post to its location.
- Use the offline world map or add a MapTiler key for street details.
- Export a photo and its behind-the-scenes clip as a Live Photo package for Mac Photos.

[Full release notes](docs/releases/v2.6.0.md)

## Earlier releases

- **[2.3.2](docs/releases/v2.3.2.md)** improved archive handling and reopened the existing window when Studio was launched twice.
- **[2.3.0](docs/releases/v2.3.0.md)** added video playback, dual-camera video exports, photo zoom and quick saves.
- **2.2.0** improved performance in Memories.
- **2.1.0** improved stability and export options.
- **[2.0.0](docs/releases/v2.0.0.md)** introduced Memories, the calendar, the continuous feed and the interactive dual-camera viewer.
- **1.0.0** brought photo processing and recap videos together in one desktop app.
