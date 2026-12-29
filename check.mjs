#!/usr/bin/env node
// Checks what the README says, without Rust and without installing anything: the processor on this
// computer, then the contract that is on the Stellar test network.
//
//   node check.mjs
import { createHash } from 'node:crypto';
import { readFileSync, readdirSync } from 'node:fs';

import { CHEATS } from './js/cheats.mjs';
import { Hunter } from './js/hunter.mjs';
import { REAL_TWINS, SUSPECTS } from './js/lineup.mjs';
import { Bench, isDifference } from './js/machine.mjs';
import * as makers from './js/makers.mjs';
import { Chain, FauxJumeaux, Keypair, LEDGER_SECONDS, TESTNET, hex, nameOf } from './js/stellar.mjs';

const read = (path) => new Uint8Array(readFileSync(new URL(path, import.meta.url)));
const json = (path) => JSON.parse(new TextDecoder().decode(read(path)));
const program = (name) => read(`programs/built/${name}.fj`);
const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex');

process.on('uncaughtException', ({ message }) => {
  console.error(`\n  Stopped here: ${message}\n`);
  process.exit(1);
});

let wrong = 0;
function check(good, what) {
  console.log(`  ${good ? 'ok   ' : 'WRONG'}  ${what}`);
  wrong += !good;
}

const DUELS = [
  ['drawing-original', 'drawing-published', 'rectangle-inside.bin', 'Same'],
  ['drawing-original', 'drawing-published', 'rectangle-overhang.bin', 'DifferentOutput'],
  ['drawing-original', 'drawing-fixed', 'rectangle-overhang.bin', 'Same'],
  ['gif-original', 'gif-published', 'treescap.gif', 'Same'],
  ['gif-original', 'gif-published', 'strange-version.gif', 'DifferentOutput'],
  ['gif-original', 'gif-fixed', 'strange-version.gif', 'Same'],
  ['gif-original', 'gif-published', 'zero-width.gif', 'OutOfScope'],
  ['gif-original', 'gif-published', 'giant.gif', 'OriginalOutOfMemory'],
];

console.log('\nOn this computer');
const sums = new TextDecoder().decode(read('programs/built/SHA256SUMS')).trim().split('\n').map((line) => line.split(/\s+/));
const compiled = readdirSync(new URL('programs/built', import.meta.url), { recursive: true }).filter((name) => name.endsWith('.fj'));
check(
  compiled.length === sums.length && sums.every(([hash, file]) => sha256(read(`programs/built/${file}`)) === hash),
  `all ${compiled.length} compiled programs match SHA256SUMS`,
);

const bench = await Bench.create(read('js/machine.wasm'));
const passed = readdirSync(new URL('programs/built/riscv-tests', import.meta.url)).filter((name) => {
  const file = read(`programs/built/riscv-tests/${name}`);
  bench.load(file, file);
  const { stop, exitCode } = bench.run(0, new Uint8Array());
  return stop === 'Exit' && exitCode === 0;
});
check(passed.length === 50, `${passed.length} of 51 official RISC-V tests pass; the other one rewrites its own code, which is forbidden here`);

check(
  SUSPECTS.every(({ original, program: rewrite, text }) => {
    bench.load(program(original), program(rewrite));
    return isDifference(bench.rule(new TextEncoder().encode(text)));
  }),
  `each of the ${SUSPECTS.length} rewrites of cJSON answers something else than cJSON on its text in js/lineup.mjs`,
);
for (const { original, program: port, name, rewrite, make } of REAL_TWINS) {
  bench.load(program(original), program(port));
  const seed = crypto.getRandomValues(new Uint32Array(1))[0];
  check(!new Hunter(bench, makers[make], seed).hunt(20_000), `${name} and ${rewrite} give the same answer to 20,000 inputs made at random (seed ${seed})`);
}

console.log('\nOn the Stellar test network');
const { contract: address, programs } = json('deployments/testnet.json');
const chain = new Chain();
const contract = new FauxJumeaux(address, chain);
const reader = Keypair.random();
await chain.fund(reader.publicKey());
const me = reader.publicKey();

check(await chain.codeOf(address) === sha256(read('js/contract.wasm')), `contract ${address}\n         runs exactly js/contract.wasm`);
const published = await Promise.all(Object.entries(programs).map(async ([name, hash]) =>
  nameOf(program(name)) === hash && contract.hasProgram(me, hash)));
check(published.every(Boolean), `its ${published.length} programs are the ones of this folder`);
const days = ((await chain.livesUntil(address) - await chain.ledger()) * LEDGER_SECONDS) / 86_400;
check(days > 7, `it stays on the ledger for ${days.toFixed(0)} days even if nobody uses it`);

const duels = await Promise.all(DUELS.map(async ([original, rewrite, file, expected]) => {
  const input = read(`tests/inputs/${file}`);
  const there = await contract.duel(me, nameOf(program(original)), nameOf(program(rewrite)), input);
  return { original, rewrite, file, expected, input, there };
}));
for (const { original, rewrite, file, expected, input, there: { report, cost } } of duels) {
  bench.load(program(original), program(rewrite));
  const here = bench.duel(input);
  const agree = report.verdict === expected && here.verdict === expected
    && ['original', 'rewrite'].every((side) => here[side].steps === report[side].steps && sha256(here[side].output) === report[side].output);
  check(agree, `${rewrite} on ${file}: ${report.verdict}, as on this computer (${(cost.instructions / 1e6).toFixed(0)} M instructions)`);
}

console.log('\nTransactions of deployments/evidence.json');
const { transactions } = json('deployments/evidence.json');
/** Refusals that cancel the transaction. Everything else is recorded by a transaction that succeeds. */
const REFUSALS = new Set(['NoSuchCommitment', 'RevealTooEarly', 'AlreadyPaid', 'TooEarlyToRelease', 'PactAlreadyAccepted']);
const byHash = new Map(Object.entries(programs).map(([name, hash]) => [hash, program(name)]));
const past = await Promise.all(transactions.map(async ({ tx }) => {
  const call = await chain.past(tx);
  if (call?.successful && call.method === 'duel') {
    const [original, rewrite, input, maxSteps] = call.args;
    return { ...call, duel: { original: hex(original), rewrite: hex(rewrite), input, maxSteps } };
  }
  if (call?.successful && call.method === 'reveal') {
    const [id, , , input] = call.args;
    const { original, rewrite, max_steps: maxSteps } = await contract.pact(me, id);
    return { ...call, duel: { original, rewrite, input, maxSteps } };
  }
  return call;
}));
transactions.forEach(({ what, shows, tx }, i) => {
  const { contract: called, successful, duel } = past[i] ?? {};
  let good = called === address && successful === !REFUSALS.has(shows);
  if (duel) {
    // The input is in the transaction: judge it again on this computer.
    bench.load(byHash.get(duel.original), byHash.get(duel.rewrite));
    good &&= bench.duel(duel.input, duel).verdict === shows;
  }
  check(good, `${shows}: ${what}${duel ? ' (judged again here)' : ''}\n         ${TESTNET.explorer}/tx/${tx}`);
});
check(CHEATS.every(({ title }) => transactions.some(({ what }) => what.endsWith(title))), `all ${CHEATS.length} cheats are there`);
const noted = (who, shown) => transactions.some(({ program: name, shows }) => name === who && shown(shows));
check(
  SUSPECTS.every(({ program: who }) => noted(who, isDifference)) && REAL_TWINS.every(({ program: who }) => noted(who, (shows) => shows === 'release')),
  `a hunter was paid for each of the ${SUSPECTS.length} rewrites of cJSON, and the authors of ${REAL_TWINS.map(({ rewrite }) => rewrite).join(' and ')} for theirs`,
);
const readme = new TextDecoder().decode(read('README.md'));
const cited = [...readme.matchAll(/\/tx\/(\w+)/g)].map(([, tx]) => tx);
const contracts = new Set(readme.match(/\bC[A-Z2-7]{55}\b/g));
check(
  cited.length > 0 && cited.every((cite) => transactions.some(({ tx }) => tx === cite)) && [...contracts].join() === address,
  `the ${cited.length} transactions and the contract cited in the README are these ones`,
);

console.log(wrong ? `\n${wrong} thing(s) are not as the README says.\n` : '\nEverything is as the README says.\n');
process.exitCode = wrong ? 1 : 0;
