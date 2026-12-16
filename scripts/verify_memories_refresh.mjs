import assert from 'node:assert/strict';
import { existsSync } from 'node:fs';
import { launchTestBrowser } from './launch-test-browser.mjs';

const executablePath = process.env.BROWSER_PATH || [
  'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
  'C:/Program Files/Google/Chrome/Application/chrome.exe',
  '/usr/bin/chromium', '/usr/bin/google-chrome',
].find(existsSync);
const { browser, closeBrowser } = await launchTestBrowser({ executablePath, headless: true });
const base = process.env.STUDIO_UI_URL || 'http://127.0.0.1:1420';
const settle = () => new Promise(resolve => setTimeout(resolve, 350));
try {
  for (const [width,height] of [[720,540],[1366,850]]) {
    const page = await browser.newPage();
    const errors = [];
    page.on('pageerror', e => errors.push(e.message));
    page.setDefaultTimeout(30000);
    await page.setViewport({width,height});
    if (width === 720) await page.emulateMediaFeatures([{name:'prefers-reduced-motion',value:'reduce'}]);
    await page.goto(base + '/?demo=1&view=memories');
    await page.waitForSelector('.grid-card-wrap').catch(async error => { console.log(errors, (await page.evaluate(()=>document.body.innerText)).slice(0,500)); throw error; });
    await page.type('[aria-label="Search memories"]', 'weekday:Friday hour:13');
    await page.waitForFunction(() => document.querySelectorAll('.grid-card-wrap').length === 1);
    await page.click('[aria-label="Clear search input"]');
    await page.waitForFunction(() => document.querySelectorAll('.grid-card-wrap').length === 5);
    await page.click('.advanced-toggle');
    await settle();
    const openTime = async label => {
      await page.evaluate(label => [...document.querySelectorAll('.custom-select-group')]
        .find(el => el.querySelector('.custom-select-label').textContent === label)
        .querySelector('.custom-select-trigger').click(), label);
      await page.waitForSelector('.custom-popover-menu');
      await settle();
      assert(await page.$eval('.custom-popover-menu', menu => {
        const rect = menu.getBoundingClientRect();
        return rect.left >= 0 && rect.right <= innerWidth && rect.top >= 0 && rect.bottom <= innerHeight;
      }), label + ' fits the viewport');
    };
    await openTime('Hour');
    await page.click('.custom-popover-menu [aria-pressed]');
    await page.keyboard.press('Escape');
    await page.waitForSelector('.custom-popover-menu', {hidden:true});
    await openTime('Weekday');
    assert.equal(await page.$eval('.custom-popover-menu .item-count-badge', el => el.textContent.trim()), '1');
    await page.click('.custom-popover-menu [aria-pressed]');
    await page.keyboard.press('Escape');
    await page.waitForFunction(() => document.querySelectorAll('.grid-card-wrap').length === 1);
    await page.click('.advanced-toggle');
    await page.evaluate(async () => {
      const url = performance.getEntriesByType('resource').find(e => e.name.includes('/src/lib/memoriesStore.ts')).name;
      const stores = await import(url);
      window.loading = stores.isLoadingMemories;
      window.filters = stores.explorerFilter;
      window.resetTime = stores.resetFilters;
      const postedAt = '2026-01-01T00:00:00Z';
      const social = { id:'test',postedAt,takenAt:postedAt,visibility:['friends'],realmojis:[],
        comments:[{ username:'alex',postedAt,text:'Nice day' }] };
      stores.explorerData.update(data => ({...data,
        enhanced:{friends:[],events:data.memories.map(()=>social)},
        memories:data.memories.map(m => ({...m,social,caption:'A long caption '.repeat(9)}))
      }));
      stores.activeExplorerView.set('calendar');
    });
    await page.waitForSelector('.day-cell.is-filtered-out');
    assert.equal(await page.$$eval('.day-cell.has-memory:not(.is-filtered-out)', els => els.length), 1);
    await page.evaluate(() => window.resetTime());
    await page.waitForSelector('.cal-comments');
    await settle();
    const days = await page.$$('.day-cell.has-memory');
    const visibleCards = () => page.$$eval('.calendar-day-hover-card', cards =>
      cards.filter(el=>getComputedStyle(el).visibility==='visible').length);
    await days[0].hover();
    await settle();
    assert.equal(await visibleCards(),1);
    const previewText = () => page.$eval('.show-card .calendar-day-hover-card', el => el.innerText);
    assert.doesNotMatch(await previewText(), /retake/i);
    assert(await page.$eval('.show-card .cal-comments',button => {
      const rect = button.getBoundingClientRect();
      return button.contains(document.elementFromPoint(rect.x + rect.width/2,rect.y + rect.height/2));
    }), 'Comment action is clipped or covered');
    if(process.env.STUDIO_UI_SHOTS) await page.screenshot({path:process.env.STUDIO_UI_SHOTS+'/calendar'+width+'.png'});
    await page.click('.show-card .cal-comments');
    await page.waitForSelector('dialog[aria-label="Memory details"]');
    assert.equal(await page.$('dialog .retakes'), null);
    await page.keyboard.press('Escape');
    await page.waitForSelector('dialog[aria-label="Memory details"]',{hidden:true});
    await settle();
    await days[1].hover();
    await settle();
    assert.equal(await visibleCards(),1);
    assert(await days[1].evaluate(day=>day.classList.contains('show-card')));
    assert.match(await previewText(), /1 retake\b/);
    assert.match(await days[2].evaluate(day => day.textContent), /2 retakes/);
    await page.keyboard.press('Escape');
    await page.waitForSelector('.show-card', {hidden:true,timeout:2000});
    await page.waitForFunction(() => [...document.querySelectorAll('.calendar-day-hover-card')]
      .every(card => getComputedStyle(card).visibility !== 'visible'), {timeout:2000});
    assert.equal(await visibleCards(),0);
    await page.mouse.move(1,1);
    await page.evaluate(() => {
      (document.querySelector('.calendar-preview-toggle') ?? document.querySelector('.calendar-select-action')).focus();
    });
    await page.keyboard.press('Tab');
    await page.waitForSelector('.day-cell:focus-visible .calendar-day-hover-card', {visible:true});
    assert.equal(await visibleCards(),1);
    await page.keyboard.press('Enter');
    await settle();
    if (await page.$('.day-preview-action button')) await page.click('.day-preview-action button');
    await page.waitForSelector('.feed-modal-shell');
    await settle();
    await page.keyboard.press('Escape');
    await page.waitForSelector('.feed-modal-shell',{hidden:true});
    await page.evaluate(() => window.filters.update(filters => ({
      ...filters, activity: { label: 'No incoming activity', ids: [] }
    })));
    await page.waitForSelector('.calendar-match-tools:not(.is-hidden)');
    assert(await page.$eval('.calendar-select-action', button => button.disabled));
    assert.match(await page.$eval('.calendar-match-count', element => element.textContent), /No matching days/);
    await page.evaluate(()=>window.loading.set(true));
    await page.waitForSelector('.loading-view button');
    await settle();
    assert(await page.$eval('.loading-view',el=>el.clientHeight>=el.parentElement.clientHeight-1));
    await page.click('.loading-view button');
    await page.waitForSelector('.day-cell.has-memory');
    assert.deepEqual(errors,[]);
    console.log('PASS calendar comments, keyboard, feed and archive loader',width);
    await page.close();
  }
} finally { await closeBrowser(); }

