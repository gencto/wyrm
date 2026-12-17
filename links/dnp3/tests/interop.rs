//! The `dnp3` master against another implementation's outstation: an
//! opendnp3 3.1 outstation (`tool/dnp3-interop/outstation.cpp`), run only
//! when `DNP3_INTEROP_OUTSTATION` names its binary (`cargo test -p
//! wyrm-link-dnp3 --test interop -- --ignored`; build steps in
//! `tool/dnp3-interop/README.md`). The outstation listens on loopback as
//! address 1024 for master 1, takes value changes on stdin and prints the
//! commands it operates. `DNP3_INTEROP_MASTER` names an opendnp3 master
//! (`tool/dnp3-interop/master.cpp`) that reads the link's outstation side
//! (`tcp_server`) and prints what it gets.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    reason = "test code: a failed step fails the test and prints what the outstation logged"
)]

use rcgen::{BasicConstraints, CertificateParams, DnType, IsCa, Issuer, KeyPair};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use wyrm_core::{Perm, Status, Value};
use wyrm_link_dnp3::Dnp3;
use wyrm_link_sdk::driver::Tree;
use wyrm_link_sdk::TestHarness;

type H = TestHarness<Dnp3>;

fn map(kv: &[(&str, Value)]) -> Value {
    Value::Map(
        kv.iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
    )
}

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

/// What the last outstation started printed, for a failed wait.
static LOG: Mutex<Option<Arc<Mutex<Vec<String>>>>> = Mutex::new(None);

/// The opendnp3 outstation: its stdin and what it printed.
struct Outstation {
    child: Child,
    stdin: ChildStdin,
    out: Arc<Mutex<Vec<String>>>,
}

impl Outstation {
    /// `at` = the port it listens on, or `dial:<port>` to dial in to a
    /// master that listens there.
    fn start(at: &str, tls: &[&str]) -> Option<Outstation> {
        Self::run("DNP3_INTEROP_OUTSTATION", at, tls)
    }

    /// The program `env` names (an outstation or a master) with `at` and
    /// `rest` as its arguments.
    fn run(env: &str, at: &str, rest: &[&str]) -> Option<Outstation> {
        let bin = std::env::var(env).ok()?;
        let mut child = Command::new(bin)
            .arg(at)
            .args(rest)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();
        let out = Arc::new(Mutex::new(Vec::new()));
        let o = out.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                o.lock().unwrap().push(line);
            }
        });
        *LOG.lock().unwrap() = Some(out.clone());
        Some(Outstation { child, stdin, out })
    }

    fn send(&mut self, line: &str) {
        writeln!(self.stdin, "{line}").unwrap();
        self.stdin.flush().unwrap();
    }

    fn printed(&self, what: &str) -> bool {
        self.out.lock().unwrap().iter().any(|l| l.contains(what))
    }
}

impl Drop for Outstation {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn pt(ty: &str, index: u64, extra: &[(&str, Value)]) -> Value {
    let mut kv = vec![
        ("type", Value::from(ty)),
        ("index", Value::UInt(index)),
        ("poll_s", Value::Float(0.1)),
    ];
    kv.extend_from_slice(extra);
    map(&kv)
}

fn points() -> Value {
    let w = ("writable", Value::Bool(true));
    map(&[
        ("bi_0", pt("binary_input", 0, &[])),
        ("ai_0", pt("analog_input", 0, &[])),
        ("cnt_0", pt("counter", 0, &[])),
        ("fcnt_0", pt("frozen_counter", 0, &[])),
        ("bo_0", pt("binary_output", 0, std::slice::from_ref(&w))),
        (
            "ao_0",
            pt("analog_output", 0, &[w, ("ao_variation", "float32".into())]),
        ),
    ])
}

fn client(port: u16, extra: &[(&str, Value)]) -> Tree {
    let mut c = vec![
        ("kind", Value::from("tcp_client")),
        ("host", Value::from("127.0.0.1")),
        ("port", Value::UInt(port.into())),
        ("timeout_ms", Value::UInt(2000)),
        (
            "devices",
            map(&[(
                "d1",
                map(&[
                    ("outstation_address", Value::UInt(1024)),
                    ("event_s", Value::Float(1.0)),
                    ("time_sync", "lan".into()),
                    ("points", points()),
                ]),
            )]),
        ),
    ];
    c.extend_from_slice(extra);
    Tree(map(&[("connections", map(&[("c1", map(&c))]))]))
}

fn val(h: &H, p: &str) -> Option<Value> {
    h.ctx().last(p).map(|s| s.v)
}

async fn wait(what: &str, mut f: impl FnMut() -> bool) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    while !f() {
        if tokio::time::Instant::now() >= deadline {
            if let Some(out) = LOG.lock().unwrap().as_ref() {
                for l in out.lock().unwrap().iter() {
                    println!("outstation: {l}");
                }
            }
            panic!("timeout: {what}");
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

fn status(a: &wyrm_core::Attachment) -> Option<Status> {
    match a.status? {
        wyrm_core::status::StatusCode::Known(s) => Some(s),
        _ => None,
    }
}

async fn act(
    h: &H,
    action: &str,
    args: Value,
    perm: Perm,
) -> (Option<Status>, Option<Value>, String) {
    let mut r = h.invoke("c1/d1", action, args, Some(h.ptok(perm))).await;
    let r = r.remove(0);
    let msg = r.att.err.clone().unwrap_or_default();
    (status(&r.att), r.value(), msg)
}

/// Reads, events with their times, commands, freezes, time sync and the
/// book against opendnp3.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs DNP3_INTEROP_OUTSTATION (an opendnp3 build)"]
async fn the_master_works_with_an_opendnp3_outstation() {
    let port = free_port();
    let Some(mut os) = Outstation::start(&port.to_string(), &[]) else {
        panic!("set DNP3_INTEROP_OUTSTATION");
    };
    wait("outstation ready", || os.printed("READY")).await;
    let h = H::start(client(port, &[])).await;
    wait("ai_0", || val(&h, "c1/d1/ai_0") == Some(Value::Float(0.0))).await;
    for p in ["bi_0", "cnt_0", "fcnt_0", "bo_0", "ao_0"] {
        wait(p, || val(&h, &format!("c1/d1/{p}")).is_some()).await;
    }
    // a burst of events, each at its own time
    let sub = h
        .session()
        .declare_subscriber(h.key("c1/d1/ai_0", "~val"))
        .await
        .unwrap();
    // after the value read above, before now
    tokio::time::sleep(Duration::from_millis(200)).await;
    let base = wyrm_core::clock::now_ms() - 100;
    for (i, v) in [1, 2, 3].into_iter().enumerate() {
        let t = base + 10 * u64::try_from(i).unwrap();
        os.send(&format!("ai 0 {v} {t}"));
    }
    let mut seen = Vec::new();
    while !seen.iter().any(|(v, _)| *v == Value::Float(3.0)) {
        let s = tokio::time::timeout(Duration::from_secs(20), sub.recv_async())
            .await
            .expect("samples")
            .unwrap();
        let v: wyrm_core::Sample = wyrm_core::codec::from_slice(&s.payload().to_bytes()).unwrap();
        if v.v != Value::Float(0.0) {
            seen.push((v.v, v.t));
        }
    }
    assert_eq!(
        seen,
        vec![
            (Value::Float(1.0), base * 1000),
            (Value::Float(2.0), (base + 10) * 1000),
            (Value::Float(3.0), (base + 20) * 1000),
        ]
    );
    // a binary event
    os.send(&format!("bi 0 1 {}", wyrm_core::clock::now_ms()));
    wait("bi_0", || val(&h, "c1/d1/bi_0") == Some(Value::Bool(true))).await;
    // commands, select before operate
    let a = h.set("c1/d1/bo_0", true, Some(h.ptok(Perm::Write))).await;
    assert_eq!(status(&a), Some(Status::Ok), "{:?}", a.err);
    wait("crob operated", || os.printed("OPERATE crob 0 1")).await;
    wait("bo_0", || val(&h, "c1/d1/bo_0") == Some(Value::Bool(true))).await;
    let a = h.set("c1/d1/ao_0", 12.5, Some(h.ptok(Perm::Write))).await;
    assert_eq!(status(&a), Some(Status::Ok), "{:?}", a.err);
    wait("ao operated", || os.printed("OPERATE ao 0 12.5")).await;
    wait("ao_0", || val(&h, "c1/d1/ao_0") == Some(Value::Float(12.5))).await;
    // freeze
    os.send("cnt 0 42");
    wait("cnt_0", || val(&h, "c1/d1/cnt_0") == Some(Value::UInt(42))).await;
    let (st, _, msg) = act(&h, "freeze", map(&[]), Perm::Write).await;
    assert_eq!(st, Some(Status::Ok), "freeze: {msg}");
    wait("fcnt_0", || {
        val(&h, "c1/d1/fcnt_0") == Some(Value::UInt(42))
    })
    .await;
    let (st, _, msg) = act(&h, "freeze_and_clear", map(&[]), Perm::Config).await;
    assert_eq!(st, Some(Status::Ok), "freeze_and_clear: {msg}");
    wait("cnt_0 cleared", || {
        val(&h, "c1/d1/cnt_0") == Some(Value::UInt(0))
    })
    .await;
    // the rest of the device actions
    for (action, perm) in [
        ("integrity_poll", Perm::Read),
        ("time_sync", Perm::Write),
        ("read_register_book", Perm::Read),
        ("enable_unsolicited", Perm::Write),
        ("disable_unsolicited", Perm::Write),
    ] {
        let (st, v, msg) = act(&h, action, map(&[]), perm).await;
        assert_eq!(st, Some(Status::Ok), "{action}: {msg}");
        if action != "read_register_book" {
            println!("{action}: {v:?}");
        }
    }
    // opendnp3 3.x has no group 0 device attributes: the refusal must come
    // back as the outstation's own answer, not as a timeout
    let (st, _, msg) = act(&h, "read_attributes", map(&[]), Perm::Read).await;
    assert!(
        st == Some(Status::Ok) || msg.contains("OBJECT_UNKNOWN"),
        "read_attributes: {st:?} {msg}"
    );
    let (st, _, msg) = act(
        &h,
        "freeze_at_time",
        map(&[("interval_s", Value::UInt(900))]),
        Perm::Write,
    )
    .await;
    println!("freeze_at_time: {st:?} {msg}");
    h.stop().await;
}

struct Ca {
    pem: String,
    issuer: Issuer<'static, KeyPair>,
}

fn new_ca() -> Ca {
    let key = KeyPair::generate().unwrap();
    let mut p = CertificateParams::new(Vec::<String>::new()).unwrap();
    p.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    // OpenSSL takes a leaf whose subject equals its issuer for self-signed:
    // every certificate here gets a name of its own
    p.distinguished_name
        .push(DnType::CommonName, "dnp3 interop ca");
    let cert = p.self_signed(&key).unwrap();
    Ca {
        pem: cert.pem(),
        issuer: Issuer::new(p, key),
    }
}

fn leaf(ca: &Ca, name: &str) -> (String, String) {
    let key = KeyPair::generate().unwrap();
    let mut p = CertificateParams::new(vec![name.to_owned()]).unwrap();
    p.distinguished_name.push(DnType::CommonName, name);
    let cert = p.signed_by(&key, &ca.issuer).unwrap();
    (cert.pem(), key.serialize_pem())
}

/// DNP3 over mutual TLS with opendnp3 (OpenSSL) as the outstation.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs DNP3_INTEROP_OUTSTATION (an opendnp3 build with DNP3_TLS)"]
async fn tls_with_an_opendnp3_outstation() {
    let ca = new_ca();
    let dir = std::env::temp_dir().join(format!("dnp3-interop-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (cert, key) = leaf(&ca, "outstation.test");
    let paths = ["ca.pem", "cert.pem", "key.pem"].map(|n| dir.join(n));
    for (p, text) in paths.iter().zip([&ca.pem, &cert, &key]) {
        std::fs::write(p, text).unwrap();
    }
    let args: Vec<&str> = paths.iter().map(|p| p.to_str().unwrap()).collect();
    let port = free_port();
    let Some(os) = Outstation::start(&port.to_string(), &args) else {
        panic!("set DNP3_INTEROP_OUTSTATION");
    };
    wait("outstation ready", || os.printed("READY")).await;
    let (mcert, mkey) = leaf(&ca, "master.test");
    let h = H::start(client(
        port,
        &[
            ("tls", Value::Bool(true)),
            ("ca_pem", Value::from(ca.pem.as_str())),
            ("server_name", Value::from("outstation.test")),
            ("cert_pem", Value::from(mcert.as_str())),
            ("key_pem", Value::from(mkey.as_str())),
        ],
    ))
    .await;
    wait("ai_0 over TLS", || {
        val(&h, "c1/d1/ai_0") == Some(Value::Float(0.0))
    })
    .await;
    h.stop().await;
    drop(os);
    let _ = std::fs::remove_dir_all(&dir);
}

/// An opendnp3 outstation that dials in to a `tcp_listener` becomes a
/// device by itself, and its book makes points.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs DNP3_INTEROP_OUTSTATION (an opendnp3 build)"]
async fn an_opendnp3_outstation_dials_in() {
    let port = free_port();
    let tree = Tree(map(&[(
        "connections",
        map(&[(
            "c1",
            map(&[
                ("kind", "tcp_listener".into()),
                ("listen_port", Value::UInt(port.into())),
                ("timeout_ms", Value::UInt(2000)),
                ("allowed_peers", "127.0.0.0/8".into()),
            ]),
        )]),
    )]));
    let h = H::start(tree).await;
    let Some(mut os) = Outstation::start(&format!("dial:{port}"), &[]) else {
        panic!("set DNP3_INTEROP_OUTSTATION");
    };
    wait("outstation ready", || os.printed("READY")).await;
    let mut added = false;
    for _ in 0..200 {
        if h.meta("c1/outstation_1024").await.1.is_some() {
            added = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(added, "outstation_1024 never added");
    let mut r = h
        .invoke(
            "c1/outstation_1024",
            "create_from_book",
            map(&[("select", "ai_3".into())]),
            Some(h.ptok(Perm::Config)),
        )
        .await;
    let r = r.remove(0);
    assert_eq!(status(&r.att), Some(Status::Ok), "{:?}", r.att.err);
    os.send(&format!("ai 3 7.25 {}", wyrm_core::clock::now_ms()));
    wait("ai_3", || {
        val(&h, "c1/outstation_1024/book/ai_3") == Some(Value::Float(7.25))
    })
    .await;
    h.stop().await;
}

/// The outstation side (`tcp_server`) read and commanded by an opendnp3
/// master: static values, events, select/operate, a freeze, refusals.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs DNP3_INTEROP_MASTER (an opendnp3 build)"]
async fn an_opendnp3_master_reads_and_commands_the_outstation_side() {
    let port = free_port();
    let by_master = ("writable_by_master", Value::Bool(true));
    let float = ("ao_variation", Value::from("float32"));
    let pts = map(&[
        ("bi_0", pt("binary_input", 0, &[])),
        ("dbi_0", pt("double_bit_input", 0, &[])),
        ("cnt_0", pt("counter", 0, &[])),
        ("fcnt_0", pt("frozen_counter", 0, &[])),
        ("ai_0", pt("analog_input", 0, std::slice::from_ref(&float))),
        ("ai_1", pt("analog_input", 1, &[])),
        (
            "bo_0",
            pt("binary_output", 0, std::slice::from_ref(&by_master)),
        ),
        ("bo_1", pt("binary_output", 1, &[])),
        ("ao_0", pt("analog_output", 0, &[by_master, float])),
    ]);
    let tree = Tree(map(&[(
        "connections",
        map(&[(
            "srv",
            map(&[
                ("kind", "tcp_server".into()),
                ("listen_port", Value::UInt(port.into())),
                (
                    "devices",
                    map(&[(
                        "o1",
                        map(&[("outstation_address", Value::UInt(1024)), ("points", pts)]),
                    )]),
                ),
            ]),
        )]),
    )]));
    let h = H::start(tree).await;
    let w = || Some(h.ptok(Perm::Write));
    for (p, v) in [
        ("bi_0", Value::Bool(true)),
        ("dbi_0", Value::UInt(2)),
        ("cnt_0", Value::UInt(42)),
        ("ai_0", Value::Float(21.5)),
        ("ai_1", Value::Float(-7.0)),
        ("bo_1", Value::Bool(false)),
    ] {
        let a = h.set(&format!("srv/o1/{p}"), v, w()).await;
        assert_eq!(status(&a), Some(Status::Ok), "{p}: {:?}", a.err);
    }
    let Some(mut m) = Outstation::run("DNP3_INTEROP_MASTER", &port.to_string(), &[]) else {
        panic!("set DNP3_INTEROP_MASTER");
    };
    // the startup integrity poll: values and their flags (opendnp3 keeps
    // the state bits of binaries in them: 129 = ONLINE + state)
    for line in [
        "VAL bi 0 1 129 ",
        "VAL dbi 0 2 129 ",
        "VAL cnt 0 42 1 ",
        "VAL ai 0 21.5 1 ",
        "VAL ai 1 -7 1 ",
        "VAL bo 1 0 1 ",
    ] {
        wait(line, || m.printed(line)).await;
    }
    // never set: RESTART, not ONLINE
    wait("ao 0 not valid", || m.printed("VAL ao 0 0 2 ")).await;
    // a change: an event (unsolicited once the master enabled it)
    let a = h.set("srv/o1/ai_0", 30.25, w()).await;
    assert_eq!(status(&a), Some(Status::Ok));
    wait("ai 0 event", || m.printed("VAL ai 0 30.25 1 ")).await;
    // commands
    m.send("crob 0 1");
    wait("crob done", || m.printed("CMD SUCCESS SUCCESS")).await;
    wait("bo_0 in the tree", || {
        val(&h, "srv/o1/bo_0") == Some(Value::Bool(true))
    })
    .await;
    m.send("ao 0 12.5");
    wait("ao in the tree", || {
        val(&h, "srv/o1/ao_0") == Some(Value::Float(12.5))
    })
    .await;
    wait("ao event", || m.printed("VAL ao 0 12.5 1 ")).await;
    m.send("direct_ao 0 4");
    wait("direct ao", || {
        val(&h, "srv/o1/ao_0") == Some(Value::Float(4.0))
    })
    .await;
    m.send("crob 1 1");
    wait("crob 1 refused", || m.printed("NOT_SUPPORTED")).await;
    assert_eq!(val(&h, "srv/o1/bo_1"), Some(Value::Bool(false)));
    // a freeze
    m.send("freeze");
    wait("freeze", || m.printed("TASK freeze SUCCESS")).await;
    wait("fcnt_0", || {
        val(&h, "srv/o1/fcnt_0") == Some(Value::UInt(42))
    })
    .await;
    m.send("integrity");
    wait("fcnt 0", || m.printed("VAL fcnt 0 42 1 ")).await;
    // not done: a restart
    m.send("restart");
    wait("restart refused", || {
        m.out
            .lock()
            .unwrap()
            .iter()
            .any(|l| l.starts_with("TASK restart") && !l.ends_with("SUCCESS"))
    })
    .await;
    m.send("quit");
    h.stop().await;
}

/// The outstation side over mutual TLS, read by an opendnp3 master
/// (OpenSSL client).
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs DNP3_INTEROP_MASTER (an opendnp3 build with DNP3_TLS)"]
async fn an_opendnp3_master_reads_the_outstation_side_over_tls() {
    let ca = new_ca();
    let dir = std::env::temp_dir().join(format!("dnp3-interop-m-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (cert, key) = leaf(&ca, "master.test");
    let paths = ["ca.pem", "cert.pem", "key.pem"].map(|n| dir.join(n));
    for (p, text) in paths.iter().zip([&ca.pem, &cert, &key]) {
        std::fs::write(p, text).unwrap();
    }
    let args: Vec<&str> = paths.iter().map(|p| p.to_str().unwrap()).collect();
    let (scert, skey) = leaf(&ca, "outstation.test");
    let port = free_port();
    let tree = Tree(map(&[(
        "connections",
        map(&[(
            "srv",
            map(&[
                ("kind", "tcp_server".into()),
                ("listen_port", Value::UInt(port.into())),
                ("tls", Value::Bool(true)),
                ("cert_pem", Value::from(scert.as_str())),
                ("key_pem", Value::from(skey.as_str())),
                ("client_ca_pem", Value::from(ca.pem.as_str())),
                (
                    "devices",
                    map(&[(
                        "o1",
                        map(&[
                            ("outstation_address", Value::UInt(1024)),
                            ("points", map(&[("ai_0", pt("analog_input", 0, &[]))])),
                        ]),
                    )]),
                ),
            ]),
        )]),
    )]));
    let h = H::start(tree).await;
    let a = h.set("srv/o1/ai_0", 21.0, Some(h.ptok(Perm::Write))).await;
    assert_eq!(status(&a), Some(Status::Ok), "{:?}", a.err);
    let Some(m) = Outstation::run("DNP3_INTEROP_MASTER", &port.to_string(), &args) else {
        panic!("set DNP3_INTEROP_MASTER");
    };
    wait("ai 0 over TLS", || m.printed("VAL ai 0 21 1 ")).await;
    h.stop().await;
    let _ = std::fs::remove_dir_all(&dir);
}
