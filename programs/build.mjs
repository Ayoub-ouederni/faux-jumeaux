#!/usr/bin/env node
// Rebuilds every program of the demo from source and checks that the result is, byte for byte, what
// is in programs/built/ and on the chain.
//
//   node programs/build.mjs            rebuild and compare with SHA256SUMS
//   node programs/build.mjs --c        only what is written in C (needs nothing installed)
//   node programs/build.mjs --update   rebuild and overwrite programs/built/
//
// The Rust ports need rustup with Rust 1.101.0 and its `rust-src`, plus libclang for bindgen.

import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

import { ROOT, compile, findZig } from './zig.mjs';

const HERE = join(ROOT, 'programs');
const BUILT = join(HERE, 'built');
const GIFLIB = join(HERE, 'third_party/giflib-6.1.3');
const RISCV_TESTS = join(HERE, 'third_party/riscv-tests');
const RUST_VERSION = '1.101.0';

const update = process.argv.includes('--update');
const onlyC = process.argv.includes('--c');

/** Builds one of the Rust ports as a static library with giflib's C interface. */
function buildPort(name) {
  const manifest = join(HERE, 'rust', name, 'Cargo.toml');
  const target = join(ROOT, 'target/programs');
  execFileSync(
    'cargo',
    [
      'build', '--release', '--locked', '--manifest-path', manifest, '--target-dir', target,
      '--target', 'riscv32im-risc0-zkvm-elf', '-Zbuild-std=std,panic_abort',
    ],
    {
      stdio: 'inherit',
      env: {
        ...process.env,
        RUSTUP_TOOLCHAIN: process.env.RUSTUP_TOOLCHAIN ?? RUST_VERSION,
        // Building the standard library ourselves is not a stable feature yet.
        RUSTC_BOOTSTRAP: '1',
        // Without this, panic messages would carry the path of this folder into the program.
        RUSTFLAGS: '-Zunstable-options -Cpanic=immediate-abort',
      },
    },
  );
  return join(target, 'riscv32im-risc0-zkvm-elf/release', `libgiflib_${name}.a`);
}

function* programs(zig) {
  const adapters = { drawing: join(HERE, 'adapters/drawing.c'), gif: join(HERE, 'adapters/gif.c') };
  const original = ['dgif_lib.c', 'gifalloc.c', 'gif_err.c', 'gif_font.c', 'gif_hash.c', 'openbsd-reallocarray.c']
    .map((file) => join(GIFLIB, file));

  for (const [what, adapter] of Object.entries(adapters)) {
    yield [`${what}-original`, compile(zig, { sources: [adapter, ...original], include: [GIFLIB] })];
  }
  for (const [name, flag] of Object.entries({
    original: '-DORIGINAL', honest: '-DHONEST', forever: '-DFOREVER', 'rewrites-itself': '-DREWRITES_ITSELF',
    trespasser: '-DTRESPASSER', glutton: '-DGLUTTON', dodger: '-DDODGER',
  })) {
    yield [`cheat-${name}`, compile(zig, { sources: [join(HERE, 'cheats/cheat.c')], flags: [flag] })];
  }
  for (const version of ['original', 'rewrite']) {
    const sources = ['adapter.c', `${version}.c`].map((file) => join(ROOT, 'template', file));
    yield [`template-${version}`, compile(zig, { sources })];
  }
  for (const suite of ['rv32ui', 'rv32um']) {
    for (const file of readdirSync(join(RISCV_TESTS, suite)).filter((f) => f.endsWith('.S')).sort()) {
      const program = compile(zig, {
        sources: [join(RISCV_TESTS, suite, file)],
        include: [join(HERE, 'riscv-tests-env'), join(RISCV_TESTS, 'macros/scalar')],
        runtime: false,
      });
      yield [`riscv-tests/${suite}-${file.slice(0, -2)}`, program];
    }
  }
  if (onlyC) return;
  for (const port of ['published', 'fixed']) {
    const library = buildPort(port);
    for (const [what, adapter] of Object.entries(adapters)) {
      const sources = [join(HERE, 'runtime/rust_std.c'), adapter, library];
      yield [`${what}-${port}`, compile(zig, { sources, include: [GIFLIB] })];
    }
  }
}

const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex');
const sums = new Map();
if (!update) {
  for (const line of readFileSync(join(BUILT, 'SHA256SUMS'), 'utf8').trim().split('\n')) {
    const [hash, file] = line.split(/\s+/);
    sums.set(file, hash);
  }
}

let wrong = 0;
const built = [];
for (const [name, program] of programs(await findZig())) {
  const file = `${name}.fj`;
  const hash = sha256(program);
  built.push(`${hash}  ${file}`);
  if (update) {
    mkdirSync(join(BUILT, 'riscv-tests'), { recursive: true });
    writeFileSync(join(BUILT, file), program);
  }
  const verdict = update ? 'written' : sums.get(file) === hash ? 'identical' : 'DIFFERENT';
  wrong += verdict === 'DIFFERENT';
  console.log(`${verdict}  ${hash.slice(0, 16)}  ${String(program.length).padStart(6)} bytes  ${file}`);
}
if (update) writeFileSync(join(BUILT, 'SHA256SUMS'), built.sort((a, b) => (a.slice(66) < b.slice(66) ? -1 : 1)).join('\n') + '\n');
if (wrong) {
  console.error(`${wrong} program(s) differ from programs/built/SHA256SUMS`);
  process.exit(1);
}
