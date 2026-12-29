// Puts the contract and the programs of the demo on a network. Used by tools/deploy.mjs, and by the
// page itself if the test network was reset.
import { FauxJumeaux, NetworkTrouble, nameOf } from './stellar.mjs';

/** Every program of the demo, by file name in programs/built/. */
export const PROGRAMS = [
  'drawing-original', 'drawing-published', 'drawing-fixed',
  'gif-original', 'gif-published', 'gif-fixed',
  'cheat-original', 'cheat-honest', 'cheat-forever', 'cheat-rewrites-itself', 'cheat-trespasser',
  'cheat-glutton', 'cheat-dodger', 'template-original', 'template-rewrite',
];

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

/** Publishes programs. For those already there, this prolongs their life. */
export async function publishAll(contract, keypair, programs, onProgress = () => {}) {
  for (const [name, file] of Object.entries(programs)) {
    onProgress({ what: `program published: ${name}`, ...(await contract.publish(keypair, file)) });
  }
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
