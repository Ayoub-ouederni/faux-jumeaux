#!/usr/bin/env node
// Plays the whole story on the Stellar test network with fresh accounts, and writes every transaction
// down in deployments/evidence.json, with what it must show, and in the README. "node check.mjs" reads
// them back.
//
//   node tools/evidence.mjs            everything
//   node tools/evidence.mjs film liar  only these scenes, and the rest stays as it was
import { execFile } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { promisify } from 'node:util';

import { CHEATS } from '../js/cheats.mjs';
import { lieAbout } from '../js/liar.mjs';
import { LINEUP, REAL_TWINS, SUSPECTS } from '../js/lineup.mjs';
import { Bench } from '../js/machine.mjs';
import { FILM, PROGRAMS, publishAll } from '../js/setup.mjs';
import { Asset, BILLION, Chain, FauxJumeaux, Keypair, ONE, Operation, REVEAL_GRACE, TESTNET, XLM, nameOf } from '../js/stellar.mjs';

const ROOT = fileURLToPath(new URL('..', import.meta.url));
const read = (path) => new Uint8Array(readFileSync(ROOT + path));
const { contract: address } = JSON.parse(readFileSync(`${ROOT}deployments/testnet.json`, 'utf8'));
const files = Object.fromEntries([...PROGRAMS, ...FILM, ...LINEUP].map((name) => [name, read(`programs/built/${name}.fj`)]));
files.giant = read('tests/inputs/giant.gif');
files.dearest = read('tests/dearest.fj');

const evidence = [];
/** `more` ties a transaction to a program the page talks about, or to a file of tests/inputs. */
function note(what, shows, { hash, cost }, more = {}) {
  evidence.push({ what, shows, tx: hash, ...(cost && { instructions: cost.instructions }), ...more });
  console.log(`${shows.padEnd(22)} ${what}\n${''.padEnd(22)} ${TESTNET.explorer}/tx/${hash}`);
}

/** A client, an author and a hunter who have never been seen before. */
async function company() {
  const chain = new Chain();
  const contract = new FauxJumeaux(address, chain);
  const keys = { client: Keypair.random(), author: Keypair.random(), hunter: Keypair.random() };
  await Promise.all(Object.values(keys).map((key) => chain.fund(key.publicKey())));
  const open = async (original, rewrite, terms = {}) => {
    const proposed = await contract.propose(keys.client, {
      client: keys.client.publicKey(), author: keys.author.publicKey(), token: XLM, amount: 100n * ONE,
      hunter_share: 5000, original: nameOf(files[original]), rewrite: nameOf(files[rewrite]),
      max_steps: 10_000_000, claim_window: 17_280, reveal_delay: 1, trial_window: 300,
      about: `${original} against ${rewrite}`, ...terms,
    });
    const accepted = await contract.accept(keys.author, proposed.value);
    return { id: proposed.value, proposed, accepted };
  };
  const claim = async (original, rewrite, input) => {
    const { id } = await open(original, rewrite);
    return { ...(await contract.claim(keys.hunter, id, input)), pact: id };
  };
  return { chain, contract, keys, files, open, claim };
}

/** A rectangle: refused inside the picture, paid when it sticks out, refused again once corrected. */
async function drawings() {
  const { contract, keys: { hunter }, open } = await company();
  const { id, proposed, accepted } = await open('drawing-original', 'drawing-published');
  note('The client locks 100 XLM on "giflib and its rewrite draw the same"', 'propose', proposed);
  note('The author of the rewrite accepts', 'accept', accepted);
  note('A rectangle inside the picture', 'Same', await contract.claim(hunter, id, read('tests/inputs/rectangle-inside.bin')));
  note('A rectangle that sticks out: 50 XLM to the hunter, 50 back to the client', 'DifferentOutput',
    await contract.claim(hunter, id, read('tests/inputs/rectangle-overhang.bin')));
  const corrected = await open('drawing-original', 'drawing-fixed');
  note('The same rectangle against the corrected rewrite', 'Same',
    await contract.claim(hunter, corrected.id, read('tests/inputs/rectangle-overhang.bin')));
}

/** GIF files: a whole decoder in one transaction, a file that separates the versions, a large picture. */
async function pictures() {
  const { contract, keys: { hunter }, open } = await company();
  const { id } = await open('gif-original', 'gif-published');
  note('A GIF of 100 by 100 pixels, decoded by both programs inside one transaction', 'Same',
    await contract.claim(hunter, id, read('tests/inputs/x-trans.gif')));
  note('A GIF of 320 by 200 pixels, judged over several transactions; this is the last', 'Same',
    await contract.claim(hunter, id, read('tests/inputs/porsche.gif')));
  note('A GIF with a strange version number', 'DifferentOutput',
    await contract.claim(hunter, id, read('tests/inputs/strange-version.gif')));
}

/** The test dollars of Circle, bought on Stellar's own exchange. The hunter cannot receive them yet. */
async function dollars() {
  const { chain, contract, keys: { client, hunter }, open } = await company();
  const usdc = new Asset('USDC', 'GBBD47IF6LWK7P7MDEVSCWR7DPUWV3NY3DTQEVFL4NAT4AQH3ZLLFLA5');
  const token = usdc.contractId(TESTNET.passphrase);
  await chain.sendClassic(client, Operation.changeTrust({ asset: usdc }), Operation.pathPaymentStrictReceive({
    sendAsset: Asset.native(), sendMax: '500', destination: client.publicKey(), destAsset: usdc, destAmount: '10', path: [],
  }));
  const { id, proposed } = await open('drawing-original', 'drawing-published', { token, amount: 10n * ONE });
  note('A pact in USDC: the client locks 10', 'propose', proposed);
  note('The hunter wins 5 USDC but has no trustline: the contract keeps them in their name', 'DifferentOutput',
    await contract.claim(hunter, id, read('tests/inputs/rectangle-overhang.bin')));
  await chain.sendClassic(hunter, Operation.changeTrust({ asset: usdc }));
  note('The hunter opens a trustline and collects the 5 USDC', 'withdraw', await contract.withdraw(hunter, token, hunter.publicKey()));
  if (await chain.balance(token, hunter.publicKey()) !== 5n * ONE) throw new Error('the hunter should have 5 USDC');
}

/** Ten rewrites of cJSON, and a text that separates each one from it. Shared out like the cheats. */
async function lineup(turn) {
  const { contract, keys: { hunter }, open } = await company();
  for (const [i, { program, original, full, text }] of SUSPECTS.entries()) {
    if (i % 3 !== turn) continue;
    const { id } = await open(original, program, { amount: 10n * ONE, about: `cJSON 1.7.19 against its rewrite in Rust: ${full}` });
    const result = await contract.claim(hunter, id, new TextEncoder().encode(text));
    note(`Line-up: cJSON and its rewrite number ${i + 1} (${full}), on ${text}`, result.report.verdict, result, { program });
  }
}

/** Two rewrites nobody has told apart from the original: when the time is up, the author gets everything. */
async function twins({ original, program, name, rewrite, text }) {
  const { chain, contract, keys: { author, hunter }, open } = await company();
  const { id } = await open(original, program, { claim_window: 12, about: `${name} against ${rewrite}` });
  note(`Line-up: ${name} and ${rewrite}, on an ordinary input`, 'Same', await contract.claim(hunter, id, new TextEncoder().encode(text)));
  const { claim_until: until, reveal_delay: delay } = await contract.pact(author.publicKey(), id);
  await chain.waitForLedger(until + delay + REVEAL_GRACE + 1);
  const before = await chain.balance(XLM, author.publicKey());
  note(`Line-up: nobody separated ${name} and ${rewrite} in time, and the author gets the 100 XLM`, 'release',
    await contract.release(hunter, id), { program });
  if (await chain.balance(XLM, author.publicKey()) - before !== 100n * ONE) throw new Error('the author should have 100 XLM');
}

/** Two programs, and what a hunter shows about them when no transaction could run them. */
async function longClaim(original, rewrite, file, terms, tell = (runs) => runs) {
  const world = await company();
  const { contract, open, keys: { hunter } } = world;
  const { id } = await open(original, rewrite, { bond: 20n * ONE, contest_window: 25, ...terms });
  const pact = await contract.pact(hunter.publicKey(), id);
  const bench = await Bench.create(read('js/machine.wasm'));
  bench.load(files[original], files[rewrite]);
  const input = read(`tests/inputs/${file}`);
  const runs = bench.longRuns(input, { maxSteps: pact.max_steps });
  const claimed = await contract.claimLong(hunter, id, input, tell(runs));
  /** Waits until nobody can contest, and collects. */
  const settle = async () => {
    const { value: claim } = claimed;
    await world.chain.waitForLedger(FauxJumeaux.contestsEnd(await contract.longClaim(hunter.publicKey(), id, claim), pact) + 1);
    return contract.settleLong(hunter, id, claim);
  };
  return { ...world, id, bench, input, slices: runs.map(({ records }) => records.length), claimed, settle };
}

/** A billion steps: an honest hunter, somebody who doubts for nothing, and the payment. */
async function film() {
  const input = 'film.bin';
  const { chain, contract, keys: { author, hunter }, id, bench, claimed, settle, ...world } = await longClaim('film-original', 'film-published', input, BILLION);
  note('The film: a claim about 1.16 billion steps, with 2,296 fingerprints and 20 XLM put down', claimed.report.verdict, claimed, { input });
  // The author may well want to check. Slice 500 is true, like all the others.
  note('The film: somebody doubts a slice, the contract replays it, and it was true', 'TrueSlice',
    await doubt(contract, author, id, claimed.value, bench.trace(0, world.input), 500), { input });
  const paid = await settle();
  // A new account of the test network has 10,000 XLM.
  const fees = 10_050n * ONE - await chain.balance(XLM, hunter.publicKey());
  note('The film: nobody could prove the claim false, and the hunter gets 50 XLM', 'long_settle', paid,
    { program: 'film-published', fees: `${Number(fees) / Number(ONE)} XLM for the whole claim` });
}

/** Contests a slice that is true. */
async function doubt(contract, who, id, claim, run, slice) {
  for (let i = 0; i < slice; i++) run.next();
  const replayed = await contract.contest(who, id, claim, { slice, proof: run.prove() });
  if (replayed.value) fail(`slice ${slice} is true`);
  return replayed;
}

/** The program of crates/contract/tests/dearest.rs whose second slice costs more than any other we could make. */
async function dearest() {
  const input = 'rectangle-inside.bin';
  const helpers = await company();
  await publishAll(helpers.contract, helpers.keys.client, { dearest: files.dearest });
  const { contract, keys: { author }, id, bench, claimed, ...world } = await longClaim('dearest', 'cheat-dodger', input);
  note('The dearest slice we could make, replayed by the contract in one transaction', 'TrueSlice',
    await doubt(contract, author, id, claimed.value, bench.trace(0, world.input), 1), { input });
}

/** Somebody claims that the corrected rewrite differs too. Anybody can find where they lie, from what is on the ledger. */
async function liar() {
  const input = 'film.bin';
  const middle = ([, { records }]) => Math.floor(records.length * Math.random());
  const { chain, contract, keys: { client }, id, bench, claimed, slices } =
    await longClaim('film-original', 'film-fixed', input, BILLION, (runs) => lieAbout(runs, middle(runs)));
  const shown = await contract.longEvidence(id, claimed.value, slices);
  const before = await chain.balance(XLM, client.publicKey());
  const caught = await contract.contest(client, id, claimed.value, bench.findLie(shown.input, shown.lists));
  if (!caught.value || await chain.balance(XLM, client.publicKey()) - before < 9n * ONE) throw new Error('the liar should have lost');
  note('The film: a liar claims that the corrected rewrite differs too; one slice is replayed, and 20 XLM are lost', 'FalseSlice', caught, { input });
}

/** The published rewrite decodes to 4 bytes a pixel, the original to one: only a pact that says so pays for it. */
async function hunger() {
  const input = 'poster.gif';
  const { claimed, settle } = await longClaim('gif-original', 'gif-published', input, { memory_factor: 2 });
  note('A pact with a memory clause: the rewrite needs 3.5 times the memory, and the parties agreed on 2', claimed.report.verdict, claimed, { input });
  note('The memory clause: the hunter gets 50 XLM', 'long_settle', await settle());
}

/** `node fj.mjs watch`, left alone with a pact to win and a liar to catch. */
async function guard() {
  const { open } = await company();
  const { id: easy } = await open('gif-original', 'gif-published');
  const { id: film } = await longClaim('film-original', 'film-fixed', 'film.bin', { ...BILLION, contest_window: 60 }, lieSomewhere);
  const find = await command('watch', easy, film, '--minutes', '1.5');
  // Which difference it finds changes from one time to the next.
  const won = find('the contract has ruled: ');
  note('The watchman: nobody helps it, and it finds a difference between the two GIF decoders', won.said, won);
  note('The watchman: it checks the claim of a liar, and proves it false', 'FalseSlice', find('the contract agrees'), { input: 'film.bin' });
}

/** Somebody lies in a first claim, to take the prize from whoever finds a true difference. `node fj.mjs claim` looks at it. */
async function thief() {
  const input = 'poster.gif';
  const { id } = await longClaim('gif-original', 'gif-published', input, { contest_window: 60 }, lieSomewhere);
  const find = await command('claim', id, 'tests/inputs/strange-version.gif');
  const ruled = find('the contract has ruled: ');
  note('The thief: a true difference has to wait for an earlier claim', ruled.said, ruled);
  note('The thief: that claim was a lie; the hunter proves it, and gets half of the bond', 'FalseSlice', find('the contract agrees'), { input });
  note('The thief: the hunter who told the truth gets 50 XLM, and the other half of the bond', 'settle', find('the winner is paid'));
}

const lieSomewhere = (runs) => lieAbout(runs, Math.floor(runs[1].records.length * Math.random()));

/** Runs `node fj.mjs` with accounts of its own. Returns what finds some words in what it says, and the transaction below. */
async function command(...words) {
  const folder = mkdtempSync(join(tmpdir(), 'faux-jumeaux-'));
  try {
    const { stdout } = await promisify(execFile)(process.execPath, ['fj.mjs', ...words.map(String)],
      { cwd: ROOT, env: { ...process.env, FJ_ACCOUNTS: join(folder, 'accounts.json') } });
    return (what) => {
      const [, said, hash] = new RegExp(`${what}(.*)\\n.*/tx/(\\w+)`).exec(stdout) ?? fail(`node fj.mjs ${words.join(' ')}:\n${stdout}`);
      return { said, hash };
    };
  } finally {
    rmSync(folder, { recursive: true });
  }
}

function fail(why) {
  throw new Error(why);
}

/** Every cheat of js/cheats.mjs. Shared out between three companies, to save time. */
async function cheats(turn) {
  const world = await company();
  const { id: trap } = await world.open('cheat-original', 'cheat-forever', { reveal_delay: 60, amount: 10n * ONE });
  const other = async () => (await world.open('cheat-original', 'cheat-dodger')).id;
  for (const { title, expected, run } of CHEATS.filter((_, i) => i % 3 === turn)) {
    const result = await run({ ...world, trap, other });
    if (result.name !== expected) throw new Error(`${title}: expected ${expected}, got ${result.name}`);
    note(`Cheat: ${title}`, result.name, result);
  }
}

const thrice = (scene) => () => Promise.all([0, 1, 2].map(scene));
const SCENES = {
  drawings, pictures, dollars, film, liar, dearest, hunger, guard, thief, cheats: thrice(cheats), lineup: thrice(lineup), twins: () => Promise.all(REAL_TWINS.map(twins)),
};
const chosen = process.argv.length > 2 ? process.argv.slice(2) : Object.keys(SCENES);
for (const name of chosen) if (!Object.hasOwn(SCENES, name)) fail(`${name} is not one of ${Object.keys(SCENES).join(', ')}`);
console.log('Up to fourteen minutes: a pact that nobody disputes must run its full length.\n');
await Promise.all(chosen.map((name) => SCENES[name]()));

const RECORD = `${ROOT}deployments/evidence.json`;
const former = JSON.parse(readFileSync(RECORD, 'utf8'));
if (process.argv.length > 2) {
  if (former.contract !== address) fail('This contract is new: play everything.');
  evidence.push(...former.transactions.filter(({ what }) => !evidence.some((one) => one.what === what)));
}
// Always in the same order, whichever ended first.
evidence.sort((a, b) => a.what.localeCompare(b.what, 'en'));
writeFileSync(RECORD, `${JSON.stringify({ contract: address, transactions: evidence }, null, 2)}\n`);

// The README cites some of them: put the new ones in the place of the former ones.
let readme = readFileSync(`${ROOT}README.md`, 'utf8').replaceAll(former.contract, address);
for (const { what, tx } of former.transactions) {
  const successor = evidence.find((one) => one.what === what);
  if (successor) readme = readme.replaceAll(tx, successor.tx);
}
writeFileSync(`${ROOT}README.md`, readme);
console.log(`\n${evidence.length} transactions written to deployments/evidence.json, and to the README`);
