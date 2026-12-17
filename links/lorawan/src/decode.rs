//! The messages of a network server's MQTT integration, read into one
//! shape for both servers, and the downlinks written back.
//!
//! * **ChirpStack v4** publishes JSON on
//!   `<prefix>/<application id>/device/<DevEUI>/event/<event>` (events
//!   `up`, `status`, `join`, `ack`, `txack`, `log`; the others are left)
//!   and takes a downlink on `…/device/<DevEUI>/command/down`.
//! * **The Things Stack v3** publishes JSON on
//!   `v3/<user>/devices/<device id>/<event>` (`up`, `join`, `down/queued`,
//!   `down/sent`, `down/ack`, `down/nack`, `down/failed`) and takes a
//!   downlink on `…/down/push` (or `…/down/replace`).
//!
//! `serde_json` is used here only, at the edge where the network server
//! speaks JSON (as in `links/mqtt`); the WYRM wire stays CBOR.

use base64::Engine;
use serde_json::{Map, Value as Json};
use wyrm_core::Value;

/// Base64 as both servers write it (standard alphabet, padded).
const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::STANDARD;

/// What could not be read from a message.
#[derive(Debug, thiserror::Error)]
pub enum EventError {
    #[error("not JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("not a JSON object")]
    NotObject,
    #[error("{0}: not base64")]
    Base64(&'static str),
}

wyrm_core::name_enum! {
    /// The ChirpStack events the link reads (the last level of the topic).
    pub enum ChirpEvent as "ChirpStack event" {
        Up => "up",
        Status => "status",
        Join => "join",
        Ack => "ack",
        TxAck => "txack",
        Log => "log",
    }
}

wyrm_core::name_enum! {
    /// The The Things Stack events the link reads (what follows the device
    /// id in the topic).
    pub enum TtnEvent as "The Things Stack event" {
        Up => "up",
        Join => "join",
        Queued => "down/queued",
        Sent => "down/sent",
        Ack => "down/ack",
        Nack => "down/nack",
        Failed => "down/failed",
    }
}

wyrm_core::name_enum! {
    /// Where the last downlink of a device is, as its server told.
    pub enum DownState as "downlink state" {
        /// Handed to the server (our publish), or queued there.
        Queued => "queued",
        /// A gateway sent it to the device.
        Sent => "sent",
        /// The device acknowledged a confirmed downlink.
        Acknowledged => "acknowledged",
        /// The device did not acknowledge a confirmed downlink.
        NotAcknowledged => "not_acknowledged",
        /// The server could not send it (too large, no gateway, codec).
        Failed => "failed",
    }
}

/// Who a message is about.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ids {
    /// DevEUI, 16 lower-case hex digits.
    pub eui: Option<String>,
    /// The server's own id of the device (The Things Stack).
    pub device_id: Option<String>,
    /// A name for people.
    pub name: Option<String>,
    /// The application the device is in.
    pub application: Option<String>,
}

/// One uplink of a device.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Uplink {
    pub f_port: Option<u8>,
    pub f_cnt: Option<u64>,
    /// The frame's application payload (decrypted by the server).
    pub data: Vec<u8>,
    /// What the server's payload codec made of it.
    pub decoded: Option<Json>,
    /// The best gateway's RSSI (dBm) and that gateway's SNR (dB).
    pub rssi: Option<f64>,
    pub snr: Option<f64>,
    /// How many gateways heard it.
    pub gateways: u64,
    pub dr: Option<u64>,
    pub spreading_factor: Option<u64>,
    /// Hz.
    pub frequency: Option<u64>,
    /// Battery in % when the server tells it with the uplink.
    pub battery: Option<f64>,
}

/// What a message says.
#[derive(Debug, Clone, PartialEq)]
pub enum Body {
    Uplink(Uplink),
    /// The device's answer to a DevStatusReq (ChirpStack `status`).
    Status {
        battery: Option<f64>,
        margin: Option<i64>,
    },
    Join,
    Down {
        state: DownState,
        error: Option<String>,
    },
    /// A ChirpStack log event at warning or error level.
    Log {
        text: String,
        downlink: bool,
    },
}

/// One message of the server, read.
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    pub ids: Ids,
    pub body: Body,
}

/// A DevEUI as 16 lower-case hex digits: `-`, `:` and spaces between them
/// are allowed, upper case too.
pub fn eui(text: &str) -> Option<String> {
    let digits: String = text
        .chars()
        .filter(|c| !matches!(c, '-' | ':' | ' '))
        .collect();
    wyrm_core::hex::decode_array::<8>(&digits).map(wyrm_core::hex::encode)
}

/// One level of a topic: no separator, no wildcard, no NUL, not empty.
pub fn topic_level(text: &str) -> bool {
    !text.is_empty() && text.len() <= 256 && !text.contains(['/', '+', '#', '\0'])
}

/// The part of `j` at a JSON pointer (RFC 6901: `/deviceInfo/devEui`).
fn at<'a>(j: &'a Json, pointer: &str) -> Option<&'a Json> {
    j.pointer(pointer)
}

fn text(j: &Json, path: &str) -> Option<String> {
    at(j, path)
        .and_then(Json::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

/// A whole number, also as text (The Things Stack writes 64-bit numbers as
/// JSON strings).
fn uint(j: &Json, path: &str) -> Option<u64> {
    let j = at(j, path)?;
    j.as_u64()
        .or_else(|| j.as_str().and_then(|s| s.parse().ok()))
}

fn float(j: &Json, path: &str) -> Option<f64> {
    let j = at(j, path)?;
    j.as_f64()
        .or_else(|| j.as_str().and_then(|s| s.parse().ok()))
        .filter(|f| f.is_finite())
}

fn port(j: &Json, path: &str) -> Option<u8> {
    uint(j, path).and_then(|p| u8::try_from(p).ok())
}

fn bytes(j: &Json, path: &str, what: &'static str) -> Result<Vec<u8>, EventError> {
    match at(j, path).and_then(Json::as_str) {
        None | Some("") => Ok(Vec::new()),
        Some(s) => B64.decode(s).map_err(|_e| EventError::Base64(what)),
    }
}

/// The best gateway (highest RSSI) of a list of receptions; `rssi_too` is
/// a second place of the RSSI.
fn best(list: Option<&Json>, rssi_too: Option<&str>) -> (Option<f64>, Option<f64>, u64) {
    let Some(list) = list.and_then(Json::as_array) else {
        return (None, None, 0);
    };
    let mut top: Option<(f64, Option<f64>)> = None;
    for g in list {
        let r = float(g, "/rssi").or_else(|| rssi_too.and_then(|k| float(g, k)));
        let s = float(g, "/snr");
        if let Some(r) = r {
            if top.is_none_or(|(t, _)| r > t) {
                top = Some((r, s));
            }
        }
    }
    let count = u64::try_from(list.len()).unwrap_or(u64::MAX);
    match top {
        Some((r, s)) => (Some(r), s, count),
        None => (None, None, count),
    }
}

fn object(body: &[u8]) -> Result<Json, EventError> {
    let j: Json = serde_json::from_slice(body)?;
    if j.is_object() {
        Ok(j)
    } else {
        Err(EventError::NotObject)
    }
}

/// A ChirpStack message: `kind` and `eui` come from the topic.
pub fn chirpstack(
    kind: ChirpEvent,
    topic_app: &str,
    topic_eui: &str,
    body: &[u8],
) -> Result<Event, EventError> {
    let j = object(body)?;
    let info = |k: &str| text(&j, &format!("/deviceInfo/{k}"));
    let ids = Ids {
        eui: eui(topic_eui).or_else(|| info("devEui").and_then(|e| eui(&e))),
        device_id: None,
        name: info("deviceName"),
        application: info("applicationId").or_else(|| Some(topic_app.to_owned())),
    };
    let body = match kind {
        ChirpEvent::Up => {
            let (rssi, snr, gateways) = best(at(&j, "/rxInfo"), None);
            Body::Uplink(Uplink {
                f_port: port(&j, "/fPort"),
                // pbjson leaves a zero out
                f_cnt: Some(uint(&j, "/fCnt").unwrap_or(0)),
                data: bytes(&j, "/data", "data")?,
                decoded: at(&j, "/object").filter(|o| !o.is_null()).cloned(),
                rssi,
                snr,
                gateways,
                dr: uint(&j, "/dr"),
                spreading_factor: uint(&j, "/txInfo/modulation/lora/spreadingFactor"),
                frequency: uint(&j, "/txInfo/frequency"),
                battery: None,
            })
        }
        ChirpEvent::Status => {
            let unavailable = at(&j, "/batteryLevelUnavailable").and_then(Json::as_bool);
            let external = at(&j, "/externalPowerSource").and_then(Json::as_bool);
            let battery = match (unavailable, external) {
                (Some(true), _) | (_, Some(true)) => None,
                _ => float(&j, "/batteryLevel"),
            };
            let margin = at(&j, "/margin").and_then(Json::as_i64);
            Body::Status { battery, margin }
        }
        ChirpEvent::Join => Body::Join,
        ChirpEvent::TxAck => Body::Down {
            state: DownState::Sent,
            error: None,
        },
        ChirpEvent::Ack => {
            let acked = at(&j, "/acknowledged").and_then(Json::as_bool) == Some(true);
            Body::Down {
                state: if acked {
                    DownState::Acknowledged
                } else {
                    DownState::NotAcknowledged
                },
                error: None,
            }
        }
        ChirpEvent::Log => {
            let code = text(&j, "/code").unwrap_or_default();
            let description = text(&j, "/description").unwrap_or_default();
            let level = text(&j, "/level").unwrap_or_default();
            Body::Log {
                downlink: code.starts_with("DOWNLINK"),
                text: format!("{level} {code}: {description}"),
            }
        }
    };
    Ok(Event { ids, body })
}

/// Whether a ChirpStack log event is worth keeping: warnings and errors.
pub fn chirpstack_log_level(body: &[u8]) -> bool {
    let level = serde_json::from_slice::<Json>(body)
        .ok()
        .and_then(|j| text(&j, "/level"));
    level.is_some_and(|l| l.eq_ignore_ascii_case("error") || l.eq_ignore_ascii_case("warning"))
}

/// A The Things Stack message: `kind` and the device id come from the
/// topic.
pub fn ttn(kind: TtnEvent, topic_id: &str, body: &[u8]) -> Result<Event, EventError> {
    let j = object(body)?;
    let ids = Ids {
        eui: text(&j, "/end_device_ids/dev_eui").and_then(|e| eui(&e)),
        device_id: Some(topic_id.to_owned()),
        name: None,
        application: text(&j, "/end_device_ids/application_ids/application_id"),
    };
    let down = |state| Body::Down { state, error: None };
    let body = match kind {
        TtnEvent::Up => {
            let m = at(&j, "/uplink_message").cloned().unwrap_or(Json::Null);
            let (rssi, snr, gateways) = best(at(&m, "/rx_metadata"), Some("/channel_rssi"));
            Body::Uplink(Uplink {
                f_port: port(&m, "/f_port"),
                f_cnt: uint(&m, "/f_cnt").or(Some(0)),
                data: bytes(&m, "/frm_payload", "frm_payload")?,
                decoded: at(&m, "/decoded_payload").filter(|o| !o.is_null()).cloned(),
                rssi,
                snr,
                gateways,
                dr: uint(&m, "/settings/data_rate_index"),
                spreading_factor: uint(&m, "/settings/data_rate/lora/spreading_factor"),
                frequency: uint(&m, "/settings/frequency"),
                battery: float(&m, "/last_battery_percentage/value"),
            })
        }
        TtnEvent::Join => Body::Join,
        TtnEvent::Queued => down(DownState::Queued),
        TtnEvent::Sent => down(DownState::Sent),
        TtnEvent::Ack => down(DownState::Acknowledged),
        TtnEvent::Nack => down(DownState::NotAcknowledged),
        TtnEvent::Failed => {
            let error = text(&j, "/downlink_failed/error/message_format")
                .or_else(|| text(&j, "/downlink_failed/error/name"))
                .unwrap_or_else(|| "downlink failed".to_owned());
            Body::Down {
                state: DownState::Failed,
                error: Some(error),
            }
        }
    };
    Ok(Event { ids, body })
}

/// What a downlink carries: the frame's bytes, or an object the server's
/// codec encodes.
#[derive(Debug, Clone, PartialEq)]
pub enum DownPayload {
    Bytes(Vec<u8>),
    Object(Map<String, Json>),
}

/// The body of a ChirpStack `command/down`.
pub fn chirpstack_down(eui: &str, f_port: u8, confirmed: bool, payload: &DownPayload) -> Vec<u8> {
    let mut m = Map::new();
    m.insert("devEui".into(), Json::from(eui));
    m.insert("confirmed".into(), Json::from(confirmed));
    m.insert("fPort".into(), Json::from(f_port));
    match payload {
        DownPayload::Bytes(b) => m.insert("data".into(), Json::from(B64.encode(b))),
        DownPayload::Object(o) => m.insert("object".into(), Json::Object(o.clone())),
    };
    Json::Object(m).to_string().into_bytes()
}

/// The body of a The Things Stack `down/push` (or `down/replace`).
pub fn ttn_down(f_port: u8, confirmed: bool, payload: &DownPayload) -> Vec<u8> {
    let mut d = Map::new();
    d.insert("f_port".into(), Json::from(f_port));
    d.insert("confirmed".into(), Json::from(confirmed));
    d.insert("priority".into(), Json::from("NORMAL"));
    match payload {
        DownPayload::Bytes(b) => d.insert("frm_payload".into(), Json::from(B64.encode(b))),
        DownPayload::Object(o) => d.insert("decoded_payload".into(), Json::Object(o.clone())),
    };
    let mut m = Map::new();
    m.insert("downlinks".into(), Json::Array(vec![Json::Object(d)]));
    Json::Object(m).to_string().into_bytes()
}

/// A JSON value as a tree value.
pub fn to_value(j: &Json) -> Value {
    match j {
        Json::Null => Value::Null,
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => match (n.as_i64(), n.as_u64(), n.as_f64()) {
            (Some(i), _, _) => Value::from(i),
            (None, Some(u), _) => Value::UInt(u),
            (None, None, Some(f)) => Value::Float(f),
            _ => Value::Null,
        },
        Json::String(s) => Value::Str(s.clone()),
        Json::Array(a) => Value::Array(a.iter().map(to_value).collect()),
        Json::Object(o) => Value::Map(o.iter().map(|(k, v)| (k.clone(), to_value(v))).collect()),
    }
}

/// A tree value as JSON; `None` for a number JSON cannot hold (NaN,
/// infinity).
pub fn from_value(v: &Value) -> Option<Json> {
    Some(match v {
        Value::Null => Json::Null,
        Value::Bool(b) => Json::Bool(*b),
        Value::Int(i) => Json::from(*i),
        Value::UInt(u) => Json::from(*u),
        Value::Float(f) => Json::Number(serde_json::Number::from_f64(*f)?),
        Value::Str(s) => Json::String(s.clone()),
        Value::Bytes(b) => Json::String(B64.encode(b)),
        Value::Array(a) => Json::Array(a.iter().map(from_value).collect::<Option<_>>()?),
        Value::Map(m) => Json::Object(
            m.iter()
                .map(|(k, v)| Some((k.clone(), from_value(v)?)))
                .collect::<Option<_>>()?,
        ),
    })
}

/// The part of `j` at `path`: keys of objects, and indexes of arrays as
/// numbers.
pub fn pick<'a>(j: &'a Json, path: &[String]) -> Option<&'a Json> {
    path.iter().try_fold(j, |j, seg| match j {
        Json::Object(o) => o.get(seg),
        Json::Array(a) => seg.parse::<usize>().ok().and_then(|i| a.get(i)),
        _ => None,
    })
}

/// Every leaf of a decoded payload with its path, at most `max`, in the
/// order of the document. An array of numbers is one leaf per element.
pub fn leaves(j: &Json, max: usize) -> Vec<(Vec<String>, &Json)> {
    fn walk<'a>(
        j: &'a Json,
        at: &mut Vec<String>,
        out: &mut Vec<(Vec<String>, &'a Json)>,
        max: usize,
    ) {
        if out.len() >= max || at.len() > 16 {
            return;
        }
        match j {
            Json::Object(o) => {
                for (k, v) in o {
                    at.push(k.clone());
                    walk(v, at, out, max);
                    at.pop();
                }
            }
            Json::Array(a) => {
                for (i, v) in a.iter().enumerate() {
                    at.push(i.to_string());
                    walk(v, at, out, max);
                    at.pop();
                }
            }
            Json::Null => {}
            leaf => out.push((at.clone(), leaf)),
        }
    }
    let mut out = Vec::new();
    walk(j, &mut Vec::new(), &mut out, max);
    out
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "test code")]
    use super::*;

    const CS_UP: &str = r#"{
      "deduplicationId": "3ac7e3c4-4401-4b8d-9386-a5c902f9202d",
      "time": "2022-07-18T09:34:15.775023242+00:00",
      "deviceInfo": {"tenantId": "52f14cd4-c6f1-4fbd-8f87-4025e1d49242",
        "applicationId": "17c82e96-be03-4f38-aef3-f83d48582d97",
        "deviceName": "Test device", "devEui": "0101010101010101", "tags": {}},
      "devAddr": "00189440", "dr": 1, "fPort": 2, "data": "qg==",
      "object": {"temperature": 21.5, "flags": [true, false]},
      "rxInfo": [{"gatewayId": "a", "rssi": -90, "snr": 2.5},
                 {"gatewayId": "b", "rssi": -36, "snr": 10.5}],
      "txInfo": {"frequency": 868100000,
        "modulation": {"lora": {"bandwidth": 125000, "spreadingFactor": 7}}}
    }"#;

    #[test]
    fn chirpstack_uplink() {
        let e = chirpstack(ChirpEvent::Up, "app", "0101010101010101", CS_UP.as_bytes()).unwrap();
        assert_eq!(e.ids.eui.as_deref(), Some("0101010101010101"));
        assert_eq!(e.ids.name.as_deref(), Some("Test device"));
        let Body::Uplink(u) = e.body else {
            panic!("not an uplink")
        };
        assert_eq!(u.f_port, Some(2));
        assert_eq!(u.f_cnt, Some(0), "pbjson leaves a zero out");
        assert_eq!(u.data, vec![0xaa]);
        assert_eq!((u.rssi, u.snr, u.gateways), (Some(-36.0), Some(10.5), 2));
        assert_eq!(u.frequency, Some(868_100_000));
        assert_eq!(u.spreading_factor, Some(7));
        let path = ["flags".to_owned(), "1".to_owned()];
        assert_eq!(
            pick(u.decoded.as_ref().unwrap(), &path),
            Some(&Json::Bool(false))
        );
    }

    #[test]
    fn ttn_uplink_and_down_events() {
        let up = r#"{"end_device_ids": {"device_id": "dev1",
            "application_ids": {"application_id": "app1"}, "dev_eui": "0004A30B001C0530"},
          "uplink_message": {"f_port": 15, "f_cnt": 2, "frm_payload": "vu8=",
            "decoded_payload": {"t": 1},
            "rx_metadata": [{"rssi": -35, "channel_rssi": -35, "snr": 5.2}],
            "settings": {"data_rate": {"lora": {"bandwidth": 125000, "spreading_factor": 7}},
              "frequency": "868300000"}}}"#;
        let e = ttn(TtnEvent::Up, "dev1", up.as_bytes()).unwrap();
        assert_eq!(e.ids.eui.as_deref(), Some("0004a30b001c0530"));
        assert_eq!(e.ids.application.as_deref(), Some("app1"));
        let Body::Uplink(u) = e.body else {
            panic!("not an uplink")
        };
        assert_eq!(
            (u.f_port, u.f_cnt, u.frequency),
            (Some(15), Some(2), Some(868_300_000))
        );
        assert_eq!(u.data, vec![0xbe, 0xef]);
        let failed = r#"{"downlink_failed": {"error": {"message_format": "too long"}}}"#;
        let e = ttn(TtnEvent::Failed, "dev1", failed.as_bytes()).unwrap();
        assert_eq!(
            e.body,
            Body::Down {
                state: DownState::Failed,
                error: Some("too long".into())
            }
        );
        assert_eq!(TtnEvent::from_name("down/nack"), Some(TtnEvent::Nack));
    }

    #[test]
    fn downlinks_as_the_servers_take_them() {
        let b = chirpstack_down(
            "0102030405060708",
            10,
            true,
            &DownPayload::Bytes(vec![1, 2]),
        );
        let j: Json = serde_json::from_slice(&b).unwrap();
        assert_eq!(j["devEui"], "0102030405060708");
        assert_eq!(j["fPort"], 10);
        assert_eq!(j["data"], "AQI=");
        let b = ttn_down(15, false, &DownPayload::Bytes(vec![0xbe, 0xef]));
        let j: Json = serde_json::from_slice(&b).unwrap();
        assert_eq!(j["downlinks"][0]["frm_payload"], "vu8=");
        assert_eq!(j["downlinks"][0]["f_port"], 15);
    }

    #[test]
    fn eui_forms_and_topic_levels() {
        assert_eq!(
            eui("01-02-03-04-05-06-07-AB").as_deref(),
            Some("01020304050607ab")
        );
        assert_eq!(eui("0102"), None);
        assert!(topic_level("app1@ttn"));
        assert!(!topic_level("a/b") && !topic_level("+") && !topic_level(""));
    }

    #[test]
    fn leaves_in_document_order() {
        let j: Json = serde_json::from_str(r#"{"a": 1, "b": {"c": [2, 3]}, "d": null}"#).unwrap();
        let got: Vec<String> = leaves(&j, 10)
            .into_iter()
            .map(|(p, _)| p.join("."))
            .collect();
        assert_eq!(got, ["a", "b.c.0", "b.c.1"]);
        assert_eq!(leaves(&j, 2).len(), 2);
    }
}
