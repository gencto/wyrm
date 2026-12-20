//! The arguments of the engine's actions (docs/rust-rules.md rule 7): one struct per shape,
//! which is both what `~meta` declares (`X::action()`) and what the handler reads
//! (`X::decode(args)?`). A value of the wrong type, or a name no field takes, is refused with
//! the field's name.

use std::collections::BTreeMap;
use wyrm_core::args::{ArgValue, Fault};
use wyrm_core::{TypeCode, Value};
use wyrm_link_sdk::Args;

/// `proofs`: target key → the deployer's token for it (ADR 0008, 0075). A token is bytes; a
/// proof of another type is refused, never read as "no proof".
#[derive(Debug, Default)]
pub struct Proofs(pub BTreeMap<String, Vec<u8>>);

impl Proofs {
    /// The token for target `key`.
    pub fn get(&self, key: &str) -> Option<&[u8]> {
        self.0.get(key).map(Vec::as_slice)
    }
}

impl ArgValue for Proofs {
    const TYPE: TypeCode = TypeCode::Map;
    fn from_value(v: &mut Value) -> Result<Self, Fault> {
        let m = <BTreeMap<String, Value>>::from_value(v)?;
        if !m.values().all(|t| matches!(t, Value::Bytes(_))) {
            // left as it was, so the decoder clears it
            *v = Value::Map(m);
            return Err(Fault::Type("a map of target key → token bytes"));
        }
        m.into_iter()
            .map(|(key, mut tok)| Ok((key, Vec::<u8>::from_value(&mut tok)?)))
            .collect::<Result<_, Fault>>()
            .map(Proofs)
    }
}

/// `deploy {def, proofs?}`.
#[derive(Args)]
pub struct Deploy {
    #[param(display = "Definition")]
    pub def: BTreeMap<String, Value>,
    #[param(display = "Proofs", desc = "target key → the deployer's token for it")]
    pub proofs: Option<Proofs>,
}

/// `validate {def}`.
#[derive(Args)]
pub struct Validate {
    #[param(display = "Definition")]
    pub def: BTreeMap<String, Value>,
}

/// The live values asked for (`watch`, `preview`; ADR 0038): which nodes, how often.
#[derive(Args)]
pub struct Live {
    #[param(display = "Nodes", desc = "node ids; absent or empty: every node")]
    pub nodes: Option<Vec<String>>,
    #[param(display = "Max (Hz)", desc = "rows per second at most")]
    pub max_hz: Option<f64>,
}

/// `preview {def, nodes?, max_hz?}`: a draft in a sandbox whose sinks only report.
#[derive(Args)]
pub struct Preview {
    #[param(display = "Definition")]
    pub def: BTreeMap<String, Value>,
    #[param(flatten)]
    pub live: Live,
}

/// `ports {nodes?}`: one row of the live port values.
#[derive(Args)]
pub struct Ports {
    #[param(display = "Nodes", desc = "node ids; absent or empty: every node")]
    pub nodes: Option<Vec<String>>,
}

/// `put_artifact {bytes}`: a component is larger than a gateway's WebSocket frame, so
/// `editor: file` lets it go by `POST /api/invoke` (ADR 0011).
#[derive(Args)]
pub struct PutArtifact {
    #[param(editor = "file", display = "Component")]
    pub bytes: Vec<u8>,
}

/// `put_block {name, def}` (ADR 0040 §3).
#[derive(Args)]
pub struct PutBlock {
    #[param(display = "Name")]
    pub name: String,
    #[param(display = "Definition")]
    pub def: BTreeMap<String, Value>,
}

/// `remove_block {name}`, `get_block {name}`.
#[derive(Args)]
pub struct BlockName {
    #[param(display = "Name")]
    pub name: String,
}

/// `rollback {version, proofs?}`: an earlier definition deployed as the next version.
#[derive(Args)]
pub struct Rollback {
    #[param(display = "Version")]
    pub version: u64,
    #[param(display = "Proofs", desc = "target key → the deployer's token for it")]
    pub proofs: Option<Proofs>,
}

/// `trigger {node, port?}`: one run of a block (ADR 0040 §2), or one firing of one of its
/// trigger ports (ADR 0077 §2).
#[derive(Args)]
pub struct Trigger {
    #[param(display = "Node")]
    pub node: String,
    #[param(
        display = "Port",
        desc = "a trigger port of the node (reset, next, start, …); absent: the node's run"
    )]
    pub port: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use wyrm_core::meta::{Editor, ParamMeta};

    fn map(kv: &[(&str, Value)]) -> Value {
        Value::Map(
            kv.iter()
                .map(|(k, v)| ((*k).to_owned(), v.clone()))
                .collect(),
        )
    }

    /// What `~meta` declared before the structs (type, required, editor) is what they declare.
    #[test]
    fn the_declared_parameters_are_the_old_ones() {
        type Shape = (
            &'static str,
            Option<TypeCode>,
            Option<bool>,
            Option<wyrm_core::named::OrUnknown<Editor>>,
        );
        type Params = Vec<(&'static str, ParamMeta)>;
        let shape = |p: Params| -> Vec<Shape> {
            p.into_iter()
                .map(|(n, m)| (n, m.ty, m.required, m.editor))
                .collect()
        };
        let def = || ("def", ParamMeta::of(TypeCode::Map).required(true));
        let proofs = || ("proofs", ParamMeta::of(TypeCode::Map));
        let nodes = || ("nodes", ParamMeta::of(TypeCode::Array));
        let max_hz = || ("max_hz", ParamMeta::of(TypeCode::Number));
        let name = || ("name", ParamMeta::of(TypeCode::String).required(true));
        let cases: [(Params, Params); 9] = [
            (Deploy::params(), vec![def(), proofs()]),
            (Validate::params(), vec![def()]),
            (Preview::params(), vec![def(), nodes(), max_hz()]),
            (Live::params(), vec![nodes(), max_hz()]),
            (Ports::params(), vec![nodes()]),
            (
                PutArtifact::params(),
                vec![(
                    "bytes",
                    ParamMeta::of(TypeCode::Binary)
                        .required(true)
                        .editor(Editor::File),
                )],
            ),
            (PutBlock::params(), vec![name(), def()]),
            (
                Rollback::params(),
                vec![
                    ("version", ParamMeta::of(TypeCode::Number).required(true)),
                    proofs(),
                ],
            ),
            (
                Trigger::params(),
                vec![
                    ("node", ParamMeta::of(TypeCode::String).required(true)),
                    ("port", ParamMeta::of(TypeCode::String)),
                ],
            ),
        ];
        for (now, before) in cases {
            assert_eq!(shape(now), shape(before));
        }
        assert_eq!(shape(BlockName::params()), shape(vec![name()]));
    }

    #[test]
    fn a_wrong_type_is_refused_with_its_name() {
        let def = Value::Map(BTreeMap::new());
        let e = Deploy::decode(map(&[
            ("def", def.clone()),
            (
                "proofs",
                map(&[("wy/s/downstream/m/p/~set", Value::from("tok"))]),
            ),
        ]))
        .err()
        .unwrap();
        assert_eq!(e.field, "proofs");
        let ok = Deploy::decode(map(&[
            ("def", def.clone()),
            ("proofs", map(&[("k", Value::Bytes(vec![1, 2]))])),
        ]))
        .unwrap();
        assert_eq!(ok.proofs.unwrap().get("k"), Some(&[1u8, 2][..]));
        assert_eq!(
            Deploy::decode(map(&[("def", Value::from("x"))]))
                .err()
                .unwrap()
                .field,
            "def"
        );
        assert_eq!(
            Trigger::decode(map(&[("node", Value::UInt(1))]))
                .err()
                .unwrap()
                .field,
            "node"
        );
        assert_eq!(
            Live::decode(map(&[("nodes", Value::from("a"))]))
                .err()
                .unwrap()
                .field,
            "nodes"
        );
    }
}
