//! End-to-end tests: flows.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::print_stdout,
    reason = "test code: a failed step fails the test"
)]

mod e2e_support;
use e2e_support::*;
use std::sync::Arc;
use std::time::Duration;
use wyrm_core::Value;

/// The flow engine runs in wyrmd, and links trust its key: a flow command
/// (a comparison → `reset` on the mock) succeeds. A bare `put` on `~def` deploys
/// nothing.
#[tokio::test(flavor = "multi_thread")]
async fn flow_commands_a_link_through_wyrmd() {
    let env = Env::start("flow", MOCK).await;
    let c = env.client().await;
    let m = |kv: &[(&str, Value)]| {
        Value::Map(
            kv.iter()
                .map(|(k, v)| ((*k).to_owned(), v.clone()))
                .collect(),
        )
    };
    let s = |x: &str| Value::from(x);
    let edge = |a: &str, b: &str| Value::Array(vec![s(a), s(b)]);
    let def = m(&[
        ("id", s("shed")),
        (
            "nodes",
            m(&[
                (
                    "a",
                    m(&[
                        ("type", s("subscribe")),
                        ("key", s("downstream/mock/g0/p0")),
                    ]),
                ),
                (
                    "al",
                    m(&[
                        ("type", s("if")),
                        ("op", s(">")),
                        ("values", m(&[("in.1", Value::Float(-1e9))])),
                    ]),
                ),
                (
                    "cmd",
                    m(&[
                        ("type", s("invoke")),
                        ("path", s("downstream/mock")),
                        ("action", s("reset")),
                        ("on", s("rising")),
                    ]),
                ),
                ("res", m(&[("type", s("publish")), ("node", s("res"))])),
                // a flow may write broker storage too (ADR 0017)
                (
                    "keep",
                    m(&[("type", s("set")), ("path", s("storage/plant/copy"))]),
                ),
            ]),
        ),
        (
            "edges",
            Value::Array(vec![
                edge("a.out", "al.in.0"),
                edge("al.out", "cmd.in"),
                edge("cmd.out", "res.in"),
                edge("a.out", "keep.in"),
            ]),
        ),
        ("permissions", m(&[("maxperm", s("write"))])),
    ]);
    let storage = format!("wy/{SITE}/storage");
    c.invoke_one(&storage, "add_node", m(&[("name", s("plant"))]))
        .await
        .unwrap();
    let number = m(&[("name", s("copy")), ("type", Value::from("number"))]);
    c.invoke_one(&format!("{storage}/plant"), "add_value", number)
        .await
        .unwrap();
    let flows = format!("wy/{SITE}/dataflows");
    let proofs = wyrm_flow::command_targets(&def, SITE)
        .unwrap()
        .into_iter()
        .map(|t| {
            let p = c.proof(&t).unwrap();
            (t, Value::Bytes(p))
        })
        .collect();
    let args = m(&[("def", def.clone()), ("proofs", Value::Map(proofs))]);
    c.invoke_one(&flows, "deploy", args).await.unwrap();
    let res = format!("{flows}/shed/nodes/res/~val");
    let q = eventually("flow command result", 10, || {
        let (session, key) = (c.session().clone(), res.clone());
        async move {
            let r = session.get(&key).await.ok()?;
            let reply = r.recv_async().await.ok()?;
            let smp = reply.result().ok()?;
            wyrm_core::codec::from_slice::<wyrm_core::Sample>(&smp.payload().to_bytes())
                .ok()
                .map(|s| s.q)
        }
    })
    .await;
    assert_eq!(
        q,
        wyrm_core::Quality::Good,
        "the mock accepted the flow token"
    );
    let copy = format!("{storage}/plant/copy");
    let v = eventually("flow set into storage", 10, || last_val(&c, &copy)).await;
    assert!(v.as_f64().is_some(), "{v:?}");

    // `put ~def` is not a deploy path
    let mut other = def;
    if let Value::Map(mm) = &mut other {
        mm.insert("id".into(), s("sneaky"));
    }
    c.session()
        .put(
            format!("{flows}/sneaky/~def"),
            wyrm_core::codec::to_vec(&other).unwrap(),
        )
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(500)).await;
    let names: Vec<String> = c
        .children(&flows)
        .await
        .unwrap()
        .into_iter()
        .map(|c| c.name)
        .collect();
    assert_eq!(names, ["shed"]);
    env.stop().await;
}

/// ADR 0038: a flow's live values through `watch` (a stream) and `ports` (one snapshot), and an
/// echo output feeding another block.
#[tokio::test(flavor = "multi_thread")]
async fn flow_watch_streams_live_values() {
    let env = Env::start("flow-watch", MOCK).await;
    let c = env.client().await;
    let m = |kv: &[(&str, Value)]| {
        Value::Map(
            kv.iter()
                .map(|(k, v)| ((*k).to_owned(), v.clone()))
                .collect(),
        )
    };
    let s = |x: &str| Value::from(x);
    let edge = |a: &str, b: &str| Value::Array(vec![s(a), s(b)]);
    let at = |v: &Value, path: &[&str]| -> Option<Value> {
        path.iter()
            .try_fold(v, |v, k| match v {
                Value::Map(mm) => mm.get(*k),
                _ => None,
            })
            .cloned()
    };
    let def = m(&[
        ("id", s("live")),
        ("version", Value::UInt(1)),
        (
            "nodes",
            m(&[
                (
                    "a",
                    m(&[
                        ("type", s("subscribe")),
                        ("key", s("downstream/mock/g0/p0")),
                    ]),
                ),
                (
                    "r",
                    m(&[("type", s("round")), ("precision", Value::UInt(2))]),
                ),
                ("x", m(&[("type", s("number"))])),
                ("show", m(&[("type", s("publish")), ("node", s("show"))])),
                ("px", m(&[("type", s("publish")), ("node", s("px"))])),
            ]),
        ),
        (
            "edges",
            Value::Array(vec![
                edge("a.out", "r.in"),
                edge("r.out", "show.in"),
                // the parameter `precision` as an output
                edge("r.precision", "x.in"),
                edge("x.out", "px.in"),
            ]),
        ),
    ]);
    let flows = format!("wy/{SITE}/dataflows");
    c.invoke_one(&flows, "deploy", m(&[("def", def)]))
        .await
        .unwrap();
    let flow = format!("{flows}/live");
    let px = format!("{flow}/nodes/px");
    // `x` sends its own 0 at start too: wait for the echo's 2
    let v = eventually("the echo of precision", 10, || async {
        last_val(&c, &px).await.filter(|v| v.as_f64() == Some(2.0))
    })
    .await;
    assert_eq!(v.as_f64(), Some(2.0));
    let mut st = c
        .invoke(&flow, "watch", m(&[("max_hz", Value::UInt(10))]))
        .await
        .unwrap();
    let first = st.next().await.unwrap().unwrap().unwrap();
    assert_eq!(at(&first, &["snapshot"]), Some(Value::Bool(true)));
    assert_eq!(
        at(&first, &["nodes", "r", "params", "precision"]),
        Some(Value::UInt(2))
    );
    // the mock's samples reach the round block and its output
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    let row = loop {
        assert!(tokio::time::Instant::now() < deadline, "no row with r.out");
        let row = st.next().await.unwrap().unwrap().unwrap();
        if at(&row, &["nodes", "r", "out", "out"]).is_some() {
            break row;
        }
    };
    assert_eq!(at(&row, &["snapshot"]), Some(Value::Bool(false)));
    let Some(Value::Array(pair)) = at(&row, &["nodes", "r", "out", "out"]) else {
        panic!("[v, q]: {row:?}")
    };
    assert!(pair[0].as_f64().is_some(), "{pair:?}");
    let snap = c
        .invoke_one(&flow, "ports", m(&[("nodes", Value::Array(vec![s("r")]))]))
        .await
        .unwrap()
        .unwrap();
    assert!(at(&snap, &["nodes", "r", "in", "in"]).is_some(), "{snap:?}");
    drop(st);
    env.stop().await;
}

/// ADR 0040 §1: a text block builds a key, and the key drives a `subscribe` inside its scope.
/// A timer walks two point names; a key outside the scope is refused and read by nobody.
#[tokio::test(flavor = "multi_thread")]
async fn flow_subscribe_follows_a_key_built_by_a_text_block() {
    let env = Env::start("flow-dyn-key", MOCK).await;
    let c = env.client().await;
    let m = |kv: &[(&str, Value)]| {
        Value::Map(
            kv.iter()
                .map(|(k, v)| ((*k).to_owned(), v.clone()))
                .collect(),
        )
    };
    let s = |x: &str| Value::from(x);
    let edge = |a: &str, b: &str| Value::Array(vec![s(a), s(b)]);
    let def = |scope: &str| {
        m(&[
            ("id", s("walk")),
            ("version", Value::UInt(1)),
            (
                "nodes",
                m(&[
                    (
                        "t",
                        m(&[("type", s("timer")), ("period_ms", Value::UInt(400))]),
                    ),
                    ("i", m(&[("type", s("modulo")), ("modulo", Value::UInt(2))])),
                    // the mock's first folder holds the even points: p0 and p2
                    (
                        "twice",
                        m(&[
                            ("type", s("multiply")),
                            ("values", m(&[("in.1", Value::UInt(2))])),
                        ]),
                    ),
                    (
                        "path",
                        m(&[
                            ("type", s("concat")),
                            ("values", m(&[("in.0", s("downstream/mock/g0/p"))])),
                        ]),
                    ),
                    (
                        "sub",
                        m(&[("type", s("subscribe")), ("key_scope", s(scope))]),
                    ),
                    ("val", m(&[("type", s("publish")), ("node", s("val"))])),
                    ("key", m(&[("type", s("publish")), ("node", s("key"))])),
                    ("err", m(&[("type", s("publish")), ("node", s("err"))])),
                ]),
            ),
            (
                "edges",
                Value::Array(vec![
                    edge("t.out", "i.in"),
                    edge("i.remainder", "twice.in.0"),
                    edge("twice.out", "path.in.1"),
                    edge("path.out", "sub.in.key"),
                    edge("sub.out", "val.in"),
                    edge("sub.key", "key.in"),
                    edge("sub.error", "err.in"),
                ]),
            ),
        ])
    };
    let flows = format!("wy/{SITE}/dataflows");
    // a wired key without a scope does not compile; a scope under `sys` neither
    let mut bare = def("x");
    if let Value::Map(d) = &mut bare {
        if let Some(Value::Map(nodes)) = d.get_mut("nodes") {
            nodes.insert(
                "sub".into(),
                m(&[
                    ("type", s("subscribe")),
                    ("key", s("downstream/mock/g0/p0")),
                ]),
            );
        }
    }
    for refused in [bare, def("sys/**")] {
        let e = c
            .invoke_one(&flows, "deploy", m(&[("def", refused)]))
            .await
            .unwrap_err();
        assert!(e.is(wyrm_core::Status::InvalidParameter), "{e}");
        assert!(e.message.contains("key_scope"), "{e}");
    }
    c.invoke_one(&flows, "deploy", m(&[("def", def("downstream/mock/g0/*"))]))
        .await
        .unwrap();
    let node = |n: &str| format!("{flows}/walk/nodes/{n}");
    let mut seen = std::collections::BTreeSet::new();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
    while seen.len() < 2 {
        assert!(
            tokio::time::Instant::now() < deadline,
            "both keys: {seen:?}"
        );
        // the key and a value of it, twice in a row: a value of the key before is gone by then
        let read = || async {
            let k = last_val(&c, &node("key")).await;
            let v = last_val(&c, &node("val")).await;
            match (k, v.and_then(|v| v.as_f64())) {
                (Some(Value::Str(k)), Some(_)) => Some(k),
                _ => None,
            }
        };
        let first = read().await;
        tokio::time::sleep(Duration::from_millis(60)).await;
        if let (Some(a), Some(b)) = (first, read().await) {
            if a == b {
                seen.insert(a);
            }
        }
    }
    assert_eq!(
        seen.into_iter().collect::<Vec<_>>(),
        ["downstream/mock/g0/p0", "downstream/mock/g0/p2"]
    );
    // the same flow with a scope of one point: the other key is refused
    let mut narrow = def("downstream/mock/g0/p0");
    if let Value::Map(d) = &mut narrow {
        d.insert("version".into(), Value::UInt(2));
    }
    c.invoke_one(&flows, "deploy", m(&[("def", narrow)]))
        .await
        .unwrap();
    let why = eventually("a key outside the scope is refused", 10, || async {
        match last_val(&c, &node("err")).await {
            Some(Value::Str(e)) => Some(e),
            _ => None,
        }
    })
    .await;
    assert!(why.contains("outside the scope"), "{why}");
    env.stop().await;
}

/// ADR 0040 §2: the action block against the mock link. A deploy runs nothing; the `trigger`
/// action runs the block, which reports `sent`, `ok` and its result; an argument the mock
/// refuses gives the `error` event with the status code.
#[tokio::test(flavor = "multi_thread")]
async fn flow_action_block_runs_on_trigger_and_reports_events() {
    let env = Env::start("flow-action", MOCK).await;
    let c = env.client().await;
    let m = |kv: &[(&str, Value)]| {
        Value::Map(
            kv.iter()
                .map(|(k, v)| ((*k).to_owned(), v.clone()))
                .collect(),
        )
    };
    let s = |x: &str| Value::from(x);
    let edge = |a: &str, b: &str| Value::Array(vec![s(a), s(b)]);
    let at = |v: &Value, k: &str| match v {
        Value::Map(mm) => mm.get(k).cloned(),
        _ => None,
    };
    let publish = |n: &str| m(&[("type", s("publish")), ("node", s(n))]);
    // `n` comes from a variable: an argument is a field with a port
    let def = |version: u64, n: i64| {
        m(&[
            ("id", s("act")),
            ("version", Value::UInt(version)),
            (
                "nodes",
                m(&[
                    ("n", m(&[("type", s("number")), ("value", Value::Int(n))])),
                    (
                        "call",
                        m(&[
                            ("type", s("invoke")),
                            ("path", s("downstream/mock")),
                            ("action", s("count")),
                            ("args", m(&[("n", Value::Null)])),
                            ("auto_run", Value::Bool(true)),
                        ]),
                    ),
                    ("sent", publish("sent")),
                    ("ok", publish("ok")),
                    ("error", publish("error")),
                    ("result", publish("result")),
                ]),
            ),
            (
                "edges",
                Value::Array(vec![
                    edge("n.out", "call.arg.n"),
                    edge("call.sent", "sent.in"),
                    edge("call.ok", "ok.in"),
                    edge("call.error", "error.in"),
                    edge("call.result", "result.in"),
                ]),
            ),
            ("permissions", m(&[("maxperm", s("write"))])),
        ])
    };
    let flows = format!("wy/{SITE}/dataflows");
    let deploy = |d: Value| {
        let proofs = wyrm_flow::command_targets(&d, SITE)
            .unwrap()
            .into_iter()
            .map(|t| {
                let p = c.proof(&t).unwrap();
                (t, Value::Bytes(p))
            })
            .collect();
        m(&[("def", d), ("proofs", Value::Map(proofs))])
    };
    c.invoke_one(&flows, "deploy", deploy(def(1, 3)))
        .await
        .unwrap();
    let flow = format!("{flows}/act");
    let node = |n: &str| format!("{flow}/nodes/{n}");
    // the variable's start value filled the argument and ran nothing (auto_run is on)
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert_eq!(last_val(&c, &node("sent")).await, None, "ran at deploy");
    c.invoke_one(&flow, "trigger", m(&[("node", s("call"))]))
        .await
        .unwrap();
    let ok = eventually("the ok event", 10, || async {
        last_val(&c, &node("ok")).await
    })
    .await;
    assert_eq!(at(&ok, "event"), Some(s("ok")));
    let sent = last_val(&c, &node("sent")).await.unwrap();
    assert_eq!(at(&sent, "event"), Some(s("sent")));
    let result = eventually("the result", 10, || async {
        last_val(&c, &node("result")).await
    })
    .await;
    assert_eq!(result.as_f64(), Some(0.0), "the first row of count");
    assert_eq!(last_val(&c, &node("error")).await, None);
    // the same block with an argument the mock refuses
    c.invoke_one(&flows, "deploy", deploy(def(2, -1)))
        .await
        .unwrap();
    c.invoke_one(&flow, "trigger", m(&[("node", s("call"))]))
        .await
        .unwrap();
    let err = eventually("the error event", 10, || async {
        last_val(&c, &node("error")).await
    })
    .await;
    assert_eq!(at(&err, "event"), Some(s("error")));
    assert_eq!(
        at(&err, "code"),
        Some(Value::UInt(u64::from(wyrm_core::Status::OutOfRange.code())))
    );
    // a block that is not a command block is refused
    let e = c
        .invoke_one(&flow, "trigger", m(&[("node", s("n"))]))
        .await
        .unwrap_err();
    assert!(e.is(wyrm_core::Status::InvalidParameter), "{e}");
    env.stop().await;
}

/// ADR 0076: progress steps through wyrmd. Two steps fed by two action blocks' `step` field
/// against the mock; `dataflows/<id>/progress/main` shows the run `running` while one step is
/// done and the other pending, then `done`.
#[tokio::test(flavor = "multi_thread")]
async fn flow_progress_steps_follow_action_blocks() {
    let env = Env::start("flow-progress", MOCK).await;
    let c = env.client().await;
    let m = |kv: &[(&str, Value)]| {
        Value::Map(
            kv.iter()
                .map(|(k, v)| ((*k).to_owned(), v.clone()))
                .collect(),
        )
    };
    let s = |x: &str| Value::from(x);
    let at = |v: &Value, path: &[&str]| {
        path.iter().try_fold(v.clone(), |v, k| match v {
            Value::Map(mm) => mm.get(*k).cloned(),
            _ => None,
        })
    };
    let call = |step: &str| {
        m(&[
            ("type", s("invoke")),
            ("path", s("downstream/mock")),
            ("action", s("count")),
            ("args", m(&[("n", Value::UInt(2))])),
            ("step", s(step)),
        ])
    };
    let step =
        |id: &str, title: &str| m(&[("type", s("step")), ("id", s(id)), ("title", s(title))]);
    let def = m(&[
        ("id", s("prog")),
        ("version", Value::UInt(1)),
        (
            "nodes",
            m(&[
                ("fetch", step("fetch", "Fetch the count")),
                ("check", step("check", "Check it")),
                ("call1", call("fetch")),
                ("call2", call("check")),
            ]),
        ),
        ("permissions", m(&[("maxperm", s("write"))])),
    ]);
    let flows = format!("wy/{SITE}/dataflows");
    let proofs = wyrm_flow::command_targets(&def, SITE)
        .unwrap()
        .into_iter()
        .map(|t| {
            let p = c.proof(&t).unwrap();
            (t, Value::Bytes(p))
        })
        .collect();
    c.invoke_one(
        &flows,
        "deploy",
        m(&[("def", def), ("proofs", Value::Map(proofs))]),
    )
    .await
    .unwrap();
    let flow = format!("{flows}/prog");
    let progress = format!("{flow}/progress/main");
    // before the first run: idle, every step pending
    let idle = eventually("the idle progress", 10, || async {
        last_val(&c, &progress).await
    })
    .await;
    assert_eq!(at(&idle, &["state"]), Some(s("idle")));
    assert_eq!(at(&idle, &["run"]), Some(Value::UInt(0)));
    assert_eq!(at(&idle, &["steps", "fetch", "state"]), Some(s("pending")));
    // `~def` carries the step blocks' params as written (Studio draws the steps from it)
    let reply = c
        .session()
        .get(format!("{flow}/~def"))
        .await
        .unwrap()
        .recv_async()
        .await
        .unwrap();
    let def_back: Value =
        wyrm_core::codec::from_slice(&reply.result().unwrap().payload().to_bytes()).unwrap();
    assert_eq!(
        at(&def_back, &["nodes", "fetch"]),
        Some(step("fetch", "Fetch the count"))
    );
    assert_eq!(at(&def_back, &["nodes", "call2", "step"]), Some(s("check")));
    let seen = Arc::new(std::sync::Mutex::new(Vec::<Value>::new()));
    let (seen2, c2, p2) = (seen.clone(), c.clone(), progress.clone());
    let spy = tokio::spawn(async move {
        let mut vals = c2.subscribe(&p2).await.unwrap();
        while let Some(ev) = vals.next().await {
            if let wyrm_client::ValEvent::Sample { sample, .. } = ev {
                seen2.lock().unwrap().push(sample.v);
            }
        }
    });
    tokio::time::sleep(Duration::from_millis(300)).await;
    c.invoke_one(&flow, "trigger", m(&[("node", s("call1"))]))
        .await
        .unwrap();
    let half = eventually("fetch done, the run running", 10, || async {
        last_val(&c, &progress)
            .await
            .filter(|v| at(v, &["steps", "fetch", "state"]) == Some(s("done")))
    })
    .await;
    assert_eq!(at(&half, &["state"]), Some(s("running")));
    assert_eq!(at(&half, &["run"]), Some(Value::UInt(1)));
    assert_eq!(at(&half, &["steps", "check", "state"]), Some(s("pending")));
    assert!(at(&half, &["steps", "fetch", "start"]).is_some());
    assert!(at(&half, &["steps", "fetch", "end"]).is_some());
    c.invoke_one(&flow, "trigger", m(&[("node", s("call2"))]))
        .await
        .unwrap();
    let done = eventually("the run done", 10, || async {
        last_val(&c, &progress)
            .await
            .filter(|v| at(v, &["state"]) == Some(s("done")))
    })
    .await;
    assert_eq!(at(&done, &["steps", "check", "state"]), Some(s("done")));
    assert!(at(&done, &["end"]).is_some());
    // the subscription saw the run running, then done
    tokio::time::sleep(Duration::from_millis(300)).await;
    let states: Vec<Value> = seen
        .lock()
        .unwrap()
        .iter()
        .filter_map(|v| at(v, &["state"]))
        .collect();
    let running = states.iter().position(|x| *x == s("running"));
    let ended = states.iter().rposition(|x| *x == s("done"));
    assert!(
        matches!((running, ended), (Some(r), Some(d)) if r < d),
        "states seen: {states:?}"
    );
    spy.abort();
    // a removed flow takes its progress node with it
    c.invoke_one(&flow, "remove", m(&[])).await.unwrap();
    eventually("the progress node gone", 10, || async {
        last_val(&c, &progress).await.is_none().then_some(())
    })
    .await;
    env.stop().await;
}

/// The flow of the list expansion tests (ADR 0076 §1, amendment 2026-12-21): the block `job`
/// writes 7301 to `downstream/mock/g1/{item}` at its start (`run_on_start`) and reports into
/// its step `write`; the instance `j` takes `each: {items: [p1, p3]}`.
fn each_def(id: &str) -> Value {
    let m = |kv: &[(&str, Value)]| {
        Value::Map(
            kv.iter()
                .map(|(k, v)| ((*k).to_owned(), v.clone()))
                .collect(),
        )
    };
    let s = |x: &str| Value::from(x);
    let block = m(&[
        (
            "nodes",
            m(&[
                (
                    "v",
                    m(&[("type", s("const")), ("value", Value::UInt(7301))]),
                ),
                ("write", m(&[("type", s("step")), ("id", s("write"))])),
                (
                    "w",
                    m(&[
                        ("type", s("set")),
                        ("path", s("downstream/mock/g1/{item}")),
                        ("run_on_start", Value::Bool(true)),
                        ("step", s("write")),
                    ]),
                ),
            ]),
        ),
        (
            "edges",
            Value::Array(vec![Value::Array(vec![s("v.out"), s("w.in")])]),
        ),
    ]);
    m(&[
        ("id", s(id)),
        ("version", Value::UInt(1)),
        ("blocks", m(&[("job", block)])),
        (
            "nodes",
            m(&[(
                "j",
                m(&[
                    ("type", s("block:job")),
                    (
                        "each",
                        m(&[("items", Value::Array(vec![s("p1"), s("p3")]))]),
                    ),
                ]),
            )]),
        ),
        ("permissions", m(&[("maxperm", s("write"))])),
    ])
}

/// ADR 0076 §1, amendment 2026-12-21: a list expansion through wyrmd. Two items are two
/// copies with two targets (`command_targets`) and two proofs; each copy writes its own point
/// and `progress/main` has the steps `j/0/write` and `j/1/write`.
#[tokio::test(flavor = "multi_thread")]
async fn flow_each_copy_commands_its_own_target() {
    let env = Env::start("flow-each", MOCK).await;
    let c = env.client().await;
    let s = |x: &str| Value::from(x);
    let at = |v: &Value, path: &[&str]| {
        path.iter().try_fold(v.clone(), |v, k| match v {
            Value::Map(mm) => mm.get(*k).cloned(),
            _ => None,
        })
    };
    let def = each_def("each");
    let targets = wyrm_flow::command_targets(&def, SITE).unwrap();
    assert_eq!(
        targets,
        [
            format!("wy/{SITE}/downstream/mock/g1/p1/~set"),
            format!("wy/{SITE}/downstream/mock/g1/p3/~set"),
        ]
    );
    let seen = Arc::new(std::sync::Mutex::new(Vec::<(usize, f64)>::new()));
    let mut spies = Vec::new();
    for (i, point) in ["g1/p1", "g1/p3"].iter().enumerate() {
        let (seen2, c2) = (seen.clone(), c.clone());
        let key = format!("wy/{SITE}/downstream/mock/{point}");
        spies.push(tokio::spawn(async move {
            let mut vals = c2.subscribe(&key).await.unwrap();
            while let Some(ev) = vals.next().await {
                if let wyrm_client::ValEvent::Sample { sample, .. } = ev {
                    if let Some(v) = sample.v.as_f64() {
                        seen2.lock().unwrap().push((i, v));
                    }
                }
            }
        }));
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
    // one proof per copy's target
    let proofs: std::collections::BTreeMap<String, Value> = targets
        .iter()
        .map(|t| (t.clone(), Value::Bytes(c.proof(t).unwrap())))
        .collect();
    assert_eq!(proofs.len(), 2);
    let args = Value::Map(
        [
            ("def".to_owned(), def),
            ("proofs".to_owned(), Value::Map(proofs)),
        ]
        .into(),
    );
    let flows = format!("wy/{SITE}/dataflows");
    c.invoke_one(&flows, "deploy", args).await.unwrap();
    // each copy writes its own point
    eventually("7301 at both points", 15, || async {
        let v = seen.lock().unwrap().clone();
        (v.contains(&(0, 7301.0)) && v.contains(&(1, 7301.0))).then_some(())
    })
    .await;
    // one step per copy
    let progress = format!("{flows}/each/progress/main");
    let done = eventually("both copies' steps done", 10, || async {
        last_val(&c, &progress).await.filter(|v| {
            at(v, &["steps", "j/0/write", "state"]) == Some(s("done"))
                && at(v, &["steps", "j/1/write", "state"]) == Some(s("done"))
        })
    })
    .await;
    assert_eq!(at(&done, &["state"]), Some(s("done")));
    for spy in spies {
        spy.abort();
    }
    env.stop().await;
}

/// ADR 0076 §1, amendment 2026-12-21: the proof of one copy is missing, so the deploy is
/// refused with `permission_denied` naming that copy's target, and nothing is stored.
#[tokio::test(flavor = "multi_thread")]
async fn flow_each_without_the_proof_of_one_copy_is_refused() {
    let env = Env::start("flow-each-proof", MOCK).await;
    let c = env.client().await;
    let def = each_def("each_short");
    let (t1, t3) = (
        format!("wy/{SITE}/downstream/mock/g1/p1/~set"),
        format!("wy/{SITE}/downstream/mock/g1/p3/~set"),
    );
    assert_eq!(
        wyrm_flow::command_targets(&def, SITE).unwrap(),
        [t1.clone(), t3.clone()]
    );
    let one = Value::Map([(t1.clone(), Value::Bytes(c.proof(&t1).unwrap()))].into());
    let args = Value::Map([("def".to_owned(), def), ("proofs".to_owned(), one)].into());
    let flows = format!("wy/{SITE}/dataflows");
    let e = c.invoke_one(&flows, "deploy", args).await.unwrap_err();
    assert!(e.is(wyrm_core::Status::PermissionDenied), "{e}");
    assert!(e.to_string().contains(&t3), "{e}");
    assert!(!e.to_string().contains(&t1), "{e}");
    assert!(
        last_val(&c, &format!("{flows}/each_short")).await.is_none(),
        "a refused deploy stores nothing"
    );
    env.stop().await;
}

/// ADR 0076 §1: `repeat` through wyrmd. A flow `src` publishes a 3-row table; the flow `rep`
/// repeats a block whose action block reports into its step `work` and commands the mock with
/// its row's `n`. An instance is its row number (owner 2026-12-20): `progress/main` shows the
/// steps `r/0/work`…`r/2/work` go done, `repeated` counts 3 of 3 with the label column `id`
/// (two rows share the label `a`: labels are no identity); a shorter table stops row 2.
#[tokio::test(flavor = "multi_thread")]
async fn flow_repeat_steps_follow_rows() {
    let env = Env::start("flow-repeat", MOCK).await;
    let c = env.client().await;
    let m = |kv: &[(&str, Value)]| {
        Value::Map(
            kv.iter()
                .map(|(k, v)| ((*k).to_owned(), v.clone()))
                .collect(),
        )
    };
    let s = |x: &str| Value::from(x);
    let arr = |xs: Vec<Value>| Value::Array(xs);
    let at = |v: &Value, path: &[&str]| {
        path.iter().try_fold(v.clone(), |v, k| match v {
            Value::Map(mm) => mm.get(*k).cloned(),
            _ => None,
        })
    };
    let flows = format!("wy/{SITE}/dataflows");
    let deploy = |def: Value| {
        let c = c.clone();
        let flows = flows.clone();
        async move {
            let proofs = wyrm_flow::command_targets(&def, SITE)
                .unwrap()
                .into_iter()
                .map(|t| {
                    let p = c.proof(&t).unwrap();
                    (t, Value::Bytes(p))
                })
                .collect();
            c.invoke_one(
                &flows,
                "deploy",
                Value::Map(
                    [
                        ("def".to_owned(), def),
                        ("proofs".to_owned(), Value::Map(proofs)),
                    ]
                    .into(),
                ),
            )
            .await
            .unwrap();
        }
    };
    let source = |version: u64, keys: &[&str]| {
        let rows = keys
            .iter()
            .map(|k| m(&[("id", s(k)), ("n", Value::UInt(1))]))
            .collect();
        m(&[
            ("id", s("src")),
            ("version", Value::UInt(version)),
            (
                "nodes",
                m(&[
                    ("t", m(&[("type", s("const")), ("value", arr(rows))])),
                    ("rows", m(&[("type", s("publish")), ("node", s("rows"))])),
                ]),
            ),
            ("edges", arr(vec![arr(vec![s("t.out"), s("rows.in")])])),
        ])
    };
    let block = m(&[
        (
            "nodes",
            m(&[
                ("work", m(&[("type", s("step")), ("id", s("work"))])),
                (
                    "call",
                    m(&[
                        ("type", s("invoke")),
                        ("path", s("downstream/mock")),
                        ("action", s("count")),
                        ("args", m(&[("n", Value::UInt(1))])),
                        ("step", s("work")),
                    ]),
                ),
            ]),
        ),
        (
            "inputs",
            arr(vec![m(&[("name", s("n")), ("to", s("call.in"))])]),
        ),
    ]);
    let rep = m(&[
        ("id", s("rep")),
        ("version", Value::UInt(1)),
        ("blocks", m(&[("job", block)])),
        (
            "nodes",
            m(&[
                (
                    "rows",
                    m(&[
                        ("type", s("subscribe")),
                        ("key", s("dataflows/src/nodes/rows")),
                    ]),
                ),
                (
                    "r",
                    m(&[
                        ("type", s("repeat")),
                        ("block", s("job")),
                        ("key", s("id")),
                        ("columns", m(&[("n", s("n"))])),
                    ]),
                ),
            ]),
        ),
        ("edges", arr(vec![arr(vec![s("rows.out"), s("r.in")])])),
        ("permissions", m(&[("maxperm", s("write"))])),
    ]);
    // the block's one target, whatever the rows will be
    assert_eq!(
        wyrm_flow::command_targets(&rep, SITE).unwrap(),
        [format!("wy/{SITE}/downstream/mock/~act/count")]
    );
    deploy(rep).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    deploy(source(1, &["a", "b", "a"])).await;
    let progress = format!("{flows}/rep/progress/main");
    let done = eventually("three instance steps done", 15, || async {
        last_val(&c, &progress)
            .await
            .filter(|v| at(v, &["repeated", "r/work", "done"]) == Some(Value::UInt(3)))
    })
    .await;
    for name in ["r/0/work", "r/1/work", "r/2/work"] {
        assert_eq!(
            at(&done, &["steps", name, "state"]),
            Some(s("done")),
            "{done:?}"
        );
    }
    assert_eq!(at(&done, &["state"]), Some(s("done")));
    assert_eq!(
        at(&done, &["repeated", "r/work", "instances"]),
        Some(Value::UInt(3))
    );
    let row = |n: u64| {
        m(&[
            ("row", Value::UInt(n)),
            ("step", s(&format!("r/{n}/work"))),
            ("label", s(if n == 1 { "b" } else { "a" })),
        ])
    };
    assert_eq!(
        at(&done, &["repeated", "r/work", "rows"]),
        Some(arr(vec![row(0), row(1), row(2)]))
    );
    // a shorter table: the instance of row 2 stops and its step leaves the map
    deploy(source(2, &["a", "c"])).await;
    let after = eventually("row 2's step gone", 15, || async {
        last_val(&c, &progress)
            .await
            .filter(|v| at(v, &["steps", "r/2/work"]).is_none())
    })
    .await;
    assert_eq!(
        at(&after, &["repeated", "r/work", "instances"]),
        Some(Value::UInt(2))
    );
    assert_eq!(at(&after, &["steps", "r/0/work", "state"]), Some(s("done")));
    // the label of row 1 follows its new cell
    let relabeled = eventually("row 1 labelled c", 15, || async {
        last_val(&c, &progress).await.filter(|v| {
            matches!(at(v, &["repeated", "r/work", "rows"]), Some(Value::Array(a))
                if a.get(1).and_then(|r| at(r, &["label"])) == Some(s("c")))
        })
    })
    .await;
    assert!(at(&relabeled, &["steps", "r/1/work"]).is_some());
    env.stop().await;
}

/// ADR 0076 §1 (owner 2026-12-20): a symbol reads its row through a `map` block and commands
/// the mock with it. The table `[{v: 7001}, {v: 7002}]` goes in twice (at once and through a
/// `delay`): each instance writes its row's `v` to a mock point (both values reach the point),
/// and the action fed by the map's `index` runs on every row of every table: 2 rows × 2 tables
/// = 4 invokes in the mock's audit, no more.
#[tokio::test(flavor = "multi_thread")]
async fn flow_repeat_map_commands_per_row() {
    let env = Env::start("flow-repeat-map", MOCK).await;
    let c = env.client().await;
    let m = |kv: &[(&str, Value)]| {
        Value::Map(
            kv.iter()
                .map(|(k, v)| ((*k).to_owned(), v.clone()))
                .collect(),
        )
    };
    let s = |x: &str| Value::from(x);
    let edge = |a: &str, b: &str| Value::Array(vec![s(a), s(b)]);
    let target = "downstream/mock/g1/p1";
    let block = m(&[
        (
            "nodes",
            m(&[
                (
                    "row",
                    m(&[("type", s("map")), ("columns", Value::Array(vec![s("v")]))]),
                ),
                ("w", m(&[("type", s("set")), ("path", s(target))])),
                (
                    "go",
                    m(&[
                        ("type", s("invoke")),
                        ("path", s("downstream/mock")),
                        ("action", s("reset")),
                    ]),
                ),
            ]),
        ),
        (
            "edges",
            Value::Array(vec![
                edge("row.column.v", "w.in"),
                edge("row.index", "go.in"),
            ]),
        ),
    ]);
    let rows = Value::Array(vec![
        m(&[("v", Value::UInt(7001))]),
        m(&[("v", Value::UInt(7002))]),
    ]);
    let def = m(&[
        ("id", s("rep")),
        ("version", Value::UInt(1)),
        ("blocks", m(&[("job", block)])),
        (
            "nodes",
            m(&[
                ("t", m(&[("type", s("const")), ("value", rows)])),
                (
                    "again",
                    m(&[("type", s("delay")), ("ms", Value::UInt(500))]),
                ),
                ("r", m(&[("type", s("repeat")), ("block", s("job"))])),
            ]),
        ),
        (
            "edges",
            Value::Array(vec![
                edge("t.out", "r.in"),
                edge("t.out", "again.in"),
                edge("again.out", "r.in"),
            ]),
        ),
        ("permissions", m(&[("maxperm", s("write"))])),
    ]);
    // what reaches the mock: its audit records and the point's values
    let audit = c
        .session()
        .declare_subscriber(format!("wy/{SITE}/sys/audit/mock"))
        .await
        .unwrap();
    let invokes = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let seen = Arc::new(std::sync::Mutex::new(Vec::<f64>::new()));
    let point = format!("wy/{SITE}/{target}");
    let (i2, s2, c2, p2) = (invokes.clone(), seen.clone(), c.clone(), point.clone());
    let spy = tokio::spawn(async move {
        let mut vals = c2.subscribe(&p2).await.unwrap();
        loop {
            tokio::select! {
                smp = audit.recv_async() => match smp {
                    Ok(smp) => {
                        let rec = wyrm_core::codec::from_slice::<Value>(&smp.payload().to_bytes());
                        if let Ok(Value::Map(r)) = rec {
                            if r.get("op") == Some(&Value::from("invoke")) {
                                i2.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                            }
                        }
                    }
                    Err(_) => return,
                },
                ev = vals.next() => match ev {
                    Some(wyrm_client::ValEvent::Sample { sample, .. }) => {
                        if let Some(v) = sample.v.as_f64() {
                            s2.lock().unwrap().push(v);
                        }
                    }
                    Some(_) => {}
                    None => return,
                },
            }
        }
    });
    tokio::time::sleep(Duration::from_millis(300)).await;
    let proofs = wyrm_flow::command_targets(&def, SITE)
        .unwrap()
        .into_iter()
        .map(|t| {
            let p = c.proof(&t).unwrap();
            (t, Value::Bytes(p))
        })
        .collect();
    c.invoke_one(
        &format!("wy/{SITE}/dataflows"),
        "deploy",
        m(&[("def", def), ("proofs", Value::Map(proofs))]),
    )
    .await
    .unwrap();
    eventually("4 invokes and both values at the point", 15, || async {
        let n = invokes.load(std::sync::atomic::Ordering::SeqCst);
        let vals = seen.lock().unwrap().clone();
        (n >= 4 && vals.contains(&7001.0) && vals.contains(&7002.0)).then_some(())
    })
    .await;
    tokio::time::sleep(Duration::from_millis(800)).await;
    assert_eq!(
        invokes.load(std::sync::atomic::Ordering::SeqCst),
        4,
        "two tables run every row twice, and no more"
    );
    spy.abort();
    env.stop().await;
}

/// ADR 0040 §3: a flow with a custom block through wyrmd. The block comes from the site's
/// library (`put_block`, `get_block`) and is copied into the definition; its inner nodes run
/// and show under `<instance>/<inner>`.
#[tokio::test(flavor = "multi_thread")]
async fn flow_with_a_custom_block_from_the_library() {
    let env = Env::start("flow-block", MOCK).await;
    let c = env.client().await;
    let m = |kv: &[(&str, Value)]| {
        Value::Map(
            kv.iter()
                .map(|(k, v)| ((*k).to_owned(), v.clone()))
                .collect(),
        )
    };
    let s = |x: &str| Value::from(x);
    let edge = |a: &str, b: &str| Value::Array(vec![s(a), s(b)]);
    let at = |v: &Value, path: &[&str]| -> Option<Value> {
        path.iter()
            .try_fold(v, |v, k| match v {
                Value::Map(mm) => mm.get(*k),
                _ => None,
            })
            .cloned()
    };
    // a point scaled and rounded: `in`, the field `factor` (default 10), `out`
    let block = m(&[
        (
            "inputs",
            Value::Array(vec![
                m(&[("name", s("in")), ("to", s("mul.in.0"))]),
                m(&[
                    ("name", s("factor")),
                    ("to", s("mul.in.1")),
                    ("default", Value::UInt(10)),
                ]),
            ]),
        ),
        (
            "outputs",
            Value::Array(vec![m(&[("name", s("out")), ("from", s("r.out"))])]),
        ),
        (
            "nodes",
            m(&[
                ("mul", m(&[("type", s("multiply"))])),
                ("r", m(&[("type", s("round"))])),
            ]),
        ),
        ("edges", Value::Array(vec![edge("mul.out", "r.in")])),
    ]);
    let flows = format!("wy/{SITE}/dataflows");
    let put = c
        .invoke_one(
            &flows,
            "put_block",
            m(&[("name", s("scaled")), ("def", block.clone())]),
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(at(&put, &["version"]), Some(Value::UInt(1)));
    let got = c
        .invoke_one(&flows, "get_block", m(&[("name", s("scaled"))]))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(at(&got, &["def"]), Some(block));
    let def = m(&[
        ("id", s("blocks")),
        ("version", Value::UInt(1)),
        ("blocks", m(&[("scaled", at(&got, &["def"]).unwrap())])),
        (
            "nodes",
            m(&[
                (
                    "a",
                    m(&[
                        ("type", s("subscribe")),
                        ("key", s("downstream/mock/g0/p0")),
                    ]),
                ),
                ("x", m(&[("type", s("number")), ("value", Value::UInt(7))])),
                ("live", m(&[("type", s("block:scaled"))])),
                (
                    "fixed",
                    m(&[
                        ("type", s("block:scaled")),
                        ("values", m(&[("factor", Value::UInt(3))])),
                    ]),
                ),
                ("l", m(&[("type", s("publish")), ("node", s("l"))])),
                ("f", m(&[("type", s("publish")), ("node", s("f"))])),
            ]),
        ),
        (
            "edges",
            Value::Array(vec![
                edge("a.out", "live.in"),
                edge("x.out", "fixed.in"),
                edge("live.out", "l.in"),
                edge("fixed.out", "f.in"),
            ]),
        ),
    ]);
    c.invoke_one(&flows, "deploy", m(&[("def", def)]))
        .await
        .unwrap();
    let flow = format!("{flows}/blocks");
    // 7 × 3, and the mock's point × 10, rounded
    let f = eventually("the instance with its own factor", 10, || async {
        last_val(&c, &format!("{flow}/nodes/f")).await
    })
    .await;
    assert_eq!(f.as_f64(), Some(21.0));
    let l = eventually("the instance fed by the mock", 10, || async {
        last_val(&c, &format!("{flow}/nodes/l")).await
    })
    .await;
    assert!(l.as_f64().is_some_and(|x| x.fract() == 0.0), "{l:?}");
    // the inside of an instance
    let snap = c
        .invoke_one(
            &flow,
            "ports",
            m(&[("nodes", Value::Array(vec![s("fixed")]))]),
        )
        .await
        .unwrap()
        .unwrap();
    let Some(Value::Array(pair)) = at(&snap, &["nodes", "fixed/r", "out", "out"]) else {
        panic!("[v, q]: {snap:?}")
    };
    assert_eq!(pair[0].as_f64(), Some(21.0), "{snap:?}");
    assert!(at(&snap, &["nodes", "fixed/mul"]).is_some());
    assert!(at(&snap, &["nodes", "live/mul"]).is_none());
    env.stop().await;
}

/// ADR 0040 §4: the readers through wyrmd. `list_children` lists a folder of the mock; a
/// `get` block takes the second row's path; that path drives a `load_value` inside its scope,
/// which reads the point's value from the broker's storage.
#[tokio::test(flavor = "multi_thread")]
async fn flow_readers_list_a_node_and_load_a_value() {
    let env = Env::start("flow-readers", MOCK).await;
    let c = env.client().await;
    let m = |kv: &[(&str, Value)]| {
        Value::Map(
            kv.iter()
                .map(|(k, v)| ((*k).to_owned(), v.clone()))
                .collect(),
        )
    };
    let s = |x: &str| Value::from(x);
    let edge = |a: &str, b: &str| Value::Array(vec![s(a), s(b)]);
    let publish = |n: &str| m(&[("type", s("publish")), ("node", s(n))]);
    let def = m(&[
        ("id", s("rd")),
        ("version", Value::UInt(1)),
        (
            "nodes",
            m(&[
                (
                    "ls",
                    m(&[
                        ("type", s("list_children")),
                        ("path", s("downstream/mock/g0")),
                    ]),
                ),
                ("second", m(&[("type", s("get")), ("path", s("1.path"))])),
                (
                    "lv",
                    m(&[
                        ("type", s("load_value")),
                        ("key_scope", s("downstream/mock/g0/*")),
                    ]),
                ),
                ("rows", publish("rows")),
                ("key", publish("key")),
                ("val", publish("val")),
                ("ok", publish("ok")),
            ]),
        ),
        (
            "edges",
            Value::Array(vec![
                edge("ls.out", "rows.in"),
                edge("ls.out", "second.in"),
                edge("second.out", "lv.in.key"),
                edge("lv.key", "key.in"),
                edge("lv.out", "val.in"),
                edge("lv.ok", "ok.in"),
            ]),
        ),
    ]);
    let flows = format!("wy/{SITE}/dataflows");
    c.invoke_one(&flows, "deploy", m(&[("def", def)]))
        .await
        .unwrap();
    let node = |n: &str| format!("{flows}/rd/nodes/{n}");
    let rows = eventually("the rows of g0", 10, || async {
        match last_val(&c, &node("rows")).await {
            Some(Value::Array(a)) if !a.is_empty() => Some(a),
            _ => None,
        }
    })
    .await;
    // the mock's first folder holds the even points
    let names: Vec<String> = rows
        .iter()
        .filter_map(|r| match r {
            Value::Map(r) => match r.get("name") {
                Some(Value::Str(n)) => Some(n.clone()),
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert_eq!(names, ["p0", "p2", "p4", "p6"]);
    let key = eventually("the key from the second row", 10, || async {
        last_val(&c, &node("key"))
            .await
            .filter(|k| matches!(k, Value::Str(_)))
    })
    .await;
    assert_eq!(key, s("downstream/mock/g0/p2"));
    let val = eventually("the value of that point", 10, || async {
        last_val(&c, &node("val"))
            .await
            .filter(|v| v.as_f64().is_some())
    })
    .await;
    assert!(val.as_f64().is_some());
    assert!(last_val(&c, &node("ok")).await.is_some());
    env.stop().await;
}

/// ADR 0038 §5: a preview of a draft with a `set` and an `invoke` into the mock link streams live values and
/// reports the write, but nothing reaches the link (no audit record, the point never holds the
/// value); the same draft deployed writes (the control).
#[tokio::test(flavor = "multi_thread")]
async fn flow_preview_streams_a_draft_and_writes_nothing() {
    let env = Env::start("flow-preview", MOCK).await;
    let c = env.client().await;
    let m = |kv: &[(&str, Value)]| {
        Value::Map(
            kv.iter()
                .map(|(k, v)| ((*k).to_owned(), v.clone()))
                .collect(),
        )
    };
    let s = |x: &str| Value::from(x);
    let edge = |a: &str, b: &str| Value::Array(vec![s(a), s(b)]);
    let at = |v: &Value, path: &[&str]| -> Option<Value> {
        path.iter()
            .try_fold(v, |v, k| match v {
                Value::Map(mm) => mm.get(*k),
                _ => None,
            })
            .cloned()
    };
    let target = "downstream/mock/g1/p1";
    let def = m(&[
        ("id", s("draft")),
        ("version", Value::UInt(1)),
        (
            "nodes",
            m(&[
                (
                    "a",
                    m(&[
                        ("type", s("subscribe")),
                        ("key", s("downstream/mock/g0/p0")),
                    ]),
                ),
                (
                    "r",
                    m(&[("type", s("round")), ("precision", Value::UInt(1))]),
                ),
                (
                    "x",
                    m(&[("type", s("number")), ("value", Value::UInt(4242))]),
                ),
                ("w", m(&[("type", s("set")), ("path", s(target))])),
                (
                    "go",
                    m(&[
                        ("type", s("invoke")),
                        ("path", s("downstream/mock")),
                        ("action", s("reset")),
                    ]),
                ),
            ]),
        ),
        (
            "edges",
            Value::Array(vec![
                edge("a.out", "r.in"),
                edge("x.out", "w.in"),
                edge("x.out", "go.in"),
            ]),
        ),
        ("permissions", m(&[("maxperm", s("write"))])),
    ]);
    // what reaches the mock: its audit records (raw keys, no `~val`) and the point's values
    let audit = c
        .session()
        .declare_subscriber(format!("wy/{SITE}/sys/audit/mock"))
        .await
        .unwrap();
    let writes = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let held = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let point = format!("wy/{SITE}/{target}");
    let (w2, h2, c2, p2) = (writes.clone(), held.clone(), c.clone(), point.clone());
    let spy = tokio::spawn(async move {
        let mut vals = c2.subscribe(&p2).await.unwrap();
        loop {
            tokio::select! {
                smp = audit.recv_async() => match smp {
                    Ok(smp) => {
                        let rec = wyrm_core::codec::from_slice::<Value>(&smp.payload().to_bytes());
                        if let Ok(Value::Map(r)) = rec {
                            let op = r.get("op").cloned().unwrap_or(Value::Null);
                            if op == Value::from("set") || op == Value::from("invoke") {
                                w2.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                            }
                        }
                    }
                    Err(_) => return,
                },
                ev = vals.next() => match ev {
                    Some(wyrm_client::ValEvent::Sample { sample, .. }) => {
                        if sample.v.as_f64() == Some(4242.0) {
                            h2.store(true, std::sync::atomic::Ordering::SeqCst);
                        }
                    }
                    Some(_) => {}
                    None => return,
                },
            }
        }
    });
    let flows = format!("wy/{SITE}/dataflows");
    let mut st = c
        .invoke(
            &flows,
            "preview",
            m(&[("def", def.clone()), ("max_hz", Value::UInt(10))]),
        )
        .await
        .unwrap();
    let first = st.next().await.unwrap().unwrap().unwrap();
    assert_eq!(at(&first, &["snapshot"]), Some(Value::Bool(true)));
    assert_eq!(
        at(&first, &["nodes", "x", "out", "out"]),
        Some(Value::Array(vec![Value::UInt(4242), Value::UInt(0)])),
        "the variable's start value is in the snapshot"
    );
    // the mock's values flow through the draft, and the write is reported, not done
    let (mut flowed, mut reported, mut invoked) = (false, false, false);
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    let mut rows = vec![first];
    while !(flowed && reported && invoked) {
        assert!(tokio::time::Instant::now() < deadline, "rows: {rows:?}");
        let row = rows.last().cloned().unwrap();
        flowed |= at(&row, &["nodes", "r", "out", "out"]).is_some();
        if let Some(Value::Array(sinks)) = at(&row, &["sinks"]) {
            reported |= sinks.iter().any(|x| {
                at(x, &["op"]) == Some(s("set"))
                    && at(x, &["key"]) == Some(Value::from(format!("{point}/~set")))
                    && at(x, &["value"]).and_then(|v| v.as_f64()) == Some(4242.0)
            });
            invoked |= sinks.iter().any(|x| {
                at(x, &["op"]) == Some(s("invoke"))
                    && at(x, &["key"])
                        == Some(Value::from(format!("wy/{SITE}/downstream/mock/~act/reset")))
            });
        }
        rows.push(st.next().await.unwrap().unwrap().unwrap());
    }
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(
        writes.load(std::sync::atomic::Ordering::SeqCst),
        0,
        "a command reached a link"
    );
    assert!(
        !held.load(std::sync::atomic::Ordering::SeqCst),
        "the point was written"
    );
    drop(st);
    // the control: deployed, the same draft writes the point
    let proofs = wyrm_flow::command_targets(&def, SITE)
        .unwrap()
        .into_iter()
        .map(|t| {
            let p = c.proof(&t).unwrap();
            (t, Value::Bytes(p))
        })
        .collect();
    c.invoke_one(
        &flows,
        "deploy",
        m(&[("def", def), ("proofs", Value::Map(proofs))]),
    )
    .await
    .unwrap();
    eventually("the deployed draft writes", 10, || {
        let (w, h) = (writes.clone(), held.clone());
        async move {
            (w.load(std::sync::atomic::Ordering::SeqCst) > 0
                && h.load(std::sync::atomic::Ordering::SeqCst))
            .then_some(())
        }
    })
    .await;
    spy.abort();
    env.stop().await;
}

/// ADR 0077 through a real `wyrmd`: a table editor changes a table variable on a trigger and
/// the edited table survives a restart of the broker; an editor of a live (wired) variable is
/// refused; a filter takes its threshold from a wire; a join reads `left` and `right`.
#[tokio::test(flavor = "multi_thread")]
async fn flow_table_editors_filter_and_join() {
    let dir = temp_dir("flow-tables");
    let env = Env::start_in(&dir, "").await;
    let c = env.client().await;
    let m = |kv: &[(&str, Value)]| {
        Value::Map(
            kv.iter()
                .map(|(k, v)| ((*k).to_owned(), v.clone()))
                .collect(),
        )
    };
    let s = |x: &str| Value::from(x);
    let edge = |a: &str, b: &str| Value::Array(vec![s(a), s(b)]);
    let publish = |n: &str| m(&[("type", s("publish")), ("node", s(n))]);
    let table = |columns: &[&str], rows: &[&[Value]]| {
        m(&[
            (
                "columns",
                Value::Array(columns.iter().map(|c| s(c)).collect()),
            ),
            (
                "rows",
                Value::Array(
                    rows.iter()
                        .map(|r| {
                            Value::Map(
                                columns
                                    .iter()
                                    .zip(r.iter())
                                    .map(|(c, v)| ((*c).to_owned(), v.clone()))
                                    .collect(),
                            )
                        })
                        .collect(),
                ),
            ),
        ])
    };
    let variable = |v: Value| m(&[("type", s("table")), ("value", v)]);
    let def = m(&[
        ("id", s("tb")),
        ("version", Value::UInt(1)),
        (
            "nodes",
            m(&[
                // a table the flow edits
                (
                    "plan",
                    variable(table(
                        &["name", "kw"],
                        &[&[s("pump"), Value::Int(3)], &[s("fan"), Value::Int(7)]],
                    )),
                ),
                (
                    "add",
                    m(&[
                        ("type", s("table_add_row")),
                        ("table", s("plan")),
                        ("row", m(&[("name", s("boiler")), ("kw", Value::Int(40))])),
                    ]),
                ),
                // a live table: its `in` is wired
                (
                    "src",
                    variable(table(&["name", "kw"], &[&[s("live"), Value::Int(1)]])),
                ),
                ("live", variable(table(&["name", "kw"], &[]))),
                (
                    "add_live",
                    m(&[
                        ("type", s("table_add_row")),
                        ("table", s("live")),
                        ("row", m(&[("name", s("x"))])),
                    ]),
                ),
                // a filter whose threshold comes from a wire
                (
                    "limit",
                    m(&[("type", s("number")), ("value", Value::Int(5))]),
                ),
                (
                    "big",
                    m(&[
                        ("type", s("table_filter")),
                        (
                            "conditions",
                            Value::Array(vec![m(&[
                                ("column", s("kw")),
                                ("op", s("gt")),
                                ("value", Value::Int(1000)),
                            ])]),
                        ),
                    ]),
                ),
                // a join of the edited table with a second one
                (
                    "zones",
                    variable(table(
                        &["device", "zone"],
                        &[&[s("pump"), s("A")], &[s("boiler"), s("B")]],
                    )),
                ),
                (
                    "join",
                    m(&[
                        ("type", s("table_join")),
                        ("left_column", s("name")),
                        ("right_column", s("device")),
                        ("join", s("inner")),
                    ]),
                ),
                ("table", publish("table")),
                ("ok", publish("ok")),
                ("refused", publish("refused")),
                ("over", publish("over")),
                ("joined", publish("joined")),
                ("live_out", publish("live_out")),
            ]),
        ),
        (
            "edges",
            Value::Array(vec![
                edge("plan.out", "table.in"),
                edge("add.ok", "ok.in"),
                edge("src.out", "live.in"),
                edge("live.out", "live_out.in"),
                edge("add_live.error", "refused.in"),
                edge("plan.out", "big.in"),
                edge("limit.out", "big.value.0"),
                edge("big.out", "over.in"),
                edge("plan.out", "join.left"),
                edge("zones.out", "join.right"),
                edge("join.out", "joined.in"),
            ]),
        ),
    ]);
    let flows = format!("wy/{SITE}/dataflows");
    c.invoke_one(&flows, "deploy", m(&[("def", def)]))
        .await
        .unwrap();
    let node = |n: &str| format!("{flows}/tb/nodes/{n}");
    // the cells of `column` in the rows of a published table
    let column = |v: Option<Value>, column: &str| -> Option<Vec<Value>> {
        let Some(Value::Map(t)) = v else { return None };
        let Some(Value::Array(rows)) = t.get("rows") else {
            return None;
        };
        Some(
            rows.iter()
                .map(|r| match r {
                    Value::Map(r) => r.get(column).cloned().unwrap_or(Value::Null),
                    _ => Value::Null,
                })
                .collect(),
        )
    };
    let names = |n: &'static str, want: &'static [&'static str], what: &'static str| {
        let (c, key) = (c.clone(), node(n));
        async move {
            eventually(what, 10, || async {
                let got = column(last_val(&c, &key).await, "name")?;
                (got == want.iter().map(|w| Value::from(*w)).collect::<Vec<_>>()).then_some(())
            })
            .await;
        }
    };
    names("table", &["pump", "fan"], "the table at start").await;
    // the wired threshold (5), not the constant (1000)
    names("over", &["fan"], "the rows over the wired limit").await;
    names("joined", &["pump"], "the join at start").await;
    assert!(
        last_val(&c, &node("ok")).await.is_none(),
        "no edit at start"
    );

    // a trigger adds a row; the filter and the join follow the variable
    c.invoke_one(&format!("{flows}/tb"), "trigger", m(&[("node", s("add"))]))
        .await
        .unwrap();
    names("table", &["pump", "fan", "boiler"], "a row added").await;
    names("over", &["fan", "boiler"], "the filter after the edit").await;
    names("joined", &["pump", "boiler"], "the join after the edit").await;
    let zones = column(last_val(&c, &node("joined")).await, "zone").unwrap();
    assert_eq!(zones, [s("A"), s("B")]);
    let ok = eventually("add.ok", 10, || async { last_val(&c, &node("ok")).await }).await;
    assert!(
        matches!(&ok, Value::Map(e) if e.get("rows") == Some(&Value::UInt(1))),
        "{ok:?}"
    );

    // the editor of the live variable is refused, and the variable keeps its table
    names("live_out", &["live"], "the live table").await;
    c.invoke_one(
        &format!("{flows}/tb"),
        "trigger",
        m(&[("node", s("add_live"))]),
    )
    .await
    .unwrap();
    let refused = eventually("add_live.error", 10, || async {
        last_val(&c, &node("refused")).await
    })
    .await;
    let Value::Map(refused) = refused else {
        panic!("an event")
    };
    assert_eq!(refused.get("event"), Some(&s("error")));
    assert_eq!(
        refused.get("code"),
        Some(&Value::UInt(u64::from(
            wyrm_core::Status::NotSupported.code()
        )))
    );
    names("live_out", &["live"], "the live table after the refusal").await;

    // the edited table survives a restart of the broker
    env.stop().await;
    let env = Env::start_in(&dir, "").await;
    let c = env.client().await;
    eventually("the edited table after a restart", 20, || async {
        let got = column(last_val(&c, &node("table")).await, "name")?;
        (got == [s("pump"), s("fan"), s("boiler")]).then_some(())
    })
    .await;
    env.stop().await;
}
