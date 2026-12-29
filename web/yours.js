// Page 6: two programs brought by the visitor, or the example of template/.
import { readImage } from '../js/image.mjs';
import { Bench, firstDifference } from '../js/machine.mjs';
import { hex, nameOf } from '../js/stellar.mjs';
import { $, count, duration, el } from './dom.js';
import { VERDICTS } from './coupon.js';

const encode = (text) => new TextEncoder().encode(text);

export class YoursPage {
  #root;
  #wasm;
  #coupon;
  #purse;
  #bench;
  #programs;
  #names = ['template/original.c', 'template/rewrite.c'];
  #input = encode('1h30m15s');
  #worker;

  constructor(root, { files, wasm, coupon, purse }) {
    this.#root = root;
    this.#wasm = wasm;
    this.#coupon = coupon;
    this.#purse = purse;
    this.#programs = [files['template-original'], files['template-rewrite']];
    this.#listen();
  }

  #listen() {
    const root = this.#root;
    root.querySelectorAll('.slot input').forEach((chooser, side) => {
      chooser.addEventListener('change', async () => {
        const [file] = chooser.files;
        if (!file) return;
        const bytes = new Uint8Array(await file.arrayBuffer());
        try {
          readImage(bytes);
        } catch (error) {
          this.#say(`${file.name}: ${error.message}. Compile it with "node fj.mjs build".`);
          return;
        }
        this.#stop();
        this.#programs[side] = bytes;
        this.#names[side] = file.name;
        this.#bench = undefined;
        this.#say(`${file.name} is in place.`);
        await this.show();
      });
    });
    const text = $('#your-input', root);
    text.addEventListener('input', () => {
      this.#input = encode(text.value);
      this.show({ keepText: true });
    });
    $('#your-input-file', root).addEventListener('change', async ({ target }) => {
      if (!target.files[0]) return;
      this.#input = new Uint8Array(await target.files[0].arrayBuffer());
      await this.show();
    });
    $('.hunt', root).addEventListener('click', () => (this.#worker ? this.#stop('Called back.') : this.#hunt()));
  }

  #say(text) {
    $('.hunt-news', this.#root).textContent = text;
  }

  async show({ keepText = false } = {}) {
    const root = this.#root;
    if (!this.#bench) {
      this.#bench = await Bench.create(this.#wasm);
      this.#bench.load(...this.#programs);
    }
    const input = this.#input;
    const bench = this.#bench;
    const { verdict, difference, original, rewrite, large, long } = bench.judge(input);
    const printable = input.every((byte) => byte >= 32 && byte < 127);
    if (!keepText) $('#your-input', root).value = printable ? String.fromCharCode(...input) : '';
    $('#your-input', root).placeholder = printable ? '' : `${count(input.length)} bytes: ${hex(input.subarray(0, 12)).match(/../g)?.join(' ')}…`;

    const at = firstDifference(original.output, rewrite.output);
    root.querySelectorAll('.slot').forEach((slot, side) => {
      $('.slot-name', slot).textContent = this.#names[side];
      $('.slot-hash', slot).textContent = nameOf(this.#programs[side]);
      const { output, exitCode, steps } = side ? rewrite : original;
      $('.slot-output', slot).replaceChildren(...describe(output, difference && side ? at : -1));
      $('.slot-steps', slot).textContent = `exit code ${exitCode | 0}, ${count(steps)} steps`;
    });
    const [title, sentence] = VERDICTS[verdict];
    $('.your-verdict', root).replaceChildren(el('b', {}, `${title}. `), sentence);
    $('.your-verdict', root).classList.toggle('is-hot', difference);
    this.#coupon.fill({ pair: this.#pair(), input, verdict, difference, large, long, runs: async () => bench.longRuns(input) });
  }

  #pair() {
    return { original: this.#programs[0], rewrite: this.#programs[1], about: `${this.#names[0]} against ${this.#names[1]}` };
  }

  #hunt() {
    $('.hunt', this.#root).textContent = 'Call the hunter back';
    this.#purse.pact(this.#pair()).catch(() => {});
    this.#worker = new Worker(new URL('./hunter-worker.js', import.meta.url), { type: 'module' });
    this.#worker.onmessage = ({ data: { find, tries, seconds } }) => {
      if (!find) {
        this.#say(`${count(tries)} inputs tried in ${duration(seconds)}. Nothing yet.`);
        return;
      }
      this.#stop();
      this.#input = find;
      this.show();
      this.#say(`Found after ${count(tries)} tries, in ${duration(seconds)}.`);
    };
    this.#worker.onerror = () => this.#stop('The hunter cannot run in this browser.');
    this.#worker.postMessage({
      wasm: this.#wasm, original: this.#programs[0], rewrite: this.#programs[1],
      examples: [this.#input], seed: crypto.getRandomValues(new Uint32Array(1))[0],
    });
  }

  #stop(news) {
    this.#worker?.terminate();
    this.#worker = undefined;
    $('.hunt', this.#root).textContent = 'Send out the hunter';
    if (news) this.#say(news);
  }
}

/** The output as numbers in base 16, with the first difference marked. */
function describe(output, at) {
  if (!output.length) return [at === 0 ? el('mark', {}, 'nothing') : 'nothing'];
  const bytes = hex(output.subarray(0, 24)).match(/../g);
  const parts = bytes.flatMap((byte, i) => [i === at ? el('mark', {}, byte) : byte, ' ']);
  if (output.length > 24) parts.push(`… ${count(output.length)} bytes`);
  else if (output.length === 4) parts.push(` = ${new DataView(output.buffer, output.byteOffset).getInt32(0, true)}`);
  return parts;
}
