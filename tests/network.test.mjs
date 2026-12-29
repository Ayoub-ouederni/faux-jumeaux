// The network client, against servers that misbehave.
import assert from 'node:assert/strict';
import { once } from 'node:events';
import { createServer } from 'node:http';
import { after, test } from 'node:test';

import { Chain, NetworkTrouble, TESTNET } from '../js/stellar.mjs';

const servers = [];
async function serve(handler) {
  const server = createServer(handler).listen(0, '127.0.0.1');
  servers.push(server);
  await once(server, 'listening');
  return `http://127.0.0.1:${server.address().port}`;
}
after(() => servers.forEach((server) => server.close().closeAllConnections()));

const silent = () => serve(() => {});
const healthy = () => serve(async (request, response) => {
  let body = '';
  for await (const chunk of request) body += chunk;
  const { id } = JSON.parse(body);
  response.setHeader('content-type', 'application/json');
  response.end(JSON.stringify({ jsonrpc: '2.0', id, result: { status: 'healthy', latestLedger: 1234 } }));
});

test('a server that never answers is left for the next one', async () => {
  const chain = new Chain({ ...TESTNET, patience: 200, rpc: [await silent(), await healthy()] });
  assert.equal(await chain.ledger(), 1234);
  // The silent one is now last: no more waiting.
  const started = performance.now();
  assert.equal(await chain.ledger(), 1234);
  assert.ok(performance.now() - started < 150);
});

test('when nobody answers, the trouble has a name', async () => {
  const chain = new Chain({ ...TESTNET, patience: 50, rpc: [await silent()] });
  await assert.rejects(chain.ledger(), NetworkTrouble);
});
