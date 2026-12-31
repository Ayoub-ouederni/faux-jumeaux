// The connector for coding agents, spoken to as an application would, in both dialects of the protocol. No network.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { createInterface } from 'node:readline';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const ROOT = fileURLToPath(new URL('..', import.meta.url));
const pair = (name, rewrite) => ({ original: `programs/built/${name}-original.fj`, rewrite: `programs/built/${name}-${rewrite}.fj` });
const PACT = pair('drawing', 'fixed');

/** Starts the connector the way .mcp.json says. `person` answers the questions of the former dialect. */
function connect(t, person) {
  const { command, args } = JSON.parse(readFileSync(`${ROOT}.mcp.json`, 'utf8')).mcpServers['faux-jumeaux'];
  const folder = mkdtempSync(join(tmpdir(), 'fj-mcp-'));
  const child = spawn(command, args.map((word) => word.replace('${CLAUDE_PROJECT_DIR:-.}', '.')), {
    cwd: ROOT, stdio: ['pipe', 'pipe', 'inherit'], env: { ...process.env, FJ_ACCOUNTS: join(folder, 'accounts.json') },
  });
  t.after(() => { child.stdin.end(); rmSync(folder, { recursive: true }); });
  const answers = new Map();
  const notes = [];
  const write = (message) => child.stdin.write(`${JSON.stringify({ jsonrpc: '2.0', ...message })}\n`);
  createInterface({ input: child.stdout }).on('line', (words) => {
    const message = JSON.parse(words); // anything else on this stream would break the client
    if (message.method === 'elicitation/create') write({ id: message.id, result: person(message.params) });
    else if (message.method) notes.push(message);
    else answers.get(message.id)(message);
  });
  let last = 0;
  const ask = (method, params) => new Promise((resolve) => {
    answers.set(++last, resolve);
    write({ id: last, method, params });
  });
  /** A request of revision 2026-07-28, which says everything each time. */
  const modern = (method, params = {}, capabilities = {}) => ask(method, {
    ...params, _meta: { 'io.modelcontextprotocol/protocolVersion': '2026-07-28', 'io.modelcontextprotocol/clientCapabilities': capabilities },
  });
  return { ask, modern, write, notes, child };
}

test('says what it can do, in both dialects', async (t) => {
  const { ask, modern } = connect(t);
  const { result: found } = await modern('server/discover');
  assert.deepEqual([found.resultType, found.supportedVersions, found.cacheScope], ['complete', ['2026-07-28'], 'public']);
  const { result: hello } = await ask('initialize', { protocolVersion: '2025-11-25', capabilities: {}, clientInfo: {} });
  assert.equal(hello.protocolVersion, '2025-11-25');
  const { result: { tools } } = await ask('tools/list');
  assert.deepEqual(tools.map(({ name }) => name), ['compile', 'compare', 'hunt', 'read_pact', 'open_pact', 'accept_pact', 'claim_pact']);
  assert.deepEqual((await modern('tools/list')).result.tools, tools);
  const { error } = await ask('tools/list', { _meta: { 'io.modelcontextprotocol/protocolVersion': '1900-01-01' } });
  assert.equal(error.code, -32022);
  assert.equal((await ask('resources/list')).error.code, -32601);
});

test('finds the difference of giflib-rs 6.1.3, and none in the corrected version', async (t) => {
  const { modern } = connect(t);
  const hunt = (rewrite, more) => modern('tools/call', { name: 'hunt', arguments: { ...pair('gif', rewrite), examples: ['tests/inputs/treescap.gif'], ...more } });
  const [{ result: found }, { result: nothing }] = await Promise.all([hunt('published', { seconds: 60 }), hunt('fixed', { seconds: 5 })]);
  const { input, original, rewrite, ...find } = found.structuredContent;
  assert.equal(find.found, true);
  assert.notDeepEqual([original.output, original.exit_code], [rewrite.output, rewrite.exit_code]);
  assert.equal(nothing.structuredContent.found, false);
  assert.match(nothing.structuredContent.summary, /^Nothing found in [\d,]+ inputs/);
  // The exact input, given back, tells them apart again.
  const { result: again } = await modern('tools/call', { name: 'compare', arguments: { ...pair('gif', 'published'), input: `hex:${input.hex}` } });
  assert.equal(again.structuredContent.verdict, find.verdict);
  assert.deepEqual(again.structuredContent.original, original);
});

test('refuses what it does not understand, with a sentence', async (t) => {
  const { modern } = connect(t);
  const call = async (name, given) => (await modern('tools/call', { name, arguments: given })).result;
  for (const [name, given, words] of [
    ['compare', PACT, 'input is missing'],
    ['compare', { ...PACT, input: 'x', speed: 3 }, 'speed is not an argument'],
    ['hunt', { ...PACT, seconds: 1e6 }, 'seconds must be a number, from 1 to 900'],
    ['compare', { original: 'nowhere.fj', rewrite: 'nowhere.fj', input: 'x' }, 'There is no program called nowhere.fj'],
    ['compile', { sources: ['template/adapter.c'], output: 'template/adapter.c' }, 'output must end in .fj'],
    // Not an option: the words of the agent are never read as one.
    ['compile', { sources: ['--output=x.c'], output: 'x.fj' }, 'There is no file called --output=x.c'],
  ]) {
    const { isError, content: [{ text }] } = await call(name, given);
    assert.equal(isError, true);
    assert.ok(text.includes(words), text);
  }
  assert.equal((await modern('tools/call', { name: 'steal', arguments: {} })).error?.code ?? 0, -32602);
});

test('a hunt can be cancelled, and says how it goes', async (t) => {
  const { ask, write, notes } = connect(t);
  await ask('initialize', { protocolVersion: '2025-11-25', capabilities: {} });
  write({ id: 'long', method: 'tools/call', params: { name: 'hunt', arguments: { ...PACT, seconds: 60 }, _meta: { progressToken: 'p' } } });
  while (!notes.some(({ params }) => /inputs tried/.test(params.message))) await new Promise((resolve) => { setTimeout(resolve, 100); });
  write({ method: 'notifications/cancelled', params: { requestId: 'long' } });
  assert.deepEqual((await ask('ping')).result, {});
});

test('money: nothing leaves without the yes of the person', async (t) => {
  const seen = [];
  const { ask, modern } = connect(t, ({ message, requestedSchema }) => {
    seen.push(message);
    assert.deepEqual(requestedSchema.required, ['send']);
    return [{ action: 'decline' }, { action: 'cancel' }, { action: 'accept', content: { send: false } }, { action: 'accept' }][seen.length - 1];
  });
  const request = { name: 'open_pact', arguments: { ...PACT, amount: 25 } };
  const notSent = ({ result }) => assert.equal(result.structuredContent.sent, false);

  // An application without dialogs: the command, for the person to type.
  const { result: alone } = await modern('tools/call', request);
  assert.equal(alone.structuredContent.sent, false);
  assert.match(alone.structuredContent.command, /^node .*fj\.mjs open --amount=25 -- /);
  assert.match(alone.structuredContent.would_send, /Locked: 25 test XLM/);
  // One that only opens web pages has no dialog either.
  notSent(await modern('tools/call', request, { elicitation: { url: {} } }));

  // The current dialect: the client comes back with the answer.
  const dialogs = { elicitation: { form: {} } };
  const question = async () => (await modern('tools/call', request, dialogs)).result;
  const { resultType, inputRequests, requestState } = await question();
  assert.equal(resultType, 'input_required');
  assert.match(inputRequests.send.params.message, /TEST network/);
  const come = (inputResponses, state, asked = request) => modern('tools/call', { ...asked, inputResponses, requestState: state }, dialogs);
  notSent(await come({ send: { action: 'decline' } }, requestState));
  const yes = { send: { action: 'accept', content: { send: true } } };
  // A yes does not serve twice, nor for something else, nor without a question.
  const refused = ({ result }) => assert.match(result.content[0].text, /Nothing was sent/);
  refused(await come(yes, requestState));
  refused(await come(yes, 'made up'));
  refused(await come(yes, undefined));
  refused(await come(yes, (await question()).requestState, { ...request, arguments: { ...PACT, amount: 2500 } }));

  // The former one: the server asks.
  await ask('initialize', { protocolVersion: '2025-11-25', capabilities: { elicitation: {} } });
  for (let i = 0; i < 4; i++) notSent(await ask('tools/call', request));
  assert.equal(seen.length, 4);
});
