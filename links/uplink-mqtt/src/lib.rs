//! `uplink-mqtt`: live values to any MQTT broker as a Unified Namespace (ADR 0035), one topic
//! per point, on the uplink core (`wyrm-uplink`, ADR 0074). This crate is the topics and the
//! payload; upstreams, the selection, the rate, the queue and the MQTT session are the core's.
//!
//! A value of `wy/<site>/<path>` goes to `<topic_prefix>/<site>/<path>` as `{"v", "q", "t"}`
//! (`payload: json`) or as the value alone (`payload: value`), retained unless `retain` is off.
//!
//! A driver of `wyrmd` (`Portable<MqttLink>`), a process (`--features process`) or a WASM
//! component (`--features wasm`).

use wyrm_core::{TypeCode, Value};
use wyrm_link_api::Host;
use wyrm_uplink::platform::{
    boolean, check_topic_part, f, json_sample, json_value, text, whole_in, Map, ParseError,
    MQTT_SESSION,
};
use wyrm_uplink::{Ctx, Def, Field, Lost, Platform, Up, Uplink, SENDS_PER_FLUSH, SEND_CHUNK};

/// The link's app.
pub type MqttLink = Uplink<Mqtt>;

/// The platform: nothing is kept per upstream.
pub struct Mqtt;

pub const FIELDS: &[Field] = &[
    f(
        "topic_prefix",
        TypeCode::String,
        false,
        "Topic prefix",
        "Topics are <prefix>/<site>/<path> (default wyrm).",
        "wyrm",
    ),
    f(
        "qos",
        TypeCode::Number,
        false,
        "QoS",
        "0 (default) or 1.",
        "0",
    ),
    f(
        "retain",
        TypeCode::Bool,
        false,
        "Retain",
        "Keep the last value on the broker (default on: a UNS reads it at once).",
        "",
    ),
    f(
        "payload",
        TypeCode::String,
        false,
        "Payload",
        "json: {\"v\", \"q\", \"t\"} (default); value: the value alone.",
        "json",
    ),
];

/// The words of `payload`.
const JSON: &str = "json";
const VALUE: &str = "value";

impl Platform for Mqtt {
    const NAME: &'static str = "uplink-mqtt";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");
    const KIND: &'static str = "mqtt";
    const DISPLAY: &'static str = "MQTT (UNS)";
    const SECRET_ABOUT: &'static str =
        "The MQTT password (with `username`), if the broker asks for one.";
    const FIELDS: &'static [&'static [Field]] = &[FIELDS, MQTT_SESSION];
    type Link = ();

    fn parse(
        m: &Map,
        _site: Option<&str>,
        extra: &mut Map,
        _url: &mut Option<String>,
    ) -> Result<(), ParseError> {
        let prefix = text(m, "topic_prefix")?.unwrap_or_else(|| "wyrm".into());
        check_topic_part(&prefix, "topic_prefix")?;
        extra.insert("topic_prefix".into(), Value::Str(prefix));
        let qos: u64 = whole_in(m, "qos", 0, 0, 1)?;
        extra.insert("qos".into(), Value::UInt(qos));
        extra.insert("retain".into(), Value::Bool(boolean(m, "retain", true)?));
        let payload = text(m, "payload")?.unwrap_or_else(|| JSON.into());
        if !matches!(payload.as_str(), JSON | VALUE) {
            return Err(ParseError::Takes {
                field: "payload",
                takes: "json or value",
            });
        }
        extra.insert("payload".into(), Value::Str(payload));
        Ok(())
    }

    fn new(_def: &Def, _ctx: Ctx<'_>) -> Self {
        Mqtt
    }

    fn flush(
        &mut self,
        up: &mut Up,
        host: &mut dyn Host,
        now: u64,
        _ctx: Ctx<'_>,
        _link: &(),
    ) -> Result<(), Lost> {
        let prefix = up.def.str("topic_prefix").to_owned();
        // checked to 0 or 1 when the upstream was added; anything else is no QoS 1
        let qos = u8::from(up.def.uint("qos", 0) == 1);
        let retain = up.def.flag("retain", true);
        let value_alone = up.def.str("payload") == VALUE;
        let mut sends = 0;
        while !up.queue.is_empty() && sends < SENDS_PER_FLUSH {
            let mut frames = Vec::new();
            let mut n = 0u64;
            while frames.len() < SEND_CHUNK {
                let Some(item) = up.queue.front() else {
                    break;
                };
                let topic = format!("{prefix}/{}", &item.key[3.min(item.key.len())..]);
                let payload = match (&item.s.v, value_alone) {
                    (_, false) => json_sample(&item.s).to_string(),
                    (Value::Str(s), true) => s.clone(),
                    (v, true) => json_value(v).to_string(),
                };
                let Some(f) = up.publish_frame(now, &topic, payload.as_bytes(), qos, retain) else {
                    break; // the QoS 1 window is full: later
                };
                frames.extend(f);
                up.queue.pop_front();
                n += 1;
            }
            if n == 0 {
                break;
            }
            up.send(host, now, &frames)?;
            up.published += n;
            up.last_publish = now;
            sends += 1;
        }
        Ok(())
    }
}

// Only on wasm32: natively the exports would be bare global symbols.
#[cfg(all(feature = "wasm", target_arch = "wasm32"))]
wyrm_link_guest::export!(MqttLink);
