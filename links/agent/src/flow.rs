//! A dataflow as a step of a plan (ADR 0049, amendment 2026-12-23): `propose {op: "deploy"}`
//! makes a complete definition, checked by the flow engine, of a flow that is new or changed;
//! a person sees what it commands; the run deploys it with that person's proofs.
//!
//! What the agent holds never deploys anything: the engine trusts its key at `read` only, and
//! every deploy step waits for a person whatever `require_approval` says. The definition is
//! written on one version of the flow (`base`); a flow that changed since is not replaced.

use crate::decode::{self, CatalogRow, Propose};
use crate::error::{FlowError, ProofError};
use crate::tools::{OpKind, PlanOp, Policy};
use serde_json::{json, Value as Json};
use std::collections::BTreeMap;
use wyrm_client::WyrmClient;
use wyrm_core::{Perm, Status, Value};

/// What `wy/<site>/dataflows` adds to be the request key of a deploy.
pub const DEPLOY_SUFFIX: &str = "/~act/deploy";
/// A definition in a step (canonical CBOR), and the deploy steps of a plan: the task record
/// that holds them is read whole by the gateway and by Studio (`wyrm_gateway::approve::MAX_DOC`,
/// 1 MiB).
pub const MAX_DEF: usize = 256 * 1024;
pub const MAX_DEPLOYS: usize = 2;
/// Bytes of a definition in one answer of `flow_get`. A definition is never cut: a longer one
/// is read in parts.
pub const MAX_FLOW_PART: usize = 48_000;
/// Whole entries of the block catalog one `node_types` answers.
const MAX_ENTRIES: usize = 6;
/// Bytes of one answer of `node_types`, below `MAX_TOOL_RESULT`: what does not fit is named,
/// never cut in the middle.
const MAX_CATALOG: usize = 14_000;

/// The person's proof for each command target of a deploy, by target key.
pub type Proofs = BTreeMap<String, Vec<u8>>;

wyrm_core::name_enum! {
    /// What a step proposes beyond one request, by the `kind` of its `proposal`. Another kind
    /// (a view) takes its place beside it.
    pub enum ProposalKind as "proposal kind" without codec {
        Flow => "flow",
    }
}

/// The `proposal` of a step: what the person is shown before they approve it. It is part of
/// the plan's hash, so what was shown is what is approved.
#[derive(Debug, Clone, PartialEq)]
pub enum Proposal {
    Flow(FlowProposal),
}

/// A flow a step deploys. The definition itself is the step's `def`.
#[derive(Debug, Clone, PartialEq)]
pub struct FlowProposal {
    pub id: String,
    /// The version the definition was written on; `None`: there was no such flow.
    pub base: Option<Base>,
    /// The earlier version of the flow this step brings back.
    pub restores: Option<u64>,
    pub blocks: u64,
    /// What the flow commands, with the level the person proves for each.
    pub targets: Vec<Target>,
    /// Every key expression the flow reads, as the engine counts them (`wyrm_flow::Reach`).
    pub sources: Vec<String>,
}

/// A deployed definition as it was when the step was planned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Base {
    pub version: u64,
    /// SHA-256 of `~def` in hex: a flow that was removed and made again has the same version
    /// numbers, not the same bytes.
    pub sha256: String,
}

/// One command target of a flow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub key: String,
    pub level: Perm,
}

impl Proposal {
    pub fn to_value(&self) -> Value {
        let Self::Flow(f) = self;
        let mut m = BTreeMap::from([
            ("kind".to_owned(), Value::from(ProposalKind::Flow.name())),
            ("id".to_owned(), Value::from(f.id.as_str())),
            (
                "change".to_owned(),
                Value::from(if f.base.is_some() { "changed" } else { "new" }),
            ),
            ("blocks".to_owned(), Value::UInt(f.blocks)),
            (
                "targets".to_owned(),
                Value::Array(f.targets.iter().map(Target::to_value).collect()),
            ),
            (
                "sources".to_owned(),
                Value::Array(f.sources.iter().map(|s| Value::from(s.as_str())).collect()),
            ),
        ]);
        if let Some(b) = &f.base {
            m.insert(
                "base".to_owned(),
                Value::Map(BTreeMap::from([
                    ("version".to_owned(), Value::UInt(b.version)),
                    ("sha256".to_owned(), Value::from(b.sha256.as_str())),
                ])),
            );
        }
        if let Some(v) = f.restores {
            m.insert("restores".to_owned(), Value::UInt(v));
        }
        Value::Map(m)
    }
}

impl Target {
    fn to_value(&self) -> Value {
        Value::Map(BTreeMap::from([
            ("key".to_owned(), Value::from(self.key.as_str())),
            ("level".to_owned(), Value::from(self.level.name())),
        ]))
    }
}

/// Does `action` on `node` put a definition in place? Those go through `op=deploy`: an
/// `invoke` would show the person no flow and carry no proofs.
pub fn deploys(policy: &Policy, node: &str, action: &str) -> bool {
    let root = policy.flows();
    match action {
        "deploy" => node == root,
        "rollback" => node
            .strip_prefix(&root)
            .is_some_and(|rest| rest.starts_with('/')),
        _ => false,
    }
}

/// A checked deploy, for its step.
pub(crate) struct Planned {
    /// `wy/<site>/dataflows/<id>`.
    pub node: String,
    pub def: Value,
    pub proposal: FlowProposal,
}

/// The checks of `propose {op: "deploy"}`: nothing is deployed.
pub(crate) async fn plan_deploy(
    client: &WyrmClient,
    policy: &Policy,
    plan: &[PlanOp],
    input: &Propose,
) -> Result<Planned, FlowError> {
    let root = policy.flows();
    let path = match &input.path {
        Some(p) => Some(policy.node_key(p)?),
        None => None,
    };
    let (def, restores) = match (&input.def, input.version, &path) {
        (Some(def), None, _) => (def.clone(), None),
        (None, Some(v), Some(node)) => {
            let id = node
                .strip_prefix(&root)
                .and_then(|r| r.strip_prefix('/'))
                .ok_or(FlowError::NoDef)?;
            wyrm_core::keyspace::validate_segment(id)?;
            // before its history is read
            policy.may_touch(node)?;
            (earlier(client, node, id, v).await?, Some(v))
        }
        _ => return Err(FlowError::NoDef),
    };
    let head = decode::def_head(&def)?;
    let id = head.id;
    wyrm_core::keyspace::validate_segment(&id)?;
    let node = format!("{root}/{id}");
    if let Some(path) = path.filter(|p| *p != node) {
        return Err(FlowError::Path { path, flow: node });
    }
    policy.may_touch(&node)?;
    if let Some(i) = plan
        .iter()
        .position(|p| p.op == OpKind::Deploy && p.node == node)
    {
        // the second would be written on a version that is not there yet
        return Err(FlowError::Twice(i + 1));
    }
    if plan.iter().filter(|p| p.op == OpKind::Deploy).count() >= MAX_DEPLOYS {
        return Err(FlowError::TooMany(MAX_DEPLOYS));
    }

    let current = current(client, &node).await?;
    if restores.is_none() {
        read_to_the_end(&id, input.base, current.as_ref())?;
    }
    let def = decode::next_version(
        def,
        current
            .as_ref()
            .map(|c| (c.base.version, c.layout.as_ref())),
    );
    let len = wyrm_core::codec::value_to_vec(&def).len();
    if len > MAX_DEF {
        return Err(FlowError::TooLarge { len, max: MAX_DEF });
    }

    let args = Value::Map(BTreeMap::from([("def".to_owned(), def.clone())]));
    let answer = client
        .invoke_one(&root, "validate", args)
        .await
        .map_err(|cause| FlowError::Read { node: root, cause })?;
    let reach = decode::validated(answer.unwrap_or(Value::Null))?;
    let proposal = FlowProposal {
        id,
        base: current.map(|c| c.base),
        restores,
        blocks: reach.blocks,
        targets: reach.targets,
        sources: reach.sources,
    };
    inside(policy, &proposal)?;
    Ok(Planned {
        node,
        def,
        proposal,
    })
}

/// The node of a request key (`<node>/~set`, `<node>/~act/<a>`).
fn node_of(key: &str) -> &str {
    key.split_once("/~").map_or(key, |(node, _)| node)
}

/// A flow acts for longer than the plan: the agent puts none in place that commands or reads
/// what the agent itself may not.
fn inside(policy: &Policy, f: &FlowProposal) -> Result<(), FlowError> {
    for t in &f.targets {
        policy
            .may_touch(node_of(&t.key))
            .map_err(FlowError::Reach)?;
    }
    for s in &f.sources {
        policy.may_read_all(s).map_err(FlowError::Reach)?;
    }
    Ok(())
}

/// A flow as it is deployed now.
struct Current {
    base: Base,
    layout: Option<BTreeMap<String, Value>>,
}

/// `None` only when the broker says there is no such flow: no answer is not "new".
async fn current(client: &WyrmClient, node: &str) -> Result<Option<Current>, FlowError> {
    let raw = match client.doc(node, wyrm_core::keyspace::SUFFIX_DEF).await {
        Ok(raw) => raw,
        Err(e) if e.is(Status::NotFound) => return Ok(None),
        Err(cause) => {
            return Err(FlowError::Read {
                node: node.to_owned(),
                cause,
            })
        }
    };
    let def: Value = wyrm_core::codec::from_slice(&raw)?;
    let head = decode::def_head(&def)?;
    Ok(Some(Current {
        base: Base {
            version: head.version.unwrap_or(0),
            sha256: wyrm_core::hex::sha256_hex(&raw),
        },
        layout: head.layout,
    }))
}

/// A definition replaces the whole one: the model gives the version (`base`) that only the
/// last part of `flow_get` names, so it does not drop what it did not read (ADR 0058,
/// amendment 2). The refusals do not name the version.
fn read_to_the_end(
    id: &str,
    base: Option<u64>,
    current: Option<&Current>,
) -> Result<(), FlowError> {
    match (base, current) {
        (None, None) => Ok(()),
        (Some(b), Some(c)) if b == c.base.version => Ok(()),
        (None, Some(_)) => Err(FlowError::NotRead(id.to_owned())),
        (Some(_), _) => Err(FlowError::OldBase(id.to_owned())),
    }
}

/// One answer of `flow_get`: a line that says which bytes of the definition follow and how to
/// go on, then the bytes. `raw` is `~def` as the engine stores it.
pub(crate) fn part(raw: &[u8], from: usize) -> Result<FlowPart, FlowError> {
    let def: Value = wyrm_core::codec::from_slice(raw)?;
    let text = wyrm_mcp::json::value_to_json(&def).to_string();
    let rest = text.get(from..).ok_or(FlowError::From)?;
    let mut len = rest.len().min(MAX_FLOW_PART);
    while !rest.is_char_boundary(len) {
        len -= 1;
    }
    let (end, size) = (from + len, text.len());
    // the parts of one definition carry one mark: a deploy in between shows
    let mark: String = wyrm_core::hex::sha256_hex(raw).chars().take(8).collect();
    let version = match end == size {
        true => decode::def_head(&def)?.version,
        false => None,
    };
    let next = match end == size {
        true => format!("end, base {}", version.unwrap_or(0)),
        false => format!("next {end}"),
    };
    Ok(FlowPart {
        head: format!("bytes {from}–{end} of {size}, text {mark}, {next}"),
        body: rest.split_at(len).0.to_owned(),
        last: end == size,
    })
}

pub(crate) struct FlowPart {
    pub head: String,
    pub body: String,
    pub last: bool,
}

/// Version `version` of the flow, from the engine's history.
async fn earlier(
    client: &WyrmClient,
    node: &str,
    id: &str,
    version: u64,
) -> Result<Value, FlowError> {
    let answer = client
        .invoke_one(node, "history", Value::Map(BTreeMap::new()))
        .await
        .map_err(|cause| FlowError::Read {
            node: node.to_owned(),
            cause,
        })?;
    for def in decode::history(answer.unwrap_or(Value::Null))? {
        if decode::def_head(&def)?.version == Some(version) {
            return Ok(def);
        }
    }
    Err(FlowError::NoVersion {
        id: id.to_owned(),
        version,
    })
}

/// May a deploy step still go out: the flow is the one its definition was written on, and
/// what it reaches is inside the prefixes of now. Asked when the person approves and again
/// right before the deploy is sent; between that and the deploy the engine refuses a version
/// that is not above its own.
pub(crate) async fn still_good(
    client: &WyrmClient,
    policy: &Policy,
    op: &PlanOp,
) -> Result<(), FlowError> {
    let Some(Proposal::Flow(f)) = &op.proposal else {
        return Ok(());
    };
    inside(policy, f)?;
    let now = current(client, &op.node).await?.map(|c| c.base);
    if now == f.base {
        return Ok(());
    }
    let text = |b: &Option<Base>| match b {
        Some(b) => format!("version {}", b.version),
        None => "no flow".to_owned(),
    };
    Err(FlowError::Changed {
        id: f.id.clone(),
        planned: text(&f.base),
        now: text(&now),
    })
}

/// The proofs of a deploy step, before anything runs: exactly one for each target, from
/// `approver`, at the level of the target and, when it is bound, to this definition. The
/// signature is the engine's to check. Answers how long the shortest of them lives, in
/// seconds; `None` without targets.
pub(crate) fn check_proofs(
    op: &PlanOp,
    proofs: &Proofs,
    site: &str,
    approver: &str,
) -> Result<Option<u64>, ProofError> {
    let Some(Proposal::Flow(f)) = &op.proposal else {
        return match proofs.keys().next() {
            Some(k) => Err(ProofError::Extra(k.clone())),
            None => Ok(None),
        };
    };
    if let Some(k) = proofs
        .keys()
        .find(|k| !f.targets.iter().any(|t| t.key == **k))
    {
        return Err(ProofError::Extra(k.clone()));
    }
    let body = wyrm_core::codec::value_to_vec(&wyrm_client::deploy_args(
        op.payload.clone(),
        &Proofs::new(),
    ));
    let mut shortest = None;
    for t in &f.targets {
        let tok = proofs
            .get(&t.key)
            .ok_or_else(|| ProofError::Missing(t.key.clone()))?;
        let bound = crate::token_binds_args(tok).then_some(body.as_slice());
        let info = wyrm_mcp::check::precheck_approval(tok, &t.key, site, t.level, bound).map_err(
            |cause| ProofError::Token {
                key: t.key.clone(),
                cause,
            },
        )?;
        if info.sub != approver {
            return Err(ProofError::Subject {
                key: t.key.clone(),
                have: info.sub,
                want: approver.to_owned(),
            });
        }
        shortest = Some(shortest.map_or(info.expires_in_s, |s: u64| s.min(info.expires_in_s)));
    }
    Ok(shortest)
}

/// The part of the block catalog one `node_types` answers.
pub(crate) fn catalog_part(
    rows: &[CatalogRow],
    types: Option<&[String]>,
    filter: Option<&str>,
) -> Result<Json, FlowError> {
    if let Some(types) = types {
        if types.len() > MAX_ENTRIES {
            return Err(FlowError::ManyTypes(MAX_ENTRIES));
        }
        let (mut entries, mut unknown, mut left, mut size) = (vec![], vec![], vec![], 0usize);
        for t in types {
            let Some(row) = rows.iter().find(|r| r.ty == *t) else {
                unknown.push(t);
                continue;
            };
            let entry = wyrm_mcp::json::value_to_json(&row.entry);
            let len = entry.to_string().len();
            // the first always: an answer with no entry helps nobody
            if !entries.is_empty() && size + len > MAX_CATALOG {
                left.push(t);
                continue;
            }
            size += len;
            entries.push(entry);
        }
        return Ok(json!({ "types": entries, "unknown": unknown, "ask_again_for": left }));
    }
    if let Some(f) = filter
        .map(|f| f.trim().to_lowercase())
        .filter(|f| !f.is_empty())
    {
        let hit = |r: &&CatalogRow| {
            [&r.ty, &r.category, &r.description]
                .iter()
                .any(|s| s.to_lowercase().contains(&f))
        };
        let (mut found, mut more, mut size) = (vec![], 0usize, 0usize);
        for r in rows.iter().filter(hit) {
            let text: String = r.description.chars().take(200).collect();
            let line = json!({ "type": r.ty, "category": r.category, "description": text });
            size += line.to_string().len();
            if size > MAX_CATALOG {
                more += 1;
                continue;
            }
            found.push(line);
        }
        return Ok(json!({ "found": found, "more": more }));
    }
    let mut by: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for r in rows {
        by.entry(&r.category).or_default().push(&r.ty);
    }
    Ok(json!({ "categories": by }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy(allowed: &[&str]) -> Policy {
        Policy {
            site: "s".into(),
            own: "wy/s/downstream/agent".into(),
            allowed: allowed.iter().map(|a| (*a).to_owned()).collect(),
            mode: crate::tools::ApprovalMode::default(),
        }
    }

    #[test]
    fn a_deploy_goes_through_its_own_op() {
        let p = policy(&["wy/s/dataflows"]);
        assert!(deploys(&p, "wy/s/dataflows", "deploy"));
        assert!(deploys(&p, "wy/s/dataflows/a", "rollback"));
        assert!(!deploys(&p, "wy/s/dataflows/a", "stop"));
        // a link's own action of that name is its own
        assert!(!deploys(&p, "wy/s/downstream/x", "deploy"));
        assert!(!deploys(&p, "wy/s/dataflowsx/a", "rollback"));
    }

    #[test]
    fn a_pattern_is_read_as_a_whole() {
        let p = policy(&["wy/s/downstream/mock"]);
        assert!(p.may_read_all("wy/s/downstream/mock/**").is_ok());
        assert!(p.may_read_all("wy/s/downstream/mock/p$*/t").is_ok());
        assert!(p.may_read_all("wy/s/downstream/**").is_err());
        assert!(p.may_read_all("wy/s/downstream/mo$*/t").is_err());
        assert!(p.may_read_all("wy/s/downstream/mock//t").is_err());
        // a prefix that holds the agent link too: whatever takes in its subtree is refused
        let p = policy(&["wy/s/downstream"]);
        for ok in [
            "wy/s/downstream/mock/**",
            "wy/s/downstream/m$*/t",
            "wy/s/downstream/agent2/**",
            "wy/s/downstream/x/agent/*",
        ] {
            assert_eq!(p.may_read_all(ok), Ok(()), "{ok}");
        }
        for bad in [
            "wy/s/downstream/**",
            "wy/s/downstream/*",
            "wy/s/downstream/*/tasks/*",
            "wy/s/downstream/a$*/**",
            "wy/s/downstream/**/tasks/*",
            "wy/s/downstream/agent",
            "wy/s/downstream/agent/tasks/t1",
        ] {
            assert!(p.may_read_all(bad).is_err(), "{bad}");
        }
        let p = policy(&["wy/s"]);
        assert!(p.may_read_all("wy/s/*/links").is_err());
        assert_eq!(
            node_of("wy/s/downstream/m/p/~act/go"),
            "wy/s/downstream/m/p"
        );
        assert_eq!(node_of("wy/s/downstream/m/p/~set"), "wy/s/downstream/m/p");
    }

    #[test]
    fn the_version_is_the_next_one_and_the_layout_stays() {
        let place = Value::Map(BTreeMap::from([("a".to_owned(), Value::UInt(1))]));
        let now = Current {
            base: Base {
                version: 7,
                sha256: String::new(),
            },
            layout: match &place {
                Value::Map(m) => Some(m.clone()),
                _ => None,
            },
        };
        let at = Some((now.base.version, now.layout.as_ref()));
        let def = |kv: Vec<(&str, Value)>| {
            Value::Map(kv.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
        };
        // whatever the model wrote
        let given = def(vec![("version", Value::UInt(99))]);
        assert_eq!(
            decode::next_version(given.clone(), None),
            def(vec![("version", Value::UInt(1))])
        );
        assert_eq!(
            decode::next_version(given, at),
            def(vec![("version", Value::UInt(8)), ("layout", place)])
        );
        let own = def(vec![("layout", Value::Null)]);
        let Value::Map(m) = decode::next_version(own, at) else {
            panic!("a map")
        };
        assert_eq!(m["layout"], Value::Null);
    }

    /// A definition of 200 KB comes back whole from its parts, and only the last names the
    /// version a deploy needs.
    #[test]
    fn a_long_definition_is_read_in_parts_and_never_cut() {
        let def = Value::Map(BTreeMap::from([
            ("id".to_owned(), Value::from("long")),
            ("version".to_owned(), Value::UInt(7)),
            // two bytes a character: a part must not end inside one
            (
                "description".to_owned(),
                Value::from(format!("a{}", "ї".repeat(100_000))),
            ),
        ]));
        let raw = wyrm_core::codec::value_to_vec(&def);
        let (mut text, mut parts) = (String::new(), 0);
        loop {
            let p = part(&raw, text.len()).unwrap();
            assert!(p.head.len() + p.body.len() < crate::MAX_PART_RESULT);
            assert_eq!(p.head.contains("base 7"), p.last, "{}", p.head);
            text.push_str(&p.body);
            parts += 1;
            if p.last {
                break;
            }
            assert!(
                p.head.ends_with(&format!("next {}", text.len())),
                "{}",
                p.head
            );
        }
        assert_eq!(parts, 5);
        assert_eq!(text, wyrm_mcp::json::value_to_json(&def).to_string());
        assert!(part(&raw, text.len() + 1).is_err());

        let now = |version| Current {
            base: Base {
                version,
                sha256: String::new(),
            },
            layout: None,
        };
        assert!(read_to_the_end("f", None, None).is_ok());
        assert!(read_to_the_end("f", Some(7), Some(&now(7))).is_ok());
        for e in [
            read_to_the_end("f", None, Some(&now(7))),
            read_to_the_end("f", Some(6), Some(&now(7))),
            read_to_the_end("f", Some(6), None),
        ] {
            let e = e.unwrap_err().to_string();
            assert!(e.contains("flow_get") && !e.contains('7'), "{e}");
        }
    }

    #[test]
    fn the_catalog_comes_in_parts() {
        let row = |ty: &str, category: &str, text: &str| CatalogRow {
            ty: ty.into(),
            category: category.into(),
            description: text.into(),
            entry: Value::Str("x".repeat(9_000)),
        };
        let rows = [
            row("add", "math", "Sums its inputs."),
            row("max", "math", "The largest input."),
            row("set", "io", "Writes a value."),
        ];
        assert_eq!(
            catalog_part(&rows, None, None).unwrap(),
            json!({"categories": {"io": ["set"], "math": ["add", "max"]}})
        );
        let found = catalog_part(&rows, None, Some("LARGEST")).unwrap();
        assert_eq!(found["found"][0]["type"], "max");
        // what does not fit is named, not cut
        let ask: Vec<String> = ["add", "nope", "max"].map(str::to_owned).to_vec();
        let part = catalog_part(&rows, Some(&ask), None).unwrap();
        assert_eq!(part["types"].as_array().unwrap().len(), 1);
        assert_eq!(part["unknown"], json!(["nope"]));
        assert_eq!(part["ask_again_for"], json!(["max"]));
        assert!(catalog_part(&rows, Some(&vec!["add".to_owned(); 7]), None).is_err());
    }
}
