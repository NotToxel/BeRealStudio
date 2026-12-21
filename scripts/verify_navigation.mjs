import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { launchTestBrowser } from './launch-test-browser.mjs';

const executablePath = process.env.BROWSER_PATH || [
  'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
  'C:/Program Files/Google/Chrome/Application/chrome.exe',
  '/usr/bin/chromium', '/usr/bin/google-chrome',
].find(path => fs.existsSync(path));
const screenshotDirectory = process.env.NAVIGATION_SCREENSHOT_DIR || path.join(os.tmpdir(), 'bereal-navigation');
fs.mkdirSync(screenshotDirectory, { recursive: true });
const { browser, closeBrowser } = await launchTestBrowser({ executablePath, headless: true });
try {
  const page = await browser.newPage();
  await page.setViewport({ width: 1280, height: 900 });
  const errors = [];
  page.on('pageerror', error => errors.push(error.message));
  const pause = () => new Promise(resolve => setTimeout(resolve, 350));
  const exists = selector => page.$(selector).then(Boolean);
  const clickText = async (selector, text) => {
    const found = await page.evaluate(({ selector, text }) => {
      const button = [...document.querySelectorAll(selector)].find(button => button.textContent.trim() === text);
      button?.click(); return Boolean(button);
    }, { selector, text });
    assert(found, `Missing ${text}`); await pause();
  };
  const back = async () => { await page.keyboard.down('Alt'); await page.keyboard.press('ArrowLeft'); await page.keyboard.up('Alt'); await pause(); };
  const forward = async () => { await page.keyboard.down('Alt'); await page.keyboard.press('ArrowRight'); await page.keyboard.up('Alt'); await pause(); };
  const navigate = async view => {
    const selector = `[title="${view}"]`;
    await page.click(selector); await pause();
  };
  const base = process.env.NAVIGATION_BASE_URL || 'http://127.0.0.1:1420';
  await page.goto(`${base}/?demo=1`, { waitUntil: 'domcontentloaded' });
  await page.waitForSelector('.app-header');
  await page.waitForFunction(() => document.querySelector('.brand-btn')?.innerText.includes('BeReal'));
  await pause();
  for (const [title, target] of [['Photos', 'toolkit-config'], ['Recap', 'recapper-config'], ['Activity & History', 'activity'], ['Settings', 'settings'], ['About & Privacy', 'about']]) {
    await navigate(title);
    assert(new URL(page.url()).searchParams.get('view') === target);
    await back(); assert.equal(new URL(page.url()).searchParams.get('view'), 'home');
    await forward(); assert.equal(new URL(page.url()).searchParams.get('view'), target);
    await navigate('Home');
  }
  console.log('PASS main views, keyboard history, and forward branching');

  await navigate('Memories Explorer');
  await page.waitForSelector('.grid-card-wrap', {timeout: 60000}).catch(async error => {
    console.error(await page.evaluate(() => document.body.innerText.slice(0, 700)), errors);
    throw error;
  });
  assert(!await exists('.calendar-view-container'), 'Calendar should wait for the first visit');
  const flashing = await page.evaluate(async () => {
    const seen = new Set();
    const listen = event => {
      if (event.propertyName === 'visibility' &&
          event.target.matches('.filter-chip, .count-pill, .month-select-btn, .card-late-pill, .month-check-box, .dot-inner-core')) {
        seen.add(event.target.className);
      }
    };
    document.addEventListener('transitionrun', listen);
    try {
      for (const title of ['Home', 'Memories Explorer', 'Home', 'Memories Explorer']) {
        document.querySelector(`[title="${title}"]`).click();
        await new Promise(resolve => setTimeout(resolve, 80));
      }
      return [...seen];
    } finally {
      document.removeEventListener('transitionrun', listen);
    }
  });
  assert.deepEqual(flashing, [], 'Returning to Memories must not animate inherited visibility');
  const retainedCard = await page.$('.grid-card-wrap');
  await clickText('.segment-btn', 'Calendar');
  await page.waitForSelector('.month-title-text');
  const month = await page.$eval('.month-title-text', element => element.textContent);
  await page.click('[aria-label="Previous month"]'); await pause();
  const previousMonth = await page.$eval('.month-title-text', element => element.textContent);
  assert.notEqual(previousMonth, month);
  await back(); assert.equal(await page.$eval('.month-title-text', element => element.textContent), month);
  await forward(); assert.equal(await page.$eval('.month-title-text', element => element.textContent), previousMonth);
  await page.click('.month-picker-trigger-btn'); await pause();
  assert(await exists('.month-picker-popover')); await back(); assert(!await exists('.month-picker-popover'));
  await forward(); assert(!await exists('.month-picker-popover'));
  assert.equal(await page.$eval('.month-title-text', el => el.textContent), previousMonth);
  await page.click('.month-picker-trigger-btn'); await pause();
  await page.keyboard.press('Escape'); await pause(); assert(!await exists('.month-picker-popover'));
  console.log('PASS calendar months and nested picker');

  await clickText('.segment-btn', 'Memories');
  assert(await retainedCard.evaluate(card => card.isConnected && !!card.querySelector('.card-caption-strip')),
    'Returning from Calendar should preserve the visible card and its metadata');
  await retainedCard.dispose();
  await page.click('.grid-card-wrap'); await pause();
  assert(await exists('.feed-modal-backdrop'));
  await page.evaluate(async () => {
    const url = performance.getEntriesByType('resource').find(entry => entry.name.includes('/src/lib/memoriesStore.ts')).name;
    const stores = await import(url);
    let memory; const unsubscribe = stores.activeFeedMemory.subscribe(value => memory = value); unsubscribe();
    stores.openExportModal(memory);
  });
  await pause(); assert(await exists('.modal-backdrop .modal-card'));
  await page.keyboard.press('Escape'); await pause();
  assert(!await exists('.modal-backdrop .modal-card')); assert(await exists('.feed-modal-backdrop'));
  await forward(); assert(await exists('.modal-backdrop .modal-card'));
  await back(); assert(!await exists('.modal-backdrop .modal-card'));
  await back(); assert(!await exists('.feed-modal-backdrop'));
  await forward(); assert(await exists('.feed-modal-backdrop'));
  await page.keyboard.press('Escape'); await pause(); assert(!await exists('.feed-modal-backdrop'));
  await page.click('.archive-info-badge'); await pause(); assert(await exists('.archive-dropdown-menu'));
  await back(); assert(!await exists('.archive-dropdown-menu'));
  assert(await exists('.month-title-text'));
  await forward(); assert(!await exists('.archive-dropdown-menu'));
  await page.keyboard.press('Escape'); await pause();
  console.log('PASS feed and archive menu');

  await page.click('.card-select-checkbox'); await pause();
  await clickText('.dock-btn', 'Export…'); await pause();
  assert(await exists('.modal-backdrop .modal-card'));
  await back(); assert(!await exists('.modal-backdrop .modal-card'));
  await forward(); assert(await exists('.modal-backdrop .modal-card'));
  await page.keyboard.press('Escape'); await pause();
  await page.click('.review-trigger');
  await page.click('[title="Review photo orientation and landscape layouts"]');
  await page.waitForSelector('dialog[open]');
  await back(); assert(!await exists('dialog[open]'));
  await forward(); assert(await exists('dialog[open]'));
  await page.keyboard.press('Escape'); await pause(); assert(!await exists('dialog[open]'));
  console.log('PASS nested export, batch export, and native orientation dialog');

  await clickText('.segment-btn', 'Map');
  await page.waitForSelector('.panel-tabs button', { visible: true });
  await clickText('.panel-tabs button', 'Places');
  assert(await page.$eval('.panel-tabs button.active', element => element.textContent === 'Places'));
  await back(); assert(await page.$eval('.panel-tabs button.active', element => element.textContent === 'In this area'));
  await forward(); assert(await page.$eval('.panel-tabs button.active', element => element.textContent === 'Places'));
  await page.click('.place-row'); await pause();
  assert((await page.$eval('.place-hint', element => element.textContent)).startsWith('Cities'));
  await back(); assert((await page.$eval('.place-hint', element => element.textContent)).startsWith('Countries'));
  await forward(); assert((await page.$eval('.place-hint', element => element.textContent)).startsWith('Cities'));
  await back();
  await page.click('[title="Map detail settings"]'); await pause();
  assert(await exists('[aria-label="Close map settings"]'));
  await page.keyboard.press('Escape'); await pause(); assert(!await exists('[aria-label="Close map settings"]'));

  console.log('PASS map panels and settings');

  await navigate('Recap');
  // Settle the scroll before opening the menu so history captures the visible trigger.
  await page.waitForSelector('.custom-font-trigger');
  await page.$eval('.custom-font-trigger', element => element.scrollIntoView({block: 'center'}));
  await pause();
  await page.click('.custom-font-trigger'); await pause();
  assert(await exists('.custom-font-menu'));
  await back(); assert(!await exists('.custom-font-menu'));
  assert.equal(new URL(page.url()).searchParams.get('view'), 'memories');
  await forward(); assert(!await exists('.custom-font-menu'));
  await page.keyboard.press('Escape'); await pause();
  console.log('PASS configuration picker');

  await navigate('Settings');
  await page.evaluate(() => { document.querySelector('[data-navigation-scroll="main"]').scrollTop = 650; });
  await pause();
  const scroll = await page.$eval('[data-navigation-scroll="main"]', element => element.scrollTop);
  await navigate('Home'); await back();
  assert(Math.abs(await page.$eval('[data-navigation-scroll="main"]', element => element.scrollTop) - scroll) < 3);
  assert.deepEqual(errors, []);
  await page.screenshot({ path: path.join(screenshotDirectory, 'navigation-desktop.png') });
  await page.setViewport({ width: 900, height: 700 }); await pause();
  assert(await page.$eval('.header-inner', element => element.scrollWidth <= element.clientWidth));
  await page.screenshot({ path: path.join(screenshotDirectory, 'navigation-compact.png') });
  console.log('PASS scroll restoration, compact header, and no browser errors');

  // Exercise eviction against the real framework/browser history, not only mocks.
  await page.evaluate(async () => {
    const url = performance.getEntriesByType('resource').find(entry => entry.name.includes('/src/lib/stores.ts')).name;
    const { currentView } = await import(url);
    for (let i = 0; i < 80; i++) {
      currentView.set(i % 2 ? 'about' : 'home');
      await new Promise(resolve => setTimeout(resolve, 0));
    }
  });
  await pause();
  const readIndex = () => page.evaluate(() => Object.values(history.state).find(value => value?.berealNavigation).berealNavigation.index);
  const latest = await readIndex();
  await page.evaluate(() => history.go(-49)); await pause();
  assert.equal(await readIndex(), latest - 49);
  assert(await page.$eval('[aria-label="Go back"]', element => element.disabled));
  await page.evaluate(() => history.go(49)); await pause();
  assert.equal(await readIndex(), latest);
  assert(await page.$eval('[aria-label="Go forward"]', element => element.disabled));
  assert.deepEqual(errors, []);
  console.log('PASS bounded long-session history and native traversal after eviction');
} finally {
  await closeBrowser();
}
