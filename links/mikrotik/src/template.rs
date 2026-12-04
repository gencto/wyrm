//! Root import `new_router`: a connection with the usual devices and
//! points of a RouterOS router, built without I/O (the framework imports
//! it stopped; the password is set by Edit, then Start).
//!
//! Devices: `system` (`/system/resource`), `identity` (its name, writable),
//! `routerboard`, one `if_<name>` per interface given (running, disabled,
//! byte counters, rates in bit/s, link downs), `interfaces` (how many
//! run), `dhcp` (bound leases) and, when a menu is given, `wireless`
//! (registered clients).

use std::collections::BTreeMap;
use wyrm_core::meta::ActionResult;
use wyrm_core::{ActionMeta, Perm, TypeCode, Value};
use wyrm_link_sdk::driver::branch::{self, Level, Node};
use wyrm_link_sdk::driver::Converted;
use wyrm_link_sdk::{Args, LinkError};

pub const ACTION: &str = "new_router";

/// Interfaces of a hAP ac²: five ethernet ports.
const DEFAULT_INTERFACES: &str = "ether1,ether2,ether3,ether4,ether5";
/// The most interfaces one import takes.
const MAX_INTERFACES: usize = 64;

/// `new_router`.
#[derive(Args)]
struct NewRouter {
    #[param(display = "Name", desc = "the connection's name")]
    name: String,
    #[param(display = "Host", placeholder = "192.168.88.1")]
    host: String,
    #[param(display = "Port", default = 8729, min = 1, max = 65_535)]
    port: u64,
    #[param(display = "TLS", default = true)]
    tls: bool,
    #[param(
        display = "Certificate fingerprint (SHA-256)",
        desc = "empty: the first connect names it"
    )]
    fingerprint: Option<String>,
    #[param(
        display = "User",
        placeholder = "wyrm",
        desc = "an API user of group read (write for the identity); empty: wyrm"
    )]
    user: Option<String>,
    #[param(
        display = "Interfaces",
        placeholder = "ether1,ether2,ether3,ether4,ether5",
        desc = "names, comma-separated; empty: ether1 to ether5"
    )]
    interfaces: Option<String>,
    #[param(
        display = "Wireless clients menu",
        desc = "/interface/wireless/registration-table or /interface/wifi/registration-table; \
                empty = none"
    )]
    wireless_menu: Option<String>,
    #[param(display = "Poll rate (s)", default = 5.0, min = 0.1, max = 86_400.0)]
    poll_s: f64,
}

pub fn form() -> ActionMeta {
    NewRouter::action()
        .level(Perm::Config)
        .display("Add router (usual points)")
        .timeout_ms(branch::ACTION_MS)
        .result(ActionResult::Type(TypeCode::Map))
}

fn map(kv: &[(&str, Value)]) -> BTreeMap<String, Value> {
    kv.iter()
        .map(|(k, v)| ((*k).to_owned(), v.clone()))
        .collect()
}

fn node(level: Level, name: &str, params: BTreeMap<String, Value>, children: Vec<Node>) -> Node {
    Node {
        level,
        name: name.to_owned(),
        params,
        enabled: true,
        children,
    }
}

/// A key segment of an interface name: what is not a letter, a digit,
/// `-` or `_` becomes `_`.
fn segment(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// A point: its name, the property and its other params.
type P<'a> = (&'a str, &'a str, Vec<(&'a str, Value)>);

fn device(name: &str, menu: &str, filter: &str, poll_s: f64, points: Vec<P<'_>>) -> Node {
    let children = points
        .into_iter()
        .map(|(pname, property, extra)| {
            let mut m = map(&[
                ("property", property.into()),
                ("poll_s", Value::Float(poll_s)),
            ]);
            m.extend(map(&extra));
            node(Level::Point, pname, m, Vec::new())
        })
        .collect();
    node(
        Level::Device,
        name,
        map(&[("menu", menu.into()), ("filter", filter.into())]),
        children,
    )
}

fn number(unit: &str) -> Vec<(&str, Value)> {
    vec![("conv", Value::from("number")), ("unit", unit.into())]
}

fn text() -> Vec<(&'static str, Value)> {
    vec![("conv", Value::from("text"))]
}

fn boolean() -> Vec<(&'static str, Value)> {
    vec![("conv", Value::from("bool"))]
}

fn count() -> Vec<(&'static str, Value)> {
    vec![("aggregate", Value::from("count"))]
}

/// A counter as bits per second.
fn bits() -> Vec<(&'static str, Value)> {
    vec![
        ("conv", Value::from("rate_per_s")),
        ("scale", Value::Float(8.0)),
        ("unit", "bit/s".into()),
    ]
}

/// The router's own devices: resources, identity, board, counts.
fn router_devices(poll_s: f64) -> Vec<Node> {
    vec![
        device(
            "system",
            "/system/resource",
            "",
            poll_s,
            vec![
                (
                    "uptime",
                    "uptime",
                    vec![("conv", "duration_s".into()), ("unit", "s".into())],
                ),
                ("cpu_load", "cpu-load", number("%")),
                ("free_memory", "free-memory", number("B")),
                ("total_memory", "total-memory", number("B")),
                ("free_hdd_space", "free-hdd-space", number("B")),
                ("version", "version", text()),
                ("board_name", "board-name", text()),
            ],
        ),
        device(
            "identity",
            "/system/identity",
            "",
            poll_s,
            vec![(
                "name",
                "name",
                vec![("conv", "text".into()), ("writable", Value::Bool(true))],
            )],
        ),
        device(
            "routerboard",
            "/system/routerboard",
            "",
            poll_s.max(60.0),
            vec![
                ("model", "model", text()),
                ("serial_number", "serial-number", text()),
                ("firmware", "current-firmware", text()),
            ],
        ),
        device(
            "interfaces",
            "/interface",
            "running=true",
            poll_s,
            vec![("running", "", count())],
        ),
        device(
            "dhcp",
            "/ip/dhcp-server/lease",
            "status=bound",
            poll_s,
            vec![("bound_leases", "", count())],
        ),
    ]
}

/// One interface: state, counters and rates.
fn interface(name: &str, poll_s: f64) -> Node {
    device(
        &format!("if_{}", segment(name)),
        "/interface",
        &format!("name={name}"),
        poll_s,
        vec![
            ("running", "running", boolean()),
            ("disabled", "disabled", boolean()),
            ("rx_bps", "rx-byte", bits()),
            ("tx_bps", "tx-byte", bits()),
            ("rx_bytes", "rx-byte", number("B")),
            ("tx_bytes", "tx-byte", number("B")),
            ("link_downs", "link-downs", number("")),
        ],
    )
}

pub fn convert(args: &Value) -> Result<Converted, LinkError> {
    let a = NewRouter::decode(args.clone())?;
    let (name, host) = (a.name.trim(), a.host.trim());
    if name.is_empty() || host.is_empty() {
        return Err(LinkError::invalid_parameter("name and host: required"));
    }
    let given = a.interfaces.as_deref().unwrap_or_default().trim();
    let list = if given.is_empty() {
        DEFAULT_INTERFACES
    } else {
        given
    };
    let interfaces: Vec<&str> = list
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if interfaces.len() > MAX_INTERFACES {
        return Err(LinkError::invalid_parameter(format!(
            "interfaces: at most {MAX_INTERFACES}"
        )));
    }
    let mut devices = router_devices(a.poll_s);
    devices.extend(interfaces.iter().map(|i| interface(i, a.poll_s)));
    let wireless = a.wireless_menu.as_deref().unwrap_or_default().trim();
    if !wireless.is_empty() {
        crate::check_menu(wireless)
            .map_err(|e| LinkError::invalid_parameter(format!("wireless_menu: {e}")))?;
        devices.push(device(
            "wireless",
            wireless,
            "",
            a.poll_s,
            vec![("clients", "", count())],
        ));
    }
    let user = match a.user.as_deref().map(str::trim) {
        None | Some("") => "wyrm",
        Some(u) => u,
    };
    let conn = node(
        Level::Connection,
        name,
        map(&[
            ("host", host.into()),
            ("port", Value::UInt(a.port)),
            ("tls", Value::Bool(a.tls)),
            (
                "fingerprint",
                a.fingerprint.unwrap_or_default().trim().into(),
            ),
            ("user", user.into()),
        ]),
        devices,
    );
    let n = conn.count();
    Ok(Converted {
        connections: vec![conn],
        report: BTreeMap::from([
            (
                "nodes".to_owned(),
                Value::UInt(u64::try_from(n).unwrap_or(0)),
            ),
            (
                "next".to_owned(),
                Value::Str("set the password by Edit, then Start the connection".into()),
            ),
        ]),
    })
}
