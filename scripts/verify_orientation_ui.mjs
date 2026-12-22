// Browser regression checks against the real review component and local photos.
// Requires `bun run dev` and fixtures from verify_orientation_model.mjs.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';
import { launchTestBrowser } from './launch-test-browser.mjs';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const base = process.env.ORIENTATION_TEST_BASE_URL || 'http://localhost:1420';
const fixtures = ['scene.jpg', 'desk.jpg', 'portrait.jpg'].map(name => {
  const photo = path.join(root, 'src-tauri/target/orientation-test', name);
  if (!fs.existsSync(photo)) throw new Error('Run node scripts/verify_orientation_model.mjs to prepare photographic fixtures.');
  return { url: new URL('/orientation-ui-fixtures/' + name, base).href, body: fs.readFileSync(photo) };
});
const photos = fixtures.map(fixture => fixture.url);
const executablePath = process.env.BROWSER_PATH || [
  'C:/Program Files/Google/Chrome/Application/chrome.exe',
  'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
  'C:/Program Files/Microsoft/Edge/Application/msedge.exe',
  '/usr/bin/google-chrome', '/usr/bin/chromium',
  '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
].find(candidate => fs.existsSync(candidate));
if (!executablePath) throw new Error('Set BROWSER_PATH to an installed Chrome or Edge browser.');

const { browser, closeBrowser } = await launchTestBrowser({ executablePath, headless: true, args: ['--disable-gpu'] });
let page;
let holdDesk = false;
const heldRequests = [];
try {
  page = await browser.newPage();
  page.on('pageerror', error => console.error('Browser error:', error.message));
  await page.setRequestInterception(true);
  page.on('request', request => {
    const fixture = fixtures.find(fixture => fixture.url === request.url().split('?')[0]);
    if (fixture === fixtures[1] && holdDesk) { heldRequests.push(request); return; }
    if (fixture) void request.respond({ status: 200, contentType: 'image/jpeg', body: fixture.body });
    else void request.continue();
  });
  await page.setViewport({ width: 1180, height: 820 });
  await page.goto(`${base}/?demo=1&view=memories`, { waitUntil: 'domcontentloaded' });
  await page.waitForSelector('.review-trigger', { timeout: 90000 });
  await page.waitForSelector('[aria-label^="BeReal from"]');
  await page.evaluate(async (photos) => {
    // Vite may append HMR timestamps. Import the exact instances already loaded
    // by the app, rather than accidentally creating independent empty stores.
    const names = ['memoriesStore', 'stores', 'photoEdits'];
    const sources = Object.fromEntries(names.map(name => {
      const resource = performance.getEntriesByType('resource').findLast(entry => new URL(entry.name).pathname.endsWith(`/src/lib/${name}.ts`));
      if (!resource) throw new Error(`App module did not load: ${name}`);
      return [name, resource.name];
    }));
    window.__orientationTestImport = name => import(sources[name]);
    const memory = await window.__orientationTestImport('memoriesStore');
    const stores = await window.__orientationTestImport('stores');
    const edits = await window.__orientationTestImport('photoEdits');
    let data; const unsubscribe = memory.explorerData.subscribe(value => data = value); unsubscribe();
    if (!data?.memories.length) throw new Error('Demo archive did not load');
    const memories = photos.map((primaryPath, index) => ({
      ...data.memories[index], id: `orientation-test-${index}`, index,
      primaryPath, secondaryPath: index === 2 ? photos[0] : photos[2], isVideo: false,
      btsPath: undefined, dateFormatted: `Photo ${index + 1}`, width: undefined, height: undefined,
    }));
    stores.lastScannedArchivePath.set('orientation-ui-test.zip');
    edits.savedPhotoEdits.set({});
    memory.explorerData.set({ ...data, memories });
  }, photos);

  const click = async text => {
    await page.waitForFunction(text => [...document.querySelectorAll('dialog button')].some(button => button.textContent.trim() === text && !button.disabled), {}, text);
    await page.evaluate(text => [...document.querySelectorAll('dialog button')].find(button => button.textContent.trim() === text && !button.disabled).click(), text);
  };
  const choose = async (label, value) => {
    await page.click(`dialog button[aria-label="${label}"]`);
    await page.waitForSelector(`dialog [role="option"][data-value="${value}"]`);
    await page.waitForFunction(() => {
      const menu = document.querySelector('dialog .filter-select-menu');
      const dialog = document.querySelector('.orientation-dialog');
      if (!menu || !dialog) return false;
      const bounds = menu.getBoundingClientRect(), outer = dialog.getBoundingClientRect();
      return bounds.top >= outer.top && bounds.bottom <= outer.bottom && bounds.left >= outer.left && bounds.right <= outer.right;
    });
    const font = await page.evaluate(label => {
      const trigger = document.querySelector(`dialog button[aria-label="${label}"]`);
      const option = document.querySelector('dialog [role="option"]');
      return { trigger: getComputedStyle(trigger).fontFamily, option: getComputedStyle(option).fontFamily, app: getComputedStyle(document.body).fontFamily };
    }, label);
    assert.equal(font.trigger, font.app, 'Dropdown trigger uses the app font');
    assert.equal(font.option, font.app, 'Dropdown options use the app font');
    await page.click(`dialog [role="option"][data-value="${value}"]`);
  };
  await page.click('.review-trigger');
  await page.click('[title="Review photo orientation and landscape layouts"]');
  await page.waitForSelector('dialog[open]');
  // Measure photo swaps after the opening scale has settled.
  await page.$eval('.orientation-dialog', async card => {
    await Promise.all(card.getAnimations().map(animation => animation.finished));
  });
  await page.waitForFunction(() => document.querySelector('dialog .photo-preview')?.getAttribute('aria-busy') === 'false' && document.querySelector('dialog .photo-preview img')?.complete);
  if (process.env.ORIENTATION_UI_SCREENSHOT) await page.screenshot({ path: process.env.ORIENTATION_UI_SCREENSHOT });
  await click('Got it');
  assert.ok(await page.$eval('dialog [aria-label="Keyboard shortcuts"]', element => element.getBoundingClientRect().height > 0), 'Shortcuts must be visible before entering review');
  await click('Shortcuts');
  assert.equal(await page.$('dialog .keyboard-hints'), null);
  await click('Shortcuts');
  const stableLayout = () => page.evaluate(() => Object.fromEntries([
    '.editor-heading', '.preview-stage', '.preview-navigation', '.confidence-readout', '.recommendation-slot', 'footer',
  ].map(selector => { const rect = document.querySelector(`dialog ${selector}`).getBoundingClientRect(); return [selector, { top: rect.top, height: rect.height }]; })));
  const beforeNext = await stableLayout();
  holdDesk = true;
  const slowDesk = photos[1] + '?slow-preview=1';
  const slowRequest = page.waitForRequest(request => request.url() === slowDesk);
  await page.evaluate(async slowDesk => {
    const memory = await window.__orientationTestImport('memoriesStore');
    memory.explorerData.update(data => ({ ...data, memories: data.memories.map((item, index) => index === 1 ? { ...item, primaryPath: slowDesk } : item) }));
  }, slowDesk);
  await page.click('dialog [aria-label="Next photo"]');
  await slowRequest;
  await page.waitForFunction(() => document.querySelector('dialog .preview-pane .preview-skeleton') && !document.querySelector('dialog .preview-pane .photo-preview img'));
  assert.ok(heldRequests.length > 0, 'The replacement photo request is held while inspecting the skeleton');
  await page.emulateMediaFeatures([{ name: 'prefers-reduced-motion', value: 'reduce' }]);
  assert.equal(await page.$eval('dialog .preview-pane .skeleton-photo', element => getComputedStyle(element, '::after').animationName), 'none');
  await page.waitForFunction(() => document.querySelector('dialog .photo-title h3')?.textContent === 'Photo 2');
  const whileLoading = await stableLayout();
  assert.equal(await page.$$eval('dialog .preview-message', elements => elements.some(element => /Preparing preview/.test(element.textContent))), false, 'Loading uses a skeleton instead of visible placeholder text');
  if (process.env.ORIENTATION_UI_SCREENSHOT) await page.screenshot({ path: process.env.ORIENTATION_UI_SCREENSHOT.replace('.png', '-loading.png') });
  await page.emulateMediaFeatures([]);
  holdDesk = false;
  await Promise.all(heldRequests.splice(0).map(request => request.respond({ status: 200, contentType: 'image/jpeg', body: fixtures[1].body })));
  await page.waitForFunction(() => document.querySelector('dialog .photo-preview')?.getAttribute('aria-busy') === 'false');
  const afterLoading = await stableLayout();
  await page.click('dialog [aria-label="Next photo"]');
  await page.waitForFunction(() => document.querySelector('dialog .photo-title h3')?.textContent === 'Photo 3' && document.querySelector('dialog .photo-preview')?.getAttribute('aria-busy') === 'false');
  const portraitLayout = await stableLayout();
  for (const [selector, bounds] of Object.entries(beforeNext)) {
    for (const actual of [whileLoading, afterLoading, portraitLayout]) {
      assert.ok(Math.abs(actual[selector].top - bounds.top) <= 1 && Math.abs(actual[selector].height - bounds.height) <= 1, `${selector} must stay in place while loading and switching landscape / portrait photos`);
    }
  }
  await page.evaluate(async original => {
    const memory = await window.__orientationTestImport('memoriesStore');
    memory.explorerData.update(data => ({ ...data, memories: data.memories.map((item, index) => index === 1 ? { ...item, primaryPath: original } : item) }));
  }, photos[1]);
  await page.focus('dialog .preview-pane');
  await page.keyboard.down('ArrowLeft');
  await page.keyboard.down('ArrowLeft');
  await page.keyboard.up('ArrowLeft');
  assert.equal(await page.$eval('dialog .photo-title h3', el => el.textContent), 'Photo 1');
  await page.hover('dialog [aria-label="Next photo"]');
  await page.mouse.down();
  await page.waitForFunction(() => document.querySelector('dialog .photo-title h3').textContent === 'Photo 3');
  await page.mouse.up();
  await page.click('dialog .memory-row:first-child');
  await page.focus('dialog .preview-pane');
  await page.keyboard.press('g');
  await page.waitForFunction(() => document.querySelector('.orientation-dialog').classList.contains('expanded'));
  assert.equal(await page.$eval('dialog h2', element => element.textContent), 'Editing gallery');
  await click('Show controls');
  assert.notEqual(await page.$eval('dialog .edit-controls', el => getComputedStyle(el).display), 'none');
  await click('Hide controls');
  await page.keyboard.press(']');
  assert.match(await page.$eval('dialog .rotation-readout', element => element.textContent), /Primary 90/);
  await page.keyboard.press('2');
  await page.keyboard.press('[');
  assert.match(await page.$eval('dialog .rotation-readout', element => element.textContent), /Secondary 270/);
  if (process.env.ORIENTATION_UI_SCREENSHOT) await page.screenshot({ path: process.env.ORIENTATION_UI_SCREENSHOT.replace('.png', '-gallery.png') });
  await page.keyboard.press('g');
  await page.keyboard.press('c');
  await click('Restore original photo');
  const cornerShape = () => page.$eval('dialog .corner-frame', frame => {
    const inset = frame.querySelector('.corner-mark');
    const mainStyle = getComputedStyle(frame), insetStyle = getComputedStyle(inset);
    return { main: parseFloat(mainStyle.width) / parseFloat(mainStyle.height), inset: parseFloat(insetStyle.width) / parseFloat(insetStyle.height) };
  });
  const initialShape = await cornerShape();
  assert.ok(initialShape.main > 1, 'Controls use the actual landscape primary before scanning');
  assert.ok(initialShape.inset < 1, 'Controls use the actual portrait secondary before scanning');
  await click('Secondary');
  await click('Right 90\u00b0');
  assert.ok((await cornerShape()).inset > 1, 'Secondary rotation immediately updates the inset shape');
  await click('Reset');
  await click('Primary');
  await click('Right 90°');
  assert.equal(await page.$eval('dialog .decision-status', element => element.textContent), 'Unsaved changes');
  assert.ok((await cornerShape()).main < 1, 'Primary rotation immediately updates the outer frame shape');
  await click('Scan photos');
  await page.waitForFunction(() => document.querySelector('dialog .scan-summary')?.textContent.includes('3 possible matches'));
  await page.waitForFunction(() => [...document.querySelectorAll('dialog button')].some(button => button.textContent.trim() === 'Apply 1 suggestion'));
  await page.waitForFunction(() => document.querySelector('dialog .photo-preview')?.getAttribute('aria-busy') === 'false');
  if (process.env.ORIENTATION_UI_SCREENSHOT) await page.screenshot({ path: process.env.ORIENTATION_UI_SCREENSHOT.replace('.png', '-suggestions.png') });
  await click('Apply 1 suggestion');
  let rotation = await page.$eval('dialog .rotation-buttons + small', element => element.textContent);
  assert.match(rotation, /Primary 90°/, 'Applying other suggestions must preserve the current unsaved rotation');

  await page.evaluate(async () => {
    const edits = await window.__orientationTestImport('photoEdits');
    edits.savePhotoEdit('unrelated.jpg', { ...edits.defaultPhotoEdits, primaryRotation: 180 }, 'adjusted', 'another-archive.zip');
  });
  await click('Undo batch');
  rotation = await page.$eval('dialog .rotation-buttons + small', element => element.textContent);
  assert.match(rotation, /Primary 90°/, 'Undo must preserve the current unsaved rotation');
  assert.equal(await page.evaluate(async () => {
    const edits = await window.__orientationTestImport('photoEdits');
    return edits.getPhotoEdits('unrelated.jpg', 'another-archive.zip').primaryRotation;
  }), 180, 'Undo must preserve unrelated changes');

  await click('Save');
  assert.equal(await page.$eval('dialog .decision-status', element => element.textContent), 'Saved');
  await choose('Review status', 'modified');
  assert.match(await page.$eval('dialog .memory-row', el => el.innerText), /Primary 90°/);
  await choose('Review status', 'all');
  await page.click('dialog .filters-panel summary');
  await choose('Suggestion type', 'strong');
  await click('Scan again');
  await page.waitForFunction(() => document.querySelector('dialog button[aria-label="Suggestion type"]')?.textContent.includes('All suggestions'));
  await page.waitForFunction(() => !document.querySelector('dialog .scan-button')?.disabled);
  assert.equal(await page.evaluate(async path => {
    const edits = await window.__orientationTestImport('photoEdits');
    return edits.getPhotoEdits(path).primaryRotation;
  }, photos[0]), 90, 'Rescanning must preserve a manual decision');

  await click('Flip');
  assert.equal(await page.$eval('dialog .rotation-extras button:nth-child(2)', el => el.getAttribute('aria-pressed')), 'true');
  await click('Flip');
  await click('Both');
  await click('Right 90°');
  await click('Secondary');
  await click('Right 90°');
  rotation = await page.$eval('dialog .rotation-buttons + small', element => element.textContent);
  assert.match(rotation, /Primary 180° · Secondary 180°/, 'Both-camera and secondary-only turns must compose independently');
  await click('Landscape');
  await page.click('dialog [aria-label="bottom right"]');
  await page.waitForFunction(() => {
    const preview = document.querySelector('dialog .photo-preview');
    const image = preview?.querySelector('img');
    return preview?.getAttribute('aria-busy') === 'false' && image?.complete && Math.abs(preview.clientWidth / preview.clientHeight - 4 / 3) < 0.01;
  });
  await click('Save');
  const saved = await page.evaluate(async path => {
    const edits = await window.__orientationTestImport('photoEdits');
    return edits.getPhotoEdits(path);
  }, photos[0]);
  assert.deepEqual(saved, { primaryFlip: false, secondaryFlip: false, primaryRotation: 180, secondaryRotation: 180, frame: 'landscape', pipCorner: 'bottom-right' });

  await click('Restore original photo');
  assert.ok(await page.$eval('dialog .recommendation-slot button:last-child', el => el.disabled));
  assert.match(await page.$eval('dialog .rotation-readout', element => element.textContent), /Primary 0.*Secondary 0/);
  assert.deepEqual(await page.evaluate(async path => {
    const edits = await window.__orientationTestImport('photoEdits'); return edits.getPhotoEdits(path);
  }, photos[0]), saved, 'Restoring the preview does not overwrite saved adjustments');
  await click('Both');
  await click('180°');
  await click('Landscape');
  await page.click('dialog [aria-label="bottom right"]');
  await click('Compare original');
  await page.waitForFunction(() => document.querySelectorAll('dialog .photo-preview').length === 2 && [...document.querySelectorAll('dialog .photo-preview')].every(element => element.getAttribute('aria-busy') === 'false'));
  const comparison = await page.evaluate(() => [...document.querySelectorAll('dialog .preview-stage')].map(element => {
    const r = element.getBoundingClientRect(); return { left: r.left, right: r.right, top: r.top };
  }));
  assert.ok(comparison[0].right <= comparison[1].left, 'Comparison must show both images side by side');
  await click('Large gallery');
  assert.equal(await page.$eval('dialog .edit-controls', element => getComputedStyle(element).display), 'none');
  if (process.env.ORIENTATION_UI_SCREENSHOT) await page.screenshot({ path: process.env.ORIENTATION_UI_SCREENSHOT.replace('.png', '-comparison.png') });
  for (const selector of ['.original-stage', '.preview-stage:not(.original-stage)']) {
    const pane = 'dialog ' + selector;
    const camera = pane + ' .review-media img';
    const original = await page.$eval(camera, img => img.src);
    await page.click(pane + ' .inset-hit');
    await page.waitForFunction((camera, original) => document.querySelector(camera)?.src !== original && document.querySelector(camera)?.complete, {}, camera, original);
    await page.click(camera, { count: 2 });
    await page.waitForSelector(pane + ' .zoom-floating-controls');
    const box = await page.$eval(pane + ' .photo-preview', el => el.getBoundingClientRect().toJSON());
    const inset = await page.$eval(pane + ' .inset-hit', el => el.getBoundingClientRect().toJSON());
    await page.mouse.move(inset.x + inset.width / 2, inset.y + inset.height / 2);
    await page.mouse.down();
    await page.mouse.move(box.x + box.width * .85, box.y + box.height * .15, { steps: 5 });
    await page.mouse.up();
    await page.waitForFunction(pane => {
      const rect = document.querySelector(pane + ' .photo-preview').getBoundingClientRect();
      const corner = document.querySelector(pane + ' .inset-hit').getBoundingClientRect();
      return corner.left > rect.left + rect.width / 2 && corner.top < rect.top + rect.height / 2;
    }, {}, pane);
  }
  assert.equal(await page.$eval('dialog [aria-label="top right"]', el => el.getAttribute('aria-pressed')), 'true');
  await click('Back to editor');
  await click('Single preview');
  await click('Review suggestions');
  await page.waitForFunction(() => document.querySelector('.orientation-dialog').classList.contains('review-mode'));
  const reviewing = await page.$eval('dialog .photo-title h3', element => element.textContent);
  const returnToReviewed = async () => {
    const current = await page.$eval('dialog .photo-title h3', el => el.textContent);
    if (current !== reviewing) {
      await page.keyboard.press('z');
      assert.equal(await page.$eval('dialog .photo-title h3', el => el.textContent), current, 'Undo never changes photos');
      if (!await page.$('dialog .workbench:not(.hidden)') || await page.$('.orientation-dialog.hide-sidebar')) await click('Show sidebar');
      await choose('Review status', 'all');
      await page.evaluate(name => [...document.querySelectorAll('dialog .memory-row')].find(el => el.textContent.includes(name)).click(), reviewing);
    }
  };
  await click('Approve & next');
  await returnToReviewed();
  await click('Undo decision');
  assert.equal(await page.$eval('dialog .photo-title h3', element => element.textContent), reviewing, 'Undo returns to the decided photo');
  assert.equal(await page.$eval('dialog .decision-status', element => element.textContent) === 'Saved', false, 'Undo removes the accidental approval');
  await click('Reject & next');
  await returnToReviewed();
  await click('Undo decision');
  assert.equal(await page.$eval('dialog .photo-title h3', element => element.textContent), reviewing, 'Rejections can also be undone');
  if (await page.$('.orientation-dialog.hide-sidebar')) await click('Show sidebar');
  await page.focus('dialog input[type="search"]');
  await page.type('dialog input[type="search"]', 'r');
  assert.equal(await page.$eval('dialog .photo-title h3', element => element.textContent), reviewing, 'Typing in search must not reject a photo');
  await page.keyboard.down('Control');
  await page.keyboard.press('a');
  await page.keyboard.up('Control');
  await page.keyboard.press('Backspace');
  await page.focus('dialog .preview-pane');
  await page.keyboard.press('a');
  assert.ok(await page.$eval('dialog .suggestion', el => el.disabled));
  await page.keyboard.press('s');
  await page.waitForFunction(() => document.querySelector('dialog .decision-status').textContent === 'Saved');
  await page.keyboard.press('z');
  assert.equal(await page.$eval('dialog .photo-title h3', element => element.textContent), reviewing);
  await page.keyboard.press('Enter');
  await returnToReviewed();
  await page.keyboard.press('z');
  assert.equal(await page.$eval('dialog .photo-title h3', element => element.textContent), reviewing, 'Enter approves and advances; Z restores the decided photo');
  await page.keyboard.press('r');
  await returnToReviewed();
  await page.keyboard.press('z');
  assert.equal(await page.$eval('dialog .photo-title h3', element => element.textContent), reviewing, 'R rejects and advances; Z restores the decided photo');
  await click('Back to editor');
  await choose('Review status', 'all');
  await page.setViewport({ width: 980, height: 780 });
  if (process.env.ORIENTATION_UI_SCREENSHOT) await page.screenshot({ path: process.env.ORIENTATION_UI_SCREENSHOT.replace('.png', '-minimum.png') });
  const layout = await page.evaluate(() => {
    const dialog = document.querySelector('.orientation-dialog');
    const footer = dialog.querySelector('footer');
    const controls = dialog.querySelector('.edit-controls');
    return { overflow: dialog.scrollWidth > dialog.clientWidth, footerVisible: footer.getBoundingClientRect().bottom <= dialog.getBoundingClientRect().bottom, controlsVisible: controls.scrollHeight <= controls.clientHeight };
  });
  assert.equal(layout.overflow, false);
  assert.equal(layout.footerVisible, true);
  assert.equal(layout.controlsVisible, true, 'Rotation, layout and corner controls must fit without scrolling at minimum desktop size');
  await page.evaluate(async photos => {
    const edits = await window.__orientationTestImport('photoEdits');
    edits.photoInspections.update(all => ({ ...all,
      [photos[0]]: { ...all[photos[0]], content: { rotation: 90, score: 0.97, confident: true, candidate: true, modelVersion: 'test' } },
      [photos[1]]: { ...all[photos[1]], content: { rotation: 90, score: 0.999, confident: false, candidate: true, modelVersion: 'test' } },
      [photos[2]]: { ...all[photos[2]], content: { rotation: 0, score: 0.99, confident: true, candidate: false, modelVersion: 'test' } },
    }));
  }, photos);
  await choose('Detector confidence', '95');
  assert.equal(await page.$$eval('dialog .memory-row', rows => rows.length), 2, '95% filter includes only verified rotation candidates from either camera');
  await choose('Detector confidence', '99');
  assert.equal(await page.$$eval('dialog .memory-row', rows => rows.length), 0, 'High score with failed verification must stay excluded');
  await choose('Detector confidence', 'uncertain');
  assert.equal(await page.$$eval('dialog .memory-row', rows => rows.length), 1);
  await choose('Detector confidence', 'all');
  await page.focus('dialog button[aria-label="Review status"]');
  await page.keyboard.press('Space');
  await page.keyboard.press('Home');
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Enter');
  assert.match(await page.$eval('dialog button[aria-label="Review status"]', element => element.textContent), /All photos/, 'Custom Show dropdown supports keyboard selection');
  await page.evaluate(async () => {
    const memory = await window.__orientationTestImport('memoriesStore');
    let data; const unsubscribe = memory.explorerData.subscribe(value => data = value); unsubscribe();
    memory.explorerData.set({ ...data, memories: Array.from({ length: 10_000 }, (_, index) => ({
      ...data.memories[0], id: `large-archive-${index}`, index, dateFormatted: `Archive item ${index + 1}`,
    })) });
  });
  await page.waitForFunction(() => document.querySelectorAll('dialog .memory-row').length === 200);
  await page.type('dialog input[type="search"]', 'Archive item 10000');
  await page.waitForFunction(() => document.querySelectorAll('dialog .memory-row').length === 1 && document.querySelector('dialog .memory-row').textContent.includes('Archive item 10000'));
  await page.click('dialog [aria-label="Close orientation review"]');
  await page.waitForSelector('dialog[open]', {hidden:true});
  await page.click('.review-trigger');
  await page.click('[title="Review photo orientation and landscape layouts"]');
  await page.waitForSelector('dialog .scan-summary');
  assert.equal(await page.$eval('dialog .scan-button', el => el.textContent.trim()), 'Scan again');
  await page.goto(`${base}/?demo=1&view=about`, { waitUntil: 'domcontentloaded' });
  await page.waitForSelector('.model-license');
  const beatNotice = fs.readFileSync(path.join(root, 'src-tauri/models/beat-this/LICENSE.txt'), 'utf8');
  const embedded = await page.$eval('[aria-label="Beat This! MIT license"]', element => element.textContent);
  assert.equal(embedded.replaceAll('\r\n', '\n'), beatNotice.replaceAll('\r\n', '\n'));
  assert.match(await page.$eval('.model-license', element => element.textContent), /Copyright \(c\) 2025 Duarte Barbosa/);
  console.log('PASS: delayed skeleton loading keeps landscape/portrait layouts stable, reduced motion and gallery keyboard shortcuts work; dropdowns match the app font and fit inside the dialog; restore and rotation buttons preserve saved decisions; real review UI preserves drafts and manual edits, isolates batch undo, rescans safely, rotates cameras independently, renders landscape, saves corners, fits the minimum window, bounds a 10,000-memory list while searching all results, and displays the model license.');
} catch (error) {
  if (page) console.error(await page.evaluate(() => document.querySelector('dialog')?.innerText || document.body.innerText.slice(0, 3000)));
  throw error;
} finally { await closeBrowser(); }
