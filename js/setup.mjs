// Puts the contract and the programs of the demo on a network. Used by tools/deploy.mjs, and by the
// page itself if the test network was reset.
import { FauxJumeaux, Keypair, NetworkTrouble, nameOf } from './stellar.mjs';

/** The programs every visitor needs, by file name in programs/built/. The others come when they are asked for. */
export const PROGRAMS = [
  'drawing-original', 'drawing-published', 'drawing-fixed',
  'gif-original', 'gif-published', 'gif-fixed',
  'cheat-original', 'cheat-honest', 'cheat-forever', 'cheat-rewrites-itself', 'cheat-trespasser',
  'cheat-glutton', 'cheat-dodger', 'template-original', 'template-rewrite',
];
/** The film, which takes a billion steps. */
export const FILM = ['film-original', 'film-published', 'film-fixed'];

/**
 * @param {Record<string, Uint8Array>} programs the files, by name
 * @param {(step: { what: string, hash?: string }) => void} onProgress
 */
export async function install(chain, keypair, { wasm, programs }, onProgress = () => {}) {
  const { address, installed, created } = await chain.deploy(keypair, wasm);
  onProgress({ what: 'contract code installed', ...installed });
  onProgress({ what: `contract created: ${address}`, ...created });
  const contract = new FauxJumeaux(address, chain);
  await publishAll(contract, keypair, programs, onProgress);
  return contract;
}

/**
 * Publishes programs. For those already there, this prolongs their life. An account can only send one
 * transaction per ledger, and anybody may publish: when there are many, new accounts share the work.
 */
export async function publishAll(contract, keypair, programs, onProgress = () => {}) {
  const waiting = Object.entries(programs);
  const helpers = Array.from({ length: Math.min(5, waiting.length >> 2) }, () => Keypair.random());
  await Promise.all([keypair, ...helpers].map(async (keypair) => {
    if (helpers.includes(keypair)) await contract.chain.fund(keypair.publicKey());
    for (let next = waiting.shift(); next; next = waiting.shift()) {
      const [name, file] = next;
      onProgress({ what: `program published: ${name}`, ...(await contract.publish(keypair, file)) });
    }
  }));
}

/** Is the contract there, with every program? False if the test network was reset. */
export async function isInstalled(contract, source, programs) {
  try {
    const present = await Promise.all(
      Object.values(programs).map((file) => contract.hasProgram(source, nameOf(file))),
    );
    return present.every(Boolean);
  } catch (error) {
    if (error instanceof NetworkTrouble) throw error;
    return false;
  }
}
