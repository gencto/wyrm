//! [`Link`] for [`Admin`]: start, sets and invokes on `sys/**`.

use super::backups::backup_actions;
use super::updates::package_actions;
use super::*;

impl Link for Admin {
    const NAME: &'static str = "admin";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");
    type Config = AdminStart;

    async fn start(cfg: AdminStart, ctx: LinkCtx) -> wyrm_link_sdk::Result<Self> {
        // `sys` itself describes the broker (spec README rule 4: `proto`).
        ctx.declare_node(
            "",
            NodeMeta {
                is: Some(Profile::Code(is_code::LINK)),
                ..Default::default()
            }
            .attr("driver", "admin")
            .attr("version", env!("CARGO_PKG_VERSION"))
            .attr("site", cfg.ctl.cfg.site.as_str())
            .attr("proto", u64::from(wyrm_core::PROTO_VERSION)),
        )
        .await?;
        declare_sys_values(&ctx, &cfg.ctl).await?;
        declare_sys_actions(&ctx, &cfg.ctl).await?;
        declare_peers(&ctx, &cfg.ctl).await?;
        publish_overlays(&ctx, &cfg.ctl).await?;
        signers::publish_signing_keys(&ctx, &cfg.ctl).await?;
        declare_links_node(&ctx, &cfg.ctl).await?;
        ctx.declare_action(
            "links",
            "install",
            Install::action()
                .display("From driver")
                .group(INSTALL_GROUP)
                // The drivers this broker hosts, so a UI can list them
                // (WYRM Studio's Add a link, docs/studio.md §7.3).
                .shown("driver", |p| p.choices(cfg.ctl.host.drivers()))
                // the component of a package is read for its marks
                .timeout_ms(INSTALL_TIMEOUT_MS)
                .result(ActionResult::Type(TypeCode::Map))
                .level(Perm::Config),
        )
        .await?;
        ctx.declare_action(
            "links",
            "install_zip",
            install_meta::<InstallZip>("From ZIP"),
        )
        .await?;
        ctx.declare_action(
            "links",
            "install_url",
            install_meta::<InstallUrl>("From URL"),
        )
        .await?;
        ctx.declare_action(
            "links",
            "install_git",
            install_meta::<InstallGit>("From Git"),
        )
        .await?;
        ctx.declare_action(
            "links",
            "install_wasm",
            install_meta::<InstallWasm>("From WASM"),
        )
        .await?;
        declare_repo_action(&ctx, &cfg.ctl).await?;
        let reg = cfg.ctl.registry();
        for def in reg.links.values() {
            declare_link(&ctx, def).await?;
            updates::declare_restore_points(&ctx, &cfg.ctl, &def.id).await?;
        }
        // Downstream brokers ask for a certificate and come in as DSA links
        // do: token, allow_all_links or quarantine (ADR 0015).
        if cfg.ctl.config_peers().enroll {
            ctx.declare_action(
                "",
                "enroll",
                // open (see `open_actions`); level none hides it from people
                Enroll::action()
                    .level(Perm::None)
                    .result(ActionResult::Type(TypeCode::Map)),
            )
            .await?;
            declare_tokens(&ctx, &cfg.ctl).await?;
        }
        ctx.declare_node("packages", NodeMeta::folder()).await?;
        for p in reg.packages.values() {
            declare_package(&ctx, &cfg.ctl, p).await?;
        }
        ctx.declare_node("profiles", NodeMeta::folder()).await?;
        ctx.declare_action(
            "profiles",
            "put",
            PutProfile::action()
                .display("Put profile")
                .group(GROUP_NEW)
                .level(Perm::Config),
        )
        .await?;
        ctx.declare_action(
            "profiles",
            "remove",
            RemoveProfile::action()
                .display("Remove profile")
                .group(GROUP_EDIT)
                .level(Perm::Config),
        )
        .await?;
        ctx.declare_node("quarantine", NodeMeta::folder()).await?;
        refresh_quarantine(&ctx, &cfg.ctl).await?;
        ctx.declare_node("audit", NodeMeta::number().is("wy:audit"))
            .await?;
        ctx.declare_action(
            "audit",
            "tail",
            AuditTail::action()
                .display("Tail")
                .result(ActionResult::Type(TypeCode::Array))
                .level(Perm::Config),
        )
        .await?;
        crate::history::declare(&ctx, &cfg.ctl).await?;
        backups::declare(&ctx, &cfg.ctl).await?;
        broker_update::declare(&ctx, &cfg.ctl).await?;
        // `wy/<site>/sys/broker` liveliness (no node): process links
        // re-publish when it returns, peers show `connected` from it.
        let broker = ctx
            .client()
            .liveliness()
            .declare_token(format!("wy/{}/sys/broker", cfg.ctl.cfg.site))
            .await
            .map_err(|e| LinkError::internal(format!("broker token: {e}")))?;
        Ok(Admin {
            ctx,
            ctl: cfg.ctl,
            embedded: cfg.embedded,
            _broker: Some(broker),
        })
    }

    /// `sys/allow_all_links`, `sys/enable_quarantine` (level `config`).
    /// Neither changes the ACL by itself; only links admitted later do.
    async fn on_set(
        &mut self,
        path: &str,
        value: Value,
        who: &Caller,
    ) -> wyrm_link_sdk::Result<()> {
        let level_of = |v: &Value, choices: &[String]| -> Result<Option<String>, LinkError> {
            let name = match v {
                Value::UInt(i) => choices.get(*i as usize).cloned(),
                Value::Str(s) => choices.iter().find(|c| *c == s).cloned(),
                _ => None,
            }
            .ok_or_else(|| LinkError::invalid_parameter("log level: one of the choices"))?;
            Ok((name != "default").then_some(name))
        };
        if let ["history", rest @ ..] = path.split('/').collect::<Vec<_>>().as_slice() {
            return crate::history::set(&self.ctl, &self.ctx, rest, value, &sub_of(who)).await;
        }
        if path == "log_level" {
            let lc =
                crate::logs::global().ok_or_else(|| LinkError::not_supported("no log control"))?;
            let levels: Vec<String> = LogLevel::NAMES.iter().map(|l| l.to_string()).collect();
            let level = match level_of(&value, &levels)? {
                Some(l) => LogLevel::from_name(&l)
                    .ok_or_else(|| LinkError::invalid_parameter(format!("level {l:?}")))?,
                None => LogLevel::Info,
            };
            lc.set_level(level).map_err(LinkError::from)?;
            self.ctl
                .apply(Op::SetLogLevel {
                    link: None,
                    level: Some(level),
                })
                .map_err(rejected)?;
            self.ctl.record(
                &sub_of(who),
                AuditOp::LogLevel,
                "broker",
                Status::Ok,
                level.name(),
            );
            let idx = level.index();
            return self
                .ctx
                .update(path, Value::UInt(idx as u64), Quality::Good, now_us())
                .await;
        }
        if let ["links", id, "log_level"] = path.split('/').collect::<Vec<_>>().as_slice() {
            let level = match level_of(&value, &link_levels())? {
                Some(l) => Some(
                    LogLevel::from_name(&l)
                        .ok_or_else(|| LinkError::invalid_parameter(format!("level {l:?}")))?,
                ),
                None => None,
            };
            return self.set_link_log_level(id, level, &sub_of(who)).await;
        }
        if let ["upstream", site, "enabled"] = path.split('/').collect::<Vec<_>>().as_slice() {
            let on = set_value("enabled", value)?;
            return self.enable_peer(site, on, &sub_of(who)).await;
        }
        if let ["upstream", site, field] = path.split('/').collect::<Vec<_>>().as_slice() {
            let flows = *field == "allow_flow_config";
            if flows || *field == "allow_config" {
                let on = set_value(field, value)?;
                if !flows {
                    return self.allow_config(site, on, &sub_of(who)).await;
                }
                // the broker below decides what its upstream's flows may do (ADR 0075): never
                // a caller from that upstream, whose `allow_config` lets its set through the ACL
                if who.signer.is_some() {
                    return Err(LinkError::new(
                        Status::PermissionDenied,
                        "allow_flow_config is set on this broker itself, not through its upstream",
                    ));
                }
                return self.allow_flow_config(site, on, &sub_of(who)).await;
            }
        }
        let Some(option) = OptionName::from_name(path) else {
            return Err(LinkError::not_supported(format!("{path}/~set")));
        };
        let on = set_value(path, value)?;
        self.ctl
            .apply(Op::SetOption { name: option, on })
            .map_err(rejected)?;
        self.ctl.record(
            &sub_of(who),
            AuditOp::SetOption,
            path,
            Status::Ok,
            &on.to_string(),
        );
        info!(option = path, on, "broker option changed");
        self.ctx
            .update(path, Value::Bool(on), Quality::Good, now_us())
            .await
    }

    /// `~act/<a>?check` (spec 05 0.2.33): the broker's own update says what
    /// it would refuse; the other actions have the SDK's checks.
    async fn on_check(
        &mut self,
        path: &str,
        action: &str,
        args: Value,
        who: &Caller,
    ) -> wyrm_link_sdk::Result<()> {
        match (path, action) {
            ("", "update") => {
                let a = broker_update::Update::decode(args)?;
                broker_update::check(&self.ctl, &a, &sub_of(who)).await
            }
            _ => Ok(()),
        }
    }

    async fn on_invoke(
        &mut self,
        path: &str,
        action: &str,
        args: Value,
        who: &Caller,
        out: ReplySink,
    ) -> wyrm_link_sdk::Result<()> {
        let sub = sub_of(who);
        let segs: Vec<&str> = path.split('/').collect();
        let result = match (segs.as_slice(), action) {
            (["links"], _) => links_actions::invoke(self, path, action, args, &sub).await,
            (["links", id], _) => {
                link_actions::invoke(self, path, id, action, args, who, &sub).await
            }
            (["packages", name], _) => {
                package_actions::invoke(self, path, name, action, args, &sub).await
            }
            (["quarantine", rest @ ..], _) => {
                quarantine_actions::invoke(self, path, rest, action, args, &sub).await
            }
            ([""], _) => broker_actions::invoke(self, path, action, args, who, &sub).await,
            (["backups", rest @ ..], _) => {
                backup_actions::invoke(self, rest, action, args, who, &sub).await
            }
            (["tokens"], "add") => self.add_token(AddToken::decode(args)?, &sub).await,
            (["tokens", id], "remove") => {
                // the token first, as `main` answered (`no token …`)
                if !self.ctl.registry().tokens.contains_key(*id) {
                    return Err(LinkError::invalid_parameter(format!("no token {id}")));
                }
                <()>::decode(args)?;
                self.remove_token(id, &sub).await
            }
            (["profiles"], "put") => self
                .put_profile(PutProfile::decode(args)?, &sub)
                .await
                .map(|_| None),
            (["profiles"], "remove") => self
                .remove_profile(RemoveProfile::decode(args)?, &sub)
                .await
                .map(|_| None),
            (["upstream"], "add") => self.add_upstream(AddUpstream::decode(args)?, &sub).await,
            (["upstream"], "add_output") => self.add_output(AddOutput::decode(args)?, &sub).await,
            (["upstream", site], "remove") => {
                self.runtime_upstream(site)?;
                <()>::decode(args)?;
                self.remove_upstream(site, &sub).await
            }
            (["audit"], "tail") => {
                let n = AuditTail::decode(args)?.n.unwrap_or(50);
                Ok(Some(self.audit_rows(n)))
            }
            (["history", rest @ ..], _) => {
                let r =
                    crate::history::invoke(&self.ctl, &self.ctx, rest, action, args, &sub).await;
                if r.is_ok()
                    && rest.first() == Some(&"sinks")
                    && matches!(action, "add_sink" | "edit" | "remove")
                {
                    self.sinks_changed(&sub).await?;
                }
                r
            }
            _ => Err(LinkError::not_supported(format!("{path}/~act/{action}"))),
        };
        // the Authorize/Deauthorize lists follow links, quarantine and roles
        if result.is_ok()
            && matches!(
                action,
                "install"
                    | "install_backup"
                    | "remove"
                    | "approve"
                    | "reject"
                    | "authorize"
                    | "deauthorize"
                    | "clear_conns"
                    | "update_permissions"
            )
        {
            if let Err(e) = refresh_quarantine(&self.ctx, &self.ctl).await {
                debug!("quarantine actions: {e}");
            }
        }
        match result {
            Ok(Some(v)) => out.reply(v).await,
            Ok(None) => Ok(()),
            Err(e) => Err(e),
        }
    }
}

/// `sys ▸ …`: the actions of the broker itself.
mod broker_actions {
    use super::*;

    pub(super) async fn invoke(
        admin: &Admin,
        path: &str,
        action: &str,
        args: Value,
        who: &Caller,
        sub: &str,
    ) -> wyrm_link_sdk::Result<Option<Value>> {
        match action {
            "enroll" => admin.enroll(Enroll::decode(args)?).await,
            "get_log" => {
                let a = GetBrokerLog::decode(args)?;
                let lc = crate::logs::global()
                    .ok_or_else(|| LinkError::not_supported("no log control"))?;
                let lines = lc.tail(
                    a.log.lines(),
                    a.log.level(),
                    &a.log.filter,
                    a.link.as_deref(),
                );
                Ok(Some(log_rows(lines)))
            }
            "clear_conns" => {
                <()>::decode(args)?;
                admin.clear_conns(sub).await
            }
            "update" => {
                let a = broker_update::Update::decode(args)?;
                broker_update::update(&admin.ctl, &admin.ctx, a, sub).await
            }
            "rollback_update" => {
                // who may do it first: a caller from an upstream is told so,
                // whatever its arguments are
                broker_update::rollback_is_local(who.signer.is_some())?;
                let a = broker_update::RollbackUpdate::decode(args)?;
                broker_update::rollback(&admin.ctl, a, sub).await
            }
            "check_updates" => {
                <()>::decode(args)?;
                broker_update::check_updates(&admin.ctl).await
            }
            "get_permissions" => {
                <()>::decode(args)?;
                Ok(Some(admin.permission_rows()))
            }
            "update_permissions" => {
                let roles = admin
                    .ctl
                    .role_grants()
                    .ok_or_else(|| LinkError::not_supported("no user gateway"))?;
                let a = UpdatePermissions::decode(args)?;
                let (role, path, level) = (a.role.as_str(), a.path.as_str(), a.level);
                roles
                    .set_grant(role, path, level)
                    .map_err(LinkError::from)?;
                admin.ctl.record(
                    sub,
                    AuditOp::UpdatePermissions,
                    role,
                    Status::Ok,
                    &format!("{path} {}", level.name()),
                );
                Ok(None)
            }
            _ => Err(LinkError::not_supported(format!("{path}/~act/{action}"))),
        }
    }
}
