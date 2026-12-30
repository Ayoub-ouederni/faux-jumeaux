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
import { Bench, MAX_STEP_LIMIT, isDifference } from './js/machine.mjs';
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

const film = read('tests/inputs/film.bin');
for (const [twin, expected] of [['published', 'DifferentOutput'], ['fixed', 'Same']]) {
  bench.load(program('film-original'), program(`film-${twin}`));
  const { verdict, original, rewrite } = bench.judge(film, { maxSteps: MAX_STEP_LIMIT });
  check(verdict === expected, `film-${twin} on the film, ${((original.steps + rewrite.steps) / 1e9).toFixed(2)} billion steps: ${verdict}`);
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
const byHash = new Map([...Object.keys(programs).map(program), read('tests/dearest.fj')].map((file) => [nameOf(file), file]));
const past = await Promise.all(transactions.map(async ({ tx }) => {
  const call = await chain.past(tx);
  if (!call?.successful) return call;
  if (call.method === 'duel') {
    const [original, rewrite, input, maxSteps, memoryFactor] = call.args;
    return { ...call, original: hex(original), rewrite: hex(rewrite), input, maxSteps, memoryFactor };
  }
  if (['reveal', 'long_answer', 'contest', 'long_settle', 'settle'].includes(call.method)) {
    const { original, rewrite, max_steps: maxSteps, memory_factor: memoryFactor, bond, amount, forfeited } = await contract.pact(me, call.args[0]);
    return { ...call, original, rewrite, input: call.args[3], maxSteps, memoryFactor, bond, amount, forfeited };
  }
  return call;
}));

/** Does the network say that this transaction paid these amounts to these people? */
const paid = ({ payments }, wanted) => Object.entries(wanted).every(([to, amount]) =>
  payments.filter((payment) => payment.to === to).reduce((sum, payment) => sum + payment.amount, 0n) === amount);
const total = ({ payments }) => payments.reduce((sum, { amount }) => sum + amount, 0n);
/** What each kind of call must agree with, worked out again on this computer. */
const AGAIN = {
  duel: (call, { shows }) => bench.judge(call.input, call).verdict === shows,
  reveal: (call, { shows }) => bench.judge(call.input, call).verdict === shows,
  // Both endings are ours, to the last byte.
  long_answer({ args: [, , ...endings], ...call }, { shows, input: file }) {
    const input = read(`tests/inputs/${file}`);
    const ours = bench.longRuns(input, call);
    return bench.judge(input, call).verdict === shows && ours.every(({ ending }, side) => hex(ending) === hex(endings[side]));
  },
  // The proof is what we would have sent. Half of the bond is only paid if the contract found the slice false.
  contest({ args: [, , challenger, , slice, proof], ...call }, { shows, input: file }) {
    const input = read(`tests/inputs/${file}`);
    const first = bench.longRuns(input, call)[0].records.length;
    const run = bench.trace(slice < first ? 0 : 1, input);
    for (let i = slice < first ? 0 : first; i < slice; i++) run.next();
    const reward = shows === 'FalseSlice' ? call.bond / 2n : 0n;
    return hex(run.prove()) === hex(proof) && paid(call, { [challenger]: reward }) && total(call) === reward;
  },
};
transactions.forEach((entry, i) => {
  const { what, shows, tx } = entry;
  const call = past[i] ?? {};
  const again = call.original && AGAIN[call.method];
  if (again) bench.load(byHash.get(call.original), byHash.get(call.rewrite));
  const good = call.contract === address && call.successful === !REFUSALS.has(shows) && (!again || again(call, entry))
    // Whoever is paid in the end also gets what liars left in the pact.
    && (!/settle/.test(call.method) || total(call) === call.amount + call.forfeited + (call.method === 'settle' ? 0n : call.bond));
  check(good, `${shows}: ${what}${again ? ' (judged again here)' : ''}\n         ${TESTNET.explorer}/tx/${tx}`);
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
