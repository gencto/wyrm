//! ChirpStack v4's MQTT integration with `marshaler = "protobuf"`: the
//! subset of `integration.proto` (with `gw.proto` and
//! `google/protobuf/struct.proto`; ChirpStack's `api/proto`, MIT) the link
//! reads and writes, hand-written for prost so the build needs no `protoc`.
//! Fields left out are skipped by the decoder; tags are those of the
//! `.proto` files, checked by the test vectors made from them.

use crate::decode::{
    self, Body, ChirpEvent, DownPayload, DownState, Event, EventError, Ids, Uplink,
};
use prost::Message;
use std::collections::BTreeMap;

#[derive(Clone, PartialEq, prost::Message)]
pub struct DeviceInfo {
    #[prost(string, tag = "3")]
    pub application_id: String,
    #[prost(string, tag = "7")]
    pub device_name: String,
    #[prost(string, tag = "8")]
    pub dev_eui: String,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct UplinkEvent {
    #[prost(message, optional, tag = "3")]
    pub device_info: Option<DeviceInfo>,
    #[prost(uint32, tag = "6")]
    pub dr: u32,
    #[prost(uint32, tag = "7")]
    pub f_cnt: u32,
    #[prost(uint32, tag = "8")]
    pub f_port: u32,
    #[prost(bytes = "vec", tag = "10")]
    pub data: Vec<u8>,
    #[prost(message, optional, tag = "11")]
    pub object: Option<Struct>,
    #[prost(message, repeated, tag = "12")]
    pub rx_info: Vec<UplinkRxInfo>,
    #[prost(message, optional, tag = "13")]
    pub tx_info: Option<UplinkTxInfo>,
}

/// `gw.UplinkRxInfo`.
#[derive(Clone, PartialEq, prost::Message)]
pub struct UplinkRxInfo {
    #[prost(int32, tag = "6")]
    pub rssi: i32,
    #[prost(float, tag = "7")]
    pub snr: f32,
}

/// `gw.UplinkTxInfo`.
#[derive(Clone, PartialEq, prost::Message)]
pub struct UplinkTxInfo {
    #[prost(uint32, tag = "1")]
    pub frequency: u32,
    #[prost(message, optional, tag = "2")]
    pub modulation: Option<Modulation>,
}

/// `gw.Modulation`: its `oneof parameters` read as the one LoRa field.
#[derive(Clone, PartialEq, prost::Message)]
pub struct Modulation {
    #[prost(message, optional, tag = "3")]
    pub lora: Option<LoraModulationInfo>,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct LoraModulationInfo {
    #[prost(uint32, tag = "2")]
    pub spreading_factor: u32,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct JoinEvent {
    #[prost(message, optional, tag = "3")]
    pub device_info: Option<DeviceInfo>,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct AckEvent {
    #[prost(message, optional, tag = "3")]
    pub device_info: Option<DeviceInfo>,
    #[prost(bool, tag = "5")]
    pub acknowledged: bool,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct TxAckEvent {
    #[prost(message, optional, tag = "3")]
    pub device_info: Option<DeviceInfo>,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct LogEvent {
    #[prost(message, optional, tag = "2")]
    pub device_info: Option<DeviceInfo>,
    /// `LogLevel`: INFO 0, WARNING 1, ERROR 2.
    #[prost(int32, tag = "3")]
    pub level: i32,
    #[prost(int32, tag = "4")]
    pub code: i32,
    #[prost(string, tag = "5")]
    pub description: String,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct StatusEvent {
    #[prost(message, optional, tag = "3")]
    pub device_info: Option<DeviceInfo>,
    #[prost(int32, tag = "5")]
    pub margin: i32,
    #[prost(bool, tag = "6")]
    pub external_power_source: bool,
    #[prost(bool, tag = "7")]
    pub battery_level_unavailable: bool,
    #[prost(float, tag = "8")]
    pub battery_level: f32,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct DownlinkCommand {
    #[prost(string, tag = "1")]
    pub id: String,
    #[prost(string, tag = "2")]
    pub dev_eui: String,
    #[prost(bool, tag = "3")]
    pub confirmed: bool,
    #[prost(uint32, tag = "4")]
    pub f_port: u32,
    #[prost(bytes = "vec", tag = "5")]
    pub data: Vec<u8>,
    #[prost(message, optional, tag = "6")]
    pub object: Option<Struct>,
}

/// `google.protobuf.Struct`.
#[derive(Clone, PartialEq, prost::Message)]
pub struct Struct {
    #[prost(btree_map = "string, message", tag = "1")]
    pub fields: BTreeMap<String, PbValue>,
}

/// `google.protobuf.Value`.
#[derive(Clone, PartialEq, prost::Message)]
pub struct PbValue {
    #[prost(oneof = "Kind", tags = "1, 2, 3, 4, 5, 6")]
    pub kind: Option<Kind>,
}

#[derive(Clone, PartialEq, prost::Oneof)]
pub enum Kind {
    /// `NullValue` (its one value, 0).
    #[prost(int32, tag = "1")]
    Null(i32),
    #[prost(double, tag = "2")]
    Number(f64),
    #[prost(string, tag = "3")]
    Str(String),
    #[prost(bool, tag = "4")]
    Bool(bool),
    #[prost(message, tag = "5")]
    Struct(Struct),
    #[prost(message, tag = "6")]
    List(ListValue),
}

/// `google.protobuf.ListValue`.
#[derive(Clone, PartialEq, prost::Message)]
pub struct ListValue {
    #[prost(message, repeated, tag = "1")]
    pub values: Vec<PbValue>,
}

wyrm_core::name_enum! {
    /// `integration.LogCode`, in the order of its numbers (0 to 11).
    pub enum LogCode as "ChirpStack log code" {
        Unknown => "UNKNOWN",
        DownlinkPayloadSize => "DOWNLINK_PAYLOAD_SIZE",
        UplinkCodec => "UPLINK_CODEC",
        DownlinkCodec => "DOWNLINK_CODEC",
        Otaa => "OTAA",
        UplinkFCntReset => "UPLINK_F_CNT_RESET",
        UplinkMic => "UPLINK_MIC",
        UplinkFCntRetransmission => "UPLINK_F_CNT_RETRANSMISSION",
        DownlinkGateway => "DOWNLINK_GATEWAY",
        RelayNewEndDevice => "RELAY_NEW_END_DEVICE",
        FCntDown => "F_CNT_DOWN",
        Expired => "EXPIRED",
    }
}

fn ids(info: Option<&DeviceInfo>, topic_app: &str, topic_eui: &str) -> Ids {
    let nonempty = |s: &str| (!s.is_empty()).then(|| s.to_owned());
    Ids {
        eui: decode::eui(topic_eui).or_else(|| info.and_then(|i| decode::eui(&i.dev_eui))),
        device_id: None,
        name: info.and_then(|i| nonempty(&i.device_name)),
        application: info
            .and_then(|i| nonempty(&i.application_id))
            .or_else(|| Some(topic_app.to_owned())),
    }
}

fn read<M: Message + Default>(body: &[u8]) -> Result<M, EventError> {
    M::decode(body).map_err(|e| EventError::Protobuf(e.to_string()))
}

/// A ChirpStack message in protobuf; `None` for a log below warning.
pub fn chirpstack(
    kind: ChirpEvent,
    topic_app: &str,
    topic_eui: &str,
    body: &[u8],
) -> Option<Result<Event, EventError>> {
    let ev = match kind {
        ChirpEvent::Up => read::<UplinkEvent>(body).map(|u| {
            let best = u
                .rx_info
                .iter()
                .max_by_key(|r| r.rssi)
                .map(|r| (f64::from(r.rssi), f64::from(r.snr)));
            let tx = u.tx_info.as_ref();
            let sf = tx
                .and_then(|t| t.modulation.as_ref())
                .and_then(|m| m.lora.as_ref())
                .map(|l| u64::from(l.spreading_factor));
            Event {
                ids: ids(u.device_info.as_ref(), topic_app, topic_eui),
                body: Body::Uplink(Uplink {
                    f_port: (u.f_port != 0)
                        .then(|| u8::try_from(u.f_port).ok())
                        .flatten(),
                    f_cnt: Some(u.f_cnt.into()),
                    data: u.data,
                    decoded: u.object.as_ref().map(decode::struct_json),
                    rssi: best.map(|b| b.0),
                    snr: best.map(|b| b.1),
                    gateways: u64::try_from(u.rx_info.len()).unwrap_or(u64::MAX),
                    dr: Some(u.dr.into()),
                    spreading_factor: sf,
                    frequency: tx.map(|t| u64::from(t.frequency)).filter(|f| *f > 0),
                    battery: None,
                    acked: false,
                }),
            }
        }),
        ChirpEvent::Status => read::<StatusEvent>(body).map(|s| {
            let battery = (!s.battery_level_unavailable && !s.external_power_source)
                .then_some(f64::from(s.battery_level));
            Event {
                ids: ids(s.device_info.as_ref(), topic_app, topic_eui),
                body: Body::Status {
                    battery,
                    margin: Some(s.margin.into()),
                },
            }
        }),
        ChirpEvent::Join => read::<JoinEvent>(body).map(|j| Event {
            ids: ids(j.device_info.as_ref(), topic_app, topic_eui),
            body: Body::Join,
        }),
        ChirpEvent::TxAck => read::<TxAckEvent>(body).map(|t| Event {
            ids: ids(t.device_info.as_ref(), topic_app, topic_eui),
            body: Body::Down {
                state: DownState::Sent,
                error: None,
            },
        }),
        ChirpEvent::Ack => read::<AckEvent>(body).map(|a| Event {
            ids: ids(a.device_info.as_ref(), topic_app, topic_eui),
            body: Body::Down {
                state: if a.acknowledged {
                    DownState::Acknowledged
                } else {
                    DownState::NotAcknowledged
                },
                error: None,
            },
        }),
        ChirpEvent::Log => {
            let l = match read::<LogEvent>(body) {
                Ok(l) => l,
                Err(e) => return Some(Err(e)),
            };
            let level = match l.level {
                1 => "WARNING",
                2 => "ERROR",
                _ => return None,
            };
            let code = usize::try_from(l.code)
                .ok()
                .and_then(|i| LogCode::ALL.get(i))
                .map_or("UNKNOWN", |c| c.name());
            Ok(Event {
                ids: ids(l.device_info.as_ref(), topic_app, topic_eui),
                body: Body::Log {
                    downlink: code.starts_with("DOWNLINK"),
                    text: format!("{level} {code}: {}", l.description),
                },
            })
        }
    };
    Some(ev)
}

/// The body of a ChirpStack `command/down` in protobuf.
pub fn chirpstack_down(eui: &str, f_port: u8, confirmed: bool, payload: &DownPayload) -> Vec<u8> {
    let (data, object) = match payload {
        DownPayload::Bytes(b) => (b.clone(), None),
        DownPayload::Object(o) => (Vec::new(), Some(decode::json_struct(o))),
    };
    DownlinkCommand {
        id: String::new(),
        dev_eui: eui.to_owned(),
        confirmed,
        f_port: f_port.into(),
        data,
        object,
    }
    .encode_to_vec()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic, reason = "test code")]
    use super::*;

    /// Made by `integration_pb2` of ChirpStack's `api/proto` (python
    /// `protobuf`, `grpcio-tools` protoc): an uplink with tags, a decoded
    /// object (numbers, list, text, a null in a nested object), two
    /// gateways (one with metadata), the time and a LoRa modulation.
    const UP: &str = "0a2433616337653363342d343430312d346238642d393338362d61356339303266393230326412060880e2cfaa061a501a2431376338326539362d626530332d346633382d616566332d6638336434383538326439373a0b54657374206465766963654210303130313031303130313031303130314a090a047369746512016130053807400252030866375a530a180a0b74656d706572617475726512091100000000008035400a130a05666c616773120a32080a0220010a0220000a150a066e6573746564120b2a090a070a016e120208000a0b0a046e616d6512031a017862220a103030313663303031663135336131346330a6ffffffffffffffff013d0000204062330a103030313663303031663135336131346430dcffffffffffffffff013d000028417a0f0a06726567696f6e120565753836386a1008a0cff89d0312081a0608c8d0071007";

    fn hex(h: &str) -> Vec<u8> {
        wyrm_core::hex::decode(h).unwrap()
    }

    fn one(kind: ChirpEvent, h: &str) -> Event {
        chirpstack(kind, "app", "0101010101010101", &hex(h))
            .unwrap()
            .unwrap()
    }

    #[test]
    fn uplink_of_the_official_proto() {
        let e = one(ChirpEvent::Up, UP);
        assert_eq!(e.ids.eui.as_deref(), Some("0101010101010101"));
        assert_eq!(e.ids.name.as_deref(), Some("Test device"));
        assert_eq!(
            e.ids.application.as_deref(),
            Some("17c82e96-be03-4f38-aef3-f83d48582d97")
        );
        let Body::Uplink(u) = e.body else {
            panic!("not an uplink")
        };
        assert_eq!((u.f_port, u.f_cnt, u.dr), (Some(2), Some(7), Some(5)));
        assert_eq!(u.data, vec![0x08, 0x66, 0x37]);
        assert_eq!((u.rssi, u.snr, u.gateways), (Some(-36.0), Some(10.5), 2));
        assert_eq!(
            (u.frequency, u.spreading_factor),
            (Some(868_100_000), Some(7))
        );
        assert_eq!(
            u.decoded,
            Some(
                serde_json::json!({"temperature": 21.5, "flags": [true, false],
                "name": "x", "nested": {"n": null}})
            )
        );
    }

    #[test]
    fn other_events_of_the_official_proto() {
        let s = one(
            ChirpEvent::Status,
            "1a124210303130313031303130313031303130312809450000af42",
        );
        assert_eq!(
            s.body,
            Body::Status {
                battery: Some(87.5),
                margin: Some(9)
            }
        );
        let a = one(
            ChirpEvent::Ack,
            "1a1242103031303130313031303130313031303128013003",
        );
        assert_eq!(
            a.body,
            Body::Down {
                state: DownState::Acknowledged,
                error: None
            }
        );
        let t = one(
            ChirpEvent::TxAck,
            "080c1a124210303130313031303130313031303130312803",
        );
        assert!(matches!(
            t.body,
            Body::Down {
                state: DownState::Sent,
                ..
            }
        ));
        let l = one(
            ChirpEvent::Log,
            "1212421030313031303130313031303130313031180220012a08746f6f206c6f6e6732060a0178120179",
        );
        assert_eq!(
            l.body,
            Body::Log {
                text: "ERROR DOWNLINK_PAYLOAD_SIZE: too long".into(),
                downlink: true
            }
        );
        assert!(
            chirpstack(ChirpEvent::Log, "a", "", &hex("2002")).is_none(),
            "INFO"
        );
        let j = one(
            ChirpEvent::Join,
            "1a1242103031303130313031303130313031303122083031303230333034",
        );
        assert_eq!(j.body, Body::Join);
        assert!(matches!(
            chirpstack(ChirpEvent::Up, "a", "", b"\xff\xff"),
            Some(Err(EventError::Protobuf(_)))
        ));
    }

    #[test]
    fn downlinks_as_the_official_proto_writes_them() {
        let b = chirpstack_down(
            "0102030405060708",
            10,
            true,
            &DownPayload::Bytes(vec![1, 2]),
        );
        assert_eq!(
            wyrm_core::hex::encode(&b),
            "1210303130323033303430353036303730381801200a2a020102"
        );
        let serde_json::Value::Object(o) = serde_json::json!({"interval": 600}) else {
            panic!("an object")
        };
        let b = chirpstack_down("0102030405060708", 11, false, &DownPayload::Object(o));
        assert_eq!(
            wyrm_core::hex::encode(&b),
            "121030313032303330343035303630373038200b32170a150a08696e74657276616c1209110000000000c08240"
        );
    }
}
