//! `import_dbc`: a DBC file as a new connection whose devices are the
//! file's messages and whose points are their signals (ADR 0063 §5).

use crate::canopen::CoType;
use crate::dbc::{self, Dbc, Mux};
use crate::j1939::{self, J1939Id};
use crate::{
    Direction, Filters, MessageParams, PgnParams, PointParams, SocketCanParams, UdpParams, View,
};
use std::collections::{BTreeMap, BTreeSet};
use wyrm_core::Value;
use wyrm_link_sdk::driver::{branch, Converted, Params};
use wyrm_link_sdk::{Args, LinkError};

wyrm_core::name_enum! {
    /// The connection kind to make.
    pub enum Kind as "connection kind" {
        Socketcan => "socketcan",
        UdpBridge => "udp_bridge",
    }
}

wyrm_core::name_enum! {
    /// Whether the messages are read as J1939 parameter groups.
    pub enum J1939Mode as "j1939 mode" {
        Auto => "auto",
        On => "on",
        Off => "off",
    }
}

/// `import_dbc`.
#[derive(Args)]
pub struct ImportDbc {
    #[param(display = "DBC", editor = "textarea", desc = "The DBC file as text.")]
    pub dbc: Option<String>,
    #[param(
        display = "File",
        editor = "file",
        desc = "The DBC as a file, instead of the text."
    )]
    pub file: Option<Vec<u8>>,
    #[param(display = "Connection name", default = String::from("can"))]
    pub name: String,
    #[param(choice, display = "Kind", desc = "socketcan (default) or udp_bridge")]
    pub kind: Option<Kind>,
    #[param(display = "Interface", default = String::from("can0"), desc = "socketcan")]
    pub interface: String,
    #[param(display = "Host", default = String::from("127.0.0.1"), desc = "udp_bridge")]
    pub host: String,
    #[param(
        display = "Port",
        default = 20000,
        min = 1,
        max = 65535,
        desc = "udp_bridge"
    )]
    pub port: u64,
    #[param(
        display = "Listen port",
        default = 20000,
        min = 0,
        max = 65535,
        desc = "udp_bridge; 0: any"
    )]
    pub listen_port: u64,
    #[param(
        choice,
        display = "J1939",
        desc = "auto (default) reads the DBC; on or off"
    )]
    pub j1939: Option<J1939Mode>,
    #[param(
        display = "Messages",
        default = String::from("*"),
        desc = "* for all, or names and identifiers separated by commas, each may end in *"
    )]
    pub select: String,
    #[param(
        display = "Any source",
        default = false,
        desc = "J1939: take each PGN from any source, not only the DBC's"
    )]
    pub any_source: bool,
}

/// A key segment of a DBC name: `EngineSpeed` → `engine_speed`.
pub fn slug(name: &str) -> String {
    let mut out = String::new();
    let mut prev_lower = false;
    for c in name.chars() {
        if c.is_ascii_uppercase() {
            if prev_lower {
                out.push('_');
            }
            out.push(c.to_ascii_lowercase());
            prev_lower = false;
        } else if c.is_ascii_alphanumeric() || c == '-' || c == '.' {
            out.push(c);
            prev_lower = c.is_ascii_lowercase() || c.is_ascii_digit();
        } else {
            if !out.ends_with('_') {
                out.push('_');
            }
            prev_lower = false;
        }
    }
    let out = out.trim_matches('_').to_owned();
    if out.is_empty() || out.starts_with('.') {
        format!("x{out}")
    } else {
        out
    }
}

fn unique(base: String, taken: &mut BTreeSet<String>) -> String {
    let mut name = base.clone();
    let mut n = 2;
    while taken.contains(&name) {
        name = format!("{base}_{n}");
        n += 1;
    }
    taken.insert(name.clone());
    name
}

fn matches(select: &[String], m: &dbc::Message) -> bool {
    let hex = format!("0x{:X}", m.id).to_ascii_lowercase();
    let dec = m.id.to_string();
    let name = m.name.to_ascii_lowercase();
    select.iter().any(|s| {
        let s = s.to_ascii_lowercase();
        if s == "*" {
            return true;
        }
        let hit = |t: &str| match s.strip_suffix('*') {
            Some(prefix) => t.starts_with(prefix),
            None => t == s,
        };
        hit(&name) || hit(&hex) || hit(&dec)
    })
}

fn node(
    level: branch::Level,
    name: String,
    params: BTreeMap<String, Value>,
    children: Vec<branch::Node>,
) -> branch::Node {
    branch::Node {
        level,
        name,
        params,
        enabled: true,
        children,
    }
}

fn names_text(values: &[(i64, String)]) -> String {
    values
        .iter()
        .map(|(n, t)| {
            let t: String = t
                .chars()
                .map(|c| if c == ',' || c == '=' { ' ' } else { c })
                .collect();
            format!("{n}={}", t.trim())
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn points(m: &dbc::Message, pgn: bool, ids: &mut BTreeMap<String, String>) -> Vec<branch::Node> {
    let mut taken = BTreeSet::new();
    let mut out = Vec::new();
    for s in &m.signals {
        let id = unique(slug(&s.name), &mut taken);
        ids.insert(s.name.clone(), id.clone());
        let p = PointParams {
            view: View::Signal,
            start_bit: s.start,
            length: s.len,
            byte_order: s.order,
            value_type: s.ty,
            factor: s.factor,
            offset: s.offset,
            min: s.min,
            max: s.max,
            unit: s.unit.clone(),
            mux_value: match s.mux {
                Mux::Value(n) => i64::try_from(n).unwrap_or(-1),
                Mux::None | Mux::Switch => -1,
            },
            values: names_text(&s.values),
            writable: false,
            j1939_na: pgn,
            spn: s.spn.unwrap_or(0),
            lamp: "mil".into(),
            index: String::new(),
            subindex: 0,
            data_type: CoType::U8,
            pdo: 1,
            cob_id: String::new(),
            poll_s: 1.0,
        };
        out.push(node(branch::Level::Point, id, p.to_map(), Vec::new()));
    }
    out
}

fn device(
    m: &dbc::Message,
    j1939_on: bool,
    any_source: bool,
) -> (String, BTreeMap<String, Value>, Vec<branch::Node>) {
    let timeout_ms = m.cycle_ms.map_or(0, |c| c.saturating_mul(3));
    let mut ids = BTreeMap::new();
    if j1939_on && m.extended {
        let id = J1939Id::parse(m.id);
        let p = PgnParams {
            pgn: id.pgn,
            // J1939 DBCs often write the null address 254 as the source: any
            source: if any_source || id.source == j1939::NULL_ADDRESS {
                j1939::GLOBAL
            } else {
                id.source
            },
            destination: j1939::GLOBAL,
            priority: id.priority,
            direction: Direction::Rx,
            length: u16::try_from(m.length).unwrap_or(8),
            timeout_ms,
            cycle_ms: 0,
            request_s: 0,
            initial: String::new(),
            node: m.transmitter.clone(),
        };
        let mut params = p.to_map();
        params.insert("kind".into(), Value::Str("pgn".into()));
        return (slug(&m.name), params, points(m, true, &mut ids));
    }
    let pts = points(m, false, &mut ids);
    let mux_signal = m
        .switch()
        .and_then(|s| ids.get(s).cloned())
        .unwrap_or_default();
    let p = MessageParams {
        id: if m.extended {
            format!("0x{:08X}", m.id)
        } else {
            format!("0x{:03X}", m.id)
        },
        extended: m.extended,
        fd: m.fd(),
        brs: m.fd(),
        length: u8::try_from(m.length).unwrap_or(8),
        direction: Direction::Rx,
        timeout_ms,
        cycle_ms: 0,
        initial: String::new(),
        node: m.transmitter.clone(),
        mux_signal,
    };
    let mut params = p.to_map();
    params.insert("kind".into(), Value::Str("message".into()));
    (slug(&m.name), params, pts)
}

fn text_of(a: &mut ImportDbc) -> Result<String, LinkError> {
    match (a.dbc.take(), a.file.take()) {
        (Some(t), None) => Ok(t),
        (None, Some(b)) => Ok(match String::from_utf8(b) {
            Ok(t) => t,
            // DBC editors write the system code page: read it as ISO 8859-1
            Err(e) => e.as_bytes().iter().map(|b| char::from(*b)).collect(),
        }),
        _ => Err(LinkError::invalid_parameter(
            "dbc: give the DBC as text (dbc) or as a file (file), one of them",
        )),
    }
}

/// The connection branch of a DBC.
pub fn convert(mut a: ImportDbc) -> Result<Converted, LinkError> {
    wyrm_core::keyspace::validate_segment(&a.name)
        .map_err(|e| LinkError::invalid_parameter(format!("name: {e}")))?;
    let text = text_of(&mut a)?;
    if text.len() > dbc::MAX_BYTES {
        return Err(LinkError::invalid_parameter(format!(
            "dbc: more than {} bytes",
            dbc::MAX_BYTES
        )));
    }
    let db: Dbc =
        dbc::parse(&text).map_err(|e| LinkError::invalid_parameter(format!("dbc: {e}")))?;
    let mode = a.j1939.unwrap_or(J1939Mode::Auto);
    let kind = a.kind.unwrap_or(Kind::Socketcan);
    let select: Vec<String> = a
        .select
        .split(',')
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .collect();
    let chosen: Vec<&dbc::Message> = db.messages.iter().filter(|m| matches(&select, m)).collect();
    if chosen.is_empty() {
        return Err(LinkError::invalid_parameter(
            "select: no message of the DBC matches",
        ));
    }
    let j1939_on = match mode {
        J1939Mode::On => true,
        J1939Mode::Off => false,
        J1939Mode::Auto => db.j1939 || chosen.iter().any(|m| m.j1939(db.j1939)),
    };
    let fd = chosen.iter().any(|m| m.fd());
    let mut taken = BTreeSet::new();
    let mut devices = Vec::new();
    let mut nodes = 1usize;
    let mut j1939_devices = 0u64;
    for m in &chosen {
        let as_pgn = j1939_on && m.extended && (mode == J1939Mode::On || m.j1939(db.j1939));
        let (name, params, pts) = device(m, as_pgn, a.any_source);
        if as_pgn {
            j1939_devices += 1;
        }
        nodes += 1 + pts.len();
        if nodes > branch::MAX_NODES {
            return Err(LinkError::invalid_parameter(format!(
                "select: more than {} nodes; import a part of the DBC (select)",
                branch::MAX_NODES
            )));
        }
        devices.push(node(
            branch::Level::Device,
            unique(name, &mut taken),
            params,
            pts,
        ));
    }
    let mut params = match kind {
        Kind::Socketcan => SocketCanParams {
            interface: a.interface.trim().to_owned(),
            fd,
            transmit: false,
            filters: Filters::Auto,
            error_frames: true,
            j1939: j1939_on,
            address: j1939::NULL_ADDRESS,
            name: String::new(),
            tp_timeout_ms: 750,
            canopen: false,
            sync_ms: 0,
            add_nodes: false,
            max_nodes: 127,
        }
        .to_map(),
        Kind::UdpBridge => UdpParams {
            host: a.host.trim().to_owned(),
            port: u16::try_from(a.port).unwrap_or(20000),
            listen_port: u16::try_from(a.listen_port).unwrap_or(20000),
            fd,
            transmit: false,
            j1939: j1939_on,
            address: j1939::NULL_ADDRESS,
            name: String::new(),
            tp_timeout_ms: 750,
            canopen: false,
            sync_ms: 0,
            add_nodes: false,
            max_nodes: 127,
        }
        .to_map(),
    };
    params.insert("kind".into(), Value::Str(kind.name().to_owned()));
    let messages = u64::try_from(devices.len()).unwrap_or(0);
    let connection = node(branch::Level::Connection, a.name, params, devices);
    Ok(Converted {
        connections: vec![connection],
        report: BTreeMap::from([
            ("messages".to_owned(), Value::UInt(messages)),
            ("j1939_devices".to_owned(), Value::UInt(j1939_devices)),
            (
                "skipped_statements".to_owned(),
                Value::UInt(u64::try_from(db.skipped).unwrap_or(0)),
            ),
        ]),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs() {
        assert_eq!(slug("EngineSpeed"), "engine_speed");
        assert_eq!(slug("EEC1"), "eec1");
        assert_eq!(slug("Wheel speed FL"), "wheel_speed_fl");
        assert_eq!(slug("__"), "x");
    }
}
