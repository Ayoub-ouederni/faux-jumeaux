// The commands that talk to the contract.
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';

import { Bench } from '../js/machine.mjs';
import { publishAll } from '../js/setup.mjs';
import { BILLION, Chain, FauxJumeaux, LEDGER_SECONDS, ONE, StrKey, TESTNET, XLM, nameOf } from '../js/stellar.mjs';
import { account, known } from './accounts.mjs';
import { describe, facts, need, readInput, readProgram } from './programs.mjs';

const DAY = (24 * 3600) / LEDGER_SECONDS;
const MAX_STEPS = 10_000_000;
export const chain = new Chain();
const count = (number) => number.toLocaleString('en-US');
/** A number of ledgers, in time. */
const span = (ledgers) => (ledgers < 24 ? `${ledgers * LEDGER_SECONDS} seconds` : `${Math.ceil((ledgers * LEDGER_SECONDS) / 60)} minutes`);
export const units = (amount) => (Number(amount) / Number(ONE)).toLocaleString('en-US', { maximumFractionDigits: 7 });
/** What was sent, for `--json`. */
export const sent = [];
export const tell = (what, { hash } = {}) => {
  if (hash) sent.push({ what, link: `${TESTNET.explorer}/tx/${hash}` });
  console.log(`  ${what}${hash ? `\n      ${TESTNET.explorer}/tx/${hash}` : ''}`);
};

/**
 * What moves money can be prepared first: `--dry` says what would be sent, and stops. `--plan` then takes the
 * fingerprint of what was shown, and refuses to send anything else. Returns the plan if this is where it ends.
 */
function announce(message, exact, { dry, plan }) {
  const fingerprint = createHash('sha256').update(JSON.stringify([message, exact])).digest('hex');
  need(!plan || plan === fingerprint, 'Something has changed since this was shown: nothing was sent. Start again.');
  if (!dry) return null;
  console.log(`\n${message.replace(/^/gm, '  ')}\n\n  Nothing was sent.\n`);
  return { message, fingerprint };
}

/** An address, with its name if it is a test account of this computer. */
function whose(address) {
  const [name] = Object.entries(known()).find(([, one]) => one === address) ?? [];
  return name ? `the test account "${name}" of this computer (${address.slice(0, 6)}…${address.slice(-4)})` : address;
}
const mine = (name) => (known()[name] ? whose(known()[name]) : `a new test account of this computer, "${name}"`);
const daysOf = (days) => `${days} ${Number(days) === 1 ? 'day' : 'days'}`;
const currency = (token) => (token === XLM ? 'test XLM' : `of the token ${token}`);

export function contractFor({ contract }) {
  if (contract) need(StrKey.isValidContract(contract), `--contract ${contract}: this is not the address of a contract.`);
  const record = JSON.parse(readFileSync(new URL('../deployments/testnet.json', import.meta.url), 'utf8'));
  return new FauxJumeaux(contract ?? record.contract, chain);
}

export function readPact(word) {
  need(/^[1-9]\d*$/.test(word ?? ''), 'Which pact? Give its number.');
  return BigInt(word);
}

function readLongClaim(word) {
  need(/^[1-9]\d*$/.test(word ?? ''), 'Which long claim of this pact? Give its number.');
  return Number(word);
}

/** The two programs of a pact, read from the ledger. */
export const programsOf = (contract, { original, rewrite }) => Promise.all([original, rewrite].map((name) => contract.program(name)));

export async function benchFor(contract, terms, programs) {
  const bench = await Bench.create(readFileSync(new URL('../js/machine.wasm', import.meta.url)));
  bench.load(...programs ?? await programsOf(contract, terms));
  return bench;
}

function readNumber(word, option, low, high) {
  const number = Number(word);
  need(number >= low && number <= high, `--${option} ${word}: must be between ${low} and ${high}.`);
  return number;
}

export async function open([original, rewrite], options) {
  const programs = { [original]: readProgram(original), [rewrite]: readProgram(rewrite) };
  const { token = XLM, amount = '100', share = '50', days = '1', about = `${original} against ${rewrite}`, memory = '0', bond, contest = '1' } = options;
  need(StrKey.isValidContract(token), `--token ${token}: this is not the address of a token contract.`);
  const terms = {
    token, about, max_steps: MAX_STEPS, reveal_delay: 1, trial_window: 300,
    claim_window: Math.round(readNumber(days, 'days', 0.01, 90) * DAY),
    amount: BigInt(Math.round(readNumber(amount, 'amount', 1e-7, 1e9) * Number(ONE))),
    hunter_share: Math.round(readNumber(share, 'share', 0.01, 100) * 100),
    original: nameOf(programs[original]), rewrite: nameOf(programs[rewrite]),
    memory_factor: readNumber(memory, 'memory', 0, 1000),
    ...(bond && {
      ...BILLION,
      bond: BigInt(Math.round(readNumber(bond, 'bond', 1e-6, 1e9) * Number(ONE))),
      contest_window: Math.round(readNumber(contest, 'contest', 0.002, 7) * DAY),
    }),
  };
  if (options.author) need(StrKey.isValidEd25519PublicKey(options.author), `--author ${options.author}: this is not an address.`);

  const hunterGets = (Number(units(terms.amount).replaceAll(',', '')) * terms.hunter_share) / 10_000;
  const plan = announce(`Open a pact on the Stellar TEST network (this money is worth nothing).
Locked: ${units(terms.amount)} ${currency(token)}, from ${mine(options.as ?? 'client')}.
On: the two programs below always answer the same ("${about}").
If somebody shows a difference within ${daysOf(days)}: ${hunterGets.toLocaleString('en-US', { maximumFractionDigits: 7 })} to them, the rest back.
If nobody does: everything to the author of the rewrite, ${options.author ? `${whose(options.author)}, who must accept first` : `${mine('author')}, which accepts at once`}.${
  terms.memory_factor ? `\nA rewrite that needs over ${terms.memory_factor} times the memory counts as different.` : ''}${
  bond ? `\nLong claims are taken, with a bond of ${bond}, contested for ${daysOf(contest)}.` : ''}
Original: ${original} (${terms.original.slice(0, 16)}…)
Rewrite: ${rewrite} (${terms.rewrite.slice(0, 16)}…)`, [terms.original, terms.rewrite, options.contract ?? null], options);
  if (plan) return plan;

  const contract = contractFor(options);
  const client = await account(options.as ?? 'client', chain);
  const author = options.author ?? (await account('author', chain)).publicKey();
  const missing = [];
  for (const [name, file] of Object.entries(programs)) {
    if (!(await contract.hasProgram(client.publicKey(), nameOf(file)))) missing.push([name, file]);
  }
  await publishAll(contract, client, Object.fromEntries(missing), ({ what, ...result }) => tell(what, result));
  const proposed = await contract.propose(client, { ...terms, client: client.publicKey(), author });
  const id = proposed.value;
  tell(`pact ${id} proposed, ${units(terms.amount)} locked`, proposed);

  const [ours] = Object.entries(known()).find(([, address]) => address === author) ?? [];
  if (ours) tell(`pact ${id} accepted by "${ours}"`, await contract.accept(await account(ours, chain), id));
  else console.log(`\n  The author must now accept:  node fj.mjs accept ${id}`);
  console.log(`\n  To claim:  node fj.mjs claim ${id} INPUT\n`);
  return { pact: Number(id), accepted: Boolean(ours), author };
}

export async function accept([pact], options) {
  const id = readPact(pact);
  const [contract, name] = [contractFor(options), options.as ?? 'author'];
  if (options.dry || options.plan) {
    const { status, ...terms } = await contract.pact(undefined, id);
    need(status === 'Proposed', `Pact ${id} cannot be accepted: ${status}.`);
    need(terms.author === known()[name], `Pact ${id} waits for ${whose(terms.author)}, which is not the test account "${name}" of this computer.`);
    const plan = announce(`Accept pact ${id} on the Stellar TEST network (this money is worth nothing).
It says that the two programs below always answer the same ("${terms.about}").
Locked: ${units(terms.amount)} ${currency(terms.token)}, by ${whose(terms.client)}.
From now on, whoever shows a difference within ${span(terms.claim_window)} gets ${terms.hunter_share / 100} %, and the rest goes back.
If nobody does, everything goes to ${whose(terms.author)}.
Original: ${terms.original.slice(0, 16)}…
Rewrite: ${terms.rewrite.slice(0, 16)}…`, [terms.original, terms.rewrite, contract.id], options);
    if (plan) return plan;
  }
  tell(`pact ${id} accepted`, await contract.accept(await account(name, chain), id));
  return { pact: Number(id), accepted: true };
}

export async function cancel([pact], options) {
  const id = readPact(pact);
  tell(`pact ${id} cancelled, the money is back`, await contractFor(options).cancel(await account(options.as ?? 'client', chain), id));
}

export async function release([pact], options) {
  const id = readPact(pact);
  tell(`pact ${id} released, the author is paid`, await contractFor(options).release(await account(options.as ?? 'author', chain), id));
}

export async function claim([pact, word], options) {
  const [id, input] = [readPact(pact), readInput(word)];
  const contract = contractFor(options);
  if (options.dry || options.plan) {
    const terms = await contract.pact(undefined, id);
    need(terms.status === 'Open', `Pact ${id} takes no claim: ${terms.status}.`);
    const duel = (await benchFor(contract, terms)).judge(input, { maxSteps: terms.max_steps, memoryFactor: terms.memory_factor });
    if (!duel.difference) {
      console.log(`\n  ${duel.verdict}: the contract would not pay for this input. Nothing was sent.\n`);
      return { pact: Number(id), summary: 'The contract would not pay for this input.', ...facts(duel, input) };
    }
    const plan = announce(`Claim pact ${id} on the Stellar TEST network (this money is worth nothing).
It says that two programs always answer the same ("${terms.about}").
They do not (${duel.verdict}) on the input ${describe(input)}.
If the contract finds the same: ${terms.hunter_share / 100} % of ${units(terms.amount)} ${currency(terms.token)} to ${mine(options.as ?? 'hunter')}.${
  duel.long && terms.contest_window ? `\nThis one is too long for the contract to run: ${units(terms.bond)} are put down, and lost if the claim is false.` : ''}`,
    [nameOf(input), contract.id], options);
    if (plan) return plan;
  }
  const hunter = await account(options.as ?? 'hunter', chain);
  const terms = await contract.pact(hunter.publicKey(), id);
  const before = await chain.balance(terms.token, hunter.publicKey());
  console.log(`  input ${describe(input)}`);
  const { report, claim } = await submit(contract, hunter, id, terms, await benchFor(contract, terms), input);
  console.log(`\n  ${report.verdict}${claim ? ', unless somebody proves this claim false' : ''}`);
  if (!report.difference) {
    console.log('  Nothing is paid for this input.\n');
    return { pact: Number(id), verdict: report.verdict, paid: false };
  }
  const outcome = { pact: Number(id), verdict: report.verdict };
  if (options['no-wait'] && (claim || (await contract.pact(hunter.publicKey(), id)).status === 'Found')) {
    const command = `node fj.mjs settle ${id}${claim ? ` ${claim}` : ''}`;
    console.log(`  To collect, once the earlier claims and the contests are over:  ${command}\n`);
    return { ...outcome, paid: false, to_collect_later: command };
  }
  if (claim) console.log(`  You may stop here, and collect once the contests are over:  node fj.mjs settle ${id} ${claim}
  Do it within a day of their end: after that, a claim that came later no longer waits for yours.\n`);
  await collect(contract, hunter, id, claim);
  const after = await chain.balance(terms.token, hunter.publicKey());
  console.log(`  Balance: ${units(before)} before, ${units(after)} after.\n`);
  return { ...outcome, paid: after > before, balance_before: units(before), balance_after: units(after) };
}

/**
 * Sends a claim the way its size asks for. The result has the report, and the number of the `claim` if it is a
 * long one, which is not paid before everybody had the time to contest it.
 */
export async function submit(contract, hunter, id, terms, bench, input) {
  const { max_steps: maxSteps, memory_factor: memoryFactor } = terms;
  const { verdict, difference, long } = bench.judge(input, { maxSteps, memoryFactor });
  const onProgress = ({ stage, hash, report, side, steps, trial, claim, listed, of }) => {
    const news = {
      committed: `sealed claim on the ledger, to be opened in about ${span(terms.reveal_delay)}`,
      opened: claim ? `too long for the contract to run: long claim ${claim} opened, and the bond put down`
        : `too large for one transaction: trial ${trial} opened`,
      advanced: `${side ? 'the rewrite' : 'the original'} has run ${count(steps ?? 0)} steps`,
      ruled: `the contract has ruled: ${report?.verdict}`,
      listed: `${count(listed ?? 0)} of ${count(of ?? 0)} fingerprints listed`,
      answered: 'claim complete: anybody may contest it',
    }[stage];
    if (news) tell(news, { hash });
  };
  if (!long || !terms.contest_window) return contract.claim(hunter, id, input, { onProgress });
  need(difference, `${verdict}. This input needs a long claim, which has to show a difference, and there is none.`);
  const { report, value: claim } = await contract.claimLong(hunter, id, input, bench.longRuns(input, { maxSteps }), { onProgress });
  return { report, claim };
}

/**
 * Waits for the money of a claim that has shown a difference, if it is not paid at once. `isNew` says whether an
 * earlier long claim still has to be checked.
 */
export async function collect(contract, payer, id, claim, isNew) {
  const me = payer.publicKey();
  const pact = await contract.pact(me, id);
  const earlier = new Earlier(contract, payer, id, pact, claim ?? pact.winner?.turn, isNew);
  if (claim) await settleLong(contract, payer, id, claim, pact, earlier);
  if ((await contract.pact(me, id)).status === 'Found') await settlePact(contract, payer, id, earlier);
}

async function settleLong(contract, payer, id, claim, pact, earlier) {
  const long = await contract.longClaim(payer.publicKey(), id, claim);
  need(long.stage === 'Answered' || long.stage === 'Upheld', `This long claim cannot be settled: ${long.stage}.`);
  if (long.stage === 'Answered') {
    const end = FauxJumeaux.contestsEnd(long, pact);
    const left = end + 1 - (await chain.ledger());
    if (left > 0) console.log(`  Contests end in about ${span(left)}. Waiting.`);
    for (let now = await chain.ledger(); now <= end; now = await chain.waitForLedger(Math.min(now + 3, end + 1))) {
      await earlier.check();
    }
    tell(`long claim ${claim} stands, and its bond is given back`, await contract.settleLong(payer, id, claim));
  }
}

/** Anybody may check a long claim, and has a reason to. */
export async function contest([pact, word], options) {
  const [id, claim] = [readPact(pact), readLongClaim(word)];
  const contract = contractFor(options);
  const challenger = await account(options.as ?? 'hunter', chain);
  const terms = await contract.pact(challenger.publicKey(), id);
  const long = await contract.longClaim(challenger.publicKey(), id, claim);
  need(long.stage === 'Answered', `This long claim cannot be contested: ${long.stage}.`);
  await verify(contract, challenger, id, claim, terms, long, await benchFor(contract, terms));
}

/** Runs what a long claim is about, and contests the first false fingerprint. Says whether there was one. */
export async function verify(contract, challenger, id, claim, terms, { slices }, bench) {
  const all = count(slices[0] + slices[1]);
  const { input, lists } = await contract.longEvidence(id, claim, slices);
  const found = bench.findLie(input, lists);
  if (!found) {
    tell(`pact ${id}, long claim ${claim}: all ${all} fingerprints are true, there is nothing to contest`);
    return false;
  }
  tell(`pact ${id}, long claim ${claim}: fingerprint ${count(found.slice + 1)} of ${all} is false`);
  const { value: wasFalse, ...result } = await contract.contest(challenger, id, claim, found);
  tell(wasFalse ? `the contract agrees, and pays ${units(terms.bond / 2n)}` : 'the contract does not agree', result);
  return wasFalse;
}

/** Earlier claims go first, and so do contests. This waits for them. */
export async function settle([pact, long], options) {
  const id = readPact(pact);
  const contract = contractFor(options);
  const payer = await account(options.as ?? 'hunter', chain);
  if (long === undefined) {
    const { status } = await contract.pact(payer.publicKey(), id);
    need(status === 'Found', `Nobody waits for the money of this pact: ${status}.`);
  }
  await collect(contract, payer, id, long === undefined ? undefined : readLongClaim(long));
}

async function settlePact(contract, payer, id, earlier) {
  for (let waited = false; ; waited = true) {
    try {
      tell(`pact ${id} settled, the winner is paid`, await contract.settle(payer, id));
      return;
    } catch (error) {
      if (waited && error.reason === 'AlreadyPaid') {
        console.log('  An earlier claim was true as well, and was paid first.');
        return;
      }
      if (error.reason !== 'TooEarlyToSettle') throw error;
    }
    if (!waited) console.log('  An earlier claim may still win. Waiting for it to end.');
    await earlier.check();
    await chain.waitForLedger((await chain.ledger()) + 3);
  }
}

/**
 * The long claims that come before one of ours. None of them must win with a lie: the author of the rewrite could make
 * one from another account, to take the prize back.
 */
class Earlier {
  #numbers;
  #look;

  /** `isNew` says whether a claim still has to be checked: somebody else may be at it already. */
  constructor(contract, payer, id, terms, turn = 1, isNew = () => true) {
    this.#numbers = new Set(Array.from({ length: turn - 1 }, (_, i) => i + 1));
    this.#look = (number) => this.#isDone(contract, payer, id, terms, number, isNew);
  }

  /** Looks at those that may have changed since the last time. */
  async check() {
    for (const number of this.#numbers) if (await this.#look(number)) this.#numbers.delete(number);
  }

  /** Says whether there is nothing more to do about this claim than to wait. */
  async #isDone(contract, payer, id, terms, number, isNew) {
    const me = payer.publicKey();
    try {
      const long = await contract.longClaim(me, id, number);
      const now = await chain.ledger();
      if (long.stage === 'Listing') {
        if (now <= long.listUntil) return false;
        tell(`long claim ${number} was never completed: it no longer counts`, await contract.withdrawLong(payer, id, number));
      } else if (long.stage === 'Answered' && now <= long.contestUntil && long.hunter !== me && isNew(number)) {
        await verify(contract, payer, id, number, terms, long, await benchFor(contract, terms));
      }
    } catch (error) {
      if (!error.reason) throw error;
      // Either this number is the one of a trial, or somebody else was faster.
      if (error.reason !== 'LongClaimNotFound') tell(`long claim ${number}: ${error.message}`);
    }
    return true;
  }
}

export async function show([pact], options) {
  const id = readPact(pact);
  const { status, winner, trials, forfeited, ...terms } = await contractFor(options).pact(undefined, id);
  const left = terms.claim_until - (await chain.ledger());
  console.log(`
  Pact ${id}: ${terms.about}
    status     ${status}${winner ? ` (${winner.hunter})` : ''}
    money      ${units(terms.amount)} of ${terms.token === XLM ? 'XLM' : terms.token}, ${terms.hunter_share / 100} % for the hunter${forfeited ? `, and ${units(forfeited)} left by liars for whoever is paid` : ''}
    client     ${terms.client}
    author     ${terms.author}
    original   ${terms.original}
    rewrite    ${terms.rewrite}
    claims     ${!terms.claim_until ? 'once the author has accepted' : left > 0 ? `until ledger ${terms.claim_until}, in about ${((left * LEDGER_SECONDS) / 3600).toFixed(1)} hours` : 'closed'}
    memory     ${terms.memory_factor ? `at most ${terms.memory_factor} times that of the original` : 'does not count'}
    long runs  ${terms.contest_window ? `up to ${count(terms.max_steps)} steps, with a bond of ${units(terms.bond)}, contested for ${((terms.contest_window * LEDGER_SECONDS) / 3600).toFixed(1)} hours` : 'not accepted'}
    trials     ${trials.opened} opened, ${trials.running} running
`);
  return {
    pact: Number(id), about: terms.about, status, ...(winner && { winner: winner.hunter }),
    amount: units(terms.amount), token: terms.token === XLM ? 'XLM' : terms.token, hunter_percent: terms.hunter_share / 100,
    client: terms.client, author: terms.author, original: terms.original, rewrite: terms.rewrite,
    ...(terms.claim_until ? { hours_left_to_claim: Math.max(0, Number(((left * LEDGER_SECONDS) / 3600).toFixed(1))) } : { claims: 'once the author has accepted' }),
    ...(terms.memory_factor && { memory_factor: terms.memory_factor }), max_steps: terms.max_steps, network: 'testnet',
  };
}

export async function accounts() {
  const all = Object.entries(known());
  if (!all.length) console.log('  None yet. They are made when they are needed.');
  for (const [name, address] of all) {
    console.log(`  ${name.padEnd(10)} ${address}  ${units(await chain.balance(XLM, address))} XLM`);
  }
}
