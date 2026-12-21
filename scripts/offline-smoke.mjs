// Run after bun run build. Only localhost traffic reaches a network socket.
import puppeteer from 'puppeteer-core';
import { preview } from 'vite';
import assert from 'node:assert/strict';
import { setTimeout as delay } from 'node:timers/promises';

const server = await preview({ configFile: false, build: { outDir: 'build' }, preview: { host: '127.0.0.1', port: 4179 } });
const origin = server.resolvedUrls.local[0];
let browser;
try {
  browser = await puppeteer.launch({
    executablePath: process.env.CHROME_PATH || 'C:/Program Files/Google/Chrome/Application/chrome.exe',
    headless: true, args: ['--enable-unsafe-swiftshader'],
  });
  for (const [width, offline] of [[960, true], [1480, false]]) {
    const page = await browser.newPage();
    const errors = [];
    page.on('pageerror', e => errors.push(e.message));
    await page.setViewport({ width, height: 850 });
    await page.evaluateOnNewDocument(() => {
      localStorage.setItem('bereal_map_detail_enabled', 'true');
      localStorage.setItem('bereal_maptiler_key', 'test');
    });
    await page.setRequestInterception(true);
    let styles = 0, tiles = 0;
    page.on('request', async req => {
      const url = req.url();
      if (!/^https?:/.test(url) || url.startsWith(origin)) return req.continue();
      const style = url.includes('style.json');
      if (style) styles++;
      if (offline) return req.abort('internetdisconnected');
      if (url.includes('tiles.invalid')) tiles++;
      await delay(3000);
      if (page.isClosed() || req.isInterceptResolutionHandled()) return;
      await req.respond(style ? {
        contentType: 'application/json', headers: { 'Access-Control-Allow-Origin': '*' },
        body: JSON.stringify({ version: 8, sources: { streets: { type: 'raster', tiles: ['https://tiles.invalid/{z}/{x}/{y}.png'] } },
          layers: [{ id: 'streets', type: 'raster', source: 'streets' }] }),
      } : { status: 500 }).catch(() => {});
    });
    try {
      await page.goto(origin + '?demo=1&view=memories', { waitUntil: 'domcontentloaded' });
      const wait = selector => page.waitForSelector(selector, { visible: true, timeout: 20000 });
      const tab = label => page.evaluate(label => [...document.querySelectorAll('.segmented-view-picker button')]
        .find(button => button.innerText.includes(label)).click(), label);
      const card = '[aria-label^="BeReal from"]';
      await wait(card);
      await page.click(card);
      await wait('.feed-modal-backdrop');
      await page.keyboard.press('Escape');
      await page.waitForSelector('.feed-modal-backdrop', { hidden: true });
      await page.click('.review-trigger');
      await page.click('[title="Review photo orientation and landscape layouts"]');
      await wait('.review-backdrop .rotation-extras');
      await page.click('.rotation-extras button');
      await wait('.decision-status.unsaved');
      await page.click('.rotation-extras button');
      await page.click('[aria-label="Close orientation review"]');
      await page.waitForSelector('.review-backdrop', { hidden: true });
      await tab('Calendar');
      await wait('.day-cell.has-memory');
      await tab('Map');
      await wait('.memory-map-pin, .memory-map-cluster');
      await page.click('[title="Fit all filtered memories"]');
      await page.waitForFunction(() => document.querySelector('[title="Map detail settings"]')?.innerText.includes('Retry'));
      await wait('.memory-map-pin, .memory-map-cluster');
      assert.equal(styles, 1);
      if (!offline) assert.ok(tiles > 0);
      assert.deepEqual(errors, []);
      console.log({ width, offline, styles, tiles, errors });
    } catch (error) {
      console.error(await page.evaluate(() => document.body.innerText.slice(0, 900)), { styles, tiles, errors });
      throw error;
    } finally { await page.close(); }
  }
} finally {
  await browser?.close();
  await server.close();
}
