// The commands that need no network.
import { existsSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { Hunter, guesses } from '../js/hunter.mjs';
import { readImage } from '../js/image.mjs';
import { Bench, STEPS_PER_TRANSACTION, firstDifference, isDifference } from '../js/machine.mjs';
import { fromHex, hex, nameOf } from '../js/stellar.mjs';
import { RUST_RUNTIME, compileRust, manifestOf } from '../programs/rust.mjs';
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

/** Longest input or output given in full to a program that reads the answer of a command. */
const IN_FULL = 1024;

/** The same, for `--json`. When there is too much, only what is around the position `at`. */
export function transcribe(bytes, at = 0) {
  const from = bytes.length <= IN_FULL ? 0 : Math.max(0, at - 64);
  const part = bytes.length <= IN_FULL ? bytes : bytes.subarray(from, from + 256);
  const readable = part.length > 0 && part.every((byte) => (byte >= 32 && byte < 127) || byte === 9 || byte === 10 || byte === 13);
  return {
    bytes: bytes.length, hex: hex(part), ...(readable && { text: String.fromCharCode(...part) }),
    ...(part.length < bytes.length && { shown: `only bytes ${from} to ${from + part.length - 1}` }),
  };
}

const MEANINGS = {
  Same: 'both programs answer the same',
  DifferentOutput: 'a difference: the answers are not the same',
  RewriteCrashed: 'a difference: the original answers, and the rewrite crashes',
  RewriteTooSlow: 'a difference: the original answers, and the rewrite does not end in time',
  RewriteTooHungry: 'a difference: the rewrite needs more memory than the pact allows',
  OriginalCrashed: 'settles nothing: the original itself crashes',
  OutOfScope: 'settles nothing: the adapter leaves this input out',
  OriginalOutOfMemory: 'settles nothing: the original ran out of the memory of the simulated machine',
  RewriteOutOfMemory: 'settles nothing: the rewrite ran out of the memory of the simulated machine',
  OriginalTooLong: 'settles nothing: the original itself does not end in time',
};

/** What there is to know about a duel, for `--json`. */
export function facts({ verdict, difference, original, rewrite, large }, input) {
  const at = firstDifference(original.output, rewrite.output);
  const side = ({ output, exitCode, steps }) => ({ output: transcribe(output, at), exit_code: exitCode | 0, steps });
  return {
    verdict, meaning: MEANINGS[verdict], difference, input: transcribe(input),
    ...(verdict === 'DifferentOutput' && at >= 0 && { first_different_byte: at }),
    original: side(original), rewrite: side(rewrite),
    ...(large && { note: 'too long for one transaction: the contract would judge it over several' }),
  };
}

async function benchFor(original, rewrite) {
  const bench = await Bench.create(readFileSync(new URL('../js/machine.wasm', import.meta.url)));
  bench.load(readProgram(original), readProgram(rewrite));
  return bench;
}

export async function build(sources, { output, include = [], define = [] }) {
  need(sources.length && output, 'Usage: node fj.mjs build ADAPTER.c LIBRARY.c… -o NAME.fj');
  for (const source of sources) need(existsSync(source), `There is no file called ${source}.`);
  const packages = sources.map(manifestOf);
  const parts = sources.map((source, i) => (packages[i] ? compileRust(packages[i]) : source));
  if (packages.some(Boolean)) parts.unshift(RUST_RUNTIME);
  const program = compile(await findZig(), { sources: parts, include, flags: define.map((name) => `-D${name}`) });
  writeFileSync(output, program);
  console.log(`${output}  ${count(program.length)} bytes\nname on the ledger  ${nameOf(program)}`);
  return { program: output, bytes: program.length, name: nameOf(program) };
}

function report(bench, input) {
  const duel = bench.judge(input);
  const { verdict, original, rewrite, large } = duel;
  console.log(`\n  input     ${describe(input)}`);
  for (const [name, { output, exitCode, steps }] of Object.entries({ original, rewrite })) {
    console.log(`  ${name.padEnd(8)}  ${describe(output)}   (exit code ${exitCode | 0}, ${count(steps)} steps)`);
  }
  const at = firstDifference(original.output, rewrite.output);
  console.log(`\n  ${verdict}${verdict === 'DifferentOutput' && at >= 0 ? `, from byte ${at}` : ''}`);
  if (large) console.log(`  More than ${count(STEPS_PER_TRANSACTION)} steps: the contract would judge this over several transactions.`);
  return duel;
}

export async function compare([original, rewrite, word]) {
  const input = readInput(word);
  const duel = report(await benchFor(original, rewrite), input);
  console.log(duel.difference ? '  The contract would pay for this input.\n' : '  The contract would not pay for this input.\n');
  return { ...facts(duel, input), input_read_as: readAs(word) };
}

/** A name with a mistake in it is a text like any other: say which it was. */
const readAs = (word) => (word.startsWith('hex:') ? 'bytes' : existsSync(word) && statSync(word).isFile() ? 'file' : 'text');

export async function hunt([original, rewrite, ...words], { seconds = '60', output, seed, fail }) {
  const limit = Number(seconds);
  need(limit > 0, `--seconds ${seconds}: this is not a duration.`);
  const start = seed === undefined ? crypto.getRandomValues(new Uint32Array(1))[0] || 1 : Number(seed);
  need(Number.isInteger(start) && start > 0 && start < 2 ** 32, `--seed ${seed}: must be a whole number from 1 to 4294967295.`);
  const bench = await benchFor(original, rewrite);
  if (!words.length) console.log('  No example: starting from guesses. One input that both programs understand would help a lot.');
  const examples = words.length ? words.map(readInput) : guesses([readProgram(original), readProgram(rewrite)]);
  const started = performance.now();
  const elapsed = () => (performance.now() - started) / 1000;

  // The examples as they are, first: one of them may be what separated the programs the last time.
  const known = examples.findIndex((example) => bench.judge(example).difference);
  let find = known < 0 ? null : examples[known];
  const hunter = new Hunter(bench, examples, start);
  for (let said = 0; !find && elapsed() < limit;) {
    find = hunter.hunt(50);
    if (!find && elapsed() > said + 5) {
      said = elapsed();
      console.log(`  ${count(hunter.tries)} inputs tried in ${said.toFixed(0)} s, nothing yet`);
    }
  }
  const tries = known < 0 ? examples.length + hunter.tries : known + 1;
  const search = {
    inputs_tried: tries, seconds: Number(elapsed().toFixed(1)), seed: start,
    ...(words.length && { examples_read_as: words.map(readAs) }),
  };
  if (!find) {
    const compared = hunter.compared;
    console.log(`\n  No difference in ${count(tries)} inputs. That is not a proof that there is none.`);
    console.log(`  Both programs gave an answer to ${count(compared)} of them; the others settle nothing.\n`);
    return {
      found: false, summary: `Nothing found in ${count(tries)} inputs, of which ${count(compared)} were answered by both programs. This is not a proof.`,
      ...search, inputs_compared: compared,
    };
  }
  // An example may need more steps than the hunter allows itself: then it stays as it is.
  if (isDifference(bench.rule(find))) find = hunter.shrink(find);
  console.log(`\n  Found after ${count(tries)} ${tries === 1 ? 'input' : 'inputs'}, in ${elapsed() < 1 ? 'less than a second' : `${elapsed().toFixed(0)} s`}.`);
  const duel = report(bench, find);
  let file = output;
  // Too long to be given in full: the exact input must be somewhere.
  if (!file && find.length > IN_FULL) file = join(tmpdir(), `faux-jumeaux-${nameOf(find).slice(0, 16)}.bin`);
  if (file) writeFileSync(file, find);
  console.log(`  To claim it:  node fj.mjs claim PACT ${file ?? `hex:${hex(find)}`}\n`);
  if (fail) process.exitCode = 1;
  return {
    found: true, summary: `A difference after ${count(tries)} ${tries === 1 ? 'input' : 'inputs'}: ${MEANINGS[duel.verdict].replace('a difference: ', '')}.`,
    ...search, ...facts(duel, find), ...(file && { saved_to: file }),
  };
}
