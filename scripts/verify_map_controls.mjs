import assert from 'node:assert/strict';
import fs from 'node:fs';
import { launchTestBrowser } from './launch-test-browser.mjs';

const executablePath = process.env.SCREENSHOT_BROWSER_PATH || [
  'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
  'C:/Program Files/Google/Chrome/Application/chrome.exe',
  '/usr/bin/chromium', '/usr/bin/google-chrome',
].find(path => fs.existsSync(path));
const { browser, closeBrowser } = await launchTestBrowser({ executablePath, headless: true, args: ['--enable-webgl','--use-angle=swiftshader','--enable-unsafe-swiftshader'] });
try {
  const page = await browser.newPage();
  await page.setViewport({ width: 1280, height: 900 });
  const errors = [];
  page.on('pageerror', error => errors.push(error.message));
  page.setDefaultTimeout(45000);
  const base = process.env.MAP_VERIFY_BASE_URL || 'http://127.0.0.1:1420';
  const rightClick = async selector => {
    await page.waitForSelector(selector, { visible: true });
    await page.locator(selector).click({ button: 'right' });
    await page.waitForSelector('.custom-context-menu');
    await page.keyboard.press('Escape');
    await page.waitForSelector('.custom-context-menu', { hidden: true });
  };
  const visit = async (selector, text) => {
    await page.waitForFunction((selector, text) =>
      Array.from(document.querySelectorAll(selector)).some(el => el.textContent.includes(text)), {}, selector, text);
    await page.evaluate((selector, text) =>
      Array.from(document.querySelectorAll(selector)).find(el => el.textContent.includes(text)).click(), selector, text);
  };
  const settings = '[title="Map detail settings"]';
  const reset = '[aria-label="Reset rotation and tilt"]';
  const camera = '[aria-label="Rotation and tilt"]';
  const layers = '[aria-label="Photo layers"]';
  const assertSelectMode = async enabled => {
    assert.equal(await page.$eval('.select-mode', el => el.getAttribute('aria-pressed')), String(enabled));
  };
  const assertFocusRing = async (selector, expected) => {
    const ring = await page.$eval(selector + ':focus', el => {
      const style = getComputedStyle(el);
      return style.outlineStyle !== 'none' && style.outlineColor === 'rgb(255, 230, 0)';
    });
    assert.equal(ring, expected, selector + ' keyboard focus ring');
  };
  const ctrlClick = async selector => {
    await page.keyboard.down('Control');
    try { await page.locator(selector).click(); }
    finally { await page.keyboard.up('Control'); }
  };
  const ctrlPlace = async (name, state) => {
    const selector = await page.$$eval('.place-row', (rows, name) => {
      const row = rows.find(el => el.querySelector('.place-name').firstChild.textContent.trim() === name);
      return row && '.place-row:nth-child(' + (Array.from(row.parentElement.children).indexOf(row) + 1) + ')';
    }, name);
    assert(selector, 'Missing place ' + name);
    const total = await page.$eval(selector + ' strong', el => Number(el.textContent));
    await ctrlClick(selector);
    assert.equal(await page.$eval(selector, el => el.getAttribute('aria-pressed')), state);
    return total;
  };
  const selectedCount = () => page.$eval('.selection-dock .badge-count', el => Number(el.textContent));
  const resetOne = name => page.click(`[aria-label="Reset ${name}"]`);
  const angles = () => page.$$eval('[aria-label="Rotation"], [aria-label="Tilt"]', inputs => inputs.map(input => input.valueAsNumber));
  const strength = label => page.$eval(`[aria-label="${label}"]`, input => input.valueAsNumber);
  const anchors = () => page.$$eval('.maplibregl-ctrl-bottom-left, .density-legend, .offline-label', nodes =>
    nodes.map(node => [node.classList[0], node.getBoundingClientRect().bottom, getComputedStyle(node).display]));
  const keepPhotos = () => page.evaluateHandle(() => Array.from(document.querySelectorAll(
    '.memory-map-pin img, .memory-map-cluster, .map-results .map-memory-thumbnail img'
  )));
  const assertPhotosStayed = async photos => {
    assert.deepEqual(await photos.evaluate(nodes => nodes.filter(node => !node.isConnected).map(node => node.className)), [], 'Selection replaced photo or cluster nodes');
    await photos.dispose();
  };
  await page.goto(base + '/?demo=1&view=memories', { waitUntil: 'domcontentloaded' });
  await visit('.segment-btn', 'Map');
  await page.waitForSelector('.result-row');
  for (const width of [1440, 960]) {
    await page.setViewport({ width, height: width === 960 ? 720 : 940 });
    await page.click('[title="Fit all filtered memories"]');
    await rightClick('.result-row');
    await assertSelectMode(false);
    await ctrlClick('.result-row');
    await assertSelectMode(true);
    assert.equal((await page.$$('.result-row[aria-pressed=true]')).length, 1);
    assert.equal(await page.$('.group-gallery'), null);
    await page.keyboard.down('Shift');
    await assertFocusRing('.result-row', false);
    await page.click('.photo-choice:nth-child(2) .photo-check');
    await page.keyboard.up('Shift');
    await page.keyboard.down('Shift');
    await assertFocusRing('.photo-check', false);
    await page.keyboard.press('Tab');
    await assertFocusRing('.result-row', true);
    await page.keyboard.up('Shift');
    await page.keyboard.press('Tab');
    await assertFocusRing('.photo-check', true);
    await page.click('.btn-deselect');
    await assertSelectMode(false);
    await visit('.panel-tabs button', 'Places');
    await rightClick('.place-row');
    await page.click('.place-row', { button: 'right' });
    await page.waitForSelector('[aria-label="Place actions"]:focus');
    const counts = await page.$$eval('.place-row strong', els => els.map(el => Number(el.textContent)));
    assert(counts.length >= 2 && counts[0] > 1);
    assert.equal(await page.$('.selection-dock .badge-count'), null);
    await page.keyboard.press('ArrowDown');
    await page.keyboard.press('Enter');
    assert.equal(await selectedCount(), counts[0]);
    await page.keyboard.down('Shift');
    await page.hover('.place-row + .place-row');
    assert.equal((await page.$$('.place-row.is-range-preview')).length, 2);
    const total = counts[0] + counts[1];
    assert.match(await page.$eval('.range-label', el => el.textContent), new RegExp('Select ' + total));
    await page.click('.place-row + .place-row');
    await assertFocusRing('.place-row', false);
    assert.equal(await selectedCount(), total);
    await page.hover('.place-row');
    assert.equal((await page.$$('.place-row.is-range-deselect-preview')).length, 2);
    await page.click('.place-row');
    await page.keyboard.up('Shift');
    await assertSelectMode(false);
    const countryCount = await ctrlPlace('United Kingdom', 'true');
    assert.equal(await selectedCount(), countryCount);
    await assertSelectMode(true);
    await visit('.place-row', 'United Kingdom');
    const cityCount = await ctrlPlace('London', 'false');
    assert.equal(await selectedCount(), countryCount - cityCount);
    await ctrlPlace('London', 'true');
    assert.equal(await selectedCount(), countryCount);
    await page.click('.btn-deselect');
    await visit('.place-row', 'London');
    await page.waitForSelector('.gallery-card');
    assert.equal((await page.$$('.place-row')).length, 0);
    await rightClick('.gallery-card');
    // Let the city fit animation finish before tracking marker identity.
    await new Promise(resolve => setTimeout(resolve, 450));
    await page.waitForSelector('.memory-map-cluster');
    await ctrlClick('.group-count');
    assert.equal(await selectedCount(), cityCount);
    await ctrlClick('.group-count');
    await assertSelectMode(false);
    const cityPhotos = await keepPhotos();
    const beforeSelection = await anchors();
    assert.equal(await page.$('.photo-check'), null);
    await ctrlClick('.gallery-card');
    await assertSelectMode(true);
    assert.equal((await page.$$('.photo-choice.checked')).length, 1);
    await page.keyboard.down('Control');
    await page.click('.photo-choice:nth-child(3) .gallery-card');
    assert.equal((await page.$$('.photo-choice.checked')).length, 2);
    await page.keyboard.down('Shift');
    await assertFocusRing('.gallery-card', false);
    await page.hover('.photo-choice:nth-child(5) .gallery-card');
    assert.equal((await page.$$('.photo-choice.is-range-preview')).length, 3);
    await page.click('.photo-choice:nth-child(5) .gallery-card');
    await page.keyboard.up('Control');
    assert.equal((await page.$$('.photo-choice.checked')).length, 4);
    await page.hover('.photo-choice:nth-child(3) .gallery-card');
    assert.equal((await page.$$('.photo-choice.is-range-deselect-preview')).length, 3);
    await page.click('.photo-choice:nth-child(3) .gallery-card');
    await page.keyboard.up('Shift');
    assert.equal((await page.$$('.photo-choice.checked')).length, 1);
    await page.click('.select-mode');
    assert.equal(await page.$('button.photo-check'), null);
    assert.equal((await page.$$('.selected-mark')).length, 1);
    await page.click('.btn-deselect');
    await page.click('.gallery-card', { button: 'right' });
    await visit('.custom-context-menu .menu-item', 'Select photo');
    await assertSelectMode(true);
    await page.click('.select-mode');
    await page.waitForSelector('.group-gallery .checked');
    await page.waitForSelector('.memory-map-cluster.is-checked, .memory-map-pin.is-checked');
    await assertPhotosStayed(cityPhotos);
    assert.deepEqual(await anchors(), beforeSelection);
    await page.click('.draw-zone');
    await page.keyboard.press('Escape');
    await page.waitForSelector('.zone.drawing', { hidden: true });
    assert.equal(await page.$eval('.badge-count', el => el.textContent), '1');
    const draw = async (radius) => {
      await page.click('.draw-zone');
      await page.waitForSelector('.zone.drawing');
      const box = await (await page.waitForSelector('.memory-map-cluster.is-checked')).boundingBox();
      for (let step = 0; step <= 30; step++) {
        const angle = step * Math.PI / 15;
        const r = radius + 9 * Math.sin(angle * 3);
        await page.mouse.move(box.x + box.width / 2 + r * Math.cos(angle), box.y + box.height / 2 + r * Math.sin(angle));
        if (!step) await page.mouse.down();
      }
      await page.mouse.up();
      await page.waitForSelector('.zone-info button');
    };
    await page.waitForSelector('.memory-map-cluster.is-partial[title^="1 of "]');
    await draw(100);
    await assertSelectMode(true);
    const gallerySize = (await page.$$('.gallery-card')).length;
    assert.equal((await page.$$('.group-gallery .checked')).length, gallerySize);
    await draw(75);
    await page.click('.checked-list');
    assert.equal((await page.$$('.gallery-card')).length, gallerySize);
    if (process.env.MAP_SCREENSHOT_DIR) await page.screenshot({ path: process.env.MAP_SCREENSHOT_DIR + '/zone-' + width + '.png' });
    await page.click('.zone-info button');
    assert.equal(await page.$eval('.badge-count', el => el.textContent), '1');
    await page.click('.btn-deselect');
    await page.waitForSelector('.photo-choice.checked', { hidden: true });
    await assertSelectMode(false);
    assert.deepEqual(await anchors(), beforeSelection);
    await visit('.panel-tabs button', 'Places');
    await visit('.place-breadcrumbs button', 'Countries');
    await visit('.panel-tabs button', 'In this area');
    await page.click(settings);
    assert.equal(await page.$('.map-tile-settings input[type=range]'), null);
    await page.click('.palettes button:nth-child(2)');
    await page.click(camera);
    for (const axis of ['Rotation', 'Tilt']) {
      await page.focus('[aria-label="' + axis + '"]');
      await page.keyboard.press('ArrowRight');
      assert.deepEqual(await angles(), axis === 'Rotation' ? [1, 0] : [1, 1]);
    }
    for (const selector of ['.compass-tools span', '.compass span']) {
      assert.match(await page.$eval(selector, el => el.style.transform), /rotateX\(1deg\)/);
    }
    await resetOne('rotation');
    assert.deepEqual(await angles(), [0, 1]);
    const dial = await (await page.$('.compass')).boundingBox();
    await page.mouse.move(dial.x + dial.width / 2, dial.y + 6);
    await page.mouse.down();
    await page.mouse.move(dial.x + 6, dial.y + dial.height / 2, { steps: 5 });
    await page.mouse.up();
    assert.deepEqual(await angles(), [90, 1]);
    await resetOne('tilt');
    assert.deepEqual(await angles(), [90, 0]);
    if (process.env.MAP_SCREENSHOT_DIR) await page.screenshot({ path: process.env.MAP_SCREENSHOT_DIR + '/camera-' + width + '.png' });
    await page.click(reset);
    await page.waitForSelector('.camera-tools .changed', { hidden: true });
    await page.click(layers);
    await page.click('.map-tile-settings [role=switch]');
    await page.waitForSelector('.density-legend', { hidden: true });
    assert(await page.$eval('[aria-label="Density strength"]', el => el.disabled));
    await page.click('.map-tile-settings [role=switch]');
    await page.focus('[aria-label="Density strength"]');
    await page.keyboard.press('Home');
    assert.equal(await strength('Density strength'), 25);
    await page.focus('[aria-label="Photo clustering"]');
    await page.keyboard.press('End');
    assert.equal(await strength('Photo clustering'), 200);
    await new Promise(resolve => setTimeout(resolve, 400));
    if (process.env.MAP_SCREENSHOT_DIR) await page.screenshot({ path: process.env.MAP_SCREENSHOT_DIR + '/strength-' + width + '.png' });
    await resetOne('density strength');
    assert.equal(await strength('Density strength'), 100);
    assert.equal(await strength('Photo clustering'), 200);
    await resetOne('photo clustering');
    assert.equal(await strength('Photo clustering'), 100);
    await page.keyboard.press('Escape');
    await page.waitForSelector('.map-tile-settings', { hidden: true });
  }
  const box = await (await page.$('.maplibregl-canvas')).boundingBox();
  await page.mouse.move(box.x + 290, box.y + 260);
  await page.mouse.down({ button: 'right' });
  await page.mouse.move(box.x + 370, box.y + 200, { steps: 10 });
  await page.waitForSelector('.camera-tools .changed');
  await page.mouse.up({ button: 'right' });
  await page.click(reset);
  await page.waitForSelector('.camera-tools .changed', { hidden: true });
  assert.equal(await page.$('.map-tile-settings'), null);
  await page.click(camera);
  assert.deepEqual(await angles(), [0, 0]);
  await page.keyboard.press('Escape');

  await page.click('[title="Fit all filtered memories"]');
  await page.locator('.result-row').click();
  await page.waitForSelector('.memory-map-pin.is-focused');
  // Focus flies to street level over 700 ms, which legitimately replaces clusters.
  await new Promise(resolve => setTimeout(resolve, 950));
  const pinPhotos = await keepPhotos();
  await ctrlClick('.memory-map-pin.is-focused');
  await assertSelectMode(true);
  await page.click('.btn-deselect');
  await assertSelectMode(false);
  await page.click('.select-mode');
  await page.click('.group-gallery .photo-check');
  await page.waitForSelector('.memory-map-pin.is-focused.is-checked');
  assert.equal(await page.$eval('.memory-map-pin.is-focused', el => getComputedStyle(el).borderColor), 'rgb(255, 230, 0)');
  await page.click('.btn-deselect');
  await page.waitForSelector('.memory-map-pin.is-checked', { hidden: true });
  await assertPhotosStayed(pinPhotos);

  // Named and unnamed neighbourhoods should both remain accessible.
  await page.evaluate(async () => {
    const { explorerData } = await import(performance.getEntriesByType('resource').find(entry => entry.name.includes('/src/lib/memoriesStore.ts')).name);
    explorerData.update(data => {
      const first = data.memories.find(memory => memory.city === 'London' && memory.location);
      return { ...data, memories: data.memories.map(memory => memory === first ? { ...memory, suburb: 'Shoreditch' } : memory) };
    });
  });
  await visit('.panel-tabs button', 'Places');
  await visit('.place-row', 'United Kingdom');
  await visit('.place-row', 'London');
  await ctrlPlace('Shoreditch', 'true');
  assert.equal(await selectedCount(), 1);
  await ctrlPlace('No suburb name', 'true');
  const londonCount = await selectedCount();
  await ctrlPlace('Shoreditch', 'false');
  assert.equal(await selectedCount(), londonCount - 1);
  await visit('.place-breadcrumbs button', 'United Kingdom');
  assert(await page.$('.place-row[aria-pressed=mixed]'));
  await ctrlPlace('London', 'true');
  assert.equal(await selectedCount(), londonCount);
  await ctrlPlace('London', 'false');
  await assertSelectMode(false);
  await visit('.place-row', 'London');
  await visit('.place-row', 'Shoreditch');
  await page.waitForSelector('.gallery-card');
  assert.equal((await page.$$('.gallery-card')).length, 1);
  // At the offline fit zoom these points are between the low and high grouping radii.
  await page.evaluate(async () => {
    const { explorerData } = await import(performance.getEntriesByType('resource').find(entry => entry.name.includes('/src/lib/memoriesStore.ts')).name);
    explorerData.update(data => {
      const first = data.memories.find(memory => memory.suburb === 'Shoreditch');
      const second = { ...first, id: 'another-location', location: { ...first.location, longitude: first.location.longitude + 2.5 } };
      return { ...data, memories: [first, second, { ...first, id: 'same-location' }], totalCount: 3 };
    });
  });
  await visit('.panel-tabs button', 'In this area');
  await page.click('[title="Fit all filtered memories"]');
  await page.click(layers);
  await page.focus('[aria-label="Photo clustering"]');
  await page.keyboard.press('End');
  await page.waitForSelector('.memory-map-cluster[data-total="3"]');
  await page.keyboard.press('Escape');
  const checkGroupMenu = async (selector, count) => {
    for (const action of ['Select', 'Deselect']) {
      await page.locator(selector).click({ button: 'right' });
      await visit('.custom-context-menu .menu-item', `${action} all ${count} photos`);
      if (action === 'Select') assert.equal(await selectedCount(), count);
      else await assertSelectMode(false);
    }
  };
  await checkGroupMenu('.memory-map-cluster[data-total="3"]', 3);
  await ctrlClick('.memory-map-cluster[data-total="3"]');
  await page.waitForSelector('.memory-map-cluster.is-checked');
  assert.equal(await selectedCount(), 3);
  await ctrlClick('.panel-tabs button:first-child');
  await assertSelectMode(false);
  await page.click(layers);
  await page.focus('[aria-label="Photo clustering"]');
  await page.keyboard.press('Home');
  await page.waitForSelector('.memory-map-cluster', { hidden: true });
  await page.waitForSelector('.memory-map-pin');
  await page.keyboard.press('Escape');
  await checkGroupMenu('.memory-map-pin.is-group', 2);
  await rightClick('.memory-map-pin:not(.is-group)');
  await page.click(layers);
  await resetOne('photo clustering');
  await page.click(settings);

  // Use a local attributed style to exercise the MapTiler UI without a real key or tile requests.
  await page.evaluate(() => {
    const original = window.fetch;
    window.fetch = (url, options) => String(url).startsWith('https://api.maptiler.com/maps/')
      ? Promise.resolve(Response.json({
          version: 8, sources: { land: { type: 'geojson', data: '/world-countries.geojson', attribution: 'MapTiler test attribution' } },
          layers: [{ id: 'countries', type: 'fill', source: 'land' }],
        }))
      : original(url, options);
  });
  await page.type('#maptiler-key', 'local-test');
  await visit('.settings-buttons button', 'Use detailed map');
  await page.waitForFunction(() => document.querySelector('.maplibregl-ctrl-attrib')?.textContent.includes('MapTiler test attribution'));
  const detailedAnchors = await anchors();
  await page.click('.select-mode');
  await page.click('.photo-check');
  await page.waitForSelector('.selection-dock');
  assert.deepEqual(await anchors(), detailedAnchors);
  await page.click('.btn-deselect');
  await page.waitForSelector('.selection-dock', { hidden: true });
  assert.deepEqual(await anchors(), detailedAnchors);
  await page.evaluate(async () => {
    const { explorerData } = await import(performance.getEntriesByType('resource').find(entry => entry.name.includes('/src/lib/memoriesStore.ts')).name);
    explorerData.update(data => ({ ...data, memories: [], totalCount: 0 }));
  });
  await page.waitForSelector('.map-empty');
  assert.deepEqual(errors, []);
  console.log('PASS map controls, photo menus, city galleries, pin selection and freehand zones');
} finally {
  await closeBrowser();
}

