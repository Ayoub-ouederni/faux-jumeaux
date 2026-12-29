// Page 5: the cheats of js/cheats.mjs, one button each.
import { CHEATS } from '../js/cheats.mjs';
import { ONE, TESTNET } from '../js/stellar.mjs';
import { VERDICTS } from './coupon.js';
import { $, el, fetchBytes, millions } from './dom.js';

export class CheatsPage {
  #purse;
  #files;
  #world;

  constructor(root, { files, purse }) {
    this.#purse = purse;
    this.#files = files;
    $('.ads', root).append(...CHEATS.map((cheat) => this.#card(cheat)));
  }

  /** Accounts, contract and pact shared by the attempts. */
  #getWorld() {
    this.#world ??= this.#prepare().catch((error) => {
      this.#world = undefined;
      throw error;
    });
    return this.#world;
  }

  async #prepare() {
    const purse = this.#purse;
    const files = { ...this.#files, giant: await fetchBytes('tests/inputs/giant.gif') };
    const pair = (original, rewrite) => ({ original: files[original], rewrite: files[rewrite], about: `${original} against ${rewrite}` });
    const contract = await purse.contract();
    // Claims wait here five minutes before they can be opened: time enough to try and cheat.
    const trap = await purse.openPact(pair('cheat-original', 'cheat-forever'), { reveal_delay: 60, amount: 10n * ONE });
    return {
      contract, files, trap, keys: purse.keys,
      other: () => purse.pact(pair('cheat-original', 'cheat-dodger')),
      claim: (original, rewrite, input) => purse.claim(pair(original, rewrite), input, () => {}),
    };
  }

  #card({ title, pitch, run }) {
    const result = el('div', { class: 'ad-result', 'aria-live': 'polite' });
    const button = el('button', { type: 'button', class: 'ad-button' }, 'Try it');
    button.addEventListener('click', async () => {
      button.disabled = true;
      button.textContent = 'Trying…';
      result.replaceChildren();
      try {
        result.replaceChildren(...describe(await run(await this.#getWorld())));
      } catch (error) {
        result.replaceChildren(el('p', {}, error.name === 'NetworkTrouble'
          ? 'The test network does not answer. Try again in a moment.'
          : `Something went wrong: ${error.message}`));
      }
      button.disabled = false;
      button.textContent = 'Try again';
    });
    return el('article', { class: 'ad' }, el('h3', {}, title), el('p', {}, pitch), button, result);
  }

  show() {}
}

function describe({ name, sentence, hash, cost, paid, bad }) {
  const verdict = VERDICTS[name]?.[1];
  const words = bad ? 'This cheat went through. Please tell us!'
    : sentence ?? `${verdict} ${paid === undefined ? '' : paid ? 'The hunter would be paid.' : 'Nobody is paid.'}`;
  return [
    el('p', { class: `stamp ${bad ? 'stamp-paid' : 'stamp-refused'}` }, name),
    el('p', {}, words, cost && paid !== undefined ? ` Ruled in ${millions(cost.instructions)} instructions.` : ''),
    el('p', {}, el('a', { href: `${TESTNET.explorer}/tx/${hash}`, target: '_blank', rel: 'noopener' }, 'See the transaction')),
  ];
}
