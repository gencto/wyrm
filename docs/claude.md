# Claude connector — WYRM in Claude Desktop (ADR 0041)

Claude works on your broker network as one gateway user. It reads the tree, values and history. After a dry run that you approve, it writes values, runs actions, deploys dataflows and runs checked plans. The user's role decides what is allowed. You need no API key: Claude Desktop runs the connector on your computer, and it logs in to the gateway like Studio does.

## 1. A gateway user for Claude
Create a user of its own, so the audit shows which changes Claude made. On the broker host, run this (the password is read from stdin):

```bash
wyrmd -c wyrmd.json5 user add claude --roles operator
```

| Role | What Claude can do |
|---|---|
| `viewer` | read devices and storage |
| `operator` | read, write points, run write-level actions, read flows |
| `engineer` | also config-level work: add/edit devices, deploy flows (needs **Allow config-level changes** too) |

## 2. Install the extension
1. Open the newest release named **Claude connector** (tag `mcp-v…`) on the [releases page](https://github.com/gencto/wyrm/releases) and download the file for your computer:

   | Computer | File |
   |---|---|
   | macOS (Apple silicon and Intel) | `wyrm-mcp-<version>-macos-universal.mcpb` |
   | Windows x64 | `wyrm-mcp-<version>-windows-x64.mcpb` |
   | Linux x64, ARM64 | `wyrm-mcp-<version>-linux-x64.mcpb`, `wyrm-mcp-<version>-linux-arm64.mcpb` |

   `SHA256SUMS` beside them holds their checksums. The programs are not signed by Apple or Microsoft yet, so the system can ask before the first start. To build the file yourself, run `packaging/claude-desktop/build.sh` (`--universal` for both kinds of Mac; Git Bash on Windows). It goes to `dist/claude-desktop/`.
2. Double-click the file, or in Claude Desktop open **Settings → Extensions → Install Extension…**.
3. Fill in the form:

| Setting | Value |
|---|---|
| Gateway URL | `https://<broker>:<port>`. For a gateway on this computer (the demo), `http://127.0.0.1:8445`. Plain HTTP to another host is refused, because the password would go in clear. |
| Cloudflare Access client ID / secret | only for a gateway behind Cloudflare Access: a service token ([cloudflare.md](cloudflare.md), section 3) |
| Gateway user / Password | the user from step 1. Claude Desktop keeps the password in the system keychain. |
| Gateway CA certificate | the PEM that signs the gateway's certificate: the broker CA, or the certificate itself when it is self-signed. Leave it empty for a certificate from a public CA. |
| Read-only | refuses every change |
| Allow config-level changes | off by default. When it is off, Claude can show config-level changes (config points and actions, anything under `sys`, flow deploys) but not send them. |

4. Start a chat and ask "who are you on WYRM?". Claude calls `whoami` and answers with the user, the site and the grants.

## 3. What to expect
- Before a change, Claude reads the node's `~meta`, runs a dry run and shows what it would send. A link built with spec 0.2.33 or later also checks the call itself without running it (`checked_by_link`: `ok` or the refusal the action would give, ADR 0047); an older link is checked against its `~meta` only. Claude Desktop asks you before each tool call. Allow only what you have read.
- Several dependent steps (add a device, wait for it, set a value, expect a reading) go in one plan. Claude checks it with `plan_check`, which changes nothing, and runs it with `plan_run` after you agree. A dataflow has the same pair: `flow_check` and `flow_deploy`.
- Claude does not approve a plan of the agent link (`tasks/<id>` ▸ `approve`): the connector refuses it and so does the gateway for the remote connector. Approve it in Studio (ADR 0049).
- Keys: `downstream/modbus/plc1/temp` means a key on the gateway's own site. `wy/<site>/…` reaches a site below it.
- When the session expires (8 h by default), the connector logs in again by itself.

## 4. When it does not work

| Message | Cause |
|---|---|
| `wrong user or password, or the user is disabled` | Fix the settings under Settings → Extensions → WYRM. |
| `TLS: invalid peer certificate: UnknownIssuer` | Set **Gateway CA certificate** to the PEM of the broker CA or of the self-signed certificate. |
| `plain HTTP only on loopback` | Use `https://` for a gateway on another host. The gateway serves TLS when `tls_cert`/`tls_key` or `tls: "site_ca"` are set in `wyrmd.json5`; for `site_ca`, set **Gateway CA certificate** to the broker's `data_dir/pki/ca.pem`. |
| `Connection refused` | The gateway is not running, or the port is wrong (`gateway.listen` in `wyrmd.json5`). |
| `refused_by_connector: … allow_config` | A config-level change. Turn on **Allow config-level changes** if the user's role should be used for it, or do it in Studio. After the switch, quit Claude Desktop (⌘Q) and open it again: a chat keeps talking to the connector process it started with, and that process read the old setting. `whoami` shows `connector.allow_config` as it is in force. |
| `permission_denied` | The user's role does not allow it. |
| `… takes no file: invoke it over the WebSocket, with arguments under 60 KiB` | A text or map argument is too large. Send less at a time (one branch of an import). Only a parameter with `editor: file` takes more (up to 64 MiB). |

Logs: in Claude Desktop, open **Settings → Developer**, or open the extension's log file (`mcp-server-WYRM.log`).

## Claude Code and other MCP clients
The same program runs in every MCP client that starts a local server. An `.mcpb` file is a zip archive, and the program is in its `server/` directory:

```bash
mkdir -p ~/.local/share/wyrm-mcp
unzip wyrm-mcp-<version>-macos-universal.mcpb -d ~/.local/share/wyrm-mcp
```

`cargo build --release -p wyrm-mcp` in a checkout makes it too (`target/release/wyrm-mcp`). Then add it to Claude Code. The password comes from the environment variable `WYR_GATEWAY_PASSWORD`, so that it is in no configuration file. Set it in the shell that starts Claude Code:

```bash
claude mcp add wyrm -- ~/.local/share/wyrm-mcp/server/wyrm-mcp \
  --gateway https://broker.example:8445 --user claude --gateway-ca /abs/broker-ca.pem
```

`--gateway-ca` is not needed for a certificate from a public CA. A gateway behind Cloudflare Access also needs a service token, in `WYR_ACCESS_ID` and `WYR_ACCESS_SECRET` ([cloudflare.md](cloudflare.md), section 3). `--read-only` refuses every change, and `--allow-config` lets config-level changes through. Another client takes the same command in its own configuration:

```json
{
  "mcpServers": {
    "wyrm": {
      "command": "/abs/wyrm-mcp/server/wyrm-mcp",
      "args": ["--gateway", "https://broker.example:8445", "--user", "claude", "--gateway-ca", "/abs/broker-ca.pem"],
      "env": { "WYR_GATEWAY_PASSWORD": "…" }
    }
  }
}
```

Each release is also entered in the [MCP Registry](https://registry.modelcontextprotocol.io) as `io.github.gencto/wyrm`, for clients that install from it. Claude itself does not list servers of that registry.

Without `--gateway` and `--studio`, `wyrm-mcp` is the Zenoh-side server with approval tokens ([mcp.md](mcp.md)).

## Claude and WYRM Studio on this computer
WYRM Studio has a server of its own for Claude (ADR 0079): Claude reads its view projects, proposes pages and dataflows as drafts that you accept, opens a screen and changes the look. It writes no value, runs no action and deploys nothing; that stays with the gateway user above. It is off by default and listens on this computer only.

1. In Studio, open **System → Studio for Claude** and turn it on. The dialog shows the address, usually `http://127.0.0.1:8481/mcp`.
2. Give the client a name and choose **Add client**. The token is shown once.
3. Connect the client:
   - **Claude Desktop**: in Settings → Extensions → WYRM, fill in **WYRM Studio** (the address) and **Token of WYRM Studio**. Studio's tools (`studio_*`) appear beside the broker's.
   - **Claude Code**, through `wyrm-mcp`. Set `WYRM_STUDIO_TOKEN` in the shell that starts Claude Code (`read -rs WYRM_STUDIO_TOKEN && export WYRM_STUDIO_TOKEN`, then paste the token and press Enter: it is not shown and not in the history), or keep the token in a file with the mode 0600 and add `--studio-token-file <file>`:
     ```bash
     claude mcp add wyrm-studio -- ~/.local/share/wyrm-mcp/server/wyrm-mcp --studio http://127.0.0.1:8481
     ```
   - **Claude Code**, directly: the command that the dialog shows. It names the variable `WYRM_STUDIO_TOKEN`, not the token; set the variable the same way in each terminal that starts Claude Code.

`wyrm-mcp` asks Studio to prove itself and never sends the token. A client that connects directly sends the token to whatever listens on the port. CAUTION: on a computer with other users, connect through `wyrm-mcp`, or keep Studio open while the client runs.

### From a question to an accepted page
1. Ask for the page: "Make a page with the temperatures of the boilers and their trend." Say in which project, or that it is a new one.
2. Claude reads the rules of a page, your project and the keys in the tree. It checks its draft with Studio until no fault is left.
3. Claude puts the draft into the inbox of Studio. Nothing else changes: no page, no project, no dataflow.
4. In Studio, open **Views → Drafts**. The page shows the picture of the draft, what it would read or set that is new, and what changes.
5. Choose **Accept** or **Decline**. With Decline you can say what should be different; Claude reads your words with `studio_draft_status`.
6. After Accept, the page is in the project of this Studio. It is not published. **Undo** takes it back while nobody changed the project since.

- An accepted dataflow opens in the flow editor. You deploy it there.
- An accepted HTML page sets no values until you allow it.
- A draft waits for 7 days, and at most 20 wait at a time. A client sees only its own drafts.
- If the page changed after Claude read it, **Accept** waits. Ask Claude to read the page again, or choose **Replace anyway**.
- In this repository, the skill `wyrm-views` holds these steps for Claude Code.

### What to know
- `--read-only` (**Read-only** in the extension) holds for Studio too: Claude cannot propose a draft, open a screen or change a setting. It can still check a draft.
- Pictures of pages show live values. They are off until you turn on **May see pages** for the client. A picture of a draft shows only the values that your pages of that project show already; the other parts say "Value not shown".
- While the inbox is on screen, Claude cannot show another draft or screen and cannot change a setting: the tool answers `busy`.
- While Studio is locked or logged out, only `studio_status` answers.
- **Remove** in the dialog ends a client at once.

| Message | Cause |
|---|---|
| `403` with no text, in a client that connects directly | The address has `localhost` in the place of `127.0.0.1`, `WYRM_STUDIO_TOKEN` is not set in the terminal of the client, or the client was removed. |
| `WYRM Studio does not answer at …` | Studio is closed, its server is off, or it took another port (the dialog shows it). |
| `… did not prove to be the WYRM Studio that gave this connector its token` | The client was removed, the token is another one, or another program has the port. Add a client again and put the new token into the settings. |

## Claude on the web and mobile: the remote connector
The gateway serves an MCP endpoint at `https://<broker>/mcp` itself, with its own OAuth 2.1 sign-in (ADR 0041 stage B). You add it once on claude.ai, and it works on the web, in Desktop and on mobile. It is off by default. It needs a public HTTPS name that Claude's servers can reach.

1. In `wyrmd.json5`:
   ```json5
   gateway: {
     listen: "0.0.0.0:8445",
     tls_cert: "/etc/wyrm/gateway.pem",   // a certificate for broker.example from a public CA
     tls_key: "/etc/wyrm/gateway.key",
     mcp: {
       public_url: "https://broker.example:8445",
       // optional: redirect_uris (default: Claude's callbacks and "loopback"),
       // access_ttl_s (60…3600, default 3600), refresh_days (1…365, default 30)
     },
   },
   ```
   Restart `wyrmd`. `https://broker.example:8445/.well-known/oauth-protected-resource` now answers with JSON.
2. On claude.ai, open **Settings → Connectors → Add custom connector**, name it `WYRM`, and set the URL to `https://broker.example:8445/mcp`. No client ID or secret is needed: Claude registers itself. This link opens the same form with the name and the URL filled in (put your broker's address in it): `https://claude.ai/customize/connectors?modal=add-custom-connector&connectorName=WYRM&connectorUrl=https%3A%2F%2Fbroker.example%3A8445%2Fmcp`.
3. Claude opens the gateway's sign-in page. Enter the gateway user (step 1 above) and the password, choose **Allow changes** and/or **Allow config-level changes**, and sign in. With a company account, press its button instead: the page asks for these choices after the sign-in.

What is checked:
- Only redirect URIs on the allowlist register: Claude's callbacks, and loopback for MCP clients on your own computer.
- The code is single use, lasts 60 s, and is bound to PKCE S256.
- An access token lasts at most 1 h and is valid only on `/mcp`, never as a Studio session.
- Refresh tokens are bound to the client. A new password, a disabled user or a removed user ends every token.
- Each sign-in is in the audit as `mcp_sign_in`, with the client's name and what was allowed.

Exposure: the gateway is reachable from the internet. Put it behind a reverse proxy that passes `/mcp`, `/oauth/*` and `/.well-known/oauth-*` and allows only Anthropic's published egress IP ranges for `/mcp` and `/oauth/token`. The sign-in page itself opens in your browser. Behind Cloudflare Tunnel with Access, let only the connector's own paths past Access: [cloudflare.md](cloudflare.md), section 4. If you cannot expose the gateway, use the Desktop extension above: it needs no inbound access.

## Making a release
The version is the workspace's (`Cargo.toml`). The workflow is `.github/workflows/claude-desktop.yml`.

1. Run the workflow by hand (Actions ▸ claude-desktop ▸ Run workflow). It builds every package, starts each server and publishes nothing.
2. `git tag mcp-v<version> && git push origin mcp-v<version>`. This makes the GitHub release and then enters it in the MCP Registry.

CAUTION: the registry takes a version once. A mistake there needs the next version.
