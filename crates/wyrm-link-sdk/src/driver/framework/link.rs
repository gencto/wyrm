//! [`Link`] for [`Framework`]: start, sets, invokes, stop, and saving the
//! tree.

use super::*;

impl<D: Driver> Link for Framework<D> {
    const NAME: &'static str = D::NAME;
    const VERSION: &'static str = D::VERSION;
    type Config = Tree;

    async fn start(tree: Tree, ctx: LinkCtx) -> Result<Self> {
        // Runtime edits kept in `data_dir` win over the bootstrap params
        // they were made on; new bootstrap params win over them.
        let persist = Persist::open(&ctx, &tree.0);
        let source = persist.as_ref().and_then(Persist::load).unwrap_or(tree.0);
        let mut top = map_of(&source);
        // Default: always poll; only an explicit `false` gates on subscribers.
        let poll_unsubscribed = !matches!(
            take(&mut top, "poll_unsubscribed"),
            Some(Value::Bool(false))
        );
        let conns_raw = take(&mut top, "connections")
            .map(|v| map_of(&v))
            .unwrap_or_default();
        if let Some(k) = top.keys().next() {
            return Err(LinkError::invalid_parameter(format!(
                "params.{k}: unknown field"
            )));
        }
        let mut fw = Framework::<D> {
            ctx,
            conns: BTreeMap::new(),
            poll_unsubscribed,
            persist,
        };
        for (cn, cv) in conns_raw {
            let entry = load_conn::<D>(&cn, &cv)?;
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

    async fn on_set(&mut self, path: &str, value: Value, _who: &Caller) -> Result<()> {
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
        _who: &Caller,
        out: ReplySink,
    ) -> Result<()> {
        let parts: Vec<String> = if path.is_empty() {
            Vec::new()
        } else {
            path.split('/').map(str::to_owned).collect()
        };
        if matches!(action, "copy" | "import") {
            let at = self.resolve(&parts)?;
            // Both save the tree as soon as it changed (before any node is
            // declared), so a call cut later leaves a whole tree on disk.
            let reply = if action == "copy" {
                self.copy(&at, &args).await?
            } else {
                self.import(&at, &args).await?
            };
            return out.reply(reply).await;
        }
        if parts.is_empty() && root_imports::<D>().iter().any(|(n, _)| *n == action) {
            let reply = self.root_import(action, &args).await?;
            return out.reply(reply).await;
        }
        if parts.len() == 2 && device_imports::<D>().iter().any(|(n, _)| *n == action) {
            let reply = self.device_import(&parts, action, &args).await?;
            return out.reply(reply).await;
        }
        let changes =
            action.starts_with("add_") || matches!(action, "edit" | "remove" | "start" | "stop");
        self.invoke_action(&parts, action, args, out).await?;
        if changes {
            self.save()?;
        }
        Ok(())
    }

    async fn on_event(&mut self, ev: crate::ctx::LinkEvent) {
        self.on_events(vec![ev]).await;
    }

    async fn on_events(&mut self, evs: Vec<crate::ctx::LinkEvent>) {
        // Devices that came, added one by one, re-planned and saved once
        // (per connection, the whole tree) before the next import and at
        // the end: a burst of dial-ins costs one re-plan, not one each.
        let mut came = BTreeSet::new();
        for ev in evs {
            let Some(ev) = fw_event::<D>(ev) else {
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
                    if !current {
                        let _ = out
                            .error(LinkError::new(
                                Status::Busy,
                                "connection plan changed: try again",
                            ))
                            .await;
                        continue;
                    }
                    let parts = [conn, dev];
                    let r = match self.device_import(&parts, &action, &answer).await {
                        Ok(v) => out.reply(v).await,
                        Err(e) => out.error(e).await,
                    };
                    if r.is_err() {
                        debug!(%action, "folder imported after its caller stopped waiting");
                    }
                }
            }
        }
        self.settle_arrivals(&mut came).await;
    }

    async fn stop(&mut self) {
        let names: Vec<String> = self.conns.keys().cloned().collect();
        for n in names {
            self.tear_down(&n).await;
        }
    }
}

impl<D: Driver> Framework<D> {
    /// Add a device that came to a listening connection (ADR 0059), like
    /// `add_<kind>` there, but not yet re-planned or saved
    /// ([`Framework::settle_arrivals`]): `true` = added. One that is there
    /// is left as it is; a connection that no longer listens adds nothing,
    /// a full one refuses.
    async fn arrive(&mut self, conn: &str, a: super::super::Arrival<D::Dev>) -> Result<bool> {
        let c = self
            .conns
            .get(conn)
            .ok_or_else(|| LinkError::not_found(conn.to_owned()))?;
        let Some(cfg) = c.slot.cfg.as_ref().filter(|c| D::listens(c)) else {
            return Ok(false);
        };
        if c.devices.contains_key(&a.name) || c.run.is_none() {
            return Ok(false);
        }
        if c.devices.len() >= D::max_devices(cfg) {
            return Err(LinkError::new(
                Status::Busy,
                format!("{} devices at most", D::max_devices(cfg)),
            ));
        }
        // the checks of `add_<kind>`: the kind's schema and bounds
        normalize(&D::Dev::kind_schema(a.dev.kind())?, &a.dev.to_value())?;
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
