//! Node and action meta of an uplink link's tree (ADR 0035, 0074), paths relative to the link
//! root:
//!
//! ```text
//! ""                 add_upstream (config)
//! status, error, last_sent, backlog   all upstreams as one output (ADR 0056)
//! stats/…            upstreams, connected, published, dropped
//! <name>             attrs kind, origin (runtime | config), select
//!   status           connecting | connected | waiting | failed | disabled
//!   error, url, connected_since, published, dropped, queued, last_publish,
//!   last_sent, backlog (the names every output shows, ADR 0056)
//!   enabled          writable at config (a runtime upstream)
//!   …                the platform's own number leaves (`Platform::LEAVES`)
//!   edit, set_password, test_connection, remove (config)
//! ```

use wyrm_core::meta::{ActionResult, Editor, ParamMeta, Writable, GROUP_EDIT, GROUP_NEW};
use wyrm_core::{ActionMeta, NodeMeta, Perm, TypeCode};

use crate::platform::{fields, Field, Platform, COMMON};
use crate::State;

pub const STATS: &str = "stats";
/// The action of the link root that adds an upstream.
pub const ADD: &str = "add_upstream";
wyrm_core::name_enum! {
    /// The leaves of the link root: every upstream of the link as one output (ADR 0056 §4).
    pub enum RootLeaf as "root leaf" without codec {
        Status => "status",
        Error => "error",
        LastSent => "last_sent",
        Backlog => "backlog",
    }
}

impl RootLeaf {
    pub fn ty(self) -> TypeCode {
        match self {
            RootLeaf::Status => TypeCode::Enum,
            RootLeaf::Error | RootLeaf::LastSent => TypeCode::String,
            RootLeaf::Backlog => TypeCode::Number,
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            RootLeaf::Status => "All upstreams as one: failed, waiting or connecting when one of them is; connected; disabled (every one is); idle (there is none).",
            RootLeaf::Error => "The error of the first upstream that has one, after its name.",
            RootLeaf::LastSent => "UTC time of the last send of any upstream (ADR 0056).",
            RootLeaf::Backlog => "Values waiting to be sent, all upstreams together (ADR 0056).",
        }
    }
}

/// The root `status` of a link without an upstream; its other words are an upstream's
/// ([`crate::State`]).
pub const IDLE: &str = "idle";

/// Whether an upstream cannot take `name`: the link root's own nodes have it.
pub fn reserved(name: &str) -> bool {
    name == STATS || RootLeaf::from_name(name).is_some()
}

wyrm_core::name_enum! {
    /// The link's counters under `stats`.
    #[derive(PartialOrd, Ord)]
    pub enum Stat as "counter" without codec {
        Upstreams => "upstreams",
        Connected => "connected",
        Published => "published",
        Dropped => "dropped",
    }
}

wyrm_core::name_enum! {
    /// The leaves of one upstream, in order.
    pub enum UpLeaf as "upstream leaf" without codec {
        Status => "status",
        Error => "error",
        Url => "url",
        ConnectedSince => "connected_since",
        Published => "published",
        Dropped => "dropped",
        Queued => "queued",
        LastPublish => "last_publish",
        LastSent => "last_sent",
        Backlog => "backlog",
    }
}

impl UpLeaf {
    pub fn ty(self) -> TypeCode {
        match self {
            UpLeaf::Status
            | UpLeaf::Error
            | UpLeaf::Url
            | UpLeaf::ConnectedSince
            | UpLeaf::LastPublish
            | UpLeaf::LastSent => TypeCode::String,
            UpLeaf::Published | UpLeaf::Dropped | UpLeaf::Queued | UpLeaf::Backlog => {
                TypeCode::Number
            }
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            UpLeaf::Status => "connecting, connected, waiting (after an error), failed (see error; Edit, Set password or Enable start it again), disabled",
            UpLeaf::Error => "The last error.",
            UpLeaf::Url => "Where it connects.",
            UpLeaf::ConnectedSince => "UTC time of the current connection; empty while there is none.",
            UpLeaf::Published => "Values sent since the link started.",
            UpLeaf::Dropped => "Values the queue let go (the platform was slower than the site).",
            UpLeaf::Queued => "Values waiting to be sent.",
            UpLeaf::LastPublish => "UTC time of the last send.",
            UpLeaf::LastSent => "UTC time of the last send, the name every output shows (ADR 0056).",
            UpLeaf::Backlog => "Values waiting to be sent, the name every output shows (ADR 0056).",
        }
    }
}

/// Nodes one upstream takes: the folder, the leaves, `enabled`.
pub const NODES_PER_UPSTREAM: usize = 2 + UpLeaf::ALL.len();

pub fn stat(n: &str) -> String {
    format!("{STATS}/{n}")
}

pub fn leaf(name: &str, l: &str) -> String {
    format!("{name}/{l}")
}

fn param(f: &Field, required: bool, url_hint: &str) -> ParamMeta {
    let mut p = ParamMeta::of(f.ty).display(f.display);
    if required {
        p = p.required(true);
    }
    if !f.about.is_empty() {
        p = p.description(f.about);
    }
    if f.name == "url" {
        p = p.placeholder(url_hint);
    } else if !f.placeholder.is_empty() {
        p = p.placeholder(f.placeholder);
    }
    if f.name == "ca_pem" || f.name == "select" {
        p = p.editor(Editor::Textarea);
    }
    p
}

/// An Add (with `name`) or Edit (without) form of the platform.
fn form<P: Platform>(add: bool) -> ActionMeta {
    let mut a = ActionMeta::new().level(Perm::Config);
    for f in COMMON.iter().chain(fields::<P>()) {
        if f.name == "name" && !add {
            continue;
        }
        a = a.param(f.name, param(f, f.required && add, P::URL_HINT));
    }
    a
}

/// [`ADD`] of the link root.
pub fn add_action<P: Platform>() -> ActionMeta {
    form::<P>(true)
        .display(wyrm_core::display::sentence(&format!(
            "Add {} upstream",
            P::DISPLAY
        )))
        .group(GROUP_NEW)
}

/// ▸ Remove of an upstream.
pub fn remove_action() -> ActionMeta {
    ActionMeta::new()
        .display("Remove")
        .group(GROUP_EDIT)
        .level(Perm::Config)
}

/// The actions of one upstream; a config-file one has no Edit, Remove or `enabled` write.
pub fn upstream_actions<P: Platform>(from_config: bool) -> Vec<(&'static str, ActionMeta)> {
    let mut out = vec![
        (
            "set_password",
            ActionMeta::new()
                .display("Set password")
                .group(GROUP_EDIT)
                .level(Perm::Config)
                .param(
                    "password",
                    ParamMeta::of(TypeCode::String)
                        .display("Secret")
                        .editor(Editor::Password)
                        .description(P::SECRET_ABOUT),
                ),
        ),
        (
            "test_connection",
            ActionMeta::new()
                .display("Test connection")
                .level(Perm::Config)
                .result(ActionResult::Type(TypeCode::Map)),
        ),
    ];
    if !from_config {
        out.push(("edit", form::<P>(false).display("Edit").group(GROUP_EDIT)));
        out.push(("remove", remove_action()));
    }
    out
}

pub fn upstream_node<P: Platform>(from_config: bool, select: &[String]) -> NodeMeta {
    NodeMeta::folder()
        .display(format!(
            "{} ({})",
            P::DISPLAY,
            if from_config { "config" } else { "runtime" }
        ))
        .attr("kind", P::KIND)
        .attr("origin", if from_config { "config" } else { "runtime" })
        .attr(
            "select",
            wyrm_core::Value::Array(select.iter().cloned().map(wyrm_core::Value::Str).collect()),
        )
}

pub fn root_status_node() -> NodeMeta {
    NodeMeta::leaf(TypeCode::Enum)
        .enum_values([
            State::Failed.name(),
            State::Waiting.name(),
            State::Connecting.name(),
            State::Connected.name(),
            State::Disabled.name(),
            IDLE,
        ])
        .attr("description", RootLeaf::Status.about())
}

pub fn status_node() -> NodeMeta {
    NodeMeta::leaf(TypeCode::Enum)
        .enum_values([
            State::Connecting.name(),
            State::Connected.name(),
            State::Waiting.name(),
            State::Failed.name(),
            State::Disabled.name(),
        ])
        .attr("description", UpLeaf::Status.about())
}

pub fn enabled_node(from_config: bool) -> NodeMeta {
    let n = NodeMeta::leaf(TypeCode::Bool);
    if from_config {
        n.attr("description", "Set in wyrmd.json5")
    } else {
        n.writable(Writable::Config)
    }
}
