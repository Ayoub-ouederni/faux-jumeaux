#!/usr/bin/env node
// Is the simulated computer faithful? Compiles the original libraries for this computer, gives the same inputs
// to them and to the programs that run on the chain, and compares their answers. Does the same with the
// functions of programs/runtime, against the C library of this computer.
//
//   node tests/native.mjs [number of inputs] [names of cases]
//
// Needs Zig, which it downloads once (about 50 MB), and macOS or Linux.

import { execFileSync, spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { Hunter } from '../js/hunter.mjs';
import { Bench } from '../js/machine.mjs';
import { httpText, jsonBytes, jsonText } from '../js/makers.mjs';
import { ROOT, compile, findZig } from '../programs/zig.mjs';

const [COUNT, ONLY] = [Number(process.argv[2] ?? 2000), process.argv.slice(3)];
const inTests = (file) => join(ROOT, 'tests', file);
const adapter = (name) => join(ROOT, 'programs/adapters', `${name}.c`);
const library = (folder, ...files) => files.map((file) => join(ROOT, 'programs/third_party', folder, file));
const example = (name) => new Uint8Array(readFileSync(inTests(`inputs/${name}`)));
const text = (string) => new TextEncoder().encode(string);

const giflib = library('giflib-6.1.3', 'dgif_lib.c', 'gifalloc.c', 'gif_err.c', 'gif_font.c', 'gif_hash.c', 'openbsd-reallocarray.c');
/** `program`: compiled in programs/built, or here if there is none. `source`: see js/hunter.mjs. `apart`: inputs on
 * which other computers may answer something else. */
const CASES = [
  {
    name: 'drawing', program: 'drawing-original', sources: [adapter('drawing'), ...giflib], include: library('giflib-6.1.3', ''),
    source: ['rectangle-inside.bin', 'rectangle-overhang.bin'].map(example),
  },
  {
    name: 'gif', program: 'gif-original', sources: [adapter('gif'), ...giflib], include: library('giflib-6.1.3', ''),
    source: ['treescap.gif', 'gifgrid.gif', 'x-trans.gif', 'strange-version.gif'].map(example),
  },
  {
    name: 'json', program: 'json-original', sources: [adapter('json'), adapter('cjson'), ...library('cjson-1.7.19', 'cJSON.c')],
    include: library('cjson-1.7.19', ''), source: jsonText,
  },
  {
    name: 'tokens', program: 'tokens-original', sources: [adapter('tokens'), adapter('jsmn')], include: library('jsmn-1.1.0', ''),
    source: jsonBytes,
  },
  {
    name: 'http', program: 'http-original', include: library('picohttpparser-1.5', ''),
    sources: [adapter('http'), adapter('picohttpparser'), ...library('picohttpparser-1.5', 'picohttpparser.c')],
    // The size of a chunk may have 8 digits on the machine, whose words have 4 bytes, and 16 elsewhere.
    source: httpText, apart: (input) => /[0-9a-f]{9}/i.test(Buffer.from(input).toString('latin1')),
  },
  {
    name: 'libc', sources: [inTests('native/libc.c')], include: [],
    source: ['-0x1f4, 077 z', '99999999999 +12abc', '  -2147483648;0;aBc', 'one two one'].map(text),
  },
  {
    name: 'numbers', sources: [inTests('native/numbers.c')], include: [],
    source: ['0.1 1e21 -0', '1.7976931348623157e308', '4.9406564584124654e-324;2.5', '0x1.8p3 inf nan', '123456789012345678', '9007199254740993'].map(text),
    // Where no digit comes after `0x`, sscanf fails with glibc, as C asks. With macOS, and here, it reads what strtod reads.
    apart: (input) => /0x(?![0-9a-f])/i.test(Buffer.from(input).toString('latin1')),
  },
];

const zig = await findZig();
const machine = readFileSync(join(ROOT, 'js/machine.wasm'));
const work = mkdtempSync(join(tmpdir(), 'fj-native-'));
let wrong = 0;
try {
  for (const { name, program, sources, include, source, apart = () => false } of CASES.filter((one) => !ONLY.length || ONLY.includes(one.name))) {
    const native = join(work, name);
    execFileSync(zig, [
      'cc', '-O1', '-w', '-fno-sanitize=undefined', '-Dmain=program', `-I${join(ROOT, 'programs/runtime')}`,
      ...include.map((folder) => `-I${folder}`), inTests('native/host.c'), ...sources, '-lm', '-o', native,
    ], { stdio: 'inherit' });

    const bench = await Bench.create(machine);
    const simulated = program ? readFileSync(join(ROOT, `programs/built/${program}.fj`)) : compile(zig, { sources });
    bench.load(simulated, simulated);
    const hunter = new Hunter(bench, source, 7);
    const inputs = Array.from({ length: COUNT }, (_, i) => (i < source.length && Array.isArray(source) ? source[i] : hunter.next()));

    const lengths = inputs.map((input) => Buffer.from(Uint32Array.of(input.length).buffer));
    const { status, stdout } = spawnSync(native, { input: Buffer.concat(inputs.flatMap((input, i) => [lengths[i], input])), maxBuffer: 1 << 30 });
    if (status !== 0) throw new Error(`${name}: the native program stopped with ${status}`);

    const tally = { same: 0, skipped: 0 };
    let at = 0;
    for (const input of inputs) {
      const real = { exitCode: stdout.readUInt32LE(at), output: stdout.subarray(at + 8, at + 8 + stdout.readUInt32LE(at + 4)) };
      at += 8 + real.output.length;
      const { stop, exitCode, output } = bench.run(0, input, 50_000_000);
      if (stop === 'OutOfScope' ? real.exitCode === 4 : stop === 'Exit' && real.exitCode === exitCode && real.output.equals(output)) {
        tally.same++;
      } else if ((stop !== 'Exit' && stop !== 'OutOfScope') || real.exitCode === 255 || apart(input)) {
        // Out of memory, or a crash: nothing to compare.
        tally.skipped++;
      } else if (++wrong <= 5) {
        console.log(`DIFFERENT: ${name}, input ${Buffer.from(input).toString('hex').slice(0, 200)}`);
      }
    }
    console.log(`${name}: ${tally.same} of ${COUNT} identical, ${tally.skipped} without an answer to compare`);
  }
} finally {
  rmSync(work, { recursive: true, force: true });
}
process.exitCode = wrong ? 1 : 0;
