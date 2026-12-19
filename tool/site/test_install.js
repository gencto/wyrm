#!/usr/bin/env node
// Test of the install page's configurator (site/assets/install.js).
//
//     node tool/site/test_install.js [site/dist/install/index.html]
//
// It runs the real script against a small DOM stub, with the data of the
// built page, over every path × target × mode × set of links, and checks the
// files the page hands out:
//   - a `wyrmd.json5` with a link in process mode, or with a process package
//     among its links, has a `tls/` listener: `wyrmd` refuses to start without
//     one (docs/links.md); a link in external mode needs one too;
//   - no config sets `insecure_plaintext`;
//   - every key of a config is in the list below, and every top-level key is
//     a field of the broker's config (crates/wyrmd/src/{config,sections}.rs);
//   - a config for a board image names the setup file and the seed directory
//     exactly as the constants SETUP_FILE and SEED_DIR of the crate wyrm-image
//     (crates/wyrm-image/src/region.rs): an assembler refuses any other path;
//   - a path that is still planned shows its steps as comments only, and the
//     page opens on a path that works today.
// Node 18+, no dependencies.
'use strict';

const fs = require('fs');
const path = require('path');

const REPO = path.resolve(__dirname, '..', '..');
const PAGE = path.resolve(process.argv[2] || path.join(REPO, 'site/dist/install/index.html'));
const SCRIPT = path.join(REPO, 'site/assets/install.js');

// The keys the page may write, as paths; `links.*` is one link.
const ALLOWED = new Set([
  'site', 'data_dir', 'listen', 'tls_names',
  'gateway', 'gateway.listen', 'gateway.admin_user', 'gateway.tls', 'gateway.setup_file',
  'packages', 'packages.repository', 'packages.seed_dir',
  'scheduler', 'scheduler.enabled', 'dql', 'dql.enabled',
  'alarm', 'alarm.enabled',
  'links', 'links.*', 'links.*.driver', 'links.*.mode',
]);

// ------------------------------------------------------------------ DOM stub
function node(tag) {
  const n = {
    tag, children: [], attrs: {}, style: { cssText: '' }, value: '', listeners: {},
    setAttribute(k, v) { this.attrs[k] = String(v); },
    getAttribute(k) { return k in this.attrs ? this.attrs[k] : null; },
    removeAttribute(k) { delete this.attrs[k]; },
    addEventListener(k, f) { (this.listeners[k] = this.listeners[k] || []).push(f); },
    appendChild(c) { this.children.push(c); return c; },
    removeChild(c) { this.children.splice(this.children.indexOf(c), 1); return c; },
    focus() {},
    get firstChild() { return this.children[0] || null; },
    get textContent() {
      return this.text !== undefined ? this.text : this.children.map((c) => c.textContent).join('');
    },
  };
  return n;
}

function pageData() {
  if (!fs.existsSync(PAGE)) {
    throw new Error(`${PAGE} is missing: run python3 tool/site/build.py first`);
  }
  const html = fs.readFileSync(PAGE, 'utf8');
  const m = html.match(/<script type="application\/json" id="install-data">([\s\S]*?)<\/script>/);
  if (!m) throw new Error(`${PAGE}: no #install-data`);
  JSON.parse(m[1]);
  return m[1];
}

// The version of the container images when they are published: the page's data
// names the last `docker-v*` tag (site/install/docker.json). It is set apart from
// the workspace version here, so a compose file that takes the workspace version
// (a bump before its images) fails the test.
const IMAGES = '0.0.9';

// `published`: the page's data names a `docker-v*` tag (images on Docker Hub,
// version IMAGES), else none (`docker: null`: built in a clone), so both forms of
// compose.yaml are checked whatever site/install/docker.json says today.
// `builder`: a stand-in for site/assets/image-builder.js (`window.wyrmImageBuilder`).
function load(published, builder) {
  const byId = {};
  const data = node('script');
  const given = JSON.parse(pageData());
  if (!('docker' in given)) throw new Error('the page data has no `docker` (site/install/docker.json)');
  given.docker = published ? { tag: `docker-v${IMAGES}`, version: IMAGES } : null;
  data.text = JSON.stringify(given);
  byId['install-data'] = data;
  const input = node('input');
  input.value = 'plant';
  byId['site-name'] = input;
  const document = {
    activeElement: null,
    getElementById(id) { return byId[id] || (byId[id] = node('div')); },
    querySelector() { return null; },
    createElement: node,
    createElementNS(ns, tag) { return node(tag); },
    createTextNode(t) { const n = node('#text'); n.text = String(t); return n; },
  };
  let api = null;
  const window = { wyrmInstallTest(a) { api = a; }, wyrmImageBuilder: builder };
  const source = fs.readFileSync(SCRIPT, 'utf8');
  new Function('window', 'document', source)(window, document);
  if (!api) throw new Error('install.js did not call the test hook');
  api.document = document;
  return api;
}

// ------------------------------------------------------------- json5 subset
// What the page writes: `//` comments, bare keys, trailing commas.
function parseConfig(text) {
  const json = text
    .split('\n').map((l) => l.replace(/(^|\s)\/\/.*$/, '$1')).join('\n')
    .replace(/([{,]\s*)([A-Za-z_][A-Za-z0-9_-]*)\s*:/g, '$1"$2":')
    .replace(/,(\s*[}\]])/g, '$1');
  return JSON.parse(json);
}

function keyPaths(value, prefix, out) {
  if (value === null || typeof value !== 'object' || Array.isArray(value)) return out;
  for (const k of Object.keys(value)) {
    const p = prefix === 'links' ? 'links.*' : prefix ? `${prefix}.${k}` : k;
    out.add(p);
    keyPaths(value[k], p, out);
  }
  return out;
}

// --------------------------------------------------------------------- run
const apiLocal = load(false);
const api = apiLocal;
// the config structs of wyrmd: `Config` and its sections
const configRs = ['config.rs', 'sections.rs']
  .map((f) => fs.readFileSync(path.join(REPO, 'crates/wyrmd/src', f), 'utf8'))
  .join('\n');
const official = JSON.parse(fs.readFileSync(path.join(REPO, 'links/official.json'), 'utf8'));
const builtin = new Set(official.links.map((l) => (l.forms || {}).builtin).filter(Boolean));
const errors = [];
let count = 0;
let withProcess = 0;

// Where the device of a board image puts the setup hash and the seed: read from the
// crate, so the page and the assembler cannot drift apart.
const regionRs = fs.readFileSync(path.join(REPO, 'crates/wyrm-image/src/region.rs'), 'utf8');
function rustConst(name) {
  const m = new RegExp(`^pub const ${name}: &str = "([^"\\\\]+)";$`, 'm').exec(regionRs);
  if (!m) throw new Error(`crates/wyrm-image/src/region.rs has no string constant ${name}`);
  return m[1];
}
const SETUP_FILE = rustConst('SETUP_FILE');
const SEED_DIR = rustConst('SEED_DIR');
let withSetup = 0;
let withSeed = 0;

const first = api.PATHS.find((p) => p.id === api.state.path);
if (!first || first.st === 'planned') {
  errors.push(`the page opens on "${api.state.path}", a path that is planned`);
}

const sets = api.PRESETS.map((p) => ({ name: p.id, preset: p.id, picked: null }));
sets.push({ name: 'every link', preset: 'broker', picked: api.LINKS.map((l) => l.id) });
for (const l of api.LINKS) sets.push({ name: `only ${l.id}`, preset: 'broker', picked: [l.id] });

// A compose file names only images that deploy/docker/docker-bake.hcl makes: the
// broker, the tools and the links of its LINKS, under `wyrm/…:local` (built here,
// with `build:`) or `genctouk/…:<version>` (pulled, without `build:`), each for the
// platform of the target, one of the four the images are made for.
const bake = fs.readFileSync(path.join(REPO, 'deploy/docker/docker-bake.hcl'), 'utf8');
const bakeLinks = /variable "LINKS" \{\s*default = "([^"]*)"/.exec(bake);
if (!bakeLinks) throw new Error('deploy/docker/docker-bake.hcl has no default of LINKS');
const imageLinks = new Set(bakeLinks[1].split(/\s+/).filter(Boolean));
const VERSION = JSON.parse(pageData()).version;
if (VERSION === IMAGES) throw new Error(`the test's image version ${IMAGES} is the workspace version: pick another`);
// What the built page itself says: a tag of the form docker-v<version>, or none.
const built = JSON.parse(pageData()).docker;
if (built !== null && (!/^docker-v\d+\.\d+\.\d+/.test(built.tag) || built.tag !== `docker-v${built.version}`)) {
  throw new Error(`the page data names images ${JSON.stringify(built)}`);
}
const PLATFORMS = new Set(['linux/amd64', 'linux/arm64', 'linux/arm/v7', 'linux/arm/v6']);
let composeChecked = 0;
function checkCompose(where, compose, t, published) {
  composeChecked += 1;
  const images = [...compose.matchAll(/^ +image: (\S+)$/gm)].map((x) => x[1]).filter((i) => !i.startsWith('alpine:'));
  const [ns, tag] = published ? ['genctouk', IMAGES] : ['wyrm', 'local'];
  for (const i of images) {
    const m = /^([a-z0-9]+)\/(wyrmd|wyrm-tools|wyrm-link-([a-z0-9]+(?:-[a-z0-9]+)*)):(.+)$/.exec(i);
    if (!m || m[1] !== ns || m[4] !== tag) errors.push(`${where}: image ${i} is not ${ns}/<name>:${tag}`);
    else if (m[3] && !imageLinks.has(m[3])) errors.push(`${where}: image ${i}: the link ${m[3]} is not in LINKS of docker-bake.hcl`);
  }
  if (!images.some((i) => /\/wyrmd:/.test(i))) errors.push(`${where}: no wyrmd image`);
  if (published === /^ +build:/m.test(compose)) errors.push(`${where}: ${published ? 'pulls published images but builds' : 'builds no image'}`);
  if (!PLATFORMS.has(t.t)) errors.push(`${where}: target ${t.t} is not a platform of the images`);
  for (const [, plat] of compose.matchAll(/^ +platform: (\S+)$/gm)) {
    if (plat !== t.t) errors.push(`${where}: platform ${plat}, target ${t.t}`);
  }
}

for (const [published, api] of [[false, apiLocal], [true, load(true)]]) {
  for (const p of api.PATHS) {
    for (const t of api.TARGETS[p.id].filter((x) => !x.off)) {
      for (const mode of ['inside', 'separate']) {
        for (const set of sets) {
          const where = `${p.id} / ${t.id} / ${mode} / ${set.name}${published ? ' / images published' : ''}`;
          Object.assign(api.state, { path: p.id, target: t.id, mode, preset: set.preset, picked: set.picked, site: 'plant' });
          let m;
          try {
            api.render();
            m = api.model();
          } catch (e) {
            errors.push(`${where}: ${e.stack || e}`);
            continue;
          }
          count += 1;
          let cfg;
          try {
            cfg = parseConfig(m.config);
          } catch (e) {
            errors.push(`${where}: wyrmd.json5 does not parse: ${e.message}\n${m.config}`);
            continue;
          }
          if (/insecure_plaintext/.test(m.config)) errors.push(`${where}: sets insecure_plaintext`);
          for (const k of keyPaths(cfg, '', new Set())) {
            if (!ALLOWED.has(k)) errors.push(`${where}: key ${k} is not in the list of the test`);
          }
          for (const k of Object.keys(cfg)) {
            if (!new RegExp(`^\\s*pub ${k}:`, 'm').test(configRs)) {
              errors.push(`${where}: key ${k} is not a field of the broker's config`);
            }
          }
          const setupFile = (cfg.gateway || {}).setup_file;
          if (setupFile !== undefined) {
            withSetup += 1;
            if (setupFile !== SETUP_FILE) {
              errors.push(`${where}: gateway.setup_file is ${setupFile}, wyrm_image::SETUP_FILE is ${SETUP_FILE}`);
            }
          }
          const seedDir = (cfg.packages || {}).seed_dir;
          if (seedDir !== undefined) {
            withSeed += 1;
            if (seedDir !== SEED_DIR) {
              errors.push(`${where}: packages.seed_dir is ${seedDir}, wyrm_image::SEED_DIR is ${SEED_DIR}`);
            }
          }
          const links = cfg.links || {};
          const modes = Object.values(links).map((l) => l.mode).filter(Boolean);
          for (const [id, l] of Object.entries(links)) {
            if (!builtin.has(l.driver)) errors.push(`${where}: link ${id}: driver ${l.driver} is not built in`);
            if (l.mode && !['process', 'external'].includes(l.mode)) errors.push(`${where}: link ${id}: mode ${l.mode}`);
          }
          const processPackage = m.pkgs.some((l) => l.f.k === 'pkgproc');
          const needsTls = modes.length > 0 || processPackage;
          const hasTls = (cfg.listen || []).some((e) => e.startsWith('tls/'));
          if (modes.includes('process') || processPackage) withProcess += 1;
          if (needsTls && !hasTls) {
            errors.push(`${where}: a link runs as a process or outside the broker, and listen has no tls/: ${JSON.stringify(cfg.listen)}`);
          }
          for (const e of cfg.listen || []) {
            if (e.startsWith('tcp/') && !e.startsWith('tcp/127.0.0.1:')) errors.push(`${where}: plaintext listener ${e} is not on loopback`);
          }
          if (p.st === 'planned') {
            const live = m.commands.split('\n').filter((l) => l.trim() && !l.startsWith('#'));
            if (live.length) errors.push(`${where}: a planned path shows a command to run: ${live[0]}`);
          }
          if (p.id === 'docker' && !m.compose) errors.push(`${where}: no compose.yaml`);
          if (p.id === 'docker' && m.compose) checkCompose(where, m.compose, t, published);
          if (p.id === 'docker' && p.st !== (published ? 'available' : 'source')) {
            errors.push(`${where}: the Docker path is ${p.st}`);
          }
          if (p.id === 'docker' && published && !m.note.includes(` ${IMAGES} `)) {
            errors.push(`${where}: the note does not name the images' version ${IMAGES}: ${m.note}`);
          }
        }
      }
    }
  }
}

if (withProcess === 0) errors.push('no combination had a process link: the test checks nothing');
if (composeChecked === 0) errors.push('no compose file was checked: the test of the images checks nothing');
if (withSetup === 0) errors.push('no config named a setup file: the test of its path checks nothing');
if (withSeed === 0) errors.push('no config named a seed directory: the test of its path checks nothing');

// ------------------------------------------------------- the image builder
// With base images published, the image path offers the index's boards and mounts the
// builder once, whatever the page renders after; the builder gets the page's board, site
// and the picked links the images carry, and Build waits while the site name is refused.
async function builderCheck() {
  const MIB = 1024 * 1024;
  const board = (id, title) => ({ board: id, title, openwrt: '25.12.6', download: { file: `${id}.img.gz`, size: 300 * MIB, sha256: 'ab'.repeat(32) } });
  const entries = [board('rpi5', 'Raspberry Pi 5'), board('bpi-r4', 'Banana Pi BPI-R4')];
  const catalog = { links: [
    { id: 'modbus', form: 'builtin', driver: 'modbus' }, { id: 'opcua', form: 'builtin', driver: 'opcua' },
    { id: 'scheduler', form: 'service' }, { id: 'alarm', form: 'service' }, { id: 'dql', form: 'service' }, { id: 'uplink-mqtt', form: 'builtin', driver: 'uplink-mqtt' },
  ] };
  const seen = { mounts: 0, given: null, updates: [], prepared: 0, files: 0, refuse: false };
  const fake = {
    async readIndex() { return { state: 'ok', text: '{"index":1}', boards: entries }; },
    async prepare(text) {
      seen.prepared += 1;
      if (text !== '{"index":1}') throw new Error(`prepare got ${text}`);
      return { wasm: {}, entries, catalog, release: 'images-v0.1.0' };
    },
    mount(doc, wasm, e, c, release, given) {
      seen.mounts += 1;
      seen.given = given;
      return {
        update(next) { seen.updates.push(JSON.parse(JSON.stringify(next))); },
        files() {
          seen.files += 1;
          return seen.refuse ? { error: 'the prefix is no number' }
            : { files: [{ name: 'wyrmd.json5', text: '// the image config' }, { name: 'timezone', text: 'Europe/Kyiv' }] };
        },
      };
    },
  };
  const settle = async () => { for (let i = 0; i < 20; i += 1) await new Promise((r) => setImmediate(r)); };
  const b = load(true, fake);
  await settle();
  const image = b.PATHS.find((p) => p.id === 'image');
  if (image.st !== 'available') errors.push(`builder: the image path is ${image.st} with images published`);
  const ids = b.TARGETS.image.map((t) => t.id).join(',');
  if (ids !== 'rpi5,bpi-r4') errors.push(`builder: the image path offers ${ids}, the index rpi5,bpi-r4`);
  if (seen.prepared !== 0) errors.push('builder: the WebAssembly is loaded before the image path is chosen');

  Object.assign(b.state, { path: 'image', target: 'bpi-r4', preset: 'plant', picked: null, site: 'plant', mode: 'separate' });
  b.render();
  await settle();
  for (let i = 0; i < 5; i += 1) b.render();
  b.state.picked = ['modbus', 'postgres', 'alarm'];
  b.render();
  b.state.site = 'line-2';
  b.render();
  if (seen.prepared !== 1 || seen.mounts !== 1) {
    errors.push(`builder: prepared ${seen.prepared} and mounted ${seen.mounts} times, not once`);
  }
  const g = seen.given || {};
  if (g.board !== 'bpi-r4' || g.site !== 'plant') errors.push(`builder: mounted with board ${g.board}, site ${g.site}`);
  const last = seen.updates.at(-1) || {};
  if (last.board !== 'bpi-r4' || last.site !== 'line-2' || (last.links || []).join(',') !== 'modbus,alarm') {
    errors.push(`builder: the last update is ${JSON.stringify(last)}, not bpi-r4 / line-2 / modbus,alarm`);
  }
  const m = b.model();
  if (m.later.map((l) => l.id).join(',') !== 'postgres') errors.push(`builder: later links ${m.later.map((l) => l.id)}`);
  if (/postgres/.test(m.config)) errors.push('builder: a link the image lacks is in its wyrmd.json5');
  if (m.config.includes('mode: "process"')) errors.push('builder: an image config runs a link as a process');
  if (typeof g.ready !== 'function' || g.ready() !== null) errors.push('builder: Build waits with a good site name');
  // the files shown are the image's own (the builder's `files`), not this page's wyrmd.json5
  const shown = b.document.getElementById('cfg-image-files').textContent;
  if (!shown.includes('// the image config') || !shown.includes('Europe/Kyiv')) {
    errors.push(`builder: the image's files are not shown: ${shown.slice(0, 200)}`);
  }
  if (b.document.getElementById('cfg-files').textContent.includes('made on the WYRM install page')) {
    errors.push("builder: the image path still shows the page's own wyrmd.json5");
  }
  if (typeof g.changed !== 'function') errors.push('builder: the page does not hear of a changed choice');
  seen.refuse = true;
  const asked = seen.files;
  g.changed();
  if (seen.files !== asked + 1) errors.push('builder: a changed choice does not read the files again');
  if (!b.document.getElementById('cfg-image-files').textContent.includes('the prefix is no number')) {
    errors.push('builder: a refusal of the files is not shown');
  }
  seen.refuse = false;
  b.state.site = 'Bad Name';
  if (!g.ready()) errors.push('builder: Build does not wait for a site name the page refuses');
  // another path and back: the same board, no update in between
  const before = seen.updates.length;
  b.state.site = 'line-2';
  Object.assign(b.state, { path: 'docker', target: 'arm64' });
  b.render();
  if (seen.updates.length !== before) errors.push('builder: updated while another path is shown');
}

builderCheck().catch((e) => errors.push(`builder: ${e.stack || e}`)).then(() => {
  for (const e of errors.slice(0, 40)) console.error(`install: ${e}`);
  if (errors.length) {
    console.error(`install: ${errors.length} error(s) in ${count} combinations`);
    process.exit(1);
  }
  console.log(`install: ${count} combinations checked, ${withProcess} with a link process, the image builder mounted once; all configs are good`);
});
