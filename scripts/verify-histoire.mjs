import assert from 'node:assert/strict';
import { readFile, mkdir, writeFile } from 'node:fs/promises';
import { existsSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { launchTestBrowser } from './launch-test-browser.mjs';

const inventory = JSON.parse(await readFile(new URL('../src/histoire/inventory.json', import.meta.url), 'utf8'));
const base = process.env.HISTOIRE_URL || 'http://localhost:6006';
const executablePath = process.env.BROWSER_PATH || [
  'C:/Program Files/Google/Chrome/Application/chrome.exe',
  'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
  '/usr/bin/chromium', '/usr/bin/google-chrome',
].find(existsSync);
const output = process.env.HISTOIRE_REPORT_DIR || path.join(tmpdir(), 'bereal-histoire');
await mkdir(output, { recursive: true });
const { browser, closeBrowser } = await launchTestBrowser({ executablePath, headless: true, args: ['--enable-webgl', '--use-angle=swiftshader', '--enable-unsafe-swiftshader'] });
const reports = [];
const selected = inventory.filter(item => !process.env.HISTOIRE_FILTER || item.path.includes(process.env.HISTOIRE_FILTER));
const tasks = selected.flatMap(item => item.variants.flatMap((state, variant) => [1280, 390].map(width => ({ item, state, variant, width }))));
let cursor = 0;
try {
  const startup = await browser.newPage();
  await startup.goto(base, { waitUntil: 'domcontentloaded' });
  await startup.waitForFunction(() => document.body.innerText.includes('Components') && document.body.innerText.includes('Screens'), { timeout: 180000 });
  await startup.close();
  await Promise.all(Array.from({ length: 2 }, async () => {
    while (cursor < tasks.length) {
      const { item, state, variant, width } = tasks[cursor++];
      const page = await browser.newPage();
      const errors = [];
      page.on('pageerror', error => errors.push(error.message));
      await page.setViewport({ width, height: 900 });
      try {
        const storyId = `src-histoire-stories-${item.id.toLowerCase()}-story-svelte`;
        const search = new URLSearchParams({ storyId, variantId: `${storyId}-${variant}`, standalone: 'true' });
        await page.goto(`${base}/__sandbox.html?${search}`, { waitUntil: 'domcontentloaded', timeout: 45000 });
        await page.waitForSelector('[data-preview-ready="true"], [data-preview-error]', { timeout: 45000 });
        await new Promise(resolve => setTimeout(resolve, 200));
        const previewError = await page.$eval('[data-catalog-path]', element => element.querySelector('[data-preview-error]')?.textContent || '');
        assert.equal(previewError, '', previewError);
        assert.deepEqual(errors, []);
        // Every visual component should render more than the preview's explanatory footer.
        if (!['NavigationScope', 'NavigationState'].includes(item.name)) {
          const content = await page.$eval('.preview-content', element => element.innerHTML.trim());
          assert(content.replace(/<!--.*?-->/gs, '').trim(), `${item.name} rendered no interface`);
        }
        if (item.section === 'Screens' && state === 'Default') await page.screenshot({ path: path.join(output, `${item.name}-${width}.png`), fullPage: true });
        // Check the long picker menu inside both viewport sizes, including Escape dismissal.
        if (item.name === 'FilterSelect' && state === 'Default') {
          await page.click('button[data-select-trigger]');
          await page.waitForSelector('[role="listbox"]');
          const bounds = await page.$eval('[role="listbox"]', element => {
            const rect = element.getBoundingClientRect(); return { left: rect.left, right: rect.right, viewport: innerWidth };
          });
          assert(bounds.left >= 0 && bounds.right <= bounds.viewport + 1, 'Picker exceeds viewport');
          await page.keyboard.press('Escape');
          await page.waitForSelector('[role="listbox"]', { hidden: true });
        }
        reports.push({ component: item.path, state, width, passed: true });
      } catch (error) {
        reports.push({ component: item.path, state, width, passed: false, error: error.message, errors });
        console.error(`FAIL ${item.name} / ${state} / ${width}: ${error.message}`);
      } finally {
        await page.close();
      }
    }
  }));
} finally {
  await closeBrowser();
  await writeFile(path.join(output, 'report.json'), JSON.stringify(reports, null, 2));
}
const failed = reports.filter(report => !report.passed);
console.log(`${reports.length - failed.length}/${reports.length} Histoire previews passed. Report saved in ${output}`);
if (failed.length) process.exitCode = 1;
