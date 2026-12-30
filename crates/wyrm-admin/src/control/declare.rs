//! The admin's nodes of links and tokens: link nodes, logs, overlays,
//! ACL rows and removals.

use super::*;
use serde::Deserialize as _;

fn link_node(def: &LinkDef) -> NodeMeta {
    let mut node = match &def.display {
        Some(d) => NodeMeta::folder().display(d.as_str()),
        None => NodeMeta::folder(),
    };
    if let Some(role) = &def.granted {
        node = node.attr("group", role.as_str());
    }
    let node = node
        .is("wy:link-def")
        .attr("driver", def.driver.as_str())
        .attr("mode", def.mode.name())
        .attr("rev", u64::from(def.rev))
        .attr(
            "origin",
            match def.origin {
                Origin::Config => "config",
                Origin::Runtime => "runtime",
            },
        );
    link_reach(node, def)
}

/// What the link reaches, for whoever reads `sys/links/<id>` (administrators; never in the
/// link's own `~meta`, which operators read): `grants`, one `{path, level}` per grant
/// (`{site}` as stored), `net`, the network allowlist of a portable or WASM link, and `serial`,
/// its serial ports (ADR 0086), as its params give them. Absent when empty.
fn link_reach(mut node: NodeMeta, def: &LinkDef) -> NodeMeta {
    if !def.grants.is_empty() {
        let rows = def
            .grants
            .iter()
            .map(|g| {
                Value::Map(BTreeMap::from([
                    ("path".to_owned(), Value::Str(g.path.clone())),
                    ("level".to_owned(), Value::Str(g.perm.name().to_owned())),
                ]))
            })
            .collect();
        node = node.attr("grants", Value::Array(rows));
    }
    // the link as it is now, before any move onto a package
    let known = params_reach::Known {
        drivers: &[def.driver.as_str()],
        // an address of a connection is shown on the connection, also of one added later
        typed: &|_, _| Typed::Nothing,
        ports: &|_| false,
    };
    match ParamsReach::of(def, known) {
        Ok(r) => {
            for (name, list) in [("net", r.net), ("serial", r.serial)] {
                if !list.is_empty() {
                    node = node.attr(name, list.join(","));
                }
            }
        }
        Err(e) => warn!(link = %def.id, "params: {e}"),
    }
    node
}

/// The name of a link secret: `[A-Za-z0-9_-]{1,64}`.
pub(super) fn secret_name(n: &str) -> Result<&str, LinkError> {
    if !n.is_empty()
        && n.len() <= 64
        && n.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        Ok(n)
    } else {
        Err(LinkError::invalid_parameter("name: [A-Za-z0-9_-]{1,64}"))
    }
}

async fn declare_use_package(ctx: &LinkCtx, p: &str, def: &LinkDef) -> Result<(), LinkError> {
    let forms = use_package::forms_of(&def.driver);
    if forms.is_empty() {
        return Ok(());
    }
    ctx.declare_action(
        p,
        "use_package",
        UsePackage::action()
            .level(Perm::Config)
            .display("Use package")
            .group(GROUP_EDIT)
            .timeout_ms(INSTALL_TIMEOUT_MS)
            .result(ActionResult::Type(TypeCode::Map))
            .shown("package", |p| p.choices(forms)),
    )
    .await
}

pub(super) async fn declare_link(ctx: &LinkCtx, def: &LinkDef) -> Result<(), LinkError> {
    let p = format!("links/{}", def.id);
    ctx.declare_node(&p, link_node(def)).await?;
    ctx.declare_node(
        &format!("{p}/state"),
        NodeMeta::leaf(TypeCode::Enum).enum_values(LinkState::NAMES.iter().copied()),
    )
    .await?;
    // Names for people and menu groups (spec 02 0.1.6).
    for (a, d, g) in [
        ("start", "Start", None),
        ("stop", "Stop", None),
        ("remove", "Remove", Some(GROUP_EDIT)),
    ] {
        let mut m = if a == "start" {
            Start::action()
        } else {
            <()>::action()
        }
        .level(Perm::Config)
        .display(d);
        m.group = g.map(str::to_owned);
        ctx.declare_action(&p, a, m).await?;
    }
    ctx.declare_action(
        &p,
        "update",
        UpdateParams::action()
            .level(Perm::Config)
            .display("Update params")
            .group(GROUP_EDIT)
            .result(ActionResult::Type(TypeCode::Number)),
    )
    .await?;
    ctx.declare_action(&p, "backup", backups::link_backup_action())
        .await?;
    ctx.declare_action(
        &p,
        "history",
        <()>::action()
            // params are control-plane config: same level as update/rollback
            .level(Perm::Config)
            .display("History")
            .result(ActionResult::Type(TypeCode::Array)),
    )
    .await?;
    ctx.declare_action(
        &p,
        "rollback",
        Rollback::action()
            .level(Perm::Config)
            .display("Rollback")
            .group(GROUP_EDIT)
            .result(ActionResult::Type(TypeCode::Number)),
    )
    .await?;
    declare_use_package(ctx, &p, def).await?;
    ctx.declare_action(
        &p,
        "set_secret",
        SetSecret::action()
            .level(Perm::Config)
            .display("Set secret")
            .group("secrets")
            .result(ActionResult::Type(TypeCode::Array)),
    )
    .await?;
    ctx.declare_action(
        &p,
        "delete_secret",
        DeleteSecret::action()
            .level(Perm::Config)
            .display("Delete secret")
            .group("secrets")
            .result(ActionResult::Type(TypeCode::Array)),
    )
    .await?;
    ctx.declare_action(
        &p,
        "secrets",
        // The names of the link's secrets, never a value (ADR 0049 §10): a screen can say
        // "set" or "not set" for a secret a parameter names (`api_key_ref`). An action, not
        // a value: a `~val` is read at `read`, the names are for `config`.
        <()>::action()
            .level(Perm::Config)
            .display("Secret names")
            .group("secrets")
            .result(ActionResult::Type(TypeCode::Array)),
    )
    .await?;
    ctx.declare_action(
        &p,
        "hello",
        // Link handshake (an open action, see `open_actions`): level none
        // marks it as not for people, and UIs hide it.
        Hello::action()
            .level(Perm::None)
            .result(ActionResult::Type(TypeCode::Map)),
    )
    .await?;
    ctx.declare_action(
        &p,
        "grant",
        Grant::action()
            .display("Grant access")
            .group("access")
            .level(Perm::Config),
    )
    .await?;
    if def.mode == Mode::Process && def.driver.starts_with(packages::DRIVER_PREFIX) {
        ctx.declare_action(
            &p,
            "accept_grants",
            <()>::action()
                .display("Accept host grants")
                .group("access")
                .level(Perm::Config)
                .result(ActionResult::Type(TypeCode::Array)),
        )
        .await?;
    }
    // External links log on their own host.
    if def.mode == Mode::External {
        return Ok(());
    }
    let level = format!("{p}/log_level");
    ctx.declare_node(
        &level,
        NodeMeta::leaf(TypeCode::Enum)
            .enum_values(link_levels())
            .writable(Writable::Config)
            .attr(
                "description",
                if def.mode == Mode::Process {
                    "RUST_LOG of the link process; a change restarts it."
                } else {
                    "Level of this link's lines in the broker log."
                },
            ),
    )
    .await?;
    let idx = def.log_level.map_or(0, |l| l.index() + 1);
    ctx.update(&level, Value::UInt(idx as u64), Quality::Good, now_us())
        .await?;
    ctx.declare_action(&p, "get_log", log_action(false)).await
}

/// `default` and the level names: a link's `log_level` choices.
pub(super) fn link_levels() -> Vec<String> {
    std::iter::once("default")
        .chain(LogLevel::NAMES.iter().copied())
        .map(str::to_owned)
        .collect()
}

/// `get_log {lines, level, filter[, link]}` → a table of log lines.
pub(super) fn log_action(broker: bool) -> ActionMeta {
    if broker {
        GetBrokerLog::action()
    } else {
        GetLog::action()
    }
    .display("Get log")
    .result(ActionResult::Type(TypeCode::Array))
    .level(Perm::Config)
}

/// Log lines as table rows.
pub(super) fn log_rows(lines: Vec<crate::logs::LogLine>) -> Value {
    Value::Array(
        lines
            .into_iter()
            .map(|l| {
                let mut m = BTreeMap::new();
                m.insert("time".to_owned(), Value::Str(iso_utc_ms(l.t)));
                m.insert(
                    "level".to_owned(),
                    Value::from(crate::logs::level_name(l.level)),
                );
                m.insert("target".to_owned(), Value::Str(l.target));
                if let Some(id) = l.link {
                    m.insert("link".to_owned(), Value::Str(id));
                }
                m.insert("message".to_owned(), Value::Str(l.message));
                Value::Map(m)
            })
            .collect(),
    )
}

/// "No role" in the Authorize `group` list (not a valid role name).
pub(super) const NO_ROLE: &str = "-";

/// Role names of the user gateway, for the Authorize `group` list.
pub(super) fn role_names(ctl: &Control) -> Vec<String> {
    let mut roles: Vec<String> = ctl
        .role_grants()
        .map(|r| r.grants().into_iter().map(|(role, ..)| role).collect())
        .unwrap_or_default();
    roles.dedup();
    roles
}

/// The broker's attributes for link nodes (ADR 0016), today only
/// `history`: for each recorded point of this site, the keys of the watch
/// nodes that record it, by link: `{<path>: {"history": [<watch key>…]}}`.
/// Derived from the registry's watches, so nothing more is stored.
pub(crate) fn overlay_maps(
    reg: &Registry,
    site: &str,
) -> BTreeMap<String, BTreeMap<String, Value>> {
    let down = format!("wy/{site}/downstream/");
    let flows = format!("wy/{site}/dataflows/");
    let storage = format!("wy/{site}/storage/");
    let own = format!("wy/{site}/");
    let mut by_link: BTreeMap<String, BTreeMap<String, Vec<Value>>> = BTreeMap::new();
    for (group, g) in &reg.historian.groups {
        for (id, w) in &g.watches {
            let (link, path) = if let Some(rest) = w.key.strip_prefix(&down) {
                match rest.split_once('/') {
                    Some((l, p)) => (l.to_owned(), p.to_owned()),
                    None => continue,
                }
            } else if let Some(rest) = w.key.strip_prefix(&flows) {
                (FLOWS_LINK.to_owned(), rest.to_owned())
            } else if let Some(rest) = w.key.strip_prefix(&storage) {
                (STORAGE_LINK.to_owned(), rest.to_owned())
            } else if !w.key.starts_with(&own) {
                // a downstream site's point: its link is another broker's,
                // so the overlay is ours, by full key (ADR 0020)
                (SITES_OVERLAY.to_owned(), w.key.clone())
            } else {
                continue;
            };
            by_link
                .entry(link)
                .or_default()
                .entry(path)
                .or_default()
                .push(Value::Str(format!("wy/{site}/sys/history/{group}/{id}")));
        }
    }
    by_link
        .into_iter()
        .map(|(link, paths)| {
            let attrs = paths
                .into_iter()
                .map(|(p, keys)| {
                    let a = BTreeMap::from([("history".to_owned(), Value::Array(keys))]);
                    (p, Value::Map(a))
                })
                .collect();
            (link, attrs)
        })
        .collect()
}

/// Publish every link's overlay map at `sys/overlays/<link>/~val` (ADR
/// 0016): after each broker build (the memory storage starts empty) and
/// after each watch change. The keys carry values only, with no node in
/// `sys`: they are the broker's service data for the links' SDKs, not part
/// of the tree people browse. Links without overlays get an empty map,
/// which clears any they had; a name that is neither a link nor watched any
/// more (a watch on a link not installed yet, a removed link) is deleted.
pub(crate) async fn publish_overlays(ctx: &LinkCtx, ctl: &Control) -> wyrm_link_sdk::Result<()> {
    let reg = ctl.registry();
    let mut maps = overlay_maps(&reg, &ctl.cfg.site);
    let mut links: BTreeSet<String> = reg.links.keys().cloned().collect();
    links.insert(FLOWS_LINK.to_owned());
    links.insert(STORAGE_LINK.to_owned());
    if ctl.cfg.scheduler {
        links.insert(SCHEDULER_LINK.to_owned());
    }
    if ctl.cfg.dql {
        links.insert(DQL_LINK.to_owned());
    }
    if ctl.cfg.alarm {
        links.insert(ALARM_LINK.to_owned());
    }
    links.insert(SITES_OVERLAY.to_owned());
    links.extend(maps.keys().cloned());
    drop(reg);
    let site = &ctl.cfg.site;
    let session = ctx.client();
    let t = now_us();
    for link in &links {
        let sample = wyrm_core::Sample {
            v: Value::Map(maps.remove(link).unwrap_or_default()),
            q: Quality::Good,
            t,
        };
        let bytes = wyrm_core::codec::to_vec(&sample)
            .map_err(|e| wyrm_link_sdk::LinkError::internal(e.to_string()))?;
        session
            .put(acl::overlay_key(site, link), bytes)
            .priority(zenoh::qos::Priority::Data)
            .await
            .map_err(|e| wyrm_link_sdk::LinkError::internal(e.to_string()))?;
    }
    let gone: Vec<String> = {
        let mut shown = ctl.overlays_shown.lock().unwrap_or_else(|p| p.into_inner());
        let gone = shown.difference(&links).cloned().collect();
        *shown = links;
        gone
    };
    for link in gone {
        session
            .delete(acl::overlay_key(site, &link))
            .await
            .map_err(|e| wyrm_link_sdk::LinkError::internal(e.to_string()))?;
    }
    Ok(())
}

/// `sys/tokens` (as DSA's `/sys/tokens`, ADR 0015): Add Token, and one node
/// per token with `uses` left and `expires`; never the token itself.
pub(super) async fn declare_tokens(ctx: &LinkCtx, ctl: &Control) -> wyrm_link_sdk::Result<()> {
    ctx.declare_node(
        "tokens",
        NodeMeta::folder().attr(
            "description",
            "Tokens that admit a downstream broker at once (its Add upstream connection).",
        ),
    )
    .await?;
    ctx.declare_action(
        "tokens",
        "add",
        AddToken::action()
            .display("Add token")
            .group(GROUP_NEW)
            .result(ActionResult::Type(TypeCode::Map))
            .level(Perm::Config),
    )
    .await?;
    let t = now_us();
    for (id, def) in &ctl.registry().tokens {
        let p = format!("tokens/{id}");
        ctx.declare_node(
            &p,
            NodeMeta::folder()
                .attr("created", def.created)
                .attr("by", def.by.as_str()),
        )
        .await?;
        let expires = if def.expires == 0 {
            "never".to_owned()
        } else {
            iso_utc(def.expires)
        };
        for (key, v) in [
            ("uses", Value::UInt(def.uses.into())),
            ("expires", Value::Str(expires)),
        ] {
            let k = format!("{p}/{key}");
            let m = match key {
                "uses" => NodeMeta::number().attr("description", "Admissions left; 0: no limit"),
                _ => NodeMeta::leaf(TypeCode::String),
            };
            ctx.declare_node(&k, m).await?;
            ctx.update(&k, v, Quality::Good, t).await?;
        }
        declare_remove(ctx, &p).await?;
    }
    Ok(())
}

pub(super) async fn declare_remove(ctx: &LinkCtx, path: &str) -> wyrm_link_sdk::Result<()> {
    ctx.declare_action(
        path,
        "remove",
        <()>::action()
            .display("Remove")
            .group(GROUP_EDIT)
            .level(Perm::Config),
    )
    .await
}

/// Rows of the generated router ACL: one per (subject, rule).
/// The parts of the router ACL (`acl::access_control_with_peers`, Zenoh's `access_control`
/// section) that `get_permissions` shows; the rest is left.
#[derive(serde::Deserialize)]
struct AclShown {
    #[serde(default)]
    rules: Vec<AclRule>,
    #[serde(default)]
    policies: Vec<AclPolicy>,
}

#[derive(serde::Deserialize)]
struct AclRule {
    id: String,
    #[serde(default)]
    key_exprs: Vec<String>,
    #[serde(default)]
    messages: Vec<String>,
    #[serde(default)]
    flows: Vec<String>,
}

#[derive(serde::Deserialize)]
struct AclPolicy {
    #[serde(default)]
    subjects: Vec<String>,
    #[serde(default)]
    rules: Vec<String>,
}

pub(super) fn acl_rows(acl: &serde_json::Value) -> Vec<Value> {
    // the broker made it: a shape it cannot read is its own fault, shown as no rows
    let acl = match AclShown::deserialize(acl) {
        Ok(a) => a,
        Err(e) => {
            warn!("router ACL: {e}");
            return Vec::new();
        }
    };
    let rules: HashMap<&str, &AclRule> = acl.rules.iter().map(|r| (r.id.as_str(), r)).collect();
    let mut rows = Vec::new();
    for policy in &acl.policies {
        for subject in &policy.subjects {
            for id in &policy.rules {
                let Some(rule) = rules.get(id.as_str()) else {
                    continue;
                };
                rows.push(perm_row(
                    "acl",
                    subject,
                    &rule.key_exprs.join(" "),
                    &format!("{} ({})", rule.messages.join(", "), rule.flows.join("/")),
                ));
            }
        }
    }
    rows
}

pub(super) fn perm_row(source: &str, subject: &str, path: &str, level: &str) -> Value {
    Value::Map(BTreeMap::from([
        ("source".to_owned(), Value::Str(source.to_owned())),
        ("subject".to_owned(), Value::Str(subject.to_owned())),
        ("path".to_owned(), Value::Str(path.to_owned())),
        ("level".to_owned(), Value::Str(level.to_owned())),
    ]))
}
