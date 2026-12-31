//! The embedded links of one router: which run, which are being started, and which still wait
//! for their turn after the router is up ([`EmbeddedHost::slow_start`]).

use std::sync::{MutexGuard, PoisonError};

use super::*;

/// How long [`Control::attach`] waits for the links that start slowly. A component compiled
/// before (a rebuild of the router) starts well within it, so a rebuild has its links up as it
/// always had; the first start of a broker goes on without the ones still compiling.
const SLOW_START_GRACE: Duration = Duration::from_secs(2);

#[derive(Default)]
struct State {
    links: HashMap<String, Box<dyn RunningLink>>,
    /// Links that start in the background and have not begun to.
    queued: HashSet<String>,
    starting: HashSet<String>,
    /// Links asked to stop while they start: the start stops them itself, also when who asked
    /// does not wait any more.
    unwanted: HashSet<String>,
    /// One start or stop of a link at a time.
    turns: HashMap<String, Arc<AsyncMutex<()>>>,
    /// The router goes: no link starts on it any more.
    closed: bool,
}

/// The embedded links of one router; clones are the same table.
#[derive(Clone, Default)]
pub struct Running(Arc<Mutex<State>>);

/// Takes a link out of `starting`, also when its start is dropped half way.
struct Starting<'a>(&'a Running, &'a str);

impl Drop for Starting<'_> {
    fn drop(&mut self) {
        self.0.state().starting.remove(self.1);
    }
}

impl Running {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    async fn turn(&self, id: &str) -> tokio::sync::OwnedMutexGuard<()> {
        let turn = self.state().turns.entry(id.to_owned()).or_default().clone();
        turn.lock_owned().await
    }

    /// The links that run, start or wait for their turn.
    pub(super) fn ids(&self) -> HashSet<String> {
        let s = self.state();
        s.links
            .keys()
            .chain(&s.queued)
            .chain(&s.starting)
            .cloned()
            .collect()
    }

    fn queue(&self, id: &str) {
        self.state().queued.insert(id.to_owned());
    }

    fn unqueue(&self, id: &str) -> bool {
        self.state().queued.remove(id)
    }

    /// Start the link `def`; nothing when it runs.
    pub(super) async fn start(
        &self,
        ctl: &Control,
        ctx: &LinkCtx,
        def: &LinkDef,
    ) -> Result<(), LinkError> {
        let _turn = self.turn(&def.id).await;
        self.unqueue(&def.id);
        self.start_in_turn(ctl, ctx, def).await
    }

    /// Start a queued link as the registry has it now: since it was queued an operator may have
    /// started, stopped, edited or removed it, or a restore may hold it.
    async fn start_queued(&self, ctl: &Control, ctx: &LinkCtx, id: &str) -> Result<(), LinkError> {
        let _turn = self.turn(id).await;
        if !self.unqueue(id) || ctl.link_hold(id).is_some() {
            return Ok(());
        }
        let def = {
            let reg = ctl.registry();
            if reg.stopped.contains(id) {
                return Ok(());
            }
            reg.links.get(id).cloned()
        };
        match def {
            Some(def) if def.mode == Mode::Embedded => self.start_in_turn(ctl, ctx, &def).await,
            _ => Ok(()),
        }
    }

    /// The caller holds the link's turn.
    async fn start_in_turn(
        &self,
        ctl: &Control,
        ctx: &LinkCtx,
        def: &LinkDef,
    ) -> Result<(), LinkError> {
        let id = def.id.as_str();
        ctl.require_package(&def.driver)?;
        {
            let mut s = self.state();
            if s.links.contains_key(id) {
                return Ok(());
            }
            if s.closed {
                return Err(LinkError::internal("the router is being rebuilt"));
            }
            s.unwanted.remove(id);
            s.starting.insert(id.to_owned());
        }
        let _starting = Starting(self, id);
        let lcfg = ctl.embedded_link_config(id, ctl.link_grants(def))?;
        let link = ctl
            .host
            .start(
                ctx.client().clone(),
                lcfg,
                def.driver.clone(),
                decode_params(&def.params),
            )
            .await?;
        let refused = {
            let mut s = self.state();
            if s.closed || s.unwanted.remove(id) {
                Some(link)
            } else {
                s.links.insert(id.to_owned(), link);
                None
            }
        };
        match refused {
            Some(link) => {
                link.stop().await;
                Err(LinkError::internal("stopped while it started"))
            }
            None => Ok(()),
        }
    }

    /// Stop the link, or keep it from starting; returns when nothing of it runs.
    pub(super) async fn stop(&self, id: &str) {
        {
            let mut s = self.state();
            s.queued.remove(id);
            if s.starting.contains(id) {
                s.unwanted.insert(id.to_owned());
            }
        }
        let _turn = self.turn(id).await;
        let link = {
            let mut s = self.state();
            s.unwanted.remove(id);
            s.links.remove(id)
        };
        if let Some(l) = link {
            l.stop().await;
        }
    }

    #[cfg(test)]
    pub(super) fn insert(&self, id: &str, link: Box<dyn RunningLink>) {
        self.state().links.insert(id.to_owned(), link);
    }

    /// Start no more links on this router.
    pub(super) fn close(&self) {
        let mut s = self.state();
        s.closed = true;
        s.queued.clear();
    }

    /// Take every link that runs, to stop it.
    pub(super) fn drain(&self) -> Vec<Box<dyn RunningLink>> {
        self.state().links.drain().map(|(_, l)| l).collect()
    }
}

/// How many embedded links start at a time: a WASM link compiles its component, seconds of
/// one core on a small board, and one core stays free for the router.
fn starts_at_a_time() -> usize {
    std::thread::available_parallelism()
        .map_or(1, |n| n.get().saturating_sub(1))
        .clamp(1, 8)
}

/// Start the embedded links `defs`, several at a time. Returns when each that starts at once
/// has started or failed (which is logged: a link that does not start holds no other). The
/// ones the host calls slow get [`SLOW_START_GRACE`] more and then go on in the task returned,
/// which ends early once `running` is closed.
pub(super) async fn start_all_embedded(
    ctl: &Arc<Control>,
    ctx: &LinkCtx,
    running: &Running,
    defs: Vec<LinkDef>,
) -> JoinHandle<()> {
    let turns = Arc::new(tokio::sync::Semaphore::new(starts_at_a_time()));
    let (slow, quick): (Vec<_>, Vec<_>) = defs
        .into_iter()
        .partition(|d| ctl.host.slow_start(&d.driver));
    // all of them at once: the slow ones show as starting while the others start
    for def in quick.iter().chain(&slow) {
        running.queue(&def.id);
    }
    let start = |defs: Vec<LinkDef>| {
        let mut starts = tokio::task::JoinSet::new();
        for def in defs {
            let (ctl, ctx, running) = (ctl.clone(), ctx.clone(), running.clone());
            let turns = turns.clone();
            starts.spawn(async move {
                // the semaphore is never closed
                let _turn = turns.acquire_owned().await;
                if let Err(e) = running.start_queued(&ctl, &ctx, &def.id).await {
                    warn!(link = %def.id, "embedded start failed: {}", e.message);
                }
            });
        }
        starts
    };
    join(start(quick)).await;
    let slow = start(slow);
    let mut rest = tokio::spawn(join(slow));
    if tokio::time::timeout(SLOW_START_GRACE, &mut rest)
        .await
        .is_ok()
    {
        return tokio::spawn(async {});
    }
    info!("the broker goes on; WASM links still start");
    rest
}

async fn join(mut starts: tokio::task::JoinSet<()>) {
    while let Some(done) = starts.join_next().await {
        if let Err(e) = done {
            warn!("embedded start: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{control_asking, control_hosted};
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

    /// Every driver but `quick` starts when the test lets it (a permit of `go`).
    struct Gate {
        go: tokio::sync::Semaphore,
        /// The params of every start asked for.
        asked: Mutex<Vec<Value>>,
        up: AtomicUsize,
    }

    struct Up(Arc<Gate>);

    impl RunningLink for Up {
        fn stop(self: Box<Self>) -> BoxFut<'static, ()> {
            Box::pin(async move {
                self.0.up.fetch_sub(1, SeqCst);
            })
        }
    }

    struct Slow(Arc<Gate>);

    impl EmbeddedHost for Slow {
        fn drivers(&self) -> Vec<&'static str> {
            vec!["slow", "quick"]
        }
        fn validate(&self, _: &str, _: &Value) -> Result<(), LinkError> {
            Ok(())
        }
        fn slow_start(&self, driver: &str) -> bool {
            driver != "quick"
        }
        fn start(
            &self,
            _: Session,
            _: LinkConfig,
            driver: String,
            params: Value,
        ) -> BoxFut<'static, Result<Box<dyn RunningLink>, LinkError>> {
            let gate = self.0.clone();
            Box::pin(async move {
                gate.asked.lock().unwrap().push(params);
                if driver != "quick" {
                    gate.go.acquire().await.unwrap().forget();
                }
                gate.up.fetch_add(1, SeqCst);
                Ok(Box::new(Up(gate)) as Box<dyn RunningLink>)
            })
        }
    }

    fn def(id: &str, driver: &str, param: u64) -> LinkDef {
        let params = Value::Map([("n".to_owned(), Value::UInt(param))].into());
        LinkDef {
            id: id.into(),
            driver: driver.into(),
            mode: Mode::Embedded,
            params: encode_params(&params).unwrap(),
            token_hash: String::new(),
            rev: 1,
            origin: Origin::Runtime,
            created: 0,
            display: None,
            granted: None,
            log_level: None,
            grants: Vec::new(),
            host: None,
        }
    }

    struct Bench {
        gate: Arc<Gate>,
        ctl: Arc<Control>,
        session: Session,
        at: Attached,
    }

    /// A broker with the links `defs`, attached.
    async fn attached(name: &str, defs: Vec<LinkDef>) -> Bench {
        let gate = gate();
        let ctl = control_hosted(name, Arc::new(Slow(gate.clone())));
        attached_to(ctl, gate, defs).await
    }

    fn gate() -> Arc<Gate> {
        Arc::new(Gate {
            go: tokio::sync::Semaphore::new(0),
            asked: Mutex::default(),
            up: AtomicUsize::new(0),
        })
    }

    async fn attached_to(ctl: Arc<Control>, gate: Arc<Gate>, defs: Vec<LinkDef>) -> Bench {
        for d in defs {
            ctl.apply(Op::Install(d)).unwrap();
        }
        let mut zc = zenoh::Config::default();
        for (k, v) in [
            ("mode", r#""peer""#),
            ("listen/endpoints", "[]"),
            ("connect/endpoints", "[]"),
            ("scouting/multicast/enabled", "false"),
            ("scouting/gossip/enabled", "false"),
        ] {
            zc.insert_json5(k, v).unwrap();
        }
        let session = zenoh::open(zc).await.unwrap();
        let at = ctl.attach(session.clone()).await.unwrap();
        Bench {
            gate,
            ctl,
            session,
            at,
        }
    }

    impl Bench {
        fn admin(&self) -> Admin {
            Admin {
                ctx: self.at.ctx().unwrap().clone(),
                ctl: self.ctl.clone(),
                embedded: self.at.embedded.clone(),
                _broker: None,
            }
        }
        fn asked(&self) -> Vec<Value> {
            self.gate.asked.lock().unwrap().clone()
        }
        fn up(&self) -> usize {
            self.gate.up.load(SeqCst)
        }
        async fn until(&self, what: &str, ok: impl Fn(&Self) -> bool) {
            for _ in 0..500 {
                if ok(self) {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            panic!("not in 5 s: {what}");
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn the_broker_goes_on_while_a_slow_link_starts() {
        let b = attached("slow-on", vec![def("a", "quick", 1), def("z", "slow", 1)]).await;
        // `attach` came back with the quick link up and the slow one on its way
        assert_eq!(b.up(), 1);
        assert_eq!(b.asked().len(), 2);
        assert!(b.at.embedded.ids().contains("z"), "shows as starting");
        // a second start asked meanwhile is the same start
        let admin = b.admin();
        let again = tokio::spawn(async move { admin.start_link("z", "t").await });
        b.gate.go.add_permits(5);
        again.await.unwrap().unwrap();
        b.until("both up", |b| b.up() == 2).await;
        assert_eq!(b.asked().len(), 2);
        let gate = b.gate.clone();
        b.at.stop().await;
        assert_eq!(gate.up.load(SeqCst), 0);
        b.session.close().await.unwrap();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_link_stopped_while_it_starts_does_not_run() {
        let b = attached("slow-stop", vec![def("z", "slow", 1)]).await;
        // who asked for the stop gives up waiting: the link stops all the same
        let admin = b.admin();
        let asked = tokio::spawn(async move { admin.stop_link("z", "t").await });
        b.until("the stop is asked", |b| {
            b.at.embedded.state().unwanted.contains("z")
        })
        .await;
        asked.abort();
        b.gate.go.add_permits(1);
        b.until("nothing starts", |b| b.at.embedded.ids().is_empty())
            .await;
        assert_eq!(b.up(), 0);
        b.at.stop().await;
        b.session.close().await.unwrap();
    }

    fn install(
        admin: &Admin,
    ) -> impl std::future::Future<Output = wyrm_link_sdk::Result<Option<Value>>> + '_ {
        admin.install_by_driver(
            "far".into(),
            "device".into(),
            Some(Mode::External),
            BTreeMap::new(),
            false,
            "t",
        )
    }

    /// Two installs of one id at the same time: one is `busy`, and the token of the other is
    /// the one that its file and the registry have. A later one leaves the link's files.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn one_install_of_an_id_at_a_time() {
        let b = attached("install-twice", Vec::new()).await;
        let admin = b.admin();
        let mut first = std::pin::pin!(install(&admin));
        let waits =
            std::future::poll_fn(|cx| std::task::Poll::Ready(first.as_mut().poll(cx).is_pending()));
        assert!(waits.await, "the first install is under way");
        assert_eq!(install(&admin).await.unwrap_err().status, Status::Busy);
        // an Authorize of the same id, too
        assert_eq!(
            b.ctl.new_link("far").err().map(|e| e.status),
            Some(Status::Busy)
        );
        let Some(Value::Map(reply)) = first.await.unwrap() else {
            panic!("no reply")
        };
        let dir = b.ctl.link_dir("far").unwrap();
        let token = std::fs::read_to_string(dir.join("token")).unwrap();
        assert_eq!(reply["token"], Value::Str(token.clone()));
        let hash = b.ctl.registry().links["far"].token_hash.clone();
        assert!(secret::verify_token(token.as_bytes(), &hash));

        // it exists: refused, and nothing of it moves
        std::fs::create_dir_all(dir.join("data")).unwrap();
        std::fs::write(dir.join("data/kept"), b"x").unwrap();
        let e = install(&admin).await.unwrap_err();
        assert!(e.message.contains("exists"), "{}", e.message);
        let e = b.ctl.clear_link_dir("far", "t").unwrap_err();
        assert!(e.message.contains("exists"), "{}", e.message);
        assert_eq!(std::fs::read(dir.join("data/kept")).unwrap(), b"x");
        assert_eq!(std::fs::read_to_string(dir.join("token")).unwrap(), token);
        assert!(b.ctl.new_link("far").is_ok(), "given back");
        b.at.stop().await;
        b.session.close().await.unwrap();
    }

    /// The time of an action ends while its link compiles, and the SDK drops the handler:
    /// the link the operator asked for still starts.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_start_goes_on_when_who_asked_gives_up() {
        let n = starts_at_a_time() + 1;
        let ids: Vec<String> = (0..n).map(|i| format!("l{i}")).collect();
        let defs = ids.iter().map(|id| def(id, "slow", 1)).collect();
        let b = attached("slow-given-up", defs).await;
        let queued = {
            let s = b.at.embedded.state();
            ids.into_iter().find(|i| s.queued.contains(i)).unwrap()
        };
        let (admin, id) = (b.admin(), queued.clone());
        let asked = tokio::spawn(async move { admin.start_link(&id, "t").await });
        b.until("the start is under way", |b| {
            b.at.embedded.state().starting.contains(&queued)
        })
        .await;
        asked.abort();
        assert!(asked.await.unwrap_err().is_cancelled());
        b.gate.go.add_permits(n);
        b.until("all are up", |b| b.up() == n).await;
        assert!(b.at.embedded.state().links.contains_key(&queued));
        b.at.stop().await;
        b.session.close().await.unwrap();
    }

    /// An edit stops its link and starts it with the new params. Who asked gives up while the
    /// stop waits for the start under way: the link runs with the new params all the same.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn an_edit_starts_its_link_again_when_who_asked_gives_up() {
        let b = attached("slow-edit", vec![def("z", "slow", 1)]).await;
        let new = def("z", "slow", 2);
        b.ctl
            .apply(Op::Update {
                id: new.id,
                mode: new.mode,
                params: new.params,
            })
            .unwrap();
        let admin = b.admin();
        let asked = tokio::spawn(async move { admin.restart_link("z", "t").await });
        b.until("the stop is asked", |b| {
            b.at.embedded.state().unwanted.contains("z")
        })
        .await;
        asked.abort();
        assert!(asked.await.unwrap_err().is_cancelled());
        b.gate.go.add_permits(2);
        b.until("it runs again", |b| {
            b.up() == 1 && b.at.embedded.state().links.contains_key("z")
        })
        .await;
        let two = Value::Map([("n".to_owned(), Value::UInt(2))].into());
        assert_eq!(b.asked().last(), Some(&two));
        b.at.stop().await;
        b.session.close().await.unwrap();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_queued_link_starts_as_the_registry_has_it_then() {
        // more links than start at a time: the last ones wait for their turn
        let n = starts_at_a_time() + 2;
        let ids: Vec<String> = (0..n).map(|i| format!("l{i}")).collect();
        let defs = ids.iter().map(|id| def(id, "slow", 1)).collect();
        let b = attached("slow-queue", defs).await;
        let queued: Vec<String> = {
            let s = b.at.embedded.state();
            ids.into_iter().filter(|i| s.queued.contains(i)).collect()
        };
        assert_eq!(queued.len(), 2);
        b.admin().stop_link(&queued[0], "t").await.unwrap();
        let new = def(&queued[1], "slow", 2);
        b.ctl
            .apply(Op::Update {
                id: new.id,
                mode: new.mode,
                params: new.params,
            })
            .unwrap();
        b.gate.go.add_permits(n);
        b.until("the rest is up", |b| b.up() == n - 1).await;
        let two = Value::Map([("n".to_owned(), Value::UInt(2))].into());
        assert_eq!(b.asked().len(), n - 1);
        assert_eq!(b.asked().last(), Some(&two));
        assert!(!b.at.embedded.ids().contains(&queued[0]));
        b.at.stop().await;
        b.session.close().await.unwrap();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_router_that_goes_waits_for_the_start_under_way() {
        let b = attached("slow-close", vec![def("z", "slow", 1)]).await;
        let (gate, session) = (b.gate.clone(), b.session.clone());
        let stop = tokio::spawn(b.at.stop());
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(!stop.is_finished());
        gate.go.add_permits(1);
        stop.await.unwrap();
        assert_eq!(gate.up.load(SeqCst), 0);
        assert_eq!(gate.asked.lock().unwrap().len(), 1);
        session.close().await.unwrap();
    }

    /// The two forms of `snmp` are installed, and the link `z` on `driver` still starts.
    async fn two_forms(
        name: &str,
        driver: &str,
        net: &str,
    ) -> (Bench, mpsc::UnboundedReceiver<RebuildAsk>) {
        // the process of a driver of the framework has no capabilities
        let forms = [("snmp", None), ("snmp-wasm", Some(77))];
        forms_installed(name, forms, driver, params(net)).await
    }

    /// The packages of one link, its process and its component, each with `call_ms` of its
    /// capabilities, when its manifest has any. The link `z` on `driver` still starts.
    async fn forms_installed(
        name: &str,
        [process, component]: [(&str, Option<u32>); 2],
        driver: &str,
        params: Vec<u8>,
    ) -> (Bench, mpsc::UnboundedReceiver<RebuildAsk>) {
        let gate = gate();
        let (ctl, asks) = control_asking(name, Arc::new(Slow(gate.clone())));
        for ((name, call_ms), kind) in [
            (process, PackageKind::Process),
            (component, PackageKind::Wasm),
        ] {
            let p = PackageDef {
                name: name.into(),
                version: "1.0.0".into(),
                kind,
                entry: "run".into(),
                args: Vec::new(),
                sha256: String::new(),
                source: "zip".into(),
                description: String::new(),
                installed: 1,
                requester: Vec::new(),
                state: 1,
                previous: None,
                last_update: None,
                host: Default::default(),
                official: false,
            };
            let dir = packages::dir(&ctl.packages_root(), &p);
            std::fs::create_dir_all(&dir).unwrap();
            let mut m = serde_json::json!({
                "name": name, "version": "1.0.0", "wyrm_link": wyrm_link_sdk::LINK_PROTOCOL,
                "kind": kind.name(), "entry": "run",
            });
            if let Some(ms) = call_ms {
                m["capabilities"] = serde_json::json!({ "call_ms": ms });
            }
            std::fs::write(dir.join(packages::MANIFEST), m.to_string()).unwrap();
            // of a world that marks no params
            let run = super::super::tests::driver_component("");
            std::fs::write(dir.join("run"), run).unwrap();
            ctl.apply(Op::PutPackage(p)).unwrap();
        }
        let mut z = def("z", driver, 1);
        z.params = params;
        (attached_to(ctl, gate, vec![z]).await, asks)
    }

    fn params(net: &str) -> Vec<u8> {
        encode_params(&Value::Map([("net".to_owned(), net.into())].into())).unwrap()
    }

    /// `use_package` for the link `z`, which runs until its link has stopped.
    async fn moves(b: &Bench, package: &str) -> JoinHandle<wyrm_link_sdk::Result<Option<Value>>> {
        for _ in 0..500 {
            let (admin, package) = (b.admin(), package.to_owned());
            let accept = true;
            let asked = tokio::spawn(async move {
                admin
                    .use_package("z", UsePackage { package, accept }, "t")
                    .await
            });
            let stops = |b: &Bench| b.at.embedded.state().unwanted.contains("z");
            b.until("the stop is asked", |b| stops(b) || asked.is_finished())
                .await;
            if stops(b) {
                return asked;
            }
            // the new router looks at the stored link
            assert_eq!(asked.await.unwrap().unwrap_err().status, Status::Busy);
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("always busy");
    }

    /// The steps that give a right to a link give only what the answer was for: the asks of that
    /// link, not those of another one.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_step_gives_only_what_was_answered() {
        let (b, _asks) = two_forms("gives-answered", "pkg:snmp-wasm", "").await;
        b.gate.go.add_permits(5);
        let admin = b.admin();
        let z = b.ctl.registry().links["z"].clone();
        let mut to = b.ctl.registry().packages["snmp"].clone();
        let plc = crate::registry::LinkGrant::new("wy/{site}/downstream/plc", Perm::Read);
        to.requester = vec![plc.clone()];
        let [this, other] = ["z", "y"].map(|id| Owner::Link(id.into()));
        let answered = |of: &Owner, row: &Owner, ask: Ask| {
            let mut asks = Asks::default();
            asks.each(row, [ask]);
            asks.answer(of.clone(), true).unwrap()
        };
        let (shown, another) = (Ask::Grant(plc), Ask::network("one:1"));
        let of = Owner::Package("snmp".into());
        let links = std::slice::from_ref(&z);
        let has = || b.ctl.registry().links["z"].grants.len();
        for (row, ask) in [(&other, &shown), (&this, &another)] {
            let accepted = answered(&of, row, ask.clone());
            let e = admin.apply_rights(links, &to, None, &accepted, "t");
            assert!(e.unwrap_err().to_string().contains("nothing is given"));
            let accepted = answered(&this, row, ask.clone());
            let more = admin.more_with(&z, &to, None).unwrap();
            let e = admin.put_on(&z, &to, more, &accepted, "t").unwrap_err();
            assert!(e.message.contains("nothing is given"), "{e}");
            assert_eq!(b.ctl.registry().links["z"], z);
        }
        let accepted = answered(&of, &this, shown.clone());
        admin
            .apply_rights(links, &to, None, &accepted, "t")
            .unwrap();
        assert_eq!(has(), 1);
        b.at.stop().await;
        b.session.close().await.unwrap();
    }

    /// An update whose answer is not for all that its links get changes nothing. One that does not
    /// give them all of it, although it was accepted, ends as one that failed, also when no link
    /// is missed: back on the old version, or on the new one with the reason in the report.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn an_update_that_does_not_give_the_accepted_rights_fails() {
        let gate = gate();
        let (ctl, _asks) = control_asking("update-rights", Arc::new(Slow(gate.clone())));
        let b = attached_to(ctl, gate, Vec::new()).await;
        let admin = b.admin();
        let zip = |version: &str| {
            let none = serde_json::json!({ "host": {} });
            super::super::asks::zip("acme", version, PackageKind::Process, none, "")
        };
        let opts = || UpdateOpts::default();
        let source = PackageSource::person("zip");
        admin
            .install_package("a", zip("1.0.0"), source, "t", opts())
            .await
            .unwrap();
        // the check expects no answer of it
        let (id, stopped) = ("a".to_owned(), true);
        b.ctl.apply(Op::SetLinkStopped { id, stopped }).unwrap();
        let unpacked = |version: &str, path: &str| {
            let mut u = packages::unpack(&zip(version), &b.ctl.packages_root(), "zip", 1).unwrap();
            u.def.requester = vec![crate::registry::LinkGrant::new(path, Perm::Read)];
            u
        };
        let package = || b.ctl.registry().packages["acme"].clone();

        let new = unpacked("2.0.0", "wy/{site}/downstream/plc");
        let change = updates::Change {
            links: updates::links_of(&b.ctl, "acme"),
            asks: Asks::default(),
        };
        let claim = b.ctl.claim_package("acme").unwrap();
        let old = package();
        let e = admin.update_package(&old, new, change, opts(), "t", claim);
        let e = e.await.unwrap_err().to_string();
        assert!(e.contains("nothing is given"), "{e}");
        assert_eq!(package(), old);

        for (version, back_s) in [("2.0.0", 0), ("3.0.0", 1)] {
            let old = package();
            // the registry takes no grant like this
            let new = unpacked(version, "sys/x");
            let marks = super::super::params_reach::Marks::default();
            let change = admin
                .change_to(Some(&old), &new, marks, None)
                .await
                .unwrap();
            let opts = UpdateOpts {
                accept: true,
                auto_rollback_s: back_s,
                ..opts()
            };
            let claim = b.ctl.claim_package("acme").unwrap();
            let said = admin.update_package(&old, new, change, opts, "t", claim);
            let said = said.await.unwrap();
            let why = "the accepted rights were not all applied";
            assert!(said.contains(why), "{said}");
            b.until("the check has ended", |b| !b.ctl.package_updating("acme"))
                .await;
            let now = package();
            let report = now.last_update.unwrap();
            assert!(report.reason.starts_with(why), "{}", report.reason);
            let (end, on) = match back_s {
                0 => (crate::registry::UpdateResult::Failed, version),
                _ => (crate::registry::UpdateResult::RolledBack, "2.0.0"),
            };
            assert_eq!((report.result, now.version.as_str()), (end, on));
        }
        b.at.stop().await;
        b.session.close().await.unwrap();
    }

    /// Who made the image answered for what its package reaches on the host: the link has it, and
    /// nobody is asked. A person is.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn who_made_the_image_answers_for_the_host() {
        let gate = gate();
        let (ctl, _asks) = control_asking("image-host", Arc::new(Slow(gate.clone())));
        let b = attached_to(ctl, gate, Vec::new()).await;
        let admin = b.admin();
        let host = serde_json::json!({ "host": { "listen": true } });
        let zip = super::super::asks::zip("acme", "1.0.0", PackageKind::Process, host, "");
        let install = |trust| {
            let source = PackageSource {
                text: "zip".into(),
                trust,
            };
            admin.install_package("a", zip.clone(), source, "t", UpdateOpts::default())
        };
        let e = install(Trust::Person).await.unwrap_err().to_string();
        assert!(e.contains("binding a TCP port"), "{e}");
        install(Trust::Image).await.unwrap();
        let a = b.ctl.registry().links["a"].clone();
        assert!(a.host.unwrap().listen);
        // the same for the params of a component that hold an address or a serial port
        let read = Reach {
            net: vec!["host".to_owned()],
            serial: vec!["port".to_owned()],
        };
        let marks = super::super::params_reach::Marks::of(Ok(read), true);
        let def = &b.ctl.registry().packages["acme"];
        let asks = |trust| super::super::install::asks_of_new_link(def, None, &marks, trust);
        assert_eq!(asks(Trust::Person).rows().len(), 3);
        assert!(asks(Trust::Image).is_empty());
        b.at.stop().await;
        b.session.close().await.unwrap();
    }

    /// Link `id` on the driver `wasm`, whose one connection names the component `acme`.
    fn names_acme(id: &str) -> LinkDef {
        let map = |k: &str, v: Value| Value::Map([(k.to_owned(), v)].into());
        let params = map("connections", map("a", map("component", "acme".into())));
        LinkDef {
            params: encode_params(&params).unwrap(),
            ..def(id, "wasm", 1)
        }
    }

    /// The seed of an image installs a package that a link names already: its maker answered for a
    /// link of `wyrmd.json5`. A stored link is somebody else's.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn who_made_the_image_answers_for_the_links_of_its_file() {
        let none = serde_json::json!({});
        let zip = super::super::asks::zip("acme", "1.0.0", PackageKind::Wasm, none, "");
        let seed = r#"{"format": "wyrm-seed/1", "links": [{"link": "n", "file": "acme.zip"}]}"#;
        for origin in [Origin::Config, Origin::Runtime] {
            let gate = gate();
            gate.go.add_permits(20);
            let name = format!("image-links-{origin:?}");
            let (ctl, _asks) = control_asking(&name, Arc::new(Slow(gate.clone())));
            let named = LinkDef {
                origin,
                ..names_acme("s")
            };
            let b = attached_to(ctl, gate, vec![named]).await;
            let dir = b.ctl.cfg.data_dir.join("seed");
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("acme.zip"), &zip).unwrap();
            std::fs::write(dir.join(seed::SEED_FILE), seed).unwrap();
            b.admin().apply_seed(&dir).await;
            let done = std::fs::read(b.ctl.cfg.data_dir.join(seed::SEED_DONE)).unwrap();
            let done: serde_json::Value = serde_json::from_slice(&done).unwrap();
            let said = done["links"]["n"].as_str().unwrap();
            let is_here = b.ctl.registry().packages.contains_key("acme");
            if origin == Origin::Config {
                assert_eq!((said, is_here), ("ok", true));
            } else {
                let code = "link s: runs other code: package acme 1.0.0";
                assert!(said.contains(code), "{said}");
                assert!(!is_here);
            }
            b.at.stop().await;
            b.session.close().await.unwrap();
        }
    }

    /// The package in the backup of a link is the one that the link runs on. Another one is refused
    /// before anything is asked, also under the name of a component that is installed here.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_package_in_a_backup_that_its_link_does_not_run_on() {
        let gate = gate();
        gate.go.add_permits(20);
        let (ctl, _asks) = control_asking("backup-other-package", Arc::new(Slow(gate.clone())));
        let b = attached_to(ctl, gate, Vec::new()).await;
        let admin = b.admin();
        let zip = |kind| {
            let more = match kind {
                PackageKind::Process => serde_json::json!({ "host": {} }),
                PackageKind::Wasm => serde_json::json!({}),
            };
            super::super::asks::zip("acme", "1.0.0", kind, more, "")
        };
        let install = |id, kind| {
            let source = PackageSource::person("zip");
            admin.install_package(id, zip(kind), source, "t", UpdateOpts::default())
        };
        install("e", PackageKind::Process).await.unwrap();
        let file = b.ctl.cfg.data_dir.join("e.wyrm-link");
        b.ctl.link_backup_to("e", &file).unwrap();
        b.ctl.apply(Op::Remove("e".into())).unwrap();
        b.ctl.apply(Op::RemovePackage("acme".into())).unwrap();
        let names = names_acme("x");
        for here in [false, true] {
            if here {
                install("c", PackageKind::Wasm).await.unwrap();
            }
            for (driver, runs) in [("wasm", "wasm"), ("pkg:other", "other")] {
                let before = b.ctl.registry();
                for accept in [false, true] {
                    let mut r = b.ctl.read_link_backup(&file, None).unwrap();
                    assert!(r.package.is_some());
                    (r.def.driver, r.def.mode) = (driver.into(), Mode::Embedded);
                    r.def.params = names.params.clone();
                    let e = admin.install_restored(r, "x".into(), accept, "t").await;
                    assert_eq!(
                        e.unwrap_err().to_string(),
                        format!("the backup holds package acme, the link runs {runs}")
                    );
                }
                assert!(b.ctl.registry() == before);
            }
        }
        b.at.stop().await;
        b.session.close().await.unwrap();
    }

    /// The time of the action ends while the link still stops: it goes onto the other form, comes
    /// up there, and the router is rebuilt for it.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_link_changes_its_form_when_who_asked_gives_up() {
        let (b, mut asks) = two_forms("form-given-up", "snmp", "").await;
        let asked = moves(&b, "snmp-wasm").await;
        asked.abort();
        assert!(asked.await.unwrap_err().is_cancelled());
        b.gate.go.add_permits(2);
        b.until("it runs as the component", |b| {
            b.up() == 1 && b.at.embedded.state().links.contains_key("z")
        })
        .await;
        assert_eq!(b.ctl.registry().links["z"].driver, "pkg:snmp-wasm");
        let Some(Value::Map(on)) = b.asked().pop() else {
            panic!("no params")
        };
        assert_eq!(on["call_ms"], Value::UInt(77));
        let ask = tokio::time::timeout(Duration::from_secs(5), asks.recv()).await;
        assert!(matches!(ask.unwrap().unwrap().why, Rebuild::Links));
        b.until("the link is given back", |b| b.ctl.link_busy("z").is_none())
            .await;
        b.at.stop().await;
        b.session.close().await.unwrap();
    }

    /// While the link stops nothing edits it and nothing updates the package it leaves. An edit
    /// that was under way before is kept, and the link stays on what it is on.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn an_edit_is_not_lost_when_a_link_changes_its_form() {
        let (b, _asks) = two_forms("form-edit", "pkg:snmp-wasm", "udp:10.0.0.0/8:161").await;
        let asked = moves(&b, "snmp").await;
        let narrow = || Value::Map([("net".to_owned(), "udp:10.0.0.1:161".into())].into());
        let edit = b.admin();
        // one that is let through waits for the link to stop
        let edit = edit.update_params("z", narrow(), false, "t", AuditOp::Update);
        let e = tokio::time::timeout(Duration::from_secs(5), edit).await;
        assert_eq!(e.expect("refused").unwrap_err().status, Status::Busy);
        for package in ["snmp", "snmp-wasm"] {
            assert!(b.ctl.claim_package(package).is_err(), "{package}");
        }
        // the edit that had passed its checks when the link was taken
        let (id, mode) = ("z".to_owned(), Mode::Embedded);
        let params = params("udp:10.0.0.1:161");
        let op = Op::Update { id, mode, params };
        b.ctl.apply(op).unwrap();
        b.gate.go.add_permits(2);
        assert_eq!(asked.await.unwrap().unwrap_err().status, Status::Busy);
        let z = b.ctl.registry().links["z"].clone();
        assert_eq!(
            (z.driver.as_str(), decode_params(&z.params)),
            ("pkg:snmp-wasm", narrow())
        );
        b.until("it runs with the edit", |b| b.up() == 1).await;
        assert_eq!(b.asked().pop(), Some(narrow()));
        b.at.stop().await;
        b.session.close().await.unwrap();
    }

    /// `test` on a runtime with one blocking thread, so that [`waits`] can hold it.
    fn on_one_blocking_thread(test: impl std::future::Future<Output = ()>) {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .max_blocking_threads(1)
            .enable_all()
            .build()
            .unwrap()
            .block_on(test);
    }

    /// `action` goes on until it waits for its look on a blocking thread ([`Control::looks`]).
    /// The look does not begin before the result is dropped: a look that is over when it is
    /// first waited for lets the same poll go on to the write.
    #[must_use]
    async fn waits<T>(
        action: &mut std::pin::Pin<Box<impl std::future::Future<Output = T>>>,
    ) -> std::sync::mpsc::Sender<()> {
        let (go, held) = std::sync::mpsc::channel();
        drop(tokio::task::spawn_blocking(move || held.recv()));
        let first = std::future::poll_fn(|cx| {
            std::task::Poll::Ready(action.as_mut().poll(cx).is_pending())
        });
        assert!(first.await, "it is under way");
        go
    }

    /// An edit writes over the params that it read, with nothing of others in between.
    #[test]
    fn an_edit_is_of_what_it_read() {
        on_one_blocking_thread(edit_of_what_it_read());
    }

    async fn edit_of_what_it_read() {
        let b = attached("edit-of", vec![def("z", "slow", 1)]).await;
        b.gate.go.add_permits(5);
        b.until("it runs", |b| b.up() == 1).await;
        let admin = b.admin();
        let to = |net: &str| Value::Map([("net".to_owned(), net.into())].into());
        let edit = || Box::pin(admin.update_params("z", to("mine"), false, "t", AuditOp::Update));
        let has = || decode_params(&b.ctl.registry().links["z"].params);

        let mut meanwhile = edit();
        let look = waits(&mut meanwhile).await;
        let (id, mode) = ("z".to_owned(), Mode::Embedded);
        let params = params("theirs");
        b.ctl.apply(Op::Update { id, mode, params }).unwrap();
        drop(look);
        assert_eq!(meanwhile.await.unwrap_err().status, Status::Busy);
        assert_eq!(has(), to("theirs"));

        let mut meanwhile = edit();
        let look = waits(&mut meanwhile).await;
        let held = b.ctl.claim_link("z").unwrap();
        drop(look);
        assert_eq!(meanwhile.await.unwrap_err().status, Status::Busy);
        assert_eq!(has(), to("theirs"));
        drop(held);

        edit().await.unwrap();
        assert_eq!(has(), to("mine"));
        drop(b.ctl.claim_link("z").unwrap());
        b.at.stop().await;
        b.session.close().await.unwrap();
    }

    /// Whatever a person changes in the definition of a link is written under `Edit`, and the move
    /// of a stored link onto the package of its driver too.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_link_is_written_under_its_edit() {
        let mut far = def("far", "device", 1);
        far.mode = Mode::External;
        far.token_hash = "h".into();
        let (b, _asks) = two_forms("written-under", "pkg:snmp-wasm", "").await;
        b.gate.go.add_permits(5);
        b.until("it runs", |b| b.up() == 1).await;
        b.ctl.apply(Op::Install(far)).unwrap();
        let written = || std::mem::take(&mut *b.ctl.edited.lock().unwrap());
        let under = |id: &str| vec![(id.to_owned(), true)];
        written();
        let admin = b.admin();
        let to = Value::Map([("n".to_owned(), Value::UInt(2))].into());
        admin
            .update_params("far", to, false, "t", AuditOp::Update)
            .await
            .unwrap();
        assert_eq!(written(), under("far"));
        let path = "wy/{site}/downstream/x";
        admin.grant("far", path, Perm::Read, "t").await.unwrap();
        assert_eq!(written(), under("far"));
        // the node of the value is not declared here: the level is stored before
        let level = Some(LogLevel::Debug);
        if let Err(e) = admin.set_link_log_level("far", level, "t").await {
            assert_eq!(e.status, Status::NotFound, "{e}");
        }
        assert_eq!(written(), under("far"));

        // a link on a driver that this build does not have, onto the package of it
        b.ctl.apply(Op::Install(def("s", "slow", 1))).unwrap();
        written();
        let s = b.ctl.registry().links["s"].clone();
        for held in ["the package", "the link"] {
            let (package, link) = match held {
                "the package" => (Some(b.ctl.claim_package("snmp-wasm").unwrap()), None),
                _ => (None, Some(b.ctl.claim_link("s").unwrap())),
            };
            let e = b.ctl.move_link(&s, "snmp-wasm").unwrap_err();
            assert_eq!(e.status, Status::Busy, "{held}");
            assert!(written().is_empty(), "{held}");
            drop((package, link));
        }
        assert!(b.ctl.move_link(&s, "snmp-wasm").unwrap());
        assert_eq!(written(), under("s"));
        b.at.stop().await;
        b.session.close().await.unwrap();
    }

    /// The log level of a link that runs in the broker changes also while the update of its package
    /// is checked; that of a process, which starts again for it, does not.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_log_level_during_the_check_of_an_update() {
        let (b, _asks) = two_forms("level-checked", "pkg:snmp-wasm", "").await;
        b.gate.go.add_permits(5);
        b.until("it runs", |b| b.up() == 1).await;
        let mut far = def("far", "pkg:snmp", 1);
        far.mode = Mode::Process;
        far.token_hash = "h".into();
        b.ctl.apply(Op::Install(far)).unwrap();
        let admin = b.admin();
        let level = |id: &'static str| admin.set_link_log_level(id, Some(LogLevel::Debug), "t");
        let has = |id: &str| b.ctl.registry().links[id].log_level;
        let package = b.ctl.claim_package("snmp-wasm").unwrap();
        assert_eq!(level("z").await.unwrap_err().status, Status::Busy);
        assert_eq!(has("z"), None);
        package.checking();
        level("z").await.unwrap();
        assert_eq!(has("z"), Some(LogLevel::Debug));
        // a right waits for the end of the check
        let path = "wy/{site}/downstream/x";
        let e = admin.grant("z", path, Perm::Read, "t").await.unwrap_err();
        assert_eq!(e.status, Status::Busy);
        let process = b.ctl.claim_package("snmp").unwrap();
        process.checking();
        assert_eq!(level("far").await.unwrap_err().status, Status::Busy);
        assert_eq!(has("far"), None);
        drop((package, process));
        b.at.stop().await;
        b.session.close().await.unwrap();
    }

    /// A link's grants are those of the operation that holds the link or its package.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_grant_during_an_operation_is_busy() {
        let (b, _asks) = two_forms("grant-held", "pkg:snmp-wasm", "").await;
        b.gate.go.add_permits(5);
        b.until("it runs", |b| b.up() == 1).await;
        let admin = b.admin();
        let grant = || admin.grant("z", "wy/{site}/downstream/x", Perm::Read, "t");
        let has = || b.ctl.registry().links["z"].grants.len();
        let package = b.ctl.claim_package("snmp-wasm").unwrap();
        assert_eq!(grant().await.unwrap_err().status, Status::Busy);
        drop(package);
        let link = b.ctl.claim_link("z").unwrap();
        assert_eq!(grant().await.unwrap_err().status, Status::Busy);
        drop(link);
        assert_eq!(has(), 0);
        // an operation on the other form is not on this link
        let _other = b.ctl.claim_package("snmp").unwrap();
        grant().await.unwrap();
        assert_eq!(has(), 1);
        drop(b.ctl.claim_link("z").unwrap());
        b.at.stop().await;
        b.session.close().await.unwrap();
    }

    /// What a link gets is what it waited for when it was asked for, on the link as it is.
    #[test]
    fn the_grants_that_a_link_waits_for_are_of_the_link_as_it_is() {
        on_one_blocking_thread(grants_of_the_link_as_it_is());
    }

    async fn grants_of_the_link_as_it_is() {
        let gate = gate();
        let (ctl, _asks) = control_asking("accept-of", Arc::new(Slow(gate.clone())));
        let b = attached_to(ctl, gate, Vec::new()).await;
        let admin = b.admin();
        let host = serde_json::json!({ "host": { "listen": true } });
        let zip = super::super::asks::zip("acme", "1.0.0", PackageKind::Process, host, "");
        let source = PackageSource {
            text: "zip".into(),
            trust: Trust::Image,
        };
        admin
            .install_package("a", zip, source, "t", UpdateOpts::default())
            .await
            .unwrap();
        let none = HostGrants::default();
        let id = "a".to_owned();
        b.ctl.apply(Op::SetHostGrants { id, host: none }).unwrap();
        let accept = || Box::pin(admin.accept_grants("a", "t"));
        let has = || b.ctl.registry().links["a"].host.clone().unwrap();

        // the link is another one
        let mut meanwhile = accept();
        let look = waits(&mut meanwhile).await;
        let path = "wy/{site}/downstream/x";
        admin.set_grant("a", path, Perm::Read, "t").unwrap();
        drop(look);
        assert_eq!(meanwhile.await.unwrap_err().status, Status::Busy);
        // its package asks for something else
        let mut meanwhile = accept();
        let look = waits(&mut meanwhile).await;
        let asked = b.ctl.registry().packages["acme"].clone();
        let mut more = asked.clone();
        more.host = Some(HostGrants {
            serial_ports: true,
            ..more.host.unwrap()
        });
        b.ctl.apply(Op::PutPackage(more)).unwrap();
        drop(look);
        assert_eq!(meanwhile.await.unwrap_err().status, Status::Busy);
        b.ctl.apply(Op::PutPackage(asked)).unwrap();
        // an operation has it
        let mut meanwhile = accept();
        let look = waits(&mut meanwhile).await;
        let held = b.ctl.claim_package("acme").unwrap();
        drop(look);
        assert_eq!(meanwhile.await.unwrap_err().status, Status::Busy);
        drop(held);
        assert!(has().is_empty());

        b.ctl.edited.lock().unwrap().clear();
        accept().await.unwrap();
        assert_eq!(*b.ctl.edited.lock().unwrap(), [("a".to_owned(), true)]);
        assert!(has().listen && !has().serial_ports);
        drop(b.ctl.claim_link("a").unwrap());
        b.at.stop().await;
        b.session.close().await.unwrap();
    }

    /// A person's install on a package has the package to its end, and no other operation has it.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn an_install_by_driver_has_the_package() {
        let (b, _asks) = two_forms("install-has", "pkg:snmp-wasm", "").await;
        b.gate.go.add_permits(5);
        b.until("it runs", |b| b.up() == 1).await;
        let mut p = b.ctl.registry().packages["snmp-wasm"].clone();
        p.requester = vec![crate::registry::LinkGrant {
            path: "wy/{site}/downstream/x".into(),
            perm: Perm::Read,
        }];
        b.ctl.apply(Op::PutPackage(p)).unwrap();
        let admin = b.admin();
        let install = |id: &str| {
            let (id, driver) = (id.to_owned(), "pkg:snmp-wasm".to_owned());
            Box::pin(admin.install_by_driver(id, driver, None, BTreeMap::new(), true, "t"))
        };

        let held = b.ctl.claim_package("snmp-wasm").unwrap();
        assert_eq!(install("y").await.unwrap_err().status, Status::Busy);
        assert!(!b.ctl.registry().links.contains_key("y"));
        drop(held);

        // whenever it waits, the package is its own
        let mut under_way = install("y");
        let mut times = 0;
        std::future::poll_fn(|cx| {
            let now = under_way.as_mut().poll(cx);
            if now.is_pending() {
                times += 1;
                assert!(b.ctl.package_updating("snmp-wasm"), "wait {times}");
            }
            now
        })
        .await
        .unwrap();
        assert!(times > 0, "it waits");
        assert_eq!(b.ctl.registry().links["y"].grants.len(), 1);
        drop(b.ctl.claim_package("snmp-wasm").unwrap());

        // an update starts the links that it asked for
        let up = b.up();
        let def = b.ctl.registry().packages["snmp-wasm"].clone();
        b.gate.go.add_permits(5);
        let none = admin.upgrade_links(&[], &def, false, "t").await;
        assert_eq!((none, b.up()), ((Vec::new(), false), up));
        assert_eq!(b.asked().len(), 2);
        let y = b.ctl.registry().links["y"].clone();
        admin.upgrade_links(&[y], &def, false, "t").await;
        b.until("it started again", |b| b.asked().len() == 3).await;
        b.at.stop().await;
        b.session.close().await.unwrap();
    }

    /// A rebuild of the router waits for a person's install on a package, and none begins
    /// meanwhile. The link has its grants from the first moment, also when it does not come up.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_rebuild_waits_for_an_install_by_driver() {
        let (b, _asks) = two_forms("install-rebuild", "pkg:snmp-wasm", "").await;
        b.gate.go.add_permits(1);
        b.until("it runs", |b| b.up() == 1).await;
        let mut p = b.ctl.registry().packages["snmp-wasm"].clone();
        let grant = crate::registry::LinkGrant::new("wy/{site}/downstream/x", Perm::Read);
        p.requester = vec![grant.clone()];
        b.ctl.apply(Op::PutPackage(p)).unwrap();
        let install = |id: &str| {
            let (admin, id) = (b.admin(), id.to_owned());
            tokio::spawn(async move {
                let (driver, none) = ("pkg:snmp-wasm".to_owned(), BTreeMap::new());
                admin
                    .install_by_driver(id, driver, None, none, true, "t")
                    .await
            })
        };
        let has = |id: &str| b.ctl.registry().links[id].grants.clone();

        let under_way = install("y");
        b.until("it starts", |b| b.asked().len() == 2).await;
        assert_eq!(has("y"), std::slice::from_ref(&grant));
        let keys = b.ctl.secrets.names("y");
        assert!(keys.iter().any(|k| k == wyrm_link_sdk::REQUESTER_KEY));
        let ctl = b.ctl.clone();
        let rebuild = tokio::spawn(async move { ctl.quiesce(Duration::from_secs(60)).await });
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert!(!rebuild.is_finished());
        assert_eq!(
            install("x").await.unwrap().unwrap_err().status,
            Status::Busy
        );
        assert!(!b.ctl.registry().links.contains_key("x"));
        b.gate.go.add_permits(1);
        under_way.await.unwrap().unwrap();
        rebuild.await.unwrap();
        b.ctl.reopen();

        b.at.embedded.state().closed = true;
        assert!(install("x").await.unwrap().is_err());
        assert_eq!(has("x"), [grant]);
        b.at.stop().await;
        b.session.close().await.unwrap();
    }

    /// The process of a driver has no net list: who moves a component there is told.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_component_becomes_a_process_only_when_that_is_accepted() {
        let (b, _asks) = two_forms("form-ask", "pkg:snmp-wasm", "").await;
        b.gate.go.add_permits(2);
        b.until("it runs", |b| b.up() == 1).await;
        let to = |accept| UsePackage {
            package: "snmp".into(),
            accept,
        };
        let admin = b.admin();
        let e = admin.use_package("z", to(false), "t").await.unwrap_err();
        assert!(e.message.contains("no net list"), "{e}");
        assert_eq!(b.up(), 1);
        admin.use_package("z", to(true), "t").await.unwrap();
        let z = b.ctl.registry().links["z"].clone();
        assert_eq!(z.mode, Mode::Process);
        assert_eq!(decode_params(&z.params), Value::Map(BTreeMap::new()));
        b.at.stop().await;
        b.session.close().await.unwrap();
    }

    /// The process of a portable app reads the params that its component has, but for the name of
    /// the component: they stay as a person set them, both ways, and the ask says what holds the
    /// link to its net list.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn an_app_keeps_its_params_in_both_forms() {
        let own = BTreeMap::from([
            ("net".to_owned(), Value::from("api.telegram.org:443")),
            ("memory_mb".to_owned(), Value::UInt(32)),
            ("call_ms".to_owned(), Value::UInt(9000)),
            ("store_mb".to_owned(), Value::UInt(2)),
        ]);
        let mut on_component = own.clone();
        on_component.insert("component".to_owned(), "telegram".into());
        let (b, _asks) = forms_installed(
            "form-app",
            [("telegram-process", Some(77)), ("telegram", Some(77))],
            "pkg:telegram",
            encode_params(&Value::Map(on_component)).unwrap(),
        )
        .await;
        b.gate.go.add_permits(3);
        b.until("it runs", |b| b.up() == 1).await;
        let to = |package: &str, accept| UsePackage {
            package: package.into(),
            accept,
        };
        let admin = b.admin();
        let process = to("telegram-process", false);
        let e = admin.use_package("z", process, "t").await.unwrap_err();
        assert!(e.message.contains("the network of this host"), "{e}");
        assert!(e.message.contains("its own code keeps to its net"), "{e}");
        assert!(!e.message.contains("no net list"), "{e}");

        let process = to("telegram-process", true);
        admin.use_package("z", process, "t").await.unwrap();
        let z = b.ctl.registry().links["z"].clone();
        assert_eq!(z.mode, Mode::Process);
        assert_eq!(decode_params(&z.params), Value::Map(own.clone()));

        // nothing new is asked on the way back
        let component = to("telegram", false);
        admin.use_package("z", component, "t").await.unwrap();
        let z = b.ctl.registry().links["z"].clone();
        assert_eq!(z.mode, Mode::Embedded);
        assert_eq!(decode_params(&z.params), Value::Map(own));
        b.at.stop().await;
        b.session.close().await.unwrap();
    }
}
