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
    #[error("{0}: not hex")]
    Hex(&'static str),
    #[error("not protobuf: {0}")]
    Protobuf(String),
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
    /// The frame acknowledges the device's last confirmed downlink
    /// (Loriot's `ack`).
    pub acked: bool,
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
    /// The gateways that heard an uplink, told apart from it (Loriot
    /// `gw`): the radio fields of the device's last uplink of `f_cnt`.
    Radio {
        f_cnt: Option<u64>,
        rssi: Option<f64>,
        snr: Option<f64>,
        gateways: u64,
    },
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
                acked: false,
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
                acked: false,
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

/// Hz from a frequency in MHz (Helium, ThingPark write `868.1`).
fn mhz(j: &Json, path: &str) -> Option<u64> {
    let f = float(j, path)? * 1.0e6;
    (f > 0.0 && f < 1.0e10)
        .then(|| format!("{f:.0}").parse().ok())
        .flatten()
}

/// The spreading factor of a data rate's text (`SF9BW125`, `SF12 BW125
/// 4/5`).
fn sf_of(text: &str) -> Option<u64> {
    let (_, rest) = text.split_once("SF")?;
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

/// A Helium Console message (its MQTT integration, JSON schema of the
/// Console's integrations): an uplink, or `None` for a message the link
/// does not read (no `port`/`payload`: a downlink of ours on a shared
/// topic, an event of another kind).
pub fn helium(body: &[u8]) -> Option<Result<Event, EventError>> {
    let j = match object(body) {
        Ok(j) => j,
        Err(e) => return Some(Err(e)),
    };
    // our own downlink when the topics overlap
    if at(&j, "/payload_raw").is_some() {
        return None;
    }
    at(&j, "/port")?;
    let ids = Ids {
        eui: text(&j, "/dev_eui").and_then(|e| eui(&e)),
        device_id: text(&j, "/id"),
        name: text(&j, "/name"),
        application: text(&j, "/metadata/labels/0/organization_id"),
    };
    let (rssi, snr, gateways) = best(at(&j, "/hotspots"), None);
    let decoded = match text(&j, "/decoded/status").as_deref() {
        None | Some("success") => at(&j, "/decoded/payload").filter(|o| !o.is_null()),
        Some(_) => None,
    };
    let data = match bytes(&j, "/payload", "payload") {
        Ok(d) => d,
        Err(e) => return Some(Err(e)),
    };
    let body = Body::Uplink(Uplink {
        f_port: port(&j, "/port"),
        f_cnt: uint(&j, "/fcnt").or(Some(0)),
        data,
        decoded: decoded.cloned(),
        rssi,
        snr,
        gateways,
        dr: None,
        spreading_factor: text(&j, "/hotspots/0/spreading").and_then(|s| sf_of(&s)),
        frequency: mhz(&j, "/hotspots/0/frequency"),
        battery: None,
        acked: false,
    });
    Some(Ok(Event { ids, body }))
}

/// The body of a Helium Console downlink (`payload_raw`, `port`,
/// `confirmed`). The Console has no downlink codec: bytes only.
pub fn helium_down(f_port: u8, confirmed: bool, data: &[u8]) -> Vec<u8> {
    let mut m = Map::new();
    m.insert("payload_raw".into(), Json::from(B64.encode(data)));
    m.insert("port".into(), Json::from(f_port));
    m.insert("confirmed".into(), Json::from(confirmed));
    Json::Object(m).to_string().into_bytes()
}

wyrm_core::name_enum! {
    /// The ThingPark (Actility) messages the link reads: the one key of
    /// the JSON object.
    pub enum TpMessage as "ThingPark message" {
        Uplink => "DevEUI_uplink",
        DownlinkSent => "DevEUI_downlink_Sent",
        Join => "DevEUI_join",
    }
}

/// A ThingPark message (IoT Flow / ThingPark X JSON, the same over its
/// MQTT connector and HTTP); `None` for one the link does not read
/// (`DevEUI_location`, `DevEUI_notification`, our own `DevEUI_downlink`).
pub fn thingpark(body: &[u8]) -> Option<Result<Event, EventError>> {
    let j = match object(body) {
        Ok(j) => j,
        Err(e) => return Some(Err(e)),
    };
    let (kind, m) = j
        .as_object()?
        .iter()
        .find_map(|(k, v)| Some((TpMessage::from_name(k)?, v)))?;
    let ids = Ids {
        eui: text(m, "/DevEUI").and_then(|e| eui(&e)),
        device_id: None,
        name: text(m, "/CustomerData/name"),
        application: None,
    };
    let body = match kind {
        TpMessage::Uplink => {
            let data = match at(m, "/payload_hex").and_then(Json::as_str) {
                None | Some("") => Vec::new(),
                Some(h) => match wyrm_core::hex::decode(h) {
                    Some(d) => d,
                    None => return Some(Err(EventError::Hex("payload_hex"))),
                },
            };
            let gateways = uint(m, "/DevLrrCnt").unwrap_or_else(|| {
                let n = at(m, "/Lrrs/Lrr")
                    .and_then(Json::as_array)
                    .map_or(0, Vec::len);
                u64::try_from(n).unwrap_or(0)
            });
            Body::Uplink(Uplink {
                f_port: port(m, "/FPort"),
                f_cnt: uint(m, "/FCntUp").or(Some(0)),
                data,
                decoded: at(m, "/payload").filter(|o| o.is_object()).cloned(),
                rssi: float(m, "/LrrRSSI"),
                snr: float(m, "/LrrSNR"),
                gateways,
                dr: None,
                spreading_factor: uint(m, "/SpFact"),
                frequency: mhz(m, "/Frequency"),
                battery: float(m, "/points/batteryLevel/record"),
                acked: false,
            })
        }
        TpMessage::DownlinkSent => {
            if uint(m, "/DeliveryStatus") == Some(1) {
                Body::Down {
                    state: DownState::Sent,
                    error: None,
                }
            } else {
                let cause = text(m, "/DeliveryFailedCause1")
                    .unwrap_or_else(|| "downlink not delivered".to_owned());
                Body::Down {
                    state: DownState::Failed,
                    error: Some(format!("ThingPark: {cause}")),
                }
            }
        }
        TpMessage::Join => Body::Join,
    };
    Some(Ok(Event { ids, body }))
}

/// The body of a ThingPark `DevEUI_downlink`: `payload_hex`, or `payload`
/// (an object for the device's driver); `replace` flushes the queue first.
pub fn thingpark_down(
    eui: &str,
    f_port: u8,
    confirmed: bool,
    replace: bool,
    payload: &DownPayload,
) -> Vec<u8> {
    let mut d = Map::new();
    d.insert("DevEUI".into(), Json::from(eui.to_ascii_uppercase()));
    d.insert("FPort".into(), Json::from(f_port));
    match payload {
        DownPayload::Bytes(b) => {
            d.insert("payload_hex".into(), Json::from(wyrm_core::hex::encode(b)))
        }
        DownPayload::Object(o) => d.insert("payload".into(), Json::Object(o.clone())),
    };
    d.insert("Confirmed".into(), Json::from(u8::from(confirmed)));
    d.insert("FlushDownlinkQueue".into(), Json::from(u8::from(replace)));
    let mut m = Map::new();
    m.insert("DevEUI_downlink".into(), Json::Object(d));
    Json::Object(m).to_string().into_bytes()
}

wyrm_core::name_enum! {
    /// The Loriot application server frames the link reads (`cmd`).
    pub enum LoriotCmd as "Loriot command" {
        /// An uplink.
        Rx => "rx",
        /// The gateways that heard an uplink.
        Gw => "gw",
        /// The answer to a downlink of ours.
        Tx => "tx",
        /// A downlink sent to the device.
        Txd => "txd",
    }
}

/// The battery of LoRaWAN's DevStatusAns (Loriot's `bat`): 1–254 as %, 0
/// (external power) and 255 (unknown) as none.
fn dev_status_battery(b: u64) -> Option<f64> {
    let b = u8::try_from(b).ok().filter(|b| (1..=254).contains(b))?;
    let pct = f64::from(b) * 100.0 / 254.0;
    Some((pct * 10.0).round() / 10.0)
}

/// A Loriot application frame (WebSocket or its other outputs, JSON);
/// `None` for one the link does not read (`cq`, a cache answer).
pub fn loriot(body: &[u8]) -> Option<Result<Event, EventError>> {
    let j = match object(body) {
        Ok(j) => j,
        Err(e) => return Some(Err(e)),
    };
    let cmd = LoriotCmd::from_name(at(&j, "/cmd")?.as_str()?)?;
    let ids = Ids {
        eui: text(&j, "/EUI").and_then(|e| eui(&e)),
        device_id: None,
        name: text(&j, "/name"),
        application: None,
    };
    let body = match cmd {
        LoriotCmd::Rx => {
            // `data` when the server holds the AppSKey, `encdata` (still
            // encrypted) when it does not: those bytes are no payload
            let data = match at(&j, "/data").and_then(Json::as_str) {
                None | Some("") => Vec::new(),
                Some(h) => match wyrm_core::hex::decode(h) {
                    Some(d) => d,
                    None => return Some(Err(EventError::Hex("data"))),
                },
            };
            Body::Uplink(Uplink {
                f_port: port(&j, "/port"),
                f_cnt: uint(&j, "/fcnt").or(Some(0)),
                data,
                decoded: at(&j, "/decoded").filter(|o| !o.is_null()).cloned(),
                rssi: float(&j, "/rssi"),
                snr: float(&j, "/snr"),
                gateways: u64::from(at(&j, "/rssi").is_some()),
                dr: None,
                spreading_factor: text(&j, "/dr").and_then(|s| sf_of(&s)),
                frequency: uint(&j, "/freq"),
                battery: uint(&j, "/bat").and_then(dev_status_battery),
                acked: at(&j, "/ack").and_then(Json::as_bool) == Some(true),
            })
        }
        LoriotCmd::Gw => {
            let (rssi, snr, gateways) = best(at(&j, "/gws"), None);
            Body::Radio {
                f_cnt: uint(&j, "/fcnt"),
                rssi,
                snr,
                gateways,
            }
        }
        LoriotCmd::Tx => match text(&j, "/error") {
            Some(e) => Body::Down {
                state: DownState::Failed,
                error: Some(format!("Loriot: {e}")),
            },
            None => Body::Down {
                state: DownState::Queued,
                error: None,
            },
        },
        LoriotCmd::Txd => Body::Down {
            state: DownState::Sent,
            error: None,
        },
    };
    Some(Ok(Event { ids, body }))
}

/// A Loriot `tx` frame. The application server has no downlink codec:
/// bytes only.
pub fn loriot_down(eui: &str, f_port: u8, confirmed: bool, data: &[u8]) -> Vec<u8> {
    let mut m = Map::new();
    m.insert("cmd".into(), Json::from("tx"));
    m.insert("EUI".into(), Json::from(eui.to_ascii_uppercase()));
    m.insert("port".into(), Json::from(f_port));
    m.insert("confirmed".into(), Json::from(confirmed));
    m.insert("data".into(), Json::from(wyrm_core::hex::encode(data)));
    Json::Object(m).to_string().into_bytes()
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

/// A device as the network server's API lists it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LnsDevice {
    /// DevEUI, 16 lower-case hex digits (The Things Stack: when set).
    pub eui: Option<String>,
    /// The Things Stack's device id.
    pub device_id: Option<String>,
    pub name: Option<String>,
    pub description: Option<String>,
    /// ChirpStack's device profile (its name, else its id).
    pub profile: Option<String>,
    /// When the server last heard it (as the server wrote it).
    pub last_seen: Option<String>,
}

/// A device to create on ChirpStack.
#[derive(Debug, Clone, PartialEq)]
pub struct NewDevice {
    pub dev_eui: String,
    pub name: String,
    pub application: String,
    pub profile: String,
    pub description: String,
    /// The root key (LoRaWAN 1.0.x AppKey, 1.1 NwkKey), 32 hex digits.
    pub app_key: Option<String>,
}

/// The rows of `GET /api/devices` of ChirpStack's REST API, and its
/// `totalCount`.
pub fn chirpstack_devices(body: &[u8]) -> Result<(Vec<LnsDevice>, Option<u64>), EventError> {
    let j = object(body)?;
    let rows = at(&j, "/result").and_then(Json::as_array);
    let list = rows
        .into_iter()
        .flatten()
        .map(|d| LnsDevice {
            eui: text(d, "/devEui").and_then(|e| eui(&e)),
            device_id: None,
            name: text(d, "/name"),
            description: text(d, "/description"),
            profile: text(d, "/deviceProfileName").or_else(|| text(d, "/deviceProfileId")),
            last_seen: text(d, "/lastSeenAt"),
        })
        .collect();
    Ok((list, uint(&j, "/totalCount")))
}

/// The rows of `GET /api/v3/applications/<app>/devices` of The Things
/// Stack (the total comes in the `X-Total-Count` header).
pub fn ttn_devices(body: &[u8]) -> Result<(Vec<LnsDevice>, Option<u64>), EventError> {
    let j = object(body)?;
    let rows = at(&j, "/end_devices").and_then(Json::as_array);
    let list = rows
        .into_iter()
        .flatten()
        .map(|d| LnsDevice {
            eui: text(d, "/ids/dev_eui").and_then(|e| eui(&e)),
            device_id: text(d, "/ids/device_id"),
            name: text(d, "/name"),
            description: text(d, "/description"),
            profile: None,
            last_seen: None,
        })
        .collect();
    Ok((list, None))
}

/// The body of ChirpStack's `POST /api/devices`.
pub fn chirpstack_new_device(d: &NewDevice) -> Vec<u8> {
    let mut m = Map::new();
    m.insert("devEui".into(), Json::from(d.dev_eui.as_str()));
    m.insert("name".into(), Json::from(d.name.as_str()));
    m.insert("applicationId".into(), Json::from(d.application.as_str()));
    m.insert("deviceProfileId".into(), Json::from(d.profile.as_str()));
    m.insert("description".into(), Json::from(d.description.as_str()));
    let mut top = Map::new();
    top.insert("device".into(), Json::Object(m));
    Json::Object(top).to_string().into_bytes()
}

/// The body of ChirpStack's `POST /api/devices/<DevEUI>/keys`: the root
/// key as `nwkKey` (ChirpStack's name for the 1.0.x AppKey too).
pub fn chirpstack_keys(app_key: &str) -> Vec<u8> {
    let mut m = Map::new();
    m.insert("nwkKey".into(), Json::from(app_key));
    let mut top = Map::new();
    top.insert("deviceKeys".into(), Json::Object(m));
    Json::Object(top).to_string().into_bytes()
}

/// A `google.protobuf.Struct` as JSON (a whole number as an integer:
/// the Struct holds every number as a double).
pub fn struct_json(s: &crate::proto::Struct) -> Json {
    Json::Object(
        s.fields
            .iter()
            .map(|(k, v)| (k.clone(), pb_json(v)))
            .collect(),
    )
}

fn pb_json(v: &crate::proto::PbValue) -> Json {
    use crate::proto::Kind;
    match &v.kind {
        None | Some(Kind::Null(_)) => Json::Null,
        Some(Kind::Bool(b)) => Json::Bool(*b),
        Some(Kind::Str(s)) => Json::String(s.clone()),
        Some(Kind::Number(f)) => {
            if f.fract() == 0.0 && f.abs() < 9.0e15 {
                if let Ok(i) = format!("{f:.0}").parse::<i64>() {
                    return Json::from(i);
                }
            }
            serde_json::Number::from_f64(*f).map_or(Json::Null, Json::Number)
        }
        Some(Kind::Struct(s)) => struct_json(s),
        Some(Kind::List(l)) => Json::Array(l.values.iter().map(pb_json).collect()),
    }
}

/// A JSON object as a `google.protobuf.Struct`.
pub fn json_struct(o: &Map<String, Json>) -> crate::proto::Struct {
    crate::proto::Struct {
        fields: o.iter().map(|(k, v)| (k.clone(), json_pb(v))).collect(),
    }
}

fn json_pb(j: &Json) -> crate::proto::PbValue {
    use crate::proto::{Kind, ListValue};
    let kind = match j {
        Json::Null => Kind::Null(0),
        Json::Bool(b) => Kind::Bool(*b),
        Json::Number(n) => Kind::Number(n.as_f64().unwrap_or(0.0)),
        Json::String(s) => Kind::Str(s.clone()),
        Json::Array(a) => Kind::List(ListValue {
            values: a.iter().map(json_pb).collect(),
        }),
        Json::Object(o) => Kind::Struct(json_struct(o)),
    };
    crate::proto::PbValue { kind: Some(kind) }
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

    #[test]
    fn lns_device_lists() {
        let cs = br#"{"totalCount": 2, "result": [
          {"devEui": "0102030405060708", "name": "t1", "description": "",
           "deviceProfileId": "p-1", "deviceProfileName": "Class A", "lastSeenAt": "2026-12-17T08:00:00Z"},
          {"devEui": "zz", "name": "bad eui"}]}"#;
        let (list, total) = chirpstack_devices(cs).unwrap();
        assert_eq!(total, Some(2));
        assert_eq!(list[0].eui.as_deref(), Some("0102030405060708"));
        assert_eq!(list[0].profile.as_deref(), Some("Class A"));
        assert_eq!(list[0].description, None);
        assert_eq!(list[1].eui, None);
        let tts = br#"{"end_devices": [{"ids": {"device_id": "eui-70b3d57ed0000001",
          "application_ids": {"application_id": "app"}, "dev_eui": "70B3D57ED0000001"},
          "name": "Room 1"}]}"#;
        let (list, total) = ttn_devices(tts).unwrap();
        assert_eq!(total, None);
        assert_eq!(list[0].device_id.as_deref(), Some("eui-70b3d57ed0000001"));
        assert_eq!(list[0].eui.as_deref(), Some("70b3d57ed0000001"));
        assert_eq!(ttn_devices(b"{}").unwrap().0, vec![]);
        let d = NewDevice {
            dev_eui: "0102030405060708".into(),
            name: "n".into(),
            application: "a".into(),
            profile: "p".into(),
            description: String::new(),
            app_key: None,
        };
        let j: Json = serde_json::from_slice(&chirpstack_new_device(&d)).unwrap();
        assert_eq!(j.pointer("/device/deviceProfileId"), Some(&Json::from("p")));
        let j: Json = serde_json::from_slice(&chirpstack_keys("00")).unwrap();
        assert_eq!(j.pointer("/deviceKeys/nwkKey"), Some(&Json::from("00")));
    }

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

    /// The Helium Console's JSON schema example, with the `decoded` a
    /// function adds.
    #[test]
    fn helium_uplink() {
        let up = r#"{"app_eui": "13D2A8A0A3D9F9F4", "dev_eui": "AB10C64E6E1A8E27",
          "devaddr": "07000048", "fcnt": 2, "id": "3c822699-37fd-4df6-a84d-93037a450843",
          "name": "Test Device", "payload": "SGVsbG8sIHdvcmxkIQ==", "port": 1,
          "reported_at": 1598479391131,
          "decoded": {"payload": {"t": 21.5}, "status": "success"},
          "hotspots": [{"frequency": 904.7000122070312, "id": "11a", "name": "a",
            "reported_at": 1598479391131, "rssi": -114, "snr": -9.199999809265137,
            "spreading": "SF9BW125", "status": "success"},
            {"frequency": 904.7, "id": "11b", "name": "b", "rssi": -90, "snr": 3.5,
             "spreading": "SF9BW125", "status": "success"}],
          "metadata": {"labels": [{"id": "l1", "name": "x", "organization_id": "o1"}]}}"#;
        let e = helium(up.as_bytes()).unwrap().unwrap();
        assert_eq!(e.ids.eui.as_deref(), Some("ab10c64e6e1a8e27"));
        assert_eq!(
            e.ids.device_id.as_deref(),
            Some("3c822699-37fd-4df6-a84d-93037a450843")
        );
        let Body::Uplink(u) = e.body else {
            panic!("not an uplink")
        };
        assert_eq!(u.data, b"Hello, world!");
        assert_eq!((u.f_port, u.f_cnt), (Some(1), Some(2)));
        assert_eq!((u.rssi, u.snr, u.gateways), (Some(-90.0), Some(3.5), 2));
        assert_eq!(
            (u.spreading_factor, u.frequency),
            (Some(9), Some(904_700_012))
        );
        assert_eq!(u.decoded, Some(serde_json::json!({"t": 21.5})));
        assert!(
            helium(br#"{"payload_raw": "AQ==", "port": 1}"#).is_none(),
            "our downlink"
        );
        let failed = r#"{"port": 1, "payload": "", "decoded": {"status": "error", "payload": {}}}"#;
        let Some(Ok(Event {
            body: Body::Uplink(u),
            ..
        })) = helium(failed.as_bytes())
        else {
            panic!("an uplink")
        };
        assert_eq!(u.decoded, None, "a codec that failed decodes nothing");
        let j: Json = serde_json::from_slice(&helium_down(2, true, &[1, 2])).unwrap();
        assert_eq!(
            j,
            serde_json::json!({"payload_raw": "AQI=", "port": 2, "confirmed": true})
        );
    }

    /// ThingPark's documented `DevEUI_uplink` fields and its downlink.
    #[test]
    fn thingpark_messages() {
        let up = r#"{"DevEUI_uplink": {"Time": "2026-12-17T10:00:00.000+01:00",
          "DevEUI": "000000000F1D8693", "FPort": 2, "FCntUp": 7011, "ADRbit": 1,
          "MType": 4, "FCntDn": 11, "payload_hex": "0102", "mic_hex": "e7214986",
          "Lrcid": "00000201", "LrrRSSI": -60.0, "LrrSNR": 9.5, "SpFact": 7,
          "SubBand": "G1", "Channel": "LC2", "DevLrrCnt": 2, "Lrrid": "08040059",
          "Late": 0, "Frequency": 868.3,
          "Lrrs": {"Lrr": [{"Lrrid": "08040059", "Chain": 0, "LrrRSSI": -60.0, "LrrSNR": 9.5}]},
          "CustomerData": {"alr": {"pro": "LORA/Generic", "ver": "1"}, "name": "Meter 1"},
          "payload": {"batteryVoltage": 3.6},
          "points": {"batteryLevel": {"unitId": "%", "record": 88}}}}"#;
        let e = thingpark(up.as_bytes()).unwrap().unwrap();
        assert_eq!(e.ids.eui.as_deref(), Some("000000000f1d8693"));
        assert_eq!(e.ids.name.as_deref(), Some("Meter 1"));
        let Body::Uplink(u) = e.body else {
            panic!("not an uplink")
        };
        assert_eq!(
            (u.f_port, u.f_cnt, u.data.clone()),
            (Some(2), Some(7011), vec![1, 2])
        );
        assert_eq!((u.rssi, u.snr, u.gateways), (Some(-60.0), Some(9.5), 2));
        assert_eq!(
            (u.spreading_factor, u.frequency),
            (Some(7), Some(868_300_000))
        );
        assert_eq!(u.battery, Some(88.0));
        let sent = br#"{"DevEUI_downlink_Sent": {"DevEUI": "000000000F1D8693", "FPort": 1,
          "DeliveryStatus": 0, "DeliveryFailedCause1": "A1"}}"#;
        let e = thingpark(sent).unwrap().unwrap();
        assert_eq!(
            e.body,
            Body::Down {
                state: DownState::Failed,
                error: Some("ThingPark: A1".into())
            }
        );
        assert!(thingpark(br#"{"DevEUI_location": {}}"#).is_none());
        let b = thingpark_down(
            "000000000f1d8693",
            1,
            true,
            true,
            &DownPayload::Bytes(vec![0xab]),
        );
        let j: Json = serde_json::from_slice(&b).unwrap();
        assert_eq!(
            j,
            serde_json::json!({"DevEUI_downlink": {"DevEUI": "000000000F1D8693", "FPort": 1,
              "payload_hex": "ab", "Confirmed": 1, "FlushDownlinkQueue": 1}})
        );
    }

    /// Loriot's application frames: `rx` (extended verbosity), `gw`, the
    /// answers to `tx`, `txd`.
    #[test]
    fn loriot_frames() {
        let rx = r#"{"cmd": "rx", "seqno": 1, "EUI": "BE7A000000000123", "ts": 1470850675433,
          "ack": true, "bat": 127, "fcnt": 3, "port": 1, "offline": false,
          "data": "0a0b", "freq": 868500000, "dr": "SF12 BW125 4/5", "rssi": -130,
          "snr": -11.2, "toa": 1155}"#;
        let e = loriot(rx.as_bytes()).unwrap().unwrap();
        assert_eq!(e.ids.eui.as_deref(), Some("be7a000000000123"));
        let Body::Uplink(u) = e.body else {
            panic!("not an uplink")
        };
        assert_eq!(
            (u.f_port, u.f_cnt, u.data.clone()),
            (Some(1), Some(3), vec![10, 11])
        );
        assert_eq!((u.rssi, u.snr), (Some(-130.0), Some(-11.2)));
        assert_eq!(
            (u.spreading_factor, u.frequency),
            (Some(12), Some(868_500_000))
        );
        assert_eq!(u.battery, Some(50.0));
        assert!(u.acked);
        let gw = r#"{"cmd": "gw", "EUI": "BE7A000000000123", "fcnt": 3,
          "gws": [{"rssi": -120, "snr": -5, "gweui": "a"}, {"rssi": -100, "snr": 2, "gweui": "b"}]}"#;
        let e = loriot(gw.as_bytes()).unwrap().unwrap();
        assert_eq!(
            e.body,
            Body::Radio {
                f_cnt: Some(3),
                rssi: Some(-100.0),
                snr: Some(2.0),
                gateways: 2
            }
        );
        let err = br#"{"cmd": "tx", "EUI": "BE7A000000000123", "error": "Queue full"}"#;
        assert_eq!(
            loriot(err).unwrap().unwrap().body,
            Body::Down {
                state: DownState::Failed,
                error: Some("Loriot: Queue full".into())
            }
        );
        assert!(loriot(br#"{"cmd": "cq"}"#).is_none());
        assert!(matches!(
            loriot(br#"{"cmd": "rx", "data": "zz"}"#),
            Some(Err(EventError::Hex(_)))
        ));
        let j: Json =
            serde_json::from_slice(&loriot_down("be7a000000000123", 1, false, &[0xa])).unwrap();
        assert_eq!(
            j,
            serde_json::json!({"cmd": "tx", "EUI": "BE7A000000000123", "port": 1,
              "confirmed": false, "data": "0a"})
        );
    }
}
