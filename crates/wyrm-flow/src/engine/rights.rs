use super::reach::{placed_by, FlowActionBelow, Placed, DEPLOY};
use super::*;

/// Whether the caller is a flow of an upstream site (ADR 0075): by the key that signed its
/// token, not by what the token says. That is a key this engine trusts only within its limits
/// and only for the subjects of flows ([`wyrm_link_sdk::Subject::flows`], as
/// `Control::upstream_flow_trust` gives the flow keys from above; the SDK refuses a token of
/// such a key with another `sub` before this runs). And a limited signer that names a flow is
/// taken at its word: the name only ever narrows.
pub(super) fn flow_from_above(who: &Caller) -> bool {
    use wyrm_link_sdk::auth::FLOW_PREFIX;
    who.signer.as_ref().is_some_and(|signer| {
        signer.bound_to(FLOW_PREFIX)
            || who
                .claims
                .as_ref()
                .is_some_and(|c| c.sub.starts_with(FLOW_PREFIX))
    })
}

/// Whether a caller of this engine may run `action` on `path` (ADR 0075, amendments
/// 2026-12-21 and 2026-12-23): a flow of an upstream site deploys a flow
/// ([`deploys_from_above`] says which) and starts, stops, reloads or removes one; every other
/// caller as its level says. A flow token never carries a person's `auth`, so a rollback or a
/// trigger from it would be refused further on all the same; this says so first, and keeps it
/// from the library and the artifacts as well.
pub(super) fn flow_from_above_may(path: &str, action: &str, who: &Caller) -> Result<(), LinkError> {
    let may = if path.is_empty() {
        action == DEPLOY
    } else {
        FlowActionBelow::from_name(action).is_some()
    };
    if !flow_from_above(who) || may {
        return Ok(());
    }
    Err(LinkError::new(
        Status::PermissionDenied,
        format!(
            "{path}/~act/{action}: a flow of an upstream site only deploys, starts, stops, \
             reloads or removes a flow here (ADR 0075)"
        ),
    ))
}

/// The key of an agent link reads the flows of its prefixes (ADR 0049, amendment 3). On the
/// engine itself it runs the two actions a proposal needs and no other: a prefix that holds
/// the whole section would else reach the library (`get_block`, `list_blocks`) and `preview`,
/// which runs a draft in this engine. The signer says who calls, as for a flow from above.
pub(super) fn agent_may(path: &str, action: &str, who: &Caller) -> Result<(), LinkError> {
    use wyrm_link_sdk::agent::{EngineAction, SUBJECT_PREFIX};
    let agent = who
        .signer
        .as_ref()
        .is_some_and(|signer| signer.bound_to(SUBJECT_PREFIX));
    if !agent || !path.is_empty() || EngineAction::from_name(action).is_some() {
        return Ok(());
    }
    Err(LinkError::new(
        Status::PermissionDenied,
        format!("~act/{action}: an agent link checks a definition and reads the block types here"),
    ))
}

/// Whoever deploys or triggers a flow that places flows below (`role`) holds what each placed
/// flow reads and commands there ([`Placed::needs`]), by its `auth` read for that site
/// ([`auth_holds`]). Without it a right to deploy flows below would become a right to write
/// every device there: the engine below asks no proofs of a flow from above.
pub fn holds_placed(def: &FlowDef, who: &Caller, site: &str, role: &str) -> Result<(), LinkError> {
    let all = placed(def, site).map_err(|e| LinkError::invalid_parameter(e.to_string()))?;
    all.iter().try_for_each(|p| holds_one(p, who, site, role))
}

/// [`holds_placed`] for one placed flow.
fn holds_one(p: &Placed, who: &Caller, site: &str, role: &str) -> Result<(), LinkError> {
    let denied = |m: String| LinkError::new(Status::PermissionDenied, m);
    let Some(auth) = who.claims.as_ref().and_then(|c| c.auth.as_ref()) else {
        return Err(denied(format!(
            "a flow that deploys a flow below needs the rights of {role}: a token with `auth` \
             (spec 04)"
        )));
    };
    for (key, level) in p.needs() {
        if zenoh::key_expr::keyexpr::new(&key).is_err() {
            continue; // the compiler of the placed flow reports it
        }
        if !auth_holds(auth, &key, level, site) {
            return Err(denied(format!(
                "{key}: {role} does not hold {} on it, and the flow placed on {} would",
                level.name(),
                p.on
            )));
        }
    }
    Ok(())
}

/// A flow's tokens, one source per site its targets are on ([`State::client_for`]): a key of
/// another site gets none.
pub(super) struct FlowTokens(pub(super) BTreeMap<String, SigningTokens>);

impl wyrm_client::TokenSource for FlowTokens {
    fn token(&self, key: &str) -> Option<Vec<u8>> {
        self.0.get(site_of(key)?)?.token(key)
    }
}

/// A deploying caller may not give a flow more than it holds: `maxperm` is
/// capped by the caller's effective permission. (Requester tokens are scoped
/// to the request key, so they cannot prove rights on the flow's targets;
/// the flow token itself covers only the declared targets.)
pub(super) fn caller_covers(raw: &Value, who: &Caller) -> Result<(), LinkError> {
    let Ok(def) = def::parse(raw) else {
        return Ok(()); // the compiler reports it
    };
    if def.maxperm > who.perm {
        return Err(LinkError::new(
            Status::PermissionDenied,
            format!(
                "permissions.maxperm {} exceeds the deployer's {}",
                def.maxperm.name(),
                who.perm.name()
            ),
        ));
    }
    Ok(())
}

/// The deployer may read every source of the flow: the engine reads through the broker's own
/// session, so a source is checked against the deployer's rights (the token's `auth`, spec 04)
/// when it is deployed. The first grant that touches the key decides, and it must cover all of
/// a pattern: a deny grant on a part is never skipped (security review FLOW-1). A flow keeps
/// running after its deployer loses rights (ADR 0008).
pub(super) fn reads_sources(raw: &Value, who: &Caller, site: &str) -> Result<(), LinkError> {
    let Ok(def) = def::parse(raw) else {
        return Ok(()); // the compiler reports it
    };
    reads_sources_of(&def, who, site, "the deployer")
}

/// [`reads_sources`] on a parsed definition, for `role` (`the deployer`, `the caller`): the
/// error names the first source `role` may not read. `watch` and `ports` check it too: the
/// values of a flow come from its sources (ADR 0038 §3).
fn reads_sources_of(def: &FlowDef, who: &Caller, site: &str, role: &str) -> Result<(), LinkError> {
    use zenoh::key_expr::keyexpr;
    let denied = |m: String| LinkError::new(Status::PermissionDenied, m);
    for r in crate::scope::reads(def) {
        // a scope is read as a whole: a key from the port may be any key inside it
        let full = crate::scope::full_key(site, &r.key);
        // a key outside what a flow reads is refused by the compiler, with its reason
        if !crate::scope::readable(site, &full) {
            continue;
        }
        let Some(auth) = who.claims.as_ref().and_then(|c| c.auth.as_ref()) else {
            return Err(denied(format!(
                "a flow with sources needs the rights of {role}: a token with `auth` (spec 04)"
            )));
        };
        if keyexpr::new(&full).is_err() {
            continue; // the compiler reports it
        }
        from_this_site(who, &full, site)?;
        if !reads_at(auth, &full, site) {
            return Err(denied(format!("{full}: {role} may not read it")));
        }
        // `list_children` shows a row for every child (its name, type, unit, …): the children
        // are read as a whole, so a child that is denied refuses it (security review
        // 2026-11-10). A reader of the node alone learns nothing about what is below it.
        if r.children {
            let below = crate::scope::children_of(&full);
            if !below.as_deref().is_some_and(|b| reads_at(auth, b, site)) {
                return Err(denied(format!(
                    "{full}/*: {role} may not read the children it lists"
                )));
            }
        }
    }
    Ok(())
}

/// Whether `auth` gives read on all of `full` (a key, or a scope's key expression). The
/// grants are taken in order, as a responder takes them (the first that matches a key decides
/// for that key): a grant below `read` that touches `full` refuses it, a read grant that
/// covers all of it accepts it, and a read grant that covers a part leaves the rest to the
/// grants after it. So a deny grant on a part is never skipped (security review FLOW-1), and
/// every key inside `full` is one the caller reads. For one concrete key this is the first
/// grant that matches it.
#[cfg(test)]
fn reads_key(auth: &[Grant], full: &str) -> bool {
    holds_key(auth, full, Perm::Read)
}

/// Whether `auth` lets its holder read all of `full`, a key or a scope of this site or of a
/// site below ([`auth_holds`]): at `read`, and at `config` on `sys` of a site below
/// ([`crate::scope::read_level`]).
fn reads_at(auth: &[Grant], full: &str, site: &str) -> bool {
    auth_holds(auth, full, crate::scope::read_level(full), site)
}

/// A key of a site below is reached through a flow only by a caller of this site (its admin
/// key or its gateway): the grants of a caller from an upstream site (a limited key signed its
/// token) name this site, and they are not read for the sites below it. The proofs of a
/// deploy follow the same rule ([`proves_targets`]).
fn from_this_site(who: &Caller, full: &str, site: &str) -> Result<(), LinkError> {
    if who.signer.is_some() && site_of(full).is_some_and(|d| d != site) {
        return Err(LinkError::new(
            Status::PermissionDenied,
            format!(
                "{full}: a site below is reached only by a caller of this site, by its admin \
                 key or its gateway (ADR 0075)"
            ),
        ));
    }
    Ok(())
}

/// [`holds_key`] for a key of this site or of a site below: a caller's `auth` names this
/// site's keys (`wy/<site>/…`), and on a site below they read as the gateway mints a user's
/// tokens there ([`wyrm_core::ptok::grant_for_site`], ADR 0018): `wy/<site>/…` becomes
/// `wy/<d>/…`, `wy/**` stays (ADR 0075).
pub(super) fn auth_holds(auth: &[Grant], full: &str, need: Perm, site: &str) -> bool {
    match site_of(full) {
        Some(d) if d != site => {
            let there: Vec<Grant> = auth
                .iter()
                .map(|g| Grant {
                    k: wyrm_core::ptok::grant_for_site(&g.k, site, d),
                    p: g.p,
                })
                .collect();
            holds_key(&there, full, need)
        }
        _ => holds_key(auth, full, need),
    }
}

/// [`reads_key`] for any level: `auth` gives `need` on all of `full`.
fn holds_key(auth: &[Grant], full: &str, need: Perm) -> bool {
    use zenoh::key_expr::keyexpr;
    let Ok(target) = keyexpr::new(full) else {
        return false;
    };
    for g in auth {
        let Ok(k) = keyexpr::new(&g.k) else {
            continue;
        };
        if !k.intersects(target) {
            continue;
        }
        if g.p < need {
            return false;
        }
        if k.includes(target) {
            return true;
        }
    }
    false
}

/// `watch` and `ports` (ADR 0038 §3): the caller reads every source and every command target
/// of the flow. A flow's values come from its sources, and an `invoke` node's output carries
/// its target's answer, a `set` node's input what it writes there. The error names the first
/// key the caller may not read (a target as its node key, without `~act/<a>` or `~set`).
pub(super) fn reads_flow(def: &FlowDef, who: &Caller, site: &str) -> Result<(), LinkError> {
    reads_sources_of(def, who, site, "the caller")?;
    for t in targets(def, site) {
        let node = t
            .rsplit_once("/~act/")
            .map(|(n, _)| n)
            .or_else(|| t.strip_suffix("/~set"))
            .unwrap_or(&t);
        let Some(auth) = who.claims.as_ref().and_then(|c| c.auth.as_ref()) else {
            return Err(LinkError::new(
                Status::PermissionDenied,
                "a flow with command targets needs the rights of the caller: a token with \
                 `auth` (spec 04)",
            ));
        };
        // at the level a source there asks (`config` on `sys` of a site below), and a site
        // below only for a caller of this site, as its sources
        from_this_site(who, node, site)?;
        if !reads_at(auth, node, site) {
            return Err(LinkError::new(
                Status::PermissionDenied,
                format!("{node}: the caller may not read it"),
            ));
        }
    }
    Ok(())
}

/// `trigger` (ADR 0040 §2): the caller itself may do what the block does, on the block's
/// target (`…/~act/<a>`, `…/~set`), by its `auth` (spec 04). The level is the one the deploy
/// asked of the deployer's proof ([`proves_targets`], [`target_level`]): `write` on this
/// site, `config` on a site below, where the caller's grants read as [`auth_holds`] says. A
/// caller with less could otherwise run through the flow what it may not run itself. The
/// flow's own token only says that its deployer could.
fn triggers(n: &def::NodeDef, who: &Caller, site: &str) -> Result<(), LinkError> {
    let denied = |m: String| LinkError::new(Status::PermissionDenied, m);
    // a reader (ADR 0044 §4): the caller reads what it reads, its key and its scope as a
    // whole (and the children `list_children` lists), as a watcher of the flow must
    if crate::nodes::is_reader(&n.ty) {
        let Some(auth) = who.claims.as_ref().and_then(|c| c.auth.as_ref()) else {
            return Err(denied(
                "trigger needs the rights of the caller: a token with `auth` (spec 04)".into(),
            ));
        };
        for (field, scope) in crate::nodes::read_fields(&n.ty) {
            for param in [*field, *scope] {
                let Some(k) = crate::nodes::text_field(&n.cfg, param) else {
                    continue;
                };
                let full = crate::scope::full_key(site, &k);
                from_this_site(who, &full, site)?;
                if !reads_at(auth, &full, site) {
                    return Err(denied(format!("{full}: the caller may not read it")));
                }
                if n.ty == "list_children" {
                    let below = crate::scope::children_of(&full);
                    if !below.as_deref().is_some_and(|b| reads_at(auth, b, site)) {
                        return Err(denied(format!(
                            "{full}/*: the caller may not read the children it lists"
                        )));
                    }
                }
            }
        }
        return Ok(());
    }
    let Some(target) = crate::nodes::command_target(&n.ty, &n.cfg) else {
        return Ok(());
    };
    let full = crate::scope::full_key(site, &target);
    let Some(auth) = who.claims.as_ref().and_then(|c| c.auth.as_ref()) else {
        return Err(denied(
            "trigger needs the rights of the caller: a token with `auth` (spec 04)".into(),
        ));
    };
    from_this_site(who, &full, site)?;
    let needed = target_level(&full, site);
    if !auth_holds(auth, &full, needed, site) {
        return Err(denied(format!(
            "{full}: the caller does not hold {} on it",
            needed.name()
        )));
    }
    // a deploy below: the caller holds what the placed flow does there, as its deployer did
    if let Some(Ok(p)) = placed_by(n, site) {
        holds_one(&p, who, site, "the caller")?;
    }
    Ok(())
}

/// `trigger` of the node `id` of `def`: the caller may do what the node does ([`triggers`]),
/// and what every command block downstream of it does. A trigger starts a run that flows on
/// along the edges: a reader's value (or a command's answer) can reach a `set` or an `invoke`
/// and run it, so the caller needs that block's own level on its target too (security review
/// 2026-11-11). The walk follows every edge, transitively; the instances of custom blocks are
/// already inlined in `def` (`<instance>/<inner>`). With no command downstream, a reader needs
/// read alone. A reference is an edge too (ADR 0077 §2): a block that reports into a step
/// reaches what the step's and its run's outputs feed, a table editor what its table feeds.
pub fn trigger_rights(def: &FlowDef, id: &str, who: &Caller, site: &str) -> Result<(), LinkError> {
    let n = def
        .nodes
        .get(id)
        .ok_or_else(|| LinkError::invalid_parameter(format!("node: {id} is not a node")))?;
    triggers(n, who, site)?;
    // the links of the cycle check: the edges and what the references add, by node
    let links: Vec<(String, String)> = crate::progress::cycle_links(def)
        .into_iter()
        .map(|(from, to)| {
            (
                crate::progress::shown(&from).to_owned(),
                crate::progress::shown(&to).to_owned(),
            )
        })
        .collect();
    let mut seen: std::collections::BTreeSet<&str> = std::collections::BTreeSet::from([id]);
    let mut todo: Vec<&str> = vec![id];
    while let Some(at) = todo.pop() {
        // a repeat runs its block's nodes for every row (ADR 0076 §1): its model is downstream
        let model = def
            .repeats
            .get(at)
            .into_iter()
            .flat_map(|r| r.nodes.iter())
            .filter_map(|n| def.nodes.get_key_value(&format!("{at}/{n}")))
            .map(|(k, _)| k.as_str());
        let wired = links
            .iter()
            .filter(|(from, _)| from == at)
            .map(|(_, to)| to.as_str());
        for next in wired.chain(model).collect::<Vec<_>>() {
            if !seen.insert(next) {
                continue;
            }
            if let Some(d) = def.nodes.get(next) {
                if crate::nodes::command_target(&d.ty, &d.cfg).is_some() {
                    triggers(d, who, site).map_err(|err| {
                        LinkError::new(
                            err.status,
                            format!("{next} (downstream of {id}): {}", err.message),
                        )
                    })?;
                }
            }
            todo.push(next);
        }
    }
    Ok(())
}

/// Who deploys a definition, as it is kept with it: the subject ([`deployer`]) and, for a flow
/// with config targets on sites below, the key of this site that signed its proofs there.
pub(super) struct Deployer {
    pub(super) by: Option<String>,
    pub(super) key: Option<VerifyingKey>,
}

/// The deployer's subject: the token-bound `origin`, else the token subject.
pub(super) fn deployer(who: &Caller) -> Option<String> {
    who.origin
        .clone()
        .or_else(|| who.claims.as_ref().map(|c| c.sub.clone()))
}

/// The deployer proves rights on every command target: the flow key is
/// trusted by links, so without this a `config` right on `dataflows/**` would
/// become a `write` right on every device.
///
/// A target on this site: an exact key under `downstream/` or `storage/`, a proof of this
/// site with the deployer's subject at `write`. A target on a site below (ADR 0075): a proof
/// for that site (claim `site`) at `config`, signed by a key of this site (an admin key or
/// the gateway's), whose subject is the deployer's (`sub`) or the one this site's gateway gives
/// the deployer there (`<sub>@<this site>`); a deployer whose own token came from above (a
/// limited key) proves nothing below. Returns the key that signed the proofs below, which the
/// re-check of each config command names ([`Below::holds_config`]); all of them must be signed
/// by one key.
pub(super) fn proves_targets(
    raw: &Value,
    proofs: Option<&actions::Proofs>,
    who: &Caller,
    site: &str,
    trust: &ProofTrust<'_>,
) -> Result<Option<VerifyingKey>, LinkError> {
    let Ok(def) = def::parse(raw) else {
        return Ok(None); // the compiler reports it
    };
    // the rules of the targets below first: their refusal says why, not "no proof"
    check_below(&def, site, trust.below)
        .map_err(|e| LinkError::invalid_parameter(e.to_string()))?;
    let sections = [
        format!("wy/{site}/downstream/"),
        format!("wy/{site}/storage/"),
    ];
    let sub = who.claims.as_ref().map(|c| c.sub.as_str());
    let mut signer: Option<VerifyingKey> = None;
    let bound = wyrm_client::proof_binding(raw);
    // one proof per target key: two blocks with one target share it (a token is taken once)
    let unique: std::collections::BTreeSet<String> = targets(&def, site).into_iter().collect();
    for t in unique {
        let below = site_of(&t).filter(|d| *d != site);
        if below.is_none() && !own_target(&t, site) {
            return Err(LinkError::invalid_parameter(format!(
                "{t}: command targets must be exact keys under {} or {}",
                sections[0], sections[1]
            )));
        }
        let denied = |why: &str| LinkError::new(Status::PermissionDenied, format!("{t}: {why}"));
        let Some(tok) = proofs.and_then(|p| p.get(&t)) else {
            return Err(denied("no proof of the deployer's rights"));
        };
        let ke = zenoh::key_expr::keyexpr::new(&t).map_err(|_| denied("bad key"))?;
        let now = now_us() / 1_000_000;
        let needed = target_level(&t, site);
        let Some(d) = below else {
            let (claims, perm) = trust
                .verifier
                .verify(tok, ke, None, now)
                .map_err(|_| denied("proof rejected"))?;
            for_this_def(&claims, &bound).map_err(denied)?;
            if sub != Some(claims.sub.as_str()) || perm < needed {
                return Err(denied(&format!(
                    "proof does not give the deployer {}",
                    needed.name()
                )));
            }
            continue;
        };
        if who.signer.is_some() {
            return Err(denied(
                "config on a site below: only a deployer of this site, by its admin key or its \
                 gateway (ADR 0075)",
            ));
        }
        let (claims, perm, scopes) = trust
            .verifier
            .verify_on_site(tok, ke, d, now)
            .map_err(|e| denied(&format!("proof rejected: {}", e.reason())))?;
        for_this_def(&claims, &bound).map_err(denied)?;
        let same = sub.is_some_and(|s| claims.sub == s || claims.sub == format!("{s}@{site}"));
        if scopes.is_some() || !same || perm < needed {
            return Err(denied(&format!(
                "proof does not give the deployer {}",
                needed.name()
            )));
        }
        let key = signed_by(tok, trust.own_keys)
            .ok_or_else(|| denied("proof not signed by a key of this site"))?;
        match signer {
            Some(k) if k != key => {
                return Err(denied("proofs for sites below signed by different keys"))
            }
            _ => signer = Some(key),
        }
    }
    Ok(signer)
}

/// What [`proves_targets`] checks proofs with: the engine's verifier, the keys of this site
/// that may sign a proof for a site below (its admin keys and the gateway's) and the sites
/// below this broker.
pub(super) struct ProofTrust<'a> {
    pub(super) verifier: &'a Verifier,
    pub(super) own_keys: &'a [VerifyingKey],
    pub(super) below: &'a [String],
}

/// A proof bound to arguments (claim `args`) proves this definition only ([`wyrm_client::proof_binding`]):
/// one bound to another definition, or to a command, is no proof here.
fn for_this_def(
    claims: &wyrm_core::ptok::PtokClaims,
    bound: &[u8; 32],
) -> Result<(), &'static str> {
    match &claims.args {
        Some(h) if h[..] != bound[..] => Err("the proof is bound to another definition"),
        _ => Ok(()),
    }
}

/// The key of `keys` whose signature `tok` carries.
fn signed_by(tok: &[u8], keys: &[VerifyingKey]) -> Option<VerifyingKey> {
    let parts = wyrm_core::ptok::split(tok)?;
    let sig = ed25519_dalek::Signature::from_bytes(parts.sig);
    keys.iter()
        .find(|k| k.verify_strict(parts.signed, &sig).is_ok())
        .copied()
}

#[cfg(test)]
mod tests {
    use super::super::reach::tests::below_def;
    use super::*;
    use wyrm_core::ptok::PtokClaims;

    fn caller(auth: Option<Vec<Grant>>) -> Caller {
        Caller {
            origin: None,
            perm: Perm::Read,
            claims: Some(PtokClaims {
                sub: "user:v".into(),
                roles: Vec::new(),
                grants: Vec::new(),
                max: Perm::Read,
                iat: 0,
                exp: 0,
                jti: [0; 16],
                site: "s".into(),
                auth,
                args: None,
            }),
            signer: None,
        }
    }

    /// ADR 0075, amendments 2026-12-21 and 2026-12-23: a flow of an upstream site (a `flow:`
    /// subject whose token a limited key signed) runs only `deploy` and `start`, `stop`,
    /// `reload` and `remove` of a flow here; a person, the gateway or an admin key as their
    /// level says.
    #[test]
    fn flows_from_above_only_start_stop_reload_remove() {
        let flow = deployer_caller("flow:fleet@top", true);
        for a in ["start", "stop", "reload", "remove"] {
            flow_from_above_may("f", a, &flow).unwrap();
        }
        flow_from_above_may("", "deploy", &flow).unwrap();
        assert!(flow_from_above(&flow));
        for (path, a) in [
            ("f", "deploy"),
            ("", "put_artifact"),
            ("", "put_block"),
            ("", "remove_block"),
            ("", "validate"),
            ("", "start"),
            ("f", "rollback"),
            ("f", "trigger"),
            ("f", "watch"),
            ("f", "history"),
        ] {
            let e = flow_from_above_may(path, a, &flow).unwrap_err();
            assert_eq!(e.status, Status::PermissionDenied, "{path} {a}");
        }
        // a person from above, and anyone of this site, are not held back here
        for who in [
            deployer_caller("user:u@top", true),
            deployer_caller("flow:x", false),
            deployer_caller("user:u", false),
        ] {
            flow_from_above_may("", "deploy", &who).unwrap();
            flow_from_above_may("f", "trigger", &who).unwrap();
        }
        // the signer decides, not the name: a caller whose token a flow key signed is a flow
        // whatever its subject says (the SDK refuses such a token; this holds without it)
        let mut named = deployer_caller("user:u@top", true);
        if let Some(signer) = named.signer.as_mut() {
            signer.subjects = vec![wyrm_link_sdk::Subject::flows()];
        }
        assert!(flow_from_above(&named));
        for (path, a) in [("", "rollback"), ("", "put_block"), ("f", "trigger")] {
            let e = flow_from_above_may(path, a, &named).unwrap_err();
            assert_eq!(e.status, Status::PermissionDenied, "{path} {a}");
        }
        flow_from_above_may("f", "stop", &named).unwrap();
        // a key bound to other subjects (the gateway's users) is no flow
        if let Some(signer) = named.signer.as_mut() {
            signer.subjects = vec![wyrm_link_sdk::Subject::users()];
        }
        assert!(!flow_from_above(&named));
        flow_from_above_may("", "put_block", &named).unwrap();
    }

    /// ADR 0075, amendment 2026-12-21: what keeps a flow from above from giving a flow here
    /// rights its own proofs would not: a caller whose token a limited key signed (as a flow
    /// key from above is trusted on `dataflows`) and that carries no `auth` proves no command
    /// target here with its own token and reads no source; and its key is no proof key, so a
    /// proof it signs is rejected.
    #[test]
    fn a_limited_caller_without_auth_proves_no_target_here() {
        use wyrm_client::TokenSource as _;
        let flow_key = SigningKey::from_bytes(&[41; 32]);
        let admin = SigningKey::from_bytes(&[42; 32]);
        // the engine checks proofs with its admin keys and its proof keys (`upstream_trust`);
        // a flow key from above is in neither: the SDK trusts it on requests only
        let verifier = Verifier::new(vec![admin.verifying_key()], "s");
        let trust = ProofTrust {
            verifier: &verifier,
            own_keys: &[admin.verifying_key()],
            below: &[],
        };
        let target = "wy/s/downstream/mock/p0/~act/edit";
        let def = below_def(&[("downstream/mock/p0", "edit")], "write");
        let who = deployer_caller("flow:fleet@top", true);
        // no proofs at all
        let e = proves_targets(&def, None, &who, "s", &trust).unwrap_err();
        assert_eq!(e.status, Status::PermissionDenied);
        // a proof the flow key signs for the target: not a key the proofs are checked with
        let tok = SigningTokens::new(flow_key, "s")
            .subject("flow:fleet@top")
            .max(Perm::Config)
            .grants(vec![Grant {
                k: target.into(),
                p: Perm::Config,
            }])
            .token(target)
            .unwrap();
        let proofs = proof_args(&[(target, tok)]);
        let e = proves_targets(&def, Some(&proofs), &who, "s", &trust).unwrap_err();
        assert_eq!(e.status, Status::PermissionDenied);
        // and a flow with a source needs the caller's `auth`, which a flow token never has
        let Value::Map(mut m) = below_def(&[], "read") else {
            panic!("a map")
        };
        let src = Value::Map(BTreeMap::from([
            ("type".to_owned(), Value::from("subscribe")),
            ("key".to_owned(), Value::from("downstream/mock/p0")),
        ]));
        m.insert(
            "nodes".into(),
            Value::Map(BTreeMap::from([("src".to_owned(), src)])),
        );
        let e = reads_sources(&Value::Map(m), &who, "s").unwrap_err();
        assert_eq!(e.status, Status::PermissionDenied);
    }

    fn proof_args(proofs: &[(&str, Vec<u8>)]) -> actions::Proofs {
        actions::Proofs(
            proofs
                .iter()
                .map(|(k, t)| ((*k).to_owned(), t.clone()))
                .collect(),
        )
    }

    /// An agent's key that holds the whole section still reaches no library and no preview.
    #[test]
    fn an_agent_key_runs_two_actions_of_the_engine() {
        let key = SigningKey::from_bytes(&[9; 32]).verifying_key();
        let trusted = wyrm_link_sdk::agent::flow_key(key, "s", "agent", &["dataflows".to_owned()]);
        let mut agent = caller(None);
        agent.perm = Perm::Read;
        agent.signer = trusted.map(|k| wyrm_link_sdk::auth::Signer {
            scopes: k.scopes.into_iter().map(|s| (s, k.cap)).collect(),
            subjects: vec![k.subject],
        });
        assert!(agent.signer.is_some());
        for a in ["validate", "node_types"] {
            agent_may("", a, &agent).unwrap();
        }
        for a in [
            "preview",
            "get_block",
            "list_blocks",
            "put_block",
            "deploy",
            "put_artifact",
        ] {
            let e = agent_may("", a, &agent).unwrap_err();
            assert_eq!(e.status, Status::PermissionDenied, "{a}");
        }
        // a flow of its prefixes is read as its level says
        agent_may("f", "ports", &agent).unwrap();
        // and nobody else is held back here
        agent_may("", "preview", &deployer_caller("user:u", false)).unwrap();
        agent_may("", "preview", &deployer_caller("user:u@top", true)).unwrap();
    }

    fn deployer_caller(sub: &str, from_above: bool) -> Caller {
        let mut c = caller(None);
        if let Some(claims) = c.claims.as_mut() {
            claims.sub = sub.into();
        }
        c.perm = Perm::Config;
        if from_above {
            c.signer = Some(vec![("wy/s/dataflows".into(), Perm::Config)].into());
        }
        c
    }

    /// ADR 0075 §4: a proof for a target below is a token of that site, at config, signed by a
    /// key of this site, with the deployer's subject or the one this site's gateway gives it
    /// there (`<sub>@<site>`); the key that signed it is kept for the re-check.
    #[test]
    fn proofs_for_sites_below() {
        use wyrm_client::TokenSource as _;
        let admin = SigningKey::from_bytes(&[3; 32]);
        let gateway = SigningKey::from_bytes(&[4; 32]);
        let above = SigningKey::from_bytes(&[5; 32]);
        let own = vec![admin.verifying_key(), gateway.verifying_key()];
        // as the engine is started: this site's keys are its admin keys, an upstream's key is
        // a limited key scoped to this site's sections
        let verifier =
            Verifier::new(own.clone(), "s").with_limited(vec![wyrm_link_sdk::LimitedKey {
                key: above.verifying_key(),
                cap: Perm::Config,
                scopes: vec!["wy/s/downstream".into()],
                subject: wyrm_link_sdk::Subject::Any,
            }]);
        let below = vec!["d".to_owned()];
        let trust = ProofTrust {
            verifier: &verifier,
            own_keys: &own,
            below: &below,
        };
        let t = "wy/d/sys/links/~act/install";
        let def = below_def(&[("wy/d/sys/links", "install")], "config");
        let tok = |key: &SigningKey, site: &str, sub: &str, max: Perm| {
            SigningTokens::new(key.clone(), site)
                .subject(sub)
                .max(max)
                .grants(vec![Grant {
                    k: "wy/**".into(),
                    p: Perm::Config,
                }])
                .token(t)
                .unwrap()
        };
        // the gateway's proof for a user of this site: `user:u@s` on site d
        let user = deployer_caller("user:u", false);
        let args = proof_args(&[(t, tok(&gateway, "d", "user:u@s", Perm::Config))]);
        let key = proves_targets(&def, Some(&args), &user, "s", &trust).unwrap();
        assert_eq!(key, Some(gateway.verifying_key()));
        // an admin key's proof with the same subject
        let svc = deployer_caller("svc:wyr", false);
        let args = proof_args(&[(t, tok(&admin, "d", "svc:wyr", Perm::Config))]);
        assert_eq!(
            proves_targets(&def, Some(&args), &svc, "s", &trust).unwrap(),
            Some(admin.verifying_key())
        );
        let refused = |who: &Caller, proof: Vec<u8>| {
            let args = proof_args(&[(t, proof)]);
            proves_targets(&def, Some(&args), who, "s", &trust).unwrap_err()
        };
        // capped at write (a session the step-up did not confirm): not config
        let e = refused(&user, tok(&gateway, "d", "user:u@s", Perm::Write));
        assert_eq!(e.status, Status::PermissionDenied);
        assert!(
            e.message.contains("does not give the deployer config"),
            "{e}"
        );
        // another subject, a token of this site, a key from above
        assert!(refused(&user, tok(&gateway, "d", "user:x@s", Perm::Config))
            .message
            .contains("does not give the deployer config"));
        assert!(refused(&user, tok(&gateway, "s", "user:u", Perm::Config))
            .message
            .contains("proof rejected"));
        assert!(refused(&user, tok(&above, "d", "user:u@s", Perm::Config))
            .message
            .contains("proof rejected"));
        // a deployer whose own token came from above proves nothing below
        let up = deployer_caller("user:u@top", true);
        assert!(refused(&up, tok(&gateway, "d", "user:u@top", Perm::Config))
            .message
            .contains("only a deployer of this site"));
        // a proof bound to a definition (claim `args`) proves that one only
        let bound = |def: &Value| {
            SigningTokens::new(gateway.clone(), "d")
                .subject("user:u@s")
                .grants(vec![Grant {
                    k: "wy/**".into(),
                    p: Perm::Config,
                }])
                .max(Perm::Config)
                .bound_to(wyrm_client::proof_binding(def))
                .token(t)
                .unwrap()
        };
        let args = proof_args(&[(t, bound(&def))]);
        assert!(proves_targets(&def, Some(&args), &user, "s", &trust).is_ok());
        assert!(refused(&user, bound(&Value::Null))
            .message
            .contains("another definition"));
        // no proof at all
        let e = proves_targets(&def, Some(&proof_args(&[])), &user, "s", &trust).unwrap_err();
        assert!(e.message.contains("no proof"), "{e}");
        // a site not below: refused for that before any proof is read
        let elsewhere = below_def(&[("wy/x/sys/links", "install")], "config");
        let e = proves_targets(&elsewhere, Some(&proof_args(&[])), &user, "s", &trust).unwrap_err();
        assert_eq!(e.status, Status::InvalidParameter);
        assert!(e.message.contains("not a site below"), "{e}");
    }

    /// A fleet job: an instance of `job` (an action on `wy/{item}/sys/links`) once per item.
    fn fleet_def(items: &[&str]) -> Value {
        let m = |kv: &[(&str, Value)]| {
            Value::Map(
                kv.iter()
                    .map(|(k, v)| ((*k).to_owned(), v.clone()))
                    .collect(),
            )
        };
        let job = m(&[(
            "nodes",
            m(&[(
                "go",
                m(&[
                    ("type", Value::from("invoke")),
                    ("path", Value::from("wy/{item}/sys/links")),
                    ("action", Value::from("install")),
                ]),
            )]),
        )]);
        let list = Value::Array(items.iter().map(|i| Value::from(*i)).collect());
        m(&[
            ("id", Value::from("fleet")),
            ("blocks", m(&[("job", job)])),
            (
                "nodes",
                m(&[(
                    "j",
                    m(&[
                        ("type", Value::from("block:job")),
                        ("each", m(&[("items", list)])),
                    ]),
                )]),
            ),
            ("permissions", m(&[("maxperm", Value::from("config"))])),
        ])
    }

    /// ADR 0076 amendment 2026-12-21: each copy of a list expansion has its own target, its
    /// own step 7b check and its own proof; an item never reaches a target no proof covers.
    #[test]
    fn each_copy_is_proved_and_checked_on_its_own() {
        use wyrm_client::TokenSource as _;
        let gateway = SigningKey::from_bytes(&[4; 32]);
        let own = vec![gateway.verifying_key()];
        let verifier = Verifier::new(own.clone(), "s");
        let below = vec!["d".to_owned(), "p".to_owned()];
        let trust = ProofTrust {
            verifier: &verifier,
            own_keys: &own,
            below: &below,
        };
        let tok = |site: &str, t: &str| {
            SigningTokens::new(gateway.clone(), site)
                .subject("user:u@s")
                .max(Perm::Config)
                .grants(vec![Grant {
                    k: "wy/**".into(),
                    p: Perm::Config,
                }])
                .token(t)
                .unwrap()
        };
        let user = deployer_caller("user:u", false);
        let (td, tp) = ("wy/d/sys/links/~act/install", "wy/p/sys/links/~act/install");
        let def = fleet_def(&["d", "p"]);
        assert_eq!(command_targets(&def, "s").unwrap(), [td, tp]);
        // a proof per copy: accepted
        let args = proof_args(&[(td, tok("d", td)), (tp, tok("p", tp))]);
        assert_eq!(
            proves_targets(&def, Some(&args), &user, "s", &trust).unwrap(),
            Some(gateway.verifying_key())
        );
        // the proof of one copy is missing: refused, naming that copy's target
        let args = proof_args(&[(td, tok("d", td))]);
        let e = proves_targets(&def, Some(&args), &user, "s", &trust).unwrap_err();
        assert_eq!(e.status, Status::PermissionDenied);
        assert!(
            e.message.starts_with(tp) && e.message.contains("no proof"),
            "{e}"
        );
        // one copy's proof given for the other copy's key proves nothing there
        let args = proof_args(&[(td, tok("d", td)), (tp, tok("d", td))]);
        assert!(proves_targets(&def, Some(&args), &user, "s", &trust).is_err());
        // an item that is not a site below: step 7b refuses that copy's target
        let elsewhere = fleet_def(&["d", "x"]);
        let e = proves_targets(&elsewhere, Some(&proof_args(&[])), &user, "s", &trust).unwrap_err();
        assert_eq!(e.status, Status::InvalidParameter);
        assert!(
            e.message.contains("wy/x/sys/links/~act/install")
                && e.message.contains("not a site below"),
            "{e}"
        );
        // an item that is the own site: no config on the broker that runs the flow
        let own_site = fleet_def(&["s"]);
        let parsed = def::parse(&own_site).unwrap();
        assert!(matches!(
            check_below(&parsed, "s", &below),
            Err(def::DefError::MaxPermConfig)
        ));
        let args = proof_args(&[(
            "wy/s/sys/links/~act/install",
            tok("s", "wy/s/sys/links/~act/install"),
        )]);
        let e = proves_targets(&own_site, Some(&args), &user, "s", &trust).unwrap_err();
        assert_eq!(e.status, Status::InvalidParameter);
    }

    /// A flow's tokens carry, per target, the target's site and level (ADR 0075): `write` on
    /// its own site as `flow:<id>`, `config` below as `flow:<id>@<site>`.
    #[test]
    fn flow_tokens_name_the_site_of_each_target() {
        use wyrm_client::TokenSource as _;
        let key = SigningKey::from_bytes(&[6; 32]);
        let mut sites = BTreeMap::new();
        sites.insert(
            "s".to_owned(),
            SigningTokens::new(key.clone(), "s")
                .subject("flow:f")
                .max(Perm::Write)
                .grants(vec![Grant {
                    k: "wy/s/downstream/m/p/~set".into(),
                    p: Perm::Write,
                }]),
        );
        sites.insert(
            "d".to_owned(),
            SigningTokens::new(key, "d")
                .subject("flow:f@s")
                .max(Perm::Config)
                .grants(vec![Grant {
                    k: "wy/d/sys/links/~act/install".into(),
                    p: Perm::Config,
                }]),
        );
        let tokens = FlowTokens(sites);
        let claims = |t: Vec<u8>| -> PtokClaims {
            wyrm_core::codec::from_slice(wyrm_core::ptok::split(&t).unwrap().claims).unwrap()
        };
        let c = claims(tokens.token("wy/d/sys/links/~act/install").unwrap());
        assert_eq!((c.site.as_str(), c.sub.as_str()), ("d", "flow:f@s"));
        assert_eq!(c.grants[0].p, Perm::Config);
        let c = claims(tokens.token("wy/s/downstream/m/p/~set").unwrap());
        assert_eq!(
            (c.site.as_str(), c.sub.as_str(), c.max),
            ("s", "flow:f", Perm::Write)
        );
        assert!(tokens.token("wy/x/sys/links/~act/install").is_none());
        assert_eq!(target_level("wy/s/downstream/m/p/~set", "s"), Perm::Write);
        assert_eq!(
            target_level("wy/d/sys/links/~act/install", "s"),
            Perm::Config
        );
    }

    /// ADR 0038 §3: `watch` and `ports` name the first source the caller may not read.
    #[test]
    fn a_watcher_reads_every_source() {
        let m = |kv: &[(&str, Value)]| {
            Value::Map(
                kv.iter()
                    .map(|(k, v)| ((*k).to_owned(), v.clone()))
                    .collect(),
            )
        };
        let src = |k: &str| m(&[("type", Value::from("subscribe")), ("key", Value::from(k))]);
        let def = def::parse(&m(&[
            ("id", Value::from("f")),
            (
                "nodes",
                m(&[("a", src("downstream/l/p")), ("b", src("storage/x"))]),
            ),
        ]))
        .unwrap();
        let g = |k: &str| Grant {
            k: k.into(),
            p: Perm::Read,
        };
        let e = reads_sources_of(&def, &caller(None), "s", "the caller").unwrap_err();
        assert_eq!(e.status, Status::PermissionDenied);
        let one = caller(Some(vec![g("wy/s/downstream/**")]));
        let e = reads_sources_of(&def, &one, "s", "the caller").unwrap_err();
        assert!(
            e.message
                .contains("wy/s/storage/x: the caller may not read it"),
            "{e}"
        );
        let both = caller(Some(vec![g("wy/s/downstream/**"), g("wy/s/storage/**")]));
        reads_sources_of(&def, &both, "s", "the caller").unwrap();
        reads_flow(&def, &both, "s").unwrap();
    }

    /// Security review of ADR 0038: an `invoke` node's output carries its target's answer, so
    /// a watcher reads every command target too.
    #[test]
    fn a_watcher_reads_every_command_target() {
        let m = |kv: &[(&str, Value)]| {
            Value::Map(
                kv.iter()
                    .map(|(k, v)| ((*k).to_owned(), v.clone()))
                    .collect(),
            )
        };
        let s = |x: &str| Value::from(x);
        let def = def::parse(&m(&[
            ("id", s("f")),
            (
                "nodes",
                m(&[
                    (
                        "a",
                        m(&[("type", s("subscribe")), ("key", s("downstream/l/p"))]),
                    ),
                    (
                        "cmd",
                        m(&[
                            ("type", s("invoke")),
                            ("path", s("downstream/secret/dev")),
                            ("action", s("read_all")),
                        ]),
                    ),
                    ("w", m(&[("type", s("set")), ("path", s("storage/out"))])),
                ]),
            ),
            ("permissions", m(&[("maxperm", s("write"))])),
        ]))
        .unwrap();
        let g = |k: &str| Grant {
            k: k.into(),
            p: Perm::Read,
        };
        let sources = caller(Some(vec![g("wy/s/downstream/l/**")]));
        let e = reads_flow(&def, &sources, "s").unwrap_err();
        assert_eq!(e.status, Status::PermissionDenied);
        assert!(
            e.message
                .contains("wy/s/downstream/secret/dev: the caller may not read it"),
            "{e}"
        );
        let no_set = caller(Some(vec![
            g("wy/s/downstream/l/**"),
            g("wy/s/downstream/secret/**"),
        ]));
        let e = reads_flow(&def, &no_set, "s").unwrap_err();
        assert!(e.message.contains("wy/s/storage/out:"), "{e}");
        // a deny grant on the target comes first and decides
        let denied = caller(Some(vec![
            Grant {
                k: "wy/s/downstream/secret/**".into(),
                p: Perm::None,
            },
            g("wy/s/**"),
        ]));
        assert!(reads_flow(&def, &denied, "s").is_err());
        let all = caller(Some(vec![g("wy/s/**")]));
        reads_flow(&def, &all, "s").unwrap();
        // no `auth` at all
        assert!(reads_flow(&def, &caller(None), "s").is_err());
    }

    /// ADR 0040 §1: a scope is read whole. A deny grant on a part refuses it wherever it
    /// stands before the grant that covers it; a read grant on a part leaves the rest to the
    /// grants after it.
    #[test]
    fn a_scope_is_read_whole() {
        let g = |k: &str, p: Perm| Grant { k: k.into(), p };
        let scope = "wy/s/downstream/modbus/line1/**";
        assert!(reads_key(&[g("wy/s/downstream/**", Perm::Read)], scope));
        assert!(reads_key(&[g(scope, Perm::Read)], scope));
        // a part only
        assert!(!reads_key(
            &[g("wy/s/downstream/modbus/line1/t1", Perm::Read)],
            scope
        ));
        // a part, then the whole
        assert!(reads_key(
            &[
                g("wy/s/downstream/modbus/line1/t1", Perm::Write),
                g("wy/s/downstream/**", Perm::Read)
            ],
            scope
        ));
        // a deny on a part, before or after another part
        assert!(!reads_key(
            &[
                g("wy/s/downstream/modbus/line1/secret/**", Perm::None),
                g("wy/s/**", Perm::Read)
            ],
            scope
        ));
        assert!(!reads_key(
            &[
                g("wy/s/downstream/modbus/line1/t1", Perm::Read),
                g("wy/s/downstream/modbus/line1/secret", Perm::None),
                g("wy/s/**", Perm::Read)
            ],
            scope
        ));
        // a deny after the grant that covers it never applies
        assert!(reads_key(
            &[
                g("wy/s/**", Perm::Read),
                g("wy/s/downstream/modbus/line1/secret", Perm::None)
            ],
            scope
        ));
        assert!(!reads_key(&[], scope));
        // the deploy check names the scope
        let m = |kv: &[(&str, Value)]| {
            Value::Map(
                kv.iter()
                    .map(|(k, v)| ((*k).to_owned(), v.clone()))
                    .collect(),
            )
        };
        let def = def::parse(&m(&[
            ("id", Value::from("f")),
            (
                "nodes",
                m(&[(
                    "a",
                    m(&[
                        ("type", Value::from("subscribe")),
                        ("key", Value::from("downstream/modbus/line1/t1")),
                        ("key_scope", Value::from("downstream/modbus/line1/**")),
                    ]),
                )]),
            ),
        ]))
        .unwrap();
        let one = caller(Some(vec![g("wy/s/downstream/modbus/line1/t1", Perm::Read)]));
        let e = reads_sources_of(&def, &one, "s", "the deployer").unwrap_err();
        assert!(
            e.message
                .contains("wy/s/downstream/modbus/line1/**: the deployer may not read it"),
            "{e}"
        );
        assert!(reads_flow(&def, &one, "s").is_err());
        let all = caller(Some(vec![g("wy/s/downstream/modbus/**", Perm::Read)]));
        reads_sources_of(&def, &all, "s", "the deployer").unwrap();
        reads_flow(&def, &all, "s").unwrap();
        // the compiler's site check covers a scope
        let bad = def::parse(&m(&[
            ("id", Value::from("f")),
            (
                "nodes",
                m(&[(
                    "a",
                    m(&[
                        ("type", Value::from("subscribe")),
                        ("key_scope", Value::from("wy/*/downstream/**")),
                    ]),
                )]),
            ),
        ]))
        .unwrap();
        let e = check_sources(&bad, "s", &[]).unwrap_err();
        assert!(e.to_string().contains("nodes.a.key_scope"), "{e}");
    }

    /// ADR 0075, amendment 2026-12-23: a flow reads `downstream`, `dataflows`, `storage` and
    /// `sys` of a site below its broker, by a key or a scope; its deployer and every watcher
    /// hold read there as the gateway writes their grants for that site, and `config` on `sys`.
    #[test]
    fn sources_below_follow_adr_0075() {
        let m = |e: &[(&str, Value)]| {
            Value::Map(
                e.iter()
                    .map(|(k, v)| ((*k).to_owned(), v.clone()))
                    .collect(),
            )
        };
        let flow = |ty: &str, field: &str, key: &str| {
            def::parse(&m(&[
                ("id", Value::from("f")),
                (
                    "nodes",
                    m(&[(
                        "a",
                        m(&[("type", Value::from(ty)), (field, Value::from(key))]),
                    )]),
                ),
            ]))
            .unwrap()
        };
        let below = ["d".to_owned()];
        for (ty, field, key) in [
            ("subscribe", "key", "wy/d/downstream/mock/p0"),
            ("subscribe", "key_scope", "wy/d/downstream/mock/**"),
            ("load_value", "key", "wy/d/storage/limits/high"),
            ("get_node", "key", "wy/d/sys/links/mock"),
            ("list_children", "path", "wy/d/sys/links"),
            ("load_history", "key", "wy/d/dataflows/f/nodes/n"),
        ] {
            check_sources(&flow(ty, field, key), "s", &below).unwrap();
        }
        // a scope in `sys` of a site below passes the node's own check too (the compiler),
        // and one in the flow's own `sys` is still refused for the site it runs on
        let scoped = |scope: &str| {
            m(&[
                ("id", Value::from("f")),
                (
                    "nodes",
                    m(&[(
                        "a",
                        m(&[
                            ("type", Value::from("subscribe")),
                            ("key_scope", Value::from(scope)),
                        ]),
                    )]),
                ),
            ])
        };
        let (def, _) = def::compile(&scoped("wy/d/sys/links/*")).unwrap();
        check_sources(&def, "s", &below).unwrap();
        let own = match def::compile(&scoped("wy/s/sys/links/*")) {
            Ok((def, _)) => check_sources(&def, "s", &below).unwrap_err().to_string(),
            Err(e) => e.to_string(),
        };
        assert!(own.contains("wy/s/sys/links/*"), "{own}");
        // a watcher of a flow that commands `sys` below reads it as a source there: config
        let cmd = def::parse(&below_def(&[("wy/d/sys", "get_permissions")], "config")).unwrap();
        let g = |k: &str, p: Perm| Grant { k: k.into(), p };
        let e = reads_flow(&cmd, &caller(Some(vec![g("wy/**", Perm::Read)])), "s").unwrap_err();
        assert_eq!(e.status, Status::PermissionDenied);
        let mut admin = caller(Some(vec![g("wy/**", Perm::Config)]));
        reads_flow(&cmd, &admin, "s").unwrap();
        admin.signer = Some(vec![("wy/s".into(), Perm::Config)].into());
        assert!(reads_flow(&cmd, &admin, "s").is_err());
        let said = |ty: &str, field: &str, key: &str| {
            check_sources(&flow(ty, field, key), "s", &below)
                .unwrap_err()
                .to_string()
        };
        // a site that is not below, and what no flow reads on any site
        assert!(said("subscribe", "key", "wy/x/downstream/mock/p0").contains("a site below"));
        assert!(said("subscribe", "key_scope", "wy/x/sys/**").contains("a site below"));
        for key in [
            "wy/d/upstream/s",
            "wy/d/pub/m",
            "wy/s/sys/links",
            "sys/audit/x",
        ] {
            assert!(said("subscribe", "key", key).contains(", not wy/"), "{key}");
        }
        assert!(said("subscribe", "key_scope", "wy/*/downstream/**").contains("key_scope"));

        // the deployer's rights: its grants name this site, and read there as for `d`
        let g = |k: &str, p: Perm| Grant { k: k.into(), p };
        let low = flow("subscribe", "key_scope", "wy/d/downstream/mock/**");
        let reads = caller(Some(vec![g("wy/s/downstream/**", Perm::Read)]));
        reads_sources_of(&low, &reads, "s", "the deployer").unwrap();
        reads_flow(&low, &reads, "s").unwrap();
        let other = caller(Some(vec![g("wy/s/storage/**", Perm::Read)]));
        assert!(reads_sources_of(&low, &other, "s", "the deployer").is_err());
        assert!(reads_sources_of(&low, &caller(None), "s", "the deployer").is_err());
        // `sys` below: `config`, not read
        let sys = flow("list_children", "path", "wy/d/sys/links");
        let reader = caller(Some(vec![g("wy/**", Perm::Read)]));
        let e = reads_sources_of(&sys, &reader, "s", "the deployer").unwrap_err();
        assert_eq!(e.status, Status::PermissionDenied);
        let admin = caller(Some(vec![g("wy/**", Perm::Config)]));
        reads_sources_of(&sys, &admin, "s", "the deployer").unwrap();
        // a trigger of a reader asks the same of its caller
        let n = &sys.nodes["a"];
        assert!(triggers(n, &reader, "s").is_err());
        triggers(n, &admin, "s").unwrap();
    }

    /// ADR 0075, amendment 2026-12-23: a block that deploys a flow below carries that flow as
    /// a constant, and whoever deploys or triggers it holds what the placed flow reads and
    /// commands there. A right to deploy flows below is not a right to write its devices.
    #[test]
    fn who_places_a_flow_below_holds_what_it_does() {
        let m = |e: &[(&str, Value)]| {
            Value::Map(
                e.iter()
                    .map(|(k, v)| ((*k).to_owned(), v.clone()))
                    .collect(),
            )
        };
        let inner = |maxperm: &str| {
            m(&[
                ("id", Value::from("placed")),
                ("permissions", m(&[("maxperm", Value::from(maxperm))])),
                (
                    "nodes",
                    m(&[
                        (
                            "a",
                            m(&[
                                ("type", Value::from("subscribe")),
                                ("key", Value::from("storage/src")),
                            ]),
                        ),
                        (
                            "b",
                            m(&[
                                ("type", Value::from("set")),
                                ("path", Value::from("downstream/mock/p1")),
                            ]),
                        ),
                    ]),
                ),
                (
                    "edges",
                    Value::Array(vec![Value::Array(vec![
                        Value::from("a.out"),
                        Value::from("b.in"),
                    ])]),
                ),
            ])
        };
        let outer = |args: Value, wired: bool| {
            let mut nodes = vec![(
                "dep",
                m(&[
                    ("type", Value::from("invoke")),
                    ("path", Value::from("wy/d/dataflows")),
                    ("action", Value::from("deploy")),
                    ("args", args),
                ]),
            )];
            let mut edges = Vec::new();
            if wired {
                nodes.push((
                    "c",
                    m(&[
                        ("type", Value::from("subscribe")),
                        ("key", Value::from("storage/def")),
                    ]),
                ));
                edges.push(Value::Array(vec![
                    Value::from("c.out"),
                    Value::from("dep.arg.def"),
                ]));
            }
            m(&[
                ("id", Value::from("fleet")),
                ("permissions", m(&[("maxperm", Value::from("config"))])),
                ("nodes", m(&nodes)),
                ("edges", Value::Array(edges)),
            ])
        };
        let g = |k: &str, p: Perm| Grant { k: k.into(), p };
        let below = ["d".to_owned()];
        let good = def::parse(&outer(m(&[("def", inner("write"))]), false)).unwrap();
        check_below(&good, "s", &below).unwrap();
        // the placed flow is a constant of the block, it parses, it keeps the bounds below
        for (args, wired, why) in [
            (m(&[("def", Value::from("$in"))]), false, "constant map"),
            (m(&[]), false, "constant map"),
            (m(&[("def", m(&[("nodes", Value::UInt(1))]))]), false, ""),
            (m(&[("def", inner("config"))]), false, "stays at write"),
        ] {
            let def = def::parse(&outer(args, wired)).unwrap();
            let e = match check_below(&def, "s", &below) {
                Err(e) => e.to_string(),
                Ok(()) => panic!("accepted: {why}"),
            };
            assert!(e.starts_with("nodes.dep.args.def: "), "{e}");
            assert!(e.contains(why), "{why}: {e}");
        }
        // nothing binds `def` after the deploy: the block has no port `arg.def`, so an edge,
        // a constant of the node and a repeat's column to it do not compile, and a constant
        // that an instance of a custom block gives is checked as the block's own
        let dep = |extra: &[(&str, Value)]| {
            let mut n = vec![
                ("type", Value::from("invoke")),
                ("path", Value::from("wy/d/dataflows")),
                ("action", Value::from("deploy")),
                ("args", m(&[("def", inner("write"))])),
            ];
            n.extend(extra.iter().cloned());
            m(&n)
        };
        let config = ("permissions", m(&[("maxperm", Value::from("config"))]));
        let job = m(&[
            ("nodes", m(&[("dep", dep(&[]))])),
            (
                "inputs",
                Value::Array(vec![m(&[
                    ("name", Value::from("d")),
                    ("to", Value::from("dep.arg.def")),
                ])]),
            ),
        ]);
        let bound = [
            // an edge
            outer(m(&[("def", inner("write"))]), true),
            // a constant of the node's ports
            m(&[
                ("id", Value::from("fleet")),
                config.clone(),
                (
                    "nodes",
                    m(&[(
                        "dep",
                        dep(&[("values", m(&[("arg.def", inner("config"))]))]),
                    )]),
                ),
            ]),
            // a block input, given by the instance
            m(&[
                ("id", Value::from("fleet")),
                config.clone(),
                ("blocks", m(&[("job", job.clone())])),
                (
                    "nodes",
                    m(&[(
                        "j",
                        m(&[
                            ("type", Value::from("block:job")),
                            ("values", m(&[("d", inner("config"))])),
                        ]),
                    )]),
                ),
            ]),
            // a block input, given by a column of a repeat
            m(&[
                ("id", Value::from("fleet")),
                config.clone(),
                ("blocks", m(&[("job", job)])),
                (
                    "nodes",
                    m(&[(
                        "r",
                        m(&[
                            ("type", Value::from("repeat")),
                            ("block", Value::from("job")),
                            ("columns", m(&[("d", Value::from("d"))])),
                        ]),
                    )]),
                ),
            ]),
        ];
        for (i, raw) in bound.iter().enumerate() {
            let e = match def::compile(raw) {
                Err(e) => e.to_string(),
                Ok((def, _)) => match check_below(&def, "s", &below) {
                    Err(e) => e.to_string(),
                    Ok(()) => panic!("case {i}: a binding of arg.def compiled"),
                },
            };
            // an action block takes no `values` at all; a constant an instance gives is
            // written into the block's config, so it is the flow that is checked
            let said = ["arg.def", "values", "stays at write", "arg.def"][i];
            assert!(e.contains(said), "case {i}: {e}");
        }
        // the same block with its `def` as a constant compiles
        def::compile(&outer(m(&[("def", inner("write"))]), false)).unwrap();
        // a caller from an upstream site (a limited key signed its token) reaches no site
        // below through a flow: not a source there, not a trigger of a command there
        let reads_below = def::parse(&m(&[
            ("id", Value::from("f")),
            (
                "nodes",
                m(&[(
                    "a",
                    m(&[
                        ("type", Value::from("subscribe")),
                        ("key", Value::from("wy/d/storage/x")),
                    ]),
                )]),
            ),
        ]))
        .unwrap();
        let mut above = caller(Some(vec![g("wy/**", Perm::Config)]));
        reads_sources_of(&reads_below, &above, "s", "the deployer").unwrap();
        triggers(&good.nodes["dep"], &above, "s").unwrap();
        above.signer = Some(vec![("wy/s".into(), Perm::Config)].into());
        let e = reads_sources_of(&reads_below, &above, "s", "the deployer").unwrap_err();
        assert_eq!(e.status, Status::PermissionDenied);
        assert!(e.message.contains("only by a caller of this site"), "{e}");
        let e = triggers(&good.nodes["dep"], &above, "s").unwrap_err();
        assert!(e.message.contains("only by a caller of this site"), "{e}");
        // its own site as before
        let own = def::parse(&m(&[
            ("id", Value::from("f")),
            (
                "nodes",
                m(&[(
                    "a",
                    m(&[
                        ("type", Value::from("subscribe")),
                        ("key", Value::from("storage/x")),
                    ]),
                )]),
            ),
        ]))
        .unwrap();
        reads_sources_of(&own, &above, "s", "the deployer").unwrap();

        // config on the flows of every site, read elsewhere: places nothing that writes
        let flows_only = caller(Some(vec![
            g("wy/s/dataflows/**", Perm::Config),
            g("wy/s/**", Perm::Read),
        ]));
        let e = holds_placed(&good, &flows_only, "s", "the deployer").unwrap_err();
        assert_eq!(e.status, Status::PermissionDenied);
        assert!(
            e.message
                .contains("wy/d/downstream/mock/p1/~set: the deployer does not hold write"),
            "{e}"
        );
        // write on the device, no read of the source
        let blind = caller(Some(vec![
            g("wy/s/storage/**", Perm::None),
            g("wy/s/**", Perm::Write),
        ]));
        let e = holds_placed(&good, &blind, "s", "the deployer").unwrap_err();
        assert!(
            e.message
                .contains("wy/d/storage/src: the deployer does not hold read"),
            "{e}"
        );
        // no `auth`: nothing is known of the deployer
        let e = holds_placed(&good, &caller(None), "s", "the deployer").unwrap_err();
        assert_eq!(e.status, Status::PermissionDenied);
        let writer = caller(Some(vec![g("wy/s/**", Perm::Write)]));
        holds_placed(&good, &writer, "s", "the deployer").unwrap();
        // a trigger of the block asks its caller the same, beside config on the deploy
        let n = &good.nodes["dep"];
        let e = triggers(n, &flows_only, "s").unwrap_err();
        assert!(e.message.contains("the caller does not hold write"), "{e}");
        triggers(n, &caller(Some(vec![g("wy/s/**", Perm::Config)])), "s").unwrap();
        // the re-check before each deploy command names the same keys
        let needs = placed(&good, "s").unwrap().remove(0).needs();
        assert_eq!(
            needs,
            [
                ("wy/d/storage/src".to_owned(), Perm::Read),
                ("wy/d/downstream/mock/p1/~set".to_owned(), Perm::Write),
            ]
        );
    }

    /// ADR 0040 §2 (security review): `trigger` asks of the caller what the deploy asked of
    /// the deployer's proof, `max(maxperm, write)` on the block's target. A flow whose token
    /// carried `config` must not be run by a caller that holds only `write` there.
    #[test]
    fn a_trigger_needs_the_rights_of_every_command_downstream() {
        let m = |kv: &[(&str, Value)]| {
            Value::Map(
                kv.iter()
                    .map(|(k, v)| ((*k).to_owned(), v.clone()))
                    .collect(),
            )
        };
        let s = |x: &str| Value::from(x);
        let e = |a: &str, b: &str| Value::Array(vec![s(a), s(b)]);
        // r → set directly; r2 → not → hub → a custom block holding a set; lone stands alone
        let raw = m(&[
            ("id", s("f")),
            (
                "blocks",
                m(&[(
                    "writer",
                    m(&[
                        (
                            "inputs",
                            Value::Array(vec![m(&[("name", s("v")), ("to", s("w.in"))])]),
                        ),
                        ("outputs", Value::Array(vec![])),
                        (
                            "nodes",
                            m(&[(
                                "w",
                                m(&[("type", s("set")), ("path", s("downstream/l/sp"))]),
                            )]),
                        ),
                        ("edges", Value::Array(vec![])),
                    ]),
                )]),
            ),
            (
                "nodes",
                m(&[
                    (
                        "r",
                        m(&[("type", s("load_value")), ("key", s("downstream/l/t"))]),
                    ),
                    (
                        "w",
                        m(&[("type", s("set")), ("path", s("downstream/l/sp"))]),
                    ),
                    (
                        "r2",
                        m(&[("type", s("load_value")), ("key", s("downstream/l/t"))]),
                    ),
                    ("n", m(&[("type", s("not"))])),
                    ("h", m(&[("type", s("hub"))])),
                    ("b", m(&[("type", s("block:writer"))])),
                    (
                        "lone",
                        m(&[("type", s("load_value")), ("key", s("downstream/l/t"))]),
                    ),
                    ("show", m(&[("type", s("publish")), ("node", s("x"))])),
                ]),
            ),
            (
                "edges",
                Value::Array(vec![
                    e("r.out", "w.in"),
                    e("r2.out", "n.in"),
                    e("n.out", "h.in.0"),
                    e("h.out", "b.v"),
                    e("lone.out", "show.in"),
                ]),
            ),
            ("permissions", m(&[("maxperm", s("write"))])),
        ]);
        let (def, _) = def::compile(&raw).unwrap();
        let g = |k: &str, p: Perm| Grant { k: k.into(), p };
        let reader = caller(Some(vec![g("wy/s/**", Perm::Read)]));
        let writer = caller(Some(vec![g("wy/s/**", Perm::Write)]));
        // an isolated reader (into a publish only): read is enough
        trigger_rights(&def, "lone", &reader, "s").unwrap();
        // a reader that feeds a set, directly or through blocks and a custom block: write
        for id in ["r", "r2"] {
            let err = trigger_rights(&def, id, &reader, "s").unwrap_err();
            assert_eq!(err.status, Status::PermissionDenied, "{id}");
            assert!(err.message.contains("downstream of"), "{id}: {err}");
            trigger_rights(&def, id, &writer, "s").unwrap();
        }
        // write elsewhere is not write on the target downstream
        let elsewhere = caller(Some(vec![
            g("wy/s/downstream/l/sp/**", Perm::Read),
            g("wy/s/**", Perm::Write),
        ]));
        assert!(trigger_rights(&def, "r", &elsewhere, "s").is_err());
        assert!(trigger_rights(&def, "nope", &writer, "s").is_err());
    }

    #[test]
    fn a_reader_runs_on_trigger_for_a_caller_who_reads_it() {
        let m = |kv: &[(&str, Value)]| {
            Value::Map(
                kv.iter()
                    .map(|(k, v)| ((*k).to_owned(), v.clone()))
                    .collect(),
            )
        };
        let s = |x: &str| Value::from(x);
        let def = def::parse(&m(&[
            ("id", s("f")),
            (
                "nodes",
                m(&[
                    (
                        "h",
                        m(&[
                            ("type", s("load_history")),
                            ("key", s("downstream/l/t1")),
                            ("key_scope", s("downstream/l/*")),
                        ]),
                    ),
                    (
                        "c",
                        m(&[("type", s("list_children")), ("path", s("downstream/l"))]),
                    ),
                ]),
            ),
        ]))
        .unwrap();
        let g = |k: &str, p: Perm| Grant { k: k.into(), p };
        let (h, c) = (def.nodes["h"].clone(), def.nodes["c"].clone());
        // read is enough for a reader: it runs no command
        let reader = caller(Some(vec![g("wy/s/**", Perm::Read)]));
        triggers(&h, &reader, "s").unwrap();
        triggers(&c, &reader, "s").unwrap();
        // the scope is read as a whole: one denied key inside refuses it
        let holed = caller(Some(vec![
            g("wy/s/downstream/l/secret", Perm::None),
            g("wy/s/**", Perm::Read),
        ]));
        let e = triggers(&h, &holed, "s").unwrap_err();
        assert_eq!(e.status, Status::PermissionDenied);
        assert!(e.message.contains("downstream/l/*"), "{e}");
        // list_children: the children too
        let e = triggers(&c, &holed, "s").unwrap_err();
        assert!(e.message.contains("children"), "{e}");
        assert!(triggers(&h, &caller(None), "s").is_err());
        let other = caller(Some(vec![g("wy/s/storage/**", Perm::Config)]));
        assert!(triggers(&h, &other, "s").is_err());
    }

    #[test]
    fn trigger_needs_the_level_of_the_flows_token() {
        let m = |kv: &[(&str, Value)]| {
            Value::Map(
                kv.iter()
                    .map(|(k, v)| ((*k).to_owned(), v.clone()))
                    .collect(),
            )
        };
        let s = |x: &str| Value::from(x);
        let def = def::parse(&m(&[
            ("id", s("f")),
            (
                "nodes",
                m(&[
                    (
                        "cmd",
                        m(&[
                            ("type", s("invoke")),
                            ("path", s("downstream/l/dev")),
                            ("action", s("edit")),
                        ]),
                    ),
                    ("w", m(&[("type", s("set")), ("path", s("storage/out"))])),
                    (
                        "up",
                        m(&[
                            ("type", s("invoke")),
                            ("path", s("wy/d/sys/links")),
                            ("action", s("install")),
                        ]),
                    ),
                ]),
            ),
            ("permissions", m(&[("maxperm", s("config"))])),
        ]))
        .unwrap();
        let g = |k: &str, p: Perm| Grant { k: k.into(), p };
        let cmd = def.nodes["cmd"].clone();
        let set = def.nodes["w"].clone();
        let up = def.nodes["up"].clone();
        let writer = caller(Some(vec![g("wy/s/**", Perm::Write)]));
        let reader = caller(Some(vec![g("wy/s/**", Perm::Read)]));
        let admin = caller(Some(vec![g("wy/s/**", Perm::Config)]));
        // a target on the flow's own site: write is enough whatever `maxperm` says (ADR
        // 0075: a flow never does config on its own site), read is not, no `auth` neither
        triggers(&cmd, &writer, "s").unwrap();
        triggers(&set, &writer, "s").unwrap();
        let e = triggers(&cmd, &reader, "s").unwrap_err();
        assert_eq!(e.status, Status::PermissionDenied);
        assert!(triggers(&cmd, &caller(None), "s").is_err());
        // write elsewhere is not write on the target; a deny on the target comes first
        let elsewhere = caller(Some(vec![g("wy/s/storage/**", Perm::Write)]));
        assert!(triggers(&cmd, &elsewhere, "s").is_err());
        let holed = caller(Some(vec![
            g("wy/s/downstream/l/dev/**", Perm::Read),
            g("wy/s/**", Perm::Config),
        ]));
        assert!(triggers(&cmd, &holed, "s").is_err());
        // a target on a site below needs config, by the caller's grants of this site read
        // there as the gateway mints them (`wy/s/…` → `wy/d/…`)
        let e = triggers(&up, &writer, "s").unwrap_err();
        assert_eq!(e.status, Status::PermissionDenied);
        assert!(
            e.message
                .contains("wy/d/sys/links/~act/install: the caller does not hold config"),
            "{e}"
        );
        triggers(&up, &admin, "s").unwrap();
        let everywhere = caller(Some(vec![g("wy/**", Perm::Config)]));
        triggers(&up, &everywhere, "s").unwrap();
        let only_here = caller(Some(vec![
            g("wy/s/sys/**", Perm::Read),
            g("wy/s/**", Perm::Config),
        ]));
        assert!(triggers(&up, &only_here, "s").is_err());
    }

    /// Security review 2026-11-10: `list_children` shows a row per child, so the deployer and
    /// every watcher read the children as a whole, for the static path and for the scope.
    #[test]
    fn list_children_needs_the_children() {
        let m = |kv: &[(&str, Value)]| {
            Value::Map(
                kv.iter()
                    .map(|(k, v)| ((*k).to_owned(), v.clone()))
                    .collect(),
            )
        };
        let s = |x: &str| Value::from(x);
        let g = |k: &str, p: Perm| Grant { k: k.into(), p };
        let flow = |cfg: &[(&str, Value)]| {
            let mut n = vec![("type", s("list_children"))];
            n.extend(cfg.iter().cloned());
            def::parse(&m(&[("id", s("f")), ("nodes", m(&[("l", m(&n))]))])).unwrap()
        };
        let fixed = flow(&[("path", s("downstream/l/room"))]);
        // the folder alone is not enough
        let folder = caller(Some(vec![g("wy/s/downstream/l/room", Perm::Read)]));
        let e = reads_sources_of(&fixed, &folder, "s", "the deployer").unwrap_err();
        assert_eq!(e.status, Status::PermissionDenied);
        assert!(
            e.message
                .contains("wy/s/downstream/l/room/*: the deployer may not read the children"),
            "{e}"
        );
        assert!(reads_flow(&fixed, &folder, "s").is_err(), "a watcher too");
        // one child denied: its row would show, so it is refused whole
        let holed = caller(Some(vec![
            g("wy/s/downstream/l/room/secret", Perm::None),
            g("wy/s/downstream/**", Perm::Read),
        ]));
        assert!(reads_sources_of(&fixed, &holed, "s", "the deployer").is_err());
        assert!(reads_flow(&fixed, &holed, "s").is_err());
        // a deny deeper than the children does not matter: rows are one level
        let deep = caller(Some(vec![
            g("wy/s/downstream/l/room/a/secret", Perm::None),
            g("wy/s/downstream/**", Perm::Read),
        ]));
        reads_sources_of(&fixed, &deep, "s", "the deployer").unwrap();
        let all = caller(Some(vec![g("wy/s/downstream/l/**", Perm::Read)]));
        reads_sources_of(&fixed, &all, "s", "the deployer").unwrap();
        reads_flow(&fixed, &all, "s").unwrap();
        // a scope: the children of every node it admits
        let scoped = flow(&[("path_scope", s("downstream/l/*"))]);
        let level = caller(Some(vec![g("wy/s/downstream/l/*", Perm::Read)]));
        assert!(reads_sources_of(&scoped, &level, "s", "the deployer").is_err());
        let two = caller(Some(vec![
            g("wy/s/downstream/l/*", Perm::Read),
            g("wy/s/downstream/l/*/*", Perm::Read),
        ]));
        reads_sources_of(&scoped, &two, "s", "the deployer").unwrap();
        // `**` as a scope has its children in canonical form
        assert_eq!(
            crate::scope::children_of("wy/s/downstream/l/**").as_deref(),
            Some("wy/s/downstream/l/*/**")
        );
        let wide = flow(&[("path_scope", s("downstream/l/**"))]);
        reads_sources_of(&wide, &all, "s", "the deployer").unwrap();
        assert!(reads_sources_of(&wide, &holed, "s", "the deployer").is_err());
        // a subscribe of the same key asks for no children
        let sub = def::parse(&m(&[
            ("id", s("f")),
            (
                "nodes",
                m(&[(
                    "a",
                    m(&[("type", s("subscribe")), ("key", s("downstream/l/room"))]),
                )]),
            ),
        ]))
        .unwrap();
        reads_sources_of(&sub, &folder, "s", "the deployer").unwrap();
    }
}
