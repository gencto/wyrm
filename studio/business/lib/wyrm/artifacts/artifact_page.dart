import 'dart:convert';

import 'package:crypto/crypto.dart';
import 'package:models/view_artifact.dart';

import 'artifact_rules.dart';

// An artifact's file as the frame is given it (ADR 0058 decision 2): the
// file itself, after a head of the host's own.

/// What the page may load: nothing. Its scripts and styles are inline, its
/// pictures are in the file (`data:`) or made by it (`blob:`), its fonts are
/// the system's. (`form-action` and `base-uri` do not come from
/// `default-src`; the rest is written out for an engine that errs.)
///
/// No policy names WebRTC: Chrome sends its packets whatever stands here
/// (measured 2026-12-23). A desktop web view switches it off (Lockdown
/// Mode); a browser has no such switch, so a page there is drawn only when
/// the project's `artifactsInBrowser` is on.
const artifactCsp =
    // ignore: lines_longer_than_80_chars, one policy, one line.
    "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data: blob:; connect-src 'none'; frame-src 'none'; object-src 'none'; worker-src 'none'; form-action 'none'; base-uri 'none'";

/// [file] as the document a frame loads. The head goes before the first
/// byte of the file and the file is not looked into: an HTML parser takes
/// what is first, so nothing in the file runs before the policy and the
/// host's script, and the file's own `<!doctype>`, `<html>` and `<head>`
/// join the ones already open.
String artifactDocument(String file) => [
  '<!doctype html><meta charset="utf-8">',
  '<meta http-equiv="Content-Security-Policy" content="$artifactCsp">',
  '<meta name="viewport" content="width=device-width, initial-scale=1">',
  '<script>$artifactScript</script>',
  if (file.startsWith('\ufeff')) file.substring(1) else file,
].join();

/// Why a file cannot be an artifact.
enum ArtifactFileFault {
  empty,
  tooLarge,

  /// It names `RTCPeerConnection`.
  webRtc,

  /// It holds a frame, an object or an embed.
  frame,
}

final _rtc = RegExp('RTCPeerConnection', caseSensitive: false);
final _frame = RegExp(
  r'<\s*(?:iframe|frame|frameset|object|embed|portal|fencedframe)\b',
  caseSensitive: false,
);

/// Why [file] cannot be an artifact; null when it can. The last two stop an
/// accident, not an attack: a script can put both names together.
ArtifactFileFault? artifactFileFault(String file) => file.trim().isEmpty
    ? ArtifactFileFault.empty
    : file.length > ArtifactLimits.fileBytes ||
          utf8.encode(file).length > ArtifactLimits.fileBytes
    ? ArtifactFileFault.tooLarge
    : _rtc.hasMatch(file)
    ? ArtifactFileFault.webRtc
    : _frame.hasMatch(file)
    ? ArtifactFileFault.frame
    : null;

/// The SHA-256 of [file], in hex: what *Allow setting values* is given for.
/// It names one text only among those that are well-formed
/// ([isWellFormedText]): a surrogate alone is hashed as U+FFFD, whichever
/// it is.
String artifactHash(String file) =>
    sha256.convert(utf8.encode(file)).toString();

/// Whether [text] is well-formed UTF-16: every surrogate is half of a pair.
/// A file read from a disk is; a text out of JSON (`"\ud800"`) need not be.
bool isWellFormedText(String text) {
  for (var i = 0; i < text.length; i++) {
    final unit = text.codeUnitAt(i);
    if (unit & 0xf800 != 0xd800) {
      continue;
    }
    final low = i + 1 < text.length ? text.codeUnitAt(i + 1) : 0;
    if (unit & 0xfc00 != 0xd800 || low & 0xfc00 != 0xdc00) {
      return false;
    }
    i++;
  }
  return true;
}

/// Whether [a] may ask to set values with [file] as its page: a person
/// allowed it for exactly these bytes. New bytes under an old name have no
/// permission, however they came: an import, a draft, a hand-edited store.
/// A text that is not well-formed has none at all: its hash is also that
/// of other texts.
bool artifactMayWrite(ViewArtifact a, String? file) =>
    file != null &&
    a.allowWrites != null &&
    isWellFormedText(file) &&
    a.allowWrites == artifactHash(file);

/// The script that hands [message] to a page that is the top document of a
/// web view.
String artifactPost(String message) =>
    'window.postMessage(${jsonEncode(message)}, "*");';

/// `wyrm.js`: the page's side of `wyrm-bridge/1`
/// (docs/design/specs/artifacts.md). It runs in the page, so the host
/// trusts nothing of it: every bound here is there again in
/// `ArtifactHost`. What it takes away (WebRTC, frames of its own) are ways
/// out that the page's policy does not name.
///
/// In a frame the messages go to the parent. In a web view, where the page
/// is the top document, they go to the channel `wyrm`
/// (`postMessage(text)`), which this script takes before it puts its own
/// `wyrm` in that place; the host's come as `message` events, sent with
/// [artifactPost].
// ignore: unnecessary_raw_strings, a `$` written in it later stays JavaScript.
const artifactScript = r'''
(() => {
  'use strict';
  const framed = window.parent !== window;
  const up = window.parent;
  const channel = window.wyrm;
  const send = framed ? (m) => up.postMessage(m, '*') : (m) => channel && channel.postMessage(m);
  const {stringify, parse} = JSON;

  for (const name of ['RTCPeerConnection', 'webkitRTCPeerConnection', 'RTCDataChannel', 'RTCIceTransport', 'WebTransport']) {
    try { delete window[name]; } catch (_) {}
    try { Object.defineProperty(window, name, {value: undefined, writable: false, configurable: false}); } catch (_) {}
  }
  const inner = 'iframe,frame,object,embed,portal,fencedframe';
  const sweep = (nodes) => {
    for (const n of nodes) {
      if (n.nodeType !== 1) continue;
      if (n.matches(inner)) { n.remove(); continue; }
      n.querySelectorAll(inner).forEach((f) => f.remove());
      if (n.shadowRoot) watch(n.shadowRoot);
    }
  };
  const watch = (root) => {
    new MutationObserver((all) => all.forEach((m) => sweep(m.addedNodes))).observe(root, {childList: true, subtree: true});
    sweep(root.children);
  };
  const attach = Element.prototype.attachShadow;
  Element.prototype.attachShadow = function (init) {
    const root = attach.call(this, init);
    watch(root);
    return root;
  };
  watch(document);

  const waiting = new Map();
  const values = new Map();
  const nodes = new Map();
  const layouts = new Set();
  let next = 1;
  let layout = null;
  let reads = 0;
  const queue = [];

  const refused = (code) => Object.assign(new Error(code), {name: 'WyrmError', code});
  const ask = (op, fields) => new Promise((done, fail) => {
    const id = next++;
    let text;
    try { text = stringify({id, op, ...fields}); } catch (_) { return fail(refused('bad_request')); }
    if (text.length > 65536) return fail(refused('too_large'));
    waiting.set(id, {done, fail});
    send(text);
  });
  const pump = () => {
    while (reads < 8 && queue.length) {
      const {op, fields, done, fail} = queue.shift();
      reads++;
      ask(op, fields).then(done, fail).finally(() => { reads--; pump(); });
    }
  };
  const read = (op, fields) => new Promise((done, fail) => { queue.push({op, fields, done, fail}); pump(); });
  const call = (f, ...args) => { try { f(...args); } catch (e) { setTimeout(() => { throw e; }); } };

  window.addEventListener('message', (e) => {
    if (framed && e.source !== up) return;
    if (typeof e.data !== 'string') return;
    let m;
    try { m = parse(e.data); } catch (_) { return; }
    if (m.id !== undefined) {
      const w = waiting.get(m.id);
      waiting.delete(m.id);
      if (w) m.error === undefined ? w.done(m.ok) : w.fail(refused(m.error));
      return;
    }
    if (m.ev === 'values') {
      for (const [key, v] of Object.entries(m.values)) {
        const at = values.get(key);
        if (!at) continue;
        at.last = v;
        at.calls.forEach((f) => call(f, key, v));
      }
    } else if (m.ev === 'list') {
      const at = nodes.get(m.key);
      if (!at) return;
      at.last = m;
      at.calls.forEach((f) => call(f, m.children, m.error));
    } else if (m.ev === 'layout') {
      layout = Object.freeze({width: m.width, height: m.height, density: m.density, theme: m.theme});
      document.documentElement.dataset.theme = m.theme;
      document.documentElement.dataset.density = m.density;
      layouts.forEach((f) => call(f, layout));
    }
  });

  const follow = (map, key, f, replay) => {
    let at = map.get(key);
    const fresh = !at;
    if (fresh) map.set(key, at = {calls: new Set(), last: undefined});
    at.calls.add(f);
    if (at.last !== undefined) queueMicrotask(() => at.calls.has(f) && call(replay, at.last));
    return fresh;
  };
  const leave = (map, key, f) => {
    const at = map.get(key);
    if (!at || !at.calls.delete(f) || at.calls.size) return false;
    map.delete(key);
    return true;
  };
  const quiet = () => {};

  const wyrm = Object.freeze({
    version: 1,
    get layout() { return layout; },
    onLayout(f) {
      layouts.add(f);
      if (layout) queueMicrotask(() => layouts.has(f) && call(f, layout));
      return () => layouts.delete(f);
    },
    subscribe(keys, callback) {
      const all = [...new Set([].concat(keys).map(String))];
      const f = (key, v) => callback(key, v);
      const fresh = all.filter((key) => follow(values, key, f, (v) => f(key, v)));
      if (fresh.length) ask('subscribe', {keys: fresh}).catch((e) => fresh.forEach((key) => call(f, key, {v: null, q: 'none', t: null, error: e.code})));
      return () => {
        const gone = all.filter((key) => leave(values, key, f));
        if (gone.length) ask('unsubscribe', {keys: gone}).catch(quiet);
      };
    },
    list(key, callback) {
      const f = (children, error) => callback(children, error);
      if (follow(nodes, key, f, (m) => f(m.children, m.error))) {
        ask('list', {key}).catch((e) => { nodes.delete(key); call(f, [], e.code); });
      }
      return () => { if (leave(nodes, key, f)) ask('unlist', {key}).catch(quiet); };
    },
    history: (key, {range = '24h', rollup, interval, limit} = {}) => read('history', {key, range, rollup, interval, limit}),
    query: (query, {from, limit} = {}) => read('query', {query, from, limit}),
    set: (key, value) => ask('set', {key, value}),
    invoke: (key, action, args) => ask('invoke', {key, action, args}),
  });
  Object.defineProperty(window, 'wyrm', {value: wyrm, writable: false, configurable: false});
  ask('hello', {}).catch(quiet);
})();
''';
