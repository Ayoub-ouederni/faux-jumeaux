// Page 2: one GIF file, read by both versions, and the automatic hunter.
import { Bench, MAX_INPUT } from '../js/machine.mjs';
import { $, count, duration, el, fetchBytes } from './dom.js';
import { readOut } from './gif-readout.js';

const SAMPLES = [
  ['treescap.gif', 'Trees', '40 × 40'],
  ['x-trans.gif', 'Cross', '100 × 100'],
  ['gifgrid.gif', 'Grid', '100 × 100'],
  ['porsche.gif', 'Car', '320 × 200, needs 9 transactions'],
  ['giant.gif', 'Giant', '48 bytes that announce 400 million pixels'],
];

export class PicturesPage {
  #root;
  #files;
  #wasm;
  #coupon;
  #purse;
  #bench;
  #twin = 'published';
  #file;
  #name;
  #worker;

  constructor(root, { files, wasm, coupon, purse }) {
    this.#root = root;
    this.#files = files;
    this.#wasm = wasm;
    this.#coupon = coupon;
    this.#purse = purse;
    this.#listen();
  }

  async show() {
    if (!this.#bench) await this.#open(SAMPLES[0][0]);
    else this.#read();
  }

  #listen() {
    const root = this.#root;
    $('.samples', root).append(...SAMPLES.map(([file, name, note]) =>
      el('button', { type: 'button', 'data-file': file, title: note, onclick: () => this.#open(file) }, name)));
    for (const button of root.querySelectorAll('[data-twin]')) {
      button.addEventListener('click', () => {
        this.#stopHunting();
        this.#twin = button.dataset.twin;
        this.#bench = undefined;
        this.#read();
      });
    }
    $('.hunt', root).addEventListener('click', () => (this.#worker ? this.#stopHunting('Called back.') : this.#hunt()));
    const chooser = $('input[type=file]', root);
    chooser.addEventListener('change', () => chooser.files[0] && this.#take(chooser.files[0]));
    root.addEventListener('dragover', (event) => event.preventDefault());
    root.addEventListener('drop', (event) => {
      event.preventDefault();
      if (event.dataTransfer.files[0]) this.#take(event.dataTransfer.files[0]);
    });
  }

  async #open(file) {
    this.#stopHunting();
    this.#file = await fetchBytes(`tests/inputs/${file}`);
    this.#name = file;
    this.#read();
  }

  async #take(file) {
    this.#stopHunting();
    if (file.size > MAX_INPUT) {
      this.#say(`${file.name} is too heavy: a claim carries at most ${count(MAX_INPUT)} bytes.`);
      return;
    }
    this.#file = new Uint8Array(await file.arrayBuffer());
    this.#name = '';
    this.#read();
    this.#say(`${file.name}, read by both.`);
  }

  #say(text) {
    $('.hunt-news', this.#root).textContent = text;
  }

  async #read() {
    const root = this.#root;
    if (!this.#bench) {
      this.#bench = await Bench.create(this.#wasm);
      this.#bench.load(this.#files['gif-original'], this.#files[`gif-${this.#twin}`]);
    }
    const input = this.#file;
    let duel = this.#bench.duel(input);
    // Shows what both say even when the contract would need several transactions.
    const { verdict } = duel;
    if (verdict === 'NeedsTrial') duel = this.#bench.duel(input, { totalSteps: 2 ** 31 });
    const difference = duel.difference;
    const answered = !['OriginalOutOfMemory', 'OriginalCrashed', 'OriginalTooLong', 'OutOfScope'].includes(duel.verdict);
    const sides = answered ? [readOut(duel.original), readOut(duel.rewrite)] : [null, null];

    root.querySelectorAll('.frame').forEach((frame, side) => {
      const { facts, picture } = sides[side] ?? {
        facts: [['Outcome', side ? 'not asked' : {
          OriginalOutOfMemory: 'ran out of memory', OutOfScope: 'left out of the agreement',
          OriginalCrashed: 'crashed', OriginalTooLong: 'too long',
        }[duel.verdict]]],
        picture: null,
      };
      const canvas = $('canvas', frame);
      canvas.hidden = !picture;
      $('.no-picture', frame).hidden = Boolean(picture);
      if (picture) {
        [canvas.width, canvas.height] = [picture.width, picture.height];
        canvas.getContext('2d').putImageData(picture, 0, 0);
      }
      const other = sides[1 - side]?.facts;
      $('dl', frame).replaceChildren(...facts.flatMap(([label, value], i) => {
        const slower = label === 'Work done' && duel.verdict === 'RewriteTooSlow';
        const odd = side === 1 && other && (label === 'Work done' ? slower : other[i]?.[1] !== value);
        return [el('dt', {}, label), el('dd', { class: odd ? 'is-odd' : '' }, value)];
      }));
    });
    $('.twin-name', root).textContent = this.#twin === 'published' ? 'giflib-rs 6.1.3, in Rust' : 'giflib-rs corrected, in Rust';
    for (const button of root.querySelectorAll('[data-twin]')) button.setAttribute('aria-pressed', button.dataset.twin === this.#twin);
    for (const button of root.querySelectorAll('[data-file]')) button.setAttribute('aria-pressed', button.dataset.file === this.#name);
    this.#coupon.fill({ pair: this.#pair(), input, verdict, difference });
  }

  #pair() {
    return {
      original: this.#files['gif-original'],
      rewrite: this.#files[`gif-${this.#twin}`],
      about: `GIF decoder: giflib 6.1.3 in C against giflib-rs, ${this.#twin === 'published' ? '6.1.3 as published' : 'commit d713221'}`,
    };
  }

  async #hunt() {
    const button = $('.hunt', this.#root);
    button.textContent = 'Call the hunter back';
    this.#purse.pact(this.#pair()).catch(() => {});
    const examples = await Promise.all(['treescap.gif', 'x-trans.gif', 'gifgrid.gif'].map((file) => fetchBytes(`tests/inputs/${file}`)));
    this.#worker = new Worker(new URL('./hunter-worker.js', import.meta.url), { type: 'module' });
    this.#worker.onmessage = ({ data: { find, tries, seconds } }) => {
      if (!find) {
        this.#say(`${count(tries)} damaged pictures tried in ${duration(seconds)}. Nothing yet.`);
        return;
      }
      this.#stopHunting();
      this.#file = find;
      this.#name = '';
      this.#read();
      this.#say(`Found after ${count(tries)} tries, in ${duration(seconds)}: a file of ${count(find.length)} bytes. The twin’s odd answer is underlined in red.`);
    };
    this.#worker.onerror = () => this.#stopHunting('The hunter cannot run in this browser.');
    this.#worker.postMessage({
      wasm: this.#wasm, original: this.#files['gif-original'], rewrite: this.#files[`gif-${this.#twin}`],
      examples, seed: crypto.getRandomValues(new Uint32Array(1))[0],
    });
  }

  #stopHunting(news) {
    this.#worker?.terminate();
    this.#worker = undefined;
    $('.hunt', this.#root).textContent = 'Send out the hunter';
    if (news) this.#say(news);
  }
}
