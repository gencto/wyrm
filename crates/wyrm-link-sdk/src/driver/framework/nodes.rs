//! The tree of a running framework: declare its nodes, bring connections
//! up and tear them down, find and run actions, re-plan.

use super::*;

impl Core {
    pub(super) fn point_paths(conn: &str, dev: &str, d: &DevEntry) -> Vec<String> {
        d.points
            .keys()
            .map(|p| format!("{conn}/{dev}/{}", d.rel(p)))
            .collect()
    }

    fn conn_point_paths(name: &str, c: &ConnEntry) -> Vec<String> {
        c.devices
            .iter()
            .flat_map(|(d, e)| Self::point_paths(name, d, e))
            .collect()
    }

    pub(super) async fn declare_conn(&self, name: &str) -> Result<()> {
        let c = &self.conns[name];
        let shown = c.slot.shown();
        let mut meta = c.slot.label(NodeMeta::folder().is("wy:df-connection"));
        meta.cfg = Some(shown.clone());
        self.ctx.declare_node(name, meta).await?;
        match &c.run {
            // The note its owner shows stays (final review M4); the lock
            // keeps the owner from changing it meanwhile.
            Some(run) => {
                let note = run.note.lock().await;
                self.ctx
                    .declare_node(&status_path(name), status_with(note.as_deref()))
                    .await?;
            }
            None => {
                self.ctx
                    .declare_node(&status_path(name), status_meta())
                    .await?;
            }
        }
        for (id, k) in adds(self.drv.dev(), "device") {
            let display = add_display("device", &k);
            self.ctx
                .declare_action(name, &id, add_form(self.drv, &k.schema, display))
                .await?;
        }
        self.declare_common(name, &c.slot.schema(), &shown, c.slot.display.as_deref())
            .await?;
        self.ctx
            .declare_action(name, "restart", plain("Restart"))
            .await?;
        self.ctx
            .declare_action(name, "export", export_form())
            .await?;
        self.ctx
            .declare_action(name, "import", import_form())
            .await?;
        let server = c.server(self.drv);
        for (id, meta) in driver_actions(self.drv, server, Level::Connection, &c.slot.kind) {
            self.ctx.declare_action(name, id, meta).await?;
        }
        self.declare_diag(name, |n| c.devices.contains_key(n))
            .await?;
        self.declare_run_toggle(name, c.enabled).await
    }

    /// The diagnostics leaves of a connection or device, except where a
    /// stored child already has the name (it keeps its node).
    pub(super) async fn declare_diag(
        &self,
        base: &str,
        taken: impl Fn(&str) -> bool,
    ) -> Result<()> {
        if !self.drv.diagnostics() {
            return Ok(());
        }
        for name in diag::names(self.drv.diag_extra()) {
            if taken(name) {
                warn!(node = %base, "child {name:?} hides the diagnostics leaf of that name");
                continue;
            }
            self.ctx
                .declare_node(&format!("{base}/{name}"), diag::leaf_meta(name))
                .await?;
        }
        Ok(())
    }

    pub(super) async fn declare_dev(&self, conn: &str, dev: &str) -> Result<()> {
        let server = self.conns[conn].server(self.drv);
        let d = &self.conns[conn].devices[dev];
        let base = format!("{conn}/{dev}");
        let shown = d.slot.shown();
        let mut meta = d.slot.label(NodeMeta::folder().is("wy:df-device"));
        meta.cfg = Some(shown.clone());
        self.ctx.declare_node(&base, meta).await?;
        self.ctx
            .declare_node(&status_path(&base), status_meta())
            .await?;
        self.declare_adds_below(&base, &[]).await?;
        self.declare_common(&base, &d.slot.schema(), &shown, d.slot.display.as_deref())
            .await?;
        self.ctx
            .declare_action(&base, "restart", plain("Restart"))
            .await?;
        self.ctx
            .declare_action(&base, "export", export_form())
            .await?;
        if self.drv.folders() {
            self.ctx
                .declare_action(&base, "import", import_form())
                .await?;
        }
        for (id, meta) in driver_actions(self.drv, server, Level::Device, &d.slot.kind) {
            self.ctx.declare_action(&base, id, meta).await?;
        }
        for (id, meta) in device_imports(self.drv) {
            self.ctx.declare_action(&base, id, meta).await?;
        }
        self.declare_diag(&base, |n| d.taken(&[], n)).await?;
        self.declare_run_toggle(&base, d.enabled).await
    }

    /// The add actions of a device or folder: one per point kind, and
    /// `add_folder` while folders may nest deeper.
    async fn declare_adds_below(&self, base: &str, folder: &[String]) -> Result<()> {
        for (id, k) in adds(self.drv.point(), "point") {
            let display = add_display("point", &k);
            self.ctx
                .declare_action(base, &id, add_form(self.drv, &k.schema, display))
                .await?;
        }
        if self.drv.folders() && folder.len() < MAX_FOLDER_DEPTH {
            let form = ActionMeta::new()
                .level(Perm::Config)
                .param(
                    "name",
                    wyrm_core::meta::ParamMeta::of(TypeCode::String)
                        .required(true)
                        .display("Name"),
                )
                .display("Add folder")
                .group(GROUP_NEW);
            self.ctx.declare_action(base, ADD_FOLDER, form).await?;
        }
        Ok(())
    }

    /// A folder: the add actions, `remove` (no `edit`: no rename), `copy`,
    /// `export` and `import`.
    pub(super) async fn declare_folder(
        &self,
        conn: &str,
        dev: &str,
        folder: &[String],
    ) -> Result<()> {
        let path = below(&format!("{conn}/{dev}"), folder);
        self.ctx
            .declare_node(&path, NodeMeta::folder().is("wy:df-folder"))
            .await?;
        self.declare_adds_below(&path, folder).await?;
        self.ctx
            .declare_action(&path, "remove", plain("Remove").group(GROUP_EDIT))
            .await?;
        self.ctx.declare_action(&path, "copy", copy_form()).await?;
        self.ctx
            .declare_action(&path, "export", export_form())
            .await?;
        self.ctx
            .declare_action(&path, "import", import_form())
            .await
    }

    /// A connection with its devices.
    pub(super) async fn declare_conn_tree(&self, name: &str) -> Result<()> {
        self.declare_conn(name).await?;
        for dn in self.conns[name].devices.keys() {
            self.declare_branch(name, dn).await?;
        }
        Ok(())
    }

    /// A device with its folders (parents first) and points.
    pub(super) async fn declare_branch(&self, conn: &str, dev: &str) -> Result<()> {
        self.declare_dev(conn, dev).await?;
        let d = &self.conns[conn].devices[dev];
        for f in &d.folders {
            self.declare_folder(conn, dev, f).await?;
        }
        for pn in d.points.keys() {
            self.declare_point(conn, dev, pn).await?;
        }
        Ok(())
    }

    pub(super) async fn declare_point(&self, conn: &str, dev: &str, pt: &str) -> Result<()> {
        let server = self.conns[conn].server(self.drv);
        let d = &self.conns[conn].devices[dev];
        let p = &d.points[pt].slot;
        let path = format!("{conn}/{dev}/{}", d.rel(pt));
        let mut meta = p.label(match p.cfg.as_deref() {
            Some(cfg) => self.drv.point_meta(cfg),
            None => NodeMeta::leaf(TypeCode::Dynamic),
        });
        if server && p.cfg.is_some() {
            // A server's points take their values from the tree.
            meta.writable = Some(Writable::Write);
        }
        let shown = p.shown();
        let cfg = meta.cfg.get_or_insert_with(Map::new);
        cfg.extend(shown.clone());
        self.ctx.declare_node(&path, meta).await?;
        self.declare_common(&path, &p.schema(), &shown, p.display.as_deref())
            .await?;
        if let (false, Some(cfg)) = (server, p.cfg.as_deref()) {
            for (id, meta) in point_actions(self.drv, cfg) {
                self.ctx.declare_action(&path, id, meta).await?;
            }
        }
        if let Some(e) = &p.error {
            // Keep the node; show why it does not run.
            let _ = self
                .ctx
                .update_sample(
                    &path,
                    Sample {
                        v: Value::Str(e.clone()),
                        q: Quality::Bad,
                        t: now_us(),
                    },
                    Some(QUAL_CONFIG_ERROR),
                )
                .await;
        }
        Ok(())
    }

    /// `edit` (the node's own form, pre-filled), `remove` and `copy`,
    /// group `edit`.
    async fn declare_common(
        &self,
        path: &str,
        schema: &[ParamSpec],
        shown: &Map,
        display: Option<&str>,
    ) -> Result<()> {
        let edit = form(self.drv, schema, Some(shown))
            .param(DISPLAY, display_param(display))
            .display("Edit")
            .group(GROUP_EDIT);
        self.ctx.declare_action(path, "edit", edit).await?;
        self.ctx
            .declare_action(path, "remove", plain("Remove").group(GROUP_EDIT))
            .await?;
        self.ctx.declare_action(path, "copy", copy_form()).await
    }

    /// DSA shows only the action that applies: `stop` while the node runs,
    /// `start` while it is stopped.
    pub(super) async fn declare_run_toggle(&self, path: &str, enabled: bool) -> Result<()> {
        let (on, off) = if enabled {
            ("stop", "start")
        } else {
            ("start", "stop")
        };
        self.ctx.remove_action(path, off).await?;
        self.ctx.declare_action(path, on, plain(&title(on))).await
    }

    /// Root actions: one `add_*` per connection kind, `export` (the whole
    /// tree), `import` (a connection), and `rescan` when the driver has one.
    pub(super) async fn declare_root(&self) -> Result<()> {
        for (id, k) in adds(self.drv.conn(), "connection") {
            let display = add_display("connection", &k);
            self.ctx
                .declare_action("", &id, add_form(self.drv, &k.schema, display))
                .await?;
        }
        self.ctx
            .declare_action(
                "",
                "export",
                plain("Export").result(ActionResult::Type(TypeCode::Map)),
            )
            .await?;
        self.ctx.declare_action("", "import", import_form()).await?;
        for (name, meta) in root_imports(self.drv) {
            self.ctx.declare_action("", name, meta).await?;
        }
        if let Some(name) = self.drv.rescan() {
            self.ctx
                .declare_action(
                    "",
                    "rescan",
                    ActionMeta::new()
                        .level(Perm::Config)
                        .display(wyrm_core::display::sentence(name))
                        .result(ActionResult::Type(TypeCode::Map)),
                )
                .await?;
        }
        Ok(())
    }

    /// The node kind an add action creates below `at`.
    pub(super) fn add_kind(&self, at: &At<'_>, action: &str) -> Option<&'static str> {
        let find = |list: Vec<(String, Kind)>| {
            list.into_iter()
                .find(|(id, _)| id == action)
                .map(|(_, k)| k.id)
        };
        match at {
            At::Root => find(adds(self.drv.conn(), "connection")),
            At::Conn(_) => find(adds(self.drv.dev(), "device")),
            At::Dev(..) | At::Folder(..) => find(adds(self.drv.point(), "point")),
            At::Point(..) => None,
        }
    }

    /// The node `parts` names. Below a device: a folder, or a point whose
    /// folder matches (a point at another folder's path is not found).
    pub(super) fn resolve<'a>(&self, parts: &'a [String]) -> Result<At<'a>> {
        let (conn, dev, rest) = match parts {
            [] => return Ok(At::Root),
            [c] => return Ok(At::Conn(c)),
            [c, d] => return Ok(At::Dev(c, d)),
            [c, d, rest @ ..] => (c, d, rest),
        };
        let entry = self.conns.get(conn).and_then(|c| c.devices.get(dev));
        if entry.is_some_and(|e| e.folders.contains(rest)) {
            return Ok(At::Folder(conn, dev, rest.to_vec()));
        }
        // `rest` has one segment or more: `[c, d]` matched above
        let Some((id, folder)) = rest.split_last() else {
            return Err(LinkError::not_found(parts.join("/")));
        };
        match entry.and_then(|e| e.points.get(id)) {
            Some(p) if p.folder == folder => Ok(At::Point(conn, dev, id)),
            None if folder.is_empty() => Ok(At::Point(conn, dev, id)),
            _ => Err(LinkError::not_found(parts.join("/"))),
        }
    }

    /// `rescan`: forms again with fresh choices; replies `{param: [found]}`.
    pub(super) async fn rescan(&self) -> Result<Value> {
        self.declare_root().await?;
        for cn in self.conns.keys() {
            self.declare_conn_tree(cn).await?;
        }
        let mut found = Map::new();
        let schemas = self
            .drv
            .conn()
            .kinds()
            .into_iter()
            .chain(self.drv.dev().kinds())
            .chain(self.drv.point().kinds())
            .flat_map(|k| k.schema);
        for p in schemas {
            let list = self.drv.choices(p.name);
            if !list.is_empty() {
                found.insert(
                    p.name.to_owned(),
                    Value::Array(list.into_iter().map(Value::Str).collect()),
                );
            }
        }
        Ok(Value::Map(found))
    }

    /// The names of all the devices of `conn`, whatever their state.
    fn dev_names(&self, conn: &str) -> Arc<BTreeSet<String>> {
        Arc::new(
            self.conns
                .get(conn)
                .map(|c| c.devices.keys().cloned().collect())
                .unwrap_or_default(),
        )
    }

    /// The runtime view of a connection's devices (valid, enabled ones).
    fn dev_map(&self, conn: &str) -> DevMap {
        let mut out = DevMap::new();
        for (name, d) in &self.conns[conn].devices {
            let (Some(cfg), true) = (&d.slot.cfg, d.enabled) else {
                continue;
            };
            let points: BTreeMap<PointId, CfgRef> = d
                .points
                .iter()
                .filter_map(|(n, p)| p.slot.cfg.clone().map(|c| (n.clone(), c)))
                .collect();
            let paths = points
                .keys()
                .map(|n| (n.clone(), format!("{conn}/{name}/{}", d.rel(n))))
                .collect();
            let mut by_period: BTreeMap<Duration, Vec<(&str, &dyn Cfg)>> = BTreeMap::new();
            for (n, c) in &points {
                by_period
                    .entry(self.drv.poll_period(&**c).max(Duration::from_millis(10)))
                    .or_default()
                    .push((n.as_str(), &**c));
            }
            let groups = by_period
                .into_iter()
                .map(|(period, members)| Group {
                    period,
                    ids: members.iter().map(|(n, _)| (*n).to_owned()).collect(),
                    plan: self.drv.plan(&**cfg, &members),
                    inflight: Arc::new(AtomicU8::new(POLL_IDLE)),
                })
                .collect();
            out.insert(
                name.clone(),
                DevRun {
                    cfg: cfg.clone(),
                    token: d.token,
                    points,
                    paths,
                    groups,
                },
            );
        }
        out
    }

    /// Start tickers for `devs` (none on a server connection: it is never
    /// polled or pinged).
    async fn start_tickers(
        &self,
        devs: &DevMap,
        tx: &mpsc::Sender<Req>,
        view: &SharedView,
        gen: u64,
        server: bool,
    ) -> (Vec<JoinHandle<()>>, watch::Sender<bool>) {
        let (tick_stop, rx) = watch::channel(false);
        let mut tickers = Vec::new();
        if server {
            return (tickers, tick_stop);
        }
        for (dev, run) in devs {
            for (gi, g) in run.groups.iter().enumerate() {
                let mut pubs = Vec::new();
                if !self.poll_unsubscribed {
                    for path in g.ids.iter().filter_map(|id| run.paths.get(id)) {
                        if let Ok(p) = self.ctx.publisher(path).await {
                            pubs.push(p);
                        }
                    }
                }
                let paths = g
                    .ids
                    .iter()
                    .filter_map(|id| run.paths.get(id).cloned())
                    .collect();
                tickers.push(tokio::spawn(
                    poll_ticker(
                        Ticker {
                            drv: self.drv,
                            ctx: self.ctx.clone(),
                            view: view.clone(),
                            tx: tx.clone(),
                            dev: dev.clone(),
                            group: gi,
                            gen,
                            period: g.period,
                            inflight: g.inflight.clone(),
                            paths,
                        },
                        pubs,
                        self.poll_unsubscribed,
                        rx.clone(),
                    )
                    .in_current_span(),
                ));
            }
            if let Some(period) = self.drv.ping_period(&*run.cfg) {
                tickers.push(tokio::spawn(
                    ping_ticker(tx.clone(), dev.clone(), gen, period, rx.clone()).in_current_span(),
                ));
            }
        }
        (tickers, tick_stop)
    }

    /// Bring a connection up (if valid and enabled) or show why not.
    pub(super) async fn bring_up(&mut self, name: &str) {
        let c = &self.conns[name];
        let points = Self::conn_point_paths(name, c);
        match (&c.slot.cfg, c.enabled) {
            (None, _) => {
                set_status(&self.ctx, name, NodeState::Failed, c.slot.error.as_deref()).await;
            }
            (Some(_), false) => {
                set_status(&self.ctx, name, NodeState::Stopped, None).await;
                for d in c.devices.keys() {
                    set_status(
                        &self.ctx,
                        &format!("{name}/{d}"),
                        NodeState::StoppedByParent,
                        None,
                    )
                    .await;
                }
                mark(&self.ctx, points, Quality::Bad, QUAL_DISCONNECTED).await;
            }
            (Some(cfg), true) => {
                let (cfg, imported) = (cfg.clone(), c.imported);
                let server = self.drv.is_server(&*cfg);
                let devs = Arc::new(self.dev_map(name));
                for (d, e) in &c.devices {
                    let base = format!("{name}/{d}");
                    match (&e.slot.cfg, e.enabled) {
                        (None, _) => {
                            set_status(&self.ctx, &base, NodeState::Failed, e.slot.error.as_deref())
                                .await
                        }
                        (Some(_), false) => {
                            set_status(&self.ctx, &base, NodeState::Stopped, None).await
                        }
                        (Some(_), true) => set_status(&self.ctx, &base, NodeState::New, None).await,
                    }
                }
                let (tx, rx) = mpsc::channel(256);
                let acting = Arc::new(AtomicU8::new(SLOT_FREE));
                let note = NoteSlot::default();
                let (stop, stop_rx) = watch::channel(false);
                let book = diag::new_book(c.devices.keys());
                let was = self.joined.begin();
                let flusher = self.drv.diagnostics().then(|| {
                    let (nudge, nudges) = mpsc::channel(16);
                    let task = tokio::spawn(
                        diag::flusher(
                            self.ctx.clone(),
                            name.to_owned(),
                            self.drv.diag_extra(),
                            book.clone(),
                            nudges,
                            stop_rx.clone(),
                        )
                        .in_current_span(),
                    );
                    (task, nudge)
                });
                let gen = run_token();
                let view = Arc::new(tokio::sync::RwLock::new(View {
                    gen,
                    devs: devs.clone(),
                    names: self.dev_names(name),
                    since: tokio::time::Instant::now(),
                }));
                let owner = tokio::spawn(
                    owner(
                        self.drv,
                        self.ctx.clone(),
                        name.to_owned(),
                        cfg,
                        imported,
                        view.clone(),
                        book.clone(),
                        note.clone(),
                        rx,
                        stop_rx,
                    )
                    .in_current_span(),
                );
                let (tickers, tick_stop) = self.start_tickers(&devs, &tx, &view, gen, server).await;
                let run = ConnRun {
                    tx,
                    acting,
                    note,
                    view,
                    gen,
                    stop,
                    owner,
                    tickers,
                    tick_stop,
                    book,
                    flusher,
                };
                // `name` was found above, and `&mut self` keeps anyone from removing it;
                // were it gone, its run must not outlive it
                match self.conns.get_mut(name) {
                    Some(c) => {
                        c.run = Some(run);
                        self.joined.end(was, true);
                    }
                    None => {
                        let all = stop_run(run).await;
                        self.joined.end(was, all);
                    }
                }
            }
        }
    }

    /// Stop the owner and tickers; returns after they ended (teardown before bring-up).
    pub(super) async fn tear_down(&mut self, name: &str) {
        let Some(run) = self.conns.get_mut(name).and_then(|c| c.run.take()) else {
            return;
        };
        self.joined.stop(run).await;
    }

    /// A device's diagnostics from zero, published at once.
    pub(super) fn reset_diag(&self, conn: &str, dev: &str) {
        let Some(run) = self.conns.get(conn).and_then(|c| c.run.as_ref()) else {
            return;
        };
        diag::reset_dev(&run.book, dev);
        if let Some((_, nudge)) = &run.flusher {
            let _ = nudge.try_send(Some(dev.to_owned()));
        }
    }

    /// The driver action `action` on the node at `parts`, if it has one.
    pub(super) fn find_action(&self, parts: &[String], action: &str) -> Option<FoundAction> {
        let server = self.conns.get(parts.first()?)?.server(self.drv);
        let (conn, dev, level, kind) = match parts {
            [c] => (c, None, Level::Connection, &self.conns.get(c)?.slot.kind),
            [c, d] => (
                c,
                Some(d.clone()),
                Level::Device,
                &self.conns.get(c)?.devices.get(d)?.slot.kind,
            ),
            _ => return self.find_point_action(parts, action),
        };
        driver_actions(self.drv, server, level, kind)
            .into_iter()
            .find(|(n, _)| *n == action)
            .map(|(_, m)| FoundAction {
                conn: conn.clone(),
                dev,
                point: None,
                timeout_ms: m.timeout_ms,
                slot: slot_of(&m),
            })
    }

    /// The point action `action` of the point at `parts` (below a device,
    /// in a folder or not), if it has one.
    fn find_point_action(&self, parts: &[String], action: &str) -> Option<FoundAction> {
        let Ok(At::Point(conn, dev, id)) = self.resolve(parts) else {
            return None;
        };
        let c = self.conns.get(conn)?;
        if c.server(self.drv) {
            return None;
        }
        let cfg = c.devices.get(dev)?.points.get(id)?.slot.cfg.as_deref()?;
        point_actions(self.drv, cfg)
            .into_iter()
            .find(|(n, _)| *n == action)
            .map(|(_, m)| FoundAction {
                conn: conn.clone(),
                dev: Some(dev.clone()),
                point: Some(id.clone()),
                timeout_ms: m.timeout_ms,
                slot: slot_of(&m),
            })
    }

    /// Send a driver action to the owner and answer `out` from a task of
    /// its own: the link task does not wait for the action. One action per
    /// connection is queued or running at a time; another answers `busy`
    /// at once, so actions (of any caller, even at level `read`) delay the
    /// connection's polls by one action at most (final review I1).
    pub(super) async fn run_action(
        &self,
        found: FoundAction,
        action: &str,
        args: Value,
        out: ReplySink,
    ) -> Result<()> {
        let FoundAction {
            conn,
            dev,
            point,
            timeout_ms,
            slot,
        } = found;
        // A device action whose answer is a folder to import (ADR 0059):
        // the link task imports it and answers the caller.
        let import = match (&dev, &point) {
            (Some(d), None) if self.drv.reads_folder(action) => {
                Some((self.ctx.clone(), conn.clone(), d.clone(), action.to_owned()))
            }
            _ => None,
        };
        let run = self
            .conns
            .get(&conn)
            .and_then(|c| c.run.as_ref())
            .ok_or_else(|| LinkError::new(Status::Disconnected, "connection not running"))?;
        // A set waiting for the owner runs before the next action: both come
        // through the link task, which waits for the set's answer, so no
        // action can take the slot meanwhile (fairness, P32).
        if run
            .acting
            .compare_exchange(SLOT_FREE, slot, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return Err(LinkError::new(
                Status::Busy,
                "an action runs on this connection: try again",
            ));
        }
        let (tx, rx) = oneshot::channel();
        // Frees the slot once answered, or dropped unanswered.
        let reply = ActionReply {
            tx: Some(tx),
            slot: run.acting.clone(),
        };
        let gen = run.gen;
        let bound = timeout_ms.map(|ms| Duration::from_millis(ms.into()));
        // The SDK's bound on this call, counted from the request.
        let deadline = out.since() + bound.unwrap_or_else(|| self.ctx.driver_timeout());
        // Never wait for room: a full queue answers `busy` and does not
        // stall the link task (P12). A refused request drops its reply,
        // which frees the slot.
        run.tx
            .try_send(Req::Invoke {
                dev,
                point,
                action: action.to_owned(),
                args,
                gen,
                bound,
                deadline,
                reply,
            })
            .map_err(|e| match e {
                mpsc::error::TrySendError::Full(_) => {
                    LinkError::new(Status::Busy, "connection busy: too many requests queued")
                }
                mpsc::error::TrySendError::Closed(_) => {
                    LinkError::new(Status::Disconnected, "connection stopped")
                }
            })?;
        tokio::spawn(
            async move {
                let _ = match rx.await {
                    Ok(Ok(v)) => match import {
                        Some((ctx, conn, dev, action)) => {
                            let ev = FwEvent::Import {
                                conn,
                                gen,
                                dev,
                                action,
                                answer: v,
                                out,
                            };
                            match ctx.post(ev) {
                                Ok(()) => Ok(()),
                                Err(e) => {
                                    let FwEvent::Import { out, .. } = e.event else {
                                        return;
                                    };
                                    out.error(post_refused(e.kind)).await
                                }
                            }
                        }
                        None => out.reply(v).await,
                    },
                    Ok(Err(e)) => out.error(e).await,
                    Err(_) => {
                        out.error(LinkError::new(Status::Disconnected, "connection stopped"))
                            .await
                    }
                };
            }
            .in_current_span(),
        );
        Ok(())
    }

    /// Device/point change: new plan for the owner, new tickers, no
    /// reconnect. The next generation of the plan ([`View`]): requests
    /// queued or running under the old one never publish after this
    /// returns. It waits only for a publish in progress (no device I/O).
    pub(super) async fn replan(&mut self, conn: &str) {
        let devs = Arc::new(self.dev_map(conn));
        let server = self.conns.get(conn).is_some_and(|c| c.server(self.drv));
        let Some(run) = self.conns.get_mut(conn).and_then(|c| c.run.take()) else {
            return;
        };
        let was = self.joined.begin();
        let mut all = true;
        let names = self.dev_names(conn);
        let _ = run.tick_stop.send(true);
        for t in run.tickers {
            all &= ended(t, Duration::from_secs(1)).await;
        }
        let gen = {
            let mut v = run.view.write().await;
            v.gen = run_token();
            v.devs = devs.clone();
            v.names = names;
            v.since = tokio::time::Instant::now();
            v.gen
        };
        let (tickers, tick_stop) = self
            .start_tickers(&devs, &run.tx, &run.view, gen, server)
            .await;
        if server {
            // Nothing else wakes the owner of a server: it hands the new
            // plan to the server at once (a new point is served now). Never
            // wait for room: a full queue wakes it anyway, and it serves
            // the new plan before its next request.
            let _ = run.tx.try_send(Req::Serve);
        }
        let run = ConnRun {
            tickers,
            tick_stop,
            gen,
            ..run
        };
        // as in `bring_up`: the entry is there, and a run never outlives it
        match self.conns.get_mut(conn) {
            Some(c) => c.run = Some(run),
            None => all &= stop_run(run).await,
        }
        self.joined.end(was, all);
    }

    pub(super) fn export(&self) -> Value {
        let mut conns = Map::new();
        for (cn, c) in &self.conns {
            let mut cm = with_display(c.slot.shown(), &c.slot.display);
            cm.insert("enabled".into(), Value::Bool(c.enabled));
            let mut devs = Map::new();
            for (dn, d) in &c.devices {
                let mut dm = with_display(d.slot.shown(), &d.slot.display);
                dm.insert("enabled".into(), Value::Bool(d.enabled));
                dm.extend(d.branch(&[], &|p| with_display(p.shown(), &p.display)));
                devs.insert(dn.clone(), Value::Map(dm));
            }
            cm.insert("devices".into(), Value::Map(devs));
            conns.insert(cn.clone(), Value::Map(cm));
        }
        let mut m = Map::new();
        m.insert(
            "poll_unsubscribed".into(),
            Value::Bool(self.poll_unsubscribed),
        );
        m.insert("connections".into(), Value::Map(conns));
        Value::Map(m)
    }

    /// The whole tree with secrets (for `persist` only, never a reply).
    pub(super) fn full_tree(&self) -> Value {
        let mut conns = Map::new();
        for (cn, c) in &self.conns {
            let mut cm = c.slot.stored();
            c.slot.leave_defaults_out(self.drv, &mut cm);
            cm.insert("enabled".into(), Value::Bool(c.enabled));
            if c.imported {
                cm.insert(IMPORTED.into(), Value::Bool(true));
            }
            let mut devs = Map::new();
            for (dn, d) in &c.devices {
                let mut dm = d.slot.stored();
                dm.insert("enabled".into(), Value::Bool(d.enabled));
                dm.extend(d.branch(&[], &Slot::stored));
                devs.insert(dn.clone(), Value::Map(dm));
            }
            cm.insert("devices".into(), Value::Map(devs));
            conns.insert(cn.clone(), Value::Map(cm));
        }
        let mut m = Map::new();
        m.insert(
            "poll_unsubscribed".into(),
            Value::Bool(self.poll_unsubscribed),
        );
        m.insert("connections".into(), Value::Map(conns));
        Value::Map(m)
    }

    pub(super) fn conn_mut(&mut self, name: &str) -> Result<&mut ConnEntry> {
        self.conns
            .get_mut(name)
            .ok_or_else(|| LinkError::not_found(name.to_owned()))
    }
}

/// Stop a connection's owner and tickers. `false`: one of them did not end
/// and may still have the driver.
#[must_use]
pub(super) async fn stop_run(run: ConnRun) -> bool {
    let _ = run.tick_stop.send(true);
    let _ = run.stop.send(true);
    let second = Duration::from_secs(1);
    let mut joined = true;
    for t in run.tickers {
        joined &= ended(t, second).await;
    }
    joined &= ended(run.owner, 3 * second).await;
    if let Some((task, _)) = run.flusher {
        joined &= ended(task, second).await;
    }
    joined
}

/// Wait `most` for `task`, then abort it. `false`: it runs all the same, it
/// is in a call that does not return.
async fn ended(mut task: tokio::task::JoinHandle<()>, most: Duration) -> bool {
    if tokio::time::timeout(most, &mut task).await.is_ok() {
        return true;
    }
    task.abort();
    tokio::time::timeout(Duration::from_secs(1), task)
        .await
        .is_ok()
}

/// The answer to a caller whose folder was read but not handed to the link
/// task for its import ([`LinkCtx::post`] refused it).
fn post_refused(kind: crate::ctx::PostErrorKind) -> LinkError {
    use crate::ctx::PostErrorKind;
    match kind {
        PostErrorKind::Full => LinkError::new(
            Status::Busy,
            "the link is busy: read, but nothing imported; try again",
        ),
        PostErrorKind::NotStarted => LinkError::new(
            Status::Busy,
            "the link is starting: read, but nothing imported; try again",
        ),
        PostErrorKind::Closed => LinkError::new(
            Status::Disconnected,
            "the link stopped: read, but nothing imported",
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(
        owner: tokio::task::JoinHandle<()>,
        tickers: Vec<tokio::task::JoinHandle<()>>,
    ) -> ConnRun {
        ConnRun {
            tx: mpsc::channel(1).0,
            acting: Arc::new(AtomicU8::new(SLOT_FREE)),
            note: NoteSlot::default(),
            view: Arc::new(tokio::sync::RwLock::new(View {
                gen: 1,
                devs: Arc::default(),
                names: Arc::default(),
                since: tokio::time::Instant::now(),
            })),
            gen: 1,
            stop: watch::channel(false).0,
            owner,
            tickers,
            tick_stop: watch::channel(false).0,
            book: diag::new_book(std::iter::empty::<&String>()),
            flusher: None,
        }
    }

    /// Security: a task in a call that does not return still has the driver,
    /// so its stop is no end. One that only waits ends with the abort.
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn a_task_that_does_not_end_is_told() {
        let stuck = || {
            tokio::spawn(async {
                std::thread::sleep(Duration::from_secs(8));
            })
        };
        let waits = || tokio::spawn(std::future::pending());
        let done = || tokio::spawn(async {});
        assert!(stop_run(run(done(), vec![done()])).await);
        assert!(stop_run(run(waits(), vec![waits()])).await);
        assert!(!stop_run(run(stuck(), Vec::new())).await);
        assert!(!stop_run(run(done(), vec![stuck()])).await);
    }

    #[derive(Debug, Clone, PartialEq, crate::Params)]
    struct Nil {}

    /// A driver whose poll keeps its thread until [`Release`] is dropped.
    struct Stuck;

    /// A poll of [`Stuck`] has begun.
    static POLLING: tokio::sync::Notify = tokio::sync::Notify::const_new();
    static RELEASED: AtomicBool = AtomicBool::new(false);

    /// Ends the polls of [`Stuck`], also when the test fails: the runtime
    /// waits for its threads.
    struct Release;

    impl Drop for Release {
        fn drop(&mut self) {
            RELEASED.store(true, Ordering::SeqCst);
        }
    }

    impl Driver for Stuck {
        const NAME: &'static str = "stuck";
        const VERSION: &'static str = "0.1.0";
        type Conn = Nil;
        type Dev = Nil;
        type Point = Nil;
        type Transport = ();
        type Plan = Vec<PointId>;

        async fn open(_: &Nil) -> std::result::Result<(), DriverError> {
            Ok(())
        }
        async fn ping(_: &mut (), _: &Nil) -> std::result::Result<(), DriverError> {
            Ok(())
        }
        fn plan(_: &Nil, points: &[(PointId, Nil)]) -> Vec<PointId> {
            points.iter().map(|(id, _)| id.clone()).collect()
        }
        async fn poll(
            _: &mut (),
            _: &Nil,
            _: &Vec<PointId>,
        ) -> Vec<(PointId, std::result::Result<Value, DriverError>)> {
            POLLING.notify_one();
            while !RELEASED.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(1));
            }
            Vec::new()
        }
        async fn write(
            _: &mut (),
            _: &Nil,
            _: &str,
            _: &Nil,
            _: &Value,
        ) -> std::result::Result<(), DriverError> {
            Ok(())
        }
        fn point_meta(_: &Nil) -> NodeMeta {
            NodeMeta::number()
        }
        fn poll_period(_: &Nil) -> Duration {
            Duration::from_millis(50)
        }
    }

    /// Poll `f` up to `polls` times, each time it asks for it, and drop it.
    /// `true`: it was done.
    async fn polled(f: impl std::future::Future<Output = ()>, polls: usize) -> bool {
        let mut f = std::pin::pin!(f);
        let mut n = 0;
        std::future::poll_fn(|cx| {
            let done = f.as_mut().poll(cx).is_ready();
            n += 1;
            if done || n >= polls {
                std::task::Poll::Ready(done)
            } else {
                std::task::Poll::Pending
            }
        })
        .await
    }

    /// Security: a caller that leaves in the middle of a stop, a change of the
    /// plan or a start leaves no task that nobody knows of.
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn a_caller_that_leaves_is_told_too() {
        let map = |k: &str, v: Value| Value::Map([(k.to_owned(), v)].into());
        let none = || Value::Map(Map::new());
        let dev = map("points", map("p", none()));
        let tree = map("connections", map("c", map("devices", map("d", dev))));
        // nobody subscribes, so nothing of this tree is polled
        let mut quiet = map_of(&tree);
        quiet.insert("poll_unsubscribed".into(), Value::Bool(false));
        let h = crate::TestHarness::<Framework<Stuck>>::start(Tree(Value::Null)).await;
        let core = |tree| Core::start(erased::<Stuck>(), Tree(tree), h.ctx().clone());
        let mut c = core(Value::Map(quiet)).await.unwrap();

        // a new plan waits for a ticker of the old one that has not ended
        let run = c.conns.get_mut("c").unwrap().run.as_mut().unwrap();
        let ticker = tokio::spawn(std::future::pending());
        let end = ticker.abort_handle();
        run.tickers.insert(0, ticker);
        assert!(!polled(c.replan("c"), 1).await);
        assert!(c.conns["c"].run.is_none() && !c.joined.0);
        end.abort();

        // and for a publish that still goes by the old one
        c.joined = Joined(true);
        c.bring_up("c").await;
        assert!(c.joined.0);
        let run = c.conns.get_mut("c").unwrap().run.as_mut().unwrap();
        let _ = run.tick_stop.send(true);
        for t in run.tickers.drain(..) {
            t.await.unwrap();
        }
        let view = run.view.clone();
        let publish = view.read().await;
        assert!(!polled(c.replan("c"), 1).await);
        assert!(c.conns["c"].run.is_none() && !c.joined.0);
        drop(publish);

        // a whole one
        c.joined = Joined(true);
        c.bring_up("c").await;
        c.replan("c").await;
        assert!(c.conns["c"].run.is_some() && c.joined.0);

        // a start, left at whatever await: no owner was started, or it is
        // told. An owner has the connection's config as long as it runs. (Today
        // no await of a start has to wait, so the first poll is a whole one.)
        for polls in 1.. {
            c.tear_down("c").await;
            let cfg = c.conns["c"].slot.cfg.clone().unwrap();
            // the tree and this test; an owner that was left ends by itself
            while Arc::strong_count(&cfg) > 2 {
                tokio::task::yield_now().await;
            }
            c.joined = Joined(true);
            let done = polled(c.bring_up("c"), polls).await;
            let in_tree = c.conns["c"].run.is_some();
            assert_eq!(in_tree, done);
            assert!(
                in_tree || !c.joined.0 || Arc::strong_count(&cfg) == 2,
                "after {polls} polls"
            );
            if done {
                assert!(c.joined.0);
                break;
            }
        }
        c.stop().await;
        assert!(c.joined.0);

        // a stop, while the owner is in a poll that does not return
        let release = Release;
        let mut c = core(tree).await.unwrap();
        POLLING.notified().await;
        assert!(c.joined.0);
        assert!(!polled(c.tear_down("c"), 1).await);
        assert!(!c.joined.0);
        c.stop().await;
        assert!(!c.joined.0, "a later stop does not know of it");
        drop(release);
        h.stop().await;
    }
}
