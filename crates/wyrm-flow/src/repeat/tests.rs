//! The `repeat` block at compile time (ADR 0076 §1): the model in the definition, the
//! refusals, the cycle check through its halves, the progress of its instances.

use super::*;
use crate::def::{self, DefError};
use crate::progress::{Progress, StepError, StepState, DEFAULT_PIPELINE};

fn map(kv: &[(&str, Value)]) -> Value {
    Value::Map(
        kv.iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
    )
}

fn s(x: &str) -> Value {
    Value::from(x)
}

fn arr(items: &[&str]) -> Value {
    Value::Array(items.iter().map(|x| s(x)).collect())
}

fn edge(a: &str, b: &str) -> Value {
    arr(&[a, b])
}

/// A block `job`: a step `work` and an action block that reports into it, run by the input
/// `n` (on `in`); its output `result` is the action's result.
fn job(extra_nodes: &[(&str, Value)], extra_edges: &[Value]) -> Value {
    let mut nodes = vec![
        ("work", map(&[("type", s("step")), ("id", s("work"))])),
        (
            "call",
            map(&[
                ("type", s("invoke")),
                ("path", s("downstream/mock")),
                ("action", s("count")),
                ("step", s("work")),
            ]),
        ),
    ];
    nodes.extend(extra_nodes.iter().cloned());
    map(&[
        ("nodes", map(&nodes)),
        ("edges", Value::Array(extra_edges.to_vec())),
        (
            "inputs",
            Value::Array(vec![map(&[("name", s("n")), ("to", s("call.in"))])]),
        ),
        (
            "outputs",
            Value::Array(vec![map(&[
                ("name", s("result")),
                ("from", s("call.result")),
            ])]),
        ),
    ])
}

fn flow(block: Value, nodes: &[(&str, Value)], edges: &[Value]) -> Value {
    map(&[
        ("id", s("f")),
        ("blocks", map(&[("job", block)])),
        ("nodes", map(nodes)),
        ("edges", Value::Array(edges.to_vec())),
        ("permissions", map(&[("maxperm", s("write"))])),
    ])
}

fn repeat(columns: &[(&str, Value)]) -> Value {
    map(&[
        ("type", s(TYPE)),
        ("block", s("job")),
        ("columns", map(columns)),
    ])
}

fn get<'a>(v: &'a Value, path: &[&str]) -> Option<&'a Value> {
    path.iter().try_fold(v, |v, k| match v {
        Value::Map(m) => m.get(*k),
        _ => None,
    })
}

#[test]
fn the_block_is_compiled_once_as_a_model() {
    let def = def::compile(&flow(
        job(&[], &[]),
        &[("r", repeat(&[("n", s("n"))]))],
        &[],
    ))
    .unwrap();
    let (d, ports) = def;
    let r = &d.repeats["r"];
    assert_eq!(r.block, "job");
    assert_eq!(r.nodes, ["call", "work"]);
    assert_eq!(r.inputs["n"][0].node, "call");
    assert_eq!(r.outputs[0].0, "result");
    assert!(d.nodes.contains_key("r/call") && d.nodes.contains_key("r"));
    assert_eq!(d.repeat_of("r/call"), Some("r"));
    assert_eq!(d.repeat_of("r"), None);
    assert_eq!(d.running().count(), 1);
    // the deploy proofs cover the block's targets, computed once
    let targets = crate::command_targets(&d.raw, "s").unwrap();
    assert_eq!(targets, ["wy/s/downstream/mock/~act/count"]);
    // `n` comes from a column: no shared input
    assert_eq!(ports["r"].input(&shared_port("n")), None);
    // an input no column gives is shared by every instance
    let (_, ports) = def::compile(&flow(job(&[], &[]), &[("r", repeat(&[]))], &[])).unwrap();
    assert!(ports["r"].input("shared.n").is_some());
}

#[test]
fn what_cannot_run_once_per_row_is_refused() {
    for (ty, node) in [
        ("run", map(&[("type", s("run"))])),
        ("publish", map(&[("type", s("publish")), ("node", s("x"))])),
    ] {
        let e = def::compile(&flow(
            job(&[("bad", node)], &[]),
            &[("r", repeat(&[]))],
            &[],
        ))
        .unwrap_err();
        assert!(
            matches!(&e, DefError::InRepeat { inner, ty: t, .. } if inner == "r/bad" && t == ty),
            "{e}"
        );
    }
    let e = def::compile(&flow(
        job(&[], &[]),
        &[("r", repeat(&[("x", s("x"))]))],
        &[],
    ))
    .unwrap_err();
    assert!(matches!(e, DefError::RepeatColumn { .. }), "{e}");
    let e = def::compile(&flow(
        job(&[], &[]),
        &[("r", map(&[("type", s(TYPE))]))],
        &[],
    ))
    .unwrap_err();
    assert!(matches!(e, DefError::RepeatBlock { .. }), "{e}");
    let mut other = repeat(&[]);
    if let Value::Map(m) = &mut other {
        m.insert("block".into(), s("nope"));
    }
    let e = def::compile(&flow(job(&[], &[]), &[("r", other)], &[])).unwrap_err();
    assert!(matches!(e, DefError::UnknownBlock { .. }), "{e}");
    // a step of every row named from outside the repeated block
    let e = def::compile(&flow(
        job(&[], &[]),
        &[
            ("r", repeat(&[])),
            (
                "rep",
                map(&[("type", s("step_report")), ("step", s("r/work"))]),
            ),
        ],
        &[],
    ))
    .unwrap_err();
    assert!(
        matches!(&e, DefError::Steps(StepError::IntoRepeat { repeat, .. }) if repeat == "r"),
        "{e}"
    );
    // a reporter inside may name a step of the flow outside
    def::compile(&flow(
        job(
            &[(
                "out",
                map(&[("type", s("step_report")), ("step", s("total"))]),
            )],
            &[edge("call.ok", "out.done")],
        ),
        &[
            ("r", repeat(&[])),
            ("total", map(&[("type", s("step")), ("id", s("total"))])),
        ],
        &[],
    ))
    .unwrap();
}

#[test]
fn the_cycle_check_covers_an_instance_and_the_repeat() {
    // inside: the step's `changed` runs the action that reports into the same step
    let e = def::compile(&flow(
        job(&[], &[edge("work.changed", "call.trigger")]),
        &[("r", repeat(&[]))],
        &[],
    ))
    .unwrap_err();
    assert!(
        matches!(&e, DefError::Cycle { cycle } if cycle.iter().any(|n| n == "r/work")),
        "{e}"
    );
    // the repeat's own path, in to out, is no cycle
    def::compile(&flow(
        job(&[], &[]),
        &[
            ("r", repeat(&[("n", s("n"))])),
            ("pub", map(&[("type", s("publish")), ("node", s("o"))])),
        ],
        &[edge("r.out", "pub.in")],
    ))
    .unwrap();
}

#[test]
fn a_cycle_through_the_repeat_is_refused() {
    let e = def::compile(&flow(
        job(&[], &[]),
        &[
            ("r", repeat(&[])),
            (
                "x",
                map(&[
                    ("type", s("expression")),
                    ("inputs", arr(&["a"])),
                    ("expr", s("a")),
                ]),
            ),
        ],
        &[edge("r.count", "x.in.a"), edge("x.out", "r.shared.n")],
    ))
    .unwrap_err();
    assert!(
        matches!(&e, DefError::Cycle { cycle } if cycle.iter().any(|n| n == "r")),
        "{e}"
    );
}

#[test]
fn a_key_becomes_one_segment() {
    assert_eq!(segment("edge-01"), "edge-01");
    assert_eq!(segment("tank_a.1"), "tank_a.1");
    assert_eq!(segment("a/b"), "a%2Fb");
    assert_eq!(segment("a%2Fb"), "a%252Fb");
    assert_eq!(segment("ü"), "%C3%BC");
    assert_eq!(decode::row_key(&Value::UInt(7)), Some("7".into()));
    assert_eq!(decode::row_key(&s("")), None);
    assert_eq!(decode::row_key(&Value::Null), None);
    assert_eq!(
        decode::row_key(&s(&"k".repeat(MAX_KEY))).map(|k| k.len()),
        Some(MAX_KEY)
    );
    assert_eq!(decode::row_key(&s(&"k".repeat(MAX_KEY + 1))), None);
    assert_eq!(decode::output_port("__o12.result"), Some((12, "result")));
    assert_eq!(decode::output_port("__o.result"), None);
}

/// Instance steps come and go with their key; the run ends by its instance steps; the map
/// carries the aggregate of each repeated step.
#[test]
fn instance_steps_follow_their_keys() {
    let (d, _) = def::compile(&flow(
        job(&[], &[]),
        &[
            ("r", repeat(&[("n", s("n"))])),
            ("last", map(&[("type", s("step")), ("id", s("last"))])),
        ],
        &[],
    ))
    .unwrap();
    let p = Progress::new(&d);
    let snap = || p.snapshot(DEFAULT_PIPELINE).unwrap();
    // the model's step is no step of its own
    assert!(get(&snap(), &["steps", "r/work"]).is_none());
    assert_eq!(
        get(&snap(), &["repeated", "r/work", "instances"]),
        Some(&Value::UInt(0))
    );
    for k in ["a", "b", "c/d"] {
        p.add_instance("r", &segment(k), k);
    }
    assert_eq!(
        get(&snap(), &["steps", "r/c%2Fd/work", "state"]),
        Some(&s("pending"))
    );
    assert_eq!(
        get(&snap(), &["repeated", "r/work", "keys", "c/d"]),
        Some(&s("r/c%2Fd/work"))
    );
    assert_eq!(p.resolve("r/a/call", "work").as_deref(), Some("r/a/work"));
    p.report("last", Some(StepState::Running), None, 0);
    p.report("last", Some(StepState::Done), None, 0);
    for k in ["a", "b"] {
        p.report(&format!("r/{k}/work"), Some(StepState::Running), None, 0);
        p.report(&format!("r/{k}/work"), Some(StepState::Done), None, 0);
    }
    p.report("r/c%2Fd/work", Some(StepState::Running), None, 0);
    let v = snap();
    assert_eq!(get(&v, &["state"]), Some(&s("running")));
    assert_eq!(
        get(&v, &["repeated", "r/work", "done"]),
        Some(&Value::UInt(2))
    );
    assert_eq!(
        get(&v, &["repeated", "r/work", "running"]),
        Some(&Value::UInt(1))
    );
    assert_eq!(
        get(&v, &["repeated", "r/work", "state"]),
        Some(&s("running"))
    );
    // the running instance's key goes: its step leaves and the run ends done
    p.remove_instance("r", "c%2Fd");
    let v = snap();
    assert!(get(&v, &["steps", "r/c%2Fd/work"]).is_none());
    assert_eq!(get(&v, &["state"]), Some(&s("done")));
    assert_eq!(
        get(&v, &["repeated", "r/work", "instances"]),
        Some(&Value::UInt(2))
    );
    assert_eq!(get(&v, &["repeated", "r/work", "state"]), Some(&s("done")));
    assert_eq!(p.instances("r").len(), 2);
    // a failed instance fails the run once none runs
    p.report("r/a/work", Some(StepState::Running), None, 0);
    p.report("r/a/work", Some(StepState::Failed), None, 0);
    let v = snap();
    assert_eq!(get(&v, &["state"]), Some(&s("failed")));
    assert_eq!(
        get(&v, &["repeated", "r/work", "failed"]),
        Some(&Value::UInt(1))
    );
}

/// After a run ended, one changed row opens a new run (no `run` block): every step is
/// `pending` again, also the steps of rows that did not change, and the run waits for them.
/// A table that is one run must change a cell of every row (say a batch column).
#[test]
fn a_new_run_waits_for_every_instance() {
    let (d, _) = def::compile(&flow(
        job(&[], &[]),
        &[("r", repeat(&[("n", s("n"))]))],
        &[],
    ))
    .unwrap();
    let p = Progress::new(&d);
    let snap = || p.snapshot(DEFAULT_PIPELINE).unwrap();
    for k in ["a", "b"] {
        p.add_instance("r", k, k);
    }
    for k in ["a", "b"] {
        p.report(&format!("r/{k}/work"), Some(StepState::Running), None, 0);
        p.report(&format!("r/{k}/work"), Some(StepState::Done), None, 0);
    }
    assert_eq!(get(&snap(), &["state"]), Some(&s("done")));
    assert_eq!(get(&snap(), &["run"]), Some(&Value::UInt(1)));
    // only a's row changed: its command reports again
    p.report("r/a/work", Some(StepState::Running), None, 0);
    p.report("r/a/work", Some(StepState::Done), None, 0);
    let v = snap();
    assert_eq!(get(&v, &["run"]), Some(&Value::UInt(2)));
    assert_eq!(
        get(&v, &["steps", "r/b/work", "state"]),
        Some(&s("pending"))
    );
    assert_eq!(get(&v, &["state"]), Some(&s("running")));
    assert_eq!(
        get(&v, &["repeated", "r/work", "done"]),
        Some(&Value::UInt(1))
    );
    // a new key in a finished run adds a pending step and leaves the run as it is
    p.report("r/b/work", Some(StepState::Running), None, 0);
    p.report("r/b/work", Some(StepState::Done), None, 0);
    assert_eq!(get(&snap(), &["state"]), Some(&s("done")));
    p.add_instance("r", "c", "c");
    let v = snap();
    assert_eq!(get(&v, &["state"]), Some(&s("done")));
    assert_eq!(
        get(&v, &["steps", "r/c/work", "state"]),
        Some(&s("pending"))
    );
}
