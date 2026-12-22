//! One MQTT session with a network server's integration: connect,
//! subscribe to the application's events, and keep what they said of each
//! device ([`Shared`]) for the framework's polls.
//!
//! The session's own task drives the rumqttc event loop and stops at its
//! first error; the framework then reconnects with its backoff. Nothing is
//! retained by the servers, so a new session knows a device only from its
//! next message.

use crate::decode::{self, ChirpEvent, DownState, Event, Ids, TtnEvent, Uplink};
use rumqttc::{
    AsyncClient, Event as MqttEvent, EventLoop, MqttOptions, Packet, QoS, TlsConfiguration,
};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tokio::time::Instant;
use tokio_tungstenite::tungstenite::Error as WsError;
use tokio_tungstenite::WebSocketStream;
use wyrm_core::Value;
use wyrm_link_sdk::Secret;

/// Incoming and outgoing MQTT packet limit.
pub const MAX_PACKET: usize = 256 * 1024;
/// Devices the session keeps; the one heard from longest ago goes first.
pub const MAX_SEEN: usize = 10_000;
/// Messages kept for `recent_events`.
pub const RECENT: usize = 100;
/// A message longer than this is kept in `recent_events` by its size only.
pub const RECENT_TEXT: usize = 8 * 1024;

/// Where the session goes and as whom.
#[derive(Debug, Clone)]
pub struct BrokerCfg {
    pub host: String,
    pub port: u16,
    pub tls: bool,
    pub ca_pem: String,
    pub cert_pem: String,
    pub key_pem: Secret,
    pub username: String,
    pub password: Secret,
    /// Empty: `wyrm-<random>` per connect.
    pub client_id: String,
    pub keepalive_s: u16,
    pub timeout: Duration,
}

/// Which server, and the topics of its integration.
#[derive(Debug, Clone, PartialEq)]
pub enum Server {
    ChirpStack {
        /// The first level of the topics (ChirpStack's default
        /// `application`).
        prefix: String,
        /// One application, or every one the user may read.
        application: Option<String>,
        /// The integration's `marshaler` is `protobuf` (else JSON).
        protobuf: bool,
    },
    Ttn {
        /// `<application id>@<tenant id>` (just the application id on an
        /// open source server): the second level of the topics.
        user: String,
    },
    /// The Helium Console's MQTT integration.
    Helium {
        /// What the session subscribes to (an MQTT filter).
        uplink: String,
        /// Where a downlink goes: a topic with `{device_id}`, `{dev_eui}`
        /// or `{DevEUI}` in it.
        downlink: String,
    },
    /// ThingPark (Actility) IoT Flow's MQTT connector.
    ThingPark { uplink: String, downlink: String },
    /// A Loriot application server over its WebSocket (no topics).
    Loriot,
}

wyrm_core::name_enum! {
    /// The placeholders of a downlink topic.
    pub enum Placeholder as "topic placeholder" {
        /// The server's device id (Helium's UUID).
        DeviceId => "{device_id}",
        /// The DevEUI in lower case.
        DevEui => "{dev_eui}",
        /// The DevEUI in upper case (as ThingPark writes it).
        DevEuiUpper => "{DevEUI}",
    }
}

/// Why a topic of a connection's params is refused.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum TopicError {
    #[error("a topic of 1 to 1024 bytes")]
    Length,
    #[error("no + # or NUL, and no placeholder but {{device_id}}, {{dev_eui}}, {{DevEUI}}")]
    Chars,
    #[error("+ and # only as a whole level, # only as the last")]
    Wildcard,
}

/// A downlink topic template: a topic for publishing once its
/// placeholders are filled.
pub fn check_template(t: &str) -> Result<(), TopicError> {
    let bare = Placeholder::ALL
        .iter()
        .fold(t.to_owned(), |t, p| t.replace(p.name(), "x"));
    if bare.is_empty() || bare.len() > 1024 {
        return Err(TopicError::Length);
    }
    if bare.contains(['+', '#', '\0', '{', '}']) {
        return Err(TopicError::Chars);
    }
    Ok(())
}

/// An MQTT topic filter: `+` and `#` only as whole levels, `#` last.
pub fn check_filter(f: &str) -> Result<(), TopicError> {
    if f.is_empty() || f.len() > 1024 || f.contains('\0') {
        return Err(TopicError::Length);
    }
    let levels: Vec<&str> = f.split('/').collect();
    let last = levels.len().saturating_sub(1);
    for (i, l) in levels.iter().enumerate() {
        let wild = l.contains(['+', '#']);
        let alone = *l == "+" || (*l == "#" && i == last);
        if wild && !alone {
            return Err(TopicError::Wildcard);
        }
    }
    Ok(())
}

/// A downlink topic with the device's ids in it.
fn fill(template: &str, ids: &Ids) -> Result<String, DownError> {
    let mut t = template.to_owned();
    for p in Placeholder::ALL {
        if !t.contains(p.name()) {
            continue;
        }
        let with = match p {
            Placeholder::DeviceId => ids.device_id.clone().ok_or(DownError::NoDeviceId)?,
            Placeholder::DevEui => ids.eui.clone().ok_or(DownError::NoEui)?,
            Placeholder::DevEuiUpper => ids
                .eui
                .as_deref()
                .ok_or(DownError::NoEui)?
                .to_ascii_uppercase(),
        };
        t = t.replace(p.name(), &with);
    }
    Ok(t)
}

/// Why a downlink cannot be sent.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum DownError {
    #[error("the application of this device is not known yet: set application_id on the connection, or wait for its first uplink")]
    NoApplication,
    #[error("this device's DevEUI is not known: name the device by its DevEUI")]
    NoEui,
    #[error("this device's id on the network server is not known yet: name the device by its id, or wait for its first uplink")]
    NoDeviceId,
    #[error("{0} has no downlink codec: send the bytes (hex or number)")]
    NoCodec(&'static str),
}

impl Server {
    /// What the session subscribes to.
    pub fn subscriptions(&self) -> Vec<String> {
        match self {
            Server::ChirpStack {
                prefix,
                application,
                ..
            } => {
                let app = application.as_deref().unwrap_or("+");
                vec![format!("{prefix}/{app}/device/+/event/+")]
            }
            Server::Ttn { user } => vec![
                format!("v3/{user}/devices/+/up"),
                format!("v3/{user}/devices/+/join"),
                format!("v3/{user}/devices/+/down/+"),
            ],
            Server::Helium { uplink, .. } | Server::ThingPark { uplink, .. } => {
                vec![uplink.clone()]
            }
            Server::Loriot => Vec::new(),
        }
    }

    /// The server's name for people.
    pub fn title(&self) -> &'static str {
        match self {
            Server::ChirpStack { .. } => "ChirpStack",
            Server::Ttn { .. } => "The Things Stack",
            Server::Helium { .. } => "Helium",
            Server::ThingPark { .. } => "ThingPark",
            Server::Loriot => "Loriot",
        }
    }

    /// A message of the server read; `None` when the link does not read
    /// it (another event, a downlink of ours, a ChirpStack log below
    /// warning).
    pub fn read(&self, topic: &str, body: &[u8]) -> Option<Result<Event, decode::EventError>> {
        match self {
            Server::ChirpStack {
                prefix, protobuf, ..
            } => {
                let rest = topic.strip_prefix(prefix.as_str())?.strip_prefix('/')?;
                let mut parts = rest.split('/');
                let app = parts.next()?;
                let (dev, eui, ev, kind) =
                    (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
                if dev != "device" || ev != "event" || parts.next().is_some() {
                    return None;
                }
                let kind = ChirpEvent::from_name(kind)?;
                if *protobuf {
                    return crate::proto::chirpstack(kind, app, eui, body);
                }
                if kind == ChirpEvent::Log && !decode::chirpstack_log_level(body) {
                    return None;
                }
                Some(decode::chirpstack(kind, app, eui, body))
            }
            Server::Ttn { user } => {
                let rest = topic.strip_prefix("v3/")?.strip_prefix(user.as_str())?;
                let (id, kind) = rest.strip_prefix("/devices/")?.split_once('/')?;
                let kind = TtnEvent::from_name(kind)?;
                Some(decode::ttn(kind, id, body))
            }
            Server::Helium { .. } => decode::helium(body),
            Server::ThingPark { .. } => decode::thingpark(body),
            Server::Loriot => decode::loriot(body),
        }
    }

    /// The topic a downlink for the device goes to, and the body.
    pub fn downlink(
        &self,
        ids: &Ids,
        f_port: u8,
        confirmed: bool,
        replace: bool,
        payload: &decode::DownPayload,
    ) -> Result<(String, Vec<u8>), DownError> {
        match self {
            Server::ChirpStack {
                prefix,
                application,
                protobuf,
            } => {
                let app = application
                    .as_deref()
                    .or(ids.application.as_deref())
                    .ok_or(DownError::NoApplication)?;
                let eui = ids.eui.as_deref().ok_or(DownError::NoEui)?;
                let topic = format!("{prefix}/{app}/device/{eui}/command/down");
                let body = if *protobuf {
                    crate::proto::chirpstack_down(eui, f_port, confirmed, payload)
                } else {
                    decode::chirpstack_down(eui, f_port, confirmed, payload)
                };
                Ok((topic, body))
            }
            Server::Ttn { user } => {
                let id = ids.device_id.as_deref().ok_or(DownError::NoDeviceId)?;
                let verb = if replace { "replace" } else { "push" };
                let topic = format!("v3/{user}/devices/{id}/down/{verb}");
                Ok((topic, decode::ttn_down(f_port, confirmed, payload)))
            }
            Server::Helium { downlink, .. } => {
                let decode::DownPayload::Bytes(b) = payload else {
                    return Err(DownError::NoCodec("Helium"));
                };
                let topic = fill(downlink, ids)?;
                Ok((topic, decode::helium_down(f_port, confirmed, b)))
            }
            Server::ThingPark { downlink, .. } => {
                let eui = ids.eui.as_deref().ok_or(DownError::NoEui)?;
                let topic = fill(downlink, ids)?;
                let body = decode::thingpark_down(eui, f_port, confirmed, replace, payload);
                Ok((topic, body))
            }
            Server::Loriot => {
                let decode::DownPayload::Bytes(b) = payload else {
                    return Err(DownError::NoCodec("Loriot"));
                };
                let eui = ids.eui.as_deref().ok_or(DownError::NoEui)?;
                Ok((
                    String::new(),
                    decode::loriot_down(eui, f_port, confirmed, b),
                ))
            }
        }
    }
}

/// What the session heard of one device.
#[derive(Debug, Clone)]
pub struct Seen {
    pub ids: Ids,
    pub last: Option<Arc<Uplink>>,
    /// The last uplink on each port.
    pub by_port: BTreeMap<u8, Arc<Uplink>>,
    pub uplinks: u64,
    /// When the last uplink came.
    pub at: Option<Instant>,
    pub received_us: Option<u64>,
    pub battery: Option<f64>,
    pub margin: Option<i64>,
    pub down: Option<DownState>,
    pub last_error: Option<String>,
    /// When anything was last heard (the order of eviction).
    pub touched: Instant,
}

impl Seen {
    fn new(ids: Ids) -> Seen {
        Seen {
            ids,
            last: None,
            by_port: BTreeMap::new(),
            uplinks: 0,
            at: None,
            received_us: None,
            battery: None,
            margin: None,
            down: None,
            last_error: None,
            touched: Instant::now(),
        }
    }

    /// The last uplink on `port` (0: on any port).
    pub fn uplink(&self, port: u8) -> Option<&Arc<Uplink>> {
        if port == 0 {
            self.last.as_ref()
        } else {
            self.by_port.get(&port)
        }
    }
}

/// One message as `recent_events` shows it.
#[derive(Debug, Clone)]
pub struct Recent {
    pub time_us: u64,
    pub topic: String,
    /// The body as text, or `None` when it is longer than
    /// [`RECENT_TEXT`] or not UTF-8.
    pub text: Option<String>,
    pub size: usize,
    /// Why the link did not read it, when it did not.
    pub error: Option<String>,
}

/// What the session's task shares with the owner task.
#[derive(Debug, Default)]
pub struct Shared {
    /// Set once when the session broke.
    pub dead: Option<String>,
    devices: HashMap<String, Seen>,
    /// The Things Stack device id → the key of its device.
    aliases: HashMap<String, String>,
    pub recent: VecDeque<Recent>,
    /// The last value written to each downlink point: (device, point).
    pub written: HashMap<(String, String), Value>,
    /// Messages the link could not read.
    pub unreadable: u64,
    /// The devices of the tree (as their `device` param), so that one
    /// added by hand is not added again when it is heard.
    claimed: std::collections::HashSet<String>,
}

fn key_of(ids: &Ids) -> Option<String> {
    ids.eui
        .clone()
        .or_else(|| ids.device_id.as_ref().map(|id| format!("id:{id}")))
}

impl Shared {
    /// What was heard of the device named `device` (a DevEUI or a device
    /// id).
    pub fn device(&self, device: &str) -> Option<&Seen> {
        match decode::eui(device) {
            Some(eui) => self.devices.get(&eui),
            None => self.devices.get(self.aliases.get(device)?),
        }
    }

    pub fn device_mut(&mut self, device: &str) -> Option<&mut Seen> {
        let key = match decode::eui(device) {
            Some(eui) => eui,
            None => self.aliases.get(device)?.clone(),
        };
        self.devices.get_mut(&key)
    }

    /// A device of the tree polls under this name.
    pub fn claim(&mut self, device: &str) {
        if !self.claimed.contains(device) {
            self.claimed.insert(device.to_owned());
        }
    }

    /// A device of the tree has these ids.
    pub fn claimed(&self, ids: &Ids) -> bool {
        [&ids.eui, &ids.device_id]
            .into_iter()
            .flatten()
            .any(|k| self.claimed.contains(k))
    }

    /// Every device heard, the latest first.
    pub fn devices(&self) -> Vec<&Seen> {
        let mut all: Vec<&Seen> = self.devices.values().collect();
        all.sort_by_key(|s| std::cmp::Reverse(s.touched));
        all
    }

    /// Note a message; `true` when it is about a device not heard of
    /// before.
    pub fn apply(&mut self, ev: Event, now_us: u64) -> bool {
        let Some(mut key) = key_of(&ev.ids) else {
            self.unreadable += 1;
            return false;
        };
        if let Some(k) = ev
            .ids
            .device_id
            .as_ref()
            .and_then(|id| self.aliases.get(id))
        {
            key.clone_from(k);
        }
        let new = !self.devices.contains_key(&key);
        if new && self.devices.len() >= MAX_SEEN {
            let oldest = self
                .devices
                .iter()
                .min_by_key(|(_, s)| s.touched)
                .map(|(k, _)| k.clone());
            if let Some(k) = oldest {
                self.devices.remove(&k);
                self.aliases.retain(|_, v| *v != k);
            }
        }
        if let Some(id) = &ev.ids.device_id {
            self.aliases.insert(id.clone(), key.clone());
        }
        let seen = self
            .devices
            .entry(key)
            .or_insert_with(|| Seen::new(ev.ids.clone()));
        let ids = &mut seen.ids;
        let fill = |to: &mut Option<String>, from: Option<String>| {
            if from.is_some() {
                *to = from;
            }
        };
        fill(&mut ids.eui, ev.ids.eui);
        fill(&mut ids.device_id, ev.ids.device_id);
        fill(&mut ids.name, ev.ids.name);
        fill(&mut ids.application, ev.ids.application);
        let now = Instant::now();
        seen.touched = now;
        match ev.body {
            decode::Body::Uplink(u) => {
                if u.battery.is_some() {
                    seen.battery = u.battery;
                }
                let u = Arc::new(u);
                if let Some(p) = u.f_port {
                    seen.by_port.insert(p, u.clone());
                }
                if u.acked {
                    seen.down = Some(DownState::Acknowledged);
                }
                seen.last = Some(u);
                seen.uplinks += 1;
                seen.at = Some(now);
                seen.received_us = Some(now_us);
            }
            decode::Body::Status { battery, margin } => {
                seen.battery = battery.or(seen.battery);
                seen.margin = margin.or(seen.margin);
            }
            decode::Body::Join => {}
            decode::Body::Radio {
                f_cnt,
                rssi,
                snr,
                gateways,
            } => {
                let with = |u: &Arc<Uplink>| {
                    let mut u = Uplink::clone(u);
                    u.rssi = rssi.or(u.rssi);
                    u.snr = snr.or(u.snr);
                    u.gateways = gateways.max(u.gateways);
                    Arc::new(u)
                };
                match &seen.last {
                    Some(last) if f_cnt.is_none() || last.f_cnt == f_cnt => {
                        let u = with(last);
                        if let Some(p) = u.f_port {
                            seen.by_port.insert(p, u.clone());
                        }
                        seen.last = Some(u);
                    }
                    _ => {}
                }
            }
            decode::Body::Down { state, error } => {
                seen.down = Some(state);
                if error.is_some() {
                    seen.last_error = error;
                }
            }
            decode::Body::Log { text, downlink } => {
                if downlink {
                    seen.down = Some(DownState::Failed);
                }
                seen.last_error = Some(text);
            }
        }
        new
    }

    fn remember(&mut self, r: Recent) {
        if self.recent.len() >= RECENT {
            self.recent.pop_front();
        }
        self.recent.push_back(r);
    }
}

pub fn lock(s: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
    s.lock().unwrap_or_else(|p| p.into_inner())
}

/// A device heard for the first time on this session.
#[derive(Debug, Clone)]
pub struct Heard {
    pub ids: Ids,
}

/// How a session hands messages to the server.
pub enum Out {
    /// An MQTT publish.
    Mqtt(AsyncClient),
    /// A WebSocket text frame (the session's task writes it).
    Ws(mpsc::Sender<Vec<u8>>),
}

/// Why a message was not handed to the session.
#[derive(Debug, thiserror::Error)]
pub enum SendError {
    #[error("the session did not take it in time")]
    Timeout,
    #[error("{0}")]
    Closed(String),
}

/// An open session.
pub struct Session {
    pub out: Out,
    pub shared: Arc<Mutex<Shared>>,
    pub server: Server,
    pub timeout: Duration,
    task: JoinHandle<()>,
    /// Devices heard for the first time, when the connection adds devices.
    pub heard: Option<mpsc::Receiver<Heard>>,
}

impl Session {
    /// Hand one message to the server (`topic` is left for a WebSocket).
    pub async fn send(&self, topic: String, body: Vec<u8>) -> Result<(), SendError> {
        let sent = match &self.out {
            Out::Mqtt(c) => tokio::time::timeout(
                self.timeout,
                c.publish(topic, QoS::AtLeastOnce, false, body),
            )
            .await
            .map(|r| r.map_err(|e| SendError::Closed(e.to_string()))),
            Out::Ws(tx) => tokio::time::timeout(self.timeout, tx.send(body))
                .await
                .map(|r| r.map_err(|_closed| SendError::Closed("the session ended".into()))),
        };
        sent.map_err(|_elapsed| SendError::Timeout)?
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// Why a session did not open.
#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    #[error("{0}")]
    Tls(String),
    #[error("client id: {0}")]
    ClientId(String),
    #[error("connect {0}: timeout")]
    Timeout(String),
    #[error("connect {0}: {1}")]
    Connect(String, String),
    #[error("subscribe {0}: refused (check the user's rights on the application)")]
    Refused(String),
}

/// The TLS client settings: the CA (or the system's roots) and, for
/// mutual TLS, the client certificate.
pub fn tls_config(c: &BrokerCfg) -> Result<rustls::ClientConfig, OpenError> {
    use rustls_pki_types::pem::PemObject;
    use rustls_pki_types::{CertificateDer, PrivateKeyDer};
    let tls_err = |what: &str, e: &dyn std::fmt::Display| OpenError::Tls(format!("{what}: {e}"));
    let mut roots = rustls::RootCertStore::empty();
    if c.ca_pem.trim().is_empty() {
        let found = rustls_native_certs::load_native_certs();
        roots.add_parsable_certificates(found.certs);
    } else {
        for cert in CertificateDer::pem_slice_iter(c.ca_pem.as_bytes()) {
            let cert = cert.map_err(|e| tls_err("ca_pem", &e))?;
            roots.add(cert).map_err(|e| tls_err("ca_pem", &e))?;
        }
    }
    if roots.is_empty() {
        return Err(OpenError::Tls("tls: no CA certificates".into()));
    }
    // ring only: never the process default provider.
    let b = rustls::ClientConfig::builder_with_provider(Arc::new(wyrm_core::tls::provider()))
        .with_safe_default_protocol_versions()
        .map_err(|e| tls_err("tls", &e))?
        .with_root_certificates(roots);
    if c.cert_pem.trim().is_empty() {
        return Ok(b.with_no_client_auth());
    }
    let chain = CertificateDer::pem_slice_iter(c.cert_pem.as_bytes())
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| tls_err("cert_pem", &e))?;
    if chain.is_empty() {
        return Err(OpenError::Tls("cert_pem: no certificate".into()));
    }
    // Never echo the key's content in an error.
    let key = PrivateKeyDer::from_pem_slice(c.key_pem.expose())
        .map_err(|e| OpenError::Tls(format!("key_pem: not a PEM private key ({e})")))?;
    b.with_client_auth_cert(chain, key)
        .map_err(|e| tls_err("cert_pem/key_pem", &e))
}

/// Connect, subscribe, and start the session's task.
pub async fn open(c: &BrokerCfg, server: Server, add_devices: bool) -> Result<Session, OpenError> {
    let id = if c.client_id.is_empty() {
        wyrm_core::rand::bytes::<8>()
            .map(|b| format!("wyrm-{}", wyrm_core::hex::encode(b)))
            .map_err(|e| OpenError::ClientId(e.to_string()))?
    } else {
        c.client_id.clone()
    };
    let mut o = MqttOptions::new(id, c.host.clone(), c.port);
    o.set_keep_alive(Duration::from_secs(c.keepalive_s.into()))
        .set_clean_session(true)
        .set_max_packet_size(MAX_PACKET, MAX_PACKET);
    let password = c.password.expose_str().unwrap_or_default();
    if !c.username.is_empty() {
        o.set_credentials(c.username.clone(), password);
    }
    if c.tls {
        let cfg = tls_config(c)?;
        o.set_transport(rumqttc::Transport::tls_with_config(
            TlsConfiguration::Rustls(Arc::new(cfg)),
        ));
    }
    let (client, mut el) = AsyncClient::new(o, 64);
    let target = format!("{}:{}", c.host, c.port);
    let topics = server.subscriptions();
    for t in &topics {
        client
            .subscribe(t.clone(), QoS::AtLeastOnce)
            .await
            .map_err(|e| OpenError::Connect(target.clone(), e.to_string()))?;
    }
    // Open only after CONNACK and every SUBACK: a refused login or topic
    // is an open failure, not a session that hears nothing.
    let ready = tokio::time::timeout(c.timeout, async {
        let mut acks = 0;
        loop {
            match el.poll().await {
                Ok(MqttEvent::Incoming(Packet::ConnAck(a))) => {
                    if a.code != rumqttc::ConnectReturnCode::Success {
                        return Err(OpenError::Connect(
                            target.clone(),
                            format!("refused: {:?}", a.code),
                        ));
                    }
                }
                Ok(MqttEvent::Incoming(Packet::SubAck(s))) => {
                    let refused = s
                        .return_codes
                        .iter()
                        .any(|r| matches!(r, rumqttc::SubscribeReasonCode::Failure));
                    if refused {
                        let topic = topics.get(acks).cloned().unwrap_or_default();
                        return Err(OpenError::Refused(topic));
                    }
                    acks += 1;
                    if acks == topics.len() {
                        return Ok(());
                    }
                }
                Ok(_) => {}
                Err(e) => return Err(OpenError::Connect(target.clone(), e.to_string())),
            }
        }
    })
    .await;
    match ready {
        Err(_) => return Err(OpenError::Timeout(target)),
        Ok(Err(e)) => return Err(e),
        Ok(Ok(())) => {}
    }
    let shared = Arc::new(Mutex::new(Shared::default()));
    let (tx, rx) = if add_devices {
        let (tx, rx) = mpsc::channel(64);
        (Some(tx), Some(rx))
    } else {
        (None, None)
    };
    let task = tokio::spawn(run(el, server.clone(), shared.clone(), tx));
    Ok(Session {
        out: Out::Mqtt(client),
        shared,
        server,
        timeout: c.timeout,
        task,
        heard: rx,
    })
}

/// Devices told to the framework (a full channel tells one again at its
/// next message).
type Told = std::collections::HashSet<String>;

/// One message of the server: noted in `recent_events`, read, applied.
fn take(
    shared: &Mutex<Shared>,
    server: &Server,
    topic: &str,
    payload: &[u8],
    heard: Option<&mpsc::Sender<Heard>>,
    told: &mut Told,
) {
    let now_us = wyrm_core::clock::now_us();
    let read = server.read(topic, payload);
    let mut s = lock(shared);
    let text = (payload.len() <= RECENT_TEXT)
        .then(|| std::str::from_utf8(payload).ok().map(str::to_owned))
        .flatten();
    let error = match &read {
        Some(Err(e)) => Some(e.to_string()),
        _ => None,
    };
    s.remember(Recent {
        time_us: now_us,
        topic: topic.to_owned(),
        text,
        size: payload.len(),
        error,
    });
    match read {
        None => {}
        Some(Err(e)) => {
            s.unreadable += 1;
            tracing::debug!(topic = %topic, error = %e, "lorawan: message not read");
        }
        Some(Ok(ev)) => {
            let ids = ev.ids.clone();
            s.apply(ev, now_us);
            drop(s);
            if let (Some(tx), Some(k)) = (heard, key_of(&ids)) {
                if !told.contains(&k) && tx.try_send(Heard { ids }).is_ok() {
                    told.insert(k);
                }
            }
        }
    }
}

/// Drive the event loop until its first error.
async fn run(
    mut el: EventLoop,
    server: Server,
    shared: Arc<Mutex<Shared>>,
    heard: Option<mpsc::Sender<Heard>>,
) {
    let mut told = Told::new();
    loop {
        match el.poll().await {
            Ok(MqttEvent::Incoming(Packet::Publish(p))) => {
                take(
                    &shared,
                    &server,
                    &p.topic,
                    &p.payload,
                    heard.as_ref(),
                    &mut told,
                );
            }
            Ok(MqttEvent::Incoming(Packet::Disconnect)) => {
                lock(&shared).dead = Some("the broker disconnected".into());
                return;
            }
            Ok(_) => {}
            Err(e) => {
                lock(&shared).dead = Some(e.to_string());
                return;
            }
        }
    }
}

/// Where a WebSocket session goes: the shared fields of [`BrokerCfg`]
/// (`password` is the token) and the path.
pub struct WsCfg<'a> {
    pub broker: &'a BrokerCfg,
    /// `/app` on a Loriot server.
    pub path: &'a str,
}

/// A URL query of `pairs`, each value percent-encoded.
pub fn query_of(pairs: &[(&str, &str)]) -> String {
    pairs
        .iter()
        .map(|(k, v)| format!("{k}={}", wyrm_core::weburl::percent_encode(v)))
        .collect::<Vec<_>>()
        .join("&")
}

/// Open a WebSocket session (a Loriot application server): TCP, TLS,
/// the upgrade, each within the timeout; the token goes in the query, as
/// Loriot asks, and never in an error.
pub async fn open_ws(
    c: &WsCfg<'_>,
    server: Server,
    add_devices: bool,
) -> Result<Session, OpenError> {
    let b = c.broker;
    let target = format!("{}:{}", b.host, b.port);
    let host = b
        .host
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_owned();
    // only to an address the links may reach (no link-local or metadata one)
    let tcp = tokio::time::timeout(b.timeout, async {
        let addrs = wyrm_link_sdk::outbound::resolve(&host, b.port)
            .await
            .map_err(|e| OpenError::Connect(target.clone(), e.to_string()))?;
        tokio::net::TcpStream::connect(addrs.as_slice())
            .await
            .map_err(|e| OpenError::Connect(target.clone(), e.to_string()))
    })
    .await
    .map_err(|_elapsed| OpenError::Timeout(target.clone()))??;
    let _nodelay = tcp.set_nodelay(true);
    let authority = if host.contains(':') {
        format!("[{host}]:{}", b.port)
    } else {
        format!("{host}:{}", b.port)
    };
    let scheme = if b.tls { "wss" } else { "ws" };
    // Loriot takes the token in the query: it is never shown
    let query = query_of(&[("token", b.password.expose_str().unwrap_or_default())]);
    let url = format!("{scheme}://{authority}{}?{query}", c.path);
    let (tx, rx) = mpsc::channel(64);
    let shared = Arc::new(Mutex::new(Shared::default()));
    let (htx, hrx) = if add_devices {
        let (t, r) = mpsc::channel(64);
        (Some(t), Some(r))
    } else {
        (None, None)
    };
    let keepalive = Duration::from_secs(b.keepalive_s.max(5).into());
    let task = if b.tls {
        let cfg = tls_config(b)?;
        let name = rustls_pki_types::ServerName::try_from(host.clone())
            .map_err(|e| OpenError::Tls(format!("host: {e}")))?;
        let tls = tokio::time::timeout(
            b.timeout,
            tokio_rustls::TlsConnector::from(Arc::new(cfg)).connect(name, tcp),
        )
        .await
        .map_err(|_elapsed| OpenError::Timeout(target.clone()))?
        .map_err(|e| OpenError::Connect(target.clone(), format!("tls: {e}")))?;
        let ws = upgrade(&url, tls, b.timeout, &target).await?;
        tokio::spawn(run_ws(
            ws,
            rx,
            server.clone(),
            shared.clone(),
            htx,
            keepalive,
            b.timeout,
        ))
    } else {
        let ws = upgrade(&url, tcp, b.timeout, &target).await?;
        tokio::spawn(run_ws(
            ws,
            rx,
            server.clone(),
            shared.clone(),
            htx,
            keepalive,
            b.timeout,
        ))
    };
    Ok(Session {
        out: Out::Ws(tx),
        shared,
        server,
        timeout: b.timeout,
        task,
        heard: hrx,
    })
}

async fn upgrade<S>(
    url: &str,
    io: S,
    timeout: Duration,
    target: &str,
) -> Result<WebSocketStream<S>, OpenError>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    let mut cfg = tokio_tungstenite::tungstenite::protocol::WebSocketConfig::default();
    cfg.max_message_size = Some(MAX_PACKET);
    cfg.max_frame_size = Some(MAX_PACKET);
    let up = tokio_tungstenite::client_async_with_config(url, io, Some(cfg));
    match tokio::time::timeout(timeout, up).await {
        Err(_elapsed) => Err(OpenError::Timeout(target.to_owned())),
        Ok(Err(e)) => {
            // the URL holds the token: name the failure, never the request
            let why = match e {
                WsError::Http(r) => format!("refused: HTTP {} (check the token)", r.status()),
                WsError::Url(_url) => "bad server address".to_owned(),
                other => other.to_string(),
            };
            Err(OpenError::Connect(target.to_owned(), why))
        }
        Ok(Ok((ws, _response))) => Ok(ws),
    }
}

/// Drive a WebSocket session until its first error: frames in, our
/// frames out, a ping every `keepalive`; no frame for three of them ends
/// it.
async fn run_ws<S>(
    mut ws: WebSocketStream<S>,
    mut out: mpsc::Receiver<Vec<u8>>,
    server: Server,
    shared: Arc<Mutex<Shared>>,
    heard: Option<mpsc::Sender<Heard>>,
    keepalive: Duration,
    timeout: Duration,
) where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    use futures_util::{SinkExt, StreamExt};
    use tokio_tungstenite::tungstenite::Message;
    let mut told = Told::new();
    let mut ping = tokio::time::interval(keepalive);
    ping.tick().await;
    let mut last = Instant::now();
    let die = |why: String| lock(&shared).dead = Some(why);
    loop {
        tokio::select! {
            m = ws.next() => match m {
                None => return die("the server closed the connection".into()),
                Some(Err(e)) => return die(e.to_string()),
                Some(Ok(Message::Text(t))) => {
                    last = Instant::now();
                    take(&shared, &server, "websocket", t.as_bytes(), heard.as_ref(), &mut told);
                }
                Some(Ok(Message::Binary(b))) => {
                    last = Instant::now();
                    take(&shared, &server, "websocket", &b, heard.as_ref(), &mut told);
                }
                Some(Ok(Message::Close(_frame))) => {
                    return die("the server closed the connection".into())
                }
                Some(Ok(_)) => last = Instant::now(),
            },
            o = out.recv() => {
                let Some(body) = o else { return };
                let text = String::from_utf8_lossy(&body).into_owned();
                match tokio::time::timeout(timeout, ws.send(Message::text(text))).await {
                    Err(_elapsed) => return die("the server did not take a frame in time".into()),
                    Ok(Err(e)) => return die(e.to_string()),
                    Ok(Ok(())) => {}
                }
            }
            _ = ping.tick() => {
                if last.elapsed() > keepalive * 3 {
                    return die(format!("nothing from the server for {} s", last.elapsed().as_secs()));
                }
                let sent = tokio::time::timeout(timeout, ws.send(Message::Ping(Default::default()))).await;
                if !matches!(sent, Ok(Ok(()))) {
                    return die("the ping was not sent".into());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic, reason = "test code")]
    use super::*;

    /// A WebSocket session goes to no address `outbound` refuses (link-local, metadata).
    #[tokio::test]
    async fn a_websocket_goes_to_no_refused_address() {
        let broker = BrokerCfg {
            host: "169.254.169.254".into(),
            port: 80,
            tls: false,
            ca_pem: String::new(),
            cert_pem: String::new(),
            key_pem: Secret::new(String::new()),
            username: String::new(),
            password: Secret::new("t".to_owned()),
            client_id: String::new(),
            keepalive_s: 30,
            timeout: Duration::from_secs(5),
        };
        let cfg = WsCfg {
            broker: &broker,
            path: "/app",
        };
        let want = wyrm_link_sdk::outbound::resolve(&broker.host, broker.port)
            .await
            .unwrap_err()
            .to_string();
        match open_ws(&cfg, Server::Loriot, false).await {
            Err(OpenError::Connect(_, why)) => assert_eq!(why, want),
            Err(other) => panic!("{other}"),
            Ok(_) => panic!("connected"),
        }
    }

    #[test]
    fn topics_of_both_servers() {
        let cs = Server::ChirpStack {
            prefix: "application".into(),
            application: None,
            protobuf: false,
        };
        assert_eq!(cs.subscriptions(), ["application/+/device/+/event/+"]);
        assert!(cs
            .read(
                "application/a/device/0101010101010101/event/location",
                b"{}"
            )
            .is_none());
        assert!(cs
            .read("application/a/device/x/command/down", b"{}")
            .is_none());
        let e = cs
            .read("application/a/device/0101010101010101/event/join", b"{}")
            .unwrap()
            .unwrap();
        assert_eq!(e.ids.eui.as_deref(), Some("0101010101010101"));
        assert_eq!(e.ids.application.as_deref(), Some("a"));
        let info = br#"{"level": "INFO", "code": "UPLINK_CODEC"}"#;
        assert!(cs
            .read("application/a/device/0101010101010101/event/log", info)
            .is_none());
        let ttn = Server::Ttn {
            user: "app1@ttn".into(),
        };
        assert_eq!(ttn.subscriptions().len(), 3);
        assert!(ttn
            .read("v3/app1@ttn/devices/d1/down/push", b"{}")
            .is_none());
        assert!(ttn.read("v3/app1@ttn/devices/d1/down/ack", b"{}").is_some());
        let (topic, _) = ttn
            .downlink(
                &Ids {
                    device_id: Some("d1".into()),
                    ..Ids::default()
                },
                1,
                false,
                true,
                &decode::DownPayload::Bytes(vec![1]),
            )
            .unwrap();
        assert_eq!(topic, "v3/app1@ttn/devices/d1/down/replace");
        assert_eq!(
            cs.downlink(
                &Ids::default(),
                1,
                false,
                false,
                &decode::DownPayload::Bytes(vec![])
            ),
            Err(DownError::NoApplication)
        );
    }

    #[test]
    fn devices_by_eui_and_id_and_eviction_order() {
        let mut s = Shared::default();
        let ev = |eui: Option<&str>, id: Option<&str>| Event {
            ids: Ids {
                eui: eui.map(str::to_owned),
                device_id: id.map(str::to_owned),
                ..Ids::default()
            },
            body: decode::Body::Uplink(Uplink::default()),
        };
        assert!(s.apply(ev(Some("0000000000000001"), Some("d1")), 1));
        assert!(
            !s.apply(ev(None, Some("d1")), 2),
            "the same device by its id"
        );
        assert_eq!(s.device("d1").map(|d| d.uplinks), Some(2));
        assert_eq!(
            s.device("00-00-00-00-00-00-00-01").map(|d| d.uplinks),
            Some(2)
        );
        assert!(s.apply(ev(None, Some("d2")), 3));
        assert_eq!(s.devices().len(), 2);
    }

    #[test]
    fn templates_and_filters() {
        assert!(check_template("helium/{device_id}/tx").is_ok());
        assert!(check_template("a/+/b").is_err());
        assert!(check_template("a/{name}/b").is_err());
        assert!(check_filter("helium/+/rx").is_ok());
        assert!(check_filter("mqtt/things/#").is_ok());
        assert!(check_filter("a/b+/c").is_err() && check_filter("#/a").is_err());
        let ids = Ids {
            eui: Some("0102030405060a0b".into()),
            ..Ids::default()
        };
        assert_eq!(
            fill("x/{DevEUI}/{dev_eui}", &ids).as_deref(),
            Ok("x/0102030405060A0B/0102030405060a0b")
        );
        assert_eq!(fill("x/{device_id}", &ids), Err(DownError::NoDeviceId));
        let helium = Server::Helium {
            uplink: "helium/+/rx".into(),
            downlink: "helium/{device_id}/tx".into(),
        };
        assert_eq!(
            helium.downlink(
                &ids,
                1,
                false,
                false,
                &decode::DownPayload::Object(Default::default())
            ),
            Err(DownError::NoCodec("Helium"))
        );
    }
}
