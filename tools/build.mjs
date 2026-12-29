#!/usr/bin/env node
// Compiles the contract and the machine used by the page, and puts them where the tools look for them.
//
//   node tools/build.mjs            compile and compare with the files in the repository
//   node tools/build.mjs --update   compile and replace them
//
// Needs Rust 1.101.0 with the wasm32v1-none target, and stellar-cli 30.1.0.

import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { copyFileSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const ROOT = fileURLToPath(new URL('..', import.meta.url));
const COMPILED = `${ROOT}target/wasm32v1-none/release/`;
const run = (command, ...args) => execFileSync(command, args, { cwd: ROOT, stdio: 'inherit' });

// wasm-opt is left out: it reshapes the loops of the machine, which makes every duel 13 % dearer.
run('stellar', 'contract', 'build', '--package', 'faux-jumeaux', '--optimize=false');
run('cargo', 'build', '--release', '--locked', '--package', 'faux-jumeaux-browser', '--target', 'wasm32v1-none');

const sha256 = (path) => createHash('sha256').update(readFileSync(path)).digest('hex');
let different = false;
for (const [compiled, kept] of [
  ['faux_jumeaux.wasm', 'js/contract.wasm'],
  ['faux_jumeaux_browser.wasm', 'js/machine.wasm'],
]) {
  if (process.argv.includes('--update')) copyFileSync(COMPILED + compiled, ROOT + kept);
  const [fresh, stored] = [sha256(COMPILED + compiled), sha256(ROOT + kept)];
  console.log(`${fresh === stored ? 'same     ' : 'DIFFERENT'}  ${fresh}  ${kept}`);
  different ||= fresh !== stored;
}
process.exitCode = different ? 1 : 0;
