import assert from 'node:assert/strict';
import { existsSync } from 'node:fs';
import { createServer } from 'vite';
import { launchTestBrowser } from './launch-test-browser.mjs';

const executablePath =
  process.env.BROWSER_PATH ||
  [
    'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
    'C:/Program Files/Google/Chrome/Application/chrome.exe',
    '/usr/bin/chromium',
  ].find(existsSync);
const server = await createServer({
  server: { host: '127.0.0.1', port: 15326, hmr: false, watch: null },
  cacheDir: 'node_modules/.vite-social-test',
  logLevel: 'error',
});
await server.listen();
try {
  const { browser, closeBrowser } = await launchTestBrowser({ executablePath, headless: true });
  try {
    const page = await browser.newPage();
    const errors = [];
    page.on('pageerror', (e) => errors.push(e.message));
    const snap = async (name) => {
      if (process.env.ENHANCED_SCREENSHOTS)
        await page.screenshot({ path: process.env.ENHANCED_SCREENSHOTS + '/' + name + '.png' });
    };
    await page.setViewport({ width: 1280, height: 900 });
    page.setDefaultTimeout(60000);
    page.on('pageerror', (e) => console.warn(e.stack));
    page.on('response', (r) => {
      if (r.status() >= 400 && r.url().includes('127.0.0.1')) console.warn(r.url(), r.status());
    });
    const cdp = await page.createCDPSession();
    await cdp.send('Network.enable');
    await cdp.send('Network.setBlockedURLs', { urls: ['https://*'] });
    await page.goto('http://127.0.0.1:15326/?demo=1');
    await page.waitForSelector('[title="Memories Explorer"]');
    await snap('activity-home');
    await page.click('[title="Memories Explorer"]');
    await page.waitForSelector('.grid-card-wrap');
    await page.click('.archive-info-badge');
    assert.equal(await page.$('.enhanced'), null);
    await page.click('.archive-menu-backdrop');

    // A plain GDPR export can have more local photos than dated reactions.
    await page.evaluate(async () => {
      const { explorerData, activeExplorerView } = await import('/src/lib/memoriesStore.ts');
      explorerData.update(data => {
        window.restoreDemo = () => { activeExplorerView.set('grid'); explorerData.set(data); };
        return { ...data, demo: false, friends: [{ friendUsername: 'friend' }],
          ownComments:Array.from({length:90}, (_,i)=>({text:'Hello world '+i, postId:'one', postedAt:null})),
          ownRealmojis: [
            { createdAt: '2025-03-02T12:00:00Z', emoji: '👍', path: '/demo/front1.webp' },
            ...Array.from({length:139},()=>({ createdAt: null, emoji: '', path: '/demo/front2.webp' })),
          ] };
      });
      activeExplorerView.set('people');
    });
    await page.waitForSelector('.people .directory');
    assert.deepEqual(await page.$$eval('.people nav button', buttons => buttons.map(b => b.innerText)), ['Directory', 'My interactions']);
    assert(await page.$('.directory button.row:disabled'));
    const selectAll = async () => {
      await page.keyboard.down('Control');
      await page.keyboard.press('a');
      await page.keyboard.up('Control');
    };
    await selectAll();
    const selectedMemories = () => page.evaluate(async () => {
      const {selectedMemoryIds} = await import('/src/lib/memoriesStore.ts');
      let size;
      selectedMemoryIds.subscribe(value => size = value.size)();
      return size;
    });
    assert.equal(await selectedMemories(), 0);
    await page.click('.people nav button:nth-child(2)');
    await page.waitForSelector('.reaction-preview');
    const loadNext = async selector => {
      const count = await page.$$eval(selector, els => els.length);
      await page.$eval('#people-scroll', el => el.scrollTop = el.scrollHeight);
      await page.waitForFunction((sel, n) => document.querySelectorAll(sel).length > n, {timeout:6000}, selector, count);
      await page.$eval('#people-scroll', el => el.scrollTop = 0);
    };
    const filterDates = async label => {
      await page.click('[aria-label="RealMoji date availability"]');
      await page.waitForSelector('.filter-select-option');
      const index = await page.$$eval('.filter-select-option', (els, label) =>
        els.findIndex(el => el.innerText.trim() === label), label);
      await (await page.$$('.filter-select-option'))[index].click();
      await page.waitForSelector('.filter-select-option', {hidden:true, timeout:4000});
    };
    await filterDates('Dated');
    assert.equal(await page.$$eval('.reaction-preview', els=>els.length), 1);
    await filterDates('Undated');
    assert.match(await page.$eval('.reaction-preview', el=>el.innerText), /Date unavailable/);
    await page.click('.reaction-preview');
    await page.waitForSelector('.gallery');
    assert.equal(await page.$eval('.modal-footer [aria-live]', el=>el.innerText.trim()), '1 / 139');
    await page.keyboard.press('Escape');
    await page.waitForSelector('.gallery', {hidden:true});
    await selectAll();
    assert.match(await page.$eval('.selection-tools .status', el=>el.innerText), /139 selected/);
    await page.keyboard.press('Escape');
    await filterDates('All photos');
    await loadNext('.reaction-preview');
    await page.click('.reaction-preview');
    await page.waitForSelector('.gallery [aria-label="Download RealMoji"]');
    assert.equal(await page.$('.gallery .post-details'), null);
    await page.$eval('.gallery', el => el.dispatchEvent(new WheelEvent('wheel', {deltaY:120, cancelable:true})));
    await page.waitForFunction(() => document.querySelector('.gallery')?.innerText.includes('Download original'));
    await page.keyboard.press('Escape');
    await page.waitForSelector('.gallery', {hidden:true});
    const collectionTop = () => page.$eval('.collection', grid => grid.offsetTop);
    const topBeforeSelection = await collectionTop();
    await page.click('.select-entry');
    assert.equal(await collectionTop(),topBeforeSelection);
    assert.equal(await page.$$eval('.collection .chosen', els=>els.length),1);
    await selectAll();
    assert.match(await page.$eval('.selection-tools .status', el=>el.innerText), /140 selected/);
    await page.evaluate(() => {
      window.saved = [];
      window.__TAURI_INTERNALS__ = { invoke: async (cmd,args) => {
        if (cmd === 'plugin:dialog|open') return 'folder';
        if (cmd === 'plugin:path|join') return args.paths.join('/');
        if (cmd === 'export_realmoji') window.saved.push(args);
      }};
    });
    await page.click('.selection-tools .export');
    await page.waitForFunction(()=>document.querySelector('.selection-tools .status').innerText.includes('exported'),{timeout:5000});
    const saved = await page.evaluate(()=>window.saved);
    assert.equal(saved.length,140);
    assert(saved.every(s=>s.batch));
    assert.match(saved[0].output,/\.jpg$/);
    assert.equal(saved[0].posted,'2025-03-02T12:00:00Z');
    assert.match(saved[1].output,/\.webp$/);
    await page.evaluate(()=>delete window.__TAURI_INTERNALS__);
    await page.click('.selection-tools [aria-expanded]');
    await page.type('.selection-tools input','front1');
    await page.click('.selection-tools .bar:last-child .btn');
    assert.match(await page.$eval('.selection-tools .status', el=>el.innerText), /1 selected/);
    await page.keyboard.press('Escape');
    assert.equal(await selectedMemories(),0);
    await page.keyboard.press('Escape');
    await page.click('[aria-label="My interactions view"] button:last-child');
    await page.waitForSelector('.own-comments article');
    await loadNext('.own-comments article');
    assert.match(await page.$eval('.own-comments', el=>el.innerText), /Hello world/);
    await page.click('[aria-label="My interactions view"] button:first-child');
    await page.waitForSelector('.people .matrix button:enabled');
    assert.equal(await page.$$eval('.people .item', buttons => buttons.length), 1);
    await page.evaluate(() => window.restoreDemo());
    await page.waitForSelector('.grid-card-wrap');
    await page.click('[title="Settings"]');
    await page.waitForSelector('.settings-nav');
    await page.evaluate(() =>
      [...document.querySelectorAll('.settings-nav button')]
        .find((e) => e.textContent.trim() === 'Experimental')
        .click(),
    );
    const toggle = 'button[aria-label="Morphe backup support"]';
    await page.waitForSelector(toggle, { visible: true });
    assert.equal(await page.$eval(toggle, (b) => b.getAttribute('aria-checked')), 'false');
    await page.evaluate(() => {
      window.__TAURI_INTERNALS__ = { invoke: async (cmd, args) => (cmd === 'morphe_setting' ? args.value : null) };
    });
    await page.click(toggle);
    await page.waitForFunction(
      () =>
        document.querySelector('[aria-label="Morphe backup support"]')?.getAttribute('aria-checked') === 'true',
    );
    await page.evaluate(() => {
      delete window.__TAURI_INTERNALS__;
    });
    await page.click('[title="Memories Explorer"]');
    await page.waitForSelector('.archive-info-badge');
    const retakeCounts = await page.evaluate(async () => {
      const module = async (name) =>
        import(
          performance.getEntriesByType('resource').find((e) => e.name.includes('/src/lib/' + name + '.ts')).name
        );
      const { explorerData } = await module('memoriesStore');
      // Exercise the archive controls instead of the demo sidecar switch.
      explorerData.update(data => ({ ...data, demo: false }));
      window.testExplorerData = explorerData;
      let fixture;
      explorerData.subscribe((data) => {
        if (!data || fixture) return;
        const postedAt = '2026-01-01T00:00:00Z';
        const social = {
          id: 'test',
          postedAt,
          takenAt: '2025-12-31T22:32:00Z',
          visibility: ['friends'],
          isMain: true,
          music: 'Artist - Song',
          realmojis: ['⚡', '👍', '😐', '👻', '😍'].map((emoji, i) => ({
            emoji,
            username: 'person' + i,
            postedAt,
            url: 'https://cdn.bereal.network/Photos/test/realmoji/' + i + '.webp',
          })),
          comments: [
            { username: 'owner', postedAt, text: 'My own comment' },
            { username: 'person1', postedAt, text: 'Nice day' },
          ],
        };
        // Demo photos are sorted by date. The importer joins events by archive index.
        const events = [];
        data.memories.forEach((memory, position) => {
          const event = { ...social, id: memory.id };
          if (position === 0) event.comments = [...social.comments, ...social.comments];
          if (position === 1) event.comments = [];
          if (position === 2) {
            event.comments = social.comments.slice(0, 1);
            event.realmojis = social.realmojis.slice(0, 1);
          }
          events[memory.index] = event;
        });
        fixture = {
          ...data,
          userName: 'owner',
          ownComments: [{text:'Personal comment',postedAt:null}],
          ownRealmojis: [{createdAt:'2025-03-02T12:00:00Z',emoji:'',path:'/demo/front1.webp'}],
          uniqueMonths: [...data.uniqueMonths, '2023-12'],
          memories: data.memories.map((m,i) => i === 2 ? {
            ...m, caption:'A long caption that should wrap without hiding the comments button or reactions', timezoneOverride:'Asia/Tokyo', timezone:undefined, location:undefined,
            monthKey:'2023-12', year:2023, month:12, city:'', locationName:'', country:'',
          } : i === 3 ? {...m, timezoneOverride:'Asia/Singapore', timezone:undefined, location:undefined} : {...m}),
          enhanced: { original: 'original.zip', matched: data.memories.length - 1, added: 1, retained: 0, events, friends: [null, {friendUsername:'friendOnly', friendFullname:'Friend with a very long name that should never push the rest of the directory off screen',createdAt:'2022-01-01T00:00:00Z'}, {friendUsername:'Person1',friendFullname:'Alex Example',createdAt:'invalid'}], folder: 'phone', folderStamp: 'snapshot' },
        };
      });
      // Keep gallery previews available with remote requests blocked.
      for (const [i, memory] of fixture.memories.entries()) {
        const sample = color => 'data:image/svg+xml,' + encodeURIComponent(
          '<svg xmlns="http://www.w3.org/2000/svg" width="120" height="160"><rect width="120" height="160" fill="' + color +
          '"/><text x="60" y="86" text-anchor="middle" fill="white">' + (i+1) + '</text></svg>');
        memory.primaryPath = sample('#276080');
        memory.secondaryPath = sample('#546950');
      }
      window.testRequests = [];
      window.__TAURI_INTERNALS__ = {
        transformCallback: () => 1,
        convertFileSrc: (path) =>
          path === 'avatar.thumb.webp'
            ? 'data:image/webp;base64,AAAA'
            : path === 'avatar.webp'
              ? 'data:image/gif;base64,R0lGODlhAQABAAD/ACwAAAAAAQABAAACADs='
              : path,
        invoke: async (cmd, args) => {
          window.testRequests.push(cmd);
          if (cmd === 'photo_search_status') return { downloaded: 0, total: 100, baseReady: false };
          if (cmd === 'prepare_photo_search') return {
            indexed: args.memories.length, canceled: false, skipped: 0,
            suggestions: args.memories.map(({id}, i) => ({id, topic: i ? null : 'Coffee on back camera'})),
          };
          if (cmd === 'search_photo_content') {
            window.searchFilters = args.filters;
            return [fixture.memories[0].id];
          }
          if (cmd === 'list_common_timezones') return [{value:'Europe/London',label:'London'},{value:'Asia/Tokyo',label:'Tokyo'}];
          if (cmd === 'morphe_setting') return args.value ?? true;
          if (cmd === 'profile_history') return [{path:'avatar.webp', seen:1717500000000}];
          if (cmd === 'plugin:dialog|save') return args.options.defaultPath;
          if (cmd === 'render_photo_preview') return {dataUrl:args.primaryPath, width:120, height:160};
          if (cmd === 'export_single_memory') {
            if (window.failSave) throw Error('Test destination unavailable');
            window.savedMemory = args.opts;
            return args.opts.outputPath;
          }
          if (cmd === 'export_realmoji') window.reactionExport = args;
          if (cmd === 'plugin:dialog|open') return args.options.directory ? 'phone' : 'original.zip';
          if (cmd === 'list_morphe_libraries')
            return [{ path: 'index', original: 'original.zip', folder: 'phone', total: fixture.memories.length }];
          if (cmd === 'load_explorer_memories') window.openedArchive = args.archivePath;
          if (cmd === 'remove_studio_archive') window.removedArchive = args.path;
          if (cmd === 'import_morphe' && !args.token) await new Promise((r) => setTimeout(r, 900));
          if (cmd === 'metadata_changed') return false;
          if (cmd === 'import_morphe' && args.previous)
            return {total:5,comments:2,reactions:5,issues:[],changed:0,newPosts:0,removed:0,unchanged:true};
          if (cmd === 'import_morphe')
            return {
              total: fixture.memories.length,
              comments: 2,
              reactions: 5,
              issues: [],
              matched: 0,
              retained: 0,
              duplicates: 0,
              missing: 0,
              added: fixture.memories.length,
              path: 'index',
              token: 'token',
            };
          if (cmd === 'load_explorer_memories') return args.archivePath === 'original.zip'
            ? {...fixture, enhanced:undefined, friends:fixture.enhanced.friends} : fixture;
          if (cmd === 'morphe_cache' && args.action === 'clear_selected') window.cleared = args.keys;
          if (cmd === 'morphe_cache')
            return {
              ...(window.avatarSaved ? { '@person1': 'avatar.webp' } : {}),
              'https://cdn.bereal.network/Photos/test/realmoji/1.webp':
                'data:image/gif;base64,R0lGODlhAQABAAD/ACwAAAAAAQABAAACADs=',
            };
          if (cmd === 'download_morphe_image') {
            const n = window.testRequests.filter((k) => k === cmd).length;
            if (n <= 4) await window.downloadGate;
            else await new Promise((r) => setTimeout(r, 950));
            if (n === 1) throw { kind: 'missing', stage: 'reaction', status: 404 };
            if (n === 2) throw { kind: 'denied', stage: 'reaction', status: 403 };
          }
          if (cmd === 'download_morphe_image' && args.key.startsWith('@')) { window.avatarSaved = true; return 'avatar.webp'; }
          if (cmd === 'download_morphe_image') return 'data:image/gif;base64,R0lGODlhAQABAAD/ACwAAAAAAQABAAACADs=';
          if (cmd === 'scan_archive')
            return { validationErrors: [], warnings: [], isValid: true, validPostCount: fixture.memories.length };
          return null;
        },
      };
      return fixture.memories.map(m => m.retakeCounter);
    });
    await page.click('.archive-info-badge');
    await page.click('.enhanced button');
    await page.waitForSelector('[aria-label="Import metadata"] .btn-secondary');
    await page.click('[aria-label="Import metadata"] .btn-secondary');
    await page.waitForFunction(() => document.querySelector('.dock')?.innerText.includes('Review import'), {
      timeout: 6000,
    });
    await page.click('.dock');
    await page.waitForSelector('[aria-label="Import metadata"] .btn-primary');
    const imports = () => page.evaluate(() => JSON.parse(localStorage.getItem('bereal_studio_activity_history'))
      .filter(item => item.type === 'morphe'));
    assert.equal((await imports()).length, 0);
    await page.click('[aria-label="Import metadata"] .btn-primary');
    await page.waitForSelector('[aria-label="Offline images"]');
    await new Promise((r) => setTimeout(r, 350));
    await page.waitForSelector('[aria-label="Offline images"] .btn-modal-close', { timeout: 3000 });
    assert.equal(
      await page.$$eval('[aria-label="Offline images"] [role="switch"][aria-checked="true"]', (els) => els.length),
      0,
    );
    assert.equal(await page.evaluate(() => window.testRequests.includes('download_morphe_image')), false);
    // Every memory shares the same five pictures. One is cached and one is Instant.
    const [record] = await imports();
    assert.equal(record.inputPath, 'phone');
    assert.equal(record.status, 'success');
    assert.match(record.details, /5 RealMojis/);
    // Hold the mocked transfers until the progress panel has been minimized.
    await page.evaluate(() => {
      window.downloadGate = new Promise(resolve => window.finishDownloads = resolve);
    });
    await snap('download');
    await page.click('[aria-label="Offline images"] [role="switch"]');
    await page.waitForFunction(
      () =>
        document
          .querySelector('[aria-label="Offline images"] .btn-primary')
          ?.textContent.includes('Download 3 images'),
      { timeout: 5000 },
    );
    await page.click('[aria-label="Offline images"] .btn-primary');
    await page.waitForSelector('[role="progressbar"]');
    await snap('saving');
    await page.click('[aria-label="Offline images"] .btn-primary');
    await page.waitForSelector('.dock');
    await page.evaluate(() => window.finishDownloads());
    await page.waitForFunction(() => document.querySelector('.dock')?.textContent.includes('1 saved'), {
      timeout: 5000,
    });
    assert.equal(
      await page.evaluate(() => window.testRequests.filter((k) => k === 'download_morphe_image').length),
      3,
    );
    await page.click('.dock .summary');
    await page.waitForSelector('.issues button');
    await page.click('[aria-label=\"Offline images\"] summary');
    assert.equal(await page.$$eval('.issues button', (els) => els.length), 1);
    assert.match(await page.$eval('.issues', (el) => el.innerText), /HTTP 403/);
    await page.evaluate(() => {
      window.downloadGate = new Promise(resolve => window.finishDownloads = resolve);
    });
    await page.click('.issues button');
    await page.waitForSelector('[aria-label="Offline images"] [role="progressbar"]');
    assert.equal(await page.$eval('[aria-label="Offline images"] details', (el) => el.open), true);
    await page.evaluate(() => window.finishDownloads());
    await page.waitForFunction(() =>
      document.querySelector('.hero')?.innerText.includes('2 saved · 1 unavailable'),
    );
    assert.match(await page.$eval('.issues', (el) => el.innerText), /HTTP 404/);
    await page.waitForSelector('[aria-label="Offline images"] .btn-primary');
    await page.click('[aria-label="Offline images"] .btn-primary');
    await page.waitForSelector('.stack b');
    await new Promise((r) => setTimeout(r, 350));
    assert.equal(await page.$eval('.stack b', (e) => e.textContent), '+2');
    await page.click('.archive-info-badge');
    await page.waitForFunction(() => document.querySelector('.enhanced small')?.textContent.includes('No file changes'));
    await page.click('.enhanced button:nth-of-type(2)');
    await page.waitForSelector('.unchanged');
    assert.equal(await page.$('[aria-label="Import metadata"] .btn-primary'), null);
    await page.click('[aria-label="Import metadata"] .btn-secondary');
    await page.waitForSelector('.unchanged', {hidden:true});
    await page.click('.review-trigger');
    await page.evaluate(() => [...document.querySelectorAll('.review-menu button')].find(b => b.textContent.includes('Travel time zones')).click());
    await page.waitForSelector('.saved-trigger');
    const editorHeight = () => page.$eval('.saved-trigger', el => el.closest('.modal-card').offsetHeight);
    const height = await editorHeight();
    await page.click('.saved-trigger');
    await page.waitForSelector('.saved-dialog[open]');
    assert.equal(await editorHeight(), height);
    await page.setViewport({width:720, height:540});
    const photoTop = () => page.$eval('.saved-photo', el => el.getBoundingClientRect().top);
    const beforePicker = await photoTop();
    await page.click('.saved-dialog .change-zone');
    await page.waitForSelector('.saved-dialog .tz-popover:popover-open');
    assert.equal(await photoTop(), beforePicker);
    assert(await page.$eval('.saved-dialog .tz-popover:popover-open', el => el.getBoundingClientRect().bottom <= innerHeight));
    await page.keyboard.press('Escape');
    await page.waitForSelector('.saved-dialog .tz-popover:popover-open', {hidden:true});
    await page.setViewport({width:1280,height:900});
    await page.click('.saved-dialog .restore');
    await page.waitForSelector('.saved-list .pending');
    await page.click('.saved-dialog [aria-label="Undo"]');
    assert.equal(await page.$('.saved-list .pending'), null);
    await page.click('.saved-list article:nth-child(2) .restore');
    await page.click('.saved-dialog [aria-label="Redo"]');
    assert.equal(await page.$$eval('.saved-list .pending', els => els.length), 2);
    await page.click('.saved-list article:nth-child(2) [aria-label="Undo"]');
    await page.waitForSelector('.saved-list .pending');
    await page.click('.saved-dialog [aria-label="Undo"]');
    assert.match(await page.$eval('.saved-list article', e => e.textContent), /Asia[/]Tokyo/);
    assert(await page.evaluate(() => !!document.activeElement.closest('dialog[open]')));
    await snap('saved');
    await page.keyboard.press('Escape');
    await page.waitForSelector('.saved-dialog[open]', {hidden:true});
    await page.click('.saved-trigger');
    await page.click('.saved-dialog .restore');
    await page.click('.saved-list article:nth-child(2) .restore');
    await page.click('.saved-actions .btn-accent-sky');
    await page.waitForSelector('.result');
    assert.equal(await page.$('.saved-trigger'), null);
    await page.click('[aria-label="Travel time zones"] .btn-modal-close');
    await page.waitForSelector('.saved-trigger', {hidden:true});
    const gridTop = () => page.$eval('.memories-scroll-viewport', el => el.getBoundingClientRect().top);
    for (const width of [720, 1280]) {
      await page.setViewport({width, height: 900});
      await new Promise(resolve => setTimeout(resolve, 350));
      assert(await page.$eval('.search-input-wrap', wrap => {
        const box = wrap.getBoundingClientRect();
        const field = wrap.querySelector('input').getBoundingClientRect();
        const button = wrap.querySelector('.visual-toggle').getBoundingClientRect();
        return button.right < box.right && button.top > box.top && button.bottom < box.bottom &&
          field.right <= button.left && field.width > 120;
      }), 'AI Search fits inside the field at ' + width);
      await page.click('.search-input');
      assert(await page.$eval('.search-input', input =>
        document.activeElement === input && getComputedStyle(input).outlineStyle === 'none' &&
        getComputedStyle(input.closest('.search-input-wrap')).outlineStyle === 'none'
      ), 'Pointer focus has no yellow outline at ' + width);
      await page.keyboard.press('Tab');
      await page.waitForSelector('.visual-toggle:focus', {timeout: 2500});
      await page.keyboard.down('Shift');
      await page.keyboard.press('Tab');
      await page.keyboard.up('Shift');
      await page.waitForFunction(() => {
        const input = document.querySelector('.search-input');
        const style = getComputedStyle(input.closest('.search-input-wrap'));
        return document.activeElement === input && style.outlineStyle === 'solid' && parseFloat(style.outlineWidth) > 0;
      }, {timeout: 2500});
    }
    const beforeSetup = await gridTop();
    await page.hover('.visual-toggle');
    await page.waitForFunction(() => getComputedStyle(document.querySelector('.visual-toggle')).color === 'rgb(255, 230, 0)');
    await page.click('.visual-toggle');
    await page.waitForSelector('#photo-content-search .setup-row', {visible:true});
    assert.equal(await gridTop(), beforeSetup, 'Opening AI Search setup must not move the grid');
    assert.equal(await page.$('#photo-content-search .examples'), null);
    assert.equal(await page.$eval('.search-input-wrap', el => getComputedStyle(el).outlineStyle), 'none');
    await page.click('.visual-toggle');
    await page.waitForSelector('#photo-content-search', {hidden:true});
    assert.equal(await gridTop(), beforeSetup, 'Closing AI Search setup must not move the grid');
    await page.click('.visual-toggle');
    await page.click('#photo-content-search .btn-primary');
    await page.waitForSelector('.search-placeholder kbd');
    await page.hover('.visual-toggle');
    const activeSearch = () => page.waitForFunction(() => {
      const toggle = document.querySelector('.visual-toggle');
      return toggle.getAttribute('aria-pressed') === 'true' && getComputedStyle(toggle).backgroundColor === 'rgb(255, 230, 0)';
    });
    await activeSearch();
    await page.hover('.search-input');
    await activeSearch();
    await snap('active-search');
    assert.equal(await gridTop(), beforeSetup);
    await page.focus('.search-input');
    await page.keyboard.press('Tab');
    await page.waitForFunction(() => window.searchFilters?.camera === 'primary');
    assert.equal(await page.$eval('.search-input', el => el.value), 'Coffee on back camera');
    assert(await page.$eval('.search-input', input =>
      document.activeElement === input && getComputedStyle(input).outlineStyle === 'none' &&
      getComputedStyle(input.closest('.search-input-wrap')).outlineStyle === 'none'
    ), 'Accepting an AI suggestion keeps focus without a yellow outline');
    await page.keyboard.press('Tab');
    await page.keyboard.down('Shift');
    await page.keyboard.press('Tab');
    await page.keyboard.up('Shift');
    assert.equal(await page.$eval('.search-input-wrap', el => getComputedStyle(el).outlineStyle), 'solid');
    await page.click('.clear-search-btn');
    assert.equal(await page.$('.search-placeholder kbd'), null);
    await page.click('.visual-toggle');
    await page.waitForFunction(() => document.querySelector('.visual-toggle')?.getAttribute('aria-pressed') === 'false');
    await page.waitForSelector('.grid-card-wrap .stack .portrait img');
    assert.equal(await page.$('.grid-card-wrap .stack .reaction-mark'), null);
    await page.waitForSelector('.stack button');
    await page.evaluate(async () => {
      const { memoryHeaderSettings } = await import('/src/lib/memoriesStore.ts');
      memoryHeaderSettings.update(settings => ({ ...settings, showInteractions: false }));
    });
    await page.waitForSelector('.stack button', { hidden: true });
    await page.evaluate(async () => {
      const { memoryHeaderSettings } = await import('/src/lib/memoriesStore.ts');
      memoryHeaderSettings.update(settings => ({ ...settings, showInteractions: true }));
    });
    await page.waitForSelector('.stack button');
    const beforeFilters = await gridTop();
    await page.click('.advanced-toggle');
    assert.equal(await gridTop(), beforeFilters, 'Advanced filters must not move the grid');
    const chooseGroup = async (label) => {
      await page.evaluate((name) => {
        const group = [...document.querySelectorAll('.custom-select-group')].find(
          (el) => el.querySelector('.custom-select-label').textContent.trim() === name,
        );
        group.querySelector('.custom-select-trigger').click();
      }, label);
      await page.waitForFunction(name => {
        const menus = document.querySelectorAll('.custom-popover-menu');
        if (menus.length !== 1) return false;
        const menu = menus[0];
        const style = getComputedStyle(menu);
        const rect = menu.getBoundingClientRect();
        return menu.closest('.custom-select-group')?.querySelector('.custom-select-label')?.textContent.trim() === name &&
          style.visibility === 'visible' && Number(style.opacity) > 0 && rect.width > 0 && rect.height > 0;
      }, {}, label);
    };
    await page.setViewport({width:1920,height:900});
    await new Promise(r => setTimeout(r,250));
    await snap('polished-filters');
    await page.setViewport({width:720,height:540});
    await snap('compact-filters');
    await page.setViewport({width:1920,height:900});
    // Exercise aliases, numeric ordering, sticky headers and a long virtual gallery.
    page.setDefaultTimeout(6500);
    await page.evaluate(() => {
      const explorerData = window.testExplorerData;
      explorerData.update(data => {
        window.restoreFixture = () => explorerData.set(data);
        const memories = Array.from({length:1000}, (_,i) => ({
          ...data.memories[0], id:'gallery-' + i, caption:'Sample ' + i,
          country:i < 20 ? 'AF' : i % 2 ? 'HK' : 'Hong Kong',
          city:'City ' + (i % 40), suburb:i < 50 ? 'Area 2' : 'Area 11',
        }));
        return {...data, memories, totalCount:memories.length, uniqueCountries:['AF','HK','Hong Kong'],
          uniqueCities:memories.map(m=>m.city), uniqueSuburbs:['Area 11','Area 2']};
      });
    });
    await snap('long-fixture');
    await chooseGroup('Country');
    const labels = () => page.$$eval('.custom-popover-menu .popover-item-title', els => els.map(e=>e.textContent));
    const frequency = '.order [aria-label="Sort by frequency"]';
    assert.deepEqual(await labels(), ['Afghanistan','Hong Kong']);
    await snap('countries');
    await page.click(frequency);
    assert.deepEqual(await labels(), ['Hong Kong','Afghanistan']);
    await page.click('.custom-popover-menu .popover-item:has(.popover-item-title)');
    assert.equal(await page.$eval('.count-bold',e=>Number(e.textContent)),980);
    await page.click('[aria-label="Clear Country filter"]');
    await chooseGroup('Area or suburb');
    assert.deepEqual(await labels(), ['Area 2','Area 11']);
    await page.click(frequency);
    assert.deepEqual(await labels(), ['Area 11','Area 2']);
    await chooseGroup('City');
    await page.click(frequency);
    assert.equal(await page.$eval('.group-country-name',el=>el.textContent),'Hong Kong');
    await snap('city-before');
    await page.$eval('.custom-popover-menu',el=>el.scrollTop=420);
    await page.waitForFunction(() => Math.abs(document.querySelector('.popover-group-header').getBoundingClientRect().top -
      document.querySelector('.option-search').getBoundingClientRect().bottom) < 2);
    await snap('sticky-cities');
    await page.keyboard.press('Escape');
    await page.waitForSelector('.custom-popover-menu',{hidden:true});
    await page.click('.stack button');
    await page.waitForSelector('.previews');
    await page.$eval('.previews',el=>el.scrollLeft=el.scrollWidth);
    await page.waitForSelector('.previews [aria-label^="Memory 1000,"]');
    assert(await page.$eval('.previews',el=>el.querySelectorAll('button').length<45 && getComputedStyle(el).userSelect==='none'));
    await page.click('.previews [aria-label^="Memory 1000,"]');
    await page.waitForFunction(()=>document.querySelector('dialog .caption h2')?.textContent==='Sample 999');
    await page.keyboard.press('ArrowLeft');
    await page.waitForFunction(()=>document.querySelector('dialog .caption h2')?.textContent==='Sample 998');
    await page.keyboard.press('Escape');
    await page.waitForSelector('.previews',{hidden:true});
    await page.evaluate(()=>window.restoreFixture());
    page.setDefaultTimeout(60000);
    const cityBox = () => page.$eval('.place-date-row .custom-select-group:nth-child(2)', el => [el.getBoundingClientRect().left,el.offsetWidth]);
    await page.click('.advanced-toggle');
    const initialCity = await cityBox();
    await chooseGroup('Month');
    await page.evaluate(() => [...document.querySelectorAll('.custom-popover-menu button')].find(b=>b.textContent.includes('Dec 2023')).click());
    await chooseGroup('City');
    await page.waitForSelector('.custom-popover-menu .no-options',{timeout:3000});
    assert.deepEqual(await cityBox(), initialCity);
    await page.click('.search-input');
    await page.waitForFunction(() => document.querySelectorAll(".grid-card-wrap").length === 1);
    const previousViewport = page.viewport();
    for (const width of [720, 1280]) {
      await page.setViewport({width, height: 800});
      await page.hover('.grid-card-wrap .bubble');
      await page.waitForFunction(() => {
        const caption = document.querySelector('.card-caption-hover-bubble');
        return caption && getComputedStyle(caption).opacity === '1';
      }, {timeout: 4000});
      assert(await page.$eval('.grid-card-wrap', card => {
        const caption = card.querySelector('.card-caption-hover-bubble').getBoundingClientRect();
        const button = card.querySelector('.bubble');
        const rect = button.getBoundingClientRect();
        return caption.bottom < rect.top && button.contains(document.elementFromPoint(
          rect.left + rect.width / 2, rect.top + rect.height / 2));
      }));
      await snap('caption-comments-' + width);
    }
    await page.setViewport(previousViewport);
    await page.click('.grid-card-wrap');
    await page.waitForSelector('.thread-link');
    assert.equal(await page.$eval('.thread-link', el => el.innerText), 'View comment');
    assert(await page.$('.thread-link svg'));
    assert.equal(await page.$eval('.thread-link', el => getComputedStyle(el).backgroundColor), 'rgba(0, 0, 0, 0)');
    assert.equal(await page.$('.feed-post-card .bubble'), null);
    const feedCaptionSize = () => page.$eval('.post-header-caption-text', el => getComputedStyle(el).fontSize);
    assert.equal(await feedCaptionSize(), '14px');
    await page.click('[aria-label="Display options"]');
    const toggleDisplay = label => page.$eval('[aria-label="Memory display"]', (panel, label) =>
      [...panel.querySelectorAll('.label-text')].find(el => el.textContent.trim() === label).click(), label);
    await toggleDisplay('BeReal feed style');
    assert.equal(await feedCaptionSize(), '17px');
    const timeTitle = () => page.$eval('.feed-post-card .time-text', el => el.title);
    const weekdayTitle = await timeTitle();
    await toggleDisplay('Weekdays in date details');
    assert.notEqual(await timeTitle(), weekdayTitle);
    await toggleDisplay('Weekdays in date details');
    assert.equal(await timeTitle(), weekdayTitle);
    assert.equal(await page.$('.feed-post-card .bubble'), null);
    await toggleDisplay('Comment icon on photo');
    assert.equal(await page.$eval('.feed-post-card .bubble', el => el.innerText.trim()), '1');
    await toggleDisplay('BeReal feed style');
    await page.click('[aria-label="Display options"]');
    assert.equal(await feedCaptionSize(), '14px');
    await new Promise(r => setTimeout(r,350));
    assert(await page.$('.feed-top-bar .perspective-floating-pill'));
    await snap('comment-preview');
    await page.click('.feed-post-card .bubble');
    await page.waitForSelector('dialog[open] .comment', {timeout: 4000});
    assert.equal(await page.$eval('dialog[open] .caption', el => el.offsetHeight), 52);
    await page.click('dialog[open] [aria-label="Close"]');
    await page.waitForSelector('dialog[open] .comment', {hidden: true});
    await page.click('.feed-post-card .stack button');
    await page.waitForSelector('dialog .rail button');
    await page.click('dialog .rail button');
    await page.waitForSelector('dialog .large');
    assert.equal(await page.$('dialog .large .rail, dialog [aria-label="Next reaction"], dialog [aria-label="Previous reaction"]'), null);
    await page.hover('dialog .portrait-link');
    assert.equal(await page.$eval('dialog .portrait-link', el=>getComputedStyle(el).backgroundColor), 'rgba(0, 0, 0, 0)');
    await snap('single-reaction');
    await page.click('dialog [aria-label="Close"]');
    await page.click('[aria-label="Close feed"]');
    await page.waitForSelector('.feed-modal-backdrop',{hidden:true});
    await page.click('.advanced-toggle');
    await page.click('[aria-label="Clear Month filter"]');
    const expectedRetakes = [...new Set(retakeCounts)].sort((a,b) => a - b)
      .map(n => n === 1 ? '1 retake' : n + ' retakes');
    for (const width of [1024, 1920]) {
      await page.setViewport({ width, height: 900 });
      for (const label of ['Country', 'City', 'Year', 'Month', 'Retakes', 'Activity', 'Audience']) {
        await chooseGroup(label);
        const box = await page.$eval('.custom-popover-menu', (el) => el.getBoundingClientRect().toJSON());
        const edge = await page.$eval('.filter-bar-container', el => el.getBoundingClientRect().right);
        assert(box.right <= edge, label + ' overflows the filter bar');
        if (label === 'Retakes') {
          const items = await page.$$eval('.custom-popover-menu .popover-item-title', els => els.map(el => el.textContent.trim()));
          assert.deepEqual(items, expectedRetakes);
          await page.click('.custom-popover-menu .popover-item[aria-pressed]');
          assert.equal(await page.$eval('.custom-popover-menu [aria-pressed=true]', el => el.innerText.includes('0 retakes')), true);
          await page.click('.custom-popover-menu .popover-item');
          await page.waitForSelector('.custom-popover-menu', {hidden:true});
        }
        if (label === 'Activity') {
          const icons = await page.$$eval('.multi-option .popover-item-left', rows =>
            rows.map(row => [row.querySelector('.popover-item-title').textContent.trim(), row.querySelectorAll(':scope > svg').length]).sort());
          assert.deepEqual(icons, [['No activity', 1], ['With RealMojis', 1], ['With comments', 1], ['With music', 1]]);
          await snap('activity-filter-' + width);
        }
        if (label === 'Audience') {
          assert(Number(await page.$eval('.multi-option .item-count-badge', el => el.textContent)) > 0);
        }
        assert(
          box.width >= 310 && box.width <= 450 && box.right <= width && box.bottom <= 900,
          JSON.stringify(box),
        );
        if (label === 'Country' || label === 'City') {
          await page.type('.option-search input', 'zzzzzz');
          assert(await page.$('.no-options'));
        }
      }
    }
    await page.setViewport({ width: 1280, height: 900 });
    await chooseGroup('People');
    assert.equal(await page.$('.option-search input:focus'), null);
    await page.click(frequency);
    const ranked = await page.$$eval('.multi-option .item-count-badge', els => els.map(e=>Number(e.textContent)));
    assert.deepEqual(ranked,[...ranked].sort((a,b)=>b-a));
    await page.click('.order [aria-label="Sort alphanumerically"]');
    await page.type('.option-search input', '@PERSON1');
    assert(Number(await page.$eval('.multi-option .item-count-badge', el => el.textContent)) > 0);
    assert.equal(await page.$$eval('.custom-popover-menu .popover-item', (els) => els.length), 2);
    await page.click('.multi-option');
    await page.$eval('.option-search input', el => { el.value = ''; el.dispatchEvent(new Event('input')); });
    await page.click('.multi-option:nth-child(3)');
    assert(await page.$eval('.social-row .custom-select-trigger', el => el.innerText.includes('2 selected')));
    await page.click('[aria-label="Clear People filter"]');
    await chooseGroup('People');
    await page.type('.option-search input', '@PERSON1');
    await page.click('.multi-option');
    await chooseGroup('RealMojis');
    const unused = await page.evaluateHandle(() => [...document.querySelectorAll('.multi-option')].find(el=>el.querySelector('.item-count-badge').textContent==='0'));
    await page.keyboard.down('Shift');
    await unused.asElement().click();
    await page.keyboard.up('Shift');
    await page.waitForSelector('.grid-card-wrap', { hidden: true, timeout: 3000 });
    await page.click('.reset-chip');
    await page.click('.advanced-toggle');
    await page.type('.search-input', '@person1');
    await page.waitForSelector('.stack button', { timeout: 3000 });
    await page.click('.clear-search-btn');
    await page.click('.grid-card-wrap');
    await page.waitForSelector('.thread-link');
    await new Promise(r => setTimeout(r,350));
    assert.equal(await page.$eval('.thread-link', el=>el.innerText), 'View all 4 comments');
    assert.equal(await page.$eval('.thread', el=>el.querySelectorAll('p').length), 3);
    await snap('three-comments');
    const reverse = '[aria-label="Reversed View (Selfie Camera Large)"]';
    await page.click('.feed-top-bar ' + reverse);
    assert.equal(await page.$eval('.feed-top-bar ' + reverse, button => button.getAttribute('aria-pressed')), 'true');
    assert.equal(await page.$eval('.variant-floating-window ' + reverse, button => button.getAttribute('aria-pressed')), 'false');
    await page.click('.feed-top-bar [aria-label="Standard View (Main Camera Large)"]');
    await page.click('.thread .comment-text');
    await page.waitForFunction(() => document.querySelectorAll('dialog[open] .comment').length === 4);
    await page.keyboard.press('Escape');
    await page.waitForSelector('dialog[open]', {hidden:true});
    await page.click('.thread .author');
    await page.waitForSelector('.people .person');
    await page.click('.segment-btn');
    await page.waitForSelector('.grid-card-wrap');
    await page.waitForSelector('.feed-modal-backdrop',{hidden:true});
    await page.click('.stack button');
    await page.waitForSelector('dialog[open] .rail button');
    assert.match(await page.$eval('dialog .times', el => el.innerText), /1h 28m/);
    await snap('detail');
    for (const [width, height] of [[720, 560], [1280, 900]]) {
      await page.setViewport({width, height});
      await page.click('dialog .menu-trigger-btn');
      await page.waitForSelector('.menu-popover:popover-open', {visible:true, timeout:3000});
      await snap('actions-' + width);
      await page.click('.menu-popover summary');
      assert(await page.$eval('.menu-popover', node => {
        node.scrollTop = node.scrollHeight;
        const box = node.getBoundingClientRect();
        return box.left >= 0 && box.right <= innerWidth && box.bottom <= innerHeight &&
          box.top >= 0 && node.scrollWidth <= node.clientWidth && node.innerText.includes('Captured');
      }));
      await page.keyboard.press('Escape');
      await page.waitForSelector('.menu-popover', {hidden:true, timeout:3000});
      assert(await page.$('dialog[open] .layout'));
    }
    const inset = 'dialog[open] .layout .inset-hit';
    await page.waitForSelector(inset, {visible:true, timeout:5000});
    const background = () => page.$$eval('.grid-card-wrap .photo-preview', nodes =>
      nodes.map(node => [node.querySelector('.preview-image')?.src, node.querySelector('.inset-hit')?.style.cssText]));
    const before = await background();
    assert(before.length);
    const point = await page.$eval(inset, button => {
      const b = button.getBoundingClientRect(), p = button.parentElement.getBoundingClientRect();
      return [b.x+b.width/2,b.y+b.height/2,p.x+p.width*.8,p.y+p.height*.8];
    });
    await page.mouse.move(point[0],point[1]);
    await page.mouse.down();
    await page.mouse.move(point[2],point[3],{steps:12});
    await page.mouse.up();
    await page.waitForFunction(selector => {
      const button = document.querySelector(selector);
      if (!button) return false;
      const b = button.getBoundingClientRect(), p = button.parentElement.getBoundingClientRect();
      return b.x > p.x + p.width/2 && b.y > p.y + p.height/2;
    }, {timeout:3000}, inset);
    await new Promise(resolve => setTimeout(resolve, 220));
    const original = await page.$eval('dialog .preview-image', img => img.src);
    await page.click(inset);
    await page.waitForFunction(src => {
      const img = document.querySelector('dialog .preview-image');
      return img && img.src !== src;
    }, {timeout:5000}, original);
    await page.waitForSelector(inset, {visible:true, timeout:5000});
    assert.deepEqual(await background(), before);
    const download = 'dialog[open] [aria-label="Download memory"]';
    async function verifyExport() {
      await page.waitForSelector('.export-preview-frame .preview-image', {visible:true,timeout:5000});
      assert.equal(await page.$eval('[aria-label="Camera controls"] button', b => b.getAttribute('aria-pressed')), 'true');
      assert(await page.$('.mini-corner-quadrant.bottom-right.active'));
      assert.equal(await page.$('[aria-label="Recovery options"]'), null);
      assert.deepEqual(await background(), before);
    }
    await page.click('dialog[open] .rail button');
    await page.click('dialog .view-post');
    await page.click(download);
    await verifyExport();
    await page.evaluate(() => window.failSave = true);
    await page.click('.modal-card .btn-confirm');
    await page.waitForSelector('.export-error', {timeout:3000});
    await page.click('[title="Close export dialog"]');
    await page.waitForSelector(download, {visible:true,timeout:3000});
    await page.evaluate(() => window.failSave = false);
    await page.click('dialog[open] .menu-trigger-btn');
    await page.click('.menu-popover .menu-item:nth-child(2)');
    await verifyExport();
    assert.equal(await page.$('.export-error'), null);
    await page.keyboard.press('Escape');
    await page.waitForSelector(download, {visible:true,timeout:3000});
    assert.deepEqual(await background(), before);
    await page.mouse.click(5, 5);
    await page.waitForSelector('dialog[open] .rail', { hidden: true, timeout: 3000 });
    await page.click('.stack button');
    await page.waitForSelector('dialog[open] .rail button');
    await new Promise((r) => setTimeout(r, 350));
    await page.click(download);
    await verifyExport();
    const previewSource = await page.$eval('.export-preview-frame .preview-image', img => img.src);
    await page.click('.modal-card .btn-confirm');
    await page.waitForSelector(download, {visible:true,timeout:4000});
    assert.deepEqual(await page.evaluate(() => [window.savedMemory.primaryPath,window.savedMemory.photoEdits.pipCorner]),
      [previewSource,'bottom-right']);
    await page.evaluate(async () => {
      const {photoExportPreferences} = await import('/src/lib/memoriesStore.ts');
      photoExportPreferences.update(p => ({...p, isDefaultSet:true}));
      window.savedMemory = null;
    });
    await page.click(download);
    await page.waitForFunction(() => !!window.savedMemory, {timeout:3000});
    assert.deepEqual(await page.evaluate(() => [window.savedMemory.primaryPath, window.savedMemory.pipCorner,
      window.savedMemory.photoEdits.pipCorner]), [previewSource,'bottom-right','bottom-right']);
    assert.equal(await page.$('.export-preview-frame'), null);
    assert.deepEqual(await background(), before);
    await page.goBack();
    await page.waitForSelector('dialog[open] .rail', { hidden: true, timeout: 3000 });
    await page.goForward();
    await page.waitForSelector('dialog[open] .rail button', { timeout: 3000 });
    await page.click('dialog .mode');
    assert(await page.$eval('dialog section', (el) => el.clientWidth > 320));
    await page.click('dialog .mode');
    await page.setViewport({ width: 740, height: 860 });
    assert(await page.$eval('dialog .layout', (node) => getComputedStyle(node).display === 'block'));
    await page.setViewport({ width: 1280, height: 900 });
    await page.evaluate(() => window.postImage = document.querySelector('dialog[open] .layout .preview-image'));
    await page.click('dialog[open] .rail button');
    await page.waitForSelector('dialog .large');
    page.setDefaultTimeout(10000);
    await page.keyboard.press('ArrowRight');
    await page.waitForFunction(() => document.querySelector('dialog .large')?.innerText.includes('person1'));
    assert.equal(await page.$('dialog [aria-label="Download memory"]'), null);
    await page.click('dialog [aria-label="Download RealMoji"]');
    await page.waitForFunction(() => window.reactionExport?.username === 'person1');
    assert.match(await page.evaluate(() => window.reactionExport.output), /RealMoji_person1.jpg$/);
    await snap('reaction');
    await page.click('dialog .view-post');
    assert(await page.evaluate(() => window.postImage && document.querySelector('dialog[open] .layout .preview-image') === window.postImage));
    await page.click('dialog[open] .rail button');
    await page.keyboard.press('Escape');
    await page.waitForSelector('dialog[open] .comment');
    await page.click('.comment:nth-last-child(1) button');
    await page.waitForSelector('.people .person');
    assert.equal(await page.$eval('.person .portrait', el => el.textContent.trim()), 'AE');
    await snap('profile');
    await page.click('.people .avatarAction button');
    await page.waitForSelector('.person .avatarAction small');
    await page.waitForFunction(() => document.querySelector('.avatarAction')?.innerText.includes('Photo saved'));
    await page.waitForFunction(() => document.querySelector('.person .portrait img')?.naturalWidth === 1);
    await page.waitForSelector('.people .history');
    await page.click('.people .avatarAction button');
    await page.waitForFunction(() => document.querySelector('.avatarAction')?.innerText.includes('Photo is up to date'));
    assert.match(await page.$eval('.dock', e => e.innerText), /No change/);
    await page.click('.dock .summary');
    await page.click('[aria-label="Offline images"] footer button:first-child');
    await page.waitForSelector('[aria-label="Offline images"] .choice');
    await page.click('[aria-label="Offline images"] footer button:first-child');
    await page.waitForSelector('.image-row');
    await page.click('.image-row');
    await page.click('[aria-label="Offline images"] .btn-primary');
    await page.waitForSelector('[aria-label="Offline images"] .btn-danger');
    assert.equal(await page.evaluate(() => window.cleared), undefined);
    await page.click('[aria-label="Offline images"] .btn-secondary');
    await page.click('[aria-label="Offline images"] .btn-modal-close');
    await page.waitForSelector('.image-row', {hidden:true});
    await page.click('.people nav button:nth-child(2)');
    await page.waitForSelector('.collection button');
    await snap('collection');
    assert.equal(await page.$$eval('.collection article', els => els.length), 1);
    await page.click('.modes button:last-child');
    assert(await page.$$eval('.collection article', els => els.length > 1));
    assert.equal(await page.$('.collection .post-link'), null);
    await page.click('.collection button');
    await page.waitForSelector('.gallery .post-details');
    await page.keyboard.press('ArrowRight');
    await page.click('.gallery .view-post');
    await page.waitForSelector('.feed-post-card');
    assert.equal(await page.$('dialog[open] .large'),null);
    await page.click('[aria-label="Close feed"]');
    await page.waitForSelector('.feed-modal-backdrop',{hidden:true});
    await page.click('.reaction-preview');
    await page.waitForSelector('.gallery .post-details');
    await page.click('.gallery .post-details');
    await page.waitForSelector('dialog .view-post');
    await page.click('dialog .view-post');
    await page.waitForSelector('dialog .layout');
    await page.click('dialog [aria-label="Close"]');
    await page.click('.collection button');
    await page.waitForSelector('.gallery .post-details');
    await page.keyboard.press('ArrowRight');
    await page.click('.gallery .post-details');
    await page.waitForSelector('dialog .large');
    await page.click('dialog .portrait-link');
    await page.waitForSelector('dialog .large', {hidden:true});
    await page.click('.people .back');
    await page.waitForSelector('.directory');
    const directorySearch = '.people input[aria-label="Search people"]';
    assert.equal(await page.$(directorySearch + ':focus'), null);
    await page.click(directorySearch);
    assert(await page.$eval(directorySearch, el => document.activeElement === el && getComputedStyle(el).outlineStyle === 'none'));
    await page.keyboard.press('Tab');
    await page.keyboard.down('Shift');
    await page.keyboard.press('Tab');
    await page.keyboard.up('Shift');
    assert(await page.$eval(directorySearch, el => document.activeElement === el && getComputedStyle(el).outlineStyle === 'solid'));
    assert(!(await page.$eval('.directory', (e) => e.innerText)).includes('owner'));
    await page.click('.people [role="switch"]');
    await page.waitForFunction(() => document.querySelector('.directory')?.innerText.includes('owner'));
    assert.match(await page.$eval('.directory', e=>e.innerText), /friendOnly/);
    assert.equal(await page.$$eval('.directory button.row', els=>els.length), 7);
    await snap('directory');
    assert.match(await page.$eval('.directory .owner-row', el=>el.innerText), /you/i);
    await page.click('.directory .owner-row');
    await page.waitForFunction(()=>document.querySelector('.people nav')?.innerText.includes('RealMojis'));
    assert.deepEqual(await page.$$eval('.people nav button', els=>els.map(b=>b.innerText)), ['Insights','RealMojis','Comments','All dates']);
    await page.click('.people .back');
    await page.waitForSelector('.directory');
    await page.click('.directory button.row:not(.owner-row)');
    await page.waitForSelector('.people .back');
    await page.click('[aria-label="Go back" i]');
    await page.waitForSelector('.people .directory', {timeout:4000});
    await page.click('[aria-label="Go forward" i]');
    await page.waitForSelector('.people .back', {timeout:4000});
    await page.click('[aria-label="Go back" i]');
    await page.waitForSelector('.people .directory', {timeout:4000});
    await page.setViewport({width:720,height:720});
    assert(await page.$eval('.directory', el=>el.scrollWidth<=el.clientWidth));
    await page.click('.columns button:nth-child(5)');
    const counts = () => page.$$eval('[data-label="Comments"]', els => els.map(el => Number(el.textContent)));
    assert.deepEqual(await counts(), (await counts()).sort((a,b)=>b-a));
    await page.click('.columns button:nth-child(5)');
    assert.deepEqual(await counts(), (await counts()).sort((a,b)=>a-b));
    await snap('directory-narrow');
    await page.click('.people .date');
    await page.waitForSelector('.activity-months');
    await new Promise(r => setTimeout(r,250));
    await snap('dates');
    assert(!/Recap/i.test(await page.$eval('.range-picker.activity',e=>e.innerText)));
    await page.click('.range-picker.activity .custom-picker-trigger');
    await page.waitForSelector('.activity .calendar-matrix-popover');
    await page.click('.activity .cal-close-btn');
    await page.click('[aria-label="Filter by interaction date"] .btn-primary');
    await page.waitForSelector('.activity-months',{hidden:true});
    await page.setViewport({width:1280,height:900});
    await page.click('.people nav button:nth-child(2)');
    await snap('activity');
    const searchBounds = () => page.$eval('.activity-controls .search', e=>[e.getBoundingClientRect().x,e.offsetWidth]);
    const beforeSearch = await searchBounds();
    await page.click('[aria-label="Interaction type"]');
    await page.waitForSelector('.filter-select-option');
    await (await page.$$('.filter-select-option'))[2].click();
    await page.waitForSelector('.clear-activity:enabled');
    assert.deepEqual(await searchBounds(),beforeSearch);
    await page.click('.clear-activity');
    await page.waitForSelector('.coverage');
    const breakdownButtons = '.breakdown .sections button';
    const sections = await page.$$eval(breakdownButtons, buttons => buttons.map(b => b.textContent.trim()));
    assert.deepEqual(sections, ['Month', 'Year', 'Hour', 'Weekday', 'Reaction', 'Place',
      'Most active memories', 'Visibility', 'Post type', 'Timing', 'Music']);
    const option = ['.matrix button:enabled', 'button.annual', '.calendar button:enabled',
      '.cards button', '.strip .filter-post', '.ranking button'].map(sel => '.breakdown ' + sel).join(',');
    for (const [index, section] of sections.entries()) {
      await page.click(breakdownButtons + ':nth-child(' + (index + 1) + ')');
      await page.waitForSelector(option);
      if (section === 'Most active memories') {
        await page.setViewport({width:720,height:720});
        assert(await page.$eval('.strip', el => {
          el.scrollLeft = el.scrollWidth;
          const wheel = new WheelEvent('wheel', {deltaY:100, bubbles:true, cancelable:true});
          el.dispatchEvent(wheel);
          el.scrollLeft = 0;
          return wheel.defaultPrevented;
        }));
        await page.click('.strip .open-memory');
        await page.waitForSelector('.previews button[aria-current=true]');
        const caption = () => page.$eval('dialog[open] .caption h2', el => el.textContent);
        const firstCaption = await caption();
        await page.click('[aria-label="Next memory"]');
        assert.notEqual(await caption(), firstCaption);
        await page.waitForSelector('.previews button:nth-child(2)[aria-current=true]');
        await page.waitForFunction(() => document.querySelector('.previews [aria-current=true] img')?.naturalWidth > 0);
        await snap('gallery-compact');
        await page.keyboard.press('ArrowLeft');
        await page.waitForSelector('.previews button:first-child[aria-current=true]');
        await page.keyboard.press('Escape');
        await page.waitForSelector('.previews', {hidden:true});
        await page.setViewport({width:1280,height:900});
      }
      await page.click(option);
      await page.waitForSelector('.breakdown button[aria-pressed=true]:not(.sections button)');
      await page.waitForSelector('.selection');
      await page.click('.selection');
    }
    await page.click('.breakdown .sections button:first-child');
    await page.$eval('.breakdown .overview', (el) => el.scrollIntoView({block:'center'}));
    await snap('insights');
    await page.setViewport({ width: 720, height: 820 });
    await snap('narrow');
    await page.setViewport({ width: 1280, height: 900 });
    await page.click('.people nav button:first-child');
    await page.click('.people nav button:nth-child(2)');
    await page.waitForSelector('.timeline .day h4');
    const checkLabels = async layout => {
      assert(await page.$eval(layout, el => {
        const reaction = el.querySelector('.event-kind:not(.comment)');
        const comment = el.querySelector('.event-kind.comment');
        return reaction && comment && getComputedStyle(reaction).color !== getComputedStyle(comment).color &&
          [reaction, comment].every(label => getComputedStyle(label).borderWidth === '0px') &&
          !el.querySelector('.event .reaction-mark');
      }), layout + ' uses distinct inline activity labels');
    };
    await checkLabels('.timeline');
    assert.deepEqual(await page.$$eval('.interval button', buttons => buttons.map(b => b.textContent.trim())),
      ['Day', 'Week', 'Month', 'Year']);
    for (const [index, unit] of [[2, 'Week'], [3, 'Month'], [4, 'Year'], [1, 'Day']]) {
      await page.click(`.interval button:nth-child(${index})`);
      assert.equal(await page.$eval('.interval button[aria-pressed=true]', b => b.textContent.trim()), unit);
      const expanded = await page.$$eval('.timeline .summary-toggle', cards =>
        cards.map(card => card.getAttribute('aria-expanded')));
      assert(expanded.length > 0 && expanded.every(value => value === String(unit !== 'Year')), unit);
    }
    await page.click('.bulk button:first-child');
    assert.equal(await page.$('.timeline .event'), null);
    assert(await page.$('.timeline .summary-toggle[aria-expanded=false]'));
    await page.click('.bulk button:last-child');
    assert(await page.$('.timeline .event'));
    assert.equal(await page.$('.timeline .summary-toggle[aria-expanded=false]'), null);
    for (const width of [720, 1440]) {
      await page.setViewport({width, height: 850});
      await page.$eval('.timeline', el => el.scrollIntoView());
      assert(await page.$eval('.timeline', el =>
        el.clientWidth === document.querySelector('.activity-heading').clientWidth && el.scrollWidth <= el.clientWidth));
      await snap('timeline-' + width);
    }
    await page.click('.activity-heading .modes button:last-child');
    await page.waitForSelector('.events.log .event');
    await checkLabels('.events.log');
    await page.waitForSelector('.timeline', {hidden:true});
    await snap('activity-log');
    assert.equal(await page.evaluate(() => localStorage.getItem('studio-person-activity')), 'log');
    await page.click('.event');
    await page.waitForSelector('.thread');
    assert(await page.$eval('.feed-post-card:has(.thread-link)', card => {
      const rect = selector => card.querySelector(selector)?.getBoundingClientRect();
      return rect('.thread-link').top >= rect('.dual-frame-wrapper').bottom &&
        (!rect('.post-header-caption-wrap') || rect('.post-header-caption-wrap').bottom <= rect('.dual-frame-wrapper').top);
    }));
    await page.waitForSelector('.feed-post-card:not(:has(.thread))');
    assert(await page.$eval('.thread', el => el.offsetHeight < 100));
    await page.waitForSelector('.feed-post-card [title="Artist - Song"]');
    await page.click('[aria-label="Close feed"]');
    await page.waitForSelector('.feed-post-card', { hidden: true });
    await page.evaluate(() => {
      window.openedArchive = '';
    });
    await page.click('.archive-info-badge');
    await page.waitForSelector('.archive-dropdown-menu');
    await new Promise(r=>setTimeout(r,250));
    assert.match(await page.$eval('.merge-counts', el => el.textContent), /Matched.*GDPR only.*1Morphe only/s);
    await snap('archive');
    await page.evaluate(() =>
      [...document.querySelectorAll('.archive-dropdown-item')]
        .find((b) => b.textContent.includes('Open BeReal ZIP'))
        .click(),
    );
    await page.waitForFunction(() => window.openedArchive === 'index');
    await page.waitForSelector('.people');
    await page.waitForSelector('.archive-menu-backdrop',{hidden:true});
    await page.evaluate(async () => {
      const {explorerData} = await import('/src/lib/memoriesStore.ts');
      explorerData.update(data => ({...data, memories: Array.from({length:48}, (_,index) => {
        const m=data.memories[0];
        const postedAt=new Date(Date.UTC(2020,index,1)).toISOString();
        return {...m,id:'month-'+index, social:{...m.social,comments:[],realmojis:[{...m.social.realmojis[0], postedAt}]}};
      })}));
    });
    await page.setViewport({width:1646,height:1026});
    await page.click('.people .date');
    await page.waitForSelector('.activity-months button:nth-child(48)', {timeout:4000});
    await new Promise(resolve => setTimeout(resolve,250));
    assert(await page.$eval('.activity-months', el => el.scrollHeight <= el.clientHeight));
    await snap('dates-wide');
    await page.click('[aria-label="Filter by interaction date"] .btn-primary');
    await page.waitForSelector('.activity-months', {hidden:true});
    await page.click('.people nav button:nth-child(2)');
    await page.setViewport({width:720,height:780});
    // Four complete years should be navigable in both calendar views.
    for (const [section, selector, count, total] of [
      [1, '.matrix button:enabled', 48, '1'], [2, 'button.annual', 4, '12'],
    ]) {
      await page.click(breakdownButtons + ':nth-child(' + section + ')');
      const cells = await page.$$('.breakdown ' + selector);
      assert.equal(cells.length, count);
      assert(await page.$eval('.breakdown .overview', el => el.scrollWidth <= el.clientWidth));
      const last = cells.at(-1);
      assert.equal(await last.evaluate(el => (el.querySelector('b') ?? el).textContent.trim()), total);
      await last.click();
      await page.waitForSelector('.selection');
      await page.click('.selection');
    }
    await page.setViewport({width:1280,height:900});
    await page.$eval('[title="Settings"]',el=>el.click());
    await page.waitForSelector('.settings-nav');
    await page.evaluate(() => [...document.querySelectorAll('.settings-nav button')].find(e=>e.textContent.trim()==='Experimental').click());
    await page.waitForSelector(toggle,{visible:true});
    await page.click(toggle);
    await page.waitForFunction(() => window.openedArchive === 'original.zip');
    await page.waitForSelector(toggle+':enabled');
    await page.click(toggle);
    await page.waitForFunction(() => window.openedArchive === 'index');
    await page.waitForSelector(toggle+':enabled');
    await page.click('[title="Memories Explorer"]');
    await page.waitForFunction(()=>document.querySelector('.archive-name-text')?.textContent.includes('GDPR + Morphe'));
    await page.waitForSelector('.archive-info-badge',{visible:true});
    await page.$eval('.archive-info-badge', e=>e.click());
    await page.waitForSelector('.source-row.current .remove-source');
    await page.click('.source-row.current .remove-source');
    await page.waitForSelector('.remove-copy');
    assert.equal(await page.evaluate(() => window.removedArchive), undefined);
    await page.click('.remove-copy .btn-secondary');
    await page.waitForSelector('.remove-copy', {hidden:true});
    assert.equal(await page.evaluate(() => window.removedArchive), undefined);
    await page.click('.archive-info-badge');
    await page.click('.source-row.current .remove-source');
    await page.click('.remove-copy .btn-danger');
    await page.waitForFunction(() => window.removedArchive === 'index');
    await page.waitForSelector('.connect-archive-card');
    await page.waitForSelector('.removed button');
    await snap('removed');
    await page.click('.removed button');
    await page.waitForSelector('.removed', {hidden:true});
    await page.click('[title="Activity & History"]');
    await page.waitForSelector('.activity-card');
    assert.equal((await imports()).length, 1);
    assert(await page.$$eval('.activity-card', cards => cards.some(card =>
      card.innerText.includes('Morphe backup') && card.innerText.includes('5 RealMojis') && card.innerText.includes('phone'))));
    await snap('import-activity');
    await page.setViewport({width: 680, height: 800});
    await snap('history-compact');
    await page.click('.clear-history');
    await page.waitForSelector('.clear-history-dialog[open]');
    await page.keyboard.press('Escape');
    await page.waitForSelector('.clear-history-dialog', {hidden: true});
    assert(await page.$('.activity-card'));
    await page.click('.clear-history');
    await page.click('.clear-history-dialog .btn-danger');
    await page.waitForSelector('.history-list', {hidden: true});
    assert(await page.$('.active-job-card'));
    assert.equal(await page.$('.clear-history'), null);
    assert.deepEqual(errors, []);
    console.log(
      'PASS background import, image review, details navigation, People, feed, linked ZIP reopen and confirmed removal',
    );
  } finally {
    await closeBrowser();
  }
} finally {
  await server.close();
}
