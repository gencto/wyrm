# Studio releases

A tag `studio-v<version>` builds and publishes Studio (`.github/workflows/studio-release.yml`): macOS (universal), Windows x64, Linux x64 and ARM64, and Studio as a web page. The version is `version:` in `studio/app/pubspec.yaml`; `studioRelease` in `business/lib/wyrm/discovery.dart` moves with it (a test checks that). The version is Studio's own, not the broker's.

1. Raise the version in both places and push to `main`.
2. Run the workflow by hand (Actions ▸ studio-release ▸ Run workflow). It builds every archive, starts each one, and publishes nothing.
3. `git tag -a studio-v1.0.0 -m "Studio 1.0.0" && git push origin studio-v1.0.0`

| File | What it does |
|---|---|
| `build_desktop.sh` | builds for one desktop platform, packs the viewer in (ADR 0057), starts the program, makes the archive |
| `smoke_desktop.sh` | starts a program and checks that it still runs after 15 s |
| `smoke_web.mjs` | opens the web build in a headless Chrome and waits for the log-in page; a line in the page's console fails it |
| `Caddyfile` | a sample server for the web build |
| `RELEASE.md` | the notes of every release |

## Signing

- **macOS**: an ad-hoc signature. Gatekeeper stops the first start until the person allows the app. A Developer ID certificate and a notarization account are needed to end that.
- **Windows**: no signature. SmartScreen asks at the first start. A code signing certificate is needed to end that.
- **Android**: not built by the workflow. A release build is signed with the keystore that `studio/app/android/key.properties` names (`storeFile`, `storePassword`, `keyAlias`, `keyPassword`; the path is relative to `studio/app/android`); without that file it is signed with the debug key and is not for release. The keystore never changes (an update signed by another key does not install) and is never committed: the root `.gitignore` refuses keystores, certificates, profiles and `key.properties`.
- **iOS**: not built by the workflow. The project names the development team; a release needs a distribution certificate and a profile.

## Studio in a browser

The page and the gateway must have one address: the gateway sends no CORS headers, so a browser reaches only the gateway behind the page's own origin. A web server gives the files and passes `/api/*` (HTTP and the WebSocket) on to the gateway. `Caddyfile` does that with [Caddy](https://caddyserver.com) 2.8 or newer:

1. Unpack `wyrm-studio-<version>-web.tar.gz`.
2. Copy `data_dir/pki/ca.pem` of the broker beside the `Caddyfile` as `wyrm-ca.pem` (the gateway with `tls: "site_ca"`).
3. Start `WYRM_STUDIO_SITE=studio.plant.example WYRM_GATEWAY=wyrm-plant.local:8445 caddy run`.
4. Open `https://studio.plant.example` and log in with a user of the gateway.

CAUTION: serve it over HTTPS on every address but loopback. The password goes through this server.

- The log-in field holds the page's own address. No other gateway can be reached from this page.
- The gateway sees every request from the server's address, so its log-in limit counts all browsers as one.
- Not in a browser: company sign-in in the browser (the gateway returns only to an installed Studio or to a viewer server), the device key, *Find on this network*, *Share views*, the tray. Directory (LDAP) accounts work.
- A download is kept in the page's memory until it is whole. For large backups use Studio on the desktop.
- A reload of the page asks for the password again.
