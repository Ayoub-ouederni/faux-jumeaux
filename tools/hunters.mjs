#!/usr/bin/env node
// Measures hunters.
//
//   node tools/hunters.mjs [draws, 12 by default]
//       On the ten rewrites of cJSON: one that only damages its example, one that keeps what reaches new code, both
//       from one ordinary JSON text and the same draws, and one that tries texts made at random.
//
//   node tools/hunters.mjs twins [inputs, 4,000,000 by default]
//       On the two rewrites nobody has told apart from their original: inputs made at random, for some minutes.
import { readFileSync } from 'node:fs';

import { Hunter } from '../js/hunter.mjs';
import { REAL_TWINS, SUSPECTS } from '../js/lineup.mjs';
import { Bench } from '../js/machine.mjs';
import * as makers from '../js/makers.mjs';

const read = (path) => new Uint8Array(readFileSync(new URL(`../${path}`, import.meta.url)));
const count = (number) => number.toLocaleString('en-US');
const wasm = await WebAssembly.compile(read('js/machine.wasm'));

async function benchOf({ original, program }) {
  const bench = await Bench.create(wasm);
  bench.load(read(`programs/built/${original}.fj`), read(`programs/built/${program}.fj`));
  return bench;
}

async function suspects(draws) {
  const MOST = 60_000;
  const example = [new TextEncoder().encode('{"name":"Ada","born":1815,"x":[1.5,true,null]}')];
  const hunters = {
    blind: (bench, seed) => new Hunter(bench, example, seed, { learns: false }),
    learning: (bench, seed) => new Hunter(bench, example, seed, { learns: true }),
    'random texts': (bench, seed) => new Hunter(bench, makers.jsonBytes, seed),
  };
  console.log(`Inputs tried before the first difference, over ${draws} draws of at most ${count(MOST)}: median (draws without any)\n`);
  console.log('rewrite'.padEnd(32) + Object.keys(hunters).map((name) => name.padStart(16)).join(''));
  for (const suspect of SUSPECTS) {
    const row = [];
    for (const make of Object.values(hunters)) {
      const tries = [];
      let missed = 0;
      for (let draw = 1; draw <= draws; draw++) {
        const hunter = make(await benchOf(suspect), draw * 7919);
        if (!hunter.hunt(MOST)) missed++;
        tries.push(hunter.tries);
      }
      const median = tries.sort((a, b) => a - b)[draws >> 1];
      row.push(missed > draws / 2 ? `none (${missed})` : `${count(median)} (${missed})`);
    }
    console.log(suspect.full.padEnd(32) + row.map((cell) => cell.padStart(16)).join(''));
  }
}

async function twins(most) {
  for (const twin of REAL_TWINS) {
    const [seed] = crypto.getRandomValues(new Uint32Array(1));
    const hunter = new Hunter(await benchOf(twin), makers[twin.make], seed);
    const find = hunter.hunt(most);
    console.log(`${twin.name} and ${twin.rewrite}, ${count(hunter.tries)} inputs made at random (seed ${seed}): ${
      find ? `a difference on ${JSON.stringify(Buffer.from(find).toString('latin1'))}` : 'no difference'}`);
    if (find) process.exitCode = 1;
  }
}

const [first, second] = process.argv.slice(2);
await (first === 'twins' ? twins(Number(second ?? 4_000_000)) : suspects(Number(first ?? 12)));
