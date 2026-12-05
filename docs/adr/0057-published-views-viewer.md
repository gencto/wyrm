# ADR 0057 — Published views: a project copied to the broker, opened at `/viewer/<id>`

**Status:** accepted, not built · 2026-12-05. Publishing and the URL: owner 2026-12-05 ("На веб він публікує посилання на превью сторінки де тільки чистий вью проекту … /viewer/{Hash} де hash id проекту чи можна імя проекту використовувати це не важливо"). Where the copy lives and who may publish: decided under ADR 0029. Touches ADR 0017 (broker storage), ADR 0009 (gateway trust), ADR 0036 (standby replication), ADR 0048 (backups), spec 01 (key space), PR #71 (`studio/genui-lab`), `studio/docs/design/specs/genui-views.md`, `docs/studio.md` §7.9.

## Context

The views lab of Studio (PR #71) draws operator screens from A2UI documents through genui: a project is a manifest of pages, a menu and a frame, each page one genui surface fed live by the view bridge. On 2026-12-02 the owner decided that view projects are kept in Studio itself, on the computer, and that broker storage `storage/views/<id>` is only for aggregated data that must live on the broker. A project opens in a preview window of its own (a separate Flutter engine).

That left PR #71 open on one question: how does Studio publish such a screen to someone who has no Studio? The owner answered on 2026-12-05: Studio publishes a link to a preview page that shows nothing but the project's view, `/viewer/<id>`; the id may be the project's id or name.

Today:

- The gateway serves `/api/*`, `/mcp` and OAuth only; it serves no static files.
- Studio builds for the web (`flutter build web --wasm`, 50–66 s, `main.dart.wasm` 5.05 MB, 1.83 MB gzip), but stops at run time: `GatewayLogin.probe` makes an `HttpClient()` (a `dart:io` call); the browser transport `dart/wyrm_client/lib/src/gateway_web.dart` exists on the branch and has never run against a gateway (`genui-views.md` §8, Q6).
- A board's gateway has a certificate from the site CA (`gateway.tls: "site_ca"`, ADR 0051): a browser that does not trust that CA warns before it shows anything.

## Decision

1. **Editing stays local; publishing is an explicit copy.** A project is still created and edited in Studio on the computer (the decision of 2026-12-02 stands for editing). *Publish* copies the project as it is then (manifest, page documents, HTML pages of ADR 0058) to the broker; *Unpublish* removes the copy. The published copy has a revision; Studio shows "published", "changed since it was published" or "not published". This changes one part of 2026-12-02: the broker now holds a project's documents, not only aggregated data, and only as a published copy.

2. **The copy lives in a section of its own, `wy/<site>/views`.** Rejected: broker storage (ADR 0017). Storage needs no change of the key space, and replication, backups and the upstream read come with it, but anyone with `write` on `storage` can change any value there, values are at most 32 KiB, and an HTML page of ADR 0058 is code that runs in every viewer's browser. A published view must change only through a path that needs `config`. So:
   - `views/<id>/~def` — the published project (manifest + documents + HTML pages, one canonical CBOR record, ≤ 4 MiB; read at `read`), `views/<id>/~meta` (title, revision, published at, by whom, sizes), `views/~meta?view=list` lists them;
   - `views/~act/publish {id, def}` and `views/<id>/~act/unpublish` at `config`; a `def` over a WebSocket frame goes by `POST /api/invoke` (ADR 0011);
   - held by `wyrmd` in a store of its own (`wyrm-state`, as the flow store), replicated to a standby (ADR 0036 stage A store list), a section `views` in backups (ADR 0048), audited like every `config` action;
   - `id`: lower case `[a-z0-9-]`, 1–64, unique per site; Studio proposes the project's id.

   This is a change of spec 01 (normative): a key-space section, its fixtures in `spec/fixtures/gen.py`, every SDK's fixture test, a line in `spec/CHANGELOG.md`.

3. **The URL is a name, not a secret.** `https://<gateway>/viewer/<id>` opens the project's home page; `/viewer/<id>/<page>?<param>=<key>` opens a page with its parameters (the deep link that `genui-views.md` §3.3 names). Access is the gateway's login (password or device key, ADR 0050); a viewer who may not read `views/<id>/~def` gets the gateway's refusal. Every value on the page is read with the viewer's own rights: what they may not read shows as "no access", and a write is refused unless they may write it.

4. **The viewer is a Flutter web build of its own, served by the gateway.** An entrypoint `studio/app/lib/viewer_main.dart` with only the login, the project frame and the surfaces (the same `ui` catalog and `ViewBridge` as the preview window), built with one renderer (`--wasm`, skwasm only; the CanvasKit and JS fallbacks are not shipped). The gateway serves it at `/viewer/` from `gateway.viewer.web_root` (off by default; same origin, so the WebSocket needs no CORS). It is a release artifact beside `wyrmd`, not inside the binary.

## Steps

1. `crates/wyrm-gateway`: serve a static directory at `/viewer/` (`gateway.viewer {enabled, web_root}`), SPA fallback to `index.html`, `Cache-Control` for the hashed assets, CSP `default-src 'self'`; tests. A pull request of its own.
2. Studio web: run `gateway_web.dart` against the demo gateway (live values, `wyrm.set`), remove the `HttpClient` from `GatewayLogin.probe` on the web, Chrome/Firefox/Safari.
3. Spec 01 + `wyrmd`: section `views`, store, publish/unpublish, replication, backups; e2e test.
4. `viewer_main.dart` + the build in the release workflow; size recorded.
5. Studio: *Publish*, *Unpublish*, the state of the published copy, *Copy link*.

## Consequences

- Someone without Studio opens a published screen in a browser with the gateway's login, and sees only what their rights allow.
- The broker holds published projects; a project being edited is still only on the computer.
- A board image grows by the viewer build if it ships it: measured against `rootfs_partsize_mb` 256 before step 4 is released for boards.

## Open

- **A kiosk without a login** (a wall screen): a read-only device key enrolled once, or a viewer token bound to one project; not decided.
- **The certificate warning** on a shared link to a board with `site_ca`: install the site CA on the viewer's machine (`wyrmd ca fingerprint` lets the person check it), or give the gateway a certificate the browser trusts; a person who opens a link sees the warning first.
- **Upstream sites**: whether an upstream broker reads `views` of a lower site (spec 01 lists what upstream reads); not in step 3.
