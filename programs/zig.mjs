// Compiles C for the Faux Jumeaux machine with Zig, whose C compiler is a single download.
// Uses $ZIG if set, else a copy in .toolchain/, downloaded once and checked against its hash.

import { execFileSync, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { packElf } from '../js/image.mjs';

export const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const RUNTIME = join(ROOT, 'programs/runtime');
const VERSION = '0.16.0';
// From https://ziglang.org/download/index.json
const DOWNLOADS = {
  'darwin-arm64': ['aarch64-macos', 'b23d70deaa879b5c2d486ed3316f7eaa53e84acf6fc9cc747de152450d401489'],
  'darwin-x64': ['x86_64-macos', '0387557ed1877bc6a2e1802c8391953baddba76081876301c522f52977b52ba7'],
  'linux-arm64': ['aarch64-linux', 'ea4b09bfb22ec6f6c6ceac57ab63efb6b46e17ab08d21f69f3a48b38e1534f17'],
  'linux-x64': ['x86_64-linux', '70e49664a74374b48b51e6f3fdfbf437f6395d42509050588bd49abe52ba3d00'],
};

const FLAGS = [
  '-target', 'riscv32-freestanding-none', '-mcpu=generic_rv32+m', '-O2',
  '-ffreestanding', '-fno-builtin', '-fno-sanitize=undefined', '-w',
  '-ffunction-sections', '-fdata-sections', '-nostdlib', '-Wl,--gc-sections',
  // Division of 64-bit numbers and floating point, which the machine has no instructions for.
  '--rtlib=compiler-rt',
  '-T', join(RUNTIME, 'link.ld'),
];

/** Finds Zig, downloading it if needed. */
export async function findZig() {
  if (process.env.ZIG) return process.env.ZIG;
  const entry = DOWNLOADS[`${process.platform}-${process.arch}`];
  if (!entry) throw new Error('no known Zig download for this computer: install Zig 0.16.0 and set $ZIG');
  const [name, expected] = entry;
  const folder = `zig-${name}-${VERSION}`;
  const zig = join(ROOT, '.toolchain', folder, 'zig');
  if (existsSync(zig)) return zig;

  const url = `https://ziglang.org/download/${VERSION}/${folder}.tar.xz`;
  console.error(`Downloading ${url} (about 50 MB, once)`);
  const response = await fetch(url);
  if (!response.ok) throw new Error(`download failed: ${response.status}`);
  const archive = Buffer.from(await response.arrayBuffer());
  const actual = createHash('sha256').update(archive).digest('hex');
  if (actual !== expected) throw new Error(`wrong hash for ${url}: ${actual}`);
  mkdirSync(join(ROOT, '.toolchain'), { recursive: true });
  const file = join(ROOT, '.toolchain', `${folder}.tar.xz`);
  writeFileSync(file, archive);
  execFileSync('tar', ['-xJf', file, '-C', join(ROOT, '.toolchain')]);
  rmSync(file);
  return zig;
}

/** Runs a compiler. Returns what it prints; if it refuses, the error says why, in its own words. */
export function run(command, args, options = {}) {
  const { status, error, stdout, stderr } = spawnSync(command, args, { encoding: 'utf8', maxBuffer: 1 << 28, ...options });
  if (error) throw error;
  if (status !== 0) throw new Error(`the compiler refused:\n${stderr.trim().slice(0, 8000)}`);
  if (stderr.trim()) console.error(stderr.trimEnd());
  return stdout;
}

/** Compiles and links `sources` (C files or static libraries) into a `.fj` program. */
export function compile(zig, { sources, include = [], flags = [], runtime = true }) {
  const work = mkdtempSync(join(tmpdir(), 'fj-'));
  try {
    const elf = join(work, 'program.elf');
    const cache = join(ROOT, '.toolchain/cache');
    run(
      zig,
      [
        'cc', ...FLAGS, ...(runtime ? [`-I${join(RUNTIME, 'include')}`, `-I${RUNTIME}`] : []),
        ...include.map((folder) => `-I${folder}`), ...flags,
        ...(runtime ? ['runtime.c', 'libc.c', 'numbers.c'].map((file) => join(RUNTIME, file)) : []), ...sources, '-o', elf,
      ],
      { env: { ...process.env, ZIG_GLOBAL_CACHE_DIR: cache, ZIG_LOCAL_CACHE_DIR: cache } },
    );
    return packElf(readFileSync(elf));
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
}
