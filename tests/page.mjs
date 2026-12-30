// Plays the whole page like a visitor who has never seen it, against the real test network.
//   npm run test:page                    in Chromium
//   ENGINE=webkit npm run test:page      the engine of Safari
//   SHOTS=folder npm run test:page       also keeps pictures of what was seen
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { after, before, describe, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import * as playwright from 'playwright';

import { CHEATS } from '../js/cheats.mjs';

const ENGINE = process.env.ENGINE ?? 'chromium';
const PORT = Number(process.env.PAGE_PORT ?? 4106);
const URL_OF_PAGE = `http://localhost:${PORT}/`;
const MINUTES = 60_000;

let server;
let browser;
before(async () => {
  server = spawn(process.execPath, [fileURLToPath(new URL('../demo.mjs', import.meta.url)), '--no-open'], {
    env: { ...process.env, PORT: String(PORT) }, stdio: ['ignore', 'pipe', 'inherit'],
  });
  await once(server.stdout, 'data');
  browser = await playwright[ENGINE].launch();
});
after(async () => {
  await browser?.close();
  server?.kill();
});

/** Opens the page as somebody new. Any error of the page fails the test. */
async function visitor(name, page = 'drawings', options = {}) {
  const context = await browser.newContext({ viewport: { width: 1360, height: 900 }, deviceScaleFactor: 2, ...options });
  const tab = await context.newPage();
  const errors = [];
  tab.on('pageerror', (error) => errors.push(error.message));
  await tab.goto(`${URL_OF_PAGE}web/#${page}`);
  await tab.waitForSelector('body.is-ready');
  if (page !== 'cheats') await tab.waitForSelector('.coupon-button:enabled');
  return {
    tab, context, errors,
    text: async (selector) => (await tab.locator(selector).first().innerText()).replace(/\s+/g, ' ').trim(),
    async shot(step) {
      if (process.env.SHOTS) await tab.screenshot({ path: `${process.env.SHOTS}/${ENGINE}-${name}-${step}.png`, fullPage: true });
    },
    /** Cuts the coupon out and waits for the answer of the contract. */
    async claim() {
      await tab.click('.coupon-button');
      await tab.waitForSelector('.coupon-answer .stamp', { timeout: 3 * MINUTES });
      return (await tab.innerText('.coupon-answer')).replace(/\s+/g, ' ');
    },
    async leave() {
      assert.deepEqual(errors, []);
      await context.close();
    },
  };
}

async function dragShape(tab, x, y) {
  const box = await tab.locator('#page-drawings .sheet').first().boundingBox();
  await tab.mouse.move(box.x + box.width * 0.5, box.y + box.height * 0.5);
  await tab.mouse.down();
  await tab.mouse.move(box.x + box.width * x, box.y + box.height * y, { steps: 10 });
  await tab.mouse.up();
}

describe(`The page, in ${ENGINE}`, { concurrency: 10 }, () => {
  test('drawings: an honest refusal, a paid difference, a corrected rewrite', async () => {
    const { tab, text, shot, claim, leave } = await visitor('drawings');
    assert.match(await text('.tally'), /^0 squares differ/);
    assert.match(await claim(), /^Refused: identical/);
    await shot('1-refused');

    await dragShape(tab, 0.88, 0.62);
    assert.match(await text('.tally'), /^16 squares differ/);
    assert.equal(await tab.locator('.overlay .pencil').count(), 1);
    await tab.waitForTimeout(900);
    await shot('2-difference');
    assert.match(await claim(), /^Paid 50 XLM/);
    assert.match(await text('.balance'), /^10,0(50\.00|49\.9\d)$/);
    await shot('3-paid');

    await tab.click('#page-drawings [data-twin=fixed]');
    assert.match(await text('.tally'), /^0 squares differ/);
    assert.match(await claim(), /^Refused: identical/);
    await shot('4-corrected');
    await leave();
  });

  test('line-up: all ten give themselves away, and the contract pays for one', async () => {
    const { tab, text, shot, claim, leave } = await visitor('lineup', 'lineup');
    assert.equal(await tab.locator('.wall .is-out').count(), 0);
    await tab.fill('.read-out', '1e400');
    assert.equal(await text('.original-said'), 'null');
    assert.equal(await tab.locator('.wall .is-out').count(), 3);
    await shot('1-read-out');
    await tab.click('#page-lineup .hunt');
    await tab.waitForFunction(() => document.querySelector('#page-lineup .hunt-news').textContent.includes('all ten'), null, { timeout: MINUTES });
    assert.equal(await tab.locator('.caught code').count(), 10);
    await tab.click('.wall li:nth-child(9) button');
    assert.match(await text('.coupon-against'), /^Number 9: Kimi/);
    await shot('2-hunted');
    assert.match(await claim(), /^Paid 50 XLM/);
    await shot('3-paid');
    await leave();
  });

  test('line-up: two real rewrites hold, on this computer and on the ledger', async () => {
    const { tab, text, shot, claim, leave } = await visitor('real-twins', 'lineup');
    for (const pair of [1, 2]) {
      await tab.click(`.real-pair:nth-child(${pair}) .question`);
      await tab.waitForFunction((nth) => /^\d+,\d{3} inputs/.test(document.querySelector(`.real-pair:nth-child(${nth}) .pair-news`).textContent), pair, { timeout: MINUTES });
      await tab.click(`.real-pair:nth-child(${pair}) .question`);
      assert.match(await text(`.real-pair:nth-child(${pair}) .pair-news`), /the same answer every time/);
    }
    assert.match(await claim(), /^Refused: identical/);
    await shot('held');
    await leave();
  });

  test('pictures: the hunter finds a file, and the contract pays for it', async () => {
    const { tab, text, shot, claim, leave } = await visitor('hunter', 'pictures');
    await tab.click('#page-pictures .hunt');
    await tab.waitForFunction(() => document.querySelector('#page-pictures .hunt-news').textContent.startsWith('Found'), null, { timeout: MINUTES });
    assert.ok(await tab.locator('#page-pictures .is-odd').count() > 0);
    await shot('1-found');
    assert.match(await claim(), /^Paid 50 XLM/);
    await shot('2-paid');
    assert.match(await text('.wire'), /difference proven, 50 XLM paid/);
    await leave();
  });

  test('pictures: a large one is judged over several transactions', async () => {
    const { tab, shot, leave } = await visitor('trial', 'pictures');
    await tab.click('[data-file="porsche.gif"]');
    await tab.waitForFunction(() => !document.querySelector('.coupon-note').hidden);
    await tab.click('.coupon-button');
    await tab.waitForSelector('.coupon-steps .is-running:has-text("Trial, transaction 3"), .coupon-answer .stamp', { timeout: 2 * MINUTES });
    await shot('1-running');
    await tab.waitForSelector('.coupon-answer .stamp', { timeout: 3 * MINUTES });
    assert.match(await tab.innerText('.coupon-answer'), /Refused: identical[\s\S]*Judged over \d+ transactions/);
    await shot('2-judged');
    await leave();
  });

  test('pictures: what both sides left out is refused without a verdict', async () => {
    const { tab, claim, leave } = await visitor('left-out', 'pictures');
    await tab.click('[data-file="zero-width.gif"]');
    await tab.waitForFunction(() => document.querySelector('.coupon-verdict').textContent.startsWith('Both sides agreed'));
    assert.match(await claim(), /^Refused: no verdict .*The original ran inside one transaction/);
    await leave();
  });

  test('film: a billion steps run here, and the contract catches a liar', async () => {
    const { tab, text, shot, leave } = await visitor('liar', 'film');
    assert.match(await text('.strip-news'), /^28 of the 80 pictures differ\. 1,164,939,897 steps/);
    await tab.click('#page-film [data-twin=fixed]');
    await tab.waitForFunction(() => document.querySelector('.strip-news').textContent.startsWith('All 80 pictures are the same'), null, { timeout: MINUTES });
    assert.equal(await text('.coupon-button'), 'Nothing to claim');
    await shot('1-corrected');
    await tab.click('.lie');
    await tab.waitForFunction(() => /^Have No\. [\d,]+ replayed/.test(document.querySelector('.lie').textContent), null, { timeout: 3 * MINUTES });
    assert.match(await text('.lie-news'), /^[\d,]+ fingerprints are true\. No\. [\d,]+ is false/);
    assert.equal(await tab.locator('.sheets .pencil').count(), 2);
    await tab.waitForTimeout(600);
    await shot('2-found');
    await tab.click('.lie');
    await tab.waitForSelector('.lie-result .stamp', { timeout: MINUTES });
    assert.match(await text('.lie-result'), /^Caught: 10 XLM for you/);
    assert.match(await text('.balance'), /^10,0(10\.00|09\.9\d)$/);
    await shot('3-caught');
    await leave();
  });

  // The money comes twelve minutes later: tools/evidence.mjs waits for it.
  test('film: a true claim is taken at its word, until somebody proves it false', async () => {
    const { tab, text, shot, claim, leave } = await visitor('film', 'film');
    assert.match(await claim(), /^50 XLM at \d\d:\d\d The two answers are not the same/);
    assert.match(await text('.pending'), /^50\.00 more at \d\d:\d\d, unless/);
    await tab.click('nav a[href="#drawings"]');
    await tab.waitForSelector('.coupon-button:enabled');
    assert.match(await text('.balance'), /^9,979\.\d\d$/);
    await shot('claimed');
    await leave();
  });

  // All at once in each half: they share accounts, as they do for an impatient visitor.
  for (const [half, cheats] of [['first', CHEATS.slice(0, 5)], ['second', CHEATS.slice(5)]]) {
    test(`cheats: every one is refused under its own name (${half} half)`, async () => {
      const { tab, shot, leave } = await visitor(`cheats-${half}`, 'cheats');
      const card = ({ title }) => tab.locator('.ad', { has: tab.getByRole('heading', { name: title, exact: true }) });
      assert.equal(await tab.locator('.ad').count(), CHEATS.length);
      for (const cheat of cheats) await card(cheat).locator('.ad-button').click();
      for (const cheat of cheats) {
        await card(cheat).locator('.ad-result p').first().waitFor({ timeout: 3 * MINUTES });
        assert.equal(await card(cheat).locator('.ad-result p').first().innerText(), cheat.expected, cheat.title);
        assert.match(await card(cheat).locator('.ad-result a').getAttribute('href'), /\/tx\/[0-9a-f]{64}$/);
      }
      await shot('refused');
      await leave();
    });
  }

  test('your two programs: a word finds the difference, the hunter too', async () => {
    const { tab, text, shot, claim, leave } = await visitor('yours', 'yours');
    assert.match(await text('.your-verdict'), /^Identical/);
    await tab.click('#page-yours .hunt');
    await tab.waitForFunction(() => document.querySelector('#page-yours .hunt-news').textContent.startsWith('Found'), null, { timeout: MINUTES });
    assert.match(await text('.your-verdict'), /^Different/);
    await tab.fill('#your-input', '90');
    assert.match(await text('.slot-output >> nth=0'), /= 90$/);
    assert.match(await text('.slot-output >> nth=1'), /= 0$/);
    await shot('1-different');
    assert.match(await claim(), /^Paid 50 XLM/);
    await leave();
  });

  test('without the network, the programs still run and the page says what is missing', async () => {
    const { tab, context, text, shot, claim, leave } = await visitor('offline');
    await context.route('**/*', (route) => (route.request().url().startsWith(URL_OF_PAGE) ? route.continue() : route.abort()));
    await dragShape(tab, 0.88, 0.62);
    assert.match(await text('.tally'), /^16 squares differ/);
    assert.match(await claim(), /^No line .*test network does not answer/);
    await shot('no-line');
    await context.unroute('**/*');
    assert.match(await claim(), /^Paid 50 XLM/);
    await leave();
  });

  test('on a telephone, nothing sticks out of the page', async () => {
    const { tab, shot, leave } = await visitor('telephone', 'drawings', { viewport: { width: 390, height: 844 }, hasTouch: true });
    for (const page of ['drawings', 'lineup', 'pictures', 'film', 'cheats', 'yours']) {
      await tab.click(`nav a[href="#${page}"]`);
      await tab.waitForTimeout(400);
      const { inside, outside } = await tab.evaluate(() => ({ inside: innerWidth, outside: document.documentElement.scrollWidth }));
      assert.ok(outside <= inside, `${page}: ${outside} px wide on a screen of ${inside}`);
      await shot(page);
    }
    await leave();
  });

  test('without a mouse, the shape moves with the arrow keys', async () => {
    const { tab, text, leave } = await visitor('keyboard');
    await tab.focus('#page-drawings .sheet >> nth=0');
    for (let i = 0; i < 14; i++) await tab.keyboard.press('ArrowRight');
    assert.match(await text('.tally'), /^16 squares differ/);
    await leave();
  });
});
