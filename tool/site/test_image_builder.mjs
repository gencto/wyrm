#!/usr/bin/env node
// Test of the image builder's script (site/assets/image-builder.js, mounted by the
// install page /install/ on its path "USB or SD image").
//
//     python3 tool/site/build.py        # builds the pages and the WebAssembly (tool/site/wasm.sh)
//     node tool/site/test_image_builder.mjs
//
// It runs the page's own functions under Node with the built WebAssembly
// (site/dist/assets/wasm) against a fixture index and a small fake base image
// written as one gzip member:
//   - a download that does not match its entry (size, SHA-256) is refused and
//     never cached; a cached one is checked again;
//   - the assembly changes the region's bytes only, its output is one gzip
//     member whose ISIZE is the image size, and the download is left as it was;
//   - an image of another length is refused;
//   - the replace step hands on each chunk as it comes (it streams);
//   - the file name is plain;
//   - on the page (a DOM stub): the Download button waits for "I wrote it
//     down", and a site the device refuses shows the device's words and no code;
//   - the install page's choices (board, site, links) come in by `update`: the same
//     choice again keeps a shown code, a changed one voids it, and Build waits while
//     the page says so (`ready`);
//   - a changed choice, of the builder or of the page, calls off a download in
//     flight (AbortController);
//   - a raw image sent as the encoding of the .img.gz, and a file gone after a new
//     release, say so (and offer no retry that cannot help);
//   - time zones are offered as the device's zoneinfo names them (no `Etc/`);
//   - with a static address the NTP hint asks for DNS servers;
//   - the source link names the images release, and the setup step names
//     `wyrm-<site>.local` as the broker announces it.
//
//     node tool/site/test_image_builder.mjs --assemble <choices.json> <out.img.gz> [--images <dir>] [--catalog <file>] [--board <id>]
//
// assembles a real image with the page's own code instead (packaging/images/smoke.sh
// boots it): the index, the catalog and the base image from <dir> (default
// site/dist/install/images, the layout the deploy gives the page; `--catalog` names
// another catalog file), the choices
// (`wyrm-choices/1`) checked and turned into the region by the WebAssembly, a new
// setup code from 16 random bytes, the download checked by `fetchImage` and
// streamed through `assemble`. It prints `setup code: <code>` once on stdout, as
// `wyr image build --new-setup-code` does, and everything else on stderr.
// Node 20+, no dependencies.

import assert from 'node:assert/strict';
import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { Readable, Writable } from 'node:stream';
import { fileURLToPath, pathToFileURL } from 'node:url';
import vm from 'node:vm';
import zlib from 'node:zlib';

const REPO = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..');
const SCRIPT = path.join(REPO, 'site/assets/image-builder.js');
const WASM_DIR = path.join(REPO, 'site/dist/assets/wasm');

// ---------------------------------------------------------------- the code
const glue = path.join(WASM_DIR, 'wyrm_image_web.js');
if (!fs.existsSync(glue)) {
  console.error(`image-builder: ${glue} is missing: run python3 tool/site/build.py (or tool/site/wasm.sh) first`);
  process.exit(1);
}
const wasm = await import(pathToFileURL(glue).href);
wasm.initSync({ module: fs.readFileSync(path.join(WASM_DIR, 'wyrm_image_web_bg.wasm')) });

vm.runInThisContext(fs.readFileSync(SCRIPT, 'utf8'), { filename: SCRIPT });
const S = globalThis.wyrmImageBuilder;
if (!S) {
  console.error('image-builder: image-builder.js did not export globalThis.wyrmImageBuilder');
  process.exit(1);
}
const CONFIG_SIZE = 4 * 1024 * 1024;
assert.equal(S.CONFIG_SIZE, CONFIG_SIZE);

// ------------------------------------------------------- --assemble
// A real image, assembled as the page does it (see the head of this file).
async function assembleCommand(args) {
  const usage = 'usage: node tool/site/test_image_builder.mjs --assemble <choices.json> <out.img.gz> [--images <dir>] [--catalog <file>] [--board <id>]';
  const [choicesPath, outPath, ...rest] = args;
  if (!choicesPath || !outPath) throw new Error(usage);
  let dir = path.join(REPO, 'site/dist/install/images');
  let board = null;
  let catalogPath = null;
  for (let i = 0; i < rest.length; i += 2) {
    if (rest[i + 1] === undefined) throw new Error(`${rest[i]} needs a value; ${usage}`);
    if (rest[i] === '--images') dir = path.resolve(rest[i + 1]);
    else if (rest[i] === '--catalog') catalogPath = path.resolve(rest[i + 1]);
    else if (rest[i] === '--board') board = rest[i + 1];
    else throw new Error(`unknown option ${rest[i]}; ${usage}`);
  }
  const say = (m) => process.stderr.write(`assemble: ${m}\n`);
  // the page's own path: the index through the WebAssembly's check
  const entries = wasm.check_index(fs.readFileSync(path.join(dir, 'index.json'), 'utf8'));
  const offered = entries.filter((e) => board === null || e.board === board);
  if (offered.length !== 1) {
    throw new Error(board === null
      ? `the index offers ${entries.map((e) => e.board).join(', ') || 'no board'}: give --board`
      : `the index offers no board ${board}`);
  }
  const entry = offered[0];
  const catalogJson = JSON.stringify({ links: JSON.parse(fs.readFileSync(catalogPath || path.join(dir, 'catalog.json'), 'utf8')).links });
  const choicesJson = fs.readFileSync(choicesPath, 'utf8');
  const entryJson = JSON.stringify(entry);
  wasm.check_choices(choicesJson, entryJson, catalogJson);
  const setup = wasm.new_setup(crypto.getRandomValues(new Uint8Array(16)));
  let code;
  let region;
  try {
    region = wasm.region_for(choicesJson, entryJson, catalogJson, setup.hash_hex);
    code = setup.code;
  } finally {
    setup.free();
  }
  // the page fetches `images/<file>` of its own origin: here, the file in <dir>
  const fetch = async (url) => {
    const name = decodeURIComponent(String(url).replace(/^images\//, ''));
    if (String(url) !== 'images/' + encodeURIComponent(name) || name.includes('/')) {
      throw new Error(`the page asked for ${url}`);
    }
    return new Response(Readable.toWeb(fs.createReadStream(path.join(dir, name))), { status: 200 });
  };
  const started = Date.now();
  const blob = await withGlobals({ caches: undefined, fetch }, () => S.fetchImage(entry, () => {}));
  say(`${entry.download.file}: ${blob.size} bytes, size and SHA-256 as the index says`);
  const out = await S.assemble(blob, entry, region);
  fs.rmSync(outPath, { force: true });
  await out.stream().pipeTo(Writable.toWeb(fs.createWriteStream(outPath, { mode: 0o600 })));
  say(`${outPath}: ${out.size} bytes for board ${entry.board} in ${((Date.now() - started) / 1000).toFixed(1)} s`);
  process.stdout.write(`setup code: ${code}\n`);
}

if (process.argv[2] === '--assemble') {
  try {
    await assembleCommand(process.argv.slice(3));
    process.exit(0);
  } catch (e) {
    console.error(`assemble: ${e.message || e}`);
    process.exit(1);
  }
}

// ------------------------------------------------------------- the fixture
const sha256 = (bytes) => crypto.createHash('sha256').update(bytes).digest('hex');

// A raw image of 6 MiB and a bit, pseudo-random (so gzip has work), with an
// empty config region (`WYRMCFG0` and zeros) at an offset that is no multiple
// of any chunk size.
const RAW_SIZE = 6 * 1024 * 1024 + 12345;
const OFFSET = 1024 * 1024 + 7;
function rawImage() {
  const raw = new Uint8Array(RAW_SIZE);
  let x = 0x2545f491;
  for (let i = 0; i < raw.length; i += 1) {
    x ^= x << 13; x ^= x >>> 17; x ^= x << 5;
    // runs of a byte, so the image compresses as a disk image does
    raw[i] = (i >> 9) % 3 === 0 ? 0 : x & 0xff;
  }
  raw.fill(0, OFFSET, OFFSET + CONFIG_SIZE);
  raw.set(Buffer.from('WYRMCFG0'), OFFSET);
  return raw;
}
const RAW = rawImage();
const GZ = new Uint8Array(zlib.gzipSync(RAW));

function entryFor(gz, raw = RAW) {
  return {
    board: 'qemu-armsr',
    file: 'wyrm-qemu-armsr-0.1.0-openwrt-25.12.6.img',
    size: raw.length,
    sha256: sha256(raw),
    config_offset: OFFSET,
    openwrt: '25.12.6',
    wyrmd: '0.1.0',
    manifest_sha256: 'ab'.repeat(32),
    download: { file: 'wyrm-qemu-armsr-0.1.0-openwrt-25.12.6.img.gz', size: gz.length, sha256: sha256(gz) },
    title: 'QEMU virt (arm64, tests only)',
    notes: 'For the smoke test.',
    lan: { bridge: 'br-lan', ports: ['eth0'] },
  };
}
const INDEX = JSON.stringify({ format: 'wyrm-images/1', images: [entryFor(GZ)] });
// the entry as the page has it: through the WebAssembly's check of the index
const ENTRY = wasm.check_index(INDEX)[0];
assert.equal(ENTRY.board, 'qemu-armsr');

const CATALOG = {
  links: [
    { id: 'modbus', form: 'builtin', driver: 'modbus', title: 'Modbus', category: 'Equipment', summary: 'Modbus TCP and RTU' },
    { id: 'scheduler', form: 'service', title: 'Scheduler', category: 'Apps' },
    { id: 'alarm', form: 'service', title: 'Alarms', category: 'Apps' },
    { id: 'dql', form: 'service', title: 'DQL', category: 'Apps' },
    { id: 'uplink-mqtt', form: 'builtin', driver: 'uplink-mqtt', title: 'MQTT (UNS)', category: 'Platforms' },
  ],
};
const CHOICES = {
  format: 'wyrm-choices/1',
  site: 'plant',
  network: { mode: 'dhcp' },
  links: ['modbus', 'scheduler'],
  timezone: 'Europe/Kyiv',
  ntp: [],
};

function regionFor(choices = CHOICES) {
  const setup = wasm.new_setup(new Uint8Array(16).fill(7));
  try {
    return wasm.region_for(JSON.stringify(choices), JSON.stringify(ENTRY), JSON.stringify(CATALOG), setup.hash_hex);
  } finally {
    setup.free();
  }
}

// A Cache API that records what is written to it.
function fakeCaches() {
  const store = new Map();
  const log = { puts: 0, deletes: 0, opens: 0 };
  const cache = {
    async match(key) { const v = store.get(String(key)); return v ? new Response(v) : undefined; },
    async put(key, res) { log.puts += 1; store.set(String(key), new Uint8Array(await res.arrayBuffer())); },
    async delete(key) { log.deletes += 1; return store.delete(String(key)); },
    async keys() { return [...store.keys()].map((url) => ({ url })); },
  };
  return { caches: { async open() { log.opens += 1; return cache; } }, store, log };
}

// A fetch that serves `bytes` for the image and counts its calls.
function fakeFetch(bytes) {
  const calls = [];
  const fetch = async (url) => {
    calls.push(String(url));
    return new Response(new Blob([bytes]).stream(), { status: 200 });
  };
  return { fetch, calls };
}

async function withGlobals(globals, fn) {
  const saved = {};
  for (const k of Object.keys(globals)) {
    saved[k] = Object.getOwnPropertyDescriptor(globalThis, k);
    Object.defineProperty(globalThis, k, { value: globals[k], configurable: true, writable: true });
  }
  try {
    return await fn();
  } finally {
    for (const k of Object.keys(globals)) {
      if (saved[k]) Object.defineProperty(globalThis, k, saved[k]);
      else delete globalThis[k];
    }
  }
}

async function bytesOf(blob) {
  return new Uint8Array(await blob.arrayBuffer());
}

// One gzip member: the header, one deflate stream, the trailer, nothing after.
function oneMember(gz) {
  assert.equal(gz[0], 0x1f);
  assert.equal(gz[1], 0x8b);
  assert.equal(gz[2], 8, 'deflate');
  const flags = gz[3];
  let at = 10;
  if (flags & 4) at += 2 + (gz[at] | (gz[at + 1] << 8));
  if (flags & 8) while (gz[at++] !== 0);
  if (flags & 16) while (gz[at++] !== 0);
  if (flags & 2) at += 2;
  const { engine } = zlib.inflateRawSync(gz.subarray(at), { info: true });
  assert.equal(at + engine.bytesWritten + 8, gz.length, 'one gzip member, nothing after it');
  const view = new DataView(gz.buffer, gz.byteOffset, gz.byteLength);
  return view.getUint32(gz.length - 4, true);
}

// ------------------------------------------------------------------ tests
const tests = [];
const test = (name, fn) => tests.push({ name, fn });

test('a_download_that_does_not_match_is_refused', async () => {
  const cut = GZ.subarray(0, GZ.length - 1);
  const other = GZ.slice();
  other[100] ^= 0xff;
  for (const [what, bytes] of [['a short download', cut], ['a long download', Buffer.concat([GZ, Buffer.from([0])])], ['a changed download', other]]) {
    const c = fakeCaches();
    const f = fakeFetch(bytes);
    await withGlobals({ caches: c.caches, fetch: f.fetch }, async () => {
      await assert.rejects(S.fetchImage(ENTRY, () => {}), (e) => {
        assert.match(e.message, /does not match the published image/, what);
        assert.equal(e.retry, true, `${what}: the page offers to try again`);
        return true;
      });
    });
    assert.equal(c.log.puts, 0, `${what}: nothing is cached`);
    assert.equal(f.calls.length, 1);
    assert.equal(f.calls[0], 'images/' + ENTRY.download.file, `${what}: the page asks its own origin`);
  }

  // the right file: fetched once, cached, then served from the cache
  const c = fakeCaches();
  const f = fakeFetch(GZ);
  const seen = [];
  await withGlobals({ caches: c.caches, fetch: f.fetch }, async () => {
    const blob = await S.fetchImage(ENTRY, (got, total) => seen.push([got, total]));
    assert.equal(sha256(await bytesOf(blob)), ENTRY.download.sha256);
    assert.equal(c.log.puts, 1);
    assert.deepEqual(seen.at(-1), [GZ.length, GZ.length]);
    const again = await S.fetchImage(ENTRY, () => {});
    assert.equal(sha256(await bytesOf(again)), ENTRY.download.sha256);
    assert.equal(f.calls.length, 1, 'the second build takes the cached image');

    // a cached file that went bad is dropped and fetched again
    const [key] = c.store.keys();
    c.store.set(key, other);
    const fresh = await S.fetchImage(ENTRY, () => {});
    assert.equal(sha256(await bytesOf(fresh)), ENTRY.download.sha256);
    assert.equal(f.calls.length, 2);
    assert.equal(c.log.deletes, 1);
  });

  // storage that throws: the page downloads and goes on
  const g = fakeFetch(GZ);
  const broken = { async open() { throw new Error('SecurityError'); } };
  await withGlobals({ caches: broken, fetch: g.fetch }, async () => {
    const blob = await S.fetchImage(ENTRY, () => {});
    assert.equal(sha256(await bytesOf(blob)), ENTRY.download.sha256);
  });
  await withGlobals({ caches: undefined, fetch: g.fetch }, async () => {
    await S.fetchImage(ENTRY, () => {});
  });

  // a file name of the entry that is no plain name is never fetched
  const h = fakeFetch(GZ);
  await withGlobals({ caches: undefined, fetch: h.fetch }, async () => {
    for (const file of ['../x.img.gz', '//evil.example/x.img.gz', 'a/b.img.gz', '']) {
      const bad = { ...ENTRY, download: { ...ENTRY.download, file } };
      await assert.rejects(S.fetchImage(bad, () => {}));
    }
  });
  assert.equal(h.calls.length, 0);
});

test('assembly_replaces_only_the_region', async () => {
  const region = regionFor();
  assert.equal(region.length, CONFIG_SIZE);
  const blob = new Blob([GZ], { type: 'application/gzip' });
  const before = sha256(await bytesOf(blob));
  const out = await bytesOf(await S.assemble(blob, ENTRY, region));
  const isize = oneMember(out);
  assert.equal(isize, RAW_SIZE % 2 ** 32, 'ISIZE is the image size');
  const want = RAW.slice();
  want.set(region, OFFSET);
  const got = new Uint8Array(zlib.gunzipSync(out));
  assert.equal(got.length, RAW_SIZE);
  assert.ok(Buffer.compare(Buffer.from(got.subarray(0, OFFSET)), Buffer.from(RAW.subarray(0, OFFSET))) === 0, 'bytes before the region pass unchanged');
  assert.ok(Buffer.compare(Buffer.from(got.subarray(OFFSET + CONFIG_SIZE)), Buffer.from(RAW.subarray(OFFSET + CONFIG_SIZE))) === 0, 'bytes after the region pass unchanged');
  assert.equal(sha256(got), sha256(want));
  assert.equal(Buffer.from(got.subarray(OFFSET, OFFSET + 8)).toString(), 'WYRMCFG1');
  assert.equal(sha256(await bytesOf(blob)), before, 'the download is untouched');
});

test('a_download_of_the_wrong_length_is_refused', async () => {
  const region = regionFor();
  for (const raw of [RAW.subarray(0, RAW_SIZE - 1), Buffer.concat([RAW, Buffer.from([1, 2, 3])])]) {
    const blob = new Blob([zlib.gzipSync(raw)]);
    await assert.rejects(S.assemble(blob, ENTRY, region), /not the size of the published image/);
  }
  // an image that ends inside the region
  const blob = new Blob([zlib.gzipSync(RAW.subarray(0, OFFSET + 10))]);
  await assert.rejects(S.assemble(blob, ENTRY, region), /not the size of the published image/);
  // a region of another size is refused before anything is read
  await assert.rejects(S.assemble(new Blob([GZ]), ENTRY, region.subarray(1)));
});

test('assembly_streams', async () => {
  const region = regionFor();
  const want = RAW.slice();
  want.set(region, OFFSET);
  // Feeds RAW in chunks of `sizes` (cycled) and checks that each chunk is
  // handed on as it comes, of its own size, with nothing kept back.
  const run = (sizes) => {
    const t = S.regionTransformer(ENTRY, region);
    const out = [];
    let held = 0;
    const controller = {
      enqueue(chunk) { out.push(chunk); held -= 1; },
      error(e) { throw e; },
      terminate() {},
    };
    let at = 0;
    let i = 0;
    let inRegion = 0;
    while (at < RAW.length) {
      const n = Math.min(sizes[i % sizes.length], RAW.length - at);
      held += 1;
      t.transform(RAW.slice(at, at + n), controller);
      assert.equal(held, 0, `chunk ${i} was handed on at once, nothing kept back`);
      assert.equal(out.at(-1).length, n, 'one chunk out for one chunk in, of its size');
      if (at < OFFSET + CONFIG_SIZE && at + n > OFFSET) inRegion += 1;
      at += n;
      i += 1;
    }
    t.flush(controller);
    assert.equal(sha256(Buffer.concat(out)), sha256(want));
    return inRegion;
  };
  // small chunks of odd sizes: the region starts and ends inside one, and spans many
  assert.ok(run([1, 4093, 65536, 300000, 77, 65536]) > 20, 'the region spans many chunks');
  // one chunk that holds the whole region and more
  assert.equal(run([OFFSET - 5, CONFIG_SIZE + 10, 1 << 20]), 1);
});

test('the_file_name_is_plain', () => {
  assert.equal(S.fileName(ENTRY, 'plant'), 'wyrm-qemu-armsr-plant.img.gz');
  for (const site of ['../../etc/passwd', 'a b/c\\d', '<b>x</b>', 'Ünïcode', '.hidden', '']) {
    const name = S.fileName({ ...ENTRY, board: '../x y' }, site);
    assert.match(name, /^wyrm-[A-Za-z0-9_.-]+\.img\.gz$/, name);
    assert.ok(!name.includes('..'), name);
  }
});

// ------------------------------------------------------------- DOM stub
function makeDocument() {
  const byId = new Map();
  const node = (tag) => {
    const n = {
      tag, children: [], attrs: {}, style: { cssText: '' }, listeners: {}, parentNode: null,
      value: '', checked: false, disabled: false, hidden: false, innerHTML: '',
      setAttribute(k, v) {
        this.attrs[k] = String(v);
        if (k === 'id') byId.set(String(v), this);
        if (k === 'disabled') this.disabled = true;
        if (k === 'hidden') this.hidden = true;
        if (k === 'value') this.value = String(v);
        if (k === 'checked') this.checked = true;
      },
      getAttribute(k) { return k in this.attrs ? this.attrs[k] : null; },
      removeAttribute(k) { delete this.attrs[k]; if (k === 'disabled') this.disabled = false; if (k === 'hidden') this.hidden = false; },
      addEventListener(k, f) { (this.listeners[k] = this.listeners[k] || []).push(f); },
      appendChild(c) { if (c.parentNode) c.parentNode.removeChild(c); c.parentNode = this; this.children.push(c); return c; },
      removeChild(c) { this.children.splice(this.children.indexOf(c), 1); c.parentNode = null; return c; },
      remove() { if (this.parentNode) this.parentNode.removeChild(this); },
      focus() {},
      click() { fire(this, 'click'); },
      get firstChild() { return this.children[0] || null; },
      get textContent() {
        return this.text !== undefined ? this.text : this.children.map((c) => c.textContent).join('');
      },
    };
    return n;
  };
  const body = node('body');
  const doc = {
    body,
    // what an element of the page with this id would be: null when there is none
    getElementById(id) { return byId.get(id) || null; },
    createElement: node,
    createElementNS(ns, tag) { return node(tag); },
    createTextNode(t) { const n = node('#text'); n.text = String(t); return n; },
  };
  // the containers of the builder's section in site/install/index.html
  for (const id of ['image', 'ib-status', 'ib-steps', 'st-board', 'ib-later', 'st-network', 'st-time', 'st-ssh', 'st-build']) {
    body.appendChild(doc.createElement('div')).setAttribute('id', id);
  }
  return { doc, byId };
}

function fire(n, kind) {
  for (const f of n.listeners[kind] || []) f({ type: kind, target: n, preventDefault() {} });
}

// whether `n` is shown: neither it nor a parent is hidden, and it is in the page
function shown(n) {
  for (let p = n; p; p = p.parentNode) {
    if (p.hidden) return false;
    if (p.tag === 'body') return true;
  }
  return false;
}

function find(root, pred) {
  if (pred(root)) return root;
  for (const c of root.children) {
    const r = find(c, pred);
    if (r) return r;
  }
  return null;
}

// Storage that throws on every use: the page must neither need it nor touch it.
const NO_STORAGE = new Proxy({}, { get() { throw new Error('storage is not for this page'); } });

// A wasm whose calls are counted.
function spyWasm() {
  const calls = { new_setup: 0, region_for: 0, check_choices: 0, freed: 0 };
  const spy = {
    check_index: wasm.check_index,
    files_for: wasm.files_for,
    check_choices(...a) { calls.check_choices += 1; return wasm.check_choices(...a); },
    region_for(...a) { calls.region_for += 1; return wasm.region_for(...a); },
    new_setup(r) {
      calls.new_setup += 1;
      const s = wasm.new_setup(r);
      const free = s.free.bind(s);
      s.free = () => { calls.freed += 1; free(); };
      return s;
    },
  };
  return { spy, calls };
}

// The builder as the install page mounts it: the page's board, site and links in `given`.
const GIVEN = { board: ENTRY.board, site: 'plant', links: ['modbus', 'scheduler'] };
function mountPage(given = {}, release = undefined) {
  const { doc, byId } = makeDocument();
  const { spy, calls } = spyWasm();
  const page = S.mount(doc, spy, [ENTRY], CATALOG, release, { ...GIVEN, ...given });
  return { doc, byId, calls, page };
}

function typeInto(byId, id, value) {
  const input = byId.get(id);
  assert.ok(input, `the page has #${id}`);
  input.value = value;
  fire(input, 'input');
  fire(input, 'change');
}

test('the_download_waits_for_the_confirmation', async () => {
  await withGlobals({ localStorage: NO_STORAGE, sessionStorage: NO_STORAGE }, async () => {
    const { doc, byId, calls, page } = mountPage();
    const download = () => byId.get('st-download');
    assert.ok(!download() || !shown(download()) || download().disabled, 'no download before a build');

    byId.get('st-build-button').click();
    assert.equal(calls.new_setup, 1);
    assert.equal(calls.freed, 1, 'the setup is freed once the code is shown');
    const panel = byId.get('st-code');
    assert.ok(panel && shown(panel), 'the code is shown');
    const text = panel.textContent;
    const warn = text.indexOf('Write this code down. It is shown once and is not stored anywhere.');
    assert.ok(warn >= 0, 'the page says the code is shown once');
    const code = byId.get('st-code-text').textContent.replace(/\s/g, '');
    assert.match(code, /^[A-Z2-7]{4}(-?[A-Z2-7]{1,4})+$/);
    assert.ok(warn < text.indexOf(byId.get('st-code-text').textContent), 'the warning comes before the code');
    assert.match(byId.get('st-code-qr').innerHTML, /^<svg /);

    const box = byId.get('st-wrote-it');
    assert.ok(box && shown(box));
    assert.match(find(doc.body, (n) => n.tag === 'label' && n.attrs.for === 'st-wrote-it').textContent, /I wrote it down/);
    assert.ok(shown(download()) && download().disabled, 'Download is off until the checkbox');
    box.checked = true;
    fire(box, 'change');
    assert.equal(download().disabled, false, 'Download is on after the checkbox');
    box.checked = false;
    fire(box, 'change');
    assert.equal(download().disabled, true, 'and off again without it');

    // a choice changed after the build: the code and its region are gone
    box.checked = true;
    fire(box, 'change');
    page.update({ site: 'plant2' });
    assert.ok(!shown(byId.get('st-code-text')) || byId.get('st-code-text').textContent === '', 'the old code is gone');
    assert.ok(!shown(download()) || download().disabled, 'no download of the old choices');
  });
});

test('the_page_choices_come_in_by_update', async () => {
  await withGlobals({ localStorage: NO_STORAGE, sessionStorage: NO_STORAGE }, async () => {
    const { byId, calls, page } = mountPage();
    assert.equal(page.choices().site, 'plant');
    assert.deepEqual(page.choices().links, ['modbus', 'scheduler'], 'the links of the page');
    assert.match(byId.get('st-board').textContent, /QEMU virt/, 'the board the page chose is named');

    const built = () => {
      byId.get('st-build-button').click();
      const box = byId.get('st-wrote-it');
      box.checked = true;
      fire(box, 'change');
      return byId.get('st-code-text').textContent;
    };
    const codeShown = () => shown(byId.get('st-code')) && byId.get('st-code-text') && shown(byId.get('st-code-text'));

    // the page renders again with the same choices (another order of the links too):
    // the code stays, the download stays on
    const first = built();
    page.update({ ...GIVEN });
    page.update({ board: ENTRY.board, site: 'plant', links: ['scheduler', 'modbus'] });
    assert.ok(codeShown(), 'the same choices keep the code');
    assert.equal(byId.get('st-code-text').textContent, first);
    assert.equal(byId.get('st-download').disabled, false);
    // a board the index does not offer is no change
    page.update({ board: 'nope' });
    assert.ok(codeShown(), 'an unknown board changes nothing');
    assert.equal(page.state.board, ENTRY.board);

    // other links: the code is void, a new build has a new code
    page.update({ links: ['modbus'] });
    assert.ok(!codeShown(), 'changed links void the code');
    assert.match(byId.get('st-build-note').textContent, /build again/);
    assert.deepEqual(page.choices().links, ['modbus']);
    const second = built();
    assert.notEqual(second, first, 'a new build, a new code');
    assert.equal(calls.new_setup, 2);

    // the page says Build must wait (its site name is refused there): no code
    const held = mountPage({ ready: () => 'Give the site a name first (3 Your site).' });
    held.byId.get('st-build-button').click();
    const err = held.byId.get('st-build-error');
    assert.ok(err && shown(err));
    assert.match(err.textContent, /Give the site a name first/);
    assert.equal(held.calls.new_setup, 0, 'no setup code is made');
    assert.equal(held.calls.check_choices, 0, 'nothing is checked either');
    // the page's next choice clears that refusal
    held.page.update({ site: 'plant3' });
    assert.ok(!shown(err) || err.textContent === '', 'a changed choice clears the refusal');
  });
});

// The files the page shows are the region's own: those Build writes, but `setup`; a changed
// choice is told to the page, and a refused choice gives its sentence instead of files.
test('the_files_shown_are_those_build_writes', async () => {
  await withGlobals({ localStorage: NO_STORAGE, sessionStorage: NO_STORAGE }, async () => {
    let told = 0;
    const { byId, page } = mountPage({ changed: () => { told += 1; } });
    const got = page.files();
    assert.ok(Array.isArray(got.files), JSON.stringify(got));
    const names = got.files.map((f) => f.name);
    assert.equal(names[0], 'wyrmd.json5');
    assert.ok(!names.includes('setup'), 'setup is made at Build');
    assert.ok(names.includes('timezone'));

    // the same bytes as the region of a build with these choices
    const setup = wasm.new_setup(new Uint8Array(16).fill(7));
    const region = wasm.region_for(JSON.stringify(page.choices()), JSON.stringify(ENTRY), JSON.stringify(CATALOG), setup.hash_hex);
    setup.free();
    const text = new TextDecoder().decode(region);
    for (const f of got.files) assert.ok(text.includes(f.text), `${f.name} is in the region as shown`);

    typeInto(byId, 'st-ntp', 'ntp.example.org');
    await new Promise((r) => setImmediate(r));
    assert.ok(told >= 1, 'the page hears of a changed choice');
    const ntp = page.files().files.find((f) => f.name === 'ntp');
    assert.ok(ntp && ntp.text.includes('ntp.example.org'), 'the files follow the choices');

    page.update({ site: 'Not A Site' });
    const refused = page.files();
    assert.ok(!refused.files && typeof refused.error === 'string' && refused.error.length > 0, JSON.stringify(refused));
  });
});

test('a_refused_site_shows_the_device_words_and_no_download', async () => {
  await withGlobals({ localStorage: NO_STORAGE, sessionStorage: NO_STORAGE }, async () => {
    for (const site of ['.hidden', 'a b', 'x'.repeat(65), '']) {
      const { byId, calls } = mountPage({ site });
      byId.get('st-build-button').click();
      // the site is a field of the install page: the refusal shows at Build
      const err = byId.get('st-build-error');
      assert.ok(err && shown(err), `${JSON.stringify(site)}: an error at Build`);
      assert.match(err.textContent, /names no site a board takes/, 'in the device\'s words');
      assert.equal(calls.new_setup, 0, 'no setup code is made');
      const panel = byId.get('st-code');
      assert.ok(!panel || !shown(panel) || panel.textContent === '', 'no code shown');
      const download = byId.get('st-download');
      assert.ok(!download || !shown(download) || download.disabled, 'no download');
    }
    // a link the image does not carry (the page leaves those out; the device's words if not)
    {
      const { byId, calls } = mountPage({ links: ['postgres'] });
      byId.get('st-build-button').click();
      assert.match(byId.get('st-build-error').textContent, /the link `postgres` is not one this image offers/);
      assert.equal(calls.new_setup, 0);
    }
    // a static address the device refuses: shown at the address
    const { byId, calls } = mountPage();
    byId.get('st-net-static').click();
    typeInto(byId, 'st-address', '192.168.1.0');
    typeInto(byId, 'st-prefix', '24');
    byId.get('st-build-button').click();
    assert.match(byId.get('st-address-error').textContent, /`192\.168\.1\.0` is refused/);
    assert.equal(calls.new_setup, 0);
  });
});

// A fetch whose body gives `first` bytes, then waits; an abort of the request's
// signal errors the body, as a browser's fetch does.
function hangingFetch(first) {
  const seen = { calls: 0, signal: null };
  const fetch = async (url, opts = {}) => {
    seen.calls += 1;
    seen.signal = opts.signal || null;
    if (seen.signal && seen.signal.aborted) throw new DOMException('aborted', 'AbortError');
    return new Response(new ReadableStream({
      start(c) {
        c.enqueue(first);
        if (seen.signal) seen.signal.addEventListener('abort', () => c.error(new DOMException('aborted', 'AbortError')));
      },
    }), { status: 200 });
  };
  return { fetch, seen };
}

const settle = async () => { for (let i = 0; i < 20; i += 1) await new Promise((r) => setImmediate(r)); };

test('a_changed_choice_calls_off_the_download', async () => {
  // fetchImage: an abort stops the request and its body, and nothing is cached
  const c = fakeCaches();
  const h = hangingFetch(GZ.subarray(0, 1000));
  const ctl = new AbortController();
  await withGlobals({ caches: c.caches, fetch: h.fetch }, async () => {
    const p = S.fetchImage(ENTRY, () => ctl.abort(), ctl.signal);
    await assert.rejects(p, (e) => e.name === 'AbortError');
  });
  assert.equal(h.seen.signal, ctl.signal, 'the request carries the signal');
  assert.equal(c.log.puts, 0);

  // assemble: called off before it starts, and while it streams
  const region = regionFor();
  const off = new AbortController();
  off.abort();
  await assert.rejects(S.assemble(new Blob([GZ]), ENTRY, region, () => {}, off.signal), (e) => e.name === 'AbortError');
  const mid = new AbortController();
  let chunks = 0;
  await assert.rejects(S.assemble(new Blob([GZ]), ENTRY, region, () => { chunks += 1; mid.abort(); }, mid.signal),
    (e) => e.name === 'AbortError');
  assert.ok(chunks >= 1);

  // on the page: a changed choice aborts the download in flight and shows no error
  const g = hangingFetch(GZ.subarray(0, 1000));
  await withGlobals({ localStorage: NO_STORAGE, sessionStorage: NO_STORAGE, caches: undefined, fetch: g.fetch }, async () => {
    const { byId, page } = mountPage();
    byId.get('st-build-button').click();
    const box = byId.get('st-wrote-it');
    box.checked = true;
    fire(box, 'change');
    byId.get('st-download').click();
    await settle();
    assert.equal(g.seen.calls, 1, 'the download started');
    assert.ok(g.seen.signal && !g.seen.signal.aborted);
    page.update({ site: 'plant2' });
    assert.ok(g.seen.signal.aborted, 'the changed choice called the download off');
    await settle();
    const err = byId.get('st-download-error');
    assert.ok(!err || !shown(err) || err.textContent === '', 'a voided download shows no error');
    // a new build downloads again
    byId.get('st-build-button').click();
    const box2 = byId.get('st-wrote-it');
    box2.checked = true;
    fire(box2, 'change');
    assert.equal(byId.get('st-download').disabled, false, 'the new build can download');
  });
});

test('a_refusal_says_try_again_only_where_it_helps', async () => {
  assert.match(S.MSG.mismatch, /try again/i);
  for (const m of [S.MSG.entry, S.MSG.region, S.MSG.encoded, S.MSG.gone]) assert.doesNotMatch(m, /try again/i);
  // a file gone (its name carries the version of a release that was replaced): reload
  await withGlobals({ caches: undefined, fetch: async () => new Response('gone', { status: 404 }) }, async () => {
    await assert.rejects(S.fetchImage(ENTRY, () => {}), (e) => !e.retry && e.message === S.MSG.gone);
  });
  // another HTTP refusal: a retry may help
  await withGlobals({ caches: undefined, fetch: async () => new Response('busy', { status: 503 }) }, async () => {
    await assert.rejects(S.fetchImage(ENTRY, () => {}), (e) => e.retry === true && /HTTP 503/.test(e.message));
  });
  // an entry the page cannot fetch: no retry offered
  await assert.rejects(S.fetchImage({ ...ENTRY, download: { ...ENTRY.download, file: '' } }, () => {}),
    (e) => !e.retry && !/try again/i.test(e.message));
  // a network failure: a retry may help
  await withGlobals({ caches: undefined, fetch: async () => { throw new TypeError('Failed to fetch'); } }, async () => {
    await assert.rejects(S.fetchImage(ENTRY, () => {}), (e) => e.retry === true && /try again/i.test(e.message));
  });
  // the field of a refused address is found with the spaces the person typed
  assert.equal(S.fieldOf('`192.168.1.0` is refused: …', { address: ' 192.168.1.0 ', gateway: '' }), 'address');
  assert.equal(S.fieldOf('`10.0.0.1` is refused: …', { address: '10.0.0.2', gateway: '10.0.0.1  ' }), 'gateway');
});

test('a_raw_image_sent_as_an_encoding_says_so', async () => {
  // a server that sends the .img.gz as `Content-Encoding: gzip` of the raw image: the
  // browser unpacks it on the way, and the page receives the raw image
  for (const [what, bytes] of [['the raw image', RAW], ['its first bytes only', RAW.subarray(0, GZ.length)]]) {
    const c = fakeCaches();
    const f = fakeFetch(bytes);
    await withGlobals({ caches: c.caches, fetch: f.fetch }, async () => {
      await assert.rejects(S.fetchImage(ENTRY, () => {}), (e) => {
        assert.equal(e.message, S.MSG.encoded, what);
        assert.ok(!e.retry, `${what}: no retry offered`);
        return true;
      });
    });
    assert.equal(c.log.puts, 0, `${what}: nothing is cached`);
  }
  // a cut gzip still reads as a download that does not match
  await withGlobals({ caches: undefined, fetch: fakeFetch(GZ.subarray(0, 1000)).fetch }, async () => {
    await assert.rejects(S.fetchImage(ENTRY, () => {}), (e) => e.message === S.MSG.mismatch);
  });
});

test('zones_are_named_as_the_device_has_them', async () => {
  assert.equal(S.deviceZone('Etc/UTC'), 'UTC');
  assert.equal(S.deviceZone('Etc/GMT+5'), 'GMT+5');
  assert.equal(S.deviceZone('Europe/Kyiv'), 'Europe/Kyiv');
  const list = ['Africa/Abidjan', 'Asia/Kolkata', 'Etc/GMT+5', 'Etc/UTC', 'Europe/Kyiv'];
  const canon = (z) => ({ 'Asia/Calcutta': 'Asia/Kolkata', 'Etc/Unknown': 'Etc/Unknown' })[z] || '';
  let o = S.zoneChoices('Etc/UTC', list, canon);
  assert.equal(o.zone, 'UTC');
  assert.deepEqual(o.zones, ['Africa/Abidjan', 'Asia/Kolkata', 'GMT+5', 'UTC', 'Europe/Kyiv']);
  assert.ok(o.zones.every((z) => !z.startsWith('Etc/')), 'no Etc/ name: the device has none');
  // an old name of the browser: its canonical name in the list
  assert.equal(S.zoneChoices('Asia/Calcutta', list, canon).zone, 'Asia/Kolkata');
  // a zone the browser cannot name: UTC
  assert.equal(S.zoneChoices('Etc/Unknown', list, canon).zone, 'UTC');
  assert.equal(S.zoneChoices('Europe/Kyiv', ['Europe/Kyiv'], canon).zones[0], 'UTC', 'UTC is always offered');
  // no list (an older browser): the browser's zone as the device names it
  assert.deepEqual(S.zoneChoices('Etc/GMT-3', [], canon), { zone: 'GMT-3', zones: [] });
  assert.deepEqual(S.zoneChoices('', undefined, canon), { zone: 'UTC', zones: [] });
  // every name of this Node's list is one the device's zoneinfo has (the image carries
  // the old names too, and none under Etc/): the page's list maps none away
  for (const z of Intl.supportedValuesOf('timeZone')) assert.ok(!/^Etc\//.test(S.deviceZone(z)), z);
});

test('the_page_names_the_release_and_the_announced_host', async () => {
  assert.deepEqual(S.sourceLink('images-v0.1.0-r2'), {
    href: 'https://github.com/gencto/wyrm/tree/images-v0.1.0-r2', text: 'its source (images-v0.1.0-r2)',
  });
  for (const bad of [undefined, null, '', 'v0.1.0', 'images-v../../x', 'images-v1/2', 42]) {
    assert.equal(S.sourceLink(bad).href, 'https://github.com/gencto/wyrm/releases', String(bad));
  }
  // wyrmd `host_label`: lower case, each other character a dash
  assert.equal(S.hostLabel('Plant_1.a'), 'plant-1-a');
  assert.equal(S.hostLabel('plant'), 'plant');

  // the NTP hint follows the network: with a static address it asks for DNS servers
  await withGlobals({ localStorage: NO_STORAGE, sessionStorage: NO_STORAGE }, async () => {
    const { byId } = mountPage();
    assert.match(byId.get('st-ntp-hint').textContent, /those of DHCP/);
    byId.get('st-net-static').click();
    assert.match(byId.get('st-ntp-hint').textContent, /give DNS servers/);
    assert.doesNotMatch(byId.get('st-ntp-hint').textContent, /those of DHCP/);
    byId.get('st-net-dhcp').click();
    assert.match(byId.get('st-ntp-hint').textContent, /those of DHCP/);
  });

  // a whole build and download on the page: the steps after it name `wyr setup` at the
  // announced host, Raspberry Pi Imager's customisation, and the source at the tag
  const f = fakeFetch(GZ);
  const later = [];
  const wait = setTimeout;
  await withGlobals({
    localStorage: NO_STORAGE, sessionStorage: NO_STORAGE, caches: undefined, fetch: f.fetch,
    setTimeout: (fn) => { later.push(fn); return 0; },
  }, async () => {
    const { byId } = mountPage({ site: 'Plant_1' }, 'images-v0.1.0-r2');
    byId.get('st-build-button').click();
    const box = byId.get('st-wrote-it');
    box.checked = true;
    fire(box, 'change');
    byId.get('st-download').click();
    // the assembly runs on Node's own threads (CompressionStream): wait for it, at most 30 s
    for (let i = 0; i < 3000 && !shown(byId.get('st-after')); i += 1) await new Promise((r) => wait(r, 10));
    const after = byId.get('st-after');
    assert.ok(shown(after), 'the steps after the download are shown');
    const text = after.textContent;
    assert.match(text, /wyr setup --gateway https:\/\/wyrm-plant-1\.local:8445/);
    assert.match(text, /IP address instead/);
    assert.match(text, /OS customisation, choose No/);
    assert.doesNotMatch(text, /<device address>/);
    const link = find(after, (n) => n.tag === 'a' && /tree\/images-v0\.1\.0-r2$/.test(n.attrs.href || ''));
    assert.ok(link, 'the source link names the release tag');
    assert.match(link.textContent, /images-v0\.1\.0-r2/);
  });
});

// --------------------------------------------------------------------- run
let failed = 0;
for (const t of tests) {
  try {
    await t.fn();
    console.log(`ok   ${t.name}`);
  } catch (e) {
    failed += 1;
    console.error(`FAIL ${t.name}\n${e.stack || e}`);
  }
}
if (failed) {
  console.error(`image-builder: ${failed} of ${tests.length} tests failed`);
  process.exit(1);
}
console.log(`image-builder: ${tests.length} tests passed`);
