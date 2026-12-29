//! [`Link`] for [`Framework`]: start, sets, invokes, stop, and saving the
//! tree.

use super::*;

/// Each call goes to the [`Core`], and each future here is the `Core`'s
/// own, so nothing of a call is compiled once per driver.
impl<D: Driver> Link for Framework<D> {
    const NAME: &'static str = D::NAME;
    const VERSION: &'static str = D::VERSION;
    type Config = Tree;

    async fn start(tree: Tree, ctx: LinkCtx) -> Result<Self> {
        if let Some(dir) = ctx.data_dir() {
            D::keep_in(dir);
        }
        let core: Fut<'static, Result<Core>> = Box::pin(Core::start(erased::<D>(), tree, ctx));
        Ok(Framework {
            core: core.await?,
            driver: PhantomData,
        })
    }

    fn on_set(
        &mut self,
        path: &str,
        value: Value,
        _who: &Caller,
    ) -> impl Future<Output = Result<()>> + Send {
        self.core.on_set(path, value)
    }

    fn on_invoke(
        &mut self,
        path: &str,
        action: &str,
        args: Value,
        _who: &Caller,
        out: ReplySink,
    ) -> impl Future<Output = Result<()>> + Send {
        self.core.on_invoke(path, action, args, out)
    }

    fn on_event(&mut self, ev: crate::ctx::LinkEvent) -> impl Future<Output = ()> + Send {
        self.core.on_events(vec![ev])
    }

    fn on_events(&mut self, evs: Vec<crate::ctx::LinkEvent>) -> impl Future<Output = ()> + Send {
        self.core.on_events(evs)
    }

    fn stop(&mut self) -> impl Future<Output = ()> + Send {
        self.core.stop()
    }
}

/// The framework of one link whose driver is an [`Erased`] object and no
/// type: a driver in a WebAssembly component (ADR 0086). Its functions are
/// those of [`Link`], for the link that made the driver to call.
pub struct DynFramework {
    core: Core,
}

impl DynFramework {
    /// [`Link::start`]. The driver stays the framework's until
    /// [`DynFramework::stop`] has returned `true`. An `Err` leaves no task
    /// that has it.
    pub async fn start(drv: Drv, tree: Tree, ctx: LinkCtx) -> Result<Self> {
        Ok(Self {
            core: Core::start(drv, tree, ctx).await?,
        })
    }

    pub async fn on_set(&mut self, path: &str, value: Value) -> Result<()> {
        self.core.on_set(path, value).await
    }

    pub async fn on_invoke(
        &mut self,
        path: &str,
        action: &str,
        args: Value,
        out: ReplySink,
    ) -> Result<()> {
        self.core.on_invoke(path, action, args, out).await
    }

    pub async fn on_events(&mut self, evs: Vec<crate::ctx::LinkEvent>) {
        self.core.on_events(evs).await;
    }

    /// [`Link::stop`]. `false`: a task that has the driver did not end,
    /// now or at an earlier change of the tree.
    #[must_use]
    pub async fn stop(&mut self) -> bool {
        self.core.stop().await;
        self.core.joined.0
    }

    /// [`Framework::check_tree`] of `drv`.
    pub fn check_tree(drv: Drv, params: &Value) -> Result<Vec<String>> {
        check_tree(drv, params)
    }
}

impl Core {
    pub(super) async fn start(drv: Drv, tree: Tree, ctx: LinkCtx) -> Result<Self> {
        // Runtime edits kept in `data_dir` win over the bootstrap params
        // they were made on; new bootstrap params win over them.
        let persist = Persist::open(&ctx, &tree.0);
        let source = persist.as_ref().and_then(Persist::load).unwrap_or(tree.0);
        let (poll_unsubscribed, conns_raw) = root(&source)?;
        let mut fw = Core {
            drv,
            ctx,
            conns: BTreeMap::new(),
            poll_unsubscribed,
            persist,
            joined: Joined(true),
        };
        for (cn, cv) in conns_raw {
            let entry = load_conn(drv, &cn, &cv)?;
            fw.conns.insert(cn, entry);
        }
        fw.declare_root().await?;
        let names: Vec<String> = fw.conns.keys().cloned().collect();
        for cn in &names {
            fw.declare_conn_tree(cn).await?;
        }
        for cn in &names {
            fw.bring_up(cn).await;
        }
        Ok(fw)
    }

    async fn on_set(&mut self, path: &str, value: Value) -> Result<()> {
        let parts: Vec<String> = path.split('/').map(str::to_owned).collect();
        let At::Point(conn, dev, point) = self.resolve(&parts)? else {
            return Err(LinkError::not_supported("only points take values"));
        };
        let run = self
            .conns
            .get(conn.as_str())
            .and_then(|c| c.run.as_ref())
            .ok_or_else(|| LinkError::new(Status::Disconnected, "connection not running"))?;
        // The set runs on the link task: it never waits behind a `write` or
        // `config` driver action (up to its `timeout_ms`, minutes for a
        // scan), which would hold every other connection's sets, actions
        // and edits. Nothing is lost: such a write would miss its deadline
        // and be dropped (P13). A `read` action is one bounded request
        // (P32): the set queues behind it, so `read` callers cannot lock
        // writers out.
        if run.acting.load(Ordering::Acquire) == SLOT_HOLD {
            return Err(LinkError::new(
                Status::Busy,
                "an action runs on this connection: not written, try again",
            ));
        }
        // The SDK bounds this call from now (`LinkConfig::driver_timeout`).
        let deadline = tokio::time::Instant::now() + self.ctx.driver_timeout();
        let (reply, rx) = oneshot::channel();
        // Never wait for room in the queue (final review I1).
        run.tx
            .try_send(Req::Write {
                dev: dev.clone(),
                point: point.clone(),
                value,
                gen: run.gen,
                deadline,
                reply,
            })
            .map_err(|e| match e {
                mpsc::error::TrySendError::Full(_) => LinkError::new(
                    Status::Busy,
                    "connection busy: too many requests queued, not written",
                ),
                mpsc::error::TrySendError::Closed(_) => {
                    LinkError::new(Status::Disconnected, "connection stopped")
                }
            })?;
        rx.await
            .map_err(|_| LinkError::new(Status::Disconnected, "connection stopped"))?
    }

    async fn on_invoke(
        &mut self,
        path: &str,
        action: &str,
        args: Value,
        out: ReplySink,
    ) -> Result<()> {
        let parts: Vec<String> = if path.is_empty() {
            Vec::new()
        } else {
            path.split('/').map(str::to_owned).collect()
        };
        let framework = FrameworkAction::from_name(action);
        if let Some(a @ (FrameworkAction::Copy | FrameworkAction::Import)) = framework {
            let at = self.resolve(&parts)?;
            // Both save the tree as soon as it changed (before any node is
            // declared), so a call cut later leaves a whole tree on disk.
            let reply = match a {
                FrameworkAction::Copy => self.copy(&at, &args).await?,
                _ => self.import(&at, &args).await?,
            };
            return out.reply(reply).await;
        }
        if parts.is_empty() && root_imports(self.drv).iter().any(|(n, _)| *n == action) {
            let reply = self.root_import(action, &args).await?;
            return out.reply(reply).await;
        }
        if parts.len() == 2 && device_imports(self.drv).iter().any(|(n, _)| *n == action) {
            let reply = self.device_import(&parts, action, &args).await?;
            return out.reply(reply).await;
        }
        let changes = action.starts_with("add_")
            || matches!(
                framework,
                Some(
                    FrameworkAction::Edit
                        | FrameworkAction::Remove
                        | FrameworkAction::Start
                        | FrameworkAction::Stop
                )
            );
        self.invoke_action(&parts, action, args, out).await?;
        if changes {
            self.save()?;
        }
        Ok(())
    }

    async fn on_events(&mut self, evs: Vec<crate::ctx::LinkEvent>) {
        // Devices that came, added one by one, re-planned and saved once
        // (per connection, the whole tree) before the next import and at
        // the end: a burst of dial-ins costs one re-plan, not one each.
        let mut came = BTreeSet::new();
        for ev in evs {
            let Some(ev) = fw_event(ev) else {
                continue;
            };
            match ev {
                FwEvent::Arrive { conn, arrival } => match self.arrive(&conn, arrival).await {
                    Ok(true) => {
                        came.insert(conn);
                    }
                    Ok(false) => {}
                    Err(e) => warn!(%conn, "device came, not added: {e}"),
                },
                FwEvent::Import {
                    conn,
                    gen,
                    dev,
                    action,
                    answer,
                    out,
                } => {
                    self.settle_arrivals(&mut came).await;
                    let current = self
                        .conns
                        .get(&conn)
                        .and_then(|c| c.run.as_ref())
                        .is_some_and(|run| run.gen == gen);
                    let result = if current {
                        self.device_import(&[conn, dev], &action, &answer).await
                    } else {
                        Err(LinkError::new(
                            Status::Busy,
                            "connection plan changed: try again",
                        ))
                    };
                    let r = match result {
                        Ok(v) => out.reply(v).await,
                        Err(e) => out.error(e).await,
                    };
                    if r.is_err() {
                        debug!(%action, "folder import finished after its caller stopped waiting");
                    }
                }
            }
        }
        self.settle_arrivals(&mut came).await;
    }

    pub(super) async fn stop(&mut self) {
        let names: Vec<String> = self.conns.keys().cloned().collect();
        for n in names {
            self.tear_down(&n).await;
        }
    }

    /// Add a device that came to a listening connection (ADR 0059), like
    /// `add_<kind>` there, but not yet re-planned or saved
    /// ([`Core::settle_arrivals`]): `true` = added. One that is there
    /// is left as it is; a connection that no longer listens adds nothing,
    /// a full one refuses.
    async fn arrive(&mut self, conn: &str, a: Came) -> Result<bool> {
        let drv = self.drv;
        let c = self
            .conns
            .get(conn)
            .ok_or_else(|| LinkError::not_found(conn.to_owned()))?;
        let Some(cfg) = c.slot.cfg.as_deref().filter(|c| drv.listens(*c)) else {
            return Ok(false);
        };
        if c.devices.contains_key(&a.name) || c.run.is_none() {
            return Ok(false);
        }
        if c.devices.len() >= drv.max_devices(cfg) {
            return Err(LinkError::new(
                Status::Busy,
                format!("{} devices at most", drv.max_devices(cfg)),
            ));
        }
        // the checks of `add_<kind>`: the kind's schema and bounds
        normalize(&drv.dev().kind_schema(a.dev.kind())?, &a.dev.to_value())?;
        let name = a.name;
        self.insert_dev(conn, name.clone(), a.dev, a.display)
            .await?;
        tracing::info!(%conn, device = %name, "device came: added");
        Ok(true)
    }

    /// Re-plan every connection in `came` (devices came to it) and save
    /// the tree once.
    async fn settle_arrivals(&mut self, came: &mut BTreeSet<String>) {
        if came.is_empty() {
            return;
        }
        for conn in std::mem::take(came) {
            self.replan(&conn).await;
        }
        if let Err(e) = self.save() {
            warn!("devices came: {e}");
        }
    }

    /// Keep the tree for a restart (with a `data_dir`).
    pub(super) fn save(&self) -> Result<()> {
        if let Some(p) = &self.persist {
            p.save(&self.full_tree()).map_err(|e| {
                LinkError::internal(format!("applied, but not saved for a restart: {e}"))
            })?;
        }
        Ok(())
    }

    /// Save a change made in memory and not yet declared (a copy, an
    /// import); when the save fails, `undo` puts the tree back, so memory
    /// never runs ahead of the disk (final review M5).
    pub(super) fn save_or_undo(&mut self, undo: impl FnOnce(&mut Self)) -> Result<()> {
        if let Some(p) = &self.persist {
            if let Err(e) = p.save(&self.full_tree()) {
                undo(self);
                return Err(LinkError::internal(format!(
                    "not saved for a restart, nothing changed: {e}"
                )));
            }
        }
        Ok(())
    }
}
