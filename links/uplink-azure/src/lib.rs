//! `uplink-azure`: live values to Azure IoT Hub (ADR 0035), on the uplink core (`wyrm-uplink`,
//! ADR 0074).
//!
//! The upstream is one IoT Hub device over MQTT 3.1.1 on TLS: client id = the device id, user
//! name `<hub>/<device>/?api-version=…`, password a SAS token made from the device key (set
//! with ▸ Set password) and made again before it runs out. Values go as JSON arrays of
//! `{"key", "v", "q", "t"}` to `devices/<device>/messages/events/`, QoS 1.
//!
//! A driver of `wyrmd` (`Portable<AzureLink>`), a process (`--features process`) or a WASM
//! component (`--features wasm`).

use base64::Engine as _;
use hmac::Mac;
use wyrm_core::{TypeCode, Value};
use wyrm_link_api::Host;
use wyrm_uplink::platform::{f, text, whole_in, LoginError, Map, ParseError, KEEP_ALIVE};
use wyrm_uplink::{
    Ctx, Def, Field, Login, Lost, Platform, Up, Uplink, INFLIGHT_MAX, SENDS_PER_FLUSH, SEND_CHUNK,
};

/// The link's app.
pub type AzureLink = Uplink<Azure>;

/// The platform: nothing is kept per upstream.
pub struct Azure;

pub const DEFAULT_SAS_TTL_S: u64 = 3_600;
const AZURE_API: &str = "2021-04-12";

pub const FIELDS: &[Field] = &[
    f(
        "hub",
        TypeCode::String,
        true,
        "IoT Hub",
        "The hub's name (myhub) or host (myhub.azure-devices.net).",
        "myhub",
    ),
    f(
        "device_id",
        TypeCode::String,
        true,
        "Device ID",
        "",
        "edge-01",
    ),
    f(
        "sas_ttl_s",
        TypeCode::Number,
        false,
        "SAS lifetime (s)",
        "The token is made again before it runs out (default 3600; 300 to 86400).",
        "3600",
    ),
];

/// An Azure IoT Hub SAS token for a device: `SharedAccessSignature sr=…&sig=…&se=…`.
fn azure_sas(
    hub: &str,
    device_id: &str,
    key_b64: &str,
    expiry_s: u64,
) -> Result<String, LoginError> {
    let key = base64::engine::general_purpose::STANDARD
        .decode(key_b64.trim())
        .map_err(|_| LoginError::Encoding {
            secret: "device key",
            encoding: "base64",
        })?;
    let sr = wyrm_core::weburl::percent_encode(&format!("{hub}/devices/{device_id}"));
    let to_sign = format!("{sr}\n{expiry_s}");
    let mut mac = wyrm_core::mac::hmac_sha256(&key);
    mac.update(to_sign.as_bytes());
    let sig = base64::engine::general_purpose::STANDARD.encode(mac.finalize().into_bytes());
    Ok(format!(
        "SharedAccessSignature sr={sr}&sig={}&se={expiry_s}",
        wyrm_core::weburl::percent_encode(&sig)
    ))
}

impl Platform for Azure {
    const NAME: &'static str = "uplink-azure";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");
    const KIND: &'static str = "azure";
    const DISPLAY: &'static str = "Azure IoT Hub";
    const SECRET_ABOUT: &'static str =
        "The device's primary or secondary key (base64), from IoT Hub.";
    const NEEDS_SECRET: bool = true;
    const FIELDS: &'static [&'static [Field]] = &[FIELDS, KEEP_ALIVE];
    const URL_HINT: &'static str = "made from the hub when empty";
    type Link = ();

    fn parse(
        m: &Map,
        _site: Option<&str>,
        extra: &mut Map,
        url: &mut Option<String>,
    ) -> Result<(), ParseError> {
        let hub = text(m, "hub")?.ok_or(ParseError::Required("hub"))?;
        let device = text(m, "device_id")?.ok_or(ParseError::Required("device_id"))?;
        if hub.contains(['/', ' ', '?', '&']) || device.contains(['/', ' ', '?', '&', '#', '+']) {
            return Err(ParseError::Takes {
                field: "hub, device_id",
                takes: "no / ? & # + or spaces",
            });
        }
        let host = if hub.contains('.') {
            hub
        } else {
            format!("{hub}.azure-devices.net")
        };
        extra.insert("hub".into(), Value::Str(host.clone()));
        extra.insert("device_id".into(), Value::Str(device));
        extra.insert(
            "sas_ttl_s".into(),
            Value::UInt(whole_in(m, "sas_ttl_s", DEFAULT_SAS_TTL_S, 300, 86_400)?),
        );
        if url.is_none() {
            *url = Some(format!("mqtts://{host}:8883"));
        }
        Ok(())
    }

    fn new(_def: &Def, _ctx: Ctx<'_>) -> Self {
        Azure
    }

    fn client_id(def: &Def) -> Option<String> {
        Some(def.str("device_id").to_owned())
    }

    fn login(
        &self,
        d: &Def,
        now: u64,
        _ctx: Ctx<'_>,
        secret: Option<&str>,
    ) -> Result<Login, LoginError> {
        let key = secret.ok_or(LoginError::NoSecret("device key"))?;
        let ttl = d.uint("sas_ttl_s", DEFAULT_SAS_TTL_S);
        let expiry = now / 1_000_000 + ttl;
        let token = azure_sas(d.str("hub"), d.str("device_id"), key, expiry)?;
        Ok(Login {
            username: Some(format!(
                "{}/{}/?api-version={AZURE_API}",
                d.str("hub"),
                d.str("device_id")
            )),
            password: Some(token.into_bytes()),
            will: None,
            until_us: Some(expiry * 1_000_000),
        })
    }

    fn flush(
        &mut self,
        up: &mut Up,
        host: &mut dyn Host,
        now: u64,
        _ctx: Ctx<'_>,
        _link: &(),
    ) -> Result<(), Lost> {
        let topic = format!(
            "devices/{}/messages/events/%24.ct=application%2Fjson&%24.ce=utf-8",
            up.def.str("device_id")
        );
        let mut sends = 0;
        while !up.queue.is_empty() && sends < SENDS_PER_FLUSH {
            if up.inflight() >= INFLIGHT_MAX {
                break;
            }
            let (body, n) = up.json_batch(SEND_CHUNK);
            let Some(f) = up.publish_frame(now, &topic, body.as_bytes(), 1, false) else {
                break;
            };
            up.send(host, now, &f)?;
            up.published += n;
            up.last_publish = now;
            sends += 1;
        }
        Ok(())
    }
}

// Only on wasm32: natively the exports would be bare global symbols.
#[cfg(all(feature = "wasm", target_arch = "wasm32"))]
wyrm_link_guest::export!(AzureLink);

#[cfg(test)]
mod tests {
    use super::*;

    fn m(pairs: &[(&str, Value)]) -> Map {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect()
    }

    #[test]
    fn the_hub_gives_the_url_and_the_device_the_client_id() {
        let az = Def::parse::<Azure>(
            "az",
            &m(&[
                ("hub", Value::from("myhub")),
                ("device_id", Value::from("edge-01")),
                ("select", Value::from("wy/s/downstream")),
            ]),
            None,
            None,
            false,
        )
        .unwrap();
        assert_eq!(az.url, "mqtts://myhub.azure-devices.net:8883");
        assert_eq!(az.client_id::<Azure>(None), "edge-01");
        assert!(
            Def::parse::<Azure>("az", &m(&[("hub", Value::from("h"))]), None, None, false).is_err()
        );
        // an MQTT user name is the hub's, never a field
        let named = m(&[
            ("hub", Value::from("h")),
            ("device_id", Value::from("d")),
            ("username", Value::from("u")),
        ]);
        assert!(Def::parse::<Azure>("az", &named, Some("s"), None, false).is_err());
    }

    #[test]
    fn sas_tokens() {
        // the Azure sample from the docs: a known key and time give a stable signature
        let t = azure_sas("myhub.azure-devices.net", "dev1", "AAAA", 1_700_000_000).unwrap();
        assert!(
            t.starts_with("SharedAccessSignature sr=myhub.azure-devices.net%2Fdevices%2Fdev1&sig=")
        );
        assert!(t.ends_with("&se=1700000000"));
        assert!(azure_sas("h", "d", "not base64!", 1).is_err());
    }
}
