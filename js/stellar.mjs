// Talks to the Faux Jumeaux contract. Works in a browser and in Node.
import {
  Account, Address, Asset, Contract, Keypair, Networks, Operation, Server, SorobanDataBuilder, StrKey,
  TransactionBuilder, assembleTransaction, hash, nativeToScVal, scValToNative, xdr,
} from './vendor/stellar-sdk.mjs';

export { Address, Asset, Keypair, Operation, StrKey };

export const TESTNET = {
  passphrase: Networks.TESTNET,
  /** The first that answers is used. */
  rpc: ['https://soroban-testnet.stellar.org', 'https://soroban-rpc.testnet.stellar.gateway.fm'],
  friendbot: 'https://friendbot.stellar.org',
  horizon: 'https://horizon-testnet.stellar.org',
  explorer: 'https://stellar.expert/explorer/testnet',
  /** Milliseconds a server has to answer. */
  patience: 12_000,
};
/** The contract of the native token on the test network. */
export const XLM = Asset.native().contractId(TESTNET.passphrase);
/** An address without a key, to read as anybody. */
const NOBODY = StrKey.encodeEd25519PublicKey(new Uint8Array(32));
/** Units in one XLM or one USDC. */
export const ONE = 10_000_000n;
/** Steps both programs may use together in one transaction, as in crates/contract/src/lib.rs. */
export const STEPS_PER_TRANSACTION = 1_100_000;
/** Ledgers to reveal a claim or to show a contest committed at the last moment, and fingerprints per call. Same file. */
export const REVEAL_GRACE = 120;
const RECORDS_PER_ENTRY = 1_024;
const RECORD = 32;
/** Seconds between two ledgers. */
export const LEDGER_SECONDS = 5;

/** Same numbers as crates/contract/src/error.rs. */
export const ERRORS = {
  1: ['NotAProgram', 'This file is not a .fj program, or its header lies.'],
  2: ['ProgramTooLarge', 'The program does not fit in one storage entry.'],
  3: ['ProgramNotFound', 'Nobody published a program with this hash.'],
  10: ['BadAmount', 'The amount held back must be positive.'],
  11: ['BadShare', 'The share of the hunter must be between 1 and 10,000 basis points.'],
  12: ['BadClaimWindow', 'Claims must be open for at least one ledger and at most a year.'],
  13: ['BadRevealDelay', 'The reveal delay must be between 1 ledger and a day.'],
  14: ['BadStepLimit', 'The step limit is zero or too large.'],
  15: ['BadTrialWindow', 'The trial window is too short or too long.'],
  16: ['SameProgram', 'The original and the rewrite are the same program.'],
  17: ['TokenTookAFee', 'The token delivered less than the amount asked.'],
  18: ['NumberTaken', 'Another pact has this number: choose a different one.'],
  19: ['BadContestWindow', 'Long claims need both a bond and a contest window, long enough to compute an answer.'],
  20: ['PactNotFound', 'There is no pact with this number.'],
  21: ['PactNotAccepted', 'The author of the rewrite has not accepted this pact yet.'],
  22: ['PactAlreadyAccepted', 'This pact was accepted: it can no longer be cancelled or accepted again.'],
  23: ['AlreadyPaid', 'A difference was already found and paid for.'],
  24: ['AlreadyReleased', 'Nobody found a difference in time, and the author was paid.'],
  25: ['PactCancelled', 'The client withdrew this pact before it was accepted.'],
  26: ['TooEarlyToRelease', 'The author cannot be paid while a claim may still arrive, or waits to be settled.'],
  30: ['ClaimsClosed', 'The deadline for new claims has passed.'],
  31: ['AlreadyCommitted', 'This exact commitment is already recorded.'],
  32: ['NoSuchCommitment', 'Nothing was committed for this pact, this account, this salt and this input.'],
  33: ['RevealTooEarly', 'The commitment is too recent: wait a few ledgers.'],
  34: ['RevealTooLate', 'The time to reveal this claim has passed.'],
  35: ['InputTooLong', 'The input is too long.'],
  36: ['NeedsTrial', 'This duel does not fit in one transaction: open a trial.'],
  40: ['TrialNotFound', 'There is no trial with this number.'],
  41: ['TrialOver', 'This trial already has its ruling.'],
  42: ['TrialExpired', 'This trial did not end in time. Commit the claim again to open a new one.'],
  43: ['DifferenceFound', 'A claim that comes first already proved a difference.'],
  44: ['NothingToSettle', 'No difference is waiting to be paid for.'],
  45: ['TooEarlyToSettle', 'An earlier claim may still succeed, or this one may still be contested.'],
  50: ['NothingToWithdraw', 'Nothing is waiting for this account.'],
  60: ['NoLongClaims', 'The terms of this pact do not allow long claims.'],
  61: ['LongClaimNotFound', 'There is no long claim with this number.'],
  62: ['BadSliceCount', 'Each run needs at least one slice, and a list has a largest size.'],
  63: ['BadList', 'This piece of the list has the wrong length, or the list is complete already.'],
  64: ['ListTooLate', 'The time to send the list has passed.'],
  65: ['ListIncomplete', 'The list is not complete.'],
  66: ['WrongEnding', 'This end of a run does not have the last fingerprint of its list.'],
  67: ['RunNotFinished', 'A run is not finished at the end of its list.'],
  68: ['NoDifference', 'The two runs do not make a difference that is paid for.'],
  69: ['WrongStage', 'This cannot be done to a long claim at this stage.'],
  70: ['ContestTooLate', 'The time to contest has passed.'],
  71: ['BadProof', 'The proof of the slice is not made as it should.'],
  72: ['WrongStart', 'What was shown is not what the slice starts from.'],
  73: ['PageMissing', 'The slice uses a page of memory that was not shown.'],
};

/** The contract said no, and why. */
export class Refused extends Error {
  constructor(code) {
    const [name, sentence] = ERRORS[code] ?? [`Error${code}`, 'The contract refused.'];
    super(`${name}: ${sentence}`);
    Object.assign(this, { name: 'Refused', code, reason: name, sentence });
  }
}

/** The network could not be reached, or did not take the transaction. */
export class NetworkTrouble extends Error {
  name = 'NetworkTrouble';
}

/** The call is correct, but asks for more than the network allows in one transaction. */
export class TooMuch extends Error {
  name = 'TooMuch';
}

/** What the network allows in one transaction. */
const LIMITS = { instructions: 400_000_000, writeBytes: 132_096, writes: 200, entries: 400 };

const wait = (milliseconds) => new Promise((resolve) => setTimeout(resolve, milliseconds));

/** A server that says nothing must not block everything: after a while, another one is asked. */
function within(milliseconds, promise) {
  let timer;
  const late = new Promise((_, reject) => {
    timer = setTimeout(() => reject(new Error(`no answer in ${milliseconds / 1000} s`)), milliseconds);
  });
  return Promise.race([promise, late]).finally(() => clearTimeout(timer));
}

/** Turns a failed call into an error with a name, using its diagnostic events. */
function explain(text, events = []) {
  if (/Error\(Budget, ExceededLimit\)/.test(text)) return new TooMuch('this needs more than one transaction');
  const errors = events.map((entry) => entry.event.body.v0)
    .filter(({ topics }) => topics[0]?.type === 'scvSymbol' && scValToNative(topics[0]) === 'error')
    .map(({ topics, data }) => ({ code: topics[1]?.error?.contractCode, story: [scValToNative(data)].flat()[0] }));
  // These words mark an error returned by a contract written in Rust: ours. Tokens have numbers too,
  // but they mean something else.
  const last = errors.at(-1);
  if (last?.code !== undefined && String(last.story).startsWith('escalating Ok(')) return new Refused(last.code);
  const reason = typeof errors[0]?.story === 'string' ? errors[0].story : text;
  // The state changed between the simulation and the execution: somebody else was faster.
  const outrun = /outside of the footprint/.test(reason);
  return Object.assign(new Error(reason), { name: 'CallFailed', details: text, outrun });
}

/** A Stellar network, seen through its RPC servers. */
export class Chain {
  #servers;
  /** The last transaction of each account: an account sends them one after the other. */
  #queues = new Map();

  constructor(network = TESTNET) {
    this.network = network;
    this.#servers = network.rpc.map((url) => new Server(url, { allowHttp: url.startsWith('http://') }));
  }

  /** Asks the servers in turn until one answers. An answer that is a refusal counts as an answer. */
  async #ask(question) {
    let trouble;
    for (let round = 0; round < 2; round++) {
      for (const server of [...this.#servers]) {
        try {
          return await within(this.network.patience, question(server));
        } catch (error) {
          if (error?.code === 404 || /not found/i.test(error?.message)) throw error;
          trouble = error;
          // This one goes to the back of the queue.
          this.#servers = [...this.#servers.filter((other) => other !== server), server];
        }
      }
      await wait(1500);
    }
    throw new NetworkTrouble(`the network does not answer (${trouble?.message ?? trouble})`, { cause: trouble });
  }

  async ledger() {
    return (await this.#ask((server) => server.getHealth())).latestLedger;
  }

  /** Waits until the network has closed the ledger `sequence`. */
  async waitForLedger(sequence, onTick = () => {}) {
    for (;;) {
      const now = await this.ledger();
      onTick(now);
      if (now >= sequence) return now;
      await wait(Math.max(1000, (sequence - now - 1) * LEDGER_SECONDS * 1000));
    }
  }

  /** Creates an account and fills it with test money. */
  async fund(address) {
    for (let attempt = 0; ; attempt++) {
      try {
        const answer = await within(30_000, fetch(`${this.network.friendbot}/?addr=${encodeURIComponent(address)}`));
        if (answer.ok || (await answer.text()).includes('already')) break;
        if (attempt === 3) throw new Error(`status ${answer.status}`);
      } catch (error) {
        if (attempt === 3) throw new NetworkTrouble(`friendbot does not answer (${error.message})`);
      }
      await wait(2000 * (attempt + 1));
    }
    // The RPC servers may be one ledger behind.
    for (let attempt = 0; attempt < 15; attempt++) {
      try {
        await this.#ask((server) => server.getAccount(address));
        return;
      } catch {
        await wait(1000);
      }
    }
    throw new NetworkTrouble('the new account does not show up');
  }

  async #build(source, ...operations) {
    return this.#draft(await this.#ask((server) => server.getAccount(source)), ...operations);
  }

  #draft(account, ...operations) {
    const builder = new TransactionBuilder(account, { fee: '10000', networkPassphrase: this.network.passphrase });
    for (const operation of operations) builder.addOperation(operation);
    return builder.setTimeout(120).build();
  }

  async #simulate(transaction) {
    const simulation = await this.#ask((server) => server.simulateTransaction(transaction));
    if (simulation.error) throw explain(simulation.error, simulation.events);
    return simulation;
  }

  /** Runs a call without sending anything. The `source` need not exist. */
  async view(operation, source = NOBODY) {
    const simulation = await this.#simulate(this.#draft(new Account(source, '0'), operation));
    return { value: decode(simulation.result?.retval), cost: costOf(simulation) };
  }

  /** Simulates and signs, but does not send. */
  async prepare(keypair, operation) {
    const draft = await this.#build(keypair.publicKey(), operation);
    const simulation = await this.#simulate(draft);
    const cost = costOf(simulation);
    for (const [resource, limit] of Object.entries(LIMITS)) {
      if (cost[resource] > limit) throw new TooMuch(`${resource}: ${cost[resource]}, and the limit is ${limit}`);
    }
    const transaction = assembleTransaction(draft, simulation).build();
    transaction.sign(keypair);
    return { transaction, cost };
  }

  /** The entries and the resources a call needs, as the simulation sees them now. */
  async outline(source, operation) {
    return this.#simulate(await this.#build(source, operation));
  }

  /**
   * Sends a call the contract is going to refuse, so that the refusal is on the ledger for all to see.
   * A refused call has no simulation, so what it needs comes from the `outline` of one that is accepted
   * and touches the same entries.
   */
  insist(keypair, operation, outline) {
    return this.#inTurn(keypair, async () => {
      const draft = await this.#build(keypair.publicKey(), operation);
      const transaction = assembleTransaction(draft, {
        ...outline,
        // The two calls are not quite the same: some margin. What is not used is given back.
        minResourceFee: String(3n * BigInt(outline.minResourceFee)),
        transactionData: new SorobanDataBuilder(outline.transactionData.build())
          .setResourceFee(3n * BigInt(outline.minResourceFee)),
      }).build();
      transaction.sign(keypair);
      return this.deliver({ transaction, cost: costOf(outline) });
    });
  }

  /** Sends a signed transaction and waits for its result. */
  async deliver({ transaction, cost }) {
    const sent = await this.#ask((server) => server.sendTransaction(transaction));
    if (sent.status === 'ERROR' || sent.status === 'TRY_AGAIN_LATER') {
      const why = sent.errorResult?.result?.type ?? sent.status;
      // Nothing was done: the same call can be prepared again.
      throw Object.assign(new NetworkTrouble(`the network refused the transaction (${why})`), { sent, outrun: true });
    }
    for (let attempt = 0; attempt < 60; attempt++) {
      const result = await this.#ask((server) => server.getTransaction(sent.hash));
      if (result.status === 'SUCCESS') {
        const { ledger } = result;
        return { hash: sent.hash, ledger, value: decode(result.returnValue), cost };
      }
      if (result.status === 'FAILED') {
        const error = explain('the transaction failed', result.diagnosticEventsXdr);
        throw Object.assign(error, { hash: sent.hash, ledger: result.ledger });
      }
      await wait(1000);
    }
    throw new NetworkTrouble(`no news of transaction ${sent.hash}`);
  }

  send(keypair, operation) {
    return this.#inTurn(keypair, () => this.#sendNow(keypair, operation));
  }

  #inTurn(keypair, work) {
    const address = keypair.publicKey();
    const done = (this.#queues.get(address) ?? Promise.resolve()).then(work);
    this.#queues.set(address, done.catch(() => {}));
    return done;
  }

  /** Prepares again when somebody else was faster, for example to open the next trial of a pact. */
  async #sendNow(keypair, operation) {
    for (let attempt = 0; ; attempt++) {
      try {
        return await this.deliver(await this.prepare(keypair, operation));
      } catch (error) {
        if (!error.outrun || attempt === 5) throw error;
        await wait(500 + Math.random() * 3000);
      }
    }
  }

  /** Sends operations that call no contract, such as opening a trustline. */
  sendClassic(keypair, ...operations) {
    return this.#inTurn(keypair, async () => {
      const transaction = await this.#build(keypair.publicKey(), ...operations);
      transaction.sign(keypair);
      return this.deliver({ transaction });
    });
  }

  /** Installs the contract and returns its address. */
  async deploy(keypair, wasm) {
    const installed = await this.send(keypair, Operation.uploadContractWasm({ wasm }));
    const created = await this.send(keypair, Operation.createCustomContract({
      address: Address.fromString(keypair.publicKey()),
      wasmHash: hash(wasm),
      salt: crypto.getRandomValues(new Uint8Array(32)),
    }));
    return { address: created.value, installed, created };
  }

  /** The SHA-256 of the code a contract runs, as the network stores it. */
  async codeOf(contract) {
    return hex(hash(await this.#ask((server) => server.getContractWasmByContractId(contract))));
  }

  /** The last ledger a contract is sure to live to, if nobody uses it any more. */
  async livesUntil(contract) {
    const { entries } = await this.#ask((server) => server.getLedgerEntries(new Contract(contract).getFootprint()));
    return entries[0]?.liveUntilLedgerSeq ?? 0;
  }

  /**
   * What a past transaction called, whether it succeeded, and the payments it made. Undefined if the network has
   * no trace of it.
   * @returns {Promise<{ successful: boolean, contract: string, method: string, args: any[],
   *   payments: { from: string, to: string, amount: bigint }[] } | undefined>}
   */
  async past(transaction) {
    const url = `${this.network.horizon}/transactions/${transaction}/operations`;
    const answer = await within(this.network.patience, fetch(url));
    if (answer.status === 404) return undefined;
    if (!answer.ok) throw new NetworkTrouble(`horizon answers ${answer.status}`);
    const [operation] = (await answer.json())._embedded.records;
    const [contract, method, ...args] = (operation.parameters ?? []).map(({ value }) => decode(xdr.ScVal.fromXDR(value, 'base64')));
    const payments = (operation.asset_balance_changes ?? []).filter(({ type }) => type === 'transfer')
      .map(({ from, to, amount }) => ({ from, to, amount: BigInt(amount.replace('.', '')) }));
    return { successful: operation.transaction_successful, contract, method, args, payments };
  }

  /** Something a contract keeps. Undefined if it is not there, or no longer. */
  async kept(contract, key, durability) {
    try {
      const entry = await this.#ask((server) => server.getContractData(contract, key, durability));
      return decode(entry.val.contractData.val);
    } catch (error) {
      if (error?.code === 404) return undefined;
      throw error;
    }
  }

  /**
   * What a contract has announced: every event whose name is in `names`, from the first ledger the servers remember
   * (a week ago) or after the `cursor` of the last answer.
   * @param {Record<string, number>} names how many topics each of them has, besides its name
   * @returns {Promise<{ events: { name: string, topics: any[], data: any, ledger: number }[], cursor: string }>}
   */
  async events(contract, names, cursor) {
    const topics = Object.entries(names).map(([name, count]) =>
      [nativeToScVal(name, { type: 'symbol' }).toXDR('base64'), ...Array.from({ length: count }, () => '*')]);
    const filters = [{ type: 'contract', contractIds: [contract], topics }];
    const events = [];
    for (;;) {
      const page = await this.#ask(async (server) => {
        // Servers forget at their own pace: a little margin.
        const start = cursor ? { cursor } : { startLedger: (await server.getHealth()).oldestLedger + 60 };
        return server.getEvents({ ...start, filters, limit: 1_000 });
      });
      for (const { topic, value, ledger } of page.events) {
        const [name, ...rest] = topic.map(decode);
        events.push({ name, topics: rest, data: decode(value), ledger });
      }
      // A cursor starts with the place of a ledger, in its 32 upper bits. A server only looks so far in one answer.
      const reached = Number(BigInt(page.cursor.split('-')[0]) >> 32n);
      const stuck = page.cursor === cursor;
      cursor = page.cursor;
      if (stuck || reached >= page.latestLedger) return { events, cursor };
    }
  }

  /** Balance of an account in a token, in the smallest unit. */
  async balance(token, owner) {
    const call = new Contract(token).call('balance', Address.fromString(owner).toScVal());
    return (await this.view(call, owner)).value;
  }
}

function decode(value) {
  return value === undefined ? undefined : scValToNative(value);
}

function costOf(simulation) {
  const { instructions, writeBytes, footprint } = simulation.transactionData.build().resources;
  const [reads, writes] = [footprint.readOnly.length, footprint.readWrite.length];
  return {
    instructions: Number(instructions), writeBytes: Number(writeBytes), writes, entries: reads + writes,
    fee: BigInt(simulation.minResourceFee),
  };
}

export const hex = (bytes) => Array.from(bytes, (byte) => byte.toString(16).padStart(2, '0')).join('');
export const fromHex = (text) => Uint8Array.from(text.match(/../g) ?? [], (pair) => parseInt(pair, 16));
/** The name of a program: the SHA-256 of its file. */
export const nameOf = (file) => hex(hash(file));
export const randomBytes = () => crypto.getRandomValues(new Uint8Array(32));

/** Whole numbers as the contract hashes them. */
function bigEndian(value, length) {
  const view = new DataView(new ArrayBuffer(length));
  for (let i = length, rest = BigInt(value); i > 0; rest >>= 8n) view.setUint8(--i, Number(rest & 255n));
  return new Uint8Array(view.buffer);
}
const join = (parts) => Uint8Array.from(parts.flatMap((part) => [...part]));
const revealed = (id, hunter, salt, input) => [u64(id), address(hunter), bytes(salt), bytes(input)];
const u32 = (value) => nativeToScVal(value, { type: 'u32' });
const u64 = (value) => nativeToScVal(BigInt(value), { type: 'u64' });
const bytes = (value) => nativeToScVal(typeof value === 'string' ? fromHex(value) : value, { type: 'bytes' });
const address = (value) => Address.fromString(value).toScVal();
/** Same fields as `Terms` in crates/contract/src/types.rs. */
const TERMS = {
  client: 'address', author: 'address', token: 'address', amount: 'i128', hunter_share: 'u32',
  original: 'bytes', rewrite: 'bytes', max_steps: 'u32', memory_factor: 'u32', claim_window: 'u32', reveal_delay: 'u32',
  trial_window: 'u32', bond: 'i128', contest_window: 'u32', about: 'string',
};
/** No memory clause, and no long claims. */
const PLAIN = { memory_factor: 0, bond: 0n, contest_window: 0 };
/** The most a pact allows, a billion steps. That many only fit in a long claim, so it needs a bond and a window. */
export const BILLION = { max_steps: 1_000_000_000, trial_window: 2_160 };

/** One deployed Faux Jumeaux contract. Every method that changes something takes the keypair that pays. */
export class FauxJumeaux {
  #contract;

  constructor(contractId, chain = new Chain()) {
    this.id = contractId;
    this.chain = chain;
    this.#contract = new Contract(contractId);
  }

  #send(keypair, method, ...args) {
    return this.chain.send(keypair, this.#contract.call(method, ...args));
  }

  async #view(source, method, ...args) {
    return this.chain.view(this.#contract.call(method, ...args), source);
  }

  publish(keypair, program) {
    return this.#send(keypair, 'publish', bytes(program));
  }

  async hasProgram(source, name) {
    return (await this.#view(source, 'has_program', bytes(name))).value;
  }

  /** The file of a published program, from its name. */
  async program(name) {
    const file = await this.chain.kept(this.id, nativeToScVal(['Program', fromHex(name)], { type: ['symbol', 'bytes'] }), 'persistent');
    if (!file) throw new Refused(3);
    return Uint8Array.from(file);
  }

  /** What the contract would rule, for free. */
  async duel(source, original, rewrite, input, maxSteps = 1_100_000, memoryFactor = 0) {
    const { value, cost } = await this.#view(
      source, 'duel', bytes(original), bytes(rewrite), bytes(input), u32(maxSteps), u32(memoryFactor));
    return { report: readReport(value), cost };
  }

  /** The same, in a transaction, so that anybody can see the answer of the contract. */
  async duelOnLedger(keypair, original, rewrite, input, maxSteps = 1_100_000, memoryFactor = 0) {
    const { value, ...result } = await this.#send(
      keypair, 'duel', bytes(original), bytes(rewrite), bytes(input), u32(maxSteps), u32(memoryFactor));
    return { ...result, report: readReport(value) };
  }

  async pact(source, id) {
    const { terms, claim_until, status: [status, winner], trials, forfeited } = (await this.#view(source, 'pact', u64(id))).value;
    return { ...terms, original: hex(terms.original), rewrite: hex(terms.rewrite), claim_until, status, winner, trials, forfeited };
  }

  async credit(source, token, owner) {
    return (await this.#view(source, 'credit', address(token), address(owner))).value;
  }

  /** Proposes a pact under a number nobody uses yet. The value is this number. */
  async propose(keypair, wanted) {
    const terms = { ...PLAIN, ...wanted };
    const type = Object.fromEntries(Object.entries(TERMS).map(([field, kind]) => [field, ['symbol', kind]]));
    const plain = Object.fromEntries(Object.keys(TERMS).map((field) => {
      if (terms[field] === undefined) throw new Error(`the terms need "${field}"`);
      const isHash = TERMS[field] === 'bytes' && typeof terms[field] === 'string';
      return [field, isHash ? fromHex(terms[field]) : terms[field]];
    }));
    for (;;) {
      // Short enough to be read aloud. If it is taken, the contract says so.
      const number = 1 + (crypto.getRandomValues(new Uint32Array(1))[0] % 999_999);
      try {
        return { ...(await this.#send(keypair, 'propose', u64(number), nativeToScVal(plain, { type }))), value: BigInt(number) };
      } catch (error) {
        if (error.reason !== 'NumberTaken') throw error;
      }
    }
  }

  accept(keypair, id) {
    return this.#send(keypair, 'accept', u64(id));
  }

  cancel(keypair, id) {
    return this.#send(keypair, 'cancel', u64(id));
  }

  /** What to announce before showing `input`. Must match `commitment` in crates/contract/src/claims.rs. */
  commitment(id, hunter, salt, input) {
    return hash(join([
      new TextEncoder().encode('faux-jumeaux/claim/1'),
      address(this.id).toXDR(), bigEndian(id, 8), address(hunter).toXDR(), salt, hash(input),
    ]));
  }

  commit(keypair, id, commitment) {
    return this.#send(keypair, 'commit', u64(id), bytes(commitment));
  }

  async reveal(keypair, id, hunter, salt, input) {
    const { value, ...result } = await this.#send(keypair, 'reveal', ...revealed(id, hunter, salt, input));
    return { ...result, report: readReport(value) };
  }

  /** What `commit` needs. A reveal that is refused for its commitment needs the same. */
  outlineOfCommit(source, id, commitment) {
    return this.chain.outline(source, this.#contract.call('commit', u64(id), bytes(commitment)));
  }

  /** What a call about a pact needs when it goes no further than reading the pact. */
  outlineOfPact(source, id) {
    return this.chain.outline(source, this.#contract.call('keep_alive', u64(id), u32(1)));
  }

  /** Sends `commit`, `reveal`, `release` or `cancel` knowing that it will be refused. */
  insist(keypair, outline, method, id, ...args) {
    const rest = { commit: ([commitment]) => [bytes(commitment)], reveal: (all) => revealed(id, ...all).slice(1) }[method];
    return this.chain.insist(keypair, this.#contract.call(method, u64(id), ...(rest?.(args) ?? [])), outline);
  }

  /** Opens a trial, for an input one transaction cannot judge. The value is its number. */
  openTrial(keypair, id, salt, input) {
    return this.#send(keypair, 'trial_open', u64(id), address(keypair.publicKey()), bytes(salt), bytes(input));
  }

  async stepTrial(keypair, id, trial, steps) {
    const { value, ...result } = await this.#send(keypair, 'trial_step', u64(id), u32(trial), u32(steps));
    return { ...result, trial: readTrial(value) };
  }

  async trial(source, id, trial) {
    return readTrial((await this.#view(source, 'trial', u64(id), u32(trial))).value);
  }

  settle(keypair, id) {
    return this.#send(keypair, 'settle', u64(id));
  }

  /**
   * Claims from beginning to end: commits, waits, reveals, and goes through a trial if one transaction
   * is not enough. `onProgress` gets `{ stage, ... }` before and after each transaction.
   */
  async claim(keypair, id, input, { delay, onProgress = () => {} } = {}) {
    const hunter = keypair.publicKey();
    const salt = await this.#announce(keypair, id, input, delay, onProgress);
    try {
      onProgress({ stage: 'revealing' });
      const revealed = await this.#patiently(() => this.reveal(keypair, id, hunter, salt, input));
      onProgress({ stage: 'ruled', ...revealed });
      return revealed;
    } catch (error) {
      if (error.reason !== 'NeedsTrial' && !(error instanceof TooMuch)) throw error;
    }

    onProgress({ stage: 'opening' });
    const opened = await this.openTrial(keypair, id, salt, input);
    onProgress({ stage: 'opened', ...opened, trial: opened.value });
    let steps = STEPS_PER_TRANSACTION;
    for (;;) {
      try {
        const { trial, ...result } = await this.stepTrial(keypair, id, opened.value, steps);
        if (trial.report) {
          onProgress({ stage: 'ruled', ...result, report: trial.report });
          return { ...result, report: trial.report, trial: opened.value };
        }
        onProgress({ stage: 'advanced', ...result, side: trial.side, steps: trial.steps });
      } catch (error) {
        // Some programs cost more per step than others: cut smaller.
        if (!(error instanceof TooMuch) || steps < 1000) throw error;
        steps = Math.floor(steps / 2);
      }
    }
  }

  /** Commits a claim and waits until it can be shown. Returns its salt. */
  async #announce(keypair, id, input, delay, onProgress) {
    const hunter = keypair.publicKey();
    const wanted = delay ?? (await this.pact(hunter, id)).reveal_delay;
    const salt = randomBytes();
    onProgress({ stage: 'committing' });
    const committed = await this.commit(keypair, id, this.commitment(id, hunter, salt, input)).catch(async (error) => {
      if (error.reason !== 'AlreadyCommitted') throw error;
      // Somebody saw it go by and recorded it first. That changes nothing: it still only works for this hunter.
      return { ledger: await this.chain.ledger() };
    });
    onProgress({ stage: 'committed', ...committed });
    await this.chain.waitForLedger(committed.ledger + wanted, (now) =>
      onProgress({ stage: 'waiting', left: Math.max(0, committed.ledger + wanted - now) }));
    return salt;
  }

  /**
   * Makes a long claim, up to the moment when anybody may contest it. `runs` comes from `Bench.longRuns`.
   * The value is the number of the claim; `settleLong` ends it, once nobody can contest any more.
   */
  async claimLong(keypair, id, input, runs, { delay, onProgress = () => {} } = {}) {
    const salt = await this.#announce(keypair, id, input, delay, onProgress);
    onProgress({ stage: 'opening' });
    const slices = runs.map(({ records }) => u32(records.length));
    const opened = await this.#patiently(() =>
      this.#send(keypair, 'long_open', ...revealed(id, keypair.publicKey(), salt, input), ...slices));
    const claim = opened.value;
    onProgress({ stage: 'opened', ...opened, claim });
    const list = runs.flatMap(({ records }) => records);
    for (let sent = 0; sent < list.length; sent += RECORDS_PER_ENTRY) {
      const part = join(list.slice(sent, sent + RECORDS_PER_ENTRY));
      const listed = await this.#send(keypair, 'long_list', u64(id), u32(claim), bytes(part));
      onProgress({ stage: 'listed', ...listed, listed: listed.value, of: list.length });
    }
    const endings = runs.map(({ ending }) => bytes(ending));
    const { value, ...answered } = await this.#send(keypair, 'long_answer', u64(id), u32(claim), ...endings);
    const report = readReport(value);
    onProgress({ stage: 'answered', ...answered, report });
    return { ...answered, value: claim, report };
  }

  async longClaim(source, id, claim) {
    return readLongClaim((await this.#view(source, 'long_claim', u64(id), u32(claim))).value);
  }

  /** What anybody needs to check a long claim: its input, and the fingerprints of both runs. */
  async longEvidence(id, claim, [originals, rewrites]) {
    const kept = (kind, ...rest) => this.chain.kept(
      this.id, nativeToScVal([kind, BigInt(id), claim, ...rest], { type: ['symbol', 'u64', 'u32', ...rest.map(() => 'u32')] }), 'temporary');
    const entries = Array.from({ length: Math.ceil((originals + rewrites) / RECORDS_PER_ENTRY) }, (_, i) => i);
    const [input, ...parts] = await Promise.all([kept('LongInput'), ...entries.map((entry) => kept('LongList', entry))]);
    if ([input, ...parts].includes(undefined)) throw new Error('this long claim is too old: what it showed is no longer kept');
    const records = parts.flatMap((part) =>
      Array.from({ length: part.length / RECORD }, (_, i) => Uint8Array.from(part.subarray(i * RECORD, (i + 1) * RECORD))));
    return { input: Uint8Array.from(input), lists: [records.slice(0, originals), records.slice(originals)] };
  }

  /** What to announce before contesting a slice. Must match `commitment` in crates/contract/src/long.rs. */
  contestCommitment(id, claim, challenger, salt, { slice, proof }) {
    return hash(join([
      new TextEncoder().encode('faux-jumeaux/contest/1'),
      address(this.id).toXDR(), bigEndian(id, 8), bigEndian(claim, 4), address(challenger).toXDR(), salt, bigEndian(slice, 4),
      hash(proof),
    ]));
  }

  /** Contests one slice of a long claim, as found by `Bench.findLie`. The value says whether it was false. */
  async contest(keypair, id, claim, { slice, proof }, { delay, onProgress = () => {} } = {}) {
    const [challenger, salt] = [keypair.publicKey(), randomBytes()];
    const wanted = delay ?? (await this.pact(challenger, id)).reveal_delay;
    onProgress({ stage: 'committing' });
    const announced = await this.#send(
      keypair, 'contest_commit', u64(id), u32(claim), bytes(this.contestCommitment(id, claim, challenger, salt, { slice, proof })));
    onProgress({ stage: 'committed', ...announced });
    await this.chain.waitForLedger(announced.ledger + wanted);
    const replayed = await this.#patiently(() => this.#send(
      keypair, 'contest', u64(id), u32(claim), address(challenger), bytes(salt), u32(slice), bytes(proof)));
    onProgress({ stage: 'replayed', ...replayed, wasFalse: replayed.value });
    return replayed;
  }

  /** Last ledger at which a long claim can still be proven false. */
  static contestsEnd({ contestUntil }, { reveal_delay: delay }) {
    return contestUntil + delay + REVEAL_GRACE;
  }

  settleLong(keypair, id, claim) {
    return this.#send(keypair, 'long_settle', u64(id), u32(claim));
  }

  withdrawLong(keypair, id, claim) {
    return this.#send(keypair, 'long_withdraw', u64(id), u32(claim));
  }

  /** Servers may still be one ledger behind the one that said it was time. */
  async #patiently(call) {
    for (let attempt = 0; ; attempt++) {
      try {
        return await call();
      } catch (error) {
        if (error.reason !== 'RevealTooEarly' || attempt === 5) throw error;
        await wait(2000);
      }
    }
  }

  release(keypair, id) {
    return this.#send(keypair, 'release', u64(id));
  }

  withdraw(keypair, token, to) {
    return this.#send(keypair, 'withdraw', address(token), address(keypair.publicKey()), address(to));
  }

  keepAlive(keypair, id, ledgers) {
    return this.#send(keypair, 'keep_alive', u64(id), u32(ledgers));
  }
}

const answer = ({ steps, pages, exit_code, output_len, output }) =>
  ({ steps, pages, exitCode: exit_code, outputLength: output_len, output: hex(output) });

/** `side` says which program is running, and `steps` how far it is, unless there is a `report`. */
function readTrial({ hunter, input, expires, waits_until, stage: [stage, ...rest] }) {
  const trial = { hunter, input: hex(input), expires, waitsUntil: waits_until };
  if (stage === 'Ruled') return { ...trial, report: readReport(rest[0]) };
  if (stage === 'Rewrite') return { ...trial, side: 1, original: answer(rest[0]), steps: rest[1] };
  return { ...trial, side: 0, steps: rest[0] };
}

/** `slice` is the one that was proven false, if there is one. */
function readLongClaim({ stage: [stage, ...rest], ...claim }) {
  const answered = stage === 'Answered' || stage === 'Upheld';
  return {
    hunter: claim.hunter, input: hex(claim.input), slices: [claim.original_slices, claim.rewrite_slices], listed: claim.listed,
    listUntil: claim.list_until, waitsUntil: claim.waits_until, expires: claim.expires, stage,
    ...(answered && { report: readReport(rest[0]) }),
    ...(stage === 'Answered' && { contestUntil: rest[1] }),
    ...(stage === 'Refuted' && { slice: rest[0] }),
  };
}

function readReport(report) {
  return {
    verdict: report.verdict[0],
    difference: report.difference,
    input: hex(report.input),
    original: answer(report.original),
    rewrite: answer(report.rewrite),
    firstDifference: report.first_difference ?? null,
  };
}
