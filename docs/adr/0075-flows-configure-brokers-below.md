# ADR 0075 — Flows of an upstream broker configure the brokers below it

**Status:** proposed · 2026-12-19 · waits for the owner's yes: it changes ADR 0008 and delegated decision (8)

## Context
The owner (2026-12-19) wants a dataflow on an upstream broker to run `config` actions on the brokers connected below it (install a link, add a device, change a setting), as a fleet job. The brokers below must still not see nodes above them.

What holds today, checked in code:
- **Flows never do config.** `wyrm-flow/src/def.rs` refuses `permissions.maxperm` above `write` (spec 06 step 7). `proves_targets` (`engine.rs`) accepts only exact keys under `wy/<site>/downstream/` and `wy/<site>/storage/` of the flow's own site: no `sys/**`, no other site (ADR 0008, ADR 0017, delegated decision 8).
- **The admin never trusts the flow key** (ADR 0008): `sys/**` answers admin keys only, and the gateway key with the user's grants (ADR 0009).
- **A downstream trusts only the upstream's admin and gateway keys.** `sys/signing_keys` (`wyrm-admin/src/control/signers.rs`) publishes the admin keys, the gateway key and keys learned from above, in two sets `write` and `config`. The flow key is not among them, so no flow of an upstream reaches a downstream at all.
- **A downstream already cannot see above itself.** The upstream reads the downstream (ADR 0015, ADR 0018). The downstream's access to the upstream is the enroll action and the signers key. `hello` from above is denied. The owner's second condition needs no new work.

## Decision (proposed)
1. **The switch lives on the broker that is configured, per upstream.** `peers.upstream[].allow_flow_config` in `wyrmd.json5`, and `sys/upstream/<u>/allow_flow_config` (registry `PeerDef`, config level, audit), default `false`. It needs `allow_config` on the same entry. It is not a link setting: this is trust between brokers, and the broker that is changed gives the consent.
2. **The upstream publishes its flow key** in `sys/signing_keys` under a third set `flow_config`, only while it has a flow with config targets (no key is published that nothing uses). A downstream trusts that key as a `LimitedKey` at `config`, scoped to its own `sys/**` and `downstream/**`, only while `allow_flow_config` is on for that upstream, and only when every hop allows it (the same rule as `config_signers`: a relayed site trusts it only if each broker between allows it).
3. **On its own site, a flow stays without config.** Config targets are allowed only on downstream sites that the upstream reaches (`acl::Peers::reachable`). A flow cannot reconfigure the broker it runs on: the local admin still never trusts the flow key. This keeps ADR 0008's rule "no flow can widen itself" for the site that holds the flow.
4. **Deploy.** `maxperm: config` is accepted only when every config target is `wy/<d>/sys/…/~act/<a>` or `wy/<d>/downstream/…/~act/<a>` of a reachable site `<d>`. Each target needs a proof at `config` with the deployer's subject, as today (the gateway already adds proofs, `ws.rs::add_flow_proofs`). The gateway's step-up (`step_up: "config"`, ADR 0050) applies to such a deploy: it carries config rights for a long time.
5. **Revocation.** Today proofs are checked only at deploy, and the owner accepted that for `write` (2026-10-21). For config this ADR proposes a re-check: each run of a config command checks that the deployer (subject kept in `FlowStore.deployers`) still exists and still has `config` on that target. A flow whose deployer lost it stops its config commands with `permission_denied` (counted in `~val.stats`, shown in Studio). **Open for the owner:** accept this re-check, or keep the 2026-10-21 rule for config too.
6. **Targets stay static.** A fleet job over many brokers is one command per site. Deploy expands a loop over sites into those commands (ADR 0076 §Q1), each with its own proof.

## Consequences
- An upstream admin can roll a change out to many brokers from one flow. Each broker below decides whether it accepts that, per upstream.
- The flow key of an upstream becomes worth stealing: it reaches config below. It is held like the admin keys (sealed, `data_dir`), and the downstream scopes its trust.
- Spec 06 step 7 changes ("flows never do config operations" → "only on reachable downstream sites, under `allow_flow_config`"). Spec 01 gains `allow_flow_config`. Fixtures and every SDK follow (`spec/fixtures/gen.py`, `spec/CHANGELOG.md`).
- Tests: e2e with three brokers (`plant → edge → central`) as in `chain_of_three_brokers`. Never on the owner's live brokers.

## Alternatives
- **A link that holds the right.** Rejected: a link is a requester inside one broker; trust between brokers is the peer entry's.
- **A switch in the upstream's `wyrmd.json5` only.** Rejected: the configured broker would have no say.
- **The flow forwards the deployer's token.** Rejected in ADR 0008: tokens live 5 min, flows run for months.
