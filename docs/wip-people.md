# People and activity

Completed in the working tree. No commits or version changes.

- People.svelte and ActivityBreakdown.svelte now use a wider date dialog, single-use RealMoji dates, a continuous zero-filled monthly series, and responsive activity cards. Timing bins use the earliest nonnegative response per post. Coverage opens the actual inactive posts in the grid.
- Most active memories caches the ranking for the current event selection and renders 12 cards at a time. The detail carousel retains the entire ranking.
- All breakdowns and activity searches open a distinct-post snapshot through ExplorerFilterState.activity. The chip in MemoryFilterBar clears it. Existing facets narrow those results. Known places with GPS also open MemoriesMap and trigger fit. NavigationState restores People selection on Back.
- scripts/verify_enhanced.mjs checks the appropriate scrolling axis for each orientation.
- An ad hoc headless Chrome test passed at 720 and 1280px with 120 synthetic posts across 48 months. Checked ten breakdown selections, missing month, date dismissal, bounded ranking, grid count, Back, map action and clearing the selection. The map action check did not verify tiles or camera. No native archive test.
- The enhanced regression suite passed after integration. Calendar counts include activity snapshots and social filters. Empty results disable month selection. Svelte diagnostics passed.
