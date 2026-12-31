// Compiles Rust for the Faux Jumeaux machine: a package becomes a static library, which programs/zig.mjs links with
// an adapter. The standard library is rebuilt with it, so Rust must come with its source.

import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, statSync, writeFileSync } from 'node:fs';
import { basename, join, resolve } from 'node:path';

import { ROOT, run } from './zig.mjs';

export const RUST_VERSION = '1.101.0';
/** What a program needs besides its adapter when a part of it is in Rust. */
export const RUST_RUNTIME = join(ROOT, 'programs/runtime/rust_std.c');
const TARGET = 'riscv32im-risc0-zkvm-elf';

const environment = () => ({
  ...process.env,
  RUSTUP_TOOLCHAIN: process.env.RUSTUP_TOOLCHAIN ?? RUST_VERSION,
  // Building the standard library ourselves is not a stable feature yet.
  RUSTC_BOOTSTRAP: '1',
  // Without this, panic messages would carry the path of this folder into the program.
  RUSTFLAGS: '-Zunstable-options -Cpanic=immediate-abort',
});

/** Says how to get Rust, rather than let cargo fail with something obscure. */
function needRust(env) {
  const advice = `Compiling Rust needs rustup (https://rustup.rs), then:
  rustup toolchain install ${RUST_VERSION} --profile minimal --component rust-src`;
  let sysroot;
  try {
    sysroot = execFileSync('rustc', ['--print', 'sysroot'], { env, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] }).trim();
  } catch (error) {
    throw new Error(`${error.code === 'ENOENT' ? 'Rust is not installed.' : error.stderr.trim()}\n${advice}`);
  }
  if (!existsSync(join(sysroot, 'lib/rustlib/src/rust/library'))) throw new Error(`Rust is here without its source.\n${advice}`);
}

/** A package around a single file, for a function that has none. */
function wrap(file) {
  const path = resolve(file);
  const name = `alone_${basename(path, '.rs').replace(/\W/g, '_')}`;
  const folder = join(ROOT, 'target/alone', `${name}-${createHash('sha256').update(path).digest('hex').slice(0, 12)}`);
  mkdirSync(folder, { recursive: true });
  writeFileSync(join(folder, 'Cargo.toml'),
    `[package]\nname = "${name}"\nversion = "0.0.0"\nedition = "2021"\n\n[lib]\npath = ${JSON.stringify(path)}\n\n[workspace]\n`);
  return join(folder, 'Cargo.toml');
}

/** The manifest behind a source: a Cargo.toml, a folder that has one, or a .rs file. Null if this is not Rust. */
export function manifestOf(source) {
  if (basename(source) === 'Cargo.toml') return resolve(source);
  if (source.endsWith('.rs')) return wrap(source);
  if (statSync(source).isDirectory()) {
    if (!existsSync(join(source, 'Cargo.toml'))) throw new Error(`${source} is a folder without a Cargo.toml.`);
    return resolve(source, 'Cargo.toml');
  }
  return null;
}

/** Builds a package as a static library that C can call, and returns its path. */
export function compileRust(manifest, options = []) {
  const env = environment();
  needRust(env);
  const said = run('cargo', [
    'rustc', '--release', '--lib', '--crate-type', 'staticlib', '--manifest-path', manifest,
    '--target-dir', join(ROOT, 'target/programs'), '--target', TARGET, '-Zbuild-std=std,panic_abort',
    '--message-format=json-render-diagnostics',
    '--config', 'profile.release.panic="abort"', '--config', 'profile.release.lto=true',
    '--config', 'profile.release.codegen-units=1', ...options,
  ], { env });
  const libraries = said.split('\n').filter((line) => line.startsWith('{')).map((line) => JSON.parse(line))
    .filter(({ reason, manifest_path: path }) => reason === 'compiler-artifact' && path === manifest)
    .flatMap(({ filenames }) => filenames.filter((name) => name.endsWith('.a')));
  if (!libraries.length) throw new Error(`${manifest}: cargo made no library. Is there a [lib], or a src/lib.rs?`);
  return libraries.at(-1);
}
