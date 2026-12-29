// The commands that talk to the contract.
import { readFileSync } from 'node:fs';

import { publishAll } from '../js/setup.mjs';
import { Chain, FauxJumeaux, LEDGER_SECONDS, ONE, StrKey, TESTNET, XLM, nameOf } from '../js/stellar.mjs';
import { account, known } from './accounts.mjs';
import { describe, need, readInput, readProgram } from './programs.mjs';

const DAY = (24 * 3600) / LEDGER_SECONDS;
const MAX_STEPS = 10_000_000;
const chain = new Chain();
const units = (amount) => (Number(amount) / Number(ONE)).toLocaleString('en-US', { maximumFractionDigits: 7 });
const tell = (what, { hash } = {}) => console.log(`  ${what}${hash ? `\n      ${TESTNET.explorer}/tx/${hash}` : ''}`);

function contractFor({ contract }) {
  if (contract) need(StrKey.isValidContract(contract), `--contract ${contract}: this is not the address of a contract.`);
  const record = JSON.parse(readFileSync(new URL('../deployments/testnet.json', import.meta.url), 'utf8'));
  return new FauxJumeaux(contract ?? record.contract, chain);
}

function readPact(word) {
  need(/^[1-9]\d*$/.test(word ?? ''), 'Which pact? Give its number.');
  return BigInt(word);
}

function readNumber(word, option, low, high) {
  const number = Number(word);
  need(number >= low && number <= high, `--${option} ${word}: must be between ${low} and ${high}.`);
  return number;
}

export async function open([original, rewrite], options) {
  const programs = { [original]: readProgram(original), [rewrite]: readProgram(rewrite) };
  const { token = XLM, amount = '100', share = '50', days = '1', about = `${original} against ${rewrite}` } = options;
  need(StrKey.isValidContract(token), `--token ${token}: this is not the address of a token contract.`);
  const terms = {
    token, about, max_steps: MAX_STEPS, reveal_delay: 1, trial_window: 300,
    claim_window: Math.round(readNumber(days, 'days', 0.01, 90) * DAY),
    amount: BigInt(Math.round(readNumber(amount, 'amount', 1e-7, 1e9) * Number(ONE))),
    hunter_share: Math.round(readNumber(share, 'share', 0.01, 100) * 100),
    original: nameOf(programs[original]), rewrite: nameOf(programs[rewrite]),
  };
  if (options.author) need(StrKey.isValidEd25519PublicKey(options.author), `--author ${options.author}: this is not an address.`);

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
}

export async function accept([pact], options) {
  const id = readPact(pact);
  tell(`pact ${id} accepted`, await contractFor(options).accept(await account(options.as ?? 'author', chain), id));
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
  const hunter = await account(options.as ?? 'hunter', chain);
  const { token } = await contract.pact(hunter.publicKey(), id);
  const before = await chain.balance(token, hunter.publicKey());
  console.log(`  input ${describe(input)}`);
  const { report } = await contract.claim(hunter, id, input, {
    onProgress: ({ stage, hash, side, steps, trial }) => {
      const news = {
        committed: 'sealed claim on the ledger, waiting before opening it',
        opened: `too large for one transaction: trial ${trial} opened`,
        advanced: `${side ? 'the rewrite' : 'the original'} has run ${steps?.toLocaleString('en-US')} steps`,
        ruled: 'the contract has ruled',
      }[stage];
      if (news) tell(news, { hash });
    },
  });
  console.log(`\n  ${report.verdict}`);
  if (report.difference) {
    if ((await contract.pact(hunter.publicKey(), id)).status === 'Found') await settle([pact], options);
    console.log(`  Balance: ${units(before)} before, ${units(await chain.balance(token, hunter.publicKey()))} after.\n`);
  } else {
    console.log('  Nothing is paid for this input.\n');
  }
}

/** Earlier trials go first. This waits for them. */
export async function settle([pact], options) {
  const id = readPact(pact);
  const contract = contractFor(options);
  const payer = await account(options.as ?? 'hunter', chain);
  for (let told = false; ; told = true) {
    try {
      tell(`pact ${id} settled, the winner is paid`, await contract.settle(payer, id));
      return;
    } catch (error) {
      if (error.reason !== 'TooEarlyToSettle') throw error;
      if (!told) console.log('  An earlier trial may still win. Waiting for it to end.');
      await chain.waitForLedger((await chain.ledger()) + 3);
    }
  }
}

export async function show([pact], options) {
  const id = readPact(pact);
  const reader = await account(options.as ?? 'hunter', chain);
  const { status, winner, trials, ...terms } = await contractFor(options).pact(reader.publicKey(), id);
  const left = terms.claim_until - (await chain.ledger());
  console.log(`
  Pact ${id}: ${terms.about}
    status     ${status}${winner ? ` (${winner.hunter})` : ''}
    money      ${units(terms.amount)} of ${terms.token === XLM ? 'XLM' : terms.token}, ${terms.hunter_share / 100} % for the hunter
    client     ${terms.client}
    author     ${terms.author}
    original   ${terms.original}
    rewrite    ${terms.rewrite}
    claims     ${!terms.claim_until ? 'once the author has accepted' : left > 0 ? `until ledger ${terms.claim_until}, in about ${((left * LEDGER_SECONDS) / 3600).toFixed(1)} hours` : 'closed'}
    trials     ${trials.opened} opened, ${trials.running} running
`);
}

export async function accounts() {
  const all = Object.entries(known());
  if (!all.length) console.log('  None yet. They are made when they are needed.');
  for (const [name, address] of all) {
    console.log(`  ${name.padEnd(10)} ${address}  ${units(await chain.balance(XLM, address))} XLM`);
  }
}
