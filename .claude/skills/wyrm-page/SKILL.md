---
name: wyrm-page
description: Write an HTML page (an "artifact", ADR 0058) for a WYRM Studio view project — one self-contained .html file that shows live values, history and DQL results and may ask to set values through the injected `wyrm` object (wyrm-bridge/1). Use when asked for an HTML page, custom visual, floor plan, SVG schematic or dashboard page for WYRM Studio that the catalog's own parts cannot draw.
---

# An HTML page for a view

First ask whether the catalog can draw it (`contracts/studio/rules.md`: values, trends, tables, gauges, buttons). A page of catalog parts is safer, follows the theme and opens in every browser. Write HTML for what the catalog has no part for.

## Read first
1. `contracts/studio/bridge.md` — the API, the limits, the errors. The MCP tool `spec` returns the same as section `bridge`. Do not call anything it does not name.
2. `contracts/studio/example.html` (`spec` section `example`) — a whole page. Start from it.

## Steps
1. Find the real keys; never guess one. With `wyrm-mcp`: `tree_list` from `wy/<site>/downstream`, `node_meta` for type, unit, `writable` and actions, `value_get` for a value now. For a choice over many nodes, use a stored DQL query and `wyrm.query`.
2. Write the block `wyrm-artifact` with the least `reads`, `writes` and `queries` that work. A person reads this list and a page can give away what it reads: no `wy/<site>/**`, no `sys`.
3. Write the page:
   - one file, at most 1 MiB, scripts and styles inline, images as `data:` or inline SVG, system fonts;
   - no address of any kind, no `<form>` submit (use a button's `click`), no storage, no `location`, no frames;
   - names and texts from devices go in with `textContent`, never `innerHTML`;
   - show quality: a value with `q` other than `good` must not look like a good one, and an error must be said;
   - follow `data-theme` on the root element for light and dark; let the layout follow the width.
4. For a write: `await wyrm.set(key, value)` from a person's click only. The host asks the person each time. Handle `writes_off`, `declined` and `busy`. Never write `allowWrites`: a person gives it in Studio, for that very file.
5. Save it as `<name>.html` and tell the person: *Views › the project › Edit › + HTML file…*, look at what the page asks for, then *Allow setting values* if it needs to write. After each change the file is imported and allowed again.

## Check before you hand it over
- Every key the code uses matches a pattern of the block.
- The page says something sensible with no data, with a bad value and when the link is away.
- No text of the page says that a write happened before `wyrm.set` answered.
- Say to the person that it runs in Studio on a computer, once Studio there has a web view, and in a browser (the viewer) unless the project's person switched *HTML pages in a browser too* off.
