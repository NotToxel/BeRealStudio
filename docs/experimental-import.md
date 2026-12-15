# Experimental memory imports

In **Settings → Experimental**, turn on **Morphe backup support**. Both import paths are hidden by default.

- For a standalone library, open **Memories → Open folder** and choose the folder containing the JSON sidecars and camera files.
- To combine backups, open the GDPR ZIP or extracted folder first. Choose **Archive → Link Morphe metadata** and select the phone folder. A folder containing only the JSON sidecars also works.
- Check the preview for duplicates, skipped files and missing photos, then choose **Import and open**. Resolve any skipped conflicts in a separate copy of the source folder before refreshing.

Use **Run in background** during scanning or saving to continue browsing. Open the floating progress button to return to the import. If saving finishes in the background, choose **Open library** when ready.

**Archive** lists saved libraries. Reopening the original ZIP or extracted folder in Memories selects its linked library. Use the trash button beside a library and confirm **Remove from Studio** to forget the entry and remove its local index and unshared extracted media. Original backups, exports and the shared image cache remain intact.

Keep your source folders in place. Studio indexes them in its application data directory. Open **Archive** to check the linked folder. For newly indexed folders Studio compares file names, sizes and modification times. This quick check can miss edits that preserve those attributes. **Refresh metadata** reads the sidecars and shows additions, updates, removals and net activity changes before saving. When nothing changed, choose **Done**. **Change metadata folder** selects a moved or replacement phone folder. If the extracted GDPR cache is lost, reopen the original archive and add the phone backup again.

**Archive → Offline images** offers independent downloads for standard reactions, Instant reactions and profile pictures. The first two contact the BeReal CDN. Profile lookup sends each selected username to its public page. Choose **Run in background** to keep browsing while Studio is open. Use the progress indicator to pause, resume or stop the queue. Studio retries temporary failures up to twice and waits on HTTP 429 responses. The summary separates unavailable photos from request errors. Choose **Retry** for one failed request or retry all failures, then **Done**. Unavailable images are skipped on subsequent runs unless you choose to recheck them. In **People**, open an individual profile to download or refresh its picture. Refresh checks the public profile again. If the image URL is unchanged and BeReal previously returned a strong ETag, Studio sends a conditional request. A 304 response skips the image transfer. Otherwise Studio compares the SHA-256 hash of the downloaded image with the saved copy. Both checks can report **No change**. **Clear cache** lets you select individual images, categories or the entire shared cache before confirming removal. Clearing a profile removes its history. **Previous profile photos** lists distinct cached versions by first observation. Clearing the shared image cache also clears that history. Studio cannot reconstruct photos it never observed.

Open a RealMoji to browse the reaction strip. Click the large portrait or username to open the person. **Download RealMoji** saves a JPEG with the reaction time in UTC and attribution, without the parent photo’s location. If the image is missing locally, saving requests it from the BeReal CDN.

In Memories, **Filters** accepts multiple choices per category. A memory can match any selected option within a category and must satisfy all active categories. For example, selecting two people and a thumbs-up finds posts where either of them gave that reaction. Use **Clear** beside a category to keep the other filters.

If the original export contains a readable **friends.json**, the People directory includes exported friends even when they have no recorded activity. Unlisted participants remain visible. Friendship dates come from the export. First seen and last interaction refer to the selected interaction dates. A missing or unreadable friend list does not block the archive.

In **People**, choose **Find my profile** for standalone imports. Combined imports use the username from the GDPR profile. Studio shows your comments in context and excludes your activity from incoming statistics by default. People are grouped by exported username. Renames can split a person's history and reused handles can combine it.

Open a profile’s **Collection** to switch between **Unique** images and **Every use**. Select a reaction to see its original post. In **Insights**, scroll horizontally or zoom to explore the monthly chart. Select a month, hour, day, reaction, place, memory, audience, post type, timing or song to filter the activity list and response times. Music counts distinct active memories per track, using the music text in the backup. No music information is sent to streaming services. Library coverage always spans all dates.

Event filters and charts use UTC. Threads display timestamps in the memory’s time zone when available. The delay from capture to publication is unknown when both timestamps are equal. Activity before the recorded publication time remains visible and does not affect response time medians. Only records with sidecars count towards social coverage.

Open the archive in Photos from Memories to run the usual processing tools. Select still photographs in Memories to send them to Recap. Social text and images stay out of rendered photos and videos.

Turning the experiment off reopens the original archive when available and leaves the index and cache on disk. Turning it back on restores the saved link for the current archive. Use **Refresh metadata** to check for changes to the source folder. **Remove experimental data** removes all experimental indexes and cached interaction images on this device. It leaves original files in place.

## Developer verification

Run `node scripts/preflight.js` and `node scripts/verify_enhanced.mjs`. Set `BROWSER_PATH` to a Chromium executable for the latter. The UI check uses synthetic interactions and mocked Tauri responses.

The ignored `commands::morphe::tests::local_reference` test uses `MORPHE_SAMPLE` and `GDPR_SAMPLE` for a specific local fixture. It reads the phone folder and extracts four metadata files into temporary storage. No personal data belongs in source control.
