//! Home Assistant MQTT discovery (ADR 0070): an upstream of this link is an MQTT upstream
//! whose points also announce themselves, so they appear in Home Assistant with no YAML.
//!
//! For each point it sends, the link reads the point's `~meta` (a reactive list of the
//! point's folder, shared by every such upstream) and publishes, retained, one discovery
//! config per point to `<discovery_prefix>/<component>/<unique_id>/config`:
//!
//! | point (spec 02)              | read only       | `commands` on and `writable: write` |
//! |------------------------------|-----------------|-------------------------------------|
//! | number                       | `sensor`        | `number`                            |
//! | bool                         | `binary_sensor` | `switch`                            |
//! | enum                         | `sensor` (enum) | `select`                            |
//! | string                       | `sensor`        | `text`                              |
//!
//! Other types (maps, arrays, binary) make no entity. A device is a link (`downstream/<link>`;
//! `dataflows`, `storage` as their own; another site's link as `<site>.<link>`), as Sparkplug
//! names them. Values go, retained, to `<topic_prefix>/<site>/<path>` as `{"v", "q", "t"}`
//! (an enum's `v` is the option's name); the entity reads `v`, shows `quality` and `t` as
//! attributes and is unavailable while the quality is bad or the upstream is gone (its will).
//! Commands come on `<topic_prefix>/~set/<site>/<path>`.

use std::collections::BTreeMap;

use serde_json::{json, Map as JsonMap, Value as Json};
use wyrm_core::{Sample, TypeCode};

use wyrm_uplink::platform::{device_and_metric, json_value, quality_name, split_key};

use crate::decode;
pub use crate::decode::{command_value, point_meta, shown_value, BadPayload, PointMeta};

/// Entities one upstream announces at most.
pub const MAX_ENTITIES: usize = 5_000;
/// Folders listed for their points' meta at once (all upstreams together).
pub const MAX_LISTS: usize = 1_000;
/// Commands waiting for their turn, per upstream; more are refused.
pub const MAX_PENDING: usize = 64;
/// `set` requests in flight (all upstreams together); the host takes 100.
pub const MAX_INFLIGHT: usize = 64;
/// Commands one upstream sends per flush at most.
pub const COMMANDS_PER_FLUSH: usize = 16;
/// The segment of command topics after `topic_prefix` (as `~set` is in a key, spec 01).
pub const SET: &str = "~set";
pub const ONLINE: &str = "online";
pub const OFFLINE: &str = "offline";
/// What Home Assistant's own birth topic carries when it (re)starts.
pub const BIRTH_ONLINE: &[u8] = b"online";
const ORIGIN_URL: &str = "https://github.com/gencto/wyrm";
/// The longest `unique_id` before its hash.
const MAX_ID: usize = 160;

/// The point's meta, by full key.
pub type Metas = BTreeMap<String, PointMeta>;

wyrm_core::name_enum! {
    /// The Home Assistant platform of an entity.
    pub enum Component as "home assistant component" {
        Sensor => "sensor",
        BinarySensor => "binary_sensor",
        Number => "number",
        Switch => "switch",
        Select => "select",
        Text => "text",
    }
}

impl Component {
    /// The entity of a point: `commands` makes a writable point one Home Assistant can set.
    pub fn of(meta: &PointMeta, commands: bool) -> Option<Self> {
        let set = commands && meta.writable;
        Some(match (meta.ty, set) {
            (TypeCode::Number, false) | (TypeCode::Enum, false) | (TypeCode::String, false) => {
                Component::Sensor
            }
            (TypeCode::Number, true) => Component::Number,
            (TypeCode::Bool, false) => Component::BinarySensor,
            (TypeCode::Bool, true) => Component::Switch,
            (TypeCode::Enum, true) => Component::Select,
            (TypeCode::String, true) => Component::Text,
            _ => return None,
        })
    }

    /// Home Assistant sends commands to it.
    pub fn commands(self) -> bool {
        !matches!(self, Component::Sensor | Component::BinarySensor)
    }
}

/// `[A-Za-z0-9_-]` of `s`, every other character as `_`.
fn id_part(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// The path of a key below `wy/`: `<site>/<section>/…`.
pub fn path_of(key: &str) -> &str {
    key.strip_prefix("wy/").unwrap_or(key)
}

/// A point's `unique_id` (also the object id of its config topic): its path in the characters
/// Home Assistant takes, and 8 hex digits of the key's SHA-256, so `a/b` and `a_b` differ.
pub fn unique_id(key: &str) -> String {
    let mut base = id_part(path_of(key));
    if base.len() > MAX_ID {
        base.truncate(MAX_ID);
    }
    let hash = wyrm_core::hex::sha256_hex(key.as_bytes());
    format!("wyrm_{base}_{}", hash.get(..8).unwrap_or_default())
}

/// The topics of one upstream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Topics {
    pub discovery: String,
    pub prefix: String,
    /// Retained `online` while connected, `offline` as the will.
    pub availability: String,
}

impl Topics {
    /// `own`: the link's own key (`wy/<site>/downstream/<link>`), the place of the
    /// availability topic, which no point's topic can be (the link's own nodes are never sent).
    pub fn new(
        discovery: &str,
        prefix: &str,
        own: Option<&str>,
        site: Option<&str>,
        name: &str,
    ) -> Self {
        let own = match own {
            Some(o) => path_of(o).to_owned(),
            None => format!("{}/downstream/{}", site.unwrap_or("site"), crate::NAME),
        };
        Topics {
            discovery: discovery.to_owned(),
            prefix: prefix.to_owned(),
            availability: format!("{prefix}/{own}/{name}/availability"),
        }
    }

    /// Where Home Assistant says it (re)started.
    pub fn birth(&self) -> String {
        format!("{}/status", self.discovery)
    }

    /// What the upstream subscribes to for commands.
    pub fn commands_filter(&self) -> String {
        format!("{}/{SET}/#", self.prefix)
    }

    pub fn state(&self, key: &str) -> String {
        format!("{}/{}", self.prefix, path_of(key))
    }

    pub fn command(&self, key: &str) -> String {
        format!("{}/{SET}/{}", self.prefix, path_of(key))
    }

    /// The key a command topic names, `None` for any other topic.
    pub fn command_key(&self, topic: &str) -> Option<String> {
        let rest = topic
            .strip_prefix(self.prefix.as_str())?
            .strip_prefix('/')?
            .strip_prefix(SET)?
            .strip_prefix('/')?;
        (!rest.is_empty()).then(|| format!("wy/{rest}"))
    }

    pub fn config(&self, c: Component, unique_id: &str) -> String {
        format!("{}/{}/{unique_id}/config", self.discovery, c.name())
    }
}

/// The state payload: `{"v", "q", "t"}`, an enum's `v` as the option's name.
pub fn state_payload(meta: Option<&PointMeta>, s: &Sample) -> String {
    json!({
        "v": json_value(&shown_value(meta, &s.v)),
        "q": quality_name(s.q),
        "t": s.t,
    })
    .to_string()
}

/// One announcement: where it goes and what it says.
#[derive(Debug, Clone, PartialEq)]
pub struct Announce {
    pub component: Component,
    pub topic: String,
    pub config: String,
}

/// The discovery config of the point `key`; `None` when the point makes no entity (a type
/// without one, a key outside `downstream`, `dataflows` and `storage`).
pub fn announce(
    t: &Topics,
    key: &str,
    meta: &PointMeta,
    commands: bool,
    qos: u8,
    own_site: Option<&str>,
) -> Option<Announce> {
    let c = Component::of(meta, commands)?;
    let (device, metric) = device_and_metric(key, own_site)?;
    let site = path_of(key).split('/').next().unwrap_or_default();
    let uid = unique_id(key);
    let name = match &meta.display {
        Some(d) => Json::String(d.clone()),
        // the device's own value: the entity is the device
        None if metric.strip_prefix('_').is_some_and(str::is_empty) => Json::Null,
        None => Json::String(metric.replace('/', " ")),
    };
    let state = t.state(key);
    let mut m = JsonMap::new();
    let mut put = |k: &str, v: Json| {
        m.insert(k.to_owned(), v);
    };
    put("name", name);
    put("unique_id", Json::String(uid.clone()));
    put("state_topic", Json::String(state.clone()));
    put("json_attributes_topic", Json::String(state.clone()));
    put(
        "json_attributes_template",
        Json::String("{{ {'quality': value_json.q, 't': value_json.t} | tojson }}".into()),
    );
    put(
        "availability",
        json!([
            {"topic": t.availability},
            {
                "topic": state,
                "value_template": "{{ 'offline' if value_json.q == 'bad' else 'online' }}",
            },
        ]),
    );
    put("availability_mode", Json::String("all".into()));
    put("qos", Json::from(qos));
    put(
        "device",
        json!({
            "identifiers": [format!("wyrm_{}_{}", id_part(site), id_part(&device))],
            "name": device,
            "manufacturer": "WYRM",
            "model": section_model(key),
        }),
    );
    put(
        "origin",
        json!({
            "name": "WYRM uplink",
            "sw_version": env!("CARGO_PKG_VERSION"),
            "support_url": ORIGIN_URL,
        }),
    );
    let on_off = "{{ 'ON' if value_json.v else 'OFF' }}";
    match c {
        Component::BinarySensor | Component::Switch => {
            put("value_template", Json::String(on_off.into()));
        }
        _ => put("value_template", Json::String("{{ value_json.v }}".into())),
    }
    if c.commands() {
        put("command_topic", Json::String(t.command(key)));
        put("retain", Json::Bool(false));
    }
    match (c, meta.ty) {
        (Component::Sensor, TypeCode::Number) | (Component::Number, _) => {
            if let Some(u) = &meta.unit {
                put("unit_of_measurement", Json::String(u.clone()));
            }
            if let Some(p) = meta.precision {
                put("suggested_display_precision", Json::from(p));
            }
        }
        _ => {}
    }
    match (c, meta.ty) {
        (Component::Sensor, TypeCode::Number) => {
            put("state_class", Json::String("measurement".into()));
        }
        (Component::Sensor, TypeCode::Enum) => {
            put("device_class", Json::String("enum".into()));
            put("options", json!(meta.options));
        }
        (Component::Select, _) => put("options", json!(meta.options)),
        (Component::Number, _) => {
            // Home Assistant's own bounds are 1 to 100: the point's, else a wide range
            put("min", Json::from(meta.min.unwrap_or(-1e12)));
            put("max", Json::from(meta.max.unwrap_or(1e12)));
            let step = meta
                .precision
                .map_or(0.001, |p| 10f64.powi(-i32::try_from(p).unwrap_or(3)))
                .max(0.001);
            put("step", Json::from(step));
            put("mode", Json::String("box".into()));
        }
        (Component::Text, _) => put("max", Json::from(decode::MAX_TEXT)),
        _ => {}
    }
    Some(Announce {
        component: c,
        topic: t.config(c, &uid),
        config: Json::Object(m).to_string(),
    })
}

/// The model Home Assistant shows for a device: what kind of node it is.
fn section_model(key: &str) -> &'static str {
    match split_key(key).map(|(_, s, _)| s) {
        Some("dataflows") => "WYRM data flows",
        Some("storage") => "WYRM storage",
        _ => "WYRM link",
    }
}

/// An entity of one upstream.
#[derive(Debug, Default)]
pub struct Entity {
    /// The config topic it was announced on, with its config.
    pub announced: Option<Announce>,
    /// Announce (again) on the next flush.
    pub dirty: bool,
    /// The point is gone: its config is cleared on the next flush.
    pub gone: bool,
    /// The last value, sent again after its first announcement (an enum's name needs the meta).
    pub last: Option<Sample>,
}

/// The Home Assistant side of one upstream.
#[derive(Debug, Default)]
pub struct Ha {
    pub entities: BTreeMap<String, Entity>,
    /// Every entity is announced again on the next flush (a connect, Home Assistant's birth).
    pub announce_all: bool,
    pub online_sent: bool,
    /// Commands received, `(key, payload)`, not sent yet.
    pub pending: std::collections::VecDeque<(String, Vec<u8>)>,
    pub commands_ok: u64,
    pub commands_refused: u64,
    /// The entity bound was met (logged once).
    pub full: bool,
}

impl Ha {
    /// Entities announced now.
    pub fn announced(&self) -> u64 {
        self.entities
            .values()
            .filter(|e| e.announced.is_some())
            .count() as u64
    }

    /// A value of a point it sends: a new entity is announced once its meta is known.
    /// `false` when the entity bound keeps a new point out.
    pub fn saw(&mut self, key: &str, s: &Sample) -> bool {
        if let Some(e) = self.entities.get_mut(key) {
            e.last = Some(s.clone());
            return true;
        }
        if self.entities.len() >= MAX_ENTITIES {
            return false;
        }
        self.entities.insert(
            key.to_owned(),
            Entity {
                dirty: true,
                last: Some(s.clone()),
                ..Entity::default()
            },
        );
        true
    }

    /// The point's meta changed (or came): its entity is announced again.
    pub fn meta_changed(&mut self, key: &str) {
        if let Some(e) = self.entities.get_mut(key) {
            e.dirty = true;
        }
    }

    /// The point is gone from its folder.
    pub fn gone(&mut self, key: &str) {
        if let Some(e) = self.entities.get_mut(key) {
            e.gone = true;
            e.dirty = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wyrm_core::{Quality, Value};

    fn meta(ty: TypeCode, writable: bool) -> PointMeta {
        PointMeta {
            ty,
            unit: Some("°C".into()),
            options: vec!["auto".into(), "manual".into()],
            writable,
            min: Some(5.0),
            max: None,
            precision: Some(1),
            display: None,
        }
    }

    fn topics() -> Topics {
        Topics::new(
            "homeassistant",
            "wyrm",
            Some("wy/s/downstream/uplink"),
            Some("s"),
            "ha",
        )
    }

    #[test]
    fn components_follow_type_and_commands() {
        use Component::*;
        for (ty, ro, rw) in [
            (TypeCode::Number, Sensor, Number),
            (TypeCode::Bool, BinarySensor, Switch),
            (TypeCode::Enum, Sensor, Select),
            (TypeCode::String, Sensor, Text),
        ] {
            assert_eq!(Component::of(&meta(ty, true), false), Some(ro));
            assert_eq!(
                Component::of(&meta(ty, false), true),
                Some(ro),
                "not writable"
            );
            assert_eq!(Component::of(&meta(ty, true), true), Some(rw));
        }
        assert_eq!(Component::of(&meta(TypeCode::Map, true), true), None);
    }

    #[test]
    fn topics_and_ids() {
        let t = topics();
        assert_eq!(t.availability, "wyrm/s/downstream/uplink/ha/availability");
        assert_eq!(t.birth(), "homeassistant/status");
        let k = "wy/s/downstream/plc/d1/temp";
        assert_eq!(t.state(k), "wyrm/s/downstream/plc/d1/temp");
        assert_eq!(t.command(k), "wyrm/~set/s/downstream/plc/d1/temp");
        assert_eq!(t.command_key(&t.command(k)).as_deref(), Some(k));
        assert_eq!(t.command_key("wyrm/s/downstream/plc/d1/temp"), None);
        assert_eq!(t.command_key("wyrm/~set/"), None);
        assert_eq!(t.command_key("wyrmx/~set/s/a"), None);
        let a = unique_id("wy/s/downstream/plc/a/b");
        let b = unique_id("wy/s/downstream/plc/a_b");
        assert!(a.starts_with("wyrm_s_downstream_plc_a_b_"));
        assert_ne!(a, b, "the hash keeps them apart");
        assert!(unique_id("wy/s/downstream/plc/t.1 °C")
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-'));
    }

    #[test]
    fn configs_say_what_home_assistant_reads() {
        let t = topics();
        let k = "wy/s/downstream/plc/d1/temp";
        let a = announce(&t, k, &meta(TypeCode::Number, true), true, 1, Some("s")).unwrap();
        assert_eq!(a.component, Component::Number);
        assert_eq!(
            a.topic,
            format!("homeassistant/number/{}/config", unique_id(k))
        );
        let c: Json = serde_json::from_str(&a.config).unwrap();
        assert_eq!(c["name"], "d1 temp");
        assert_eq!(c["state_topic"], "wyrm/s/downstream/plc/d1/temp");
        assert_eq!(c["command_topic"], "wyrm/~set/s/downstream/plc/d1/temp");
        assert_eq!(c["unit_of_measurement"], "°C");
        assert_eq!(
            (c["min"].as_f64(), c["max"].as_f64()),
            (Some(5.0), Some(1e12))
        );
        assert_eq!(c["step"].as_f64(), Some(0.1));
        assert_eq!(c["device"]["identifiers"][0], "wyrm_s_plc");
        assert_eq!(c["device"]["name"], "plc");
        assert_eq!(c["qos"], 1);
        assert_eq!(c["origin"]["name"], "WYRM uplink");
        // read only: a sensor with a state class, no command topic
        let s = announce(&t, k, &meta(TypeCode::Number, true), false, 0, Some("s")).unwrap();
        let c: Json = serde_json::from_str(&s.config).unwrap();
        assert_eq!(s.component, Component::Sensor);
        assert_eq!(c["state_class"], "measurement");
        assert!(c.get("command_topic").is_none());
        // an enum sensor lists its options; a bool reads ON/OFF
        let e = announce(&t, k, &meta(TypeCode::Enum, false), true, 0, Some("s")).unwrap();
        let c: Json = serde_json::from_str(&e.config).unwrap();
        assert_eq!(c["device_class"], "enum");
        assert_eq!(c["options"][1], "manual");
        assert!(c.get("unit_of_measurement").is_none());
        let b = announce(&t, k, &meta(TypeCode::Bool, true), true, 0, Some("s")).unwrap();
        let c: Json = serde_json::from_str(&b.config).unwrap();
        assert_eq!(c["value_template"], "{{ 'ON' if value_json.v else 'OFF' }}");
        // another site's link is a device of its own; sys makes no entity
        let o = announce(
            &t,
            "wy/edge/downstream/plc/x",
            &meta(TypeCode::Number, false),
            false,
            0,
            Some("s"),
        )
        .unwrap();
        let c: Json = serde_json::from_str(&o.config).unwrap();
        assert_eq!(c["device"]["name"], "edge.plc");
        assert!(announce(
            &t,
            "wy/s/sys/x",
            &meta(TypeCode::Number, false),
            false,
            0,
            Some("s")
        )
        .is_none());
        // a state carries the enum option's name
        let s = Sample {
            v: Value::UInt(1),
            q: Quality::Uncertain,
            t: 9,
        };
        assert_eq!(
            state_payload(Some(&meta(TypeCode::Enum, false)), &s),
            r#"{"q":"uncertain","t":9,"v":"manual"}"#
        );
    }
}
