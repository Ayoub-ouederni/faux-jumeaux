#!/usr/bin/env node
// Compares two hunters on the ten rewrites of cJSON: one that only damages its example, and one that keeps what
// reaches new code. Both start from one ordinary JSON text and the same draws.
//
//   node tools/hunters.mjs [draws, 12 by default]
import { readFileSync } from 'node:fs';

import { Hunter } from '../js/hunter.mjs';
import { SUSPECTS } from '../js/lineup.mjs';
import { Bench } from '../js/machine.mjs';

const read = (path) => new Uint8Array(readFileSync(new URL(`../${path}`, import.meta.url)));
const DRAWS = Number(process.argv[2] ?? 12);
const MOST = 60_000;
const example = [new TextEncoder().encode('{"name":"Ada","born":1815,"x":[1.5,true,null]}')];
const wasm = await WebAssembly.compile(read('js/machine.wasm'));

console.log(`Inputs tried before the first difference, over ${DRAWS} draws of at most ${MOST.toLocaleString('en-US')}: median (draws without any)\n`);
console.log(`${'rewrite'.padEnd(32)}${'blind'.padStart(16)}${'learning'.padStart(16)}`);
for (const { original, program, full } of SUSPECTS) {
  const row = [];
  for (const learns of [false, true]) {
    const tries = [];
    let missed = 0;
    for (let draw = 1; draw <= DRAWS; draw++) {
      const bench = await Bench.create(wasm);
      bench.load(read(`programs/built/${original}.fj`), read(`programs/built/${program}.fj`));
      const hunter = new Hunter(bench, example, draw * 7919, { learns });
      if (!hunter.hunt(MOST)) missed++;
      tries.push(hunter.tries);
    }
    const median = tries.sort((a, b) => a - b)[DRAWS >> 1];
    row.push(missed > DRAWS / 2 ? `none (${missed})` : `${median.toLocaleString('en-US')} (${missed})`);
  }
  console.log(full.padEnd(32) + row.map((cell) => cell.padStart(16)).join(''));
}
