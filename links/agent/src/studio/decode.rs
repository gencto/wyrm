//! Every shape of Studio's part, read once (docs/rust-rules.md rule 7): `studio` and `draft`
//! of an ask, the input of the model's tools, a draft by the contract, an answer of Studio.

use super::contract::{self, StudioError, StudioOp};
use serde_json::{json, Map, Value as Json};
use std::collections::BTreeMap;
use wyrm_core::args::{by_name, Fault};
use wyrm_core::decode::{DecodeError, Record};
use wyrm_core::hex::is_lower_hex;
use wyrm_core::Value;

/// The form of `studio` in an ask this link reads.
const V: u64 = 1;
/// Bytes of a part's id (`selection`), of a node key (`studio_open`).
const MAX_SELECTION: usize = 256;
const MAX_NODE: usize = 512;
/// Projects in one answer.
const MAX_PROJECTS: usize = 200;
/// Faults of a draft shown to the model; the rest is a count.
const MAX_FAULTS: usize = 40;
/// Bytes of a page's document and of a flow's definition, of an artifact.
const MAX_PAGE: usize = 256 * 1024;
const MAX_ARTIFACT: usize = 1024 * 1024;

/// `[A-Za-z0-9._-]{1,64}`: a project, a page, a flow.
fn is_name(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// `[A-Za-z0-9_-]{1,59}\.html`.
fn is_file(s: &str) -> bool {
    s.strip_suffix(".html").is_some_and(|stem| {
        (1..=59).contains(&stem.len())
            && stem
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    })
}

fn wrong(r: &Record, name: &str, what: &'static str) -> DecodeError {
    DecodeError::new(r.path_of(name), Fault::Type(what))
}

/// An optional text that `good` takes.
fn text(
    r: &mut Record,
    name: &str,
    what: &'static str,
    good: impl Fn(&str) -> bool,
) -> Result<Option<String>, DecodeError> {
    match r.opt::<String>(name)? {
        Some(s) if !good(&s) => Err(wrong(r, name, what)),
        s => Ok(s),
    }
}

fn name(r: &mut Record, field: &str) -> Result<Option<String>, DecodeError> {
    text(r, field, "a name of [A-Za-z0-9._-], at most 64", is_name)
}

// ---- the ask ----

/// `studio` of an ask: the Studio that answers, and what its person has on screen.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct StudioAsk {
    /// The one Studio whose answers count.
    pub instance: String,
    /// The catalog its pages are written with.
    pub catalog: String,
    /// The model may read the person's projects.
    pub read: bool,
    /// Names of what is on screen.
    pub screen: BTreeMap<&'static str, String>,
}

impl StudioAsk {
    /// Names it does not know are left: a newer Studio may say more.
    pub(crate) fn read(map: BTreeMap<String, Value>) -> Result<Self, DecodeError> {
        let mut r = Record::at("studio", Value::Map(map))?;
        if r.req::<u64>("v")? != V {
            return Err(wrong(&r, "v", "1"));
        }
        let instance: String = r.req("instance")?;
        if !is_lower_hex(&instance, 16) {
            return Err(wrong(&r, "instance", "32 hex digits"));
        }
        let catalog: String = r.req("catalog")?;
        if catalog.is_empty() || catalog.len() > 64 {
            return Err(wrong(&r, "catalog", "a catalog's name"));
        }
        let mut screen = BTreeMap::new();
        screen.extend(name(&mut r, "project")?.map(|s| ("project", s)));
        screen.extend(name(&mut r, "page")?.map(|s| ("page", s)));
        screen.extend(name(&mut r, "flow")?.map(|s| ("flow", s)));
        let part = text(&mut r, "selection", "a part's id, at most 256 bytes", |s| {
            s.len() <= MAX_SELECTION
        })?;
        screen.extend(part.map(|s| ("selection", s)));
        Ok(Self {
            instance,
            catalog,
            read: r.or("read", false)?,
            screen,
        })
    }
}

/// `draft {id, accepted, said?}` of a follow-up ask: what the person did with a draft.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DraftSaid {
    pub id: String,
    pub accepted: bool,
    pub said: Option<String>,
}

impl DraftSaid {
    pub(crate) fn read(map: BTreeMap<String, Value>) -> Result<Self, DecodeError> {
        let mut r = Record::at("draft", Value::Map(map))?;
        let id: String = r.req("id")?;
        if id.is_empty() || id.len() > 64 {
            return Err(wrong(&r, "id", "a draft's id, at most 64 bytes"));
        }
        Ok(Self {
            id,
            accepted: r.req("accepted")?,
            said: r
                .opt::<String>("said")?
                .map(|s| crate::truncate(s.trim(), crate::MAX_ANSWER))
                .filter(|s| !s.is_empty()),
        })
    }
}

// ---- the model's tools (but `draft`) ----

fn input(j: &Json) -> Result<Record, DecodeError> {
    match wyrm_mcp_core::json::json_to_value(j) {
        Ok(v) => Record::new(v),
        Err(_bad_bytes) => Err(DecodeError::new("", Fault::Type("a map of names"))),
    }
}

/// Nothing is left of the input: a name the tool does not have is a mistake of the model.
fn only(r: Record) -> Result<(), DecodeError> {
    match r.rest().into_keys().next() {
        Some(k) => Err(DecodeError::new(k, Fault::Unknown)),
        None => Ok(()),
    }
}

/// `ui_catalog {part?}`.
pub(super) fn catalog_part(j: &Json) -> Result<Option<String>, DecodeError> {
    let mut r = input(j)?;
    let part = r.opt("part")?;
    only(r).map(|()| part)
}

/// `studio_projects {}`.
pub(super) fn projects_input(j: &Json) -> Result<(), DecodeError> {
    only(input(j)?)
}

/// `studio_read {project, page? | file?, from?}`: the first byte asked for.
pub(super) fn read_input(j: &Json) -> Result<usize, DecodeError> {
    let mut r = input(j)?;
    if name(&mut r, "project")?.is_none() {
        return Err(DecodeError::new("project", Fault::Missing));
    }
    let page = name(&mut r, "page")?;
    let file = text(&mut r, "file", "a file's name, at most 64 bytes", |s| {
        (1..=64).contains(&s.len())
    })?;
    if page.is_some() && file.is_some() {
        return Err(wrong(&r, "file", "one of `page` and `file`, not both"));
    }
    let from = r.or("from", 0)?;
    only(r).map(|()| from)
}

/// `studio_open`: exactly one of `{workspace}`, `{node}`, `{project, page?}`, `{flow}`.
/// Which workspaces there are is Studio's to say.
pub(super) fn open_input(j: &Json) -> Result<(), DecodeError> {
    let mut r = input(j)?;
    let workspace = name(&mut r, "workspace")?;
    let node = text(&mut r, "node", "a node key, at most 512 bytes", |s| {
        (1..=MAX_NODE).contains(&s.len())
    })?;
    let project = name(&mut r, "project")?;
    let page = name(&mut r, "page")?;
    let flow = name(&mut r, "flow")?;
    only(r)?;
    if page.is_some() && project.is_none() {
        return Err(DecodeError::new("project", Fault::Missing));
    }
    let given = [workspace, node, project, flow];
    match given.iter().flatten().count() {
        1 => Ok(()),
        _ => Err(DecodeError::new(
            "",
            Fault::Type("one of `workspace`, `node`, `project` (with `page`), `flow`"),
        )),
    }
}

// ---- answers of Studio ----

/// What Studio answered to a call.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Answer {
    /// The list as Studio gave it.
    Projects(Json),
    /// A part of a document, its first line before it.
    Read(String),
    Draft {
        /// The draft's id in Studio's inbox; `None`: it was not taken.
        id: Option<String>,
        /// The answer for the model.
        told: Json,
    },
    /// The chip is there.
    Open,
    /// Studio did not do it.
    Not(StudioError, String),
}

/// `error {code, message}`.
pub(super) fn error(map: BTreeMap<String, Value>) -> Result<Answer, DecodeError> {
    let mut r = Record::at("error", Value::Map(map))?;
    Ok(Answer::Not(
        r.req_with("code", by_name::<StudioError>)?,
        r.or("message", String::new())?,
    ))
}

/// `result` of a call of `op`; `from` is the first byte a `read` asked for.
pub(super) fn result(op: StudioOp, from: usize, v: Value) -> Result<Answer, DecodeError> {
    match op {
        StudioOp::Projects => match &v {
            Value::Array(p) if p.len() <= MAX_PROJECTS => {
                Ok(Answer::Projects(wyrm_mcp_core::json::value_to_json(&v)))
            }
            _ => Err(DecodeError::new(
                "result",
                Fault::Type("a list of at most 200 projects"),
            )),
        },
        StudioOp::Read => part(Record::at("result", v)?, from),
        StudioOp::Draft => draft_answer(Record::at("result", v)?),
        StudioOp::Open => {
            let mut r = Record::at("result", v)?;
            match r.req::<bool>("ok")? {
                true => Ok(Answer::Open),
                false => Err(wrong(&r, "ok", "true, or an `error`")),
            }
        }
    }
}

/// One part of a document: `{from, to, size, next | base, text}`. The numbers must be those
/// of the text, and the hash comes with the last part alone: nobody replaces a document they
/// did not read to its end.
fn part(mut r: Record, asked: usize) -> Result<Answer, DecodeError> {
    let body: String = r.req("text")?;
    if body.len() > contract::MAX_PART {
        return Err(wrong(&r, "text", "at most 48000 bytes"));
    }
    let from: usize = r.req("from")?;
    if from != asked {
        return Err(wrong(&r, "from", "the byte the call asked for"));
    }
    let to: usize = r.req("to")?;
    if from.checked_add(body.len()) != Some(to) {
        return Err(wrong(&r, "to", "`from` and the bytes of `text`"));
    }
    let size: usize = r.req("size")?;
    let next = r.opt::<usize>("next")?;
    let base = r.opt::<String>("base")?;
    let on = match (next, base) {
        (None, Some(base)) if to == size => match is_lower_hex(&base, 32) {
            true => format!("end, base {base}"),
            false => return Err(wrong(&r, "base", "a SHA-256 in hex")),
        },
        (Some(n), None) if n == to && to < size && !body.is_empty() => format!("next {n}"),
        _ => {
            return Err(wrong(
                &r,
                "next",
                "`next` = `to` before the end, `base` alone at the end",
            ))
        }
    };
    Ok(Answer::Read(format!(
        "bytes {from}–{to} of {size}, {on}\n{body}"
    )))
}

/// `{ok, id?, faults, more?}`.
fn draft_answer(mut r: Record) -> Result<Answer, DecodeError> {
    let ok: bool = r.req("ok")?;
    let id = match ok {
        true => Some(r.req::<String>("id")?).filter(|s| s.len() <= 64),
        false => None,
    };
    if ok && id.is_none() {
        return Err(wrong(&r, "id", "a draft's id, at most 64 bytes"));
    }
    let faults = r.list("faults", |_, v| Ok(wyrm_mcp_core::json::value_to_json(&v)))?;
    let more = r.or::<usize>("more", 0)?;
    Ok(Answer::Draft {
        told: told(id.as_deref(), faults, more),
        id,
    })
}

/// What the model is told of a draft: at most [`MAX_FAULTS`] faults, then how many more.
fn told(id: Option<&str>, mut faults: Vec<Json>, more: usize) -> Json {
    let more = more.saturating_add(faults.len().saturating_sub(MAX_FAULTS));
    faults.truncate(MAX_FAULTS);
    let mut m = Map::from_iter([
        ("ok".to_owned(), Json::Bool(id.is_some())),
        ("faults".to_owned(), Json::Array(faults)),
    ]);
    m.extend(id.map(|id| ("id".to_owned(), id.into())));
    if more > 0 {
        m.insert("more".to_owned(), more.into());
    }
    Json::Object(m)
}

// ---- a draft ----

/// A draft that reads by the contract, on its way to Studio.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct DraftIn {
    pub title: String,
    /// The JSON of the draft, whole.
    pub body: String,
}

/// Reads the input of `draft` by `contracts/studio/draft.schema.json` and the bounds in
/// bytes. `Err` is the answer for the model, with every field at fault in the form Studio
/// gives its own faults. What the schema cannot say is for Studio.
pub(super) fn draft(j: &Json) -> Result<DraftIn, Json> {
    let mut faults = Vec::new();
    let title = draft_fields(j, &mut faults);
    let body = j.to_string();
    if body.len() > contract::MAX_DRAFT {
        fault(&mut faults, None, "", "over 2 MiB in all");
    }
    match title {
        Some(title) if faults.is_empty() => Ok(DraftIn { title, body }),
        _ => Err(told(None, faults, 0)),
    }
}

fn fault(faults: &mut Vec<Json>, change: Option<usize>, at: &str, text: &str) {
    let mut f = json!({"level": "bad", "text": text});
    if let Json::Object(m) = &mut f {
        m.extend(change.map(|c| ("change".to_owned(), c.into())));
        if !at.is_empty() {
            m.insert("at".to_owned(), at.into());
        }
    }
    faults.push(f);
}

/// One object of a draft while its fields are read; each is taken by name, and a name left
/// over is a fault.
struct Fields<'a, 'f> {
    map: &'a Map<String, Json>,
    /// `changes[0].`, or empty.
    at: String,
    change: Option<usize>,
    known: Vec<&'static str>,
    faults: &'f mut Vec<Json>,
}

impl<'a> Fields<'a, '_> {
    fn bad(&mut self, name: &str, text: &str) {
        fault(
            self.faults,
            self.change,
            &format!("{}{name}", self.at),
            text,
        );
    }

    fn opt(&mut self, name: &'static str) -> Option<&'a Json> {
        self.known.push(name);
        self.map.get(name)
    }

    fn req(&mut self, name: &'static str) -> Option<&'a Json> {
        let v = self.opt(name);
        if v.is_none() {
            self.bad(name, "is missing");
        }
        v
    }

    /// `v` is a text of at most `max` characters.
    fn chars(&mut self, name: &str, v: Option<&'a Json>, max: usize) -> Option<&'a str> {
        let v = v?;
        let s = v.as_str().filter(|s| s.chars().count() <= max);
        if s.is_none() {
            self.bad(name, &format!("must be a text of at most {max} characters"));
        }
        s
    }

    /// `v` is a text `good` takes.
    fn like(&mut self, name: &str, v: Option<&Json>, good: fn(&str) -> bool, what: &str) {
        if v.is_some_and(|v| !v.as_str().is_some_and(good)) {
            self.bad(name, what);
        }
    }

    fn name(&mut self, name: &str, v: Option<&Json>) {
        self.like(name, v, is_name, "must be 1 to 64 of A-Z a-z 0-9 . _ -");
    }

    /// The hash the author read, or null.
    fn base(&mut self) {
        let v = self.req("base").filter(|v| !v.is_null());
        self.like(
            "base",
            v,
            |s| is_lower_hex(s, 32),
            "must be the hash of the last part of studio_read, or null for something new",
        );
    }

    /// `v` is a list of at most `max` items `good` takes.
    fn list(
        &mut self,
        name: &str,
        v: Option<&Json>,
        max: usize,
        good: impl Fn(&Json) -> bool,
        what: &str,
    ) {
        let Some(v) = v else { return };
        let Some(items) = v.as_array() else {
            return self.bad(name, "must be a list");
        };
        if items.len() > max {
            self.bad(name, &format!("must be a list of at most {max}"));
        }
        for (i, _) in items.iter().enumerate().filter(|(_, x)| !good(x)) {
            self.bad(&format!("{name}[{i}]"), what);
        }
    }

    fn texts(&mut self, name: &'static str, v: Option<&Json>, max: usize, len: usize) {
        self.list(
            name,
            v,
            max,
            |x| x.as_str().is_some_and(|s| s.chars().count() <= len),
            &format!("must be a text of at most {len} characters"),
        );
    }

    fn within(&mut self, name: &str, bytes: usize, max: usize) {
        if bytes > max {
            self.bad(name, &format!("has {bytes} bytes; at most {max}"));
        }
    }

    fn done(mut self) {
        let map = self.map;
        for k in map.keys().filter(|k| !self.known.contains(&k.as_str())) {
            // the name is the model's: as much of it as tells which one
            let k: String = k.chars().take(64).collect();
            fault(
                self.faults,
                self.change,
                &format!("{}{k}", self.at),
                "is no field of a draft",
            );
        }
        self.known.clear();
    }
}

/// The draft's title, when it has one.
fn draft_fields(j: &Json, faults: &mut Vec<Json>) -> Option<String> {
    let Some(map) = j.as_object() else {
        fault(faults, None, "", "a draft is an object");
        return None;
    };
    let mut r = Fields {
        map,
        at: String::new(),
        change: None,
        known: Vec::new(),
        faults,
    };
    let title = r.req("title");
    let title = r.chars("title", title, 80);
    if title.is_some_and(str::is_empty) {
        r.bad("title", "must not be empty");
    }
    let why = r.opt("why");
    r.chars("why", why, 300);
    let project = r.opt("project");
    r.name("project", project);
    let changes = r.req("changes");
    r.list("changes", changes, 16, Json::is_object, "must be an object");
    let changes = changes.and_then(Json::as_array);
    if changes.is_some_and(Vec::is_empty) {
        r.bad("changes", "must not be empty");
    }
    r.done();
    let objects = changes.into_iter().flatten().take(16).enumerate();
    for (i, map) in objects.filter_map(|(i, c)| c.as_object().map(|m| (i, m))) {
        change(Fields {
            map,
            at: format!("changes[{i}]."),
            change: Some(i),
            known: Vec::new(),
            faults,
        });
    }
    title.map(str::to_owned)
}

wyrm_core::name_enum! {
    /// What a change of a draft is about.
    enum ChangeKind as "kind of change" without codec {
        Project => "project",
        Page => "page",
        Artifact => "artifact",
        Flow => "flow",
    }
}

fn change(mut r: Fields<'_, '_>) {
    let kind = r.req("kind");
    let Some(kind) = kind else { return };
    match kind.as_str().and_then(ChangeKind::from_name) {
        None => return r.bad("kind", "must be project, page, artifact or flow"),
        Some(ChangeKind::Project) => {
            r.base();
            let v = r.opt("title");
            r.chars("title", v, 80);
            let v = r.opt("description");
            r.chars("description", v, 500);
            let v = r.opt("tags");
            r.texts("tags", v, 8, 32);
            let v = r.opt("style");
            r.chars("style", v, 64);
            let v = r.opt("home");
            r.name("home", v);
            let v = r.opt("nav");
            r.list("nav", v, 64, Json::is_object, "must be an object");
        }
        Some(ChangeKind::Page) => {
            let v = r.req("page");
            r.name("page", v);
            r.base();
            let v = r.req("title");
            r.chars("title", v, 80);
            let v = r.req("doc");
            r.list(
                "doc",
                v,
                usize::MAX,
                Json::is_object,
                "must be an A2UI message",
            );
            if v.and_then(Json::as_array).is_some_and(Vec::is_empty) {
                r.bad("doc", "must not be empty");
            }
            r.within("doc", v.map_or(0, |v| v.to_string().len()), MAX_PAGE);
        }
        Some(ChangeKind::Artifact) => {
            let v = r.req("file");
            r.like(
                "file",
                v,
                is_file,
                "must be 1 to 59 of A-Z a-z 0-9 _ - and `.html`",
            );
            r.base();
            let v = r.req("title");
            r.chars("title", v, 80);
            let v = r.req("html");
            let html = r.chars("html", v, MAX_ARTIFACT);
            r.within("html", html.map_or(0, str::len), MAX_ARTIFACT);
            let v = r.req("reads");
            r.texts("reads", v, 256, 512);
            let v = r.opt("writes");
            r.texts("writes", v, 256, 512);
            let v = r.opt("queries");
            r.texts("queries", v, 256, 512);
        }
        Some(ChangeKind::Flow) => {
            let v = r.req("id");
            r.name("id", v);
            let version = r.req("base").filter(|v| !v.is_null());
            // a whole number, however JSON writes it
            let good = |v: &Json| v.as_f64().is_some_and(|n| n >= 1.0 && n.fract() == 0.0);
            if version.is_some_and(|v| !good(v)) {
                r.bad(
                    "base",
                    "must be the version flow_get names, or null for a new flow",
                );
            }
            let v = r.req("def");
            if v.is_some_and(|v| !v.is_object()) {
                r.bad("def", "must be an object");
            }
            r.within("def", v.map_or(0, |v| v.to_string().len()), MAX_PAGE);
        }
    }
    r.done();
}

#[cfg(test)]
mod tests {
    use super::*;

    const DRAFTS: &str = include_str!("../../../../contracts/studio/drafts.json");
    const CALLS: &str = include_str!("../../../../contracts/studio/calls.json");
    const SCHEMA: &str = include_str!("../../../../contracts/studio/draft.schema.json");

    fn json(s: &str) -> Json {
        serde_json::from_str(s).unwrap()
    }

    fn map(j: &Json) -> BTreeMap<String, Value> {
        match wyrm_mcp_core::json::json_to_value(j).unwrap() {
            Value::Map(m) => m,
            v => panic!("{v:?}"),
        }
    }

    #[test]
    fn a_draft_reads_as_the_schema_says() {
        let schema = jsonschema::validator_for(&json(SCHEMA)).unwrap();
        let drafts = json(DRAFTS);
        for d in drafts["good"].as_array().unwrap() {
            let r = draft(&d["draft"]).unwrap();
            assert_eq!(json(&r.body), d["draft"], "{}", d["name"]);
        }
        for d in drafts["bad"].as_array().unwrap() {
            let r = draft(&d["draft"]);
            if d["schema"] == false {
                assert!(r.is_ok(), "Studio's to refuse: {}", d["name"]);
                continue;
            }
            let told = r.unwrap_err();
            assert_eq!(told["ok"], false);
            let at: Vec<_> = told["faults"]
                .as_array()
                .unwrap()
                .iter()
                .map(|f| &f["at"])
                .collect();
            assert!(at.contains(&&d["at"]), "{}: {told}", d["name"]);
        }
        // one field of a good draft at a time, set to what the schema may or may not take
        let values = [
            Json::Null,
            json!(""),
            json!("x".repeat(81)),
            json!("é".repeat(80)),
            json!("a/b"),
            json!("a.html"),
            json!("f".repeat(64)),
            json!("F".repeat(64)),
            json!(0),
            json!(1),
            json!(2.0),
            json!(1.5),
            json!([]),
            json!([1]),
            json!([{}]),
            json!(["x"]),
            json!(["x".repeat(513)]),
            json!({}),
        ];
        for d in drafts["good"].as_array().unwrap() {
            let good = &d["draft"];
            let mut fields: Vec<String> = ["title", "why", "project", "changes", "other"]
                .map(|f| format!("/{f}"))
                .into();
            for f in [
                "kind",
                "base",
                "title",
                "description",
                "tags",
                "style",
                "home",
                "nav",
                "page",
                "doc",
                "file",
                "html",
                "reads",
                "writes",
                "queries",
                "id",
                "def",
            ] {
                fields.push(format!("/changes/0/{f}"));
            }
            for f in &fields {
                let (parent, key) = f.rsplit_once('/').unwrap();
                let mut tries = Vec::new();
                let mut without = good.clone();
                let o = without.pointer_mut(parent).unwrap().as_object_mut();
                o.unwrap().remove(key);
                tries.push(without);
                for v in &values {
                    let mut with = good.clone();
                    let o = with.pointer_mut(parent).unwrap().as_object_mut();
                    o.unwrap().insert(key.to_owned(), v.clone());
                    tries.push(with);
                }
                for t in tries {
                    assert_eq!(draft(&t).is_ok(), schema.is_valid(&t), "{f}: {t}");
                }
            }
        }
    }

    #[test]
    fn a_draft_over_its_bytes_is_refused() {
        let b = &json(CALLS)["bounds"];
        assert_eq!(b["page"], MAX_PAGE);
        assert_eq!(b["flow"], MAX_PAGE);
        assert_eq!(b["artifact"], MAX_ARTIFACT);
        assert_eq!(b["faults"], MAX_FAULTS);
        let html = |n: usize| {
            // two bytes a character: the schema counts characters, the bound bytes
            json!({"title": "t", "project": "p", "changes": [{"kind": "artifact",
                "file": "a.html", "base": null, "title": "t", "reads": [],
                "html": "é".repeat(n)}]})
        };
        assert!(draft(&html(MAX_ARTIFACT / 2)).is_ok());
        let e = draft(&html(MAX_ARTIFACT / 2 + 1)).unwrap_err();
        assert_eq!(e["faults"][0]["at"], "changes[0].html");
        let mut three = html(MAX_ARTIFACT / 2);
        let c = three["changes"][0].clone();
        three["changes"] = json!([c.clone(), c]);
        assert_eq!(
            draft(&three).unwrap_err()["faults"][0]["text"],
            "over 2 MiB in all"
        );
    }

    #[test]
    fn the_examples_of_the_contract_read() {
        let c = json(CALLS);
        for a in c["ask_studio"].as_array().unwrap() {
            let s = StudioAsk::read(map(a)).unwrap();
            assert_eq!(s.read, a["read"] == true);
        }
        let answers = c["studio_result"].as_array().unwrap();
        for a in answers {
            let op = match (&a["error"], &a["id"]) {
                (Json::Null, id) if *id == 3 => StudioOp::Read,
                (Json::Null, _) => StudioOp::Draft,
                _ => {
                    let e = error(map(&a["error"])).unwrap();
                    assert_eq!(e, Answer::Not(StudioError::NotAllowed, "…".to_owned()));
                    continue;
                }
            };
            let mut r = a["result"].clone();
            if op == StudioOp::Read {
                // the examples leave the text out
                let n = usize::try_from(r["to"].as_u64().unwrap()).unwrap();
                r["text"] = "x".repeat(n).into();
            }
            let v = wyrm_mcp_core::json::json_to_value(&r).unwrap();
            result(op, 0, v).unwrap();
        }
    }

    #[test]
    fn a_part_must_be_what_it_says() {
        let good = json!({"from": 2, "to": 5, "size": 9, "next": 5, "text": "abc"});
        let read = |j: &Json, from| {
            result(
                StudioOp::Read,
                from,
                wyrm_mcp_core::json::json_to_value(j).unwrap(),
            )
        };
        assert_eq!(
            read(&good, 2),
            Ok(Answer::Read("bytes 2–5 of 9, next 5\nabc".to_owned()))
        );
        assert!(read(&good, 0).is_err(), "not the part asked for");
        let hash = "a".repeat(64);
        for (k, v) in [
            ("to", json!(6)),
            ("next", json!(6)),
            ("size", json!(5)),
            ("size", json!(4)),
            // the hash before the end
            ("base", json!(hash)),
            ("text", json!("abcd")),
        ] {
            let mut bad = good.clone();
            bad[k] = v;
            assert!(read(&bad, 2).is_err(), "{k}");
        }
        let end = json!({"from": 2, "to": 5, "size": 5, "base": hash, "text": "abc"});
        assert_eq!(
            read(&end, 2),
            Ok(Answer::Read(format!(
                "bytes 2–5 of 5, end, base {hash}\nabc"
            )))
        );
        let long = json!({"from": 0, "to": 48_001, "size": 48_001, "base": hash,
            "text": "x".repeat(48_001)});
        assert!(read(&long, 0).is_err());
    }

    #[test]
    fn many_faults_are_counted_not_cut() {
        let faults = vec![json!({"level": "bad", "text": "x"}); 43];
        let r = json!({"ok": false, "faults": faults});
        let v = wyrm_mcp_core::json::json_to_value(&r).unwrap();
        let Answer::Draft { id: None, told } = result(StudioOp::Draft, 0, v).unwrap() else {
            panic!("not refused");
        };
        assert_eq!(told["faults"].as_array().unwrap().len(), 40);
        assert_eq!(told["more"], 3);
    }

    #[test]
    fn a_tool_takes_only_its_fields() {
        assert!(open_input(&json!({"project": "p", "page": "main"})).is_ok());
        assert!(open_input(&json!({"flow": "f"})).is_ok());
        for bad in [
            json!({}),
            json!({"page": "main"}),
            json!({"flow": "f", "node": "wy/s/downstream/a"}),
            json!({"flow": "f", "other": 1}),
        ] {
            assert!(open_input(&bad).is_err(), "{bad}");
        }
        assert_eq!(
            read_input(&json!({"project": "p", "file": "a.html", "from": 7})).unwrap(),
            7
        );
        for bad in [
            json!({"page": "main"}),
            json!({"project": "a/b"}),
            json!({"project": "p", "page": "main", "file": "a.html"}),
            json!({"project": "p", "from": -1}),
        ] {
            assert!(read_input(&bad).is_err(), "{bad}");
        }
        assert!(projects_input(&json!({"x": 1})).is_err());
    }

    #[test]
    fn an_ask_names_one_studio() {
        let good = json!({"v": 1, "instance": "0".repeat(32), "catalog": "c", "read": true,
            "project": null, "flow": "f", "selection": "part 1", "later": 1});
        let s = StudioAsk::read(map(&good)).unwrap();
        assert_eq!(s.screen.len(), 2);
        for (k, v) in [
            ("v", json!(2)),
            ("instance", json!("0")),
            ("instance", json!("Z".repeat(32))),
            ("read", json!("yes")),
            ("project", json!("a b")),
            ("selection", json!("x".repeat(257))),
        ] {
            let mut bad = good.clone();
            bad[k] = v;
            assert!(StudioAsk::read(map(&bad)).is_err(), "{k}");
        }
        let d = json!({"id": "d-7", "accepted": false, "said": " not now "});
        assert_eq!(
            DraftSaid::read(map(&d)).unwrap().said.as_deref(),
            Some("not now")
        );
        let long = json!({"id": "d-7", "accepted": true, "said": "x".repeat(3000)});
        let said = DraftSaid::read(map(&long)).unwrap().said.unwrap();
        assert_eq!(said, format!("{}…", "x".repeat(2000)));
        assert!(DraftSaid::read(map(&json!({"id": "d-7"}))).is_err());
    }
}
