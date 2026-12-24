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
/// `webrtc 'block'` is written for an engine that obeys it. Chrome 159 and
/// WebKit 27.2 do not (measured 2026-12-24, `tool/artifact_attacks
/// --layer policy`): in a browser WebRTC is held by [artifactScript]
/// alone, on a computer by the web view (Lockdown Mode). Nothing here stops
/// the page from sending its own frame to another address: the document
/// around the frame does ([viewerCsp]), and in Chrome only after the name
/// was looked up and a connection opened.
const artifactCsp =
    // ignore: lines_longer_than_80_chars, one policy, one line.
    "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data: blob:; connect-src 'none'; frame-src 'none'; child-src 'none'; fenced-frame-src 'none'; object-src 'none'; worker-src 'none'; media-src 'none'; font-src 'none'; manifest-src 'none'; form-action 'none'; base-uri 'none'; webrtc 'block'";

/// The policy of the document that holds the frames of HTML pages in a
/// browser (the viewer). A frame made from text takes it over, and only
/// this one is asked when a page sends its own frame elsewhere:
/// `frame-src 'none'` refuses that before a request is sent. The viewer
/// itself needs no WebRTC.
const viewerCsp = "frame-ancestors 'none'; frame-src 'none'; webrtc 'block'";

/// [file] as the document a frame loads. The head goes before the first
/// byte of the file and the file is not looked into: an HTML parser takes
/// what is first, so nothing in the file runs before the policy and the
/// host's script, and the file's own `<!doctype>`, `<html>` and `<head>`
/// join the ones already open.
String artifactDocument(String file) => [
  '<!doctype html><meta charset="utf-8">',
  '<meta http-equiv="Content-Security-Policy" content="$artifactCsp">',
  // No name is looked up ahead for a link of the page, and no address of
  // the viewer goes on with a request.
  '<meta http-equiv="x-dns-prefetch-control" content="off">',
  '<meta name="referrer" content="no-referrer">',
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

  /// It holds a frame, an object, an embed or a `link` element, or it
  /// declares a shadow tree (`shadowrootmode`). (A `link` can make a
  /// browser ask for an address the policy does not cover: Chrome fetched
  /// `rel="prerender"`, measured 2026-12-24. A declared closed tree hides
  /// what is in it from `wyrm.js`: a link pressed there was followed.)
  frame,
}

final _rtc = RegExp('RTCPeerConnection', caseSensitive: false);
final _frame = RegExp(
  r'<\s*(?:iframe|frame|frameset|object|embed|portal|fencedframe|link)\b',
  caseSensitive: false,
);
final _shadow = RegExp('shadowrootmode', caseSensitive: false);

/// Why [file] cannot be an artifact; null when it can. A parser makes such
/// an element only from a text that spells its name, so the last one holds
/// for what is in the file; what a script puts together later is refused by
/// `wyrm.js` ([artifactScript]). The name of the constructor stops an
/// accident only.
ArtifactFileFault? artifactFileFault(String file) => file.trim().isEmpty
    ? ArtifactFileFault.empty
    : file.length > ArtifactLimits.fileBytes ||
          utf8.encode(file).length > ArtifactLimits.fileBytes
    ? ArtifactFileFault.tooLarge
    : _rtc.hasMatch(file)
    ? ArtifactFileFault.webRtc
    : _frame.hasMatch(file) || _shadow.hasMatch(file)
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
/// out that the page's policy does not name; `tool/artifact_attacks` runs
/// pages that try each of them in real browsers.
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

  try {
  // What follows shuts ways out that the policy does not name. The page
  // runs after this script and may change every built-in object, so what
  // is used later is taken now, and nothing later is called by its name.
  const W = window;
  const D = document;
  const apply = Reflect.apply;
  const uncurry = Function.prototype.bind.bind(Function.prototype.call);
  const defineProperty = Object.defineProperty;
  const getDescriptor = Object.getOwnPropertyDescriptor;
  const getProto = Object.getPrototypeOf;
  const Refusal = W.DOMException || Error;
  const find = (o, name) => {
    for (; o; o = getProto(o)) {
      const d = getDescriptor(o, name);
      if (d) return d;
    }
  };
  const lock = (o, name, value) => {
    try { defineProperty(o, name, {value, writable: false, configurable: false}); } catch (_) {}
  };
  const gone = (o, name) => {
    for (; o; o = getProto(o)) {
      try { delete o[name]; } catch (_) {}
      if (getDescriptor(o, name)) lock(o, name, undefined);
    }
  };
  const never = (what) => function () { throw new Refusal(what + ' is not available in a page of a view', 'NotSupportedError'); };

  // 1. Names that reach the network past the policy (WebRTC), and those
  // the policy refuses anyway.
  for (const name of Object.getOwnPropertyNames(W)) {
    if (/^(?:webkit|moz)?RTC/.test(name)) gone(W, name);
  }
  for (const name of [
    'RTCPeerConnection', 'webkitRTCPeerConnection', 'mozRTCPeerConnection', 'RTCDataChannel', 'RTCSessionDescription',
    'RTCIceCandidate', 'RTCIceTransport', 'MediaDevices', 'WebTransport', 'WebSocket', 'WebSocketStream', 'EventSource',
    'XMLHttpRequest', 'fetch', 'fetchLater', 'Worker', 'SharedWorker', 'PresentationRequest', 'documentPictureInPicture',
    'XSLTProcessor',
  ]) {
    gone(W, name);
    lock(W, name, undefined);
  }
  for (const name of ['sendBeacon', 'mediaDevices', 'serviceWorker', 'getUserMedia', 'webkitGetUserMedia', 'mozGetUserMedia']) {
    gone(navigator, name);
  }
  lock(W, 'open', never('window.open'));
  // A default policy of Trusted Types rewrites a text after the checks of
  // (2) read it, once a policy the page adds asks for one: a page has none.
  gone(W, 'trustedTypes');
  if (W.TrustedTypePolicyFactory) lock(W.TrustedTypePolicyFactory.prototype, 'createPolicy', never('trustedTypes.createPolicy'));
  gone(W, 'TrustedTypePolicyFactory');

  // 2. No frame inside the page. A frame of the page's own has a window
  // with every name of (1) in it again, and the policy lets an empty one
  // be. So: a text that names a frame element is refused by everything
  // that reads HTML, a frame element is refused by everything that puts a
  // node somewhere, the frames a parser puts in are taken out before the
  // next code of the page runs, and a page that still has a window inside
  // it loses its document.
  // (`link` is with them: `rel="prerender"` is fetched past the policy,
  // and a `link` is what looks a name up or connects ahead.)
  const inner = 'iframe,frame,object,embed,portal,fencedframe,link';
  const tags = ['<iframe', '<frame', '<object', '<embed', '<portal', '<fencedframe', '<link'];
  const lower = uncurry(String.prototype.toLowerCase);
  const indexOf = uncurry(String.prototype.indexOf);
  const codeAt = uncurry(String.prototype.charCodeAt);
  const matches = uncurry(Element.prototype.matches);
  const query = uncurry(Element.prototype.querySelector);
  const queryIn = uncurry(DocumentFragment.prototype.querySelector);
  const queryAll = uncurry(Document.prototype.querySelectorAll);
  const drop = uncurry(Element.prototype.remove);
  const typeOf = uncurry(find(Node.prototype, 'nodeType').get);
  const rootOf = uncurry(find(Document.prototype, 'documentElement').get);
  const windows = uncurry(find(W, 'length').get);
  // a tag's name ends at a space, `/` or `>`; the end of the text counts
  const ends = (c) => c !== c || c === 9 || c === 10 || c === 12 || c === 13 || c === 32 || c === 47 || c === 62;
  const names = (text) => {
    const s = lower(text);
    // a declared shadow tree may be closed: nothing here sees into one
    if (indexOf(s, 'shadowrootmode', 0) >= 0) return true;
    for (let i = 0; i < tags.length; i++) {
      for (let at = indexOf(s, tags[i], 0); at >= 0; at = indexOf(s, tags[i], at + 1)) {
        if (ends(codeAt(s, at + tags[i].length))) return true;
      }
    }
    return false;
  };
  const holds = (node) => {
    let type;
    try { type = typeOf(node); } catch (_) { return false; }
    return type === 1 ? matches(node, inner) || query(node, inner) !== null : type === 11 && queryIn(node, inner) !== null;
  };
  const noFrame = () => new Refusal('a page of a view holds no frame, object, embed or link element and declares no shadow tree', 'NotSupportedError');
  // Only an HTML parser reads a text here. An XML parser makes an element
  // from a name the text does not spell (`<h:iframe>`, an entity), so no
  // search of the text holds for it.
  const ownerOf = uncurry(find(Node.prototype, 'ownerDocument').get);
  const kindOfDoc = uncurry(find(Document.prototype, 'contentType').get);
  const startOf = uncurry(find(Range.prototype, 'startContainer').get);
  const html = (self) => {
    let node = self;
    try { node = startOf(self); } catch (_) {}
    let doc = null;
    try { doc = ownerOf(node) || node; } catch (_) { return true; }
    try { return kindOfDoc(doc) === 'text/html'; } catch (_) { return true; }
  };
  // held weakly: a page may make and drop shadow trees without end
  const roots = [];
  const Weak = W.WeakRef;
  const deref = uncurry(Weak.prototype.deref);
  const queryAllIn = uncurry(DocumentFragment.prototype.querySelectorAll);
  let ended = false;
  const check = () => {
    if (ended || windows(W) === 0) return;
    ended = true;
    try { drop(rootOf(D)); } catch (_) {}
  };
  const sweep = () => {
    try {
      const found = queryAll(D, inner);
      for (let i = 0; i < found.length; i++) drop(found[i]);
      // the shadow trees: neither the document's search nor the count of
      // windows sees into them
      let kept = 0;
      for (let r = 0; r < roots.length; r++) {
        const root = deref(roots[r]);
        if (root === undefined) continue;
        roots[kept++] = roots[r];
        const inside = queryAllIn(root, inner);
        for (let i = 0; i < inside.length; i++) drop(inside[i]);
      }
      roots.length = kept;
    } catch (_) {}
    check();
  };
  // a text: taken as a text once, so it cannot read differently later
  const textAt = (at) => (native) => function (...args) {
    if (args.length > at && args[at] !== null && args[at] !== undefined) {
      args[at] = '' + args[at];
      if (names(args[at]) || !html(this)) throw noFrame();
    }
    const result = apply(native, this, args);
    check();
    return result;
  };
  const nodes = (native) => function (...args) {
    for (let i = 0; i < args.length; i++) {
      if (holds(args[i])) throw noFrame();
    }
    const result = apply(native, this, args);
    check();
    return result;
  };
  const wrap = (o, name, by) => {
    const d = o && getDescriptor(o, name);
    if (d && typeof d.value === 'function') lock(o, name, by(d.value));
  };
  const wrapSetter = (o, name, by = textAt(0)) => {
    const d = o && getDescriptor(o, name);
    if (!d || !d.set) return;
    try { defineProperty(o, name, {get: d.get, set: by(d.set), enumerable: d.enumerable, configurable: false}); } catch (_) {}
  };
  const protoOf = (name) => W[name] && W[name].prototype;
  for (const type of ['Node', 'Element', 'Document', 'DocumentFragment', 'CharacterData', 'DocumentType', 'Range']) {
    for (const name of [
      'appendChild', 'insertBefore', 'replaceChild', 'append', 'prepend', 'replaceChildren', 'moveBefore', 'before', 'after',
      'replaceWith', 'insertAdjacentElement', 'insertNode',
    ]) {
      wrap(protoOf(type), name, nodes);
    }
  }
  for (const type of ['Element', 'ShadowRoot', 'HTMLElement']) {
    wrapSetter(protoOf(type), 'innerHTML');
    wrapSetter(protoOf(type), 'outerHTML');
    wrap(protoOf(type), 'setHTMLUnsafe', textAt(0));
    wrap(protoOf(type), 'setHTML', textAt(0));
    wrap(protoOf(type), 'insertAdjacentHTML', textAt(1));
  }
  wrap(W.Document, 'parseHTMLUnsafe', textAt(0));
  wrap(W.Document, 'parseHTML', textAt(0));
  wrap(protoOf('DOMParser'), 'parseFromString', (native) => function (...args) {
    args[0] = '' + args[0];
    args[1] = '' + args[1];
    if (args[1] !== 'text/html' || names(args[0])) throw noFrame();
    const result = apply(native, this, args);
    if (queryAll(result, inner).length !== 0) throw noFrame();
    return result;
  });
  // what a text cannot name, a call cannot make either
  const lastIndexOf = uncurry(String.prototype.lastIndexOf);
  const slice = uncurry(String.prototype.slice);
  const made = (at) => (native) => function (...args) {
    if (args.length > at) {
      args[at] = '' + args[at];
      const name = lower(slice(args[at], lastIndexOf(args[at], ':') + 1));
      for (let i = 0; i < tags.length; i++) {
        if (slice(tags[i], 1) === name) throw noFrame();
      }
    }
    return apply(native, this, args);
  };
  wrap(protoOf('Document'), 'createElement', made(0));
  wrap(protoOf('Document'), 'createElementNS', made(1));
  // a document made with its first element is a call that makes one
  wrap(protoOf('DOMImplementation'), 'createDocument', made(1));
  // a range puts what it holds into the node it is given: a frame of a
  // tree nobody put together here would come in inside a node that has none
  const cloned = uncurry(Range.prototype.cloneContents);
  wrap(protoOf('Range'), 'surroundContents', (native) => nodes(function (...args) {
    let inside = true;
    try { inside = holds(cloned(this)); } catch (_) {}
    if (inside) throw noFrame();
    return apply(native, this, args);
  }));
  // the other places a node goes in by
  for (const name of ['caption', 'tHead', 'tFoot']) wrapSetter(protoOf('HTMLTableElement'), name, nodes);
  wrapSetter(protoOf('Document'), 'body', nodes);
  wrap(protoOf('HTMLSelectElement'), 'add', nodes);
  wrap(protoOf('HTMLOptionsCollection'), 'add', nodes);
  wrap(protoOf('Document'), 'adoptNode', nodes);
  wrap(protoOf('Document'), 'importNode', nodes);
  wrap(protoOf('Range'), 'createContextualFragment', textAt(0));
  for (const type of ['Document', 'HTMLDocument']) {
    wrap(protoOf(type), 'execCommand', textAt(2));
    // written text is parsed and run at once, between two steps of this
    // script: nothing here could look at it first
    for (const name of ['write', 'writeln', 'open']) {
      if (protoOf(type) && getDescriptor(protoOf(type), name)) lock(protoOf(type), name, never('document.' + name));
    }
  }
  const watcher = new MutationObserver(sweep);
  const watch = uncurry(MutationObserver.prototype.observe);
  const listen = uncurry(EventTarget.prototype.addEventListener);
  const push = uncurry(Array.prototype.push);
  const swept = ['load', 'error', 'input', 'DOMNodeInserted', 'DOMNodeInsertedIntoDocument', 'DOMSubtreeModified'];
  watch(watcher, D, {childList: true, subtree: true});
  // code of the page that an element runs the moment it is put in
  for (let i = 0; i < swept.length; i++) {
    listen(W, swept[i], sweep, true);
    listen(D, swept[i], sweep, true);
  }

  // 3. No link of the page is followed. A press or a click on a link is
  // always called off here, whatever the link says: a listener of the page
  // runs after this one and may turn the link elsewhere, and a browser
  // looks a name up or connects before the document around the frame
  // refuses (WebKit on a link that opens a window, Chrome on any link). A
  // link to a place in the page (`#id`) is scrolled to from here.
  const pathOf = uncurry(Event.prototype.composedPath);
  const prevent = uncurry(Event.prototype.preventDefault);
  const kindOf = uncurry(find(Event.prototype, 'type').get);
  const attr = uncurry(Element.prototype.getAttribute);
  const parentOf = uncurry(find(Node.prototype, 'parentNode').get);
  const hostOf = W.ShadowRoot ? uncurry(find(ShadowRoot.prototype, 'host').get) : () => null;
  const byId = uncurry(Document.prototype.getElementById);
  const show = uncurry(Element.prototype.scrollIntoView);
  const scrollTo = W.scrollTo;
  const decode = W.decodeURIComponent;
  const isLink = (node) => {
    try { return typeOf(node) === 1 && matches(node, 'a,area'); } catch (_) { return false; }
  };
  const go = (node) => {
    try {
      let href = attr(node, 'href');
      if (typeof href !== 'string') href = attr(node, 'xlink:href');
      if (typeof href !== 'string' || codeAt(href, 0) !== 35) return;
      let id = slice(href, 1);
      try { id = decode(id); } catch (_) {}
      const to = id === '' ? null : byId(D, id);
      if (to) show(to);
      else if (id === '' || lower(id) === 'top') apply(scrollTo, W, [0, 0]);
    } catch (_) {}
  };
  const stay = (e) => {
    const path = pathOf(e);
    for (let i = 0; i < path.length; i++) {
      if (isLink(path[i])) {
        prevent(e);
        return go(path[i]);
      }
    }
  };
  const linkOver = (node) => {
    try {
      for (let n = node, i = 0; n && i < 4096; i++) {
        if (isLink(n)) return n;
        n = typeOf(n) === 11 ? (() => { try { return hostOf(n); } catch (_) { return null; } })() : parentOf(n);
      }
    } catch (_) {}
    return null;
  };
  for (const type of ['click', 'auxclick']) listen(W, type, stay, true);
  wrap(protoOf('Element'), 'attachShadow', (native) => function (...args) {
    const root = apply(native, this, args);
    // a listener of the window does not see into a closed tree, and
    // neither does what watches the document for frames
    for (const type of ['click', 'auxclick']) listen(root, type, stay, true);
    for (let i = 0; i < swept.length; i++) listen(root, swept[i], sweep, true);
    watch(watcher, root, {childList: true, subtree: true});
    push(roots, new Weak(root));
    return root;
  });
  wrap(protoOf('HTMLElement'), 'click', (native) => function (...args) {
    const link = linkOver(this);
    if (link !== null) return go(link);
    return apply(native, this, args);
  });
  wrap(protoOf('EventTarget'), 'dispatchEvent', (native) => function (...args) {
    let kind = '';
    try { kind = kindOf(args[0]); } catch (_) {}
    if (kind === 'click' || kind === 'auxclick') {
      const link = linkOver(this);
      if (link !== null) {
        go(link);
        return false;
      }
    }
    return apply(native, this, args);
  });
  } catch (e) {
    // An engine this script does not know: the page does not run at all.
    try { window.stop(); } catch (_) {}
    try { document.documentElement.remove(); } catch (_) {}
    throw e;
  }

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
