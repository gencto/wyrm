//! The progress of a flow's steps (ADR 0076): the rules of a run, the compiler's checks, the
//! names inside custom blocks and the pace of publication.

use super::*;
use crate::def;

fn map(kv: &[(&str, Value)]) -> Value {
    Value::Map(
        kv.iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
    )
}

fn step(id: &str) -> Value {
    map(&[("type", Value::from("step")), ("id", Value::from(id))])
}

fn flow(nodes: &[(&str, Value)]) -> Value {
    map(&[
        ("id", Value::from("f")),
        ("nodes", map(nodes)),
        ("permissions", map(&[("maxperm", Value::from("write"))])),
    ])
}

fn compiled(nodes: &[(&str, Value)]) -> FlowDef {
    def::compile(&flow(nodes)).unwrap().0
}

fn get<'a>(v: &'a Value, path: &[&str]) -> Option<&'a Value> {
    path.iter().try_fold(v, |v, k| match v {
        Value::Map(m) => m.get(*k),
        _ => None,
    })
}

/// The state of step `id` in pipeline `main`.
fn state_of(p: &Progress, id: &str) -> Option<StepState> {
    let v = p.snapshot(DEFAULT_PIPELINE)?;
    step_state(get(&v, &["steps", id, "state"])?)
}

fn run_of(p: &Progress) -> (u64, RunState) {
    let v = p.snapshot(DEFAULT_PIPELINE).unwrap();
    let run = get(&v, &["run"]).and_then(Value::as_f64).unwrap() as u64;
    let state = match get(&v, &["state"]) {
        Some(Value::Str(s)) => RunState::from_name(s).unwrap(),
        _ => panic!("a state"),
    };
    (run, state)
}

#[test]
fn a_step_goes_running_then_done_and_the_run_ends() {
    let p = Progress::new(&compiled(&[("a", step("a")), ("b", step("b"))]));
    assert_eq!(run_of(&p), (0, RunState::Idle));
    assert_eq!(state_of(&p, "a"), Some(StepState::Pending));
    // without a `run` block the first `running` starts run 1
    p.report("a", Some(StepState::Running), None, 0);
    assert_eq!(run_of(&p), (1, RunState::Running));
    assert_eq!(state_of(&p, "a"), Some(StepState::Running));
    p.report("a", Some(StepState::Done), Some(Some("copied".into())), 0);
    assert_eq!(state_of(&p, "a"), Some(StepState::Done));
    // `b` never reached and nothing runs: the run stays open
    assert_eq!(run_of(&p), (1, RunState::Running));
    p.report("b", Some(StepState::Running), None, 0);
    p.report("b", Some(StepState::Done), None, 0);
    assert_eq!(run_of(&p), (1, RunState::Done));
    let v = p.snapshot(DEFAULT_PIPELINE).unwrap();
    assert_eq!(
        get(&v, &["steps", "a", "message"]),
        Some(&Value::from("copied"))
    );
    assert!(get(&v, &["steps", "a", "start"]).is_some());
    assert!(get(&v, &["steps", "a", "end"]).is_some());
    assert!(get(&v, &["end"]).is_some());
    // the next `running` starts run 2 with every step pending again
    p.report("b", Some(StepState::Running), None, 0);
    assert_eq!(run_of(&p), (2, RunState::Running));
    assert_eq!(state_of(&p, "a"), Some(StepState::Pending));
    assert_eq!(state_of(&p, "b"), Some(StepState::Running));
    let v = p.snapshot(DEFAULT_PIPELINE).unwrap();
    assert_eq!(
        get(&v, &["steps", "a", "message"]),
        None,
        "a new run clears the message"
    );
}

#[test]
fn a_failed_step_ends_the_run_once_nothing_runs() {
    let p = Progress::new(&compiled(&[
        ("a", step("a")),
        ("b", step("b")),
        ("c", step("c")),
    ]));
    p.report("a", Some(StepState::Running), None, 0);
    p.report("b", Some(StepState::Running), None, 0);
    p.report(
        "a",
        Some(StepState::Failed),
        Some(Some("refused".into())),
        0,
    );
    // `b` still runs: the run is open
    assert_eq!(run_of(&p), (1, RunState::Running));
    p.report("b", Some(StepState::Done), None, 0);
    // `c` was never reached and stays pending
    assert_eq!(run_of(&p), (1, RunState::Failed));
    assert_eq!(state_of(&p, "c"), Some(StepState::Pending));
    // an ended run takes no state but a new `running`
    p.report("c", Some(StepState::Done), None, 0);
    assert_eq!(state_of(&p, "c"), Some(StepState::Pending));
}

#[test]
fn a_cancelled_step_counts_as_finished() {
    let p = Progress::new(&compiled(&[("a", step("a")), ("b", step("b"))]));
    p.report("a", Some(StepState::Running), None, 0);
    p.report("a", Some(StepState::Done), None, 0);
    p.report("b", Some(StepState::Cancelled), None, 0);
    assert_eq!(state_of(&p, "b"), Some(StepState::Cancelled));
    assert_eq!(run_of(&p), (1, RunState::Done), "done, not failed");
}

#[test]
fn a_step_with_total_counts_done_events() {
    let mut s = step("each");
    if let Value::Map(m) = &mut s {
        m.insert("total".into(), Value::UInt(3));
    }
    let p = Progress::new(&compiled(&[("each", s)]));
    p.report("each", Some(StepState::Running), None, 0);
    p.report("each", Some(StepState::Done), None, 0);
    p.report("each", Some(StepState::Done), None, 0);
    assert_eq!(state_of(&p, "each"), Some(StepState::Running));
    let v = p.snapshot(DEFAULT_PIPELINE).unwrap();
    assert_eq!(get(&v, &["steps", "each", "count"]), Some(&Value::UInt(2)));
    assert_eq!(get(&v, &["steps", "each", "total"]), Some(&Value::UInt(3)));
    p.report("each", Some(StepState::Done), None, 0);
    assert_eq!(state_of(&p, "each"), Some(StepState::Done));
    assert_eq!(run_of(&p), (1, RunState::Done));
}

#[test]
fn a_run_block_starts_runs_and_reports_of_an_older_run_are_dropped() {
    let p = Progress::new(&compiled(&[
        ("a", step("a")),
        ("r", map(&[("type", Value::from("run"))])),
    ]));
    // with a `run` block nothing starts a run by itself
    p.report("a", Some(StepState::Running), None, 0);
    assert_eq!(run_of(&p), (0, RunState::Idle));
    assert_eq!(state_of(&p, "a"), Some(StepState::Pending));
    let first = p.start_run(DEFAULT_PIPELINE);
    assert_eq!(run_of(&p), (1, RunState::Running));
    p.report("a", Some(StepState::Running), None, first);
    let second = p.start_run(DEFAULT_PIPELINE);
    assert!(second > first);
    assert_eq!(run_of(&p), (2, RunState::Running));
    assert_eq!(state_of(&p, "a"), Some(StepState::Pending));
    // the late answer of run 1's command is dropped
    p.report("a", Some(StepState::Done), Some(Some("late".into())), first);
    assert_eq!(state_of(&p, "a"), Some(StepState::Pending));
    // a report of this run, or one with no run, counts
    p.report("a", Some(StepState::Running), None, second);
    assert_eq!(state_of(&p, "a"), Some(StepState::Running));
    p.report("a", Some(StepState::Done), None, 0);
    assert_eq!(run_of(&p), (2, RunState::Done));
    // a run block's run of a pipeline with no steps is done at once
    let empty = Progress::new(&compiled(&[("r", map(&[("type", Value::from("run"))]))]));
    empty.start_run(DEFAULT_PIPELINE);
    assert_eq!(run_of(&empty), (1, RunState::Done));
}

#[test]
fn a_pipeline_without_a_run_block_reads_no_run_tag() {
    let mut other = step("b");
    if let Value::Map(m) = &mut other {
        m.insert("pipeline".into(), Value::from("other"));
    }
    let p = Progress::new(&compiled(&[
        ("a", step("a")),
        ("b", other),
        (
            "r",
            map(&[
                ("type", Value::from("run")),
                ("pipeline", Value::from("other")),
            ]),
        ),
    ]));
    let first = p.start_run("other");
    let second = p.start_run("other");
    assert!(second > first);
    // work of the other pipeline's older run reports into `main`: `main` opens its run
    p.report("a", Some(StepState::Running), None, first);
    assert_eq!(run_of(&p), (1, RunState::Running));
    p.report("a", Some(StepState::Done), None, first);
    assert_eq!(run_of(&p), (1, RunState::Done));
    // in `other` the older run's report is dropped
    p.report("b", Some(StepState::Running), None, first);
    let v = p.snapshot("other").unwrap();
    assert_eq!(
        get(&v, &["steps", "b", "state"]),
        Some(&Value::from("pending"))
    );
}

#[test]
fn the_blocks_are_told_every_change() {
    let p = Progress::new(&compiled(&[
        ("a", step("a")),
        ("r", map(&[("type", Value::from("run"))])),
    ]));
    let seen: Arc<Mutex<Vec<(String, Msg)>>> = Arc::default();
    let sink = |tag: &'static str| -> Inject {
        let seen = seen.clone();
        Arc::new(move |_port: &str, m: Msg| {
            seen.lock().unwrap().push((tag.to_owned(), m));
        })
    };
    p.attach_step("a", sink("a"));
    p.attach_run(DEFAULT_PIPELINE, sink("r"));
    let states = || -> Vec<(String, String, bool)> {
        seen.lock()
            .unwrap()
            .iter()
            .map(|(t, m)| {
                let (s, _) = decode::told(&m.v).unwrap();
                (t.clone(), s.to_owned(), m.start)
            })
            .collect()
    };
    // attached: told the present state, born at the start
    assert_eq!(
        states(),
        [
            ("a".into(), "pending".into(), true),
            ("r".into(), "idle".into(), true)
        ]
    );
    let epoch = p.start_run(DEFAULT_PIPELINE);
    p.report("a", Some(StepState::Running), None, epoch);
    p.report("a", Some(StepState::Done), None, epoch);
    assert_eq!(
        states()[2..],
        [
            ("r".into(), "running".into(), false),
            ("a".into(), "running".into(), false),
            ("a".into(), "done".into(), false),
            ("r".into(), "done".into(), false),
        ]
    );
    // what a block is told carries the run's number
    assert!(seen.lock().unwrap()[2..]
        .iter()
        .all(|(_, m)| m.epoch == epoch));
}

#[test]
fn the_compiler_checks_names_and_references() {
    let err = |nodes: &[(&str, Value)]| def::compile(&flow(nodes)).unwrap_err().to_string();
    assert_eq!(
        err(&[("a", step("x")), ("b", step("x"))]),
        "nodes.b.id: step x is the step of a too (a step id is unique in the flow)"
    );
    assert_eq!(
        err(&[("a", step("x/y"))]),
        "nodes.a.id: \"x/y\" is no step name ([A-Za-z0-9_]+)"
    );
    let report = |to: &str| {
        map(&[
            ("type", Value::from("step_report")),
            ("step", Value::from(to)),
        ])
    };
    assert_eq!(
        err(&[("a", step("x")), ("r", report("y"))]),
        "nodes.r.step: no step y in this flow"
    );
    let invoke = map(&[
        ("type", Value::from("invoke")),
        ("path", Value::from("downstream/m/p")),
        ("action", Value::from("count")),
        ("step", Value::from("nope")),
    ]);
    assert_eq!(
        err(&[("call", invoke)]),
        "nodes.call.step: no step nope in this flow"
    );
    let run = |p: &str| map(&[("type", Value::from("run")), ("pipeline", Value::from(p))]);
    assert_eq!(
        err(&[("r1", run("main")), ("r2", run("main"))]),
        "nodes.r2: pipeline main has the run block r1 too (one per pipeline)"
    );
    assert_eq!(
        err(&[("r1", run("a b"))]),
        "nodes.r1.pipeline: \"a b\" is no pipeline name ([A-Za-z0-9_]+)"
    );
    // a good one: two pipelines, a report, an action with a step
    def::compile(&flow(&[
        ("a", step("x")),
        ("r", report("x")),
        ("r1", run("main")),
        ("r2", run("other")),
    ]))
    .unwrap();
}

/// Two copies of one custom block are two steps; an inner reporter finds its own step, and a
/// block's input that carries `step` reports into a step of the flow.
#[test]
fn steps_inside_custom_blocks_have_the_instance_in_their_name() {
    let block = map(&[
        (
            "inputs",
            Value::Array(vec![map(&[
                ("name", Value::from("outer")),
                ("to", Value::from("up.step")),
            ])]),
        ),
        (
            "nodes",
            map(&[
                ("s", step("copy")),
                (
                    "r",
                    map(&[
                        ("type", Value::from("step_report")),
                        ("step", Value::from("copy")),
                    ]),
                ),
                (
                    "up",
                    map(&[
                        ("type", Value::from("step_report")),
                        ("step", Value::from("copy")),
                    ]),
                ),
            ]),
        ),
    ]);
    let instance = |outer: &str| {
        map(&[
            ("type", Value::from("block:job")),
            ("values", map(&[("outer", Value::from(outer))])),
        ])
    };
    let raw = map(&[
        ("id", Value::from("f")),
        ("blocks", map(&[("job", block)])),
        (
            "nodes",
            map(&[
                ("all", step("all")),
                ("j1", instance("all")),
                ("j2", instance("all")),
            ]),
        ),
    ]);
    let (d, _) = def::compile(&raw).unwrap();
    let p = Progress::new(&d);
    let v = p.snapshot(DEFAULT_PIPELINE).unwrap();
    let Some(Value::Map(steps)) = get(&v, &["steps"]) else {
        panic!("steps")
    };
    let names: Vec<&str> = steps.keys().map(String::as_str).collect();
    assert_eq!(names, ["all", "j1/copy", "j2/copy"]);
    assert_eq!(p.resolve("j1/r", "copy").as_deref(), Some("j1/copy"));
    // the exposed `step` names the outer step, found from the inside outwards
    assert_eq!(d.nodes["j2/up"].cfg.get("step"), Some(&Value::from("all")));
    assert_eq!(p.resolve("j2/up", "all").as_deref(), Some("all"));
    // an inner step hides an outer one of the same name
    assert_eq!(
        resolve_in(|f| f == "copy" || f == "j1/copy", "j1/r", "copy").as_deref(),
        Some("j1/copy")
    );
    assert_eq!(
        resolve_in(|f| f == "a/b/x", "a/b/c/n", "x").as_deref(),
        Some("a/b/x")
    );
    // a step deeper in another instance is not found from outside it
    assert_eq!(resolve_in(|f| f == "a/b/x", "a/n", "x"), None);
    assert_eq!(
        resolve_in(|f| f == "a/x", "a/b/n", "x").as_deref(),
        Some("a/x")
    );
    // an exposed `step` that names no step is refused
    let raw = map(&[
        ("id", Value::from("f")),
        (
            "blocks",
            map(&[("job", get(&raw, &["blocks", "job"]).unwrap().clone())]),
        ),
        ("nodes", map(&[("j1", instance("nowhere"))])),
    ]);
    assert_eq!(
        def::compile(&raw).unwrap_err().to_string(),
        "nodes.j1/up.step: no step nowhere in this flow"
    );
    // the exposed `step` is a constant: a wire into it is refused
    let mut wired = raw.clone();
    if let Value::Map(m) = &mut wired {
        m.insert(
            "nodes".into(),
            map(&[
                ("all", step("all")),
                (
                    "k",
                    map(&[
                        ("type", Value::from("string")),
                        ("value", Value::from("all")),
                    ]),
                ),
                ("j1", instance("all")),
            ]),
        );
        m.insert(
            "edges".into(),
            Value::Array(vec![Value::Array(vec![
                Value::from("k.out"),
                Value::from("j1.outer"),
            ])]),
        );
    }
    let e = def::compile(&wired).unwrap_err().to_string();
    assert!(e.contains("up.step") || e.contains("j1/up"), "{e}");
}

#[test]
fn pipelines_are_kept_apart() {
    let mut other = step("b");
    if let Value::Map(m) = &mut other {
        m.insert("pipeline".into(), Value::from("other"));
    }
    let d = compiled(&[("a", step("a")), ("b", other)]);
    assert_eq!(
        Progress::pipelines(&d).into_iter().collect::<Vec<_>>(),
        ["main", "other"]
    );
    let p = Progress::new(&d);
    p.report("b", Some(StepState::Running), None, 0);
    assert_eq!(run_of(&p), (0, RunState::Idle), "main has no run");
    let v = p.snapshot("other").unwrap();
    assert_eq!(get(&v, &["run"]), Some(&Value::UInt(1)));
    assert_eq!(get(&v, &["pipeline"]), Some(&Value::from("other")));
}

/// At most one publication per [`MIN_GAP`]: a burst goes out at once and then as its last
/// state, and the first state goes out at the start.
#[tokio::test(start_paused = true)]
async fn publication_is_paced_and_the_last_state_goes_out() {
    let p = Progress::new(&compiled(&[("a", step("a"))]));
    let puts: Arc<Mutex<Vec<(tokio::time::Instant, Value)>>> = Arc::default();
    let sink = puts.clone();
    let task = tokio::spawn(publish(p.clone(), move |_, v| {
        let sink = sink.clone();
        async move {
            sink.lock().unwrap().push((tokio::time::Instant::now(), v));
        }
    }));
    tokio::time::sleep(Duration::from_millis(10)).await;
    assert_eq!(puts.lock().unwrap().len(), 1, "the idle state at the start");
    // a burst of changes within one gap
    p.report("a", Some(StepState::Running), None, 0);
    for i in 0..50 {
        p.report("a", None, Some(Some(format!("item {i}"))), 0);
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    p.report("a", Some(StepState::Done), None, 0);
    tokio::time::sleep(Duration::from_millis(500)).await;
    let puts = puts.lock().unwrap().clone();
    // start, the burst's last state, the done state
    assert!(puts.len() <= 4, "{} puts", puts.len());
    for w in puts.windows(2) {
        assert!(w[1].0 - w[0].0 >= MIN_GAP, "two puts within the gap");
    }
    let last = &puts.last().unwrap().1;
    assert_eq!(
        get(last, &["steps", "a", "state"]),
        Some(&Value::from("done"))
    );
    assert_eq!(
        get(last, &["steps", "a", "message"]),
        Some(&Value::from("item 49"))
    );
    let burst = puts.iter().any(|(_, v)| {
        get(v, &["steps", "a", "message"]) == Some(&Value::from("item 49"))
            && get(v, &["steps", "a", "state"]) == Some(&Value::from("running"))
    });
    assert!(burst, "the burst went out as its last state");
    task.abort();
}

#[test]
fn step_references_count_as_edges_in_the_cycle_check() {
    let with_edges = |nodes: &[(&str, Value)], edges: &[(&str, &str)]| {
        let mut f = flow(nodes);
        if let Value::Map(m) = &mut f {
            let e = edges
                .iter()
                .map(|(a, b)| Value::Array(vec![Value::from(*a), Value::from(*b)]))
                .collect();
            m.insert("edges".into(), Value::Array(e));
        }
        def::compile(&f).map(|_| ()).map_err(|e| e.to_string())
    };
    let report = map(&[
        ("type", Value::from("step_report")),
        ("step", Value::from("x")),
    ]);
    // a step's change wired back into a reporter of the same step
    let e = with_edges(
        &[("a", step("x")), ("r", report.clone())],
        &[("a.changed", "r.done")],
    )
    .unwrap_err();
    assert!(e.starts_with("edges: cycle "), "{e}");
    // the same loop through a delay
    let delay = map(&[("type", Value::from("delay")), ("ms", Value::Float(100.0))]);
    with_edges(
        &[("a", step("x")), ("r", report), ("d", delay)],
        &[("a.changed", "d.in"), ("d.out", "r.done")],
    )
    .unwrap();
    // through an action block's `step` field
    let call = map(&[
        ("type", Value::from("invoke")),
        ("path", Value::from("downstream/m/p")),
        ("action", Value::from("count")),
        ("step", Value::from("x")),
    ]);
    let e = with_edges(
        &[("a", step("x")), ("call", call.clone())],
        &[("a.changed", "call.trigger")],
    )
    .unwrap_err();
    assert!(e.starts_with("edges: cycle "), "{e}");
    // a run's end wired back into its start
    let run = map(&[("type", Value::from("run"))]);
    let e = with_edges(
        &[("go", run.clone()), ("a", step("x"))],
        &[("go.done", "go.start")],
    )
    .unwrap_err();
    assert!(e.starts_with("edges: cycle "), "{e}");
    // a step's change into the run's start: the run tells the step on a start
    let e = with_edges(
        &[("go", run.clone()), ("a", step("x"))],
        &[("a.changed", "go.start")],
    )
    .unwrap_err();
    assert!(e.starts_with("edges: cycle "), "{e}");
    // an action block that the run starts and that reports: no loop
    with_edges(
        &[("go", run), ("a", step("x")), ("call", call)],
        &[("go.start", "call.trigger")],
    )
    .unwrap();
}

#[test]
fn a_reference_inside_a_custom_block_is_an_edge_after_naming() {
    // block `b`: a step `x` and a reporter of it; the instance wires the step's change back
    let inner = map(&[
        (
            "nodes",
            map(&[
                ("s", step("x")),
                (
                    "r",
                    map(&[
                        ("type", Value::from("step_report")),
                        ("step", Value::from("x")),
                    ]),
                ),
            ]),
        ),
        (
            "edges",
            Value::Array(vec![Value::Array(vec![
                Value::from("s.changed"),
                Value::from("r.done"),
            ])]),
        ),
    ]);
    let mut f = flow(&[("j1", map(&[("type", Value::from("block:b"))]))]);
    if let Value::Map(m) = &mut f {
        m.insert("blocks".into(), map(&[("b", inner)]));
    }
    let e = def::compile(&f).unwrap_err().to_string();
    assert!(e.starts_with("edges: cycle "), "{e}");
    assert!(e.contains("j1/r") && e.contains("j1/s"), "{e}");
}
