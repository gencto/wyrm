//! The branch format of `export` and `import` (ruling 11): one connection,
//! device or folder with everything below it, as JSON text.
//!
//! ```text
//! {"format": "wyrm-driver-branch/1", "driver": "<Driver::NAME>",
//!  "kind": "connection" | "device" | "folder", "name": "<id>",
//!  "params": {..}, "enabled": true, "children": [<node>, ..]}
//! <node> = {"kind", "name", "params", "enabled"?, "children"?}
//! ```
//!
//! * `kind` is the level; on a level with several node kinds the node kind
//!   is `params.kind`, as in the tree.
//! * `enabled` only on connections and devices; `children` of a connection
//!   are devices, of a device or folder folders and points; a point has none.
//! * Secrets are never exported: a secret with a value is `"<not exported>"`
//!   ([`NOT_EXPORTED`]), and an import never takes a secret from the text.
//! * The text is untrusted: at most [`MAX_BYTES`] and [`MAX_NODES`], counted
//!   while it is read, and what it takes in memory is charged against a
//!   [`DecodeBudget`] ([`MAX_DECODED`], or that of [`parse_within`]). Every key
//!   is known, and the framework validates every node's params like `add_*`.
//!   A copy has the same node bound.

use crate::error::{LinkError, Result};
use serde::de::{DeserializeSeed, Deserializer, Error as _, MapAccess, SeqAccess, Visitor};
use serde_json::{Map as JsonMap, Number, Value as Json};
use std::collections::BTreeMap;
use std::fmt;
use wyrm_core::budget::{Charge, MAX_DECODED_DEPTH};
use wyrm_core::codec::CodecError;
use wyrm_core::decode::{DecodeError, Record};
use wyrm_core::{DecodeBudget, Value};

/// The `format` of this version.
pub const FORMAT: &str = "wyrm-driver-branch/1";
/// The value of an exported secret.
pub const NOT_EXPORTED: &str = "<not exported>";
/// Largest branch text (export and import).
pub const MAX_BYTES: usize = 4 * 1024 * 1024;
/// Most memory that a branch text may take once it is read, bytes: that of
/// [`MAX_NODES`] nodes with 40 params each.
pub const MAX_DECODED: usize = 64 << 20;
/// Most items (values and names) of a branch text: one for each 4 bytes.
const MAX_ITEMS: usize = MAX_BYTES / 4;
/// Most nodes in one branch (export, import and copy), its top node
/// included. Declaring is quadratic in the children of one parent (each new
/// child publishes its parent's `~meta` with the list of children): 4000
/// points in one folder take about 2 s (release, Apple M4 Max), so a branch
/// of this size stays well inside [`ACTION_MS`] on slower boards.
pub const MAX_NODES: usize = 5_000;
/// The bound on one `copy` or `import` call (its `timeout_ms`).
pub const ACTION_MS: u32 = 60_000;

wyrm_core::name_enum! {
    /// The level of a branch node.
    pub enum Level as "branch level" {
        Connection => "connection",
        Device => "device",
        Folder => "folder",
        Point => "point",
    }
}

impl Level {
    /// The levels a node of this level may hold.
    fn holds(self, folders: bool) -> &'static [Level] {
        match self {
            Level::Connection => &[Level::Device],
            Level::Device | Level::Folder if folders => &[Level::Folder, Level::Point],
            Level::Device | Level::Folder => &[Level::Point],
            Level::Point => &[],
        }
    }

    /// `enabled` belongs to connections and devices.
    fn has_enabled(self) -> bool {
        matches!(self, Level::Connection | Level::Device)
    }
}

fn names(levels: &[Level]) -> String {
    levels
        .iter()
        .map(|l| format!("{:?}", l.name()))
        .collect::<Vec<_>>()
        .join(" or ")
}

/// One node of a branch with everything below it.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub level: Level,
    pub name: String,
    /// As exported: node kind in `kind` (several kinds), secrets as
    /// [`NOT_EXPORTED`].
    pub params: BTreeMap<String, Value>,
    pub enabled: bool,
    pub children: Vec<Node>,
}

impl Node {
    /// This node and every node below it.
    pub fn count(&self) -> usize {
        1 + self.children.iter().map(Node::count).sum::<usize>()
    }

    fn to_json(&self) -> JsonMap<String, Json> {
        let mut m = JsonMap::new();
        m.insert("kind".into(), Json::String(self.level.name().into()));
        m.insert("name".into(), Json::String(self.name.clone()));
        m.insert(
            "params".into(),
            Json::Object(
                self.params
                    .iter()
                    .map(|(k, v)| (k.clone(), to_json(v)))
                    .collect(),
            ),
        );
        if self.level.has_enabled() {
            m.insert("enabled".into(), Json::Bool(self.enabled));
        }
        if self.level != Level::Point {
            m.insert(
                "children".into(),
                Json::Array(
                    self.children
                        .iter()
                        .map(|c| Json::Object(c.to_json()))
                        .collect(),
                ),
            );
        }
        m
    }
}

fn too_many() -> String {
    format!("more than {MAX_NODES} nodes")
}

fn too_large() -> LinkError {
    LinkError::new(
        wyrm_core::Status::OutOfRange,
        format!("branch: larger than {MAX_BYTES} bytes or {MAX_NODES} nodes"),
    )
}

/// Refuse a copy of more than [`MAX_NODES`] nodes.
pub fn check_copy(nodes: usize) -> Result<()> {
    if nodes > MAX_NODES {
        return Err(LinkError::new(
            wyrm_core::Status::OutOfRange,
            format!("copy: {nodes} nodes, more than {MAX_NODES}"),
        ));
    }
    Ok(())
}

/// `node` of `driver` as branch text; refused when it would not import
/// again ([`MAX_BYTES`], [`MAX_NODES`]).
pub fn to_text(driver: &str, node: &Node) -> Result<String> {
    if node.count() > MAX_NODES {
        return Err(too_large());
    }
    let mut m = JsonMap::new();
    m.insert("format".into(), Json::String(FORMAT.into()));
    m.insert("driver".into(), Json::String(driver.into()));
    m.extend(node.to_json());
    let text = serde_json::to_string(&Json::Object(m))
        .map_err(|e| LinkError::internal(format!("branch: {e}")))?;
    if text.len() > MAX_BYTES {
        return Err(too_large());
    }
    Ok(text)
}

/// Parse branch text of `driver` whose top node is one of `top`.
/// `folders`: the driver has folders ([`crate::Driver::FOLDERS`]).
pub fn parse(text: &str, driver: &str, folders: bool, top: &[Level]) -> Result<Node> {
    let mut budget = DecodeBudget::new(MAX_DECODED, MAX_ITEMS, MAX_DECODED_DEPTH);
    parse_within(text, driver, folders, top, &mut budget)
}

/// [`parse`], charged against `budget`: texts that come together share one.
pub fn parse_within(
    text: &str,
    driver: &str,
    folders: bool,
    top: &[Level],
    budget: &mut DecodeBudget,
) -> Result<Node> {
    let bad = |e: String| LinkError::invalid_parameter(format!("json: {e}"));
    if text.len() > MAX_BYTES {
        return Err(bad(format!("more than {MAX_BYTES} bytes")));
    }
    let v = budget
        .charged(|budget| {
            let mut de = serde_json::Deserializer::from_str(text);
            let mut nodes = 0;
            let v = Read {
                budget,
                nodes: &mut nodes,
                place: Place::Node,
            }
            .deserialize(&mut de)?;
            de.end().map(|()| v)
        })
        .map_err(|e| match e {
            CodecError::Budget(spent) => bad(spent.to_string()),
            CodecError::Decode(e) | CodecError::Encode(e) => bad(e),
        })?;
    top_node(v, driver, folders, top)
}

/// A branch already decoded (an import built by a driver, Task 7).
pub fn from_value(v: &Value, driver: &str, folders: bool, top: &[Level]) -> Result<Node> {
    top_node(v.clone(), driver, folders, top)
}

fn top_node(v: Value, driver: &str, folders: bool, top: &[Level]) -> Result<Node> {
    let mut r = Record::new(v)
        .map_err(|_not_a_map| LinkError::invalid_parameter("json: expected a branch object"))?;
    let field = |e: DecodeError| LinkError::invalid_parameter(e.to_string());
    if r.opt::<String>("format").map_err(field)?.as_deref() != Some(FORMAT) {
        return Err(LinkError::invalid_parameter(format!(
            "format: expected {FORMAT:?}"
        )));
    }
    match r.opt::<String>("driver").map_err(field)? {
        Some(d) if d == driver => {}
        Some(d) => {
            return Err(LinkError::invalid_parameter(format!(
                "driver: {d:?} is not {driver:?}"
            )))
        }
        None => {
            return Err(LinkError::invalid_parameter(format!(
                "driver: expected {driver:?}"
            )))
        }
    }
    let mut nodes = 0;
    node(r, "", folders, top, &mut nodes)
}

/// One node map at `at` (the path above it, for errors). Every name it holds
/// is a field of a node: any other is refused.
fn node(
    mut r: Record,
    at: &str,
    folders: bool,
    allowed: &[Level],
    nodes: &mut usize,
) -> Result<Node> {
    *nodes += 1;
    if *nodes > MAX_NODES {
        return Err(LinkError::invalid_parameter(format!(
            "json: {}",
            too_many()
        )));
    }
    let name: String = r.req("name").map_err(|e| {
        LinkError::invalid_parameter(match at.is_empty() {
            true => e.to_string(),
            false => format!("{at}: {e}"),
        })
    })?;
    let here = if at.is_empty() {
        name.clone()
    } else {
        format!("{at}/{name}")
    };
    let bad = |what: String| LinkError::invalid_parameter(format!("{here}: {what}"));
    let field = |e: DecodeError| bad(e.to_string());
    let level = match r.opt::<String>("kind").map_err(field)? {
        Some(k) => Level::from_name(&k)
            .filter(|l| allowed.contains(l))
            .ok_or_else(|| {
                bad(format!(
                    "kind: {k:?} does not fit here (expected {})",
                    names(allowed)
                ))
            })?,
        None => return Err(bad(format!("kind: expected {}", names(allowed)))),
    };
    let params: BTreeMap<String, Value> = r.or("params", BTreeMap::new()).map_err(field)?;
    if level == Level::Folder && !params.is_empty() {
        return Err(bad("params: a folder has none".into()));
    }
    let enabled = match (
        r.opt::<bool>("enabled").map_err(field)?,
        level.has_enabled(),
    ) {
        (None, _) => true,
        (Some(b), true) => b,
        (Some(_), false) => return Err(bad(format!("enabled: not on a {}", level.name()))),
    };
    let holds = level.holds(folders);
    let children = match r.opt_list("children", |_path, c| Ok(c)).map_err(field)? {
        None => Vec::new(),
        Some(a) if a.is_empty() || !holds.is_empty() => {
            let mut out = Vec::with_capacity(a.len());
            for c in a {
                let c = Record::new(c)
                    .map_err(|_not_a_map| bad("children: expected objects".into()))?;
                out.push(node(c, &here, folders, holds, nodes)?);
            }
            out
        }
        Some(_) => return Err(bad(format!("children: a {} has none", level.name()))),
    };
    if let Some(k) = r.rest().into_keys().next() {
        return Err(bad(format!("{k}: unknown field")));
    }
    Ok(Node {
        level,
        name,
        params,
        enabled,
        children,
    })
}

/// A WYRM value as JSON (params hold numbers, strings and booleans; a
/// non-finite float becomes `null`, bytes an array of numbers).
fn to_json(v: &Value) -> Json {
    match v {
        Value::Null => Json::Null,
        Value::Bool(b) => Json::Bool(*b),
        Value::Int(i) => Json::Number((*i).into()),
        Value::UInt(u) => Json::Number((*u).into()),
        Value::Float(f) => Number::from_f64(*f).map_or(Json::Null, Json::Number),
        Value::Str(s) => Json::String(s.clone()),
        Value::Bytes(b) => Json::Array(b.iter().map(|x| Json::Number((*x).into())).collect()),
        Value::Array(a) => Json::Array(a.iter().map(to_json).collect()),
        Value::Map(m) => Json::Object(m.iter().map(|(k, v)| (k.clone(), to_json(v))).collect()),
    }
}

/// Where a JSON value stands in a branch.
#[derive(Clone, Copy, PartialEq)]
enum Place {
    Node,
    Children,
    Other,
}

/// Reads one JSON value. It asks the budget before it makes anything, and
/// counts the nodes. serde_json bounds the nesting (128).
struct Read<'a> {
    budget: &'a mut DecodeBudget,
    nodes: &'a mut usize,
    place: Place,
}

impl Read<'_> {
    /// The reader of what is in this value.
    fn inner(&mut self, place: Place) -> Read<'_> {
        Read {
            budget: self.budget,
            nodes: self.nodes,
            place,
        }
    }
}

impl<'de> DeserializeSeed<'de> for Read<'_> {
    type Value = Value;

    fn deserialize<D: Deserializer<'de>>(self, d: D) -> std::result::Result<Value, D::Error> {
        self.budget.count().map_err(D::Error::custom)?;
        d.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Read<'_> {
    type Value = Value;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a JSON value")
    }

    fn visit_unit<E>(self) -> std::result::Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_bool<E>(self, b: bool) -> std::result::Result<Value, E> {
        Ok(Value::Bool(b))
    }

    fn visit_u64<E>(self, u: u64) -> std::result::Result<Value, E> {
        Ok(Value::UInt(u))
    }

    fn visit_i64<E>(self, i: i64) -> std::result::Result<Value, E> {
        Ok(Value::Int(i))
    }

    fn visit_f64<E>(self, f: f64) -> std::result::Result<Value, E> {
        Ok(Value::Float(f))
    }

    fn visit_str<E: serde::de::Error>(self, s: &str) -> std::result::Result<Value, E> {
        Name(self.budget).visit_str(s).map(Value::Str)
    }

    fn visit_seq<A: SeqAccess<'de>>(mut self, mut a: A) -> std::result::Result<Value, A::Error> {
        let place = match self.place {
            Place::Children => Place::Node,
            Place::Node | Place::Other => Place::Other,
        };
        let mut all = Vec::new();
        while let Some(v) = a.next_element_seed(self.inner(place))? {
            self.budget.room(&mut all).map_err(A::Error::custom)?;
            all.push(v);
        }
        Ok(Value::Array(all))
    }

    fn visit_map<A: MapAccess<'de>>(mut self, mut a: A) -> std::result::Result<Value, A::Error> {
        let is_node = self.place == Place::Node;
        if is_node {
            *self.nodes += 1;
            if *self.nodes > MAX_NODES {
                return Err(A::Error::custom(too_many()));
            }
        }
        let mut all = BTreeMap::new();
        while let Some(k) = a.next_key_seed(Name(self.budget))? {
            let place = match is_node && k == "children" {
                true => Place::Children,
                false => Place::Other,
            };
            let v = a.next_value_seed(self.inner(place))?;
            self.budget
                .entry::<String, Value>(all.len())
                .map_err(A::Error::custom)?;
            all.insert(k, v);
        }
        Ok(Value::Map(all))
    }
}

/// Reads one text, charged before it is copied.
struct Name<'a>(&'a mut DecodeBudget);

impl<'de> DeserializeSeed<'de> for Name<'_> {
    type Value = String;

    fn deserialize<D: Deserializer<'de>>(self, d: D) -> std::result::Result<String, D::Error> {
        self.0.count().map_err(D::Error::custom)?;
        d.deserialize_str(self)
    }
}

impl Visitor<'_> for Name<'_> {
    type Value = String;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a text")
    }

    fn visit_str<E: serde::de::Error>(self, s: &str) -> std::result::Result<String, E> {
        self.0.text(s.len()).map_err(E::custom)?;
        Ok(s.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(name: &str) -> Node {
        Node {
            level: Level::Point,
            name: name.into(),
            params: BTreeMap::from([("addr".into(), Value::UInt(3))]),
            enabled: true,
            children: vec![],
        }
    }

    #[test]
    fn round_trip() {
        let n = Node {
            level: Level::Device,
            name: "d1".into(),
            params: BTreeMap::from([
                ("unit".into(), Value::UInt(7)),
                ("scale".into(), Value::Float(1.0)),
                ("offset".into(), Value::Int(-2)),
            ]),
            enabled: false,
            children: vec![
                Node {
                    level: Level::Folder,
                    name: "f".into(),
                    params: BTreeMap::new(),
                    enabled: true,
                    children: vec![point("p")],
                },
                point("q"),
            ],
        };
        let text = to_text("x", &n).unwrap();
        assert!(text.contains(FORMAT));
        let back = parse(&text, "x", true, &[Level::Device]).unwrap();
        assert_eq!(back, n);
        // Without folders the folder child does not fit.
        let e = parse(&text, "x", false, &[Level::Device]).unwrap_err();
        assert!(
            e.message.starts_with("d1/f: kind: \"folder\""),
            "{}",
            e.message
        );
    }

    #[test]
    fn values_read_as_json_says() {
        let read = |params: &str| {
            let text = format!(
                r#"{{"format":"{FORMAT}","driver":"x","kind":"device","name":"d","params":{params}}}"#
            );
            parse(&text, "x", true, &[Level::Device]).map(|n| n.params)
        };
        let all = r#"{"a":[null,true,7,-7,18446744073709551615,-0,1.5,1e3,"\u0041\n"],"b":{"c":{}},
            "d":1,"d":2,"children":[{},{}]}"#;
        let none = || Value::Map(BTreeMap::new());
        let want = BTreeMap::from([
            (
                "a".into(),
                Value::Array(vec![
                    Value::Null,
                    Value::Bool(true),
                    Value::UInt(7),
                    Value::Int(-7),
                    Value::UInt(u64::MAX),
                    Value::Float(-0.0),
                    Value::Float(1.5),
                    Value::Float(1000.0),
                    Value::Str("A\n".into()),
                ]),
            ),
            ("b".into(), Value::Map([("c".into(), none())].into())),
            // the last one counts
            ("d".into(), Value::UInt(2)),
            ("children".into(), Value::Array(vec![none(), none()])),
        ]);
        assert_eq!(read(all).unwrap(), want);
        // only what stands for a node is counted as one
        let many = |n: usize| vec!["{}"; n].join(",");
        assert!(read(&format!(r#"{{"children":[{}]}}"#, many(MAX_NODES + 1))).is_ok());
        for bad in ["{} {}", "{\"a\":1e999}", "{1:2}", "[[1]"] {
            let e = read(bad).unwrap_err().message;
            assert!(e.starts_with("json: "), "{bad}: {e}");
        }
        let deep = format!("{}{}", "[".repeat(200), "]".repeat(200));
        assert!(read(&deep).is_err());
    }

    #[test]
    fn each_part_of_a_text_is_charged() {
        let text = format!(
            r#"{{"format":"{FORMAT}","driver":"x","kind":"device","name":"d","params":{{"a":[{}]}}}}"#,
            vec!["0"; 1000].join(",")
        );
        let read = |bytes, items| {
            let mut budget = DecodeBudget::new(bytes, items, MAX_DECODED_DEPTH);
            parse_within(&text, "x", true, &[Level::Device], &mut budget).map_err(|e| e.message)
        };
        // the top and five fields with a name each, one param with its name, and its numbers
        let items = 1 + 2 * 5 + 2 + 1000;
        assert!(read(1 << 20, items).is_ok());
        let e = read(1 << 20, items - 1).unwrap_err();
        assert_eq!(e, format!("json: more than {} items", items - 1));
        // the list of the numbers
        let list = 1000 * std::mem::size_of::<Value>();
        let e = read(list, items).unwrap_err();
        assert_eq!(e, format!("json: more than {list} bytes when decoded"));
        // nothing comes after the branch
        let e = parse(&format!("{text} 1"), "x", true, &[Level::Device]).unwrap_err();
        assert!(e.message.contains("trailing"), "{}", e.message);
    }

    #[test]
    fn refusals_name_the_field() {
        let ok = r#"{"format":"wyrm-driver-branch/1","driver":"x","kind":"folder","name":"f","params":{}}"#;
        assert!(parse(ok, "x", true, &[Level::Folder]).is_ok());
        for (text, top, needle) in [
            (ok.replace("/1", "/2"), Level::Folder, "format"),
            (ok.replace(r#""x""#, r#""y""#), Level::Folder, "driver"),
            (ok.to_owned(), Level::Connection, "kind"),
            (
                ok.replace(r#""name":"f""#, r#""name":1"#),
                Level::Folder,
                "name",
            ),
            (
                ok.replace(r#""params":{}"#, r#""params":{"a":1}"#),
                Level::Folder,
                "params",
            ),
            (
                ok.replace(r#""params":{}"#, r#""enabled":true"#),
                Level::Folder,
                "enabled",
            ),
            (
                ok.replace(r#""params":{}"#, r#""more":1"#),
                Level::Folder,
                "more",
            ),
            (
                ok.replace(
                    r#""params":{}"#,
                    r#""children":[{"kind":"point","name":"p","children":[1]}]"#,
                ),
                Level::Folder,
                "f/p: children",
            ),
            ("[]".to_owned(), Level::Folder, "json"),
            ("{".to_owned(), Level::Folder, "json"),
        ] {
            let e = parse(&text, "x", true, &[top]).unwrap_err();
            assert!(e.message.contains(needle), "{needle}: {}", e.message);
        }
    }
}
