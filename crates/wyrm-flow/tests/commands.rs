//! The command blocks `invoke` and `set` (ADR 0040 §2), driven through `input`/`tick` in a
//! preview's capture mode: the node decides as a deployed one does and reports what it would
//! send, so every rule is checked without a device.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::print_stdout,
    reason = "test code: a failed step fails the test"
)]

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;
use wyrm_client::WyrmClient;
use wyrm_core::{Quality, Value};
use wyrm_flow::def;
use wyrm_flow::nodes::{self, Io, Mode, Msg, Node, Out, Sandbox};
use wyrm_flow::watch::{self, Probe};
use wyrm_link_mock::{Mock, MockConfig};
use wyrm_link_sdk::harness::isolated_config;
use wyrm_link_sdk::{LinkConfig, LinkHandle};

struct Env {
    io: Io,
    _h: LinkHandle<Mock>,
}

async fn env() -> Env {
    let session = zenoh::open(isolated_config()).await.unwrap();
    let h = wyrm_link_sdk::spawn::<Mock>(
        session.clone(),
        LinkConfig::new("test", "m"),
        MockConfig {
            points: 1,
            rate_hz: 0.0,
            depth: 0,
            fanout: 1,
            writable: false,
        },
    )
    .await
    .unwrap();
    let io = Io {
        client: WyrmClient::new(session),
        ctx: h.ctx().clone(),
        site: "test".into(),
        flow: "f".into(),
        guard: None,
        inject: Arc::new(|_, _| {}),
    };
    Env { io, _h: h }
}

fn map(kv: &[(&str, Value)]) -> Value {
    Value::Map(
        kv.iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
    )
}

/// A capture node `n` of `ty` and the probe it reports to.
fn capture(ty: &str, kv: &[(&str, Value)]) -> (Box<dyn Node>, Arc<Probe>) {
    let mut cfg: BTreeMap<String, Value> = kv
        .iter()
        .map(|(k, v)| ((*k).to_owned(), v.clone()))
        .collect();
    cfg.entry("path".into())
        .or_insert_with(|| Value::from("downstream/m/p0"));
    if ty == "invoke" {
        cfg.entry("action".into())
            .or_insert_with(|| Value::from("count"));
    }
    nodes::ports(ty, &cfg).unwrap();
    let mut node = cfg.clone();
    node.insert("type".into(), Value::from(ty));
    let d = def::parse(&map(&[
        ("id", Value::from("f")),
        ("nodes", map(&[("n", Value::Map(node))])),
    ]))
    .unwrap();
    let probe = Probe::new(&d);
    let mode = Mode::Preview(Sandbox {
        probe: probe.clone(),
        site: "test".into(),
        flow: "f".into(),
    });
    (
        nodes::build_with(ty, "f", "n", &cfg, None, &mode).unwrap(),
        probe,
    )
}

fn good(v: impl Into<Value>) -> Msg {
    Msg::new(v.into(), Quality::Good, 1)
}

fn event(id: u64) -> Msg {
    good(map(&[
        ("event", Value::from("on_change")),
        ("id", Value::UInt(id)),
    ]))
}

/// The ports a call sent on.
fn feed(n: &mut dyn Node, io: &Io, port: &str, msg: Msg) -> Vec<String> {
    let mut out = Out::default();
    n.input(port, msg, io, &mut out);
    out.0.into_iter().map(|(p, _)| p.into_owned()).collect()
}

fn ran(sent: &[String]) -> bool {
    sent.iter().any(|p| p == "sent")
}

/// What the node would send, as the preview reports it.
async fn sink(probe: &Arc<Probe>) -> Option<Value> {
    let row = watch::ports(probe, None).await;
    let Value::Map(m) = row else { return None };
    match m.get("sinks") {
        Some(Value::Array(a)) => match a.first() {
            Some(Value::Map(s)) => s.get("value").cloned(),
            _ => None,
        },
        _ => None,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_trigger_runs_on_a_change_and_never_on_a_start_value() {
    let e = env().await;
    let io = &e.io;
    let (mut n, probe) = capture("invoke", &[("args", map(&[("n", Value::UInt(3))]))]);
    // born at the start: the port gets its value, nothing runs
    assert!(!ran(&feed(&mut *n, io, "trigger", good(true).at_start())));
    assert_eq!(sink(&probe).await, None);
    // the same value again is no change
    assert!(!ran(&feed(&mut *n, io, "trigger", good(true))));
    // a change runs it; it sends `sent` and `last_run`, and in a preview never `ok`
    let sent = feed(&mut *n, io, "trigger", good(false));
    assert_eq!(sent, ["sent", "last_run"]);
    assert_eq!(sink(&probe).await, Some(map(&[("n", Value::UInt(3))])));
    assert!(ran(&feed(&mut *n, io, "trigger", good(true))));
    // null runs nothing; a bad sample neither
    assert!(!ran(&feed(&mut *n, io, "trigger", good(Value::Null))));
    assert!(!ran(&feed(
        &mut *n,
        io,
        "trigger",
        Msg::new(Value::UInt(9), Quality::Bad, 1)
    )));
    // an event runs it every time, also the first one after the start
    let (mut n, _) = capture("invoke", &[]);
    assert!(ran(&feed(&mut *n, io, "trigger", event(1))));
    assert!(ran(&feed(&mut *n, io, "trigger", event(2))));
    // but not an event born at the start (a hub fed by a variable)
    let (mut n, _) = capture("invoke", &[]);
    assert!(!ran(&feed(&mut *n, io, "trigger", event(1).at_start())));
    // the first real value after the start runs it: there is no value before to compare
    let (mut n, _) = capture("invoke", &[]);
    assert!(ran(&feed(&mut *n, io, "trigger", good(true))));
    // with allow_bad a bad sample runs it
    let (mut n, _) = capture("invoke", &[("allow_bad", Value::Bool(true))]);
    assert!(ran(&feed(
        &mut *n,
        io,
        "trigger",
        Msg::new(Value::UInt(9), Quality::Bad, 1)
    )));
    // the engine's action comes on an internal port and always runs
    let (mut n, _) = capture("invoke", &[]);
    assert!(ran(&feed(&mut *n, io, "__trigger", good(Value::Null))));
}

#[tokio::test(flavor = "multi_thread")]
async fn auto_run_runs_on_a_changed_argument_and_ignores_the_start_values() {
    let e = env().await;
    let io = &e.io;
    let args = map(&[("n", Value::UInt(3)), ("mode", Value::Null)]);
    let (mut n, probe) = capture(
        "invoke",
        &[("args", args.clone()), ("auto_run", Value::Bool(true))],
    );
    // the constants show as the inputs' values from the start
    assert_eq!(n.seeds(), vec![("arg.n".to_owned(), Value::UInt(3))]);
    // a start value fills the argument and runs nothing
    assert!(!ran(&feed(
        &mut *n,
        io,
        "arg.mode",
        good("auto").at_start()
    )));
    assert_eq!(sink(&probe).await, None);
    // a change of an argument runs it with every argument's value
    assert!(ran(&feed(&mut *n, io, "arg.n", good(5u64))));
    assert_eq!(
        sink(&probe).await,
        Some(map(&[("n", Value::UInt(5)), ("mode", Value::from("auto"))]))
    );
    // the same value again does not; an argument the block does not have is ignored
    assert!(!ran(&feed(&mut *n, io, "arg.n", good(5u64))));
    assert!(feed(&mut *n, io, "arg.other", good(1u64)).is_empty());
    // the effective arguments are a parameter the editor reads
    let (_, live) = n.live_params().unwrap();
    assert_eq!(
        live.get("args"),
        Some(&map(&[
            ("n", Value::UInt(5)),
            ("mode", Value::from("auto"))
        ]))
    );
    // auto_run off (the default): an argument only takes its value
    let (mut n, probe) = capture("invoke", &[("args", args)]);
    assert!(!ran(&feed(&mut *n, io, "arg.n", good(7u64))));
    assert_eq!(sink(&probe).await, None);
    // switched on by its port, it runs from the next change
    feed(&mut *n, io, "in.auto_run", good(true));
    assert!(ran(&feed(&mut *n, io, "arg.n", good(8u64))));
    // `"$in"` stands for the last value on `in`; `in` runs it as before
    let (mut n, probe) = capture("invoke", &[("args", map(&[("v", Value::from("$in"))]))]);
    assert!(ran(&feed(&mut *n, io, "in", good(42u64))));
    assert_eq!(sink(&probe).await, Some(map(&[("v", Value::UInt(42))])));
    assert!(ran(&feed(&mut *n, io, "trigger", good(1u64))));
    assert_eq!(sink(&probe).await, Some(map(&[("v", Value::UInt(42))])));
}

#[tokio::test(flavor = "multi_thread")]
async fn interval_runs_first_after_one_full_period() {
    let e = env().await;
    let io = &e.io;
    let (mut n, _) = capture("invoke", &[]);
    assert_eq!(n.tick_every(), None, "0: off");
    let (mut n2, probe) = capture("invoke", &[("interval_ms", Value::UInt(250))]);
    n2.start(io);
    assert_eq!(n2.tick_every(), Some(Duration::from_millis(250)));
    assert!(
        !n2.first_tick_now(),
        "the first run is one period after the start"
    );
    assert_eq!(sink(&probe).await, None);
    let mut out = Out::default();
    n2.tick(1, &mut out);
    assert!(out.0.iter().any(|(p, _)| p == "sent"));
    // a period from a port: 0 switches it off, a value below 100 ms is ignored
    feed(&mut *n, io, "in.interval_ms", good(500u64));
    assert_eq!(n.tick_every(), Some(Duration::from_millis(500)));
    feed(&mut *n, io, "in.interval_ms", good(50u64));
    assert_eq!(n.tick_every(), Some(Duration::from_millis(500)));
    feed(&mut *n, io, "in.interval_ms", good(0u64));
    assert_eq!(n.tick_every(), None);
    // disabled: no clock, and neither a trigger nor the action runs it
    feed(&mut *n2, io, "in.enabled", good(false));
    assert_eq!(n2.tick_every(), None);
    assert!(!ran(&feed(&mut *n2, io, "trigger", good(1u64))));
    assert!(!ran(&feed(&mut *n2, io, "__trigger", good(Value::Null))));
    feed(&mut *n2, io, "in.enabled", good(true));
    assert_eq!(n2.tick_every(), Some(Duration::from_millis(250)));
    // the config is checked
    for bad in [Value::UInt(50), Value::Int(-1), Value::UInt(100_000_000)] {
        let cfg: BTreeMap<String, Value> = [
            ("path".to_owned(), Value::from("downstream/m/p0")),
            ("interval_ms".to_owned(), bad.clone()),
        ]
        .into();
        assert!(nodes::ports("set", &cfg).is_err(), "{bad:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn set_writes_on_in_by_default_and_on_trigger() {
    let e = env().await;
    let io = &e.io;
    // auto_run is true by default: a value on `in` is written, as before (also at the start)
    let (mut n, probe) = capture("set", &[]);
    assert!(ran(&feed(&mut *n, io, "in", good(1.5).at_start())));
    assert_eq!(sink(&probe).await, Some(Value::Float(1.5)));
    // on: change — the same value is not written again, a trigger writes it again
    assert!(!ran(&feed(&mut *n, io, "in", good(1.5))));
    assert!(ran(&feed(&mut *n, io, "trigger", good(true))));
    // auto_run false: `in` only holds the value
    let (mut n, probe) = capture("set", &[("auto_run", Value::Bool(false))]);
    assert!(
        !ran(&feed(&mut *n, io, "trigger", good(1u64))),
        "nothing to write yet"
    );
    assert!(!ran(&feed(&mut *n, io, "in", good(7u64))));
    assert_eq!(sink(&probe).await, None);
    assert!(!ran(&feed(&mut *n, io, "trigger", good(1u64))), "no change");
    assert!(ran(&feed(&mut *n, io, "trigger", good(2u64))));
    assert_eq!(sink(&probe).await, Some(Value::UInt(7)));
    // a start value on trigger never writes; a bad value on `in` is not held
    let (mut n, probe) = capture("set", &[("auto_run", Value::Bool(false))]);
    feed(&mut *n, io, "in", Msg::new(Value::UInt(9), Quality::Bad, 1));
    feed(&mut *n, io, "in", good(3u64).at_start());
    assert!(!ran(&feed(&mut *n, io, "trigger", good(true).at_start())));
    assert_eq!(sink(&probe).await, None);
    assert!(ran(&feed(&mut *n, io, "__trigger", good(Value::Null))));
    assert_eq!(sink(&probe).await, Some(Value::UInt(3)));
    // the interval writes the held value again
    let (mut n, _) = capture(
        "set",
        &[
            ("auto_run", Value::Bool(false)),
            ("interval_ms", Value::UInt(100)),
        ],
    );
    n.start(io);
    let mut out = Out::default();
    n.tick(1, &mut out);
    assert!(out.0.is_empty(), "no value yet");
    feed(&mut *n, io, "in", good(4u64));
    n.tick(2, &mut out);
    assert!(out.0.iter().any(|(p, _)| p == "sent"));
}

#[test]
fn the_action_block_names_its_ports() {
    let cfg: BTreeMap<String, Value> = [
        ("path".to_owned(), Value::from("downstream/m")),
        ("action".to_owned(), Value::from("count")),
        (
            "args".to_owned(),
            map(&[("n", Value::UInt(1)), ("mode", Value::Null)]),
        ),
    ]
    .into();
    let p = nodes::ports("invoke", &cfg).unwrap();
    let ins: Vec<&str> = p.inputs.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        ins,
        [
            "in",
            "trigger",
            "in.interval_ms",
            "in.auto_run",
            "in.enabled",
            "arg.mode",
            "arg.n"
        ]
    );
    let outs: Vec<&str> = p.outputs.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        outs,
        ["out", "result", "sent", "ok", "error", "running", "last_run"]
    );
    // an argument is a field: it has an echo output of its name
    assert!(p.echo("arg.n").is_some() && p.echo("trigger").is_some());
    assert!(p.echo("interval_ms").is_some());
    // args is a map of at most 64 names
    let bad = |args: Value| {
        let mut c = cfg.clone();
        c.insert("args".into(), args);
        nodes::ports("invoke", &c).unwrap_err().to_string()
    };
    assert!(bad(Value::UInt(1)).contains("args"));
    assert!(bad(map(&[("__x", Value::Null)])).contains("args.__x"));
    let many: Vec<(String, Value)> = (0..65).map(|i| (format!("a{i}"), Value::Null)).collect();
    assert!(bad(Value::Map(many.into_iter().collect())).contains("at most 64"));
}

/// Owner decision 2026-11-09: one block, its behaviour set by its fields. `run_on_start` is
/// off by default; on, the block runs exactly once, a settle time after its start.
#[tokio::test(flavor = "multi_thread")]
async fn run_on_start_is_off_by_default_and_runs_exactly_once() {
    let e = env().await;
    let io = &e.io;
    let tick = |n: &mut dyn Node| {
        let mut out = Out::default();
        n.tick(1, &mut out);
        out.0
            .into_iter()
            .map(|(p, _)| p.into_owned())
            .collect::<Vec<_>>()
    };
    // off: no clock at the start, nothing runs
    let (mut n, probe) = capture("invoke", &[("args", map(&[("n", Value::UInt(3))]))]);
    n.start(io);
    assert_eq!(n.tick_every(), None);
    assert_eq!(sink(&probe).await, None);
    // on: one run after the settle time, with the start values of its arguments
    let (mut n, probe) = capture(
        "invoke",
        &[
            ("args", map(&[("n", Value::Null)])),
            ("run_on_start", Value::Bool(true)),
        ],
    );
    n.start(io);
    assert_eq!(n.tick_every(), Some(Duration::from_millis(250)));
    assert!(!n.first_tick_now());
    assert!(!ran(&feed(&mut *n, io, "arg.n", good(5u64).at_start())));
    assert!(ran(&tick(&mut *n)));
    assert_eq!(sink(&probe).await, Some(map(&[("n", Value::UInt(5))])));
    // exactly once: the clock is gone, and the interval takes over when there is one
    assert_eq!(n.tick_every(), None);
    let (mut n, _) = capture(
        "invoke",
        &[
            ("run_on_start", Value::Bool(true)),
            ("interval_ms", Value::UInt(1000)),
        ],
    );
    n.start(io);
    assert_eq!(n.tick_every(), Some(Duration::from_millis(250)));
    assert!(ran(&tick(&mut *n)));
    assert_eq!(n.tick_every(), Some(Duration::from_millis(1000)));
    // a disabled block makes no start run, and not a late one either
    let (mut n, probe) = capture(
        "invoke",
        &[
            ("run_on_start", Value::Bool(true)),
            ("enabled", Value::Bool(false)),
        ],
    );
    n.start(io);
    assert!(tick(&mut *n).is_empty());
    feed(&mut *n, io, "in.enabled", good(true));
    assert_eq!(n.tick_every(), None);
    assert_eq!(sink(&probe).await, None);
    // set: the value `in` got at the start is written once, also without auto_run
    let (mut n, probe) = capture(
        "set",
        &[
            ("auto_run", Value::Bool(false)),
            ("run_on_start", Value::Bool(true)),
        ],
    );
    n.start(io);
    feed(&mut *n, io, "in", good(21u64).at_start());
    assert_eq!(sink(&probe).await, None);
    assert!(ran(&tick(&mut *n)));
    assert_eq!(sink(&probe).await, Some(Value::UInt(21)));
    // with auto_run the start value was written already: not twice
    let (mut n, _) = capture("set", &[("run_on_start", Value::Bool(true))]);
    n.start(io);
    assert!(ran(&feed(&mut *n, io, "in", good(21u64).at_start())));
    assert!(tick(&mut *n).is_empty());
    // it is a bool
    let cfg: BTreeMap<String, Value> = [
        ("path".to_owned(), Value::from("downstream/m/p0")),
        ("run_on_start".to_owned(), Value::UInt(1)),
    ]
    .into();
    assert!(nodes::ports("set", &cfg).is_err());
}

/// Security review 2026-11-10: `interval_ms` from a port is a finite number in its range or it
/// is ignored; no value there makes a clock the runtime cannot build.
#[tokio::test(flavor = "multi_thread")]
async fn interval_from_a_port_is_bounded() {
    let e = env().await;
    let io = &e.io;
    for ty in ["invoke", "set", "load_value", "list_children"] {
        let cfg: BTreeMap<String, Value> = match ty {
            "invoke" => [("path", "downstream/m"), ("action", "count")]
                .map(|(k, v)| (k.to_owned(), Value::from(v)))
                .into(),
            "set" | "list_children" => [("path".to_owned(), Value::from("downstream/m"))].into(),
            _ => [("key".to_owned(), Value::from("downstream/m/p0"))].into(),
        };
        nodes::ports(ty, &cfg).unwrap();
        let mut n = nodes::build(ty, "f", "n", &cfg).unwrap();
        feed(&mut *n, io, "in.interval_ms", good(1000u64));
        assert_eq!(n.tick_every(), Some(Duration::from_millis(1000)), "{ty}");
        for wild in [
            Value::Float(f64::NAN),
            Value::Float(f64::INFINITY),
            Value::Float(f64::NEG_INFINITY),
            Value::Int(-5),
            Value::UInt(99),
            Value::Float(1e300),
            Value::UInt(u64::MAX),
            Value::from("1000"),
            Value::Null,
        ] {
            feed(&mut *n, io, "in.interval_ms", good(wild.clone()));
            assert_eq!(
                n.tick_every(),
                Some(Duration::from_millis(1000)),
                "{ty} {wild:?}: the last good period stays"
            );
        }
        // and the config refuses what a port ignores
        for bad in [
            Value::Float(f64::NAN),
            Value::Float(f64::INFINITY),
            Value::Int(-1),
        ] {
            let mut c = cfg.clone();
            c.insert("interval_ms".into(), bad.clone());
            assert!(nodes::ports(ty, &c).is_err(), "{ty} {bad:?}");
        }
    }
}

/// spec 06 0.2.32: `maxperm` as a code or a name; a refusal names both, so a code read as a name
/// (2 for write: it is read) is plain (DVPSM demo, 2026-11-13).
#[test]
fn maxperm_by_code_or_name() {
    let flow = |maxperm: Value| {
        map(&[
            ("id", Value::from("f")),
            (
                "nodes",
                map(&[(
                    "s",
                    map(&[
                        ("type", Value::from("set")),
                        ("path", Value::from("downstream/m/p0")),
                    ]),
                )]),
            ),
            ("permissions", map(&[("maxperm", maxperm)])),
        ])
    };
    assert!(def::compile(&flow(Value::from("write"))).is_ok());
    assert!(def::compile(&flow(Value::UInt(3))).is_ok());
    let e = def::compile(&flow(Value::UInt(2))).unwrap_err().to_string();
    assert!(e.contains("2 (read) < 3 (write)"), "{e}");
    assert!(def::compile(&flow(Value::from("config"))).is_err());
}

/// ADR 0075 and ADR 0076 together: a command the flow's guard refuses before it is sent fires
/// `error`, and the step of the block's `step` field goes `failed` with the refusal as its
/// message (the run ends `failed`).
#[tokio::test(flavor = "multi_thread")]
async fn a_refused_command_fails_its_step() {
    let e = env().await;
    let raw = map(&[
        ("id", Value::from("f")),
        (
            "nodes",
            map(&[
                (
                    "s",
                    map(&[("type", Value::from("step")), ("id", Value::from("cfg"))]),
                ),
                (
                    "call",
                    map(&[
                        ("type", Value::from("invoke")),
                        ("path", Value::from("downstream/m")),
                        ("action", Value::from("reset")),
                        ("step", Value::from("cfg")),
                    ]),
                ),
            ]),
        ),
        ("permissions", map(&[("maxperm", Value::from("write"))])),
    ]);
    let (d, ports) = def::compile(&raw).unwrap();
    let progress = wyrm_flow::progress::Progress::new(&d);
    let (ptx, _prx) = tokio::sync::mpsc::unbounded_channel();
    let refuse: nodes::CommandGuard = Arc::new(|_| false);
    let run = wyrm_flow::runtime::start(
        &d,
        &ports,
        &BTreeMap::new(),
        {
            let io = e.io.clone();
            Arc::new(move |_node, inject| Io {
                guard: Some(refuse.clone()),
                inject,
                ..io.clone()
            })
        },
        ptx,
        None,
        Probe::new(&d),
        &Mode::Live,
        Arc::new(wyrm_flow::runtime::FlowStats::default()),
        progress.clone(),
    )
    .unwrap();
    // the engine's `trigger` action: one run
    run.inboxes["call"].push_now("__trigger", good(Value::Null));
    let field = |v: &Value, path: &[&str]| {
        path.iter().try_fold(v.clone(), |v, k| match v {
            Value::Map(m) => m.get(*k).cloned(),
            _ => None,
        })
    };
    let mut seen = None;
    for _ in 0..100 {
        let v = progress.snapshot("main").unwrap();
        if field(&v, &["steps", "cfg", "state"]) == Some(Value::from("failed")) {
            seen = Some(v);
            break;
        }
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
    let v = seen.expect("the step failed");
    let Some(Value::Str(message)) = field(&v, &["steps", "cfg", "message"]) else {
        panic!("a message: {v:?}")
    };
    assert!(message.contains("no longer holds config"), "{message}");
    assert_eq!(field(&v, &["state"]), Some(Value::from("failed")));
    drop(run);
}
