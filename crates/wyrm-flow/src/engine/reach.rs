use super::*;

/// Full keys of every `invoke`/`set` target of `def`.
/// Full keys of a definition's command targets (`…/~act/<a>`, `…/~set`),
/// for which a deployer sends `proofs`.
pub fn command_targets(raw: &Value, site: &str) -> Result<Vec<String>, def::DefError> {
    let def = def::parse(raw)?;
    Ok(targets(&def, site))
}

/// What a definition is and reaches, counted from the definition as it runs: custom blocks,
/// repeats and `each` copies inlined. One reading for everyone who decides by it: `validate`,
/// and the gateway that signs a deploy (ADR 0049, amendment 2026-12-23).
#[derive(Debug, Clone, PartialEq)]
pub struct Reach {
    pub id: String,
    pub version: u64,
    /// The blocks the author placed (an instance is one).
    pub blocks: u64,
    /// Each command target once, with the level its deployer proves ([`target_level`]).
    pub targets: BTreeMap<String, Perm>,
    /// Every key expression it reads: static keys, the scopes of keys that come from a port,
    /// and `<key>/*` where a node lists children.
    pub sources: std::collections::BTreeSet<String>,
}

/// The [`Reach`] of `raw` on `site`.
pub fn reach(raw: &Value, site: &str) -> Result<Reach, def::DefError> {
    Ok(reach_of(&def::parse(raw)?, site))
}

pub(super) fn reach_of(def: &FlowDef, site: &str) -> Reach {
    let mut sources = std::collections::BTreeSet::new();
    for r in crate::scope::reads(def) {
        let full = crate::scope::full_key(site, &r.key);
        if r.children {
            let below = crate::scope::children_of(&full).unwrap_or_else(|| format!("{full}/*"));
            sources.insert(below);
        }
        sources.insert(full);
    }
    Reach {
        id: def.id.clone(),
        version: def.version,
        blocks: crate::decode::blocks_of(&def.raw),
        targets: targets(def, site)
            .into_iter()
            .map(|t| {
                let level = target_level(&t, site);
                (t, level)
            })
            .collect(),
        sources,
    }
}

/// The engine reads through the broker's own session, which no ACL sees: a `subscribe` or
/// `liveliness` source may name only keys under this site's `downstream/`, `dataflows/` or
/// `storage/`, never `sys/`, `pub/`, `upstream/` or another site (security review FLOW-1: a
/// `config` user on `dataflows/**` read the audit stream and `sys/**` through a flow). On a
/// site in `below` it may name those three sections and `sys` (ADR 0075, amendment 2026-12-23:
/// the broker reads them by its peer rules, and the deployer proves that it may,
/// [`reads_sources_of`]). Checked at deploy, at validate and when a stored flow starts again.
pub(super) fn check_sources(def: &FlowDef, site: &str, below: &[String]) -> def::Result<()> {
    for r in crate::scope::reads(def) {
        let full = crate::scope::full_key(site, &r.key);
        if let Some((d, _)) = crate::scope::place(&full) {
            if d != site && crate::scope::readable(site, &full) && !below.iter().any(|b| b == d) {
                return Err(def::DefError::SourceNotBelow {
                    node: r.node,
                    param: r.param,
                    full,
                });
            }
        }
        if r.scope {
            // a scope is a key expression inside the same sections (ADR 0040 §1)
            if let Err(error) = crate::scope::Scope::new(site, &r.key) {
                return Err(def::DefError::Scope {
                    node: r.node,
                    param: r.param,
                    error,
                });
            }
            continue;
        }
        if !crate::scope::readable(site, &full) {
            return Err(def::DefError::SourceOutside {
                node: r.node,
                param: r.param,
                site: site.to_owned(),
                full,
            });
        }
    }
    Ok(())
}

/// The site of a full key `wy/<site>/…`.
pub(super) fn site_of(full: &str) -> Option<&str> {
    full.strip_prefix("wy/")?.split('/').next()
}

/// The level a flow's token carries for a command target, and so the level its deployer
/// proves and a trigger's caller holds (ADR 0075): `config` for a command on a site below,
/// `write` on the flow's own site, whatever the flow's `maxperm`.
pub(super) fn target_level(full: &str, site: &str) -> Perm {
    if site_of(full) == Some(site) {
        Perm::Write
    } else {
        Perm::Config
    }
}

wyrm_core::name_enum! {
    /// The sections of a site below where a flow may run actions (ADR 0075; `storage` and
    /// `dataflows` since the amendment of 2026-12-21).
    enum SectionBelow as "section below" without codec {
        Sys => "sys",
        Downstream => "downstream",
        Storage => "storage",
        Dataflows => "dataflows",
    }
}

wyrm_core::name_enum! {
    /// The actions of a flow of a site below that a flow from above may run (ADR 0075,
    /// amendment 2026-12-21): never `rollback`, `trigger` or the library's. A trigger needs
    /// the caller's own `auth`, which a flow has not. The one root action is `deploy`
    /// ([`DEPLOY`], amendment 2026-12-23).
    pub(super) enum FlowActionBelow as "flow action below" without codec {
        Start => "start",
        Stop => "stop",
        Reload => "reload",
        Remove => "remove",
    }
}

/// The root action of `dataflows` that a flow from above may run on a site below (ADR 0075,
/// amendment 2026-12-23).
pub(super) const DEPLOY: &str = "deploy";

/// `t` is an exact command of the site below `d` that a config flow may run (ADR 0075,
/// amendments 2026-12-21 and 2026-12-23): `wy/<d>/{sys,downstream,storage}/…/~act/<a>` or
/// `wy/<d>/{sys,downstream,storage}/<node>/~set`, `wy/<d>/dataflows/~act/deploy`, or
/// `wy/<d>/dataflows/<id>/~act/<a>` with `<a>` one of [`FlowActionBelow`]. No pattern.
fn action_below(t: &str, d: &str) -> Result<(), def::BelowError> {
    use def::BelowError::{NotAFlowAction, NotAnAction};
    if t.contains(['*', '$']) || zenoh::key_expr::keyexpr::new(t).is_err() {
        return Err(NotAnAction);
    }
    let rest = t
        .strip_prefix("wy/")
        .and_then(|r| r.strip_prefix(d))
        .and_then(|r| r.strip_prefix('/'))
        .ok_or(NotAnAction)?;
    // a set of one node inside a section; `dataflows` has no value to set
    if let Some(node) = rest.strip_suffix("/~set") {
        let (section, inside) = node.split_once('/').ok_or(NotAnAction)?;
        return match SectionBelow::from_name(section).ok_or(NotAnAction)? {
            _ if node.contains('~') || inside.is_empty() => Err(NotAnAction),
            SectionBelow::Dataflows => Err(NotAFlowAction),
            _ => Ok(()),
        };
    }
    let (node, action) = rest.rsplit_once("/~act/").ok_or(NotAnAction)?;
    let (section, inside) = node.split_once('/').unwrap_or((node, ""));
    let section = SectionBelow::from_name(section).ok_or(NotAnAction)?;
    if node.contains('~') || action.is_empty() || action.contains(['/', '~']) {
        return Err(NotAnAction);
    }
    match section {
        SectionBelow::Dataflows if inside.is_empty() && action == DEPLOY => Ok(()),
        SectionBelow::Dataflows
            if inside.is_empty()
                || inside.contains('/')
                || FlowActionBelow::from_name(action).is_none() =>
        {
            Err(NotAFlowAction)
        }
        _ => Ok(()),
    }
}

/// The deploy of a flow by a flow of an upstream site (ADR 0075, amendment 2026-12-23). Such a
/// caller has no `auth` and no proofs: what it may deploy is bounded by what its key is trusted
/// for here, `config` on this site's `sys`, `downstream`, `storage` and `dataflows`, and only
/// while this broker allows that upstream (`allow_flow_config`). So the flow it deploys
///
/// - stays at `write` (`maxperm` never `config`: it reaches no site below this one),
/// - reads this site's `downstream`, `dataflows` and `storage` only,
/// - commands exact keys of this site's `downstream` and `storage` only.
///
/// The flow above could run each of those commands itself, so the deployed flow gives it
/// nothing more; it runs on after the switch goes off, as every flow outlives its deployer's
/// rights (ADR 0008), with `deployed_by` naming the flow above.
pub(super) fn deploys_from_above(raw: &Value, site: &str) -> Result<(), LinkError> {
    let Ok(def) = def::parse(raw) else {
        return Ok(()); // the compiler reports it
    };
    stays_on_its_site(&def, site).map_err(|m| LinkError::new(Status::PermissionDenied, m))
}

/// The bounds of [`deploys_from_above`] on a parsed definition of `site`; the refusal's text.
fn stays_on_its_site(def: &FlowDef, site: &str) -> Result<(), String> {
    let refused = |m: String| m;
    if def.maxperm > Perm::Write {
        return Err(refused(
            "permissions.maxperm: a flow deployed by a flow of an upstream site stays at write \
             (ADR 0075)"
                .into(),
        ));
    }
    for r in crate::scope::reads(def) {
        let full = crate::scope::full_key(site, &r.key);
        if !crate::scope::in_sections(site, &full) {
            return Err(refused(format!(
                "{full}: a flow deployed by a flow of an upstream site reads this site's \
                 downstream, dataflows and storage only (ADR 0075)"
            )));
        }
    }
    let sections = [
        format!("wy/{site}/downstream/"),
        format!("wy/{site}/storage/"),
    ];
    for t in targets(def, site) {
        if !own_target(&t, site) {
            return Err(refused(format!(
                "{t}: a flow deployed by a flow of an upstream site commands exact keys under \
                 {} or {} only (ADR 0075)",
                sections[0], sections[1]
            )));
        }
    }
    Ok(())
}

/// A flow that a block of a flow places on a site below (`wy/<d>/dataflows/~act/deploy`, ADR
/// 0075, amendment 2026-12-23).
pub(super) struct Placed {
    /// The deploy target, a full key.
    pub(super) target: String,
    /// The site below.
    pub(super) on: String,
    def: FlowDef,
}

impl Placed {
    /// What the placed flow reads and commands on its site, with the level each asks: who
    /// places it holds all of it, or the flow would do there what they may not do themselves.
    pub(super) fn needs(&self) -> Vec<(String, Perm)> {
        let mut out = Vec::new();
        for r in crate::scope::reads(&self.def) {
            let full = crate::scope::full_key(&self.on, &r.key);
            if r.children {
                if let Some(below) = crate::scope::children_of(&full) {
                    out.push((below, Perm::Read));
                }
            }
            out.push((full, Perm::Read));
        }
        out.extend(
            targets(&self.def, &self.on)
                .into_iter()
                .map(|t| (t, Perm::Write)),
        );
        out
    }
}

/// The flows that the blocks of `def` place on sites below. The `def` argument of such a
/// block is a constant map of its config: no edge goes into `arg.def` and it is not `"$in"`,
/// so what is placed is known when the flow above is deployed, and it is checked then. It
/// parses, and it keeps the bounds the engine below asks ([`stays_on_its_site`]).
pub(super) fn placed(def: &FlowDef, site: &str) -> def::Result<Vec<Placed>> {
    let mut out = Vec::new();
    for (id, n) in &def.nodes {
        let refused = |why: String| def::DefError::Placed {
            node: id.clone(),
            why,
        };
        // an edge, or an input of a repeat's block (a column or a shared input feeds it)
        let fed = |r: &str, to: &def::Endpoint| {
            to.port == "arg.def" && (to.node == *id || format!("{r}/{}", to.node) == *id)
        };
        let wired = def.edges.iter().any(|e| fed("", &e.to))
            || def
                .repeats
                .iter()
                .any(|(r, model)| model.inputs.values().flatten().any(|to| fed(r, to)));
        match placed_by(n, site) {
            None => {}
            Some(_) if wired => {
                return Err(refused(
                    "the flow to deploy below is a constant of the block: no edge and no input \
                     of a repeat goes into arg.def"
                        .into(),
                ));
            }
            Some(p) => out.push(p.map_err(refused)?),
        }
    }
    Ok(out)
}

/// The flow that the block `n` places on a site below, when its target is a deploy there;
/// the text of a refusal of its `def`.
pub(super) fn placed_by(n: &def::NodeDef, site: &str) -> Option<Result<Placed, String>> {
    let t = crate::nodes::command_target(&n.ty, &n.cfg)?;
    let target = crate::scope::full_key(site, &t);
    let d = site_of(&target).filter(|d| *d != site)?.to_owned();
    if target != format!("wy/{d}/dataflows/~act/{DEPLOY}") {
        return None;
    }
    let Some(inner) = crate::commands::arg_map(&n.cfg, "def") else {
        return Some(Err(
            "the flow to deploy below is a constant map of the block (not a value from a port)"
                .into(),
        ));
    };
    let inner = match def::parse(&Value::Map(inner)) {
        Ok(inner) => inner,
        Err(e) => return Some(Err(e.to_string())),
    };
    if let Err(why) = stays_on_its_site(&inner, &d) {
        return Some(Err(why));
    }
    Some(Ok(Placed {
        on: d,
        target,
        def: inner,
    }))
}

/// Spec 06 step 7 with the sites this broker reaches (ADR 0075): a command target on another
/// site needs `maxperm` `config`, a site in `below` and an exact action or set of its `sys`,
/// `downstream` or `storage`, a deploy there, or a start, stop, reload or remove of one of its
/// flows ([`action_below`]); a flow at `config` has at least one such target (on its own site a flow
/// never does config). Checked at deploy, at validate and when a stored flow starts again.
pub(super) fn check_below(def: &FlowDef, site: &str, below: &[String]) -> def::Result<()> {
    let mut reaches = false;
    for t in targets(def, site) {
        let Some(d) = site_of(&t) else { continue };
        if d == site {
            continue;
        }
        let error = if def.maxperm < Perm::Config {
            Some(def::BelowError::NeedsConfig)
        } else if !below.iter().any(|b| b == d) {
            Some(def::BelowError::NotBelow)
        } else {
            action_below(&t, d).err()
        };
        if let Some(error) = error {
            return Err(def::DefError::Below { target: t, error });
        }
        reaches = true;
    }
    if def.maxperm >= Perm::Config && !reaches {
        return Err(def::DefError::MaxPermConfig);
    }
    placed(def, site).map(|_| ())
}

/// Whether `t` is a command target a flow may have on its own site: `<node>/~set` or
/// `<node>/~act/<action>` of an exact node key under `downstream` or `storage`, or of the
/// storage's own root. One rule for
/// the engine's proofs and for whoever signs them (the gateway, ADR 0049 amendment 3): a proof
/// is a token whose grant is its target, so a target with a wildcard would be a grant on every
/// key it matches.
pub fn own_target(t: &str, site: &str) -> bool {
    let Some((node, suffix)) = wyrm_core::keyspace::split_suffix(t) else {
        return false;
    };
    let action = match suffix.strip_prefix("~act/") {
        Some(a) => wyrm_core::keyspace::validate_segment(a).is_ok(),
        None => suffix == wyrm_core::keyspace::SUFFIX_SET,
    };
    let below = |section: &str| {
        node.strip_prefix(&format!("wy/{site}/{section}/"))
            .is_some_and(|path| wyrm_core::keyspace::validate_path(path).is_ok())
    };
    // the storage is one link whose root is the section itself (`storage/~act/publish`)
    let storage = node == format!("wy/{site}/storage");
    action && (below("downstream") || below("storage") || storage)
}

pub(super) fn targets(def: &FlowDef, site: &str) -> Vec<String> {
    def.nodes
        .values()
        .filter_map(|n| crate::nodes::command_target(&n.ty, &n.cfg))
        .map(|k| {
            if k.starts_with("wy/") {
                k
            } else {
                format!("wy/{site}/{}", k.trim_start_matches('/'))
            }
        })
        .collect()
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub(crate) fn below_def(targets: &[(&str, &str)], maxperm: &str) -> Value {
        let nodes: BTreeMap<String, Value> = targets
            .iter()
            .enumerate()
            .map(|(i, (path, action))| {
                let mut n = BTreeMap::from([
                    ("path".to_owned(), Value::from(*path)),
                    ("type".to_owned(), Value::from("invoke")),
                    ("action".to_owned(), Value::from(*action)),
                ]);
                if action.is_empty() {
                    n.insert("type".into(), Value::from("set"));
                    n.remove("action");
                }
                (format!("n{i}"), Value::Map(n))
            })
            .collect();
        Value::Map(BTreeMap::from([
            ("id".to_owned(), Value::from("fleet")),
            ("nodes".to_owned(), Value::Map(nodes)),
            (
                "permissions".to_owned(),
                Value::Map(BTreeMap::from([(
                    "maxperm".to_owned(),
                    Value::from(maxperm),
                )])),
            ),
        ]))
    }

    /// ADR 0075 (spec 06 step 7): a target on another site is an exact action of `sys`,
    /// `downstream` or `storage`, or a start, stop, reload or remove of one flow, of a site
    /// below, in a flow at `config`; a flow at `config` reaches below.
    #[test]
    fn targets_below_follow_adr_0075() {
        let below = ["d".to_owned(), "p".to_owned()];
        let check = |targets: &[(&str, &str)], maxperm: &str| {
            let def = def::parse(&below_def(targets, maxperm)).unwrap();
            check_below(&def, "s", &below)
        };
        // accepted: actions of sys and downstream of sites below, with own-site targets beside
        check(&[("wy/d/sys/links", "install")], "config").unwrap();
        check(&[("wy/d/sys", "get_permissions")], "config").unwrap();
        check(&[("wy/p/downstream/modbus/plc1", "edit")], "config").unwrap();
        check(
            &[("wy/d/sys/links", "install"), ("downstream/mock/p0", "")],
            "config",
        )
        .unwrap();
        // a write flow on its own site, as before
        check(&[("downstream/mock/p0", "")], "write").unwrap();
        let said = |targets: &[(&str, &str)], maxperm: &str| {
            check(targets, maxperm).unwrap_err().to_string()
        };
        // a target below needs a config flow
        assert!(said(&[("wy/d/sys/links", "install")], "write")
            .contains("needs permissions.maxperm config"));
        // only a site below; never the own site at config
        assert!(said(&[("wy/x/sys/links", "install")], "config").contains("not a site below"));
        assert!(said(&[("wy/s/sys/links", "install")], "config")
            .contains("config only for actions on sites below"));
        assert!(said(&[("downstream/mock/p0", "")], "config")
            .contains("config only for actions on sites below"));
        // amendment 2026-12-23: a set of one node of sys, downstream or storage below
        for path in [
            "wy/d/downstream/mock/p0",
            "wy/d/storage/x",
            "wy/p/sys/allow_all_links",
        ] {
            check(&[(path, "")], "config").unwrap();
        }
        assert!(said(&[("wy/d/downstream/mock/p0", "")], "write")
            .contains("needs permissions.maxperm config"));
        assert!(said(&[("wy/d/dataflows/f", "")], "config").contains("only deploys a flow"));
        // only an exact action or set of sys, downstream or storage: no other section, no
        // pattern, no set of a section itself
        for t in [
            ("wy/d/downstream", ""),
            ("wy/d/upstream/s", ""),
            ("wy/d/downstream/*", ""),
            ("wy/d/upstream/s", "remove"),
            ("wy/d/pub/m", "edit"),
            ("wy/d/sys/*", "install"),
            ("wy/d/sys/**", "install"),
            ("wy/d/storage/**", "publish"),
        ] {
            assert!(
                said(&[t], "config").contains("only an action or a set of sys, downstream"),
                "{t:?}"
            );
        }
        // amendment 2026-12-21: any action of storage below, and start, stop, reload or remove
        // of one flow below
        check(&[("wy/d/storage", "publish")], "config").unwrap();
        check(&[("wy/p/storage/plant/limits", "delete")], "config").unwrap();
        for a in ["start", "stop", "reload", "remove"] {
            check(&[("wy/d/dataflows/f", a)], "config").unwrap();
        }
        // amendment 2026-12-23: a deploy below; nothing else of the root, no rollback, no
        // trigger, no library
        // (the flow it carries is checked by `who_places_a_flow_below_holds_what_it_does`)
        action_below("wy/d/dataflows/~act/deploy", "d").unwrap();
        for (path, action) in [
            ("wy/d/dataflows/f", "deploy"),
            ("wy/d/dataflows", "put_artifact"),
            ("wy/d/dataflows", "put_block"),
            ("wy/d/dataflows", "remove_block"),
            ("wy/d/dataflows", "start"),
            ("wy/d/dataflows/f", "rollback"),
            ("wy/d/dataflows/f", "trigger"),
            ("wy/d/dataflows/f", "watch"),
            ("wy/d/dataflows/f/nodes/n", "start"),
        ] {
            assert!(
                said(&[(path, action)], "config").contains("only deploys a flow"),
                "{path} {action}"
            );
        }
        // the own site stays out of config in every section
        for path in ["wy/s/storage", "wy/s/dataflows/f"] {
            assert!(said(&[(path, "remove")], "config")
                .contains("config only for actions on sites below"));
        }
        // and a target below in the new sections still needs a config flow on a site below
        assert!(said(&[("wy/d/storage", "publish")], "write")
            .contains("needs permissions.maxperm config"));
        assert!(said(&[("wy/x/dataflows/f", "stop")], "config").contains("not a site below"));
    }

    /// ADR 0075, amendment 2026-12-23: what a flow of an upstream site may deploy here.
    #[test]
    fn a_flow_from_above_deploys_a_flow_of_this_site_only() {
        let m = |e: &[(&str, Value)]| {
            Value::Map(
                e.iter()
                    .map(|(k, v)| ((*k).to_owned(), v.clone()))
                    .collect(),
            )
        };
        let with = |source: &str, target: &str, maxperm: &str| {
            m(&[
                ("id", Value::from("f")),
                ("permissions", m(&[("maxperm", Value::from(maxperm))])),
                (
                    "nodes",
                    m(&[
                        (
                            "a",
                            m(&[
                                ("type", Value::from("subscribe")),
                                ("key", Value::from(source)),
                            ]),
                        ),
                        (
                            "b",
                            m(&[("type", Value::from("set")), ("path", Value::from(target))]),
                        ),
                    ]),
                ),
            ])
        };
        deploys_from_above(
            &with("downstream/mock/p0", "downstream/mock/p1", "write"),
            "s",
        )
        .unwrap();
        deploys_from_above(&with("wy/s/storage/a", "wy/s/storage/b", "write"), "s").unwrap();
        for (source, target, maxperm, why) in [
            (
                "downstream/mock/p0",
                "wy/d/downstream/mock/p1",
                "config",
                "stays at write",
            ),
            (
                "downstream/mock/p0",
                "wy/d/downstream/mock/p1",
                "write",
                "commands exact keys",
            ),
            (
                "downstream/mock/p0",
                "sys/links/mock",
                "write",
                "commands exact keys",
            ),
            (
                "downstream/mock/p0",
                "dataflows/g",
                "write",
                "commands exact keys",
            ),
            (
                "downstream/mock/p0",
                "downstream/mock/*",
                "write",
                "commands exact keys",
            ),
            (
                "wy/d/downstream/mock/p0",
                "downstream/mock/p1",
                "write",
                "reads this site",
            ),
            (
                "sys/audit/x",
                "downstream/mock/p1",
                "write",
                "reads this site",
            ),
        ] {
            let e = deploys_from_above(&with(source, target, maxperm), "s").unwrap_err();
            assert_eq!(e.status, Status::PermissionDenied, "{source} {target}");
            assert!(e.message.contains(why), "{source} {target}: {}", e.message);
        }
    }
}
