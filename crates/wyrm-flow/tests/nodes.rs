//! Node type rules (wiki "Типи нод"), driven directly through `input`/`tick`.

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

fn cfg(kv: &[(&str, Value)]) -> BTreeMap<String, Value> {
    kv.iter()
        .map(|(k, v)| ((*k).to_owned(), v.clone()))
        .collect()
}

fn build(ty: &str, kv: &[(&str, Value)]) -> Box<dyn Node> {
    let c = cfg(kv);
    nodes::ports(ty, &c).unwrap();
    nodes::build(ty, "f", "n", &c).unwrap()
}

fn m(v: impl Into<Value>, q: Quality, t: u64) -> Msg {
    Msg::new(v.into(), q, t)
}

fn g(v: f64, t: u64) -> Msg {
    m(v, Quality::Good, t)
}

fn feed(n: &mut dyn Node, io: &Io, port: &str, msg: Msg) -> Vec<(String, Msg)> {
    let mut out = Out::default();
    n.input(port, msg, io, &mut out);
    out.0
        .into_iter()
        .map(|(p, m)| (p.into_owned(), m))
        .collect()
}

fn tick(n: &mut dyn Node, now: u64) -> Vec<(String, Msg)> {
    let mut out = Out::default();
    n.tick(now, &mut out);
    out.0
        .into_iter()
        .map(|(p, m)| (p.into_owned(), m))
        .collect()
}

fn num(o: &(String, Msg)) -> f64 {
    o.1.v.as_f64().unwrap()
}

const S: u64 = 1_000_000;

#[tokio::test(flavor = "multi_thread")]
async fn alarm_high_low_hysteresis_and_event() {
    let e = env().await;
    let mut a = build(
        "alarm",
        &[
            ("high", Value::Float(100.0)),
            ("low", Value::Float(10.0)),
            ("hysteresis", Value::Float(5.0)),
        ],
    );
    assert!(feed(a.as_mut(), &e.io, "in", g(50.0, 1)).is_empty());
    let out = feed(a.as_mut(), &e.io, "in", g(101.0, 2));
    assert_eq!(out.len(), 2);
    assert_eq!(out[0].0, "out");
    assert_eq!(out[0].1.v, Value::Bool(true));
    assert_eq!(out[1].0, "event");
    let Value::Map(ev) = &*out[1].1.v else {
        panic!()
    };
    assert_eq!(ev["edge"], Value::from("rising"));
    assert_eq!(ev["value"], Value::Float(101.0));
    assert_eq!(ev["t"], Value::UInt(2));
    // inside hysteresis band: still active
    assert!(feed(a.as_mut(), &e.io, "in", g(97.0, 3)).is_empty());
    let out = feed(a.as_mut(), &e.io, "in", g(94.0, 4));
    assert_eq!(out[0].1.v, Value::Bool(false));
    let Value::Map(ev) = &*out[1].1.v else {
        panic!()
    };
    assert_eq!(ev["edge"], Value::from("falling"));
    // low side
    assert_eq!(
        feed(a.as_mut(), &e.io, "in", g(5.0, 5))[0].1.v,
        Value::Bool(true)
    );
    assert!(feed(a.as_mut(), &e.io, "in", g(14.0, 6)).is_empty());
    assert_eq!(
        feed(a.as_mut(), &e.io, "in", g(16.0, 7))[0].1.v,
        Value::Bool(false)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn alarm_delays() {
    let e = env().await;
    let mut a = build(
        "alarm",
        &[
            ("high", Value::Float(100.0)),
            ("delay_s", Value::Float(2.0)),
            ("return_delay_s", Value::Float(1.0)),
        ],
    );
    assert!(a.tick_every().is_some());
    assert!(
        feed(a.as_mut(), &e.io, "in", g(150.0, 10 * S)).is_empty(),
        "pending"
    );
    assert!(tick(a.as_mut(), 11 * S).is_empty());
    let out = tick(a.as_mut(), 12 * S);
    assert_eq!(out[0].1.v, Value::Bool(true));
    assert_eq!(out[0].1.t, 12 * S);
    // return delay; a relapse cancels the pending clear
    assert!(feed(a.as_mut(), &e.io, "in", g(50.0, 20 * S)).is_empty());
    assert!(feed(a.as_mut(), &e.io, "in", g(150.0, 20 * S + 1)).is_empty());
    assert!(
        tick(a.as_mut(), 22 * S).is_empty(),
        "pending clear cancelled"
    );
    assert!(feed(a.as_mut(), &e.io, "in", g(50.0, 30 * S)).is_empty());
    assert_eq!(tick(a.as_mut(), 31 * S)[0].1.v, Value::Bool(false));
}

#[tokio::test(flavor = "multi_thread")]
async fn alarm_on_bad() {
    let e = env().await;
    let bad = m(0.0, Quality::Bad, 5);
    let mut hold = build("alarm", &[("high", Value::Float(1.0))]);
    feed(hold.as_mut(), &e.io, "in", g(5.0, 1));
    assert!(
        feed(hold.as_mut(), &e.io, "in", bad.clone()).is_empty(),
        "hold"
    );
    let mut clear = build(
        "alarm",
        &[("high", Value::Float(1.0)), ("on_bad", "clear".into())],
    );
    feed(clear.as_mut(), &e.io, "in", g(5.0, 1));
    assert_eq!(
        feed(clear.as_mut(), &e.io, "in", bad.clone())[0].1.v,
        Value::Bool(false)
    );
    let mut raise = build(
        "alarm",
        &[("high", Value::Float(1.0)), ("on_bad", "raise".into())],
    );
    assert_eq!(
        feed(raise.as_mut(), &e.io, "in", bad)[0].1.v,
        Value::Bool(true)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn latch_manual_and_auto() {
    let e = env().await;
    let mut man = build("latch", &[]);
    assert_eq!(
        feed(man.as_mut(), &e.io, "in", m(true, Quality::Good, 1))[0]
            .1
            .v,
        Value::Bool(true)
    );
    assert!(
        feed(man.as_mut(), &e.io, "in", m(false, Quality::Good, 2)).is_empty(),
        "manual holds"
    );
    assert_eq!(
        feed(man.as_mut(), &e.io, "reset", m(true, Quality::Good, 3))[0]
            .1
            .v,
        Value::Bool(false)
    );
    let mut auto = build("latch", &[("reset", "auto".into())]);
    feed(auto.as_mut(), &e.io, "in", m(true, Quality::Good, 1));
    assert_eq!(
        feed(auto.as_mut(), &e.io, "in", m(false, Quality::Good, 2))[0]
            .1
            .v,
        Value::Bool(false)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn deadband_abs_pct_quality() {
    let e = env().await;
    let mut d = build("deadband", &[("abs", Value::Float(1.0))]);
    assert_eq!(feed(d.as_mut(), &e.io, "in", g(10.0, 1)).len(), 1);
    assert!(feed(d.as_mut(), &e.io, "in", g(10.5, 2)).is_empty());
    assert_eq!(feed(d.as_mut(), &e.io, "in", g(11.0, 3)).len(), 1);
    assert_eq!(
        feed(d.as_mut(), &e.io, "in", m(11.0, Quality::Uncertain, 4)).len(),
        1,
        "quality change passes"
    );
    let mut p = build("deadband", &[("pct", Value::Float(10.0))]);
    feed(p.as_mut(), &e.io, "in", g(100.0, 1));
    assert!(feed(p.as_mut(), &e.io, "in", g(105.0, 2)).is_empty());
    assert_eq!(feed(p.as_mut(), &e.io, "in", g(111.0, 3)).len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn window_tumbling() {
    let e = env().await;
    let mut w = build(
        "window",
        &[("size_s", Value::Float(10.0)), ("fn", "avg".into())],
    );
    assert!(w.tick_every().is_some());
    assert!(feed(w.as_mut(), &e.io, "in", g(1.0, 100 * S)).is_empty());
    feed(w.as_mut(), &e.io, "in", g(3.0, 105 * S));
    assert!(tick(w.as_mut(), 109 * S).is_empty());
    let out = tick(w.as_mut(), 110 * S);
    assert_eq!(num(&out[0]), 2.0);
    assert_eq!(out[0].1.t, 110 * S, "t = window end");
    assert_eq!(out[0].1.q, Quality::Good);
    // <50 % good → uncertain
    feed(w.as_mut(), &e.io, "in", m(1.0, Quality::Uncertain, 111 * S));
    feed(w.as_mut(), &e.io, "in", m(1.0, Quality::Uncertain, 112 * S));
    feed(w.as_mut(), &e.io, "in", g(1.0, 113 * S));
    assert_eq!(tick(w.as_mut(), 120 * S)[0].1.q, Quality::Uncertain);
}

#[tokio::test(flavor = "multi_thread")]
async fn window_sliding_fns() {
    let e = env().await;
    let run = |f: &str| {
        let mut w = build(
            "window",
            &[
                ("kind", "sliding".into()),
                ("size_s", Value::Float(10.0)),
                ("fn", f.into()),
            ],
        );
        let mut last = 0.0;
        for (i, x) in [2.0, 8.0, 5.0].iter().enumerate() {
            let out = feed(w.as_mut(), &e.io, "in", g(*x, (i as u64) * S));
            // `rate` needs two samples
            if let Some(o) = out.first() {
                last = num(o);
            }
        }
        last
    };
    assert_eq!(run("avg"), 5.0);
    assert_eq!(run("min"), 2.0);
    assert_eq!(run("max"), 8.0);
    assert_eq!(run("sum"), 15.0);
    assert_eq!(run("count"), 3.0);
    assert_eq!(run("rate"), 1.5, "(5-2)/2 s");
    // old samples leave the sliding window
    let mut w = build(
        "window",
        &[
            ("kind", "sliding".into()),
            ("size_s", Value::Float(1.0)),
            ("fn", "count".into()),
        ],
    );
    feed(w.as_mut(), &e.io, "in", g(1.0, 0));
    let out = feed(w.as_mut(), &e.io, "in", g(1.0, 5 * S));
    assert_eq!(num(&out[0]), 1.0);
}

#[tokio::test(flavor = "multi_thread")]
async fn delay_filter_scale_timer() {
    let e = env().await;
    let mut d = build("delay", &[("ms", Value::UInt(50))]);
    assert!(feed(d.as_mut(), &e.io, "in", g(7.0, 1)).is_empty());
    let now = wyrm_link_sdk::now_us();
    assert!(tick(d.as_mut(), now).is_empty());
    let out = tick(d.as_mut(), now + 60_000);
    assert_eq!(num(&out[0]), 7.0);

    let mut f = build("filter", &[("expr", "v > 10".into())]);
    assert!(feed(f.as_mut(), &e.io, "in", g(5.0, 1)).is_empty());
    assert_eq!(feed(f.as_mut(), &e.io, "in", g(15.0, 1)).len(), 1);

    let mut s = build(
        "scale",
        &[("k", Value::Float(2.0)), ("b", Value::Float(1.0))],
    );
    let out = feed(s.as_mut(), &e.io, "in", m(3.0, Quality::Uncertain, 9));
    assert_eq!(num(&out[0]), 7.0);
    assert_eq!(out[0].1.q, Quality::Uncertain);
    assert_eq!(out[0].1.t, 9);
    // ADR 0038: effective parameters, the defaults included; a range port changes one, a
    // sample that is not a finite number does not
    let (rev, p) = s.live_params().unwrap();
    assert_eq!(p.get("k"), Some(&Value::Float(2.0)));
    assert_eq!(p.get("output_max"), Some(&Value::UInt(100)));
    feed(s.as_mut(), &e.io, "in.input_max", g(10.0, 1));
    feed(s.as_mut(), &e.io, "in.input_min", m("x", Quality::Good, 1));
    let (rev2, p) = s.live_params().unwrap();
    assert_eq!(rev2, rev + 1);
    assert_eq!(p.get("input_max"), Some(&Value::Float(10.0)));
    assert_eq!(p.get("input_min"), Some(&Value::UInt(0)));

    let mut t = build("timer", &[("period_ms", Value::UInt(100))]);
    assert_eq!(t.tick_every(), Some(std::time::Duration::from_millis(100)));
    assert_eq!(tick(t.as_mut(), 1)[0].1.v, Value::UInt(1));
    assert_eq!(tick(t.as_mut(), 2)[0].1.v, Value::UInt(2));
}

fn expr(e: &str, trigger: &str, quality: &str) -> Box<dyn Node> {
    build(
        "expression",
        &[
            ("inputs", Value::Array(vec!["a".into(), "b".into()])),
            ("expr", e.into()),
            ("trigger", trigger.into()),
            ("quality", quality.into()),
        ],
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn expression_trigger_quality_time() {
    let e = env().await;
    let mut any = expr("a.v + b.v", "any", "worst");
    assert!(
        feed(any.as_mut(), &e.io, "in.a", g(1.0, 5)).is_empty(),
        "b not seen yet"
    );
    let out = feed(any.as_mut(), &e.io, "in.b", m(2.0, Quality::Uncertain, 9));
    assert_eq!(num(&out[0]), 3.0);
    assert_eq!(out[0].1.q, Quality::Uncertain, "worst");
    assert_eq!(out[0].1.t, 9, "t = max input t");
    assert_eq!(
        feed(any.as_mut(), &e.io, "in.a", g(10.0, 7)).len(),
        1,
        "any: one fresh input"
    );

    let mut all = expr("a.v + b.v", "all", "ignore");
    feed(all.as_mut(), &e.io, "in.a", g(1.0, 1));
    let out = feed(all.as_mut(), &e.io, "in.b", m(1.0, Quality::Bad, 1));
    assert_eq!(out[0].1.q, Quality::Good, "ignore");
    assert!(
        feed(all.as_mut(), &e.io, "in.a", g(2.0, 2)).is_empty(),
        "all: b not fresh"
    );
    assert_eq!(feed(all.as_mut(), &e.io, "in.b", g(2.0, 3)).len(), 1);

    let mut custom = expr("#{ v: a.v * 10, q: 1 }", "any", "custom");
    feed(custom.as_mut(), &e.io, "in.a", g(2.0, 1));
    let out = feed(custom.as_mut(), &e.io, "in.b", g(0.0, 1));
    assert_eq!(num(&out[0]), 20.0);
    assert_eq!(out[0].1.q, Quality::Uncertain);

    let mut unit = expr("if a.v > 100 { a.v } else { () }", "any", "worst");
    feed(unit.as_mut(), &e.io, "in.a", g(1.0, 1));
    assert!(
        feed(unit.as_mut(), &e.io, "in.b", g(1.0, 1)).is_empty(),
        "() emits nothing"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn expression_state_persists_and_restores() {
    let e = env().await;
    let mut x = expr("state.n = (state.n ?? 0) + 1; state.n", "any", "worst");
    feed(x.as_mut(), &e.io, "in.a", g(0.0, 1));
    for i in 1..=3 {
        let out = feed(x.as_mut(), &e.io, "in.b", g(0.0, 1));
        assert_eq!(out[0].1.v, Value::UInt(i));
    }
    let st = x.state().unwrap();
    let mut y = expr("state.n = (state.n ?? 0) + 1; state.n", "any", "worst");
    y.restore(&st);
    feed(y.as_mut(), &e.io, "in.a", g(0.0, 1));
    assert_eq!(
        feed(y.as_mut(), &e.io, "in.b", g(0.0, 1))[0].1.v,
        Value::UInt(4)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn state_round_trips() {
    let e = env().await;
    // alarm
    let mut a = build("alarm", &[("high", Value::Float(1.0))]);
    feed(a.as_mut(), &e.io, "in", g(5.0, 1));
    let mut a2 = build("alarm", &[("high", Value::Float(1.0))]);
    a2.restore(&a.state().unwrap());
    assert!(
        feed(a2.as_mut(), &e.io, "in", g(5.0, 2)).is_empty(),
        "already active"
    );
    // latch
    let mut l = build("latch", &[]);
    feed(l.as_mut(), &e.io, "in", m(true, Quality::Good, 1));
    let mut l2 = build("latch", &[]);
    l2.restore(&l.state().unwrap());
    assert_eq!(
        feed(l2.as_mut(), &e.io, "reset", m(true, Quality::Good, 2))[0]
            .1
            .v,
        Value::Bool(false)
    );
    // deadband
    let mut d = build("deadband", &[("abs", Value::Float(1.0))]);
    feed(d.as_mut(), &e.io, "in", g(10.0, 1));
    let mut d2 = build("deadband", &[("abs", Value::Float(1.0))]);
    d2.restore(&d.state().unwrap());
    assert!(feed(d2.as_mut(), &e.io, "in", g(10.2, 2)).is_empty());
    // window
    let mut w = build(
        "window",
        &[("size_s", Value::Float(10.0)), ("fn", "sum".into())],
    );
    feed(w.as_mut(), &e.io, "in", g(4.0, 100 * S));
    let mut w2 = build(
        "window",
        &[("size_s", Value::Float(10.0)), ("fn", "sum".into())],
    );
    w2.restore(&w.state().unwrap());
    feed(w2.as_mut(), &e.io, "in", g(6.0, 101 * S));
    assert_eq!(num(&tick(w2.as_mut(), 110 * S)[0]), 10.0);
}

/// ADR 0038 §5a (spec 06 0.2.17): the older node types take a parameter on `in.<p>`; the
/// config gives the start, the last good sample wins, a sample that is not a finite number in
/// the parameter's bounds is ignored, and the effective value shows in `live_params`.
#[tokio::test(flavor = "multi_thread")]
async fn parameter_ports_of_the_older_types() {
    use std::time::Duration;
    let e = env().await;
    let param = |n: &dyn Node, p: &str| n.live_params().and_then(|(_, m)| m.get(p).cloned());
    // scale: k and b
    let mut s = build("scale", &[("k", Value::Float(2.0))]);
    assert!(feed(s.as_mut(), &e.io, "in.k", g(3.0, 1)).is_empty());
    feed(s.as_mut(), &e.io, "in.b", g(1.0, 1));
    feed(s.as_mut(), &e.io, "in.b", m("x", Quality::Good, 1));
    assert_eq!(num(&feed(s.as_mut(), &e.io, "in", g(2.0, 1))[0]), 7.0);
    assert_eq!(param(s.as_ref(), "k"), Some(Value::Float(3.0)));
    assert_eq!(param(s.as_ref(), "b"), Some(Value::Float(1.0)));
    // deadband: abs
    let mut d = build("deadband", &[("abs", Value::UInt(1))]);
    feed(d.as_mut(), &e.io, "in", g(10.0, 1));
    feed(d.as_mut(), &e.io, "in.abs", g(5.0, 1));
    assert!(feed(d.as_mut(), &e.io, "in", g(12.0, 2)).is_empty());
    assert_eq!(feed(d.as_mut(), &e.io, "in", g(16.0, 3)).len(), 1);
    feed(d.as_mut(), &e.io, "in.pct", g(50.0, 1));
    assert_eq!(param(d.as_ref(), "pct"), Some(Value::Float(50.0)));
    // alarm: high, and a delay that needs the clock it had none of
    let mut a = build("alarm", &[("high", Value::UInt(10))]);
    assert_eq!(a.tick_every(), None);
    feed(a.as_mut(), &e.io, "in.high", g(20.0, 1));
    assert!(feed(a.as_mut(), &e.io, "in", g(15.0, 1)).is_empty());
    feed(a.as_mut(), &e.io, "in.delay_s", g(1.0, 1));
    assert_eq!(a.tick_every(), Some(Duration::from_millis(50)));
    feed(a.as_mut(), &e.io, "in.delay_s", g(-1.0, 1));
    assert_eq!(param(a.as_ref(), "delay_s"), Some(Value::Float(1.0)));
    assert!(
        feed(a.as_mut(), &e.io, "in", g(25.0, S)).is_empty(),
        "delayed"
    );
    assert_eq!(tick(a.as_mut(), 2 * S + 1)[0].1.v, Value::Bool(true));
    for p in ["low", "hysteresis", "return_delay_s"] {
        feed(a.as_mut(), &e.io, &format!("in.{p}"), g(2.0, 1));
        assert_eq!(param(a.as_ref(), p), Some(Value::Float(2.0)), "{p}");
    }
    // delay: ms
    let mut dl = build("delay", &[("ms", Value::UInt(50))]);
    feed(dl.as_mut(), &e.io, "in.ms", g(5.0, 1));
    assert_eq!(dl.tick_every(), Some(Duration::from_millis(5)));
    feed(dl.as_mut(), &e.io, "in.ms", g(-5.0, 1));
    assert_eq!(param(dl.as_ref(), "ms"), Some(Value::Float(5.0)));
    // window: size_s, more than 0
    let mut w = build("window", &[("size_s", Value::Float(0.5))]);
    assert_eq!(w.tick_every(), Some(Duration::from_millis(500)));
    feed(w.as_mut(), &e.io, "in.size_s", g(0.2, 1));
    feed(w.as_mut(), &e.io, "in.size_s", g(0.0, 1));
    assert_eq!(w.tick_every(), Some(Duration::from_millis(200)));
    // timer: period_ms, at least 10
    let mut t = build("timer", &[("period_ms", Value::UInt(100))]);
    feed(t.as_mut(), &e.io, "in.period_ms", g(50.0, 1));
    feed(t.as_mut(), &e.io, "in.period_ms", g(5.0, 1));
    assert_eq!(t.tick_every(), Some(Duration::from_millis(50)));
    assert_eq!(param(t.as_ref(), "period_ms"), Some(Value::Float(50.0)));
}

/// ADR 0040 §1: a key from `in.key` is read only inside the node's scope; the old read ends
/// first (`out` null and uncertain), a refused value gives `error`, and two changes are at
/// least 100 ms apart with the latest winning.
#[tokio::test(flavor = "multi_thread")]
async fn a_source_takes_its_key_from_a_port_inside_its_scope() {
    use std::time::Duration;
    let e = env().await;
    let param = |n: &dyn Node, p: &str| n.live_params().and_then(|(_, m)| m.get(p).cloned());
    let on = |sent: &[(String, Msg)], port: &str| {
        sent.iter()
            .find(|(p, _)| p == port)
            .map(|(_, m)| (m.v.get().clone(), m.q))
    };
    for ty in ["subscribe", "liveliness"] {
        let mut n = build(ty, &[("key_scope", "downstream/m/*".into())]);
        n.start(&e.io);
        assert_eq!(n.tick_every(), None);
        // a key inside the scope: the read starts, the output is unknown until its sample
        let sent = feed(
            n.as_mut(),
            &e.io,
            "in.key",
            m("downstream/m/p0", Quality::Good, 1),
        );
        assert_eq!(
            on(&sent, "out"),
            Some((Value::Null, Quality::Uncertain)),
            "{ty}"
        );
        assert_eq!(on(&sent, "error"), None, "{ty}: no error before, none now");
        assert_eq!(param(n.as_ref(), "key"), Some("downstream/m/p0".into()));
        // the same key again changes nothing
        tokio::time::sleep(Duration::from_millis(120)).await;
        assert!(feed(
            n.as_mut(),
            &e.io,
            "in.key",
            m("downstream/m/p0", Quality::Good, 1)
        )
        .is_empty());
        // outside the scope: refused, nothing read
        let sent = feed(
            n.as_mut(),
            &e.io,
            "in.key",
            m("downstream/x/p0", Quality::Good, 1),
        );
        let (why, _) = on(&sent, "error").unwrap();
        assert!(
            matches!(&why, Value::Str(w) if w.contains("outside the scope")),
            "{why:?}"
        );
        assert_eq!(on(&sent, "out"), Some((Value::Null, Quality::Uncertain)));
        assert_eq!(param(n.as_ref(), "key"), Some(Value::Null));
        // within 100 ms a change waits; the latest one is taken at the tick
        assert!(feed(
            n.as_mut(),
            &e.io,
            "in.key",
            m("downstream/m/**", Quality::Good, 1)
        )
        .is_empty());
        assert!(feed(
            n.as_mut(),
            &e.io,
            "in.key",
            m("downstream/m/p0", Quality::Good, 1)
        )
        .is_empty());
        assert_eq!(n.tick_every(), Some(Duration::from_millis(100)));
        assert!(tick(n.as_mut(), 1).is_empty(), "too early");
        tokio::time::sleep(Duration::from_millis(120)).await;
        let sent = tick(n.as_mut(), 1);
        assert_eq!(
            on(&sent, "error"),
            Some((Value::Null, Quality::Good)),
            "{ty}"
        );
        assert_eq!(param(n.as_ref(), "key"), Some("downstream/m/p0".into()));
        assert_eq!(n.tick_every(), None);
        // a wildcard, another site, a value that is not a text: refused
        for bad in [
            Value::from("downstream/m/*"),
            Value::from("wy/other/downstream/m/p0"),
            Value::from("sys/audit"),
            Value::UInt(7),
        ] {
            tokio::time::sleep(Duration::from_millis(110)).await;
            let sent = feed(
                n.as_mut(),
                &e.io,
                "in.key",
                m(bad.clone(), Quality::Good, 1),
            );
            assert!(
                matches!(on(&sent, "error"), Some((Value::Str(_), _)) | None),
                "{bad:?}"
            );
            assert_eq!(param(n.as_ref(), "key"), Some(Value::Null), "{bad:?}");
        }
        // null: reads nothing, and that is no error
        tokio::time::sleep(Duration::from_millis(110)).await;
        let sent = feed(
            n.as_mut(),
            &e.io,
            "in.key",
            m(Value::Null, Quality::Good, 1),
        );
        assert_eq!(on(&sent, "error"), Some((Value::Null, Quality::Good)));
    }
    // a sample of a read that ended is dropped
    let mut n = build(
        "subscribe",
        &[
            ("key", "downstream/m/p0".into()),
            ("key_scope", "downstream/m/*".into()),
        ],
    );
    n.start(&e.io);
    assert_eq!(feed(n.as_mut(), &e.io, "__src.0", g(1.0, 1)).len(), 1);
    feed(
        n.as_mut(),
        &e.io,
        "in.key",
        m("downstream/m/p1", Quality::Good, 1),
    );
    assert!(feed(n.as_mut(), &e.io, "__src.0", g(2.0, 2)).is_empty());
    assert_eq!(feed(n.as_mut(), &e.io, "__src.1", g(3.0, 3)).len(), 1);
    // without a scope a key from the port is refused (the compiler refuses the edge before)
    let mut n = build("subscribe", &[("key", "downstream/m/p0".into())]);
    n.start(&e.io);
    let sent = feed(
        n.as_mut(),
        &e.io,
        "in.key",
        m("downstream/m/p1", Quality::Good, 1),
    );
    assert!(matches!(on(&sent, "error"), Some((Value::Str(w), _)) if w.contains("no scope")));
}

/// `quality: custom` (docs/flow-blocks.md "Quality from a script"): the quality is the
/// result's `q` as a code or a name; anything else is `bad`, never `good`.
#[tokio::test(flavor = "multi_thread")]
async fn expression_custom_quality_never_opens_to_good() {
    let e = env().await;
    let cases = [
        ("#{ v: 1, q: 0.9 }", Quality::Bad),
        ("#{ v: 1, q: -1 }", Quality::Bad),
        ("#{ v: 1, q: 0.0 / 0.0 }", Quality::Bad),
        ("#{ v: 1, q: 1000000000 }", Quality::Bad),
        ("#{ v: 1, q: 0.0 }", Quality::Bad),
        ("#{ v: 1, q: \"worse\" }", Quality::Bad),
        ("#{ v: 1, q: () }", Quality::Bad),
        ("#{ v: 1 }", Quality::Bad),
        ("1", Quality::Bad),
        ("#{ w: 1, q: 0 }", Quality::Bad),
        ("#{ v: 1, q: \"bad\" }", Quality::Bad),
        ("#{ v: 1, q: \"uncertain\" }", Quality::Uncertain),
        ("#{ v: 1, q: \"good\" }", Quality::Good),
        ("#{ v: 1, q: 0 }", Quality::Good),
        ("#{ v: 1, q: 1 }", Quality::Uncertain),
        ("#{ v: 1, q: 2 }", Quality::Bad),
    ];
    for (script, want) in cases {
        let mut x = expr(script, "any", "custom");
        feed(x.as_mut(), &e.io, "in.a", g(1.0, 1));
        let out = feed(x.as_mut(), &e.io, "in.b", g(1.0, 1));
        assert_eq!(out.len(), 1, "{script}");
        assert_eq!(out[0].1.q, want, "{script}");
    }
}

fn result(kv: &[(&str, Value)]) -> Value {
    Value::Map(
        kv.iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
    )
}

fn error_code(out: &[(String, Msg)]) -> Option<Value> {
    out.iter()
        .find(|(p, _)| p == "error")
        .and_then(|(_, m)| match &*m.v {
            Value::Map(e) => e.get("code").cloned(),
            _ => None,
        })
}

const INTERNAL_ERROR: u64 = 0x25;

/// A failed read whose answer has no valid error code reports `internal_error`, never
/// `ok`; a read answer without a valid `q` is `bad`.
#[tokio::test(flavor = "multi_thread")]
async fn a_reader_answer_without_a_code_or_quality_is_never_ok() {
    let e = env().await;
    let reader = || {
        build(
            "load_value",
            &[
                ("key", Value::from("downstream/m/p0")),
                ("auto_run", Value::Bool(false)),
            ],
        )
    };
    for code in [
        None,
        Some(Value::UInt(0)),
        Some(Value::Float(0.9)),
        Some(Value::Int(-1)),
        Some(Value::from("ok")),
        Some(Value::from("nonsense")),
    ] {
        let mut r = reader();
        let mut kv = vec![("message", Value::from("lost"))];
        if let Some(c) = &code {
            kv.push(("code", c.clone()));
        }
        let out = feed(
            r.as_mut(),
            &e.io,
            "__result.0",
            m(result(&kv), Quality::Bad, 1),
        );
        assert_eq!(
            error_code(&out),
            Some(Value::UInt(INTERNAL_ERROR)),
            "{code:?}"
        );
    }
    // a valid error code, as a code or a name, passes as it is
    for code in [Value::UInt(0x28), Value::from("timeout")] {
        let mut r = reader();
        let out = feed(
            r.as_mut(),
            &e.io,
            "__result.0",
            m(result(&[("code", code.clone())]), Quality::Bad, 1),
        );
        assert_eq!(error_code(&out), Some(Value::UInt(0x28)), "{code:?}");
    }
    for (q, want) in [
        (None, Quality::Bad),
        (Some(Value::Float(0.9)), Quality::Bad),
        (Some(Value::from("bad")), Quality::Bad),
        (Some(Value::from("uncertain")), Quality::Uncertain),
        (Some(Value::UInt(0)), Quality::Good),
    ] {
        let mut r = reader();
        let mut kv = vec![("v", Value::Float(1.0))];
        if let Some(q) = &q {
            kv.push(("q", q.clone()));
        }
        let out = feed(
            r.as_mut(),
            &e.io,
            "__result.0",
            m(result(&kv), Quality::Good, 1),
        );
        let got = out.iter().find(|(p, _)| p == "out").map(|(_, m)| m.q);
        assert_eq!(got, Some(want), "{q:?}");
    }
}

/// A failed command whose answer has no valid error code reports `internal_error`, never
/// `ok`; a user-defined error code (spec 04 `0x40..=0x4F`) passes as it is.
#[tokio::test(flavor = "multi_thread")]
async fn a_command_answer_without_a_code_is_never_ok() {
    let e = env().await;
    for ty in ["invoke", "set"] {
        let mut kv: Vec<(&str, Value)> = vec![("path", Value::from("downstream/m/p0"))];
        if ty == "invoke" {
            kv.push(("action", Value::from("count")));
        }
        for (code, want) in [
            (None, INTERNAL_ERROR),
            (Some(Value::UInt(0)), INTERNAL_ERROR),
            (Some(Value::UInt(0x02)), INTERNAL_ERROR),
            (Some(Value::Float(0.9)), INTERNAL_ERROR),
            (Some(Value::Int(-1)), INTERNAL_ERROR),
            (Some(Value::UInt(300)), INTERNAL_ERROR),
            (Some(Value::from("ok")), INTERNAL_ERROR),
            (Some(Value::UInt(0x21)), 0x21),
            (Some(Value::from("busy")), 0x24),
            (Some(Value::UInt(0x41)), 0x41),
        ] {
            let mut c = build(ty, &kv);
            let mut r = vec![("seq", Value::UInt(0)), ("message", Value::from("no"))];
            if let Some(code) = &code {
                r.push(("code", code.clone()));
            }
            let out = feed(
                c.as_mut(),
                &e.io,
                "__result",
                m(result(&r), Quality::Bad, 1),
            );
            assert_eq!(error_code(&out), Some(Value::UInt(want)), "{ty} {code:?}");
        }
    }
}
