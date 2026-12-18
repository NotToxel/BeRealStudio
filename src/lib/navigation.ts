import { tick } from 'svelte';
import { writable, type Writable } from 'svelte/store';

type Values = Record<string, unknown>;
type Field = { initial: unknown; set: (value: any) => void; layer: boolean };
type Entry = { values: Values; scroll: Record<string, number>; layers: string[]; group?: string; timestamp?: number };

export const NAVIGATION_HISTORY_LIMIT = 50;
export const NAVIGATION_GROUP_WINDOW_MS = 750;
type HistoryAdapter = {
  push: (url: URL, state: Record<string, unknown>) => void;
  replace: (url: URL, state: Record<string, unknown>) => void;
  read: (event: PopStateEvent) => { session: string; index: number } | undefined;
};

/** One history for routes and nested UI. Entries contain UI state, never commands. */
export function createNavigation({ now = Date.now }: { now?: () => number } = {}) {
  const status = writable({ canBack: false, canForward: false });
  // Local disclosures dismiss in opening order, outside all history snapshots.
  const transient = new Set<() => void>();
  function trackPopover(close: () => void, open: boolean) {
    if (open) transient.add(close);
    else transient.delete(close);
  }
  function closePopovers() {
    for (const close of transient) close();
    transient.clear();
  }
  const fields = new Map<string, Field>();
  const defaults = new Map<string, unknown>();
  const fieldGroups = new Map<string, string>();
  const layerKeys = new Set<string>();
  let values: Values = {};
  let entries: Entry[] = [];
  let index = 0;
  let firstIndex = 0;
  const current = () => entries[index - firstIndex];
  let restoring = false;
  let scheduled = false;
  let commitTimer: ReturnType<typeof setTimeout> | undefined;
  let host: Window | undefined;
  let history: HistoryAdapter;
  let moving = false;
  let layers: string[] = [];
  const session = Math.random().toString(36).slice(2);
  const copy = <T>(value: T): T => structuredClone(value);
  const equal = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);
  const isOpen = (value: unknown, initial: unknown) => value && typeof value === 'object' && 'isOpen' in value
    ? Boolean(value.isOpen) : !equal(value, initial);
  const scrollers = () => [...(host?.document.querySelectorAll<HTMLElement>('[data-navigation-scroll]') || [])];
  const publish = () => status.set({ canBack: index > firstIndex, canForward: index < firstIndex + entries.length - 1 });
  const state = () => ({ berealNavigation: { session, index } });
  const url = () => {
    const result = new URL(host!.location.href);
    result.searchParams.set('view', String(values.view || 'home'));
    return result;
  };

  function pruneUnusedFields(onlyKey?: string) {
    for (const key of onlyKey ? [onlyKey] : defaults.keys()) {
      if (fields.has(key)) continue;
      const initial = defaults.get(key);
      if (!equal(values[key], initial) || entries.some(entry => key in entry.values && !equal(entry.values[key], initial))) continue;
      delete values[key];
      for (const entry of entries) delete entry.values[key];
      defaults.delete(key);
      fieldGroups.delete(key);
      layerKeys.delete(key);
    }
  }

  function commit() {
    clearTimeout(commitTimer);
    commitTimer = undefined;
    scheduled = false;
    if (!host || restoring || !entries.length || equal(current().values, values)) return;
    // Closing a layer returns to its parent and leaves Forward available.
    if (index > firstIndex && current().values.view === values.view && current().layers.length > layers.length && equal(entries[index - firstIndex - 1].values, values)) {
      if (!moving) { moving = true; host.history.back(); }
      return;
    }
    const previous = current().values;
    const changedKeys = Object.keys(values).filter(key => !equal(previous[key], values[key]));
    const groups = new Set(changedKeys.map(key => fieldGroups.get(key)));
    const sameDestination = previous.view === values.view && previous['explorer-view'] === values['explorer-view'];
    const sameLayers = equal(current().layers, layers);
    const group = sameDestination && sameLayers && groups.size === 1 ? groups.values().next().value : undefined;
    const atTip = index === firstIndex + entries.length - 1;
    const siblingLayer = sameDestination && !sameLayers && index > firstIndex && layers.length > 0 &&
      layers.length === current().layers.length && entries[index - firstIndex - 1].layers.length < layers.length &&
      changedKeys.every(key => layerKeys.has(key));
    const closedToParent = sameDestination && index > firstIndex && layers.length < current().layers.length &&
      equal(entries[index - firstIndex - 1].layers, layers);
    const rapidChange = group && current().group === group && now() - (current().timestamp ?? 0) <= NAVIGATION_GROUP_WINDOW_MS;
    if (atTip && (siblingLayer || closedToParent || rapidChange)) {
      entries[index - firstIndex] = { values: { ...values }, scroll: { ...current().scroll }, layers: [...layers], group, timestamp: now() };
      history.replace(url(), state());
      publish();
      return;
    }
    entries = entries.slice(0, index - firstIndex + 1);
    const scroll = { ...current().scroll };
    if (previous.view !== values.view) scroll.main = 0;
    entries.push({ values: { ...values }, scroll, layers: [...layers], group, timestamp: now() });
    index++;
    if (entries.length > NAVIGATION_HISTORY_LIMIT) {
      const excess = entries.length - NAVIGATION_HISTORY_LIMIT;
      entries.splice(0, excess);
      firstIndex += excess;
      pruneUnusedFields();
    }
    history.push(url(), state());
    if (previous.view !== values.view) host.document.querySelector<HTMLElement>('[data-navigation-scroll="main"]')?.scrollTo(0, 0);
    publish();
  }

  function change(key: string, value: unknown, record = true, delay = 0) {
    if (equal(values[key], value)) return;
    // A top-level destination dismisses overlays, atomically with the view change.
    if ((key === 'view' || key === 'explorer-view') && !restoring) {
      closePopovers();
      for (const [name, field] of fields) {
        if (field.layer) {
          values[name] = copy(field.initial);
          field.set(copy(field.initial));
        }
      }
      layers = [];
    }
    values = { ...values, [key]: copy(value) };
    const field = fields.get(key);
    if (field?.layer) {
      layers = layers.filter(name => name !== key);
      if (isOpen(value, field.initial)) layers.push(key);
    }
    if (!record) {
      if (current() && !restoring) current().values[key] = copy(value);
      return;
    }
    if (restoring) return;
    if (delay > 0) {
      clearTimeout(commitTimer);
      scheduled = true;
      commitTimer = setTimeout(() => { void tick().then(commit); }, delay);
    } else if (!scheduled || commitTimer) {
      clearTimeout(commitTimer);
      commitTimer = undefined;
      scheduled = true;
      void tick().then(commit);
    }
  }

  function register(key: string, initial: unknown, set: Field['set'], layer = false, group?: string) {
    if (!defaults.has(key)) defaults.set(key, copy(initial));
    fields.set(key, { initial: copy(defaults.get(key)), set, layer });
    if (group) fieldGroups.set(key, group);
    if (layer) layerKeys.add(key);
    if (!(key in values)) {
      values[key] = copy(initial);
      // Newly mounted closed controls are baseline, not navigation steps.
      for (const entry of entries) if (!(key in entry.values)) entry.values[key] = copy(initial);
    }
    set(copy(values[key]));
    return () => { fields.delete(key); pruneUnusedFields(key); };
  }

  /** Forget archive-specific destinations when the underlying archive changes. */
  function invalidate(matches: (key: string) => boolean) {
    for (const [key, initial] of defaults) {
      if (!matches(key)) continue;
      values[key] = copy(initial);
      fields.get(key)?.set(copy(initial));
      for (const entry of entries) entry.values[key] = copy(initial);
    }
    layers = layers.filter(key => !matches(key));
    for (const entry of entries) entry.layers = entry.layers.filter(key => !matches(key));
  }

  function store<T>(key: string, initial: T, layer = false, delay?: (previous: T, next: T) => number, group?: string): Writable<T> {
    const source = writable(initial);
    register(key, initial, source.set, layer, group);
    return {
      subscribe: source.subscribe,
      set(value) { const wait = delay?.(values[key] as T, value); source.set(value); change(key, value, true, wait); },
      update(fn) { source.update(value => { const next = fn(value); change(key, next, true, delay?.(values[key] as T, next)); return next; }); },
    };
  }

  async function restore(target: number) {
    closePopovers();
    restoring = true;
    index = target;
    values = { ...current().values };
    layers = [...current().layers];
    for (const [key, field] of fields) field.set(copy(key in values ? values[key] : field.initial));
    await tick();
    await tick(); // Allow newly mounted controls and their bindings to settle.
    for (const element of scrollers()) element.scrollTo(0, current().scroll[element.dataset.navigationScroll!] || 0);
    restoring = false;
    moving = false;
    publish();
  }

  function go(delta: number) {
    commit();
    if (!host || moving || index + delta < firstIndex || index + delta >= firstIndex + entries.length) return;
    moving = true;
    host.history.go(delta);
  }

  function dismissTop() {
    const popover = [...transient].pop();
    if (popover) {
      transient.delete(popover);
      popover();
      return true;
    }
    const key = [...layers].reverse().find(name => fields.has(name));
    if (!key) return false;
    const field = fields.get(key)!;
    field.set(copy(field.initial));
    change(key, field.initial);
    return true;
  }

  function start(window: Window, adapter?: HistoryAdapter) {
    host = window;
    history = adapter || {
      push: (url, state) => window.history.pushState({ ...window.history.state, ...state }, '', url),
      replace: (url, state) => window.history.replaceState({ ...window.history.state, ...state }, '', url),
      read: event => event.state?.berealNavigation,
    };
    const requested = new URL(window.location.href).searchParams.get('view');
    if (requested && views.includes(requested)) {
      values.view = requested;
      fields.get('view')?.set(requested);
    }
    entries = [{ values: { ...values }, scroll: {}, layers: [...layers] }];
    index = 0;
    firstIndex = 0;
    history.replace(url(), state());
    publish();
    const pop = async (event: PopStateEvent) => {
      // Allow the framework's router to finish applying the same traversal.
      await tick();
      const target = history.read(event);
      if (target?.session !== session) return;
      // Browser APIs cannot delete individual old entries. Clamp native traversal
      // to the retained window; absolute IDs stay stable as snapshots are evicted.
      if (target.index < firstIndex) {
        moving = true;
        window.history.go(firstIndex - target.index);
      } else if (entries[target.index - firstIndex]) {
        void restore(target.index);
      }
    };
    const keydown = (event: KeyboardEvent) => {
      // Native dialogs handle Escape locally. Keep app history shortcuts available.
      if (event.key === 'Escape' && (event.target as HTMLElement)?.closest?.('dialog[open]')) return;
      const mac = /Mac|iPhone|iPad/.test(window.navigator.platform);
      const direction = event.altKey && !event.ctrlKey && !event.metaKey && !event.shiftKey
        ? event.key === 'ArrowLeft' ? -1 : event.key === 'ArrowRight' ? 1 : 0
        : mac && event.metaKey && !event.altKey && !event.ctrlKey && !event.shiftKey
          ? event.key === '[' ? -1 : event.key === ']' ? 1 : 0 : 0;
      if (direction) {
        event.preventDefault();
        event.stopImmediatePropagation();
        go(direction);
      } else if (event.key === 'Escape' && dismissTop()) {
        event.preventDefault();
        event.stopImmediatePropagation();
      }
    };
    const mouse = (event: MouseEvent) => {
      if (event.button === 3 || event.button === 4) {
        event.preventDefault();
        event.stopImmediatePropagation();
        if (event.type === 'mouseup') go(event.button === 3 ? -1 : 1);
      }
    };
    const scroll = (event: Event) => {
      const element = event.target as HTMLElement;
      const key = element.dataset?.navigationScroll;
      if (key && !restoring && !scheduled && current()) current().scroll[key] = element.scrollTop;
    };
    window.addEventListener('popstate', pop);
    window.addEventListener('scroll', scroll, true);
    window.addEventListener('keydown', keydown, true);
    for (const name of ['mousedown', 'mouseup', 'auxclick']) window.addEventListener(name, mouse as EventListener, true);
    return () => {
      window.removeEventListener('popstate', pop);
      window.removeEventListener('scroll', scroll, true);
      window.removeEventListener('keydown', keydown, true);
      for (const name of ['mousedown', 'mouseup', 'auxclick']) window.removeEventListener(name, mouse as EventListener, true);
      host = undefined;
      clearTimeout(commitTimer);
    };
  }

  return { status, store, trackPopover, register, change, invalidate, start, isRestoring: () => restoring,
    back: () => go(-1), forward: () => go(1) };
}

export const views = ['home', 'toolkit-config', 'recapper-config', 'memories', 'processing', 'complete', 'activity', 'settings', 'about'];
export const navigation = createNavigation();
export const navigationStatus = navigation.status;
export const goBack = navigation.back;
export const goForward = navigation.forward;

export const navigationScope = Symbol('navigation scope');
