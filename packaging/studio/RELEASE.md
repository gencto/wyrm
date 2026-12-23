WYRM Studio, the app to configure and watch WYRM brokers. Studio talks to a broker's gateway; it needs no other service.

| Archive | For | Start |
|---|---|---|
| `…-macos-universal.zip` | macOS 12 or newer, Apple silicon and Intel | unpack, move `WYRM Studio.app` to Applications |
| `…-windows-x64.zip` | Windows 10 or newer, x64 | unpack the folder, run `wyrm_studio.exe` |
| `…-linux-x64.tar.gz`, `…-linux-arm64.tar.gz` | Linux with GTK 3, GStreamer 1.0 and glibc 2.35 or newer | unpack, run `wyrm_studio` |
| `…-web.tar.gz` | a web server beside a gateway (WebAssembly) | `README.md` and `Caddyfile` in the archive |

The programs are not signed by a known publisher. macOS stops the first start: open System Settings, Privacy & Security, then *Open Anyway*. Windows SmartScreen asks: *More info*, *Run anyway*. Check an archive with `SHA256SUMS`, or with `gh attestation verify <archive> -R gencto/wyrm`.

In a browser Studio has the password log-in only: no company sign-in in the browser, no device key, no search of the network, no sharing of views.
