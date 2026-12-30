// Page 2: ten rewrites of cJSON repeat after the original, and two that nobody tells apart from theirs.
import { Hunter } from '../js/hunter.mjs';
import { REAL_TWINS, SUSPECTS, readAnswer } from '../js/lineup.mjs';
import { Bench, isDifference } from '../js/machine.mjs';
import { jsonText } from '../js/makers.mjs';
import { TESTNET } from '../js/stellar.mjs';
import { $, calm, count, duration, el } from './dom.js';
import { portrait } from './portrait.js';

const TEXTS = ['{"name":"Ada","born":1815}', '"中"', '01', '1e400', 'nulé', '1e', '+1', '[8,]'];

/** Each one looks like the original, but for one thing. */
const LOOKS = [
  { neck: 'tie' }, { cheek: 'mole' }, { eyebrow: 'raised' }, { hat: 'top' }, { eyes: 'monocle' },
  { moustache: 'drooping' }, { eyes: 'winking' }, { mouth: 'pipe' }, { chin: 'goatee' }, { cheek: 'plaster' },
];

const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const encode = (text) => new TextEncoder().encode(text);

/* Line ends and other invisible characters are shown by their symbols, which a visitor may also type. */
const visible = (text) => text.replace(/[\0-\x1f]/g, (c) => String.fromCharCode(0x2400 + c.charCodeAt(0)));
const invisible = (text) => text.replace(/[\u2400-\u241f]/g, (c) => String.fromCharCode(c.charCodeAt(0) - 0x2400));

export class LineupPage {
  #root;
  #world;
  #bench;
  #files;
  #cards;
  #text = TEXTS[0];
  #chosen = -1;
  /** While the hunter is out. */
  #hunt;
  #questioning;

  constructor(root, world) {
    this.#root = root;
    this.#world = world;
    this.ready = this.#prepare();
  }

  async #prepare() {
    const { wasm, programs, evidence } = this.#world;
    const root = this.#root;
    this.#cards = SUSPECTS.map((suspect, i) => this.#card(suspect, i, evidence.find(({ program }) => program === suspect.program)));
    $('.wall', root).append(...this.#cards.map(({ card }) => card));
    $('.original-face', root).innerHTML = portrait();
    $('.samples', root).append(...TEXTS.map((text) =>
      el('button', { type: 'button', 'data-text': text, onclick: () => this.#read(text) }, text)));
    const field = $('.read-out', root);
    field.addEventListener('input', () => this.#read(invisible(field.value), { typing: true }));
    $('.hunt', root).addEventListener('click', () => (this.#hunt ? this.#callBack('Called back.') : this.#sendOut()));
    $('.real-twins', root).append(...REAL_TWINS.map((pair) => this.#pairCard(pair, evidence.find(({ program }) => program === pair.program))));

    const names = [...new Set(SUSPECTS.flatMap(({ original, program }) => [original, program]))];
    [this.#bench, this.#files] = await Promise.all([Bench.create(wasm), programs(names)]);
  }

  show() {
    this.#read(this.#text);
  }

  #card({ name, note, full }, i, proof) {
    const said = el('span', { class: 'said' });
    const caught = el('span', { class: 'caught' });
    const face = el('span', { class: 'mug' });
    face.innerHTML = portrait(LOOKS[i]);
    face.append(el('span', { class: 'placard' }, String(i + 1)));
    const button = el('button', { type: 'button', class: 'suspect', 'aria-pressed': 'false', onclick: () => this.#choose(i) },
      face, el('b', { class: 'suspect-name' }, name), el('span', { class: 'suspect-note' }, note), said, caught);
    const card = el('li', {}, button, proof && el('a', {
      class: 'proof', href: `${TESTNET.explorer}/tx/${proof.tx}`, target: '_blank', rel: 'noopener',
      'aria-label': `Number ${i + 1}, ${full}. See the transaction that paid for a difference`,
    }, 'paid on the ledger'));
    return { card, button, said, caught, find: undefined };
  }

  #duel(i, input) {
    this.#bench.load(this.#files['json-original'], this.#files[SUSPECTS[i].program]);
    return this.#bench.judge(input);
  }

  /** Reads a text to everybody, and shows what each one answers. */
  #read(text, { typing = false, hunting = false } = {}) {
    if (!hunting) this.#callBack();
    this.#text = text;
    const root = this.#root;
    if (!typing) $('.read-out', root).value = visible(text);
    for (const button of root.querySelectorAll('[data-text]')) button.setAttribute('aria-pressed', button.dataset.text === text);

    const input = encode(text);
    const duels = SUSPECTS.map((_, i) => this.#duel(i, input));
    const [{ original, verdict }] = duels;
    const silent = { OutOfScope: 'is not asked: both sides left this out', OriginalOutOfMemory: 'runs out of memory', OriginalCrashed: 'crashes', OriginalTooLong: 'takes too long' }[verdict];
    $('.original-said', root).textContent = visible(readAnswer(original, silent));
    duels.forEach((duel, i) => {
      const { button, said } = this.#cards[i];
      said.textContent = !duel.difference ? (silent ? '' : 'same')
        : visible(readAnswer(duel.rewrite, { RewriteCrashed: 'crashes', RewriteTooSlow: 'is far too slow' }[duel.verdict]));
      button.classList.toggle('is-out', duel.difference);
    });
    const out = duels.filter(({ difference }) => difference).length;
    if (!hunting) {
      this.#say(silent ? `The original ${silent}.` : out ? `${out === 1 ? 'One suspect answers' : `${out} suspects answer`} something else.` : 'Everybody agrees with the original.');
      // Whoever was chosen stays chosen, unless only others differ.
      const first = duels.findIndex(({ difference }) => difference);
      if (this.#chosen < 0 || (first >= 0 && !duels[this.#chosen].difference)) this.#chosen = Math.max(first, 0);
      this.#point(duels[this.#chosen], input);
    }
    return duels;
  }

  /** Puts one suspect on the coupon. */
  #point({ verdict, difference, large }, input) {
    const { full, original, program } = SUSPECTS[this.#chosen];
    this.#cards.forEach(({ button }, i) => button.setAttribute('aria-pressed', i === this.#chosen));
    this.#world.coupon.fill({
      pair: { original: this.#files[original], rewrite: this.#files[program], about: `cJSON 1.7.19 against its rewrite in Rust: ${full}` },
      input, verdict, difference, large, against: `Number ${this.#chosen + 1}: ${full}`, text: visible(this.#text),
    });
  }

  /** A click on a suspect: back to the text that separates them from the original, if there is one. */
  #choose(i) {
    this.#chosen = i;
    const { find } = this.#cards[i];
    const differs = this.#duel(i, encode(this.#text)).difference;
    this.#read(!differs && find ? find : this.#text);
  }

  #say(text) {
    $('.hunt-news', this.#root).textContent = text;
  }

  /** Reads one random text after the other, until everybody has stepped forward. */
  async #sendOut() {
    const hunt = { texts: 0, started: performance.now() };
    this.#hunt = hunt;
    $('.hunt', this.#root).textContent = 'Call the hunter back';
    this.#cards.forEach((card) => this.#mark(card));
    // It only makes texts: the duels are below, with one suspect after the other on the same bench.
    const maker = new Hunter(this.#bench, jsonText, crypto.getRandomValues(new Uint32Array(1))[0]);
    let left = SUSPECTS.length;
    while (this.#hunt === hunt && left && hunt.texts < 20_000) {
      // Slowly at first, so that one can follow.
      for (let texts = 1 + (hunt.texts >> 5); texts > 0 && left; texts--) {
        const input = maker.next();
        hunt.texts++;
        const show = texts === 1;
        const duels = show ? this.#read(new TextDecoder().decode(input), { hunting: true }) : [];
        this.#cards.forEach((card, i) => {
          if (card.find !== undefined) return;
          const verdict = duels[i]?.verdict ?? this.#duel(i, input).verdict;
          if (!isDifference(verdict)) return;
          this.#bench.load(this.#files['json-original'], this.#files[SUSPECTS[i].program]);
          this.#mark(card, new TextDecoder().decode(new Hunter(this.#bench, jsonText).shrink(input)));
          left--;
        });
      }
      this.#say(`${count(hunt.texts)} texts read out. ${SUSPECTS.length - left} of ${SUSPECTS.length} have answered something else.`);
      await wait(calm() ? 0 : 130);
    }
    if (this.#hunt !== hunt) return;
    this.#callBack();
    this.#read(this.#cards.find(({ find }) => find !== undefined)?.find ?? this.#text);
    this.#say(left ? `${count(hunt.texts)} texts read out, and ${left} still hold.`
      : `${count(hunt.texts)} texts at random were enough: all ten have answered something else. Choose one, and claim.`);
  }

  /** Notes on a card the text that separates its suspect from the original. */
  #mark(card, find) {
    card.find = find;
    card.caught.replaceChildren(...(find === undefined ? [] : ['differs on ', el('code', {}, visible(find))]));
  }

  #callBack(news) {
    this.#hunt = undefined;
    $('.hunt', this.#root).textContent = 'Send out the hunter';
    if (news) this.#say(news);
  }

  /** Two programs nobody has told apart: the hunter comes back with nothing. */
  #pairCard(pair, proof) {
    const { name, rewrite, does, source, make, original, program, text } = pair;
    const faces = [0, 1].map(() => {
      const face = el('span', { class: 'mug' });
      face.innerHTML = portrait();
      return face;
    });
    const news = el('p', { class: 'pair-news', 'aria-live': 'polite' }, 'Not questioned yet.');
    const button = el('button', { type: 'button', class: 'question' }, 'Question them');
    let worker;
    const stop = () => {
      worker?.terminate();
      worker = undefined;
      button.textContent = 'Question them again';
    };
    button.addEventListener('click', async () => {
      if (worker) return stop();
      this.#questioning?.();
      this.#questioning = stop;
      button.textContent = 'That will do';
      const files = await this.#world.programs([original, program]);
      const input = encode(text);
      this.#world.coupon.fill({
        pair: { original: files[original], rewrite: files[program], about: `${name} against ${rewrite}` },
        input, verdict: 'Same', difference: false, against: `${name} and ${rewrite}`, text: visible(text),
      });
      this.#cards.forEach((card) => card.button.setAttribute('aria-pressed', 'false'));
      worker = new Worker(new URL('./hunter-worker.js', import.meta.url), { type: 'module' });
      worker.onmessage = ({ data: { find, tries, seconds } }) => {
        news.textContent = find ? `A difference, after ${count(tries)} inputs! Please tell us.`
          : `${count(tries)} inputs in ${duration(seconds)}: the same answer every time.`;
        if (find) stop();
      };
      worker.onerror = () => {
        stop();
        news.textContent = 'The hunter cannot run in this browser.';
      };
      worker.postMessage({
        wasm: this.#world.wasm, original: files[original], rewrite: files[program], make, seed: crypto.getRandomValues(new Uint32Array(1))[0],
      });
      return undefined;
    });
    return el('div', { class: 'real-pair' }, el('div', { class: 'faces' }, ...faces),
      el('div', {}, el('h4', {}, `${name} and `, el('a', { href: source, target: '_blank', rel: 'noopener' }, rewrite)),
        el('p', {}, `${does[0].toUpperCase()}${does.slice(1)}.`), news, button,
        proof && el('a', { class: 'proof', href: `${TESTNET.explorer}/tx/${proof.tx}`, target: '_blank', rel: 'noopener' }, 'author paid on the ledger')));
  }
}
