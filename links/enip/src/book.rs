//! The register book of a controller (ADR 0059 part 2, ADR 0067): its tag
//! list, read from the Symbol object (0x6B) of the controller and of its
//! programs, structures expanded into their members by the Template
//! object (0x6C), and the folder of points `create_from_book` makes of
//! the rows it picks.
//!
//! A row's `id` is the tag path made a key segment
//! (`Program:Main.Motor.Speed` → `program_main_motor_speed`), so a second
//! read makes the same ids; a second row with the same id gains `_2`.

use crate::cip::{self, CipType, SymType, Symbol, Template, TemplateInfo};
use crate::client::{Route, Session};
use crate::value::DType;
use std::collections::{BTreeMap, HashMap, HashSet};
use wyrm_core::{Status, Value};
use wyrm_link_sdk::driver::{DriverError, ParamEnum};
use wyrm_link_sdk::LinkError;

/// Most rows of one book (the table value's bound).
pub const MAX_ROWS: usize = 10_000;
/// Most symbols read from one controller.
pub const MAX_SYMBOLS: usize = 10_000;
/// Most nested structures expanded.
pub const MAX_DEPTH: usize = 4;
/// The largest array read as one point.
pub const MAX_ARRAY: u32 = 1000;
/// Most elements of one array of structures expanded into rows.
pub const MAX_STRUCT_ELEMENTS: u32 = 100;
/// Most bits of one BOOL array made rows (one point each).
pub const MAX_BOOL_BITS: u32 = 256;
/// Most members looked at for one book or layout, hidden ones counted.
pub const MAX_MEMBERS: usize = 200_000;
/// The largest template definition read.
pub const MAX_DEFINITION: usize = 1024 * 1024;
/// The prefix of a program's name in the controller's symbols.
pub const PROGRAM: &str = "Program:";

wyrm_core::name_enum! {
    /// The type of a row's value.
    pub enum RowType as "row type" without codec {
        Number => "number",
        Bool => "bool",
        Text => "string",
        Array => "array",
        Map => "map",
    }
}

/// One row of a book.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// The point id it makes.
    pub id: String,
    /// The tag path.
    pub address: String,
    pub ty: RowType,
    /// The point's data type, when it makes one.
    pub dtype: Option<DType>,
    pub count: u32,
    /// A point can be made of it.
    pub point: bool,
    /// Why not, when it cannot.
    pub note: String,
}

/// A controller's book.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Book {
    pub rows: Vec<Row>,
    /// The controller had more than the book holds.
    pub truncated: bool,
}

wyrm_core::name_enum! {
    /// The columns of a book's table, in order.
    pub enum Column as "book column" without codec {
        Id => "id",
        Address => "address",
        Name => "name",
        Type => "type",
        Dtype => "dtype",
        Count => "count",
        Unit => "unit",
        Access => "access",
        Point => "point",
        Note => "note",
    }
}

/// Which programs a book reads beside the controller's tags.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Programs {
    None,
    All,
    One(String),
}

impl Programs {
    pub fn parse(text: Option<&str>) -> Programs {
        let Some(p) = text.map(str::trim).filter(|t| !t.is_empty()) else {
            return Programs::None;
        };
        if p == "*" {
            return Programs::All;
        }
        Programs::One(p.strip_prefix(PROGRAM).unwrap_or(p).to_owned())
    }
}

/// The point id of a tag path: lower case, every other character `_`.
pub fn slug(address: &str) -> String {
    let mut out = String::with_capacity(address.len());
    for c in address.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if c != ']' && !out.ends_with('_') {
            out.push('_');
        }
    }
    let t = out.trim_matches('_');
    if t.is_empty() {
        "tag".to_owned()
    } else {
        t.to_owned()
    }
}

fn link_error(e: DriverError) -> LinkError {
    match e {
        DriverError::Transport(m) => LinkError::new(Status::Disconnected, m),
        DriverError::Device(m) => LinkError::timeout(m),
        DriverError::Point(m) => LinkError::invalid_parameter(m),
    }
}

fn garbled(e: cip::CipError) -> LinkError {
    LinkError::new(Status::InvalidMessage, e.to_string())
}

/// What reading a book needs: the session and the route.
pub struct Reading<'a> {
    pub s: &'a mut Session,
    pub route: &'a Route,
    templates: HashMap<u16, Option<(TemplateInfo, Template)>>,
    /// Whole symbol lists by scope, kept by the caller across readings.
    kept: Option<&'a mut SymbolCache>,
    /// What is left of [`MAX_MEMBERS`].
    members_left: usize,
}

/// Whole symbol lists of one route by scope (`None` = the controller).
pub type SymbolCache = HashMap<Option<String>, Vec<Symbol>>;

impl<'a> Reading<'a> {
    pub fn new(s: &'a mut Session, route: &'a Route) -> Reading<'a> {
        Reading {
            s,
            route,
            templates: HashMap::new(),
            kept: None,
            members_left: MAX_MEMBERS,
        }
    }

    /// A reading that keeps whole symbol lists in `kept`.
    pub fn keeping(s: &'a mut Session, route: &'a Route, kept: &'a mut SymbolCache) -> Reading<'a> {
        Reading {
            kept: Some(kept),
            ..Reading::new(s, route)
        }
    }

    /// Take `n` members from what may still be looked at; false when it is
    /// used up.
    pub(crate) fn take_members(&mut self, n: usize) -> bool {
        let left = self.members_left.checked_sub(n);
        self.members_left = left.unwrap_or(0);
        left.is_some()
    }

    /// Every symbol of `scope`, from the kept list when there is one.
    pub(crate) async fn scope_symbols(
        &mut self,
        scope: Option<&str>,
    ) -> Result<Vec<Symbol>, LinkError> {
        let key = scope.map(str::to_owned);
        if let Some(list) = self.kept.as_ref().and_then(|k| k.get(&key)) {
            return Ok(list.clone());
        }
        let (list, _) = self.symbols(scope, MAX_SYMBOLS).await?;
        if let Some(k) = self.kept.as_mut() {
            k.insert(key, list.clone());
        }
        Ok(list)
    }

    async fn call(&mut self, req: Vec<u8>) -> Result<Vec<u8>, LinkError> {
        let (bytes, rtt) = self.s.request(self.route, req).await.map_err(link_error)?;
        let failed = cip::reply(&bytes).map_or(true, |r| r.status != cip::OK);
        self.s.answered(rtt, failed);
        Ok(bytes)
    }

    /// The symbols of the controller, or of one program.
    pub(crate) async fn symbols(
        &mut self,
        scope: Option<&str>,
        room: usize,
    ) -> Result<(Vec<Symbol>, bool), LinkError> {
        let mut out = Vec::new();
        let mut instance: u32 = 0;
        loop {
            let first = u16::try_from(instance).map_err(|e| {
                LinkError::new(
                    Status::InvalidMessage,
                    format!("symbol instance {instance}: {e}"),
                )
            })?;
            let req = cip::list_symbols(scope, first).map_err(garbled)?;
            let bytes = self.call(req).await?;
            let r = cip::reply(&bytes).map_err(garbled)?;
            if r.status != cip::OK && r.status != cip::PARTIAL {
                let what = scope.unwrap_or("the controller");
                return Err(LinkError::new(
                    Status::InvalidParameter,
                    format!("tag list of {what}: {}", cip::status_text(r.status, &r.ext)),
                ));
            }
            let page = cip::parse_symbols(r.data).map_err(garbled)?;
            let Some(last) = page.last().map(|s| s.instance) else {
                return Ok((out, false));
            };
            out.extend(page);
            if out.len() >= room {
                out.truncate(room);
                return Ok((out, true));
            }
            if r.status == cip::OK {
                return Ok((out, false));
            }
            if last < instance {
                return Err(LinkError::new(
                    Status::InvalidMessage,
                    "the symbol list went backwards",
                ));
            }
            instance = last + 1;
        }
    }

    /// The template `id`, read once per book; `None` when the controller
    /// does not give it.
    pub(crate) async fn template(
        &mut self,
        id: u16,
    ) -> Result<Option<(TemplateInfo, Template)>, LinkError> {
        if let Some(t) = self.templates.get(&id) {
            return Ok(t.clone());
        }
        let t = self.read_template(id).await?;
        self.templates.insert(id, t.clone());
        Ok(t)
    }

    async fn read_template(
        &mut self,
        id: u16,
    ) -> Result<Option<(TemplateInfo, Template)>, LinkError> {
        let bytes = self
            .call(TemplateInfo::request(id).map_err(garbled)?)
            .await?;
        let r = cip::reply(&bytes).map_err(garbled)?;
        if r.status != cip::OK {
            tracing::debug!(
                id,
                "template attributes: {}",
                cip::status_text(r.status, &r.ext)
            );
            return Ok(None);
        }
        let info = TemplateInfo::parse(r.data).map_err(garbled)?;
        let want = info.def_bytes();
        if want > MAX_DEFINITION {
            tracing::debug!(
                id,
                want,
                "a template definition beyond {MAX_DEFINITION} bytes"
            );
            return Ok(None);
        }
        let limit = self.s.prepare(self.route).await.map_err(link_error)?;
        let piece = limit.saturating_sub(16).max(64);
        let mut def = Vec::with_capacity(want);
        while def.len() < want {
            let offset =
                u32::try_from(def.len()).map_err(|e| LinkError::internal(e.to_string()))?;
            let len = u16::try_from((want - def.len()).min(piece))
                .map_err(|e| LinkError::internal(e.to_string()))?;
            let bytes = self
                .call(cip::read_template(id, offset, len).map_err(garbled)?)
                .await?;
            let r = cip::reply(&bytes).map_err(garbled)?;
            if r.status != cip::OK && r.status != cip::PARTIAL {
                tracing::debug!(id, "read template: {}", cip::status_text(r.status, &r.ext));
                return Ok(None);
            }
            if r.data.is_empty() {
                break;
            }
            def.extend_from_slice(r.data);
        }
        let t = Template::parse(&def, info.members).map_err(garbled)?;
        Ok(Some((info, t)))
    }
}

/// The row of one atomic tag or member (`array`: it is declared as an
/// array, `elements` long). A BOOL array (a DWORD array) is not one row:
/// see [`bool_rows`].
fn atomic_row(address: String, t: CipType, array: bool, elements: u32) -> Row {
    let id = slug(&address);
    let (point, note) = if elements > MAX_ARRAY {
        (false, "an array of more than 1000 elements")
    } else {
        (true, "")
    };
    let ty = if array {
        RowType::Array
    } else if t == CipType::Bool {
        RowType::Bool
    } else if t == CipType::ShortString {
        RowType::Text
    } else {
        RowType::Number
    };
    Row {
        id,
        address,
        ty,
        dtype: Some(DType::of(t)),
        count: elements,
        point,
        note: note.to_owned(),
    }
}

/// The rows of a BOOL array of `words` 32-bit words (as Logix lists it:
/// DWORD with its size in words): one `bool` row per bit `tag[n]`, the
/// first [`MAX_BOOL_BITS`], and a row without a point for the rest.
fn bool_rows(address: &str, words: u32, rows: &mut Vec<Row>) {
    let bits = words.saturating_mul(32);
    for n in 0..bits.min(MAX_BOOL_BITS) {
        if rows.len() >= MAX_ROWS {
            return;
        }
        let a = format!("{address}[{n}]");
        rows.push(Row {
            id: slug(&a),
            address: a,
            ty: RowType::Bool,
            dtype: Some(DType::Bool),
            count: 1,
            point: true,
            note: String::new(),
        });
    }
    if bits > MAX_BOOL_BITS {
        rows.push(no_point(
            format!("{address}[{MAX_BOOL_BITS}..{}]", bits - 1),
            RowType::Array,
            &format!(
                "a BOOL array of {bits} bits: the book holds its first {MAX_BOOL_BITS}; add the \
                 others by hand (dtype bool)"
            ),
        ));
    }
}

/// The index text of element `linear` of an array of `dims` (row major):
/// `[3]`, `[1,2]`.
fn index_of(mut linear: u32, dims: &[u32]) -> String {
    let mut idx = vec![0u32; dims.len()];
    for (k, &d) in dims.iter().enumerate().rev() {
        let d = d.max(1);
        if let Some(slot) = idx.get_mut(k) {
            *slot = linear % d;
        }
        linear /= d;
    }
    let parts: Vec<String> = idx.iter().map(u32::to_string).collect();
    format!("[{}]", parts.join(","))
}

fn no_point(address: String, ty: RowType, note: &str) -> Row {
    Row {
        id: slug(&address),
        address,
        ty,
        dtype: None,
        count: 1,
        point: false,
        note: note.to_owned(),
    }
}

/// A hidden member: a BOOL's host byte or a system member.
fn hidden(name: &str) -> bool {
    name.starts_with("ZZZZZZZZZZ") || name.starts_with("__") || name.is_empty()
}

/// The declared dimensions of a symbol (empty for a scalar).
fn dims_of(dims: &[u32; 3], n: u8) -> Vec<u32> {
    dims.iter()
        .take(usize::from(n))
        .map(|&d| d.max(1))
        .collect()
}

fn product(dims: &[u32]) -> u32 {
    dims.iter()
        .fold(1u32, |acc, &d| acc.saturating_mul(d.max(1)))
}

/// Read a controller's book.
pub async fn read(r: &mut Reading<'_>, programs: &Programs) -> Result<Book, LinkError> {
    let (mut symbols, mut truncated) = r.symbols(None, MAX_SYMBOLS).await?;
    let mut scoped: Vec<(String, Symbol)> = Vec::new();
    let names: Vec<String> = symbols
        .iter()
        .filter_map(|s| s.name.strip_prefix(PROGRAM).map(str::to_owned))
        .collect();
    let wanted: Vec<String> = match programs {
        Programs::None => Vec::new(),
        Programs::All => names,
        Programs::One(p) => {
            if !names.iter().any(|n| n == p) {
                return Err(LinkError::invalid_parameter(format!(
                    "program: the controller has no program {p:?} (it has {names:?})"
                )));
            }
            vec![p.clone()]
        }
    };
    for p in wanted {
        let scope = format!("{PROGRAM}{p}");
        let room = MAX_SYMBOLS.saturating_sub(symbols.len() + scoped.len());
        if room == 0 {
            truncated = true;
            break;
        }
        let (list, cut) = r.symbols(Some(&scope), room).await?;
        truncated |= cut;
        scoped.extend(list.into_iter().map(|s| (scope.clone(), s)));
    }
    symbols.retain(|s| !s.name.starts_with(PROGRAM));
    let all = symbols
        .into_iter()
        .map(|s| (None, s))
        .chain(scoped.into_iter().map(|(p, s)| (Some(p), s)));
    let mut rows = Vec::new();
    for (scope, s) in all {
        if s.ty.is_system() || hidden(&s.name) {
            continue;
        }
        let address = match scope {
            Some(p) => format!("{p}.{}", s.name),
            None => s.name.clone(),
        };
        let whole = expand(r, address, s.ty, dims_of(&s.dims, s.ty.dims()), &mut rows).await?;
        if !whole || rows.len() >= MAX_ROWS {
            rows.truncate(MAX_ROWS);
            truncated = true;
            break;
        }
    }
    let mut seen: HashSet<String> = HashSet::new();
    for row in &mut rows {
        let base = row.id.clone();
        let mut n = 1;
        while !seen.insert(row.id.clone()) {
            n += 1;
            row.id = format!("{base}_{n}");
        }
    }
    Ok(Book { rows, truncated })
}

/// What is left to expand: a tag (address, type, dimensions, depth), or
/// a row to put in its place.
enum Work {
    Tag(String, SymType, Vec<u32>, usize),
    Row(Row),
}

/// The rows of one tag or member: structures expanded into their
/// members, arrays of structures into their elements (the first
/// [`MAX_STRUCT_ELEMENTS`]), BOOL arrays into their bits. False when it
/// stopped at [`MAX_ROWS`] or [`MAX_MEMBERS`].
async fn expand(
    r: &mut Reading<'_>,
    address: String,
    ty: SymType,
    dims: Vec<u32>,
    rows: &mut Vec<Row>,
) -> Result<bool, LinkError> {
    // an explicit stack: an async fn does not recurse
    let mut work = vec![Work::Tag(address, ty, dims, 0)];
    while let Some(w) = work.pop() {
        if rows.len() >= MAX_ROWS {
            return Ok(false);
        }
        let (address, ty, dims, depth) = match w {
            Work::Tag(a, t, d, n) => (a, t, d, n),
            Work::Row(row) => {
                rows.push(row);
                continue;
            }
        };
        let elems = product(&dims);
        if let Some(t) = ty.atomic() {
            if t == CipType::Dword && !dims.is_empty() {
                bool_rows(&address, elems, rows);
            } else {
                rows.push(atomic_row(address, t, !dims.is_empty(), elems));
            }
            continue;
        }
        let Some(id) = ty.template() else {
            rows.push(no_point(
                address,
                RowType::Map,
                "a type this link does not read",
            ));
            continue;
        };
        if !dims.is_empty() {
            // the elements, each a structure of its own
            let n = elems.min(MAX_STRUCT_ELEMENTS);
            if elems > n {
                work.push(Work::Row(no_point(
                    format!("{address}{}..", index_of(n, &dims)),
                    RowType::Array,
                    &format!(
                        "an array of {elems} structures: the book holds its first \
                         {MAX_STRUCT_ELEMENTS}; add the others by hand"
                    ),
                )));
            }
            for k in (0..n).rev() {
                work.push(Work::Tag(
                    format!("{address}{}", index_of(k, &dims)),
                    ty,
                    Vec::new(),
                    depth,
                ));
            }
            continue;
        }
        let Some((_, tpl)) = r.template(id).await? else {
            rows.push(no_point(
                address,
                RowType::Map,
                "the controller does not give its template",
            ));
            continue;
        };
        if tpl.string_capacity().is_some() {
            rows.push(Row {
                id: slug(&address),
                address,
                ty: RowType::Text,
                dtype: Some(DType::String),
                count: 1,
                point: true,
                note: String::new(),
            });
            continue;
        }
        if depth + 1 > MAX_DEPTH {
            rows.push(no_point(
                address,
                RowType::Map,
                "nested deeper than 4 structures",
            ));
            continue;
        }
        if !r.take_members(tpl.members.len() + 1) {
            return Ok(false);
        }
        // members in their order: pushed reversed onto the stack
        for m in tpl.members.iter().rev() {
            if hidden(&m.name) {
                continue;
            }
            let dims = if m.ty.dims() > 0 {
                vec![u32::from(m.info).max(1)]
            } else {
                Vec::new()
            };
            work.push(Work::Tag(
                format!("{address}.{}", m.name),
                m.ty,
                dims,
                depth + 1,
            ));
        }
    }
    Ok(true)
}

impl Book {
    /// The rows `select` names: `*`, or ids separated by commas, each may
    /// end in `*`. Only rows that make a point.
    pub fn select(&self, select: &str) -> Vec<&Row> {
        let pats: Vec<&str> = select
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        let hit = |id: &str| {
            pats.iter().any(|p| match p.strip_suffix('*') {
                Some(prefix) => id.starts_with(prefix),
                None => id == *p,
            })
        };
        self.rows.iter().filter(|r| r.point && hit(&r.id)).collect()
    }

    /// The book as a table `{columns, rows}`.
    pub fn table(&self) -> Value {
        let rows = self
            .rows
            .iter()
            .map(|r| {
                Value::Map(BTreeMap::from([
                    (Column::Id.name().to_owned(), Value::Str(r.id.clone())),
                    (
                        Column::Address.name().to_owned(),
                        Value::Str(r.address.clone()),
                    ),
                    (
                        Column::Name.name().to_owned(),
                        Value::Str(r.address.clone()),
                    ),
                    (Column::Type.name().to_owned(), Value::from(r.ty.name())),
                    (
                        Column::Dtype.name().to_owned(),
                        r.dtype.map_or(Value::Null, |d| Value::from(d.name())),
                    ),
                    (Column::Count.name().to_owned(), Value::UInt(r.count.into())),
                    (Column::Unit.name().to_owned(), Value::from("")),
                    (Column::Access.name().to_owned(), Value::from("rw")),
                    (Column::Point.name().to_owned(), Value::Bool(r.point)),
                    (Column::Note.name().to_owned(), Value::Str(r.note.clone())),
                ]))
            })
            .collect();
        Value::Map(BTreeMap::from([
            (
                "columns".to_owned(),
                Value::Array(Column::ALL.iter().map(|c| Value::from(c.name())).collect()),
            ),
            ("rows".to_owned(), Value::Array(rows)),
            ("truncated".to_owned(), Value::Bool(self.truncated)),
        ]))
    }
}

/// The folder of points `rows` make.
pub fn folder(driver: &str, name: &str, rows: &[&Row], poll_s: f64) -> Value {
    let point = |r: &&Row| {
        let mut params = BTreeMap::from([
            ("tag".to_owned(), Value::Str(r.address.clone())),
            ("poll_s".to_owned(), Value::Float(poll_s)),
        ]);
        if let Some(d) = r.dtype {
            params.insert("dtype".to_owned(), Value::from(d.name()));
        }
        if r.count > 1 {
            params.insert("count".to_owned(), Value::UInt(r.count.into()));
        }
        Value::Map(BTreeMap::from([
            ("kind".to_owned(), Value::from("point")),
            ("name".to_owned(), Value::Str(r.id.clone())),
            ("params".to_owned(), Value::Map(params)),
        ]))
    };
    Value::Map(BTreeMap::from([
        (
            "format".to_owned(),
            Value::from(wyrm_link_sdk::driver::branch::FORMAT),
        ),
        ("driver".to_owned(), Value::from(driver)),
        ("kind".to_owned(), Value::from("folder")),
        ("name".to_owned(), Value::from(name)),
        (
            "children".to_owned(),
            Value::Array(rows.iter().map(point).collect()),
        ),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs_and_selection() {
        assert_eq!(
            slug("Program:Main.Motor[3].Speed"),
            "program_main_motor_3_speed"
        );
        assert_eq!(slug("A[1,2]"), "a_1_2");
        assert_eq!(slug("__x"), "x");
        assert_eq!(slug("[]"), "tag");
        assert_eq!(
            Programs::parse(Some("Program:Main")),
            Programs::One("Main".into())
        );
        assert_eq!(Programs::parse(Some(" * ")), Programs::All);
        assert_eq!(Programs::parse(None), Programs::None);

        let row = |id: &str, point| Row {
            id: id.into(),
            address: id.into(),
            ty: RowType::Number,
            dtype: Some(DType::Dint),
            count: 1,
            point,
            note: String::new(),
        };
        let b = Book {
            rows: vec![
                row("motor_speed", true),
                row("motor_run", true),
                row("big", false),
                row("level", true),
            ],
            truncated: false,
        };
        let ids = |s: &str| b.select(s).iter().map(|r| r.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids("*"), ["motor_speed", "motor_run", "level"]);
        assert_eq!(ids("motor_*, level"), ["motor_speed", "motor_run", "level"]);
        assert_eq!(ids("big"), Vec::<String>::new());
        assert_eq!(product(&dims_of(&[2, 3, 4], 2)), 6);
        assert_eq!(dims_of(&[0, 0, 0], 0), Vec::<u32>::new());
        assert_eq!(
            atomic_row("A".into(), CipType::Real, true, 10).ty,
            RowType::Array
        );
        assert_eq!(index_of(0, &[3]), "[0]");
        assert_eq!(index_of(5, &[2, 3]), "[1,2]");
        assert_eq!(index_of(7, &[2, 2, 2]), "[1,1,1]");
        let mut rows = Vec::new();
        bool_rows("Flags", 2, &mut rows);
        assert_eq!(rows.len(), 64);
        assert_eq!(
            (rows[37].id.as_str(), rows[37].address.as_str()),
            ("flags_37", "Flags[37]")
        );
        let mut rows = Vec::new();
        bool_rows("Many", 9, &mut rows);
        assert_eq!(rows.len(), 257);
        assert!(!rows[256].point);
    }
}
