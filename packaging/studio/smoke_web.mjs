// Opens a web build of Studio in a headless Chrome and waits for its log-in
// page: a build that compiles can still stop at its first `dart:io` call and
// show nothing. The page must also say nothing in its console: a release
// build writes there only what it did not catch (a view model or a widget
// that threw is drawn as a fault card, and the page still reaches `#/login`).
//
//   node smoke_web.mjs <directory of the build> [<chrome>]
//
// No packages: Node 22 has the WebSocket client that the DevTools protocol of
// Chrome needs.
import { spawn } from 'node:child_process';
import { createServer } from 'node:http';
import { mkdtemp, readFile, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { extname, join, normalize } from 'node:path';

const [root, chrome = 'google-chrome'] = process.argv.slice(2);
if (!root) throw new Error('usage: smoke_web.mjs <directory> [<chrome>]');
const LIMIT_MS = 60_000;
const TYPES = {
  '.html': 'text/html', '.js': 'text/javascript', '.mjs': 'text/javascript',
  '.wasm': 'application/wasm', '.json': 'application/json', '.png': 'image/png',
};
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

let probed = false;
const server = createServer(async (req, res) => {
  const path = new URL(req.url, 'http://x').pathname;
  // a gateway that asks for a session
  if (path.startsWith('/api/')) {
    probed ||= path === '/api/me';
    res.writeHead(path === '/api/me' ? 401 : 404).end();
    return;
  }
  try {
    const file = join(root, normalize(path === '/' ? '/index.html' : path));
    const body = await readFile(file);
    res.writeHead(200, {
      'content-type': TYPES[extname(file)] ?? 'application/octet-stream',
      'cross-origin-opener-policy': 'same-origin',
      'cross-origin-embedder-policy': 'require-corp',
    }).end(body);
  } catch {
    res.writeHead(404).end();
  }
});
await new Promise((done) => server.listen(0, '127.0.0.1', done));
const page = `http://127.0.0.1:${server.address().port}/`;

const profile = await mkdtemp(join(tmpdir(), 'studio-smoke-'));
const browser = spawn(chrome, [
  '--headless=new', '--no-sandbox', '--no-first-run', '--remote-debugging-port=0',
  '--enable-unsafe-swiftshader', '--window-size=1400,900', `--user-data-dir=${profile}`,
  'about:blank',
], { stdio: 'ignore' });
let spawnError;
browser.on('error', (e) => { spawnError = e; });

const faults = [];
const said = [];
let url = '';
try {
  const end = Date.now() + LIMIT_MS;
  let port;
  while (!port) {
    if (spawnError) throw spawnError;
    if (Date.now() > end) throw new Error('Chrome does not answer');
    await sleep(200);
    port = await readFile(join(profile, 'DevToolsActivePort'), 'utf8')
      .then((t) => t.split('\n')[0], () => undefined);
  }
  const tabs = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
  const ws = new WebSocket(tabs.find((t) => t.type === 'page').webSocketDebuggerUrl);
  await new Promise((done, failed) => { ws.onopen = done; ws.onerror = failed; });
  let last = 0;
  const waiting = new Map();
  const ask = (method, params = {}) => new Promise((done) => {
    waiting.set(++last, done);
    ws.send(JSON.stringify({ id: last, method, params }));
  });
  ws.onmessage = ({ data }) => {
    const m = JSON.parse(data);
    waiting.get(m.id)?.(m.result);
    if (m.method === 'Runtime.exceptionThrown') {
      const d = m.params.exceptionDetails;
      faults.push(d.exception?.description ?? d.text);
    } else if (m.method === 'Runtime.consoleAPICalled') {
      said.push(m.params.args.map((a) => a.value ?? a.description).join(' '));
      console.log('page:', said.at(-1));
    }
  };
  await ask('Runtime.enable');
  await ask('Page.enable');
  await ask('Page.navigate', { url: page });
  const there = () => url.endsWith('#/login') && probed;
  while (!there() && !faults.length && Date.now() < end) {
    await sleep(250);
    url = (await ask('Runtime.evaluate', { expression: 'location.href' }))?.result?.value ?? '';
  }
  // what fails right after the first frame
  if (there()) await sleep(2000);
  ws.close();
} finally {
  const gone = new Promise((done) => browser.on('exit', done));
  if (browser.kill()) await gone;
  server.close();
  await rm(profile, { recursive: true, force: true, maxRetries: 5 });
}
if (faults.length || !url.endsWith('#/login') || !probed) {
  console.error(`no log-in page: at ${url || 'nothing'}, gateway asked: ${probed}`);
  for (const f of faults) console.error(f);
  process.exit(1);
}
if (said.length) {
  console.error(`the log-in page wrote ${said.length} line(s) to its console: a fault it did not catch`);
  process.exit(1);
}
console.log('the log-in page is there and asked the gateway');
