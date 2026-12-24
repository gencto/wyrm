# `wyrm-bridge/1`: an HTML page in a view

A view project of WYRM Studio may hold HTML pages (ADR 0058). Such a page is one file, `<name>.html`. It runs in a frame of its own and reaches the broker only through the object `wyrm`, which the host (Studio, a preview window, the viewer) puts into it. The page has no session, no token and no address of the broker. Everything it reads and sets is done by the host with the rights of the person who looks at it.

This text is what the MCP tool `spec` returns as `bridge`; `example` is a whole page.

## The file

- One self-contained HTML document in UTF-8, at most 1 MiB; the name matches `[A-Za-z0-9_-]{1,59}\.html`.
- Scripts and styles are inline. Images are `data:` or `blob:`. Fonts are those of the system. Nothing is loaded from an address: no CDN, no popup, no worker, no nested frame. `fetch`, `XMLHttpRequest`, `WebSocket`, `EventSource`, `Worker`, `navigator.sendBeacon` and `window.open` are not there (`undefined`, or they throw).
- A form is never submitted, and its `submit` event does not come: use a button's `click` and the `Enter` key of the field.
- `localStorage`, `sessionStorage`, `indexedDB` and cookies throw or are empty. Keep the state in variables; it is gone when the page is.
- A file that names `RTCPeerConnection`, holds a frame element (`iframe`, `frame`, `object`, `embed`, …) or a `link` element, or declares a shadow tree (`shadowrootmode`) is not drawn. Put styles into `<style>`; a page has no icon. A shadow tree made with `attachShadow` is fine.
- A script cannot make such an element either: `createElement`, `innerHTML`, `insertAdjacentHTML`, `setHTMLUnsafe` and the like throw `NotSupportedError` for a name or a text that holds one (or `shadowrootmode`), and so do `appendChild`, `append` and the like for the element. Only HTML is parsed: `DOMParser` takes `text/html` alone, and `innerHTML` throws in a document that is not HTML. `document.write` and `document.open` always throw.
- Do not navigate. No link is followed: a press or a click on an `a` or an `area` is always called off, also `click()` and a made event. A link whose `href` starts with `#` scrolls to the element with that id (`#` and `#top`: to the top); `location.hash` does not change and no `hashchange` comes. An address given to `location` is refused, and the host stops a page that left its document.

The host adds this policy and `wyrm.js` before the page's own code; do not add them:

```
default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data: blob:;
connect-src 'none'; frame-src 'none'; child-src 'none'; fenced-frame-src 'none'; object-src 'none';
worker-src 'none'; media-src 'none'; font-src 'none'; manifest-src 'none'; form-action 'none';
base-uri 'none'; webrtc 'block'
```

So `<audio>` and `<video>` play nothing from an address, and a `data:` font is refused.

The policy and the host's script are guards, not a promise. In Chrome a hostile page can still make the browser look up a name it chooses (ADR 0058, amendment 5). A project's person can therefore switch its HTML pages off for a browser (*HTML pages in a browser too*); they are on unless that was done.

## What the page asks for

A page carries its request in the file. *Import page* copies it into the project, where the person sees it:

```html
<script type="application/json" id="wyrm-artifact">
{
  "title": "Pumps",
  "reads": ["wy/plant/downstream/modbus/pumps/**"],
  "writes": ["wy/plant/downstream/modbus/pumps/*/setpoint"],
  "queries": ["dql:energy_by_line"]
}
</script>
```

- `reads`: the keys the page may follow, list and read the history of.
- `writes`: the keys it may ask to set. For an action name its node, or `<node>/~act/<action>` for that action alone.
- `queries`: stored DQL queries, `dql:<name>`.
- Patterns use the Zenoh wildcards: `*` is one segment, `**` any number of them (at most two `**` in a pattern). A wildcard never stands for a segment that begins with `~` or `@`.
- At most 256 patterns in each list. Ask for the least: a person reads this list, and the viewer's rights hold besides.

What counts is the declaration in the project, not the block in the file:

```json
{"id": "pumps", "kind": "html", "file": "pumps.html", "title": "Pumps",
 "reads": ["wy/plant/downstream/modbus/pumps/**"]}
```

The same as a part of an A2UI page, beside other parts:

```json
{"id": "plan", "component": "Artifact", "file": "pumps.html", "height": 360,
 "reads": ["wy/plant/downstream/modbus/pumps/**"]}
```

**Writes are off** until a person switches on *Allow setting values* for the page. Studio then notes the SHA-256 of the file (`allowWrites`): a changed file has to be allowed again. Never write `allowWrites` yourself. A site can forbid the writes of every page (`gateway.artifacts.writes: false`).

## `wyrm`

Keys are full and plain: `wy/<site>/downstream/<link>/…`, without `~val`, a wildcard, `?` or `#`. Times are milliseconds since the Unix epoch, as `new Date(t)` takes them.

| Call | What it does |
|---|---|
| `wyrm.version` | `1` |
| `wyrm.layout` | `{width, height, density, theme}` or `null` before the first one. `density` is `desktop`, `panel`, `phone` or `kiosk`; `theme` is `light` or `dark` |
| `wyrm.onLayout(f)` | calls `f(layout)` now and at every change; returns a function that ends it |
| `wyrm.subscribe(keys, f)` | follows the values: `f(key, {v, q, t, unit?, decimals?, error?})`, first with the last value; returns a function that ends it |
| `wyrm.list(key, f)` | follows the children of a node: `f(children, error)`, whole each time; a child is `{name, key, node, display?, type?, unit?, writable?}`; returns a function that ends it |
| `await wyrm.history(key, {range, rollup, interval, limit})` | recorded rows `[{t, v, q?}]`, oldest first. `range` such as `24h` (default); `rollup` (`avg`, `min`, `max`, `sum`, `count`, `first`, `last`, `delta`, `and`, `or`) and `interval` (`5m`) go together |
| `await wyrm.query("dql:<name>", {from, limit})` | the table of a stored query as `get_table` answers it |
| `await wyrm.set(key, value)` | the host asks the person, then sets the value |
| `await wyrm.invoke(key, action, args)` | the host asks the person, then runs the action and returns its result |

`q` is `good`, `uncertain`, `bad` or `none` (no value yet). Show it: a number that is not `good` is not the state of the plant. `document.documentElement` carries `data-theme` and `data-density` for the styles.

A call that fails throws an error whose `code` is one of:

| `code` | Meaning |
|---|---|
| `bad_request` | the arguments do not read |
| `bad_key` | not a plain full key |
| `not_allowed` | outside `reads`, `writes` or `queries` |
| `writes_off` | writes are off for this page, or the site forbids them. Nobody was asked |
| `busy` | a write already waits for the person, too many reads run, or the page asked for more keys than the limit below |
| `declined` | the person said no |
| `too_large`, `too_many` | past a limit below |
| `denied` | the person has no right to it |
| `not_found` | no such node, or it has no such thing |
| `failed` | the broker did not answer, or refused for another reason |

## Limits

| | |
|---|---|
| Messages of the page | 200 at once, then 100 per second; past that the page is stopped |
| One message | 64 Ki characters |
| Keys followed at once | 500 |
| Keys asked to follow and nodes asked to list | 1000 at once, then 50 per second, however few messages carry them; past that the request is refused with `busy` |
| Nodes listed at once, children of each | 20, 1000 |
| History reads and queries at once | 8 (`wyrm.js` queues the rest) |
| Rows of an answer | 5000 |
| Writes | one at a time; a value or arguments of at most 1024 characters as JSON; after three refusals by the person in a row the page is not asked for again |
| Pages that run at once in a window | 6 |

Values are gathered before they are sent: a fast point gives its latest value, not every one. A page that is scrolled out of sight gets none.

## How to write a good one

1. Find the keys first (`tree_list`, `node_meta`, `value_get`, a stored query). Do not guess a key.
2. Subscribe once with all keys, not in a loop. Do not poll.
3. Take `unit` and `decimals` from the value, not from your memory.
4. Fit the frame: lay out by `wyrm.onLayout`, use the whole width, let the page scroll by itself.
5. Put text into the document with `textContent`, never with `innerHTML`: names come from devices.
6. Ask for a write only when the person pressed something, one at a time, and show the `code` when it fails.

## On the wire

The page and the host exchange JSON texts; `wyrm.js` does this for the page. A request is `{id, op, …}` with `op` one of `hello`, `subscribe {keys}`, `unsubscribe {keys}`, `list {key}`, `unlist {key}`, `history {key, range, rollup?, interval?, limit?}`, `query {query, from?, limit?}`, `set {key, value}`, `invoke {key, action, args?}`. The answer is `{id, ok}` or `{id, error}`. Without being asked the host sends `{ev: "values", values: {<key>: {v, q, t, …}}}`, `{ev: "list", key, children, error?}` and `{ev: "layout", width, height, density, theme}`.
