# Navigation history

BeReal Studio has one navigation history for the current app session. Use the
header arrows, mouse Back/Forward buttons, browser history controls, Alt+Left /
Alt+Right, or Cmd+[ / Cmd+] on macOS. Controls disable at the session boundaries.
Escape dismisses the most recently opened layer, preserving underlying dialogs.
Ordinary arrow keys and Backspace retain their existing editing/browsing behavior.

## Coverage

- Every main view: Home, Photos, Memories, Recap, Activity, Settings, About,
  Processing, and Complete, including dashboard and background-job shortcuts.
- Memories grid/calendar/map tabs; calendar months, month picker, and picker year.
- Memory feed opening/closing and explicit previous/next memory navigation.
- Memory action/context menus, single export, batch export, batch timezone,
  archive menu, filter menus, advanced filters, and filter selections. Search typing
  is grouped into a single step after a short pause.
- Map results panels, selected groups, detail settings, camera position, and scroll.
  Panning updates the current destination instead of creating a step per movement.
- Orientation review, selected photo, expanded preview, and review mode.
- Font, timezone, date/month/year pickers; custom Select menus; location-rule
  editor; photo preview tabs; missing-file details; expanded Activity logs.
- Reset, overwrite, cancellation, clear-history, and error dialogs/details.
- Main content, memory grid/feed/calendar, and map-results scroll positions.

Configuration values, photo adjustments, selections, exports, file operations,
downloads, and running jobs are not undone or rerun by history. Native file
pickers and operating-system menus retain their native navigation. History is
in memory and starts fresh when the app reloads or restarts. Replacing or
disconnecting an archive invalidates that archive's old dialogs and memory targets
in navigation snapshots.

## Keeping the trail manageable

The app retains at most **50 navigation snapshots**, including the current
destination. Older snapshots and their unused component state are released.
Browser entry IDs remain stable when pruning, and native Back traversal is
clamped to the oldest retained app destination. The browser owns its native
history list; its APIs do not allow deleting individual old entries.

Repeated calendar, feed, filter, photo-preview, and orientation-photo changes
within **750 ms** update the current step instead of adding another one. A pause,
page change, or newly opened nested dialog starts a separate step. Switching
between sibling menus reuses their one menu step. Choosing an option replaces
its menu step with the resulting destination, so Back does not reopen the menu.
Search typing also keeps its
existing 300 ms debounce, while scrolling and map panning never add steps.

Default state for unmounted controls is removed once no retained snapshot needs
it, so browsing hundreds of memory cards does not accumulate their closed menus.
Taking a new path after Back discards the forward branch.

## Implementation

`src/lib/navigation.ts` batches related changes after Svelte updates into a single
history entry. Navigation stores retain the writable-store interface, so existing
view shortcuts all participate. Restoring an entry updates UI state without
running the original click handlers. Duplicate destinations are ignored; a new
visit after going Back discards the forward branch. Closing a layer returns to
its preceding parent entry when their state matches.

The root layout adapts the controller to SvelteKit's shallow-routing API, retaining
the framework's history metadata and existing URL parameters. The initial `view`
query parameter replaces the baseline entry. Hidden retained Memories controls
are inert. Processing views can be revisited after completion without redirect
loops, and stale cancellation confirmations recheck whether their job is running.

Local component state uses `NavigationState` with a stable, unique name inside a
`NavigationScope`. Use `layer={true}` for dismissible menus/dialogs and
`layer={false}` for nested destinations. Use `record={false}` for state such as map
camera position that should be restored without generating extra history steps.
An explicit `group` groups rapid changes to related controls; grouping never
crosses a page/subview change or a change in the stack of open dialogs.
History setters must update presentation state only, never execute commands.
Scrollable containers declare a unique `data-navigation-scroll` name.

## Verification

Run `bun test scripts/navigation.test.ts` for history regression tests, and
`node scripts/preflight.js` for the full project checks. With the development
server running, `node scripts/verify_navigation.mjs` checks the rendered app in
Edge/Chrome, including nested dialogs, scroll restoration, and the compact header.
Set `BROWSER_PATH` or `NAVIGATION_BASE_URL` when needed.
