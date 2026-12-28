# crates/wyrm-mcp-core

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

- Shared by `tools/wyrm-mcp`, the gateway's `/mcp` and `links/agent` (ADR 0082): `json` (wire types as JSON), `check` (levels, arguments, approvals before a request), `spec` (the spec embedded as text); with feature `gateway` also `gw` (plans, ADR 0033) and `gateway` (MCP tools as a gateway user, ADR 0041).
- The server over a router (`ai:<agent>`, ADR 0005), Studio's tools (ADR 0079) and the command line stay in `tools/wyrm-mcp`.
