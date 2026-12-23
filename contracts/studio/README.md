# The contract between Studio and those who propose to it

What the agent link (the built-in chat), Studio and Studio's MCP server agree on: ADR 0058, amendment 2, and ADR 0079. JSON files, read by tests on both sides. It is not part of `spec/`: no broker reads it.

| File | What | Read by |
|---|---|---|
| `draft.schema.json` | the input of `draft` and `studio_draft`, as in the ADR | the link and the MCP server offer it; `links/agent/src/studio/contract.rs` tests it |
| `drafts.json` | drafts that read and drafts that do not. `at` is the field at fault; `schema: false` marks what the schema cannot say and Studio refuses | the same test, and `studio/business/test/decode/draft_test.dart` |
| `tools.json` | the five tools of the chat, for the model | `contract.rs` |
| `calls.json` | how a call travels in the task's record: `studio` of an ask, `studio_calls`, `studio_result`, the names and the bounds | `contract.rs`, `draft_test.dart` |
| `catalog.json` | the schemas of the parts of `wyrm:views/0.1`. **Written, not edited**: `cd studio/ui && WYRM_WRITE_CONTRACT=1 flutter test test/catalog_contract_test.dart` after a change of the catalog | `ui_catalog`, `studio_catalog` |
| `rules.md` | how a page is written, and a line for each part (the test asks for one) | the same |
| `example.a2ui.jsonl` | a whole page | the same |
| `bridge.md` | `wyrm-bridge/1`: what an HTML page (an artifact) may call, its file, its limits | the `spec` tool of `wyrm-mcp` (`bridge`) |
| `example.html` | a whole HTML page | the same (`example`), and `studio/business/test/artifact_project_test.dart` |
