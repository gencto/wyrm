//! `each` at compile time (ADR 0076 amendment 2026-12-21): the copies in the definition, the
//! item in their targets, the wires, the refusals, and that nothing else changes.

use super::*;
use crate::def::{self, DefError};
use wyrm_core::Value;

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

/// A block `job`: a step `work` and an action on `wy/{item}/sys/links` that reports into it;
/// inputs `n` (the action's `in`) and `site` (its argument `site`), output `result`.
fn job() -> Value {
    map(&[
        (
            "nodes",
            map(&[
                ("work", map(&[("type", s("step")), ("id", s("work"))])),
                (
                    "call",
                    map(&[
                        ("type", s("invoke")),
                        ("path", s("wy/{item}/sys/links")),
                        ("action", s("install")),
                        ("step", s("work")),
                    ]),
                ),
            ]),
        ),
        (
            "inputs",
            Value::Array(vec![
                map(&[("name", s("n")), ("to", s("call.in"))]),
                map(&[("name", s("site")), ("to", s("call.arg.site"))]),
                map(&[
                    ("name", s("fixed")),
                    ("to", s("call.arg.fixed")),
                    ("read_only", Value::Bool(true)),
                    ("default", s("x")),
                ]),
            ]),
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

/// A flow with the blocks `blocks`, the nodes `nodes` and the edges `edges`, at `config`.
fn flow(blocks: &[(&str, Value)], nodes: &[(&str, Value)], edges: &[Value]) -> Value {
    flow_at("config", blocks, nodes, edges)
}

/// [`flow`] at `write`: own-site targets only.
fn own(blocks: &[(&str, Value)], nodes: &[(&str, Value)], edges: &[Value]) -> Value {
    flow_at("write", blocks, nodes, edges)
}

fn flow_at(
    maxperm: &str,
    blocks: &[(&str, Value)],
    nodes: &[(&str, Value)],
    edges: &[Value],
) -> Value {
    map(&[
        ("id", s("fleet")),
        ("blocks", map(blocks)),
        ("nodes", map(nodes)),
        ("edges", Value::Array(edges.to_vec())),
        ("permissions", map(&[("maxperm", s(maxperm))])),
    ])
}

/// An instance of `job` with `each`.
fn fleet(each: Value) -> Value {
    map(&[("type", s("block:job")), (KEY, each)])
}

fn items(list: &[&str]) -> Value {
    map(&[("items", arr(list))])
}

fn cfg_text(def: &def::FlowDef, node: &str, key: &str) -> Option<Value> {
    def.nodes.get(node)?.cfg.get(key).cloned()
}

fn said(v: &Value) -> String {
    def::compile(v).unwrap_err().to_string()
}

#[test]
fn each_item_is_a_copy_with_its_own_target() {
    let v = flow(
        &[("job", job())],
        &[
            ("t", map(&[("type", s("const")), ("value", Value::UInt(1))])),
            (
                "j",
                fleet(map(&[
                    ("items", arr(&["edge", "plant-1"])),
                    ("input", s("site")),
                ])),
            ),
        ],
        &[edge("t.out", "j.n")],
    );
    let (d, _) = def::compile(&v).unwrap();
    // copy n is the instance <j>/<n>; its nodes are under it
    assert!(d.nodes.contains_key("j/0/call") && d.nodes.contains_key("j/1/call"));
    assert!(!d.nodes.keys().any(|n| n.starts_with("j/2")));
    for i in ["j", "j/0", "j/1"] {
        assert_eq!(d.instances.get(i).map(String::as_str), Some("job"), "{i}");
    }
    // the item fills `{item}` and is the constant of `each.input`
    assert_eq!(
        cfg_text(&d, "j/0/call", "path"),
        Some(s("wy/edge/sys/links"))
    );
    assert_eq!(
        cfg_text(&d, "j/1/call", "path"),
        Some(s("wy/plant-1/sys/links"))
    );
    let args = |n: &str| match cfg_text(&d, n, "args") {
        Some(Value::Map(m)) => m,
        other => panic!("{n}: {other:?}"),
    };
    assert_eq!(args("j/1/call").get("site"), Some(&s("plant-1")));
    assert_eq!(args("j/0/call").get("fixed"), Some(&s("x")));
    // a wire into the instance feeds every copy
    let into: Vec<&str> = d
        .edges
        .iter()
        .filter(|e| e.from.node == "t")
        .map(|e| e.to.node.as_str())
        .collect();
    assert_eq!(into, ["j/0/call", "j/1/call"]);
    // two copies, two static targets: what the deploy proves and the gateway mints
    assert_eq!(
        crate::command_targets(&v, "s").unwrap(),
        [
            "wy/edge/sys/links/~act/install",
            "wy/plant-1/sys/links/~act/install"
        ]
    );
    // each copy's step is its own
    let p = crate::progress::Progress::new(&d);
    let snap = p.snapshot("main").unwrap();
    let Some(Value::Map(steps)) = (match &snap {
        Value::Map(m) => m.get("steps").cloned(),
        _ => None,
    }) else {
        panic!("{snap:?}");
    };
    assert_eq!(
        steps.keys().map(String::as_str).collect::<Vec<_>>(),
        ["j/0/work", "j/1/work"]
    );
}

#[test]
fn one_copy_is_wired_by_its_number() {
    let v = flow(
        &[("job", job())],
        &[
            ("t", map(&[("type", s("const")), ("value", Value::UInt(1))])),
            ("h", map(&[("type", s("delay")), ("ms", Value::UInt(100))])),
            ("j", fleet(items(&["a", "b"]))),
        ],
        &[edge("t.out", "j/1.n"), edge("j/0.result", "h.in")],
    );
    let (d, _) = def::compile(&v).unwrap();
    let pairs: Vec<(String, String)> = d
        .edges
        .iter()
        .map(|e| (e.from.node.clone(), e.to.node.clone()))
        .collect();
    assert!(
        pairs.contains(&("t".into(), "j/1/call".into())),
        "{pairs:?}"
    );
    assert!(
        !pairs.contains(&("t".into(), "j/0/call".into())),
        "{pairs:?}"
    );
    assert!(
        pairs.contains(&("j/0/call".into(), "h".into())),
        "{pairs:?}"
    );
    // `watch`/`ports` take the instance (every copy) and one copy
    let only = |ids: &[&str]| {
        let ids: Vec<String> = ids.iter().map(|x| (*x).to_owned()).collect();
        crate::watch::only(Some(&ids), &d).unwrap().unwrap()
    };
    let all = only(&["j"]);
    assert!(all.has("j/0/call") && all.has("j/1/work") && !all.has("t"));
    let one = only(&["j/1"]);
    assert!(one.has("j/1/call") && !one.has("j/0/call"));
}

#[test]
fn an_edge_from_the_instance_itself_is_refused() {
    let v = flow(
        &[("job", job())],
        &[
            ("h", map(&[("type", s("hub"))])),
            ("j", fleet(items(&["a"]))),
        ],
        &[edge("j.result", "h.in")],
    );
    assert!(matches!(
        def::compile(&v).unwrap_err(),
        DefError::EachOutput { .. }
    ));
    assert_eq!(
        said(&v),
        "edges[0]: j is made once per item of each: wire the output of one copy \
         (j/<n>.result), or follow the copies by their steps"
    );
}

#[test]
fn an_empty_list_has_no_copy() {
    let v = flow(
        &[("job", job())],
        &[
            ("t", map(&[("type", s("const")), ("value", Value::UInt(1))])),
            ("j", fleet(items(&[]))),
            (
                "own",
                map(&[
                    ("type", s("invoke")),
                    ("path", s("wy/d/sys")),
                    ("action", s("a")),
                ]),
            ),
        ],
        &[edge("t.out", "j.n")],
    );
    let (d, _) = def::compile(&v).unwrap();
    assert!(!d.nodes.keys().any(|n| n.starts_with("j/")));
    assert!(d.edges.is_empty());
}

#[test]
fn items_are_key_segments() {
    let refused = |list: Value| {
        let v = flow(&[("job", job())], &[("j", fleet(list))], &[]);
        match def::compile(&v).unwrap_err() {
            DefError::Each { node, error } => {
                assert_eq!(node, "j");
                error
            }
            e => panic!("{e}"),
        }
    };
    // no wildcard, no `/`, no `~`, no selector, nothing empty: an item never changes a key's shape
    for bad in ["*", "**", "$*", "a/b", "~meta", "", "a?b", "a b", "{item}"] {
        let e = refused(items(&[bad]));
        assert!(
            matches!(e, EachError::Item { index: 0, .. }),
            "{bad}: {e:?}"
        );
    }
    let long = "x".repeat(MAX_ITEM_BYTES + 1);
    assert_eq!(refused(items(&[&long])), EachError::Long { index: 0 });
    assert_eq!(
        refused(items(&["a", "b", "a"])),
        EachError::Twice {
            index: 2,
            item: "a".into()
        }
    );
    assert_eq!(
        refused(map(&[("items", Value::Array(vec![Value::UInt(1)]))])),
        EachError::NotText { index: 0 }
    );
    let many: Vec<String> = (0..=MAX_ITEMS).map(|i| format!("i{i}")).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    assert_eq!(
        refused(items(&many)),
        EachError::TooMany {
            count: MAX_ITEMS + 1
        }
    );
    assert_eq!(refused(map(&[])), EachError::Items);
    assert_eq!(refused(s("a")), EachError::Shape);
    assert_eq!(
        refused(map(&[("items", arr(&["a"])), ("max", Value::UInt(1))])),
        EachError::UnknownField {
            field: "max".into()
        }
    );
    let v = flow(&[("job", job())], &[("j", fleet(items(&["a/b"])))], &[]);
    assert_eq!(
        said(&v),
        "nodes.j.each.items[0]: illegal character '/' in segment a/b"
    );
}

#[test]
fn the_input_of_the_item_is_an_open_input_of_the_block() {
    let refused = |each: Value, values: Option<Value>| {
        let mut n = vec![("type", s("block:job")), (KEY, each)];
        if let Some(v) = values {
            n.push(("values", v));
        }
        let v = flow(&[("job", job())], &[("j", map(&n))], &[]);
        match def::compile(&v).unwrap_err() {
            DefError::Each { error, .. } => error,
            e => panic!("{e}"),
        }
    };
    let with = |input: &str| map(&[("items", arr(&["a"])), ("input", s(input))]);
    assert!(matches!(
        refused(with("nope"), None),
        EachError::NoInput { .. }
    ));
    assert!(matches!(
        refused(with("fixed"), None),
        EachError::ReadOnly { .. }
    ));
    assert!(matches!(
        refused(with("site"), Some(map(&[("site", s("b"))]))),
        EachError::InValues { .. }
    ));
    assert_eq!(
        refused(
            map(&[("items", arr(&["a"])), ("input", Value::UInt(3))]),
            None
        ),
        EachError::InputText
    );
    // the instance's own constants are checked under its id, as without each
    let v = flow(
        &[("job", job())],
        &[(
            "j",
            map(&[
                ("type", s("block:job")),
                (KEY, items(&["a"])),
                ("values", map(&[("fixed", s("y"))])),
            ]),
        )],
        &[],
    );
    assert!(said(&v).starts_with("nodes.j.values.fixed: job.fixed is read-only"));
}

#[test]
fn an_item_left_in_a_target_is_refused() {
    let lone = |path: &str, action: &str| {
        flow(
            &[],
            &[(
                "c",
                map(&[
                    ("type", s("invoke")),
                    ("path", s(path)),
                    ("action", s(action)),
                ]),
            )],
            &[],
        )
    };
    // outside a copy
    assert!(matches!(
        def::compile(&lone("wy/{item}/sys/links", "install")).unwrap_err(),
        DefError::Unexpanded { .. }
    ));
    assert_eq!(
        said(&lone("wy/{item}/sys/links", "install")),
        "nodes.c.path: wy/{item}/sys/links/~act/install: {item} stands for a whole segment, \
         and only inside an instance with each"
    );
    // inside a copy: only a whole segment of `path`
    let partial = |path: &str, action: &str| {
        let block = map(&[(
            "nodes",
            map(&[(
                "c",
                map(&[
                    ("type", s("invoke")),
                    ("path", s(path)),
                    ("action", s(action)),
                ]),
            )]),
        )]);
        flow(&[("job", block)], &[("j", fleet(items(&["a"])))], &[])
    };
    for (path, action) in [
        ("wy/d/downstream/plc_{item}", "edit"),
        ("wy/d/sys/links", "{item}"),
    ] {
        assert!(
            matches!(
                def::compile(&partial(path, action)).unwrap_err(),
                DefError::Unexpanded { .. }
            ),
            "{path} {action}"
        );
    }
    // a `set` is filled as an `invoke` is
    let block = map(&[(
        "nodes",
        map(&[(
            "w",
            map(&[("type", s("set")), ("path", s("downstream/m/{item}/p"))]),
        )]),
    )]);
    let v = own(&[("job", block)], &[("j", fleet(items(&["g1"])))], &[]);
    assert_eq!(
        crate::command_targets(&v, "s").unwrap(),
        ["wy/s/downstream/m/g1/p/~set"]
    );
}

/// A block `leaf` with a `set` on `downstream/m/{item}/p`, used inside other blocks.
fn leaf() -> Value {
    map(&[
        (
            "nodes",
            map(&[(
                "w",
                map(&[("type", s("set")), ("path", s("downstream/m/{item}/p"))]),
            )]),
        ),
        (
            "inputs",
            Value::Array(vec![map(&[("name", s("in")), ("to", s("w.in"))])]),
        ),
    ])
}

#[test]
fn the_item_reaches_blocks_and_repeats_inside_a_copy() {
    // a plain instance inside the copied block: its command path gets the item too
    let outer = map(&[("nodes", map(&[("l", map(&[("type", s("block:leaf"))]))]))]);
    let v = own(
        &[("leaf", leaf()), ("outer", outer)],
        &[(
            "j",
            map(&[("type", s("block:outer")), (KEY, items(&["a", "b"]))]),
        )],
        &[],
    );
    assert_eq!(
        crate::command_targets(&v, "s").unwrap(),
        ["wy/s/downstream/m/a/p/~set", "wy/s/downstream/m/b/p/~set"]
    );
    let (d, _) = def::compile(&v).unwrap();
    assert!(d.nodes.contains_key("j/1/l/w"));
    // a repeat inside a copy: one repeat per copy, its model filled with the copy's item
    let with_repeat = map(&[(
        "nodes",
        map(&[("r", map(&[("type", s("repeat")), ("block", s("leaf"))]))]),
    )]);
    let v = own(
        &[("leaf", leaf()), ("outer", with_repeat)],
        &[(
            "j",
            map(&[("type", s("block:outer")), (KEY, items(&["a", "b"]))]),
        )],
        &[],
    );
    let (d, _) = def::compile(&v).unwrap();
    assert_eq!(
        d.repeats.keys().map(String::as_str).collect::<Vec<_>>(),
        ["j/0/r", "j/1/r"]
    );
    assert_eq!(cfg_text(&d, "j/1/r/w", "path"), Some(s("downstream/m/b/p")));
}

#[test]
fn each_inside_a_copy_or_a_repeat_is_refused() {
    // a copied block holding an instance with each
    let outer = map(&[(
        "nodes",
        map(&[("l", map(&[("type", s("block:leaf")), (KEY, items(&["x"]))]))]),
    )]);
    let v = own(
        &[("leaf", leaf()), ("outer", outer)],
        &[(
            "j",
            map(&[("type", s("block:outer")), (KEY, items(&["a"]))]),
        )],
        &[],
    );
    match def::compile(&v).unwrap_err() {
        DefError::Each { node, error } => {
            assert_eq!(node, "j/0/l");
            assert_eq!(error, EachError::Nested);
        }
        e => panic!("{e}"),
    }
    // a repeated block holding an instance with each
    let rep = map(&[(
        "nodes",
        map(&[("l", map(&[("type", s("block:leaf")), (KEY, items(&["x"]))]))]),
    )]);
    let v = own(
        &[("leaf", leaf()), ("rep", rep)],
        &[("r", map(&[("type", s("repeat")), ("block", s("rep"))]))],
        &[],
    );
    match def::compile(&v).unwrap_err() {
        DefError::Each { error, .. } => {
            assert_eq!(error, EachError::InRepeat { repeat: "r".into() })
        }
        e => panic!("{e}"),
    }
    // each inside a plain instance is fine: the copies are under it
    let wrap = map(&[(
        "nodes",
        map(&[(
            "l",
            map(&[("type", s("block:leaf")), (KEY, items(&["x", "y"]))]),
        )]),
    )]);
    let v = own(
        &[("leaf", leaf()), ("wrap", wrap)],
        &[("w", map(&[("type", s("block:wrap"))]))],
        &[],
    );
    let (d, _) = def::compile(&v).unwrap();
    assert!(d.nodes.contains_key("w/l/0/w") && d.nodes.contains_key("w/l/1/w"));
}

#[test]
fn copies_count_against_the_node_bound() {
    // 600 copies of a block of two nodes: past the 1000 nodes of step 8 while it is made
    let block = map(&[(
        "nodes",
        map(&[
            ("a", map(&[("type", s("hub"))])),
            ("b", map(&[("type", s("hub"))])),
        ]),
    )]);
    let list: Vec<String> = (0..600).map(|i| format!("i{i}")).collect();
    let list: Vec<&str> = list.iter().map(String::as_str).collect();
    let v = flow(&[("job", block)], &[("j", fleet(items(&list)))], &[]);
    assert!(matches!(
        def::compile(&v).unwrap_err(),
        DefError::ExpandedNodes
    ));
}

/// The charge made before any copy is never stricter than the expansion: a list whose
/// copies bring the flow to exactly 1000 nodes and instances compiles, one more is refused.
/// `outer` places itself, `x`, and the instance `i` of `inner` with its 2 nodes: 5 per copy;
/// the flow has `pad` plain nodes before `j` (ids sort first) and `j` itself.
#[test]
fn the_charge_before_the_copies_is_the_expansion() {
    let inner = map(&[(
        "nodes",
        map(&[
            ("a", map(&[("type", s("not"))])),
            ("b", map(&[("type", s("not"))])),
        ]),
    )]);
    let outer = map(&[(
        "nodes",
        map(&[
            ("x", map(&[("type", s("not"))])),
            ("i", map(&[("type", s("block:inner"))])),
        ]),
    )]);
    let at = |pad: usize, copies: usize| {
        let list: Vec<String> = (0..copies).map(|i| format!("i{i}")).collect();
        let list: Vec<&str> = list.iter().map(String::as_str).collect();
        let pads: Vec<(String, Value)> = (0..pad)
            .map(|k| (format!("a{k}"), map(&[("type", s("not"))])))
            .collect();
        let mut nodes: Vec<(&str, Value)> =
            pads.iter().map(|(n, v)| (n.as_str(), v.clone())).collect();
        nodes.push(("j", map(&[("type", s("block:outer")), (KEY, items(&list))])));
        own(
            &[("inner", inner.clone()), ("outer", outer.clone())],
            &nodes,
            &[],
        )
    };
    // 4 + 1 + 199 × 5 = 1000
    let (d, _) = def::compile(&at(4, 199)).unwrap();
    assert_eq!(d.nodes.len(), 4 + 199 * 3);
    assert!(matches!(
        def::compile(&at(5, 199)).unwrap_err(),
        DefError::ExpandedNodes
    ));
    assert!(matches!(
        def::compile(&at(0, 200)).unwrap_err(),
        DefError::ExpandedNodes
    ));
    def::compile(&at(0, 199)).unwrap();
}

/// An item fills a whole segment wherever it stands, the section too: the copy is the node
/// as if its key had been written out, so every check of a target (proofs, step 7b, the
/// own-site `sys` refusal of a deploy) sees the same key. `{item}/links` with the item `sys`
/// is the node `sys/links` and the target `wy/s/sys/links/~act/install`.
#[test]
fn an_item_in_the_section_is_the_key_written_out() {
    let block = |path: &str| {
        map(&[(
            "nodes",
            map(&[(
                "call",
                map(&[
                    ("type", s("invoke")),
                    ("path", s(path)),
                    ("action", s("install")),
                ]),
            )]),
        )])
    };
    let filled = own(
        &[("job", block("{item}/links"))],
        &[("j", fleet(items(&["sys"])))],
        &[],
    );
    let written = own(
        &[("job", block("sys/links"))],
        &[("j", fleet(items(&["x"])))],
        &[],
    );
    let (a, _) = def::compile(&filled).unwrap();
    let (b, _) = def::compile(&written).unwrap();
    assert_eq!(a.nodes["j/0/call"].cfg, b.nodes["j/0/call"].cfg);
    let targets = crate::command_targets(&filled, "s").unwrap();
    assert_eq!(targets, ["wy/s/sys/links/~act/install"]);
    assert_eq!(targets, crate::command_targets(&written, "s").unwrap());
}

#[test]
fn an_instance_without_each_is_as_before() {
    let v = own(
        &[("leaf", leaf())],
        &[(
            "l",
            map(&[("type", s("block:leaf")), ("other", Value::UInt(1))]),
        )],
        &[],
    );
    assert_eq!(
        said(&v),
        "nodes.l.other: unknown field (an instance of a custom block takes values and each)"
    );
}
