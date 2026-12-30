//! The `app` driver (ADR 0023): a WASM component on the portable runtime behaves as the same app
//! compiled into the host, survives traps, fuel, memory and time limits, and takes a hot swap.
//!
//! The test app (`tests/app_fixture/src/echo.rs`) is built here for wasm32-unknown-unknown and
//! turned into a component with `wit-component`; the tests skip when the target is missing.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::print_stdout,
    reason = "test code: a failed step fails the test"
)]

#[path = "app_fixture/src/echo.rs"]
mod echo;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use ed25519_dalek::SigningKey;
use wyrm_core::status::StatusCode;
use wyrm_core::{Attachment, NodeMeta, Perm, Quality, Status, Value};
use wyrm_link_portable::{Portable, PortableConfig};
use wyrm_link_sdk::harness::{TestHarness, SITE, TEST_KEY_SEED};
use wyrm_link_sdk::params::FromParams;
use wyrm_link_sdk::runtime::{self, LinkConfig};
use wyrm_link_sdk::{Caller, Link, LinkCtx, Secret};
use wyrm_wasm_host::{component_world, ComponentWorld};

const STORE_KEY: [u8; 32] = [9; 32];

type Native = Portable<echo::Echo>;
type Wasm = wyrm_link_wasm::App;

// ---------- the component ----------

fn wasm32_installed() -> bool {
    Command::new("rustc")
        .args([
            "--print",
            "target-libdir",
            "--target",
            "wasm32-unknown-unknown",
        ])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| PathBuf::from(String::from_utf8_lossy(&o.stdout).trim()))
        .is_some_and(|dir| dir.exists())
}

/// Builds the fixture app (with `features`) and makes it a component.
fn build_component(features: &str) -> Vec<u8> {
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let fixture = crate_dir.join("tests/app_fixture");
    // its own workspace: seed the lock file from the main one (same versions)
    std::fs::copy(
        crate_dir.join("../../Cargo.lock"),
        fixture.join("Cargo.lock"),
    )
    .expect("copy Cargo.lock");
    let target = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("app-fixture{features}"));
    let out = Command::new(env!("CARGO"))
        .args([
            "build",
            "--release",
            "--target",
            "wasm32-unknown-unknown",
            "--manifest-path",
        ])
        .arg(fixture.join("Cargo.toml"))
        .arg("--target-dir")
        .arg(&target)
        .args(["--features", features])
        .env_remove("RUSTFLAGS")
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .output()
        .expect("run cargo");
    assert!(
        out.status.success(),
        "fixture build failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let core = std::fs::read(
        target.join("wasm32-unknown-unknown/release/wyrm_link_wasm_app_fixture.wasm"),
    )
    .expect("fixture wasm");
    wit_component::ComponentEncoder::default()
        .module(&core)
        .expect("component type")
        .validate(true)
        .encode()
        .expect("componentize")
}

/// The app as a component, and its "new code" (feature `v2`, which also declares `v2`).
struct Built {
    v1: Vec<u8>,
    v2: Vec<u8>,
    root: PathBuf,
}

/// The component store of this process with the app (v1) as packages `echo`, `swap` and `idle`
/// (each hot start test replaces its own). `None` (and a SKIP line) without the wasm32 target.
fn built(test: &str) -> Option<&'static Built> {
    static BUILT: OnceLock<Option<Built>> = OnceLock::new();
    let built = BUILT.get_or_init(|| {
        if !wasm32_installed() {
            return None;
        }
        let (v1, v2) = (build_component(""), build_component("v2"));
        let root = std::env::temp_dir().join(format!("wyrm-wasm-app-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        for p in ["echo", "swap", "idle"] {
            std::fs::write(root.join(format!("{p}.wasm")), &v1).unwrap();
        }
        wyrm_link_wasm::set_component_root(root.clone());
        Some(Built { v1, v2, root })
    });
    if built.is_none() {
        eprintln!(
            "SKIP {test}: target wasm32-unknown-unknown is not installed \
             (rustup target add wasm32-unknown-unknown)"
        );
    }
    built.as_ref()
}

fn component(test: &str) -> Option<&'static [u8]> {
    built(test).map(|b| b.v1.as_slice())
}

// ---------- harness helpers ----------

fn data_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "wyrm-wasm-app-{name}-{}-{}",
        std::process::id(),
        wyrm_link_sdk::now_us()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// The link params: the package and whatever the scenario adds. The native engine has no use for
/// `component`; the host keys never reach the app.
fn config(package: &str, params: &[(&str, Value)]) -> PortableConfig {
    let mut m: BTreeMap<String, Value> = params
        .iter()
        .map(|(k, v)| ((*k).to_owned(), v.clone()))
        .collect();
    m.insert("component".into(), Value::Str(package.into()));
    PortableConfig::from_params(&Value::Map(m)).expect("config")
}

async fn start<L: Link<Config = PortableConfig>>(
    cfg: PortableConfig,
    dir: &Path,
    grants: Vec<(String, Perm)>,
) -> TestHarness<L> {
    let dir = dir.to_path_buf();
    TestHarness::<L>::start_with(cfg, move |c| {
        c.data_dir = Some(dir);
        c.secrets
            .insert(".store_key", Secret::new(STORE_KEY.to_vec()));
        c.secrets
            .insert(".requester_key", Secret::new(TEST_KEY_SEED.to_vec()));
        c.grants = grants;
    })
    .await
}

fn status(a: &Attachment) -> Status {
    match a.status.expect("status present") {
        StatusCode::Known(s) => s,
        other => panic!("unexpected status {other:?}"),
    }
}

fn root_attr<L: Link>(h: &TestHarness<L>, name: &str) -> Option<Value> {
    h.ctx().meta("").and_then(|m| m.attr_value(name).cloned())
}

fn last<L: Link>(h: &TestHarness<L>, path: &str) -> Option<Value> {
    h.ctx().last(path).map(|s| s.v)
}

fn num<L: Link>(h: &TestHarness<L>, path: &str) -> Option<f64> {
    last(h, path).and_then(|v| v.as_f64())
}

/// Polls `f` every 20 ms until it holds or `within` passes.
async fn eventually(within: Duration, mut f: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + within;
    while Instant::now() < end {
        if f() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    f()
}

fn str_v(s: &str) -> Value {
    Value::Str(s.into())
}

fn empty() -> Value {
    Value::Map(BTreeMap::new())
}

async fn invoke<L: Link>(h: &TestHarness<L>, action: &str, args: Value) -> (Status, Option<Value>) {
    let r = h.invoke("", action, args, Some(h.ptok(Perm::Write))).await;
    assert_eq!(r.len(), 1, "{action}");
    (status(&r[0].att), r[0].value())
}

// ---------- the four scenarios of the native engine (wyrm-link-portable tests/native.rs) ----------

/// What a scenario observed: compared between the engines line by line.
type Transcript = Vec<String>;

async fn tree_set_invoke_timer<L: Link<Config = PortableConfig>>() -> Transcript {
    let mut t = Vec::new();
    let dir = data_dir("tree");
    let h = start::<L>(config("echo", &[]), &dir, Vec::new()).await;

    let (_, root) = h.meta("").await;
    let root = root.expect("root meta");
    let mut children = root.children.clone().unwrap_or_default();
    children.sort();
    t.push(format!("children {children:?}"));
    let mut actions: Vec<_> = root
        .actions
        .clone()
        .unwrap_or_default()
        .into_keys()
        .collect();
    actions.sort();
    t.push(format!("actions {actions:?}"));
    t.push(format!("status {:?}", root_attr(&h, "status")));

    let att = h.set("n", 5i64, Some(h.ptok(Perm::Write))).await;
    t.push(format!("set n=5 {:?}", status(&att)));
    t.push(format!("n {:?}", num(&h, "n")));
    t.push(format!("ping {:?}", invoke(&h, "ping", empty()).await));
    let ticked = eventually(Duration::from_millis(500), || num(&h, "ticks") == Some(1.0)).await;
    t.push(format!("ticks after 500 ms {ticked}"));
    h.stop().await;
    let _ = std::fs::remove_dir_all(&dir);
    t
}

async fn store_survives_restart_and_quota_holds<L: Link<Config = PortableConfig>>() -> Transcript {
    let mut t = Vec::new();
    let dir = data_dir("store");
    let h = start::<L>(config("echo", &[]), &dir, Vec::new()).await;
    let att = h.set("n", 7i64, Some(h.ptok(Perm::Write))).await;
    t.push(format!("set n=7 {:?}", status(&att)));
    h.stop().await;

    let h = start::<L>(config("echo", &[]), &dir, Vec::new()).await;
    t.push(format!("n after restart {:?}", num(&h, "n")));
    t.push(format!("starts {:?}", num(&h, "starts")));
    t.push(format!("stopped {:?}", num(&h, "stopped")));
    h.stop().await;

    let full = data_dir("store-full");
    let h = start::<L>(
        config("echo", &[("store_mb", Value::UInt(0))]),
        &full,
        Vec::new(),
    )
    .await;
    let att = h.set("n", 7i64, Some(h.ptok(Perm::Write))).await;
    t.push(format!("set n=7 without room {:?}", status(&att)));
    t.push(format!("status {:?}", root_attr(&h, "status")));
    h.stop().await;
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&full);
    t
}

async fn fault_restarts_with_backoff_and_sweeps<L: Link<Config = PortableConfig>>() -> Transcript {
    let mut t = Vec::new();
    let dir = data_dir("panic");
    let h = start::<L>(
        config("echo", &[("extra", Value::Bool(true))]),
        &dir,
        Vec::new(),
    )
    .await;
    t.push(format!("extra {}", h.ctx().has_node("extra")));
    let att = h.set("n", 7i64, Some(h.ptok(Perm::Write))).await;
    t.push(format!("set n=7 {:?}", status(&att)));

    let att = h.set("n", -1i64, Some(h.ptok(Perm::Write))).await;
    t.push(format!("set n=-1 {:?}", status(&att)));
    let restarting = eventually(Duration::from_millis(500), || {
        root_attr(&h, "status") == Some(str_v("restarting"))
    })
    .await;
    t.push(format!("restarting {restarting}"));
    t.push(format!(
        "error shown {}",
        matches!(root_attr(&h, "error"), Some(Value::Str(e)) if !e.is_empty())
    ));
    t.push(format!("n quality {:?}", h.ctx().last("n").map(|s| s.q)));
    let running = eventually(Duration::from_secs(3), || {
        root_attr(&h, "status") == Some(str_v("running"))
    })
    .await;
    t.push(format!("running again {running}"));
    let n = h.ctx().last("n");
    t.push(format!("n {:?}", n.map(|s| (s.v.as_f64(), s.q))));
    t.push(format!("extra kept for now {}", h.ctx().has_node("extra")));
    let swept = eventually(Duration::from_secs(12), || !h.ctx().has_node("extra")).await;
    t.push(format!("extra swept {swept}"));
    t.push(format!("n kept {}", h.ctx().has_node("n")));
    h.stop().await;
    let _ = std::fs::remove_dir_all(&dir);
    t
}

/// A link that records what is written to its point `p`, which reads 42.
struct Sink {
    got: Arc<Mutex<Vec<Value>>>,
}

impl Link for Sink {
    const NAME: &'static str = "sink";
    const VERSION: &'static str = "0.1.0";
    type Config = Arc<Mutex<Vec<Value>>>;

    async fn start(got: Self::Config, ctx: LinkCtx) -> wyrm_link_sdk::Result<Self> {
        ctx.declare_node(
            "p",
            NodeMeta::number().writable(wyrm_core::meta::Writable::Write),
        )
        .await?;
        ctx.update("p", 42u64, Quality::Good, wyrm_link_sdk::now_us())
            .await?;
        Ok(Sink { got })
    }

    async fn on_set(
        &mut self,
        _path: &str,
        value: Value,
        _who: &Caller,
    ) -> wyrm_link_sdk::Result<()> {
        self.got.lock().unwrap().push(value);
        Ok(())
    }
}

async fn requests_outside_grants_are_refused<L: Link<Config = PortableConfig>>() -> Transcript {
    let mut t = Vec::new();
    let dir = data_dir("grants");
    let mock = format!("wy/{SITE}/downstream/mock");
    let h = start::<L>(
        config("echo", &[]),
        &dir,
        vec![(format!("{mock}/**"), Perm::Write)],
    )
    .await;

    let got = Arc::new(Mutex::new(Vec::new()));
    let mut lcfg = LinkConfig::new(SITE, "mock");
    lcfg.admin_keys = vec![SigningKey::from_bytes(&TEST_KEY_SEED).verifying_key()];
    lcfg.answer_val = true;
    let sink = runtime::spawn::<Sink>(h.session().clone(), lcfg, got.clone())
        .await
        .expect("sink");

    let call = |op: &str, key: &str| {
        let mut m = BTreeMap::new();
        m.insert("op".to_owned(), str_v(op));
        m.insert("key".to_owned(), str_v(key));
        m.insert("value".to_owned(), Value::UInt(1));
        Value::Map(m)
    };

    let (s, _) = invoke(&h, "call", call("set", &format!("{mock}/p"))).await;
    t.push(format!("set inside {s:?}"));
    let reached = eventually(Duration::from_secs(3), || {
        got.lock().unwrap().iter().any(|v| v.as_f64() == Some(1.0))
    })
    .await;
    t.push(format!("reached the mock {reached}"));
    let replied = eventually(Duration::from_secs(3), || {
        last(&h, "reply") == Some(str_v("ok"))
    })
    .await;
    t.push(format!("reply ok {replied}"));

    let (s, _) = invoke(&h, "call", call("subscribe", &format!("{mock}/p"))).await;
    t.push(format!("subscribe inside {s:?}"));
    let seen = eventually(Duration::from_secs(3), || num(&h, "seen") == Some(42.0)).await;
    t.push(format!("seen 42 {seen}"));

    for (op, key) in [
        ("set", format!("wy/{SITE}/downstream/other/p")),
        ("subscribe", format!("wy/{SITE}/downstream/other/p")),
        ("subscribe", "wy/x/downstream/mock/p".to_owned()),
    ] {
        let (s, _) = invoke(&h, "call", call(op, &key)).await;
        t.push(format!("{op} {key} {s:?}"));
    }
    t.push(format!("sets received {}", got.lock().unwrap().len()));

    sink.stop().await;
    h.stop().await;
    let _ = std::fs::remove_dir_all(&dir);
    t
}

async fn all_scenarios<L: Link<Config = PortableConfig>>() -> Vec<Transcript> {
    let (a, b, c, d) = tokio::join!(
        tree_set_invoke_timer::<L>(),
        store_survives_restart_and_quota_holds::<L>(),
        fault_restarts_with_backoff_and_sweeps::<L>(),
        requests_outside_grants_are_refused::<L>(),
    );
    vec![a, b, c, d]
}

#[tokio::test(flavor = "multi_thread")]
async fn same_scenario_as_native() {
    if component("same_scenario_as_native").is_none() {
        return;
    }
    let (native, wasm) = tokio::join!(all_scenarios::<Native>(), all_scenarios::<Wasm>());
    // the native run is the reference: it must pass the Task 4 checks itself
    let expect: &[&[&str]] = &[
        &[
            r#"children ["n", "reply", "seen", "starts", "stopped", "ticks"]"#,
            r#"actions ["call", "grow", "ping", "random", "slow", "spin", "tls", "trap"]"#,
            r#"status Some(Str("running"))"#,
            "set n=5 Ok",
            "n Some(5.0)",
            r#"ping (Ok, Some(Str("pong")))"#,
            "ticks after 500 ms true",
        ],
        &[
            "set n=7 Ok",
            "n after restart Some(7.0)",
            "starts Some(2.0)",
            "stopped Some(1.0)",
            "set n=7 without room ResourceExhausted",
            r#"status Some(Str("running"))"#,
        ],
        &[
            "extra true",
            "set n=7 Ok",
            "set n=-1 InternalError",
            "restarting true",
            "error shown true",
            "n quality Some(Bad)",
            "running again true",
            "n Some((Some(7.0), Good))",
            "extra kept for now true",
            "extra swept true",
            "n kept true",
        ],
        &[
            "set inside Ok",
            "reached the mock true",
            "reply ok true",
            "subscribe inside Ok",
            "seen 42 true",
            &format!("set wy/{SITE}/downstream/other/p PermissionDenied"),
            &format!("subscribe wy/{SITE}/downstream/other/p PermissionDenied"),
            "subscribe wy/x/downstream/mock/p PermissionDenied",
            "sets received 1",
        ],
    ];
    for (i, want) in expect.iter().enumerate() {
        assert_eq!(native[i], *want, "native scenario {i}");
    }
    assert_eq!(wasm, native, "the WASM engine differs from the native one");
}

// ---------- TLS and random bytes (wyrm:app@0.3.0, ADR 0030) ----------

/// A TLS server on loopback whose certificate is for the IP `127.0.0.1` (a name would not reach
/// loopback by itself, ADR 0026): it answers each read in capitals. Returns its port and CA.
fn tls_server() -> (u16, String) {
    use std::io::{Read, Write};
    let ck = rcgen::generate_simple_self_signed(vec!["127.0.0.1".into()]).unwrap();
    let ca = ck.cert.pem();
    let key = rustls_pki_types::PrivateKeyDer::Pkcs8(ck.signing_key.serialize_der().into());
    let cfg = Arc::new(
        rustls::ServerConfig::builder_with_provider(Arc::new(
            rustls::crypto::ring::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![ck.cert.der().clone()], key)
        .unwrap(),
    );
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for sock in l.incoming().flatten() {
            let cfg = cfg.clone();
            std::thread::spawn(move || {
                let conn = rustls::ServerConnection::new(cfg).unwrap();
                let mut t = rustls::StreamOwned::new(conn, sock);
                let mut b = [0u8; 64];
                while let Ok(n) = t.read(&mut b) {
                    if n == 0 || t.write_all(&b[..n].to_ascii_uppercase()).is_err() {
                        break;
                    }
                    let _ = t.flush();
                }
            });
        }
    });
    (port, ca)
}

fn map(pairs: &[(&str, Value)]) -> Value {
    Value::Map(
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
    )
}

/// The app's `random` and `tls` actions through the host: the bytes, the bound on `n`, TLS by
/// `tls_connect` and by `tls_upgrade`, a CA that does not match, an address the `net` list does
/// not allow.
async fn tls_and_random<L: Link<Config = PortableConfig>>(port: u16, ca: &str) -> Transcript {
    let mut t = Vec::new();
    let dir = data_dir("tls");
    let net = ("net", Value::Str(format!("127.0.0.1:{port}")));
    let h = start::<L>(config("echo", &[net]), &dir, Vec::new()).await;
    let random = |n: u64| map(&[("n", Value::UInt(n))]);
    let (s, a) = invoke(&h, "random", random(16)).await;
    let (_, b) = invoke(&h, "random", random(16)).await;
    let len = |v: &Option<Value>| match v {
        Some(Value::Bytes(b)) => b.len(),
        _ => 0,
    };
    t.push(format!("random {s:?} {} bytes, differ {}", len(&a), a != b));
    let (s, _) = invoke(&h, "random", random(1025)).await;
    t.push(format!("random 1025 {s:?}"));
    let tls = |upgrade: bool, port: u16, ca: &str| {
        map(&[
            ("host", Value::Str("127.0.0.1".into())),
            ("port", Value::UInt(port.into())),
            ("ca", Value::Str(ca.into())),
            ("upgrade", Value::Bool(upgrade)),
        ])
    };
    for upgrade in [false, true] {
        let r = invoke(&h, "tls", tls(upgrade, port, ca)).await;
        t.push(format!("tls upgrade={upgrade} {r:?}"));
    }
    let (_, other) = tls_server();
    let (s, _) = invoke(&h, "tls", tls(false, port, &other)).await;
    t.push(format!("tls other CA {s:?}"));
    let (s, _) = invoke(&h, "tls", tls(false, port.wrapping_add(1), ca)).await;
    t.push(format!("tls outside net {s:?}"));
    let (s, _) = invoke(&h, "tls", tls(true, port.wrapping_add(1), ca)).await;
    t.push(format!("upgrade outside net {s:?}"));
    h.stop().await;
    let _ = std::fs::remove_dir_all(&dir);
    t
}

/// ADR 0030: a component of `wyrm:app@0.3.0` gets TLS and random bytes from the same services
/// as the native engine, with the same `net` allowlist and bounds.
#[tokio::test(flavor = "multi_thread")]
async fn tls_and_random_as_native() {
    if component("tls_and_random_as_native").is_none() {
        return;
    }
    let (port, ca) = tls_server();
    let (native, wasm) = tokio::join!(
        tls_and_random::<Native>(port, &ca),
        tls_and_random::<Wasm>(port, &ca)
    );
    let want = [
        "random Ok 16 bytes, differ true".to_owned(),
        "random 1025 InvalidParameter".to_owned(),
        r#"tls upgrade=false (Ok, Some(Str("HELLO")))"#.to_owned(),
        r#"tls upgrade=true (Ok, Some(Str("HELLO")))"#.to_owned(),
        "tls other CA Disconnected".to_owned(),
        "tls outside net PermissionDenied".to_owned(),
        "upgrade outside net PermissionDenied".to_owned(),
    ];
    assert_eq!(native, want, "native");
    assert_eq!(wasm, native, "the WASM engine differs from the native one");
}

// ---------- datagrams, serial ports, readiness, checks (wyrm:app@0.4.0, ADR 0086) ----------

/// Answers each datagram in capitals.
fn udp_server() -> u16 {
    let s = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let port = s.local_addr().unwrap().port();
    std::thread::spawn(move || {
        let mut b = [0u8; 64];
        while let Ok((n, from)) = s.recv_from(&mut b) {
            let _ = s.send_to(&b[..n].to_ascii_uppercase(), from);
        }
    });
    port
}

/// A serial device that answers each read in capitals, and what opens its port.
fn serial_device() -> wyrm_link_portable::io::SerialOpener {
    use serialport::SerialPort;
    use std::io::{Read, Write};
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap();
    let (mut far, near) = serialport::TTYPort::pair().unwrap();
    let name = near.name().unwrap();
    far.set_timeout(Duration::from_secs(30)).unwrap();
    std::thread::spawn(move || {
        let mut b = [0u8; 64];
        while let Ok(n) = far.read(&mut b) {
            if n == 0 || far.write_all(&b[..n].to_ascii_uppercase()).is_err() {
                break;
            }
        }
    });
    // held open: the device does not see an end when the link closes its side
    let near = Mutex::new(near);
    wyrm_link_portable::io::SerialOpener::new(move |_path, s| {
        let _held = &near;
        let b = wyrm_link_portable::io::builder(&name, s);
        // a pseudo-terminal of macOS takes no speed
        let b = if cfg!(target_os = "macos") {
            b.baud_rate(0)
        } else {
            b
        };
        serialport::TTYPort::open(&b)
            .map_err(|e| wyrm_link_api::AppError::new(Status::Disconnected, e.to_string()))
    })
}

async fn datagrams_and_serial<L: Link<Config = PortableConfig>>(port: u16) -> Transcript {
    let mut t = Vec::new();
    let dir = data_dir("io");
    let params = [
        ("io", Value::Bool(true)),
        ("net", Value::Str(format!("udp:127.0.0.1:{port}"))),
        ("serial", Value::Str("bus=/dev/ttyUSB0".into())),
    ];
    let mut cfg = config("echo", &params);
    cfg.serial_opener = serial_device();
    let h = start::<L>(cfg, &dir, Vec::new()).await;
    let to = |p: u16| map(&[("port", Value::UInt(p.into()))]);

    t.push(format!("udp {:?}", invoke(&h, "udp", to(port)).await));
    let (s, _) = invoke(&h, "udp", to(port.wrapping_add(1))).await;
    t.push(format!("udp outside net {s:?}"));
    t.push(format!("ask {:?}", invoke(&h, "ask", empty()).await));
    let (s, _) = invoke(&h, "other", empty()).await;
    t.push(format!("other port {s:?}"));
    let (s, _) = invoke(&h, "watch", to(port)).await;
    t.push(format!("watch {s:?}"));
    let heard = eventually(
        Duration::from_secs(3),
        || matches!(last(&h, "log"), Some(Value::Str(l)) if l.contains("ready")),
    )
    .await;
    t.push(format!("heard {heard}"));
    t.push(format!("log {:?}", last(&h, "log")));

    // a check gets no network and changes nothing
    for (action, args) in [("udp", to(port)), ("watch", to(port))] {
        let key = format!("{}?check", h.key("", &format!("~act/{action}")));
        let att = Attachment {
            ptok: Some(h.ptok(Perm::Write)),
            ..Attachment::default()
        };
        let args = wyrm_core::codec::to_vec(&args).unwrap();
        let r = h.query(&key, Some(args), att).await;
        t.push(format!("check {action} {:?}", status(&r[0].att)));
    }
    tokio::time::sleep(Duration::from_millis(100)).await;
    t.push(format!("log {:?}", last(&h, "log")));
    h.stop().await;
    let _ = std::fs::remove_dir_all(&dir);
    t
}

#[tokio::test(flavor = "multi_thread")]
async fn datagrams_and_serial_as_native() {
    if component("datagrams_and_serial_as_native").is_none() {
        return;
    }
    let port = udp_server();
    let (native, wasm) = tokio::join!(
        datagrams_and_serial::<Native>(port),
        datagrams_and_serial::<Wasm>(port)
    );
    let log = r#"log Some(Str("ports: bus\nwatching\nready: HELLO from 127.0.0.1"))"#;
    let want = [
        r#"udp (Ok, Some(Str("HELLO")))"#,
        "udp outside net PermissionDenied",
        r#"ask (Ok, Some(Str("ASK")))"#,
        "other port PermissionDenied",
        "watch Ok",
        "heard true",
        log,
        "check udp NotSupported",
        "check watch Ok",
        log,
    ];
    assert_eq!(native, want, "native");
    assert_eq!(wasm, native, "the WASM engine differs from the native one");
}

/// The install reads the imports of a component: an app that does not say it uses serial ports or
/// UDP must not import them, also when its code could call them.
#[test]
fn a_component_imports_only_what_its_app_uses() {
    use wyrm_wasm_host::{component_imports, Import};
    let Some(b) = built("a_component_imports_only_what_its_app_uses") else {
        return;
    };
    let io = |c: &[u8]| {
        let all = component_imports(c).unwrap();
        (
            all.contains(&Import::IoUdp),
            all.contains(&Import::IoSerial),
        )
    };
    assert_eq!(io(&b.v1), (true, true));
    assert_eq!(io(&b.v2), (false, false));
}

// ---------- faults ----------

/// One fault: the action that causes it and a word the root `error` shows.
async fn fault_and_back(action: &'static str, words: &[&str]) {
    let dir = data_dir(action);
    // a short call: the endless loop ends on time or fuel within 300 ms
    let h = start::<Wasm>(
        config("echo", &[("call_ms", Value::UInt(300))]),
        &dir,
        Vec::new(),
    )
    .await;
    assert_eq!(root_attr(&h, "status"), Some(str_v("running")), "{action}");
    let att = h.set("n", 3i64, Some(h.ptok(Perm::Write))).await;
    assert_eq!(status(&att), Status::Ok, "{action}: {:?}", att.err);

    let t = Instant::now();
    let (s, _) = invoke(&h, action, empty()).await;
    assert_eq!(s, Status::InternalError, "{action}");
    assert!(
        t.elapsed() < Duration::from_secs(2),
        "{action} took {:?}",
        t.elapsed()
    );
    assert!(
        eventually(Duration::from_millis(500), || root_attr(&h, "status")
            == Some(str_v("restarting")))
        .await,
        "{action}: status {:?}",
        root_attr(&h, "status")
    );
    let error = match root_attr(&h, "error") {
        Some(Value::Str(e)) => e,
        other => panic!("{action}: error {other:?}"),
    };
    assert!(
        words.iter().any(|w| error.contains(w)),
        "{action}: error {error:?}, expected one of {words:?}"
    );
    // the broker side answers while the instance is gone
    let (att, meta) = h.meta("").await;
    assert_eq!(status(&att), Status::Ok, "{action}");
    assert!(meta.is_some());
    assert!(
        eventually(Duration::from_secs(3), || root_attr(&h, "status")
            == Some(str_v("running")))
        .await,
        "{action}: status {:?}",
        root_attr(&h, "status")
    );
    // a new instance: it took `n` from the store and answers again
    assert_eq!(num(&h, "n"), Some(3.0), "{action}");
    assert_eq!(num(&h, "starts"), Some(2.0), "{action}");
    let att = h.set("n", 4i64, Some(h.ptok(Perm::Write))).await;
    assert_eq!(status(&att), Status::Ok, "{action}: {:?}", att.err);
    h.stop().await;
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn trap_fuel_memory_time_restart() {
    if component("trap_fuel_memory_time_restart").is_none() {
        return;
    }
    tokio::join!(
        fault_and_back("trap", &["trap", "unreachable"]),
        fault_and_back("spin", &["fuel", "time"]),
        fault_and_back("grow", &["memory"]),
    );
}

// ---------- hot swap ----------

/// The gate of the fixture's slow calls (param `gate`): a slow call connects here when it runs
/// and returns when its stream gets one byte. No sleep decides what is in flight.
struct Gate(tokio::net::TcpListener);

impl Gate {
    async fn new() -> Self {
        Self(
            tokio::net::TcpListener::bind("127.0.0.1:0")
                .await
                .expect("bind the gate"),
        )
    }

    fn port(&self) -> u16 {
        self.0.local_addr().unwrap().port()
    }

    /// The next slow call is running: it connected. It runs until [`Gate::release`].
    async fn entered(&self) -> tokio::net::TcpStream {
        tokio::time::timeout(Duration::from_secs(30), self.0.accept())
            .await
            .expect("no slow call reached the gate in 30 s")
            .expect("accept")
            .0
    }

    async fn release(mut s: tokio::net::TcpStream) {
        use tokio::io::AsyncWriteExt;
        s.write_all(&[1]).await.expect("release the slow call");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn hot_swap_keeps_store_and_fails_inflight() {
    if component("hot_swap_keeps_store_and_fails_inflight").is_none() {
        return;
    }
    let dir = data_dir("swap");
    let gate = Gate::new().await;
    let port = gate.port();
    let params = [
        ("gate", Value::UInt(port.into())),
        ("net", Value::Str(format!("127.0.0.1:{port}"))),
        // the gate waits inside the call: room for a loaded machine
        ("call_ms", Value::UInt(10_000)),
    ];
    let h = start::<Wasm>(config("swap", &params), &dir, Vec::new()).await;
    let att = h.set("n", 7i64, Some(h.ptok(Perm::Write))).await;
    assert_eq!(status(&att), Status::Ok, "{:?}", att.err);
    assert_eq!(num(&h, "starts"), Some(1.0));

    let h = Arc::new(h);

    // a `set` cut off by the swap: `busy`, and its store write never lands
    let slow_set = {
        let h = h.clone();
        tokio::spawn(async move { h.set("n", -2i64, Some(h.ptok(Perm::Write))).await })
    };
    // the set runs in the old instance: the swap comes while it is in flight
    let call = gate.entered().await;
    let swapped = tokio::task::spawn_blocking(|| wyrm_link_wasm::app::reload_component("swap"))
        .await
        .unwrap()
        .expect("reload");
    assert_eq!(swapped.len(), 1);
    Gate::release(call).await;
    let att = slow_set.await.unwrap();
    assert_eq!(status(&att), Status::Busy, "{:?}", att.err);
    assert!(
        eventually(Duration::from_secs(10), || num(&h, "starts") == Some(2.0)).await,
        "starts {:?}",
        num(&h, "starts")
    );
    // the new `start` read `n` from the store: 9 would be the cut-off write
    assert_eq!(num(&h, "n"), Some(7.0));
    // the old instance ran its `stop` (it counts in the store) before the new one started
    assert_eq!(num(&h, "stopped"), Some(1.0));

    // an `invoke` cut off the same way
    let slow = {
        let h = h.clone();
        tokio::spawn(async move { invoke(&h, "slow", empty()).await })
    };
    let call = gate.entered().await;
    let swapped = tokio::task::spawn_blocking(|| wyrm_link_wasm::app::reload_component("swap"))
        .await
        .unwrap()
        .expect("reload");
    assert_eq!(swapped.len(), 1);
    Gate::release(call).await;
    let (s, v) = slow.await.unwrap();
    assert_eq!(s, Status::Busy, "the cut off invoke answered {v:?}");

    // the new instance started on the same store
    assert!(
        eventually(Duration::from_secs(10), || num(&h, "starts") == Some(3.0)).await,
        "starts {:?}",
        num(&h, "starts")
    );
    assert_eq!(root_attr(&h, "status"), Some(str_v("running")));
    assert_eq!(num(&h, "n"), Some(7.0));
    assert_eq!(num(&h, "stopped"), Some(2.0));
    let att = h.set("n", 8i64, Some(h.ptok(Perm::Write))).await;
    assert_eq!(status(&att), Status::Ok, "{:?}", att.err);
    assert_eq!(num(&h, "n"), Some(8.0));
    let slow = {
        let h = h.clone();
        tokio::spawn(async move { invoke(&h, "slow", empty()).await })
    };
    Gate::release(gate.entered().await).await;
    let (s, v) = slow.await.unwrap();
    assert_eq!((s, v), (Status::Ok, Some(str_v("slow"))));

    let Ok(h) = Arc::try_unwrap(h) else {
        panic!("harness still shared")
    };
    h.stop().await;
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_idle_link_starts_the_new_code_after_stop() {
    let Some(b) = built("an_idle_link_starts_the_new_code_after_stop") else {
        return;
    };
    let dir = data_dir("idle");
    let h = start::<Wasm>(config("idle", &[]), &dir, Vec::new()).await;
    assert_eq!(num(&h, "starts"), Some(1.0));
    assert_eq!(num(&h, "stopped"), Some(0.0));
    assert!(!h.ctx().has_node("v2"));

    // the new build, and no event at all after the swap
    std::fs::write(b.root.join("idle.wasm"), &b.v2).unwrap();
    let swapped = tokio::task::spawn_blocking(|| wyrm_link_wasm::app::reload_component("idle"))
        .await
        .unwrap()
        .expect("reload");
    assert_eq!(swapped.len(), 1);
    let t = Instant::now();
    assert!(
        eventually(Duration::from_secs(1), || h.ctx().has_node("v2")).await,
        "the new code did not start within 1 s"
    );
    eprintln!("new code running after {:?}", t.elapsed());
    // the old `stop` wrote `stopped` to the store, the new `start` read it
    assert_eq!(num(&h, "stopped"), Some(1.0));
    assert_eq!(num(&h, "starts"), Some(2.0));
    assert_eq!(root_attr(&h, "status"), Some(str_v("running")));
    let att = h.set("n", 5i64, Some(h.ptok(Perm::Write))).await;
    assert_eq!(status(&att), Status::Ok, "{:?}", att.err);
    h.stop().await;
    let _ = std::fs::remove_dir_all(&dir);
}

/// An answer over the budget is an error of the call. Values over the budget of their event fail
/// the event as too many commands do: none is published and the app starts again.
#[tokio::test(flavor = "multi_thread")]
async fn what_an_app_sends_is_decoded_within_a_budget() {
    let test = "what_an_app_sends_is_decoded_within_a_budget";
    if component(test).is_none() {
        return;
    }
    let dir = data_dir("maps");
    let cfg = config("echo", &[("maps", Value::Bool(true))]);
    let h = start::<Wasm>(cfg, &dir, Vec::new()).await;
    let maps = |n: u64, publish| map(&[("n", Value::UInt(n)), ("publish", Value::Bool(publish))]);
    // each call has a budget of its own
    for _ in 0..3 {
        let (s, v) = invoke(&h, "maps", maps(25_000, false)).await;
        assert_eq!(s, Status::Ok);
        assert!(matches!(v, Some(Value::Array(a)) if a.len() == 25_000));
    }
    let (s, _) = invoke(&h, "maps", maps(55_000, false)).await;
    assert_eq!(s, Status::InvalidMessage);
    // the app runs on: one of its answers was refused
    let (s, _) = invoke(&h, "maps", maps(20_000, true)).await;
    assert_eq!(s, Status::Ok);
    // the two values of one call share its budget, and one alone would fit
    let (s, _) = invoke(&h, "maps", maps(30_000, true)).await;
    assert_eq!(s, Status::ResourceExhausted);
    let mut back = Status::Busy;
    for _ in 0..100 {
        (back, _) = invoke(&h, "maps", maps(1, true)).await;
        if back == Status::Ok {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(back, Status::Ok);
    h.stop().await;
}

// ---------- world detection ----------

#[test]
fn an_app_component_is_told_by_its_exports() {
    let Some(c) = component("an_app_component_is_told_by_its_exports") else {
        return;
    };
    assert_eq!(component_world(c).unwrap(), ComponentWorld::App);
    // built by wyrm-link-guest: the newest world (ADR 0086)
    assert_eq!(wyrm_wasm_host::app_version(c).unwrap(), "0.4.0");
    assert_eq!(
        wyrm_link_wasm::package_world("echo"),
        Some(ComponentWorld::App)
    );
    assert_eq!(wyrm_link_wasm::package_world("missing"), None);
}

/// `App::VALUES` is what the host hears from the component.
#[test]
fn a_component_says_how_many_values_it_takes() {
    use wyrm_link_api::buffer::{BufferHost, Counts, Limits};
    use wyrm_link_portable::{services::RuntimeServices, store::Store};
    let Some(bytes) = component("a_component_says_how_many_values_it_takes") else {
        return;
    };
    let art = wyrm_wasm_host::Host::new().unwrap().load(bytes).unwrap();
    let mut r = wyrm_wasm_host::AppRunner::new(
        wyrm_wasm_host::Slot::new(art),
        wyrm_wasm_host::Limits::app(16, 2_000),
    );
    assert_eq!(r.max_values(), 1, "before the start");
    let services = RuntimeServices::new(
        std::sync::Arc::new(std::sync::Mutex::new(Store::none())),
        Vec::new(),
        Default::default(),
        Default::default(),
    );
    let mut host = BufferHost::new(
        Box::new(services),
        Limits::default(),
        Counts::default(),
        1,
        "wy/s".into(),
    );
    // an empty map
    let _ = r.start(&mut host, &[0xa0]).unwrap();
    assert_eq!(r.max_values(), 4);
}
