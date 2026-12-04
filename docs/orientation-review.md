# Photo orientation and landscape layouts

Open **Memories → Orientation**, or choose **Adjust orientation…** from a memory's menu. The export dialog also links to the editor.

The **Orientation & layout** workspace keeps scanning and the review list on the left, the export preview in the middle, and camera/layout controls on the right. **Scan photos** checks both camera files. Search and review status stay visible; **More filters** reveals camera and confidence filters. **Detection details** explains a selected result without crowding the preview.

**Compare original** keeps the original and edited result side by side, including while adjusting rotation, layout, or inset position. **Large gallery** uses nearly the full window and hides editing controls; **Back to editor** restores them. Previous/next controls let you browse the filtered list. Arrow keys work when the preview area has focus.

**Review suggestions** opens an expanded comparison of the proposed result against the original. **Approve & next** saves the visible result; **Reject & next** retains the photo's existing layout and moves on. **Undo decision** restores the previous saved state and returns to that photo, for up to 30 decisions in the current workspace session. Ctrl/Cmd+Z also undoes when focus is outside a control. Rotation and layout suggestions use compact visual labels, with the detector explanation available under Detection details. Inset position diagrams follow the main preview aspect ratio and secondary camera rotation.

The header distinguishes **Not reviewed**, **Unsaved changes**, **Saved**, and **Kept as-is**. **Preview suggestion** changes only the preview; Save retains the adjustment for photo exports. Rotation controls explain which photo is selected (primary background or secondary inset), include a direct **Turn upside down** action, and show both saved/draft rotation angles. Frame choices show portrait/landscape shapes, corner controls show inset placement, and save actions remain fixed below the workspace.

- Rotate the primary camera, secondary camera, or both in 90° steps. Two turns correct an upside-down photo.
- Move the inset to any of the four corners. Camera rotations remain attached to their source images when switching perspectives.
- **Auto** uses the corrected main image's proportions. **Portrait** and **Landscape** fit the whole photo inside a 3:4 or 4:3 frame with black padding, without stretching or cropping.
- Landscape compositions use the same relative inset scale, margins, border, and corner radius as portrait compositions, based on the frame's shorter edge. The inset preserves its own proportions.
- Compare the original layout, reset individual cameras or all adjustments, save, and move to the next memory.

## Finding candidates

**Find orientation candidates** reads both camera files locally. Results flag landscape dimensions, EXIF orientation metadata, and content-based rotation candidates. Filters cover either camera, primary, secondary, both, strong/uncertain content suggestions, review status, date, and caption. Scanning can be stopped between camera images; unreadable photos and content-analysis failures are reported separately.

EXIF transformations are applied once before manual edits in previews and exports. The metadata evidence shown in review describes that existing correction; accepting it does not rotate the image a second time.

Choose **Download content detector · 81 MB** once, then leave **Analyze photo content** enabled when scanning. This choice is remembered between review sessions. The pinned, checksum-verified EfficientNetV2 model runs on this computer with the optimized native ONNX Runtime CPU engine, using at most four inference threads; no Python, cloud account, API key, photo upload, or internet access is needed for subsequent scans. The initial model download requires internet access. The model is stored in the application data folder, independently of imported archives. If it cannot load, the scan stops with an error rather than retrying initialization for every image. **Re-download detector** fetches a fresh verified copy and retains the previous file if installation fails. Metadata-only scanning remains available independently of the detector.

The scan first streams inexpensive metadata results, then analyzes photo content. A bounded worker prepares the next two thumbnails while inference processes the current one. SIMD bilinear resizing preserves the model's 416-pixel resize and 384-pixel center crop; the verification pass rotates the prepared thumbnail rather than resampling a full-resolution photo again. Results arrive in batches rather than one round-trip per camera image. Stop cancels backend work, closing review also cancels, and completed predictions remain available for the next scan. The review renders 200 rows initially; search and filters still cover the complete archive, and Show more reveals further rows.

Content analysis can identify sideways or upside-down scenes even inside portrait-shaped files. It predicts a separate corrective clockwise turn (0°, 90°, 180°, or 270°) for each camera after EXIF normalization. Strong predictions require a softmax score of at least 0.90 and a margin of at least 0.50 over the runner-up, plus a second inference on the corrected image that must identify it as upright with a score of at least 0.80. Scores are model outputs, not calibrated probabilities or guarantees. Blank/low-detail images are left undecided.

Uncertain rotation candidates remain in the manual review queue and are excluded from batch suggestions. Successful predictions are also saved in the app's `orientation/predictions-v3` folder. Cache keys include SHA-256 of the complete camera file, model version, and preprocessing/policy schema. Editing the photo invalidates its result; identical files reuse predictions even after restarting or extracting into another folder. A fully cached scan never initializes the model. Failed or incomplete analysis is retried; manual decisions remain authoritative. A wide image can already be upright: landscape layout remains a subtle, optional suggestion, separate from rotation.

Suggestions can be previewed individually or applied to the filtered unreviewed memories with batch undo. Applying and undoing a batch preserve an unsaved adjustment on the selected photo. Undo removes only the batch's own decisions; later manual edits and decisions in other archives survive. A manually saved adjustment or Keep as-is decision is preserved when rescanning. Switch the status filter to All photos to revisit it. Metadata-only rescans reset the content-confidence filter so their results remain visible.

The detector uses [Duarte Barbosa's natural-photo orientation model](https://huggingface.co/DuarteBarbosa/deep-image-orientation-detection), model revision `9bc7687b9fd5152e220084ca23e13e7fa1daec38`. Model, ONNX Runtime, ort, and fast_image_resize notices are included in `src/lib/licenses/orientation-model.txt` and bundled into About; ONNX Runtime third-party notices are bundled in `static/licenses/onnxruntime-third-party.txt`. This is probabilistic image analysis; unusual viewpoints and deliberately tilted compositions may need manual review.

## Validation

The offline preflight checks suggestion policy (independent cameras, upside-down content, uncertain-result abstention, EXIF composition, corrected frame selection), safe batch undo, preprocessing, checksum rejection, model-replacement rollback, persistent-cache invalidation, metadata deduplication, and releasing a bounded producer when its consumer disconnects. For an explicit download-and-inference check, run `node scripts/verify_orientation_model.mjs`. It evaluates three existing demo photographs (city scene, portrait, and desk) at all four quarter-turns, EXIF normalization/cache invalidation, blank/ambiguous-image abstention from strong suggestions, SIMD resize parity, real cancellation/resume, and disk-cache reuse without a model session. It also prints model-load, cold, cached, decode, resize, and inference timings. These are targeted regression cases, not a representative accuracy measurement for BeReal archives.

Local Windows development measurements for the same three upright fixtures: uncached analysis excluding model load fell from 8,903 ms with tract to 181 ms with ONNX Runtime and optimized preprocessing (about 49×). The final run loaded the model in 210 ms, resized a scene in 1.1 ms, and reused all three disk predictions after resetting the detector in 1 ms. These are fixture measurements on this machine; source resolution, storage, processor, and the number of corrections requiring verification affect archive throughput. Development builds optimize the application's scan hot paths and image libraries so `tauri dev` no longer executes the scan in unoptimized Rust; the first native rebuild with this profile takes longer.

After preparing those fixtures, start `bun run dev` and run `node scripts/verify_orientation_ui.mjs` for browser regression checks. It exercises the real review component with local photographs: draft preservation during batch apply/undo, unrelated-edit preservation, rescanning saved manual decisions, resetting metadata-only filters, independent camera turns, a rendered landscape preview, saved corner placement, and layout at the minimum desktop window size. Set `BROWSER_PATH` if Chrome/Edge is installed outside the script's usual locations, or `ORIENTATION_TEST_BASE_URL` if the development server uses another address. This browser check does not exercise native inference or native file dialogs.

## Saving and exporting

Adjustments and review decisions are stored locally by archive path and primary media filename, independently of list order and ZIP extraction directories. Originals are never modified. A storage error is shown if edits cannot be persisted.

Individual downloads, photo export dialogs, batch folder exports, ZIP exports, and Photo Suite runs use saved edits. Each job receives an edit snapshot at its start. Batch corner selection acts as the default for memories without a saved inset corner. Frame choices inside an individual export dialog affect that export; use the editor's Save to retain a frame preference.

Recap videos, video memories, Motion Photos, and Apple Live Photos do not apply saved photo edits in this release. Photo Suite pauses saved edits for a run that creates Motion/Live Photos so stills remain aligned with the original moving clips; the configuration and log explain this behavior. Turn those options off for adjusted still exports.

Preview rendering reuses a bounded cache of 12 EXIF-normalized RGB thumbnails in the desktop app, invalidated by source path, file size, modification time, and requested resolution. Rotations happen after thumbnail generation; full-resolution exports bypass the cache. Browser previews reuse their decoded camera images, debounce rapid adjustments, and skip identical render requests. Content scan preparation handles at most four sources in parallel ahead of the bounded inference queue.

## Confidence filters and keyboard review

The Show menu uses the app's custom dropdown, with arrow-key navigation, typeahead, Enter to choose, and Escape to dismiss. Detector confidence can show verified rotations at 90%, 95%, or 99% minimum score, uncertain rotations, or layout/metadata-only matches. The percentage is the model score rather than a calibrated probability that the photo is incorrectly oriented. Unusual viewpoints can produce incorrect suggestions even at high scores. A failed upright-verification pass remains uncertain regardless of its score, and wide photos without a rotation prediction stay separate from verified rotations.

Both camera scores appear below the preview, with candidate scores also shown in the photo list. Review suggestions respects the current confidence and camera filters and starts with an unreviewed match. Uncertain turns can be previewed and approved individually; they remain excluded from batch application.

In focused review: **A** previews the suggestion, **S** saves, **Enter** saves and moves to the next photo, **R** rejects and moves on, **Left/Right** browse, and **Z** (or Ctrl/Cmd+Z) undoes the last decision and returns to that photo. Typing in search and navigating dropdowns do not trigger review actions.

Inset position diagrams obtain both camera dimensions as soon as the photo is selected, without requiring a scan. They reflect each camera's independent rotation and the selected output frame, including the inset's size relative to the output's short edge.

## Scan recovery and reset controls

A new scan cancels a previous scan left behind by a reopened editor and waits for its worker to release the scan slot before proceeding. Only the explicit busy response is retried, for up to ten seconds; other errors are surfaced directly. Cancellation remains available while waiting. A general scan error no longer recommends re-downloading a valid detector. A failed status check offers Check detector again instead of claiming the detector is missing. A failed replacement download preserves the installed detector's usable state.

The four filters share the app font, button weight, sizing, and dropdown styling. Menus are placed inside the dialog and avoid its edges, so sidebar scrolling does not clip their options.

Turn 180 degrees is a bordered button alongside Reset rotation. Reset rotation clears the selected camera's turn only. Restore original photo replaces the current photo's preview draft with zero camera turns, Auto layout, and the default top-left inset. It affects neither other photos nor the saved edit until Save is pressed.

## Stable previews and discoverable shortcuts

Keyboard help is always visible in the dialog header, in both the editor and expanded gallery. Large gallery (G) opens a full-window comparison without requiring a detector scan. G returns to the editor; C toggles comparison; Left/Right browse; 1/2/3 select primary/secondary/both cameras; [ and ] rotate that selection by 90 degrees. A previews the available suggestion, S saves, Enter saves and advances, R keeps the existing saved appearance and advances, and Z undoes the previous saved decision. Search, dropdowns, and text fields retain their normal typing behavior.

Photo loading shows a skeleton, including an inset placeholder, until the replacement image has decoded. Reduced-motion preferences disable its shimmer. Photo proportions change inside a fixed preview viewport; the date/status header, navigation, confidence row, suggestion area, and footer keep their positions as metadata and portrait/landscape images arrive. The Undo action remains in place and is disabled until a decision can be undone.
