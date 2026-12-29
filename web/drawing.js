// Page 1: the visitor drags a shape, and the real libraries draw it on both sides.
import { Bench } from '../js/machine.mjs';
import { $, count, el } from './dom.js';
import { circle, differences, printCells } from './ink.js';

const WIDTH = 36;
const HEIGHT = 20;
/** Coordinates travel as one signed byte each. */
const clamp = (value, low, high) => Math.max(low, Math.min(high, value));

export class DrawingPage {
  #root;
  #coupon;
  #purse;
  #benches = {};
  #files;
  #twin = 'published';
  #mode = 'R';
  #shape = { x: 11, y: 6, w: 13, h: 8, word: 'TWIN' };
  #found = '';

  constructor(root, { files, wasm, coupon, purse }) {
    this.#root = root;
    this.#files = files;
    this.#coupon = coupon;
    this.#purse = purse;
    this.ready = this.#start(wasm);
  }

  async #start(wasm) {
    for (const twin of ['published', 'fixed']) {
      this.#benches[twin] = await Bench.create(wasm);
      this.#benches[twin].load(this.#files['drawing-original'], this.#files[`drawing-${twin}`]);
    }
    this.#listen();
    this.draw();
  }

  #listen() {
    const root = this.#root;
    for (const button of root.querySelectorAll('[data-twin]')) {
      button.addEventListener('click', () => {
        this.#twin = button.dataset.twin;
        this.#interested();
        this.draw();
      });
    }
    for (const button of root.querySelectorAll('[data-mode]')) {
      button.addEventListener('click', () => {
        this.#mode = button.dataset.mode;
        this.#shape.x = clamp(this.#shape.x, 0, WIDTH - this.#extent()[0]);
        this.#shape.y = clamp(this.#shape.y, 0, HEIGHT - this.#extent()[1]);
        this.draw();
      });
    }
    const word = $('#word', root);
    word.addEventListener('input', () => {
      this.#shape.word = word.value.toUpperCase().replace(/[^ -~]/g, '') || ' ';
      this.draw();
    });

    // The original is the sheet one draws on. Dragging works from both.
    for (const sheet of root.querySelectorAll('.sheet')) {
      sheet.addEventListener('pointerdown', (event) => this.#drag(event, sheet));
      sheet.addEventListener('keydown', (event) => this.#nudge(event));
    }
    new ResizeObserver(() => this.draw({ animate: false })).observe($('.sheet', root));
  }

  #drag(event, sheet) {
    event.preventDefault();
    sheet.focus({ preventScroll: true });
    sheet.setPointerCapture(event.pointerId);
    const cell = $('canvas', sheet).clientWidth / WIDTH;
    const from = { x: event.clientX, y: event.clientY, ...{ left: this.#shape.x, top: this.#shape.y } };
    const move = (now) => {
      this.#move(from.left + Math.round((now.clientX - from.x) / cell), from.top + Math.round((now.clientY - from.y) / cell));
    };
    const stop = () => {
      sheet.removeEventListener('pointermove', move);
      sheet.classList.remove('is-held');
    };
    sheet.classList.add('is-held');
    sheet.addEventListener('pointermove', move);
    sheet.addEventListener('pointerup', stop, { once: true });
    sheet.addEventListener('pointercancel', stop, { once: true });
  }

  #nudge(event) {
    const step = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[event.key];
    if (!step) return;
    event.preventDefault();
    this.#move(this.#shape.x + step[0], this.#shape.y + step[1]);
  }

  /** Size of the shape, in cells. */
  #extent() {
    const { w, h, word } = this.#shape;
    if (this.#mode === 'R') return [w, h];
    const border = this.#mode === 'B' ? 4 : 0;
    return [word.length * 8 + border, 8 + border];
  }

  #move(x, y) {
    const [w, h] = this.#extent();
    // Always leaves a piece of the shape on the sheet.
    x = clamp(x, 2 - w, WIDTH - 2);
    y = clamp(y, 2 - h, HEIGHT - 2);
    if (x === this.#shape.x && y === this.#shape.y) return;
    Object.assign(this.#shape, { x, y });
    this.#interested();
    this.draw();
  }

  /** Someone who plays will want to claim: gets the accounts and the pact ready meanwhile. */
  #interested() {
    // Trouble is shown when they do claim.
    this.#purse.pact(this.#pair()).catch(() => {});
  }

  #pair() {
    const twin = this.#twin;
    return {
      original: this.#files['drawing-original'],
      rewrite: this.#files[`drawing-${twin}`],
      about: `Drawing functions: giflib 6.1.3 in C against giflib-rs, ${twin === 'published' ? '6.1.3 as published' : 'commit d713221'}`,
    };
  }

  #input() {
    const { x, y, w, h, word } = this.#shape;
    const letters = [...word].map((letter) => letter.charCodeAt(0));
    const rest = { R: [w, h], T: letters, B: [2, ...letters] }[this.#mode];
    return Uint8Array.from([this.#mode.charCodeAt(0), WIDTH, HEIGHT, x, y, ...rest], (value) => value & 255);
  }

  draw({ animate = true } = {}) {
    const root = this.#root;
    if (root.hidden) return;
    const input = this.#input();
    const { verdict, difference, original, rewrite } = this.#benches[this.#twin].duel(input);
    const sheets = root.querySelectorAll('.sheet');
    [original, rewrite].forEach(({ output }, side) => printCells($('canvas', sheets[side]), output, WIDTH, HEIGHT));

    const found = differences(original.output, rewrite.output, WIDTH);
    const boxes = found.boxes.map(({ left, right, top, bottom }) => ({
      left: left / WIDTH, right: (right + 1) / WIDTH, top: top / HEIGHT, bottom: (bottom + 1) / HEIGHT,
    }));
    // The pencil only starts again when there is something new to circle.
    const pattern = JSON.stringify(boxes);
    circle($('svg', sheets[1]), boxes, { animate: animate && boxes.length > 0 && this.#found === '[]' });
    this.#found = pattern;

    $('.tally', root).replaceChildren(
      el('b', {}, count(found.count)), found.count === 1 ? ' square differs' : ' squares differ',
    );
    $('.tally', root).classList.toggle('is-hot', found.count > 0);
    $('[data-steps="0"]', root).textContent = `${count(original.steps)} steps`;
    $('[data-steps="1"]', root).textContent = `${count(rewrite.steps)} steps`;
    $('.twin-name', root).textContent = this.#twin === 'published' ? 'giflib-rs 6.1.3, in Rust' : 'giflib-rs corrected, in Rust';
    for (const button of root.querySelectorAll('[data-twin]')) button.setAttribute('aria-pressed', button.dataset.twin === this.#twin);
    for (const button of root.querySelectorAll('[data-mode]')) button.setAttribute('aria-pressed', button.dataset.mode === this.#mode);
    $('.word-field', root).hidden = this.#mode === 'R';
    this.#coupon.fill({ pair: this.#pair(), input, verdict, difference });
  }

  show() {
    this.#found = '';
    this.draw();
  }
}
