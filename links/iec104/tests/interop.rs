//! The `iec104` link against another implementation: lib60870-C 2.4
//! (`tool/iec104-interop/peer.c`), run only when `IEC104_INTEROP_PEER`
//! names its binary (`cargo test -p wyrm-link-iec104 --test interop --
//! --ignored`; build steps in `tool/iec104-interop/README.md`). The IEC 101
//! tests also need `socat` (or `IEC104_INTEROP_SOCAT`) for a pseudo
//! terminal. lib60870 is GPLv3: a test tool here, never a dependency.
//!
//! - our `tcp_client` → lib60870 CS104 server, plain and IEC 62351-3 TLS;
//! - lib60870 CS104 client → our `tcp_server`, plain and mutual TLS;
//! - our `serial_101` → lib60870 CS101 slave, unbalanced and balanced, on a
//!   pty bridged to TCP (`tcp://`) and on a pty pair (a real tty path).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    reason = "test code: a failed step fails the test and prints what the peer logged"
)]

use rcgen::{BasicConstraints, CertificateParams, IsCa, Issuer, KeyPair};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use wyrm_core::{Perm, Quality, Status, Value};
use wyrm_link_iec104::Iec104;
use wyrm_link_sdk::driver::Tree;
use wyrm_link_sdk::TestHarness;

type H = TestHarness<Iec104>;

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

/// A fresh directory for one test's files.
fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("iec104-interop-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// What the last peer started printed, for a failed wait.
static LOG: Mutex<Option<Arc<Mutex<Vec<String>>>>> = Mutex::new(None);

/// A lib60870 peer: its stdin and what it printed.
struct Peer {
    child: Child,
    stdin: ChildStdin,
    out: Arc<Mutex<Vec<String>>>,
}

impl Peer {
    fn start(args: &[&str]) -> Option<Peer> {
        let Ok(bin) = std::env::var("IEC104_INTEROP_PEER") else {
            println!("IEC104_INTEROP_PEER not set: skipped");
            return None;
        };
        let mut child = Command::new(bin)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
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
        Some(Peer { child, stdin, out })
    }

    fn send(&mut self, line: &str) {
        writeln!(self.stdin, "{line}").unwrap();
        self.stdin.flush().unwrap();
    }

    fn count(&self, what: &str) -> usize {
        self.out
            .lock()
            .unwrap()
            .iter()
            .filter(|l| l.contains(what))
            .count()
    }

    async fn printed(&self, what: &str) {
        wait(&format!("peer printed {what:?}"), || self.count(what) > 0).await;
    }
}

impl Drop for Peer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// A `socat` process, killed with the test.
struct Socat(Child);

impl Socat {
    /// `socat` between two addresses; `None` without one on the host.
    fn start(a: &str, b: &str) -> Option<Socat> {
        let bin = std::env::var("IEC104_INTEROP_SOCAT").unwrap_or_else(|_e| "socat".to_owned());
        match Command::new(bin)
            .args([a, b])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::inherit())
            .spawn()
        {
            Ok(c) => Some(Socat(c)),
            Err(e) => {
                println!("socat not started ({e}): skipped");
                None
            }
        }
    }
}

impl Drop for Socat {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

async fn appears(p: &Path) {
    wait(&format!("{} exists", p.display()), || p.exists()).await;
}

async fn wait(what: &str, mut f: impl FnMut() -> bool) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    while !f() {
        if tokio::time::Instant::now() >= deadline {
            if let Some(log) = LOG.lock().unwrap().as_ref() {
                for l in log.lock().unwrap().iter() {
                    println!("peer: {l}");
                }
            }
            panic!("timeout: {what}");
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

fn state(h: &H, base: &str) -> Option<String> {
    match h.ctx().last(&format!("{base}/status"))?.v {
        Value::UInt(i) => wyrm_link_sdk::driver::NodeState::NAMES
            .get(usize::try_from(i).unwrap())
            .map(|s| (*s).to_owned()),
        _ => None,
    }
}

fn val(h: &H, p: &str) -> Option<Value> {
    h.ctx().last(p).map(|s| s.v)
}

fn qual(h: &H, p: &str) -> Option<Quality> {
    h.ctx().last(p).map(|s| s.q)
}

fn float(h: &H, p: &str) -> Option<f64> {
    match val(h, p)? {
        Value::Float(f) => Some(f),
        _ => None,
    }
}

fn near(h: &H, p: &str, want: f64) -> bool {
    float(h, p).is_some_and(|f| (f - want).abs() < 1e-6)
}

fn status(a: &wyrm_core::Attachment) -> Option<Status> {
    match a.status? {
        wyrm_core::status::StatusCode::Known(s) => Some(s),
        _ => None,
    }
}

async fn set(h: &H, path: &str, v: impl Into<Value>) {
    let att = h.set(path, v, Some(h.ptok(Perm::Write))).await;
    assert_eq!(status(&att), Some(Status::Ok), "set {path}: {att:?}");
}

async fn act(h: &H, path: &str, action: &str, args: Value, perm: Perm) -> Option<Value> {
    let mut r = h.invoke(path, action, args, Some(h.ptok(perm))).await;
    assert_eq!(r.len(), 1, "{path} {action}: one reply");
    let r = r.remove(0);
    assert_eq!(
        status(&r.att),
        Some(Status::Ok),
        "{action}: {:?}",
        r.att.err
    );
    r.value()
}

fn pt(ty: &str, ioa: u64, extra: &[(&str, Value)]) -> Value {
    let mut kv = vec![
        ("type", Value::from(ty)),
        ("ioa", Value::UInt(ioa)),
        ("poll_s", Value::Float(0.1)),
    ];
    kv.extend_from_slice(extra);
    map(&kv)
}

const WRITABLE: (&str, Value) = ("writable", Value::Bool(true));

/// The points of the peer's station (`peer.c`), with its command points.
fn station_points() -> Value {
    let fb = |ioa: u64| ("feedback_ioa", Value::UInt(ioa));
    map(&[
        ("sp_1001", pt("single", 1001, &[])),
        ("dp_2001", pt("double", 2001, &[])),
        ("st_3001", pt("step", 3001, &[])),
        ("bo_3501", pt("bitstring", 3501, &[])),
        ("nva_4001", pt("normalized", 4001, &[])),
        (
            "sva_4101",
            pt("scaled", 4101, &[("scale", Value::Float(0.1))]),
        ),
        ("flt_4201", pt("float", 4201, &[])),
        ("it_5001", pt("integrated_total", 5001, &[])),
        ("flt_9999", pt("float", 9999, &[])),
        ("breaker", pt("single_command", 6001, &[WRITABLE, fb(1001)])),
        ("switch", pt("double_command", 6002, &[WRITABLE, fb(2001)])),
        (
            "sp_float",
            pt("setpoint_float", 6101, &[WRITABLE, fb(4201)]),
        ),
        ("sp_scaled", pt("setpoint_scaled", 6102, &[WRITABLE])),
    ])
}

fn station(extra: &[(&str, Value)]) -> Value {
    let mut kv = vec![
        ("common_address", Value::UInt(1)),
        ("ci_s", Value::Float(0.5)),
        ("points", station_points()),
    ];
    for (k, v) in extra {
        kv.retain(|(n, _)| n != k);
        kv.push((k, v.clone()));
    }
    map(&[("d1", map(&kv))])
}

/// Reads, spontaneous data, commands and actions of one station of the
/// peer, through `conn` (`c1`, an IEC 104 or IEC 101 connection).
async fn reads_and_commands(peer: &mut Peer, conn: &[(&'static str, Value)], d1: &[(&str, Value)]) {
    let mut c = conn.to_vec();
    c.push(("devices", station(d1)));
    let h = H::start(Tree(map(&[("connections", map(&[("c1", map(&c))]))]))).await;
    wait("d1 connected", || {
        state(&h, "c1/d1").as_deref() == Some("connected")
    })
    .await;
    // by interrogation
    wait("flt_4201", || near(&h, "c1/d1/flt_4201", 21.5)).await;
    assert_eq!(val(&h, "c1/d1/sp_1001"), Some(Value::Bool(true)));
    assert_eq!(val(&h, "c1/d1/dp_2001"), Some(Value::UInt(2)));
    assert_eq!(val(&h, "c1/d1/st_3001"), Some(Value::Int(-5)));
    assert_eq!(val(&h, "c1/d1/bo_3501"), Some(Value::UInt(0xA5)));
    assert!(
        near(&h, "c1/d1/nva_4001", 0.5),
        "{:?}",
        val(&h, "c1/d1/nva_4001")
    );
    assert!(
        near(&h, "c1/d1/sva_4101", 21.5),
        "{:?}",
        val(&h, "c1/d1/sva_4101")
    );
    // totals by the counter interrogation
    wait("it_5001", || {
        val(&h, "c1/d1/it_5001") == Some(Value::Int(1234))
    })
    .await;
    // an IOA the station never sends: bad, no invented value
    wait("flt_9999 bad", || {
        qual(&h, "c1/d1/flt_9999") == Some(Quality::Bad)
    })
    .await;
    // spontaneous data, plain and with a CP56 time tag
    peer.send("set 4201 30.25");
    wait("flt_4201 spontaneous", || near(&h, "c1/d1/flt_4201", 30.25)).await;
    peer.send("sett 4201 31.5 1700000000000");
    wait("flt_4201 time tagged", || near(&h, "c1/d1/flt_4201", 31.5)).await;
    peer.send("sett 1001 0 1700000000000");
    wait("sp_1001 time tagged", || {
        val(&h, "c1/d1/sp_1001") == Some(Value::Bool(false))
    })
    .await;
    // commands: select, then execute, then the feedback
    set(&h, "c1/d1/breaker", true).await;
    peer.printed("CMD C_SC_NA_1 ioa=6001 sel=1 v=1").await;
    peer.printed("CMD C_SC_NA_1 ioa=6001 sel=0 v=1").await;
    wait("sp_1001 by the command", || {
        val(&h, "c1/d1/sp_1001") == Some(Value::Bool(true))
    })
    .await;
    wait("breaker feedback", || {
        val(&h, "c1/d1/breaker") == Some(Value::Bool(true))
    })
    .await;
    set(&h, "c1/d1/switch", false).await;
    peer.printed("CMD C_DC_NA_1 ioa=6002 sel=0 v=1").await;
    wait("dp_2001 off", || {
        val(&h, "c1/d1/dp_2001") == Some(Value::UInt(1))
    })
    .await;
    set(&h, "c1/d1/sp_float", 42.5).await;
    peer.printed("CMD C_SE_NC_1 ioa=6101 sel=0 v=42.5").await;
    wait("flt_4201 by the set point", || {
        near(&h, "c1/d1/flt_4201", 42.5)
    })
    .await;
    wait("sp_float feedback", || near(&h, "c1/d1/sp_float", 42.5)).await;
    set(&h, "c1/d1/sp_scaled", 100.0).await;
    peer.printed("CMD C_SE_NB_1 ioa=6102 sel=0 v=100").await;
    wait("sva_4101 by the set point", || {
        near(&h, "c1/d1/sva_4101", 10.0)
    })
    .await;
    // device actions
    let v = act(
        &h,
        "c1/d1",
        "read_object",
        map(&[("ioa", Value::UInt(4101))]),
        Perm::Read,
    )
    .await
    .unwrap();
    assert!(format!("{v:?}").contains("M_ME_NB_1:4101"), "{v:?}");
    peer.printed("READ ioa=4101").await;
    act(&h, "c1/d1", "clock_sync", map(&[]), Perm::Write).await;
    peer.printed("SYNC ms=").await;
    let gis = peer.count("qoi=20");
    act(&h, "c1/d1", "general_interrogation", map(&[]), Perm::Write).await;
    wait("GI again", || peer.count("qoi=20") > gis).await;
    h.stop().await;
}

const TIMERS: [(&str, Value); 4] = [
    ("t1_s", Value::Float(2.0)),
    ("t2_s", Value::Float(0.5)),
    ("t3_s", Value::Float(1.0)),
    ("timeout_ms", Value::UInt(3000)),
];

fn tcp_client(port: u16, extra: &[(&'static str, Value)]) -> Vec<(&'static str, Value)> {
    let mut c = vec![
        ("kind", Value::from("tcp_client")),
        ("host", Value::from("127.0.0.1")),
        ("port", Value::UInt(port.into())),
    ];
    c.extend_from_slice(&TIMERS);
    c.extend_from_slice(extra);
    c
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs IEC104_INTEROP_PEER (tool/iec104-interop)"]
async fn our_client_reads_and_commands_a_lib60870_server() {
    let port = free_port();
    let Some(mut peer) = Peer::start(&["server", &port.to_string()]) else {
        return;
    };
    peer.printed("READY").await;
    reads_and_commands(&mut peer, &tcp_client(port, &[]), &[]).await;
    // the link closed its connection when it stopped
    peer.printed("CLOSED").await;
}

/// Redundancy group of edition 2 (`backup_hosts`) against a lib60870
/// server in its single redundancy group mode: `host` goes through a
/// `socat` relay that is then killed; the backup path takes over.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs IEC104_INTEROP_PEER and socat (tool/iec104-interop)"]
async fn our_redundancy_group_switches_over_on_a_lib60870_server() {
    let port = free_port();
    let Some(mut peer) = Peer::start(&["server", &port.to_string(), "--single-group"]) else {
        return;
    };
    peer.printed("READY").await;
    let relay = free_port();
    let Some(socat) = Socat::start(
        &format!("tcp-listen:{relay},bind=127.0.0.1,reuseaddr"),
        &format!("tcp:127.0.0.1:{port}"),
    ) else {
        return;
    };
    let mut c = tcp_client(relay, &[]);
    c.push((
        "backup_hosts",
        Value::from(format!("127.0.0.1:{port}").as_str()),
    ));
    c.push((
        "devices",
        map(&[(
            "d1",
            map(&[
                ("common_address", Value::UInt(1)),
                ("points", map(&[("flt_4201", pt("float", 4201, &[]))])),
            ]),
        )]),
    ));
    let h = H::start(Tree(map(&[("connections", map(&[("c1", map(&c))]))]))).await;
    wait("flt_4201", || near(&h, "c1/d1/flt_4201", 21.5)).await;
    // both paths open; the server saw one STARTDT
    wait("two connections", || peer.count("CONNECTED") >= 2).await;
    peer.send("set 4201 30.25");
    wait("spontaneous on host", || near(&h, "c1/d1/flt_4201", 30.25)).await;
    // the relay dies: the started path is gone
    drop(socat);
    wait(
        "a switchover",
        || matches!(val(&h, "c1/switchovers"), Some(Value::UInt(n)) if n >= 1),
    )
    .await;
    peer.send("set 4201 31.5");
    wait("spontaneous after the switchover", || {
        near(&h, "c1/d1/flt_4201", 31.5)
    })
    .await;
    assert_eq!(state(&h, "c1").as_deref(), Some("connected"));
    h.stop().await;
}

/// A CA, and the PEM files of its certificates for `names` in `dir`:
/// `<name>.pem`, `<name>.key`, `ca.pem`.
fn pki(dir: &Path, names: &[&str]) {
    let key = KeyPair::generate().unwrap();
    let mut p = CertificateParams::new(Vec::<String>::new()).unwrap();
    p.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    let cert = p.self_signed(&key).unwrap();
    std::fs::write(dir.join("ca.pem"), cert.pem()).unwrap();
    let issuer = Issuer::new(p, key);
    for name in names {
        let key = KeyPair::generate().unwrap();
        let cert = CertificateParams::new(vec![(*name).to_owned()])
            .unwrap()
            .signed_by(&key, &issuer)
            .unwrap();
        std::fs::write(dir.join(format!("{name}.pem")), cert.pem()).unwrap();
        std::fs::write(dir.join(format!("{name}.key")), key.serialize_pem()).unwrap();
    }
}

fn read(dir: &Path, f: &str) -> Value {
    Value::from(std::fs::read_to_string(dir.join(f)).unwrap().as_str())
}

fn arg(dir: &Path, f: &str) -> String {
    dir.join(f).to_str().unwrap().to_owned()
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs IEC104_INTEROP_PEER built with TLS (tool/iec104-interop)"]
async fn our_client_reads_a_lib60870_server_over_tls() {
    let dir = scratch("client-tls");
    pki(&dir, &["localhost", "scada"]);
    let port = free_port();
    let Some(mut peer) = Peer::start(&[
        "server",
        &port.to_string(),
        "--tls",
        &arg(&dir, "ca.pem"),
        &arg(&dir, "localhost.pem"),
        &arg(&dir, "localhost.key"),
    ]) else {
        return;
    };
    peer.printed("READY").await;
    let tls = [
        ("tls", Value::Bool(true)),
        ("ca_pem", read(&dir, "ca.pem")),
        ("server_name", Value::from("localhost")),
        ("cert_pem", read(&dir, "scada.pem")),
        ("key_pem", read(&dir, "scada.key")),
    ];
    reads_and_commands(&mut peer, &tcp_client(port, &tls), &[]).await;
}

/// Our `tcp_server` `s1` serving station 1, optionally over mutual TLS.
fn our_server(port: u16, tls: &[(&'static str, Value)]) -> Tree {
    let by_master = ("writable_by_master", Value::Bool(true));
    let points = map(&[
        ("alarm", pt("single", 1001, &[])),
        ("breaker", pt("double", 2001, &[])),
        ("tap", pt("step", 3001, &[])),
        ("load", pt("normalized", 4001, &[])),
        ("power", pt("scaled", 4101, &[("scale", Value::Float(0.1))])),
        ("temp", pt("float", 4201, &[])),
        ("energy", pt("integrated_total", 5001, &[])),
        ("never", pt("float", 4299, &[])),
        (
            "trip",
            pt("single_command", 6001, std::slice::from_ref(&by_master)),
        ),
        (
            "limit",
            pt("setpoint_float", 6101, std::slice::from_ref(&by_master)),
        ),
        ("locked", pt("single_command", 6003, &[])),
    ]);
    let mut s = vec![
        ("kind", Value::from("tcp_server")),
        ("listen_host", Value::from("127.0.0.1")),
        ("listen_port", Value::UInt(port.into())),
        (
            "devices",
            map(&[(
                "d1",
                map(&[("common_address", Value::UInt(1)), ("points", points)]),
            )]),
        ),
    ];
    s.extend_from_slice(&TIMERS);
    s.extend_from_slice(tls);
    Tree(map(&[("connections", map(&[("s1", map(&s))]))]))
}

/// A lib60870 client against our server: interrogation, counters, a
/// read, spontaneous data, a clock sync and commands.
async fn lib60870_client_session(h: &H, peer: &mut Peer) {
    peer.printed("STARTDT_CON").await;
    peer.send("gi 1");
    peer.printed("RX C_IC_NA_1 cot=10").await;
    let out = peer.out.lock().unwrap().clone();
    let has = |l: &str| out.iter().any(|o| o.contains(l));
    assert!(has("RX C_IC_NA_1 cot=7 neg=0"), "{out:#?}");
    assert!(
        has("RX M_SP_NA_1 cot=20 neg=0 ca=1 ioa=1001 v=1"),
        "{out:#?}"
    );
    assert!(
        has("RX M_DP_NA_1 cot=20 neg=0 ca=1 ioa=2001 v=2"),
        "{out:#?}"
    );
    assert!(
        has("RX M_ST_NA_1 cot=20 neg=0 ca=1 ioa=3001 v=-3"),
        "{out:#?}"
    );
    assert!(
        has("RX M_ME_NA_1 cot=20 neg=0 ca=1 ioa=4001 v=0.5"),
        "{out:#?}"
    );
    assert!(
        has("RX M_ME_NB_1 cot=20 neg=0 ca=1 ioa=4101 v=2150"),
        "{out:#?}"
    );
    assert!(
        has("RX M_ME_NC_1 cot=20 neg=0 ca=1 ioa=4201 v=21.5"),
        "{out:#?}"
    );
    // never set: left out; totals: not in a station interrogation
    assert!(!has("ioa=4299"), "{out:#?}");
    assert!(!has("cot=20 neg=0 ca=1 ioa=5001"), "{out:#?}");
    peer.send("ci 1");
    peer.printed("RX M_IT_NA_1 cot=37 neg=0 ca=1 ioa=5001 v=777")
        .await;
    peer.printed("RX C_CI_NA_1 cot=10").await;
    peer.send("read 1 4201");
    peer.printed("RX M_ME_NC_1 cot=5 neg=0 ca=1 ioa=4201 v=21.5")
        .await;
    peer.send("read 1 4299");
    peer.printed("RX C_RD_NA_1 cot=47 neg=1").await;
    // spontaneous
    set(h, "s1/d1/temp", 30.25).await;
    peer.printed("RX M_ME_NC_1 cot=3 neg=0 ca=1 ioa=4201 v=30.25")
        .await;
    peer.send("sync 1");
    peer.printed("RX C_CS_NA_1 cot=7 neg=0").await;
    // commands: select then execute; the tree takes the value
    peer.send("sc 1 6001 1 1");
    peer.printed("RX C_SC_NA_1 cot=7 neg=0 ca=1 ioa=6001 v=1")
        .await;
    peer.send("sc 1 6001 1 0");
    peer.printed("RX C_SC_NA_1 cot=10 neg=0 ca=1 ioa=6001 v=1")
        .await;
    wait("trip in the tree", || {
        val(h, "s1/d1/trip") == Some(Value::Bool(true))
    })
    .await;
    peer.send("sf 1 6101 12.5 0");
    peer.printed("RX C_SE_NC_1 cot=10 neg=0 ca=1 ioa=6101 v=12.5")
        .await;
    wait("limit in the tree", || near(h, "s1/d1/limit", 12.5)).await;
    // refused: not writable by a master, an IOA not served, another CA
    peer.send("sc 1 6003 1 0");
    peer.printed("RX C_SC_NA_1 cot=7 neg=1 ca=1 ioa=6003").await;
    peer.send("sc 1 6999 1 0");
    peer.printed("RX C_SC_NA_1 cot=47 neg=1 ca=1 ioa=6999")
        .await;
    peer.send("sc 2 6001 1 0");
    peer.printed("RX C_SC_NA_1 cot=46 neg=1 ca=2 ioa=6001")
        .await;
    peer.send("sf 1 6001 1 0");
    peer.printed("RX C_SE_NC_1 cot=44 neg=1 ca=1 ioa=6001")
        .await;
}

async fn serve_values(h: &H) {
    wait("s1 d1 connected", || {
        state(h, "s1/d1").as_deref() == Some("connected")
    })
    .await;
    set(h, "s1/d1/alarm", true).await;
    set(h, "s1/d1/breaker", 2u64).await;
    set(h, "s1/d1/tap", -3i64).await;
    set(h, "s1/d1/load", 0.5).await;
    set(h, "s1/d1/power", 215.0).await;
    set(h, "s1/d1/temp", 21.5).await;
    set(h, "s1/d1/energy", 777u64).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs IEC104_INTEROP_PEER (tool/iec104-interop)"]
async fn a_lib60870_client_reads_and_commands_our_server() {
    if std::env::var("IEC104_INTEROP_PEER").is_err() {
        println!("IEC104_INTEROP_PEER not set: skipped");
        return;
    }
    let port = free_port();
    let h = H::start(our_server(port, &[])).await;
    serve_values(&h).await;
    let mut peer = Peer::start(&["client", "127.0.0.1", &port.to_string()]).unwrap();
    lib60870_client_session(&h, &mut peer).await;
    peer.send("quit");
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs IEC104_INTEROP_PEER built with TLS (tool/iec104-interop)"]
async fn a_lib60870_client_reaches_our_server_over_mutual_tls() {
    if std::env::var("IEC104_INTEROP_PEER").is_err() {
        println!("IEC104_INTEROP_PEER not set: skipped");
        return;
    }
    let dir = scratch("server-tls");
    pki(&dir, &["localhost", "scada"]);
    let port = free_port();
    let tls = [
        ("tls", Value::Bool(true)),
        ("cert_pem", read(&dir, "localhost.pem")),
        ("key_pem", read(&dir, "localhost.key")),
        ("client_ca_pem", read(&dir, "ca.pem")),
    ];
    let h = H::start(our_server(port, &tls)).await;
    serve_values(&h).await;
    let mut peer = Peer::start(&[
        "client",
        "127.0.0.1",
        &port.to_string(),
        "--tls",
        &arg(&dir, "ca.pem"),
        &arg(&dir, "scada.pem"),
        &arg(&dir, "scada.key"),
    ])
    .unwrap();
    lib60870_client_session(&h, &mut peer).await;
    peer.send("quit");
    // a client of another CA is refused
    let other = scratch("server-tls-other");
    pki(&other, &["stranger"]);
    let stranger = Peer::start(&[
        "client",
        "127.0.0.1",
        &port.to_string(),
        "--tls",
        &arg(&dir, "ca.pem"),
        &arg(&other, "stranger.pem"),
        &arg(&other, "stranger.key"),
    ])
    .unwrap();
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(stranger.count("STARTDT_CON"), 0);
    assert_eq!(stranger.count("RX "), 0);
    h.stop().await;
}

/// `serial_101` params: the line at `serial_port` and its sizes.
fn line(serial_port: &str, extra: &[(&'static str, Value)]) -> Vec<(&'static str, Value)> {
    let mut c = vec![
        ("kind", Value::from("serial_101")),
        ("serial_port", Value::from(serial_port)),
        ("timeout_ms", Value::UInt(4000)),
        ("link_timeout_ms", Value::UInt(500)),
        ("poll_ms", Value::UInt(100)),
    ];
    for (k, v) in extra {
        c.retain(|(n, _)| n != k);
        c.push((k, v.clone()));
    }
    c
}

/// The peer's CS101 slave on a pty that `socat` bridges to a TCP port;
/// our line reaches it as `tcp://`.
async fn over_tcp(
    name: &str,
    slave: &[&str],
    extra: &[(&'static str, Value)],
    d1: &[(&str, Value)],
) {
    if std::env::var("IEC104_INTEROP_PEER").is_err() {
        println!("IEC104_INTEROP_PEER not set: skipped");
        return;
    }
    let dir = scratch(name);
    let tty = dir.join("tty");
    let port = free_port();
    let Some(_socat) = Socat::start(
        &format!("pty,raw,echo=0,link={}", tty.display()),
        &format!("tcp-listen:{port},bind=127.0.0.1,reuseaddr"),
    ) else {
        return;
    };
    appears(&tty).await;
    let mut args = vec!["slave101", tty.to_str().unwrap()];
    args.extend_from_slice(slave);
    let mut peer = Peer::start(&args).unwrap();
    peer.printed("READY").await;
    reads_and_commands(
        &mut peer,
        &line(&format!("tcp://127.0.0.1:{port}"), extra),
        d1,
    )
    .await;
    // lib60870's link layer saw ours as a working partner (balanced: its
    // own primary link to us, reset and kept alive by our answers)
    assert!(peer.count("LINK AVAILABLE") > 0);
    assert_eq!(peer.count("LINK ERROR"), 0);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs IEC104_INTEROP_PEER and socat (tool/iec104-interop)"]
async fn iec101_unbalanced_against_a_lib60870_slave() {
    // classic sizes: link address 1 octet, COT 1, CA 1, IOA 2
    over_tcp(
        "101-unbalanced",
        &["unbalanced", "1", "1", "1", "1", "2"],
        &[],
        &[("link_address", Value::UInt(1))],
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs IEC104_INTEROP_PEER and socat (tool/iec104-interop)"]
async fn iec101_unbalanced_with_wide_fields_against_a_lib60870_slave() {
    over_tcp(
        "101-wide",
        &["unbalanced", "772", "2", "2", "2", "3"],
        &[
            ("link_address_size", Value::UInt(2)),
            ("cot_size", Value::UInt(2)),
            ("ca_size", Value::UInt(2)),
            ("ioa_size", Value::UInt(3)),
        ],
        &[("link_address", Value::UInt(772))],
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs IEC104_INTEROP_PEER and socat (tool/iec104-interop)"]
async fn iec101_balanced_against_a_lib60870_slave() {
    over_tcp(
        "101-balanced",
        &["balanced", "1", "1", "1", "1", "2"],
        &[("link_mode", Value::from("balanced"))],
        &[("link_address", Value::UInt(1))],
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs IEC104_INTEROP_PEER and socat (tool/iec104-interop)"]
async fn iec101_balanced_with_two_link_addresses_and_wide_fields() {
    // the station is 0x0305; it sends its own frames to address 9 (ours)
    over_tcp(
        "101-balanced-wide",
        &[
            "balanced", "773", "2", "2", "2", "3", "--ca", "300", "--other", "9",
        ],
        &[
            ("link_mode", Value::from("balanced")),
            ("link_address_size", Value::UInt(2)),
            ("cot_size", Value::UInt(2)),
            ("ca_size", Value::UInt(2)),
            ("ioa_size", Value::UInt(3)),
        ],
        &[
            ("link_address", Value::UInt(773)),
            ("common_address", Value::UInt(300)),
        ],
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs IEC104_INTEROP_PEER and socat (tool/iec104-interop)"]
async fn iec101_on_a_tty_against_a_lib60870_slave() {
    if std::env::var("IEC104_INTEROP_PEER").is_err() {
        println!("IEC104_INTEROP_PEER not set: skipped");
        return;
    }
    // a pty pair: our side opens a real tty path (termios 9600 8E1)
    let dir = scratch("101-tty");
    let (a, b) = (dir.join("a"), dir.join("b"));
    let Some(_socat) = Socat::start(
        &format!("pty,raw,echo=0,link={}", a.display()),
        &format!("pty,raw,echo=0,link={}", b.display()),
    ) else {
        return;
    };
    appears(&a).await;
    appears(&b).await;
    let mut peer = Peer::start(&[
        "slave101",
        a.to_str().unwrap(),
        "unbalanced",
        "1",
        "1",
        "1",
        "1",
        "2",
    ])
    .unwrap();
    peer.printed("READY").await;
    reads_and_commands(
        &mut peer,
        &line(b.to_str().unwrap(), &[]),
        &[("link_address", Value::UInt(1))],
    )
    .await;
}
