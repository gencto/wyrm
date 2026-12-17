//! The `enip` driver against libplctag's `ab_server` emulator, an
//! independent implementation of the Logix and PCCC services (opt-in).
//!
//! Skipped unless `ENIP_INTEROP_SERVER` names the `ab_server` binary.
//! Build it from <https://github.com/libplctag/libplctag> (`cmake` then
//! `make ab_server`, binary in `bin_dist/`):
//!
//! ```text
//! ENIP_INTEROP_SERVER=/path/to/bin_dist/ab_server \
//!   cargo test -p wyrm-link-enip --test interop -- --nocapture
//! ```

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    reason = "test code: a failed step fails the test"
)]

use std::process::{Child, Command, Stdio};
use std::time::Duration;
use wyrm_core::{Perm, Quality, Status, Value};
use wyrm_link_enip::Enip;
use wyrm_link_sdk::driver::Tree;
use wyrm_link_sdk::TestHarness;

type H = TestHarness<Enip>;

/// The emulator, stopped when dropped.
struct Server(Child);

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// `ab_server` with `args` on a free port, once it accepts connections;
/// `None` when the test is not asked for.
async fn server(args: &[&str]) -> Option<(Server, u16)> {
    let Some(bin) = std::env::var_os("ENIP_INTEROP_SERVER") else {
        println!("skipped: ENIP_INTEROP_SERVER is not set");
        return None;
    };
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let child = Command::new(bin)
        .args(args)
        .arg(format!("--port={port}"))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("ab_server starts");
    let s = Server(child);
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    while tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .is_err()
    {
        assert!(tokio::time::Instant::now() < deadline, "ab_server listens");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    Some((s, port))
}

fn map(kv: &[(&str, Value)]) -> Value {
    Value::Map(
        kv.iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
    )
}

fn pt(tag: &str, extra: &[(&str, Value)]) -> Value {
    let mut kv = vec![
        ("tag", Value::from(tag)),
        ("poll_s", Value::Float(0.1)),
        ("writable", Value::Bool(true)),
    ];
    for (k, v) in extra {
        kv.retain(|(n, _)| n != k);
        kv.push((k, v.clone()));
    }
    map(&kv)
}

fn tree(port: u16, dev: &[(&str, Value)], points: Value) -> Tree {
    let mut d: Vec<(&str, Value)> = vec![("ping", Value::from("none"))];
    d.extend(dev.iter().cloned());
    d.push(("points", points));
    let c = map(&[
        ("host", "127.0.0.1".into()),
        ("port", Value::UInt(port.into())),
        ("timeout_ms", Value::UInt(2000)),
        ("devices", map(&[("d1", map(&d))])),
    ]);
    Tree(map(&[("connections", map(&[("c1", c)]))]))
}

fn val(h: &H, p: &str) -> Option<Value> {
    h.ctx().last(&format!("c1/d1/{p}")).map(|s| s.v)
}

fn q(h: &H, p: &str) -> Option<Quality> {
    h.ctx().last(&format!("c1/d1/{p}")).map(|s| s.q)
}

async fn wait(h: &H, what: &str, mut f: impl FnMut() -> bool) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
    while !f() {
        if tokio::time::Instant::now() >= deadline {
            panic!("timeout: {what}\n{}", dump(h));
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// Every value and error of the tree, for a failed wait.
fn dump(h: &H) -> String {
    let mut out = String::new();
    for k in [
        "c1/status",
        "c1/error",
        "c1/d1/status",
        "c1/d1/error",
        "c1/d1/c3",
        "c1/d1/c3/error",
        "c1/d1/all",
        "c1/d1/t1",
        "c1/d1/name",
        "c1/d1/f37",
        "c1/d1/f36",
        "c1/d1/p",
        "c1/d1/tags/counts",
        "c1/d1/tags/temps",
        "c1/d1/tags/name",
        "c1/d1/tags/flags_37",
    ] {
        if let Some(s) = h.ctx().last(k) {
            out.push_str(&format!("{k} = {:?} {:?}\n", s.v, s.q));
        }
    }
    out
}

fn status(a: &wyrm_core::Attachment) -> Option<Status> {
    match a.status? {
        wyrm_core::status::StatusCode::Known(s) => Some(s),
        _ => None,
    }
}

fn err_text(a: &wyrm_core::Attachment) -> String {
    a.err.as_ref().map(|e| format!("{e:?}")).unwrap_or_default()
}

/// Write each value and wait until the poll reads it back.
async fn write_all(h: &H, writes: &[(&str, Value)]) {
    for (p, v) in writes {
        let att = h
            .set(&format!("c1/d1/{p}"), v.clone(), Some(h.ptok(Perm::Write)))
            .await;
        assert_eq!(status(&att), Some(Status::Ok), "{p}: {}", err_text(&att));
        assert_eq!(val(h, p).as_ref(), Some(v), "{p} read back");
    }
}

/// Logix tags: atomics, arrays, STRING, BOOL array bits, whole UDTs, the
/// tag list, connected and unconnected. `ab_server` serves top-level tags
/// with indexes only (no member segment), so no `P.y` points here.
#[tokio::test(flavor = "multi_thread")]
async fn logix_against_ab_server() {
    let Some((_s, port)) = server(&[
        "--plc=ControlLogix",
        "--path=1,0",
        "--udt=Point:x:DINT,y:REAL",
        "--tag=Counts:DINT[10]",
        "--tag=Temps:REAL[4]",
        "--tag=Name:STRING[1]",
        "--tag=Flags:BOOL[64]",
        "--tag=P:Point[1]",
        "--tag=Ps:Point[3]",
    ])
    .await
    else {
        return;
    };
    for messaging in ["connected", "unconnected"] {
        println!("messaging {messaging}");
        let points = map(&[
            ("c3", pt("Counts[3]", &[])),
            ("all", pt("Counts", &[("count", Value::UInt(10))])),
            ("t1", pt("Temps[1]", &[])),
            ("s", pt("Name", &[])),
            ("f37", pt("Flags[37]", &[("dtype", "bool".into())])),
            (
                "f36",
                pt(
                    "Flags[36]",
                    &[("dtype", "bool".into()), ("writable", Value::Bool(false))],
                ),
            ),
            ("p", pt("P", &[("dtype", "struct".into())])),
        ]);
        let h = H::start(tree(port, &[("messaging", Value::from(messaging))], points)).await;
        wait(&h, "polled", || {
            ["c3", "all", "t1", "s", "f37", "p"]
                .iter()
                .all(|p| q(&h, p) == Some(Quality::Good))
        })
        .await;
        let n = if messaging == "connected" { 1 } else { 2 };
        write_all(
            &h,
            &[
                ("c3", Value::Int(-1234 * n)),
                ("t1", Value::Float(21.5 * n as f64)),
                ("s", Value::from(format!("hello {messaging}").as_str())),
                ("f37", Value::Bool(true)),
                (
                    "p",
                    map(&[("x", Value::Int(42 * n)), ("y", Value::Float(-0.5))]),
                ),
            ],
        )
        .await;
        wait(&h, "dependent reads", || {
            matches!(val(&h, "all"), Some(Value::Array(a)) if a.get(3) == Some(&Value::Int(-1234 * n)))
        })
        .await;
        assert_eq!(val(&h, "f36"), Some(Value::Bool(false)), "the bit beside");
        let att = h
            .set("c1/d1/f37", Value::Bool(false), Some(h.ptok(Perm::Write)))
            .await;
        assert_eq!(status(&att), Some(Status::Ok), "{}", err_text(&att));

        // the tag list, and points made of it
        let mut r = h
            .invoke(
                "c1/d1",
                "read_register_book",
                map(&[]),
                Some(h.ptok(Perm::Read)),
            )
            .await;
        let r = r.remove(0);
        assert_eq!(status(&r.att), Some(Status::Ok), "{}", err_text(&r.att));
        let mut r = h
            .invoke(
                "c1/d1",
                "create_from_book",
                map(&[
                    ("select", "counts, temps, name, flags_*".into()),
                    ("poll_s", Value::Float(0.1)),
                ]),
                Some(h.ptok(Perm::Config)),
            )
            .await;
        let r = r.remove(0);
        assert_eq!(status(&r.att), Some(Status::Ok), "{}", err_text(&r.att));
        wait(&h, "book points", || {
            val(&h, "tags/counts").is_some_and(
                |v| matches!(v, Value::Array(a) if a.get(3) == Some(&Value::Int(-1234 * n))),
            ) && val(&h, "tags/temps").is_some()
                && val(&h, "tags/flags_37") == Some(Value::Bool(false))
                && val(&h, "tags/name") == Some(Value::from(format!("hello {messaging}").as_str()))
        })
        .await;
        h.stop().await;
    }
}

/// PCCC data files with the SLC (and MicroLogix) and PLC-5 command sets.
#[tokio::test(flavor = "multi_thread")]
async fn pccc_against_ab_server() {
    for (plc, commands) in [("SLC500", "slc"), ("Micrologix", "slc"), ("PLC/5", "plc5")] {
        let plc_arg = format!("--plc={plc}");
        let mut args = vec![
            plc_arg.as_str(),
            "--tag=N7[10]",
            "--tag=F8[10]",
            "--tag=B3[10]",
            "--tag=ST18[2]",
        ];
        if plc == "Micrologix" {
            args.push("--tag=L19[4]");
        }
        let Some((_s, port)) = server(&args).await else {
            return;
        };
        println!("{plc}");
        let mut pts = vec![
            ("n2", pt("N7:2", &[])),
            ("n3", pt("N7:3", &[("writable", Value::Bool(false))])),
            ("arr", pt("N7:5", &[("count", Value::UInt(3))])),
            ("f1", pt("F8:1", &[])),
            ("b37", pt("B3/37", &[])),
            ("b36", pt("B3/36", &[("writable", Value::Bool(false))])),
            ("st", pt("ST18:1", &[])),
        ];
        if plc == "Micrologix" {
            pts.push(("l2", pt("L19:2", &[])));
        }
        let points = map(&pts);
        let h = H::start(tree(
            port,
            &[
                ("protocol", Value::from("pccc")),
                ("pccc_commands", Value::from(commands)),
                ("route", Value::from("")),
                ("messaging", Value::from("unconnected")),
            ],
            points,
        ))
        .await;
        wait(&h, "polled", || {
            pts.iter().all(|(p, _)| q(&h, p) == Some(Quality::Good))
        })
        .await;
        let mut writes = vec![
            ("n2", Value::Int(-321)),
            (
                "arr",
                Value::Array(vec![Value::Int(1), Value::Int(2), Value::Int(3)]),
            ),
            ("f1", Value::Float(3.25)),
            ("b37", Value::Bool(true)),
            ("st", Value::from("PCCC text")),
        ];
        if plc == "Micrologix" {
            writes.push(("l2", Value::Int(-100_000)));
        }
        write_all(&h, &writes).await;
        assert_eq!(val(&h, "n3"), Some(Value::Int(0)), "N7:3 untouched");
        assert_eq!(val(&h, "b36"), Some(Value::Bool(false)), "B3/36 untouched");
        write_all(&h, &[("b37", Value::Bool(false))]).await;
        h.stop().await;
    }
}
