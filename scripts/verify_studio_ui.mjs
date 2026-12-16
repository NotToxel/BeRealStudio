import assert from 'node:assert/strict';
import { existsSync, mkdirSync } from 'node:fs';
import { launchTestBrowser } from './launch-test-browser.mjs';

const base = process.env.STUDIO_UI_URL || 'http://127.0.0.1:1420';
const directory = process.env.STUDIO_UI_SHOTS;
if (directory) mkdirSync(directory, { recursive: true });
const executablePath = process.env.BROWSER_PATH || [
  'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
  'C:/Program Files/Google/Chrome/Application/chrome.exe',
  '/usr/bin/chromium', '/usr/bin/google-chrome',
].find(existsSync);
const { browser, closeBrowser } = await launchTestBrowser({ executablePath, headless: true });
try {
  for (const [width, height] of [[720, 540], [920, 700], [1366, 850]]) {
    const context = await browser.createBrowserContext();
    const page = await context.newPage();
    const errors = [];
    page.on('pageerror', e => errors.push(e.message));
    await page.setViewport({ width, height });
    const wait = () => new Promise(resolve => setTimeout(resolve, 350));
    async function snap(name) {
      await wait();
      if (directory) await page.screenshot({ path: directory + '/' + name + width + '.jpg', quality: 90 });
    }
    async function fits(selector) {
      const box = await page.$eval(selector, el => el.getBoundingClientRect().toJSON());
      assert(box.width > 0 && box.height > 0 && box.left >= 0 && box.right <= width + 1 &&
        box.top >= 0 && box.bottom <= height + 1, selector + ' ' + JSON.stringify(box));
    }
    await page.goto(base + '/?demo=1&view=settings');
    const interactions = '[role="switch"][aria-label="Interactions"]';
    await page.waitForSelector(interactions);
    await wait();
    const top = () => page.$eval('.memory-indicators', el => el.offsetTop);
    const initial = await top();
    for (const name of ['Show location', 'Show date and time']) {
      await page.$eval('[aria-label="' + name + '"]', el => el.click());
      assert.equal(await top(), initial, 'Switching a header field must preserve the layout');
    }
    assert.equal(await page.$$eval('.format-choice-list[inert]', els => els.length), 2);
    await page.click(interactions);
    await page.reload();
    await page.waitForSelector(interactions + '[aria-checked="false"]');
    await page.click(interactions);
    await page.evaluate(() => {
      window.__TAURI_INTERNALS__ = {
        invoke: async cmd => cmd === 'list_system_fonts' ? Array.from({ length: 85 }, (_, i) => ({
          family: 'Studio sample ' + i + ' ' + 'LongFamilyName'.repeat(6), path: 'fixture-' + i,
        })) : null,
      };
    });
    await page.click('[title="Recap"]');
    await page.waitForSelector('.custom-font-trigger');
    await wait();
    await page.evaluate(() => {
      delete window.__TAURI_INTERNALS__;
      document.querySelector('.custom-font-trigger').scrollIntoView({ block: 'center' });
    });
    await wait();
    const triggerY = () => page.$eval('.custom-font-trigger', el => el.getBoundingClientRect().top);
    const start = await triggerY();
    await page.click('.custom-font-trigger');
    await page.waitForSelector('.custom-font-menu', { visible: true });
    await snap('Font');
    await fits('.custom-font-menu');
    assert(Math.abs(await triggerY() - start) < 2);
    await page.type('.menu-search-input', 'zzzzzz');
    await page.waitForSelector('.menu-scroll-area [role="status"]');
    await snap('NoFonts');
    await page.click('.clear-search-btn');
    await page.waitForSelector('.menu-scroll-area .btn');
    await page.click('.menu-scroll-area .btn');
    assert.equal(await page.$$eval('.font-group:last-child .font-option-item', els => els.length), 80);
    assert(await page.$eval('.menu-scroll-area', el => el.scrollHeight > el.clientHeight && el.scrollWidth <= el.clientWidth + 1));
    await page.keyboard.press('Escape');
    await page.waitForSelector('.custom-font-menu', { hidden: true });
    assert(Math.abs(await triggerY() - start) < 2);
    assert(await page.$eval('.custom-font-trigger', el => document.activeElement === el), 'Escape returns focus to the font trigger');
    await page.click('[title="Memories Explorer"]');
    await page.waitForSelector('.grid-card-wrap');
    await wait();
    await page.click('.archive-info-badge');
    await snap('Archive');
    await fits('.archive-dropdown-menu');
    assert(await page.$eval('.archive-dropdown-menu', menu => {
      menu.scrollTop = menu.scrollHeight;
      return menu.lastElementChild.getBoundingClientRect().bottom <= menu.getBoundingClientRect().bottom + 1;
    }), 'Last archive action must be reachable');
    await page.keyboard.press('Escape');
    await page.waitForSelector('.archive-dropdown-menu', { hidden: true });
    const gridY = () => page.$eval('.memories-scroll-viewport', el => el.getBoundingClientRect().top);
    const y = await gridY();
    await page.click('.advanced-toggle');
    await snap('Filters');
    await fits('.advanced-filter-drawer');
    assert.equal(await gridY(), y);
    await page.$$eval('.custom-select-trigger', els => els.at(-1).click());
    await wait();
    await fits('.custom-popover-menu');
    await page.keyboard.press('Escape');
    await page.waitForSelector('.custom-popover-menu', { hidden: true });
    await page.keyboard.press('Escape');
    await page.waitForSelector('.advanced-filter-drawer', { hidden: true });
    await page.type('.search-input', 'unmatched-zzzzzz');
    await page.waitForSelector('.empty-title');
    await snap('Empty');
    await page.click('.clear-search-btn');
    await page.waitForSelector('.grid-card-wrap');
    // Verify preview and commit agree when the range includes the anchor.
    await page.$eval('.card-select-checkbox', el => el.click());
    await page.keyboard.down('Shift');
    await page.evaluate(() => {
      const card = document.querySelectorAll('.grid-card-wrap')[2];
      card.dispatchEvent(new MouseEvent('mouseenter', { shiftKey: true }));
    });
    await page.waitForSelector('.grid-range-preview-pill');
    assert.equal(await page.$$eval('.grid-card-wrap.is-range-preview', cards => cards.length), 3);
    await page.evaluate(() => document.querySelectorAll('.card-select-checkbox')[2]
      .dispatchEvent(new MouseEvent('click', { bubbles: true, shiftKey: true })));
    await page.keyboard.up('Shift');
    assert.equal(await page.$$eval('.card-select-checkbox.is-checked', boxes => boxes.length), 3);
    await page.keyboard.press('Escape');
    await page.evaluate(async () => {
      const url = performance.getEntriesByType('resource').findLast(e => new URL(e.name).pathname.endsWith('/src/lib/stores.ts')).name;
      const { activeError } = await import(url);
      activeError.set({
        title: 'Could not open the archive',
        message: 'File not found. ' + 'An unusually long folder name/'.repeat(18) + 'BeReal.zip',
        details: 'Could not open the selected file.\n'.repeat(80),
      });
    });
    await page.waitForSelector('.details-toggle');
    await page.click('.details-toggle');
    await snap('Error');
    await fits('.modal-footer');
    assert(await page.$eval('.modal-header', el => el.scrollHeight <= el.clientHeight + 1));
    await fits('.details-box');
    assert(await page.$eval('.modal-body', el => el.scrollWidth <= el.clientWidth + 1));
    await page.click('[aria-label="Close dialog"]');
    await page.waitForSelector('.overlay', { hidden: true });
    assert.deepEqual(errors, []);
    console.log('PASS', width, height, 'settings persistence, font search and paging, filters, empty results, long diagnostics');
    await context.close();
  }
} finally {
  await closeBrowser();
}

