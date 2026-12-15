import { withDeadline } from "./jobCancellation";
import { tick } from "svelte";

const viewLoaders = {
  'toolkit-config': () => import('../views/ToolkitConfig.svelte'),
  'recapper-config': () => import('../views/RecapperConfig.svelte'),
  memories: () => import('../views/MemoriesView.svelte'),
  processing: () => import('../views/Processing.svelte'),
  complete: () => import('../views/Complete.svelte'),
  activity: () => import('../views/Activity.svelte'),
  settings: () => import('../views/Settings.svelte'),
  about: () => import('../views/About.svelte'),
};

export type DeferredView = keyof typeof viewLoaders;

type ViewComponent = Awaited<ReturnType<(typeof viewLoaders)[DeferredView]>>['default'];
const pendingViews: Partial<Record<DeferredView, Promise<ViewComponent>>> = {};
export const loadedViews: Partial<Record<DeferredView, ViewComponent>> = {};

export function loadView(view: DeferredView): Promise<ViewComponent> {
  if (pendingViews[view]) return pendingViews[view];
  const componentPromise: Promise<ViewComponent> = viewLoaders[view]().then(module => module.default);
  return pendingViews[view] = withDeadline(componentPromise, 15000, "The view did not finish loading.").then(component => {
    loadedViews[view] = component;
    return component;
  }).catch(error => {
    delete pendingViews[view];
    throw error;
  });
}

export function preloadView(view: DeferredView) {
  void loadView(view).catch(() => {});
}

export async function animateJobResults(showResults: () => void) {
  if (!loadedViews.complete || !document.startViewTransition
      || window.matchMedia('(prefers-reduced-motion: reduce)').matches) {
    showResults();
    return;
  }

  const transition = document.startViewTransition(async () => {
    showResults();
    await tick();
  });
  void transition.ready.catch(() => {});
  await transition.updateCallbackDone;
}
