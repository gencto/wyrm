//! End-to-end tests: standby.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::print_stdout,
    reason = "test code: a failed step fails the test"
)]

mod e2e_support;
use e2e_support::*;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::oneshot;
use wyrm_client::{SigningTokens, WyrmClient};
use wyrm_core::Value;
use wyrmd::Config;

/// A client on a broker's loopback `tcp/` port with the admin's tokens, or
/// `None` while that broker is not listening (down, or starting).
async fn client_on(port: u16) -> Option<WyrmClient> {
    let mut zc = zenoh::Config::default();
    zc.insert_json5("mode", r#""client""#).unwrap();
    zc.insert_json5("connect/endpoints", &format!(r#"["tcp/127.0.0.1:{port}"]"#))
        .unwrap();
    zc.insert_json5("connect/timeout_ms", "2000").unwrap();
    zc.insert_json5("scouting/multicast/enabled", "false")
        .unwrap();
    let session = zenoh::open(zc).await.ok()?;
    let key = ed25519_dalek::SigningKey::from_bytes(&SEED);
    Some(
        WyrmClient::new(session)
            .with_tokens(Arc::new(SigningTokens::new(key, SITE)))
            .with_timeout(Duration::from_secs(3)),
    )
}

/// Resident set size of a process in KiB (Linux), or `None`.
fn rss_kib(pid: u32) -> Option<u64> {
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    status
        .lines()
        .find_map(|l| l.strip_prefix("VmRSS:"))
        .and_then(|v| v.split_whitespace().next())
        .and_then(|n| n.parse().ok())
}

/// What `broker_restart_rto` shows when a wait fails: the links' states,
/// the liveliness tokens under `downstream`, the `wyrmd link` processes
/// with their parents and the last output of the process link `mockp`.
async fn rto_diagnose(c: &WyrmClient, port: u16, tls: u16) -> String {
    // What one session sees: the states and the tokens under `downstream`.
    async fn view(c: &WyrmClient) -> String {
        let mut out = String::new();
        for l in ["mock", "mockp"] {
            let s = last_val(c, &format!("wy/{SITE}/sys/links/{l}/state")).await;
            out += &format!("  state {l}: {s:?} (0 installed, 1 starting, 2 connected)\n");
        }
        let mut tokens = Vec::new();
        if let Ok(r) = c
            .session()
            .liveliness()
            .get(format!("wy/{SITE}/downstream/*"))
            .timeout(Duration::from_secs(2))
            .await
        {
            while let Ok(r) = r.recv_async().await {
                if let Ok(s) = r.result() {
                    tokens.push(s.key_expr().to_string());
                }
            }
        }
        out += &format!("  tokens: {tokens:?}\n");
        out
    }
    // The test's session, then a new one: when only the new one answers,
    // the old session lost the router; when neither does, the router is stuck.
    let mut out = format!("the test's session:\n{}", view(c).await);
    let fresh = tokio::time::timeout(Duration::from_secs(5), client_on(port))
        .await
        .ok()
        .flatten();
    match &fresh {
        Some(f) => out += &format!("a new session:\n{}", view(f).await),
        None => out += "a new session: none in 5 s\n",
    }
    for (name, p) in [("tcp", port), ("tls", tls)] {
        let open = std::net::TcpStream::connect(("127.0.0.1", p)).is_ok();
        out += &format!("{name} port {p} accepts: {open}\n");
    }
    if let Ok(ps) = std::process::Command::new("ps")
        .args(["-eo", "pid,ppid,args"])
        .output()
    {
        for l in String::from_utf8_lossy(&ps.stdout).lines() {
            if l.contains("wyrmd") {
                out += &format!("ps: {}\n", l.trim());
            }
        }
    }
    let mut args = BTreeMap::new();
    args.insert("lines".to_owned(), Value::UInt(60));
    // on the new session when there is one: the test's may be the stuck one
    match fresh
        .as_ref()
        .unwrap_or(c)
        .invoke_one(
            &format!("wy/{SITE}/sys/links/mockp"),
            "get_log",
            Value::Map(args),
        )
        .await
    {
        Ok(Some(Value::Array(rows))) => {
            for r in rows {
                if let Value::Map(m) = r {
                    if let Some(Value::Str(t)) = m.get("message") {
                        out += &format!("mockp: {t}\n");
                    }
                }
            }
        }
        other => out += &format!("mockp get_log: {other:?}\n"),
    }
    out
}

/// ADR 0036, option 1: a broker killed with SIGKILL and started again brings
/// every link back on its own (ADR 0003: links re-declare their subtree).
/// A real `wyrmd` process, an embedded mock link and a mock link process;
/// the state lock and the WAL survive a kill (a torn last record is
/// dropped). Prints the recovery time (RTO) from the start command to the
/// moment both links are connected and publishing again, and the resident
/// memory of a broker that runs no link, for `docs/operations.md`.
#[tokio::test(flavor = "multi_thread")]
async fn broker_restart_rto() {
    let _heavy = HEAVY.lock().await;
    use std::process::{Command, Stdio};
    use std::time::Instant;

    let root = temp_dir("rto");
    std::fs::create_dir_all(&root).unwrap();
    let key = ed25519_dalek::SigningKey::from_bytes(&SEED);
    let admin = hex::encode(key.verifying_key().to_bytes());
    let config = |name: &str, port: u16, tls: u16, links: &str| {
        let path = root.join(format!("{name}.json5"));
        std::fs::write(
            &path,
            format!(
                r#"{{
                    site: "{SITE}",
                    data_dir: "{}",
                    listen: ["tcp/127.0.0.1:{port}", "tls/127.0.0.1:{tls}"],
                    admin_keys: ["{admin}"],
                    metrics_interval_ms: 200,
                    // its package is a script (see `e2e_support`)
                    link_isolation: {{ mode: "off" }},
                    links: {{ {links} }},
                }}"#,
                root.join(name).display()
            ),
        )
        .unwrap();
        path
    };
    // A `wyrmd` that is killed (SIGKILL) when dropped, also when the test
    // panics: a failed run leaves no broker behind, and so (through
    // `WYRM_PARENT_PID`) no link process either.
    struct Wyrmd(std::process::Child);
    impl Wyrmd {
        fn kill(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    impl Drop for Wyrmd {
        fn drop(&mut self) {
            self.kill();
        }
    }
    // `info`: the link process's own `connected` / `link process up` lines
    // reach the test output (through the supervisor), with their times;
    // the broker's own lines go to its stdout, which is dropped. A filter
    // like `warn,<target>=info` is not enough: the first bare level caps
    // every target (`wyrm_admin::logs`).
    let spawn = |cfg: &std::path::Path| {
        Wyrmd(
            Command::new(env!("CARGO_BIN_EXE_wyrmd"))
                .arg("-c")
                .arg(cfg)
                .env("RUST_LOG", "info")
                .stdout(Stdio::null())
                .stderr(Stdio::inherit())
                .spawn()
                .expect("spawn wyrmd"),
        )
    };
    let up = |p: u16| std::net::TcpStream::connect(("127.0.0.1", p)).is_ok();

    // Base line: a broker without links, settled for two seconds.
    let (bp, bt) = (free_port(), free_port());
    let mut base = spawn(&config("base", bp, bt, ""));
    eventually("base broker listening", 30, || async {
        up(bp).then_some(())
    })
    .await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    let base_rss = rss_kib(base.0.id());
    base.kill();

    // The broker under test: one embedded and one process mock link.
    const LINKS: &str = r#"
        mock: { driver: "mock", params: { points: 8, rate_hz: 20, depth: 1, fanout: 2 } },
        mockp: { driver: "mock", mode: "process", params: { points: 8, rate_hz: 20, depth: 1, fanout: 2 } },
    "#;
    let (port, tls) = (free_port(), free_port());
    let cfg = config("site", port, tls, LINKS);
    let states = [
        format!("wy/{SITE}/sys/links/mock/state"),
        format!("wy/{SITE}/sys/links/mockp/state"),
    ];
    // Both links connected (state 2) and each publishing live samples on a
    // subscriber opened after the start: the links serve, not the storage.
    // A wait that fails says which phase it was in and what the broker saw.
    let ready = |port: u16, phase: &'static str| {
        let states = states.clone();
        async move {
            let c = eventually("broker listening", 30, || async { client_on(port).await }).await;
            // A ring, not Zenoh's default FIFO: nobody reads these while the
            // states are awaited, and a full FIFO (256 samples, under 2 s of
            // this mock) blocks the session's receive path, so the state
            // queries below would get no reply at all.
            let live = |link: &str| {
                let c = &c;
                let key = format!("wy/{SITE}/downstream/{link}/**/~val");
                async move {
                    c.session()
                        .declare_subscriber(key)
                        .with(zenoh::handlers::RingChannel::new(16))
                        .await
                        .unwrap()
                }
            };
            let subs = (live("mock").await, live("mockp").await);
            let t0 = tokio::time::Instant::now();
            for s in &states {
                let deadline = tokio::time::Instant::now() + Duration::from_secs(30);
                // every change of the value read, with the time since `t0`
                let mut seen: Vec<(u128, Option<Value>)> = Vec::new();
                loop {
                    let v = last_val(&c, s).await;
                    if seen.last().map(|l| &l.1) != Some(&v) {
                        seen.push((t0.elapsed().as_millis(), v.clone()));
                    }
                    if v == Some(Value::UInt(2)) {
                        break;
                    }
                    if tokio::time::Instant::now() >= deadline {
                        panic!(
                            "timeout: {s} ({phase}); read (ms, value): {seen:?}\n{}",
                            rto_diagnose(&c, port, tls).await
                        );
                    }
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            }
            for (name, s) in [("mock", &subs.0), ("mockp", &subs.1)] {
                if tokio::time::timeout(Duration::from_secs(10), s.recv_async())
                    .await
                    .is_err()
                {
                    panic!(
                        "no live sample from {name} in 10 s ({phase})\n{}",
                        rto_diagnose(&c, port, tls).await
                    );
                }
            }
        }
    };

    let mut broker = spawn(&cfg);
    ready(port, "first start").await;

    // SIGKILL: no shutdown, no flush; the process links see their parent go.
    let killed = Instant::now();
    broker.kill();
    let started = Instant::now();
    let mut broker = spawn(&cfg);
    ready(port, "start after SIGKILL").await;
    let rto_start = started.elapsed();
    let rto_kill = killed.elapsed();
    broker.kill();

    let base = base_rss
        .map(|k| format!("{:.1} MiB", k as f64 / 1024.0))
        .unwrap_or_else(|| "n/a".into());
    println!(
        "broker_restart_rto: start→ready {} ms, kill→ready {} ms (started again at once), \
         wyrmd without links: {base} RSS",
        rto_start.as_millis(),
        rto_kill.as_millis()
    );
    assert!(
        rto_start < Duration::from_secs(30),
        "recovery took {rto_start:?}"
    );
}

/// ADR 0036, option 2: a link process with several endpoints serves only a
/// router where its site's broker is. The list names a port nobody listens
/// on, a plain Zenoh router (reachable, no broker, so no liveliness token
/// `wy/<site>/sys/broker`) and the broker; the link walks past the first
/// two. When the broker stops and another broker of the site (the same
/// data_dir: the warm standby of option 3) comes up on the first port, the
/// link leaves the router whose token is gone and serves the new broker.
#[tokio::test(flavor = "multi_thread")]
async fn link_process_walks_its_endpoints() {
    let _heavy = HEAVY.lock().await;
    let dir = temp_dir("walk");
    const LINK: &str = r#"profile: "dev",
        links: { walk: { driver: "mock", mode: "external", params: { points: 4, rate_hz: 10, depth: 1, fanout: 2 } } },"#;
    let env = Env::start_in(&dir, LINK).await;
    let later = free_port(); // nobody listens yet; the second broker will
    let decoy_port = free_port();
    let mut zc = zenoh::Config::default();
    zc.insert_json5("mode", r#""router""#).unwrap();
    zc.insert_json5(
        "listen/endpoints",
        &format!(r#"["tcp/127.0.0.1:{decoy_port}"]"#),
    )
    .unwrap();
    zc.insert_json5("scouting/multicast/enabled", "false")
        .unwrap();
    let decoy = zenoh::open(zc).await.unwrap();
    let token = env.ctl.config().data_dir.join("links/walk/token");
    let mut link = std::process::Command::new(env!("CARGO_BIN_EXE_wyrmd"))
        .args(["link", "mock"])
        .env("WYRM_SITE", SITE)
        .env("WYRM_LINK_ID", "walk")
        .env(
            "WYRM_ENDPOINT",
            format!(
                "tcp/127.0.0.1:{later}, tcp/127.0.0.1:{decoy_port}, tcp/127.0.0.1:{}",
                env.port
            ),
        )
        .env("WYRM_BROKER_WAIT_S", "2")
        .env("WYRM_TOKEN_FILE", &token)
        .env("WYRM_PARENT_PID", std::process::id().to_string())
        .env("RUST_LOG", "warn")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::inherit())
        .spawn()
        .unwrap();

    let served_by = |port: u16| async move {
        let c = eventually("broker listening", 30, || async { client_on(port).await }).await;
        let state = format!("wy/{SITE}/sys/links/walk/state");
        eventually("walk connected", 30, || async {
            (last_val(&c, &state).await == Some(Value::UInt(2))).then_some(())
        })
        .await;
        let sub = c
            .session()
            .declare_subscriber(format!("wy/{SITE}/downstream/walk/**/~val"))
            .await
            .unwrap();
        tokio::time::timeout(Duration::from_secs(10), sub.recv_async())
            .await
            .expect("a live sample from the link")
            .unwrap();
    };
    // past the dead port and the decoy, on the broker
    served_by(env.port).await;
    assert!(link.try_wait().unwrap().is_none(), "the link runs");

    // the broker goes; its stand-in comes up on the first port of the list
    let tls = env.tls;
    env.stop().await;
    let env = Env::start_on(&dir, LINK, later, tls).await;
    served_by(later).await;
    assert!(link.try_wait().unwrap().is_none(), "the link runs");

    let _ = link.kill();
    let _ = link.wait();
    decoy.close().await.unwrap();
    env.stop().await;
}

/// Passphrase of the key bundle in the standby tests (ADR 0036).
const BUNDLE_PASS: &[u8] = b"standby bundle passphrase";

/// `wyrmd.json5` of a broker of a standby pair in `dir`: its own QUIC peer
/// listener on `own_quic`, following the other broker on `peer_quic`.
fn standby_config(dir: &std::path::Path, peer_quic: u16, own_quic: u16, primary: bool) -> Config {
    Config::from_json5(&standby_text(
        dir,
        free_port(),
        peer_quic,
        own_quic,
        primary,
        2,
        witness_port(),
    ))
    .unwrap()
}

/// The `wyrmd.json5` text of a standby pair member: `tcp` its loopback
/// listener, `witness` the one witness port.
fn standby_text(
    dir: &std::path::Path,
    tcp: u16,
    peer_quic: u16,
    own_quic: u16,
    primary: bool,
    takeover_s: u64,
    witness: u16,
) -> String {
    let key = ed25519_dalek::SigningKey::from_bytes(&SEED);
    format!(
        r#"{{
            site: "{SITE}",
            data_dir: "{}",
            listen: ["tcp/127.0.0.1:{tcp}"],
            admin_keys: ["{}"],
            peers: {{ listen: "quic/127.0.0.1:{own_quic}" }},
            standby: {{ peer: "quic/127.0.0.1:{peer_quic}", takeover_s: {takeover_s}, primary: {primary}, unsafe_without_arbiter: true, witness: ["127.0.0.1:{witness}"] }},
        }}"#,
        dir.display(),
        hex::encode(key.verifying_key().to_bytes())
    )
}

/// A witness that answers for the whole test process (ADR 0036).
fn witness_port() -> u16 {
    static W: std::sync::OnceLock<u16> = std::sync::OnceLock::new();
    *W.get_or_init(|| {
        let l = std::net::TcpListener::bind(("127.0.0.1", free_port())).unwrap();
        let port = l.local_addr().unwrap().port();
        // accept and drop, so probes never fill the backlog
        std::thread::spawn(move || {
            for c in l.incoming() {
                drop(c)
            }
        });
        port
    })
}

/// Last LSN of the registry WAL in `data_dir` (0 when empty).
fn registry_lsn(data_dir: &std::path::Path) -> u64 {
    wyrm_state::replicate::records_after(&data_dir.join("state"), 0, 1)
        .map(|p| p.last)
        .unwrap_or(0)
}

/// Install an external mock link `id` on the broker at `port`. The install
/// rebuilds the router (an ACL change), which closes every session: each
/// attempt uses a fresh client, and the link showing under `sys/links` is
/// the sign that it is done. An install whose answer is lost (its session
/// closed by the rebuild of an earlier install) may still have been
/// applied: the list is read before every attempt, so such an install is
/// not asked again and again (`link <id> exists`) until the deadline.
async fn install_external_mock(port: u16, id: &str) {
    let params = Value::Map(BTreeMap::from([
        ("points".to_owned(), Value::UInt(2)),
        ("rate_hz".to_owned(), Value::Float(5.0)),
        ("depth".to_owned(), Value::UInt(1)),
        ("fanout".to_owned(), Value::UInt(1)),
    ]));
    let args = Value::Map(BTreeMap::from([
        ("id".to_owned(), Value::from(id)),
        ("driver".to_owned(), Value::from("mock")),
        ("mode".to_owned(), Value::from("external")),
        ("params".to_owned(), params),
    ]));
    let links = format!("wy/{SITE}/sys/links");
    let deadline = tokio::time::Instant::now() + Duration::from_secs(40);
    loop {
        assert!(
            tokio::time::Instant::now() < deadline,
            "install {id}: timeout"
        );
        let Some(c) = client_on(port).await else {
            tokio::time::sleep(Duration::from_millis(200)).await;
            continue;
        };
        // the ids here are new: listed means installed, by any attempt
        if let Ok(ch) = c.children(&links).await {
            if ch.iter().any(|n| n.name == id) {
                return;
            }
        }
        let pause = match c.invoke_one(&links, "install", args.clone()).await {
            Ok(_) => 200,
            Err(_) => 300,
        };
        tokio::time::sleep(Duration::from_millis(pause)).await;
    }
}

/// ADR 0036, option 3, stage A: a standby follows the active's registry
/// WAL, `secrets.bin` and the link tokens over the peer link, from a
/// `data_dir` that holds only the key bundle; the copy is a `data_dir` a
/// broker starts from, and the copied token still opens `hello`.
#[tokio::test(flavor = "multi_thread")]
async fn standby_follows_the_wal() {
    let _heavy = HEAVY.lock().await;
    let (a_dir, s_dir) = (temp_dir("sb-active"), temp_dir("sb-standby"));
    let (a_quic, s_quic) = (free_port(), free_port());
    let env = Env::start_on(
        &a_dir,
        &format!(r#"peers: {{ listen: "quic/127.0.0.1:{a_quic}" }}, {MOCK}"#),
        free_port(),
        free_port(),
    )
    .await;
    // one change before the standby exists, one while it follows
    install_external_mock(env.port, "ext1").await;
    let bundle = wyrm_admin::keys::export(&a_dir, BUNDLE_PASS).unwrap();
    std::fs::create_dir_all(&s_dir).unwrap();
    wyrm_admin::keys::import(&s_dir, &bundle, BUNDLE_PASS).unwrap();
    let cfg = standby_config(&s_dir, a_quic, s_quic, false);
    let (stop, rx) = oneshot::channel::<()>();
    let follower = tokio::spawn(async move {
        wyrmd::standby::follow(&cfg, async {
            let _ = rx.await;
        })
        .await
    });
    install_external_mock(env.port, "ext2").await;
    let c = eventually("client after the rebuilds", 30, || async {
        client_on(env.port).await
    })
    .await;
    eventually("standby caught up", 30, || async {
        let (a, s) = (registry_lsn(&a_dir), registry_lsn(&s_dir));
        (a > 0 && a == s).then_some(())
    })
    .await;
    let connected = format!("wy/{SITE}/sys/standby_connected");
    eventually("sys/standby_connected", 15, || async {
        (last_val(&c, &connected).await == Some(Value::UInt(1))).then_some(())
    })
    .await;
    let lag = format!("wy/{SITE}/sys/standby_lag");
    eventually("sys/standby_lag 0", 15, || async {
        (last_val(&c, &lag).await == Some(Value::UInt(0))).then_some(())
    })
    .await;
    eventually("files replicated", 30, || async {
        let same = |name: &str| {
            std::fs::read(a_dir.join(name)).ok() == std::fs::read(s_dir.join(name)).ok()
        };
        (same("links/ext1/token") && same("links/ext2/token") && same("secrets.bin")).then_some(())
    })
    .await;
    assert!(std::fs::read(s_dir.join("links/ext1/token")).unwrap().len() > 32);
    let _ = stop.send(());
    assert_eq!(
        follower.await.unwrap().unwrap(),
        wyrmd::standby::Outcome::Stopped
    );
    drop(c);
    env.stop().await;

    // the copy is a working broker: the links, and a token that opens hello
    let env = Env::start_on(&s_dir, "", free_port(), free_port()).await;
    let c = env.client().await;
    let mut ids: Vec<String> = c
        .children(&format!("wy/{SITE}/sys/links"))
        .await
        .unwrap()
        .into_iter()
        .map(|n| n.name)
        .filter(|n| n.starts_with("ext"))
        .collect();
    ids.sort();
    assert_eq!(ids, ["ext1", "ext2"]);
    let token = std::fs::read_to_string(s_dir.join("links/ext2/token")).unwrap();
    let s = env.tls_session("ext2").await;
    assert_eq!(
        hello(&s, "ext2", &token).await,
        Some(wyrm_core::status::StatusCode::Known(wyrm_core::Status::Ok))
    );
    env.stop().await;
}

/// ADR 0036, option 3, stage A: the active goes, the standby takes over
/// after `takeover_s`, a link with both endpoints comes to the new active
/// and commands work there; then the old active comes back as the standby
/// of the new one, finds that its history forked (a record the standby
/// never got) and starts again from the leader's.
#[tokio::test(flavor = "multi_thread")]
async fn standby_takes_over_and_the_old_active_demotes() {
    let _heavy = HEAVY.lock().await;
    let (a_dir, s_dir) = (temp_dir("to-active"), temp_dir("to-standby"));
    let (a_quic, s_quic, a_tcp, s_tcp) = (free_port(), free_port(), free_port(), free_port());
    const LINK: &str = r#"profile: "dev",
        links: { walk: { driver: "mock", mode: "external", params: { points: 4, rate_hz: 10, depth: 1, fanout: 2 } } },"#;
    let extra = |quic: u16| format!(r#"peers: {{ listen: "quic/127.0.0.1:{quic}" }}, {LINK}"#);
    let env = Env::start_on(&a_dir, &extra(a_quic), a_tcp, free_port()).await;
    let bundle = wyrm_admin::keys::export(&a_dir, BUNDLE_PASS).unwrap();
    std::fs::create_dir_all(&s_dir).unwrap();
    wyrm_admin::keys::import(&s_dir, &bundle, BUNDLE_PASS).unwrap();
    let cfg = standby_config(&s_dir, a_quic, s_quic, true);
    let (stop, rx) = oneshot::channel::<()>();
    let follower = tokio::spawn(async move {
        wyrmd::standby::follow(&cfg, async {
            let _ = rx.await;
        })
        .await
    });
    // the link knows both brokers (option 2)
    let token = a_dir.join("links/walk/token");
    let mut link = std::process::Command::new(env!("CARGO_BIN_EXE_wyrmd"))
        .args(["link", "mock"])
        .env("WYRM_SITE", SITE)
        .env("WYRM_LINK_ID", "walk")
        .env(
            "WYRM_ENDPOINT",
            format!("tcp/127.0.0.1:{a_tcp},tcp/127.0.0.1:{s_tcp}"),
        )
        .env("WYRM_BROKER_WAIT_S", "2")
        .env("WYRM_TOKEN_FILE", &token)
        .env("WYRM_PARENT_PID", std::process::id().to_string())
        .env("RUST_LOG", "warn")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::inherit())
        .spawn()
        .unwrap();
    let served_by = |port: u16| async move {
        let c = eventually("broker listening", 30, || async { client_on(port).await }).await;
        let state = format!("wy/{SITE}/sys/links/walk/state");
        eventually("walk connected", 30, || async {
            (last_val(&c, &state).await == Some(Value::UInt(2))).then_some(())
        })
        .await;
        let sub = c
            .session()
            .declare_subscriber(format!("wy/{SITE}/downstream/walk/**/~val"))
            .await
            .unwrap();
        tokio::time::timeout(Duration::from_secs(10), sub.recv_async())
            .await
            .expect("a live sample from the link")
            .unwrap();
        c
    };
    let c = served_by(a_tcp).await;
    eventually("standby caught up", 30, || async {
        let (a, s) = (registry_lsn(&a_dir), registry_lsn(&s_dir));
        (a > 0
            && a == s
            && std::fs::read(a_dir.join("links/walk/token")).ok()
                == std::fs::read(s_dir.join("links/walk/token")).ok())
        .then_some(())
    })
    .await;
    drop(c);
    // the active goes; the standby (primary, takeover 2 s) takes over;
    // `stop` stays: dropping it would end the follower
    let _keep = stop;
    env.stop().await;
    let outcome = tokio::time::timeout(Duration::from_secs(20), follower)
        .await
        .expect("takeover in time")
        .unwrap()
        .unwrap();
    assert_eq!(outcome, wyrmd::standby::Outcome::Takeover);
    // a record the standby never got: the old active's history forks
    {
        let key = hex::decode(
            std::fs::read_to_string(a_dir.join("state.key"))
                .unwrap()
                .trim(),
        )
        .unwrap();
        let mut reg: wyrm_state::Store<wyrm_admin::registry::Registry> =
            wyrm_state::Store::open(a_dir.join("state"), &key).unwrap();
        reg.apply(wyrm_admin::registry::Op::SetOption {
            name: wyrm_admin::registry::OptionName::EnableQuarantine,
            on: false,
        })
        .unwrap();
    }
    // promoted: the followed data_dir, as a broker (what `wyrmd` does after Takeover)
    let env = Env::start_on(&s_dir, &extra(s_quic), s_tcp, free_port()).await;
    let c = served_by(s_tcp).await;
    assert!(link.try_wait().unwrap().is_none(), "the link runs");
    c.set(&format!("wy/{SITE}/downstream/walk/g0/p0"), 42.0)
        .await
        .expect("a set on the new active");
    drop(c);
    install_external_mock(s_tcp, "ext3").await;
    // it was active: what it wrote then and the new active does not hold
    // (a link's private file, a storage node) is moved aside, not lost
    std::fs::create_dir_all(a_dir.join("standby")).unwrap();
    std::fs::write(a_dir.join("standby/active"), b"").unwrap();
    std::fs::create_dir_all(a_dir.join("links/ghost/data")).unwrap();
    std::fs::write(a_dir.join("links/ghost/data/page"), b"written in the split").unwrap();
    {
        let st = wyrm_storage::Store::open(&a_dir.join("storage")).unwrap();
        st.apply(
            vec![("split".to_owned(), wyrm_storage::Rec::folder())],
            Vec::new(),
        )
        .unwrap();
    }
    // the old active follows the new one and drops its forked history
    let cfg = standby_config(&a_dir, s_quic, a_quic, false);
    let (stop, rx) = oneshot::channel::<()>();
    let follower = tokio::spawn(async move {
        wyrmd::standby::follow(&cfg, async {
            let _ = rx.await;
        })
        .await
    });
    eventually("old active resynced", 30, || async {
        let (a, s) = (registry_lsn(&a_dir), registry_lsn(&s_dir));
        (s > 0 && a == s && a_dir.join("state.stale.1").is_dir()).then_some(())
    })
    .await;
    // each set is reported once: an audit record and `sys/standby_forks` on the new active
    eventually("the sets reported to the new active", 20, || async {
        (env.ctl.standby_forks() == 3
            && !a_dir.join("standby/forks").exists()
            && !a_dir.join("standby/active").exists())
        .then_some(())
    })
    .await;
    let forked: std::collections::BTreeMap<String, String> = env
        .ctl
        .audit_tail(50)
        .into_iter()
        .filter(|r| r.op.name() == "standby_forked")
        .map(|r| (r.key, r.detail))
        .collect();
    assert_eq!(
        forked.keys().map(String::as_str).collect::<Vec<_>>(),
        ["files", "state", "storage"],
        "{forked:?}"
    );
    assert!(forked["state"].contains("state.stale.1"), "{forked:?}");
    let stale = std::fs::read_dir(a_dir.join("standby/stale"))
        .unwrap()
        .flatten()
        .next()
        .expect("a stale set")
        .path();
    assert_eq!(
        std::fs::read(stale.join("files/links/ghost/data/page")).unwrap(),
        b"written in the split"
    );
    assert!(!a_dir.join("links/ghost/data/page").exists());
    let tree = std::fs::read_to_string(stale.join("storage.json")).unwrap();
    assert!(tree.contains("split"), "{tree}");
    let _ = stop.send(());
    assert_eq!(
        follower.await.unwrap().unwrap(),
        wyrmd::standby::Outcome::Stopped
    );
    let _ = link.kill();
    let _ = link.wait();
    env.stop().await;
}

/// ADR 0036, option 3, stage B: the standby also follows the broker
/// storage (its change journal), the links' private data (a framework
/// tree edited at runtime, a portable store: an alarm class) and the
/// installed packages, and removes what the active no longer has. A broker
/// started on the copy has all of it, and the package's process link runs
/// there with its replicated token.
#[tokio::test(flavor = "multi_thread")]
async fn standby_follows_stores() {
    let _heavy = HEAVY.lock().await;
    let (a_dir, s_dir) = (temp_dir("st-active"), temp_dir("st-standby"));
    let (a_quic, s_quic) = (free_port(), free_port());
    const LINKS: &str = r#"links: { md: { driver: "mockdev", params: { connections: {} } } },"#;
    let extra = |quic: u16| format!(r#"peers: {{ listen: "quic/127.0.0.1:{quic}" }}, {LINKS}"#);
    let env = Env::start_on(&a_dir, &extra(a_quic), free_port(), free_port()).await;
    let c = slow_client(&env).await;
    // the broker storage
    let root = format!("wy/{SITE}/storage");
    c.invoke_one(&root, "add_node", args_map(&[("name", "plant".into())]))
        .await
        .unwrap();
    c.invoke_one(
        &format!("{root}/plant"),
        "add_value",
        args_map(&[("name", "temp".into()), ("type", Value::from("number"))]),
    )
    .await
    .unwrap();
    c.invoke_one(
        &format!("{root}/plant"),
        "add_value",
        args_map(&[("name", "gone".into()), ("type", Value::from("number"))]),
    )
    .await
    .unwrap();
    c.set(&format!("{root}/plant/temp"), 21.5).await.unwrap();
    // a framework edit: sealed in links/md/data/framework.tree
    let md = format!("wy/{SITE}/downstream/md");
    eventually("md up", 15, || async { c.meta(&md).await.ok() }).await;
    c.invoke_one(
        &md,
        "add_connection",
        args_map(&[
            ("name", "c2".into()),
            ("need_token", Value::Bool(true)),
            ("token", "pw-123456".into()),
        ]),
    )
    .await
    .unwrap();
    // a portable store: an alarm class
    let alarm = format!("wy/{SITE}/downstream/alarm");
    c.invoke_one(&alarm, "add_class", args_map(&[("id", Value::from("c"))]))
        .await
        .unwrap();
    // a package: files under packages/, and a process link (a rebuild)
    let zip = mock_package("1.0.0");
    let links = format!("wy/{SITE}/sys/links");
    let (ok, msg) = eventually("install_zip", 40, || {
        let zip = zip.clone();
        let links = links.clone();
        async move {
            let c = client_on(env.port).await?;
            let args = Value::Map(BTreeMap::from([
                ("name".to_owned(), Value::from("pk1")),
                ("zip".to_owned(), Value::Bytes(zip)),
                ("accept".to_owned(), Value::Bool(true)),
            ]));
            let Some(Value::Map(m)) = c.invoke_one(&links, "install_zip", args).await.ok()? else {
                return None;
            };
            let msg = match m.get("message") {
                Some(Value::Str(s)) => s.clone(),
                _ => String::new(),
            };
            Some((m.get("success") == Some(&Value::Bool(true)), msg))
        }
    })
    .await;
    assert!(ok, "{msg}");
    drop(c);

    let bundle = wyrm_admin::keys::export(&a_dir, BUNDLE_PASS).unwrap();
    std::fs::create_dir_all(&s_dir).unwrap();
    wyrm_admin::keys::import(&s_dir, &bundle, BUNDLE_PASS).unwrap();
    // the seed's marker and progress (ADR 0051 §1): a promoted standby never
    // runs a finished seed again
    let seed_marker = br#"{"time": "2026-11-25T00:00:00Z", "links": {"sa": "ok"}}"#;
    std::fs::write(a_dir.join("seed.done"), seed_marker).unwrap();
    std::fs::write(a_dir.join("seed.progress.json"), br#"{"links": {}}"#).unwrap();
    // a file the active does not have: gone after the first sync
    std::fs::create_dir_all(s_dir.join("packages/old/0.1")).unwrap();
    std::fs::write(s_dir.join("packages/old/0.1/run"), b"old").unwrap();
    let cfg = standby_config(&s_dir, a_quic, s_quic, false);
    let (stop, rx) = oneshot::channel::<()>();
    let follower = tokio::spawn(async move {
        wyrmd::standby::follow(&cfg, async {
            let _ = rx.await;
        })
        .await
    });
    // a change while it follows: a storage value removed
    let c = slow_client(&env).await;
    c.invoke_one(
        &format!("{root}/plant/gone"),
        "delete",
        Value::Map(BTreeMap::new()),
    )
    .await
    .unwrap();
    drop(c);
    let same_files = || {
        let a = wyrm_admin::control::replication::files_of(&a_dir);
        let s = wyrm_admin::control::replication::files_of(&s_dir);
        let names = |v: &[wyrm_admin::control::replication::FileEntry]| {
            v.iter().map(|f| f.name.clone()).collect::<Vec<_>>()
        };
        names(&a) == names(&s)
            && a.iter().all(|f| {
                std::fs::read(a_dir.join(&f.name)).ok() == std::fs::read(s_dir.join(&f.name)).ok()
            })
    };
    eventually("files and the registry replicated", 90, || async {
        (same_files()
            && registry_lsn(&a_dir) == registry_lsn(&s_dir)
            && !s_dir.join("packages/old/0.1/run").exists())
        .then_some(())
    })
    .await;
    assert!(s_dir.join("links/md/data/framework.tree").is_file());
    assert!(s_dir.join("packages/mockpkg/1.0.0").is_dir());
    assert!(s_dir.join("links/pk1/token").is_file());
    assert_eq!(std::fs::read(s_dir.join("seed.done")).unwrap(), seed_marker);
    assert!(s_dir.join("seed.progress.json").is_file());
    tokio::time::sleep(Duration::from_secs(3)).await; // the last storage page
    let _ = stop.send(());
    assert_eq!(
        follower.await.unwrap().unwrap(),
        wyrmd::standby::Outcome::Stopped
    );
    env.stop().await;
    {
        let a = wyrm_storage::Store::open(&a_dir.join("storage")).unwrap();
        let s = wyrm_storage::Store::open(&s_dir.join("storage")).unwrap();
        let (a, s) = (a.snapshot(), s.snapshot());
        assert!(a.contains_key("plant/temp") && !a.contains_key("plant/gone"));
        assert_eq!(a, s, "the storage trees are the same");
    }

    // a broker on the copy has all of it
    let env = Env::start_on(&s_dir, &extra(s_quic), free_port(), free_port()).await;
    let c = slow_client(&env).await;
    let temp = format!("{root}/plant/temp");
    let v = eventually("storage value", 15, || async { last_val(&c, &temp).await }).await;
    assert_eq!(v, Value::Float(21.5));
    let names = |key: String| {
        let c = &c;
        async move {
            let mut n: Vec<String> = c
                .children(&key)
                .await
                .unwrap_or_default()
                .into_iter()
                .map(|n| n.name)
                .collect();
            n.sort();
            n
        }
    };
    eventually("md connection c2", 20, || async {
        names(md.clone())
            .await
            .contains(&"c2".to_owned())
            .then_some(())
    })
    .await;
    eventually("alarm class c", 20, || async {
        names(alarm.clone())
            .await
            .contains(&"c".to_owned())
            .then_some(())
    })
    .await;
    assert!(names(format!("wy/{SITE}/sys/packages"))
        .await
        .contains(&"mockpkg".to_owned()));
    let state = format!("{links}/pk1/state");
    eventually(
        "the package link runs with its replicated token",
        30,
        || async { (last_val(&c, &state).await == Some(Value::UInt(2))).then_some(()) },
    )
    .await;
    env.stop().await;
}

/// ADR 0036, option 3, stage C: the standby follows the historian's
/// change journal into its own day files; a broker started on the copy
/// answers Get History with the rows recorded on the active.
#[tokio::test(flavor = "multi_thread")]
async fn standby_follows_history() {
    let _heavy = HEAVY.lock().await;
    let (a_dir, s_dir) = (temp_dir("hi-active"), temp_dir("hi-standby"));
    let (a_quic, s_quic) = (free_port(), free_port());
    let extra = |quic: u16| format!(r#"peers: {{ listen: "quic/127.0.0.1:{quic}" }}, {MOCK}"#);
    let env = Env::start_on(&a_dir, &extra(a_quic), free_port(), free_port()).await;
    let c = slow_client(&env).await;
    let hist = format!("wy/{SITE}/sys/history");
    c.invoke_one(
        &hist,
        "add_watch_group",
        args_map(&[
            ("name", Value::from("g")),
            ("logging_type", Value::from("All Data")),
            ("buffer_flush_time", Value::Float(0.2)),
        ]),
    )
    .await
    .unwrap();
    let group = format!("{hist}/g");
    c.invoke_one(
        &group,
        "add_watch_path",
        args_map(&[("path", Value::from("downstream/mock/g0/p0"))]),
    )
    .await
    .unwrap();
    let w1 = format!("{group}/w1");
    let all = || args_map(&[("timerange", Value::from("2020-01-01/"))]);
    let rows = |c: WyrmClient, w1: String| async move {
        match c.invoke_one(&w1, "get_history", all()).await {
            Ok(Some(Value::Array(r))) => Some(r),
            _ => None,
        }
    };
    eventually("rows recorded on the active", 20, || async {
        rows(c.clone(), w1.clone()).await.filter(|r| r.len() >= 5)
    })
    .await;
    drop(c);

    let bundle = wyrm_admin::keys::export(&a_dir, BUNDLE_PASS).unwrap();
    std::fs::create_dir_all(&s_dir).unwrap();
    wyrm_admin::keys::import(&s_dir, &bundle, BUNDLE_PASS).unwrap();
    let cfg = standby_config(&s_dir, a_quic, s_quic, false);
    let (stop, rx) = oneshot::channel::<()>();
    let follower = tokio::spawn(async move {
        wyrmd::standby::follow(&cfg, async {
            let _ = rx.await;
        })
        .await
    });
    eventually("a day file on the standby", 30, || async {
        std::fs::read_dir(s_dir.join("history/v2/days"))
            .ok()
            .and_then(|d| d.flatten().next())
            .map(|_| ())
    })
    .await;
    tokio::time::sleep(Duration::from_secs(5)).await;
    let _ = stop.send(());
    assert_eq!(
        follower.await.unwrap().unwrap(),
        wyrmd::standby::Outcome::Stopped
    );
    env.stop().await;
    let key = format!("wy/{SITE}/downstream/mock/g0/p0");
    let read = |dir: &std::path::Path| {
        let st = wyrm_history::Store::open(&dir.join("history")).unwrap();
        let series = st.series_id(&key, false).unwrap().expect("the series");
        st.read(series, 0, u64::MAX, 1_000_000).unwrap()
    };
    let (a, s) = (read(&a_dir), read(&s_dir));
    assert!(s.len() >= 5, "{} rows on the standby", s.len());
    assert!(s.len() <= a.len());
    assert!(
        s.iter().all(|r| a.contains(r)),
        "every standby row was recorded on the active"
    );

    // a broker on the copy answers Get History from the replicated rows
    let env = Env::start_on(&s_dir, &extra(s_quic), free_port(), free_port()).await;
    let c = slow_client(&env).await;
    let got = eventually("history on the promoted broker", 20, || async {
        rows(c.clone(), w1.clone()).await.filter(|r| r.len() >= 5)
    })
    .await;
    assert!(got.len() >= s.len(), "{} rows served", got.len());
    env.stop().await;
}

/// ADR 0036, amendment 2026-11-08: both hosts reach a witness but not each
/// other (here the standby's `standby.peer` is a dead port). Without an
/// arbiter the standby would take over beside a running active; with one
/// it waits while the active renews the site's lease, takes over once the
/// lease runs out, and the former active then learns that another host
/// holds it.
#[tokio::test(flavor = "multi_thread")]
async fn arbiter_keeps_a_split_to_one_active() {
    let _heavy = HEAVY.lock().await;
    let (a_dir, s_dir, arb_dir) = (
        temp_dir("arb-active"),
        temp_dir("arb-standby"),
        temp_dir("arb-arbiter"),
    );
    let (a_quic, s_quic) = (free_port(), free_port());
    let env = Env::start_on(
        &a_dir,
        &format!(r#"peers: {{ listen: "quic/127.0.0.1:{a_quic}" }}"#),
        free_port(),
        free_port(),
    )
    .await;
    let bundle = wyrm_admin::keys::export(&a_dir, BUNDLE_PASS).unwrap();
    std::fs::create_dir_all(&s_dir).unwrap();
    wyrm_admin::keys::import(&s_dir, &bundle, BUNDLE_PASS).unwrap();
    let arb_port = free_port();
    let with_arbiter = |dir: &std::path::Path, peer: u16, own: u16| {
        let text = standby_text(dir, free_port(), peer, own, true, 1, witness_port()).replace(
            "unsafe_without_arbiter: true, witness: [",
            &format!(r#"arbiter: ["127.0.0.1:{arb_port}"], witness: ["#),
        );
        Config::from_json5(&text).unwrap()
    };
    let a_cfg = with_arbiter(&a_dir, s_quic, a_quic);
    // the arbiter, from the site CA, on this host
    wyrmd::arbiter::issue(&a_cfg, "127.0.0.1", &arb_dir).unwrap();
    let (arb_stop, arb_rx) = oneshot::channel::<()>();
    let dir = arb_dir.clone();
    let arbiter = tokio::spawn(async move {
        wyrmd::arbiter::serve_with(
            &dir,
            &format!("127.0.0.1:{arb_port}"),
            Duration::from_secs(1),
            async {
                let _ = arb_rx.await;
            },
        )
        .await
    });
    // the active takes the lease and renews it
    let a_arb = wyrmd::arbiter::Arbiters::of(&a_cfg).unwrap().unwrap();
    eventually("the active holds the lease", 10, || async {
        (a_arb.acquire().await == wyrmd::arbiter::Verdict::Granted).then_some(())
    })
    .await;
    let held = std::sync::Arc::new(std::sync::Mutex::new(wyrmd::arbiter::Held::default()));
    assert!(a_arb.granted_at().is_some());
    let keeper = tokio::spawn(wyrmd::arbiter::keep(a_arb.clone(), held.clone()));

    // the standby cannot see the active (a dead port), but sees the witness
    let s_cfg = with_arbiter(&s_dir, free_port(), s_quic);
    let (stop, rx) = oneshot::channel::<()>();
    let mut follower = tokio::spawn(async move {
        wyrmd::standby::follow(&s_cfg, async {
            let _ = rx.await;
        })
        .await
    });
    assert!(
        tokio::time::timeout(Duration::from_secs(12), &mut follower)
            .await
            .is_err(),
        "no takeover while the active holds the lease"
    );
    assert!(!held.lock().unwrap().lost);

    // the active hangs (no renewal): the lease runs out, the standby takes over
    keeper.abort();
    let outcome = tokio::time::timeout(Duration::from_secs(20), follower)
        .await
        .expect("takeover once the lease ran out")
        .unwrap()
        .unwrap();
    assert_eq!(outcome, wyrmd::standby::Outcome::Takeover);
    let _keep = stop;
    // the former active comes back: told that another host has it, it steps down
    let keeper = tokio::spawn(wyrmd::arbiter::keep(a_arb.clone(), held.clone()));
    let why = tokio::time::timeout(
        Duration::from_secs(10),
        wyrmd::standby::lease_lost(held.clone(), &env.ctl),
    )
    .await
    .expect("the former active steps down");
    assert!(why.contains("another broker"), "{why}");
    assert_eq!(env.ctl.arbiter_lease_s(), 0.0, "not held");
    keeper.abort();
    let _ = arb_stop.send(());
    arbiter.await.unwrap().unwrap();
    env.stop().await;
}

/// ADR 0036, amendment 2026-11-08, the real `wyrmd` process: with an
/// arbiter it takes over only once the arbiter grants the lease, steps
/// down when the lease runs out (the arbiter is gone, no standby asks)
/// though the witness still answers, and takes over again with a new
/// arbiter.
#[tokio::test(flavor = "multi_thread")]
async fn a_broker_without_its_lease_steps_down() {
    let _heavy = HEAVY.lock().await;
    let (dir, arb_dir) = (temp_dir("lease"), temp_dir("lease-arbiter"));
    let env = Env::start_in(&dir, "").await;
    env.stop().await;
    let (tcp, arb_port) = (free_port(), free_port());
    let text = standby_text(&dir, tcp, free_port(), free_port(), true, 2, witness_port()).replace(
        "unsafe_without_arbiter: true, witness: [",
        &format!(r#"arbiter: ["127.0.0.1:{arb_port}"], witness: ["#),
    );
    wyrmd::arbiter::issue(&Config::from_json5(&text).unwrap(), "127.0.0.1", &arb_dir).unwrap();
    let cfg = dir.with_extension("json5");
    std::fs::write(&cfg, &text).unwrap();
    let start_arbiter = || {
        let (stop, rx) = oneshot::channel::<()>();
        let d = arb_dir.clone();
        let task = tokio::spawn(async move {
            wyrmd::arbiter::serve_with(
                &d,
                &format!("127.0.0.1:{arb_port}"),
                Duration::from_secs(1),
                async {
                    let _ = rx.await;
                },
            )
            .await
        });
        (stop, task)
    };
    let mut broker = std::process::Command::new(env!("CARGO_BIN_EXE_wyrmd"))
        .arg("-c")
        .arg(&cfg)
        .env("RUST_LOG", "warn")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::inherit())
        .spawn()
        .unwrap();
    let up = || std::net::TcpStream::connect(("127.0.0.1", tcp)).is_ok();
    tokio::time::sleep(Duration::from_secs(8)).await;
    assert!(!up(), "no takeover without the arbiter's lease");
    let (stop, task) = start_arbiter();
    eventually("active with the lease", 30, || async { up().then_some(()) }).await;
    let _ = stop.send(());
    task.await.unwrap().unwrap();
    eventually("the lease ran out: stepped down", 30, || async {
        (!up()).then_some(())
    })
    .await;
    assert!(
        broker.try_wait().unwrap().is_none(),
        "the process follows on"
    );
    let (stop, task) = start_arbiter();
    eventually("active again with a new lease", 40, || async {
        up().then_some(())
    })
    .await;
    let _ = broker.kill();
    let _ = broker.wait();
    let _ = stop.send(());
    let _ = task.await;
}

/// ADR 0036: a standby whose active is away takes over only while it
/// reaches a witness; without one it may be the side that is cut off.
#[tokio::test(flavor = "multi_thread")]
async fn standby_waits_for_a_witness() {
    let _heavy = HEAVY.lock().await;
    let dir = temp_dir("sb-witness");
    // a broker ran once here: the keys exist
    let env = Env::start_in(&dir, "").await;
    env.stop().await;
    let witness = free_port(); // nobody listens yet
    let cfg = Config::from_json5(&standby_text(
        &dir,
        free_port(),
        free_port(), // no active anywhere
        free_port(),
        true,
        1,
        witness,
    ))
    .unwrap();
    let (stop, rx) = oneshot::channel::<()>();
    let mut follower = tokio::spawn(async move {
        wyrmd::standby::follow(&cfg, async {
            let _ = rx.await;
        })
        .await
    });
    // the active is away (takeover 1 s), but no witness answers
    assert!(
        tokio::time::timeout(Duration::from_secs(5), &mut follower)
            .await
            .is_err(),
        "no takeover without a witness"
    );
    let _listener = std::net::TcpListener::bind(("127.0.0.1", witness)).unwrap();
    // 30 s: on a loaded CI runner the follower's first open of the stores a
    // stopped broker still held, and its session attempts, have taken over 10 s
    let outcome = tokio::time::timeout(Duration::from_secs(30), follower)
        .await
        .expect("takeover once a witness answers")
        .unwrap()
        .unwrap();
    assert_eq!(outcome, wyrmd::standby::Outcome::Takeover);
    drop(stop);
}

/// ADR 0036: a router rebuild on the active (a link install) closes its
/// listeners; it asks its standby to wait first. Two installs pass without
/// a takeover; then the active asks for a hold of 8 s and goes away for
/// good: the standby (takeover 1 s) waits out the hold, then takes over.
#[tokio::test(flavor = "multi_thread")]
async fn standby_holds_during_a_rebuild() {
    let _heavy = HEAVY.lock().await;
    let (a_dir, s_dir) = (temp_dir("hold-active"), temp_dir("hold-standby"));
    let (a_quic, s_quic) = (free_port(), free_port());
    let env = Env::start_on(
        &a_dir,
        &format!(r#"peers: {{ listen: "quic/127.0.0.1:{a_quic}" }},"#),
        free_port(),
        free_port(),
    )
    .await;
    let bundle = wyrm_admin::keys::export(&a_dir, BUNDLE_PASS).unwrap();
    std::fs::create_dir_all(&s_dir).unwrap();
    wyrm_admin::keys::import(&s_dir, &bundle, BUNDLE_PASS).unwrap();
    let cfg = Config::from_json5(&standby_text(
        &s_dir,
        free_port(),
        a_quic,
        s_quic,
        true,
        1,
        witness_port(),
    ))
    .unwrap();
    let (stop, rx) = oneshot::channel::<()>();
    let mut follower = tokio::spawn(async move {
        wyrmd::standby::follow(&cfg, async {
            let _ = rx.await;
        })
        .await
    });
    let connected = || async { env.ctl.standby_recent(Duration::from_secs(2)).then_some(()) };
    eventually("standby connected", 30, connected).await;
    for id in ["rb1", "rb2"] {
        install_external_mock(env.port, id).await;
    }
    eventually("standby caught up", 30, || async {
        let (a, s) = (registry_lsn(&a_dir), registry_lsn(&s_dir));
        (a > 0 && a == s).then_some(())
    })
    .await;
    assert!(
        tokio::time::timeout(Duration::from_secs(2), &mut follower)
            .await
            .is_err(),
        "the standby kept following through two rebuilds"
    );
    // a hold of 8 s, read by the standby's next polls, then the active is gone
    env.ctl.hold_standby(Duration::from_secs(8));
    tokio::time::sleep(Duration::from_millis(2500)).await;
    let gone = std::time::Instant::now();
    env.stop().await;
    assert!(
        tokio::time::timeout(Duration::from_secs(4), &mut follower)
            .await
            .is_err(),
        "no takeover while the hold lasts"
    );
    let outcome = tokio::time::timeout(Duration::from_secs(40), follower)
        .await
        .expect("takeover after the hold")
        .unwrap()
        .unwrap();
    assert_eq!(outcome, wyrmd::standby::Outcome::Takeover);
    assert!(
        gone.elapsed() >= Duration::from_secs(5),
        "took over after {:?}, inside the hold",
        gone.elapsed()
    );
    drop(stop);
}

/// ADR 0036, the real `wyrmd` process with a `standby` section: alone, it
/// takes over while the witness answers; cut off (the witness gone, no
/// standby asking), it steps down and its listener closes; when the
/// witness is back it takes over again.
#[tokio::test(flavor = "multi_thread")]
async fn cut_off_active_steps_down() {
    let _heavy = HEAVY.lock().await;
    let dir = temp_dir("cutoff");
    let env = Env::start_in(&dir, "").await;
    env.stop().await;
    let (tcp, witness) = (free_port(), free_port());
    let cfg = dir.with_extension("json5");
    std::fs::write(
        &cfg,
        standby_text(&dir, tcp, free_port(), free_port(), true, 2, witness),
    )
    .unwrap();
    let mut broker = std::process::Command::new(env!("CARGO_BIN_EXE_wyrmd"))
        .arg("-c")
        .arg(&cfg)
        .env("RUST_LOG", "warn")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::inherit())
        .spawn()
        .unwrap();
    let up = || std::net::TcpStream::connect(("127.0.0.1", tcp)).is_ok();
    let listener = std::net::TcpListener::bind(("127.0.0.1", witness)).unwrap();
    eventually("active with a witness", 30, || async { up().then_some(()) }).await;
    drop(listener);
    eventually("cut off: stepped down", 30, || async {
        (!up()).then_some(())
    })
    .await;
    assert!(
        broker.try_wait().unwrap().is_none(),
        "the process follows on"
    );
    let _listener = std::net::TcpListener::bind(("127.0.0.1", witness)).unwrap();
    eventually("active again with the witness", 30, || async {
        up().then_some(())
    })
    .await;
    let _ = broker.kill();
    let _ = broker.wait();
}

/// CPU time of a process in seconds, from `/proc/<pid>/stat` (Linux;
/// `utime + stime` in `USER_HZ`, which the kernel ABI fixes at 100).
fn cpu_s(pid: u32) -> Option<f64> {
    let s = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let rest = s.get(s.rfind(')')? + 2..)?;
    let f: Vec<&str> = rest.split_whitespace().collect();
    let ticks: u64 = f.get(11)?.parse::<u64>().ok()? + f.get(12)?.parse::<u64>().ok()?;
    Some(ticks as f64 / 100.0)
}

/// A UDP relay to `127.0.0.1:<to>` for one client at a time (the
/// standby's QUIC session to the active), counting the bytes each way:
/// `(port, to the active, from the active)`.
async fn counting_relay(
    to: u16,
) -> (
    u16,
    Arc<std::sync::atomic::AtomicU64>,
    Arc<std::sync::atomic::AtomicU64>,
) {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    let front = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let port = front.local_addr().unwrap().port();
    let back = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
    back.connect(("127.0.0.1", to)).await.unwrap();
    let (up, down) = (Arc::new(AtomicU64::new(0)), Arc::new(AtomicU64::new(0)));
    let (u, d) = (up.clone(), down.clone());
    tokio::spawn(async move {
        let mut client = None;
        let (mut a, mut b) = (vec![0u8; 65_536], vec![0u8; 65_536]);
        loop {
            tokio::select! {
                r = front.recv_from(&mut a) => if let Ok((n, from)) = r {
                    client = Some(from);
                    u.fetch_add(n as u64, Relaxed);
                    let _ = back.send(&a[..n]).await;
                },
                r = back.recv(&mut b) => match (r, client) {
                    (Ok(n), Some(c)) => {
                        d.fetch_add(n as u64, Relaxed);
                        let _ = front.send_to(&b[..n], c).await;
                    }
                    // the active is gone (ICMP refused): no busy loop
                    (Err(_), _) => tokio::time::sleep(Duration::from_millis(50)).await,
                    _ => {}
                },
            }
        }
    });
    (port, up, down)
}

/// ADR 0036, amendment 2026-12-16: what a standby pair costs and how long
/// a takeover takes, with real `wyrmd` processes, an arbiter and an
/// embedded mock link (8 points at 20 Hz) on each host. Prints the active's
/// CPU and RSS alone and with its standby, the standby's CPU and RSS, the
/// bytes between them (a counting UDP relay on the standby's peer link)
/// and the time from a SIGKILL of the active until the standby serves the
/// link; checks that the promotion took the next term. A measurement:
/// `cargo test --release -p wyrmd --test e2e_standby standby_cost_and_takeover
/// -- --ignored --nocapture`; `WYRM_MEASURE_TAKEOVER_S` (default 10) sets
/// `takeover_s` of both hosts, `WYRM_MEASURE_WINDOW_S` (default 30) the
/// length of each measuring window. Figures go to docs/backlog.md §13.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "a measurement of about two minutes: run by hand (docs/backlog.md §13)"]
async fn standby_cost_and_takeover() {
    use std::process::{Command, Stdio};
    use std::sync::atomic::Ordering::Relaxed;
    use std::time::Instant;
    let _heavy = HEAVY.lock().await;
    let secs = |name: &str, default: u64| {
        std::env::var(name)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(default)
    };
    let takeover_s = secs("WYRM_MEASURE_TAKEOVER_S", 10);
    let window = Duration::from_secs(secs("WYRM_MEASURE_WINDOW_S", 30));
    let (a_dir, b_dir, arb_dir) = (
        temp_dir("cost-a"),
        temp_dir("cost-b"),
        temp_dir("cost-arbiter"),
    );
    // the site's keys: a broker that has run once, then exported to B
    Env::start_in(&a_dir, "").await.stop().await;
    let bundle = wyrm_admin::keys::export(&a_dir, BUNDLE_PASS).unwrap();
    std::fs::create_dir_all(&b_dir).unwrap();
    wyrm_admin::keys::import(&b_dir, &bundle, BUNDLE_PASS).unwrap();
    let (a_tcp, b_tcp, a_quic, b_quic, arb_port) = (
        free_port(),
        free_port(),
        free_port(),
        free_port(),
        free_port(),
    );
    // B reaches A through the relay: the bytes of the peer link
    let (relay, to_active, from_active) = counting_relay(a_quic).await;
    let admin = hex::encode(
        ed25519_dalek::SigningKey::from_bytes(&SEED)
            .verifying_key()
            .to_bytes(),
    );
    let text = |dir: &std::path::Path, tcp: u16, own: u16, peer: u16, primary: bool| {
        format!(
            r#"{{
                site: "{SITE}",
                data_dir: "{}",
                listen: ["tcp/127.0.0.1:{tcp}"],
                admin_keys: ["{admin}"],
                metrics_interval_ms: 1000,
                links: {{ mock: {{ driver: "mock", params: {{ points: 8, rate_hz: 20, depth: 1, fanout: 2 }} }} }},
                peers: {{ listen: "quic/127.0.0.1:{own}" }},
                standby: {{ peer: "quic/127.0.0.1:{peer}", takeover_s: {takeover_s}, primary: {primary},
                           witness: ["127.0.0.1:{}"], arbiter: ["127.0.0.1:{arb_port}"] }},
            }}"#,
            dir.display(),
            witness_port()
        )
    };
    let a_text = text(&a_dir, a_tcp, a_quic, b_quic, true);
    let b_text = text(&b_dir, b_tcp, b_quic, relay, false);
    wyrmd::arbiter::issue(&Config::from_json5(&a_text).unwrap(), "127.0.0.1", &arb_dir).unwrap();
    let (arb_stop, arb_rx) = oneshot::channel::<()>();
    let d = arb_dir.clone();
    let arbiter = tokio::spawn(async move {
        wyrmd::arbiter::serve_with(
            &d,
            &format!("127.0.0.1:{arb_port}"),
            Duration::from_secs(1),
            async {
                let _ = arb_rx.await;
            },
        )
        .await
    });
    struct Wyrmd(std::process::Child);
    impl Drop for Wyrmd {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let spawn = |name: &str, text: &str| {
        let path = a_dir.with_file_name(format!("wyrmd-e2e-cost-{name}.json5"));
        std::fs::write(&path, text).unwrap();
        Wyrmd(
            Command::new(env!("CARGO_BIN_EXE_wyrmd"))
                .arg("-c")
                .arg(&path)
                .env("RUST_LOG", "warn")
                .stdout(Stdio::null())
                .stderr(Stdio::inherit())
                .spawn()
                .expect("spawn wyrmd"),
        )
    };
    // the link's live samples reach a client of `port`: that broker serves
    let serves = |port: u16, secs: u64| async move {
        eventually("the broker serves the link", secs, || async {
            let c = client_on(port).await?;
            let sub = c
                .session()
                .declare_subscriber(format!("wy/{SITE}/downstream/mock/**/~val"))
                .await
                .ok()?;
            tokio::time::timeout(Duration::from_secs(2), sub.recv_async())
                .await
                .ok()?
                .ok()
                .map(|_| c)
        })
        .await
    };
    // CPU in % of one core and RSS in MiB of a process over `window`
    let measure = |pids: Vec<u32>| async move {
        let before: Vec<_> = pids.iter().map(|p| cpu_s(*p).unwrap_or(0.0)).collect();
        let t = Instant::now();
        tokio::time::sleep(window).await;
        let wall = t.elapsed().as_secs_f64();
        pids.iter()
            .zip(before)
            .map(|(p, b)| {
                let cpu = (cpu_s(*p).unwrap_or(0.0) - b) / wall * 100.0;
                let rss = rss_kib(*p).unwrap_or(0) as f64 / 1024.0;
                (cpu, rss)
            })
            .collect::<Vec<_>>()
    };

    // A alone: the primary of a pair takes the role after takeover_s
    let mut a = spawn("a", &a_text);
    drop(serves(a_tcp, takeover_s * 3 + 30).await);
    tokio::time::sleep(Duration::from_secs(5)).await;
    let alone = measure(vec![a.0.id()]).await;

    // B follows A
    let b = spawn("b", &b_text);
    eventually("the standby caught up", 60, || async {
        let (x, y) = (registry_lsn(&a_dir), registry_lsn(&b_dir));
        (x > 0 && x == y).then_some(())
    })
    .await;
    tokio::time::sleep(Duration::from_secs(5)).await;
    let (up0, down0) = (to_active.load(Relaxed), from_active.load(Relaxed));
    let pair = measure(vec![a.0.id(), b.0.id()]).await;
    let (up, down) = (
        to_active.load(Relaxed) - up0,
        from_active.load(Relaxed) - down0,
    );

    // SIGKILL of the active: the standby takes over and serves the link
    let killed = Instant::now();
    let _ = a.0.kill();
    let _ = a.0.wait();
    let c = serves(b_tcp, takeover_s * 3 + 60).await;
    let rto = killed.elapsed();
    // A took term 1 at its lone start, B the next one
    let term = last_val(&c, &format!("wy/{SITE}/sys/broker_term")).await;
    assert_eq!(
        term,
        Some(Value::UInt(2)),
        "the promotion took the next term"
    );
    drop(b);
    let _ = arb_stop.send(());
    let _ = arbiter.await;

    let w = window.as_secs_f64();
    println!(
        "standby_cost_and_takeover (takeover_s {takeover_s}, window {w} s, mock 8 points × 20 Hz on each host):\n\
         \x20 active alone:        CPU {:.1} %, RSS {:.1} MiB\n\
         \x20 active with standby: CPU {:.1} %, RSS {:.1} MiB\n\
         \x20 standby:             CPU {:.1} %, RSS {:.1} MiB\n\
         \x20 peer link: {:.0} B/s to the active, {:.0} B/s from it\n\
         \x20 takeover: SIGKILL → the standby serves the link {} ms \
         (the standby is not primary: it waits 3 × takeover_s = {} s)",
        alone[0].0,
        alone[0].1,
        pair[0].0,
        pair[0].1,
        pair[1].0,
        pair[1].1,
        up as f64 / w,
        down as f64 / w,
        rto.as_millis(),
        takeover_s * 3
    );
}
