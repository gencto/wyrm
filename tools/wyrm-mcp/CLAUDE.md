# tools/wyrm-mcp

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

## What it is

MCP server over the tree (dry-run first, human approval tokens for config);

ADR 0041: `--gateway <url> --user` = the Claude connector as a gateway user (`wyrm_mcp_core::gateway`, ADR 0082, tools whoami/tree_list/node_meta/value_get/value_watch/history/node_set/action_invoke/flow_check/flow_deploy/plan_check/plan_run/spec, `read_only`, `allow_config` off by default, re-login on expiry), `wyrm_mcp_core::gw` = the operations shared with `wyrm-agent`; `wyrm-gateway-client` speaks https/wss (rustls ring, `--gateway-ca` PEM roots; plain http loopback only), sends invoke args over 60 KiB by `POST /api/invoke` with `Expect: 100-continue` and refuses any other frame over 64 KiB before it is sent (ADR 0028 amendment 2); Claude Desktop extension `packaging/claude-desktop` (`.mcpb`, `build.sh [--universal]`, `check.py` starts a packed server; release tag `mcp-v<version>`, workflow `claude-desktop.yml`, MCP Registry entry `io.github.gencto/wyrm` by `server_json.py`); guide `docs/claude.md`; stage B: `wyrm-gateway` serves `/mcp` with its own OAuth 2.1 server (`oauth.rs`: RFC 9728/8414 discovery, stateless DCR clients on a redirect allowlist, sign-in + consent page, PKCE S256, sealed access ≤ 1 h / refresh tokens ended by the user generation; `mcp.rs`: bearer per request, the tools in process over `ws::serve_frames` through a pipe), `gateway.mcp {public_url, redirect_uris, access_ttl_s, refresh_days}`, off by default
