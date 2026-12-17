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
use tokio::sync::mpsc;

const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::STANDARD;

/// Which server the simulator plays.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Flavor {
    /// ChirpStack v4 with the default topic prefix `application`.
    ChirpStack { application: String },
    /// The Things Stack v3; `user` is `<application id>@<tenant id>`.
    Ttn { user: String },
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

/// The broker and the server's side of the integration.
pub struct Sim {
    port: u16,
    flavor: Flavor,
    client: AsyncClient,
    downlinks: Arc<Mutex<Vec<Downlink>>>,
    acks: Arc<AtomicBool>,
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
        };
        client
            .subscribe(down, QoS::AtLeastOnce)
            .await
            .map_err(io::Error::other)?;
        let downlinks = Arc::new(Mutex::new(Vec::new()));
        let acks = Arc::new(AtomicBool::new(true));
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
            client,
            downlinks,
            acks,
        };
        // the server's answers to downlinks
        let (client, flavor, acks) = (sim.client.clone(), sim.flavor.clone(), sim.acks.clone());
        tokio::spawn(async move {
            while let Some((topic, d)) = answers.recv().await {
                if !acks.load(Ordering::Relaxed) {
                    continue;
                }
                for (topic, body) in answers_to(&flavor, &topic, &d) {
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

    pub fn port(&self) -> u16 {
        self.port
    }

    /// Answer downlinks with the server's events (on by default).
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
        }
    }

    /// Publish `body` on `topic` as it is.
    pub async fn raw(&self, topic: &str, body: &[u8]) -> io::Result<()> {
        self.client
            .publish(topic, QoS::AtLeastOnce, false, body.to_vec())
            .await
            .map_err(io::Error::other)
    }

    /// An uplink of `d`.
    pub async fn uplink(&self, d: &Device, up: &Up) -> io::Result<()> {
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

fn read_downlink(topic: &str, body: &[u8]) -> Option<Downlink> {
    let j: Json = serde_json::from_slice(body).ok()?;
    // The Things Stack: the first of the list
    let one = j.pointer("/downlinks/0").cloned().unwrap_or(j);
    let first = |a: &str, b: &str| one.pointer(a).or_else(|| one.pointer(b)).cloned();
    let port = first("/fPort", "/f_port")?.as_u64()?;
    let data = match first("/data", "/frm_payload") {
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

/// The events the server publishes for a downlink: sent, then the
/// device's acknowledgement of a confirmed one.
fn answers_to(flavor: &Flavor, topic: &str, d: &Downlink) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    match flavor {
        Flavor::ChirpStack { .. } => {
            let Some(base) = topic.strip_suffix("/command/down") else {
                return out;
            };
            out.push((
                format!("{base}/event/txack"),
                br#"{"fCntDown": 1}"#.to_vec(),
            ));
            if d.confirmed {
                out.push((
                    format!("{base}/event/ack"),
                    br#"{"acknowledged": true}"#.to_vec(),
                ));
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
    }
    out
}
