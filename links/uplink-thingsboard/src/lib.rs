//! `uplink-thingsboard`: live values to ThingsBoard through its gateway API over MQTT
//! (ADR 0035), on the uplink core (`wyrm-uplink`, ADR 0074).
//!
//! The upstream is a ThingsBoard gateway device (its access token is the MQTT user name, set
//! with ▸ Set password). A link under `downstream` is a device `<device_prefix>-<link>`,
//! announced once per session on `v1/gateway/connect`; values go to `v1/gateway/telemetry` as
//! `{"<device>": [{"ts", "values": {"<metric>": v}}]}`, QoS 1.
//!
//! A driver of `wyrmd` (`Portable<ThingsBoardLink>`), a process (`--features process`) or a
//! WASM component (`--features wasm`).

use std::collections::BTreeSet;

use wyrm_core::{TypeCode, Value};
use wyrm_link_api::Host;
use wyrm_uplink::platform::{
    check_id, device_and_metric, f, json_value, text, LoginError, Map, ParseError, MQTT_SESSION,
};
use wyrm_uplink::{Ctx, Def, Field, Login, Lost, Platform, Up, Uplink, INFLIGHT_MAX, SEND_CHUNK};

/// The link's app.
pub type ThingsBoardLink = Uplink<ThingsBoard>;

/// One upstream's own state.
#[derive(Default)]
pub struct ThingsBoard {
    /// Devices announced in this session.
    announced: BTreeSet<String>,
}

pub const FIELDS: &[Field] = &[f(
    "device_prefix",
    TypeCode::String,
    false,
    "Device prefix",
    "Devices are <prefix>-<link> (default: the site's name).",
    "",
)];

impl Platform for ThingsBoard {
    const NAME: &'static str = "uplink-thingsboard";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");
    const KIND: &'static str = "thingsboard";
    const DISPLAY: &'static str = "ThingsBoard";
    const SECRET_ABOUT: &'static str =
        "The gateway's access token (ThingsBoard: the gateway device's credentials).";
    const NEEDS_SECRET: bool = true;
    const FIELDS: &'static [&'static [Field]] = &[FIELDS, MQTT_SESSION];
    type Link = ();

    fn parse(
        m: &Map,
        site: Option<&str>,
        extra: &mut Map,
        _url: &mut Option<String>,
    ) -> Result<(), ParseError> {
        let p = match text(m, "device_prefix")? {
            Some(p) => p,
            None => site
                .ok_or(ParseError::NeedsSite("device_prefix"))?
                .to_owned(),
        };
        check_id(&p, "device_prefix")?;
        extra.insert("device_prefix".into(), Value::Str(p));
        Ok(())
    }

    fn new(_def: &Def, _ctx: Ctx<'_>) -> Self {
        ThingsBoard::default()
    }

    fn login(
        &self,
        _def: &Def,
        _now: u64,
        _ctx: Ctx<'_>,
        secret: Option<&str>,
    ) -> Result<Login, LoginError> {
        Ok(Login {
            username: Some(
                secret
                    .ok_or(LoginError::NoSecret("access token"))?
                    .to_owned(),
            ),
            ..Login::default()
        })
    }

    fn closed(&mut self) {
        self.announced.clear();
    }

    fn flush(
        &mut self,
        up: &mut Up,
        host: &mut dyn Host,
        now: u64,
        ctx: Ctx<'_>,
        _link: &(),
    ) -> Result<(), Lost> {
        if up.queue.is_empty() {
            return Ok(());
        }
        // the telemetry and every connect need a packet id: room in the window first
        if up.session_up() && up.inflight() + 2 >= INFLIGHT_MAX {
            return Ok(());
        }
        let prefix = up.def.str("device_prefix").to_owned();
        let mut frames = Vec::new();
        let mut telemetry = serde_json::Map::new();
        let mut n = 0u64;
        let mut size = 0usize;
        while let Some(front) = up.queue.front() {
            if size > SEND_CHUNK / 2 {
                break;
            }
            let dm = device_and_metric(&front.key, ctx.site).map(|(d, m)| (d, m.to_owned()));
            let Some(item) = up.queue.pop_front() else {
                break;
            };
            let Some((device, metric)) = dm else { continue };
            let device = format!("{prefix}-{device}");
            if self.announced.insert(device.clone()) {
                let p = serde_json::json!({ "device": device }).to_string();
                if let Some(f) = up.publish_frame(now, "v1/gateway/connect", p.as_bytes(), 1, false)
                {
                    frames.extend(f);
                }
            }
            size += metric.len() + 48;
            let row = serde_json::json!({ "ts": item.s.t / 1000, "values": { metric: json_value(&item.s.v) } });
            if let Some(a) = telemetry
                .entry(device)
                .or_insert_with(|| serde_json::Value::Array(Vec::new()))
                .as_array_mut()
            {
                a.push(row);
            }
            n += 1;
        }
        if n > 0 {
            let p = serde_json::Value::Object(telemetry).to_string();
            if let Some(f) = up.publish_frame(now, "v1/gateway/telemetry", p.as_bytes(), 1, false) {
                frames.extend(f);
            }
        }
        up.send(host, now, &frames)?;
        if n > 0 {
            up.published += n;
            up.last_publish = now;
        }
        Ok(())
    }
}

// Only on wasm32: natively the exports would be bare global symbols.
#[cfg(all(feature = "wasm", target_arch = "wasm32"))]
wyrm_link_guest::export!(ThingsBoardLink);
