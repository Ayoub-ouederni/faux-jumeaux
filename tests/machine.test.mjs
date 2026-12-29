// The JavaScript side of the machine: same rulings as the contract, and a hunter that finds.
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { test } from 'node:test';

import { Hunter } from '../js/hunter.mjs';
import { readImage } from '../js/image.mjs';
import { REAL_TWINS, SUSPECTS, readAnswer } from '../js/lineup.mjs';
import { Bench, firstDifference, isDifference } from '../js/machine.mjs';
import * as makers from '../js/makers.mjs';

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url));
const program = (name) => read(`programs/built/${name}.fj`);
const input = (name) => read(`tests/inputs/${name}`);
const benchFor = async (original, rewrite) => {
  const bench = await Bench.create(read('js/machine.wasm'));
  bench.load(program(original), program(rewrite));
  return bench;
};

test('the official RISC-V tests pass', async () => {
  const bench = await Bench.create(read('js/machine.wasm'));
  const names = readdirSync(new URL('../programs/built/riscv-tests', import.meta.url));
  assert.equal(names.length, 51);
  for (const name of names) {
    const file = program(`riscv-tests/${name.replace('.fj', '')}`);
    bench.load(file, file);
    const { stop, exitCode } = bench.run(0, new Uint8Array());
    // fence_i rewrites its own code, which this machine forbids on purpose.
    if (name === 'rv32ui-fence_i.fj') assert.notEqual(stop, 'Exit');
    else assert.deepEqual([stop, exitCode], ['Exit', 0], name);
  }
});

test('the programs of the demo are ruled as expected', async () => {
  for (const [original, rewrite, file, verdict] of [
    ['drawing-original', 'drawing-published', 'rectangle-inside.bin', 'Same'],
    ['drawing-original', 'drawing-published', 'rectangle-overhang.bin', 'DifferentOutput'],
    ['drawing-original', 'drawing-fixed', 'rectangle-overhang.bin', 'Same'],
    ['gif-original', 'gif-published', 'strange-version.gif', 'DifferentOutput'],
    ['gif-original', 'gif-fixed', 'strange-version.gif', 'Same'],
    ['gif-original', 'gif-published', 'x-trans.gif', 'Same'],
    ['gif-original', 'gif-published', 'zero-width.gif', 'OutOfScope'],
    ['gif-original', 'gif-published', 'porsche.gif', 'NeedsTrial'],
  ]) {
    const bench = await benchFor(original, rewrite);
    assert.equal(bench.rule(input(file)), verdict, `${rewrite} on ${file}`);
    // The machine is reused: nothing may stay from one run to the next.
    assert.equal(bench.rule(input(file)), verdict, `${rewrite} on ${file}, again`);
  }
});

test('a duel shows where the outputs part', async () => {
  const bench = await benchFor('drawing-original', 'drawing-published');
  const { original, rewrite, difference } = bench.duel(input('rectangle-overhang.bin'));
  assert.equal(difference, true);
  const pixels = ({ output }) => [...output].map((byte) => (byte ? '#' : '.')).join('').match(/.{8}/g);
  assert.deepEqual(pixels(original), ['......##', '......##', '........', '........']);
  assert.deepEqual(pixels(rewrite), ['......##', '##....##', '##......', '........']);
  assert.equal(firstDifference(original.output, rewrite.output), 8);
});

test('the hunter finds a difference by itself, and makes it small', async () => {
  const examples = [input('treescap.gif'), input('gifgrid.gif')];
  const bench = await benchFor('gif-original', 'gif-published');
  const hunter = new Hunter(bench, examples, 2026);
  const find = hunter.hunt(20_000);
  assert.ok(find, 'nothing found');
  const small = hunter.shrink(find);
  assert.ok(small.length <= find.length);
  assert.equal(bench.duel(small).difference, true);
});

test('the line-up: every suspect is told apart by its text, by nothing in an ordinary one, and by the hunter', async () => {
  for (const { original, program: rewrite, text } of SUSPECTS) {
    const bench = await benchFor(original, rewrite);
    const verdict = (words) => bench.rule(new TextEncoder().encode(words));
    assert.ok(isDifference(verdict(text)), `${rewrite} on ${text}`);
    assert.equal(verdict('{"name":"Ada","born":1815}'), 'Same', rewrite);
    assert.ok(new Hunter(bench, makers.jsonText, 2026).hunt(2_000), `nothing found against ${rewrite}`);
  }
});

test('the line-up: how a value is written does not count, what it is does', async () => {
  const bench = await benchFor('json-original', 'json-codex');
  const says = (text) => readAnswer(bench.duel(new TextEncoder().encode(text)).original);
  assert.equal(says('1e21'), says('1000000000000000000000'));
  assert.equal(says('"\\u00e9"'), says('"é"'));
  assert.notEqual(says('0.1'), says('0.1000001'));
  assert.equal(says('[8,]'), 'refuses');
});

test('two real rewrites hold against the hunter', async () => {
  for (const { original, program: rewrite, make, text } of REAL_TWINS) {
    const bench = await benchFor(original, rewrite);
    assert.equal(bench.rule(new TextEncoder().encode(text)), 'Same');
    assert.equal(new Hunter(bench, makers[make], 2026).hunt(20_000), null, rewrite);
    assert.ok(new Hunter(bench, makers[make], 2026).hunt(2_000, (verdict) => verdict === 'Same'), 'every input was left out');
  }
});

test('files that are not programs are refused', async () => {
  const bench = await Bench.create(read('js/machine.wasm'));
  assert.throws(() => bench.load(new Uint8Array(40), program('gif-original')), /not a valid/);
  assert.throws(() => readImage(new Uint8Array(40)), /not a \.fj program/);
  assert.deepEqual(Object.keys(readImage(program('gif-original'))), ['codeLength', 'dataAddress', 'dataLength']);
});
