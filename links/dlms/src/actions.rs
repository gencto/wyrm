//! The driver actions of the DLMS link (ADR 0059 part 4): the register
//! book (`read_register_book`, `create_from_book`), one attribute or method
//! of any object (`read_object`, `write_object`, `invoke_method`), the
//! clock (`read_clock`, `set_clock`), a profile's buffer (`read_profile`),
//! the pushes (`recent_pushes`, `read_push_setup`, `create_from_push`) and
//! the sessions of a listener (`sessions`).

use crate::axdr::{Data, DateTime, Tag};
use crate::book::{self, Row};
use crate::convert;
use crate::obis::{self, ClassId, Obis};
use crate::session::{Denial, Login, Refused, Session, SessionError};
use crate::xdlms::{self, AccessResult, AttrRef, MethodRef};
use crate::{Dev, Line, Point, PointFields, ScalerMode, Transport, LONG_MS};
use std::collections::{BTreeMap, HashSet};
use tracing::trace;
use wyrm_core::meta::ActionResult;
use wyrm_core::{ActionMeta, Perm, Status, TypeCode, Value};
use wyrm_link_sdk::driver::branch::{Level as BLevel, Node};
use wyrm_link_sdk::driver::{DriverError, FolderImport, Level, Params, Target};
use wyrm_link_sdk::{Args, LinkError};

pub const READ_REGISTER_BOOK: &str = "read_register_book";
pub const CREATE_FROM_BOOK: &str = "create_from_book";
pub const READ_OBJECT: &str = "read_object";
pub const WRITE_OBJECT: &str = "write_object";
pub const INVOKE_METHOD: &str = "invoke_method";
pub const READ_CLOCK: &str = "read_clock";
pub const SET_CLOCK: &str = "set_clock";
pub const READ_PROFILE: &str = "read_profile";
pub const SESSIONS: &str = "sessions";
pub const RECENT_PUSHES: &str = "recent_pushes";
pub const READ_PUSH_SETUP: &str = "read_push_setup";
pub const CREATE_FROM_PUSH: &str = "create_from_push";

/// `read_register_book`.
#[derive(Args)]
struct ReadBook {
    #[param(
        display = "Read again",
        default = false,
        desc = "Read the meter's object list again; else the book read last is answered if there is one."
    )]
    refresh: bool,
    #[param(
        display = "Objects with values",
        default = 200,
        min = 0,
        max = 10_000,
        desc = "Read the value (and the scaler and unit) of the first objects of the data, \
                register, extended register, demand register and clock classes."
    )]
    with_values: u64,
}

/// `create_from_book`.
#[derive(Args)]
struct CreateFromBook {
    #[param(
        display = "Select",
        default = String::from("*"),
        placeholder = "1.0.1.8.*, 1.0.32.7.0.255",
        desc = "* for every row that makes a point, or row ids separated by commas; an id may end in *."
    )]
    select: String,
    #[param(display = "Folder", default = String::from("book"))]
    folder: String,
    #[param(
        display = "Merge",
        default = true,
        desc = "Add only the points the meter does not have; the others keep their settings and history."
    )]
    merge: bool,
    #[param(
        display = "Overwrite",
        default = false,
        desc = "Replace a folder of that name with everything in it."
    )]
    overwrite: bool,
    #[param(display = "Poll rate (s)", default = 60.0, min = 0.1, max = 86_400.0)]
    poll_s: f64,
    #[param(
        display = "Read again",
        default = false,
        desc = "Read the object list first, even when a book read before is kept."
    )]
    refresh: bool,
}

/// What `create_from_book` hands the framework: the folder to import.
#[derive(Args)]
struct FolderAnswer {
    folder: String,
    merge: bool,
    overwrite: bool,
    /// Point id → the point's params.
    points: BTreeMap<String, Value>,
}

/// `read_object`.
#[derive(Args)]
struct ReadObject {
    #[param(display = "OBIS code", placeholder = "1.0.1.8.0.255")]
    obis: String,
    #[param(display = "Class ID", default = 3, min = 1, max = 65_535)]
    class_id: u64,
    #[param(display = "Attribute", default = 2, min = 1, max = 127)]
    attribute: i64,
    #[param(display = "Element", placeholder = "0 or 1.2")]
    element: Option<String>,
}

/// `write_object`.
#[derive(Args)]
struct WriteObject {
    #[param(display = "OBIS code", placeholder = "0.0.96.14.0.255")]
    obis: String,
    #[param(display = "Class ID", default = 1, min = 1, max = 65_535)]
    class_id: u64,
    #[param(display = "Attribute", default = 2, min = 1, max = 127)]
    attribute: i64,
    #[param(
        display = "Value",
        desc = "Written with the type of the value the attribute holds (read first)."
    )]
    value: Value,
}

/// `invoke_method`.
#[derive(Args)]
struct InvokeMethod {
    #[param(display = "OBIS code", placeholder = "0.0.96.3.10.255")]
    obis: String,
    #[param(display = "Class ID", default = 70, min = 1, max = 65_535)]
    class_id: u64,
    #[param(display = "Method", default = 1, min = 1, max = 127)]
    method: i64,
    #[param(display = "Argument", desc = "Empty: no argument.")]
    args: Option<Value>,
    #[param(
        choice,
        display = "Argument type",
        desc = "The A-XDR type of the argument; integer when not given."
    )]
    args_type: Option<Tag>,
}

/// `read_profile`.
#[derive(Args)]
struct ReadProfile {
    #[param(display = "OBIS code", placeholder = "1.0.99.1.0.255")]
    obis: String,
    #[param(
        display = "From",
        placeholder = "2026-12-01T00:00:00Z",
        desc = "ISO 8601; with Z the time is UTC, without it the meter's wall time."
    )]
    from: Option<String>,
    #[param(display = "To", placeholder = "2026-12-02T00:00:00Z")]
    to: Option<String>,
    #[param(display = "Rows at most", default = 1000, min = 1, max = 10_000)]
    max_rows: u64,
}

/// `read_push_setup`.
#[derive(Args)]
struct ReadPushSetup {
    #[param(
        display = "Push setup",
        default = String::from("0.0.25.9.0.255"),
        placeholder = "0.0.25.9.0.255",
        desc = "The OBIS code of the push setup object (class 40)."
    )]
    setup: String,
}

/// `create_from_push`.
#[derive(Args)]
struct CreateFromPush {
    #[param(
        display = "Push setup",
        default = String::from("0.0.25.9.0.255"),
        placeholder = "0.0.25.9.0.255"
    )]
    setup: String,
    #[param(display = "Folder", default = String::from("push"))]
    folder: String,
    #[param(
        display = "Merge",
        default = true,
        desc = "Add only the points the meter does not have; the others keep their settings and history."
    )]
    merge: bool,
    #[param(
        display = "Overwrite",
        default = false,
        desc = "Replace a folder of that name with everything in it."
    )]
    overwrite: bool,
    #[param(
        display = "Poll rate (s)",
        default = 10.0,
        min = 0.1,
        max = 86_400.0,
        desc = "How often the points take the last notification (no request to the meter)."
    )]
    poll_s: f64,
}

/// One entry of a `push_object_list`.
struct PushEntry {
    class_id: ClassId,
    obis: Obis,
    attribute: i8,
    data_index: u16,
}

wyrm_core::name_enum! {
    /// The columns of `read_push_setup`.
    pub enum PushColumn as "push column" without codec {
        Index => "index",
        ClassId => "class_id",
        Obis => "obis",
        Attribute => "attribute",
        DataIndex => "data_index",
        Name => "name",
    }
}

impl PushEntry {
    fn of(d: &Data) -> Option<PushEntry> {
        match d.items()? {
            [Data::LongUnsigned(class_id), Data::OctetString(ln), Data::Integer(attribute), Data::LongUnsigned(data_index), ..] => {
                Some(PushEntry {
                    class_id: ClassId(*class_id),
                    obis: Obis::from_slice(ln)?,
                    attribute: *attribute,
                    data_index: *data_index,
                })
            }
            _ => None,
        }
    }

    fn cell(&self, c: PushColumn, index: usize) -> Value {
        match c {
            PushColumn::Index => Value::UInt(u64::try_from(index).unwrap_or(u64::MAX)),
            PushColumn::ClassId => Value::UInt(u64::from(self.class_id.0)),
            PushColumn::Obis => Value::Str(self.obis.to_string()),
            PushColumn::Attribute => Value::Int(i64::from(self.attribute)),
            PushColumn::DataIndex => Value::UInt(u64::from(self.data_index)),
            PushColumn::Name => Value::from(
                self.obis
                    .name()
                    .unwrap_or_else(|| obis::class_name(self.class_id)),
            ),
        }
    }

    /// The point id: the OBIS code, `.a<n>` for another attribute than 2,
    /// `.e<n>` for one element of it.
    fn id(&self) -> String {
        let mut id = self.obis.to_string();
        if self.attribute != 2 {
            id.push_str(&format!(".a{}", self.attribute));
        }
        if self.data_index > 0 {
            id.push_str(&format!(".e{}", self.data_index));
        }
        id
    }
}

/// The push object list of `setup` (attribute 2 of a push setup).
async fn push_entries(
    t: &mut Transport,
    dev: &Dev,
    setup: Obis,
) -> Result<Vec<PushEntry>, LinkError> {
    let what = AttrRef::new(ClassId::PUSH_SETUP, setup, 2);
    let list = get(t, dev, &what, None).await?;
    let items = match &list {
        Data::Array(items) => items,
        _ => {
            return Err(LinkError::new(
                Status::InvalidMessage,
                format!("{what}: not a push object list"),
            ))
        }
    };
    items
        .iter()
        .map(|d| {
            PushEntry::of(d).ok_or_else(|| {
                LinkError::new(
                    Status::InvalidMessage,
                    format!("{what}: an entry that is no object definition"),
                )
            })
        })
        .collect()
}

async fn read_push_setup(
    t: &mut Transport,
    dev: &Dev,
    a: ReadPushSetup,
) -> Result<Value, LinkError> {
    let setup = parse_obis(&a.setup)?;
    let entries = push_entries(t, dev, setup).await?;
    let rows = entries
        .iter()
        .enumerate()
        .map(|(i, e)| {
            Value::Map(
                PushColumn::ALL
                    .iter()
                    .map(|c| (c.name().to_owned(), e.cell(*c, i)))
                    .collect(),
            )
        })
        .collect();
    let columns = PushColumn::NAMES.iter().map(|n| (*n).to_owned()).collect();
    Ok(book::table_value(columns, rows))
}

async fn create_from_push(
    t: &mut Transport,
    dev: &Dev,
    a: CreateFromPush,
) -> Result<Value, LinkError> {
    let setup = parse_obis(&a.setup)?;
    let entries = push_entries(t, dev, setup).await?;
    // the units of the registers' values, when they can be read
    let units: Vec<(usize, AttrRef)> = entries
        .iter()
        .enumerate()
        .filter(|(_, e)| e.data_index == 0)
        .filter_map(|(i, e)| {
            obis::scaler_attribute(e.class_id, e.attribute)
                .map(|s| (i, AttrRef::new(e.class_id, e.obis, s)))
        })
        .collect();
    let mut unit_of: BTreeMap<usize, String> = BTreeMap::new();
    if !units.is_empty() {
        let (s, login) = t.route(dev).map_err(not_routed)?;
        let max_list = usize::from(dev.p.max_list.max(1));
        for chunk in units.chunks(max_list) {
            let attrs: Vec<AttrRef> = chunk.iter().map(|(_, a)| *a).collect();
            let got = match s.get_many(&login, &attrs).await {
                Ok(got) => got,
                Err(e) => {
                    trace!("push units: {e}");
                    break;
                }
            };
            for ((i, _), r) in chunk.iter().zip(got) {
                let unit = r
                    .ok()
                    .and_then(|d| convert::scaler_unit(&d))
                    .and_then(|(_, u)| obis::unit_symbol(u));
                if let Some(u) = unit {
                    unit_of.insert(*i, u.to_owned());
                }
            }
        }
    }
    let ids = unique(entries.iter().map(PushEntry::id));
    let points: BTreeMap<String, Value> = entries
        .iter()
        .enumerate()
        .zip(ids)
        // the push setup's own logical name says which setup pushed
        .filter(|((_, e), _)| e.class_id != ClassId::PUSH_SETUP)
        .map(|((i, e), id)| {
            let p = PointFields {
                obis: e.obis.to_string(),
                class_id: e.class_id.0,
                attribute: e.attribute,
                element: String::new(),
                // an element of an attribute is pushed as it is
                scaler: if e.data_index == 0 {
                    ScalerMode::Auto
                } else {
                    ScalerMode::None
                },
                unit: unit_of.remove(&i).unwrap_or_default(),
                poll_s: a.poll_s,
                writable: false,
                source: crate::Source::Push,
                push_index: u16::try_from(i).unwrap_or(u16::MAX),
                push_setup: setup.to_string(),
            };
            (id, p.to_value())
        })
        .collect();
    Ok(map([
        ("folder", Value::Str(a.folder)),
        ("merge", Value::Bool(a.merge)),
        ("overwrite", Value::Bool(a.overwrite)),
        ("points", Value::Map(points)),
    ]))
}

wyrm_core::name_enum! {
    /// The columns of `recent_pushes`.
    pub enum RecentColumn as "recent push column" without codec {
        Setup => "setup",
        Received => "received",
        Time => "time",
        Index => "index",
        Type => "type",
        Value => "value",
    }
}

/// The last notification of each push setup, one row per element.
async fn recent_pushes(t: &mut Transport, dev: &Dev) -> Result<Value, LinkError> {
    let image = crate::collect(t, dev).await.map_err(not_routed)?;
    let mut rows = Vec::new();
    for last in image.all() {
        let n = &last.notification;
        let setup = n.setup().map_or(Value::Null, |s| Value::Str(s.to_string()));
        let time = n.time_text().map_or(Value::Null, Value::Str);
        let items: Vec<&Data> = match n.body.items() {
            Some(items) => items.iter().collect(),
            None => vec![&n.body],
        };
        for (i, d) in items.into_iter().enumerate() {
            let cells = RecentColumn::ALL.iter().map(|c| {
                let v = match c {
                    RecentColumn::Setup => setup.clone(),
                    RecentColumn::Received => Value::UInt(last.at_us),
                    RecentColumn::Time => time.clone(),
                    RecentColumn::Index => Value::UInt(u64::try_from(i).unwrap_or(u64::MAX)),
                    RecentColumn::Type => Value::from(d.tag().name()),
                    RecentColumn::Value => convert::to_value(d),
                };
                (c.name().to_owned(), v)
            });
            rows.push(Value::Map(cells.collect()));
        }
    }
    let columns = RecentColumn::NAMES
        .iter()
        .map(|n| (*n).to_owned())
        .collect();
    let mut out = book::table_map(columns, rows);
    out.insert("received".to_owned(), Value::UInt(image.received));
    out.insert("refused".to_owned(), Value::UInt(image.refused));
    out.insert(
        "last_error".to_owned(),
        image.last_error.clone().map_or(Value::Null, Value::Str),
    );
    Ok(Value::Map(out))
}

/// The driver actions of a level and kind.
pub fn declared(level: Level, kind: &str) -> Vec<(&'static str, ActionMeta)> {
    let map = || ActionResult::Type(TypeCode::Map);
    match level {
        Level::Connection if kind == "tcp_listener" => vec![(
            SESSIONS,
            <()>::action()
                .level(Perm::Read)
                .display("Sessions")
                .result(map()),
        )],
        Level::Connection => Vec::new(),
        Level::Device => vec![
            (
                READ_REGISTER_BOOK,
                ReadBook::action()
                    .level(Perm::Read)
                    .display("Read register book")
                    .timeout_ms(LONG_MS)
                    .result(map()),
            ),
            (
                CREATE_FROM_BOOK,
                CreateFromBook::action()
                    .level(Perm::Config)
                    .display("Create from book")
                    .timeout_ms(LONG_MS)
                    .result(map()),
            ),
            (
                READ_OBJECT,
                ReadObject::action()
                    .level(Perm::Read)
                    .display("Read object")
                    .result(map()),
            ),
            (
                WRITE_OBJECT,
                // any attribute of any object of the meter
                WriteObject::action()
                    .level(Perm::Config)
                    .display("Write object")
                    .result(map()),
            ),
            (
                INVOKE_METHOD,
                InvokeMethod::action()
                    .level(Perm::Config)
                    .display("Invoke method")
                    .result(map()),
            ),
            (
                READ_CLOCK,
                <()>::action()
                    .level(Perm::Read)
                    .display("Read clock")
                    .result(map()),
            ),
            (
                SET_CLOCK,
                <()>::action()
                    .level(Perm::Write)
                    .display("Set clock")
                    .result(map()),
            ),
            (
                READ_PROFILE,
                ReadProfile::action()
                    .level(Perm::Read)
                    .display("Read profile")
                    .timeout_ms(LONG_MS)
                    .result(map()),
            ),
            (
                RECENT_PUSHES,
                <()>::action()
                    .level(Perm::Read)
                    .display("Recent pushes")
                    .result(map()),
            ),
            (
                READ_PUSH_SETUP,
                ReadPushSetup::action()
                    .level(Perm::Read)
                    .display("Read push setup")
                    .result(map()),
            ),
            (
                CREATE_FROM_PUSH,
                CreateFromPush::action()
                    .level(Perm::Config)
                    .display("Create from push")
                    .result(map()),
            ),
        ],
    }
}

fn message(e: DriverError) -> String {
    match e {
        DriverError::Transport(m) | DriverError::Device(m) | DriverError::Point(m) => m,
    }
}

/// A failed request as the caller sees it: a broken connection, a meter
/// that dialled in and left, or an HDLC link the meter refused, is
/// `disconnected`; refused credentials are `permission_denied`, another
/// refused association `not_supported`; a refused value is told by its
/// data access result ([`refusal_status`]), another refusal of the meter
/// (an exception, an error of the service) is `not_supported`.
fn failed(t: &mut Transport, dev: &Dev, e: &SessionError) -> LinkError {
    let status = match e {
        SessionError::Broken(_) | SessionError::Refused(Refused::Disconnected) => {
            Status::Disconnected
        }
        SessionError::Timeout(_) => Status::Timeout,
        SessionError::Refused(r) if r.authentication() => Status::PermissionDenied,
        SessionError::Refused(_) => Status::NotSupported,
        SessionError::Access(Denial::Access(r)) => refusal_status(*r),
        SessionError::Access(_) => Status::NotSupported,
        SessionError::Protocol(_) => Status::InvalidMessage,
    };
    LinkError::new(status, message(t.fail(dev, e)))
}

/// A meter that is not there (a listener's meter that has not dialled in).
fn not_routed(e: DriverError) -> LinkError {
    LinkError::new(Status::Disconnected, message(e))
}

fn parse_obis(text: &str) -> Result<Obis, LinkError> {
    Obis::parse(text).map_err(|e| LinkError::invalid_parameter(format!("obis: {e}")))
}

/// The class, the object and a member id (an attribute or a method)
/// named by an action's fields.
fn member(class_id: u64, obis: &str, member: i64) -> Result<(ClassId, Obis, i8), LinkError> {
    let class_id = u16::try_from(class_id)
        .map_err(|e| LinkError::invalid_parameter(format!("class_id: {e}")))?;
    let member =
        i8::try_from(member).map_err(|e| LinkError::invalid_parameter(format!("member: {e}")))?;
    Ok((ClassId(class_id), parse_obis(obis)?, member))
}

/// An attribute named by an action's fields.
fn attr_ref(class_id: u64, obis: &str, attr: i64) -> Result<AttrRef, LinkError> {
    let (class_id, obis, attr) = member(class_id, obis, attr)?;
    Ok(AttrRef::new(class_id, obis, attr))
}

/// The status of a data access result that is not success.
fn refusal_status(r: xdlms::Refusal) -> Status {
    match r.0 {
        Ok(AccessResult::ObjectUndefined | AccessResult::ObjectUnavailable) => Status::NotFound,
        Ok(AccessResult::TypeUnmatched) => Status::InvalidParameter,
        Ok(AccessResult::TemporaryFailure) => Status::Busy,
        _ => Status::NotSupported,
    }
}

/// The meter refused one attribute or method.
fn refused(what: &impl std::fmt::Display, r: xdlms::Refusal) -> LinkError {
    LinkError::new(refusal_status(r), format!("{what}: {r}"))
}

fn map<const N: usize>(fields: [(&str, Value); N]) -> Value {
    Value::Map(fields.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}

/// Run a driver action.
pub async fn invoke(
    t: &mut Transport,
    target: Target<'_, crate::DlmsDriver>,
    action: &str,
    args: &Value,
) -> Result<Value, LinkError> {
    match target {
        Target::Connection => match (&t.line, action) {
            (Line::Listener(l), SESSIONS) => {
                <()>::decode(args.clone())?;
                Ok(l.table())
            }
            _ => Err(LinkError::not_supported(format!("action {action}"))),
        },
        Target::Device { id, dev } => {
            let r = device(t, id, dev, action, args).await;
            t.done(dev).await;
            r
        }
        Target::Point { .. } => Err(LinkError::not_supported(format!("action {action}"))),
    }
}

/// A device action; its arguments are decoded (a copy of them) only by
/// the action that runs.
async fn device(
    t: &mut Transport,
    id: &str,
    dev: &Dev,
    action: &str,
    args: &Value,
) -> Result<Value, LinkError> {
    let args = || args.clone();
    match action {
        READ_REGISTER_BOOK => {
            let a = ReadBook::decode(args())?;
            let with_values = usize::try_from(a.with_values).unwrap_or(usize::MAX);
            let rows = book_rows(t, id, dev, a.refresh, with_values).await?;
            Ok(book::table(rows))
        }
        CREATE_FROM_BOOK => create_from_book(t, id, dev, CreateFromBook::decode(args())?).await,
        READ_OBJECT => read_object(t, dev, ReadObject::decode(args())?).await,
        WRITE_OBJECT => write_object(t, dev, WriteObject::decode(args())?).await,
        INVOKE_METHOD => invoke_method(t, dev, InvokeMethod::decode(args())?).await,
        READ_CLOCK => {
            <()>::decode(args())?;
            read_clock(t, dev).await
        }
        SET_CLOCK => {
            <()>::decode(args())?;
            set_clock(t, dev).await
        }
        READ_PROFILE => read_profile(t, dev, ReadProfile::decode(args())?).await,
        RECENT_PUSHES => {
            <()>::decode(args())?;
            recent_pushes(t, dev).await
        }
        READ_PUSH_SETUP => read_push_setup(t, dev, ReadPushSetup::decode(args())?).await,
        CREATE_FROM_PUSH => create_from_push(t, dev, CreateFromPush::decode(args())?).await,
        _ => Err(LinkError::not_supported(format!("action {action}"))),
    }
}

/// The book of `id`: the one kept, or read now.
async fn book_rows<'a>(
    t: &'a mut Transport,
    id: &str,
    dev: &Dev,
    refresh: bool,
    with_values: usize,
) -> Result<&'a [Row], LinkError> {
    if refresh || !t.books.contains_key(id) {
        let what = AttrRef::new(ClassId::ASSOCIATION_LN, Obis::ASSOCIATION, 2);
        let list = get(t, dev, &what, None).await?;
        let entries = book::entries(&list)
            .map_err(|e| LinkError::new(Status::InvalidMessage, format!("{what}: {e}")))?;
        let (s, login) = t.route(dev).map_err(not_routed)?;
        let max_list = usize::from(dev.p.max_list.max(1));
        let rows = match read_book(s, &login, &entries, max_list, with_values).await {
            Ok(rows) => rows,
            Err(e) => return Err(failed(t, dev, &e)),
        };
        t.books.insert(id.to_owned(), rows);
    }
    t.books
        .get(id)
        .map(Vec::as_slice)
        .ok_or_else(|| LinkError::internal("the book read is not kept"))
}

/// What one value read of the book is for.
#[derive(Clone, Copy)]
enum Want {
    Value,
    ScalerUnit,
}

/// The rows of the object list `entries` with the values and scalers of
/// the first `with_values` objects that carry one.
async fn read_book(
    s: &mut Session,
    login: &Login,
    entries: &[book::Entry],
    max_list: usize,
    with_values: usize,
) -> Result<Vec<Row>, SessionError> {
    let mut asks: Vec<(usize, Want, AttrRef)> = Vec::new();
    let with = entries
        .iter()
        .enumerate()
        .filter(|(_, e)| book::with_value(e.class_id))
        .take(with_values);
    for (i, e) in with {
        asks.push((i, Want::Value, AttrRef::new(e.class_id, e.obis, 2)));
        if let Some(a) = obis::scaler_attribute(e.class_id, 2) {
            asks.push((i, Want::ScalerUnit, AttrRef::new(e.class_id, e.obis, a)));
        }
    }
    let mut read: BTreeMap<usize, book::Read> = BTreeMap::new();
    for chunk in asks.chunks(max_list) {
        let attrs: Vec<AttrRef> = chunk.iter().map(|(_, _, a)| *a).collect();
        let got = s.get_many(login, &attrs).await?;
        for ((i, want, a), r) in chunk.iter().zip(got) {
            let d = match r {
                Ok(d) => d,
                Err(e) => {
                    // the book shows the row without its value
                    trace!("book: {a}: {e}");
                    continue;
                }
            };
            let slot = read.entry(*i).or_default();
            match want {
                Want::Value => slot.value = Some(d),
                Want::ScalerUnit => slot.scaler_unit = convert::scaler_unit(&d),
            }
        }
    }
    Ok(book::rows(entries, &read))
}

async fn create_from_book(
    t: &mut Transport,
    id: &str,
    dev: &Dev,
    a: CreateFromBook,
) -> Result<Value, LinkError> {
    let rows = book_rows(t, id, dev, a.refresh, 200).await?;
    let picked =
        book::select(rows, &a.select).map_err(|e| LinkError::invalid_parameter(e.to_string()))?;
    let points: BTreeMap<String, Value> = picked
        .iter()
        .map(|r| {
            let p = PointFields {
                obis: r.obis.to_string(),
                class_id: r.class_id.0,
                attribute: 2,
                element: String::new(),
                scaler: ScalerMode::Auto,
                unit: r.unit.clone(),
                poll_s: a.poll_s,
                writable: false,
                source: crate::Source::Poll,
                push_index: 0,
                push_setup: String::new(),
            };
            (r.id.clone(), p.to_value())
        })
        .collect();
    Ok(map([
        ("folder", Value::Str(a.folder)),
        ("merge", Value::Bool(a.merge)),
        ("overwrite", Value::Bool(a.overwrite)),
        ("points", Value::Map(points)),
    ]))
}

/// The folder `create_from_book` answered, as the framework imports it.
pub fn convert_folder(action: &str, args: &Value) -> Result<FolderImport, LinkError> {
    if action != CREATE_FROM_BOOK && action != CREATE_FROM_PUSH {
        return Err(LinkError::not_supported(format!("action {action}")));
    }
    let a = FolderAnswer::decode(args.clone())?;
    let count = u64::try_from(a.points.len()).unwrap_or(u64::MAX);
    let children = a
        .points
        .into_iter()
        .map(|(name, params)| {
            let p = Point::from_value(&params)?;
            Ok(Node {
                level: BLevel::Point,
                name,
                params: p.to_map(),
                enabled: true,
                children: Vec::new(),
            })
        })
        .collect::<Result<Vec<Node>, LinkError>>()?;
    Ok(FolderImport {
        folder: Node {
            level: BLevel::Folder,
            name: a.folder,
            params: BTreeMap::new(),
            enabled: true,
            children,
        },
        overwrite: a.overwrite,
        merge: a.merge,
        report: BTreeMap::from([("selected".to_owned(), Value::UInt(count))]),
    })
}

/// Get one attribute: the data, or the caller's error.
async fn get(
    t: &mut Transport,
    dev: &Dev,
    what: &AttrRef,
    access: Option<&xdlms::Access>,
) -> Result<Data, LinkError> {
    let (s, login) = t.route(dev).map_err(not_routed)?;
    match s.get(&login, what, access).await {
        Ok(Ok(d)) => Ok(d),
        Ok(Err(r)) => Err(refused(what, r)),
        Err(e) => Err(failed(t, dev, &e)),
    }
}

async fn read_object(t: &mut Transport, dev: &Dev, a: ReadObject) -> Result<Value, LinkError> {
    let what = attr_ref(a.class_id, &a.obis, a.attribute)?;
    let path = convert::parse_path(a.element.as_deref().map_or("", |e| e))
        .map_err(|e| LinkError::invalid_parameter(e.to_string()))?;
    let d = get(t, dev, &what, None).await?;
    let part = convert::element(&d, &path)
        .ok_or_else(|| LinkError::invalid_parameter("element: not in the value"))?;
    Ok(map([
        ("value", convert::to_value(part)),
        ("type", Value::from(part.tag().name())),
        ("data", Value::Bytes(part.to_bytes())),
    ]))
}

async fn write_object(t: &mut Transport, dev: &Dev, a: WriteObject) -> Result<Value, LinkError> {
    let what = attr_ref(a.class_id, &a.obis, a.attribute)?;
    // the type of what the attribute holds
    let template = get(t, dev, &what, None).await?;
    let data = convert::from_value(&a.value, &template, 0)
        .map_err(|e| LinkError::invalid_parameter(format!("value: {e}")))?;
    let (s, login) = t.route(dev).map_err(not_routed)?;
    match s.set(&login, &what, &data).await {
        Ok(()) => Ok(map([("type", Value::from(data.tag().name()))])),
        Err(e) => Err(failed(t, dev, &e)),
    }
}

async fn invoke_method(t: &mut Transport, dev: &Dev, a: InvokeMethod) -> Result<Value, LinkError> {
    let (class_id, obis, method) = member(a.class_id, &a.obis, a.method)?;
    let method = MethodRef::new(class_id, obis, method);
    // a null argument is no argument
    let args = match a.args.filter(|v| *v != Value::Null) {
        None => None,
        Some(v) => Some(
            convert::of_tag(&v, a.args_type.unwrap_or(Tag::Integer), 0)
                .map_err(|e| LinkError::invalid_parameter(format!("args: {e}")))?,
        ),
    };
    let (s, login) = t.route(dev).map_err(not_routed)?;
    match s.action(&login, &method, args.as_ref()).await {
        Ok(None) => Ok(map([("result", Value::from("success"))])),
        Ok(Some(Ok(d))) => Ok(map([
            ("result", Value::from("success")),
            ("data", convert::to_value(&d)),
        ])),
        Ok(Some(Err(r))) => Err(refused(&method, r)),
        Err(e) => Err(failed(t, dev, &e)),
    }
}

/// The clock's time as the meter tells it.
fn clock_value(d: &Data) -> Value {
    let parsed = d
        .bytes()
        .and_then(|b| <&[u8; 12]>::try_from(b).ok())
        .and_then(DateTime::parse);
    match parsed {
        Some(dt) => map([
            ("time", Value::Str(dt.iso())),
            (
                "deviation",
                dt.deviation
                    .map_or(Value::Null, |m| Value::Int(i64::from(m))),
            ),
            ("status", Value::UInt(u64::from(dt.status))),
        ]),
        None => map([("time", convert::to_value(d))]),
    }
}

async fn read_clock(t: &mut Transport, dev: &Dev) -> Result<Value, LinkError> {
    let d = get(t, dev, &AttrRef::new(ClassId::CLOCK, Obis::CLOCK, 2), None).await?;
    Ok(clock_value(&d))
}

/// The meter's deviation: from its time, else its `time_zone` (attribute 3).
async fn deviation(t: &mut Transport, dev: &Dev) -> Result<Option<i16>, LinkError> {
    let d = get(t, dev, &AttrRef::new(ClassId::CLOCK, Obis::CLOCK, 2), None).await?;
    let from_time = d
        .bytes()
        .and_then(|b| <&[u8; 12]>::try_from(b).ok())
        .and_then(DateTime::parse)
        .and_then(|dt| dt.deviation);
    if from_time.is_some() {
        return Ok(from_time);
    }
    match get(t, dev, &AttrRef::new(ClassId::CLOCK, Obis::CLOCK, 3), None).await {
        Ok(Data::Long(m)) if (-840..=840).contains(&m) => Ok(Some(m)),
        Ok(_) => Ok(None),
        Err(e) => {
            trace!("time_zone: {e}");
            Ok(None)
        }
    }
}

async fn set_clock(t: &mut Transport, dev: &Dev) -> Result<Value, LinkError> {
    let deviation = deviation(t, dev).await?;
    let now = i64::try_from(wyrm_core::clock::since_epoch().as_secs())
        .map_err(|e| LinkError::internal(format!("clock: {e}")))?;
    let bytes = DateTime::from_utc(now, deviation, 0);
    let what = AttrRef::new(ClassId::CLOCK, Obis::CLOCK, 2);
    let (s, login) = t.route(dev).map_err(not_routed)?;
    match s
        .set(&login, &what, &Data::OctetString(bytes.to_vec()))
        .await
    {
        Ok(()) => Ok(clock_value(&Data::OctetString(bytes.to_vec()))),
        Err(e) => Err(failed(t, dev, &e)),
    }
}

/// The column of one `capture_object_definition`: the OBIS code, and
/// `.a<n>` for another attribute than 2.
fn column(d: &Data) -> String {
    match d.items() {
        Some([Data::LongUnsigned(_), Data::OctetString(ln), Data::Integer(attr), ..]) => {
            match Obis::from_slice(ln) {
                Some(o) if *attr == 2 => o.to_string(),
                Some(o) => format!("{o}.a{attr}"),
                None => wyrm_core::hex::encode(ln),
            }
        }
        _ => "column".to_owned(),
    }
}

/// The names in order, each unique: a name taken before gets `_2`, `_3`, …
/// (a key of a row map each).
fn unique(names: impl Iterator<Item = String>) -> Vec<String> {
    let mut taken = HashSet::new();
    names
        .map(|base| {
            let mut name = base.clone();
            let mut n = 2;
            while taken.contains(&name) {
                name = format!("{base}_{n}");
                n += 1;
            }
            taken.insert(name.clone());
            name
        })
        .collect()
}

/// A time of a profile range: ISO 8601 text.
fn range_time(text: Option<&str>, default: &str) -> Result<[u8; 12], LinkError> {
    let text = text.unwrap_or(default);
    DateTime::parse_iso(text)
        .ok_or_else(|| LinkError::invalid_parameter(format!("{text:?}: not an ISO 8601 date-time")))
}

async fn read_profile(t: &mut Transport, dev: &Dev, a: ReadProfile) -> Result<Value, LinkError> {
    let o = parse_obis(&a.obis)?;
    let capture = get(t, dev, &AttrRef::new(ClassId::PROFILE_GENERIC, o, 3), None).await?;
    let columns = unique(capture.items().unwrap_or(&[]).iter().map(column));
    let access = match (a.from.as_deref(), a.to.as_deref()) {
        (None, None) => None,
        (from, to) => Some(xdlms::range_access(
            range_time(from, "1970-01-01T00:00:00Z")?,
            range_time(to, "9999-12-31T23:59:59Z")?,
        )),
    };
    let buffer = get(
        t,
        dev,
        &AttrRef::new(ClassId::PROFILE_GENERIC, o, 2),
        access.as_ref(),
    )
    .await?;
    let entries = buffer.items().unwrap_or(&[]);
    let max = usize::try_from(a.max_rows).unwrap_or(usize::MAX);
    let rows: Vec<Value> = entries
        .iter()
        .take(max)
        .map(|e| {
            let cells = e.items().unwrap_or(&[]);
            Value::Map(
                columns
                    .iter()
                    .zip(cells)
                    .map(|(c, d)| (c.clone(), convert::to_value(d)))
                    .collect(),
            )
        })
        .collect();
    let mut out = book::table_map(columns, rows);
    out.insert("truncated".to_owned(), Value::Bool(entries.len() > max));
    Ok(Value::Map(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unique_names() {
        let names = ["a", "b", "a", "a_2", "a"].map(str::to_owned);
        assert_eq!(unique(names.into_iter()), ["a", "b", "a_2", "a_2_2", "a_3"]);
    }
}
