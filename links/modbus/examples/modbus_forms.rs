//! What each form of the Modbus driver costs (ADR 0086, step 5): compiled into the broker, as a
//! process package, and as a WebAssembly component in the broker. One program runs all three
//! against the link's own simulator: Modbus TCP on loopback, and RTU on serial lines that are
//! pseudo-terminals, where a request and its answer take the time of their characters and the
//! answer comes in the pieces an adapter hands over.
//!
//! ```text
//! cargo build --release -p wyrm-link-modbus --lib --no-default-features --features wasm \
//!     --target wasm32-unknown-unknown
//! cargo run --release -p wyrm-link-modbus --example modbus_forms -- \
//!     --component target/wasm32-unknown-unknown/release/wyrm_link_modbus.wasm
//! ```
//!
//! It needs the two files and nothing else, so for a board copy them there and run
//! `./modbus_forms --component wyrm_link_modbus.wasm`. How to build it for a board is in ADR 0086.
//!
//! - `--secs <n>`: the length of a CPU window (20).
//! - `--runs <n>`: the runs of each case; the table has the median of each figure (3).
//! - `--only <word>`: only the cases whose name has the word.
//!
//! Every run has a host process, which stands for the broker: a Zenoh router that listens with
//! mTLS on loopback, as `wyrmd` does. The embedded driver and the component run in it. The process
//! form is one more process, which is started, connects and says `hello` as a package does; its
//! figures are the sum of both processes. The simulator is a process of its own that is not
//! counted. Each run prints one `PERF` line; the table comes last.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "a bench: a failed step ends it"
)]

use ed25519_dalek::{Signer, SigningKey};
use std::collections::{BTreeMap, HashSet};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use wyrm_bench::{Lat, Perf, Usage};
use wyrm_core::ptok::{Grant, PtokClaims, PTOK_VERSION};
use wyrm_core::{Attachment, Perm, Value};
use wyrm_link_api::serial::SerialPorts;
use wyrm_link_modbus::sim::{self, Pace};
use wyrm_link_modbus::Modbus;
use wyrm_link_portable::io::SerialOpener;
use wyrm_link_sdk::driver::Tree;
use wyrm_link_sdk::{FromParams, Link, LinkConfig, LinkHandle};
use wyrm_link_wasm::driver::DriverConfig;
use wyrm_link_wasm::DriverLink;
use wyrm_wasm_cache::{CodeCache, Limits};
use wyrm_wasm_host::NetPolicy;
use zenoh::Session;

wyrm_core::name_enum! {
    /// Where the driver runs.
    enum Form as "form" without codec {
        Embedded => "embedded",
        Process => "process",
        Component => "component",
        /// The component, its compiled code kept on disk by an earlier start (ADR 0086). The
        /// start cases only.
        Cached => "cached",
    }
}

wyrm_core::name_enum! {
    /// What a case measures.
    enum What as "case" without codec {
        /// CPU while the link polls and nobody follows its values.
        Cpu => "cpu",
        /// The same, and one subscriber in the broker follows every value.
        Watched => "cpu-watched",
        /// `read_registers` of a device: one request and its answer.
        Action => "action",
        /// Private memory at rest.
        Memory => "memory",
        /// From the start of the link to its first value.
        Start => "start",
    }
}

const SITE: &str = "bench";
/// Links, connections of each, devices of each, registers of each, poll period, and the line.
#[derive(Clone, Copy)]
struct Shape {
    links: usize,
    conns: usize,
    devices: usize,
    regs: usize,
    poll_ms: u32,
    /// Of a serial line (RTU); 0: Modbus TCP.
    baud: u32,
    /// The adapter hands over what came in this time; 0: each character.
    every_ms: u64,
}

/// Where a connection goes.
#[derive(Clone)]
enum Target {
    /// A port of loopback.
    Tcp(u16),
    /// The path that a person enters, and the pseudo-terminal behind it.
    Serial(String, String),
}

fn map(kv: Vec<(String, Value)>) -> Value {
    Value::Map(kv.into_iter().collect())
}

impl Shape {
    fn name(self) -> String {
        let line = match self.baud {
            0 => "tcp".to_owned(),
            baud => format!("{baud}Bd/{}ms", self.every_ms),
        };
        format!(
            "{}x{}x{}x{}@{}s,{line}",
            self.links,
            self.conns,
            self.devices,
            self.regs,
            self.poll_ms / 1000
        )
    }

    /// Polls and values a second, of all links.
    fn per_s(self) -> (f64, f64) {
        let polls =
            (self.links * self.conns * self.devices) as f64 * 1000.0 / f64::from(self.poll_ms);
        (polls, polls * self.regs as f64)
    }

    /// The tree of a link with a connection to each of `targets`.
    fn tree(self, targets: &[Target]) -> Value {
        let point = |i: usize| {
            map(vec![
                ("table".into(), "holding".into()),
                ("addr".into(), Value::UInt(i as u64)),
                ("dtype".into(), "u16".into()),
                ("poll_s".into(), Value::Float(f64::from(self.poll_ms) / 1e3)),
            ])
        };
        let points = (0..self.regs).map(|i| (format!("p{i}"), point(i)));
        let points = map(points.collect());
        let device = |i: usize| {
            map(vec![
                ("unit".into(), Value::UInt(i as u64 + 1)),
                // a poll is one request: the simulator counts them
                ("ping".into(), "none".into()),
                ("points".into(), points.clone()),
            ])
        };
        let devices = (0..self.devices).map(|i| (format!("d{i}"), device(i)));
        let devices = map(devices.collect());
        let conn = |to: &Target| {
            let mut c = match to {
                Target::Tcp(port) => vec![
                    ("host".into(), "127.0.0.1".into()),
                    ("port".into(), Value::UInt((*port).into())),
                ],
                Target::Serial(device, _) => vec![
                    ("kind".into(), "serial_connection".into()),
                    ("serial_port".into(), device.as_str().into()),
                    ("baud_rate".into(), Value::UInt(self.baud.into())),
                ],
            };
            c.push(("timeout_ms".into(), Value::UInt(1000)));
            c.push(("devices".into(), devices.clone()));
            map(c)
        };
        let conns = targets
            .iter()
            .enumerate()
            .map(|(i, t)| (format!("c{i}"), conn(t)));
        map(vec![("connections".into(), map(conns.collect()))])
    }

    /// One point of every device of a link: each has a value when every device was read.
    fn sample(self, link: usize) -> HashSet<String> {
        let mut v = HashSet::new();
        for c in 0..self.conns {
            for d in 0..self.devices {
                if let Some(p) = self.regs.checked_sub(1) {
                    v.insert(key(link, &format!("c{c}/d{d}/p{p}/~val")));
                }
            }
        }
        v
    }

    fn pace(self) -> Pace {
        Pace {
            baud: self.baud,
            every: Duration::from_millis(self.every_ms),
        }
    }
}

/// The path that a person enters for line `n`.
fn device(n: usize) -> String {
    format!("/dev/ttyUSB{n}")
}

fn link_id(i: usize) -> String {
    format!("modbus{i}")
}

fn key(link: usize, path: &str) -> String {
    format!("wy/{SITE}/downstream/{}/{path}", link_id(link))
}

struct Case {
    what: What,
    shape: Shape,
}

fn cases() -> Vec<Case> {
    let of = |what, links, conns, devices, regs, poll_ms, baud, every_ms| Case {
        what,
        shape: Shape {
            links,
            conns,
            devices,
            regs,
            poll_ms,
            baud,
            every_ms,
        },
    };
    vec![
        // Modbus TCP: one device, ten devices of their own, ten units behind one gateway
        of(What::Cpu, 1, 1, 1, 100, 1000, 0, 0),
        of(What::Cpu, 1, 10, 1, 100, 1000, 0, 0),
        of(What::Cpu, 1, 1, 10, 100, 1000, 0, 0),
        // RTU: the line is busy about half of the time
        of(What::Cpu, 1, 1, 2, 100, 1000, 9600, 16),
        // the same on a UART that wakes for each character: the most turns a line can cost
        of(What::Cpu, 1, 1, 2, 100, 1000, 9600, 0),
        of(What::Cpu, 1, 1, 4, 100, 1000, 19_200, 16),
        of(What::Watched, 1, 10, 1, 100, 1000, 0, 0),
        of(What::Watched, 1, 1, 4, 100, 1000, 19_200, 16),
        // on loopback nothing hides the driver; on a line the characters do
        of(What::Action, 1, 1, 1, 100, 1000, 0, 0),
        of(What::Action, 1, 1, 1, 100, 1000, 19_200, 16),
        // no link: what the host has by itself
        of(What::Memory, 0, 0, 0, 0, 1000, 0, 0),
        of(What::Memory, 1, 1, 1, 100, 1000, 0, 0),
        of(What::Memory, 2, 1, 1, 100, 1000, 0, 0),
        of(What::Memory, 4, 1, 1, 100, 1000, 0, 0),
        of(What::Memory, 1, 10, 1, 100, 1000, 0, 0),
        of(What::Start, 1, 1, 1, 100, 1000, 0, 0),
        of(What::Start, 1, 10, 1, 100, 1000, 0, 0),
        of(What::Start, 1, 1, 4, 100, 1000, 19_200, 16),
    ]
}

// ---------- what a process says of itself ----------

/// The part of the private memory that no file backs, bytes (Linux only). The rest is pages of
/// the program that only this process has mapped, which the system may drop.
fn anonymous() -> Option<u64> {
    let s = std::fs::read_to_string("/proc/self/smaps_rollup").ok()?;
    let line = s.lines().find(|l| l.starts_with("Anonymous:"))?;
    Some(line.split_whitespace().nth(1)?.parse::<u64>().ok()? * 1024)
}

/// Private memory of this process, bytes.
fn private() -> Option<u64> {
    if let Ok(s) = std::fs::read_to_string("/proc/self/smaps_rollup") {
        let kib: u64 = s
            .lines()
            .filter(|l| l.starts_with("Private_Clean:") || l.starts_with("Private_Dirty:"))
            .filter_map(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok())
            .sum();
        return Some(kib * 1024);
    }
    // macOS: `Physical footprint:         17.6M`
    let out = Command::new("vmmap")
        .args(["-summary", &std::process::id().to_string()])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let word = text
        .split("Physical footprint:")
        .nth(1)?
        .split_whitespace()
        .next()?;
    let unit = match word.chars().last()? {
        'K' => 1024.0,
        'M' => 1_048_576.0,
        'G' => 1_073_741_824.0,
        _ => 1.0,
    };
    let n: f64 = word.trim_end_matches(['K', 'M', 'G']).parse().ok()?;
    Some((n * unit) as u64)
}

/// Figures that add up over processes.
#[derive(Clone, Copy, Default)]
struct Sum {
    cpu_s: f64,
    private: f64,
    anon: f64,
    peak: f64,
    requests: f64,
}

impl Sum {
    fn read(requests: u64) -> Self {
        let u = Usage::read();
        let n = |b: Option<u64>| b.map_or(f64::NAN, |b| b as f64);
        Self {
            cpu_s: u.cpu_s.unwrap_or(f64::NAN),
            private: n(private()),
            anon: n(anonymous()),
            peak: n(u.peak_rss_bytes),
            requests: requests as f64,
        }
    }

    fn add(self, o: Self) -> Self {
        Self {
            cpu_s: self.cpu_s + o.cpu_s,
            private: self.private + o.private,
            anon: self.anon + o.anon,
            peak: self.peak + o.peak,
            requests: self.requests + o.requests,
        }
    }
}

/// Answers every line of stdin with the figures of this process; ends it with stdin.
fn tell(requests: impl Fn() -> u64 + Send + 'static) {
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            // `cpu`: without the memory, which takes long to read
            let light = line.is_ok_and(|l| l == "cpu");
            let s = match light {
                true => Sum {
                    cpu_s: Usage::read().cpu_s.unwrap_or(f64::NAN),
                    requests: requests() as f64,
                    ..Sum::default()
                },
                false => Sum::read(requests()),
            };
            println!(
                "{} {} {} {} {}",
                s.cpu_s, s.private, s.anon, s.peak, s.requests
            );
        }
        #[allow(clippy::exit, reason = "the pipe of the bench is closed: it has ended")]
        std::process::exit(0);
    });
}

/// A child process that [`tell`]s.
struct Helper {
    child: Child,
    ask: ChildStdin,
    says: BufReader<ChildStdout>,
}

impl Helper {
    fn spawn(c: &mut Command) -> Self {
        let mut child = c
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        Self {
            ask: child.stdin.take().unwrap(),
            says: BufReader::new(child.stdout.take().unwrap()),
            child,
        }
    }

    fn line(&mut self) -> String {
        let mut s = String::new();
        self.says.read_line(&mut s).unwrap();
        s
    }

    fn sum(&mut self, what: &str) -> Sum {
        writeln!(self.ask, "{what}").unwrap();
        let line = self.line();
        let v: Vec<f64> = line
            .split_whitespace()
            .filter_map(|w| w.parse().ok())
            .collect();
        let [cpu_s, private, anon, peak, requests] = v[..] else {
            panic!("a child said {line:?}");
        };
        Sum {
            cpu_s,
            private,
            anon,
            peak,
            requests,
        }
    }
}

impl Drop for Helper {
    fn drop(&mut self) {
        if let Err(e) = self.child.kill().and_then(|()| self.child.wait()) {
            eprintln!("a child stays: {e}");
        }
    }
}

// ---------- the simulator, in a process of its own ----------

/// A serial line or a TCP port, with its device.
enum Served {
    Line(sim::SerialSim),
    Port(u16, sim::Device),
}

impl Served {
    fn device(&self) -> &sim::Device {
        match self {
            Self::Line(l) => l.device(),
            Self::Port(_, d) => d,
        }
    }
}

fn simulator(shape: Shape) {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let served: Vec<Served> = (0..shape.links * shape.conns)
        .map(|_| match shape.baud {
            0 => {
                let (addr, device, task) = runtime.block_on(sim::spawn("127.0.0.1:0")).unwrap();
                // it serves until the process ends
                std::mem::forget(task);
                Served::Port(addr.port(), device)
            }
            _ => Served::Line(sim::spawn_serial(shape.pace()).unwrap()),
        })
        .collect();
    let said: Vec<String> = served
        .iter()
        .map(|s| match s {
            Served::Line(l) => l.path().to_owned(),
            Served::Port(port, _) => format!("tcp:{port}"),
        })
        .collect();
    println!("{}", said.join(" "));
    let of: Vec<sim::Device> = served.iter().map(|s| s.device().clone()).collect();
    tell(move || of.iter().map(|d| d.lock().unwrap().requests).sum());
    let mut n = 0u16;
    loop {
        // every poll finds new values
        std::thread::sleep(Duration::from_millis(500));
        n = n.wrapping_add(1);
        for s in &served {
            let mut t = s.device().lock().unwrap();
            for (i, r) in t.holding.iter_mut().take(shape.regs).enumerate() {
                *r = n.wrapping_mul(7).wrapping_add(i as u16);
            }
        }
    }
}

// ---------- the host: the broker's part ----------

const KEY: [u8; 32] = [7; 32];

/// A certificate authority and a certificate for both ends, as files.
fn certificates(dir: &Path) {
    use rcgen::{BasicConstraints, CertificateParams, IsCa, Issuer, KeyPair};
    let write = |name: &str, text: String| std::fs::write(dir.join(name), text).unwrap();
    let ca_key = KeyPair::generate().unwrap();
    let mut ca = CertificateParams::new(Vec::<String>::new()).unwrap();
    ca.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    write("ca.pem", ca.self_signed(&ca_key).unwrap().pem());
    let issuer = Issuer::new(ca, ca_key);
    for name in ["broker", "link"] {
        let own = KeyPair::generate().unwrap();
        let leaf = CertificateParams::new(vec!["127.0.0.1".to_owned()]).unwrap();
        write(
            &format!("{name}.pem"),
            leaf.signed_by(&own, &issuer).unwrap().pem(),
        );
        write(&format!("{name}.key"), own.serialize_pem());
    }
    write("token", "bench".into());
}

/// The router of the broker, on a free port of loopback.
async fn router(dir: &Path) -> (Session, String) {
    let port = {
        let s = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        s.local_addr().unwrap().port()
    };
    let endpoint = format!("tls/127.0.0.1:{port}");
    let f = |n: &str| dir.join(n).display().to_string();
    let mut c = zenoh::Config::default();
    for (k, v) in [
        ("mode", "\"router\"".to_owned()),
        ("listen/endpoints", format!("[{endpoint:?}]")),
        ("scouting/multicast/enabled", "false".into()),
        ("aggregation/publishers", format!("[\"wy/{SITE}/**\"]")),
        (
            "transport/link/tls",
            format!(
                "{{ root_ca_certificate: {:?}, listen_certificate: {:?}, listen_private_key: {:?}, enable_mtls: true }}",
                f("ca.pem"),
                f("broker.pem"),
                f("broker.key")
            ),
        ),
    ] {
        c.insert_json5(k, &v).unwrap();
    }
    (zenoh::open(c).await.unwrap(), endpoint)
}

fn admin_key() -> SigningKey {
    SigningKey::from_bytes(&KEY)
}

/// A link that runs in this process, for as long as this lives.
async fn start<L: Link>(session: &Session, i: usize, cfg: L::Config) -> Box<dyn std::any::Any> {
    let mut l = LinkConfig::new(SITE, link_id(i));
    l.admin_keys = vec![admin_key().verifying_key()];
    let h: LinkHandle<L> = wyrm_link_sdk::spawn(session.clone(), l, cfg).await.unwrap();
    Box::new(h)
}

/// `<device>=<pseudo-terminal>` of the serial lines, with spaces between.
fn paired(to: &[Target]) -> String {
    let all = to.iter().filter_map(|t| match t {
        Target::Serial(device, pty) => Some(format!("{device}={pty}")),
        Target::Tcp(_) => None,
    });
    all.collect::<Vec<_>>().join(" ")
}

/// The driver compiled in opens the pseudo-terminals for the devices.
fn stand_in(to: &[Target]) {
    for t in to {
        if let Target::Serial(device, pty) = t {
            wyrm_link_modbus::stand_in::put(device, pty);
        }
    }
}

/// The host of the component does.
fn opener(to: Vec<Target>) -> SerialOpener {
    SerialOpener::new(move |path, s| {
        let pty = to.iter().find_map(|t| match t {
            Target::Serial(device, pty) if device == path => Some(pty),
            _ => None,
        });
        let b = wyrm_link_portable::io::builder(pty.expect("a device"), s);
        // a pseudo-terminal of macOS takes no baud rate
        let b = match cfg!(target_os = "macos") {
            true => b.baud_rate(0),
            false => b,
        };
        serialport::TTYPort::open(&b)
            .map_err(|e| wyrm_link_api::AppError::new(wyrm_core::Status::Busy, e.to_string()))
    })
}

/// Loopback needs an entry of `net` beside the address that was entered.
fn net(to: &[Target]) -> NetPolicy {
    let all = to.iter().filter_map(|t| match t {
        Target::Tcp(port) => Some(format!("127.0.0.1:{port}")),
        Target::Serial(..) => None,
    });
    NetPolicy::parse(&all.collect::<Vec<_>>().join(",")).unwrap()
}

/// A link that is a process: started as the broker starts a package.
fn package_process(dir: &Path, endpoint: &str, i: usize, lines: &[Target]) -> Helper {
    let f = |n: &str| dir.join(n);
    Helper::spawn(
        Command::new(std::env::current_exe().unwrap())
            .args(["--child", "link", &paired(lines)])
            .env("WYRM_SITE", SITE)
            .env("WYRM_LINK_ID", link_id(i))
            .env("WYRM_ENDPOINT", endpoint)
            .env("WYRM_CA", f("ca.pem"))
            .env("WYRM_CERT", f("link.pem"))
            .env("WYRM_KEY", f("link.key"))
            .env("WYRM_TOKEN_FILE", f("token"))
            .env("RUST_LOG", "off"),
    )
}

/// The broker's answer to `hello` of link `i`.
async fn answer_hello(session: &Session, i: usize, params: Value) {
    let key = format!("wy/{SITE}/sys/links/{}/~act/hello", link_id(i));
    let admin = admin_key().verifying_key().to_bytes().to_vec();
    let payload = wyrm_core::codec::to_vec(&map(vec![
        ("params".into(), params),
        ("admin_keys".into(), Value::Array(vec![Value::Bytes(admin)])),
    ]))
    .unwrap();
    let att = Attachment {
        status: Some(wyrm_core::status::StatusCode::Known(wyrm_core::Status::Ok)),
        ..Default::default()
    };
    let att = wyrm_core::codec::to_vec(&att).unwrap();
    session
        .declare_queryable(key)
        .callback(move |q| {
            let (payload, att) = (payload.clone(), att.clone());
            tokio::spawn(async move {
                let key = q.key_expr().clone();
                q.reply(key, payload).attachment(att).await.unwrap();
            });
        })
        .background()
        .await
        .unwrap();
}

/// A token of a user who may do all on the bench's site.
fn ptok(jti: u32) -> Vec<u8> {
    let now = wyrm_core::clock::now_s();
    let mut id = [0u8; 16];
    id[..4].copy_from_slice(&jti.to_be_bytes());
    let claims = PtokClaims {
        sub: "user:bench".into(),
        roles: Vec::new(),
        grants: vec![Grant {
            k: format!("wy/{SITE}/**"),
            p: Perm::Config,
        }],
        max: Perm::Config,
        auth: None,
        args: None,
        iat: now,
        exp: now + 300,
        jti: id,
        site: SITE.into(),
    };
    let mut tok = vec![PTOK_VERSION];
    tok.extend(wyrm_core::codec::to_vec(&claims).unwrap());
    let sig = admin_key().sign(&tok);
    tok.extend(sig.to_bytes());
    tok
}

async fn read_registers(session: &Session, key: &str, jti: u32) {
    let args = map(vec![
        ("table".into(), "holding".into()),
        ("addr".into(), Value::UInt(0)),
        ("count".into(), Value::UInt(10)),
    ]);
    let att = Attachment {
        ptok: Some(ptok(jti)),
        ..Default::default()
    };
    let replies = session
        .get(key)
        .payload(wyrm_core::codec::to_vec(&args).unwrap())
        .attachment(wyrm_core::codec::to_vec(&att).unwrap())
        .priority(zenoh::qos::Priority::InteractiveHigh)
        .congestion_control(zenoh::qos::CongestionControl::Block)
        .express(true)
        .await
        .unwrap();
    let r = replies.recv_async().await.expect("an answer to ~act");
    let att = r
        .result()
        .unwrap()
        .attachment()
        .map(|a| a.to_bytes().to_vec());
    let att: Attachment = wyrm_core::codec::from_slice(&att.unwrap()).unwrap();
    assert!(att.err.is_none(), "{att:?}");
}

/// The longest time to the first values: the largest tree under an emulator takes less.
const FIRST: Duration = Duration::from_secs(120);

/// Every point of `sample` got a value.
async fn first(session: &Session, seen: &Mutex<HashSet<String>>, want: &HashSet<String>) {
    let end = Instant::now() + FIRST;
    while !want.iter().all(|k| seen.lock().unwrap().contains(k)) {
        if Instant::now() > end {
            // what the link says of itself
            let said = session
                .get(format!("wy/{SITE}/downstream/**/~val"))
                .await
                .unwrap();
            while let Ok(r) = said.recv_async().await {
                let Ok(s) = r.result() else { continue };
                let k = s.key_expr().as_str();
                if k.contains("/status/") || k.contains("/error/") {
                    let v =
                        wyrm_core::codec::from_slice::<wyrm_core::Sample>(&s.payload().to_bytes());
                    eprintln!("{k}: {:?}", v.map(|s| s.v));
                }
            }
            panic!("no value of every device within {FIRST:?}");
        }
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
}

async fn run(a: &Args, case: &Case, form: Form, name: &str) {
    let shape = case.shape;
    let dir = std::env::temp_dir().join(format!("wyrm-modbus-forms-run-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    certificates(&dir);
    let mut agent = Helper::spawn(
        Command::new(std::env::current_exe().unwrap()).args(["--child", "sim", name]),
    );
    let served: Vec<Target> = agent
        .line()
        .split_whitespace()
        .enumerate()
        .map(|(n, said)| match said.strip_prefix("tcp:") {
            Some(port) => Target::Tcp(port.parse().unwrap()),
            None => Target::Serial(device(n), said.to_owned()),
        })
        .collect();
    let (session, endpoint) = router(&dir).await;
    wyrm_link_wasm::set_component_root(PathBuf::from(&a.component));
    let kept = (form == Form::Cached).then(|| cache(&a.component));

    let seen: Arc<Mutex<HashSet<String>>> = Arc::default();
    let of = seen.clone();
    let follow = session
        .declare_subscriber(format!("wy/{SITE}/downstream/*/*/*/*/~val"))
        .callback(move |s| {
            let k = s.key_expr().as_str();
            let mut seen = of.lock().unwrap();
            if !seen.contains(k) {
                seen.insert(k.to_owned());
            }
        })
        .await
        .unwrap();
    let mut here = Vec::new();
    let mut procs = Vec::new();
    let (begun, cpu0) = (Instant::now(), Usage::read().cpu_s.unwrap_or(f64::NAN));
    let mut first_ms = f64::NAN;
    for i in 0..shape.links {
        let lines: Vec<Target> = served[i * shape.conns..(i + 1) * shape.conns].to_vec();
        let tree = shape.tree(&lines);
        match form {
            Form::Embedded => {
                stand_in(&lines);
                let cfg = Tree::from_params(&tree).unwrap();
                here.push(start::<Modbus>(&session, i, cfg).await);
            }
            Form::Component | Form::Cached => {
                let cfg = DriverConfig {
                    component: package(i),
                    memory_mb: 64,
                    call_ms: 10_000,
                    net: net(&lines),
                    serial: SerialPorts::default(),
                    opener: opener(lines),
                    tree: Tree::from_params(&tree).unwrap(),
                };
                here.push(start::<DriverLink>(&session, i, cfg).await);
            }
            Form::Process => {
                answer_hello(&session, i, tree).await;
                procs.push(package_process(&dir, &endpoint, i, &lines));
            }
        }
        first(&session, &seen, &shape.sample(i)).await;
        if i == 0 {
            first_ms = begun.elapsed().as_secs_f64() * 1e3;
        }
    }
    // this process and those of the links
    let sum = |procs: &mut Vec<Helper>, what: &str| {
        let own = match what {
            "cpu" => Sum {
                cpu_s: Usage::read().cpu_s.unwrap_or(f64::NAN),
                ..Sum::default()
            },
            _ => Sum::read(0),
        };
        procs.iter_mut().fold(own, |s, p| s.add(p.sum(what)))
    };
    let mib = |b: f64| b / 1_048_576.0;
    let perf = Perf::new(name);
    let perf = match case.what {
        What::Cpu | What::Watched => {
            if case.what == What::Cpu {
                follow.undeclare().await.unwrap();
            }
            tokio::time::sleep(Duration::from_secs(3)).await;
            let (t, was, asked) = (Instant::now(), sum(&mut procs, "cpu"), agent.sum("cpu"));
            tokio::time::sleep(Duration::from_secs(a.secs)).await;
            let (now, asks) = (sum(&mut procs, "cpu"), agent.sum("cpu"));
            let wall = t.elapsed().as_secs_f64();
            let (polls, values) = shape.per_s();
            // one request reads all registers of a device
            let due = polls;
            let done = (asks.requests - asked.requests) / wall;
            // An edge of the window cuts one poll of a device. So `missed_s` stays 0 for that much:
            // compare `requests_s` of the forms for a smaller loss.
            let slack = due * f64::from(shape.poll_ms) / 1e3 / wall;
            perf.per_s(values)
                .field(
                    "cpu_ms_s",
                    format!("{:.3}", (now.cpu_s - was.cpu_s) / wall * 1e3),
                )
                .num("requests_s", done)
                .num("missed_s", (due - done - slack).max(0.0))
        }
        What::Action => {
            let path = key(0, "c0/d0/~act/read_registers");
            let mut lat = Lat::new();
            let calls = 200;
            for i in 0..calls {
                tokio::time::sleep(Duration::from_millis(23)).await;
                let t = Instant::now();
                read_registers(&session, &path, i).await;
                lat.push(t.elapsed());
            }
            perf.lat(&mut lat)
        }
        What::Memory => {
            tokio::time::sleep(Duration::from_secs(5)).await;
            let s = sum(&mut procs, "all");
            perf.num("private_mib", mib(s.private))
                .num("anon_mib", mib(s.anon))
        }
        What::Start => {
            let s = sum(&mut procs, "all");
            perf.num("first_value_ms", first_ms)
                .num("cpu_ms", (s.cpu_s - cpu0) * 1e3)
                .num("peak_rss_mib", mib(s.peak))
        }
    };
    println!("{perf}");
    // the figures are out: the next start finds the file
    if let Some(c) = kept {
        c.settle();
    }
    drop(procs);
    drop(agent);
    if let Err(e) = std::fs::remove_dir_all(&dir) {
        eprintln!("{}: {e}", dir.display());
    }
    // the links end with the process
    std::mem::forget(here);
    #[allow(clippy::exit, reason = "a child of the bench: its figures are out")]
    std::process::exit(0);
}

/// The most links of a case.
const LINKS: usize = 4;

fn package(i: usize) -> String {
    format!("modbus{i}")
}

/// The component as [`LINKS`] packages in a store of this process. A custom section makes each
/// another component, which the host compiles by itself.
fn store(file: &str) -> PathBuf {
    let bytes = std::fs::read(file).unwrap_or_else(|e| panic!("{file}: {e}"));
    // a core module, as cargo makes it, or a component
    let component = match wyrm_wasm_host::component_world(&bytes) {
        Ok(_) => bytes,
        Err(_) => wit_component::ComponentEncoder::default()
            .module(&bytes)
            .expect("a module of `export_driver!`")
            .encode()
            .expect("componentize"),
    };
    let root = std::env::temp_dir().join(format!("wyrm-modbus-forms-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    for i in 0..LINKS {
        let mut own = component.clone();
        // section 0, 2 bytes long: a name of one byte
        own.extend([0, 2, 1, b'0' + u8::try_from(i).unwrap()]);
        std::fs::write(root.join(format!("{}.wasm", package(i))), own).unwrap();
    }
    root
}

/// The compiled code of the components is kept below the store `root`, as the broker keeps it
/// in its `data_dir`.
fn cache(root: &str) -> Arc<CodeCache> {
    let data = Path::new(root).join("data");
    std::fs::create_dir_all(&data).unwrap();
    let cache = Arc::new(CodeCache::open(&data, Limits::default(), &[7; 32]).unwrap());
    wyrm_link_wasm::set_code_cache(Some(cache.clone()));
    cache
}

/// The forms of a case.
fn forms(c: &Case) -> impl Iterator<Item = Form> + '_ {
    let all = Form::ALL.iter().copied();
    all.filter(|f| *f != Form::Cached || c.what == What::Start)
}

fn child(a: Args, form: Form, name: &str) {
    // as the broker does at its start
    wyrm_malloc::return_large_buffers();
    let case = cases()
        .into_iter()
        .find(|c| label(c) == name)
        .unwrap_or_else(|| panic!("no case {name}"));
    let line = format!("{name}/{}", form.name());
    // a static binary has a small main stack (`run_on_big_stack`)
    wyrm_link_sdk::process::run_on_big_stack(move || {
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(run(&a, &case, form, &line));
    })
    .unwrap();
}

// ---------- all cases ----------

struct Args {
    component: String,
    secs: u64,
    only: String,
    /// Runs of each case; the table has the median of each figure.
    runs: usize,
    /// `<case> <form>`: this process is one case.
    case: Option<(String, Form)>,
}

fn args() -> Args {
    let mut a = Args {
        component: String::new(),
        secs: 20,
        only: String::new(),
        runs: 3,
        case: None,
    };
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        let mut next = || it.next().unwrap_or_else(|| panic!("{k}: a value"));
        match k.as_str() {
            "--component" => a.component = next(),
            "--secs" => a.secs = next().parse().expect("--secs: a number"),
            "--only" => a.only = next(),
            "--runs" => a.runs = next().parse().expect("--runs: a number"),
            "--case" => {
                let name = next();
                a.case = Some((name, Form::from_name(&next()).expect("a form")));
            }
            _ => panic!("unknown argument {k}: --component <file> [--secs <n>] [--runs <n>] [--only <word>]"),
        }
    }
    assert!(!a.component.is_empty(), "--component <file>");
    a
}

fn label(c: &Case) -> String {
    format!("{}/{}", c.what.name(), c.shape.name())
}

/// The numbers of a `PERF` line by name.
fn numbers(line: &str) -> BTreeMap<String, f64> {
    line.split_whitespace()
        .filter_map(|w| w.split_once('='))
        .filter_map(|(k, v)| Some((k.to_owned(), v.parse().ok()?)))
        .collect()
}

fn main() -> std::process::ExitCode {
    let mut own = std::env::args().skip(1);
    if own.next().as_deref() == Some("--child") {
        match own.next().as_deref() {
            Some("sim") => {
                let name = own.next().unwrap_or_default();
                let name = name.rsplit_once('/').map_or("", |(case, _)| case);
                let case = cases().into_iter().find(|c| label(c) == name);
                simulator(case.expect("a case").shape);
            }
            Some("link") => {
                let lines = own.next().unwrap_or_default();
                let pairs = lines.split_whitespace().filter_map(|l| l.split_once('='));
                let pairs = pairs.map(|(d, p)| Target::Serial(d.into(), p.into()));
                stand_in(&pairs.collect::<Vec<_>>());
                tell(|| 0);
                return wyrm_link_sdk::process::main::<Modbus>();
            }
            _ => panic!("--child sim|link"),
        }
        return std::process::ExitCode::SUCCESS;
    }
    let a = args();
    if let Some((name, form)) = a.case.clone() {
        child(a, form, &name);
        return std::process::ExitCode::SUCCESS;
    }
    let root = store(&a.component);
    let me = std::env::current_exe().unwrap();
    let mut got: BTreeMap<String, BTreeMap<String, f64>> = BTreeMap::new();
    let mut names = Vec::new();
    for c in cases() {
        let name = label(&c);
        if !name.contains(&a.only) {
            continue;
        }
        for form in forms(&c) {
            if form == Form::Cached {
                // the first start compiles and keeps the code; it is printed and not counted
                spawn(&me, &root, &a, &name, form);
            }
            let runs: Vec<BTreeMap<String, f64>> = (0..a.runs.max(1))
                .map(|_| spawn(&me, &root, &a, &name, form))
                .collect();
            got.insert(format!("{name}/{}", form.name()), median(&runs));
        }
        names.push((c, name));
    }
    if let Err(e) = std::fs::remove_dir_all(&root) {
        eprintln!("{}: {e}", root.display());
    }
    table(&names, &got);
    std::process::ExitCode::SUCCESS
}

/// One case in a process of its own: the numbers of its line, which is printed.
fn spawn(me: &Path, root: &Path, a: &Args, name: &str, form: Form) -> BTreeMap<String, f64> {
    let out = Command::new(me)
        .arg("--component")
        .arg(root)
        .args(["--secs", &a.secs.to_string()])
        .args(["--case", name, form.name()])
        .stderr(std::process::Stdio::inherit())
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{name} {}: {text}", form.name());
    let line = text.lines().find(|l| l.starts_with("PERF")).unwrap_or("");
    println!("{line}");
    numbers(line)
}

fn median(runs: &[BTreeMap<String, f64>]) -> BTreeMap<String, f64> {
    let keys = runs.first().into_iter().flat_map(|r| r.keys());
    keys.map(|k| {
        let mut v: Vec<f64> = runs.iter().filter_map(|r| r.get(k).copied()).collect();
        v.sort_by(f64::total_cmp);
        (k.clone(), v[v.len() / 2])
    })
    .collect()
}

fn table(names: &[(Case, String)], got: &BTreeMap<String, BTreeMap<String, f64>>) {
    println!(
        "\n{:<44} {:>10} {:>10} {:>10} {:>12} {:>12}",
        "figure", "embedded", "process", "component", "comp/embed", "comp/process"
    );
    for (c, name) in names {
        let cols: &[&str] = match c.what {
            What::Cpu | What::Watched => &["cpu_ms_s", "requests_s", "missed_s"],
            What::Action => &["p50_us", "p99_us"],
            What::Memory => &["private_mib", "anon_mib"],
            What::Start => &["first_value_ms", "cpu_ms", "peak_rss_mib"],
        };
        for col in cols {
            let of = |form: Form| {
                got.get(&format!("{name}/{}", form.name()))
                    .and_then(|m| m.get(*col))
                    .copied()
                    .unwrap_or(f64::NAN)
            };
            let (e, p, w) = (of(Form::Embedded), of(Form::Process), of(Form::Component));
            println!(
                "{:<44} {e:>10.2} {p:>10.2} {w:>10.2} {:>12.2} {:>12.2}",
                format!("{name} {col}"),
                w / e,
                w / p
            );
            if c.what == What::Start {
                let k = of(Form::Cached);
                println!(
                    "{:<44} {:>10} {:>10} {k:>10.2} {:>12.2} {:>12.2}",
                    "  code kept",
                    "",
                    "",
                    k / e,
                    k / p
                );
            }
        }
    }
}
