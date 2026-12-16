# Memories refresh · 16 December 2026

Work is in the current checkout. Many files already had pending edits at the start. Preserve them, including the existing verification scripts. No commit or version change requested.

| Workstream | Scope | Progress |
| --- | --- | --- |
| Explorer | Single calendar preview, comment action, full-area delayed loading, smoother app navigation, feed and calendar motion, reduced motion | Implemented. Compact and wide regression checks passed. |
| People | Continuous charts, response timing, activity layout, posts without incoming activity, drilldowns, date filter, map links and repeat navigation | See [People notes](wip-people.md) |
| Orientation | Faster interactive comparisons, legibility, timestamps, conservative half turns and confidence | See [orientation notes](wip-orientation.md) |
| Preferences | Export rotation and quality, memory settings, Android import guide, public photos and tags | See [preferences notes](wip-preferences.md) |

## Resume and verify

1. Check git status and the workstream notes before editing. Use hidden, noninteractive commands throughout.
2. Run Vite on 127.0.0.1 port 5173 and the headless checks in scripts. Test compact and wide screens, keyboard and pointer navigation, returning from comments and quick vs slow imports.
3. Run frontend diagnostics, production build and affected native tests. Record any remaining limitations here.

## Integration log

- The original calendar combined hover and focus independently. A single active date now controls the preview. The action moves beside the tile when vertical space is limited. The feed opens from the selected tile or side preview. Short loads skip the visible loader for 180 ms.
- Run scripts/verify_memories_refresh.mjs against STUDIO_UI_URL. It uses the demo and synthetic comments. The Studio UI suite also passed at three widths.
- Calendar and detail views only show positive retake counts. The archive summary also hides when all counts are zero. Regression coverage includes zero, one and multiple retakes, keyboard focus and empty activity filter results.
- The enhanced import suite passed. The first cargo test hit LNK2001 in incremental objects. Running node scripts/preflight.js with CARGO_INCREMENTAL=0 passed all five stages including 62 Bun tests, 86 Rust unit tests and four integration tests. Nine Rust tests were ignored by the suite.
- scripts/verify_navigation.mjs passed all eight groups with the Recap font picker scrolled into view before exercising history. scripts/verify_memories_refresh.mjs passed at 720×540 and 1366×850, including reduced motion at the smaller size. Use BROWSER_PATH pointing to Chrome Headless Shell and an isolated Vite server with HMR and file watching disabled for reproducible runs.

## Remaining manual checks

- Compare orientation suggestions and actual preview latency on a representative local archive. The test photographs exercise the stricter thresholds but cannot establish accuracy across a personal library.
- Check live profile downloads, the desktop browser handoff, map framing and a real Android backup on a device. Automated tests used fixtures for these integrations.
