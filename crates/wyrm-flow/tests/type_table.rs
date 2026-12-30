//! ADR 0087 step 10: what the compiler, the engine and the catalog ask of a node type by its
//! name, answered for every type of the catalog and for names that are no type. The answers
//! are in `type_table.txt`, written by this test while each question was a `match` of its own
//! (`WYRM_FLOW_TYPES_OUT=<file>` writes what the code says now, to compare two builds byte by
//! byte). A new type adds its lines; a changed line is a changed rule: `needs`, `reads`,
//! `reader` and `target` decide what a flow may read and command.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a failed step fails the test"
)]

use std::collections::BTreeMap;
use std::fmt::Write as _;
use wyrm_core::Value;
use wyrm_flow::nodes::{self, ConfigError, PortType};
use wyrm_flow::{catalog, trigger};

type Cfg = BTreeMap<String, Value>;

fn cfg(kv: &[(&str, &str)]) -> Cfg {
    kv.iter()
        .map(|(k, v)| ((*k).to_owned(), Value::from(*v)))
        .collect()
}

fn ports(all: &[(String, PortType)]) -> String {
    let all: Vec<String> = all
        .iter()
        .map(|(n, t)| format!("{n}:{}", t.name()))
        .collect();
    all.join(" ")
}

fn said<T>(r: Result<T, ConfigError>, ok: impl Fn(T) -> String) -> String {
    r.map_or_else(|e| format!("refused: {e}"), ok)
}

/// The answers for `ty`: one line for its rules, one for the ports it declares, one for the
/// ports of an empty config and one for its script and its node.
fn answers(ty: &str) -> String {
    let none = Cfg::new();
    // a type that is no command has no target, whatever its config holds
    let target = cfg(&[("path", "downstream/m/p"), ("action", "go")]);
    let both = |p: nodes::Ports| format!("{} -> {}", ports(&p.inputs), ports(&p.outputs));
    // which types compile a script: a type without one refuses nothing here
    let script = |c: &Cfg| said(nodes::check_script(ty, c), |()| "ok".to_owned());
    let mut l = String::new();
    writeln!(
        l,
        "{ty} inputs={:?} events={:?} kind={} triggerable={} reader={} reads={:?} needs={} \
         target={:?}",
        trigger::inputs(ty),
        trigger::events(ty),
        trigger::kind(ty).name(),
        nodes::triggerable(ty),
        nodes::is_reader(ty),
        nodes::read_fields(ty),
        nodes::needs_perm(ty).map_or("none", |p| p.name()),
        nodes::command_target(ty, &target),
    )
    .unwrap();
    writeln!(
        l,
        "{ty} fixed: {}",
        nodes::fixed_ports(ty).map_or("none".to_owned(), both)
    )
    .unwrap();
    writeln!(l, "{ty} ports: {}", said(nodes::ports(ty, &none), both)).unwrap();
    writeln!(
        l,
        "{ty} script: {}; of `1 +`: {}; node: {}",
        script(&none),
        script(&cfg(&[("expr", "1 +")])),
        said(nodes::build(ty, "f", "n", &none), |_| "ok".to_owned()),
    )
    .unwrap();
    l
}

#[tokio::test]
async fn every_type_answers_as_before() {
    let mut got = String::new();
    for t in catalog::types() {
        got.push_str(&answers(t.ty));
    }
    // no type: another case, an instance of a custom block, a prefix, nothing
    for ty in ["nope", "Invoke", "SET", "block:x", "load", "table_", ""] {
        got.push_str(&answers(ty));
    }
    if let Ok(path) = std::env::var("WYRM_FLOW_TYPES_OUT") {
        std::fs::write(&path, &got).unwrap();
    }
    let want = include_str!("type_table.txt");
    for (i, (got, want)) in got.lines().zip(want.lines()).enumerate() {
        assert_eq!(got, want, "line {}", i + 1);
    }
    assert_eq!(
        got.lines().count(),
        want.lines().count(),
        "the number of lines"
    );
    assert_eq!(got, want);
}
