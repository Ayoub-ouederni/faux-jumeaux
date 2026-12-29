#!/usr/bin/env node
// Plays the whole story on the Stellar test network with fresh accounts, and writes every transaction
// down in deployments/evidence.json, with what it must show, and in the README. "node check.mjs" reads
// them back.
//
//   node tools/evidence.mjs
import { readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

import { CHEATS } from '../js/cheats.mjs';
import { PROGRAMS } from '../js/setup.mjs';
import { Asset, Chain, FauxJumeaux, Keypair, ONE, Operation, TESTNET, XLM, nameOf } from '../js/stellar.mjs';

const ROOT = fileURLToPath(new URL('..', import.meta.url));
const read = (path) => new Uint8Array(readFileSync(ROOT + path));
const { contract: address } = JSON.parse(readFileSync(`${ROOT}deployments/testnet.json`, 'utf8'));
const files = Object.fromEntries(PROGRAMS.map((name) => [name, read(`programs/built/${name}.fj`)]));
files.giant = read('tests/inputs/giant.gif');

const evidence = [];
function note(what, shows, { hash, cost }) {
  evidence.push({ what, shows, tx: hash, ...(cost && { instructions: cost.instructions }) });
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

await Promise.all([drawings(), pictures(), dollars(), cheats(0), cheats(1), cheats(2)]);

const RECORD = `${ROOT}deployments/evidence.json`;
const former = JSON.parse(readFileSync(RECORD, 'utf8'));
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
