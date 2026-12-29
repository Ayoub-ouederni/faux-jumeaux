// Test accounts for people who have none. Kept outside this folder, readable by their owner only.
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { dirname, join } from 'node:path';

import { Keypair } from '../js/stellar.mjs';

const FILE = process.env.FJ_ACCOUNTS ?? join(homedir(), '.config/faux-jumeaux/testnet-accounts.json');

const read = () => (existsSync(FILE) ? JSON.parse(readFileSync(FILE, 'utf8')) : {});

/** The public addresses, by name. */
export const known = () =>
  Object.fromEntries(Object.entries(read()).map(([name, secret]) => [name, Keypair.fromSecret(secret).publicKey()]));

/** The account called `name`, made and filled with test money the first time. */
export async function account(name, chain) {
  const all = read();
  if (Object.hasOwn(all, name)) return Keypair.fromSecret(all[name]);
  const keypair = Keypair.random();
  await chain.fund(keypair.publicKey());
  mkdirSync(dirname(FILE), { recursive: true, mode: 0o700 });
  writeFileSync(FILE, `${JSON.stringify({ ...read(), [name]: keypair.secret() }, null, 2)}\n`, { mode: 0o600 });
  console.log(`  New test account "${name}": ${keypair.publicKey()}`);
  return keypair;
}
