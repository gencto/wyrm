//! The owner task of one connection: tickers for polls and pings, the
//! health of devices and the serve loop of requests.

use super::*;

/// What a poll ticker serves: one poll group of a device.
pub(super) struct Ticker {
    pub(super) drv: Drv,
    pub(super) ctx: LinkCtx,
    pub(super) view: SharedView,
    pub(super) tx: mpsc::Sender<Req>,
    pub(super) dev: String,
    pub(super) group: usize,
    /// The plan generation the ticker was started for.
    pub(super) gen: u64,
    pub(super) period: Duration,
    pub(super) inflight: Arc<AtomicU8>,
    /// The node keys of the group's points.
    pub(super) paths: Vec<String>,
}

impl Ticker {
    /// One more period in which the group's poll could not run (it waits
    /// in the queue behind an action or a long write series, or the queue
    /// is full): after [`Driver::stale_misses`] in a row the group's good
    /// points go `uncertain/stale` (final review M3). A poll that runs
    /// counts its own outcome instead ([`Owner::dev_miss`]).
    pub(super) async fn waited(&self, waits: &mut u32) {
        if !self.drv.stale_while_waiting() {
            return;
        }
        *waits = waits.saturating_add(1);
        if *waits != self.drv.stale_misses().max(1) {
            return;
        }
        // Only while the plan is current: nothing of an old plan publishes
        // after a re-plan (P19).
        let current = self.view.read().await;
        if current.gen == self.gen {
            mark_stale(&self.ctx, self.paths.iter().cloned()).await;
        }
    }
}

pub(super) async fn poll_ticker(
    t: Ticker,
    pubs: Vec<PointPublisher>,
    poll_unsubscribed: bool,
    mut stop: watch::Receiver<bool>,
) {
    let mut iv = tokio::time::interval(t.period);
    iv.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    // Periods in a row in which the group's poll could not run.
    let mut waits = 0u32;
    // The last tick queued a poll.
    let mut queued = false;
    loop {
        tokio::select! {
            _ = iv.tick() => {}
            _ = stop.changed() => return,
        }
        // No pile-up: a slow device skips ticks instead of queueing them.
        match t.inflight.load(Ordering::Acquire) {
            POLL_RUNNING => {
                waits = 0;
                continue;
            }
            POLL_QUEUED => {
                t.waited(&mut waits).await;
                continue;
            }
            _ if queued => waits = 0,
            _ => {}
        }
        if !poll_unsubscribed {
            let mut any = false;
            for p in &pubs {
                if p.has_subscribers().await {
                    any = true;
                    break;
                }
            }
            if !any {
                // Not polled on purpose: no miss.
                (waits, queued) = (0, false);
                continue;
            }
        }
        t.inflight.store(POLL_QUEUED, Ordering::Release);
        queued =
            t.tx.try_send(Req::Poll {
                dev: t.dev.clone(),
                group: t.group,
                gen: t.gen,
                inflight: t.inflight.clone(),
            })
            .is_ok();
        if !queued {
            t.inflight.store(POLL_IDLE, Ordering::Release);
            t.waited(&mut waits).await;
        }
    }
}

pub(super) async fn ping_ticker(
    tx: mpsc::Sender<Req>,
    dev: String,
    gen: u64,
    period: Duration,
    mut stop: watch::Receiver<bool>,
) {
    let inflight = Arc::new(AtomicBool::new(false));
    let mut iv = tokio::time::interval(period);
    iv.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        tokio::select! {
            _ = iv.tick() => {}
            _ = stop.changed() => return,
        }
        // No pile-up: while the last ping waits for the owner or runs (a
        // long action holds it), ticks are skipped.
        if inflight.swap(true, Ordering::AcqRel) {
            continue;
        }
        let ping = Req::Ping {
            dev: dev.clone(),
            gen,
            inflight: inflight.clone(),
        };
        if tx.try_send(ping).is_err() {
            inflight.store(false, Ordering::Release);
        }
    }
}

/// Per-device bookkeeping inside the owner.
struct DevHealth {
    pub(super) state: Option<NodeState>,
    /// Misses in a row (polls and pings): the quality ladder.
    misses: u32,
    /// Of those, the polls without an answer since the last poll that
    /// answered: an answered ping forgives only the others (final review
    /// M2), so a device whose polls time out but whose pings answer stays
    /// `bad/comm_fail`.
    poll_misses: u32,
    /// Misses in a row of single points (by path) whose result was
    /// [`DriverError::Device`] while other points of the device answered.
    point_misses: BTreeMap<String, u32>,
    /// The device's run token this entry is about ([`run_token`]).
    pub(super) token: u64,
}

struct Owner {
    pub(super) drv: Drv,
    pub(super) ctx: LinkCtx,
    pub(super) conn: String,
    pub(super) view: SharedView,
    /// The plan of [`Owner::gen`] (refreshed before every request).
    pub(super) devs: Arc<DevMap>,
    pub(super) gen: u64,
    health: BTreeMap<String, DevHealth>,
    pub(super) book: diag::SharedBook,
    /// A server connection ([`Driver::is_server`]).
    pub(super) server: bool,
    /// The plan the server was last handed ([`Driver::serve`]) and its
    /// generation; `None` on a transport just opened.
    pub(super) served: Option<(u64, Arc<DevMap>)>,
    /// The [`Driver::status_note`] its `status` leaf shows.
    pub(super) note: NoteSlot,
    /// The tasks that wait for the answers of actions answered later
    /// ([`Driver::invoke_later`]). They end with the transport they were
    /// started on: aborted when the connection stops or breaks, and when
    /// the owner ends (a dropped set aborts its tasks), so none keeps a
    /// handle of an old transport.
    later: tokio::task::JoinSet<LaterDone>,
}

/// What a task of [`Owner::later`] gives back when its action answered:
/// the device the action ran on (`None`: the connection) and whether its
/// bound cut it, for [`Owner::record`].
type LaterDone = (Option<String>, bool);

impl Owner {
    /// Take the current plan.
    pub(super) async fn refresh(&mut self) {
        let view = self.view.clone();
        let v = view.read().await;
        self.adopt(&v);
    }

    /// Use plan `v`. On a new generation, forget the state and misses of
    /// devices that left it or got a new run token (added, edited, started,
    /// restarted, replaced), so their next outcome is published afresh.
    fn adopt(&mut self, v: &View) {
        if v.gen != self.gen {
            self.health
                .retain(|d, h| v.devs.get(d).is_some_and(|r| r.token == h.token));
        }
        self.devs = v.devs.clone();
        self.gen = v.gen;
    }

    /// The bookkeeping of `dev` under the current plan.
    fn health(&mut self, dev: &str) -> &mut DevHealth {
        let token = self.devs.get(dev).map_or(0, |r| r.token);
        self.health.entry(dev.to_owned()).or_insert(DevHealth {
            state: None,
            misses: 0,
            poll_misses: 0,
            point_misses: BTreeMap::new(),
            token,
        })
    }

    /// Count the requests of the operation that just ran for `dev` (or the
    /// connection); `cut` = its bound cut it, which counts one timeout (the
    /// request on the wire never got its outcome).
    pub(super) fn record(&self, t: &mut Port, dev: Option<&str>, cut: bool) {
        if !self.drv.diagnostics() {
            return;
        }
        let mut out = self.drv.take_outcomes(t);
        if cut {
            out.push(Outcome::Timeout);
        }
        diag::record(&self.book, dev, &out, self.drv.diag_extra());
    }

    fn dev_points(&self, dev: &str) -> Vec<String> {
        self.devs
            .get(dev)
            .map(|d| d.paths.values().cloned().collect())
            .unwrap_or_default()
    }

    async fn dev_state(&mut self, dev: &str, s: NodeState, err: Option<&str>) {
        let h = self.health(dev);
        if h.state == Some(s) && err.is_none() {
            return;
        }
        h.state = Some(s);
        set_status(&self.ctx, &format!("{}/{dev}", self.conn), s, err).await;
    }

    /// The device answered a poll (or a server serves it).
    async fn dev_ok(&mut self, dev: &str) {
        let h = self.health(dev);
        (h.misses, h.poll_misses) = (0, 0);
        self.dev_state(dev, NodeState::Connected, None).await;
    }

    /// The device answered a ping: `Connected`, but the misses its polls
    /// earned stay (final review M2). Its points keep their quality until a
    /// poll answers: the ladder neither starts again nor goes back.
    async fn ping_ok(&mut self, dev: &str) {
        let limit = self.drv.stale_misses().max(1);
        let h = self.health(dev);
        h.misses = h.poll_misses;
        // A device whose polls failed stays `Failed` with its error until
        // a poll answers: `Connected` over `bad` points would mislead.
        if h.poll_misses < limit {
            self.dev_state(dev, NodeState::Connected, None).await;
        }
    }

    /// Quality ladder: first miss → `uncertain/stale` (good points only);
    /// `stale_misses` → device `Failed`, points `bad/comm_fail`. `poll`: a
    /// poll's miss, not a ping's.
    async fn dev_miss(&mut self, dev: &str, why: &str, poll: bool) {
        let misses = {
            let h = self.health(dev);
            h.misses += 1;
            if poll {
                h.poll_misses += 1;
            }
            h.misses
        };
        if misses == 1 {
            mark_stale(&self.ctx, self.dev_points(dev)).await;
        }
        // `>=`: a ping that answered in between does not reset the misses
        // polls earned, so the limit can be passed without being met.
        if misses >= self.drv.stale_misses().max(1) {
            if self.health(dev).state != Some(NodeState::Failed) {
                self.dev_state(dev, NodeState::Failed, Some(why)).await;
            }
            mark(
                &self.ctx,
                self.dev_points(dev),
                Quality::Bad,
                QUAL_COMM_FAIL,
            )
            .await;
        }
    }

    /// The device answered, but not for these points (a batch timed out):
    /// the same ladder as [`Owner::dev_miss`], per point, while the device
    /// stays `Connected`.
    pub(super) async fn points_missed(
        &mut self,
        dev: &str,
        answered: Vec<String>,
        missed: Vec<String>,
    ) {
        let limit = self.drv.stale_misses().max(1);
        let (mut stale, mut failed) = (Vec::new(), Vec::new());
        // A point already `bad` (the device failed, a point error) starts
        // at the limit: no answer never lifts it (M1).
        let missed: Vec<(String, bool)> = missed
            .into_iter()
            .map(|p| {
                let bad = self.ctx.last(&p).is_some_and(|s| s.q == Quality::Bad);
                (p, bad)
            })
            .collect();
        {
            let h = self.health(dev);
            for p in answered {
                h.point_misses.remove(&p);
            }
            for (p, bad) in missed {
                let n = h
                    .point_misses
                    .entry(p.clone())
                    .or_insert(if bad { limit } else { 0 });
                if *n >= limit {
                    continue;
                }
                *n += 1;
                if *n == 1 {
                    stale.push(p.clone());
                }
                if *n == limit {
                    failed.push(p);
                }
            }
        }
        mark_stale(&self.ctx, stale).await;
        mark(&self.ctx, failed, Quality::Bad, QUAL_COMM_FAIL).await;
    }

    /// Connection lost or not open: every device stopped by its parent.
    async fn cascade_down(&mut self) {
        let devs: Vec<String> = self.devs.keys().cloned().collect();
        for d in devs {
            let h = self.health(&d);
            (h.misses, h.poll_misses) = (0, 0);
            self.dev_state(&d, NodeState::StoppedByParent, None).await;
            mark(
                &self.ctx,
                self.dev_points(&d),
                Quality::Bad,
                QUAL_DISCONNECTED,
            )
            .await;
        }
    }

    /// Publish the values a server changed ([`Driver::take_changed`]) of the
    /// points in the current plan. Under the plan's read lock.
    pub(super) async fn publish_changed(&mut self, t: &mut Port) {
        let devs = self.devs.clone();
        for (dev, id, v) in self.drv.take_changed(t) {
            if let Some(path) = devs.get(&dev).and_then(|d| d.paths.get(&id)) {
                put_point(&self.ctx, path, v, Quality::Good, None, None, None).await;
            }
        }
    }

    /// The plan was handed to the server.
    fn plan_served(&self) -> bool {
        self.served
            .as_ref()
            .is_some_and(|(gen, _)| *gen == self.gen)
    }

    /// A server connection: hand the current plan to the server, then write
    /// the tree's last value of each point that is new to the server or
    /// whose params or device params changed (after open: every point), and
    /// publish what it serves. So values come from the tree: a reopened
    /// server, a device started again, a point edited to another scale
    /// serve the tree's value, and a point the tree never set has none. A
    /// point that stays as it was keeps what it serves (a master may have
    /// written it). A tree value the server does not take (it does not fit
    /// the point's new data type) is logged at warn and the point marked
    /// `bad/config_error`, its old value kept, until a value is served.
    /// Devices the server refuses show `Failed`, the others `Connected`.
    /// Under the plan's read lock; each write bounded by `bound`.
    async fn serve_plan(&mut self, t: &mut Port, bound: Duration) {
        let devs = self.devs.clone();
        let before = self.served.take().map(|(_, d)| d);
        let served: Vec<ServedDev<'_>> = devs
            .iter()
            .map(|(name, d)| ServedDev {
                name,
                dev: &*d.cfg,
                points: &d.points,
            })
            .collect();
        let refused: BTreeMap<String, String> = self.drv.serve(t, &served).into_iter().collect();
        self.served = Some((self.gen, devs.clone()));
        let same = |name: &str, d: &DevRun, id: &str, p: &dyn Cfg| {
            before
                .as_ref()
                .and_then(|b| b.get(name))
                .is_some_and(|old| {
                    old.cfg.same(&*d.cfg) && old.points.get(id).is_some_and(|o| o.same(p))
                })
        };
        for (name, d) in devs.iter().filter(|(n, _)| !refused.contains_key(*n)) {
            for (id, p) in &d.points {
                if same(name, d, id, &**p) {
                    continue;
                }
                let Some(path) = d.paths.get(id) else {
                    continue;
                };
                let Some(last) = self.ctx.last(path) else {
                    continue;
                };
                let w = self.drv.write(t, &*d.cfg, id, &**p, &last.v);
                let w = tokio::time::timeout(bound, w);
                let why = match w.await {
                    Ok(Ok(())) => continue,
                    Ok(Err(e)) => e.to_string(),
                    Err(_) => "timed out".to_owned(),
                };
                // The server does not serve the tree's value (it does not fit
                // the point's new params): the broker would keep the old
                // value at good quality. Bad until the tree or the remote
                // side gives one the server takes (the publish of a value it
                // serves follows below and wins). Published even when the
                // point is bad already (`bad/disconnected` while the server
                // was down): the reason changes, not only the quality, so
                // not `mark`, which skips a point of the same quality.
                warn!(point = %path, "the tree's last value is not served: {why}");
                let bad = Sample {
                    t: next_time(Some(&last), &last.v, None, now_us()),
                    v: last.v,
                    q: Quality::Bad,
                };
                let _ = self
                    .ctx
                    .update_sample(path, bad, Some(QUAL_CONFIG_ERROR))
                    .await;
            }
        }
        self.publish_changed(t).await;
        for d in devs.keys() {
            match refused.get(d) {
                Some(why) => self.dev_state(d, NodeState::Failed, Some(why)).await,
                None => self.dev_ok(d).await,
            }
        }
    }

    /// Show [`Driver::status_note`] of the open connection (`None`: clear a
    /// note shown before) as `attr.warning` of its `status` leaf.
    /// The note is kept in [`NoteSlot`], so a new declaration of the
    /// connection (`rescan`) shows it too (final review M4).
    pub(super) async fn note(&mut self, note: Option<&str>) {
        let mut shown = self.note.lock().await;
        if note.is_none() && shown.is_none() {
            return;
        }
        let _ = self
            .ctx
            .declare_node(&status_path(&self.conn), status_with(note))
            .await;
        *shown = note.map(str::to_owned);
    }

    async fn publish_results(
        &mut self,
        dev: &str,
        results: Vec<Reading>,
    ) -> std::result::Result<(), String> {
        let mut device_err = None;
        let mut any_ok = false;
        let mut missed = Vec::new();
        let mut answered = Vec::new();
        let devs = self.devs.clone();
        let run = devs.get(dev);
        let republish = run.and_then(|d| self.drv.republish(&*d.cfg));
        for Reading {
            point: id,
            value: r,
            at_us,
        } in results
        {
            let path = match run.and_then(|d| d.paths.get(&id)) {
                Some(p) => p.clone(),
                None => format!("{}/{dev}/{id}", self.conn),
            };
            match r {
                Ok(v) => {
                    any_ok = true;
                    put_point(&self.ctx, &path, v, Quality::Good, None, republish, at_us).await;
                    answered.push(path);
                }
                Err(DriverError::Point(e)) => {
                    any_ok = true; // the device answered
                    answered.push(path.clone());
                    debug!(point = %path, "point error: {e}");
                    let v = self.ctx.last(&path).map(|s| s.v).unwrap_or(Value::Null);
                    put_point(
                        &self.ctx,
                        &path,
                        v,
                        Quality::Bad,
                        Some(QUAL_DEVICE_ERROR),
                        republish,
                        at_us,
                    )
                    .await;
                }
                Err(DriverError::Device(e)) => {
                    device_err = Some(e);
                    missed.push(path);
                }
                Err(DriverError::Transport(e)) => return Err(e),
            }
        }
        match device_err {
            Some(e) if !any_ok => self.dev_miss(dev, &e, true).await,
            _ => {
                self.dev_ok(dev).await;
                self.points_missed(dev, answered, missed).await;
            }
        }
        Ok(())
    }
}

/// The connection owner: opens the transport, serves requests in order,
/// reconnects with capped, jittered backoff.
#[allow(
    clippy::too_many_arguments,
    reason = "the owner task takes what it owns by value: one argument per channel and view"
)]
pub(super) async fn owner(
    drv: Drv,
    ctx: LinkCtx,
    conn: String,
    cfg: CfgRef,
    imported: bool,
    view: SharedView,
    book: diag::SharedBook,
    note: NoteSlot,
    mut rx: mpsc::Receiver<Req>,
    mut stop: watch::Receiver<bool>,
) {
    let cfg = &*cfg;
    let timeout = drv.io_timeout(cfg);
    let (devs, gen) = {
        let v = view.read().await;
        (v.devs.clone(), v.gen)
    };
    let mut o = Owner {
        drv,
        ctx,
        conn,
        view,
        devs,
        gen,
        health: BTreeMap::new(),
        book,
        server: drv.is_server(cfg),
        served: None,
        note,
        later: tokio::task::JoinSet::new(),
    };
    let mut attempt = 0u32;
    loop {
        set_status(&o.ctx, &o.conn, NodeState::Connecting, None).await;
        let opened = tokio::select! {
            r = tokio::time::timeout(timeout, guarded(drv.open(cfg, imported))) => r,
            _ = stop.changed() => return,
        };
        let failure = match opened {
            Ok(Err(p)) => p,
            Ok(Ok(Ok(mut t))) => {
                attempt = 0;
                let t = &mut *t;
                o.record(t, None, false);
                let note = drv.status_note(t);
                if let Some(n) = &note {
                    warn!(conn = %o.conn, "{n}");
                }
                o.note(note.as_deref()).await;
                set_status(&o.ctx, &o.conn, NodeState::Connected, None).await;
                {
                    // Under the plan's read lock: a re-plan (an overwrite)
                    // waits for this loop and never sees it after.
                    let view = o.view.clone();
                    let v = view.read().await;
                    o.adopt(&v);
                    if o.server {
                        // A new server: every value from the tree.
                        o.served = None;
                        o.serve_plan(t, timeout).await;
                    } else {
                        let devs: Vec<String> = o.devs.keys().cloned().collect();
                        for d in devs {
                            o.dev_state(&d, NodeState::Connecting, None).await;
                        }
                    }
                }
                // A panic anywhere in serving (a driver's write, action or serve) is a
                // failure of the connection, as a transport error (security review LNK-2).
                let served = guarded(serve(&mut o, t, &mut rx, &mut stop, cfg)).await;
                // The actions answered later end with this transport: their
                // callers get `disconnected` (the dropped reply).
                o.later.shutdown().await;
                match served {
                    Ok(None) => {
                        o.note(None).await;
                        return;
                    }
                    Ok(Some(e)) | Err(e) => e,
                }
            }
            Ok(Ok(Err(e))) => e.to_string(),
            Err(_) => "open timed out".to_owned(),
        };
        warn!(conn = %o.conn, "connection failed: {failure}");
        o.note(None).await;
        set_status(&o.ctx, &o.conn, NodeState::Failed, Some(&failure)).await;
        {
            let view = o.view.clone();
            let v = view.read().await;
            o.adopt(&v);
            o.cascade_down().await;
        }
        // Backoff; writes meanwhile are answered `disconnected`.
        let sleep = tokio::time::sleep(backoff(attempt, jitter()));
        tokio::pin!(sleep);
        attempt = attempt.saturating_add(1);
        loop {
            tokio::select! {
                _ = &mut sleep => break,
                _ = stop.changed() => return,
                r = rx.recv() => match r {
                    None => return,
                    Some(Req::Write { reply, .. }) => {
                        let _ = reply.send(Err(LinkError::new(Status::Disconnected, failure.clone())));
                    }
                    Some(Req::Invoke { reply, .. }) => {
                        let _ = reply.send(Err(LinkError::new(Status::Disconnected, failure.clone())));
                    }
                    Some(Req::Poll { inflight, .. }) => {
                        inflight.store(POLL_IDLE, Ordering::Release);
                    }
                    Some(Req::Ping { inflight, .. }) => {
                        inflight.store(false, Ordering::Release);
                    }
                    // Served on the next open.
                    Some(Req::Serve) => {}
                },
            }
        }
    }
}

/// Run a driver future; a panic in it is `Err` with its message (security review LNK-2: a
/// panic in the owner task left the connection `Connected` with frozen good values).
async fn guarded<T>(f: impl std::future::Future<Output = T>) -> Result<T, String> {
    use futures_util::FutureExt;
    std::panic::AssertUnwindSafe(f)
        .catch_unwind()
        .await
        .map_err(|p| {
            let what = p
                .downcast_ref::<&str>()
                .map(|s| (*s).to_owned())
                .or_else(|| p.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "a panic".into());
            error!("driver panicked: {what}");
            format!("driver panicked: {what}")
        })
}

/// The first transport error among poll results.
fn transport_error(results: &[Reading]) -> Option<String> {
    results.iter().find_map(|r| match &r.value {
        Err(DriverError::Transport(e)) => Some(e.clone()),
        _ => None,
    })
}

/// What the owner serves next: one of its requests, or (a server) a
/// request of the remote side that [`Driver::remote`] took and that
/// [`Driver::apply_remote`] answers next.
pub(super) enum Next {
    Req(Req),
    /// [`Driver::remote`] took a request.
    Remote(std::result::Result<(), DriverError>),
    /// An action answered later ([`Driver::invoke_later`]) is done.
    Later(std::result::Result<LaterDone, tokio::task::JoinError>),
    /// A device came to a listening connection ([`Driver::arrivals`]).
    Arrival(std::result::Result<Came, DriverError>),
}

/// Serve requests on an open transport. `None` = stopped; `Some(err)` =
/// the transport broke. Pings are bounded by [`Driver::io_timeout`],
/// writes by [`Driver::write_timeout`], polls by [`Driver::poll_timeout`].
/// A server also serves its remote side ([`Driver::remote`]) and gets every
/// new plan before the next request ([`Driver::serve`]).
async fn serve(
    o: &mut Owner,
    t: &mut Port,
    rx: &mut mpsc::Receiver<Req>,
    stop: &mut watch::Receiver<bool>,
    cfg: &dyn Cfg,
) -> Option<String> {
    let drv = o.drv;
    let timeout = drv.io_timeout(cfg);
    let server = o.server;
    let listens = !server && drv.listens(cfg);
    loop {
        let waits = listens || (!server && drv.has_background(t));
        // Best effort: while the plan changes a known device counts as new, and
        // is told from one below.
        let view = o.view.clone();
        let known = |name: &str| view.try_read().is_ok_and(|v| v.names.contains(name));
        // The far side: a server's remote requests or the devices that come
        // to a listening connection (never both: a server does not listen).
        let far = async {
            if server {
                Next::Remote(drv.remote(t).await)
            } else if waits {
                Next::Arrival(drv.arrivals(t, &known).await)
            } else {
                std::future::pending().await
            }
        };
        let next = tokio::select! {
            r = rx.recv() => Next::Req(r?),
            n = far => n,
            Some(r) = o.later.join_next(), if !o.later.is_empty() => Next::Later(r),
            _ = stop.changed() => return None,
        };
        if let Next::Later(done) = next {
            // Count its requests, as for an action run here.
            if let Ok((dev, cut)) = done {
                o.record(t, dev.as_deref(), cut);
            }
            continue;
        }
        let next = match next {
            Next::Arrival(Err(DriverError::Transport(e))) => return Some(e),
            Next::Arrival(Err(e)) => {
                debug!(conn = %o.conn, "arrival skipped: {e}");
                continue;
            }
            Next::Arrival(Ok(a)) => {
                // Known already, running or not: nothing to add (the common
                // case, a session that came again).
                let known = o.view.read().await.names.contains(&a.name);
                if !known {
                    let ev = FwEvent::Arrive {
                        conn: o.conn.clone(),
                        arrival: a,
                    };
                    if let Err(e) = o.ctx.post(ev) {
                        if let FwEvent::Arrive { arrival, .. } = &e.event {
                            warn!(conn = %o.conn, device = %arrival.name, "device came, not added: {e}");
                        }
                    }
                }
                continue;
            }
            n => n,
        };
        o.refresh().await;
        // Results are published under the plan's read lock, and only while
        // it is still the plan of the request (P19).
        let view = o.view.clone();
        if server && !o.plan_served() {
            let current = view.read().await;
            if current.gen == o.gen {
                o.serve_plan(t, timeout).await;
            }
            drop(current);
        }
        let req = match next {
            Next::Req(r) => r,
            Next::Later(_) | Next::Arrival(_) => continue,
            Next::Remote(Err(DriverError::Transport(e))) => return Some(e),
            Next::Remote(Err(e)) => {
                debug!(conn = %o.conn, "remote request: {e}");
                continue;
            }
            Next::Remote(Ok(())) => {
                // Answered against the plan in force, which the server has:
                // a re-plan cannot come between (the read lock), and one
                // that came while the request waited makes it busy.
                let current = view.read().await;
                o.adopt(&current);
                if !o.plan_served() {
                    o.serve_plan(t, timeout).await;
                }
                let r = drv.apply_remote(t, current.since);
                o.record(t, r.dev.as_deref(), false);
                o.publish_changed(t).await;
                drop(current);
                // The remote side gets its answer once the tree shows it.
                if let Some(done) = r.done {
                    done();
                }
                continue;
            }
        };
        match req {
            Req::Serve => {}
            Req::Poll {
                dev,
                group,
                gen,
                inflight,
            } => {
                let devs = o.devs.clone();
                let planned = (gen == o.gen)
                    .then(|| devs.get(&dev))
                    .flatten()
                    .and_then(|d| d.groups.get(group).map(|g| (d, g)));
                let Some((d, g)) = planned else {
                    inflight.store(POLL_IDLE, Ordering::Release);
                    continue;
                };
                inflight.store(POLL_RUNNING, Ordering::Release);
                let bound = drv.poll_timeout(cfg, &*g.plan);
                let poll = drv.poll_readings(t, &*d.cfg, &*g.plan);
                let r = tokio::time::timeout(bound, guarded(poll)).await;
                inflight.store(POLL_IDLE, Ordering::Release);
                let r = match r {
                    Ok(Err(p)) => return Some(p),
                    Ok(Ok(v)) => Ok(v),
                    Err(e) => Err(e),
                };
                o.record(t, Some(&dev), r.is_err());
                let current = view.read().await;
                if current.gen != gen {
                    debug!(%dev, "poll results dropped: the plan changed");
                    if let Ok(results) = r {
                        if let Some(e) = transport_error(&results) {
                            return Some(e);
                        }
                    }
                    continue;
                }
                match r {
                    Err(_) => o.dev_miss(&dev, "poll timed out", true).await,
                    Ok(results) => {
                        if let Err(e) = o.publish_results(&dev, results).await {
                            return Some(e);
                        }
                    }
                }
                drop(current);
            }
            Req::Ping { dev, gen, inflight } => {
                let devs = o.devs.clone();
                let Some(d) = (gen == o.gen).then(|| devs.get(&dev)).flatten() else {
                    inflight.store(false, Ordering::Release);
                    continue;
                };
                let r = tokio::time::timeout(timeout, guarded(drv.ping(t, &*d.cfg))).await;
                inflight.store(false, Ordering::Release);
                let r = match r {
                    Ok(Err(p)) => return Some(p),
                    Ok(Ok(v)) => Ok(v),
                    Err(e) => Err(e),
                };
                o.record(t, Some(&dev), r.is_err());
                if let Ok(Err(DriverError::Transport(e))) = r {
                    return Some(e);
                }
                let current = view.read().await;
                if current.gen != gen {
                    continue;
                }
                match r {
                    Err(_) => o.dev_miss(&dev, "ping timed out", false).await,
                    Ok(Ok(())) | Ok(Err(DriverError::Point(_))) => o.ping_ok(&dev).await,
                    Ok(Err(DriverError::Device(e))) => o.dev_miss(&dev, &e, false).await,
                    Ok(Err(DriverError::Transport(_))) => {}
                }
                drop(current);
            }
            Req::Write {
                dev,
                point,
                value,
                gen,
                deadline,
                reply,
            } => {
                if reply.is_closed() || tokio::time::Instant::now() >= deadline {
                    // The caller already got `timeout`: a late write would
                    // change the device behind its back (P13).
                    debug!(%dev, %point, "write dropped: its caller stopped waiting");
                    let _ = reply.send(Err(LinkError::timeout("write not started in time")));
                    continue;
                }
                if gen != o.gen {
                    // The point was re-planned (edited, replaced) after the
                    // set came: never write with what replaced it (P19).
                    debug!(%dev, %point, "write dropped: the plan changed");
                    let _ = reply.send(Err(LinkError::new(
                        Status::Busy,
                        "the connection was reconfigured: not written, try again",
                    )));
                    continue;
                }
                let devs = o.devs.clone();
                let target = devs
                    .get(&dev)
                    .and_then(|d| d.points.get(&point).map(|p| (d, p)));
                let Some((d, p)) = target else {
                    let _ = reply.send(Err(LinkError::not_found(format!("{dev}/{point}"))));
                    continue;
                };
                let p = &**p;
                let bound = drv.write_timeout(cfg, p);
                let write = drv.write(t, &*d.cfg, &point, p, &value);
                let r = tokio::time::timeout(bound, write).await;
                o.record(t, Some(&dev), r.is_err());
                let r = match r {
                    Err(_) => Err(DriverError::Device("write timed out".into())),
                    Ok(r) => r,
                };
                let outcome = match r {
                    Ok(()) => Ok(()),
                    Err(DriverError::Point(e)) => Err(LinkError::invalid_parameter(e)),
                    Err(DriverError::Device(e)) => Err(LinkError::timeout(e)),
                    Err(DriverError::Transport(e)) => {
                        let _ = reply.send(Err(LinkError::new(Status::Disconnected, e.clone())));
                        return Some(e);
                    }
                };
                if server {
                    // The value set is the value served: publish what the
                    // server now serves (no read-back).
                    let current = view.read().await;
                    if current.gen == gen {
                        o.publish_changed(t).await;
                    } else {
                        let _ = drv.take_changed(t);
                    }
                    drop(current);
                    let _ = reply.send(outcome);
                    continue;
                }
                // Read back: the tree shows what the device holds (after a
                // failed write too, when the driver asks: a write may have
                // gone through in part).
                if outcome.is_ok() || drv.read_back_on_error(&*d.cfg) {
                    let plan = drv.plan(&*d.cfg, &[(point.as_str(), p)]);
                    let bound = drv.poll_timeout(cfg, &*plan);
                    let poll = drv.poll_readings(t, &*d.cfg, &*plan);
                    let r = tokio::time::timeout(bound, poll).await;
                    o.record(t, Some(&dev), r.is_err());
                    if let Ok(results) = r {
                        let current = view.read().await;
                        let published = if current.gen == gen {
                            o.publish_results(&dev, results).await
                        } else {
                            transport_error(&results).map_or(Ok(()), Err)
                        };
                        drop(current);
                        if let Err(e) = published {
                            let _ = reply.send(outcome);
                            return Some(e);
                        }
                    }
                }
                let _ = reply.send(outcome);
            }
            Req::Invoke {
                dev,
                point,
                action,
                args,
                gen,
                bound,
                deadline,
                reply,
            } => {
                let left = deadline.saturating_duration_since(tokio::time::Instant::now());
                if left.is_zero() {
                    // The caller gave up while the action waited its turn.
                    let _ = reply.send(Err(LinkError::timeout("action not started in time")));
                    continue;
                }
                if gen != o.gen {
                    // Asked of the plan before a re-plan (an edit, an
                    // overwrite): never run it on what replaced it (P19).
                    debug!(%action, "action dropped: the plan changed");
                    let _ = reply.send(Err(LinkError::new(
                        Status::Busy,
                        "the connection was reconfigured: not run, try again",
                    )));
                    continue;
                }
                let devs = o.devs.clone();
                let found = match (&dev, &point) {
                    (None, _) => Ok(Aim::Connection),
                    (Some(id), point) => match (devs.get(id), point) {
                        (Some(d), None) => Ok(Aim::Device { id, dev: &*d.cfg }),
                        (Some(d), Some(pt)) => match d.points.get(pt) {
                            Some(p) => Ok(Aim::Point {
                                device: id,
                                dev: &*d.cfg,
                                id: pt,
                                point: &**p,
                            }),
                            None => Err(LinkError::not_found(format!("{id}/{pt}"))),
                        },
                        (None, _) => Err(LinkError::new(
                            Status::Disconnected,
                            format!("device {id} is not running"),
                        )),
                    },
                };
                let target = match found {
                    Ok(t) => t,
                    Err(e) => {
                        let _ = reply.send(Err(e));
                        continue;
                    }
                };
                let bound = bound.unwrap_or(timeout).min(left);
                if let Some(later) = drv.invoke_later(t, cfg, target, &action, &args) {
                    // Started; its answer is waited for on a task of its own,
                    // so polls go on. The answer frees the action slot; the
                    // owner counts its requests when it is done.
                    o.record(t, dev.as_deref(), false);
                    o.later.spawn(
                        async move {
                            let (r, cut) = match tokio::time::timeout(bound, later).await {
                                Ok(r) => (r, false),
                                Err(_elapsed) => (
                                    Err(LinkError::timeout(format!("action {action} timed out"))),
                                    true,
                                ),
                            };
                            if reply.send(r).is_err() {
                                debug!("action answered after its caller stopped waiting");
                            }
                            (dev, cut)
                        }
                        .in_current_span(),
                    );
                    continue;
                }
                let invoke = drv.invoke(t, cfg, target, &action, &args);
                let r = tokio::time::timeout(bound, invoke).await;
                o.record(t, dev.as_deref(), r.is_err());
                match r {
                    Err(_) => {
                        let _ = reply.send(Err(LinkError::timeout(format!(
                            "action {action} timed out"
                        ))));
                    }
                    // The transport broke: reconnect.
                    Ok(Err(e)) if e.status == Status::Disconnected => {
                        let why = e.message.clone();
                        let _ = reply.send(Err(e));
                        return Some(why);
                    }
                    Ok(r) => {
                        let _ = reply.send(r);
                    }
                }
            }
        }
    }
}
