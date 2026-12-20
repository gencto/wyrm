//! The arguments of the scheduler's actions (docs/rust-rules.md rule 7): one struct each is
//! what `~meta` declares and what the handler gets, so a name the form does not declare is
//! refused and a value of another type names its field.

use std::collections::BTreeMap;

use wyrm_core::args::{ArgValue, Fault, Patch};
use wyrm_core::{TypeCode, Value};
use wyrm_link_api::Args;
use wyrm_schedule::value_from_json;

use crate::targets::Confirm;

const ZONE_ABOUT: &str = "IANA time zone of the event times (Europe/Kyiv); empty: the link's \
     default_tz.";
const LOCAL_ABOUT: &str = "Local time in the schedule's zone, YYYY-MM-DDTHH:MM[:SS], no offset.";
const RRULE_ABOUT: &str = "RRULE subset: FREQ=HOURLY|DAILY|WEEKLY|MONTHLY|YEARLY, INTERVAL, \
     COUNT or UNTIL, BYDAY, BYMONTHDAY, BYMONTH. Empty: once.";
const PRIORITY_ABOUT: &str = "1 (highest) to 9; 0 = none (lowest).";
const SPECIAL_ABOUT: &str = "On a day a special event touches, only special events count.";
const POINT_ABOUT: &str =
    "The point written on each transition: wy/<site>/downstream/<link>/<path>.";
const CONFIRM_ABOUT: &str = "read_back: the point's value shows the write; feedback: another \
     point shows the expected value; ack: an ok reply is enough.";
const FEEDBACK_ABOUT: &str = "With confirm feedback: the point to read.";
const MAP_ABOUT: &str = "JSON object, schedule value → value to write ({\"true\": 1, \
     \"false\": 0}).";
const FEEDBACK_MAP_ABOUT: &str = "JSON object, schedule value → value the feedback point shows.";
const TOLERANCE_ABOUT: &str = "Relative tolerance of numbers (absolute at 0); default 1e-6.";

/// A map of schedule values to values, given as a map or as its JSON text; `""` (and a
/// stored `null`) is the empty map. A form shows it as text.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct ValueMap(pub BTreeMap<String, Value>);

impl ArgValue for ValueMap {
    const TYPE: TypeCode = TypeCode::String;
    fn from_value(v: &mut Value) -> Result<Self, Fault> {
        const BAD: Fault = Fault::Type("a map of schedule values to values (a JSON object)");
        match std::mem::replace(v, Value::Null) {
            Value::Null => Ok(Self::default()),
            Value::Map(m) => Ok(Self(m)),
            Value::Str(s) if s.trim().is_empty() => Ok(Self::default()),
            Value::Str(s) => match serde_json::from_str::<serde_json::Value>(&s) {
                Ok(j @ serde_json::Value::Object(_)) => {
                    <BTreeMap<String, Value> as ArgValue>::from_value(&mut value_from_json(&j))
                        .map(Self)
                        .map_err(|_not_a_map| BAD)
                }
                _ => Err(BAD),
            },
            _ => Err(BAD),
        }
    }
}

/// `add_schedule`.
#[derive(Args)]
pub(crate) struct AddSchedule {
    #[param(display = "ID", placeholder = "lobby")]
    pub id: String,
    #[param(display = "Display")]
    pub display: Option<String>,
    #[param(display = "Time zone", desc = ZONE_ABOUT)]
    pub tz: Option<String>,
    /// Any value, `null` too.
    #[param(display = "Default", desc = "The value when no event is active.")]
    pub default: Value,
    #[param(display = "Enabled")]
    pub enabled: Option<bool>,
}

/// `import`: it carries targets, configuration (ruling 6).
#[derive(Args)]
pub(crate) struct Import {
    #[param(
        display = "JSON",
        editor = "textarea",
        desc = "This link's export, or a DSA localschedule export."
    )]
    pub json: String,
    #[param(
        display = "ID",
        desc = "The schedule's id; default: the id in the export (DSA: its name).",
        nonempty
    )]
    pub id: Option<String>,
    #[param(display = "Overwrite", desc = "Replace a schedule with the same id.")]
    pub overwrite: Option<bool>,
}

/// A schedule's `edit`: what is given changes.
#[derive(Args)]
pub(crate) struct EditSchedule {
    #[param(display = "Display")]
    pub display: Option<String>,
    #[param(display = "Time zone", desc = ZONE_ABOUT)]
    pub tz: Option<String>,
    #[param(display = "Default")]
    pub default: Option<Value>,
}

/// `get_events`.
#[derive(Args)]
pub(crate) struct GetEvents {
    #[param(
        display = "Timerange",
        placeholder = "2026-11-02T00:00:00Z/2026-11-09T00:00:00Z",
        editor = "daterange",
        desc = "From/to in RFC 3339 (a date is its midnight UTC)."
    )]
    pub timerange: String,
    #[param(display = "Limit", desc = "Rows at most (1000, at most 5000).")]
    pub limit: Option<u64>,
}

/// `add_event`: `value` (any, `null` too), `start` and `end` are required.
#[derive(Args)]
pub(crate) struct AddEvent {
    #[param(display = "Display")]
    pub display: Option<String>,
    #[param(display = "Value")]
    pub value: Value,
    #[param(display = "Start", placeholder = "2026-11-02T08:00", desc = LOCAL_ABOUT)]
    pub start: String,
    #[param(display = "End", placeholder = "2026-11-02T17:00", desc = LOCAL_ABOUT)]
    pub end: String,
    #[param(
        display = "Recurrence",
        placeholder = "FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR",
        desc = RRULE_ABOUT
    )]
    pub recurrence: Option<String>,
    #[param(display = "Priority", desc = PRIORITY_ABOUT)]
    pub priority: Option<u64>,
    #[param(display = "Special", desc = SPECIAL_ABOUT)]
    pub special: Option<bool>,
}

/// An event's `edit`: absent or `null` keeps a field; an empty `recurrence` clears it.
#[derive(Args)]
pub(crate) struct EditEvent {
    #[param(display = "Display")]
    pub display: Option<String>,
    #[param(display = "Value")]
    pub value: Option<Value>,
    #[param(display = "Start", placeholder = "2026-11-02T08:00", desc = LOCAL_ABOUT)]
    pub start: Option<String>,
    #[param(display = "End", placeholder = "2026-11-02T17:00", desc = LOCAL_ABOUT)]
    pub end: Option<String>,
    #[param(
        display = "Recurrence",
        placeholder = "FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR",
        desc = RRULE_ABOUT
    )]
    pub recurrence: Option<String>,
    #[param(display = "Priority", desc = PRIORITY_ABOUT)]
    pub priority: Option<u64>,
    #[param(display = "Special", desc = SPECIAL_ABOUT)]
    pub special: Option<bool>,
}

/// `add_target`: it points the scheduler at a device, configuration (ruling 6). `confirm` is
/// the index of the choice, as the responder checks an enum.
#[derive(Args)]
pub(crate) struct AddTarget {
    #[param(display = "Point", placeholder = "wy/site/downstream/plc/fan", desc = POINT_ABOUT)]
    pub point: String,
    #[param(display = "Confirm", enum, desc = CONFIRM_ABOUT)]
    pub confirm: Confirm,
    #[param(display = "Feedback point", desc = FEEDBACK_ABOUT)]
    pub feedback: Option<String>,
    #[param(display = "Map", desc = MAP_ABOUT)]
    pub map: Option<ValueMap>,
    #[param(display = "Feedback map", desc = FEEDBACK_MAP_ABOUT)]
    pub feedback_map: Option<ValueMap>,
    #[param(display = "Tolerance", desc = TOLERANCE_ABOUT)]
    pub tolerance: Option<f64>,
}

/// A target's `edit`: absent keeps a field; `null` takes a map or the tolerance away.
#[derive(Args)]
pub(crate) struct EditTarget {
    #[param(display = "Point", placeholder = "wy/site/downstream/plc/fan", desc = POINT_ABOUT)]
    pub point: Option<String>,
    #[param(display = "Confirm", enum, desc = CONFIRM_ABOUT)]
    pub confirm: Option<Confirm>,
    #[param(display = "Feedback point", desc = FEEDBACK_ABOUT)]
    pub feedback: Option<String>,
    #[param(display = "Map", desc = MAP_ABOUT)]
    pub map: Patch<ValueMap>,
    #[param(display = "Feedback map", desc = FEEDBACK_MAP_ABOUT)]
    pub feedback_map: Patch<ValueMap>,
    #[param(display = "Tolerance", desc = TOLERANCE_ABOUT)]
    pub tolerance: Patch<f64>,
}
