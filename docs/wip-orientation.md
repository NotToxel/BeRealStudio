# Orientation gallery work log

- [x] Traced preview delays to two separate native composites, encoding and decoding plus a timer per pane.
- [x] Reuse DualCameraFrame with isolated editor state and shared decoded photos. Support swapping, dragging and zooming in either pane.
- [x] Improve compact and expanded layout, timestamps, scoring and review labels.
- [x] Require stronger verification for half turns and hold simultaneous half turns for manual review.
- [x] 11 Bun suggestion tests passed.
- [x] 13 Rust tests passed including the pinned real detector on three photographs in four orientations. A 92.6% half turn is now correctly held for manual inspection.
- [x] Passed headless scripts/verify_orientation_ui.mjs with the fixtures in src-tauri/target/orientation-test.

Headless checks covered 980×780 and 1180×820, swap, drag, zoom, delayed loading, reduced motion, gallery shortcuts, batch undo and search across 10,000 posts. No broad detector accuracy or native webview speed benchmark was performed.
