// The commands that need no network.
import { existsSync, readFileSync, statSync, writeFileSync } from 'node:fs';

import { Hunter } from '../js/hunter.mjs';
import { readImage } from '../js/image.mjs';
import { Bench, STEPS_PER_TRANSACTION, firstDifference } from '../js/machine.mjs';
import { fromHex, hex, nameOf } from '../js/stellar.mjs';
import { compile, findZig } from '../programs/zig.mjs';

const count = (number) => number.toLocaleString('en-US');

/** Stops with a sentence a person can act on. */
export function need(condition, sentence) {
  if (!condition) throw new Error(sentence);
}

export function readProgram(path) {
  need(path && existsSync(path), `There is no program called ${path ?? '(nothing)'}. Make one with: node fj.mjs build`);
  const file = readFileSync(path);
  try {
    readImage(file);
  } catch (error) {
    throw new Error(`${path}: ${error.message}. Make a .fj file with: node fj.mjs build`);
  }
  return new Uint8Array(file);
}

/** A file if there is one by that name, bytes in base 16 after "hex:", or the text itself. */
export function readInput(word) {
  need(word !== undefined, 'An input is missing: the name of a file, a text, or hex:00ff12.');
  if (word.startsWith('hex:')) {
    const digits = word.slice(4).replace(/\s/g, '');
    need(/^([0-9a-f]{2})*$/i.test(digits), `${word}: this is not base 16.`);
    return fromHex(digits);
  }
  if (existsSync(word) && statSync(word).isFile()) return new Uint8Array(readFileSync(word));
  return new TextEncoder().encode(word);
}

/** Bytes for a person: the text if it is one, then base 16. */
export function describe(bytes) {
  const start = hex(bytes.subarray(0, 32)).replace(/../g, '$& ').trim() || '(empty)';
  const more = bytes.length > 32 ? `… ${count(bytes.length)} bytes` : '';
  const readable = bytes.length > 0 && bytes.length <= 32 && bytes.every((byte) => byte >= 32 && byte < 127);
  return `${readable ? `"${String.fromCharCode(...bytes)}"  ` : ''}${start}${more}`;
}

async function benchFor(original, rewrite) {
  const bench = await Bench.create(readFileSync(new URL('../js/machine.wasm', import.meta.url)));
  bench.load(readProgram(original), readProgram(rewrite));
  return bench;
}

export async function build(sources, { output, include = [], define = [] }) {
  need(sources.length && output, 'Usage: node fj.mjs build ADAPTER.c LIBRARY.c… -o NAME.fj');
  for (const source of sources) need(existsSync(source), `There is no file called ${source}.`);
  const program = compile(await findZig(), { sources, include, flags: define.map((name) => `-D${name}`) });
  writeFileSync(output, program);
  console.log(`${output}  ${count(program.length)} bytes\nname on the ledger  ${nameOf(program)}`);
}

function report(bench, input) {
  let duel = bench.duel(input);
  const trial = duel.verdict === 'NeedsTrial';
  if (trial) duel = bench.duel(input, { totalSteps: 2 ** 31 });
  const { verdict, original, rewrite } = duel;
  console.log(`\n  input     ${describe(input)}`);
  for (const [name, { output, exitCode, steps }] of Object.entries({ original, rewrite })) {
    console.log(`  ${name.padEnd(8)}  ${describe(output)}   (exit code ${exitCode | 0}, ${count(steps)} steps)`);
  }
  const at = firstDifference(original.output, rewrite.output);
  console.log(`\n  ${verdict}${verdict === 'DifferentOutput' && at >= 0 ? `, from byte ${at}` : ''}`);
  if (trial) console.log(`  More than ${count(STEPS_PER_TRANSACTION)} steps: the contract would judge this over several transactions.`);
  return duel;
}

export async function compare([original, rewrite, input]) {
  const { difference } = report(await benchFor(original, rewrite), readInput(input));
  console.log(difference ? '  The contract would pay for this input.\n' : '  The contract would not pay for this input.\n');
}

export async function hunt([original, rewrite, ...examples], { seconds = '60', output }) {
  need(examples.length, 'The hunter needs at least one example: an input both programs understand.');
  const limit = Number(seconds);
  need(limit > 0, `--seconds ${seconds}: this is not a duration.`);
  const bench = await benchFor(original, rewrite);
  const hunter = new Hunter(bench, examples.map(readInput), crypto.getRandomValues(new Uint32Array(1))[0]);
  const started = performance.now();
  const elapsed = () => (performance.now() - started) / 1000;
  let find = null;
  for (let said = 0; !find && elapsed() < limit;) {
    find = hunter.hunt(50);
    if (!find && elapsed() > said + 5) {
      said = elapsed();
      console.log(`  ${count(hunter.tries)} inputs tried in ${said.toFixed(0)} s, nothing yet`);
    }
  }
  if (!find) {
    console.log(`\n  No difference in ${count(hunter.tries)} inputs. That is not a proof that there is none.\n`);
    return;
  }
  find = hunter.shrink(find);
  console.log(`\n  Found after ${count(hunter.tries)} ${hunter.tries === 1 ? 'input' : 'inputs'}, in ${elapsed() < 1 ? 'less than a second' : `${elapsed().toFixed(0)} s`}.`);
  report(bench, find);
  if (output) writeFileSync(output, find);
  console.log(`  To claim it:  node fj.mjs claim PACT ${output ?? `hex:${hex(find)}`}\n`);
}
