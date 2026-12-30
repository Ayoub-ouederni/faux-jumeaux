// Guards pacts without anybody's help: hunts for differences and claims them, checks the long claims of others and
// contests the false ones, and collects what it has won.
import { Hunter, guesses } from '../js/hunter.mjs';
import { XLM } from '../js/stellar.mjs';
import { account } from './accounts.mjs';
import { benchFor, chain, collect, contractFor, programsOf, readPact, submit, tell, units, verify } from './pacts.mjs';
import { describe, need, readInput } from './programs.mjs';

/** What it listens to, and how many topics each has. */
const NEWS = { pact_accepted: 1, long_answered: 2 };
/** Milliseconds of hunting between two looks at the network, shared by all pacts. */
const ROUND = 5_000;
/** Pacts hunted at the same time: each takes 40 MB of memory. */
const AT_ONCE = 12;
/** Milliseconds of hunting in a pact before it leaves its place to one that waits. */
const TURN = 20_000;

const count = (number) => number.toLocaleString('en-US');
const many = (number, thing) => `${count(number)} ${thing}${number === 1 ? '' : 's'}`;
const longName = (id, claim) => `long claim ${claim} on pact ${id}`;
const pause = (milliseconds) => new Promise((resolve) => setTimeout(resolve, milliseconds));

export async function watch(words, options) {
  const minutes = Number(options.minutes ?? Infinity);
  need(minutes > 0, `--minutes ${options.minutes}: this is not a duration.`);
  const only = words.map(readPact);
  const examples = (options.example ?? []).map(readInput);
  const contract = contractFor(options);
  const me = await account(options.as ?? 'hunter', chain);
  const purse = () => chain.balance(XLM, me.publicKey());
  const before = await purse();
  const guard = new Guard(contract, me, examples);
  const until = Date.now() + minutes * 60_000;
  const which = only.length ? `${only.length === 1 ? 'pact' : 'pacts'} ${only.join(', ')}` : 'every pact';
  console.log(`  Watching ${which}${minutes < Infinity ? ` for ${many(minutes, 'minute')}` : '. Press Ctrl+C to stop'}.`);

  only.forEach((id) => guard.meet(id));
  let cursor;
  let said = Date.now();
  while (Date.now() < until) {
    try {
      const news = await chain.events(contract.id, NEWS, cursor);
      cursor = news.cursor;
      for (const { name, topics: [id, claim] } of news.events) {
        if (only.length && !only.includes(id)) continue;
        if (name === 'long_answered') guard.check(id, claim);
        else guard.meet(id);
      }
    } catch (error) {
      if (error.name !== 'NetworkTrouble') throw error;
      console.log(`  ${error.message}. Trying again.`);
    }
    await guard.hunt(ROUND);
    if (Date.now() > said + 60_000 && Date.now() < until) {
      said = Date.now();
      console.log(`  ${guard}`);
    }
  }
  if (guard.busy) console.log(`  Time is up. Finishing what is under way: ${guard.busy}.`);
  await guard.finish();
  const gain = await purse() - before;
  console.log(`\n  ${guard}\n  The purse of this account: ${gain < 0n ? '' : '+'}${units(gain)} XLM, fees included.\n`);
}

class Guard {
  #contract;
  #me;
  #examples;
  /** Every pact and long claim ever met, to look at each only once. */
  #met = new Set();
  /** Pacts that wait for a place, with what an earlier turn has learned: `{ id, terms, programs, examples }`. */
  #waiting = [];
  /** Pacts being hunted: the same, with a hunter. */
  #hunts = [];
  /** What goes on beside the hunt, by name: claims that wait for their ledger, checks. */
  #work = new Map();
  #trouble;
  #tries = 0;

  constructor(contract, me, examples) {
    this.#contract = contract;
    this.#me = me;
    this.#examples = examples;
  }

  get busy() {
    return [...this.#work.keys()].join(', ');
  }

  toString() {
    const open = this.#hunts.length + this.#waiting.length;
    return `${many(this.#tries, 'input')} tried. No difference yet in ${many(open, 'open pact')}.`;
  }

  /** Does something beside the hunt. A refusal of the contract is news, not the end: somebody else was faster. */
  #beside(name, work) {
    const done = work()
      .catch((error) => {
        if (error.reason || error.name === 'NetworkTrouble') tell(`${name}: ${error.message}`);
        else this.#trouble ??= error;
      })
      .finally(() => this.#work.delete(name));
    this.#work.set(name, done);
  }

  /** Waits for the end of all that goes on beside the hunt. */
  async finish() {
    while (this.#work.size) await Promise.all(this.#work.values());
    if (this.#trouble) throw this.#trouble;
  }

  #first(name) {
    if (this.#met.has(name)) return false;
    this.#met.add(name);
    return true;
  }

  /** Looks at a pact, and lines it up for the hunt if there is still something to win. */
  meet(id) {
    if (!this.#first(`${id}`)) return;
    this.#beside(`pact ${id}`, async () => {
      const terms = await this.#contract.pact(this.#me.publicKey(), id);
      if (terms.status !== 'Open' || terms.claim_until <= await chain.ledger()) return;
      const programs = await programsOf(this.#contract, terms);
      this.#waiting.push({ id, terms, programs, examples: [...this.#examples, ...guesses(programs)] });
      tell(`pact ${id}: ${terms.about}. ${units((terms.amount * BigInt(terms.hunter_share)) / 10_000n)} to win`);
    });
  }

  /** Gives the free places to those that wait. */
  async #seat() {
    while (this.#waiting.length && this.#hunts.length < AT_ONCE) {
      const pact = this.#waiting.shift();
      const bench = await benchFor(this.#contract, pact.terms, pact.programs);
      const [seed] = crypto.getRandomValues(new Uint32Array(1));
      this.#hunts.push({ ...pact, bench, hunter: new Hunter(bench, pact.examples, seed), spent: 0 });
    }
  }

  /** Hunts in every pact that has a place, for a while. */
  async hunt(milliseconds) {
    if (this.#trouble) throw this.#trouble;
    await this.#seat();
    if (!this.#hunts.length) return pause(milliseconds);
    const each = Math.max(50, milliseconds / this.#hunts.length);
    for (const hunt of [...this.#hunts]) {
      const { id, hunter } = hunt;
      const start = performance.now();
      const before = hunter.tries;
      let find = null;
      while (!find && performance.now() < start + each) find = hunter.hunt(20);
      this.#tries += hunter.tries - before;
      hunt.spent += performance.now() - start;
      if (find) {
        this.#leave(hunt);
        this.#beside(`the claim on pact ${id}`, () => this.#claim(hunt, find));
      } else if (this.#waiting.length && hunt.spent > TURN) {
        this.#leave(hunt);
        const { terms, programs, examples } = hunt;
        this.#waiting.push({ id, terms, programs, examples: [...examples, ...hunter.learned] });
      }
      // Lets the claims under way go on.
      await pause(0);
    }
    return undefined;
  }

  #leave(hunt) {
    this.#hunts.splice(this.#hunts.indexOf(hunt), 1);
  }

  async #claim({ id, terms, bench, hunter }, find) {
    const input = hunter.shrink(find);
    tell(`pact ${id}: a difference after ${many(hunter.tries, 'input')}, on ${describe(input)}`);
    const { report, claim } = await submit(this.#contract, this.#me, id, terms, bench, input);
    tell(`pact ${id}: ${report.verdict}${claim ? ', to be paid if nobody proves it false' : ''}`);
    if (report.difference) await collect(this.#contract, this.#me, id, claim, (earlier) => this.#first(longName(id, earlier)));
  }

  /** Runs what somebody else says in a long claim, and contests it if it is false. */
  check(id, claim) {
    const name = longName(id, claim);
    if (!this.#first(name)) return;
    this.#beside(name, async () => {
      const me = this.#me.publicKey();
      const long = await this.#contract.longClaim(me, id, claim);
      if (long.stage !== 'Answered' || long.hunter === me || long.contestUntil < await chain.ledger()) return;
      const terms = await this.#contract.pact(me, id);
      await verify(this.#contract, this.#me, id, claim, terms, long, await benchFor(this.#contract, terms));
    });
  }
}
