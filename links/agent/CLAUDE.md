# links/agent

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

## What it is

AI agent link: ask → plan (LLM, read-only tools) → approve with human tokens → run; `wyrm-agent` CLI (feature `cli`, ADR 0033): an operator or AI assistant works on the broker network through one gateway (tree/meta/get/watch/set/invoke/history, checked plans `run [--apply]`, skill `.claude/skills/wyrm-agent`, example `examples/agent/modbus-dataflow.json`)

## Plans that deploy dataflows

Agent plans deploy dataflows (2026-12-23, ADR 0049 amendment 3, spec 06 0.2.52): step `{deploy: "wy/<site>/dataflows", def, proposal {kind: "flow", id, change, base?, restores?, blocks, targets, sources}}` of `links/agent` (`src/flow.rs`: `flow_get` in parts ≤ 48 000 B, `node_types`, `base` required for an existing flow, version = base + 1, checked at propose, approve and run; sources and targets by the compiled definition, a pattern source refused when it meets an excluded key), always a person's approval; the gateway counts it again with `wyrm_flow::reach`, refuses a proposal that is not exactly that and signs the deploy and one proof per target, bound by `args` to `wyrm_client::proof_binding(def)` (the hash of `proof_bytes`: a domain prefix + `def`, never a command's body; `approve.rs` rule 7: proofs only for exact keys `wyrm_flow::own_target`, and no `invoke` step deploys, rolls back or changes the library); the engine trusts agent keys at `read` on the flows of their `allowed_prefixes` + `~act/validate`/`node_types` (`wyrm_link_sdk::agent::flow_scopes`, also the grants of the agent's own tokens; `Control::agent_flow_keys`), and an `ai:` key runs no other action of the engine root (`agent_may`); Studio: `FlowProposalVm` in the plan card, `ProposeFlowAction` opens it in the flow editor as an undeployed draft.
