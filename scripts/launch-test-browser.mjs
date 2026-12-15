import { mkdtemp, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import puppeteer from 'puppeteer-core';
import { cleanBrowserProfile, guardBrowserTest } from './browser-test-lifecycle.mjs';

export async function launchTestBrowser(options) {
  await guardBrowserTest();
  const profile = await mkdtemp(join(tmpdir(), 'bereal-browser-test-'));
  const cleanup = async () => {
    await cleanBrowserProfile(profile);
    await rm(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 100 });
  };

  try {
    const browser = await puppeteer.launch({ ...options, userDataDir: profile });
    return {
      browser,
      async closeBrowser() {
        let timeout;
        try {
          await Promise.race([
            browser.close(),
            new Promise((_, reject) => {
              timeout = setTimeout(() => reject(new Error('Timed out closing test browser')), 5000);
            }),
          ]);
        } finally {
          clearTimeout(timeout);
          await cleanup();
        }
      },
    };
  } catch (error) {
    try {
      await cleanup();
    } catch (cleanupError) {
      throw new AggregateError([error, cleanupError], 'Browser launch and cleanup failed: ' + cleanupError.message);
    }
    throw error;
  }
}
