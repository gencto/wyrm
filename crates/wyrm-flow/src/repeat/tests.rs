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
fn rows_and_labels() {
    assert_eq!(row_number("0"), Some(0));
    assert_eq!(row_number("12"), Some(12));
    assert_eq!(row_number("012"), None, "one row, one id");
    assert_eq!(row_number(""), None);
    assert_eq!(row_number("a"), None);
    assert_eq!(
        instance_of(["r", "a1/q"], "r/3/call"),
        Some(("r", 3, "call".to_owned()))
    );
    assert_eq!(instance_of(["r"], "r/3"), Some(("r", 3, String::new())));
    assert_eq!(
        instance_of(["r", "a1/q"], "a1/q/0/b1/x"),
        Some(("a1/q", 0, "b1/x".to_owned()))
    );
    assert_eq!(instance_of(["r"], "r/call"), None, "a node of the model");
    assert_eq!(instance_of(["r"], "rx/1/call"), None);
    assert_eq!(decode::label(&Value::UInt(7)), Some("7".into()));
    assert_eq!(decode::label(&s("")), None);
    assert_eq!(decode::label(&Value::Null), None);
    let long = "ü".repeat(MAX_LABEL + 5);
    assert_eq!(
        decode::label(&s(&long)).map(|l| l.chars().count()),
        Some(MAX_LABEL),
        "a label is cut by characters"
    );
    assert_eq!(decode::output_port("__o12.result"), Some((12, "result")));
    assert_eq!(decode::output_port("__o.result"), None);
}

/// Instance steps come and go with their rows; the run ends by its instance steps; the map
/// carries the aggregate of each repeated step, its rows in row order with their labels.
#[test]
fn instance_steps_follow_their_rows() {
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
    // rows 0..=10 (10 sorts after 2 as a number), two with one label: labels are no identity
    for row in 0..=10u64 {
        let label = match row {
            0 | 1 => Some("tank"),
            2 => None,
            _ => Some("other"),
        };
        p.add_instance("r", row, label);
    }
    assert_eq!(
        get(&snap(), &["steps", "r/2/work", "state"]),
        Some(&s("pending"))
    );
    let rows = match get(&snap(), &["repeated", "r/work", "rows"]) {
        Some(Value::Array(a)) => a.clone(),
        other => panic!("rows: {other:?}"),
    };
    assert_eq!(rows.len(), 11);
    assert_eq!(get(&rows[2], &["row"]), Some(&Value::UInt(2)));
    assert_eq!(get(&rows[2], &["step"]), Some(&s("r/2/work")));
    assert_eq!(get(&rows[2], &["label"]), None);
    assert_eq!(get(&rows[1], &["label"]), Some(&s("tank")));
    assert_eq!(get(&rows[10], &["step"]), Some(&s("r/10/work")));
    p.set_label("r", 2, Some("new"));
    assert_eq!(
        get(&snap(), &["repeated", "r/work", "rows"]).and_then(|r| match r {
            Value::Array(a) => get(&a[2], &["label"]).cloned(),
            _ => None,
        }),
        Some(s("new"))
    );
    for row in 3..=10u64 {
        p.remove_instance("r", row);
    }
    assert_eq!(p.resolve("r/0/call", "work").as_deref(), Some("r/0/work"));
    p.report("last", Some(StepState::Running), None, 0);
    p.report("last", Some(StepState::Done), None, 0);
    for row in [0, 1] {
        p.report(&format!("r/{row}/work"), Some(StepState::Running), None, 0);
        p.report(&format!("r/{row}/work"), Some(StepState::Done), None, 0);
    }
    p.report("r/2/work", Some(StepState::Running), None, 0);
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
    // the running instance's row goes (a shorter table): its step leaves, the run ends done
    p.remove_instance("r", 2);
    let v = snap();
    assert!(get(&v, &["steps", "r/2/work"]).is_none());
    assert_eq!(get(&v, &["state"]), Some(&s("done")));
    assert_eq!(
        get(&v, &["repeated", "r/work", "instances"]),
        Some(&Value::UInt(2))
    );
    assert_eq!(get(&v, &["repeated", "r/work", "state"]), Some(&s("done")));
    assert_eq!(p.instances("r"), std::collections::BTreeSet::from([0, 1]));
    // a failed instance fails the run once none runs
    p.report("r/0/work", Some(StepState::Running), None, 0);
    p.report("r/0/work", Some(StepState::Failed), None, 0);
    let v = snap();
    assert_eq!(get(&v, &["state"]), Some(&s("failed")));
    assert_eq!(
        get(&v, &["repeated", "r/work", "failed"]),
        Some(&Value::UInt(1))
    );
}

/// A block `reader`: a `map` block whose `column.n` runs the action (on `in`), and whose row
/// number is the block's output `at`.
fn reader(read_only: bool) -> Value {
    map(&[
        (
            "nodes",
            map(&[
                (
                    "row",
                    map(&[("type", s(map::TYPE)), ("columns", arr(&["n"]))]),
                ),
                (
                    "call",
                    map(&[
                        ("type", s("invoke")),
                        ("path", s("downstream/mock")),
                        ("action", s("count")),
                    ]),
                ),
                ("hold", map(&[("type", s("sample_and_hold"))])),
            ]),
        ),
        (
            "edges",
            Value::Array(vec![
                edge("row.column.n", "call.in"),
                edge("row.index", "hold.in"),
            ]),
        ),
        (
            "inputs",
            Value::Array(vec![map(&[
                ("name", s("n")),
                ("to", s("call.in")),
                ("read_only", Value::Bool(read_only)),
            ])]),
        ),
        (
            "outputs",
            Value::Array(vec![map(&[("name", s("at")), ("from", s("hold.out"))])]),
        ),
    ])
}

#[test]
fn a_map_block_in_the_model() {
    let (d, ports) = def::compile(&flow(reader(true), &[("r", repeat(&[]))], &[])).unwrap();
    // its ports: row, index, label and one per named column
    let p = &ports["r/row"];
    for o in ["row", "index", "label", "column.n"] {
        assert!(p.output(o).is_some(), "{o}");
    }
    assert!(p.inputs.is_empty());
    // a read-only input gives the repeat no shared input, and the model keeps no entry for it
    assert_eq!(ports["r"].input("shared.n"), None);
    assert!(!d.repeats["r"].inputs.contains_key("n"));
    // the cycle check: the repeat feeds its map blocks (an outer loop into a shared input
    // through the map's output is refused like one through any input)
    let links = crate::progress::cycle_links(&d);
    assert!(
        links.contains(&("r".to_owned(), "r/row".to_owned())),
        "{links:?}"
    );
    // its config
    for bad in [arr(&["a-b"]), arr(&["a", "a"]), s("n")] {
        let e = def::compile(&flow(
            job(
                &[(
                    "m",
                    map(&[("type", s(map::TYPE)), ("columns", bad.clone())]),
                )],
                &[],
            ),
            &[("r", repeat(&[]))],
            &[],
        ))
        .unwrap_err();
        assert!(e.to_string().contains("columns"), "{e}");
    }
    // outside a repeat it compiles too (its outputs are null there)
    def::compile(&flow(
        job(&[], &[]),
        &[(
            "m",
            map(&[("type", s(map::TYPE)), ("columns", arr(&["n"]))]),
        )],
        &[],
    ))
    .unwrap();
}

/// A read-only input (owner 2026-12-20): only the block itself gives it a value. From outside
/// a repeat's column or constant, a wire into it and an instance's constant are refused; a
/// wire inside the block (from its `map` block) is how it gets one.
#[test]
fn a_read_only_input_takes_nothing_from_outside() {
    let ro = |e: &DefError| matches!(e, DefError::ReadOnlyInput { input, .. } if input == "n");
    // a repeat's column
    let e = def::compile(&flow(reader(true), &[("r", repeat(&[("n", s("n"))]))], &[])).unwrap_err();
    assert!(ro(&e), "{e}");
    assert!(
        e.to_string()
            .starts_with("nodes.r.columns.n: job.n is read-only"),
        "{e}"
    );
    // a repeat's constant
    let mut with_values = repeat(&[]);
    if let Value::Map(m) = &mut with_values {
        m.insert("values".into(), map(&[("n", Value::UInt(1))]));
    }
    let e = def::compile(&flow(reader(true), &[("r", with_values)], &[])).unwrap_err();
    assert!(ro(&e), "{e}");
    // the block placed directly: a wire from the flow into it, and a constant
    let direct = |field: Option<Value>, edges: &[Value]| {
        let mut b = map(&[("type", s("block:job"))]);
        if let (Value::Map(m), Some(v)) = (&mut b, field) {
            m.insert("values".into(), v);
        }
        def::compile(&flow(
            reader(true),
            &[
                ("b", b),
                ("c", map(&[("type", s("const")), ("value", Value::UInt(1))])),
            ],
            edges,
        ))
    };
    let e = direct(None, &[edge("c.out", "b.n")]).unwrap_err();
    assert!(ro(&e), "{e}");
    assert!(
        e.to_string().starts_with("edges[0]: job.n is read-only"),
        "{e}"
    );
    let e = direct(Some(map(&[("n", Value::UInt(1))])), &[]).unwrap_err();
    assert!(ro(&e), "{e}");
    // placed directly, unwired: fine; reading it from outside (its echo) is fine too
    direct(None, &[]).unwrap();
    // the same block with the input not read-only takes a column
    def::compile(&flow(
        reader(false),
        &[("r", repeat(&[("n", s("n"))]))],
        &[],
    ))
    .unwrap();
    // an outer block's input that forwards into it is a value from outside it
    let outer = map(&[
        ("nodes", map(&[("inner", map(&[("type", s("block:job"))]))])),
        (
            "inputs",
            Value::Array(vec![map(&[("name", s("x")), ("to", s("inner.n"))])]),
        ),
    ]);
    let e = def::compile(&map(&[
        ("id", s("f")),
        ("blocks", map(&[("job", reader(true)), ("outer", outer)])),
        ("permissions", map(&[("maxperm", s("write"))])),
    ]))
    .unwrap_err();
    assert!(ro(&e), "{e}");
    assert!(e.to_string().starts_with("blocks.outer.inputs.x.to"), "{e}");
    // not a bool
    let mut bad = reader(true);
    if let Value::Map(m) = &mut bad {
        m.insert(
            "inputs".into(),
            Value::Array(vec![map(&[
                ("name", s("n")),
                ("to", s("call.in")),
                ("read_only", s("yes")),
            ])]),
        );
    }
    let e = def::compile(&flow(bad, &[], &[])).unwrap_err();
    assert!(matches!(e, DefError::NotBool { .. }), "{e}");
}

/// `nodes` of `watch`/`ports` (ADR 0076 §1): an instance's nodes by the repeat and the row.
#[test]
fn watch_names_the_nodes_of_an_instance() {
    use crate::watch::only;
    let (d, _) = def::compile(&flow(reader(false), &[("r", repeat(&[]))], &[])).unwrap();
    let nodes = |ids: &[&str]| ids.iter().map(|i| (*i).to_owned()).collect::<Vec<String>>();
    let o = only(Some(&nodes(&["r/3"])[..]), &d).unwrap().unwrap();
    assert!(o.has("r/3/call") && o.has("r/3/row"));
    assert!(!o.has("r/30/call") && !o.has("r/2/call") && !o.has("r"));
    let o = only(Some(&nodes(&["r/3/call"])[..]), &d).unwrap().unwrap();
    assert!(o.has("r/3/call") && !o.has("r/3/row"));
    // a node of the model: that node in every instance
    let o = only(Some(&nodes(&["r/call"])[..]), &d).unwrap().unwrap();
    assert!(o.has("r/0/call") && o.has("r/17/call") && !o.has("r/0/row"));
    // the repeat itself is its own node
    let o = only(Some(&nodes(&["r"])[..]), &d).unwrap().unwrap();
    assert!(o.has("r") && !o.has("r/0/call"));
    for bad in ["r/03", "r/3/nope", "r/x/call", "q/0/call"] {
        assert!(only(Some(&nodes(&[bad])[..]), &d).is_err(), "{bad}");
    }
}

/// The probe keeps a record per node of a running instance, with its model's parameters, and
/// a row of changes names the nodes of a stopped one (`gone`).
#[test]
fn the_probe_records_the_nodes_of_an_instance() {
    use crate::watch::Probe;
    let (d, _) = def::compile(&flow(reader(false), &[("r", repeat(&[]))], &[])).unwrap();
    let p = Probe::new(&d);
    let sample = |v: u64| crate::nodes::Msg::new(Value::UInt(v), Quality::Good, 1);
    // not running yet: nothing is recorded
    p.record("r/0/hold", None, &[("out".into(), sample(1))], None);
    p.add_instance("r/0/", "r", ["call", "hold", "row"].into_iter());
    assert_eq!(
        p.statics("r/0/call").get("action"),
        Some(&s("count")),
        "the model's parameters"
    );
    p.record("r/0/hold", None, &[("out".into(), sample(2))], None);
    let row = crate::watch::snapshot_for_test(&p, &crate::watch::Only::just(&["r/0/hold"]));
    assert_eq!(
        get(&row, &["nodes", "r/0/hold", "out", "out"]),
        Some(&Value::Array(vec![Value::UInt(2), Value::UInt(0)]))
    );
    assert!(get(&row, &["nodes", "r/0/call"]).is_none(), "filtered");
    let (_, seen) = crate::watch::changes_for_test(&p, 0);
    p.remove_instance("r/0/");
    let (ch, _) = crate::watch::changes_for_test(&p, seen);
    let ch = ch.expect("a row that names the gone nodes");
    assert_eq!(
        get(&ch, &["gone"]),
        Some(&arr(&["r/0/call", "r/0/hold", "r/0/row"]))
    );
    // the same row again: its nodes are back, no longer gone
    p.add_instance("r/0/", "r", ["call", "hold", "row"].into_iter());
    let (ch, _) = crate::watch::changes_for_test(&p, seen);
    assert!(ch.is_none_or(|c| get(&c, &["gone"]).is_none()));
}
