# ADR 0057 — Published views: Studio serves the viewer at `/viewer/<id>`

**Status:** accepted; steps 1 to 4 built 2026-12-13 … 2026-12-14 in part (the viewer with a password log-in, the server on loopback or over HTTPS with Studio's own certificate, *Share views* / *Open to the network* / *Copy link* on a project; *Open in browser* by a one-time handoff, see the amendment below; since 2026-12-23 the viewer server known to the gateway, a session for one project, company sign-in on the page and the tray mark, ADR 0078; the build in the release workflow `studio-release.yml`; open: an address setting (the port is one since 2026-12-22)), see `studio/docs/design/specs/views-builder.md` phase 10 · 2026-12-05. Owner 2026-12-05: Studio publishes a link to a preview page that shows only the project's view, `/viewer/<id>` (the project's id or name, "не важливо"); then, the same day: "вювер нам не потрібно зберігати на брокері, брокер це данні, сама студія повинна працювати як веб сервер, у нас є білд під васм його і використовуємо". The rest decided under ADR 0029. Touches ADR 0009 (gateway trust), ADR 0050 (device keys), PR #71 (`studio/genui-lab`), `studio/docs/design/specs/genui-views.md`, `docs/studio.md` §7.9.

## Context

The views lab of Studio (PR #71) draws operator screens from A2UI documents through genui: a project is a manifest of pages, a menu and a frame, each page one genui surface fed live by the view bridge. View projects are kept in Studio itself, on the computer (owner, 2026-12-02); a project opens in a preview window of its own; Studio stays running in the system tray when its window is closed.

The broker holds data; it does not hold screens. A person without Studio should still open a project's screen in a browser.

Today Studio builds for the web (`flutter build web --wasm`, 50–66 s, `main.dart.wasm` 5.05 MB, 1.83 MB gzip) and stops at run time at `GatewayLogin.probe` (`HttpClient()`, a `dart:io` call); the browser transport `dart/wyrm_client/lib/src/gateway_web.dart` exists on the branch and has not run against a gateway yet (`genui-views.md` §8, Q6). The gateway sends no CORS headers.

## Decision

1. **Studio is the web server; the broker is not touched.** Desktop Studio runs an HTTP server of its own (`dart:io` `HttpServer` in the main engine), off by default, switched on in Studio's settings (*Share views*). Nothing about views goes to the broker: no key-space section, no store, no change of spec 01. A link works while Studio runs (the tray keeps it running with its window closed).

2. **What it serves.**
   - `/viewer/<id>` and `/viewer/<id>/<page>?<param>=<key>` (the deep link `genui-views.md` §3.3 names): the viewer, a web build of its own entrypoint `studio/app/lib/viewer_main.dart` (login, the project frame, the surfaces: the same `ui` catalog and `ViewBridge` as the preview window), built with `--wasm` and one renderer, packed inside the Studio app at build time.
   - `/viewer/api/projects/<id>`: the project as Studio keeps it now (manifest, page documents, the HTML pages of ADR 0058), for a project marked *Shared* only; any other id is `404`. The project's id is the name in the URL; it is a name, not a secret.
   - `/api/*` and `/api/ws`: passed to the gateway Studio is logged in to, as they come (a reverse proxy). The browser talks to one origin, so the gateway needs no CORS and no change.

3. **Every viewer logs in as themselves.** The viewer shows the gateway's login (password or device key, ADR 0050) through the proxy. Studio never lends its own session: the proxy passes requests, it adds no credential. Every value is read with the viewer's own rights; a value they may not read shows "no access", a write they may not make is refused by the gateway.

4. **Transport security.** On loopback the server may run plain HTTP. On any other address it serves HTTPS only (security principle 6: passwords cross it): Studio makes its own key pair and a self-signed certificate for the computer's names and addresses on the first start of sharing, shows its SHA-256 fingerprint so a viewer can check the browser's warning, and takes a certificate the person gives instead (`cert`, `key`). Studio's connection to the gateway stays as it is (the gateway's CA pinned, ADR 0051).

5. **Sharing is per project and visible.** *Share* on a project makes it reachable and shows the link (*Copy link*); *Stop sharing* removes it; the tray's menu marks a shared project. A shared project is served as it is in Studio at the moment of the request: an edit is seen on the viewer's next load (or live, as the preview windows follow the lab).

## Steps

1. Studio web: run `gateway_web.dart` against the demo gateway (live values, `wyrm.set`), remove the `HttpClient` from `GatewayLogin.probe` on the web, Chrome/Firefox/Safari.
2. `viewer_main.dart`: login, frame, surfaces; reads its project from `/viewer/api/projects/<id>`; `flutter build web --wasm` for it packed into the macOS app (size recorded).
3. The server in Studio: static files, the project endpoint, the proxy of `/api/*` and `/api/ws` (WebSocket passed through), HTTPS off loopback with the self-signed certificate; tests with a fake gateway.
4. Studio UI: *Share views* in settings (address, port, certificate fingerprint), *Share* / *Stop sharing* / *Copy link* on a project, the mark in the tray.

## Consequences

- Someone without Studio opens a shared screen in a browser with their own gateway login and sees only what their rights allow.
- The broker holds no screens; nothing of views is replicated, backed up or read by an upstream site. A shared screen is as available as the Studio that serves it.
- The Studio app grows by the viewer build (one renderer).

## Open

- **A kiosk without a login** (a wall screen): a read-only device key enrolled once in that browser, or a viewer token bound to one project; not decided.
- **Studio on a computer that sleeps**: a wall screen needs a Studio that stays up; whether a headless "Studio server" mode is wanted later.

## Amendment 2026-12-14: Open in browser hands Studio's session over (owner decision)

On the computer that runs Studio the person in the browser is the person in Studio, so a second log-in buys nothing, and a browser sign-in (OIDC) of the viewer would need the gateway to allow a new return address. Instead Studio hands its own gateway session to one tab:

1. *Open in browser* on a published project makes a one-time code (256 random bits, 60 s, one use, at most 8 waiting) and opens `http(s)://127.0.0.1:<port>/viewer/<id>#handoff=<code>` in the system browser. The code is in the fragment: a browser sends a fragment to no server and no access log keeps it. Studio does not give the system the link itself: a browser is started with its address as a process argument, which other users of the computer can read. It gives the path of a file only its owner reads (`open.html` in a new private directory of the temporary directory, removed after 60 s), and that file sends the browser on to the link.
2. The viewer spends the code by `POST /viewer/api/handoff {code}` and takes the fragment out of the address bar and the history entry. The server answers only a caller on loopback whose `Origin`, when it names one, is exactly the server's own on `127.0.0.1`; every refusal is the same `404` and spends nothing.
3. The tab keeps the session like one it logged in itself (`sessionStorage`). Closing the tab or the viewer ends nothing at the gateway: the session is Studio's.

What this does not change: the server still adds nothing to a request by itself. A page of another site, or another program, that reaches the port has no session unless it holds an unspent code, which only the browser Studio opened has. Other computers never get Studio's session: they log in as themselves, and the gateway decides per person as before.

Accepted risk: Studio's session is then held by a browser on the same computer, where a browser extension with access to the page can read it. Same person, same machine.
