//! A network server's MQTT integration for tests and demos: an MQTT broker
//! (rumqttd, in its own thread) and the server's side of the integration
//! on it. It publishes uplinks and other events as ChirpStack v4 or The
//! Things Stack v3 write them, takes the downlinks the link sends, and
//! answers them with the server's downlink events (sent, acknowledged)
//! while [`Sim::set_acks`] is on.

use base64::Engine;
use rumqttc::{AsyncClient, Event, MqttOptions, Packet, QoS};
use serde_json::{json, Value as Json};
use std::collections::HashMap;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{broadcast, mpsc};

const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::STANDARD;

/// Which server the simulator plays.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Flavor {
    /// ChirpStack v4 with the default topic prefix `application`.
    ChirpStack { application: String },
    /// The Things Stack v3; `user` is `<application id>@<tenant id>`.
    Ttn { user: String },
    /// The Helium Console's MQTT integration with its default topics
    /// (`helium/<device id>/rx`, `…/tx`).
    Helium,
    /// ThingPark IoT Flow's MQTT connector with its default topics
    /// (`mqtt/things/<DevEUI>/uplink`, `…/downlink`).
    ThingPark,
    /// A Loriot application server's WebSocket on `/app`; the password of
    /// `auth` is the token.
    Loriot,
}

/// One simulated end device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    /// DevEUI, 16 lower-case hex digits.
    pub eui: String,
    /// The device id on The Things Stack.
    pub id: String,
    pub name: String,
}

impl Device {
    pub fn new(eui: &str, id: &str, name: &str) -> Device {
        Device {
            eui: eui.to_owned(),
            id: id.to_owned(),
            name: name.to_owned(),
        }
    }
}

/// A downlink the link sent.
#[derive(Debug, Clone, PartialEq)]
pub struct Downlink {
    pub topic: String,
    pub f_port: u64,
    pub data: Vec<u8>,
    pub object: Option<Json>,
    pub confirmed: bool,
}

/// One uplink to publish.
#[derive(Debug, Clone, PartialEq)]
pub struct Up {
    pub f_port: u8,
    pub f_cnt: u64,
    pub data: Vec<u8>,
    pub decoded: Option<Json>,
    pub rssi: f64,
    pub snr: f64,
}

/// How the server's side publishes.
#[derive(Clone)]
enum Pub {
    Mqtt(AsyncClient),
    /// Every open WebSocket.
    Ws(broadcast::Sender<String>),
}

/// The broker and the server's side of the integration.
pub struct Sim {
    port: u16,
    flavor: Flavor,
    out: Pub,
    downlinks: Arc<Mutex<Vec<Downlink>>>,
    acks: Arc<AtomicBool>,
    /// ChirpStack's `marshaler = "protobuf"`.
    protobuf: Arc<AtomicBool>,
}

fn free_port() -> io::Result<u16> {
    std::net::TcpListener::bind("127.0.0.1:0")?
        .local_addr()
        .map(|a| a.port())
}

/// rumqttd on 127.0.0.1 in its own thread (it has no stop API: it ends
/// with the process). With `auth`, only that user and password connect.
pub fn broker(auth: Option<(&str, &str)>) -> io::Result<u16> {
    let port = free_port()?;
    let connections = rumqttd::ConnectionSettings {
        connection_timeout_ms: 5000,
        max_payload_size: 256 * 1024,
        max_inflight_count: 100,
        auth: auth.map(|(u, p)| HashMap::from([(u.to_owned(), p.to_owned())])),
        external_auth: None,
        dynamic_filters: true,
    };
    let listen = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let server = rumqttd::ServerSettings {
        name: "v4".into(),
        listen,
        tls: None,
        next_connection_delay_ms: 1,
        connections,
    };
    let config = rumqttd::Config {
        router: rumqttd::RouterConfig {
            max_connections: 100,
            max_outgoing_packet_count: 200,
            max_segment_size: 1 << 20,
            max_segment_count: 10,
            ..Default::default()
        },
        v4: Some(HashMap::from([("1".to_owned(), server)])),
        ..Default::default()
    };
    std::thread::spawn(move || {
        let mut broker = rumqttd::Broker::new(config);
        if let Err(e) = broker.start() {
            tracing::warn!(error = %e, "lorawan sim: the broker stopped");
        }
    });
    for _ in 0..250 {
        if std::net::TcpStream::connect(listen).is_ok() {
            return Ok(port);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Err(io::Error::new(
        io::ErrorKind::TimedOut,
        format!("the broker did not start on {port}"),
    ))
}

impl Sim {
    /// Start a broker and the server's side on it.
    pub async fn start(flavor: Flavor, auth: Option<(&str, &str)>) -> io::Result<Sim> {
        if flavor == Flavor::Loriot {
            return Sim::loriot(auth.map(|(_, token)| token.to_owned())).await;
        }
        let port = broker(auth)?;
        Sim::on(port, flavor, auth).await
    }

    /// The server's side on a broker that runs already.
    pub async fn on(port: u16, flavor: Flavor, auth: Option<(&str, &str)>) -> io::Result<Sim> {
        let mut o = MqttOptions::new(format!("lorawan-sim-{port}"), "127.0.0.1", port);
        o.set_max_packet_size(256 * 1024, 256 * 1024);
        if let Some((u, p)) = auth {
            o.set_credentials(u, p);
        }
        let (client, mut el) = AsyncClient::new(o, 64);
        let down = match &flavor {
            Flavor::ChirpStack { application } => {
                format!("application/{application}/device/+/command/down")
            }
            Flavor::Ttn { user } => format!("v3/{user}/devices/+/down/#"),
            Flavor::Helium => "helium/+/tx".to_owned(),
            Flavor::ThingPark => "mqtt/things/+/downlink".to_owned(),
            Flavor::Loriot => {
                return Err(io::Error::other(
                    "Loriot runs on its own server: Sim::start",
                ))
            }
        };
        client
            .subscribe(down, QoS::AtLeastOnce)
            .await
            .map_err(io::Error::other)?;
        let downlinks = Arc::new(Mutex::new(Vec::new()));
        let acks = Arc::new(AtomicBool::new(true));
        let protobuf = Arc::new(AtomicBool::new(false));
        let (ready_tx, mut ready) = mpsc::channel(1);
        let (answer_tx, mut answers) = mpsc::unbounded_channel::<(String, Downlink)>();
        let seen = downlinks.clone();
        tokio::spawn(async move {
            loop {
                match el.poll().await {
                    Ok(Event::Incoming(Packet::SubAck(_))) => {
                        let _ready = ready_tx.try_send(());
                    }
                    Ok(Event::Incoming(Packet::Publish(p))) => {
                        if let Some(d) = read_downlink(&p.topic, &p.payload) {
                            seen.lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .push(d.clone());
                            let _queued = answer_tx.send((p.topic.clone(), d));
                        }
                    }
                    Ok(_) => {}
                    Err(_) => tokio::time::sleep(Duration::from_millis(50)).await,
                }
            }
        });
        tokio::time::timeout(Duration::from_secs(10), ready.recv())
            .await
            .map_err(|e| io::Error::new(io::ErrorKind::TimedOut, e))?;
        let sim = Sim {
            port,
            flavor,
            out: Pub::Mqtt(client.clone()),
            downlinks,
            acks,
            protobuf,
        };
        // the server's answers to downlinks
        let (flavor, acks, pb) = (sim.flavor.clone(), sim.acks.clone(), sim.protobuf.clone());
        tokio::spawn(async move {
            while let Some((topic, d)) = answers.recv().await {
                if !acks.load(Ordering::Relaxed) {
                    continue;
                }
                for (topic, body) in answers_to(&flavor, &topic, &d, pb.load(Ordering::Relaxed)) {
                    if client
                        .publish(topic, QoS::AtLeastOnce, false, body)
                        .await
                        .is_err()
                    {
                        return;
                    }
                }
            }
        });
        Ok(sim)
    }

    /// A Loriot server: a WebSocket listener on 127.0.0.1; a client that
    /// does not give `token` (when there is one) is refused with 401.
    async fn loriot(token: Option<String>) -> io::Result<Sim> {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let port = listener.local_addr()?.port();
        let (tx, _) = broadcast::channel::<String>(256);
        let downlinks = Arc::new(Mutex::new(Vec::new()));
        let acks = Arc::new(AtomicBool::new(true));
        let (frames, seen, on) = (tx.clone(), downlinks.clone(), acks.clone());
        tokio::spawn(async move {
            while let Ok((tcp, _)) = listener.accept().await {
                let (frames, seen, on, token) =
                    (frames.clone(), seen.clone(), on.clone(), token.clone());
                tokio::spawn(loriot_client(tcp, frames, seen, on, token));
            }
        });
        Ok(Sim {
            port,
            flavor: Flavor::Loriot,
            out: Pub::Ws(tx),
            downlinks,
            acks,
            protobuf: Arc::new(AtomicBool::new(false)),
        })
    }

    /// WebSocket clients of a Loriot simulator now.
    pub fn clients(&self) -> usize {
        match &self.out {
            Pub::Ws(tx) => tx.receiver_count(),
            Pub::Mqtt(_) => 0,
        }
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// Answer downlinks with the server's events (on by default).
    /// ChirpStack: publish (and read) protobuf instead of JSON.
    pub fn set_protobuf(&self, on: bool) {
        self.protobuf.store(on, Ordering::Relaxed);
    }

    pub fn set_acks(&self, on: bool) {
        self.acks.store(on, Ordering::Relaxed);
    }

    /// The downlinks the link sent, in order.
    pub fn downlinks(&self) -> Vec<Downlink> {
        self.downlinks
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// The topic of an event of `d`: a ChirpStack event name, or what
    /// follows the device id on The Things Stack.
    pub fn topic(&self, d: &Device, event: &str) -> String {
        match &self.flavor {
            Flavor::ChirpStack { application } => {
                format!("application/{application}/device/{}/event/{event}", d.eui)
            }
            Flavor::Ttn { user } => format!("v3/{user}/devices/{}/{event}", d.id),
            Flavor::Helium => format!("helium/{}/rx", d.id),
            Flavor::ThingPark => format!("mqtt/things/{}/uplink", d.eui.to_ascii_uppercase()),
            Flavor::Loriot => String::new(),
        }
    }

    /// Publish `body` on `topic` as it is.
    pub async fn raw(&self, topic: &str, body: &[u8]) -> io::Result<()> {
        match &self.out {
            Pub::Mqtt(c) => c
                .publish(topic, QoS::AtLeastOnce, false, body.to_vec())
                .await
                .map_err(io::Error::other),
            Pub::Ws(tx) => {
                // no client is no error: nothing is retained
                let _clients = tx.send(String::from_utf8_lossy(body).into_owned());
                Ok(())
            }
        }
    }

    /// An uplink of `d`.
    pub async fn uplink(&self, d: &Device, up: &Up) -> io::Result<()> {
        if let (Flavor::ChirpStack { application }, true) =
            (&self.flavor, self.protobuf.load(Ordering::Relaxed))
        {
            let body = chirpstack_proto_up(application, d, up);
            return self.raw(&self.topic(d, "up"), &body).await;
        }
        let body = match &self.flavor {
            Flavor::ChirpStack { application } => json!({
                "deduplicationId": "00000000-0000-0000-0000-000000000000",
                "deviceInfo": {"applicationId": application, "deviceName": d.name, "devEui": d.eui},
                "dr": 5,
                "fPort": up.f_port,
                "fCnt": up.f_cnt,
                "data": B64.encode(&up.data),
                "object": up.decoded,
                "rxInfo": [
                    {"gatewayId": "0016c001f153a14c", "rssi": up.rssi, "snr": up.snr},
                    {"gatewayId": "0016c001f153a14d", "rssi": up.rssi - 20.0, "snr": up.snr - 5.0}
                ],
                "txInfo": {"frequency": 868_100_000,
                           "modulation": {"lora": {"bandwidth": 125_000, "spreadingFactor": 7}}}
            }),
            Flavor::Ttn { user } => json!({
                "end_device_ids": {"device_id": d.id, "dev_eui": d.eui.to_ascii_uppercase(),
                                   "application_ids": {"application_id": app_of(user)}},
                "uplink_message": {
                    "f_port": up.f_port,
                    "f_cnt": up.f_cnt,
                    "frm_payload": B64.encode(&up.data),
                    "decoded_payload": up.decoded,
                    "rx_metadata": [{"gateway_ids": {"gateway_id": "gw1"}, "rssi": up.rssi,
                                     "channel_rssi": up.rssi, "snr": up.snr}],
                    "settings": {"data_rate": {"lora": {"bandwidth": 125_000, "spreading_factor": 7}},
                                 "frequency": "868100000"}
                }
            }),
            // the Console's JSON schema of integrations
            Flavor::Helium => json!({
                "app_eui": "70B3D57ED0000000", "dev_eui": d.eui.to_ascii_uppercase(),
                "devaddr": "00000048", "id": d.id, "name": d.name,
                "fcnt": up.f_cnt, "port": up.f_port,
                "payload": B64.encode(&up.data), "payload_size": up.data.len(),
                "reported_at": 1_700_000_000_000u64,
                "decoded": {"payload": up.decoded, "status": "success"},
                "hotspots": [
                    {"id": "11a", "name": "hotspot-a", "frequency": 868.1, "spreading": "SF7BW125",
                     "rssi": up.rssi - 20.0, "snr": up.snr - 5.0, "status": "success"},
                    {"id": "11b", "name": "hotspot-b", "frequency": 868.1, "spreading": "SF7BW125",
                     "rssi": up.rssi, "snr": up.snr, "status": "success"}
                ],
                "metadata": {"labels": [{"id": "l1", "name": "demo", "organization_id": "org-1"}]}
            }),
            Flavor::ThingPark => json!({"DevEUI_uplink": {
                "Time": "2026-12-17T10:00:00.000+00:00",
                "DevEUI": d.eui.to_ascii_uppercase(), "FPort": up.f_port, "FCntUp": up.f_cnt,
                "payload_hex": wyrm_core::hex::encode(&up.data), "payload": up.decoded,
                "LrrRSSI": up.rssi, "LrrSNR": up.snr, "SpFact": 7, "Frequency": 868.1,
                "DevLrrCnt": 2,
                "Lrrs": {"Lrr": [{"Lrrid": "FF0101", "LrrRSSI": up.rssi, "LrrSNR": up.snr}]},
                "CustomerData": {"name": d.name},
                "points": {"batteryLevel": {"unitId": "%", "record": 90}}
            }}),
            Flavor::Loriot => json!({
                "cmd": "rx", "seqno": up.f_cnt, "EUI": d.eui.to_ascii_uppercase(),
                "ts": 1_700_000_000_000u64, "ack": false, "bat": 254,
                "fcnt": up.f_cnt, "port": up.f_port, "offline": false,
                "data": wyrm_core::hex::encode(&up.data), "decoded": up.decoded,
                "freq": 868_100_000, "dr": "SF7 BW125 4/5", "rssi": up.rssi, "snr": up.snr,
                "toa": 41
            }),
        };
        self.raw(&self.topic(d, "up"), body.to_string().as_bytes())
            .await
    }

    /// The device's answer to a status request (ChirpStack `status`).
    pub async fn status(&self, d: &Device, battery: f64, margin: i64) -> io::Result<()> {
        let body = json!({
            "deviceInfo": {"devEui": d.eui, "deviceName": d.name},
            "margin": margin,
            "externalPowerSource": false,
            "batteryLevel": battery
        });
        self.raw(&self.topic(d, "status"), body.to_string().as_bytes())
            .await
    }

    /// A ChirpStack log event about `d`.
    pub async fn log(&self, d: &Device, level: &str, code: &str, text: &str) -> io::Result<()> {
        let body = json!({
            "deviceInfo": {"devEui": d.eui},
            "level": level, "code": code, "description": text
        });
        self.raw(&self.topic(d, "log"), body.to_string().as_bytes())
            .await
    }
}

/// `<application id>` of `<application id>@<tenant id>`.
fn app_of(user: &str) -> &str {
    user.split_once('@').map_or(user, |(a, _)| a)
}

/// A ChirpStack uplink in protobuf (`integration.UplinkEvent`).
fn chirpstack_proto_up(application: &str, d: &Device, up: &Up) -> Vec<u8> {
    use crate::proto;
    use prost::Message;
    let object = match &up.decoded {
        Some(Json::Object(o)) => Some(crate::decode::json_struct(o)),
        _ => None,
    };
    // rssi/snr of the sim are whole and half numbers
    let rssi = format!("{:.0}", up.rssi).parse::<i32>().unwrap_or(0);
    let gw = |r: i32, s: f64| proto::UplinkRxInfo {
        rssi: r,
        snr: format!("{s}").parse::<f32>().unwrap_or(0.0),
    };
    proto::UplinkEvent {
        device_info: Some(proto::DeviceInfo {
            application_id: application.to_owned(),
            device_name: d.name.clone(),
            dev_eui: d.eui.clone(),
        }),
        dr: 5,
        f_cnt: u32::try_from(up.f_cnt).unwrap_or(0),
        f_port: up.f_port.into(),
        data: up.data.clone(),
        object,
        rx_info: vec![gw(rssi, up.snr), gw(rssi.saturating_sub(20), up.snr - 5.0)],
        tx_info: Some(proto::UplinkTxInfo {
            frequency: 868_100_000,
            modulation: Some(proto::Modulation {
                lora: Some(proto::LoraModulationInfo {
                    spreading_factor: 7,
                }),
            }),
        }),
    }
    .encode_to_vec()
}

fn read_downlink(topic: &str, body: &[u8]) -> Option<Downlink> {
    let Ok(j) = serde_json::from_slice::<Json>(body) else {
        // ChirpStack's protobuf marshaler
        use prost::Message;
        let c = crate::proto::DownlinkCommand::decode(body).ok()?;
        return Some(Downlink {
            topic: topic.to_owned(),
            f_port: c.f_port.into(),
            data: c.data,
            object: c.object.as_ref().map(crate::decode::struct_json),
            confirmed: c.confirmed,
        });
    };
    if let Some(tp) = j.pointer("/DevEUI_downlink") {
        let hex = tp.pointer("/payload_hex").and_then(Json::as_str);
        return Some(Downlink {
            topic: topic.to_owned(),
            f_port: tp.pointer("/FPort")?.as_u64()?,
            data: match hex {
                Some(h) => wyrm_core::hex::decode(h)?,
                None => Vec::new(),
            },
            object: tp.pointer("/payload").cloned(),
            confirmed: tp.pointer("/Confirmed").and_then(Json::as_u64) == Some(1),
        });
    }
    if j.pointer("/cmd").and_then(Json::as_str) == Some("tx") {
        return Some(Downlink {
            topic: topic.to_owned(),
            f_port: j.pointer("/port")?.as_u64()?,
            data: wyrm_core::hex::decode(j.pointer("/data")?.as_str()?)?,
            object: None,
            confirmed: j.pointer("/confirmed").and_then(Json::as_bool) == Some(true),
        });
    }
    // The Things Stack: the first of the list
    let one = j.pointer("/downlinks/0").cloned().unwrap_or(j);
    let first = |a: &str, b: &str| one.pointer(a).or_else(|| one.pointer(b)).cloned();
    let port = first("/fPort", "/f_port")
        .or_else(|| one.pointer("/port").cloned())?
        .as_u64()?;
    let data = match first("/data", "/frm_payload").or_else(|| one.pointer("/payload_raw").cloned())
    {
        Some(Json::String(s)) => B64.decode(s).ok()?,
        _ => Vec::new(),
    };
    Some(Downlink {
        topic: topic.to_owned(),
        f_port: port,
        data,
        object: first("/object", "/decoded_payload"),
        confirmed: one.pointer("/confirmed") == Some(&Json::Bool(true)),
    })
}

/// The Loriot simulator's check of a WebSocket upgrade: path `/app` and
/// `token=<token>` in the query.
struct TokenCheck(Option<String>);

impl tokio_tungstenite::tungstenite::handshake::server::Callback for TokenCheck {
    fn on_request(
        self,
        req: &tokio_tungstenite::tungstenite::handshake::server::Request,
        resp: tokio_tungstenite::tungstenite::handshake::server::Response,
    ) -> Result<
        tokio_tungstenite::tungstenite::handshake::server::Response,
        tokio_tungstenite::tungstenite::handshake::server::ErrorResponse,
    > {
        let query = req.uri().query().unwrap_or_default();
        let want = self
            .0
            .map(|t| format!("token={}", wyrm_core::weburl::percent_encode(&t)));
        let ok =
            req.uri().path() == "/app" && want.is_none_or(|w| query.split('&').any(|kv| kv == w));
        if ok {
            return Ok(resp);
        }
        let mut refused = tokio_tungstenite::tungstenite::handshake::server::ErrorResponse::new(
            Some("bad token".into()),
        );
        *refused.status_mut() = tokio_tungstenite::tungstenite::http::StatusCode::UNAUTHORIZED;
        Err(refused)
    }
}

/// One WebSocket client of the Loriot simulator: the token checked at the
/// upgrade, then every frame of the server, and its `tx` answered.
async fn loriot_client(
    tcp: tokio::net::TcpStream,
    frames: broadcast::Sender<String>,
    seen: Arc<Mutex<Vec<Downlink>>>,
    acks: Arc<AtomicBool>,
    token: Option<String>,
) {
    use futures_util::{SinkExt, StreamExt};
    use tokio_tungstenite::tungstenite::Message;
    let check = TokenCheck(token);
    let Ok(mut ws) = tokio_tungstenite::accept_hdr_async(tcp, check).await else {
        return;
    };
    let mut rx = frames.subscribe();
    loop {
        tokio::select! {
            f = rx.recv() => match f {
                Ok(text) => {
                    if ws.send(Message::text(text)).await.is_err() {
                        return;
                    }
                }
                Err(broadcast::error::RecvError::Lagged(_n)) => {}
                Err(broadcast::error::RecvError::Closed) => return,
            },
            m = ws.next() => match m {
                Some(Ok(Message::Text(t))) => {
                    let Some(d) = read_downlink("", t.as_bytes()) else { continue };
                    seen.lock().unwrap_or_else(|e| e.into_inner()).push(d.clone());
                    if !acks.load(Ordering::Relaxed) {
                        continue;
                    }
                    let eui: String = serde_json::from_str::<Json>(&t)
                        .ok()
                        .and_then(|j| j.pointer("/EUI").and_then(Json::as_str).map(str::to_owned))
                        .unwrap_or_default();
                    for a in [
                        json!({"cmd": "tx", "EUI": eui, "success": "Data enqueued"}),
                        json!({"cmd": "txd", "EUI": eui, "seqdn": 1, "seqq": 0, "ts": 1_700_000_000_000u64}),
                    ] {
                        if ws.send(Message::text(a.to_string())).await.is_err() {
                            return;
                        }
                    }
                }
                Some(Ok(_)) => {}
                Some(Err(_)) | None => return,
            },
        }
    }
}

/// The events the server publishes for a downlink: sent, then the
/// device's acknowledgement of a confirmed one.
fn answers_to(flavor: &Flavor, topic: &str, d: &Downlink, pb: bool) -> Vec<(String, Vec<u8>)> {
    use prost::Message;
    let mut out = Vec::new();
    match flavor {
        Flavor::ChirpStack { .. } => {
            let Some(base) = topic.strip_suffix("/command/down") else {
                return out;
            };
            let (txack, ack) = if pb {
                let ack = crate::proto::AckEvent {
                    device_info: None,
                    acknowledged: true,
                };
                (Vec::new(), ack.encode_to_vec())
            } else {
                (
                    br#"{"fCntDown": 1}"#.to_vec(),
                    br#"{"acknowledged": true}"#.to_vec(),
                )
            };
            out.push((format!("{base}/event/txack"), txack));
            if d.confirmed {
                out.push((format!("{base}/event/ack"), ack));
            }
        }
        Flavor::Ttn { .. } => {
            let Some((base, _)) = topic.rsplit_once("/down/") else {
                return out;
            };
            out.push((format!("{base}/down/queued"), b"{}".to_vec()));
            out.push((format!("{base}/down/sent"), b"{}".to_vec()));
            if d.confirmed {
                out.push((format!("{base}/down/ack"), b"{}".to_vec()));
            }
        }
        Flavor::Helium | Flavor::Loriot => {}
        Flavor::ThingPark => {
            let Some(base) = topic.strip_suffix("/downlink") else {
                return out;
            };
            let eui = base.rsplit('/').next().unwrap_or_default();
            let sent = json!({"DevEUI_downlink_Sent": {"DevEUI": eui, "FPort": d.f_port,
                "FCntDn": 1, "DeliveryStatus": 1}});
            out.push((format!("{base}/uplink"), sent.to_string().into_bytes()));
        }
    }
    out
}
