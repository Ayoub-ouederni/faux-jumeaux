#!/usr/bin/env node
// The connector for coding agents: an MCP server over stdin and stdout, with nothing to install. Each tool runs one
// command of fj.mjs in a process of its own, so a long hunt can be cancelled and never blocks the others.
//
// Whatever moves money is prepared first, shown to the person in a dialog of their own application, and sent only if
// they say yes. Without such a dialog nothing is sent: the answer is the command they can type themselves.
//
// Speaks revision 2026-07-28 of the protocol, where each request stands alone, and the older ones that start with
// "initialize".
import { spawn } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { createInterface } from 'node:readline';
import { fileURLToPath } from 'node:url';

const FJ = fileURLToPath(new URL('fj.mjs', import.meta.url));
/** Where the names of files start from: the project the agent works on. */
const PROJECT = process.env.CLAUDE_PROJECT_DIR ?? process.cwd();
const MODERN = ['2026-07-28'];
const FORMER = ['2025-11-25', '2025-06-18', '2025-03-26', '2024-11-05'];
const SERVER = { name: 'faux-jumeaux', title: 'Faux Jumeaux', version: '1.1.0' };
/** Milliseconds a person has to answer. */
const PATIENCE = 3_600_000;

const INSTRUCTIONS = `Faux Jumeaux looks for an input on which an original program and its rewrite do not answer the same.
Use it while you rewrite code, for example from C to Rust: compile both with the same adapter, hunt, fix the rewrite, compile
and hunt again until nothing comes out. Never say that two programs are identical: say that nothing was found in so many
inputs. Do not make a difference go away by changing the original or by leaving the input out of scope without asking the person.
open_pact, accept_pact and claim_pact move money of the Stellar test network: the person confirms in a dialog. Never send
these with fj.mjs in a terminal instead.`;

const text = (description) => ({ type: 'string', description });
const list = (description) => ({ type: 'array', items: { type: 'string' }, description });
const number = (description, minimum, maximum) => ({ type: 'number', description, minimum, maximum });
const PAIR = { original: text('The .fj file of the original.'), rewrite: text('The .fj file of the rewrite.') };
const INPUT = 'The name of a file, or hex:00ff12, or the text itself.';
const PACT = { type: 'integer', description: 'The number of the pact.', minimum: 1 };
const ACCOUNT = text('Name of the test account on this computer that acts.');

/**
 * `words` and `options` turn the arguments into a command line. `asks` marks what needs the yes of the person.
 */
const TOOLS = [
  {
    name: 'compile',
    title: 'Compile a program to compare',
    description: `Compiles an adapter and a library into a .fj program. Do it twice, with the same adapter: once with the original,
once with the rewrite. The adapter is a small C file whose main() reads the input with fj_read, calls the function, and writes
its answer with fj_write or fj_write_int: see template/adapter.c and programs/runtime/fj.h in Faux Jumeaux. Sources are C files, and for
Rust a .rs file, a Cargo.toml or its folder; the Rust function must be #[no_mangle] pub extern "C". The C compiler is
downloaded the first time (50 MB); Rust must be there already.`,
    needs: { sources: list('The adapter, then the sources of the library.'), output: text('The file to write. Ends in .fj.') },
    may: { include: list('Folders with C headers.'), define: list('C macros to define, as NAME or NAME=VALUE.') },
    hints: { readOnlyHint: false, destructiveHint: false, idempotentHint: true, openWorldHint: false },
    command: ({ sources, output, include, define }) => {
      if (!output.endsWith('.fj')) throw new Error('output must end in .fj');
      return ['build', sources, { output, include, define }];
    },
  },
  {
    name: 'compare',
    title: 'Compare on one input',
    description: `Runs the original and the rewrite on one input, on the simulated processor of the contract, and gives the verdict and
both answers. Same: they agree. DifferentOutput, RewriteCrashed, RewriteTooSlow: a difference. The other verdicts settle nothing.`,
    needs: { ...PAIR, input: text(INPUT) },
    hints: { readOnlyHint: true, openWorldHint: false },
    command: ({ original, rewrite, input }) => ['compare', [original, rewrite, input], {}],
  },
  {
    name: 'hunt',
    title: 'Hunt for a difference',
    description: `Looks for an input that separates the original from the rewrite: tries the examples, then damages them thousands of times,
keeping what reaches new code. Returns the shortest such input it can find, exactly, with both answers. If nothing is found,
that is not a proof: report how many inputs were tried and really compared.`,
    needs: { ...PAIR },
    may: {
      examples: list(`Inputs both programs understand, as varied as possible, and those that separated them before. Each: ${INPUT}`),
      seconds: number('How long to look. 30 unless said otherwise.', 1, 900),
      seed: { type: 'integer', description: 'The same seed tries the same inputs in the same order.', minimum: 1, maximum: 4294967295 },
      save_to: text('Where to write the input that separates them, to keep it as an example.'),
    },
    hints: { readOnlyHint: false, destructiveHint: false, openWorldHint: false },
    command: ({ original, rewrite, examples = [], seconds = 30, seed, save_to: output }) =>
      ['hunt', [original, rewrite, ...examples], { seconds, seed, output }],
  },
  {
    name: 'read_pact',
    title: 'Read a pact',
    description: `Reads a pact on the Stellar test network: the two programs, the money locked on "these two are the same", who gets it, until
when a difference can be shown, and where it stands. Sends nothing.`,
    needs: { pact: PACT },
    hints: { readOnlyHint: true, openWorldHint: true },
    command: ({ pact }) => ['show', [pact], {}],
  },
  {
    name: 'open_pact',
    title: 'Open a pact (asks the person)',
    description: `Prepares a pact: test money locked on "the original and the rewrite are the same", which goes in part to whoever shows a
difference in time, and to the author of the rewrite otherwise. The person sees it in a dialog, and nothing is sent before they
say yes. Hunt first: a pact on programs that differ is lost.`,
    needs: { ...PAIR },
    may: {
      amount: number('XLM of the test network to lock. 100 unless said otherwise.', 1e-7, 1e9),
      hunter_percent: number('Part of whoever shows a difference; the rest goes back to the client. 50 unless said otherwise.', 0.01, 100),
      days: number('How long differences can be shown. 1 unless said otherwise.', 0.01, 90),
      author: text('Address (G…) of the author of the rewrite, who must accept. A test account of this computer unless said otherwise.'),
      about: text('What is compared, in one sentence.'),
      memory_factor: number('A rewrite that needs more than this many times the memory of the original is different.', 0, 1000),
      as: ACCOUNT,
    },
    asks: true,
    command: ({ original, rewrite, amount, hunter_percent: share, days, author, about, memory_factor: memory, as }) =>
      ['open', [original, rewrite], { amount, share, days, author, about, memory, as }],
  },
  {
    name: 'accept_pact',
    title: 'Accept a pact (asks the person)',
    description: `Prepares the acceptance of a pact by the author of the rewrite: from then on, differences can be shown. The person sees it in
a dialog, and nothing is sent before they say yes.`,
    needs: { pact: PACT },
    may: { as: ACCOUNT },
    asks: true,
    command: ({ pact, as }) => ['accept', [pact], { as }],
  },
  {
    name: 'claim_pact',
    title: 'Claim a pact (asks the person)',
    description: `Prepares a claim: an input that separates the two programs of a pact. It is tried here first, and goes no further if the
contract would not pay. The person sees it in a dialog, and nothing is sent before they say yes. The contract then runs both
programs itself, and pays.`,
    needs: { pact: PACT, input: text(INPUT) },
    may: { as: ACCOUNT },
    asks: true,
    command: ({ pact, input, as }) => ['claim', [pact, input], { as, 'no-wait': true }],
  },
].map((tool) => ({ may: {}, hints: { readOnlyHint: false, destructiveHint: true, idempotentHint: false, openWorldHint: true }, ...tool }));

const LISTED = TOOLS.map(({ name, title, description, needs, may, hints: annotations }) => ({
  name, title, description: description.replace(/\n/g, ' '), annotations,
  inputSchema: { type: 'object', properties: { ...needs, ...may }, required: Object.keys(needs), additionalProperties: false },
}));

/** Refuses arguments that do not fit, with a sentence the agent can act on. */
function check({ needs, may }, given) {
  const known = { ...needs, ...may };
  for (const name of Object.keys(needs)) if (given[name] === undefined) throw new Error(`${name} is missing`);
  for (const [name, value] of Object.entries(given)) {
    if (!Object.hasOwn(known, name)) throw new Error(`${name} is not an argument of this tool: ${Object.keys(known).join(', ')}`);
    const { type, minimum, maximum } = known[name];
    const fits = {
      string: () => typeof value === 'string',
      array: () => Array.isArray(value) && value.every((one) => typeof one === 'string'),
      number: () => Number.isFinite(value) && value >= minimum && value <= maximum,
      integer: () => Number.isSafeInteger(value) && value >= minimum && value <= (maximum ?? Infinity),
    }[type]();
    if (!fits) throw new Error(`${name} must be ${type === 'array' ? 'a list of strings' : `a${type === 'integer' ? 'n' : ''} ${type}`}${
      minimum === undefined ? '' : `, from ${minimum}${maximum ? ` to ${maximum}` : ''}`}`);
  }
}

/** The words of a command line. Those of the person come after "--", so that none is taken for an option. */
function line([command, words, options]) {
  const flags = Object.entries(options).flatMap(([name, value]) => [value ?? []].flat()
    .map((one) => (one === true ? `--${name}` : `--${name}=${one}`)));
  return [command, ...flags, '--', ...words.map(String)];
}

/** The same, for somebody to paste in a terminal. */
const typed = (words) => ['node', FJ, ...words].map((word) => (/^[\w@%+=:,./-]+$/.test(word) ? word : `'${word.replaceAll("'", "'\\''")}'`)).join(' ');

/** Runs fj.mjs, and returns what it found out. */
function fj(command, { signal, onNews = () => {} }) {
  return new Promise((resolve, reject) => {
    const child = spawn(process.execPath, [FJ, ...line(command)], { cwd: PROJECT, signal, stdio: ['ignore', 'pipe', 'pipe'] });
    let answer = '';
    child.stdout.setEncoding('utf8').on('data', (data) => { answer += data; });
    createInterface({ input: child.stderr }).on('line', (news) => news.trim() && onNews(news.trim()));
    child.on('error', reject);
    child.on('close', () => {
      try {
        const { error, ...result } = JSON.parse(answer);
        const { transactions } = result;
        if (error) reject(new Error(transactions ? `${error}\nBefore that, this was sent: ${JSON.stringify(transactions)}` : error));
        else resolve(result);
      } catch {
        reject(new Error('fj.mjs stopped without an answer'));
      }
    });
  });
}

const json = ([command, words, options], more) => [command, words, { ...options, json: true, ...more }];
const say = (result, isError = false) => ({
  content: [{ type: 'text', text: typeof result === 'string' ? result : JSON.stringify(result, null, 2) }],
  ...(typeof result === 'object' && { structuredContent: result }), isError,
});

/** What waits for the yes of the person, by a name nobody can guess. */
const waiting = new Map();

const form = (plan) => ({
  mode: 'form',
  message: plan.message,
  requestedSchema: {
    type: 'object',
    properties: { send: { type: 'boolean', title: 'Send it', description: 'Test network only: this money is worth nothing.' } },
    required: ['send'],
  },
});

/** Nobody was asked: the person can still do it themselves. */
const byHand = (command, plan, why) => say({
  sent: false,
  summary: `${why}, so nothing was sent. Show the person what would be sent and the command, and let them type it. Do not run it yourself.`,
  would_send: plan.message, command: typed(line(command)),
});

/** Sends what was shown to the person, if they said yes. `plan` makes fj.mjs refuse if anything has changed since. */
async function conclude({ command, plan }, answer, { onNews }) {
  // Closed without a choice, or never shown: some applications say they have dialogs even when nobody is there.
  if (!answer || answer.action === 'cancel') return byHand(command, plan, 'The dialog was closed without an answer, or could not be shown');
  if (answer.action !== 'accept' || answer.content?.send !== true) {
    return say({ sent: false, summary: 'The person did not say yes. Nothing was sent. Do not try again unless they ask.' });
  }
  // Not cancelled half way: a transaction that has left cannot be called back.
  return say({ sent: true, ...await fj(json(command, { plan: plan.fingerprint }), { onNews }) });
}

/** @param asker what this client can do: `ask` puts a question now, `later` lets the client come back with the answer */
async function call({ name, arguments: given = {}, inputResponses, requestState }, { ask, later, signal, onNews }) {
  const tool = TOOLS.find((one) => one.name === name);
  if (!tool) throw Object.assign(new Error(`there is no tool called ${name}`), { code: -32602 });
  try {
    check(tool, given);
    const command = tool.command(given);
    if (!tool.asks) return say(await fj(json(command), { signal, onNews }));

    if (inputResponses || requestState) {
      const state = waiting.get(requestState);
      // One yes is good for one time, and for what was shown.
      waiting.delete(requestState);
      if (!state || state.until < Date.now() || state.asked !== JSON.stringify([name, given])) {
        return say('This answer does not go with a question that is still open. Nothing was sent. Start again.', true);
      }
      return await conclude(state, inputResponses?.send, { onNews });
    }
    const plan = await fj(json(command, { dry: true }), { signal, onNews });
    if (!plan.message) return say({ sent: false, ...plan });
    if (later) {
      const state = randomUUID();
      waiting.set(state, { command, plan, asked: JSON.stringify([name, given]), until: Date.now() + PATIENCE });
      return { resultType: 'input_required', inputRequests: { send: { method: 'elicitation/create', params: form(plan) } }, requestState: state };
    }
    if (ask) return await conclude({ command, plan }, await ask(form(plan), signal), { onNews });
    return byHand(command, plan, 'This application cannot ask the person');
  } catch (error) {
    if (signal.aborted) throw error;
    return say(error.message, true);
  }
}

// ---- The protocol: one JSON message per line.

const send = (message) => process.stdout.write(`${JSON.stringify({ jsonrpc: '2.0', ...message })}\n`);
const failure = (code, message, data) => Object.assign(new Error(message), { code, data });
/** What the client said it can do, for the revisions that say it once. */
let former = null;
/** Requests being answered, and questions of ours without an answer yet. */
const running = new Map();
const asked = new Map();

/** Puts a question to a client of a former revision. */
function ask(params, signal) {
  return new Promise((resolve, reject) => {
    const id = `ask-${randomUUID()}`;
    signal.addEventListener('abort', () => { asked.delete(id); reject(signal.reason); }, { once: true });
    asked.set(id, resolve);
    send({ id, method: 'elicitation/create', params });
  });
}

/** `elicitation: {}` means forms, as it did before there was anything else. */
const canAsk = ({ elicitation } = {}) => Boolean(elicitation && (elicitation.form || !elicitation.url));

async function answer({ id, method, params = {} }, signal) {
  const meta = params._meta ?? {};
  const version = meta['io.modelcontextprotocol/protocolVersion'];
  if (version !== undefined && !MODERN.includes(version)) {
    throw failure(-32022, 'Unsupported protocol version', { supported: [...MODERN, ...FORMER], requested: version });
  }
  const modern = version !== undefined || method === 'server/discover';
  const finish = (result, cache) => (modern ? {
    resultType: 'complete', ...result, ...(cache && { ttlMs: 3_600_000, cacheScope: 'public' }),
    _meta: { 'io.modelcontextprotocol/serverInfo': SERVER },
  } : result);
  switch (method) {
    case 'server/discover':
      return finish({ supportedVersions: MODERN, capabilities: { tools: {} }, instructions: INSTRUCTIONS }, true);
    case 'initialize':
      former = params.capabilities ?? {};
      return {
        protocolVersion: FORMER.includes(params.protocolVersion) ? params.protocolVersion : FORMER[0],
        capabilities: { tools: {} }, serverInfo: SERVER, instructions: INSTRUCTIONS,
      };
    case 'ping':
      return finish({});
    case 'tools/list':
      return finish({ tools: LISTED }, true);
    case 'tools/call': {
      const token = meta.progressToken;
      let progress = 0;
      const onNews = (message) => token !== undefined && running.has(id)
        && send({ method: 'notifications/progress', params: { progressToken: token, progress: ++progress, message } });
      const later = modern && canAsk(meta['io.modelcontextprotocol/clientCapabilities']);
      return finish(await call(params, { later, ask: !modern && canAsk(former ?? {}) ? ask : null, signal, onNews }));
    }
    default:
      throw failure(-32601, `there is no method called ${method}`);
  }
}

async function receive(message) {
  const { id, method, params, result } = message;
  if (method === undefined) {
    asked.get(id)?.(result);
    asked.delete(id);
  } else if (id === undefined) {
    if (method === 'notifications/cancelled') running.get(params?.requestId)?.abort();
  } else {
    const controller = new AbortController();
    running.set(id, controller);
    let reply;
    try {
      reply = { result: await answer(message, controller.signal) };
    } catch ({ code, message: words, data }) {
      reply = { error: { code: Number.isInteger(code) ? code : -32603, message: words, ...(data && { data }) } };
    }
    running.delete(id);
    if (!controller.signal.aborted) send({ id, ...reply });
  }
}

const input = createInterface({ input: process.stdin });
input.on('line', (words) => {
  if (!words.trim()) return;
  let message;
  try {
    message = JSON.parse(words);
  } catch {
    send({ id: null, error: { code: -32700, message: 'this is not JSON' } });
    return;
  }
  if (message === null || typeof message !== 'object' || Array.isArray(message)) {
    send({ id: null, error: { code: -32600, message: 'one message per line' } });
    return;
  }
  receive(message);
});
// The client is gone: stop the hunts. A transaction on its way ends by itself.
input.on('close', () => running.forEach((controller) => controller.abort()));
