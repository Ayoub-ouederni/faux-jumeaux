// The visitor's throwaway accounts, and the pacts opened for them on the test network.
import { lieAbout } from '../js/liar.mjs';
import { PROGRAMS, install, isInstalled, publishAll } from '../js/setup.mjs';
import { Chain, FauxJumeaux, Keypair, LEDGER_SECONDS, ONE, TESTNET, XLM, nameOf } from '../js/stellar.mjs';
import { fetchBytes, short } from './dom.js';

export const PRIZE = 100n * ONE;
/** Half for whoever finds a difference, half back to the client. */
export const HUNTER_SHARE = 5_000;
export const REWARD = (PRIZE * BigInt(HUNTER_SHARE)) / 10_000n;
/** What a hunter puts down with a long claim, and the ledgers others have to contest it: here two minutes. */
export const BOND = 20n * ONE;
const CONTEST_WINDOW = 24;
const MAX_STEPS = 10_000_000;
const DAY = 17_280;

/** Three people play a pact: here the visitor is the hunter, and the page plays the two others, and a liar. */
const ROLES = ['hunter', 'client', 'author'];
const EVERYBODY = [...ROLES, 'liar'];

export class Purse extends EventTarget {
  chain = new Chain(TESTNET);
  #record;
  #accounts;
  #liar;
  /** Money that comes later: how much, and when. */
  #pending = new Set();
  #contract;
  /** Open pacts, as promises, by the names of their two programs. */
  #pacts = new Map();

  constructor(record) {
    super();
    this.#record = record;
    // Test money only: these keys are worth nothing, and are forgotten with the tab.
    this.keys = Object.fromEntries(EVERYBODY.map((role) => {
      const kept = sessionStorage.getItem(`faux-jumeaux/${role}`);
      const pair = kept ? Keypair.fromSecret(kept) : Keypair.random();
      sessionStorage.setItem(`faux-jumeaux/${role}`, pair.secret());
      return [role, pair];
    }));
  }

  get address() {
    return this.keys.hunter.publicKey();
  }

  /** Tells the page about something that happened on the network. */
  wire(what, result = {}) {
    this.dispatchEvent(new CustomEvent('wire', { detail: { what, ...result, at: new Date() } }));
  }

  async refresh() {
    const balance = await this.chain.balance(XLM, this.address);
    this.dispatchEvent(new CustomEvent('balance', { detail: balance }));
    return balance;
  }

  /** Creates the accounts, once. */
  accounts() {
    this.#accounts ??= this.#fund().catch((error) => {
      this.#accounts = undefined;
      throw error;
    });
    return this.#accounts;
  }

  async #fund() {
    await Promise.all(ROLES.map((role) => this.chain.fund(this.keys[role].publicKey())));
    this.wire(`Three accounts filled with test money. Yours is ${short(this.address)}`);
    await this.refresh();
  }

  /** The contract. If the test network was reset, puts a new copy on it. */
  contract() {
    this.#contract ??= this.#findContract().catch((error) => {
      this.#contract = undefined;
      throw error;
    });
    return this.#contract;
  }

  async #findContract() {
    await this.accounts();
    const { client } = this.keys;
    const contract = new FauxJumeaux(this.#record.contract, this.chain);
    const files = await Promise.all(PROGRAMS.map((name) => fetchBytes(`programs/built/${name}.fj`)));
    const programs = Object.fromEntries(PROGRAMS.map((name, i) => [name, files[i]]));
    if (await isInstalled(contract, client.publicKey(), programs)) return contract;
    this.wire('The contract is no longer on the test network. Putting it back, which takes a minute');
    const wasm = await fetchBytes('js/contract.wasm');
    return install(this.chain, client, { wasm, programs }, ({ what, ...result }) => this.wire(what, result));
  }

  /**
   * A pact about two programs, open for claims. Reuses the last one until somebody is paid.
   * @param {{ original: Uint8Array, rewrite: Uint8Array, about: string, terms?: object }} pair
   */
  pact(pair) {
    const key = `${nameOf(pair.original)}/${nameOf(pair.rewrite)}`;
    if (!this.#pacts.has(key)) {
      const opening = this.openPact(pair, pair.terms).catch((error) => {
        this.#pacts.delete(key);
        throw error;
      });
      this.#pacts.set(key, opening);
    }
    return this.#pacts.get(key);
  }

  forget(id) {
    for (const [key, opening] of this.#pacts) {
      opening.then((pact) => pact === id && this.#pacts.delete(key), () => {});
    }
  }

  async openPact({ original, rewrite, about }, terms = {}) {
    const contract = await this.contract();
    const { client, author } = this.keys;
    const missing = [];
    for (const file of [original, rewrite]) {
      if (!(await contract.hasProgram(client.publicKey(), nameOf(file)))) missing.push([`${short(nameOf(file))}`, file]);
    }
    await publishAll(contract, client, Object.fromEntries(missing), ({ what, ...result }) => this.wire(what, result));
    const { reveal_delay = 1 } = terms;
    const agreed = {
      client: client.publicKey(), author: author.publicKey(), token: XLM, amount: PRIZE,
      hunter_share: HUNTER_SHARE, original: nameOf(original), rewrite: nameOf(rewrite), max_steps: MAX_STEPS,
      claim_window: DAY, trial_window: 300, bond: BOND, contest_window: CONTEST_WINDOW + reveal_delay, about, ...terms, reveal_delay,
    };
    const proposed = await contract.propose(client, agreed);
    const id = proposed.value;
    this.wire(`Pact No. ${id}: the client locks ${Number(agreed.amount / ONE)} XLM`, proposed);
    this.wire(`Pact No. ${id}: the author of the rewrite accepts`, await contract.accept(author, id));
    return id;
  }

  /** Claims that two programs disagree on an input, from sealed envelope to money. */
  async claim(pair, input, onProgress) {
    onProgress({ stage: 'opening-pact' });
    const id = await this.pact(pair);
    onProgress({ stage: 'pact', pact: id });
    const contract = await this.contract();
    const result = await contract.claim(this.keys.hunter, id, input, {
      delay: 1,
      onProgress: (progress) => {
        const news = {
          committed: 'the sealed claim is on the ledger',
          opened: `too large for one transaction, trial No. ${progress.trial} opened`,
          advanced: progress.steps
            ? `${progress.side ? 'the rewrite' : 'the original'} has run ${progress.steps?.toLocaleString('en-US')} steps`
            : 'the original has answered',
          ruled: progress.report?.difference
            ? `difference proven, ${Number(REWARD / ONE)} XLM paid`
            : `claim refused: ${progress.report?.verdict}`,
        }[progress.stage];
        if (news) this.wire(`Pact No. ${id}: ${news}`, progress);
        onProgress(progress);
      },
    });
    if (result.report.difference) this.forget(id);
    await this.refresh();
    return { ...result, pact: id };
  }

  /**
   * The same for a run no trial could follow. The contract believes the visitor, unless somebody proves them
   * wrong: `collected` is the promise of what happens when the time is up.
   * @param {() => Promise<object[]>} runs computes what `Bench.longRuns` returns
   */
  async claimLong(pair, input, runs, onProgress) {
    onProgress({ stage: 'opening-pact' });
    const [id, both] = await Promise.all([this.pact(pair), runs()]);
    onProgress({ stage: 'pact', pact: id });
    const contract = await this.contract();
    const { hunter } = this.keys;
    const answered = await contract.claimLong(hunter, id, input, both, {
      delay: 1, onProgress: (progress) => this.#tellLong(id, 'you', progress, onProgress),
    });
    // Its money is taken, as far as the visitor is concerned: the next claim needs another pact.
    this.forget(id);
    await this.refresh();
    const claim = await contract.longClaim(this.address, id, answered.value);
    const end = FauxJumeaux.contestsEnd(claim, { reveal_delay: 1 });
    const seconds = Math.max(0, end + 1 - (await this.chain.ledger())) * LEDGER_SECONDS;
    const until = new Date(Date.now() + seconds * 1000);
    return { ...answered, pact: id, until, collected: this.#collect(contract, id, answered.value, end, until) };
  }

  async #collect(contract, id, claim, end, until) {
    const pending = { amount: REWARD, until };
    const tell = () => this.dispatchEvent(new CustomEvent('pending', { detail: [...this.#pending] }));
    this.#pending.add(pending);
    tell();
    try {
      await this.chain.waitForLedger(end + 1);
      return await this.#settle(contract, id, claim);
    } finally {
      this.#pending.delete(pending);
      tell();
    }
  }

  async #settle(contract, id, claim) {
    const settled = await contract.settleLong(this.keys.hunter, id, claim);
    this.wire(`Pact No. ${id}: nobody contested, ${Number(REWARD / ONE)} XLM paid and ${Number(BOND / ONE)} given back`, settled);
    await this.refresh();
    return settled;
  }

  #tellLong(id, who, progress, onProgress) {
    const news = {
      committed: 'a sealed claim is on the ledger',
      opened: `long claim No. ${progress.claim}, with ${Number(BOND / ONE)} XLM put down by ${who}`,
      listed: `${progress.listed?.toLocaleString('en-US')} of ${progress.of?.toLocaleString('en-US')} fingerprints listed`,
      answered: 'the claim is complete, and anybody may contest it',
    }[progress.stage];
    if (news) this.wire(`Pact No. ${id}: ${news}`, progress);
    onProgress(progress);
  }

  /** Has somebody else claim that two programs differ, although they do not. */
  async lie(pair, input, runs, onProgress) {
    onProgress({ stage: 'opening-pact' });
    const { liar } = this.keys;
    this.#liar ??= this.chain.fund(liar.publicKey()).catch((error) => {
      this.#liar = undefined;
      throw error;
    });
    const [id, both] = await Promise.all([this.pact(pair), runs(), this.#liar]);
    const contract = await this.contract();
    const from = Math.floor(Math.random() * both[1].records.length);
    const { value: claim } = await contract.claimLong(liar, id, input, lieAbout(both, from), {
      delay: 1, onProgress: (progress) => this.#tellLong(id, 'the liar', progress, onProgress),
    });
    return { contract, id, claim, slices: both.map(({ records }) => records.length) };
  }

  /** Contests a slice, as found by `Bench.findLie`. */
  async expose({ contract, id, claim }, found, onProgress) {
    const replayed = await contract.contest(this.keys.hunter, id, claim, found, { delay: 1, onProgress });
    this.wire(`Pact No. ${id}: the contract replayed slice ${(found.slice + 1).toLocaleString('en-US')}. ${replayed.value
      ? `It was false: ${Number(BOND / ONE) / 2} XLM paid` : 'It was true'}`, replayed);
    await this.refresh();
    return replayed;
  }
}
