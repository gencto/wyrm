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
    },
    Ttn {
        /// `<application id>@<tenant id>` (just the application id on an
        /// open source server): the second level of the topics.
        user: String,
    },
}

/// Why a downlink cannot be sent.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum DownError {
    #[error("the application of this device is not known yet: set application_id on the connection, or wait for its first uplink")]
    NoApplication,
    #[error("this device's DevEUI is not known: name the device by its DevEUI")]
    NoEui,
    #[error("this device's id on The Things Stack is not known yet: name the device by its id, or wait for its first uplink")]
    NoDeviceId,
}

impl Server {
    /// What the session subscribes to.
    pub fn subscriptions(&self) -> Vec<String> {
        match self {
            Server::ChirpStack {
                prefix,
                application,
            } => {
                let app = application.as_deref().unwrap_or("+");
                vec![format!("{prefix}/{app}/device/+/event/+")]
            }
            Server::Ttn { user } => vec![
                format!("v3/{user}/devices/+/up"),
                format!("v3/{user}/devices/+/join"),
                format!("v3/{user}/devices/+/down/+"),
            ],
        }
    }

    /// A message of the server read; `None` when the link does not read
    /// it (another event, a downlink of ours, a ChirpStack log below
    /// warning).
    pub fn read(&self, topic: &str, body: &[u8]) -> Option<Result<Event, decode::EventError>> {
        match self {
            Server::ChirpStack { prefix, .. } => {
                let rest = topic.strip_prefix(prefix.as_str())?.strip_prefix('/')?;
                let mut parts = rest.split('/');
                let app = parts.next()?;
                let (dev, eui, ev, kind) =
                    (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
                if dev != "device" || ev != "event" || parts.next().is_some() {
                    return None;
                }
                let kind = ChirpEvent::from_name(kind)?;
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
            } => {
                let app = application
                    .as_deref()
                    .or(ids.application.as_deref())
                    .ok_or(DownError::NoApplication)?;
                let eui = ids.eui.as_deref().ok_or(DownError::NoEui)?;
                let topic = format!("{prefix}/{app}/device/{eui}/command/down");
                Ok((
                    topic,
                    decode::chirpstack_down(eui, f_port, confirmed, payload),
                ))
            }
            Server::Ttn { user } => {
                let id = ids.device_id.as_deref().ok_or(DownError::NoDeviceId)?;
                let verb = if replace { "replace" } else { "push" };
                let topic = format!("v3/{user}/devices/{id}/down/{verb}");
                Ok((topic, decode::ttn_down(f_port, confirmed, payload)))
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

/// An open session.
pub struct Session {
    pub client: AsyncClient,
    pub shared: Arc<Mutex<Shared>>,
    pub server: Server,
    pub timeout: Duration,
    task: JoinHandle<()>,
    /// Devices heard for the first time, when the connection adds devices.
    pub heard: Option<mpsc::Receiver<Heard>>,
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
        client,
        shared,
        server,
        timeout: c.timeout,
        task,
        heard: rx,
    })
}

/// Drive the event loop until its first error.
async fn run(
    mut el: EventLoop,
    server: Server,
    shared: Arc<Mutex<Shared>>,
    heard: Option<mpsc::Sender<Heard>>,
) {
    // devices told to the framework (a full channel tells again later)
    let mut told: std::collections::HashSet<String> = std::collections::HashSet::new();
    loop {
        match el.poll().await {
            Ok(MqttEvent::Incoming(Packet::Publish(p))) => {
                let now_us = wyrm_core::clock::now_us();
                let read = server.read(&p.topic, &p.payload);
                let mut s = lock(&shared);
                let text = (p.payload.len() <= RECENT_TEXT)
                    .then(|| std::str::from_utf8(&p.payload).ok().map(str::to_owned))
                    .flatten();
                let error = match &read {
                    Some(Err(e)) => Some(e.to_string()),
                    _ => None,
                };
                s.remember(Recent {
                    time_us: now_us,
                    topic: p.topic.clone(),
                    text,
                    size: p.payload.len(),
                    error,
                });
                match read {
                    None => {}
                    Some(Err(e)) => {
                        s.unreadable += 1;
                        tracing::debug!(topic = %p.topic, error = %e, "lorawan: message not read");
                    }
                    Some(Ok(ev)) => {
                        let ids = ev.ids.clone();
                        s.apply(ev, now_us);
                        drop(s);
                        if let (Some(tx), Some(k)) = (&heard, key_of(&ids)) {
                            if !told.contains(&k) && tx.try_send(Heard { ids }).is_ok() {
                                told.insert(k);
                            }
                        }
                    }
                }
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

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic, reason = "test code")]
    use super::*;

    #[test]
    fn topics_of_both_servers() {
        let cs = Server::ChirpStack {
            prefix: "application".into(),
            application: None,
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
}
