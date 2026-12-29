#!/usr/bin/env node
// Draws the little film of the page, and puts in front the bar that hides somebody's eyes: see programs/adapters/film.c for the format.
// Needs the packages of package.json. Not needed to use the film, which is in tests/inputs/film.bin. Its first
// frame alone is in tests/inputs/poster.gif.
//
//   node tools/film.mjs
import { writeFileSync } from 'node:fs';
import { chromium } from 'playwright';

import { portrait } from '../web/portrait.js';

const [WIDTH, HEIGHT, FRAMES] = [400, 320, 80];
const TITLES = [[0, 'Two gentlemen, one tailor.'], [27, 'Good afternoon.'], [52, 'The second prefers to stay unknown.']];
/** From frame 52 on. Wide, to be on the safe side: it sticks out of the picture. */
const BARS = [[52, FRAMES - 1, 248, 115, 300, 25]];
/** Paper, ink, yellow; the last one lets the frame before show through. */
const PALETTE = [[0xef, 0xee, 0xe8], [0x1b, 0x1a, 0x1c], [0xff, 0xc4, 0x0c], [0, 0, 0]];
const THROUGH = 3;

/** Packs codes of varying length, the way of GIF: LZW, lowest bits first. */
function compress(pixels, bits) {
  const [clear, end] = [1 << bits, (1 << bits) + 1];
  const out = [];
  let [held, holding, size, next, known] = [0, 0, bits + 1, end + 1, new Map()];
  const put = (code) => {
    held |= code << holding;
    for (holding += size; holding >= 8; holding -= 8, held >>>= 8) out.push(held & 255);
  };
  put(clear);
  let current = pixels[0];
  for (const pixel of pixels.subarray(1)) {
    const key = current * 256 + pixel;
    if (known.has(key)) {
      current = known.get(key);
      continue;
    }
    put(current);
    current = pixel;
    if (next === 4096) {
      put(clear);
      [size, next, known] = [bits + 1, end + 1, new Map()];
      continue;
    }
    if (next === 1 << size) size++;
    known.set(key, next++);
  }
  put(current);
  if (next === 1 << size && size < 12) size++;
  put(end);
  if (holding) out.push(held & 255);
  const blocks = [];
  for (let at = 0; at < out.length; at += 255) {
    const block = out.slice(at, at + 255);
    blocks.push(block.length, ...block);
  }
  return [bits, ...blocks, 0];
}

const word = (value) => [value & 255, value >> 8];

/** What moves, from 0 to 1, at each frame. */
const bump = (frame, from, to) => (frame <= from || frame >= to ? 0 : Math.sin((Math.PI * (frame - from)) / (to - from)));
const within = (frame, ...moments) => moments.some((moment) => frame >= moment && frame < moment + 2);

function scene(frame) {
  const twin = (left, lift, look) => `<div style="position:absolute;left:${left}px;top:22px;width:184px" data-lift="${lift}">${portrait(look)}</div>`;
  const wink = within(frame, 12, 60) ? 'winking' : 'open';
  return twin(14, Math.round(14 * bump(frame, 27, 39)), { eyes: wink, eyebrow: within(frame, 20) ? 'raised' : 'calm' })
    + twin(202, Math.round(14 * bump(frame, 33, 45)), { eyes: within(frame, 16, 64) ? 'winking' : 'open', eyebrow: frame > 66 ? 'raised' : 'calm' });
}

const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: WIDTH, height: HEIGHT } });
await page.setContent(`<style>
  body { margin: 0; background: #efeee8; overflow: hidden }
  svg { width: 100%; overflow: visible; fill: #1b1a1c }
  svg * { shape-rendering: crispEdges }
  .line { fill: none; stroke: #1b1a1c; stroke-width: 3; stroke-linecap: round } .thin { stroke-width: 1.5 }
  #title { position: absolute; left: 0; right: 0; top: 262px; bottom: 0; background: #1b1a1c; color: #efeee8;
    font: italic 700 18px/58px Georgia, serif; text-align: center }
</style><div id="twins"></div><div id="title"></div>`);

const file = [
  ...Buffer.from('GIF89a'), ...word(WIDTH), ...word(HEIGHT), 0xf1, 1, 0, ...PALETTE.flat(),
  0x21, 0xff, 11, ...Buffer.from('NETSCAPE2.0'), 3, 1, 0, 0, 0,
];
let before = null;
let poster;
for (let frame = 0; frame < FRAMES; frame++) {
  await page.evaluate(([html, title]) => {
    document.querySelector('#twins').innerHTML = html;
    document.querySelector('#title').textContent = title;
    for (const twin of document.querySelectorAll('[data-lift]')) {
      // The hat: the three shapes after the ears.
      const shapes = [...twin.querySelectorAll('svg > path')];
      const from = shapes.findIndex((shape) => shape.getAttribute('d').startsWith('M31 48Q29'));
      for (const shape of shapes.slice(from, from + 3)) shape.setAttribute('transform', `translate(0 -${twin.dataset.lift / 1.5})`);
    }
  }, [scene(frame), TITLES.findLast(([from]) => frame >= from)[1]]);
  const shot = (await page.screenshot({ type: 'png' })).toString('base64');
  const drawing = await page.evaluate(async (png) => {
    const image = new Image();
    image.src = `data:image/png;base64,${png}`;
    await image.decode();
    const canvas = new OffscreenCanvas(image.width, image.height).getContext('2d');
    canvas.drawImage(image, 0, 0);
    const { data } = canvas.getImageData(0, 0, image.width, image.height);
    let colours = '';
    for (let i = 0; i < data.length; i += 4) colours += data[i] < 140 ? 1 : data[i + 2] < 120 ? 2 : 0;
    return colours;
  }, shot);
  const pixels = Uint8Array.from(drawing, Number);
  const drawn = before ? pixels.map((pixel, i) => (pixel === before[i] ? THROUGH : pixel)) : pixels;
  before = pixels;
  file.push(
    0x21, 0xf9, 4, 0b101, ...word(9), THROUGH, 0,
    0x2c, 0, 0, 0, 0, ...word(WIDTH), ...word(HEIGHT), 0, ...compress(drawn, 2),
  );
  poster ??= [...file, 0x3b];
}
file.push(0x3b);
await browser.close();

const bars = BARS.map((bar) => `${bar.join(' ')}\n`).join('');
const film = Uint8Array.from([...Buffer.from(`${bars}\n`), ...file]);
writeFileSync(new URL('../tests/inputs/film.bin', import.meta.url), film);
writeFileSync(new URL('../tests/inputs/poster.gif', import.meta.url), Uint8Array.from(poster));
console.log(`${film.length} bytes, ${FRAMES} frames, and ${poster.length} bytes for the first one alone`);
