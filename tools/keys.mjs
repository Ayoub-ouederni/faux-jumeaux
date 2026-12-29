// Keys of the test accounts. They are made and kept by the Stellar CLI, outside this folder.
import { execFileSync } from 'node:child_process';

import { Keypair } from '../js/stellar.mjs';

const stellar = (...args) => execFileSync('stellar', args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] });

/** The keypair called `name`, created on first use. */
export function keypair(name) {
  const known = stellar('keys', 'ls').split('\n').map((line) => line.trim());
  if (!known.includes(name)) stellar('keys', 'generate', name);
  return Keypair.fromSecret(stellar('keys', 'secret', name).trim());
}
