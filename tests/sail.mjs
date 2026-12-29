#!/usr/bin/env node
// Is the processor of the contract a true RISC-V? Runs the programs of this repository, and thousands of random
// ones, on Sail, the model RISC-V International has adopted as the official one, and compares. The comparison
// itself is in crates/machine/tests/sail.rs.
//
//   node tests/sail.mjs                FJ_ROUNDS=10 for ten times as many random programs
//
// Needs Rust. Downloads Zig (50 MB) and the model (2 MB) once, each checked against its hash.
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { ROOT, findZig } from '../programs/zig.mjs';

const VERSION = '0.17.1';
// From https://github.com/riscv/sail-riscv/releases/tag/0.17.1
const DOWNLOADS = {
  'darwin-arm64': ['Mac-arm64', 'd4cb62003cac4e4b6771ea60477dc8d68ba0844e0afacb12ba1466bb9d801f3b'],
  'linux-arm64': ['Linux-aarch64', '6a322a627bbcb2fb378544521eede90f8a652bc018c41528774196618c9d39d8'],
  'linux-x64': ['Linux-x86_64', '840cc6e51834ad9ef2906bb96f948aee6d5e18ddbe6d40fc30310c58b9d8893d'],
};

async function findSail() {
  if (process.env.SAIL) return process.env.SAIL;
  const entry = DOWNLOADS[`${process.platform}-${process.arch}`];
  if (!entry) throw new Error('no known download of the model for this computer: build sail-riscv 0.17.1 and set $SAIL');
  const [name, expected] = entry;
  const toolchain = join(ROOT, '.toolchain');
  const folder = join(toolchain, `sail-riscv-${VERSION}`);
  const simulator = join(folder, `sail-riscv-${name}`, 'bin/sail_riscv_sim');
  if (existsSync(simulator)) return simulator;

  const url = `https://github.com/riscv/sail-riscv/releases/download/${VERSION}/sail-riscv-${name}.tar.gz`;
  console.log(`Downloading ${url} (once)`);
  const response = await fetch(url);
  if (!response.ok) throw new Error(`download failed: ${response.status}`);
  const archive = Buffer.from(await response.arrayBuffer());
  const actual = createHash('sha256').update(archive).digest('hex');
  if (actual !== expected) throw new Error(`wrong hash for ${url}: ${actual}`);
  mkdirSync(folder, { recursive: true });
  execFileSync('tar', ['-xzf', '-', '-C', folder], { input: archive });
  return simulator;
}

const [zig, simulator] = [await findZig(), await findSail()];
const desk = mkdtempSync(join(tmpdir(), 'fj-sail-'));
try {
  const [source, referee] = [join(ROOT, 'tests/sail'), join(desk, 'referee.elf')];
  const cache = join(ROOT, '.toolchain/cache');
  execFileSync(zig, [
    'cc', '-target', 'riscv32-freestanding-none', '-mcpu=generic_rv32+m+zicsr', '-O1', '-ffreestanding', '-fno-builtin',
    '-fno-sanitize=undefined', '-nostdlib', '-T', join(source, 'link.ld'), join(source, 'entry.S'), join(source, 'referee.c'), '-o', referee,
  ], { stdio: 'inherit', env: { ...process.env, ZIG_GLOBAL_CACHE_DIR: cache, ZIG_LOCAL_CACHE_DIR: cache } });
  execFileSync('cargo', ['test', '--locked', '--package', 'faux-jumeaux-machine', '--test', 'sail', '--', '--ignored', '--nocapture'], {
    cwd: ROOT, stdio: 'inherit',
    env: { ...process.env, FJ_SAIL: simulator, FJ_SAIL_REFEREE: referee, FJ_SAIL_CONFIG: join(source, 'rv32im.json'), FJ_SAIL_DESK: desk },
  });
} catch (error) {
  // The tests have already said what is wrong.
  if (!error.status) throw error;
  process.exitCode = 1;
} finally {
  rmSync(desk, { recursive: true, force: true });
}
