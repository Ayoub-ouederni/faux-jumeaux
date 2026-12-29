#!/usr/bin/env node
// Serves the page on this computer. Nothing to install: node demo.mjs
import { execFile } from 'node:child_process';
import { createReadStream, statSync } from 'node:fs';
import { createServer } from 'node:http';
import { extname, join, normalize, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = fileURLToPath(new URL('.', import.meta.url));
const PORT = Number(process.env.PORT ?? 4105);
/** Everything the page needs. Nothing else is served. */
const SERVED = ['web', 'js', 'programs/built', 'tests/inputs', 'deployments', 'template'];
const TYPES = {
  '.html': 'text/html; charset=utf-8', '.css': 'text/css', '.js': 'text/javascript', '.mjs': 'text/javascript',
  '.json': 'application/json', '.wasm': 'application/wasm', '.woff2': 'font/woff2', '.svg': 'image/svg+xml',
  '.gif': 'image/gif', '.c': 'text/plain; charset=utf-8', '.md': 'text/plain; charset=utf-8',
};

const server = createServer((request, response) => {
  const refuse = (status) => response.writeHead(status, { 'content-type': 'text/plain' }).end(`${status}\n`);
  if (request.method !== 'GET' && request.method !== 'HEAD') return refuse(405);
  let path;
  try {
    path = normalize(decodeURIComponent(new URL(request.url, 'http://localhost').pathname)).slice(1);
  } catch {
    return refuse(400);
  }
  if (path === '') return response.writeHead(302, { location: '/web/' }).end();
  if (path.endsWith('/')) path += 'index.html';
  const file = join(ROOT, path);
  const allowed = SERVED.some((folder) => file.startsWith(join(ROOT, folder) + sep));
  let size;
  try {
    const found = statSync(file);
    if (!allowed || !found.isFile()) return refuse(404);
    ({ size } = found);
  } catch {
    return refuse(404);
  }
  response.writeHead(200, {
    'content-type': TYPES[extname(file)] ?? 'application/octet-stream', 'content-length': size, 'cache-control': 'no-cache',
  });
  if (request.method === 'HEAD') return response.end();
  createReadStream(file).pipe(response);
});

server.on('error', (error) => {
  console.error(error.code === 'EADDRINUSE'
    ? `Port ${PORT} is taken. Choose another one: PORT=4200 node demo.mjs`
    : error.message);
  process.exitCode = 1;
});
server.listen(PORT, '127.0.0.1', () => {
  const url = `http://localhost:${PORT}`;
  console.log(`\n  Faux Jumeaux is open at ${url}\n  Press Ctrl+C to close it.\n`);
  if (process.argv.includes('--no-open')) return;
  const [command, ...args] = { darwin: ['open'], win32: ['cmd', '/c', 'start'] }[process.platform] ?? ['xdg-open'];
  // If no browser can be opened from here, the address above is enough.
  execFile(command, [...args, url], () => {});
});
