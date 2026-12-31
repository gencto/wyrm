#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::print_stdout,
    reason = "shared test support across e2e binaries"
)]

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::oneshot;
use wyrm_admin::Control;
use wyrm_client::{SigningTokens, WyrmClient};
use wyrm_core::Value;
use wyrmd::{Config, Daemon};

pub const SEED: [u8; 32] = [9; 32];

/// Held while a test opens a daemon with a gateway: `Daemon::open` reads and
/// clears `WYRM_GATEWAY_ADMIN_PASSWORD`, a process-wide variable.
pub static GATEWAY_ENV: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

pub const SITE: &str = "e2e";

/// Held by the fault-tolerance tests (ADR 0036): each runs several brokers
/// or link processes and polls on timers, so they take turns instead of
/// loading the machine together with the other multi-broker tests.
pub static HEAVY: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// A loopback port for a broker listener (`tcp/`, `tls/` or `quic/`): free
/// for TCP and UDP, never handed out twice in this process.
///
/// Not "bind port 0 and let it go": Linux hands out `bind(0)` ports at random
/// from a pool of about 7 000, so a released port comes back to another test
/// of this process within seconds. Both brokers then listen on it, the
/// second one fails to start ("address in use"), and its test cannot connect
/// (CI on 195b971 and 62a0a4c). The window is open from here until the
/// broker binds, and again while a rebuild has its listeners closed.
///
/// The ports come from below the ephemeral ranges (Linux from 32768, macOS
/// from 49152), which the kernel never assigns on its own, so no `bind(0)`
/// or outgoing socket takes one, and from above 27446, where a broker looks for the port of
/// its own loopback listener (`LINK_PORTS`, ADR 0083). A lock file per port keeps e2e processes
/// run side by side apart; the lock goes with the process.
pub fn free_port() -> u16 {
    use std::sync::atomic::{AtomicU32, Ordering};
    const FIRST: u32 = 27_500;
    const COUNT: u32 = 4_500;
    static NEXT: AtomicU32 = AtomicU32::new(0);
    static LOCKS: std::sync::Mutex<Vec<std::fs::File>> = std::sync::Mutex::new(Vec::new());
    let dir = std::env::temp_dir().join("wyrmd-e2e-ports");
    std::fs::create_dir_all(&dir).unwrap();
    // processes start at different places, so they rarely meet a lock
    let start = std::process::id().wrapping_mul(7_919) % COUNT;
    for _ in 0..COUNT {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let port = (FIRST + (start + n) % COUNT) as u16;
        let Ok(lock) = std::fs::File::create(dir.join(port.to_string())) else {
            continue;
        };
        if lock.try_lock().is_err() {
            continue;
        }
        let free = std::net::TcpListener::bind(("127.0.0.1", port)).is_ok()
            && std::net::UdpSocket::bind(("127.0.0.1", port)).is_ok();
        if free {
            LOCKS.lock().unwrap().push(lock);
            return port;
        }
    }
    panic!("no free port in {FIRST}..{}", FIRST + COUNT);
}

/// An empty place for the test that calls: `name` belongs to the first test of this process that
/// takes it, also after that test has ended. Two tests with one name would delete each other's
/// files, and only when they run at the same time; so the second one fails here, always. A test
/// may take its own name again. The test is the name of its thread, so call this in the body of
/// the test and not in a task of it (one test thread for all, `--test-threads=1`, has no clash).
pub fn temp_dir(name: &str) -> PathBuf {
    static TAKEN: std::sync::Mutex<BTreeMap<String, String>> =
        std::sync::Mutex::new(BTreeMap::new());
    let me = std::thread::current().name().unwrap_or("?").to_owned();
    let owner = {
        // the panic of a refused test poisons nothing: it comes after the lock
        let mut taken = TAKEN.lock().unwrap();
        taken
            .entry(name.to_owned())
            .or_insert_with(|| me.clone())
            .clone()
    };
    assert!(
        owner == me,
        "the directory {name:?} is of the test {owner}: {me} needs another name"
    );
    let d = std::env::temp_dir().join(format!("wyrmd-e2e-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

/// `Daemon::open` after the broker's log subscriber is in place. Zenoh's
/// storage plugin installs its own global subscriber when a router starts
/// if none is set yet, and `wyrmd`'s main installs ours first; tests in one
/// process must do the same, or the log tests' level control has no
/// subscriber behind it.
pub fn open_daemon(cfg: Config, exe: PathBuf) -> Result<Daemon, wyrmd::Error> {
    if traced() {
        let _ = wyrm_admin::logs::install();
    } else {
        let _ = wyrm_admin::logs::install_quiet();
    }
    Daemon::open(cfg, exe)
}

/// `WYRM_E2E_TRACE=1`: the brokers' log on stdout (with `RUST_LOG`) and one line per wait
/// of [`eventually`] with the time it took, to see what a broker did while a test waited
/// (run with `--nocapture`).
pub fn traced() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("WYRM_E2E_TRACE").is_some())
}

/// One line of a traced run, with the wall clock of the brokers' log lines.
pub fn trace(text: std::fmt::Arguments<'_>) {
    if traced() {
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        let (h, m, s) = (
            t.as_secs() / 3600 % 24,
            t.as_secs() / 60 % 60,
            t.as_secs() % 60,
        );
        println!("E2E {h:02}:{m:02}:{s:02}.{:03}Z {text}", t.subsec_millis());
    }
}

pub struct Env {
    pub port: u16,
    pub tls: u16,
    pub ctl: Arc<Control>,
    pub gateway: Option<Arc<wyrm_gateway::Gateway>>,
    pub stop: Option<oneshot::Sender<()>>,
    pub task: tokio::task::JoinHandle<Result<(), wyrmd::Error>>,
}

impl Env {
    /// `extra`: more json5 fields (without braces).
    pub async fn start(name: &str, extra: &str) -> Self {
        Self::start_in(&temp_dir(name), extra).await
    }

    /// Like `start`, in `dir` as it is (a restart keeps the state).
    pub async fn start_in(dir: &std::path::Path, extra: &str) -> Self {
        Self::start_on(dir, extra, free_port(), free_port()).await
    }

    /// Like `start_in`, on the given `tcp/` and `tls/` ports (from `free_port`).
    pub async fn start_on(dir: &std::path::Path, extra: &str, port: u16, tls: u16) -> Self {
        Self::start_with_tls(dir, extra, port, tls, "").await
    }

    /// Like `start_on`; `tls_config` is what the `tls/` listener has behind its address
    /// (`#listen_certificate_file=…`).
    pub async fn start_with_tls(
        dir: &std::path::Path,
        extra: &str,
        port: u16,
        tls: u16,
        tls_config: &str,
    ) -> Self {
        let key = ed25519_dalek::SigningKey::from_bytes(&SEED);
        // The packages of these tests are scripts that run the tested `wyrmd` out of the build
        // directory, which a held link may not (ADR 0085); `e2e_isolation` has a real one.
        let scripts = [
            "e2e_packages",
            "e2e_embedded_apps",
            "e2e_backups",
            "e2e_standby",
            "released",
        ];
        let isolation = match scripts.contains(&env!("CARGO_CRATE_NAME")) {
            true => r#"link_isolation: { mode: "off" },"#,
            false => "",
        };
        let text = format!(
            r#"{{
                site: "{SITE}",
                data_dir: "{}",
                listen: ["tcp/127.0.0.1:{port}", "tls/127.0.0.1:{tls}{tls_config}"],
                admin_keys: ["{}"],
                metrics_interval_ms: 200,
                {isolation}
                {extra}
            }}"#,
            dir.display(),
            hex::encode(key.verifying_key().to_bytes())
        );
        // After a restart, tasks of the previous broker may still hold the
        // state lock for a moment.
        let mut tries = 0;
        let daemon = loop {
            let mut cfg = Config::from_json5(&text).unwrap();
            // the standard input of a test is not the broker's: `e2e_isolation` starts a real one
            if cfg.wasm_cache.key_on_stdin {
                cfg.wasm_cache.key = Some(wyrmd::code_cache::CacheKey::new(&[7; 32]));
            }
            match open_daemon(cfg, env!("CARGO_BIN_EXE_wyrmd").into()) {
                Ok(d) => break d,
                Err(e) if tries < 50 && wyrmd::store_held(&*e) => {
                    tries += 1;
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
                Err(e) => panic!("open: {e}"),
            }
        };
        let ctl = daemon.control();
        let gateway = daemon.gateway();
        let (stop, rx) = oneshot::channel();
        let task = tokio::spawn(daemon.run_until(async {
            let _ = rx.await;
        }));
        let mut env = Self {
            port,
            tls,
            ctl,
            gateway,
            stop: Some(stop),
            task,
        };
        // Wait for both listeners (on a slow CI the tls one comes later). A
        // broker that cannot open one ends at once: say why, instead of a
        // connect error later.
        let deadline = tokio::time::Instant::now() + Duration::from_secs(30);
        loop {
            let up = |p| std::net::TcpStream::connect(("127.0.0.1", p)).is_ok();
            if up(port) && up(tls) {
                break;
            }
            if env.task.is_finished() {
                let r = (&mut env.task).await;
                panic!("wyrmd ended before its listeners opened: {r:?}");
            }
            assert!(
                tokio::time::Instant::now() < deadline,
                "wyrmd listeners tcp {port} and tls {tls} not up in 30 s"
            );
            tokio::time::sleep(Duration::from_millis(30)).await;
        }
        env
    }

    pub async fn session(&self) -> zenoh::Session {
        self.try_session().await.unwrap()
    }

    /// `None` while the router is being rebuilt (ACL change).
    pub async fn try_session(&self) -> Option<zenoh::Session> {
        let mut zc = zenoh::Config::default();
        zc.insert_json5("mode", r#""client""#).unwrap();
        zc.insert_json5(
            "connect/endpoints",
            &format!(r#"["tcp/127.0.0.1:{}"]"#, self.port),
        )
        .unwrap();
        zc.insert_json5("scouting/multicast/enabled", "false")
            .unwrap();
        zenoh::open(zc).await.ok()
    }

    /// mTLS session presenting a CA-issued certificate with CN `cn`.
    pub async fn tls_session(&self, cn: &str) -> zenoh::Session {
        let files = self.ctl.link_cert(cn).unwrap();
        let mut zc = zenoh::Config::default();
        zc.insert_json5("mode", r#""client""#).unwrap();
        zc.insert_json5(
            "connect/endpoints",
            &format!(r#"["tls/127.0.0.1:{}"]"#, self.tls),
        )
        .unwrap();
        zc.insert_json5("scouting/multicast/enabled", "false")
            .unwrap();
        zc.insert_json5(
            "transport/link/tls",
            &serde_json::json!({
                "root_ca_certificate": self.ctl.ca_path(),
                "connect_certificate": files.cert,
                "connect_private_key": files.key,
                "enable_mtls": true,
            })
            .to_string(),
        )
        .unwrap();
        // the listeners are closed while an ACL change rebuilds the router
        for _ in 0..10 {
            if let Ok(s) = zenoh::open(zc.clone()).await {
                return s;
            }
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
        zenoh::open(zc).await.unwrap()
    }

    pub async fn client(&self) -> WyrmClient {
        let key = ed25519_dalek::SigningKey::from_bytes(&SEED);
        WyrmClient::new(self.session().await)
            .with_tokens(Arc::new(SigningTokens::new(key, SITE)))
            .with_timeout(Duration::from_secs(3))
    }

    pub async fn stop(mut self) {
        let _ = self.stop.take().unwrap().send(());
        self.task.await.unwrap().unwrap();
    }
}

pub async fn eventually<T, F, Fut>(what: &str, secs: u64, mut f: F) -> T
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Option<T>>,
{
    let start = tokio::time::Instant::now();
    let deadline = start + Duration::from_secs(secs);
    trace(format_args!("wait: {what} (≤ {secs} s)"));
    loop {
        if let Some(v) = f().await {
            let took = start.elapsed().as_secs_f32();
            trace(format_args!("done: {what} in {took:.1} s of {secs}"));
            return v;
        }
        if tokio::time::Instant::now() >= deadline {
            trace(format_args!("TIMEOUT: {what} after {secs} s"));
        }
        assert!(tokio::time::Instant::now() < deadline, "timeout: {what}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

pub async fn last_val(c: &WyrmClient, node: &str) -> Option<Value> {
    let r = c.session().get(format!("{node}/~val")).await.ok()?;
    let reply = r.recv_async().await.ok()?;
    let s = reply.result().ok()?;
    wyrm_core::codec::from_slice::<wyrm_core::Sample>(&s.payload().to_bytes())
        .ok()
        .map(|s| s.v)
}

pub fn sample(v: f64) -> Vec<u8> {
    wyrm_core::codec::to_vec(&wyrm_core::Sample {
        v: Value::Float(v),
        q: wyrm_core::Quality::Good,
        t: 1,
    })
    .unwrap()
}

pub const MOCK: &str = r#"links: { mock: { driver: "mock", params: { points: 8, rate_hz: 20, depth: 1, fanout: 2 } } },"#;

/// A link package (ADR 0011) whose entry is a shell script running this
/// test's `wyrmd link mock`: the script path is absolute because the
/// supervisor clears the environment.
pub fn mock_package(version: &str) -> Vec<u8> {
    driver_package("mockpkg", version, "mock link as a package", "mock")
}

/// A process package `name` whose entry runs `wyrmd link <driver>`.
pub fn driver_package(name: &str, version: &str, description: &str, driver: &str) -> Vec<u8> {
    driver_package_with(name, version, description, driver, None)
}

/// [`driver_package`] with `capabilities` in its manifest (a portable app as a process).
pub fn driver_package_with(
    name: &str,
    version: &str,
    description: &str,
    driver: &str,
    capabilities: Option<serde_json::Value>,
) -> Vec<u8> {
    use std::io::Write;
    use zip::write::SimpleFileOptions;
    let mut manifest = serde_json::json!({
        "name": name,
        "version": version,
        "description": description,
        "wyrm_link": wyrm_link_sdk::LINK_PROTOCOL,
        "kind": "process",
        "entries": { wyrm_admin::packages::platform(): "bin/run" },
    });
    if let Some(c) = capabilities {
        manifest["capabilities"] = c;
    }
    let script = format!(
        "#!/bin/sh\nexec \"{}\" link {driver}\n",
        env!("CARGO_BIN_EXE_wyrmd")
    );
    let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let opt = SimpleFileOptions::default();
    w.start_file(wyrm_admin::packages::MANIFEST, opt).unwrap();
    w.write_all(manifest.to_string().as_bytes()).unwrap();
    w.start_file("bin/run", opt.unix_permissions(0o644))
        .unwrap();
    w.write_all(script.as_bytes()).unwrap();
    w.finish().unwrap().into_inner()
}

/// A tiny HTTP/1.1 server on loopback: `path → (status, extra headers, body)`.
pub async fn serve_files(files: std::collections::HashMap<String, (u16, String, Vec<u8>)>) -> u16 {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = l.local_addr().unwrap().port();
    let files = Arc::new(files);
    tokio::spawn(async move {
        while let Ok((mut s, _)) = l.accept().await {
            let files = files.clone();
            tokio::spawn(async move {
                let mut buf = vec![0u8; 4096];
                let n = s.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let path = req.split_whitespace().nth(1).unwrap_or("/").to_owned();
                let (status, headers, body) =
                    files
                        .get(&path)
                        .cloned()
                        .unwrap_or((404, String::new(), Vec::new()));
                let head = format!(
                    "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n{headers}\r\n",
                    body.len()
                );
                let _ = s.write_all(head.as_bytes()).await;
                let _ = s.write_all(&body).await;
            });
        }
    });
    port
}

/// `install_zip {name, zip}` and its `(success, message)`.
/// An install that accepts what the package asks for (the tests mean to install it).
pub async fn install_zip(c: &WyrmClient, name: &str, zip: Vec<u8>) -> (bool, String) {
    install_zip_with(c, name, zip, true).await
}

/// `accept`: the installer accepts the package's network allowlist and grants (review WASM-1).
pub async fn install_zip_with(
    c: &WyrmClient,
    name: &str,
    zip: Vec<u8>,
    accept: bool,
) -> (bool, String) {
    let args = Value::Map(BTreeMap::from([
        ("name".to_owned(), Value::from(name)),
        ("zip".to_owned(), Value::Bytes(zip)),
        ("accept".to_owned(), Value::Bool(accept)),
    ]));
    let t = std::time::Instant::now();
    // A broker that is rebuilding its router refuses an install with `busy` and asks for
    // it again: the refused call installed nothing.
    let v = eventually(
        &format!("install_zip {name}: the broker takes it"),
        60,
        || async {
            let r = c
                .invoke_one(&format!("wy/{SITE}/sys/links"), "install_zip", args.clone())
                .await;
            match r {
                Err(e) if e.is(wyrm_core::Status::Busy) => None,
                r => Some(r),
            }
        },
    )
    .await
    .unwrap();
    eprintln!("install_zip {name} took {:?}", t.elapsed());
    let Some(Value::Map(m)) = v else {
        panic!("result map: {v:?}")
    };
    let msg = match m.get("message") {
        Some(Value::Str(s)) => s.clone(),
        other => panic!("message: {other:?}"),
    };
    (m.get("success") == Some(&Value::Bool(true)), msg)
}

pub fn status_of(e: &wyrm_client::ClientError) -> Option<wyrm_core::Status> {
    match e.status {
        wyrm_core::status::StatusCode::Known(s) => Some(s),
        _ => None,
    }
}

/// The portable app of workspace package `package` (`wyrm-example-portable`,
/// `wyrm-link-scheduler`) for wasm32 with feature `wasm`, made a component, as `wyr link pack`
/// builds it; `None` without the wasm32 target.
pub fn portable_component(package: &str) -> Option<Vec<u8>> {
    component_with(package, &[])
}

/// The test driver of `links/wasm`; feature `moved` is a next version.
pub const DRIVER_FIXTURE: &str = "wyrm-link-wasm-driver-fixture";

/// [`portable_component`] with more arguments of `cargo build`.
pub fn component_with(package: &str, args: &[&str]) -> Option<Vec<u8>> {
    use std::process::Command;
    let libdir = Command::new("rustc")
        .args([
            "--print",
            "target-libdir",
            "--target",
            "wasm32-unknown-unknown",
        ])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| PathBuf::from(String::from_utf8_lossy(&o.stdout).trim()));
    if !libdir.is_some_and(|d| d.exists()) {
        return None;
    }
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let target = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(package);
    let (manifest, features) = match package {
        // no workspace member, and it has no feature for the form
        DRIVER_FIXTURE => ("links/wasm/tests/driver_fixture/Cargo.toml", "udp"),
        // the workspace's lock file and release profile
        _ => ("Cargo.toml", "wasm"),
    };
    // Tests build one package with other features into one directory: nobody else builds before
    // the file is read.
    static BUILD: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = BUILD.lock().unwrap_or_else(|p| p.into_inner());
    let out = Command::new(env!("CARGO"))
        .args(["build", "--release", "--lib", "-p", package])
        .args(["--target", "wasm32-unknown-unknown", "--features", features])
        .args(args)
        .arg("--manifest-path")
        .arg(repo.join(manifest))
        .arg("--target-dir")
        .arg(&target)
        .env_remove("RUSTFLAGS")
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .output()
        .expect("run cargo");
    assert!(
        out.status.success(),
        "{package} build failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let core = std::fs::read(target.join(format!(
        "wasm32-unknown-unknown/release/{}.wasm",
        package.replace('-', "_")
    )))
    .expect("component core wasm");
    Some(
        wit_component::ComponentEncoder::default()
            .module(&core)
            .expect("component type")
            .validate(true)
            .encode()
            .expect("componentize"),
    )
}

/// A client on a new session; `None` while the router is rebuilt.
pub async fn client_now(env: &Env) -> Option<WyrmClient> {
    let s = env.try_session().await?;
    let key = ed25519_dalek::SigningKey::from_bytes(&SEED);
    Some(
        WyrmClient::new(s)
            .with_tokens(Arc::new(SigningTokens::new(key, SITE)))
            .with_timeout(Duration::from_secs(5)),
    )
}

/// `invoke_one` retried on new sessions until it answers (installs rebuild the router).
pub async fn invoke_retry(env: &Env, key: &str, action: &str, args: Value) -> Option<Value> {
    eventually(&format!("{action} on {key}"), 40, || {
        let args = args.clone();
        async move {
            let c = client_now(env).await?;
            c.invoke_one(key, action, args).await.ok()
        }
    })
    .await
}

/// The last sample of `node` (on a new session each try).
pub async fn last_sample(env: &Env, node: &str) -> Option<wyrm_core::Sample> {
    let c = client_now(env).await?;
    let r = c.session().get(format!("{node}/~val")).await.ok()?;
    let reply = r.recv_async().await.ok()?;
    let s = reply.result().ok()?;
    wyrm_core::codec::from_slice(&s.payload().to_bytes()).ok()
}

pub async fn hello(
    s: &zenoh::Session,
    id: &str,
    token: &str,
) -> Option<wyrm_core::status::StatusCode> {
    let mut args = BTreeMap::new();
    args.insert("token".to_owned(), Value::Bytes(token.as_bytes().to_vec()));
    let r = s
        .get(format!("wy/{SITE}/sys/links/{id}/~act/hello"))
        .payload(wyrm_core::codec::to_vec(&Value::Map(args)).unwrap())
        .timeout(Duration::from_secs(5)) // argon2 in a debug build on a busy CI runner
        .await
        .unwrap();
    let reply = r.recv_async().await.ok()?;
    let s = reply.result().ok()?;
    wyrm_core::codec::from_slice::<wyrm_core::Attachment>(&s.attachment()?.to_bytes())
        .ok()?
        .status
}

/// Iteration 4: an edge broker connects to a central broker over QUIC with
/// mTLS, each side trusting the other's CA only on that link. A client of
/// the central broker lists and reads the edge's links; it cannot write.
/// Sites in `level` (`write` or `config`) of `wy/<site>/sys/signing_keys`.
pub async fn signer_sites(c: &WyrmClient, site: &str, level: &str) -> Vec<String> {
    match last_val(c, &format!("wy/{site}/sys/signing_keys")).await {
        Some(Value::Map(m)) => match m.get(level) {
            Some(Value::Map(sites)) => sites.keys().cloned().collect(),
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

/// A `peers.upstream` entry: the upstream's CA and the certificate it
/// issued for `me` (ADR 0015), from its data_dir.
pub fn upstream_entry(site: &str, quic: u16, dir: &std::path::Path, me: &str) -> String {
    format!(
        r#"{{ site: "{site}", endpoint: "quic/127.0.0.1:{quic}", ca: "{ca}", cert: "{cert}", key: "{key}" }}"#,
        ca = dir.join("pki/ca.pem").display(),
        cert = dir.join(format!("peers/{me}/broker.pem")).display(),
        key = dir.join(format!("peers/{me}/broker.key")).display(),
    )
}

/// Plain client session to a loopback `tcp/` listener, once it listens.
///
/// A broker that starts, or rebuilds its router (ADR 0006), has no listener for a while:
/// the first start of a broker took 8 s with six copies of this binary on a loaded host,
/// and a rebuild may wait `QUIC_PORT_WAIT` (30 s) for its peer ports alone. One
/// `zenoh::open` gives up after its `connect/timeout_ms`, so the session is tried until
/// the listener is there, as `Env::start_on` waits for its own.
pub async fn loopback_session(port: u16) -> zenoh::Session {
    let mut zc = zenoh::Config::default();
    zc.insert_json5("mode", r#""client""#).unwrap();
    zc.insert_json5("connect/endpoints", &format!(r#"["tcp/127.0.0.1:{port}"]"#))
        .unwrap();
    zc.insert_json5("scouting/multicast/enabled", "false")
        .unwrap();
    zc.insert_json5("connect/timeout_ms", "5000").unwrap();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(60);
    loop {
        // a refused connect costs nothing; Zenoh would try again only after 1, 2, 4 s
        let listens = std::net::TcpStream::connect(("127.0.0.1", port)).is_ok();
        let why = match listens {
            true => match zenoh::open(zc.clone()).await {
                Ok(s) => return s,
                Err(e) => e.to_string(),
            },
            false => "nothing listens".to_owned(),
        };
        assert!(
            tokio::time::Instant::now() < deadline,
            "no session on tcp {port} in 60 s: {why}"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

pub async fn replies(s: &zenoh::Session, key: &str) -> Vec<String> {
    let r = s
        .get(key)
        .consolidation(zenoh::query::ConsolidationMode::None)
        .timeout(Duration::from_secs(2))
        .await
        .unwrap();
    let mut out = Vec::new();
    while let Ok(reply) = r.recv_async().await {
        if let Ok(smp) = reply.result() {
            out.push(smp.key_expr().to_string());
        }
    }
    out
}

/// Samples seen on `key` during `secs` seconds.
pub async fn samples(s: &zenoh::Session, key: &str, secs: u64) -> Vec<String> {
    let sub = s.declare_subscriber(key).await.unwrap();
    let mut seen = Vec::new();
    let _ = tokio::time::timeout(Duration::from_secs(secs), async {
        while let Ok(smp) = sub.recv_async().await {
            seen.push(smp.key_expr().to_string());
        }
    })
    .await;
    let _ = sub.undeclare().await;
    seen
}

/// `{k: v, …}`.
pub fn args_map(kv: &[(&str, Value)]) -> Value {
    Value::Map(
        kv.iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
    )
}

/// A client on a new session that waits as long as a slow debug build needs.
pub async fn slow_client(env: &Env) -> WyrmClient {
    eventually("a session", 40, || client_now(env))
        .await
        .with_timeout(Duration::from_secs(60))
}

/// `action` on `node` for an action that rebuilds the router (ADR 0006), then the wait for
/// the new router: the caller's next request is made to a broker that answers.
pub async fn invoke_rebuilt(
    env: &Env,
    node: &str,
    action: &str,
    args: Value,
) -> Result<Option<Value>, wyrm_client::ClientError> {
    let c = slow_client(env).await;
    let watch = BrokerWatch::new(env).await;
    // The rebuild before this one may be at its end: the new router answers, and the broker
    // says `busy: the broker is restarting; try again` until it takes long steps again. Such
    // an answer started nothing, so the call is made again, as the text says.
    let r = eventually("the broker takes the action", 40, || async {
        let r = c.invoke_one(node, action, args.clone()).await;
        let restarting = |e: &wyrm_client::ClientError| {
            e.is(wyrm_core::Status::Busy) && e.to_string().contains("restarting")
        };
        (!r.as_ref().is_err_and(restarting)).then_some(r)
    })
    .await?;
    watch
        .rebuilt(&format!("the rebuild after {action} on {node}"))
        .await;
    Ok(r)
}

/// The broker's liveliness token, watched from before an action that rebuilds the router.
pub struct BrokerWatch {
    _session: zenoh::Session,
    sub: zenoh::pubsub::Subscriber<zenoh::handlers::FifoChannelHandler<zenoh::sample::Sample>>,
}

impl BrokerWatch {
    pub async fn new(env: &Env) -> Self {
        Self::at(env.session().await, SITE).await
    }

    /// The token of `site`'s broker, seen through `session` (a client of that broker).
    pub async fn at(session: zenoh::Session, site: &str) -> Self {
        let sub = session
            .liveliness()
            .declare_subscriber(format!("wy/{site}/sys/broker"))
            .await
            .unwrap();
        BrokerWatch {
            _session: session,
            sub,
        }
    }

    /// Waits for the old broker to go and a new one to come (as a process link sees it).
    pub async fn rebuilt(&self, what: &str) {
        use zenoh::sample::SampleKind;
        let deadline = tokio::time::Instant::now() + Duration::from_secs(90);
        let mut gone = false;
        loop {
            let s = tokio::time::timeout_at(deadline, self.sub.recv_async())
                .await
                .unwrap_or_else(|_| panic!("timeout: {what}"))
                .unwrap();
            match s.kind() {
                SampleKind::Delete => gone = true,
                SampleKind::Put if gone => return,
                SampleKind::Put => {}
            }
        }
    }
}

pub const BACKUP_PASS: &str = "backup passphrase 2026";

/// The job `id` of `sys/backups` once it has ended; panics when it failed.
pub async fn backup_done(env: &Env, id: &str) -> wyrm_admin::control::backups::Job {
    eventually("backup done", 60, || async {
        let j = env.ctl.backups().get(id)?;
        assert_ne!(j.status.name(), "failed", "backup {id}: {}", j.error);
        (j.status.name() == "done").then_some(j)
    })
    .await
}

/// The file of the backup `id`, read in parts through `download_part`.
pub async fn download_backup(c: &WyrmClient, id: &str, part: u64) -> Vec<u8> {
    let node = format!("wy/{SITE}/sys/backups/{id}");
    let mut out = Vec::new();
    loop {
        let args = args_map(&[
            ("offset", Value::UInt(out.len() as u64)),
            ("length", Value::UInt(part)),
        ]);
        let Some(Value::Map(m)) = c.invoke_one(&node, "download_part", args).await.unwrap() else {
            panic!("download_part: a map");
        };
        let Some(Value::Bytes(data)) = m.get("data") else {
            panic!("download_part: data");
        };
        out.extend_from_slice(data);
        if m.get("eof") == Some(&Value::Bool(true)) {
            return out;
        }
        assert!(!data.is_empty(), "a part without data before the end");
    }
}

pub fn backup_id(v: Option<Value>) -> String {
    match v {
        Some(Value::Map(m)) => match m.get("id") {
            Some(Value::Str(id)) => id.clone(),
            other => panic!("id: {other:?}"),
        },
        other => panic!("create: {other:?}"),
    }
}

pub fn names(list: &[&str]) -> Value {
    Value::Array(list.iter().map(|s| Value::from(*s)).collect())
}

/// `(success, message)` of an install action's answer.
pub fn install_outcome(v: Option<Value>) -> (bool, String) {
    let Some(Value::Map(m)) = v else {
        panic!("result map: {v:?}")
    };
    let msg = match m.get("message") {
        Some(Value::Str(s)) => s.clone(),
        other => panic!("message: {other:?}"),
    };
    (m.get("success") == Some(&Value::Bool(true)), msg)
}

/// Upload `bytes` to the broker of `c` in parts of `part`; the upload id.
pub async fn upload_backup(c: &WyrmClient, bytes: &[u8], part: usize) -> String {
    let backups = format!("wy/{SITE}/sys/backups");
    let begin = args_map(&[("size", Value::UInt(bytes.len() as u64))]);
    let Some(Value::Map(m)) = c
        .invoke_one(&backups, "restore_begin", begin)
        .await
        .unwrap()
    else {
        panic!("restore_begin: a map");
    };
    let Some(Value::Str(upload)) = m.get("upload").cloned() else {
        panic!("restore_begin: upload");
    };
    let mut offset = 0;
    for chunk in bytes.chunks(part) {
        let args = args_map(&[
            ("upload", upload.clone().into()),
            ("offset", Value::UInt(offset)),
            ("data", Value::Bytes(chunk.to_vec())),
        ]);
        c.invoke_one(&backups, "restore_part", args).await.unwrap();
        offset += chunk.len() as u64;
    }
    upload
}

/// Waits until the link `u1` has its connection `c2`.
pub async fn upd_c2(env: &Env, what: &str) {
    let node = format!("wy/{SITE}/downstream/u1/c2/status");
    eventually(what, 40, || async {
        let c = client_now(env).await?;
        c.meta(&node).await.ok()
    })
    .await;
}

/// A process package `name` whose entry is the shell script `body` (after
/// `#!/bin/sh`), with `extra` fields in its manifest (`state`, `reads_state`).
pub fn script_package(name: &str, version: &str, body: &str, extra: serde_json::Value) -> Vec<u8> {
    use std::io::Write;
    use zip::write::SimpleFileOptions;
    let mut manifest = serde_json::json!({
        "name": name,
        "version": version,
        "wyrm_link": wyrm_link_sdk::LINK_PROTOCOL,
        "kind": "process",
        "entries": { wyrm_admin::packages::platform(): "bin/run" },
    });
    if let (Some(m), Some(e)) = (manifest.as_object_mut(), extra.as_object()) {
        m.extend(e.clone());
    }
    let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let opt = SimpleFileOptions::default();
    w.start_file(wyrm_admin::packages::MANIFEST, opt).unwrap();
    w.write_all(manifest.to_string().as_bytes()).unwrap();
    w.start_file("bin/run", opt.unix_permissions(0o644))
        .unwrap();
    w.write_all(format!("#!/bin/sh\n{body}\n").as_bytes())
        .unwrap();
    w.finish().unwrap().into_inner()
}

/// The package `updpkg` of the update tests: `wyrmd link mockdev` as a
/// process, so its link keeps runtime edits in its private `framework.tree`.
pub fn upd_good(version: &str, extra: serde_json::Value) -> Vec<u8> {
    let body = format!("exec \"{}\" link mockdev", env!("CARGO_BIN_EXE_wyrmd"));
    script_package("updpkg", version, &body, extra)
}

/// An install or update action answered `{success, message}`, retried while
/// the router is being rebuilt.
pub async fn upd_call(
    env: &Env,
    key: &str,
    action: &str,
    args: Vec<(&str, Value)>,
) -> (bool, String) {
    let args = Value::Map(args.into_iter().map(|(k, v)| (k.to_owned(), v)).collect());
    let v = eventually(&format!("{action} on {key}"), 60, || {
        let args = args.clone();
        async move {
            let c = client_now(env).await?.with_timeout(Duration::from_secs(60));
            match c.invoke_one(key, action, args).await {
                Ok(v) => Some(v),
                // an error of the admin itself is the answer; anything else
                // is the router between two builds
                Err(e)
                    if matches!(
                        status_of(&e),
                        Some(wyrm_core::Status::InvalidParameter | wyrm_core::Status::NotFound)
                    ) =>
                {
                    panic!("{action}: {e}")
                }
                Err(_) => None,
            }
        }
    })
    .await;
    let Some(Value::Map(m)) = v else {
        panic!("{action}: result map: {v:?}")
    };
    let msg = match m.get("message") {
        Some(Value::Str(s)) => s.clone(),
        other => panic!("{action}: message: {other:?}"),
    };
    (m.get("success") == Some(&Value::Bool(true)), msg)
}

/// `updpkg` 1.0.0 installed as link `u1`, with a connection `c2` added at
/// runtime (kept in the link's private data).
pub async fn upd_setup(env: &Env) {
    let links = format!("wy/{SITE}/sys/links");
    let (ok, msg) = upd_call(
        env,
        &links,
        "install_zip",
        vec![
            ("name", Value::from("u1")),
            (
                "zip",
                Value::Bytes(upd_good("1.0.0", serde_json::json!({}))),
            ),
        ],
    )
    .await;
    assert!(ok, "{msg}");
    let root = format!("wy/{SITE}/downstream/u1");
    eventually("u1 answers", 40, || async {
        let c = client_now(env).await?;
        c.meta(&root).await.ok()
    })
    .await;
    let args = Value::Map(BTreeMap::from([("name".to_owned(), Value::from("c2"))]));
    invoke_retry(env, &root, "add_connection", args).await;
    upd_c2(env, "c2 is declared").await;
}
