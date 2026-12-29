// The coupon: what the visitor cuts out to claim the money, and what the contract answers.
import { hex } from '../js/stellar.mjs';
import { $, calm, clock, count, el, millions } from './dom.js';
import { BOND, PRIZE, REWARD } from './purse.js';

const explorer = 'https://stellar.expert/explorer/testnet';
const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

/** What each verdict means for the person holding the coupon. */
export const VERDICTS = {
  Same: ['Identical', 'Both programs gave the same answer, byte for byte. Nothing to pay.'],
  DifferentOutput: ['Different', 'The two answers are not the same.'],
  RewriteCrashed: ['Different', 'The original answers, the rewrite crashes.'],
  RewriteTooSlow: ['Different', 'The rewrite needs more than four times the steps of the original.'],
  OriginalCrashed: ['No verdict', 'The original crashes on this input, so there is no right answer to compare with.'],
  OutOfScope: ['No verdict', 'Both sides agreed to leave this kind of input out.'],
  OriginalOutOfMemory: ['No verdict', 'This input fills the memory of the original. That is never a difference.'],
  RewriteOutOfMemory: ['No verdict', 'This input fills the memory of the rewrite. That is never a difference.'],
  RewriteTooHungry: ['Different', 'The rewrite needs more memory than this pact allows.'],
  OriginalTooLong: ['No verdict', 'The original needs more steps than the pact allows.'],
};

const STEPS = [
  ['pact', 'A pact is open', 'The client has locked 100 XLM.'],
  ['sealed', 'Seal it', 'Only a fingerprint goes on the ledger, so nobody can copy your claim.'],
  ['waited', 'Wait one ledger', 'About five seconds.'],
  ['ruled', 'Open it', 'The contract runs both programs on your input and rules.'],
];
/** When not even many transactions could run both programs. */
const LONG_STEPS = [
  ...STEPS.slice(0, 3),
  ['listed', 'Say what happened', `You put down ${Number(BOND) / 1e7} XLM, and list a fingerprint of the machine after each slice of the run.`],
  ['contested', 'Let others check', 'Whoever proves one of them false takes your money. If nobody does, you are paid.'],
];

export class Coupon {
  #root;
  #purse;
  #claim;
  #busy = false;

  constructor(root, purse) {
    this.#root = root;
    this.#purse = purse;
    $('.coupon-button', root).addEventListener('click', () => this.#send());
    this.#showSteps(-1);
  }

  /**
   * Fills the coupon in.
   * @param {{ pair, input: Uint8Array, verdict: string, difference: boolean, large?: boolean, long?: boolean,
   *   runs?: () => Promise<object[]>, against?: string, text?: string }} claim `long`: no trial could judge it, and
   *   `runs` computes what a long claim shows; `against`: who the claim is about; `text`: the input, if people can read it
   */
  fill(claim) {
    this.#claim = claim;
    if (this.#busy) return;
    const { input, verdict, difference, large, long, against, text } = claim;
    this.#root.dataset.state = difference ? 'promising' : 'plain';
    $('.coupon-verdict', this.#root).textContent = difference ? 'These two answers differ!'
      : verdict === 'Same' ? 'These two answers are identical.' : VERDICTS[verdict][1];
    $('.coupon-note', this.#root).hidden = !large;
    $('.coupon-note', this.#root).textContent = !long ? 'Too large for one transaction: the contract will judge it over several, in about a minute.'
      : difference ? 'Too long for the contract to run. It will take your word, for twelve minutes: until then, anybody may prove you wrong.'
        : 'Too long for the contract to run, and a long claim has to show a difference. There is none here.';
    $('.coupon-against', this.#root).hidden = !against;
    $('.coupon-against', this.#root).textContent = against ?? '';
    const bytes = hex(input).match(/../g) ?? [];
    $('.coupon-input', this.#root).textContent = text !== undefined ? text : bytes.length > 28 ? `${bytes.slice(0, 26).join(' ')} … ${count(bytes.length)} bytes` : bytes.join(' ');
    const button = $('.coupon-button', this.#root);
    // A long claim that shows no difference is refused before anything is sent.
    button.disabled = Boolean(long && !difference);
    button.textContent = difference ? 'Cut out and claim' : long ? 'Nothing to claim' : 'Claim anyway';
    this.#clearAnswer();
  }

  /** Says why there is nothing to claim yet. */
  wait(reason) {
    this.#claim = undefined;
    if (this.#busy) return;
    this.#root.dataset.state = 'plain';
    $('.coupon-verdict', this.#root).textContent = reason;
    for (const part of ['.coupon-note', '.coupon-against']) $(part, this.#root).hidden = true;
    $('.coupon-input', this.#root).textContent = '';
    $('.coupon-button', this.#root).disabled = true;
    this.#clearAnswer();
  }

  #clearAnswer() {
    $('.coupon-answer', this.#root).replaceChildren();
    this.#root.classList.remove('is-cut');
    this.#showSteps(-1);
  }

  #showSteps(done, note = '') {
    const steps = this.#claim?.long && this.#claim.difference ? LONG_STEPS : STEPS;
    $('.coupon-steps', this.#root).replaceChildren(...steps.map(([, title, text], i) =>
      el('li', { class: i < done ? 'is-done' : i === done ? 'is-running' : '' },
        el('b', {}, title), ' ', el('span', {}, i === done && note ? note : text))));
  }

  async #send() {
    if (this.#busy || !this.#claim) return;
    this.#busy = true;
    const { pair, input, long, runs } = this.#claim;
    const button = $('.coupon-button', this.#root);
    button.disabled = true;
    button.textContent = 'On its way…';
    this.#clearAnswer();
    this.#root.classList.add('is-cutting');
    if (!calm()) await wait(900);
    this.#root.classList.remove('is-cutting');
    this.#root.classList.add('is-cut');
    let turns = 0;
    try {
      const claim = (onProgress) => (long ? this.#purse.claimLong(pair, input, runs, onProgress) : this.#purse.claim(pair, input, onProgress));
      const result = await claim((progress) => {
        const { stage } = progress;
        if (stage === 'opening-pact') this.#showSteps(0, 'The client is locking 100 XLM for you to win…');
        else if (stage === 'committing') this.#showSteps(1);
        else if (stage === 'committed' || stage === 'waiting') this.#showSteps(2);
        else if (long && stage === 'opening') this.#showSteps(3, `You are putting down ${Number(BOND) / 1e7} XLM…`);
        else if (long && stage === 'listed') this.#showSteps(3, `${count(progress.listed)} of ${count(progress.of)} fingerprints are on the ledger…`);
        else if (long) return;
        else if (stage === 'revealing') this.#showSteps(3, 'The contract is running both programs…');
        else if (stage === 'opening') this.#showSteps(3, 'Too large for one transaction: opening a trial…');
        else if (stage === 'opened' || stage === 'advanced') {
          turns += 1;
          const who = progress.side === 1 ? 'the rewrite' : 'the original';
          this.#showSteps(3, `Trial, transaction ${turns}: ${who} is running${progress.steps ? `, ${count(progress.steps)} steps done` : ''}…`);
        }
      });
      if (long) this.#promise(result);
      else this.#answer(result, turns);
    } catch (error) {
      this.#fail(error);
    } finally {
      this.#busy = false;
      button.disabled = !this.#claim;
      button.textContent = 'Claim again';
    }
  }

  #answer({ report, hash, cost }, turns) {
    const [stamp, sentence] = VERDICTS[report.verdict];
    const paid = report.difference;
    const price = turns
      ? `Judged over ${turns + 1} transactions.`
      : `${report.rewrite.steps ? 'Both programs' : 'The original'} ran inside one transaction: ${millions(cost.instructions)} network instructions.`;
    $('.coupon-answer', this.#root).replaceChildren(
      el('p', { class: `stamp ${paid ? 'stamp-paid' : 'stamp-refused'}` }, paid ? `Paid ${Number(REWARD) / 1e7} XLM` : stamp === 'Identical' ? 'Refused: identical' : 'Refused: no verdict'),
      el('p', {}, sentence, ' ', paid ? `The other ${Number(PRIZE - REWARD) / 1e7} went back to the client. ` : '', price),
      el('p', {}, el('a', { href: `${explorer}/tx/${hash}`, target: '_blank', rel: 'noopener' }, 'See the transaction')),
    );
    if (this.#root.getBoundingClientRect().bottom > innerHeight) {
      $('.stamp', this.#root).scrollIntoView({ block: 'center', behavior: calm() ? 'auto' : 'smooth' });
    }
  }

  /** A long claim is on the ledger. The purse collects the money when the time is up. */
  #promise({ report, hash, until, collected }) {
    const answer = el('div', {},
      el('p', { class: 'stamp stamp-paid' }, `${Number(REWARD) / 1e7} XLM at ${clock(until)}`),
      el('p', {}, VERDICTS[report.verdict][1], ' Your claim is on the ledger. If nobody proves it false by then, this page collects the money. Leave it open, and look around.'),
      el('p', {}, el('a', { href: `${explorer}/tx/${hash}`, target: '_blank', rel: 'noopener' }, 'See the transaction')));
    $('.coupon-answer', this.#root).replaceChildren(answer);
    collected.then((settled) => {
      $('.stamp', answer).textContent = `Paid ${Number(REWARD) / 1e7} XLM`;
      $('p:nth-child(2)', answer).textContent = `Nobody proved you wrong. Your ${Number(BOND) / 1e7} XLM are back too.`;
      $('a', answer).href = `${explorer}/tx/${settled.hash}`;
    }, (error) => {
      $('p:nth-child(2)', answer).textContent = `The money could not be collected: ${error.sentence ?? error.message}`;
    });
  }

  #fail(error) {
    this.#showSteps(-1);
    this.#root.classList.remove('is-cut');
    const down = error.name === 'NetworkTrouble' || !navigator.onLine;
    $('.coupon-answer', this.#root).replaceChildren(
      el('p', { class: 'stamp stamp-refused' }, down ? 'No line' : error.reason ? 'Refused' : 'Sorry'),
      el('p', {}, down
        ? 'The Stellar test network does not answer. The programs still run in this page; only the payment needs the network. Try again in a moment.'
        : error.reason ? `${error.reason}. ${error.sentence}` : `Something went wrong: ${error.message}`),
    );
  }
}
