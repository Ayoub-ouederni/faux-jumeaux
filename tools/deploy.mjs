#!/usr/bin/env node
// Puts the contract and the programs of the demo on the Stellar test network, and writes down where.
//
//   node tools/deploy.mjs             install a new copy
//   node tools/deploy.mjs --refresh   prolong the life of the copy in deployments/testnet.json, and add new programs to it
//
// Uses the Stellar CLI only to keep the key of the deployer, called "faux-jumeaux-deployer".

import { readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

import { LINEUP } from '../js/lineup.mjs';
import { FILM, PROGRAMS, install, publishAll } from '../js/setup.mjs';
import { Chain, FauxJumeaux, TESTNET, nameOf } from '../js/stellar.mjs';
import { keypair } from './keys.mjs';

const ROOT = fileURLToPath(new URL('..', import.meta.url));
const RECORD = `${ROOT}deployments/testnet.json`;

const wasm = readFileSync(`${ROOT}js/contract.wasm`);
const programs = Object.fromEntries([...PROGRAMS, ...FILM, ...LINEUP].map((name) => [name, readFileSync(`${ROOT}programs/built/${name}.fj`)]));
const chain = new Chain();
const deployer = keypair('faux-jumeaux-deployer');
await chain.fund(deployer.publicKey());
const tell = ({ what, hash }) => console.log(`${what}\n    ${TESTNET.explorer}/tx/${hash}`);

let contract;
if (process.argv.includes('--refresh')) {
  contract = new FauxJumeaux(JSON.parse(readFileSync(RECORD, 'utf8')).contract, chain);
  await publishAll(contract, deployer, programs, tell);
} else {
  contract = await install(chain, deployer, { wasm, programs }, tell);
}
const record = {
  network: 'testnet',
  contract: contract.id,
  wasm: nameOf(wasm),
  programs: Object.fromEntries(Object.entries(programs).map(([name, file]) => [name, nameOf(file)])),
};
writeFileSync(RECORD, `${JSON.stringify(record, null, 2)}\n`);
console.log(`\nWritten to deployments/testnet.json\n${TESTNET.explorer}/contract/${contract.id}`);
