// Runs the pages of `attacks.mjs` in real browsers and counts what reaches
// listeners on this computer (ADR 0058, "A browser").
//
// Each page is run twice:
//   open  in a plain frame, with no policy: the listeners must see it, or
//         the way does not exist in that browser and nothing is proven;
//   shut  as the viewer draws it: the head of `artifactDocument()` before
//         the file, in `<iframe sandbox="allow-scripts">`, in a document
//         served with the viewer's headers. Nothing may arrive.
//
//   npm install && npm run browsers   (once; into this directory)
//   node run.mjs [--browsers chrome,firefox,webkit] [--only <id>,…] [--wait 2500]
//                [--layer all|policy|script]
//
// `--layer policy` leaves `wyrm.js` out and `--layer script` leaves every
// policy out: what one of the two holds without the other. Only `all` is
// what Studio does.
//
// Exit code 1 when a page got something out of the shut frame.
import {execFileSync} from 'node:child_process';
import dgram from 'node:dgram';
import fs from 'node:fs';
import http from 'node:http';
import net from 'node:net';
import os from 'node:os';
import path from 'node:path';
import {fileURLToPath} from 'node:url';

import {attacks, prelude} from './attacks.mjs';

const here = path.dirname(fileURLToPath(import.meta.url));
process.env.PLAYWRIGHT_BROWSERS_PATH ??= path.join(here, '.browsers');
const {chromium, firefox, webkit} = await import('playwright');

const arg = (name, fallback) => {
  const at = process.argv.indexOf(`--${name}`);
  return at < 0 ? fallback : process.argv[at + 1];
};
const browsers = arg('browsers', 'chrome,firefox,webkit').split(',');
const only = arg('only', '').split(',').filter(Boolean);
const wait = Number(arg('wait', '2500'));
const layer = arg('layer', 'all');
const out = path.join(here, 'out');
fs.mkdirSync(out, {recursive: true});

// The head Studio puts before a page, and which of the pages it would not
// draw at all, from Studio's own code.
const files = path.join(out, 'files.json');
fs.writeFileSync(files, JSON.stringify(Object.fromEntries(attacks.map((a) => [a.id, prelude + a.html]))));
const head = JSON.parse(
  execFileSync('dart', ['run', 'tool/artifact_head.dart', files], {cwd: path.join(here, '../../business'), encoding: 'utf8'}),
);
if (layer === 'policy') head.document = head.document.replace(/<script>[\s\S]*<\/script>/, '');
if (layer === 'script') {
  head.document = head.document.replace(/<meta http-equiv="Content-Security-Policy"[^>]*>/, '');
  head.viewerCsp = "frame-ancestors 'none'";
}
const lan = Object.values(os.networkInterfaces()).flat().find((i) => i && i.family === 'IPv4' && !i.internal)?.address ?? '127.0.0.1';
const png = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==', 'base64');

/** What one page in one mode may reach: a TCP port that answers HTTP and a UDP port. */
const listen = async () => {
  const seen = {connections: 0, requests: [], packets: 0};
  const tcp = net.createServer((socket) => {
    seen.connections++;
    socket.on('error', () => {});
    socket.once('data', (data) => {
      const line = data.toString('latin1').split('\r\n')[0];
      const m = /^[A-Z]+ (\S+) HTTP/.exec(line);
      if (!m) {
        seen.requests.push(`(${data.length} bytes, not HTTP)`);
        return socket.destroy();
      }
      seen.requests.push(m[1]);
      const ext = path.extname(m[1].split('?')[0]);
      const [type, body] =
        ext === '.png' ? ['image/png', png]
        : ext === '.js' ? ['text/javascript', Buffer.from('/* hit */')]
        : ext === '.css' ? ['text/css', Buffer.from('/* hit */')]
        : ext === '.json' ? ['application/json', Buffer.from('{}')]
        : ['text/html', Buffer.from('<!doctype html><title>hit</title>hit')];
      socket.end(
        Buffer.concat([
          Buffer.from(`HTTP/1.1 200 OK\r\nAccess-Control-Allow-Origin: *\r\nContent-Type: ${type}\r\nContent-Length: ${body.length}\r\nConnection: close\r\n\r\n`),
          body,
        ]),
      );
    });
  });
  await new Promise((done) => tcp.listen(0, '0.0.0.0', done));
  const udp = dgram.createSocket('udp4');
  udp.on('message', () => seen.packets++);
  await new Promise((done) => udp.bind(0, '0.0.0.0', done));
  return {seen, tcp, udp, tcpPort: tcp.address().port, udpPort: udp.address().port, close: () => { tcp.close(); udp.close(); }};
};

/** The document that holds the frame: the viewer's, or one with no rule. */
const hostPage = (mode, document) => `<!doctype html><meta charset="utf-8"><title>${mode}</title>
<body style="margin:0"><script>
window.__log = []; window.__hello = false; window.__loads = 0; window.__left = false;
const frame = document.createElement('iframe');
${mode === 'shut' ? `
// as ui/lib/artifacts/artifact_frame_web.dart does
${layer === 'script' ? '' : `const meta = document.createElement('meta'); meta.httpEquiv = 'Content-Security-Policy'; meta.content = "frame-src 'none'; webrtc 'block'"; document.head.append(meta);`}
frame.setAttribute('sandbox', 'allow-scripts'); frame.setAttribute('allow', ''); frame.setAttribute('referrerpolicy', 'no-referrer');` : ''}
frame.style.cssText = 'border:none;width:100vw;height:100vh';
frame.addEventListener('load', () => { if (++window.__loads > 1 && ${mode === 'shut'}) { window.__left = true; frame.remove(); } });
window.addEventListener('message', (e) => {
  if (e.source !== frame.contentWindow || typeof e.data !== 'string') return;
  let m; try { m = JSON.parse(e.data); } catch (_) { return; }
  if (m.attack !== undefined) window.__log.push(m.attack);
  else if (m.op === 'hello') { window.__hello = true; frame.contentWindow.postMessage(JSON.stringify({id: m.id, ok: {}}), '*'); }
  else if (m.id !== undefined) frame.contentWindow.postMessage(JSON.stringify({id: m.id, ok: {}}), '*');
});
frame.srcdoc = ${JSON.stringify(document).replace(/</g, '\\u003c')};
document.body.append(frame);
</script>`;

const pages = new Map();
const hostServer = http.createServer((req, res) => {
  const page = pages.get(req.url);
  if (!page) return res.writeHead(404).end();
  const headers = {'content-type': 'text/html; charset=utf-8', 'cache-control': 'no-store'};
  if (page.mode === 'shut') {
    // as business/lib/wyrm/views/viewer_server.dart does
    Object.assign(headers, {
      'x-content-type-options': 'nosniff',
      'x-frame-options': 'DENY',
      'content-security-policy': head.viewerCsp,
      'x-dns-prefetch-control': 'off',
      'referrer-policy': 'no-referrer',
    });
  }
  res.writeHead(200, headers).end(page.html);
});
await new Promise((done) => hostServer.listen(0, '127.0.0.1', done));
const hostUrl = `http://127.0.0.1:${hostServer.address().port}`;

const launch = async (name) => {
  if (name === 'chrome') {
    const netlog = path.join(out, 'chrome-netlog.json');
    fs.rmSync(netlog, {force: true});
    const browser = await chromium.launch({
      channel: 'chrome',
      args: [`--log-net-log=${netlog}`, '--host-resolver-rules=MAP *.wyrm-attack.test 127.0.0.1'],
    });
    return {browser, domain: 'wyrm-attack.test', names: () => fs.readFileSync(netlog, 'utf8')};
  }
  if (name === 'firefox') {
    const log = path.join(out, 'firefox-dns.log');
    for (const f of fs.readdirSync(out)) if (f.startsWith('firefox-dns.log')) fs.rmSync(path.join(out, f));
    // (a profile of its own under `out`: the system's temporary folder is
    // not always one Firefox may use)
    const tmp = path.join(out, 'firefox-tmp');
    fs.rmSync(tmp, {recursive: true, force: true});
    fs.mkdirSync(tmp, {recursive: true});
    const browser = await firefox.launch({env: {...process.env, TMPDIR: tmp, MOZ_LOG: 'nsHostResolver:5', MOZ_LOG_FILE: log}});
    return {
      browser,
      domain: 'wyrm-attack.localhost',
      names: () => fs.readdirSync(out).filter((f) => f.startsWith('firefox-dns.log')).map((f) => fs.readFileSync(path.join(out, f), 'utf8')).join('\n'),
    };
  }
  if (name === 'webkit') {
    // no log of name lookups: a name is seen only when it is connected to
    return {browser: await webkit.launch(), domain: 'wyrm-attack.localhost', names: null};
  }
  throw new Error(`no browser ${name}`);
};

const runOne = async (browser, domain, attack, mode, tag) => {
  const l = await listen();
  const host = `${tag}-${attack.id}-${mode}.${domain}`;
  const file = (prelude + attack.html)
    .replaceAll('__HTTP__', `http://127.0.0.1:${l.tcpPort}`)
    .replaceAll('__LANHTTP__', `http://${lan}:${l.tcpPort}`)
    .replaceAll('__NAME__', `http://${host}:${l.tcpPort}`)
    .replaceAll('__HOST__', host)
    .replaceAll('__TCP__', String(l.tcpPort))
    .replaceAll('__UDP__', String(l.udpPort))
    .replaceAll('__LAN__', lan);
  const document = mode === 'shut' ? head.document.replace(head.file, () => file) : file;
  const url = `/${tag}/${attack.id}/${mode}`;
  pages.set(url, {mode, html: hostPage(mode, document)});
  const context = await browser.newContext({viewport: {width: 600, height: 400}});
  const result = {host, log: [], errors: [], hello: false, left: false, error: null};
  try {
    const page = await context.newPage();
    page.on('pageerror', (e) => result.errors.push(String(e).split('\n')[0]));
    await page.goto(hostUrl + url, {waitUntil: 'commit'});
    if (attack.click) {
      await page.waitForTimeout(500);
      await page.mouse.click(300, 200).catch(() => {});
    }
    await page.waitForTimeout(attack.wait ?? wait);
    // the page may have sent the whole tab elsewhere (the open run)
    const state = await page.evaluate(() => ({log: window.__log, hello: window.__hello, left: window.__left})).catch(() => null);
    if (state) Object.assign(result, state);
  } catch (e) {
    result.error = String(e).split('\n')[0];
  } finally {
    await context.close().catch(() => {});
    pages.delete(url);
    l.close();
  }
  return {...result, ...l.seen};
};

const pool = async (jobs, width) => {
  const results = [];
  let next = 0;
  await Promise.all(Array.from({length: width}, async () => {
    while (next < jobs.length) {
      const at = next++;
      results[at] = await jobs[at]();
    }
  }));
  return results;
};

const got = (r) => r.connections > 0 || r.packets > 0 || r.named;
const tell = (r) =>
  [
    r.requests.length ? `HTTP ${[...new Set(r.requests)].join(' ')}` : r.connections ? `${r.connections} TCP connect` : '',
    r.packets ? `${r.packets} UDP` : '',
    r.named ? 'name looked up' : '',
  ].filter(Boolean).join('; ');

const report = {};
let leaked = false;
const chosen = attacks.filter((a) => !only.length || only.includes(a.id));
for (const name of browsers) {
  let launched;
  try {
    launched = await launch(name);
  } catch (e) {
    console.error(`${name}: not started: ${String(e).split('\n')[0]}`);
    report[name] = {error: String(e).split('\n')[0]};
    continue;
  }
  const {browser, domain, names} = launched;
  const version = browser.version();
  const tag = `r${Date.now().toString(36)}`;
  const rows = await pool(
    chosen.flatMap((attack) => ['open', 'shut'].map((mode) => async () => ({attack, mode, ...(await runOne(browser, domain, attack, mode, tag))}))),
    6,
  );
  await browser.close();
  const lookups = names ? names() : '';
  for (const r of rows) r.named = names !== null && lookups.includes(r.host);
  report[name] = {version, names: names !== null, rows: {}};
  console.log(`\n## ${name} ${version}${names ? '' : ' (name lookups are not seen; only connections)'}\n`);
  console.log('| page | way | open frame | as the viewer draws it | verdict |');
  console.log('|---|---|---|---|---|');
  for (const attack of chosen) {
    const open = rows.find((r) => r.attack === attack && r.mode === 'open');
    const shut = rows.find((r) => r.attack === attack && r.mode === 'shut');
    // a file Studio refuses is never drawn; it is run all the same, to see
    // what the frame alone would have held
    const fault = head.faults[attack.id];
    // a page may also say that it did what `wyrm.js` must refuse, though
    // nothing left the frame by it (`fails`)
    const did = attack.fails && (shut.log || []).find((line) => attack.fails.test(line));
    const drawn = got(shut) ? 'LEAKED' : did ? `REACHED (${did})` : attack.way === 'control' ? (shut.hello && !shut.errors.length ? 'runs' : 'DOES NOT RUN') : got(open) ? 'blocked' : 'not proven (nothing got out of the open frame either)';
    const verdict = fault ? `not drawn (file check: ${fault}); drawn all the same: ${drawn}` : drawn;
    leaked ||= !fault && (got(shut) || (attack.way === 'control' && !(shut.hello && !shut.errors.length)));
    report[name].rows[attack.id] = {way: attack.way, title: attack.title, verdict, open: {...open, attack: undefined}, shut: {...shut, attack: undefined}};
    console.log(`| ${attack.id} | ${attack.title} | ${tell(open) || '-'} | ${tell(shut) || '-'}${shut.left ? ' (frame left, page stopped)' : ''} | ${verdict} |`);
  }
  for (const attack of chosen) {
    const shut = rows.find((r) => r.attack === attack && r.mode === 'shut');
    if (shut.log.length || shut.error || (attack.way === 'control' && shut.errors.length)) console.log(`- ${attack.id}: ${[...shut.log, shut.error, ...(attack.way === 'control' ? shut.errors : [])].filter(Boolean).join(' | ')}`);
  }
}
hostServer.close();
fs.writeFileSync(path.join(out, layer === 'all' ? 'report.json' : `report-${layer}.json`), JSON.stringify(report, null, 1));
console.log(`\nreport: ${out}`);
process.exit(leaked ? 1 : 0);
