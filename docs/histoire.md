# Studio UI catalog

Run `bun run story:dev` and open [Histoire](http://localhost:6006/). The catalog includes every Svelte component under `src/components` and all nine screens under `src/views`, grouped into Components, Icons, Memories, and Screens. Studio contains the original button gallery and live color, typography, shape, and focus examples. Design System contains the generated Tailwind reference.

Each entry renders the real application component with the shared stylesheet and local fonts. Screens and archive-dependent components use fictional sample memories, photos, comments, reactions, activity, and processing results. Native commands use Tauri's browser mocks. File pickers and processing actions return sample results and do not access the filesystem or run the Rust backend. Maps use the application's offline map. Network map detail requires a MapTiler key, as in the application.

Open variants to review disabled controls, loading indicators, empty states, no results, and the memories grid, calendar, map, and people views. Use Histoire's viewport controls to review compact and wide layouts. NavigationScope and NavigationState are behavioral helpers and have explanatory examples because they do not draw an interface themselves.

## Maintaining coverage

`bun run story:sync` generates stories for new components and screens. The development and build commands run this automatically. Generated stories live in `src/histoire/stories`. Add state names to `scripts/generate-histoire.mjs`, and supply props and store data in `src/histoire/fixtures.ts`. Keep fixtures deterministic and local. `CatalogPreview.svelte` loads only the selected component in the browser, keeping metadata collection independent of the application dependency graph.

`bun run story:check` checks that every component and screen has a current generated story. `bun run check` checks Svelte and TypeScript. `bun run story:build` creates the static catalog. `bun run story:verify` exercises every variant in a headless browser at 390px and 1280px, checks rendering errors, tests the long picker menu and Escape dismissal, and saves screen captures and a JSON report in the temporary `bereal-histoire` folder. Set `HISTOIRE_URL`, `BROWSER_PATH`, or `HISTOIRE_REPORT_DIR` to override defaults. `HISTOIRE_FILTER` can restrict verification to a component path.

## Startup configuration

Histoire discovers stories only under `src`. The Markdown watcher excludes Rust build output, archives, generated assets, and caches. The Tailwind token plugin receives the explicit `src/styles/global.css` entry and watches `src`, avoiding a separate traversal of the Rust target folder. UI package dependencies are prebundled so opening a lazy preview does not repeatedly restart the dependency optimizer. Static assets are served from `static`, matching the application.

The Svelte story-state transform runs before the Svelte compiler. This avoids parsing compiled JavaScript as Svelte source, which caused the `new.target` collection error with the installed Histoire beta. Vitest, the Playwright browser provider, and Playwright are installed for Histoire's browser-test feature. The rendering verification script uses the project's existing headless-browser tooling and an installed Chrome or Edge.
