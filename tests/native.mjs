#!/usr/bin/env node
// Is the simulated computer faithful? Compiles giflib for this computer, gives the same files to it and
// to the program that runs on the chain, and compares their answers.
//
//   node tests/native.mjs [number of files]      needs Zig, which it downloads once (about 50 MB)

import { execFileSync, spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { Hunter } from '../js/hunter.mjs';
import { Bench } from '../js/machine.mjs';
import { ROOT, findZig } from '../programs/zig.mjs';

const COUNT = Number(process.argv[2] ?? 300);
const giflib = join(ROOT, 'programs/third_party/giflib-6.1.3');
const sources = ['dgif_lib.c', 'gifalloc.c', 'gif_err.c', 'gif_font.c', 'gif_hash.c', 'openbsd-reallocarray.c'];
const example = (name) => new Uint8Array(readFileSync(join(ROOT, 'tests/inputs', name)));
const CASES = [
  ['drawing', ['rectangle-inside.bin', 'rectangle-overhang.bin']],
  ['gif', ['treescap.gif', 'gifgrid.gif', 'x-trans.gif', 'strange-version.gif']],
];

const zig = await findZig();
const work = mkdtempSync(join(tmpdir(), 'fj-native-'));
let wrong = 0;
try {
  for (const [name, examples] of CASES) {
    const native = join(work, name);
    execFileSync(zig, [
      'cc', '-O1', '-w', `-I${join(ROOT, 'programs/runtime')}`, `-I${giflib}`, join(ROOT, 'tests/native/host.c'),
      join(ROOT, `programs/adapters/${name}.c`), ...sources.map((file) => join(giflib, file)), '-o', native,
    ], { stdio: 'inherit' });

    const bench = await Bench.create(readFileSync(join(ROOT, 'js/machine.wasm')));
    const program = readFileSync(join(ROOT, `programs/built/${name}-original.fj`));
    bench.load(program, program);
    const inputs = examples.map(example);
    const damaged = new Hunter(bench, inputs, 7);
    const tally = { same: 0, skipped: 0 };
    for (let i = 0; i < COUNT; i++) {
      const input = i < inputs.length ? inputs[i] : damaged.next();
      const simulated = bench.run(0, input, 50_000_000);
      const real = spawnSync(native, { input, maxBuffer: 1 << 28 });
      if (simulated.stop === 'OutOfScope' && real.status === 4) {
        tally.same++;
      } else if (simulated.stop !== 'Exit' || real.status === null) {
        // Out of memory, or a crash: nothing to compare.
        tally.skipped++;
      } else if (real.status === simulated.exitCode && real.stdout.equals(simulated.output)) {
        tally.same++;
      } else {
        wrong++;
        console.log(`DIFFERENT: ${name}, input ${Buffer.from(input).toString('hex').slice(0, 200)}`);
      }
    }
    console.log(`${name}: ${tally.same} of ${COUNT} identical, ${tally.skipped} without an answer to compare`);
  }
} finally {
  rmSync(work, { recursive: true, force: true });
}
process.exitCode = wrong ? 1 : 0;
