//! Node and action meta of the alarm link's tree (ADR 0034 "Tree and actions"), paths relative
//! to the link root:
//!
//! ```text
//! ""                 add_class, raise, acknowledge, normal, add_note, ack_all (write);
//!                    get_alarm, get_notes, get_alarms (read); import, purge, add_sink (config)
//! stats/<n>          counters
//! sinks/<s>          value confirmed_seq; attrs link, classes, lag_entries, rows_sent,
//!                    dropped_unsent, last_request; next (read), edit, reset, remove (config)
//! <c>                folder; attrs display, escalation1_s, escalation2_s, created_by;
//!                    add_watch (config), edit, remove, ack_all (write), export (read)
//! <c>/open|active|unacked   counts
//! <c>/alarms         the open records (a table value)
//! <c>/watches/<w>    the state; attrs source, algorithm, type, message, params, keys,
//!                    in_alarm, last_change, last_record, error, created_by;
//!                    edit, enable, disable, remove (config)
//! ```

use std::collections::BTreeMap;

use wyrm_core::meta::{ActionResult, GROUP_EDIT, GROUP_NEW};
use wyrm_core::{ActionMeta, NodeMeta, Perm, TypeCode, Value};
use wyrm_link_api::Args;

use crate::actions::{
    AckAll, Acknowledge, AddClass, AddNote, AddSink, AddWatch, ClassArgs, EditSink, EditWatch,
    GetAlarms, Import, Normal, Purge, Raise, RecordArg, ResetSink, SinkNext,
};
use crate::limits::{Stat, NODES_PER_CLASS};
use crate::model::{rfc3339, ClassDef, WatchDef};
use crate::sinks::Sink;
use crate::Micros;

wyrm_core::name_enum! {
    /// The nodes of the link's root that are its own: no class takes such an id.
    pub enum Own as "node of the link" without codec {
        Stats => "stats",
        Sinks => "sinks",
    }
}

pub const STATS: &str = Own::Stats.name();
pub const SINKS: &str = Own::Sinks.name();

pub fn stat(n: Stat) -> String {
    format!("{STATS}/{n}")
}
pub fn sink(s: &str) -> String {
    format!("{SINKS}/{s}")
}
pub fn open(c: &str) -> String {
    format!("{c}/open")
}
pub fn active(c: &str) -> String {
    format!("{c}/active")
}
pub fn unacked(c: &str) -> String {
    format!("{c}/unacked")
}
pub fn alarms(c: &str) -> String {
    format!("{c}/alarms")
}
pub fn watches(c: &str) -> String {
    format!("{c}/watches")
}
pub fn watch(c: &str, w: &str) -> String {
    format!("{c}/watches/{w}")
}

/// Nodes a class with `watches` watches takes.
pub fn nodes_of(watches: usize) -> usize {
    NODES_PER_CLASS + watches
}

/// Commands that declare a class: its nodes and the four values; its watches follow in
/// batches ([`WATCH_COST`] each: the node, its value, a subscription).
pub fn declare_cost() -> usize {
    NODES_PER_CLASS + 4
}

pub const WATCH_COST: usize = 3;

/// An action of struct `A` (its parameters) at `level`, shown as `display`.
fn act<A: Args>(level: Perm, display: &str) -> ActionMeta {
    A::action().level(level).display(display)
}

fn answers(a: ActionMeta, ty: TypeCode) -> ActionMeta {
    a.result(ActionResult::Type(ty))
}

/// The actions of the link root.
pub fn root_actions() -> Vec<(&'static str, ActionMeta)> {
    vec![
        (
            "add_class",
            answers(
                act::<AddClass>(Perm::Write, "Add class").group(GROUP_NEW),
                TypeCode::Map,
            ),
        ),
        (
            "raise",
            answers(act::<Raise>(Perm::Write, "Raise alarm"), TypeCode::Map),
        ),
        (
            "acknowledge",
            act::<Acknowledge>(Perm::Write, "Acknowledge"),
        ),
        ("normal", act::<Normal>(Perm::Write, "Return to normal")),
        ("add_note", act::<AddNote>(Perm::Write, "Add note")),
        ("ack_all", act::<AckAll>(Perm::Write, "Acknowledge all")),
        (
            "get_alarm",
            answers(act::<RecordArg>(Perm::Read, "Get alarm"), TypeCode::Map),
        ),
        (
            "get_notes",
            answers(act::<RecordArg>(Perm::Read, "Get notes"), TypeCode::Array),
        ),
        (
            "get_alarms",
            answers(act::<GetAlarms>(Perm::Read, "Get alarms"), TypeCode::Map),
        ),
        (
            "import",
            answers(
                act::<Import>(Perm::Config, "Import class").group(GROUP_NEW),
                TypeCode::Map,
            ),
        ),
        ("purge", act::<Purge>(Perm::Config, "Purge")),
        (
            "add_sink",
            act::<AddSink>(Perm::Config, "Add sink").group(GROUP_NEW),
        ),
    ]
}

pub fn stats_meta() -> NodeMeta {
    NodeMeta::folder().display("Statistics")
}

pub fn stat_meta(n: Stat) -> NodeMeta {
    let (d, about) = match n {
        Stat::Open => ("Open", "Records active or unacknowledged."),
        Stat::Active => ("Active", "Records not yet normal."),
        Stat::Unacked => ("Unacknowledged", "Records nobody acknowledged."),
        Stat::Records => ("Records", "Records kept on disk."),
        Stat::Watches => ("Watches", "Watches of every class."),
        Stat::Raised => ("Raised", "Records made since the link started."),
        Stat::Dropped => (
            "Dropped",
            "Records the store refused since the link started.",
        ),
    };
    NodeMeta::leaf(TypeCode::Number)
        .display(d)
        .attr("description", about)
}

pub fn sinks_meta() -> NodeMeta {
    NodeMeta::folder().display("Sinks")
}

fn sink_actions() -> BTreeMap<String, ActionMeta> {
    BTreeMap::from([
        (
            "next".to_owned(),
            answers(act::<SinkNext>(Perm::Read, "Next batch"), TypeCode::Map),
        ),
        (
            "edit".to_owned(),
            act::<EditSink>(Perm::Config, "Edit").group(GROUP_EDIT),
        ),
        (
            "reset".to_owned(),
            act::<ResetSink>(Perm::Config, "Reset cursor").group(GROUP_EDIT),
        ),
        (
            "remove".to_owned(),
            act::<()>(Perm::Config, "Remove").group(GROUP_EDIT),
        ),
    ])
}

pub fn sink_meta(s: &Sink, lag: u64) -> NodeMeta {
    let mut m = NodeMeta::leaf(TypeCode::Number)
        .display(s.def.name.clone())
        .attr("link", s.def.link.clone())
        .attr("classes", s.def.classes.join(","))
        .attr("lag_entries", Value::UInt(lag))
        .attr("rows_sent", Value::UInt(s.rows_sent))
        .attr("dropped_unsent", Value::UInt(s.dropped_unsent))
        .attr("last_request", s.last_request.map_or(Value::Null, rfc3339));
    m.actions = Some(sink_actions());
    m
}

fn class_actions() -> BTreeMap<String, ActionMeta> {
    BTreeMap::from([
        (
            "add_watch".to_owned(),
            answers(
                act::<AddWatch>(Perm::Config, "Add watch").group(GROUP_NEW),
                TypeCode::Map,
            ),
        ),
        (
            "edit".to_owned(),
            act::<ClassArgs>(Perm::Write, "Edit").group(GROUP_EDIT),
        ),
        (
            "remove".to_owned(),
            act::<()>(Perm::Write, "Remove").group(GROUP_EDIT),
        ),
        (
            "ack_all".to_owned(),
            act::<()>(Perm::Write, "Acknowledge all"),
        ),
        (
            "export".to_owned(),
            answers(act::<()>(Perm::Read, "Export"), TypeCode::Map),
        ),
    ])
}

pub fn class_meta(c: &ClassDef) -> NodeMeta {
    let mut m = NodeMeta::folder()
        .display(c.display.clone())
        .attr("escalation1_s", Value::UInt(c.escalation1_s))
        .attr("escalation2_s", Value::UInt(c.escalation2_s))
        .attr("created_by", c.created_by.clone());
    m.actions = Some(class_actions());
    m
}

pub fn count_meta(d: &str, about: &str) -> NodeMeta {
    NodeMeta::leaf(TypeCode::Number)
        .display(d)
        .attr("description", about)
}

pub fn alarms_meta() -> NodeMeta {
    NodeMeta::leaf(TypeCode::Array)
        .display("Alarms")
        .attr(
            "description",
            "The open records, newest first (at most 200), published when they change.",
        )
        .attr(
            "columns",
            Value::Array(
                [
                    "id",
                    "state",
                    "type",
                    "source",
                    "message",
                    "created",
                    "normal",
                    "ack",
                    "ack_by",
                    "escalation",
                    "watch",
                    "value",
                    "notes",
                    "class",
                    "by",
                ]
                .map(Value::from)
                .to_vec(),
            ),
        )
}

pub fn watches_meta() -> NodeMeta {
    NodeMeta::folder().display("Watches")
}

fn watch_actions() -> BTreeMap<String, ActionMeta> {
    let config = |a: ActionMeta| a.group(GROUP_EDIT);
    BTreeMap::from([
        (
            "edit".to_owned(),
            config(act::<EditWatch>(Perm::Config, "Edit")),
        ),
        (
            "enable".to_owned(),
            config(act::<()>(Perm::Config, "Enable")),
        ),
        (
            "disable".to_owned(),
            config(act::<()>(Perm::Config, "Disable")),
        ),
        (
            "remove".to_owned(),
            config(act::<()>(Perm::Config, "Remove")),
        ),
    ])
}

/// What a watch node shows beside its definition.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WatchShown {
    pub keys: usize,
    pub in_alarm: usize,
    pub last_change: Option<Micros>,
    pub last_record: Option<u64>,
    pub error: Option<String>,
}

pub fn watch_meta(w: &WatchDef, shown: &WatchShown) -> NodeMeta {
    let mut m = NodeMeta::leaf(TypeCode::String)
        .display(w.id.clone())
        .attr("source", w.sub_key())
        .attr("algorithm", w.algorithm.name())
        .attr("params", Value::Map(w.algorithm.params()))
        .attr("type", w.ty.name())
        .attr("message", w.message.clone())
        .attr("to_alarm_s", Value::UInt(w.to_alarm_s))
        .attr("to_normal_s", Value::UInt(w.to_normal_s))
        .attr("keys", Value::UInt(shown.keys as u64))
        .attr("in_alarm", Value::UInt(shown.in_alarm as u64))
        .attr(
            "last_change",
            shown.last_change.map_or(Value::Null, rfc3339),
        )
        .attr(
            "last_record",
            shown.last_record.map_or(Value::Null, Value::UInt),
        )
        .attr("error", shown.error.clone().map_or(Value::Null, Value::Str))
        .attr("created_by", w.created_by.clone());
    m.actions = Some(watch_actions());
    m
}

#[cfg(test)]
mod tests {
    //! The actions as `~meta` publishes them. Every action of the root, a sink, a class and a
    //! watch is written as `<node> ▸ <action> <its canonical CBOR in diagnostic notation>` and
    //! compared with `actions.snapshot`: a change of a parameter's name, type, `required`, list,
    //! text or editor, of an action's level, group or result, is a change of that file, seen in
    //! review. `WYRM_SNAPSHOT=write cargo test -p wyrm-link-alarm actions_are_the_snapshot`
    //! writes the file again. (It replaces the builders written out by hand before the structs,
    //! typing audit T3, which the first version of this test compared with.)

    use std::collections::BTreeMap;

    use wyrm_core::{ActionMeta, TypeCode};

    const SNAPSHOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/src/actions.snapshot");

    fn dump(node: &str, actions: &BTreeMap<String, ActionMeta>, out: &mut Vec<String>) {
        for (name, a) in actions {
            let cbor = wyrm_core::codec::to_vec(a).unwrap();
            out.push(format!("{node} ▸ {name} {}", minicbor::display(&cbor)));
        }
    }

    #[test]
    fn actions_are_the_snapshot() {
        let root: BTreeMap<String, ActionMeta> = super::root_actions()
            .into_iter()
            .map(|(n, a)| (n.to_owned(), a))
            .collect();
        assert_eq!(root.len(), 12);
        let mut out = Vec::new();
        dump("<root>", &root, &mut out);
        dump("sinks/<s>", &super::sink_actions(), &mut out);
        dump("<class>", &super::class_actions(), &mut out);
        dump("<class>/watches/<w>", &super::watch_actions(), &mut out);
        let text = out.join("\n") + "\n";
        if std::env::var("WYRM_SNAPSHOT").as_deref() == Ok("write") {
            std::fs::write(SNAPSHOT, &text).unwrap();
            return;
        }
        let want = std::fs::read_to_string(SNAPSHOT).unwrap_or_default();
        let (want, got): (Vec<&str>, Vec<&str>) = (want.lines().collect(), text.lines().collect());
        let gone: Vec<&&str> = want.iter().filter(|l| !got.contains(l)).collect();
        let new: Vec<&&str> = got.iter().filter(|l| !want.contains(l)).collect();
        assert!(
            gone.is_empty() && new.is_empty(),
            "the declared meta of an alarm action changed (WYRM_SNAPSHOT=write to accept):\n\
             not declared any more: {gone:#?}\nnew: {new:#?}"
        );
    }

    /// What a form needs of the lists: an `enum` parameter declares the names by index.
    #[test]
    fn enum_parameters_declare_their_names_in_order() {
        let root: BTreeMap<_, _> = super::root_actions().into_iter().collect();
        let p = &root["get_alarms"].params["state"];
        assert_eq!(p.ty, Some(TypeCode::Enum));
        assert_eq!(
            p.enum_values.as_deref().unwrap(),
            ["open", "active", "unacked", "closed", "all"]
        );
        let add = &super::class_actions()["add_watch"];
        assert_eq!(
            add.params["algorithm"].enum_values.as_deref().unwrap(),
            ["boolean", "out_of_range", "staleness", "quality"]
        );
        assert_eq!(add.params["algorithm"].required, Some(true));
        assert_eq!(
            add.params["type"].enum_values.as_deref().unwrap(),
            ["alert", "warning", "fault"]
        );
    }
}
