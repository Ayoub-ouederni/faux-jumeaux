// Page 4: a film no transaction could watch to the end, and a liar to catch.
import { RECORD } from '../js/machine.mjs';
import { FILM } from '../js/setup.mjs';
import { BILLION, ONE, TESTNET, hex } from '../js/stellar.mjs';
import { $, calm, count, el, fetchBytes, millions } from './dom.js';
import { circle } from './ink.js';
import { BOND } from './purse.js';

/** Paper, ink and yellow, as in the film. */
const COLOURS = [[0xef, 0xee, 0xe8], [0x1b, 0x1a, 0x1c], [0xff, 0xc4, 0x0c]];
/** Fingerprints per line, and dots on each side of one. */
const [PER_LINE, DOTS] = [62, 3];
/** Ledgers to catch the liar: twenty minutes. */
const PATIENCE = 240;

const short = (record) => `${hex(record.subarray(0, 4))}…`;

/** Reads what programs/adapters/film.c wrote: a checksum for each frame, then the last one. */
function readFilm({ output }) {
  const numbers = new DataView(output.buffer, output.byteOffset, output.byteLength);
  const [width, height] = [numbers.getUint32(0, true), numbers.getUint32(4, true)];
  const frames = (output.length - width * height) / 4 - 2;
  return {
    width, height, last: output.subarray(output.length - width * height),
    sums: Array.from({ length: frames }, (_, i) => numbers.getUint32(8 + 4 * i, true)),
  };
}

/** Fingerprints side by side, each as nine dots, black or not. Those of the rewrite are on yellow. */
class Sheet {
  #canvas;
  #pen;
  #unit;
  #printed = 0;

  constructor(figure, total, ofOriginal) {
    this.#canvas = $('canvas', figure);
    this.total = total;
    this.ofOriginal = ofOriginal;
    const [across, down] = [PER_LINE * (DOTS + 1) + 1, Math.ceil(total / PER_LINE) * (DOTS + 1) + 1];
    this.#unit = Math.max(1, Math.round((this.#canvas.clientWidth * (window.devicePixelRatio || 1)) / across));
    [this.#canvas.width, this.#canvas.height] = [across * this.#unit, down * this.#unit];
    this.#pen = this.#canvas.getContext('2d');
    for (let i = 0; i < total; i++) this.#square(i, i < ofOriginal ? 'rgba(27, 26, 28, 0.07)' : 'rgba(255, 196, 12, 0.28)');
  }

  #place(i) {
    return [(i % PER_LINE) * (DOTS + 1) + 1, Math.floor(i / PER_LINE) * (DOTS + 1) + 1];
  }

  #square(i, colour) {
    const [x, y] = this.#place(i);
    this.#pen.fillStyle = colour;
    this.#pen.fillRect(x * this.#unit, y * this.#unit, DOTS * this.#unit, DOTS * this.#unit);
  }

  /** Prints the next fingerprint. */
  print(record) {
    const i = this.#printed++;
    const [x, y] = this.#place(i);
    if (i >= this.ofOriginal) this.#square(i, '#ffc40c');
    this.#pen.fillStyle = '#1b1a1c';
    for (let dot = 0; dot < DOTS * DOTS; dot++) {
      if (record[dot] & 1) this.#pen.fillRect((x + (dot % DOTS)) * this.#unit, (y + Math.floor(dot / DOTS)) * this.#unit, this.#unit, this.#unit);
    }
  }

  /** Where a fingerprint is, in fractions of the sheet. */
  box(i) {
    const [x, y] = this.#place(i);
    const [across, down] = [this.#canvas.width / this.#unit, this.#canvas.height / this.#unit];
    return { left: x / across, right: (x + DOTS) / across, top: y / down, bottom: (y + DOTS) / down };
  }
}

export class FilmPage {
  #root;
  #world;
  #files;
  #film;
  #twin = 'published';
  #duels = {};
  /** The lie on the ledger, once it is found. */
  #caught;

  constructor(root, world) {
    this.#root = root;
    this.#world = world;
    this.ready = this.#prepare();
  }

  async #prepare() {
    const { programs, evidence } = this.#world;
    const root = this.#root;
    [this.#files, this.#film] = await Promise.all([programs(FILM), fetchBytes('tests/inputs/film.bin')]);
    const start = this.#film.findIndex((byte, i) => byte === 0x0a && this.#film[i + 1] === 0x0a) + 2;
    // The film as it was ordered, for those who like things that move.
    $('.film-loop', root).src = calm() ? new URL('../tests/inputs/poster.gif', import.meta.url).href
      : URL.createObjectURL(new Blob([this.#film.subarray(start)], { type: 'image/gif' }));
    for (const button of root.querySelectorAll('[data-twin]')) {
      button.addEventListener('click', () => {
        this.#twin = button.dataset.twin;
        this.show();
      });
    }
    $('.lie', root).addEventListener('click', () => (this.#caught ? this.#expose() : this.#lie()));
    const paid = evidence.find(({ program }) => program === 'film-published');
    if (paid) $('.film-paid', root).append(' ', el('a', { href: `${TESTNET.explorer}/tx/${paid.tx}`, target: '_blank', rel: 'noopener' }, 'See the payment'), '.');
  }

  /** Runs something in a worker, and stops it once it has answered. */
  #work(task, twin, { lists, onNews = () => {} } = {}) {
    const worker = new Worker(new URL('./film-worker.js', import.meta.url), { type: 'module' });
    return new Promise((resolve, reject) => {
      worker.onmessage = ({ data }) => (data.news ? onNews(data.news) : resolve(data.result));
      worker.onerror = () => reject(new Error('this browser cannot run the film'));
      worker.postMessage({
        task, wasm: this.#world.wasm, original: this.#files['film-original'], rewrite: this.#files[`film-${twin}`], input: this.#film, lists,
      });
    }).finally(() => worker.terminate());
  }

  #pair(twin, terms) {
    return {
      original: this.#files['film-original'], rewrite: this.#files[`film-${twin}`],
      about: `A film with giflib 6.1.3 in C against giflib-rs, ${twin === 'published' ? '6.1.3 as published' : 'commit d713221'}`,
      terms: { ...BILLION, ...terms },
    };
  }

  async show() {
    const [root, twin] = [this.#root, this.#twin];
    for (const button of root.querySelectorAll('[data-twin]')) button.setAttribute('aria-pressed', button.dataset.twin === twin);
    $('.twin-name', root).textContent = twin === 'published' ? 'giflib-rs 6.1.3, in Rust' : 'giflib-rs corrected, in Rust';
    const busy = 'Your browser is running a billion steps…';
    this.#world.coupon.wait(busy);
    if (!this.#duels[twin]) $('.strip-news', root).textContent = busy;
    const started = performance.now();
    this.#duels[twin] ??= this.#work('judge', twin).then((duel) => ({ ...duel, seconds: (performance.now() - started) / 1000 }));
    const duel = await this.#duels[twin].catch((error) => {
      delete this.#duels[twin];
      $('.strip-news', root).textContent = `Sorry: ${error.message}.`;
    });
    // Somebody chose the other one in the meantime.
    if (!duel || this.#twin !== twin) return;
    this.#draw(duel);
    const { verdict, difference, large, long } = duel;
    this.#world.coupon.fill({
      pair: this.#pair(twin), input: this.#film, verdict, difference, large, long, runs: () => this.#work('runs', twin),
    });
  }

  #draw({ original, rewrite, seconds }) {
    const root = this.#root;
    const films = [readFilm(original), readFilm(rewrite)];
    root.querySelectorAll('.screen canvas').forEach((canvas, side) => {
      const { width, height, last } = films[side];
      const image = new ImageData(width, height);
      last.forEach((colour, i) => image.data.set([...(COLOURS[colour] ?? COLOURS[1]), 255], i * 4));
      [canvas.width, canvas.height] = [width, height];
      canvas.getContext('2d').putImageData(image, 0, 0);
    });
    $('[data-steps="0"]', root).textContent = `${count(original.steps)} steps`;
    $('[data-steps="1"]', root).textContent = `${count(rewrite.steps)} steps`;
    const differs = films[0].sums.map((sum, i) => sum !== films[1].sums[i]);
    $('.strip', root).replaceChildren(...differs.map((odd) => el('i', { class: odd ? 'is-odd' : '' })));
    const odd = differs.filter(Boolean).length;
    $('.strip-news', root).replaceChildren(
      el('b', {}, odd ? `${odd} of the ${differs.length} pictures differ.` : `All ${differs.length} pictures are the same.`),
      ` ${count(original.steps + rewrite.steps)} steps, run here in ${seconds.toFixed(1)} s. Above, the last one.`,
    );
  }

  #say(...news) {
    $('.lie-news', this.#root).replaceChildren(...news);
  }

  #button(text, busy) {
    Object.assign($('.lie', this.#root), { textContent: text, disabled: busy });
  }

  /** Plays somebody who claims that the corrected rewrite differs too, then checks what they said. */
  async #lie() {
    const root = this.#root;
    const [theirs, ours] = root.querySelectorAll('.sheets figure');
    this.#button('Listening to the liar…', true);
    $('.lie-result', root).replaceChildren();
    for (const svg of root.querySelectorAll('.sheets svg')) svg.replaceChildren();
    try {
      const { purse } = this.#world;
      const lie = await purse.lie(this.#pair('fixed', { contest_window: PATIENCE }), this.#film, () => this.#work('runs', 'fixed'), (progress) => {
        const news = {
          'opening-pact': 'The client and the author agree on the corrected rewrite…',
          committing: 'The liar seals a claim…',
          opening: `The liar opens it, and puts down ${BOND / ONE} XLM…`,
          opened: 'The liar starts to list what the machine looked like after each slice…',
          listed: `${count(progress.listed)} of ${count(progress.of)} fingerprints are on the ledger…`,
          answered: 'The claim is complete. Reading it back from the ledger…',
        }[progress.stage];
        if (news) this.#say(news);
      });
      $('.sheets', root).hidden = false;
      const { input, lists } = await lie.contract.longEvidence(lie.id, lie.claim, lie.slices);
      const total = lie.slices[0] + lie.slices[1];
      const sheets = [theirs, ours].map((figure) => new Sheet(figure, total, lie.slices[0]));
      for (const record of lists.flat()) sheets[0].print(record);

      this.#say('Running the film again here, slice by slice…');
      let checked = 0;
      let last;
      const found = await this.#work('check', 'fixed', {
        lists,
        onNews: (news) => {
          for (let at = 0; at < news.length; at += RECORD, checked++) sheets[1].print(last = news.slice(at, at + RECORD));
        },
      });
      if (!found || input.length !== this.#film.length) throw new Error('nothing false was found in this claim');
      sheets.forEach((sheet, side) => circle(root.querySelectorAll('.sheets svg')[side], [sheet.box(found.slice)]));
      this.#say(`${count(found.slice)} fingerprints are true. `, el('b', {}, `No. ${count(found.slice + 1)} is false`), ': the liar says ',
        el('code', {}, short(lists.flat()[found.slice])), ', this page finds ', el('code', {}, short(last)));
      this.#caught = { ...lie, found };
      this.#button(`Have No. ${count(found.slice + 1)} replayed by the contract`, false);
    } catch (error) {
      this.#fail(error);
    }
  }

  /** Has the contract replay the slice that was found false. */
  async #expose() {
    const { found, ...lie } = this.#caught;
    this.#button('Sealing your answer…', true);
    try {
      const { value: wasFalse, cost, hash } = await this.#world.purse.expose(lie, found, ({ stage }) => {
        if (stage === 'committed') this.#button('The contract is replaying it…', true);
      });
      $('.lie-result', this.#root).replaceChildren(
        el('p', { class: `stamp ${wasFalse ? 'stamp-paid' : 'stamp-refused'}` }, wasFalse ? `Caught: ${BOND / ONE / 2n} XLM for you` : 'This one was true'),
        el('p', {}, `The contract ran this slice alone, in ${millions(cost.instructions)} network instructions, and found your fingerprint. The liar loses the ${BOND / ONE} XLM: half for you, half for whoever gets the money of this pact. `,
          el('a', { href: `${TESTNET.explorer}/tx/${hash}`, target: '_blank', rel: 'noopener' }, 'See the transaction')),
      );
      this.#caught = undefined;
      this.#button('Let somebody lie again', false);
    } catch (error) {
      this.#fail(error);
    }
  }

  #fail(error) {
    this.#caught = undefined;
    this.#button('Let somebody lie', false);
    this.#say(error.name === 'NetworkTrouble' || !navigator.onLine
      ? 'The Stellar test network does not answer. The film still runs in this page; only the liar needs the network. Try again in a moment.'
      : error.reason === 'ContestTooLate' ? 'Too late: twenty minutes have passed, and the lie stands. This is why a real pact leaves days.'
        : `Something went wrong: ${error.sentence ?? error.message}`);
  }
}
