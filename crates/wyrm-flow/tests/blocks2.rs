//! The second set of blocks (ADR 0040 §4, `docs/flow-blocks.md`), driven through
//! `input`/`tick`.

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
use wyrm_flow::nodes::{self, Io, Msg, Node, Out};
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

fn build(ty: &str, kv: &[(&str, Value)]) -> Box<dyn Node> {
    let c: BTreeMap<String, Value> = kv
        .iter()
        .map(|(k, v)| ((*k).to_owned(), v.clone()))
        .collect();
    nodes::ports(ty, &c).unwrap();
    nodes::build(ty, "f", "n", &c).unwrap()
}

fn good(v: impl Into<Value>) -> Msg {
    Msg::new(v.into(), Quality::Good, 1)
}

fn feed(n: &mut dyn Node, io: &Io, port: &str, msg: Msg) -> Vec<(String, Value)> {
    let mut out = Out::default();
    n.input(port, msg, io, &mut out);
    out.0
        .into_iter()
        .map(|(p, m)| (p.into_owned(), m.v.into_value()))
        .collect()
}

fn tick(n: &mut dyn Node) -> Vec<(String, Value)> {
    let mut out = Out::default();
    n.tick(1, &mut out);
    out.0
        .into_iter()
        .map(|(p, m)| (p.into_owned(), m.v.into_value()))
        .collect()
}

fn on(sent: &[(String, Value)], port: &str) -> Option<Value> {
    sent.iter().find(|(p, _)| p == port).map(|(_, v)| v.clone())
}

fn list(items: &[Value]) -> Value {
    Value::Array(items.to_vec())
}

fn texts(items: &[&str]) -> Value {
    Value::Array(items.iter().map(|s| Value::from(*s)).collect())
}

fn map(kv: &[(&str, Value)]) -> Value {
    Value::Map(
        kv.iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
    )
}

/// The value a block sends on `out` for `v` on `in`.
fn out_of(n: &mut dyn Node, io: &Io, v: impl Into<Value>) -> Option<Value> {
    on(&feed(n, io, "in", good(v)), "out")
}

#[tokio::test(flavor = "multi_thread")]
async fn text_blocks() {
    let e = env().await;
    let io = &e.io;
    // substring: from `start`, `length` characters (characters, not bytes)
    let mut s = build("substring", &[("start", Value::UInt(2))]);
    assert_eq!(out_of(&mut *s, io, "héllo wörld"), Some("llo wörld".into()));
    assert_eq!(
        on(&feed(&mut *s, io, "in.length", good(3u64)), "out"),
        Some("llo".into())
    );
    assert_eq!(out_of(&mut *s, io, 123456u64), Some("345".into()));
    assert_eq!(out_of(&mut *s, io, "ab"), Some("".into()));
    assert_eq!(out_of(&mut *s, io, Value::Null), Some(Value::Null));
    // replace: every occurrence, plain text
    let mut r = build("replace", &[("from", "a.".into()), ("to", "-".into())]);
    assert_eq!(out_of(&mut *r, io, "a.b a.c aXd"), Some("-b -c aXd".into()));
    assert_eq!(
        on(&feed(&mut *r, io, "in.from", good("")), "out"),
        Some("a.b a.c aXd".into()),
        "an empty text replaces nothing"
    );
    // a result past 4 KiB is null and bad
    let mut r = build(
        "replace",
        &[("from", "a".into()), ("to", "b".repeat(100).into())],
    );
    let mut out = Out::default();
    r.input("in", good("a".repeat(100)), io, &mut out);
    assert_eq!(out.0[0].1.v, Value::Null);
    assert_eq!(out.0[0].1.q, Quality::Bad);
    // split and join
    let mut sp = build("split", &[]);
    assert_eq!(
        out_of(&mut *sp, io, "a,b,,c"),
        Some(texts(&["a", "b", "", "c"]))
    );
    assert_eq!(
        on(&feed(&mut *sp, io, "in.separator", good("")), "out"),
        Some(texts(&["a,b,,c"]))
    );
    let mut sp = build("split", &[("separator", "/".into())]);
    assert_eq!(
        out_of(&mut *sp, io, "downstream/modbus/t1"),
        Some(texts(&["downstream", "modbus", "t1"]))
    );
    let mut out = Out::default();
    sp.input("in", good("/".repeat(2000)), io, &mut out);
    assert_eq!(
        (out.0[0].1.v.get().clone(), out.0[0].1.q),
        (Value::Null, Quality::Bad)
    );
    let mut j = build("join", &[("separator", "/".into())]);
    assert_eq!(
        out_of(
            &mut *j,
            io,
            list(&["downstream".into(), Value::UInt(7), Value::Null])
        ),
        Some("downstream/7/".into())
    );
    assert_eq!(out_of(&mut *j, io, "alone"), Some("alone".into()));
}

#[tokio::test(flavor = "multi_thread")]
async fn data_blocks() {
    let e = env().await;
    let io = &e.io;
    let names = texts(&["setpoint", "mode"]);
    let mut o = build("make_object", &[("inputs", names.clone())]);
    assert_eq!(
        on(&feed(&mut *o, io, "in.setpoint", good(21.5)), "out"),
        Some(map(&[
            ("setpoint", Value::Float(21.5)),
            ("mode", Value::Null)
        ]))
    );
    assert_eq!(
        on(&feed(&mut *o, io, "in.mode", good("auto")), "out"),
        Some(map(&[
            ("setpoint", Value::Float(21.5)),
            ("mode", "auto".into())
        ]))
    );
    let mut a = build("make_array", &[("inputs", names)]);
    feed(&mut *a, io, "in.mode", good("auto"));
    assert_eq!(
        on(&feed(&mut *a, io, "in.setpoint", good(1u64)), "out"),
        Some(list(&[Value::UInt(1), "auto".into()]))
    );
    // get: keys and indexes
    let doc = map(&[
        (
            "rows",
            list(&[map(&[("name", "t1".into())]), map(&[("name", "t2".into())])]),
        ),
        ("n", Value::UInt(2)),
    ]);
    let mut g = build("get", &[("path", "rows.1.name".into())]);
    assert_eq!(out_of(&mut *g, io, doc.clone()), Some("t2".into()));
    assert_eq!(
        on(&feed(&mut *g, io, "in.path", good("n")), "out"),
        Some(Value::UInt(2))
    );
    for missing in ["rows.5.name", "rows.x", "n.deeper", "nope"] {
        feed(&mut *g, io, "in.path", good("n"));
        assert_eq!(
            on(&feed(&mut *g, io, "in.path", good(missing)), "out"),
            Some(Value::Null),
            "{missing}"
        );
    }
    assert_eq!(
        on(&feed(&mut *g, io, "in.path", good("")), "out"),
        Some(doc)
    );
    // stats: the numbers of a list
    let mut s = build("stats", &[]);
    let sent = feed(
        &mut *s,
        io,
        "in",
        good(list(&[
            Value::UInt(4),
            "x".into(),
            Value::Float(1.0),
            "7".into(),
        ])),
    );
    assert_eq!(on(&sent, "min"), Some(Value::Float(1.0)));
    assert_eq!(on(&sent, "max"), Some(Value::Float(7.0)));
    assert_eq!(on(&sent, "avg"), Some(Value::Float(4.0)));
    assert_eq!(on(&sent, "sum"), Some(Value::Float(12.0)));
    assert_eq!(on(&sent, "count"), Some(Value::UInt(3)));
    let sent = feed(&mut *s, io, "in", good(list(&[])));
    assert_eq!(on(&sent, "avg"), Some(Value::Null));
    assert_eq!(on(&sent, "count"), Some(Value::UInt(0)));
    // select: the input at `index`
    let mut sel = build("select", &[("inputs", texts(&["a", "b", "c"]))]);
    feed(&mut *sel, io, "in.b", good("second"));
    assert_eq!(
        on(&feed(&mut *sel, io, "in.a", good("first")), "out"),
        Some("first".into())
    );
    assert_eq!(
        on(&feed(&mut *sel, io, "in.index", good(1u64)), "out"),
        Some("second".into())
    );
    for none in [Value::UInt(2), Value::UInt(9), Value::Int(-1)] {
        feed(&mut *sel, io, "in.index", good(0u64));
        assert_eq!(
            on(&feed(&mut *sel, io, "in.index", good(none.clone())), "out"),
            Some(Value::Null),
            "{none:?}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn event_blocks_never_act_on_a_start_value() {
    let e = env().await;
    let io = &e.io;
    let fired = |sent: &[(String, Value)], port: &str| on(sent, port).is_some();
    // changed: the first sample starts it, a different one is an event, the same one is not
    let mut c = build("changed", &[]);
    assert!(feed(&mut *c, io, "in", good(1u64)).is_empty());
    assert!(feed(&mut *c, io, "in", good(1u64)).is_empty());
    let sent = feed(&mut *c, io, "in", good(2u64));
    assert_eq!(
        on(&sent, "on_change"),
        Some(map(&[
            ("event", "on_change".into()),
            ("id", Value::UInt(1))
        ]))
    );
    // a start value is where it starts from, also after others
    assert!(feed(&mut *c, io, "in", good(9u64).at_start()).is_empty());
    assert!(feed(&mut *c, io, "in", good(9u64)).is_empty());
    // rising_edge: nothing before counts as false, so the first true is an edge
    let mut r = build("rising_edge", &[]);
    assert!(fired(&feed(&mut *r, io, "in", good(true)), "on_edge"));
    assert!(!fired(&feed(&mut *r, io, "in", good(true)), "on_edge"));
    assert!(!fired(&feed(&mut *r, io, "in", good(false)), "on_edge"));
    assert!(fired(&feed(&mut *r, io, "in", good(5u64)), "on_edge"));
    // but not a true that the start brought (a bool variable that is true)
    let mut r = build("rising_edge", &[]);
    assert!(!fired(
        &feed(&mut *r, io, "in", good(true).at_start()),
        "on_edge"
    ));
    assert!(!fired(&feed(&mut *r, io, "in", good(true)), "on_edge"));
    // falling_edge needs a true before
    let mut f = build("falling_edge", &[]);
    assert!(!fired(&feed(&mut *f, io, "in", good(false)), "on_edge"));
    feed(&mut *f, io, "in", good(true).at_start());
    assert!(fired(&feed(&mut *f, io, "in", good(false)), "on_edge"));
    // counter: every sample counts, a start value does not; reset; the count is its state
    let mut n = build(
        "counter",
        &[("step", Value::UInt(2)), ("initial", Value::UInt(10))],
    );
    assert_eq!(
        on(&feed(&mut *n, io, "in", good(true).at_start()), "out"),
        Some(Value::Int(10))
    );
    assert_eq!(
        on(&feed(&mut *n, io, "in", good(true)), "out"),
        Some(Value::Int(12))
    );
    assert_eq!(
        on(&feed(&mut *n, io, "in", good(true)), "out"),
        Some(Value::Int(14))
    );
    assert!(feed(&mut *n, io, "in", good(Value::Null)).is_empty());
    let mut again = build("counter", &[("step", Value::UInt(2))]);
    again.restore(&n.state().unwrap());
    assert_eq!(
        on(&feed(&mut *again, io, "in", good(1u64)), "out"),
        Some(Value::Int(16))
    );
    assert_eq!(
        on(&feed(&mut *n, io, "reset", good(true)), "out"),
        Some(Value::Int(10))
    );
    assert!(feed(&mut *n, io, "reset", good(false)).is_empty());
    // toggle
    let mut t = build("toggle", &[]);
    assert_eq!(
        on(&feed(&mut *t, io, "in", good(1u64)), "out"),
        Some(Value::Bool(true))
    );
    assert_eq!(
        on(&feed(&mut *t, io, "in", good(1u64)), "out"),
        Some(Value::Bool(false))
    );
    assert!(feed(&mut *t, io, "in", good(1u64).at_start()).is_empty());
    feed(&mut *t, io, "in", good(1u64));
    assert_eq!(
        on(&feed(&mut *t, io, "reset", good(true)), "out"),
        Some(Value::Bool(false))
    );
    // sample_and_hold: the value of `in` at the moment of `trigger`
    let mut h = build("sample_and_hold", &[]);
    assert!(feed(&mut *h, io, "in", good(1.5)).is_empty());
    assert_eq!(
        on(&feed(&mut *h, io, "trigger", good(true)), "out"),
        Some(Value::Float(1.5))
    );
    assert!(feed(&mut *h, io, "in", good(2.5)).is_empty());
    assert!(feed(&mut *h, io, "trigger", good(true).at_start()).is_empty());
    assert_eq!(
        on(&feed(&mut *h, io, "trigger", good(1u64)), "out"),
        Some(Value::Float(2.5))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn debounce_and_throttle() {
    let e = env().await;
    let io = &e.io;
    // debounce: the last value, once `ms` passed without another
    let mut d = build("debounce", &[("ms", Value::UInt(80))]);
    assert_eq!(d.tick_every(), None);
    assert!(feed(&mut *d, io, "in", good(1u64)).is_empty());
    assert_eq!(d.tick_every(), Some(Duration::from_millis(20)));
    tokio::time::sleep(Duration::from_millis(40)).await;
    assert!(tick(&mut *d).is_empty(), "too early");
    assert!(feed(&mut *d, io, "in", good(2u64)).is_empty());
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(
        tick(&mut *d).is_empty(),
        "the second sample started the wait again"
    );
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(on(&tick(&mut *d), "out"), Some(Value::UInt(2)));
    assert_eq!(d.tick_every(), None, "no clock while nothing waits");
    // throttle: the first at once, then the latest at the end of the period
    let mut t = build("throttle", &[("ms", Value::UInt(80))]);
    assert_eq!(
        on(&feed(&mut *t, io, "in", good(1u64)), "out"),
        Some(Value::UInt(1))
    );
    assert!(feed(&mut *t, io, "in", good(2u64)).is_empty());
    assert!(feed(&mut *t, io, "in", good(3u64)).is_empty());
    assert!(tick(&mut *t).is_empty());
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(on(&tick(&mut *t), "out"), Some(Value::UInt(3)));
    // after a quiet period the next one passes at once
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(
        on(&feed(&mut *t, io, "in", good(4u64)), "out"),
        Some(Value::UInt(4))
    );
    // `ms` from its port
    feed(&mut *d, io, "in.ms", good(400u64));
    feed(&mut *d, io, "in", good(5u64));
    assert_eq!(d.tick_every(), Some(Duration::from_millis(50)));
}

#[test]
fn the_second_set_is_in_the_catalog_with_ports_for_every_field() {
    let Value::Array(all) = wyrm_flow::catalog::value() else {
        panic!()
    };
    let entry = |ty: &str| {
        all.iter()
            .find_map(|v| match v {
                Value::Map(m) if m.get("type") == Some(&Value::from(ty)) => Some(m.clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("{ty} in the catalog"))
    };
    for ty in [
        "substring",
        "replace",
        "split",
        "join",
        "make_object",
        "make_array",
        "get",
        "stats",
        "changed",
        "rising_edge",
        "falling_edge",
        "counter",
        "toggle",
        "sample_and_hold",
        "select",
        "debounce",
        "throttle",
        "load_value",
        "list_children",
    ] {
        let e = entry(ty);
        assert!(matches!(e.get("category"), Some(Value::Str(c)) if !c.is_empty()));
        assert!(matches!(e.get("description"), Some(Value::Str(d)) if d.len() > 10));
        let Some(Value::Map(types)) = e.get("port_types") else {
            panic!("{ty}: port_types")
        };
        let Some(Value::Array(ins)) = e.get("inputs") else {
            panic!()
        };
        let Some(Value::Array(params)) = e.get("params") else {
            panic!()
        };
        for p in params {
            let Value::Map(p) = p else { panic!() };
            let Some(Value::Str(name)) = p.get("name") else {
                panic!()
            };
            // every field has a port, apart from the list of inputs and a scope
            if name != "inputs" && !name.ends_with("_scope") {
                let port = Value::from(format!("in.{name}"));
                assert_eq!(p.get("port"), Some(&port), "{ty}.{name}");
                assert!(ins.contains(&port), "{ty}.{name}");
            }
            assert_eq!(p.get("echo"), Some(&Value::Bool(true)), "{ty}.{name}");
        }
        for i in ins {
            let Value::Str(i) = i else { panic!() };
            assert!(types.contains_key(i), "{ty}: type of {i}");
        }
    }
    // a read field names its scope parameter
    let e = entry("list_children");
    let Some(Value::Array(params)) = e.get("params") else {
        panic!()
    };
    assert!(params.iter().any(|p| matches!(p, Value::Map(p)
        if p.get("name") == Some(&"path".into()) && p.get("scope") == Some(&"path_scope".into()))));
}

/// Security review 2026-11-10: a number from a port or from the config that is not finite, is
/// negative or is huge never panics a block and never becomes a duration, an index or a size.
#[tokio::test(flavor = "multi_thread")]
async fn numbers_from_ports_are_bounded() {
    let e = env().await;
    let io = &e.io;
    let wild = [
        Value::Float(f64::NAN),
        Value::Float(f64::INFINITY),
        Value::Float(f64::NEG_INFINITY),
        Value::Float(-1.0),
        Value::Int(i64::MIN),
        Value::Float(1e300),
        Value::UInt(u64::MAX),
        Value::from("NaN"),
        Value::from("inf"),
        Value::from("-inf"),
        Value::Null,
        Value::from("text"),
    ];
    // debounce and throttle: `ms` from the port, and from the config
    for ty in ["debounce", "throttle"] {
        for w in &wild {
            let mut n = build(ty, &[]);
            feed(&mut *n, io, "in.ms", good(w.clone()));
            feed(&mut *n, io, "in", good(1u64));
            feed(&mut *n, io, "in", good(2u64));
            let every = n.tick_every();
            assert!(
                every.is_none_or(|d| d <= Duration::from_millis(50)),
                "{ty} {w:?}: {every:?}"
            );
            tick(&mut *n);
            let mut n = build(ty, &[("ms", w.clone())]);
            feed(&mut *n, io, "in", good(1u64));
            feed(&mut *n, io, "in", good(2u64));
            let _ = n.tick_every();
            tick(&mut *n);
        }
    }
    // a NaN on the port leaves the last good `ms`; without one, the default of 500 ms holds
    let mut d = build("debounce", &[("ms", Value::UInt(80))]);
    feed(&mut *d, io, "in.ms", good(f64::NAN));
    assert_eq!(
        d.live_params().unwrap().1.get("ms"),
        Some(&Value::UInt(80)),
        "not stored"
    );
    let mut d = build("debounce", &[("ms", Value::Float(f64::NAN))]);
    feed(&mut *d, io, "in", good(1u64));
    assert_eq!(
        d.tick_every(),
        Some(Duration::from_millis(50)),
        "500 / 4, capped"
    );
    // substring, select, counter, get, round, stopwatch: every wild value on every number
    for w in &wild {
        let mut s = build("substring", &[]);
        feed(&mut *s, io, "in.start", good(w.clone()));
        feed(&mut *s, io, "in.length", good(w.clone()));
        let got = out_of(&mut *s, io, "héllo");
        assert!(
            matches!(&got, Some(Value::Str(t)) if t.len() <= 6) || got.is_none(),
            "substring {w:?}: {got:?}"
        );
        let mut sel = build("select", &[]);
        feed(&mut *sel, io, "in.0", good("first"));
        feed(&mut *sel, io, "in.index", good(w.clone()));
        let mut c = build("counter", &[]);
        feed(&mut *c, io, "in.step", good(w.clone()));
        feed(&mut *c, io, "in.initial", good(w.clone()));
        for _ in 0..3 {
            let sent = feed(&mut *c, io, "in", good(true));
            if let Some(v) = on(&sent, "out") {
                assert!(
                    v.as_f64().is_some_and(f64::is_finite),
                    "counter {w:?}: {v:?}"
                );
            }
        }
        let mut r = build("round", &[]);
        feed(&mut *r, io, "in.precision", good(w.clone()));
        feed(&mut *r, io, "in.min_precision", good(w.clone()));
        feed(&mut *r, io, "in", good(1.23456));
        let mut sw = build("stopwatch", &[("enabled", Value::Bool(true))]);
        for p in ["interval", "step", "modulo", "reset_value"] {
            feed(&mut *sw, io, &format!("in.{p}"), good(w.clone()));
        }
        tick(&mut *sw);
        tick(&mut *sw);
        let mut m = build("modulo", &[]);
        feed(&mut *m, io, "in.modulo", good(w.clone()));
        feed(&mut *m, io, "in", good(w.clone()));
        let mut st = build("stats", &[]);
        feed(&mut *st, io, "in", good(list(&[w.clone(), w.clone()])));
    }
    // a huge start and length give an empty text and a bounded one
    let mut s = build("substring", &[("start", Value::UInt(u64::MAX))]);
    assert_eq!(out_of(&mut *s, io, "abc"), Some("".into()));
    let mut s = build("substring", &[("length", Value::Float(1e300))]);
    let got = out_of(&mut *s, io, "x".repeat(10_000));
    assert!(
        matches!(&got, Some(Value::Str(t)) if t.len() == 4096),
        "{got:?}"
    );
    // a counter that would overflow to infinity stays where it is
    let mut c = build(
        "counter",
        &[
            ("step", Value::Float(1e308)),
            ("initial", Value::Float(1e308)),
        ],
    );
    let sent = feed(&mut *c, io, "in", good(true));
    assert_eq!(on(&sent, "out"), Some(Value::Float(1e308)));
    // get: a very long path, a very deep one and an index past the list
    let mut g = build("get", &[]);
    feed(&mut *g, io, "in", good(list(&[Value::UInt(1)])));
    for path in [
        "9".repeat(40),
        "a.".repeat(5000),
        "0.".repeat(2000),
        "-1".to_owned(),
    ] {
        feed(&mut *g, io, "in.path", good("0"));
        assert_eq!(
            on(&feed(&mut *g, io, "in.path", good(path.clone())), "out"),
            Some(Value::Null),
            "{}…",
            &path[..8.min(path.len())]
        );
    }
    // split and join stay within their bounds whatever the separator
    let mut sp = build("split", &[]);
    feed(&mut *sp, io, "in.separator", good("a"));
    let mut out = Out::default();
    sp.input("in", good("a".repeat(5000)), io, &mut out);
    assert_eq!(out.0[0].1.v, Value::Null);
    let mut j = build("join", &[("separator", "x".repeat(3000).into())]);
    let mut out = Out::default();
    j.input("in", good(texts(&["a", "b", "c"])), io, &mut out);
    assert_eq!(
        (out.0[0].1.v.get().clone(), out.0[0].1.q),
        (Value::Null, Quality::Bad)
    );
}

/// A node whose trigger port `port` the test feeds: `feed(sample)` puts the sample on the
/// port and tells whether the block fired.
type Fired<'a> = Box<dyn FnMut(Msg) -> bool + 'a>;

/// How the test sees that trigger port `port` of type `ty` fired. `None`: no case for it —
/// a new trigger port of the catalog needs one here.
fn trigger_case<'a>(ty: &'static str, port: &'static str, io: &'a Io) -> Option<Fired<'a>> {
    // a block of the logic set: `ready` gives it something a firing changes (a new value on
    // each turn), then a firing sends on `out`
    let logic = |kv: Vec<(&str, Value)>, ready: &'static str, out: &'static str| -> Fired<'a> {
        let mut n = build(ty, &kv);
        let mut turn = 0u64;
        Box::new(move |m| {
            turn += 1;
            feed(&mut *n, io, ready, good(turn));
            on(&feed(&mut *n, io, port, m), out).is_some()
        })
    };
    // a block that asks when it fires: it sends `sent` on its port at once
    let asks = |mut n: Box<dyn Node>, sent: &'static str| -> Fired<'a> {
        // a reader takes its key at the start
        n.start(io);
        Box::new(move |m| on(&feed(&mut *n, io, port, m), sent).is_some())
    };
    let pages: Vec<Value> = (0..9).map(|i| map(&[("v", Value::Int(i))])).collect();
    Some(match (ty, port) {
        ("counter", "reset") => logic(vec![], "in", "out"),
        ("sample_and_hold", "trigger") => logic(vec![], "in", "out"),
        ("table_recorder", "reset") => logic(vec![("inputs", texts(&["a"]))], "in.a", "out"),
        // a reset gives `reset_value`: another one each turn
        ("stopwatch", "reset") => logic(vec![], "in.reset_value", "out"),
        ("toggle", "reset") => {
            let mut n = build(ty, &[]);
            let mut turn = 0u64;
            Box::new(move |m| {
                // the toggle is on before the sample: a reset then sends `false`
                while on(&feed(&mut *n, io, "in", good(turn)), "out") != Some(Value::Bool(true)) {
                    turn += 1;
                }
                turn += 1;
                on(&feed(&mut *n, io, port, m), "out").is_some()
            })
        }
        ("event_gate", "reset") => {
            let mut n = build(ty, &[("inputs", texts(&["a"]))]);
            let mut turn = 0u64;
            Box::new(move |m| {
                // the gate has finished before the sample; only a reset opens it again
                turn += 2;
                feed(&mut *n, io, "in.a", good(turn));
                feed(&mut *n, io, port, m);
                on(&feed(&mut *n, io, "in.a", good(turn + 1)), "on_finish").is_some()
            })
        }
        ("table_page", _) => {
            let mut n = build(ty, &[("page_size", Value::UInt(1))]);
            feed(&mut *n, io, "in", good(list(&pages)));
            Box::new(move |m| {
                // from the middle page every move leads to another page
                feed(&mut *n, io, "in.page", good(4u64));
                on(&feed(&mut *n, io, port, m), "current_page").is_some()
            })
        }
        ("date_range", _) => {
            let mut n = build(ty, &[]);
            feed(&mut *n, io, "in", good("2026-10"));
            Box::new(move |m| on(&feed(&mut *n, io, port, m), "this_range").is_some())
        }
        ("invoke" | "set", "trigger") => {
            let mut cfg: BTreeMap<String, Value> =
                [("path".to_owned(), Value::from("downstream/m/p0"))].into();
            if ty == "invoke" {
                cfg.insert("action".into(), "count".into());
            }
            nodes::ports(ty, &cfg).unwrap();
            let mut node = cfg.clone();
            node.insert("type".into(), ty.into());
            let d = wyrm_flow::def::parse(&map(&[
                ("id", "f".into()),
                ("nodes", map(&[("n", Value::Map(node))])),
            ]))
            .unwrap();
            // a capture node: it says `sent` and sends nothing
            let mode = nodes::Mode::Preview(nodes::Sandbox {
                probe: wyrm_flow::watch::Probe::new(&d),
                site: "test".into(),
                flow: "f".into(),
            });
            let mut n = nodes::build_with(ty, "f", "n", &cfg, None, &mode).unwrap();
            // the value a `set` writes
            feed(&mut *n, io, "in", good(1u64));
            asks(n, "sent")
        }
        ("load_value" | "load_history" | "get_node", "trigger") => {
            asks(build(ty, &[("key", "downstream/m/p0".into())]), "last_run")
        }
        ("list_children", "trigger") => {
            asks(build(ty, &[("path", "downstream/m".into())]), "last_run")
        }
        // no variable runs here: a firing is refused at once with `error`
        ("table_add_row", "trigger") => asks(
            build(
                ty,
                &[
                    ("table", "t".into()),
                    ("row", map(&[("a", Value::UInt(1))])),
                ],
            ),
            "error",
        ),
        ("table_edit_rows", "trigger") => asks(
            build(
                ty,
                &[
                    ("table", "t".into()),
                    ("cells", map(&[("a", Value::UInt(1))])),
                ],
            ),
            "error",
        ),
        ("table_remove_rows", "trigger") => asks(build(ty, &[("table", "t".into())]), "error"),
        ("run", "start") => {
            let (d, _) = wyrm_flow::def::compile(&map(&[
                ("id", "f".into()),
                ("version", Value::UInt(1)),
                ("nodes", map(&[("n", map(&[("type", "run".into())]))])),
            ]))
            .unwrap();
            let progress = wyrm_flow::progress::Progress::new(&d);
            let mut n = build(ty, &[]);
            n.progress(&progress);
            // a firing starts the pipeline's next run
            let run = move || match progress.snapshot("main") {
                Some(Value::Map(m)) => m.get("run").cloned(),
                _ => None,
            };
            Box::new(move |m| {
                let before = run();
                feed(&mut *n, io, port, m);
                run() != before
            })
        }
        _ => return None,
    })
}

/// ADR 0077 §2: every trigger port fires by one rule: never a start sample, a constant sample,
/// a null or a sample of quality `bad`; an event `{event, id}` always; any other value only
/// when it differs from the one before it on the port. The ports come from the catalog
/// (`trigger::inputs`), so a new trigger port is checked here or the test fails.
#[tokio::test(flavor = "multi_thread")]
async fn every_trigger_port_fires_by_one_rule() {
    let e = env().await;
    let io = &e.io;
    let event = |id: u64| map(&[("event", "trigger".into()), ("id", Value::UInt(id))]);
    let bad = |v: Value| Msg::new(v, Quality::Bad, 1);
    let mut ports = 0;
    for t in wyrm_flow::catalog::types() {
        for port in wyrm_flow::trigger::inputs(t.ty) {
            let (ty, port) = (t.ty, *port);
            let Some(mut fired) = trigger_case(ty, port, io) else {
                panic!("{ty}.{port} is a trigger port with no case in trigger_case()")
            };
            ports += 1;
            // a start sample and a sample made of constants give the port its value, no more
            assert!(!fired(good(true).at_start()), "{ty}.{port}: start");
            assert!(!fired(good(true).of_constants()), "{ty}.{port}: constant");
            // the value the start left there again: nothing happened
            assert!(!fired(good(true)), "{ty}.{port}: the same value");
            assert!(!fired(good(Value::Null)), "{ty}.{port}: null");
            // another value fires, the same again does not
            assert!(fired(good(true)), "{ty}.{port}: a new value");
            assert!(!fired(good(true)), "{ty}.{port}: repeated");
            assert!(fired(good(false)), "{ty}.{port}: false is a value");
            // a bad sample fires nothing, a value or an event (spec 06, "Trigger ports")
            assert!(!fired(bad(Value::UInt(7))), "{ty}.{port}: a bad value");
            assert!(!fired(bad(event(9))), "{ty}.{port}: a bad event");
            // an event always does
            assert!(fired(good(event(1))), "{ty}.{port}: an event");
            assert!(fired(good(event(2))), "{ty}.{port}: the next event");
            // an event born at the start never
            assert!(
                !fired(good(event(3)).at_start()),
                "{ty}.{port}: an event at start"
            );
        }
    }
    // the ports ADR 0077 §2 lists: 7 `trigger` + 3 of the editors, 5 `reset`, 4 + 2 moves, `start`
    assert_eq!(ports, 22);
}

/// ADR 0077 §1: `table_add_row` with no row to add (no `row`, an empty one, or a sample on
/// `in.row` that is no map) answers `error` at once (`invalid_parameter`), before it asks its
/// variable; a switched-off editor does nothing.
#[tokio::test(flavor = "multi_thread")]
async fn an_editor_with_an_empty_row_is_refused() {
    let e = env().await;
    let io = &e.io;
    let fire = |n: &mut dyn Node, id: u64| {
        let ev = map(&[("event", "go".into()), ("id", Value::UInt(id))]);
        on(&feed(n, io, "trigger", good(ev)), "error")
    };
    let said = |error: Option<Value>| match error {
        Some(Value::Map(m)) => (m.get("code").cloned(), m.get("message").cloned()),
        _ => (None, None),
    };
    let invalid = Some(Value::UInt(u64::from(
        wyrm_core::Status::InvalidParameter.code(),
    )));
    let no_row = Some(Value::from("row: a map {<column>: <cell>}"));
    for cfg in [
        vec![("table", "t".into())],
        vec![("table", "t".into()), ("row", map(&[]))],
        vec![("table", "t".into()), ("row", Value::Null)],
    ] {
        let mut n = build("table_add_row", &cfg);
        assert_eq!(said(fire(&mut *n, 1)), (invalid.clone(), no_row.clone()));
    }
    // a row from the port, then a sample that is none
    let mut n = build("table_add_row", &[("table", "t".into())]);
    feed(&mut *n, io, "in.row", good(map(&[("a", Value::UInt(1))])));
    let (code, message) = said(fire(&mut *n, 1));
    assert_ne!(
        message, no_row,
        "a row: the refusal is the missing variable"
    );
    assert_eq!(
        code,
        Some(Value::UInt(u64::from(wyrm_core::Status::NotFound.code())))
    );
    feed(&mut *n, io, "in.row", good("not a row"));
    assert_eq!(said(fire(&mut *n, 2)), (invalid, no_row));
    feed(&mut *n, io, "in.enabled", good(false));
    assert_eq!(fire(&mut *n, 3), None);
}

/// The catalog as JSON, one type per line, for the fixtures of clients (an editor's tests
/// read such a dump). A tool, not a check:
/// `WYRM_FLOW_CATALOG_OUT=<file> cargo test -p wyrm-flow --test blocks2 catalog_as_json_lines -- --ignored`.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "a tool: writes the catalog as JSON lines to WYRM_FLOW_CATALOG_OUT"]
async fn catalog_as_json_lines() {
    let path = std::env::var("WYRM_FLOW_CATALOG_OUT").expect("WYRM_FLOW_CATALOG_OUT=<file>");
    let e = env().await;
    let Value::Array(types) = wyrm_flow::catalog::value() else {
        panic!("the catalog is a list")
    };
    let mut text = String::new();
    for ty in &types {
        let mut j = build("json_stringify", &[]);
        let line = match out_of(&mut *j, &e.io, ty.clone()) {
            Some(Value::Str(line)) => line,
            other => panic!("no JSON for {ty:?}: {other:?}"),
        };
        assert!(!line.contains('\n'));
        text.push_str(&line);
        text.push('\n');
    }
    std::fs::write(&path, text).unwrap();
    println!("{} types → {path}", types.len());
}

/// ADR 0077 §2 and §5: what the catalog says for an editor about triggers and columns.
#[test]
fn the_catalog_names_roles_and_column_hints() {
    let Value::Array(types) = wyrm_flow::catalog::value() else {
        panic!("the catalog is a list")
    };
    let ty = |name: &str| -> Value {
        types
            .iter()
            .find(|t| matches!(t, Value::Map(m) if m.get("type") == Some(&name.into())))
            .cloned()
            .unwrap_or_else(|| panic!("{name} in the catalog"))
    };
    let at = |v: &Value, k: &str| -> Value {
        match v {
            Value::Map(m) => m.get(k).cloned().unwrap_or(Value::Null),
            _ => Value::Null,
        }
    };
    let param = |t: &Value, name: &str| -> Value {
        let Value::Array(ps) = at(t, "params") else {
            panic!("params")
        };
        ps.iter()
            .find(|p| at(p, "name") == name.into())
            .cloned()
            .unwrap_or_else(|| panic!("param {name}"))
    };
    // every type has a kind; the kinds and roles agree with `trigger::inputs`/`events`
    for t in &types {
        let Value::Map(t) = t else { panic!("a map") };
        let Some(Value::Str(name)) = t.get("type") else {
            panic!("type")
        };
        let kind = t.get("kind").cloned().unwrap_or(Value::Null);
        assert!(
            ["trigger", "binding", "mixed"]
                .iter()
                .any(|k| kind == (*k).into()),
            "{name}: kind {kind:?}"
        );
        let roles = t.get("roles").cloned().unwrap_or(Value::Null);
        for p in wyrm_flow::trigger::inputs(name) {
            assert_eq!(at(&roles, p), "trigger".into(), "{name}.{p}");
        }
        for p in wyrm_flow::trigger::events(name) {
            assert_eq!(at(&roles, p), "event".into(), "{name}.{p}");
        }
        if kind == "binding".into() {
            assert_eq!(roles, Value::Null, "{name}: a binding block has no roles");
        }
    }
    assert_eq!(at(&ty("add"), "kind"), "binding".into());
    assert_eq!(at(&ty("counter"), "kind"), "mixed".into());
    assert_eq!(at(&ty("invoke"), "kind"), "mixed".into());
    for name in [
        "table_add_row",
        "table_edit_rows",
        "table_remove_rows",
        "sample_and_hold",
        "run",
    ] {
        assert_eq!(at(&ty(name), "kind"), "trigger".into(), "{name}");
    }
    // a column of the table on a port
    let sort = param(&ty("table_sort"), "column");
    assert_eq!(at(&sort, "editor"), "column".into());
    assert_eq!(at(&sort, "of"), "in".into());
    let join = ty("table_join");
    assert_eq!(at(&param(&join, "left_column"), "of"), "left".into());
    assert_eq!(at(&param(&join, "right_column"), "of"), "right".into());
    let cols = param(&ty("table_select_columns"), "columns");
    assert_eq!(at(&cols, "editor"), "columns".into());
    // the items of a list parameter: the filter's conditions
    let filter = ty("table_filter");
    let Value::Array(items) = at(&param(&filter, "conditions"), "items") else {
        panic!("items")
    };
    let item = |k: &str| {
        items
            .iter()
            .find(|i| at(i, "key") == k.into())
            .cloned()
            .unwrap_or_else(|| panic!("item {k}"))
    };
    assert_eq!(at(&item("column"), "editor"), "column".into());
    assert_eq!(at(&item("column"), "of"), "in".into());
    assert!(matches!(at(&item("op"), "choices"), Value::Array(c) if c.contains(&"between".into())));
    assert_eq!(at(&at(&filter, "dyn_inputs"), "prefix"), "value.".into());
    assert_eq!(at(&at(&filter, "dyn_inputs"), "index"), Value::Bool(true));
    // an editor names its table variable; its columns come from that variable
    let edit = ty("table_edit_rows");
    let table = param(&edit, "table");
    assert_eq!(at(&table, "editor"), "node_ref".into());
    assert_eq!(at(&table, "of_type"), "table".into());
    assert_eq!(
        at(&at(&param(&edit, "cells"), "keys"), "editor"),
        "column".into()
    );
    assert_eq!(
        at(&at(&param(&edit, "cells"), "keys"), "of"),
        "table".into()
    );
    assert_eq!(at(&at(&edit, "dyn_inputs"), "prefix"), "cell.".into());
    assert!(matches!(at(&edit, "dyn_inputs_more"), Value::Array(m) if m.len() == 1));
    // repeat: the label column and the columns bound to inputs
    let repeat = ty("repeat");
    assert_eq!(at(&param(&repeat, "key"), "editor"), "column".into());
    assert_eq!(
        at(&at(&param(&repeat, "columns"), "values"), "editor"),
        "column".into()
    );
    // suggestions
    assert!(
        matches!(at(&param(&ty("table_rollup"), "interval"), "suggestions"), Value::Array(s) if !s.is_empty())
    );
    // the blocks that name columns say when one is missing
    for name in [
        "table_group_by",
        "table_aggregate",
        "table_sort",
        "table_join",
        "table_filter",
    ] {
        assert!(
            matches!(at(&ty(name), "outputs"), Value::Array(o) if o.contains(&"error".into())),
            "{name}: an error output"
        );
    }
}
