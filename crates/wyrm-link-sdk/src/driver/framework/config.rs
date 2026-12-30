//! Node configs as the framework keeps them: the raw tree, typed slots
//! (valid or failed), names for people and folders.

use super::*;

/// Bootstrap tree (`~def.params`):
/// `{poll_unsubscribed?, connections: {<c>: {..Conn, kind?, enabled?, devices:
/// {<d>: {..Dev, kind?, enabled?, points: {<p>: {..Point, kind?}}, folders?:
/// {<f>: {points, folders?}}}}}}}`.
/// `kind` names the node kind on levels with several (default: the first).
/// `folders` only with [`Driver::FOLDERS`]; a tree is written without the
/// key where a level has no folders (as before folders).
#[derive(Debug, Clone, PartialEq)]
pub struct Tree(pub Value);

impl FromParams for Tree {
    fn from_params(v: &Value) -> Result<Self> {
        match v {
            Value::Map(_) | Value::Null => Ok(Tree(v.clone())),
            _ => Err(LinkError::invalid_parameter("params must be a map")),
        }
    }
}

pub(super) type Map = BTreeMap<String, Value>;

pub(super) fn map_of(v: &Value) -> Map {
    match v {
        Value::Map(m) => m.clone(),
        _ => Map::new(),
    }
}

/// A node config: parsed when valid, raw (with the error) when not.
#[derive(Clone)]
pub(super) struct Slot {
    /// The params type of the node's level.
    pub(super) lvl: &'static dyn Lvl,
    pub(super) cfg: Option<CfgRef>,
    /// The params as given, without `kind`.
    pub(super) raw: Value,
    /// The node kind (`""` on a single-kind level).
    pub(super) kind: String,
    /// The name people read instead of the key (`attr.display`, ADR
    /// 0042); never part of the path.
    pub(super) display: Option<String>,
    pub(super) error: Option<String>,
}

/// The structural fields of a node's params `m` (`kind`, `display`,
/// `enabled`, `name`), taken by the record reader `f`; what it leaves in `m`
/// is the driver's params.
pub(super) fn structural<T>(m: &mut Map, f: impl FnOnce(&mut Record) -> T) -> T {
    let mut r = Record::of(std::mem::take(m));
    let out = f(&mut r);
    *m = r.rest();
    out
}

/// The text that names a node kind.
fn kind_name(v: &mut Value) -> std::result::Result<String, decode::Fault> {
    <String as decode::ArgValue>::from_value(v).or(Err(decode::Fault::Type("a name")))
}

/// `kind` taken out of `m` on a level with several kinds, where it is
/// structural: absent, `null` or on a level with one kind → `None`; anything
/// but text is refused (and still taken).
pub(super) fn take_kind(
    lvl: &dyn Lvl,
    m: &mut Map,
) -> std::result::Result<Option<String>, decode::DecodeError> {
    take_kind_of(multi_kind(lvl), m)
}

fn take_kind_of(
    many: bool,
    m: &mut Map,
) -> std::result::Result<Option<String>, decode::DecodeError> {
    match many {
        true => structural(m, |r| r.opt_with("kind", kind_name)),
        false => Ok(None),
    }
}

/// Field of a connection in the stored tree ([`ConnEntry::imported`]).
pub(super) const IMPORTED: &str = "imported";

/// The mark [`IMPORTED`] taken out of `m`. What is no `false` marks: only the framework writes it.
pub(super) fn is_imported(m: &mut Map) -> bool {
    match structural(m, |r| r.opt::<bool>(IMPORTED)) {
        Ok(v) => v.unwrap_or(false),
        Err(_) => true,
    }
}

/// A switch of the tree (`enabled`, `poll_unsubscribed`) taken out of `m`: on
/// unless it is `false`; a value of another type leaves it on.
pub(super) fn on_unless_false(m: &mut Map, name: &str) -> bool {
    structural(m, |r| r.opt::<bool>(name))
        .ok()
        .flatten()
        .unwrap_or(true)
}

/// Field of a connection, device or point that names it for people
/// (ADR 0042): structural like `kind`, so no driver param may use it.
pub const DISPLAY: &str = "display";

/// The longest name for people, in bytes.
pub const MAX_DISPLAY: usize = 128;

/// `display` taken out of `m`: absent → `None`, `null` or empty text →
/// `Some(None)` (clear it), text → `Some(Some(..))` (trimmed).
pub(super) fn take_display(m: &mut Map) -> Result<Option<Option<String>>> {
    // a `null` that is there clears the name, so it is told from absent
    let Some(v) = structural(m, |r| r.present(DISPLAY)) else {
        return Ok(None);
    };
    if matches!(v, Value::Null) {
        return Ok(Some(None));
    }
    let t: String = decode::item(DISPLAY, v)?;
    let t = t.trim();
    if t.len() > MAX_DISPLAY {
        return Err(LinkError::invalid_parameter(format!(
            "{DISPLAY}: at most {MAX_DISPLAY} bytes"
        )));
    }
    Ok(Some((!t.is_empty()).then(|| t.to_owned())))
}

/// `m` with the name for people beside the params (tree, export).
pub(super) fn with_display(mut m: Map, display: &Option<String>) -> Map {
    if let Some(d) = display {
        m.insert(DISPLAY.into(), Value::Str(d.clone()));
    }
    m
}

/// A level with several node kinds stores and shows `kind`.
pub(super) fn multi_kind(lvl: &dyn Lvl) -> bool {
    lvl.kinds().len() > 1
}

/// The params of a stored or imported node `raw` of level `lvl` as
/// [`Lvl::parse`] takes them: its name for people, the kind given (`""`:
/// none), and what is the driver's.
pub fn params_of(lvl: &dyn Lvl, raw: &Value) -> (Option<String>, String, Value) {
    params_in(multi_kind(lvl), raw)
}

/// [`params_of`] a level that has several kinds (`many`) or one.
pub fn params_in(many: bool, raw: &Value) -> (Option<String>, String, Value) {
    // `kind` is structural only on levels with several kinds (their
    // params may not use that name); elsewhere it is a driver param.
    let mut m = map_of(raw);
    // A stored or imported name that is not text is dropped, not fatal.
    let display = take_display(&mut m).ok().flatten().flatten();
    // A stored kind that is not text is dropped too: the first kind is tried.
    let given = take_kind_of(many, &mut m)
        .ok()
        .flatten()
        .unwrap_or_default();
    (display, given, Value::Map(m))
}

/// The fields of a stored connection that are the framework's, and the rest.
pub struct ConnFields {
    pub enabled: bool,
    /// Its params came with an import, and nobody has entered them since.
    pub imported: bool,
    pub devices: Map,
    /// As [`params_in`] takes them.
    pub params: Map,
}

/// The connection `raw` of a tree. `own_mark`: the driver has a param of its own with the name of
/// the mark `imported`.
pub fn conn_fields(raw: &Value, own_mark: bool) -> ConnFields {
    let mut params = map_of(raw);
    ConnFields {
        enabled: is_enabled(&mut params),
        imported: !own_mark && is_imported(&mut params),
        devices: take(&mut params, "devices")
            .map(|v| map_of(&v))
            .unwrap_or_default(),
        params,
    }
}

impl Slot {
    /// The node of level `lvl` with the params `raw`. `Err`: the driver gave
    /// no answer, so nothing is known of the node.
    pub(super) fn parse(lvl: &'static dyn Lvl, raw: Value) -> Result<Self> {
        let (display, given, raw) = params_of(lvl, &raw);
        Ok(match lvl.parse(&given, &raw) {
            Ok(cfg) => Self {
                lvl,
                kind: cfg.kind().to_owned(),
                cfg: Some(cfg),
                raw,
                display,
                error: None,
            },
            Err(Refused::NoAnswer(e)) => return Err(e),
            Err(Refused::Config(e)) => Self {
                lvl,
                kind: if given.is_empty() {
                    lvl.kinds().first().map(|k| k.id).unwrap_or("").to_owned()
                } else {
                    given
                },
                cfg: None,
                raw,
                display,
                error: Some(e.message),
            },
        })
    }

    /// The node of level `lvl` with the valid config `cfg`.
    pub(super) fn valid(lvl: &'static dyn Lvl, cfg: CfgRef) -> Self {
        Self {
            lvl,
            raw: cfg.to_value(),
            kind: cfg.kind().to_owned(),
            cfg: Some(cfg),
            display: None,
            error: None,
        }
    }

    /// This slot with the name for people `display`.
    pub(super) fn named(mut self, display: Option<String>) -> Self {
        self.display = display;
        self
    }

    /// The node's meta with its name for people as `attr.display`.
    pub(super) fn label(&self, meta: NodeMeta) -> NodeMeta {
        match &self.display {
            Some(d) => meta.display(d.clone()),
            None => meta,
        }
    }

    /// The parameters of this node's kind.
    pub(super) fn schema(&self) -> Vec<ParamSpec> {
        self.lvl.kind_schema(&self.kind).unwrap_or_default()
    }

    /// Values shown in `~meta.cfg` and pre-filled in `edit`.
    pub(super) fn shown(&self) -> Map {
        let mut m = match &self.cfg {
            Some(c) => c.public_map(),
            None => {
                // An invalid config (possibly of an unknown kind): leave out
                // the secrets of every kind of the level.
                let secret = self.lvl.all_secret_names();
                let mut m = map_of(&self.raw);
                m.retain(|k, _| !secret.contains(&k.as_str()));
                m
            }
        };
        if multi_kind(self.lvl) {
            m.insert("kind".into(), Value::Str(self.kind.clone()));
        }
        m
    }

    /// The params with secrets and `kind` (the sealed tree only).
    pub(super) fn stored(&self) -> Map {
        let mut m = map_of(&self.raw);
        if multi_kind(self.lvl) {
            m.insert("kind".into(), Value::Str(self.kind.clone()));
        }
        with_display(m, &self.display)
    }

    /// Take out of `m`, the stored params of a connection, each text that is the default of its
    /// param and that a version of the driver may take for an entered address
    /// ([`erased::Erased::stores_defaults`]).
    pub(super) fn leave_defaults_out(&self, drv: Drv, m: &mut Map) {
        let texts = !drv.stores_defaults();
        for s in self.schema() {
            // a choice too: it is a text in the tree, and one version's choice may be
            // the next one's address
            let text = matches!(s.ty, TypeCode::String | TypeCode::Enum);
            let out = s.reach.is_some() || (texts && text);
            if out && s.default.is_some() && m.get(s.name) == s.default.as_ref() {
                m.remove(s.name);
            }
        }
    }

    /// The params of a branch export: as shown, and each secret that has a
    /// value as [`branch::NOT_EXPORTED`].
    pub(super) fn exported(&self) -> Map {
        let mut m = with_display(self.shown(), &self.display);
        let raw = map_of(&self.raw);
        let secret = match &self.cfg {
            Some(_) => self
                .schema()
                .into_iter()
                .filter(|s| s.secret)
                .map(|s| s.name)
                .collect(),
            None => self.lvl.all_secret_names(),
        };
        for name in secret {
            if raw.get(name).is_some_and(|v| !blank(v)) {
                m.insert(name.into(), Value::Str(branch::NOT_EXPORTED.into()));
            }
        }
        m
    }

    /// An imported node whose required secret was left out does not load:
    /// say how to fix it.
    pub(super) fn note_reenter(&mut self, at: &str, reenter: &[String]) {
        let missing = reenter
            .iter()
            .any(|r| r.rsplit_once('.').is_some_and(|(node, _)| node == at));
        if let (Some(e), true) = (&mut self.error, missing) {
            e.push_str(" (secrets are not imported: enter them again with edit)");
        }
    }
}

/// An empty value (no secret given).
pub(super) fn blank(v: &Value) -> bool {
    match v {
        Value::Null => true,
        Value::Str(s) => s.is_empty(),
        _ => false,
    }
}

/// A folder's path below its device (empty: the device itself).
pub(super) type Folder = Vec<String>;

/// `folder` with `name` below it.
pub(super) fn child(folder: &[String], name: &str) -> Folder {
    let mut f = folder.to_vec();
    f.push(name.to_owned());
    f
}

/// The key of `folder` below `base`.
pub(super) fn below(base: &str, folder: &[String]) -> String {
    if folder.is_empty() {
        base.to_owned()
    } else {
        format!("{base}/{}", folder.join("/"))
    }
}
