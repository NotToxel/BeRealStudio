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
  const snapshot = async name => {
    if (process.env.MAP_SCREENSHOT_DIR) await page.screenshot({ path: process.env.MAP_SCREENSHOT_DIR + '/' + name + '.png' });
  };
  const rect = selector => page.$eval(selector, el => {
    const { x, y, width, height } = el.getBoundingClientRect();
    return [x, y, width, height].map(Math.round);
  });
  await page.setCacheEnabled(false);
  let holdModule = false;
  page.on('request', request => {
    if (holdModule && request.url().includes('/memories/MemoriesMap.svelte')) holdModule = false;
    else if (request.interceptResolutionState().action !== 'disabled') void request.continue();
  });

  for (const [width, height] of [[960, 720], [1440, 940]]) {
    await page.setViewport({ width, height });
    await page.emulateMediaFeatures([{ name: 'prefers-reduced-motion', value: 'reduce' }]);
    await page.goto(base + '/?demo=1&view=memories', { waitUntil: 'domcontentloaded' });
    await page.waitForSelector('.grid-card-wrap');
    const card = await rect('.grid-card-wrap');
    await page.evaluate(async () => {
      const stores = await import(performance.getEntriesByType('resource').find(entry => entry.name.includes('/src/lib/memoriesStore.ts')).name);
      stores.isLoadingMemories.set(true);
    });
    await page.waitForSelector('.loading-view button', { visible: true });
    await page.waitForFunction(() => getComputedStyle(document.querySelector('.loading-view')).opacity === '1');
    const placeholder = await rect('.preview-strip figure');
    assert(placeholder.every((value, axis) => Math.abs(value - card[axis]) <= 2),
      `Photo grid moved at ${width}px: ${placeholder} vs ${card}`);
    // Size the placeholders to the visible area, including a partially visible final row.
    for (const [w, h] of [[2560, 1600], [760, 640], [width, height]]) {
      await page.setViewport({ width: w, height: h });
      await page.waitForFunction(() => {
        const strip = document.querySelector('.preview-strip');
        const bounds = strip.getBoundingClientRect();
        const last = strip.lastElementChild?.getBoundingClientRect();
        const gap = parseFloat(getComputedStyle(strip).gap);
        return last && Math.abs(last.right - bounds.right) < 1 &&
          last.top < bounds.bottom + 1 && last.bottom + gap >= bounds.bottom - 1 &&
          strip.querySelectorAll('.bereal-preview-inset').length === strip.childElementCount;
      });
    }
    // Let ResizeObserver and the responsive grid settle after the last viewport change.
    await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve()))));
    const previews = await rect('.preview-strip');
    await snapshot('archive-empty-' + width);
    await page.evaluate(async () => {
      const stores = await import(performance.getEntriesByType('resource').find(entry => entry.name.includes('/src/lib/memoriesStore.ts')).name);
      stores.importPreviews.set([{ photo: '/demo/back0.webp', date: '25 August 2024' }]);
    });
    await page.waitForSelector('.preview-strip img');
    await page.$eval('.preview-strip img', img => img.decode());
    assert.deepEqual(await rect('.preview-strip'), previews);
    await snapshot('archive-' + width);
    await page.click('.loading-view button');
    await page.waitForSelector('.grid-card-wrap');
    await page.setRequestInterception(true);
    holdModule = true;
    const moduleRequest = page.waitForRequest(request => request.url().includes('/memories/MemoriesMap.svelte'));
    await page.evaluate(() => Array.from(document.querySelectorAll('.segment-btn')).find(el => el.textContent.trim() === 'Map').click());
    const pending = await moduleRequest;
    await page.waitForSelector('.map-status .results');
    const parts = [['.results', '.map-results'], ['.tools', '.camera-tools'], ['.actions', '.map-actions']];
    const skeleton = await Promise.all(parts.map(([part]) => rect('.map-status ' + part)));
    await snapshot('map-loading-' + width);
    if (width === 1440) {
      // Exercise the real renderer recovery flow without breaking the next attempt.
      await page.evaluate(() => {
        const getContext = HTMLCanvasElement.prototype.getContext;
        HTMLCanvasElement.prototype.getContext = function(type, ...args) {
          return type.includes('webgl') ? null : getContext.call(this, type, ...args);
        };
        window.restoreCanvas = () => { HTMLCanvasElement.prototype.getContext = getContext; };
      });
    }
    await pending.continue();
    await page.setRequestInterception(false);
    if (width === 1440) {
      await page.waitForSelector('.map-status [role=alert]');
      assert.equal(await page.$('.map-status .placeholder'), null);
      await snapshot('map-error-' + width);
      await page.evaluate(() => window.restoreCanvas());
      await page.click('.map-status .btn-primary');
    }
    await page.waitForSelector('.map-results');
    const live = await Promise.all(parts.map(([, part]) => rect(part)));
    for (const [index, [part]] of parts.entries()) {
      assert(skeleton[index].every((value, axis) => Math.abs(value - live[index][axis]) <= 2),
        `${part} moved at ${width}px: ${skeleton[index]} vs ${live[index]}`);
    }
    await snapshot('map-loaded-' + width);
  }
  assert.deepEqual(errors, []);
  console.log('PASS Memories previews and map loading');
} finally {
  await closeBrowser();
}
