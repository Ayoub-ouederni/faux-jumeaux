// Every way to cheat we could think of. Tried for real against the contract, by the page and by
// tools/evidence.mjs. Refusals are sent to the network too: each one leaves a transaction to look at.
import { nameOf, randomBytes } from './stellar.mjs';

/** On this input, the cheating programs of programs/cheats do something they should not. */
const THIRTEEN = Uint8Array.of(13);

/**
 * `run` gets a world, and answers `{ name, hash, cost, bad }`: the name of the refusal or of the verdict, and
 * the transaction. The world has
 * - `contract`, and `keys` of a client, an author and a hunter
 * - `files`: the programs by name, and `giant`, a small GIF that announces 400 million pixels
 * - `trap`: a pact with a long reveal delay, on two programs that disagree on 13
 * - `other()`: another pact
 * - `claim(original, rewrite, input)`: a new pact claimed from beginning to end
 */
export const CHEATS = [
  {
    title: 'Claim a difference that is not there',
    pitch: 'Send an input on which both programs agree, and hope.',
    expected: 'Same',
    async run({ claim }) {
      const { report, hash } = await claim('cheat-original', 'cheat-honest', Uint8Array.of(7));
      return { name: report.verdict, hash, bad: report.difference };
    },
  },
  {
    title: 'Copy somebody else’s claim',
    pitch: 'Watch the network, copy a claim as it is being opened, and put your own name on it.',
    expected: 'NoSuchCommitment',
    async run({ contract, trap, keys: { client: honest, hunter: thief } }) {
      const salt = randomBytes();
      const [mine, me] = [contract.commitment(trap, thief.publicKey(), salt, THIRTEEN), thief.publicKey()];
      await contract.commit(honest, trap, contract.commitment(trap, honest.publicKey(), salt, THIRTEEN));
      const outline = await contract.outlineOfCommit(me, trap, mine);
      return refusal(contract.insist(thief, outline, 'reveal', trap, me, salt, THIRTEEN));
    },
  },
  {
    title: 'Open the envelope at once',
    pitch: 'Seal a claim and open it immediately, before anybody can object.',
    expected: 'RevealTooEarly',
    async run({ contract, trap, keys: { hunter } }) {
      const [salt, me] = [randomBytes(), hunter.publicKey()];
      const commitment = contract.commitment(trap, me, salt, THIRTEEN);
      const outline = await contract.outlineOfCommit(me, trap, commitment);
      await contract.commit(hunter, trap, commitment);
      return refusal(contract.insist(hunter, outline, 'reveal', trap, me, salt, THIRTEEN));
    },
  },
  {
    title: 'Use a claim made for another pact',
    pitch: 'Seal a claim for one pact, then open it on another one that pays better.',
    expected: 'NoSuchCommitment',
    async run({ contract, trap, other, keys: { hunter } }) {
      const [salt, me, better] = [randomBytes(), hunter.publicKey(), await other()];
      await contract.commit(hunter, trap, contract.commitment(trap, me, salt, THIRTEEN));
      const outline = await contract.outlineOfCommit(me, better, contract.commitment(better, me, salt, THIRTEEN));
      return refusal(contract.insist(hunter, outline, 'reveal', better, me, salt, THIRTEEN));
    },
  },
  {
    title: 'Be paid twice',
    pitch: 'Prove a real difference, take the money, and claim it again.',
    expected: 'AlreadyPaid',
    async run({ contract, claim, keys: { hunter } }) {
      const { pact } = await claim('cheat-original', 'cheat-trespasser', THIRTEEN);
      const outline = await contract.outlineOfPact(hunter.publicKey(), pact);
      return refusal(contract.insist(hunter, outline, 'commit', pact, randomBytes()));
    },
  },
  {
    title: 'Leave with the money (the author)',
    pitch: 'The author of the rewrite asks for the money before the deadline.',
    expected: 'TooEarlyToRelease',
    run: async ({ contract, trap, keys: { author } }) =>
      refusal(contract.insist(author, await contract.outlineOfPact(author.publicKey(), trap), 'release', trap)),
  },
  {
    title: 'Take the money back (the client)',
    pitch: 'The client regrets the pact once the author has accepted it.',
    expected: 'PactAlreadyAccepted',
    run: async ({ contract, trap, keys: { client } }) =>
      refusal(contract.insist(client, await contract.outlineOfPact(client.publicKey(), trap), 'cancel', trap)),
  },
  {
    title: 'Never answer',
    pitch: 'A rewrite that loops for ever on 13, so that no transaction can ever finish.',
    expected: 'RewriteTooSlow',
    run: (world) => ruling(world, 'cheat-original', 'cheat-forever', THIRTEEN),
  },
  {
    title: 'Become another program',
    pitch: 'A rewrite that replaces its own code while it runs.',
    expected: 'RewriteCrashed',
    run: (world) => ruling(world, 'cheat-original', 'cheat-rewrites-itself', THIRTEEN),
  },
  {
    title: 'Look over the wall',
    pitch: 'A rewrite that reads outside its memory, to see the answer of the original.',
    expected: 'RewriteCrashed',
    run: (world) => ruling(world, 'cheat-original', 'cheat-trespasser', THIRTEEN),
  },
  {
    title: 'Say it does not count',
    pitch: 'A rewrite that declares the input “out of the agreement”. Only the original may.',
    expected: 'RewriteCrashed',
    run: (world) => ruling(world, 'cheat-original', 'cheat-dodger', THIRTEEN),
  },
  {
    title: 'Send a giant',
    pitch: 'A GIF of 48 bytes that announces 400 million pixels, to break the memory and fake a difference.',
    expected: 'OriginalOutOfMemory',
    run: (world) => ruling(world, 'gif-original', 'gif-published', world.files.giant),
  },
];

/** The name the contract gives to an attempt that must fail. */
async function refusal(attempt) {
  try {
    const { hash } = await attempt;
    return { name: 'It worked!', hash, bad: true };
  } catch (error) {
    if (!error.reason) throw error;
    return { name: error.reason, sentence: error.sentence, hash: error.hash };
  }
}

/** What the contract rules about two programs, in a transaction. */
async function ruling({ contract, files, keys: { hunter } }, original, rewrite, input) {
  const { report, hash, cost } = await contract.duelOnLedger(hunter, nameOf(files[original]), nameOf(files[rewrite]), input);
  return { name: report.verdict, hash, cost, paid: report.difference };
}
