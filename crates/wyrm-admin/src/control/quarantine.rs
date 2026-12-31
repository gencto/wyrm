//! Quarantine and tokens: Authorize, Deauthorize, Reject, admission of
//! links and brokers.

use super::definition::{Against, Definition, DefinitionError};
use super::*;

/// DSA Authorize: `dsid` (folder action only), `group` (a gateway role that
/// gets `write` on the link), `name` (display name), driver and params.
fn authorize_meta(folder: Option<Vec<String>>, roles: &[String]) -> ActionMeta {
    let a = match folder {
        // always a list, also an empty one (the UI shows `none` in it)
        Some(cns) => Authorize::action().shown("dsid", |p| p.choices(cns)),
        None => Approve::action(),
    };
    a.display("Authorize")
        .shown("group", |p| {
            if roles.is_empty() {
                p.placeholder("no user gateway")
            } else {
                p.choices(std::iter::once(NO_ROLE.to_owned()).chain(roles.iter().cloned()))
                    .description("Gateway role that gets write on the new link")
            }
        })
        .result(ActionResult::Type(TypeCode::Map))
        .level(Perm::Config)
}

/// `quarantine/~act/authorize` and `deauthorize` (DSA): their CN, link and
/// role lists are enums, so they are declared again after each change
/// (with each quarantined node's own Authorize).
pub(super) async fn refresh_quarantine(ctx: &LinkCtx, ctl: &Control) -> Result<(), LinkError> {
    let reg = ctl.registry();
    let roles = role_names(ctl);
    let cns: Vec<String> = reg.quarantine.keys().cloned().collect();
    ctx.declare_action("quarantine", "authorize", authorize_meta(Some(cns), &roles))
        .await?;
    // everything connected downstream that can go back: runtime external
    // links and runtime downstream brokers (as DSA's Deauthorize)
    let mut links: Vec<String> = reg
        .links
        .values()
        .filter(|d| d.mode == Mode::External && d.origin == Origin::Runtime)
        .map(|d| d.id.clone())
        .collect();
    links.extend(
        reg.peers
            .values()
            .filter(|p| p.dir == PeerDir::Downstream)
            .map(|p| p.site.clone()),
    );
    links.sort();
    ctx.declare_action(
        "quarantine",
        "deauthorize",
        Deauthorize::action()
            .display("Deauthorize")
            // always a list, also an empty one (the UI shows `none` in it)
            .shown("link", |p| p.choices(links))
            .level(Perm::Config),
    )
    .await?;
    for (cn, e) in &reg.quarantine {
        let site = crate::registry::broker_site(cn);
        let asked = site.and_then(|s| reg.enrollments.get(s));
        // polls since this broker started (kept in memory, not written)
        let mut e = e.clone();
        let mut asked = asked.cloned();
        if let Some(seen) = site.and_then(|s| ctl.enroll_seen_of(s)) {
            e.last_seen = e.last_seen.max(seen.last);
            e.attempts = e.attempts.max(seen.attempts);
            if let Some(a) = asked.as_mut() {
                a.conflicts = a.conflicts.max(seen.conflicts);
            }
        }
        let held = reg.held.contains(cn);
        declare_quarantined(ctx, cn, &e, held, asked.as_ref(), &roles).await?;
    }
    Ok(())
}

/// The node of a quarantined CN: a downstream broker (`broker:<site>`) by
/// its site, a link by its CN.
fn quarantine_node(cn: &str) -> &str {
    crate::registry::broker_site(cn).unwrap_or(cn)
}

async fn declare_quarantined(
    ctx: &LinkCtx,
    cn: &str,
    e: &crate::registry::QuarantineEntry,
    held: bool,
    asked: Option<&crate::registry::Enrollment>,
    roles: &[String],
) -> Result<(), LinkError> {
    let p = format!("quarantine/{}", quarantine_node(cn));
    let kind = if crate::registry::broker_site(cn).is_some() {
        "broker"
    } else {
        "link"
    };
    let mut m = NodeMeta::folder()
        .is("wy:quarantine")
        .attr("kind", kind)
        .attr("first_seen", e.first_seen)
        .attr("last_seen", e.last_seen)
        .attr("attempts", e.attempts)
        // put back by Deauthorize (`Registry::held`, a link or a broker):
        // only a manual Authorize admits it again. No source address is
        // kept for a quarantined certificate, so none is shown.
        .attr("held", held);
    // what the administrators compare on both sides before Authorize
    if let Some(a) = asked {
        m = m
            .attr("key", a.key_sha256.as_str())
            .attr("via", a.via.join(", "))
            .attr("conflicts", a.conflicts);
    }
    ctx.declare_node(&p, m).await?;
    // a downstream broker needs only the sites it relays, and the key it
    // was reviewed with (one choice: a changed request needs a new look)
    let approve = if kind == "broker" {
        let key = asked
            .map(|a| a.key_sha256.as_str())
            .filter(|k| !k.is_empty());
        ApproveBroker::action()
            .display("Authorize")
            .shown("key", |p| match key {
                Some(k) => p.required().choices([k]),
                None => p,
            })
            .level(Perm::Config)
    } else {
        authorize_meta(None, roles)
    };
    ctx.declare_action(&p, "approve", approve).await?;
    ctx.declare_action(
        &p,
        "reject",
        <()>::action().level(Perm::Config).display("Reject"),
    )
    .await
}

/// What an admitted CN becomes: its driver name, params, display name and
/// the gateway role Authorize grants `write` on it.
pub(super) struct Admission {
    pub(super) driver: String,
    pub(super) params: Value,
    pub(super) display: Option<String>,
    pub(super) granted: Option<String>,
}

/// Install `cn`, a certificate CN signed by our CA, as an external link:
/// approved from quarantine, or on first sight with `allow_all_links`.
/// Returns the link token once (also kept in `links/<cn>/token`, 0600).
pub(super) async fn admit(
    ctl: &Control,
    ctx: &LinkCtx,
    cn: &str,
    how: Admission,
    sub: &str,
    op: AuditOp,
) -> wyrm_link_sdk::Result<Option<String>> {
    let Admission {
        driver,
        params,
        display,
        granted,
    } = how;
    let _new = ctl.new_link(cn)?;
    let reg = ctl.registry();
    let checked = Definition {
        id: cn,
        driver: &driver,
        mode: Mode::External,
        params: &params,
        package: None,
        grants: &[],
    };
    checked
        .check(&ctl.into(), Against::Certificate)
        .map_err(|e| match e {
            DefinitionError::Site(cn) => LinkError::invalid_parameter(format!(
                "{cn:?} is a downstream site (downstream/{cn} is its broker node)"
            )),
            e => e.into(),
        })?;
    // `links/<cn>` may be there: the certificate that `cn` came with was issued into it
    let (token_hash, token) = ctl.new_token_for(cn, Mode::External)?;
    let queued = reg.quarantine.contains_key(cn);
    if queued {
        ctl.apply(Op::Approve(cn.to_owned())).map_err(rejected)?;
    }
    let def = LinkDef {
        id: cn.to_owned(),
        driver,
        mode: Mode::External,
        params: encode_params(&params)?,
        token_hash,
        rev: 1,
        origin: Origin::Runtime,
        created: now_s(),
        display,
        granted,
        log_level: None,
        grants: Vec::new(),
        host: None,
    };
    ctl.secrets
        .drop_link(cn)
        .map_err(|e| LinkError::internal(e.to_string()))?;
    ctl.apply(Op::Install(def.clone())).map_err(rejected)?;
    ctl.record(sub, op, cn, Status::Ok, "");
    if queued {
        ctx.remove_node(&format!("quarantine/{cn}")).await?;
    }
    declare_link(ctx, &def).await?;
    updates::declare_restore_points(ctx, ctl, &def.id).await?;
    ctl.schedule_reload(Rebuild::Links, cn);
    Ok(token)
}

/// May an unknown certificate CN become a link (quarantine or
/// `allow_all_links`)? Never a known link, a rejected or retired id, an
/// operator, a peer broker, a downstream site's name or an invalid id.
pub(super) fn admissible(
    reg: &Registry,
    operators: &[String],
    peers: &acl::Peers,
    cn: &str,
) -> bool {
    let known = reg.links.contains_key(cn)
        || reg.blocklist.contains(cn)
        || reg.retired.contains(cn)
        || operators.iter().any(|o| o == cn)
        // `downstream/<d>` is a downstream site's node; never a link.
        || peers.downstream.iter().any(|d| d == cn)
        // a broker of that name waits in quarantine: one node each
        || reg.quarantine.contains_key(&crate::registry::broker_cn(cn))
        || cn == "broker";
    !known && crate::registry::validate_new_link_id(cn).is_ok()
}

/// The port of `<host>:<port>` (`[v6]:<port>` too).
pub(super) fn port_of(address: &str) -> Option<u16> {
    address.rsplit_once(':')?.1.parse().ok()
}

/// May a `broker:<site>` session over QUIC go to quarantine (ADR 0015)?
/// Never this broker, a peer site (an upstream's own certificate on our
/// outbound link included), a site a peer relays, a rejected broker or a
/// name a link has (or waits for in quarantine).
fn broker_admissible(reg: &Registry, peers: &acl::Peers, own: &str, site: &str) -> bool {
    let known = site == own
        || peers.upstream.iter().any(|u| u == site)
        || peers.downstream.iter().any(|d| d == site)
        || peers.reachable().iter().any(|r| r == site)
        || reg.peers.contains_key(site)
        || reg.links.contains_key(site)
        || OwnLink::builtin_id(site)
        || reg.quarantine.contains_key(site)
        || reg.blocklist.contains(&crate::registry::broker_cn(site));
    !known
}

/// Sessions whose certificate CN is not a known link or operator: installed
/// with `allow_all_links`, else quarantined with `enable_quarantine`, else
/// ignored. Links count over `tls`, downstream brokers (`broker:<site>`)
/// over `quic`; both listeners trust our CA alone (ADR 0015). Brokers are
/// never installed automatically: Authorize sets the sites they relay.
pub(super) async fn watch_quarantine(ctl: Arc<Control>, ctx: LinkCtx) {
    let events = match ctx
        .client()
        .info()
        .link_events_listener()
        .history(true)
        .await
    {
        Ok(e) => e,
        Err(e) => {
            warn!("cannot watch link events: {e}");
            return;
        }
    };
    while let Ok(ev) = events.recv_async().await {
        if ev.kind() != zenoh::sample::SampleKind::Put {
            continue;
        }
        let Some(cn) = ev.link().auth_identifier().map(str::to_owned) else {
            continue;
        };
        let proto = ev.link().src().protocol().as_str().to_owned();
        let broker = crate::registry::broker_site(&cn).is_some();
        let ok = match crate::registry::broker_site(&cn) {
            // only sessions that came in on our QUIC peer listener: on our own
            // link to an upstream site the CN is that site's server's
            Some(site) => {
                proto == "quic"
                    && port_of(ev.link().src().address().as_ref()) == ctl.config_peers().listen_port
                    && broker_admissible(&ctl.registry(), &ctl.peers(), &ctl.cfg.site, site)
            }
            None => {
                proto == "tls" && admissible(&ctl.registry(), &ctl.cfg.operators, &ctl.peers(), &cn)
            }
        };
        if !ok {
            debug!(cn = %cn, proto = %proto, "known CN or wrong listener: not quarantined");
            continue;
        }
        let opts = ctl.options();
        // a deauthorized CN stays in quarantine until a manual Authorize
        let held = ctl.registry().held.contains(&cn);
        if opts.allow_all_links && !held && !broker {
            let how = Admission {
                driver: "unknown".into(),
                params: Value::Map(Default::default()),
                display: None,
                granted: None,
            };
            match admit(&ctl, &ctx, &cn, how, "system", AuditOp::AutoInstall).await {
                Ok(_) => info!(cn = %cn, "unknown certificate: installed (allow_all_links)"),
                Err(e) => warn!(cn = %cn, "allow_all_links install failed: {e}"),
            }
            if let Err(e) = refresh_quarantine(&ctx, &ctl).await {
                debug!("quarantine actions: {e}");
            }
            continue;
        }
        if !opts.enable_quarantine && !held {
            debug!(cn = %cn, "unknown certificate ignored (quarantine off)");
            continue;
        }
        if ctl
            .apply(Op::Quarantine {
                cn: cn.clone(),
                seen: now_s(),
            })
            .is_err()
        {
            continue;
        }
        ctl.record(
            &format!("cn:{cn}"),
            AuditOp::Quarantine,
            &cn,
            Status::PermissionDenied,
            &ev.link().src().to_string(),
        );
        info!(cn = %cn, "unknown certificate: quarantined");
        if let Err(e) = refresh_quarantine(&ctx, &ctl).await {
            debug!("quarantine actions: {e}");
        }
    }
}

impl Admin {
    pub(super) async fn approve(
        &self,
        cn: &str,
        a: Approve,
        sub: &str,
    ) -> wyrm_link_sdk::Result<Option<Value>> {
        if !self.ctl.registry().quarantine.contains_key(cn) {
            return Err(LinkError::not_found(cn.to_owned()));
        }
        if let Some(site) = crate::registry::broker_site(cn) {
            return self
                .authorize_broker(site, a.key_sha256.as_deref(), a.via.as_deref(), sub)
                .await;
        }
        let driver = a.driver.unwrap_or_else(|| "unknown".to_owned());
        if driver == AGENT_DRIVER {
            return Err(LinkError::invalid_parameter(
                "an approved certificate is an external link; agent links cannot be external",
            ));
        }
        let params = Value::Map(a.params.unwrap_or_default());
        // the list's "no role" and "no name" entries are no value
        let display = a.name.filter(|v| v != NO_ROLE);
        if display.as_ref().is_some_and(|d| d.chars().count() > 64) {
            return Err(LinkError::invalid_parameter("name: at most 64 characters"));
        }
        // Group = a gateway role that gets write on the link (owner
        // decision 2026-10-22); checked before anything is installed.
        let grant = match a.group.as_deref().filter(|v| *v != NO_ROLE) {
            None => None,
            Some(role) => {
                let roles = self
                    .ctl
                    .role_grants()
                    .ok_or_else(|| LinkError::not_supported("group: no user gateway"))?;
                if !role_names(&self.ctl).iter().any(|r| r == role) {
                    return Err(LinkError::invalid_parameter(format!(
                        "group: no role {}",
                        wyrm_core::named::shown(role)
                    )));
                }
                Some((roles, role.to_owned()))
            }
        };
        let how = Admission {
            driver,
            params,
            display,
            granted: grant.as_ref().map(|(_, role)| role.clone()),
        };
        let token = admit(&self.ctl, &self.ctx, cn, how, sub, AuditOp::Approve).await?;
        let mut reply = BTreeMap::new();
        if let Some(t) = token {
            reply.insert("token".into(), Value::Str(t));
        }
        if let Some((roles, role)) = grant {
            let key = format!("wy/{{site}}/downstream/{cn}/**");
            match roles.set_grant(&role, &key, Perm::Write) {
                Ok(()) => self.ctl.record(
                    sub,
                    AuditOp::UpdatePermissions,
                    &role,
                    Status::Ok,
                    &format!("{key} write"),
                ),
                Err(e) => {
                    reply.insert("warning".into(), Value::Str(format!("group: {e}")));
                }
            }
        }
        Ok(Some(Value::Map(reply)))
    }

    /// DSA Deauthorize (owner decision 2026-10-22): the external link goes
    /// back to quarantine instead of being retired; its token and secrets
    /// go, and only a manual Authorize admits the CN again.
    pub(super) async fn deauthorize(
        &self,
        id: &str,
        sub: &str,
    ) -> wyrm_link_sdk::Result<Option<Value>> {
        // a downstream broker is a link to DSA too: held in quarantine,
        // its key and certificate kept for Authorize (ADR 0015)
        if self
            .ctl
            .registry()
            .peers
            .get(id)
            .is_some_and(|p| p.dir == PeerDir::Downstream)
        {
            self.ctl
                .apply(Op::HoldBroker {
                    site: id.to_owned(),
                    seen: now_s(),
                })
                .map_err(rejected)?;
            self.ctl.record(
                sub,
                AuditOp::Deauthorize,
                &crate::registry::broker_cn(id),
                Status::Ok,
                "",
            );
            refresh_quarantine(&self.ctx, &self.ctl).await?;
            self.ctl.schedule_reload(Rebuild::Downstream, id);
            return Ok(None);
        }
        let def = self.def(id)?;
        let seen = now_s();
        let op = Op::Deauthorize {
            id: id.to_owned(),
            seen,
        };
        let trash = self
            .ctl
            .apply_and_set_aside(op, self.ctl.link_dir(id))
            .map_err(rejected)?;
        // its rights go first: no failure below keeps them
        self.revoke_link_grants(&def.id, sub);
        self.ctl.schedule_reload(Rebuild::Links, id);
        self.ctl
            .record(sub, AuditOp::Deauthorize, id, Status::Ok, "");
        self.ctl.empty(trash, sub, AuditOp::Deauthorize, id);
        self.ctl
            .secrets
            .drop_link(id)
            .map_err(|e| LinkError::internal(e.to_string()))?;
        self.ctx.remove_node(&format!("links/{id}")).await?;
        Ok(None)
    }

    /// Admit a downstream broker (ADR 0015): out of quarantine, a runtime
    /// downstream peer with the key and certificate it was given (empty:
    /// admitted by name, its certificate came another way).
    pub(super) async fn admit_broker(
        &self,
        site: &str,
        via: Vec<String>,
        key_sha256: String,
        cert_pem: String,
        sub: &str,
        how: AuditOp,
    ) -> wyrm_link_sdk::Result<()> {
        // also on Authorize: peers may have changed since it was quarantined
        self.check_new_site(site)?;
        if via.len() > MAX_VIA {
            return Err(LinkError::invalid_parameter(format!(
                "via: at most {MAX_VIA} sites"
            )));
        }
        self.via_free(site, &via).map_err(LinkError::from)?;
        self.ctl
            .apply(Op::AdmitBroker {
                site: site.to_owned(),
                via: via.clone(),
                key_sha256,
                cert_pem,
                seen: now_s(),
            })
            .map_err(rejected)?;
        self.ctl.enroll_forget(site);
        self.ctl.record(
            sub,
            how,
            &crate::registry::broker_cn(site),
            Status::Ok,
            &format!("via [{}]", via.join(", ")),
        );
        let _ = self.ctx.remove_node(&format!("quarantine/{site}")).await;
        refresh_quarantine(&self.ctx, &self.ctl).await?;
        self.ctl.schedule_reload(Rebuild::Downstream, site);
        Ok(())
    }

    /// Sign the waiting request of `site` (or give back the certificate it
    /// held when Deauthorized) and admit it: Authorize of a broker.
    async fn authorize_broker(
        &self,
        site: &str,
        key: Option<&str>,
        via: Option<&str>,
        sub: &str,
    ) -> wyrm_link_sdk::Result<Option<Value>> {
        let reg = self.ctl.registry();
        // Bound to the request the administrator looked at: its key's
        // SHA-256 must come with Authorize (the request may have expired
        // and come back with another key in between).
        let given = key.unwrap_or_default();
        let e = match reg.enrollments.get(site) {
            Some(e) if e.key_sha256.is_empty() || e.key_sha256 == given => e.clone(),
            Some(_) => {
                return Err(LinkError::invalid_parameter(
                    "key: not the key of the waiting request; look at it again",
                ))
            }
            // a broker seen only by its certificate (no request): by name
            None if reg
                .quarantine
                .contains_key(&crate::registry::broker_cn(site))
                && given.is_empty() =>
            {
                Default::default()
            }
            None => return Err(LinkError::not_found(format!("no request of {site}"))),
        };
        // the Via field, else what the broker asked for
        let via = match via.map(via_names) {
            Some(v) if !v.is_empty() => v,
            _ => e.via.clone(),
        };
        let cert = if !e.csr_pem.is_empty() {
            self.ctl
                .pki
                .sign_broker_csr(site, &e.csr_pem)
                .map_err(|e| LinkError::invalid_parameter(e.to_string()))?
        } else {
            e.cert_pem.clone()
        };
        self.admit_broker(site, via, e.key_sha256, cert, sub, AuditOp::Approve)
            .await?;
        Ok(None)
    }

    /// `sys/tokens ▸ Add Token {count, hours}` (as DSA's `/sys/tokens`): a
    /// token that admits a downstream broker at once; returned once, kept
    /// as its SHA-256.
    pub(super) async fn add_token(
        &self,
        a: AddToken,
        sub: &str,
    ) -> wyrm_link_sdk::Result<Option<Value>> {
        const LIMITS: &str = "count 0..1000000 (0: no limit), hours 0..87600 (0: never)";
        // `count` is a whole number (0 means no limit, so `0.5` is refused, never 0);
        // the struct bounds both
        let (count, hours) = (a.count.unwrap_or(1), a.hours.unwrap_or(24.0));
        // whole seconds, rounded up: a positive time is never "never"
        let valid_s = wyrm_core::value::whole((hours * 3600.0).ceil())
            .ok()
            .and_then(|s| u64::try_from(s).ok())
            .ok_or_else(|| LinkError::invalid_parameter(LIMITS))?;
        let id =
            secret::new_token().map_err(|e| LinkError::internal(e.to_string()))?[..12].to_owned();
        let secret_part = secret::new_token().map_err(|e| LinkError::internal(e.to_string()))?;
        let token = zeroize::Zeroizing::new(format!("{id}.{}", secret_part.as_str()));
        let now = now_s();
        let def = TokenDef {
            sha256: wyrm_core::hex::sha256_hex(token.as_bytes()),
            uses: count,
            expires: if valid_s == 0 { 0 } else { now + valid_s },
            created: now,
            by: sub.to_owned(),
        };
        self.ctl
            .apply(Op::AddToken {
                id: id.clone(),
                def,
            })
            .map_err(rejected)?;
        self.ctl.record(sub, AuditOp::TokenAdd, &id, Status::Ok, "");
        declare_tokens(&self.ctx, &self.ctl).await?;
        Ok(Some(Value::Map(BTreeMap::from([(
            "token".to_owned(),
            Value::Str(token.to_string()),
        )]))))
    }

    pub(super) async fn remove_token(
        &self,
        id: &str,
        sub: &str,
    ) -> wyrm_link_sdk::Result<Option<Value>> {
        self.ctl
            .apply(Op::RemoveToken(id.to_owned()))
            .map_err(rejected)?;
        self.ctl
            .record(sub, AuditOp::TokenRemove, id, Status::Ok, "");
        self.ctx.remove_node(&format!("tokens/{id}")).await?;
        Ok(None)
    }

    /// The registry key of a quarantine node: `broker:<site>` for a
    /// downstream broker, else the link CN.
    pub(super) fn quarantine_key(&self, node: &str) -> String {
        let cn = crate::registry::broker_cn(node);
        if self.ctl.registry().quarantine.contains_key(&cn) {
            cn
        } else {
            node.to_owned()
        }
    }

    pub(super) async fn reject(&self, cn: &str, sub: &str) -> wyrm_link_sdk::Result<()> {
        self.ctl
            .apply(Op::Reject(cn.to_owned()))
            .map_err(rejected)?;
        if let Some(site) = crate::registry::broker_site(cn) {
            self.ctl.enroll_forget(site);
        }
        self.ctl.record(sub, AuditOp::Reject, cn, Status::Ok, "");
        self.ctx
            .remove_node(&format!("quarantine/{}", quarantine_node(cn)))
            .await
    }
}

/// `sys/quarantine ▸ authorize | deauthorize` and `sys/quarantine/<node> ▸
/// approve | reject`: who waits there, admitted or refused.
pub(super) mod quarantine_actions {
    use super::*;

    pub(crate) async fn invoke(
        admin: &Admin,
        path: &str,
        rest: &[&str],
        action: &str,
        args: Value,
        sub: &str,
    ) -> wyrm_link_sdk::Result<Option<Value>> {
        match (rest, action) {
            ([node], "approve") => {
                let cn = admin.quarantine_key(node);
                // it must be in quarantine before its arguments are read
                if !admin.ctl.registry().quarantine.contains_key(&cn) {
                    return Err(LinkError::not_found(cn));
                }
                // a downstream broker declares only its key and the sites it relays
                let how = if crate::registry::broker_site(&cn).is_some() {
                    ApproveBroker::decode(args)?.into()
                } else {
                    Approve::decode(args)?
                };
                admin.approve(&cn, how, sub).await
            }
            ([], "authorize") => {
                let a = Authorize::decode(args)?;
                admin.approve(&a.dsid, a.how, sub).await
            }
            ([], "deauthorize") => {
                let a = Deauthorize::decode(args)?;
                admin.deauthorize(&a.link, sub).await
            }
            ([node], "reject") => {
                let cn = admin.quarantine_key(node);
                // in quarantine first, as `main` answered
                if !admin.ctl.registry().quarantine.contains_key(&cn) {
                    return Err(LinkError::invalid_parameter(format!(
                        "{cn} is not in quarantine"
                    )));
                }
                <()>::decode(args)?;
                admin.reject(&cn, sub).await.map(|_| None)
            }
            _ => Err(LinkError::not_supported(format!("{path}/~act/{action}"))),
        }
    }
}
