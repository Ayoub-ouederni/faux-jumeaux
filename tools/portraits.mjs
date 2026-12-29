#!/usr/bin/env node
// Takes the pictures of docs/, on the real page and the test network: a difference paid, the ten suspects, the
// film. Needs `npm ci && npx playwright install chromium`, and a minute.
import { spawn } from 'node:child_process';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { chromium } from 'playwright';

const ROOT = fileURLToPath(new URL('..', import.meta.url));
const PORT = 4117;
const MINUTES = 60_000;

const server = spawn(process.execPath, ['demo.mjs', '--no-open'], { cwd: ROOT, env: { ...process.env, PORT }, stdio: ['ignore', 'pipe', 'inherit'] });
await new Promise((resolve) => server.stdout.once('data', resolve));
const browser = await chromium.launch();

/** Photographs the top of a page, or only what is between the tops of `from` and the end of `to`. */
async function portrait(name, page, height, pose, from, to) {
  const tab = await browser.newPage({ viewport: { width: 1320, height }, deviceScaleFactor: 1.5 });
  await tab.goto(`http://localhost:${PORT}/web/#${page}`);
  await tab.waitForSelector('body.is-ready');
  await tab.waitForSelector('.coupon-button:enabled');
  await pose(tab);
  await tab.evaluate(() => { document.activeElement?.blur(); scrollTo(0, 0); });
  await tab.mouse.move(2, 2);
  await tab.waitForTimeout(1500);
  let clip;
  if (from) {
    const [first, last] = [await tab.locator(from).first().boundingBox(), await tab.locator(to).first().boundingBox()];
    clip = { x: first.x - 12, y: first.y - 12, width: last.x + last.width - first.x + 24, height: last.y + last.height - first.y + 24 };
  }
  await tab.screenshot({ path: join(ROOT, 'docs', `${name}.jpg`), type: 'jpeg', quality: 85, clip });
  await tab.close();
  console.log(`docs/${name}.jpg`);
}

try {
  await Promise.all([
    portrait('page', 'drawings', 850, async (tab) => {
      const box = await tab.locator('#page-drawings .sheet').first().boundingBox();
      await tab.mouse.move(box.x + box.width * 0.5, box.y + box.height * 0.5);
      await tab.mouse.down();
      await tab.mouse.move(box.x + box.width * 0.9, box.y + box.height * 0.6, { steps: 10 });
      await tab.mouse.up();
      await tab.click('.coupon-button');
      await tab.waitForSelector('.coupon-answer .stamp', { timeout: 3 * MINUTES });
    }),
    portrait('lineup', 'lineup', 1500, async (tab) => {
      await tab.click('#page-lineup .hunt');
      await tab.waitForFunction(() => document.querySelector('#page-lineup .hunt-news').textContent.includes('all ten'), null, { timeout: MINUTES });
    }, '#page-lineup .toolbar', '#page-lineup .wall'),
    portrait('film', 'film', 1500, async (tab) => {
      await tab.waitForFunction(() => document.querySelector('.strip-news').textContent.startsWith('28 of'), null, { timeout: MINUTES });
    }, '#page-film .pair', '#page-film .strip-news'),
  ]);
} finally {
  await browser.close();
  server.kill();
}
