import { getContext, setContext } from 'svelte';
import { get, writable } from 'svelte/store';
import type { PipCorner } from './types';

export type Layout = { swapped?: boolean; corner?: PipCorner };
const key = Symbol('viewer layout');

// Export can be opened from a different surface. Never subscribe visible frames to this map.
const exportLayouts = new Map<string, Layout>();

export function rememberExportLayout(path: string, layout: Layout) {
  exportLayouts.set(path, { ...exportLayouts.get(path), ...layout });
}

export function exportLayout(path?: string) {
  return path ? exportLayouts.get(path) : undefined;
}

export function clearExportLayouts() {
  exportLayouts.clear();
}

// A virtualized feed can remount a post. Keep its temporary layout in that viewer only.
function makeLayout() {
  const layouts = new Map<string, Layout>();
  const perspective = writable<'primary' | 'secondary' | undefined>();
  function forExport(path?: string): Layout {
    const local = path ? layouts.get(path) : undefined;
    const fallback = exportLayout(path);
    const view = get(perspective);
    return {
      corner: local?.corner ?? fallback?.corner,
      swapped: local?.swapped ?? (view ? view === 'secondary' : fallback?.swapped),
    };
  }
  return { layouts, perspective, forExport };
}

export function createViewerLayout() {
  return setContext(key, makeLayout());
}

export function viewerLayout() {
  return getContext<ReturnType<typeof makeLayout>>(key) ?? makeLayout();
}
