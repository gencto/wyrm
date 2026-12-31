//! Runtime links: `hello`, params, secrets, start and stop, removal,
//! grants, log levels, and the watch of their states.

use super::consent::LinkRights;
use super::*;

/// Token changes of links queued for [`watch_states`]; past them it reads the tokens again.
const LINK_STATE_FEED: usize = 1024;

/// `links/<id>/state` from liveliness (`downstream/<id>`), the supervisor and the
/// embedded table.
pub(super) async fn watch_states(ctl: Arc<Control>, ctx: LinkCtx, embedded: Running) {
    let down = format!("wy/{}/downstream/*", ctl.cfg.site);
    // an embedded link declares its token in this process: the handler runs on that
    // thread and never waits (`wyrm_link_sdk::feed`); what it dropped is read again
    let (handler, mut live) = wyrm_link_sdk::feed::bounded(LINK_STATE_FEED);
    let _live = match ctx
        .client()
        .liveliness()
        .declare_subscriber(&down)
        .history(true)
        .callback(handler)
        .await
    {
        Ok(s) => s,
        Err(e) => {
            warn!("cannot watch {down}: {e}");
            return;
        }
    };
    let id_of = |k: &str| k.rsplit('/').next().map(str::to_owned);
    let mut connected: HashSet<String> = HashSet::new();
    let mut shown: HashMap<String, usize> = HashMap::new();
    let mut told: Option<BTreeMap<String, String>> = None;
    let mut tick = tokio::time::interval(Duration::from_millis(250));
    // samples were dropped and the tokens are not read again yet: tried on
    // every tick until a read answers
    let mut reread = false;
    loop {
        tokio::select! {
            s = live.next() => match s {
                None => return,
                Some(Ok(s)) => {
                    if let Some(id) = id_of(s.key_expr().as_str()) {
                        match s.kind() {
                            zenoh::sample::SampleKind::Put => { connected.insert(id); }
                            zenoh::sample::SampleKind::Delete => { connected.remove(&id); }
                        }
                    }
                }
                Some(Err(wyrm_link_sdk::feed::Lost)) => reread = true,
            },
            _ = tick.tick() => {}
        }
        if reread {
            // the tokens there now are the state
            if let Ok(replies) = ctx.client().liveliness().get(&down).await {
                let mut now = HashSet::new();
                while let Ok(r) = replies.recv_async().await {
                    if let Some(id) = r.result().ok().and_then(|s| id_of(s.key_expr().as_str())) {
                        now.insert(id);
                    }
                }
                connected = now;
                reread = false;
            }
        }
        let running = embedded.ids();
        let faults = ctl.not_running();
        if told.as_ref() != Some(&faults) {
            let text: Vec<String> = faults.iter().map(|(id, w)| format!("{id}: {w}")).collect();
            let v = Value::Str(text.join("\n"));
            if ctx
                .update(NOT_RUNNING, v, Quality::Good, now_us())
                .await
                .is_ok()
            {
                told = Some(faults.clone());
            }
        }
        let reg = ctl.snapshot();
        for def in reg.links.values() {
            let up = connected.contains(&def.id);
            let state = match def.mode {
                Mode::Embedded if up => LinkState::Connected,
                Mode::Embedded if running.contains(&def.id) => LinkState::Starting,
                Mode::Embedded if faults.contains_key(&def.id) => LinkState::Failed,
                Mode::Embedded => LinkState::Stopped,
                Mode::External if up => LinkState::Connected,
                Mode::External => LinkState::Stopped,
                Mode::Process => match ctl.supervisor.state(&def.id) {
                    None if reg.stopped.contains(&def.id) => LinkState::Stopped,
                    None if faults.contains_key(&def.id) => LinkState::Failed,
                    None => LinkState::Installed,
                    Some(ProcState::Running(_)) if up => LinkState::Connected,
                    Some(ProcState::Running(_) | ProcState::Starting | ProcState::Backoff) => {
                        LinkState::Starting
                    }
                    Some(ProcState::Stopping) => LinkState::Stopping,
                    Some(ProcState::Stopped) => LinkState::Stopped,
                    Some(ProcState::Failed) => LinkState::Failed,
                },
            };
            let idx = state.index();
            if shown.get(&def.id) != Some(&idx) {
                let path = format!("links/{}/state", def.id);
                if ctx
                    .update(&path, Value::UInt(idx as u64), Quality::Good, now_us())
                    .await
                    .is_ok()
                {
                    shown.insert(def.id.clone(), idx);
                }
            }
        }
        if ctx.is_closed() {
            return;
        }
    }
}

/// May the version before this one be the next to open the files? What
/// `update.json` says ([`crate::release::UpdateFile::previous_may_start`]):
/// in a trial, from the moment a rollback is asked, and after a rollback
/// until the version it left current came up.
pub(super) fn previous_version_may_start(data_dir: &Path) -> bool {
    crate::release::UpdateFile::load(data_dir).is_some_and(|u| u.previous_may_start())
}

/// What an edit adds to a link: the packages whose components it did not run before.
struct Added {
    rights: LinkRights,
    accepted: Accepted,
    _claims: Vec<claims::PackageClaim>,
}

impl Admin {
    /// `sys ▸ get_permissions`: the gateway roles' grants, the links' grants
    /// and the rules of the router ACL, as rows.
    pub(super) fn permission_rows(&self) -> Value {
        let mut rows: Vec<Value> = self
            .ctl
            .role_grants()
            .map(|r| r.grants())
            .unwrap_or_default()
            .into_iter()
            .map(|(role, key, p)| perm_row("gateway", &role, &key, p.name()))
            .collect();
        for d in self.ctl.registry().links.values() {
            for g in &d.grants {
                rows.push(perm_row("link", &d.id, &g.path, g.perm.name()));
            }
        }
        rows.extend(acl_rows(&self.ctl.acl()));
        Value::Array(rows)
    }

    /// `links/<id> ▸ get_log`: the last lines a link logged, as rows; an
    /// external link logs on its own host.
    pub(super) fn link_log(&self, id: &str, a: GetLog) -> wyrm_link_sdk::Result<Option<Value>> {
        let (n, level, filter) = (a.lines(), a.level(), a.filter);
        let def = self.def(id)?;
        let lines = match def.mode {
            Mode::Process => self.ctl.supervisor.log_tail(id, n, level, &filter),
            Mode::Embedded => crate::logs::global()
                .map(|lc| lc.tail(n, level, &filter, Some(id)))
                .unwrap_or_default(),
            Mode::External => {
                return Err(LinkError::not_supported(
                    "an external link logs on its own host",
                ))
            }
        };
        Ok(Some(log_rows(lines)))
    }

    pub(super) async fn hello(&self, id: &str, a: Hello) -> wyrm_link_sdk::Result<Option<Value>> {
        let token = a.token.0.expose();
        let Some(def) = self.ctl.link_of_token(id, token).await else {
            self.ctl.record(
                &format!("link:{id}"),
                AuditOp::Hello,
                id,
                Status::PermissionDenied,
                "",
            );
            return Err(LinkError::new(Status::PermissionDenied, ""));
        };
        self.ctl
            .record(&format!("link:{id}"), AuditOp::Hello, id, Status::Ok, "");
        let mut reply = BTreeMap::new();
        reply.insert("params".into(), decode_params(&def.params));
        // a process link refuses a broker of a lower term than one it
        // served (ADR 0036, amendment 2026-12-16)
        reply.insert(
            replication::TERM.into(),
            Value::UInt(self.ctl.broker_term()),
        );
        // Over the link's own mTLS session only (ACL: CN `<id>` alone may
        // query this key); never logged.
        reply.insert(
            "secrets".into(),
            Value::Map(
                self.ctl
                    .secrets
                    .for_link(id)
                    .into_iter()
                    .map(|(k, v)| (k, Value::Bytes(v.to_vec())))
                    .collect(),
            ),
        );
        let (admin_keys, mut limited_keys) = self.ctl.link_trust();
        limited_keys.extend(self.ctl.section_keys(id, &self.ctl.link_grants(&def)));
        // a file-store link the host named takes the broker's `send`
        limited_keys.extend(self.ctl.backup_sender_key(id));
        reply.insert(
            "admin_keys".into(),
            Value::Array(
                admin_keys
                    .iter()
                    .map(|k| Value::Bytes(k.to_bytes().to_vec()))
                    .collect(),
            ),
        );
        let (free, bound, prefixed) = hello_keys(&limited_keys);
        reply.insert("limited_keys".into(), Value::Array(free));
        reply.insert("bound_keys".into(), Value::Array(bound));
        reply.insert("prefix_keys".into(), Value::Array(prefixed));
        reply.insert(
            "grants".into(),
            Value::Array(
                self.ctl
                    .link_grants(&def)
                    .into_iter()
                    .map(|(path, perm)| {
                        Value::Array(vec![Value::Str(path), Value::UInt(perm.code().into())])
                    })
                    .collect(),
            ),
        );
        Ok(Some(Value::Map(reply)))
    }

    /// New params for a runtime-installed link (validated, linted, kept in
    /// the history), then a restart so the link runs them. Replies the new
    /// `rev`. Links from `wyrmd.json5` are edited there. For a package whose
    /// component it runs from now on it asks as an install does ([`Self::added_by`]).
    pub(super) async fn update_params(
        &self,
        id: &str,
        params: Value,
        accept: bool,
        sub: &str,
        op: AuditOp,
    ) -> wyrm_link_sdk::Result<Option<Value>> {
        let def = self.def(id)?;
        if def.origin == Origin::Config {
            return Err(LinkError::not_supported(
                "defined in wyrmd.json5; change it there",
            ));
        }
        crate::secrets::lint_params(&params, "params")
            .map_err(|e| LinkError::invalid_parameter(e.to_string()))?;
        if def.driver == AGENT_DRIVER {
            check_agent_refs(&params)?;
        }
        // A process package's params are its binary's to parse (at `hello`):
        // the broker cannot know their type, so they are not checked here, as
        // at install. Every other link is checked by the driver it runs on (a
        // `wasm` package by its component's world).
        let process_package = def
            .driver
            .strip_prefix(packages::DRIVER_PREFIX)
            .and_then(|n| self.ctl.registry().packages.get(n).map(|p| p.kind))
            == Some(PackageKind::Process);
        let checks = def.mode != Mode::External && !process_package;
        let checks = checks.then(|| def.driver.clone());
        let (host, new) = (self.ctl.host_of(&def), params.clone());
        self.ctl
            .looks(move |ctl| {
                if let Some(driver) = checks {
                    ctl.host.validate(&driver, &new)?;
                    ctl.host.components_fit(&driver, &new)?;
                }
                ctl.check_roots(&host, &new)
            })
            .await??;
        let added = self.added_by(&def, &params, accept).await?;
        // what was looked at is what is edited, and no operation takes the link until it is
        let edit = self.ctl.edit_of(&def)?;
        let old_params = decode_params(&def.params);
        let drops_key =
            def.driver == AGENT_DRIVER && !agent_keys_to_drop(&old_params, &params).is_empty();
        if drops_key {
            // before the new base is stored: a key that cannot be dropped refuses the edit
            self.ctl
                .drop_agent_key_on_new_base(id, &old_params, &params, sub)
                .map_err(|e| {
                    LinkError::internal(format!(
                        "the agent's API key for the old api_base cannot be dropped ({e}); \
                         nothing changed"
                    ))
                })?;
        }
        let new = encode_params(&params)?;
        let applied = self.ctl.apply(match &added {
            Some(added) => self.onto(&def, added, new)?,
            None => Op::Update {
                id: id.to_owned(),
                mode: def.mode,
                params: new,
            },
        });
        if let Err(e) = applied {
            if drops_key {
                // the base did not change, but the key is gone: the audit says both
                self.ctl.record(
                    sub,
                    op,
                    id,
                    Status::InvalidParameter,
                    &format!(
                        "refused ({e}); the params stay, the API key dropped for this edit \
                         stays dropped: enter it again"
                    ),
                );
            }
            return Err(rejected(e));
        }
        let rev = self.def(id)?.rev;
        self.ctl
            .record(sub, op, id, Status::Ok, &format!("rev {rev}"));
        if let Some(added) = &added {
            self.note_added(&def, added, sub);
        }
        drop((edit, added));
        if def.driver == AGENT_DRIVER {
            // allowed_prefixes scope its key in every link's trust list
            self.ctl.schedule_reload(Rebuild::AgentKey, id);
        } else if def.mode != Mode::External {
            self.restart_link(id, sub).await?;
        }
        Ok(Some(Value::UInt(rev.into())))
    }

    /// The packages whose components link `def` runs with `params` and not with those it has: they
    /// are this edit's, and their asks are answered. `None`: there is none.
    async fn added_by(
        &self,
        def: &LinkDef,
        params: &Value,
        accept: bool,
    ) -> Result<Option<Added>, LinkError> {
        let had = params_reach::packages_of(def);
        let mut names = params_reach::packages_in(&def.driver, def.mode, params);
        names.retain(|name| !had.contains(name));
        if names.is_empty() {
            return Ok(None);
        }
        self.ctl.as_stored(&names)?;
        let claims = self.ctl.claim_packages(&names)?;
        let reg = self.ctl.registry();
        let of = Owner::Link(def.id.clone());
        let (mut asks, mut said, mut more) = (Asks::default(), Vec::new(), Vec::new());
        for p in names.iter().filter_map(|name| reg.packages.get(name)) {
            let mut caps = self.ctl.capabilities_here(p)?;
            if let Some(c) = &mut caps {
                // the person writes the params, `net` too
                c.net.clear();
            }
            let marks = self.ctl.marks_here(p).await;
            let links = std::slice::from_ref(def);
            let change = self
                .ctl
                .asks_of_change(links, None, p, caps.as_ref(), marks);
            let of_package = change.await?;
            if !of_package.is_empty() {
                let words = of_package.words().join("; ");
                said.push(format!("package {} asks for: {words}", p.name));
            }
            asks.append(of_package);
            let (grants, _net) = updates::missing_rights(def, p, caps.as_ref());
            let host = self.ctl.host_missing(def, p);
            more.push(LinkRights { host, grants });
        }
        let accepted = asks.answer(of.clone(), accept).map_err(|_said| {
            LinkError::invalid_parameter(format!(
                "{}. The link stays as it is: read it, then ask again with Accept Requested Rights",
                said.join(". ")
            ))
        })?;
        let mut rights = LinkRights::default();
        for r in more {
            accepted.covers(&of, &updates::as_asks(&r.grants, &[], &r.host))?;
            rights = rights.and(r);
        }
        Ok(Some(Added {
            rights,
            accepted,
            _claims: claims,
        }))
    }

    /// The step that gives the link `def` its new `params` and what was accepted for the packages
    /// of `added`, under its `Edit`.
    fn onto(&self, def: &LinkDef, added: &Added, params: Vec<u8>) -> Result<Op, LinkError> {
        added.accepted.check(&Owner::Link(def.id.clone()));
        let LinkRights { host, grants } = &added.rights;
        if !grants.is_empty() {
            self.ctl
                .ensure_requester_seed(&def.id)
                .map_err(|e| LinkError::internal(e.to_string()))?;
        }
        Ok(Op::UpdateOnto {
            id: def.id.clone(),
            mode: def.mode,
            params,
            host: (!host.is_empty()).then(|| self.ctl.host_of(def).with(host)),
            grants: grants.clone(),
        })
    }

    /// The audit records of what [`Self::onto`] gave, and the rebuild for it.
    fn note_added(&self, def: &LinkDef, added: &Added, sub: &str) {
        let LinkRights { host, grants } = &added.rights;
        if !host.is_empty() {
            let all = self.ctl.host_of(def).with(host);
            self.ctl.record_host(&def.id, &all, sub);
        }
        for g in grants {
            let what = format!("{} {}", g.path, g.perm.name());
            self.ctl
                .record(sub, AuditOp::LinkGrant, &def.id, Status::Ok, &what);
        }
        if !grants.is_empty() {
            self.ctl.schedule_reload(Rebuild::Grants, &def.id);
        }
    }

    /// Previous params (oldest first) and the current one: `[{rev, params}]`.
    pub(super) fn params_history(&self, id: &str) -> wyrm_link_sdk::Result<Option<Value>> {
        let def = self.def(id)?;
        let reg = self.ctl.registry();
        let entry = |rev: u32, params: &[u8]| {
            let mut m = BTreeMap::new();
            m.insert("rev".to_owned(), Value::UInt(rev.into()));
            m.insert("params".to_owned(), decode_params(params));
            Value::Map(m)
        };
        let mut out: Vec<Value> = reg
            .history
            .get(id)
            .into_iter()
            .flatten()
            .map(|(r, p)| entry(*r, p))
            .collect();
        out.push(entry(def.rev, &def.params));
        Ok(Some(Value::Array(out)))
    }

    /// Stores one secret; the link sees it on its next start (`hello`).
    /// Replies with the secret names, never the values.
    pub(super) fn set_secret(
        &self,
        id: &str,
        a: SetSecret,
        sub: &str,
    ) -> wyrm_link_sdk::Result<Option<Value>> {
        self.def(id)?;
        let name = secret_name(&a.name)?;
        self.ctl
            .secrets
            .set(id, name, a.value.0.expose())
            .map_err(|e| LinkError::internal(e.to_string()))?;
        self.ctl
            .record(sub, AuditOp::SetSecret, id, Status::Ok, name);
        self.reload_if_agent(id);
        Ok(Some(self.secret_names(id)))
    }

    pub(super) fn delete_secret(
        &self,
        id: &str,
        a: DeleteSecret,
        sub: &str,
    ) -> wyrm_link_sdk::Result<Option<Value>> {
        self.def(id)?;
        let name = secret_name(&a.name)?;
        let had = self
            .ctl
            .secrets
            .remove(id, name)
            .map_err(|e| LinkError::internal(e.to_string()))?;
        if !had {
            return Err(LinkError::not_found(name.to_owned()));
        }
        self.ctl
            .record(sub, AuditOp::DeleteSecret, id, Status::Ok, name);
        self.reload_if_agent(id);
        Ok(Some(self.secret_names(id)))
    }

    pub(super) fn secret_names(&self, id: &str) -> Value {
        Value::Array(
            self.ctl
                .secrets
                .names(id)
                .into_iter()
                .map(Value::Str)
                .collect(),
        )
    }

    pub(super) fn def(&self, id: &str) -> wyrm_link_sdk::Result<LinkDef> {
        self.ctl
            .registry()
            .links
            .get(id)
            .cloned()
            .ok_or_else(|| LinkError::not_found(id.to_owned()))
    }

    fn lifecycle(&self) -> Lifecycle {
        Lifecycle {
            ctl: self.ctl.clone(),
            embedded: self.embedded.clone(),
            ctx: self.ctx.clone(),
        }
    }

    pub(super) async fn start_link(&self, id: &str, sub: &str) -> wyrm_link_sdk::Result<()> {
        let (l, id, sub) = (self.lifecycle(), id.to_owned(), sub.to_owned());
        to_the_end(async move { l.start(&id, &sub).await }).await
    }

    /// Start a link again after a step that stopped it (an edit, an update of its package, a
    /// restore), unless an operator had stopped it: it stays stopped until `start`.
    pub(super) async fn resume_link(&self, id: &str, sub: &str) -> wyrm_link_sdk::Result<()> {
        let (l, id, sub) = (self.lifecycle(), id.to_owned(), sub.to_owned());
        to_the_end(async move { l.resume(&id, &sub).await }).await
    }

    /// Stop the link and start it again as [`resume_link`](Self::resume_link) does, as one
    /// piece of work: who asked for an edit may stop waiting while the link stops, and it
    /// starts again all the same.
    pub(super) async fn restart_link(&self, id: &str, sub: &str) -> wyrm_link_sdk::Result<()> {
        let (l, id, sub) = (self.lifecycle(), id.to_owned(), sub.to_owned());
        to_the_end(async move {
            l.stop(&id, &sub).await?;
            l.resume(&id, &sub).await
        })
        .await
    }

    /// Keep whether an operator stopped the link (`start` and `stop` only).
    pub(super) fn mark_stopped(&self, id: &str, stopped: bool) -> wyrm_link_sdk::Result<()> {
        if self.ctl.registry().stopped.contains(id) == stopped {
            return Ok(());
        }
        self.ctl
            .apply(Op::SetLinkStopped {
                id: id.to_owned(),
                stopped,
            })
            .map_err(rejected)
    }

    pub(super) async fn stop_link(&self, id: &str, sub: &str) -> wyrm_link_sdk::Result<()> {
        let (l, id, sub) = (self.lifecycle(), id.to_owned(), sub.to_owned());
        to_the_end(async move { l.stop(&id, &sub).await }).await
    }

    pub(super) async fn remove(&self, id: &str, sub: &str) -> wyrm_link_sdk::Result<()> {
        if self.unlink(id, sub).await? {
            self.ctl.schedule_reload(Rebuild::Links, id);
        }
        self.clean_link(id).await
    }

    /// DSA `clearConns`: forget the runtime-installed external links that
    /// are not connected now. Their ids are retired like any removed remote
    /// link (ADR 0006): a device needs a new id to come back. Replies the
    /// removed ids, nothing when there were none.
    pub(super) async fn clear_conns(&self, sub: &str) -> wyrm_link_sdk::Result<Option<Value>> {
        let key = format!("wy/{}/downstream/*", self.ctl.cfg.site);
        let replies = self
            .ctx
            .client()
            .liveliness()
            .get(&key)
            .timeout(Duration::from_secs(2))
            .await
            .map_err(|e| LinkError::internal(format!("link presence: {e}")))?;
        let mut up = HashSet::new();
        while let Ok(r) = replies.recv_async().await {
            if let Ok(s) = r.result() {
                if let Some(id) = s.key_expr().as_str().rsplit('/').next() {
                    up.insert(id.to_owned());
                }
            }
        }
        let gone: Vec<String> = self
            .ctl
            .registry()
            .links
            .values()
            .filter(|d| {
                d.mode == Mode::External && d.origin == Origin::Runtime && !up.contains(&d.id)
            })
            .map(|d| d.id.clone())
            .collect();
        let (mut reload, mut failed) = (false, None);
        let mut unlinked = Vec::new();
        for id in &gone {
            match self.unlink(id, sub).await {
                Ok(r) => reload |= r,
                Err(e) => {
                    failed = Some(e);
                    break;
                }
            }
            unlinked.push(id);
        }
        if reload {
            self.ctl.schedule_reload(Rebuild::Links, "clear_conns");
        }
        for id in unlinked {
            self.clean_link(id).await?;
        }
        if let Some(e) = failed {
            return Err(e);
        }
        Ok((!gone.is_empty()).then(|| Value::Array(gone.into_iter().map(Value::Str).collect())))
    }

    /// Remove a runtime-installed link with its rights; `true` if the ACL must be rebuilt.
    /// The caller asks for that, and then for [`Self::clean_link`].
    async fn unlink(&self, id: &str, sub: &str) -> wyrm_link_sdk::Result<bool> {
        let def = self.def(id)?;
        if def.origin == Origin::Config {
            return Err(LinkError::not_supported(
                "defined in wyrmd.json5; remove it there",
            ));
        }
        if def.mode != Mode::External {
            self.stop_link(id, sub).await?;
        }
        self.ctl
            .secrets
            .drop_link(id)
            .map_err(|e| LinkError::internal(e.to_string()))?;
        let points = crate::restore_point::dir_of_link(&self.ctl.restore_root(), id);
        let trash = self
            .ctl
            .apply_and_set_aside(
                Op::Remove(id.to_owned()),
                self.ctl.link_dir(id).into_iter().chain(points),
            )
            .map_err(rejected)?;
        // from here to the end nothing waits: a caller that goes away skips nothing
        self.revoke_link_grants(id, sub);
        self.ctl.record(sub, AuditOp::Remove, id, Status::Ok, "");
        self.ctl.empty(trash, sub, AuditOp::Remove, id);
        self.ctl.supervisor.forget_log(id);
        self.ctl.held.forget(id);
        if let Some(lc) = crate::logs::global() {
            let _ = lc.set_link_level(id, None);
        }
        Ok(
            def.mode.is_remote()
                || def.driver == AGENT_DRIVER
                || self.ctl.cfg.per_link_router_rules,
        )
    }

    /// What a removed link leaves in the tree.
    async fn clean_link(&self, id: &str) -> wyrm_link_sdk::Result<()> {
        let node = self.ctx.remove_node(&format!("links/{id}")).await;
        updates::publish_count(&self.ctx, &self.ctl).await;
        node
    }

    /// When a link goes (Deauthorize, Remove): revoke every gateway grant
    /// on exactly its branch that gives a role more than its other grants
    /// would (the Authorize `group` grant, or a widening one made by hand),
    /// so a CN authorized again starts without them. Restrictive overrides
    /// stay.
    pub(super) fn revoke_link_grants(&self, id: &str, sub: &str) {
        let Some(roles) = self.ctl.role_grants() else {
            return;
        };
        let site = &self.ctl.cfg.site;
        let keys = [
            format!("wy/{{site}}/downstream/{id}/**"),
            format!("wy/{site}/downstream/{id}/**"),
        ];
        match roles.revoke_widening(&keys, &format!("wy/{site}/downstream/{id}/~val")) {
            Ok(gone) => {
                for (role, key, p) in gone {
                    self.ctl.record(
                        sub,
                        AuditOp::UpdatePermissions,
                        &role,
                        Status::Ok,
                        &format!("{key} none (was {}; link {id} gone)", p.name()),
                    );
                }
            }
            Err(e) => warn!(link = %id, "grants not revoked: {e}"),
        }
    }

    /// `links/<id>/~act/grant`: one requester grant of a link. The router
    /// ACL (process and external links) and every link's trust list follow
    /// on the rebuild, which also starts embedded links again with the new
    /// grants. A running process link takes its grants and requester key
    /// only in its first `hello` (a rebuild leaves it running), so it is
    /// restarted here when its grants changed (a repeated grant does not).
    /// `busy` while an operation holds the link or its package.
    pub(super) async fn grant(
        &self,
        id: &str,
        path: &str,
        level: Perm,
        sub: &str,
    ) -> wyrm_link_sdk::Result<()> {
        let edit = self.ctl.claim_edit(id)?;
        let changed = self.set_grant(id, path, level, sub)?;
        drop(edit);
        if changed {
            self.restart_for_grants(id, sub).await?;
        }
        self.ctl.schedule_reload(Rebuild::Grants, id);
        Ok(())
    }

    /// Applies one grant of link `id` and audits it; `true` when its grants changed.
    pub(super) fn set_grant(
        &self,
        id: &str,
        path: &str,
        level: Perm,
        sub: &str,
    ) -> wyrm_link_sdk::Result<bool> {
        let sorted = |mut g: Vec<crate::registry::LinkGrant>| {
            g.sort();
            g
        };
        let before = sorted(self.def(id)?.grants);
        if level != Perm::None {
            crate::registry::check_grant(path, level).map_err(LinkError::from)?;
        }
        self.ctl
            .apply(Op::SetLinkGrant {
                id: id.to_owned(),
                path: path.to_owned(),
                level: level.code(),
            })
            .map_err(rejected)?;
        let def = self.def(id)?;
        self.ctl
            .ensure_requester_key(&def)
            .map_err(|e| LinkError::internal(e.to_string()))?;
        self.ctl.record(
            sub,
            AuditOp::LinkGrant,
            id,
            Status::Ok,
            &format!("{path} {}", level.name()),
        );
        Ok(sorted(def.grants) != before)
    }

    /// A sink was added, edited or removed (ADR 0026): its link needs a
    /// requester key and the grant on its sink's node. A process link takes
    /// both only in its first `hello`, so the links of every sink start
    /// again (sinks change rarely); embedded links, the trust lists and the
    /// ACL follow with a rebuild.
    pub(super) async fn sinks_changed(&self, sub: &str) -> wyrm_link_sdk::Result<()> {
        let links: BTreeSet<String> = self
            .ctl
            .registry()
            .historian
            .sinks
            .values()
            .map(|s| s.link.clone())
            .collect();
        for id in links {
            self.ctl
                .ensure_requester_seed(&id)
                .map_err(|e| LinkError::internal(e.to_string()))?;
            self.restart_for_grants(&id, sub).await?;
        }
        self.ctl.schedule_reload(Rebuild::Grants, "history sinks");
        Ok(())
    }

    /// New grants of a running process link: it takes them (and its requester key) only in its
    /// first `hello`, and a rebuild leaves it running, so it starts again. Embedded links start
    /// again with the rebuild. A start that fails still leaves the rebuild scheduled.
    pub(super) async fn restart_for_grants(
        &self,
        id: &str,
        sub: &str,
    ) -> wyrm_link_sdk::Result<()> {
        let def = self.def(id)?;
        if def.mode != Mode::Process || self.ctl.supervisor.state(id).is_none() {
            return Ok(());
        }
        // it runs, so no operator stopped it: `restart_link` starts it
        if let Err(e) = self.restart_link(id, sub).await {
            self.ctl.schedule_reload(Rebuild::Grants, id);
            return Err(e);
        }
        Ok(())
    }

    /// `links/<id>/log_level`: an embedded link's span directive in the
    /// broker filter; a process link's `RUST_LOG`, applied by a restart, which the health check of
    /// an update would take for a fault: `busy` until it ends.
    pub(super) async fn set_link_log_level(
        &self,
        id: &str,
        level: Option<LogLevel>,
        sub: &str,
    ) -> wyrm_link_sdk::Result<()> {
        let def = self.def(id)?;
        let edit = match def.mode {
            Mode::Process => self.ctl.claim_edit(id)?,
            Mode::Embedded | Mode::External => self.ctl.claim_edit_in_check(id)?,
        };
        self.ctl
            .apply(Op::SetLogLevel {
                link: Some(id.to_owned()),
                level,
            })
            .map_err(rejected)?;
        drop(edit);
        match def.mode {
            Mode::Embedded => {
                if let Some(lc) = crate::logs::global() {
                    lc.set_link_level(id, level).map_err(LinkError::from)?;
                }
            }
            Mode::Process => {
                if self.ctl.supervisor.state(id).is_some() {
                    self.restart_link(id, sub).await?;
                }
            }
            Mode::External => {}
        }
        let shown = level.map_or("default", LogLevel::name);
        self.ctl
            .record(sub, AuditOp::LogLevel, id, Status::Ok, shown);
        let idx = link_levels().iter().position(|l| l == shown).unwrap_or(0);
        self.ctx
            .update(
                &format!("links/{id}/log_level"),
                Value::UInt(idx as u64),
                Quality::Good,
                now_us(),
            )
            .await
    }
}

/// The limited keys of a `hello` reply, as its three fields `limited_keys`, `bound_keys` and
/// `prefix_keys`. An entry is `[key, cap, scopes]`; a key bound to one subject goes in
/// `bound_keys` as `[key, cap, scopes, subject]` (a link built before subjects ignores that
/// field and so never trusts it); a key bound to the subjects of one prefix goes in
/// `prefix_keys` as `[key, cap, scopes, prefix]` and once more in `limited_keys` without its
/// prefix: a link built before that field trusts the key as it did (for any subject), a link
/// that knows it drops the copy and trusts the key for its subjects alone.
fn hello_keys(keys: &[wyrm_link_sdk::LimitedKey]) -> (Vec<Value>, Vec<Value>, Vec<Value>) {
    use wyrm_link_sdk::Subject;
    let entry = |l: &wyrm_link_sdk::LimitedKey, subject: Option<&str>| {
        let mut e = vec![
            Value::Bytes(l.key.to_bytes().to_vec()),
            Value::UInt(l.cap.code().into()),
            Value::Array(l.scopes.iter().cloned().map(Value::Str).collect()),
        ];
        e.extend(subject.map(Value::from));
        Value::Array(e)
    };
    let (mut free, mut bound, mut prefixed) = (Vec::new(), Vec::new(), Vec::new());
    for l in keys {
        match &l.subject {
            Subject::Any => free.push(entry(l, None)),
            Subject::Is(s) => bound.push(entry(l, Some(s))),
            // no prefix is no binding
            Subject::Prefix(p) if p.is_empty() => free.push(entry(l, None)),
            Subject::Prefix(p) => {
                free.push(entry(l, None));
                prefixed.push(entry(l, Some(p)));
            }
        }
    }
    (free, bound, prefixed)
}

/// What starts and stops a link. It holds nothing of the responder, so its work runs in a task
/// of its own ([`to_the_end`]).
#[derive(Clone)]
pub(super) struct Lifecycle {
    pub(super) ctl: Arc<Control>,
    pub(super) embedded: Running,
    pub(super) ctx: LinkCtx,
}

impl Lifecycle {
    fn def(&self, id: &str) -> wyrm_link_sdk::Result<LinkDef> {
        self.ctl
            .registry()
            .links
            .get(id)
            .cloned()
            .ok_or_else(|| LinkError::not_found(id.to_owned()))
    }

    async fn start(&self, id: &str, sub: &str) -> wyrm_link_sdk::Result<()> {
        let def = self.def(id)?;
        if let Some(why) = self.ctl.link_hold(id) {
            return Err(LinkError::invalid_parameter(why));
        }
        match def.mode {
            Mode::Embedded => self.embedded.start(&self.ctl, &self.ctx, &def).await?,
            Mode::Process => {
                let spec = self.ctl.proc_spec_off(&def).await?;
                self.ctl.supervisor.start(spec);
            }
            Mode::External => return Err(LinkError::not_supported("external links run elsewhere")),
        }
        self.ctl.record(sub, AuditOp::Start, id, Status::Ok, "");
        Ok(())
    }

    pub(super) async fn resume(&self, id: &str, sub: &str) -> wyrm_link_sdk::Result<()> {
        if self.ctl.registry().stopped.contains(id) {
            return Ok(());
        }
        self.start(id, sub).await
    }

    pub(super) async fn stop(&self, id: &str, sub: &str) -> wyrm_link_sdk::Result<()> {
        let def = self.def(id)?;
        match def.mode {
            Mode::Embedded => self.embedded.stop(id).await,
            Mode::Process => self.ctl.supervisor.stop(id).await,
            Mode::External => return Err(LinkError::not_supported("external links run elsewhere")),
        }
        self.ctl.record(sub, AuditOp::Stop, id, Status::Ok, "");
        Ok(())
    }
}

/// Run `work` to its end in a task of its own, and wait for it. Who asked may stop waiting: the
/// time of an action ends and the SDK drops its handler. A start cut half way would leave a
/// link that is wanted neither waiting nor running, a stop cut half way a link half stopped,
/// and an edit that had stopped its link would not start it again.
pub(super) async fn to_the_end<T: Send + 'static>(
    work: impl std::future::Future<Output = wyrm_link_sdk::Result<T>> + Send + 'static,
) -> wyrm_link_sdk::Result<T> {
    tokio::spawn(work).await.unwrap_or_else(|e| {
        Err(LinkError::internal(format!(
            "the work on the link ended: {e}"
        )))
    })
}

/// `sys/links/<id> ▸ …`: the actions of one link. The link must exist
/// before anything else is said about it, whatever the arguments are
/// (`hello` answers for itself: an unknown id is a refused handshake).
pub(super) mod link_actions {
    use super::*;

    pub(crate) async fn invoke(
        admin: &Admin,
        path: &str,
        id: &str,
        action: &str,
        args: Value,
        who: &Caller,
        sub: &str,
    ) -> wyrm_link_sdk::Result<Option<Value>> {
        match action {
            "hello" => admin.hello(id, Hello::decode(args)?).await,
            // a link's actions: the link first, whatever the arguments are
            // (`hello` answers for itself: an unknown id is a refused handshake)
            _ if admin.def(id).is_err() => Err(LinkError::not_found(id.to_owned())),
            // a link that an operation holds (an update of its package with
            // its check, a rollback, a restore of the link) is that
            // operation's to stop and start (ADR 0048 §1.9): `busy` until it ends
            "start" | "stop" | "remove" | "update" | "rollback" | "accept_grants"
            | "use_package"
                if admin.ctl.link_busy(id).is_some() =>
            {
                Err(admin.ctl.link_busy(id).unwrap_or_else(|| {
                    LinkError::new(Status::Busy, "the link is being updated or restored")
                }))
            }
            "start" => {
                let a = Start::decode(args)?;
                // a link held after a rollback that did not restore its data
                // starts only when the operator says so (ADR 0048 §1.6)
                if a.force && admin.ctl.release_hold(id) {
                    admin.ctl.record(
                        sub,
                        AuditOp::Start,
                        id,
                        Status::Ok,
                        "forced: the hold is lifted",
                    );
                }
                // before the start: a link that does not come up now is still to run
                admin.mark_stopped(id, false)?;
                admin.start_link(id, sub).await.map(|_| None)
            }
            "stop" => {
                <()>::decode(args)?;
                // before the stop, which waits for a start under way: the mark holds also
                // when the caller gave up waiting
                if admin.def(id)?.mode != Mode::External {
                    admin.mark_stopped(id, true)?;
                }
                admin.stop_link(id, sub).await.map(|()| None)
            }
            "remove" => {
                <()>::decode(args)?;
                admin.remove(id, sub).await.map(|_| None)
            }
            "update" => {
                let a = UpdateParams::decode(args)?;
                admin
                    .update_params(id, Value::Map(a.params), a.accept, sub, AuditOp::Update)
                    .await
            }
            "history" => {
                <()>::decode(args)?;
                admin.params_history(id)
            }
            "grant" => {
                let a = Grant::decode(args)?;
                admin
                    .grant(id, &a.path, a.level.perm(), sub)
                    .await
                    .map(|_| None)
            }
            "accept_grants" => {
                <()>::decode(args)?;
                admin.accept_grants(id, sub).await
            }
            "use_package" => admin.use_package(id, UsePackage::decode(args)?, sub).await,
            "get_log" => admin.link_log(id, GetLog::decode(args)?),
            "rollback" => {
                let Rollback { rev, accept } = Rollback::decode(args)?;
                let old = admin
                    .ctl
                    .registry()
                    .history
                    .get(id)
                    .and_then(|h| h.iter().find(|(r, _)| *r == rev).cloned())
                    .ok_or_else(|| LinkError::not_found(format!("{id} rev {rev}")))?;
                admin
                    .update_params(id, decode_params(&old.1), accept, sub, AuditOp::Rollback)
                    .await
            }
            // the link must exist before its arguments are read
            "set_secret" => admin.set_secret(id, SetSecret::decode(args)?, sub),
            "delete_secret" => admin.delete_secret(id, DeleteSecret::decode(args)?, sub),
            "secrets" => {
                <()>::decode(args)?;
                Ok(Some(admin.secret_names(id)))
            }
            "backup" => {
                // the link must exist before anything is said about it
                admin.def(id)?;
                let a = backups::BackupLink::decode(args)?;
                let job = admin
                    .ctl
                    .backup_start(backups::link_request(a, id, who.signer.is_some()), sub)?;
                backups::show_job(&admin.ctx, &admin.ctl, &job).await;
                Ok(Some(Value::Map(BTreeMap::from([(
                    "id".to_owned(),
                    Value::Str(job),
                )]))))
            }
            _ => Err(LinkError::not_supported(format!("{path}/~act/{action}"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wyrm_link_sdk::{LimitedKey, Subject};

    /// `hello` sends a key in the field of its binding; a key bound to a prefix also as a
    /// free entry, for a link built before `prefix_keys`.
    #[test]
    fn hello_sorts_keys_by_their_binding() {
        let key = |seed: u8, subject: Subject| LimitedKey {
            key: ed25519_dalek::SigningKey::from_bytes(&[seed; 32]).verifying_key(),
            cap: Perm::Write,
            scopes: vec!["wy/s/downstream".into()],
            subject,
        };
        let keys = [
            key(1, Subject::Any),
            key(2, Subject::Is("link:rec".into())),
            key(3, Subject::flows()),
            key(4, Subject::Prefix(String::new())),
        ];
        let (free, bound, prefixed) = hello_keys(&keys);
        let entry = |k: &LimitedKey, subject: Option<&str>| {
            let mut e = vec![
                Value::Bytes(k.key.to_bytes().to_vec()),
                Value::UInt(Perm::Write.code().into()),
                Value::Array(vec![Value::from("wy/s/downstream")]),
            ];
            e.extend(subject.map(Value::from));
            Value::Array(e)
        };
        assert_eq!(
            free,
            [
                entry(&keys[0], None),
                entry(&keys[2], None),
                entry(&keys[3], None)
            ]
        );
        assert_eq!(bound, [entry(&keys[1], Some("link:rec"))]);
        assert_eq!(prefixed, [entry(&keys[2], Some("flow:"))]);
    }
}
