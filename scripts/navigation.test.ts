import { describe, expect, test } from 'bun:test';
import { get } from 'svelte/store';
import { createNavigation, NAVIGATION_HISTORY_LIMIT, NAVIGATION_GROUP_WINDOW_MS } from '../src/lib/navigation';

const settle = async () => { for (let i = 0; i < 12; i++) await Promise.resolve(); };

function setup(search = '', options: Parameters<typeof createNavigation>[0] = {}) {
  const navigation = createNavigation(options);
  const view = navigation.store('view', 'home');
  const events = new EventTarget();
  const location = new URL(`http://localhost/${search}`);
  const stack: any[] = [{ kit: 'preserved' }];
  let cursor = 0;
  const history = {
    get state() { return stack[cursor]; },
    replaceState(state: any, _: string, url: URL) { stack[cursor] = state; location.href = url.href; },
    pushState(state: any, _: string, url: URL) { stack.splice(++cursor); stack.push(state); location.href = url.href; },
    go(delta: number) {
      if (cursor + delta < 0 || cursor + delta >= stack.length) return;
      cursor += delta;
      queueMicrotask(() => {
        const event = new Event('popstate');
        Object.assign(event, { state: stack[cursor] });
        events.dispatchEvent(event);
      });
    },
    back() { this.go(-1); },
  };
  const host = Object.assign(events, {
    history, location, navigator: { platform: 'Win32' },
    document: { querySelector: () => null, querySelectorAll: () => [] },
  }) as unknown as Window;
  navigation.start(host);
  const key = async (key: string, modifiers = {}) => {
    const event = new Event('keydown', { cancelable: true });
    Object.assign(event, { key, ...modifiers });
    host.dispatchEvent(event);
    await settle();
    return event;
  };
  return { navigation, view, host, history, stack, key };
}

describe('navigation history', () => {
  test('retains only the latest 50 destinations and keeps absolute browser IDs stable', async () => {
    const { navigation: nav, view, history } = setup();
    const visits = NAVIGATION_HISTORY_LIMIT + 30;
    for (let i = 1; i <= visits; i++) { view.set(`view-${i}`); await settle(); }
    for (let i = 0; i < NAVIGATION_HISTORY_LIMIT - 1; i++) { nav.back(); await settle(); }
    const oldest = visits - NAVIGATION_HISTORY_LIMIT + 1;
    expect(get(view)).toBe(`view-${oldest}`);
    expect(history.state.berealNavigation.index).toBe(oldest);
    expect(get(nav.status).canBack).toBe(false);
    nav.back(); await settle(); expect(get(view)).toBe(`view-${oldest}`);
    history.go(-4); await settle();
    expect(history.state.berealNavigation.index).toBe(oldest);
    expect(get(view)).toBe(`view-${oldest}`);
    nav.forward(); await settle(); expect(get(view)).toBe(`view-${oldest + 1}`);
    view.set('branched'); await settle();
    expect(get(nav.status).canForward).toBe(false);
    nav.back(); await settle(); expect(get(view)).toBe(`view-${oldest + 1}`);
  });

  test('rapid grouped changes keep the initial and final destinations, while pauses create a new step', async () => {
    let time = 0;
    const { navigation: nav, stack } = setup('', { now: () => time });
    const month = nav.store('month', 'January', false, undefined, 'calendar');
    month.set('February'); await settle();
    for (const value of ['March', 'April', 'May']) { time += 100; month.set(value); await settle(); }
    expect(stack.length).toBe(2);
    time += NAVIGATION_GROUP_WINDOW_MS + 1;
    month.set('June'); await settle(); expect(stack.length).toBe(3);
    nav.back(); await settle(); expect(get(month)).toBe('May');
    nav.back(); await settle(); expect(get(month)).toBe('January');
    nav.forward(); await settle(); expect(get(month)).toBe('May');
    month.set('July'); await settle(); expect(get(nav.status).canForward).toBe(false);
  });

  test('switching sibling menus reuses one step and retains the parent and nested dialog steps', async () => {
    const { navigation: nav, stack } = setup();
    const first = nav.store('first-menu', false, true);
    const second = nav.store('second-menu', false, true);
    const nested = nav.store('dialog', false, true);
    first.set(true); await settle();
    first.set(false); second.set(true); await settle(); expect(stack.length).toBe(2);
    nested.set(true); await settle(); expect(stack.length).toBe(3);
    nav.back(); await settle(); expect(get(nested)).toBe(false); expect(get(second)).toBe(true);
    nav.back(); await settle(); expect(get(first)).toBe(false); expect(get(second)).toBe(false);
    nav.forward(); await settle(); expect(get(second)).toBe(true);
  });

  test('unmounted default controls release their unused registry and snapshot state', async () => {
    const { navigation: nav } = setup();
    for (let i = 0; i < 500; i++) { const remove = nav.register(`card-${i}`, false, () => {}); remove(); }
    let value = false;
    nav.register('card-0', true, next => value = next);
    expect(value).toBe(true);
  });

  test('choosing a filter replaces its menu step instead of leaving a redundant open-menu destination', async () => {
    const { navigation: nav, stack } = setup();
    const menu = nav.store('filter-menu', false, true);
    const filter = nav.store('filter', 'all');
    menu.set(true); await settle();
    filter.set('photos'); menu.set(false); await settle();
    expect(stack.length).toBe(2);
    nav.back(); await settle(); expect(get(menu)).toBe(false); expect(get(filter)).toBe('all');
    nav.forward(); await settle(); expect(get(menu)).toBe(false); expect(get(filter)).toBe('photos');
  });

  test('remounting retained non-default state does not change the baseline used for archive invalidation', async () => {
    const { navigation: nav } = setup();
    let selected: { id: string } | null = null;
    const remove = nav.register('map-group', null, value => selected = value);
    nav.change('map-group', { id: 'old-archive' }); await settle(); remove();
    nav.register('map-group', { id: 'old-archive' }, value => selected = value);
    nav.invalidate(key => key === 'map-group');
    expect(selected).toBeNull();
  });

  test('tracks every main view, ignores duplicates, and preserves browser state and query flags', async () => {
    const { navigation: nav, view, stack, host } = setup('?demo=1');
    for (const target of ['toolkit-config', 'recapper-config', 'memories', 'activity', 'settings', 'about', 'processing', 'complete']) {
      view.set(target); await settle(); view.set(target); await settle();
    }
    expect(stack.length).toBe(9);
    expect(host.history.state.kit).toBe('preserved');
    expect(host.location.search).toContain('demo=1');
    nav.back(); await settle(); expect(get(view)).toBe('processing');
    nav.forward(); await settle(); expect(get(view)).toBe('complete');
  });

  test('initial deep links replace the baseline and cannot go back out of the app', async () => {
    const { navigation: nav, view, stack } = setup('?view=settings');
    expect(get(view)).toBe('settings');
    nav.back(); await settle(); expect(stack.length).toBe(1);
    expect(get(nav.status)).toEqual({ canBack: false, canForward: false });
  });

  test('back and forward traverse nested layers, while Escape dismisses only the last opened layer', async () => {
    const { navigation: nav, key } = setup();
    const feed = nav.store('feed', null as string | null, true);
    const exportDialog = nav.store('export', false, true);
    feed.set('memory-1'); await settle();
    exportDialog.set(true); await settle();
    await key('Escape');
    expect(get(exportDialog)).toBe(false); expect(get(feed)).toBe('memory-1');
    nav.forward(); await settle(); expect(get(exportDialog)).toBe(true);
    nav.back(); await settle(); nav.back(); await settle(); expect(get(feed)).toBeNull();
    nav.forward(); await settle(); expect(get(feed)).toBe('memory-1');
  });

  test('switching destinations closes layers in one step and Back restores them', async () => {
    const { navigation: nav, view } = setup();
    const menu = nav.store('menu', false, true);
    menu.set(true); await settle();
    view.set('settings'); await settle(); expect(get(menu)).toBe(false);
    nav.back(); await settle(); expect(get(view)).toBe('home'); expect(get(menu)).toBe(true);
  });

  test('new navigation after Back discards the forward branch', async () => {
    const { navigation: nav, view } = setup();
    view.set('settings'); await settle(); view.set('about'); await settle();
    nav.back(); await settle(); view.set('activity'); await settle();
    expect(get(nav.status).canForward).toBe(false);
    nav.forward(); await settle(); expect(get(view)).toBe('activity');
  });

  test('clicking the preceding destination pushes a new visit rather than acting as Back', async () => {
    const { navigation: nav, view, stack } = setup();
    view.set('settings'); await settle(); view.set('home'); await settle();
    expect(stack.length).toBe(3);
    nav.back(); await settle(); expect(get(view)).toBe('settings');
  });

  test('invalidated archive dialogs cannot return through older history entries', async () => {
    const { navigation: nav, view } = setup();
    const feed = nav.store('feed', null as string | null, true);
    feed.set('old-memory'); await settle(); view.set('settings'); await settle();
    nav.invalidate(key => key === 'feed');
    nav.back(); await settle(); expect(get(feed)).toBeNull();
  });

  test('mouse side buttons navigate once and suppress native duplicate navigation', async () => {
    const { navigation: nav, host, view } = setup();
    view.set('settings'); await settle(); view.set('about'); await settle();
    for (const type of ['mousedown', 'mouseup', 'auxclick']) {
      const event = new Event(type, { cancelable: true }); Object.assign(event, { button: 3 });
      host.dispatchEvent(event); expect(event.defaultPrevented).toBe(true);
    }
    await settle(); expect(get(view)).toBe('settings'); expect(get(nav.status).canForward).toBe(true);
  });

  test('restores local controls after their owner is remounted', async () => {
    const { navigation: nav, view } = setup();
    let open = false;
    const unregister = nav.register('home:menu', false, value => open = value, true);
    open = true; nav.change('home:menu', true); await settle();
    view.set('settings'); await settle(); unregister();
    nav.back(); await settle();
    nav.register('home:menu', false, value => open = value, true);
    expect(open).toBe(true);
  });

  test('Alt+arrows use history without plain arrows or Backspace hijacking editing', async () => {
    const { navigation: nav, view, key } = setup();
    view.set('settings'); await settle();
    expect((await key('ArrowLeft')).defaultPrevented).toBe(false);
    expect((await key('Backspace')).defaultPrevented).toBe(false);
    expect(get(view)).toBe('settings');
    expect((await key('ArrowLeft', { altKey: true })).defaultPrevented).toBe(true);
    expect(get(view)).toBe('home');
    await key('ArrowRight', { altKey: true }); expect(get(view)).toBe('settings');
    expect(get(nav.status).canForward).toBe(false);
  });

  test('macOS Command brackets navigate both directions', async () => {
    const { host, view, key } = setup();
    Object.assign(host.navigator, { platform: 'MacIntel' });
    view.set('settings'); await settle();
    await key('[', { metaKey: true }); expect(get(view)).toBe('home');
    await key(']', { metaKey: true }); expect(get(view)).toBe('settings');
  });

  test('mutable local records cannot rewrite earlier snapshots', async () => {
    const { navigation: nav } = setup();
    const logs = nav.store('logs', {} as Record<string, boolean>);
    logs.update(value => { value.first = true; return value; }); await settle();
    logs.update(value => { value.second = true; return value; }); await settle();
    nav.back(); await settle(); expect(get(logs)).toEqual({ first: true });
    nav.back(); await settle(); expect(get(logs)).toEqual({});
  });

  test('search edits coalesce and Back flushes a pending edit before traversing', async () => {
    const { navigation: nav, stack } = setup();
    const query = nav.store('query', '', false, () => 20);
    query.set('L'); query.set('Lo'); query.set('London');
    await new Promise(resolve => setTimeout(resolve, 30)); await settle();
    expect(stack.length).toBe(2);
    query.set('Paris'); nav.back(); await settle(); expect(get(query)).toBe('London');
    nav.forward(); await settle(); expect(get(query)).toBe('Paris');
  });
});
