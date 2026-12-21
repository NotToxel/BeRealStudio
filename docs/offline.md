# Offline and slow-network audit

Studio reads the archive, photos, edits, calendar, friends and saved reactions locally. Opening an archive uses offline geocoding. A webview network preset affects browser traffic only. Rust uses its own HTTP clients. The OS browser also has its own connectivity.

| Request and source | Deadline | Failure, cache and cancellation |
| --- | --- | --- |
| MapTiler style, TileJSON, tiles, glyphs and sprites in MemoriesMap.svelte and network.ts | 8 s per resource including body | Start on bundled Natural Earth data. Fetch the style once. MapLibre requests share the map lifetime. Failed detail returns to the offline style with a retry hint. Closing settings cancels a manual style request. |
| FlagCDN in CountryFlag.svelte and user.json portrait URLs in SocialAvatar.svelte | 8 s | Prefer embedded/local portraits and cached files. The webview can reuse cached images. Remove pending image sources on teardown. Show a globe, initials or emoji on failure. |
| Demo Unsplash photos in devMode.ts | 8 s per image | Local demo placeholders appear immediately. Leaving Memories cancels pending photos. Personal archive photos do not use this service. |
| bere.al profile HTML and BeReal CDN profile/RealMoji images in commands/morphe.rs | 5 s connect, 10 s total per request | Read cache.sqlite and local previews, retain old images on failed refresh, revalidate portraits with ETags. Stop cancels active requests. Repeated connection failures leave queued items available for retry. Explicit background batches can continue. |
| Hugging Face search files in commands/photo_search.rs | 6 s connect, 15 s idle, 30 min per request | Publish the local SQL/FTS5 index first. Keep verified files and resumable partials. Pause or close during download. Local visual indexing can continue when the panel closes. |
| Orientation detector in commands/photos.rs | 6 s connect, 12 s idle, 10 min total | Keep the installed model until verification succeeds. Closing the editor cancels the request. Manual editing and dimension scans remain available. |
| GeoNames cities500.zip in recapper/geocoder.rs | 6 s connect, 12 s idle, 3 min total | Leaving Settings or Recap cancels the transfer. Keep the previous database and built-in place index. |
| Nominatim in recapper/geocoder.rs and commands/recapper.rs | 6 s per request, rate limited | Online recap only. Use cached labels first, switch to local geography for the rest of the job on failure. Job cancellation interrupts waits. |
| GitHub signed manifest, release API and package in updates.rs | 8 s per check, 15 s package idle, 10 min package total | Startup checks run independently. Keep release history and verify cached packages before reuse. Leaving a manual check or dismissing a manual download cancels it. Automatic updates follow Settings. |
| BrowserLink, About, RuleEditor, UpdatePrompt and MapTiler account links | External browser owns the navigation | No HTTP probe in Studio. A reported offline state keeps handle clicks in Studio. OS launch failure is separate from an unreachable web page. |

## Reproduce

Run `bun test scripts/network.test.ts scripts/image-queue.test.ts` and `cargo test --manifest-path src-tauri/Cargo.toml --lib`. For the headless smoke test run `bun run build` then `node scripts/offline-smoke.mjs`. Set CHROME_PATH if Chrome is outside the default Windows location. The smoke test intercepts external web requests, uses synthetic map responses and needs no API key.

## Manual QA

Run each step twice, first offline and then with Slow 3G or a 3–10 second delay plus intermittent 500 responses or dropped connections. Use a packaged desktop build, block outbound traffic for Studio as well as the webview, and leave local assets and loopback available. Use a test profile for cold-cache checks. Repeat with saved images, models and locations. Keep Console and Network open.

- [ ] Launch and reopen an existing archive. Scroll the grid while updates are pending. Search a caption, clear it and switch calendar months. No startup wait, stuck overlay or unhandled rejection.
- [ ] Open a memory, step through photos and dismiss with Escape. Open People and a reaction in SocialDetail. Cached portraits and reactions survive refresh failure. Missing images show initials or emoji. Leave mid-request, then reopen and retry.
- [ ] Click a bere.al handle. Expect an offline hint or an external browser. Studio stays usable. Try again after reconnecting.
- [ ] With map details enabled, pan, select a pin and use the sidebar while the style or tiles stall. Verify the offline map and pins return. Close settings during a retry and navigate away.
- [ ] Rotate and reset a photo while the detector downloads. Scan dimensions, close during transfer, reopen and retry. Verify a previously installed detector still works.
- [ ] Start AI Search without models. Try a known caption, @handle and date filter during download and after failure. Pause, retry and reconnect. With installed models, verify visual results offline and no fresh downloads.
- [ ] Interrupt a GeoNames refresh and a manual update check. Confirm the previous database remains usable. Run a recap with online labels and check local fallback or cancellation. Reconnect and retry the optional operations.
