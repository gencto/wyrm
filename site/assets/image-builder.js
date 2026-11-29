// The image builder of the install page (site/install/index.html, path "USB or
// SD image"; ADR 0051 §4).
//
// The install page asks for the board, the site and the links
// (site/assets/install.js) and hands them over; this script adds the network,
// the time zone, NTP and an SSH key. The WebAssembly of crates/wyrm-image-web
// turns the choices into the 4 MiB config region (the same code `wyr image
// build --choices` runs) and makes the one-time setup code. This script
// fetches the board's base image from this site, checks it against the index,
// and streams it: gunzip, the region's bytes replaced, gzip again, into a file
// to save.
//
// Nothing leaves the browser: the page asks its own origin for the index, the
// catalog of links and the image, and nothing else. It writes nothing to
// localStorage, sessionStorage or the URL; the only thing it keeps is the
// checked base image, in the Cache API, so a second build does not download
// it again. Every text goes into the page as a text node.
//
// The script starts nothing by itself: it hands its functions over as
// `globalThis.wyrmImageBuilder`, to install.js in a browser and to
// tool/site/test_image_builder.mjs under Node. The page mounts the builder
// once (`mount`) and tells it of a changed board, site or set of links
// (`update`); a change voids a shown setup code and a download in flight.
// `files()` gives the files the region will carry (the WebAssembly's
// `files_for`, all but `setup`), and `given.changed` hears of every change of
// a choice, so the page shows the image's own files.
(function (global) {
  'use strict';

  // The size of the config region (wyrm_image::CONFIG_SIZE).
  var CONFIG_SIZE = 4 * 1024 * 1024;
  // Where the index, the catalog and the images are, beside the page.
  var IMAGES = 'images/';
  // The Cache API store of checked base images, keyed by their SHA-256.
  var CACHE = 'wyrm-images';
  // The store of the page /start/ before the builder moved into /install/:
  // its keys name /start/images/, so nothing reads them any more.
  var OLD_CACHES = ['wyrm-start-images'];
  var CHOICES_FORMAT = 'wyrm-choices/1';
  var MIB = 1024 * 1024;

  var MSG = {
    mismatch: 'The download does not match the published image (its size or its SHA-256 is another). It may have been cut, or the images changed since this page opened. Reload the page and try again.',
    length: 'The unpacked image is not the size of the published image. Reload the page and try again.',
    entry: 'This board\'s entry in the index names no image this page can fetch.',
    region: 'The configuration is not one region of 4 MiB.',
    // the site served the .img.gz as the encoding of an unpacked file
    // (`Content-Encoding: gzip`): the browser unpacks it on the way, and what arrives
    // is the raw image, which cannot be checked against the published download
    encoded: 'This site sent the image unpacked (as Content-Encoding: gzip), so the browser received the raw image instead of the published file and cannot check it. Build the image with wyr image build instead, and tell the site\'s maintainers.',
    // the file names carry the version: a page opened before a new release asks for a
    // file that is gone
    gone: 'The images were updated: reload the page.'
  };

  // The first two bytes of every gzip member.
  function gzipMagic(bytes) {
    return bytes.length >= 2 && bytes[0] === 0x1f && bytes[1] === 0x8b;
  }

  // A refusal the person can do something about: try again.
  function Refused(message) {
    var e = new Error(message);
    e.retry = true;
    return e;
  }

  // The error of work that was called off (`signal` aborted): a download or an
  // assembly that a new build or a changed choice voided.
  function Aborted() {
    var e = new Error('The download was called off.');
    e.name = 'AbortError';
    return e;
  }
  function stopped(signal) {
    if (signal && signal.aborted) throw Aborted();
  }

  function plainName(name) {
    return typeof name === 'string' && /^[A-Za-z0-9_][A-Za-z0-9_.+-]*$/.test(name) && name.indexOf('..') < 0;
  }

  function hex(buffer) {
    var b = new Uint8Array(buffer);
    var out = '';
    for (var i = 0; i < b.length; i += 1) out += (b[i] < 16 ? '0' : '') + b[i].toString(16);
    return out;
  }

  // Whether `bytes` are those of the download the entry names.
  async function matches(bytes, dl) {
    if (bytes.length !== dl.size) return false;
    return hex(await global.crypto.subtle.digest('SHA-256', bytes)) === dl.sha256;
  }

  // The cache of base images, or null when the browser refuses storage
  // (a private window, a full disk): the page then just downloads.
  async function openCache() {
    try {
      return global.caches ? await global.caches.open(CACHE) : null;
    } catch (e) {
      return null;
    }
  }

  function cacheKey(sha) {
    return IMAGES + 'sha256/' + sha;
  }

  // The base image of `entry` as a Blob (gzip), checked against
  // `entry.download` (size, SHA-256). From the cache when it holds it,
  // else from this site. `onProgress(bytes, total)` follows the download;
  // `signal` (an AbortSignal) calls it off: the request and its body stop.
  async function fetchImage(entry, onProgress, signal) {
    var dl = entry && entry.download;
    if (!dl || !plainName(dl.file) || !Number.isSafeInteger(dl.size) || dl.size <= 0 ||
        !/^[0-9a-f]{64}$/.test(dl.sha256)) {
      throw new Error(MSG.entry);
    }
    var progress = typeof onProgress === 'function' ? onProgress : function () {};
    var key = cacheKey(dl.sha256);
    var cache = await openCache();
    if (cache) {
      try {
        var hit = await cache.match(key);
        if (hit) {
          var kept = new Uint8Array(await hit.arrayBuffer());
          if (await matches(kept, dl)) {
            progress(dl.size, dl.size);
            return new Blob([kept], { type: 'application/gzip' });
          }
          await cache.delete(key);
        }
      } catch (e) {
        // a cache that fails to read is a cache that is empty
      }
    }

    stopped(signal);
    var res;
    try {
      res = await global.fetch(IMAGES + encodeURIComponent(dl.file), { cache: 'no-store', signal: signal });
    } catch (e) {
      stopped(signal);
      throw Refused('The image could not be downloaded: ' + message(e) + '. Check the connection and try again.');
    }
    if (res.status === 404) throw new Error(MSG.gone);
    if (!res.ok || !res.body) {
      throw Refused('The image could not be downloaded (HTTP ' + res.status + '). Try again.');
    }

    // The download goes into one buffer of the size the index says: a longer
    // one is refused as soon as it passes that size.
    var buf = new Uint8Array(dl.size);
    var got = 0;
    // Whether the bytes are not the published gzip but the raw image the browser unpacked
    // from it (a server that sends the .img.gz as `Content-Encoding: gzip` of the image):
    // they lack the gzip magic. The header alone proves nothing: a server may wrap the
    // file in an encoding of its own, which the browser takes off again, and the bytes
    // then match (GitHub Pages sends a .gz as application/gzip with no encoding; it
    // wraps a .tgz in one).
    var unpacked = function () { return got >= 2 && !gzipMagic(buf); };
    var looked = false;
    var reader = res.body.getReader();
    for (;;) {
      var step;
      try {
        step = await reader.read();
      } catch (e) {
        stopped(signal);
        throw Refused('The download stopped: ' + message(e) + '. Try again.');
      }
      if (signal && signal.aborted) {
        try { await reader.cancel(); } catch (e) { /* called off anyway */ }
        throw Aborted();
      }
      if (step.done) break;
      var chunk = step.value;
      if (got + chunk.length > dl.size) {
        try { await reader.cancel(); } catch (e) { /* the refusal below says it */ }
        throw (got === 0 ? !gzipMagic(chunk) : unpacked()) ? new Error(MSG.encoded) : Refused(MSG.mismatch);
      }
      buf.set(chunk, got);
      got += chunk.length;
      progress(got, dl.size);
      // a raw image starts with its partition table, never with the gzip magic
      if (!looked && got >= 2) {
        looked = true;
        if (unpacked()) {
          try { await reader.cancel(); } catch (e) { /* the refusal below says it */ }
          throw new Error(MSG.encoded);
        }
      }
    }
    if (!(await matches(buf.subarray(0, got), dl))) throw unpacked() ? new Error(MSG.encoded) : Refused(MSG.mismatch);
    var blob = new Blob([buf], { type: 'application/gzip' });
    if (cache) {
      try {
        await cache.put(key, new Response(blob));
      } catch (e) {
        // not kept: the next build downloads again
      }
    }
    return blob;
  }

  // Drops the cached images that no offered entry names any more, and the
  // store of the old page.
  async function pruneCache(entries) {
    try {
      if (global.caches && typeof global.caches.delete === 'function') {
        for (var o = 0; o < OLD_CACHES.length; o += 1) await global.caches.delete(OLD_CACHES[o]);
      }
    } catch (e) {
      // a browser that refuses storage keeps nothing anyway
    }
    var cache = await openCache();
    if (!cache || !cache.keys) return;
    try {
      var keep = {};
      entries.forEach(function (e) { if (e.download) keep[e.download.sha256] = true; });
      var keys = await cache.keys();
      for (var i = 0; i < keys.length; i += 1) {
        var m = /sha256\/([0-9a-f]{64})$/.exec(keys[i].url);
        if (!m || !keep[m[1]]) await cache.delete(keys[i]);
      }
    } catch (e) {
      // nothing to tidy then
    }
  }

  // The replace step of the assembly, as a TransformStream's transformer: the
  // raw image streams through it, and the bytes [config_offset,
  // config_offset + CONFIG_SIZE) become `region`. Each chunk is handed on as
  // it comes (a copy only when it touches the region); nothing is kept but
  // the count. The image must be exactly `entry.size` bytes long.
  function regionTransformer(entry, region, onProgress) {
    if (!(region instanceof Uint8Array) || region.length !== CONFIG_SIZE) throw new Error(MSG.region);
    var size = entry.size;
    var start = entry.config_offset;
    var end = start + CONFIG_SIZE;
    if (!Number.isSafeInteger(size) || !Number.isSafeInteger(start) || start < 0 || end > size) {
      throw new Error(MSG.entry);
    }
    var pos = 0;
    var written = 0;
    var progress = typeof onProgress === 'function' ? onProgress : function () {};
    return {
      transform: function (chunk, controller) {
        var a = pos;
        var b = pos + chunk.length;
        pos = b;
        if (b > size) throw Refused(MSG.length);
        var lo = Math.max(a, start);
        var hi = Math.min(b, end);
        if (lo < hi) {
          var copy = new Uint8Array(chunk);
          copy.set(region.subarray(lo - start, hi - start), lo - a);
          written += hi - lo;
          chunk = copy;
        }
        controller.enqueue(chunk);
        progress(pos, size);
      },
      flush: function () {
        if (pos !== size || written !== CONFIG_SIZE) throw Refused(MSG.length);
      }
    };
  }

  // The finished image: `blob` (the checked base image, one gzip member)
  // unpacked, the region written, packed again as one gzip member. Neither
  // the raw image nor the download is changed or held whole: the bytes
  // stream through, and the result is gathered as the parts of a Blob.
  // `signal` calls it off: the stream is cancelled and nothing is kept.
  async function assemble(blob, entry, region, onProgress, signal) {
    stopped(signal);
    var replace = new TransformStream(regionTransformer(entry, region, onProgress));
    var out = blob.stream()
      .pipeThrough(new global.DecompressionStream('gzip'))
      .pipeThrough(replace)
      .pipeThrough(new global.CompressionStream('gzip'));
    var parts = [];
    var reader = out.getReader();
    var cancel = function () { reader.cancel(Aborted()).catch(function () {}); };
    if (signal) signal.addEventListener('abort', cancel);
    try {
      for (;;) {
        var step = await reader.read();
        stopped(signal);
        if (step.done) break;
        parts.push(step.value);
      }
    } catch (e) {
      parts = null;
      stopped(signal);
      throw e;
    } finally {
      if (signal) signal.removeEventListener('abort', cancel);
    }
    return new Blob(parts, { type: 'application/gzip' });
  }

  // The name of a time zone as the device's zoneinfo has it: the image carries every
  // IANA name (the old ones too) but none under `Etc/`; their names without it are there
  // (`UTC`, `GMT+5`). A name the device lacks would leave its clock on UTC.
  function deviceZone(z) {
    return String(z === undefined || z === null ? '' : z).replace(/^Etc\//, '');
  }

  // The zones to offer and the one chosen: the browser's own list (every name of it is in
  // the image) as the device names them, UTC first when it is missing, and the browser's
  // zone (or its canonical name) when the list holds it, else UTC. Without a list (an
  // older browser) the browser's zone, as the device names it.
  function zoneChoices(resolved, supported, canonical) {
    var zones = [];
    (supported || []).forEach(function (z) {
      var d = deviceZone(z);
      if (d && zones.indexOf(d) < 0) zones.push(d);
    });
    var pick = deviceZone(resolved);
    if (!zones.length) return { zone: pick || 'UTC', zones: zones };
    if (zones.indexOf('UTC') < 0) zones.unshift('UTC');
    if (zones.indexOf(pick) < 0) {
      var canon = deviceZone(typeof canonical === 'function' ? canonical(resolved) : '');
      pick = zones.indexOf(canon) >= 0 ? canon : 'UTC';
    }
    return { zone: pick, zones: zones };
  }

  // The label of `wyrm-<label>.local`, the name the broker announces and its certificate
  // carries (wyrmd `host_label`): the site in lower case, each other character a dash.
  function hostLabel(site) {
    return String(site === undefined || site === null ? '' : site).replace(/[^A-Za-z0-9]/g, '-').toLowerCase();
  }

  // The source of the release the images came from (`release` of the site's index, the
  // tag `images-v…` that tool/site/fetch_images.py copied), else the list of releases.
  function sourceLink(release) {
    if (typeof release === 'string' && /^images-v[0-9A-Za-z.+-]+$/.test(release)) {
      return { href: 'https://github.com/gencto/wyrm/tree/' + encodeURIComponent(release), text: 'its source (' + release + ')' };
    }
    return { href: 'https://github.com/gencto/wyrm/releases', text: 'the WYRM releases' };
  }

  // The name of the finished file: `wyrm-<board>-<site>.img.gz`, of
  // `A-Z a-z 0-9 _ . -` only.
  function fileName(entry, site) {
    var clean = function (s) {
      var t = String(s === undefined || s === null ? '' : s)
        .replace(/[^A-Za-z0-9_.-]+/g, '-')
        .replace(/\.{2,}/g, '.')
        .replace(/^[.-]+|[.-]+$/g, '');
      return t || 'site';
    };
    return 'wyrm-' + clean(entry.board) + '-' + clean(site) + '.img.gz';
  }

  // ------------------------------------------------------------------ page
  var ACCENT = '#E8893A';
  var MONO = "font-family: 'IBM Plex Mono', monospace; ";
  var INPUT = 'box-sizing: border-box; width: 100%; height: 46px; padding: 0 14px; border-radius: 10px; border: 1px solid #3A4249; background: #161A1D; color: #ECE9E1; font-size: 16px; ';
  var LABEL = 'font-size: 15px; font-weight: 600';
  var HINT = 'font-size: 13px; line-height: 1.5; color: #8E979C';
  var ERROR = 'font-size: 14px; line-height: 1.5; color: #F3A766';
  var CARD = 'padding: 20px; border-radius: 12px; background: #161A1D; border: 1px solid #252B30; ';

  function mib(n) { return (Math.round(n / MIB * 10) / 10).toFixed(1) + ' MiB'; }

  function message(e) {
    if (e && typeof e.message === 'string') return e.message;
    return String(e);
  }

  // Which field a refusal of the choices is about, from its sentence
  // (crates/wyrm-image: ChoicesError, ImageError).
  function fieldOf(text, values) {
    var m = /^`([^`]*)` is refused/.exec(text);
    if (m) {
      // the choices carry the trimmed fields, so the sentence names them trimmed
      var trimmed = function (v) { return String(v === undefined || v === null ? '' : v).trim(); };
      if (trimmed(values.address) === m[1]) return 'address';
      if (trimmed(values.gateway) === m[1]) return 'gateway';
      return 'dns';
    }
    if (/\bprefix\b/.test(text)) return 'prefix';
    if (/^the link `/.test(text)) return 'links';
    if (/network ports|choose DHCP|`lan`/.test(text)) return 'network';
    if (/\bsite\b/.test(text)) return 'site-name';
    if (/`timezone`/.test(text)) return 'timezone';
    if (/`ntp`/.test(text)) return 'ntp';
    return 'build';
  }

  // The builder, in `doc` (its containers `st-board`, `st-network`, `st-time`,
  // `st-ssh` and `st-build`), with the WebAssembly `wasm`, the offered
  // `entries` of the index, the `catalog` of links and the `release` tag the
  // images came from (or nothing). `given` holds what the install page asks:
  // `board`, `site`, `links` (ids of the catalog), and `ready`, a function
  // that says why Build must wait (a text) or null. Mounted once: the returned
  // `update({board, site, links})` takes a changed choice of the page.
  function mount(doc, wasm, entries, catalog, release, given) {
    given = given || {};
    function el(tag, attrs, kids) {
      var n = doc.createElement(tag);
      for (var k in attrs || {}) {
        var v = attrs[k];
        if (v === null || v === undefined || v === false) continue;
        if (k === 'style') n.style.cssText = v;
        else if (k === 'onclick') n.addEventListener('click', v);
        else n.setAttribute(k, v === true ? '' : v);
      }
      add(n, kids);
      return n;
    }
    function add(n, kids) {
      if (kids === null || kids === undefined) return;
      if (!Array.isArray(kids)) kids = [kids];
      kids.forEach(function (c) {
        if (c === null || c === undefined || c === false) return;
        if (Array.isArray(c)) add(n, c);
        else n.appendChild(typeof c === 'object' ? c : doc.createTextNode(String(c)));
      });
    }
    function clear(n) {
      while (n.firstChild) n.removeChild(n.firstChild);
      return n;
    }
    function fill(id, kids) {
      var n = doc.getElementById(id);
      if (!n) return null;
      clear(n);
      add(n, kids);
      return n;
    }
    function code(text) { return el('code', null, text); }
    function pressed(n, on) {
      n.setAttribute('aria-pressed', on ? 'true' : 'false');
      n.style.borderColor = on ? ACCENT : '#2A3136';
      n.style.background = on ? '#1B2025' : '#161A1D';
    }

    var links = (catalog && Array.isArray(catalog.links)) ? catalog.links : [];
    var catalogJson = JSON.stringify({ links: links });
    var browserZone = 'UTC';
    try {
      browserZone = Intl.DateTimeFormat().resolvedOptions().timeZone || 'UTC';
    } catch (e) { /* UTC then */ }
    var supported = [];
    try {
      supported = Intl.supportedValuesOf('timeZone');
    } catch (e) { /* a text field then */ }
    var zoneOffer = zoneChoices(browserZone, supported, function (z) {
      try {
        return new Intl.DateTimeFormat('en-US', { timeZone: z }).resolvedOptions().timeZone;
      } catch (e) {
        return '';
      }
    });

    var offers = function (board) {
      return entries.some(function (e) { return e.board === board; });
    };
    var ready = typeof given.ready === 'function' ? given.ready : function () { return null; };
    var told = typeof given.changed === 'function' ? given.changed : function () {};
    var st = {
      board: offers(given.board) ? given.board : entries[0].board,
      site: typeof given.site === 'string' ? given.site : 'plant',
      mode: 'dhcp',
      address: '', prefix: '24', gateway: '', dns: '',
      // without a choice of the page, the broker's own links are on, as wyrmd has them
      links: Array.isArray(given.links) ? given.links.slice()
        : links.filter(function (l) { return l.form === 'service'; }).map(function (l) { return l.id; }),
      timezone: zoneOffer.zone,
      ntp: '',
      ssh: '',
      built: null,
      busy: false
    };

    function entry() {
      return entries.filter(function (e) { return e.board === st.board; })[0];
    }
    function words(text) {
      return String(text).split(/[\s,]+/).filter(function (w) { return w; });
    }
    function choices() {
      var net = { mode: 'dhcp' };
      if (st.mode === 'static') {
        var p = /^\s*\d{1,3}\s*$/.test(st.prefix) ? Number(st.prefix) : 0;
        // a prefix that is no number 0 to 255 gets the device's sentence for prefixes
        net = { mode: 'static', address: st.address.trim(), prefix: p > 255 ? 0 : p, dns: words(st.dns) };
        if (st.gateway.trim()) net.gateway = st.gateway.trim();
      }
      var c = {
        format: CHOICES_FORMAT,
        site: st.site,
        network: net,
        links: st.links.slice(),
        timezone: st.timezone,
        ntp: words(st.ntp)
      };
      if (st.ssh.trim()) c.ssh_keys = st.ssh;
      return c;
    }

    // ---- errors at their fields; a refusal of a choice the page asks (the
    // site, the links) shows at Build
    var errorIds = ['network', 'address', 'prefix', 'gateway', 'dns', 'timezone', 'ntp', 'build', 'download'];
    function clearErrors() {
      errorIds.forEach(function (f) {
        var n = doc.getElementById('st-' + f + '-error');
        if (n) { clear(n); n.hidden = true; }
        var i = doc.getElementById('st-' + f);
        if (i && formControl(i)) i.removeAttribute('aria-invalid');
      });
    }
    function showError(field, text) {
      var n = doc.getElementById('st-' + field + '-error');
      if (!n) n = doc.getElementById('st-build-error');
      clear(n);
      add(n, text);
      n.hidden = false;
      var i = doc.getElementById('st-' + field);
      if (i && formControl(i)) {
        i.setAttribute('aria-invalid', 'true');
        i.focus();
      }
    }
    function formControl(n) {
      return /^(input|select|textarea)$/i.test(n.tagName || n.tag || '');
    }
    function errorSpan(field) {
      return el('span', { id: 'st-' + field + '-error', role: 'alert', hidden: true, style: ERROR });
    }

    // A change of any choice voids a build: its code and region go, and the
    // person builds again (with a new code).
    function changed() {
      // after this call returns: the page reads `files()` of the new choices
      Promise.resolve().then(told);
      if (st.built) {
        // a download or an assembly of the old choices stops here
        if (st.built.abort) st.built.abort.abort();
        st.built = null;
        clear(doc.getElementById('st-code'));
        doc.getElementById('st-code').hidden = true;
        fill('st-after', null);
        doc.getElementById('st-after').hidden = true;
        var note = doc.getElementById('st-build-note');
        clear(note);
        add(note, 'Your choices changed: build again. The image gets a new code.');
        note.hidden = false;
      }
    }
    function input(id, value, attrs, onValue) {
      var a = { id: id, type: 'text', autocomplete: 'off', spellcheck: 'false', style: INPUT + MONO };
      for (var k in attrs || {}) a[k] = attrs[k];
      var n = el(a.type === 'textarea' ? 'textarea' : 'input', a);
      n.value = value;
      n.addEventListener('input', function () { onValue(n.value); changed(); });
      return n;
    }
    function field(id, label, control, hint) {
      return el('div', { style: 'display: flex; flex-direction: column; gap: 8px; min-width: 0' }, [
        el('label', { for: id, style: LABEL }, label),
        control,
        hint ? el('span', { style: HINT }, hint) : null,
        errorSpan(id.replace(/^st-/, ''))
      ]);
    }

    // ---- the board the page chose: what its image is
    function showBoard() {
      var e = entry();
      fill('st-board', [
        el('span', { style: 'font-size: 17px; font-weight: 600' }, e.title || e.board),
        e.notes ? el('span', { style: 'font-size: 14px; line-height: 1.55; color: #A3ABAF' }, e.notes) : null,
        el('span', { style: MONO + 'font-size: 12px; color: #8E979C' },
          e.board + ' · download ' + mib(e.download.size) + ' · image ' + mib(e.size) + ' · OpenWrt ' + e.openwrt + ' · wyrmd ' + e.wyrmd)
      ]);
    }
    showBoard();

    // ---- Network
    var dhcpBtn = el('button', { id: 'st-net-dhcp', type: 'button', style: 'min-height: 44px; padding: 8px 18px; border-radius: 999px; border: 1px solid #2A3136; color: #ECE9E1; font-size: 14px', onclick: function () { setMode('dhcp'); changed(); } }, 'DHCP');
    var staticBtn = el('button', { id: 'st-net-static', type: 'button', style: 'min-height: 44px; padding: 8px 18px; border-radius: 999px; border: 1px solid #2A3136; color: #ECE9E1; font-size: 14px', onclick: function () { if (entry().lan) { setMode('static'); changed(); } } }, 'Static address');
    var staticBox = el('div', { id: 'st-static', hidden: true, style: 'display: grid; grid-template-columns: repeat(auto-fit, minmax(200px, 1fr)); gap: 16px' }, [
      field('st-address', 'Address', input('st-address', st.address, { inputmode: 'decimal', placeholder: '192.168.1.20' }, function (v) { st.address = v; })),
      field('st-prefix', 'Prefix length', input('st-prefix', st.prefix, { inputmode: 'numeric', placeholder: '24' }, function (v) { st.prefix = v; }), '24 is 255.255.255.0'),
      field('st-gateway', 'Gateway (optional)', input('st-gateway', st.gateway, { inputmode: 'decimal', placeholder: '192.168.1.1' }, function (v) { st.gateway = v; })),
      field('st-dns', 'DNS servers (optional)', input('st-dns', st.dns, { placeholder: '192.168.1.1, 9.9.9.9' }, function (v) { st.dns = v; }))
    ]);
    var netNote = el('span', { style: HINT });
    var ntpHint = el('span', { id: 'st-ntp-hint', style: HINT });
    function setMode(mode) {
      st.mode = mode;
      pressed(dhcpBtn, mode === 'dhcp');
      pressed(staticBtn, mode === 'static');
      staticBox.hidden = mode !== 'static';
      clear(ntpHint);
      add(ntpHint, mode === 'static'
        ? 'With a static address, give DNS servers (under Network) or NTP servers by their addresses: without DNS the device cannot resolve the names of the OpenWrt pool, and its clock stays as it starts. At most 16.'
        : 'Without them, the device uses those of DHCP, then the OpenWrt pool. At most 16.');
    }
    function networkState() {
      var lan = entry().lan;
      staticBtn.disabled = !lan;
      clear(netNote);
      add(netNote, lan
        ? 'DHCP: the device asks your network for its address. A static address goes on the board\'s LAN ports.'
        : 'This board\'s image does not say which network ports it has: it takes its address from DHCP.');
    }
    fill('st-network', [
      el('div', { role: 'group', 'aria-label': 'Network', style: 'display: flex; flex-wrap: wrap; gap: 10px' }, [dhcpBtn, staticBtn]),
      netNote,
      errorSpan('network'),
      staticBox
    ]);
    setMode('dhcp');
    networkState();

    // ---- Time
    var zones = zoneOffer.zones;
    var zoneControl;
    if (zones.length) {
      zoneControl = el('select', { id: 'st-timezone', style: INPUT }, zones.map(function (z) {
        return el('option', { value: z, selected: z === st.timezone }, z);
      }));
      zoneControl.value = st.timezone;
      zoneControl.addEventListener('change', function () { st.timezone = zoneControl.value; changed(); });
    } else {
      zoneControl = input('st-timezone', st.timezone, { placeholder: 'Europe/Kyiv' }, function (v) { st.timezone = v; });
    }
    fill('st-time', el('div', { style: 'display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 280px), 1fr)); gap: 20px' }, [
      field('st-timezone', 'Time zone', zoneControl, zones.length
        ? 'This browser\'s zone is chosen.'
        : 'This browser\'s zone is chosen. A name the device does not know leaves its clock on UTC.'),
      field('st-ntp', 'NTP servers (optional)', input('st-ntp', st.ntp, { placeholder: 'ntp.example.org, 192.168.1.1' }, function (v) { st.ntp = v; }),
        ntpHint)
    ]));

    // ---- SSH
    fill('st-ssh', field('st-ssh-keys', 'SSH public keys for root (optional)',
      input('st-ssh-keys', st.ssh, { type: 'textarea', rows: '3', placeholder: 'ssh-ed25519 AAAA… you@laptop', style: INPUT + MONO + 'height: auto; min-height: 92px; padding: 12px 14px; resize: vertical' }, function (v) { st.ssh = v; }),
      'Without a key, the device has no SSH login. Only the public key goes in.'));

    // ---- Build
    var buildBtn = el('button', {
      id: 'st-build-button', type: 'button',
      style: 'align-self: flex-start; min-height: 48px; padding: 10px 24px; border-radius: 10px; border: 1px solid ' + ACCENT + '; background: ' + ACCENT + '; color: #0E1113; font-size: 16px; font-weight: 600',
      onclick: build
    }, 'Build');
    fill('st-build', [
      buildBtn,
      el('span', { id: 'st-build-note', hidden: true, style: HINT }),
      errorSpan('build'),
      el('div', { id: 'st-code', hidden: true, style: 'display: flex; flex-direction: column; gap: 18px' }),
      el('div', { id: 'st-after', hidden: true, style: 'display: flex; flex-direction: column; gap: 16px' })
    ]);

    function build() {
      clearErrors();
      changed();
      var note = doc.getElementById('st-build-note');
      note.hidden = true;
      var wait = ready();
      if (wait) {
        showError('build', wait);
        return;
      }
      var e = entry();
      var c = choices();
      var choicesJson = JSON.stringify(c);
      var entryJson = JSON.stringify(e);
      try {
        wasm.check_choices(choicesJson, entryJson, catalogJson);
      } catch (err) {
        var text = message(err);
        showError(fieldOf(text, st), text);
        return;
      }
      var setup = null;
      var shownCode;
      var qr;
      var region;
      try {
        setup = wasm.new_setup(global.crypto.getRandomValues(new Uint8Array(16)));
        region = wasm.region_for(choicesJson, entryJson, catalogJson, setup.hash_hex);
        shownCode = setup.code;
        qr = setup.qr_svg;
      } catch (err) {
        showError('build', message(err));
        return;
      } finally {
        // the code stays in the page's text only
        if (setup) setup.free();
      }
      st.built = { entry: e, site: c.site, region: region };
      showCode(shownCode, qr);
    }

    function showCode(text, qr) {
      var qrBox = el('div', { id: 'st-code-qr', role: 'img', 'aria-label': 'The setup code as a QR code', style: 'width: 168px; height: 168px; padding: 10px; border-radius: 8px; background: #ECE9E1; color: #0E1113; flex: 0 0 auto' });
      // the SVG is made by the WebAssembly (crates/wyrm-image-web, `qr_svg`): numbers and
      // fixed markup only, nothing a person typed
      qrBox.innerHTML = qr;
      var box = el('input', { id: 'st-wrote-it', type: 'checkbox', style: 'width: 20px; height: 20px; margin: 0; accent-color: ' + ACCENT });
      var dl = el('button', {
        id: 'st-download', type: 'button', disabled: true,
        style: 'align-self: flex-start; min-height: 48px; padding: 10px 24px; border-radius: 10px; border: 1px solid #6CC4B0; background: transparent; color: #ECE9E1; font-size: 16px; font-weight: 600',
        onclick: download
      }, 'Download ' + fileName(st.built.entry, st.built.site));
      box.addEventListener('change', function () { dl.disabled = !box.checked || st.busy; });
      var panel = fill('st-code', [
        el('p', { role: 'note', style: 'margin: 0; padding: 14px 18px; border-radius: 12px; border: 1px solid #5A4330; background: #161A1D; font-size: 15px; line-height: 1.6; color: #ECE9E1' }, [
          el('strong', null, 'Write this code down. It is shown once and is not stored anywhere.'),
          ' The image holds only its hash. Whoever has the code makes the first admin of this broker: keep it apart from the card.'
        ]),
        el('div', { style: 'display: flex; flex-wrap: wrap; gap: 20px; align-items: center' }, [
          el('div', { style: 'flex: 1 1 260px; min-width: 0; display: flex; flex-direction: column; gap: 8px' }, [
            el('span', { style: MONO + 'font-size: 13px; color: #8E979C' }, 'setup code'),
            // the groups break between lines only after a dash
            el('p', { id: 'st-code-text', style: 'margin: 0; ' + MONO + 'font-size: 22px; line-height: 1.5; font-weight: 600; letter-spacing: 0.08em; color: #ECE9E1' },
              text.split('-').map(function (g, i, all) {
                return el('span', { style: 'white-space: nowrap' }, g + (i < all.length - 1 ? '-' : ''));
              })),
            el('span', { style: HINT }, 'It makes the first admin of the broker. Lower case, spaces and dashes do not matter.')
          ]),
          qrBox
        ]),
        el('div', { style: 'display: flex; gap: 10px; align-items: center' }, [
          box,
          el('label', { for: 'st-wrote-it', style: 'font-size: 15px; font-weight: 600' }, 'I wrote it down')
        ]),
        dl,
        el('div', { id: 'st-progress-box', hidden: true, style: 'display: flex; flex-direction: column; gap: 6px; max-width: 560px' }, [
          el('progress', { id: 'st-progress', max: '1', value: '0', style: 'width: 100%; height: 10px; accent-color: ' + ACCENT }),
          el('span', { id: 'st-progress-text', 'aria-live': 'polite', style: MONO + 'font-size: 13px; color: #A3ABAF' })
        ]),
        errorSpan('download')
      ]);
      panel.hidden = false;
    }

    function progress(label, got, total) {
      var bar = doc.getElementById('st-progress');
      bar.max = total;
      bar.value = got;
      var t = doc.getElementById('st-progress-text');
      clear(t);
      add(t, label + ' ' + mib(got) + ' of ' + mib(total));
    }

    async function download() {
      var built = st.built;
      var box = doc.getElementById('st-wrote-it');
      if (!built || !box.checked || st.busy) return;
      var dl = doc.getElementById('st-download');
      var err = doc.getElementById('st-download-error');
      clear(err);
      err.hidden = true;
      st.busy = true;
      dl.disabled = true;
      doc.getElementById('st-progress-box').hidden = false;
      var abort = typeof global.AbortController === 'function' ? new global.AbortController() : null;
      built.abort = abort;
      var signal = abort ? abort.signal : undefined;
      try {
        var base = await fetchImage(built.entry, function (got, total) { progress('Downloading the base image:', got, total); }, signal);
        if (st.built !== built) return;
        var out = await assemble(base, built.entry, built.region, function (got, total) { progress('Writing your settings into the image:', got, total); }, signal);
        base = null;
        if (st.built !== built) return;
        save(out, fileName(built.entry, built.site));
        var t = doc.getElementById('st-progress-text');
        clear(t);
        add(t, 'Done: ' + fileName(built.entry, built.site) + ', ' + mib(out.size) + '.');
        after(built.entry, built.site);
      } catch (e) {
        // a build the person voided says nothing; a refusal says whether a retry helps
        if (st.built !== built || (e && e.name === 'AbortError')) return;
        add(err, message(e));
        err.hidden = false;
      } finally {
        built.abort = null;
        st.busy = false;
        if (st.built === built) dl.disabled = !box.checked;
      }
    }

    function save(blob, name) {
      var url = URL.createObjectURL(blob);
      var a = el('a', { href: url, download: name, hidden: true });
      doc.body.appendChild(a);
      a.click();
      a.remove();
      setTimeout(function () { URL.revokeObjectURL(url); }, 60000);
    }

    // The steps to write the card (docs/operations.md, "Write the card"), and
    // where the image's parts come from.
    var source = sourceLink(release);
    function after(e, site) {
      var name = fileName(e, site);
      var stem = e.file.replace(/\.img$/, '');
      var steps = [
        ['Write ', code(name), ' whole to a card at least ' + mib(e.size + 34 * MIB) + ': Raspberry Pi Imager (Choose OS ▸ Use custom), balenaEtcher, or ',
          code('gzip -dc ' + name + ' | sudo dd of=/dev/sdX bs=4M conv=fsync'), ' (check the device name with lsblk first). The rest of the card becomes the data partition. If Raspberry Pi Imager offers OS customisation, choose No: it does not apply to this image.'],
        e.notes ? [e.title || e.board, ': ', e.notes] : null,
        ['Start the board. At the first boot the device takes in your settings, makes its data partition and starts the broker.'],
        ['While the broker has no user, the setup code makes its first admin. On a computer in the same network (wyr is not published as a binary yet: ',
          code('cargo install --locked --git https://github.com/gencto/wyrm wyr'),
          ' builds it, with Rust installed), run ',
          code('wyr setup --gateway https://wyrm-' + hostLabel(site) + '.local:8445'),
          ' (the name the device announces; where it does not resolve, the device\'s IP address instead) and type the code when it asks. It proves the device by the code before it sends anything, then asks for the admin\'s password and prints the code of the device\'s CA: keep it (',
          el('a', { href: '../docs/operations.html#first-admin-from-a-setup-code-adr-0051-3' }, 'First admin from a setup code'),
          '). Studio does not ask for the code yet: that screen is planned.']
      ].filter(Boolean);
      fill('st-after', [
        el('h4', { style: 'margin: 0; font-size: 18px; font-weight: 600' }, 'Write the card'),
        el('ol', { style: 'margin: 0; padding-left: 22px; display: flex; flex-direction: column; gap: 10px; font-size: 15px; line-height: 1.6; color: #C5CBCE' },
          steps.map(function (s) { return el('li', null, s); })),
        el('div', { style: CARD + 'display: flex; flex-direction: column; gap: 8px; font-size: 14px; line-height: 1.6; color: #A3ABAF' }, [
          el('span', { style: 'font-size: 15px; font-weight: 600; color: #ECE9E1' }, 'What is in the image'),
          el('span', null, ['OpenWrt ' + e.openwrt + ': ', el('a', { href: 'https://github.com/openwrt/openwrt/tree/v' + encodeURIComponent(e.openwrt) }, 'its source')]),
          // the tag of the images release the deploy copied (its source at that tag), else
          // the releases of the repository
          el('span', null, ['wyrmd ' + e.wyrmd + ': ', el('a', { href: source.href }, source.text)]),
          el('span', null, ['The packages of the image: ', el('a', { href: IMAGES + encodeURIComponent(stem + '.manifest') }, stem + '.manifest'),
            e.manifest_sha256 ? [' (SHA-256 ', code(e.manifest_sha256), ')'] : null]),
          el('span', null, ['More: ', el('a', { href: '../docs/operations.html#board-images-adr-0051-4' }, 'Board images'), ' in the operations guide.'])
        ])
      ]);
      doc.getElementById('st-after').hidden = false;
    }

    // A choice the page asks changed (`next`: any of board, site, links). The
    // same choice again changes nothing: a page that renders again keeps the
    // code it shows.
    function update(next) {
      next = next || {};
      var moved = false;
      if (typeof next.board === 'string' && next.board !== st.board && offers(next.board)) {
        st.board = next.board;
        if (!entry().lan && st.mode === 'static') setMode('dhcp');
        networkState();
        showBoard();
        moved = true;
      }
      if (typeof next.site === 'string' && next.site !== st.site) {
        st.site = next.site;
        moved = true;
      }
      if (Array.isArray(next.links)) {
        var set = function (ids) { return ids.slice().sort().join('\n'); };
        if (set(next.links) !== set(st.links)) {
          st.links = next.links.slice();
          moved = true;
        }
      }
      if (moved) {
        changed();
        // a refusal of the old choices says nothing of the new ones
        var err = doc.getElementById('st-build-error');
        if (err) { clear(err); err.hidden = true; }
      }
    }

    // The files the region will carry for the choices as they are, without `setup` (the
    // hash of a code made at Build): `{files: [{name, text}]}`, or `{error}` with the
    // sentence of the refusal while a choice is not yet one the image takes.
    function files() {
      try {
        return { files: wasm.files_for(JSON.stringify(choices()), JSON.stringify(entry()), catalogJson) };
      } catch (err) {
        return { error: message(err) };
      }
    }

    pruneCache(entries);
    return { state: st, choices: choices, update: update, files: files };
  }

  // ------------------------------------------------------- loading the parts
  // The script's own address, read while it runs: the WebAssembly is beside it.
  var script = global.document && global.document.currentScript ? global.document.currentScript.src : '';
  var wasmLoad = null;

  // A board name as the index has it, safe in a page's attribute and selector.
  function plainBoard(board) {
    return typeof board === 'string' && /^[a-z0-9][a-z0-9-]{0,63}$/.test(board);
  }

  // The index beside the page, read before anything else is loaded, so the
  // page can list the boards: `{state: 'none'}` when no image is published,
  // `{state: 'error', message}`, or `{state: 'ok', text, boards}` with the
  // entries that name a download. The WebAssembly checks the text again
  // (`prepare`) before anything is built from it.
  async function readIndex() {
    var res;
    try {
      res = await global.fetch(IMAGES + 'index.json', { cache: 'no-cache' });
    } catch (e) {
      return { state: 'error', message: 'The list of images could not be loaded. Check the connection and reload the page.' };
    }
    if (res.status === 404) return { state: 'none' };
    if (!res.ok) {
      return { state: 'error', message: 'The list of images could not be loaded (HTTP ' + res.status + '). Reload the page.' };
    }
    var text;
    var index;
    try {
      text = await res.text();
      index = JSON.parse(text);
    } catch (e) {
      return { state: 'error', message: 'The list of images is refused: it is no JSON.' };
    }
    var boards = (index && Array.isArray(index.images) ? index.images : []).filter(function (e) {
      return e && plainBoard(e.board) && e.download && typeof e.download === 'object';
    });
    if (!boards.length) return { state: 'none' };
    return { state: 'ok', text: text, boards: boards };
  }

  // The WebAssembly of crates/wyrm-image-web, loaded once.
  function loadWasm() {
    if (!wasmLoad) {
      wasmLoad = import(new URL('wasm/wyrm_image_web.js', script).href).then(function (m) {
        return Promise.resolve(m.default()).then(function () { return m; });
      });
      wasmLoad.catch(function () { wasmLoad = null; });
    }
    return wasmLoad;
  }

  // What `mount` needs, from the text of the index (`readIndex`): the
  // WebAssembly, the entries it accepts, the catalog of links and the tag of
  // the release the images came from. A refusal is an Error with the words to
  // show.
  async function prepare(text) {
    var wasm;
    try {
      wasm = await loadWasm();
    } catch (e) {
      throw new Error('This browser could not run the image builder (WebAssembly). Use a current Chrome, Edge, Firefox or Safari, or build the image with wyr image build.');
    }
    var entries;
    try {
      entries = wasm.check_index(text);
    } catch (e) {
      throw new Error('The list of images is refused: ' + message(e));
    }
    if (!entries.length) throw new Error('The list of images names no image this page can fetch.');
    // the tag the deploy copied the images from (an addition to the release's index)
    var release = null;
    try {
      release = JSON.parse(text).release;
    } catch (e) { /* checked above: it parses */ }
    var catalog = { links: [] };
    try {
      var c = await global.fetch(IMAGES + 'catalog.json', { cache: 'no-cache' });
      if (c.ok) catalog = await c.json();
    } catch (e) {
      // no links to choose then
    }
    if (!catalog || !Array.isArray(catalog.links)) catalog = { links: [] };
    return { wasm: wasm, entries: entries, catalog: catalog, release: release };
  }

  global.wyrmImageBuilder = {
    CONFIG_SIZE: CONFIG_SIZE,
    IMAGES: IMAGES,
    MSG: MSG,
    fetchImage: fetchImage,
    assemble: assemble,
    regionTransformer: regionTransformer,
    fileName: fileName,
    fieldOf: fieldOf,
    deviceZone: deviceZone,
    zoneChoices: zoneChoices,
    hostLabel: hostLabel,
    sourceLink: sourceLink,
    readIndex: readIndex,
    prepare: prepare,
    mount: mount
  };
})(globalThis);
