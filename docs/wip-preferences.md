# Export, profile and settings

- Unified export defaults at 90 via src/lib/exportDefaults.ts for individual and batch exports, quick actions, context menu, demo data and photo processing. Old unsaved initial values of 92 or 95 migrate once. Explicit one-click preferences are kept. Rotation buttons expand inside the export preview.
- Grouped Memory details by activity and lateness. Added Android and emulator instructions to Experimental settings and README with links to the Morphe Manager and HX Reborn releases.
- People profile handles use the system browser via BrowserLink. Public profile photo states now distinguish checking, no photo, retry and cached images.
- Headless Chromium smoke tests passed at 720×540 and 1366×850 for six switches, guide links, rotation disclosure, 90 quality, profile URL and unavailable photo state. Demo mode logs a missing timezone IPC mock. Native browser launch, Android backup and live avatar downloads were not exercised. Unmodified scripts/verify_studio_ui.mjs passed 720×540, 920×700 and 1366×850 on an isolated Vite server with watch and HMR disabled to prevent concurrent edits from reloading the test browser.
