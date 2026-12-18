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
  server: { host: '127.0.0.1', port: 15479, hmr: false, watch: null },
  cacheDir: 'node_modules/.vite-updates-test',
  logLevel: 'error',
});
await server.listen();
try {
  const { browser, closeBrowser } = await launchTestBrowser({ executablePath, headless: true });
  try {
    const page = await browser.newPage();
    const errors = [];
    page.on('pageerror', e => errors.push(e.message));
    page.setDefaultTimeout(30000);
    await page.goto(server.resolvedUrls.local[0]);
    await page.waitForSelector('button.aux-nav-item:has(.aux-label):last-child');
    const check = version => page.evaluate(async version => {
      window.__TAURI_INTERNALS__ = {transformCallback: () => 1, invoke: async (cmd,args) => {
        if (cmd === 'check_for_updates') {
          window.checks = (window.checks || 0) + 1;
          return {version, notes: 'New features and fixes. '.repeat(200), installable: version !== '8.0.0'};
        }
        if (cmd === 'download_update') {
          window.downloads = (window.downloads || 0) + 1;
          args.progress.onmessage([1024, 2048]);
        }
        if (cmd === 'install_update') {
          window.installs = (window.installs || 0) + 1;
          throw new Error('Simulated installer failure');
        }
        if (cmd === 'plugin:opener|open_url') window.link = args.url;
      }};
      (await import('/src/lib/updates.ts')).initializeUpdates();
    }, version);
    const dialog = '[role="dialog"][aria-label="Update available"]';
    for (const [width, version] of [[1400,'8.0.0'], [800,'9.0.0']]) {
      await page.setViewport({width,height:800});
      await page.evaluate(() => localStorage.removeItem('bereal_studio_update_history'));
      await check(version);
      await page.waitForSelector(dialog);
      assert.ok(await page.$eval(dialog, el => el.scrollWidth <= el.clientWidth));
      if (width === 1400) await page.keyboard.press('Escape');
      else {
        await page.click(dialog+' .modal-body button');
        await page.click(dialog+' .actions .btn-primary');
        await page.waitForFunction(() => document.body.innerText.includes('Install and restart'));
        await page.evaluate(async () => (await import('/src/lib/tauri.ts')).nativeOperations.set(1));
        await page.waitForFunction(() => document.body.innerText.includes('Install when finished'));
        await page.click(dialog+' .actions .btn-primary');
        await page.waitForFunction(() => document.body.innerText.includes('Cancel restart'));
        await page.click(dialog+' .actions button');
        await page.evaluate(async () => (await import('/src/lib/tauri.ts')).nativeOperations.set(0));
        assert.equal(await page.evaluate(() => window.installs), undefined);
        await page.click(dialog+' .actions .btn-primary');
        await page.waitForFunction(() => document.body.innerText.includes('Couldn’t install'));
        await page.keyboard.press('Escape');
      }
      await page.waitForSelector(dialog,{hidden:true});
      await check(version);
      assert.equal(await page.$(dialog),null);
    }
    assert.equal(await page.evaluate(()=>window.link),'https://github.com/NotToxel/BeRealStudio/releases/latest');
    assert.equal(await page.evaluate(()=>window.checks),2);
    await page.evaluate(() => {
      localStorage.setItem('bereal_studio_auto_download','true');
      const history = JSON.parse(localStorage.bereal_studio_update_history);
      history.checked -= 86400001;
      localStorage.bereal_studio_update_history = JSON.stringify(history);
    });
    await check('10.0.0');
    await page.waitForFunction(() => window.downloads === 2);
    await page.waitForSelector(dialog);
    await page.click(dialog+' .actions button:first-child');
    await page.waitForSelector(dialog,{hidden:true});
    await check('11.0.0');
    assert.equal(await page.evaluate(()=>window.checks),3);
    await page.click('button.aux-nav-item:has(.aux-label):last-child');
    await page.waitForSelector('.update-controls .check');
    await page.click('.update-controls .check');
    await page.waitForSelector('.update-controls .btn-primary');
    await page.evaluate(() => document.fonts.ready);
    async function verifyLayout(width, selectors) {
      await page.setViewport({width,height:720});
      await page.evaluate(async () => {
        await Promise.allSettled(document.getAnimations().filter(a => a.effect.getTiming().iterations !== Infinity).map(a => a.finished));
      });
      const layout = () => page.evaluate(elements =>
        elements.map(selector => document.querySelector(selector).getBoundingClientRect().toJSON()),
        ['.version-row .badge', '.update-controls .check', ...selectors]);
      const initial = await layout();
      for (const version of ['', '', 'error', '11.0.0']) {
        await page.evaluate(() => {
          window.__TAURI_INTERNALS__.invoke = cmd => cmd === 'check_for_updates'
            ? new Promise((resolve, reject) => {
                window.finishCheck = v => v === 'error' ? reject(new Error('Offline')) : resolve({ version: v, notes: '', installable: true });
              }) : Promise.resolve();
        });
        await page.$eval('.update-controls .check', button => { button.click(); button.click(); });
        await page.waitForSelector('.check[aria-busy="true"]');
        assert.deepEqual(await layout(), initial, 'Checking at ' + width);
        await page.evaluate(v => window.finishCheck(v), version);
        await page.waitForSelector('.check:not(:disabled)');
        assert.deepEqual(await layout(), initial, 'Result at ' + width);
        assert.ok(await page.$eval('.update-controls', el => el.scrollWidth <= el.clientWidth));
      }
    }
    for (const width of [720, 981, 1180, 1400]) {
      await verifyLayout(width, ['.author-highlight-card', '.author-subline', '.author-actions']);
    }
    await page.evaluate(() => {
      delete window.__TAURI_INTERNALS__;
      [...document.querySelectorAll('.aux-label')].find(el => el.textContent.trim() === 'Settings').closest('button').click();
    });
    await page.waitForSelector('.setting-item-box .update-controls');
    await page.evaluate(() => { window.__TAURI_INTERNALS__ = {}; });
    for (const width of [720, 1400]) {
      await verifyLayout(width, ['.setting-item-box:has(.update-controls)', '.dependency-status']);
    }
    assert.deepEqual(errors, []);
    console.log('Update checks passed');
  } finally { await closeBrowser(); }
} finally { await server.close(); }
