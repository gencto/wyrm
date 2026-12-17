//! LoRaWAN connector through a network server, on the driver framework
//! (ADR 0004, ADR 0068).
//!
//! WYRM does not run a LoRaWAN network server: join, session keys, MAC
//! commands, ADR and deduplication stay with ChirpStack or The Things
//! Stack. The link is a client of the server's MQTT integration
//! ([`net`]): it hears the application's events, keeps what they said of
//! each device, and sends downlinks back the same way ([`event`]).
//!
//! Tree: `<conn>/<device>/[<folder>/…]<point>`.
//!
//! * A connection is one session with the server's integration: MQTT for
//!   a [`ChirpConn`] (ChirpStack v4, one application or all the user may
//!   read), a [`TtnConn`] (The Things Stack v3, one application), a
//!   [`HeliumConn`] (the Helium Console) or a [`ThingParkConn`] (Actility
//!   IoT Flow), the application WebSocket for a [`LoriotConn`].
//! * A device ([`Dev`]) is one end device, by DevEUI or by the server's
//!   device id. With `add_devices` on, a device heard for the first time
//!   is added by itself (ADR 0059 arrivals).
//! * A point ([`Point`]) is one field: of the payload as the server's codec
//!   decoded it (`decoded.<path>`), a number laid out in the frame's bytes
//!   (`bytes` with `byte` and `dtype`), the raw `payload`, radio and frame
//!   metadata (`rssi`, `snr`, `f_cnt`, …), the device's `battery`, its
//!   `downlink_state` and `last_error`, or a writable `downlink`.
//!
//! **Values are events.** The session's task keeps the last uplink of each
//! device (and of each port); the framework's poll reads that table every
//! [`TICK`] and sends nothing to the server. A point has no value until
//! its device's first uplink on this session (the servers retain nothing).
//! A device with `expect_s` that sends nothing for that long tells every
//! point once (`uncertain/stale`); after twice that long the points are
//! `bad/comm_fail` and the device `Failed`, until its next uplink.
//!
//! **Downlinks** are writes of a `downlink` point (or the device action
//! `send_downlink`): the value (hex, an object for the server's codec, or a
//! number in `dtype`) is published to the server, which queues it for the
//! device's next receive window. The point shows the value once it is
//! handed over; `downlink_state` follows the server's events (queued, sent,
//! acknowledged, not acknowledged, failed).
//!
//! Driver actions: connection `seen_devices`, `recent_events` (config: the
//! whole application) and `connection_info` (read); device `last_uplink`
//! (read), `send_downlink` (write) and `create_points` (config: a folder of
//! points made from the device's last uplink, ADR 0059 `reads_folder`).
//! With the server's management API (`api_url`, `api_key`; ChirpStack and
//! The Things Stack, [`api`]): `lns_devices`, `import_devices` (the
//! application's devices added through the arrivals path) and, on
//! ChirpStack, `create_lns_device` (config, off the owner task).

#![forbid(unsafe_code)]

pub mod api;
pub mod decode;
pub mod field;
pub mod net;
pub mod proto;
#[cfg(feature = "sim")]
pub mod sim;
#[cfg(feature = "sim")]
pub mod sim_api;

use decode::{DownPayload, DownState, Ids};
use field::{Dtype, Meta, Source};
use net::{lock, BrokerCfg, Seen, Server, Session};
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::Duration;
use tokio::time::Instant;
use wyrm_core::meta::{ActionResult, Writable};
use wyrm_core::{ActionMeta, NodeMeta, Perm, Status, TypeCode, Value};
use wyrm_link_sdk::driver::branch::{Level as BLevel, Node};
use wyrm_link_sdk::driver::params::{field as pf, ParamSpec};
// Traits (type namespace) beside the derive macros of the same name.
use wyrm_link_sdk::driver::{
    Arrival, Driver, DriverError, FolderImport, Framework, Later, Level, ParamEnum, Params,
    PointId, Target,
};
use wyrm_link_sdk::{Args, LinkError, ParamEnum, Params, Secret};

/// The `lorawan` link: the framework running [`LorawanDriver`].
pub type Lorawan = Framework<LorawanDriver>;

/// How often the framework reads the table of what was heard.
pub const TICK: Duration = Duration::from_millis(200);
/// How often a device checks that the session is still there.
const PING: Duration = Duration::from_secs(2);
/// How long after a session opens devices heard are first told to the
/// framework: the devices of the tree have polled by then.
const CLAIM: Duration = Duration::from_secs(1);
/// The longest application payload of a LoRaWAN frame (DR with the
/// largest frame in any region).
pub const MAX_FRAME: usize = 242;
/// Points `create_points` makes at most.
pub const MAX_CREATED: usize = 200;

fn bad(name: &str, what: impl std::fmt::Display) -> LinkError {
    LinkError::invalid_parameter(format!("{name}: {what}"))
}

fn is_loopback(host: &str) -> bool {
    host.eq_ignore_ascii_case("localhost")
        || host
            .trim_start_matches('[')
            .trim_end_matches(']')
            .parse::<std::net::IpAddr>()
            .is_ok_and(|a| a.is_loopback())
}

// ---------- connections ----------

/// The MQTT fields both kinds share.
#[derive(Debug, Clone)]
pub struct Common {
    pub host: String,
    pub port: u16,
    pub tls: bool,
    pub ca_pem: String,
    pub cert_pem: String,
    key_pem: Secret,
    pub username: String,
    password: Secret,
    pub client_id: String,
    pub keepalive_s: u16,
    pub timeout_ms: u32,
    pub add_devices: bool,
    pub max_devices: u32,
}

impl Common {
    fn schema(
        port: u16,
        tls: bool,
        user: &'static str,
        user_desc: &'static str,
        password_desc: &'static str,
    ) -> Vec<ParamSpec> {
        vec![
            ParamSpec::new("host", TypeCode::String)
                .placeholder("eu1.cloud.thethings.network")
                .desc("the MQTT server of the network server's integration")
                .display("Host")
                .dest(),
            ParamSpec::new("port", TypeCode::Number)
                .default(u64::from(port))
                .bounds(1.0, 65535.0)
                .display("Port")
                .dest(),
            ParamSpec::new("tls", TypeCode::Bool)
                .default(tls)
                .display("TLS")
                .dest(),
            ParamSpec::new("ca_pem", TypeCode::String)
                .default("")
                .editor(wyrm_core::meta::Editor::Textarea)
                .desc("PEM CA certificates; empty: the system's roots")
                .display("CA certificates (PEM)")
                .dest(),
            ParamSpec::new("cert_pem", TypeCode::String)
                .default("")
                .editor(wyrm_core::meta::Editor::Textarea)
                .desc("client certificate for mutual TLS (ChirpStack can make one per application)")
                .display("Client certificate (PEM)"),
            ParamSpec::new("key_pem", TypeCode::String)
                .default("")
                .secret()
                .desc("private key of the client certificate")
                .display("Client key (PEM)"),
            ParamSpec::new("username", TypeCode::String)
                .default("")
                .placeholder(user)
                .desc(user_desc)
                .display("Username"),
            ParamSpec::new("password", TypeCode::String)
                .default("")
                .secret()
                .desc(password_desc)
                .display("Password"),
            ParamSpec::new("client_id", TypeCode::String)
                .default("")
                .desc("empty: wyrm-<random> on each connect")
                .display("Client ID"),
            ParamSpec::new("keepalive_s", TypeCode::Number)
                .default(30u64)
                .bounds(5.0, 3600.0)
                .display("Keep-alive (s)"),
            ParamSpec::new("timeout_ms", TypeCode::Number)
                .default(5000u64)
                .bounds(500.0, 60_000.0)
                .desc("bound on connecting, subscribing and handing over a downlink")
                .display("Timeout (ms)"),
            ParamSpec::new("add_devices", TypeCode::Bool)
                .default(false)
                .desc("a device heard for the first time is added to the tree by itself")
                .display("Add devices"),
            ParamSpec::new("max_devices", TypeCode::Number)
                .default(1000u64)
                .bounds(1.0, 10_000.0)
                .desc("devices added by themselves at most")
                .display("Devices at most"),
        ]
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<Common> {
        let c = Common {
            host: pf::string(m, "host")?.trim().to_owned(),
            port: pf::int(m, "port")?,
            tls: pf::bool(m, "tls")?,
            ca_pem: pf::string(m, "ca_pem")?,
            cert_pem: pf::string(m, "cert_pem")?,
            key_pem: Secret::new(pf::string(m, "key_pem")?),
            username: pf::string(m, "username")?.trim().to_owned(),
            password: Secret::new(pf::string(m, "password")?),
            client_id: pf::string(m, "client_id")?.trim().to_owned(),
            keepalive_s: pf::int(m, "keepalive_s")?,
            timeout_ms: pf::int(m, "timeout_ms")?,
            add_devices: pf::bool(m, "add_devices")?,
            max_devices: pf::int(m, "max_devices")?,
        };
        if c.host.is_empty() {
            return Err(bad("host", "required"));
        }
        if c.client_id.len() > 64 {
            return Err(bad("client_id", "at most 64 bytes"));
        }
        if !c.tls && !(c.ca_pem.trim().is_empty() && c.cert_pem.trim().is_empty()) {
            return Err(bad("tls", "ca_pem and cert_pem only with tls"));
        }
        if c.cert_pem.trim().is_empty() != c.key_pem.expose().is_empty() {
            return Err(bad("cert_pem", "cert_pem and key_pem go together"));
        }
        if !c.password.expose().is_empty() {
            if c.password.expose_str().is_none() {
                return Err(bad("password", "must be UTF-8"));
            }
            if c.username.is_empty() {
                return Err(bad("username", "required with a password"));
            }
            if !c.tls && !is_loopback(&c.host) {
                return Err(bad(
                    "tls",
                    "a password is never sent in plaintext to a host that is not loopback",
                ));
            }
        }
        if c.tls && !(c.ca_pem.trim().is_empty() && c.cert_pem.trim().is_empty()) {
            // a bad PEM is an edit error, not a connect failure
            net::tls_config(&c.broker()).map_err(|e| bad("tls", e))?;
        }
        Ok(c)
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        let secret = |s: &Secret| Value::Str(s.expose_str().unwrap_or_default().to_owned());
        BTreeMap::from([
            ("host".into(), Value::Str(self.host.clone())),
            ("port".into(), Value::UInt(self.port.into())),
            ("tls".into(), Value::Bool(self.tls)),
            ("ca_pem".into(), Value::Str(self.ca_pem.clone())),
            ("cert_pem".into(), Value::Str(self.cert_pem.clone())),
            ("key_pem".into(), secret(&self.key_pem)),
            ("username".into(), Value::Str(self.username.clone())),
            ("password".into(), secret(&self.password)),
            ("client_id".into(), Value::Str(self.client_id.clone())),
            ("keepalive_s".into(), Value::UInt(self.keepalive_s.into())),
            ("timeout_ms".into(), Value::UInt(self.timeout_ms.into())),
            ("add_devices".into(), Value::Bool(self.add_devices)),
            ("max_devices".into(), Value::UInt(self.max_devices.into())),
        ])
    }

    fn broker(&self) -> BrokerCfg {
        BrokerCfg {
            host: self.host.clone(),
            port: self.port,
            tls: self.tls,
            ca_pem: self.ca_pem.clone(),
            cert_pem: self.cert_pem.clone(),
            key_pem: self.key_pem.clone(),
            username: self.username.clone(),
            password: self.password.clone(),
            client_id: self.client_id.clone(),
            keepalive_s: self.keepalive_s,
            timeout: Duration::from_millis(self.timeout_ms.into()),
        }
    }
}

/// The network server's management API, for provisioning (ADR 0068
/// amendment 3): off while `api_url` is empty.
#[derive(Debug, Clone)]
pub struct LnsApi {
    pub url: String,
    key: Secret,
}

impl LnsApi {
    fn schema(placeholder: &'static str, key_desc: &'static str) -> [ParamSpec; 2] {
        [
            ParamSpec::new("api_url", TypeCode::String)
                .default("")
                .placeholder(placeholder)
                .desc("the server's API for listing and creating devices; empty: none")
                .display("API URL")
                .dest(),
            ParamSpec::new("api_key", TypeCode::String)
                .default("")
                .secret()
                .desc(key_desc)
                .display("API key"),
        ]
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<LnsApi> {
        let a = LnsApi {
            url: pf::string(m, "api_url")?.trim().to_owned(),
            key: Secret::new(pf::string(m, "api_key")?.trim().to_owned()),
        };
        if a.url.is_empty() {
            if !a.key.expose().is_empty() {
                return Err(bad("api_key", "only with an api_url"));
            }
            return Ok(a);
        }
        let u = api::parse_url(&a.url).map_err(|e| bad("api_url", e))?;
        if a.key.expose().is_empty() {
            return Err(bad("api_key", "required with an api_url"));
        }
        let ok = a.key.expose().iter().all(u8::is_ascii_graphic);
        if !ok {
            return Err(bad("api_key", "printable ASCII without spaces"));
        }
        if !u.tls && !is_loopback(&u.url.host.text()) {
            return Err(bad(
                "api_url",
                "the API key is never sent in plaintext to a host that is not loopback: https",
            ));
        }
        Ok(a)
    }

    fn to_map(&self, m: &mut BTreeMap<String, Value>) {
        m.insert("api_url".into(), Value::Str(self.url.clone()));
        m.insert(
            "api_key".into(),
            Value::Str(self.key.expose_str().unwrap_or_default().to_owned()),
        );
    }

    /// The client; `None` while off. `ca_pem` (the connection's) is
    /// trusted beside the system's roots.
    fn client(
        &self,
        ca_pem: &str,
        timeout: Duration,
        flavor: api::Flavor,
    ) -> Result<Option<api::Api>, String> {
        if self.url.is_empty() {
            return Ok(None);
        }
        let tls = api::tls_config(ca_pem).map_err(|e| e.to_string())?;
        api::Api::new(
            &self.url,
            self.key.clone(),
            Some(std::sync::Arc::new(tls)),
            timeout,
            flavor,
        )
        .map(Some)
        .map_err(|e| e.to_string())
    }
}

/// The encoding of ChirpStack's MQTT integration (its `marshaler`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, ParamEnum)]
pub enum Marshaler {
    Json,
    Protobuf,
}

/// A ChirpStack v4 MQTT integration.
#[derive(Debug, Clone)]
pub struct ChirpConn {
    pub common: Common,
    /// Empty: every application the user may read.
    pub application_id: String,
    pub topic_prefix: String,
    pub marshaler: Marshaler,
    pub api: LnsApi,
}

impl PartialEq for ChirpConn {
    fn eq(&self, o: &Self) -> bool {
        self.to_map() == o.to_map()
    }
}

impl Params for ChirpConn {
    fn schema() -> Vec<ParamSpec> {
        let mut s = Common::schema(
            1883,
            false,
            "",
            "as the MQTT server of ChirpStack asks (empty: none)",
            "kept sealed by the link",
        );
        s.push(
            ParamSpec::new("application_id", TypeCode::String)
                .default("")
                .placeholder("17c82e96-be03-4f38-aef3-f83d48582d97")
                .desc("the application's id (a UUID); empty: every application the user may read")
                .display("Application ID"),
        );
        s.push(
            ParamSpec::new("topic_prefix", TypeCode::String)
                .default("application")
                .desc("the first level of the integration's topics")
                .display("Topic prefix"),
        );
        s.push(
            ParamSpec::new("marshaler", TypeCode::String)
                .default("json")
                .one_of(Marshaler::NAMES)
                .desc("as the integration's marshaler in chirpstack.toml: json or protobuf")
                .display("Encoding"),
        );
        s.extend(LnsApi::schema(
            "https://chirpstack.example.com:8090",
            "an API key of ChirpStack (kept sealed by the link); for creating devices one of the tenant",
        ));
        s
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<Self> {
        let c = ChirpConn {
            common: Common::from_map(m)?,
            application_id: pf::string(m, "application_id")?.trim().to_owned(),
            topic_prefix: pf::string(m, "topic_prefix")?.trim().to_owned(),
            marshaler: pf::enumv(m, "marshaler")?,
            api: LnsApi::from_map(m)?,
        };
        if !c.application_id.is_empty() && !decode::topic_level(&c.application_id) {
            return Err(bad("application_id", "one topic level: no / + # or NUL"));
        }
        if !decode::topic_level(&c.topic_prefix) {
            return Err(bad("topic_prefix", "one topic level: no / + # or NUL"));
        }
        Ok(c)
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        let mut m = self.common.to_map();
        m.insert(
            "application_id".into(),
            Value::Str(self.application_id.clone()),
        );
        m.insert("topic_prefix".into(), Value::Str(self.topic_prefix.clone()));
        m.insert("marshaler".into(), Value::from(self.marshaler.name()));
        self.api.to_map(&mut m);
        m
    }
}

/// A The Things Stack v3 MQTT server (The Things Network, Cloud,
/// Enterprise, open source).
#[derive(Debug, Clone)]
pub struct TtnConn {
    pub common: Common,
    pub api: LnsApi,
}

impl PartialEq for TtnConn {
    fn eq(&self, o: &Self) -> bool {
        self.to_map() == o.to_map()
    }
}

impl Params for TtnConn {
    fn schema() -> Vec<ParamSpec> {
        let mut s = Common::schema(
            8883,
            true,
            "my-app@ttn",
            "<application id>@<tenant id> (ttn on The Things Network); the application id alone on an open source server",
            "an API key of the application with the right to read and write traffic (kept sealed by the link)",
        );
        s.extend(LnsApi::schema(
            "https://eu1.cloud.thethings.network",
            "an API key with the right to read the application's devices (kept sealed by the link; the MQTT password's key may have it)",
        ));
        s
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<Self> {
        let common = Common::from_map(m)?;
        if !decode::topic_level(&common.username) {
            return Err(bad(
                "username",
                "required: <application id>@<tenant id>, one topic level",
            ));
        }
        Ok(TtnConn {
            common,
            api: LnsApi::from_map(m)?,
        })
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        let mut m = self.common.to_map();
        self.api.to_map(&mut m);
        m
    }
}

/// The topics of an integration whose topics the operator sets
/// (Helium, ThingPark).
fn topic_params(uplink: &'static str, downlink: &'static str) -> [ParamSpec; 2] {
    [
        ParamSpec::new("uplink_topic", TypeCode::String)
            .default(uplink)
            .desc("the MQTT filter the integration publishes the uplinks on")
            .display("Uplink topic"),
        ParamSpec::new("downlink_topic", TypeCode::String)
            .default(downlink)
            .desc("where a downlink goes; {device_id}, {dev_eui} and {DevEUI} are the device's")
            .display("Downlink topic"),
    ]
}

/// The two topics of a [`HeliumConn`] or a [`ThingParkConn`], checked.
fn topics_of(m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<(String, String)> {
    let up = pf::string(m, "uplink_topic")?.trim().to_owned();
    let down = pf::string(m, "downlink_topic")?.trim().to_owned();
    net::check_filter(&up).map_err(|e| bad("uplink_topic", e))?;
    net::check_template(&down).map_err(|e| bad("downlink_topic", e))?;
    Ok((up, down))
}

/// A Helium Console MQTT integration.
#[derive(Debug, Clone)]
pub struct HeliumConn {
    pub common: Common,
    pub uplink_topic: String,
    pub downlink_topic: String,
}

impl PartialEq for HeliumConn {
    fn eq(&self, o: &Self) -> bool {
        self.to_map() == o.to_map()
    }
}

impl Params for HeliumConn {
    fn schema() -> Vec<ParamSpec> {
        let mut s = Common::schema(
            8883,
            true,
            "",
            "the MQTT broker's user that the Console's integration publishes with",
            "kept sealed by the link",
        );
        s.extend(topic_params("helium/+/rx", "helium/{device_id}/tx"));
        s
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<Self> {
        let (uplink_topic, downlink_topic) = topics_of(m)?;
        Ok(HeliumConn {
            common: Common::from_map(m)?,
            uplink_topic,
            downlink_topic,
        })
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        let mut m = self.common.to_map();
        m.insert("uplink_topic".into(), Value::Str(self.uplink_topic.clone()));
        m.insert(
            "downlink_topic".into(),
            Value::Str(self.downlink_topic.clone()),
        );
        m
    }
}

/// ThingPark (Actility) IoT Flow's MQTT connector.
#[derive(Debug, Clone)]
pub struct ThingParkConn {
    pub common: Common,
    pub uplink_topic: String,
    pub downlink_topic: String,
}

impl PartialEq for ThingParkConn {
    fn eq(&self, o: &Self) -> bool {
        self.to_map() == o.to_map()
    }
}

impl Params for ThingParkConn {
    fn schema() -> Vec<ParamSpec> {
        let mut s = Common::schema(
            8883,
            true,
            "",
            "the MQTT broker's user of the IoT Flow connection",
            "kept sealed by the link",
        );
        s.extend(topic_params(
            "mqtt/things/+/uplink",
            "mqtt/things/{DevEUI}/downlink",
        ));
        s
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<Self> {
        let (uplink_topic, downlink_topic) = topics_of(m)?;
        Ok(ThingParkConn {
            common: Common::from_map(m)?,
            uplink_topic,
            downlink_topic,
        })
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        let mut m = self.common.to_map();
        m.insert("uplink_topic".into(), Value::Str(self.uplink_topic.clone()));
        m.insert(
            "downlink_topic".into(),
            Value::Str(self.downlink_topic.clone()),
        );
        m
    }
}

/// A Loriot application server's WebSocket (`wss://<server>/app?token=`).
#[derive(Debug, Clone)]
pub struct LoriotConn {
    pub host: String,
    pub port: u16,
    pub tls: bool,
    pub ca_pem: String,
    pub path: String,
    token: Secret,
    pub keepalive_s: u16,
    pub timeout_ms: u32,
    pub add_devices: bool,
    pub max_devices: u32,
}

impl PartialEq for LoriotConn {
    fn eq(&self, o: &Self) -> bool {
        self.to_map() == o.to_map()
    }
}

impl LoriotConn {
    fn broker(&self) -> BrokerCfg {
        BrokerCfg {
            host: self.host.clone(),
            port: self.port,
            tls: self.tls,
            ca_pem: self.ca_pem.clone(),
            cert_pem: String::new(),
            key_pem: Secret::new(String::new()),
            username: String::new(),
            password: self.token.clone(),
            client_id: String::new(),
            keepalive_s: self.keepalive_s,
            timeout: Duration::from_millis(self.timeout_ms.into()),
        }
    }
}

impl Params for LoriotConn {
    fn schema() -> Vec<ParamSpec> {
        vec![
            ParamSpec::new("host", TypeCode::String)
                .placeholder("eu1.loriot.io")
                .desc("the Loriot server")
                .display("Host")
                .dest(),
            ParamSpec::new("port", TypeCode::Number)
                .default(443u64)
                .bounds(1.0, 65535.0)
                .display("Port")
                .dest(),
            ParamSpec::new("tls", TypeCode::Bool)
                .default(true)
                .display("TLS")
                .dest(),
            ParamSpec::new("ca_pem", TypeCode::String)
                .default("")
                .editor(wyrm_core::meta::Editor::Textarea)
                .desc("PEM CA certificates; empty: the system's roots")
                .display("CA certificates (PEM)")
                .dest(),
            ParamSpec::new("path", TypeCode::String)
                .default("/app")
                .desc("the WebSocket's path on the server")
                .display("Path")
                .dest(),
            ParamSpec::new("token", TypeCode::String)
                .default("")
                .secret()
                .desc("an authentication token of the application (Applications ▸ Access Tokens), kept sealed by the link")
                .display("Token"),
            ParamSpec::new("keepalive_s", TypeCode::Number)
                .default(30u64)
                .bounds(5.0, 3600.0)
                .desc("a ping this often; nothing heard for three of them ends the session")
                .display("Keep-alive (s)"),
            ParamSpec::new("timeout_ms", TypeCode::Number)
                .default(5000u64)
                .bounds(500.0, 60_000.0)
                .desc("bound on connecting and handing over a downlink")
                .display("Timeout (ms)"),
            ParamSpec::new("add_devices", TypeCode::Bool)
                .default(false)
                .desc("a device heard for the first time is added to the tree by itself")
                .display("Add devices"),
            ParamSpec::new("max_devices", TypeCode::Number)
                .default(1000u64)
                .bounds(1.0, 10_000.0)
                .desc("devices added by themselves at most")
                .display("Devices at most"),
        ]
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<Self> {
        let c = LoriotConn {
            host: pf::string(m, "host")?.trim().to_owned(),
            port: pf::int(m, "port")?,
            tls: pf::bool(m, "tls")?,
            ca_pem: pf::string(m, "ca_pem")?,
            path: pf::string(m, "path")?.trim().to_owned(),
            token: Secret::new(pf::string(m, "token")?),
            keepalive_s: pf::int(m, "keepalive_s")?,
            timeout_ms: pf::int(m, "timeout_ms")?,
            add_devices: pf::bool(m, "add_devices")?,
            max_devices: pf::int(m, "max_devices")?,
        };
        if c.host.is_empty() {
            return Err(bad("host", "required"));
        }
        let path_ok = c.path.starts_with('/')
            && c.path.len() <= 256
            && c.path
                .bytes()
                .all(|b| b.is_ascii_graphic() && !matches!(b, b'?' | b'#'));
        if !path_ok {
            return Err(bad("path", "starts with /, no spaces, ? or #"));
        }
        if c.token.expose().is_empty() {
            return Err(bad("token", "required"));
        }
        if !c.tls && !is_loopback(&c.host) {
            return Err(bad(
                "tls",
                "the token is never sent in plaintext to a host that is not loopback",
            ));
        }
        if !c.tls && !c.ca_pem.trim().is_empty() {
            return Err(bad("tls", "ca_pem only with tls"));
        }
        if c.tls && !c.ca_pem.trim().is_empty() {
            net::tls_config(&c.broker()).map_err(|e| bad("tls", e))?;
        }
        Ok(c)
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        BTreeMap::from([
            ("host".into(), Value::Str(self.host.clone())),
            ("port".into(), Value::UInt(self.port.into())),
            ("tls".into(), Value::Bool(self.tls)),
            ("ca_pem".into(), Value::Str(self.ca_pem.clone())),
            ("path".into(), Value::Str(self.path.clone())),
            (
                "token".into(),
                Value::Str(self.token.expose_str().unwrap_or_default().to_owned()),
            ),
            ("keepalive_s".into(), Value::UInt(self.keepalive_s.into())),
            ("timeout_ms".into(), Value::UInt(self.timeout_ms.into())),
            ("add_devices".into(), Value::Bool(self.add_devices)),
            ("max_devices".into(), Value::UInt(self.max_devices.into())),
        ])
    }
}

/// A connection: one MQTT session with a network server.
#[derive(Debug, Clone, PartialEq, Params)]
pub enum Conn {
    #[param(name = "chirpstack_connection", display = "ChirpStack connection")]
    ChirpStack(ChirpConn),
    #[param(name = "ttn_connection", display = "The Things Stack connection")]
    Ttn(TtnConn),
    #[param(name = "helium_connection", display = "Helium connection")]
    Helium(HeliumConn),
    #[param(name = "thingpark_connection", display = "ThingPark connection")]
    ThingPark(ThingParkConn),
    #[param(name = "loriot_connection", display = "Loriot connection")]
    Loriot(LoriotConn),
}

impl Conn {
    /// The MQTT fields; `None` for a WebSocket (Loriot).
    fn mqtt(&self) -> Option<&Common> {
        match self {
            Conn::ChirpStack(c) => Some(&c.common),
            Conn::Ttn(c) => Some(&c.common),
            Conn::Helium(c) => Some(&c.common),
            Conn::ThingPark(c) => Some(&c.common),
            Conn::Loriot(_) => None,
        }
    }

    fn add_devices(&self) -> bool {
        match (self, self.mqtt()) {
            (_, Some(c)) => c.add_devices,
            (Conn::Loriot(c), None) => c.add_devices,
            _ => false,
        }
    }

    fn max_devices(&self) -> u32 {
        match (self, self.mqtt()) {
            (_, Some(c)) => c.max_devices,
            (Conn::Loriot(c), None) => c.max_devices,
            _ => 1000,
        }
    }

    fn timeout_ms(&self) -> u32 {
        match (self, self.mqtt()) {
            (_, Some(c)) => c.timeout_ms,
            (Conn::Loriot(c), None) => c.timeout_ms,
            _ => 5000,
        }
    }

    fn server(&self) -> Server {
        match self {
            Conn::ChirpStack(c) => Server::ChirpStack {
                prefix: c.topic_prefix.clone(),
                application: (!c.application_id.is_empty()).then(|| c.application_id.clone()),
                protobuf: c.marshaler == Marshaler::Protobuf,
            },
            Conn::Ttn(c) => Server::Ttn {
                user: c.common.username.clone(),
            },
            Conn::Helium(c) => Server::Helium {
                uplink: c.uplink_topic.clone(),
                downlink: c.downlink_topic.clone(),
            },
            Conn::ThingPark(c) => Server::ThingPark {
                uplink: c.uplink_topic.clone(),
                downlink: c.downlink_topic.clone(),
            },
            Conn::Loriot(_) => Server::Loriot,
        }
    }

    fn timeout(&self) -> Duration {
        Duration::from_millis(self.timeout_ms().into())
    }

    /// The management API's client; `None` for a server without one or
    /// while `api_url` is empty.
    fn api(&self) -> Result<Option<api::Api>, String> {
        match self {
            Conn::ChirpStack(c) => {
                c.api
                    .client(&c.common.ca_pem, self.timeout(), api::Flavor::ChirpStack)
            }
            Conn::Ttn(c) => {
                // the application of `<app>@<tenant>`
                let app = c
                    .common
                    .username
                    .split_once('@')
                    .map_or(c.common.username.as_str(), |(a, _)| a);
                let flavor = api::Flavor::Ttn {
                    app: app.to_owned(),
                };
                c.api.client(&c.common.ca_pem, self.timeout(), flavor)
            }
            _ => Ok(None),
        }
    }

    fn has_api(&self) -> bool {
        match self {
            Conn::ChirpStack(c) => !c.api.url.is_empty(),
            Conn::Ttn(c) => !c.api.url.is_empty(),
            _ => false,
        }
    }

    /// The application a ChirpStack connection follows (empty: all).
    fn application(&self) -> Option<&str> {
        match self {
            Conn::ChirpStack(c) => {
                (!c.application_id.is_empty()).then_some(c.application_id.as_str())
            }
            _ => None,
        }
    }
}

// ---------- devices ----------

/// The fields of a device.
#[derive(Debug, Clone, PartialEq, Params)]
pub struct DevFields {
    #[param(
        display = "Device",
        placeholder = "70b3d57ed0001234",
        desc = "the DevEUI (16 hex digits), or the device's id on The Things Stack"
    )]
    pub device: String,
    #[param(
        default = 0,
        min = 0,
        max = 604_800,
        display = "Expected uplink interval (s)",
        desc = "no uplink for this long makes the points stale, twice this long bad; 0: never"
    )]
    pub expect_s: u32,
}

/// One end device.
#[derive(Debug, Clone, PartialEq)]
pub struct Dev {
    pub p: DevFields,
}

impl Dev {
    /// Who the device is, as far as its name tells.
    fn ids(&self) -> Ids {
        match decode::eui(&self.p.device) {
            Some(eui) => Ids {
                eui: Some(eui),
                ..Ids::default()
            },
            None => Ids {
                device_id: Some(self.p.device.clone()),
                ..Ids::default()
            },
        }
    }
}

impl Params for Dev {
    fn schema() -> Vec<ParamSpec> {
        DevFields::schema()
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<Self> {
        let mut p = DevFields::from_map(m)?;
        p.device = match decode::eui(&p.device) {
            Some(eui) => eui,
            None => p.device.trim().to_owned(),
        };
        if !decode::topic_level(&p.device) {
            return Err(bad(
                "device",
                "a DevEUI, or a device id that is one topic level (no / + # or NUL)",
            ));
        }
        Ok(Dev { p })
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        self.p.to_map()
    }
}

// ---------- points ----------

/// What a decoded field is taken as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ParamEnum)]
pub enum ValueType {
    /// As the decoder wrote it: a number, text, a boolean, an object.
    Auto,
    Number,
    String,
    Bool,
}

/// What a written value is, for a `downlink` point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ParamEnum)]
pub enum DownFormat {
    /// The frame's bytes as hex text.
    Hex,
    /// An object the server's payload codec encodes.
    Json,
    /// A number laid out as `dtype` (with `scale` and `offset` undone).
    Number,
}

/// One point. Hand-written `Params`: the field is parsed, and the rules
/// cross fields.
#[derive(Debug, Clone, PartialEq)]
pub struct Point {
    pub source: Source,
    pub f_port: u8,
    pub byte: u8,
    pub dtype: Dtype,
    pub scale: f64,
    pub offset: f64,
    pub value_type: ValueType,
    pub unit: String,
    pub format: DownFormat,
    pub confirmed: bool,
}

impl Point {
    fn is_downlink(&self) -> bool {
        self.source == Source::Meta(Meta::Downlink)
    }

    fn linear(&self) -> bool {
        self.scale != 1.0 || self.offset != 0.0
    }

    /// A point of `field` on `f_port`, every other param at its default.
    fn of(field: &str, f_port: u8) -> wyrm_link_sdk::Result<Point> {
        let m = BTreeMap::from([
            ("field".to_owned(), Value::Str(field.to_owned())),
            ("f_port".to_owned(), Value::UInt(f_port.into())),
        ]);
        Point::from_value(&Value::Map(m))
    }
}

impl Params for Point {
    fn schema() -> Vec<ParamSpec> {
        vec![
            ParamSpec::new("field", TypeCode::String)
                .placeholder("decoded.temperature")
                .desc("decoded.<path> of the decoded payload, bytes, payload, rssi, snr, f_cnt, battery, downlink …")
                .display("Field"),
            ParamSpec::new("f_port", TypeCode::Number)
                .default(0u64)
                .bounds(0.0, 223.0)
                .desc("only uplinks on this port (0: any); the port of a downlink")
                .display("FPort"),
            ParamSpec::new("byte", TypeCode::Number)
                .default(0u64)
                .bounds(0.0, 241.0)
                .desc("where the number starts in the payload (bytes, or a downlink number)")
                .display("Byte"),
            ParamSpec::new("dtype", TypeCode::String)
                .default("u8")
                .one_of(Dtype::NAMES)
                .desc("the number's type; big-endian unless it ends in le")
                .display("Data type"),
            ParamSpec::new("scale", TypeCode::Number)
                .default(1.0)
                .desc("value = raw × scale + offset")
                .display("Scale"),
            ParamSpec::new("offset", TypeCode::Number)
                .default(0.0)
                .display("Offset"),
            ParamSpec::new("value_type", TypeCode::String)
                .default("auto")
                .one_of(ValueType::NAMES)
                .desc("what a decoded field is taken as")
                .display("Value type"),
            ParamSpec::new("unit", TypeCode::String)
                .default("")
                .display("Unit"),
            ParamSpec::new("format", TypeCode::String)
                .default("hex")
                .one_of(DownFormat::NAMES)
                .desc("what a downlink point takes: hex bytes, an object for the server's codec, a number")
                .display("Downlink format"),
            ParamSpec::new("confirmed", TypeCode::Bool)
                .default(false)
                .desc("a downlink asks the device to acknowledge it")
                .display("Confirmed"),
        ]
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<Self> {
        let source = Source::parse(&pf::string(m, "field")?).map_err(|e| bad("field", e))?;
        let p = Point {
            source,
            f_port: pf::int(m, "f_port")?,
            byte: pf::int(m, "byte")?,
            dtype: pf::enumv(m, "dtype")?,
            scale: pf::f64(m, "scale")?,
            offset: pf::f64(m, "offset")?,
            value_type: pf::enumv(m, "value_type")?,
            unit: pf::string(m, "unit")?.trim().to_owned(),
            format: pf::enumv(m, "format")?,
            confirmed: pf::bool(m, "confirmed")?,
        };
        if !p.scale.is_finite() || p.scale == 0.0 {
            return Err(bad("scale", "a finite number, not 0"));
        }
        if !p.offset.is_finite() {
            return Err(bad("offset", "a finite number"));
        }
        let uses_bytes = p.source == Source::Meta(Meta::Bytes)
            || (p.is_downlink() && p.format == DownFormat::Number);
        if uses_bytes && usize::from(p.byte) + p.dtype.size() > MAX_FRAME {
            return Err(bad(
                "byte",
                format!(
                    "{} bytes of {} from byte {} pass the end of a frame ({MAX_FRAME} bytes)",
                    p.dtype.size(),
                    p.dtype.name(),
                    p.byte
                ),
            ));
        }
        if p.is_downlink() && p.f_port == 0 {
            return Err(bad("f_port", "a downlink goes to a port from 1 to 223"));
        }
        Ok(p)
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        BTreeMap::from([
            ("field".into(), Value::Str(self.source.text())),
            ("f_port".into(), Value::UInt(self.f_port.into())),
            ("byte".into(), Value::UInt(self.byte.into())),
            ("dtype".into(), Value::from(self.dtype.name())),
            ("scale".into(), Value::Float(self.scale)),
            ("offset".into(), Value::Float(self.offset)),
            ("value_type".into(), Value::from(self.value_type.name())),
            ("unit".into(), Value::Str(self.unit.clone())),
            ("format".into(), Value::from(self.format.name())),
            ("confirmed".into(), Value::Bool(self.confirmed)),
        ])
    }
}

/// A whole number as an integer value, anything else as a float.
fn number_value(f: f64) -> Value {
    if f.fract() == 0.0 && f.abs() < 9.0e15 {
        if let Ok(i) = format!("{f:.0}").parse::<i64>() {
            return Value::from(i);
        }
    }
    Value::Float(f)
}

fn coerce(v: Value, t: ValueType) -> Result<Value, String> {
    match (t, v) {
        (ValueType::Auto, v) => Ok(v),
        (_, Value::Null) => Ok(Value::Null),
        (ValueType::Number, v @ (Value::Int(_) | Value::UInt(_) | Value::Float(_))) => Ok(v),
        (ValueType::Number, Value::Bool(b)) => Ok(Value::UInt(u64::from(b))),
        (ValueType::Number, Value::Str(s)) => s
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|f| f.is_finite())
            .map(number_value)
            .ok_or_else(|| format!("{s:?} is not a number")),
        (ValueType::Bool, Value::Bool(b)) => Ok(Value::Bool(b)),
        (ValueType::Bool, Value::Int(i)) => Ok(Value::Bool(i != 0)),
        (ValueType::Bool, Value::UInt(u)) => Ok(Value::Bool(u != 0)),
        (ValueType::String, Value::Str(s)) => Ok(Value::Str(s)),
        (ValueType::String, Value::Bool(b)) => Ok(Value::Str(b.to_string())),
        (ValueType::String, Value::Int(i)) => Ok(Value::Str(i.to_string())),
        (ValueType::String, Value::UInt(u)) => Ok(Value::Str(u.to_string())),
        (ValueType::String, Value::Float(f)) => Ok(Value::Str(f.to_string())),
        (t, _) => Err(format!("the decoded value is no {}", t.name())),
    }
}

fn uint(v: Option<u64>) -> Option<Value> {
    v.map(Value::UInt)
}

fn float(v: Option<f64>) -> Option<Value> {
    v.map(number_value)
}

/// What a point shows of what was heard of its device. `None`: nothing to
/// say (no uplink yet, a field the last uplink did not carry).
fn value_of(
    p: &Point,
    seen: Option<&Seen>,
    written: Option<&Value>,
) -> Option<Result<Value, DriverError>> {
    let point_err = |e: String| DriverError::Point(e);
    if p.is_downlink() {
        return written.cloned().map(Ok);
    }
    let seen = seen?;
    let up = seen.uplink(p.f_port);
    let meta = match &p.source {
        Source::Decoded(path) => {
            let dec = up?.decoded.as_ref()?;
            let v = decode::to_value(decode::pick(dec, path)?);
            let v = match coerce(v, p.value_type) {
                Ok(v) => v,
                Err(e) => return Some(Err(point_err(e))),
            };
            return Some(Ok(scaled(p, v)));
        }
        Source::Meta(m) => *m,
    };
    let v = match meta {
        Meta::Payload => Value::Bytes(up?.data.clone()),
        Meta::Bytes => {
            let frame = &up?.data;
            return Some(match p.dtype.read(frame, p.byte.into()) {
                Some(raw) => Ok(scaled(p, number_value(raw))),
                None => Err(point_err(format!(
                    "the payload ({} bytes) has no {} at byte {}",
                    frame.len(),
                    p.dtype.name(),
                    p.byte
                ))),
            });
        }
        Meta::Rssi => float(up?.rssi)?,
        Meta::Snr => float(up?.snr)?,
        Meta::Gateways => Value::UInt(up?.gateways),
        Meta::FCnt => uint(up?.f_cnt)?,
        Meta::FPort => uint(up?.f_port.map(u64::from))?,
        Meta::Dr => uint(up?.dr)?,
        Meta::SpreadingFactor => uint(up?.spreading_factor)?,
        Meta::Frequency => uint(up?.frequency)?,
        Meta::Received => uint(seen.received_us)?,
        Meta::Uplinks => Value::UInt(seen.uplinks),
        Meta::Battery => float(seen.battery)?,
        Meta::Margin => Value::from(seen.margin?),
        Meta::DownlinkState => {
            let s = seen.down?;
            let i = DownState::ALL.iter().position(|x| *x == s)?;
            Value::UInt(u64::try_from(i).ok()?)
        }
        Meta::LastError => Value::Str(seen.last_error.clone()?),
        Meta::Downlink => return None,
    };
    Some(Ok(v))
}

/// `raw × scale + offset` for a number, when the point asks for it.
fn scaled(p: &Point, v: Value) -> Value {
    if !p.linear() {
        return v;
    }
    match field::number(&v) {
        Some(f) if !matches!(v, Value::Bool(_) | Value::Str(_)) => {
            number_value(f * p.scale + p.offset)
        }
        _ => v,
    }
}

/// A value written to a downlink point as what the server takes.
fn encode(p: &Point, v: &Value) -> Result<DownPayload, String> {
    match p.format {
        DownFormat::Hex => {
            let bytes = match v {
                Value::Bytes(b) => b.clone(),
                Value::Str(s) => {
                    let digits: String = s
                        .chars()
                        .filter(|c| !c.is_whitespace() && *c != ':' && *c != '-')
                        .collect();
                    wyrm_core::hex::decode(&digits)
                        .ok_or_else(|| format!("{s:?} is not hex bytes"))?
                }
                _ => return Err("a downlink in hex is text (or bytes)".into()),
            };
            if bytes.len() > MAX_FRAME {
                return Err(format!(
                    "{} bytes, more than a frame holds ({MAX_FRAME})",
                    bytes.len()
                ));
            }
            Ok(DownPayload::Bytes(bytes))
        }
        DownFormat::Json => {
            let j = match v {
                Value::Str(s) => serde_json::from_str(s).map_err(|e| format!("not JSON: {e}"))?,
                v => decode::from_value(v).ok_or("a number JSON cannot hold")?,
            };
            match j {
                serde_json::Value::Object(o) => Ok(DownPayload::Object(o)),
                _ => Err("a downlink for the server's codec is an object".into()),
            }
        }
        DownFormat::Number => {
            let x = field::number(v).ok_or("a number")?;
            let raw = (x - p.offset) / p.scale;
            let mut frame = vec![0u8; usize::from(p.byte)];
            let word = p
                .dtype
                .write(raw)
                .ok_or_else(|| format!("{raw} does not fit in {}", p.dtype.name()))?;
            frame.extend(word);
            Ok(DownPayload::Bytes(frame))
        }
    }
}

/// The points of one `(device, poll period)` group.
pub struct Plan {
    points: Vec<(PointId, Point)>,
    /// The device was told late once (the first `expect_s` passed).
    told: Mutex<bool>,
}

/// The open session as the driver holds it.
pub struct Transport {
    s: Session,
    opened: Instant,
    /// The server's management API, when the connection names one.
    api: Option<api::Api>,
    /// The application a ChirpStack connection follows.
    application: Option<String>,
    /// Devices `import_devices` queued for the framework to add.
    import_tx: tokio::sync::mpsc::Sender<Import>,
    import_rx: tokio::sync::mpsc::Receiver<Import>,
}

/// A device of the server's list to add to the tree.
#[derive(Debug, Clone)]
struct Import {
    ids: Ids,
    expect_s: u32,
}

impl Transport {
    fn check(&self) -> Result<(), DriverError> {
        match &lock(&self.s.shared).dead {
            Some(why) => Err(DriverError::Transport(why.clone())),
            None => Ok(()),
        }
    }

    /// Hand a downlink to the server.
    async fn downlink(
        &self,
        dev: &Dev,
        f_port: u8,
        confirmed: bool,
        replace: bool,
        payload: &DownPayload,
    ) -> Result<(), DriverError> {
        let ids = lock(&self.s.shared)
            .device(&dev.p.device)
            .map_or_else(|| dev.ids(), |s| s.ids.clone());
        let (topic, body) = self
            .s
            .server
            .downlink(&ids, f_port, confirmed, replace, payload)
            .map_err(|e| DriverError::Point(e.to_string()))?;
        match self.s.send(topic, body).await {
            Err(net::SendError::Timeout) => Err(DriverError::Device(
                "downlink: the session did not take it in time".into(),
            )),
            Err(net::SendError::Closed(e)) => Err(DriverError::Transport(format!("downlink: {e}"))),
            Ok(()) => {
                lock(&self.s.shared).set_down(&dev.p.device, DownState::Queued);
                Ok(())
            }
        }
    }
}

impl net::Shared {
    /// Note the state of a device's downlink (when it was heard of).
    pub fn set_down(&mut self, device: &str, state: DownState) {
        if let Some(s) = self.device_mut(device) {
            s.down = Some(state);
        }
    }
}

// ---------- actions ----------

const SEEN_DEVICES: &str = "seen_devices";
const RECENT_EVENTS: &str = "recent_events";
const CONNECTION_INFO: &str = "connection_info";
const LAST_UPLINK: &str = "last_uplink";
const SEND_DOWNLINK: &str = "send_downlink";
const CREATE_POINTS: &str = "create_points";
const LNS_DEVICES: &str = "lns_devices";
const IMPORT_DEVICES: &str = "import_devices";
const CREATE_LNS_DEVICE: &str = "create_lns_device";
/// Bound on an API action: every page of a long list.
const API_MS: u32 = 120_000;

/// `lns_devices`.
#[derive(Args)]
struct LnsDevices {
    #[param(
        display = "Application ID",
        trim,
        desc = "ChirpStack: the application to list (empty: the connection's)."
    )]
    application_id: Option<String>,
}

/// `import_devices`.
#[derive(Args)]
struct ImportDevices {
    #[param(
        display = "Application ID",
        trim,
        desc = "ChirpStack: the application to list (empty: the connection's)."
    )]
    application_id: Option<String>,
    #[param(
        display = "Expected uplink interval (s)",
        default = 0,
        min = 0,
        max = 604_800,
        desc = "Of every device added (0: never stale)."
    )]
    expect_s: u64,
}

/// `create_lns_device` (ChirpStack).
#[derive(Args)]
struct CreateLnsDevice {
    #[param(display = "DevEUI", trim, placeholder = "70b3d57ed0001234")]
    dev_eui: String,
    #[param(display = "Name", trim, nonempty)]
    name: String,
    #[param(
        display = "Device profile ID",
        trim,
        nonempty,
        desc = "The profile's id (a UUID) on ChirpStack."
    )]
    device_profile_id: String,
    #[param(display = "Application ID", trim, desc = "Empty: the connection's.")]
    application_id: Option<String>,
    #[param(
        secret,
        display = "AppKey",
        desc = "The root key (32 hex digits, OTAA); empty: set it on the server later. Passed on, never kept."
    )]
    app_key: Option<Secret>,
    #[param(display = "Description", default = String::new())]
    description: String,
    #[param(
        display = "Add to the tree",
        default = true,
        desc = "Also add the device here."
    )]
    add: bool,
    #[param(
        display = "Expected uplink interval (s)",
        default = 0,
        min = 0,
        max = 604_800
    )]
    expect_s: u64,
}

/// `recent_events`.
#[derive(Args)]
struct RecentEvents {
    #[param(display = "Messages at most", default = 20, min = 1, max = 100)]
    max: u64,
}

/// `send_downlink`.
#[derive(Args)]
struct SendDownlink {
    #[param(display = "FPort", default = 1, min = 1, max = 223)]
    f_port: u64,
    #[param(display = "Hex", placeholder = "01 0a ff", desc = "The frame's bytes.")]
    hex: Option<String>,
    #[param(
        display = "Object",
        editor = "textarea",
        placeholder = "{\"interval\": 600}",
        desc = "A JSON object for the server's payload codec, instead of the bytes."
    )]
    json: Option<String>,
    #[param(display = "Confirmed", default = false)]
    confirmed: bool,
    #[param(
        display = "Replace queue",
        default = false,
        desc = "The Things Stack: replace the device's queue instead of adding to it."
    )]
    replace: bool,
}

/// `create_points`.
#[derive(Args)]
struct CreatePoints {
    #[param(display = "Folder", default = String::from("uplink"))]
    folder: String,
    #[param(
        display = "FPort",
        default = 0,
        min = 0,
        max = 223,
        desc = "The last uplink on this port (0: the last on any port); the points take it."
    )]
    f_port: u64,
    #[param(
        display = "Radio points",
        default = true,
        desc = "Also rssi, snr, f_cnt and received."
    )]
    radio: bool,
    #[param(
        display = "Merge",
        default = true,
        desc = "Add only the points the device does not have."
    )]
    merge: bool,
    #[param(
        display = "Overwrite",
        default = false,
        desc = "Replace a folder of that name."
    )]
    overwrite: bool,
}

/// What `create_points` hands the framework: the folder to import.
#[derive(Args)]
struct FolderAnswer {
    folder: String,
    merge: bool,
    overwrite: bool,
    /// Point id → the point's params.
    points: BTreeMap<String, Value>,
}

fn row<const N: usize>(fields: [(&str, Option<Value>); N]) -> Value {
    Value::Map(
        fields
            .into_iter()
            .filter_map(|(k, v)| Some((k.to_owned(), v?)))
            .collect(),
    )
}

fn text(s: &Option<String>) -> Option<Value> {
    s.clone().map(Value::Str)
}

fn seen_row(s: &Seen) -> Value {
    let up = s.last.as_deref();
    row([
        ("eui", text(&s.ids.eui)),
        ("device_id", text(&s.ids.device_id)),
        ("name", text(&s.ids.name)),
        ("application", text(&s.ids.application)),
        ("uplinks", Value::UInt(s.uplinks).into()),
        ("received", uint(s.received_us)),
        ("f_port", up.and_then(|u| uint(u.f_port.map(u64::from)))),
        ("f_cnt", up.and_then(|u| uint(u.f_cnt))),
        ("rssi", up.and_then(|u| float(u.rssi))),
        ("snr", up.and_then(|u| float(u.snr))),
        ("battery", float(s.battery)),
        ("downlink_state", s.down.map(|d| Value::from(d.name()))),
        ("last_error", text(&s.last_error)),
    ])
}

fn uplink_row(s: &Seen, port: u8) -> Option<Value> {
    let u = s.uplink(port)?;
    Some(row([
        ("received", uint(s.received_us)),
        ("f_port", uint(u.f_port.map(u64::from))),
        ("f_cnt", uint(u.f_cnt)),
        ("payload", Value::Bytes(u.data.clone()).into()),
        ("decoded", u.decoded.as_ref().map(decode::to_value)),
        ("rssi", float(u.rssi)),
        ("snr", float(u.snr)),
        ("gateways", Value::UInt(u.gateways).into()),
        ("dr", uint(u.dr)),
        ("spreading_factor", uint(u.spreading_factor)),
        ("frequency", uint(u.frequency)),
    ]))
}

/// A point id made of a decoded field's path: a key segment, unique among
/// `taken`.
fn point_id(path: &[String], taken: &mut std::collections::BTreeSet<String>) -> String {
    let mut id: String = path
        .join("_")
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    if id.is_empty() || id.starts_with('-') {
        id.insert_str(0, "f_");
    }
    let mut out = id.clone();
    let mut n = 2;
    while taken.contains(&out) {
        out = format!("{id}_{n}");
        n += 1;
    }
    taken.insert(out.clone());
    out
}

fn create_points(t: &Transport, dev: &Dev, a: &CreatePoints) -> Result<Value, LinkError> {
    let port = u8::try_from(a.f_port).map_err(|e| bad("f_port", e))?;
    let s = lock(&t.s.shared);
    let seen = s.device(&dev.p.device).ok_or_else(|| {
        LinkError::not_found("no uplink of this device since the connection opened: wait for one")
    })?;
    let up = seen.uplink(port).ok_or_else(|| {
        LinkError::not_found(format!(
            "no uplink of this device on port {port} since the connection opened"
        ))
    })?;
    let mut taken = std::collections::BTreeSet::new();
    let mut points = BTreeMap::new();
    let radio: &[Meta] = if a.radio {
        &[Meta::Rssi, Meta::Snr, Meta::FCnt, Meta::Received]
    } else {
        &[]
    };
    for m in radio {
        let id = point_id(&[m.name().to_owned()], &mut taken);
        points.insert(id, Point::of(m.name(), 0)?.to_value());
    }
    match &up.decoded {
        Some(dec) => {
            for (path, _) in decode::leaves(dec, MAX_CREATED) {
                let field = Source::Decoded(path.clone()).text();
                let id = point_id(&path, &mut taken);
                points.insert(id, Point::of(&field, port)?.to_value());
            }
        }
        None => {
            let id = point_id(&["payload".to_owned()], &mut taken);
            points.insert(id, Point::of("payload", port)?.to_value());
        }
    }
    Ok(row([
        ("folder", Value::Str(a.folder.clone()).into()),
        ("merge", Value::Bool(a.merge).into()),
        ("overwrite", Value::Bool(a.overwrite).into()),
        ("points", Value::Map(points).into()),
    ]))
}

async fn send_downlink(t: &Transport, dev: &Dev, a: SendDownlink) -> Result<Value, LinkError> {
    let f_port = u8::try_from(a.f_port).map_err(|e| bad("f_port", e))?;
    let payload = match (a.hex, a.json) {
        (Some(hex), None) => {
            let p = Point::of("downlink", f_port)?;
            encode(&p, &Value::Str(hex)).map_err(|e| bad("hex", e))?
        }
        (None, Some(json)) => {
            let mut p = Point::of("downlink", f_port)?;
            p.format = DownFormat::Json;
            encode(&p, &Value::Str(json)).map_err(|e| bad("json", e))?
        }
        _ => {
            return Err(bad(
                "hex",
                "give the bytes (hex) or an object (json), one of them",
            ))
        }
    };
    t.downlink(dev, f_port, a.confirmed, a.replace, &payload)
        .await
        .map_err(|e| match e {
            DriverError::Transport(m) => LinkError::new(Status::Disconnected, m),
            DriverError::Device(m) => LinkError::timeout(m),
            DriverError::Point(m) => LinkError::invalid_parameter(m),
        })?;
    Ok(row([(
        "state",
        Value::from(DownState::Queued.name()).into(),
    )]))
}

fn connection_info(t: &Transport) -> Value {
    let s = lock(&t.s.shared);
    let server = t.s.server.title();
    let subs =
        t.s.server
            .subscriptions()
            .into_iter()
            .map(Value::Str)
            .collect();
    row([
        ("server", Value::from(server).into()),
        ("subscriptions", Value::Array(subs).into()),
        (
            "devices_heard",
            Value::UInt(u64::try_from(s.devices().len()).unwrap_or(u64::MAX)).into(),
        ),
        ("unreadable", Value::UInt(s.unreadable).into()),
    ])
}

fn recent_events(t: &Transport, a: &RecentEvents) -> Value {
    let s = lock(&t.s.shared);
    let max = usize::try_from(a.max).unwrap_or(net::RECENT);
    let rows = s.recent.iter().rev().take(max).map(|r| {
        row([
            ("time", Value::UInt(r.time_us).into()),
            ("topic", Value::Str(r.topic.clone()).into()),
            (
                "size",
                Value::UInt(u64::try_from(r.size).unwrap_or(u64::MAX)).into(),
            ),
            ("text", text(&r.text)),
            ("error", text(&r.error)),
        ])
    });
    Value::Array(rows.collect())
}

/// The folder `create_points` answered, as the framework imports it.
fn folder_of(args: &Value) -> Result<FolderImport, LinkError> {
    let a = FolderAnswer::decode(args.clone())?;
    let count = u64::try_from(a.points.len()).unwrap_or(u64::MAX);
    let children = a
        .points
        .into_iter()
        .map(|(name, params)| {
            let p = Point::from_value(&params)?;
            Ok(Node {
                level: BLevel::Point,
                name,
                params: p.to_map(),
                enabled: true,
                children: Vec::new(),
            })
        })
        .collect::<Result<Vec<Node>, LinkError>>()?;
    Ok(FolderImport {
        folder: Node {
            level: BLevel::Folder,
            name: a.folder,
            params: BTreeMap::new(),
            enabled: true,
            children,
        },
        overwrite: a.overwrite,
        merge: a.merge,
        report: BTreeMap::from([("points".to_owned(), Value::UInt(count))]),
    })
}

/// An API failure as the caller reads it.
fn api_error(e: api::ApiError) -> LinkError {
    let status = match &e {
        api::ApiError::Bad(_) => Status::InvalidParameter,
        api::ApiError::Timeout(_) => Status::Timeout,
        api::ApiError::Status { status, .. } => match status {
            401 | 403 => Status::PermissionDenied,
            404 => Status::NotFound,
            429 => Status::RateLimited,
            _ => Status::NotAvailable,
        },
        api::ApiError::Transport(_) | api::ApiError::Answer { .. } => Status::NotAvailable,
    };
    LinkError::new(status, e.to_string())
}

fn lns_row(d: &decode::LnsDevice) -> Value {
    row([
        ("eui", text(&d.eui)),
        ("device_id", text(&d.device_id)),
        ("name", text(&d.name)),
        ("description", text(&d.description)),
        ("profile", text(&d.profile)),
        ("last_seen", text(&d.last_seen)),
    ])
}

/// What an API action needs of the transport, taken on the owner task.
struct ApiJob {
    api: api::Api,
    application: Option<String>,
    shared: std::sync::Arc<Mutex<net::Shared>>,
    import: tokio::sync::mpsc::Sender<Import>,
}

impl ApiJob {
    fn of(t: &Transport, application: Option<String>) -> Result<ApiJob, LinkError> {
        let api = t.api.clone().ok_or_else(|| {
            LinkError::not_supported("the connection names no API: set api_url and api_key")
        })?;
        Ok(ApiJob {
            api,
            application: application
                .filter(|a| !a.is_empty())
                .or_else(|| t.application.clone()),
            shared: t.s.shared.clone(),
            import: t.import_tx.clone(),
        })
    }

    /// Queue one device for the framework to add; `false` when the tree
    /// has it already (or the queue is full).
    fn queue(&self, ids: Ids, expect_s: u32) -> bool {
        if lock(&self.shared).claimed(&ids) {
            return false;
        }
        self.import.try_send(Import { ids, expect_s }).is_ok()
    }
}

fn ids_of(d: &decode::LnsDevice, application: Option<&str>) -> Ids {
    Ids {
        eui: d.eui.clone(),
        device_id: d.device_id.clone(),
        name: d.name.clone(),
        application: application.map(str::to_owned),
    }
}

async fn lns_devices(job: ApiJob) -> Result<Value, LinkError> {
    let list = job
        .api
        .devices(job.application.as_deref())
        .await
        .map_err(api_error)?;
    Ok(Value::Array(list.iter().map(lns_row).collect()))
}

async fn import_devices(job: ApiJob, expect_s: u32) -> Result<Value, LinkError> {
    let list = job
        .api
        .devices(job.application.as_deref())
        .await
        .map_err(api_error)?;
    let found = list.len();
    let mut queued = 0usize;
    let mut no_id = 0usize;
    for d in &list {
        let ids = ids_of(d, job.application.as_deref());
        if ids.eui.is_none() && ids.device_id.is_none() {
            no_id = no_id.saturating_add(1);
        } else if job.queue(ids, expect_s) {
            queued = queued.saturating_add(1);
        }
    }
    let n =
        |v: usize| -> Option<Value> { Value::UInt(u64::try_from(v).unwrap_or(u64::MAX)).into() };
    Ok(row([
        ("found", n(found)),
        ("queued", n(queued)),
        (
            "skipped",
            n(found.saturating_sub(queued).saturating_sub(no_id)),
        ),
        ("without_id", n(no_id)),
    ]))
}

async fn create_lns_device(job: ApiJob, a: CreateLnsDevice) -> Result<Value, LinkError> {
    let application = job.application.clone().ok_or_else(|| {
        LinkError::invalid_parameter(
            "application_id: required (the connection follows every application)",
        )
    })?;
    let dev_eui = decode::eui(&a.dev_eui)
        .ok_or_else(|| LinkError::invalid_parameter("dev_eui: 16 hex digits"))?;
    let app_key = match a
        .app_key
        .as_ref()
        .and_then(Secret::expose_str)
        .map(str::trim)
    {
        None | Some("") => None,
        Some(k) => {
            let ok = k.len() == 32 && k.bytes().all(|b| b.is_ascii_hexdigit());
            if !ok {
                return Err(LinkError::invalid_parameter("app_key: 32 hex digits"));
            }
            Some(k.to_ascii_lowercase())
        }
    };
    let expect_s = u32::try_from(a.expect_s).unwrap_or(0);
    let d = decode::NewDevice {
        dev_eui: dev_eui.clone(),
        name: a.name.clone(),
        application: application.clone(),
        profile: a.device_profile_id,
        description: a.description,
        app_key,
    };
    job.api.create(&d).await.map_err(api_error)?;
    let added = a.add
        && job.queue(
            Ids {
                eui: Some(dev_eui.clone()),
                device_id: None,
                name: Some(a.name),
                application: Some(application),
            },
            expect_s,
        );
    Ok(row([
        ("dev_eui", Value::Str(dev_eui).into()),
        ("added", Value::Bool(added).into()),
    ]))
}

/// The next device heard (pending for ever without `add_devices`).
async fn next_heard(
    rx: &mut Option<tokio::sync::mpsc::Receiver<net::Heard>>,
) -> Option<net::Heard> {
    match rx {
        Some(rx) => rx.recv().await,
        None => std::future::pending().await,
    }
}

/// The name a device heard for the first time takes in the tree.
/// The Things Stack's device ids are names people chose; others (Helium's
/// UUIDs) are not, so a DevEUI goes first there.
fn arrival_name(ids: &Ids, by_id: bool) -> Option<String> {
    let name = match (&ids.eui, &ids.device_id) {
        (Some(eui), _) if !by_id => format!("eui-{eui}"),
        (_, Some(id)) => id.to_ascii_lowercase(),
        (Some(eui), None) => format!("eui-{eui}"),
        (None, None) => return None,
    };
    wyrm_core::keyspace::validate_segment(&name).ok()?;
    Some(name)
}

fn connection_actions(map: ActionResult, list: ActionResult) -> Vec<(&'static str, ActionMeta)> {
    vec![
        (
            SEEN_DEVICES,
            // every device of the application, in the tree or not
            <()>::action()
                .level(Perm::Config)
                .display("Seen devices")
                .result(list.clone()),
        ),
        (
            RECENT_EVENTS,
            RecentEvents::action()
                .level(Perm::Config)
                .display("Recent events")
                .result(list),
        ),
        (
            CONNECTION_INFO,
            <()>::action()
                .level(Perm::Read)
                .display("Connection info")
                .result(map.clone()),
        ),
    ]
}

fn device_actions(map: ActionResult) -> Vec<(&'static str, ActionMeta)> {
    vec![
        (
            LAST_UPLINK,
            <()>::action()
                .level(Perm::Read)
                .display("Last uplink")
                .result(map.clone()),
        ),
        (
            SEND_DOWNLINK,
            SendDownlink::action()
                .level(Perm::Write)
                .display("Send downlink")
                .result(map.clone()),
        ),
        (
            CREATE_POINTS,
            CreatePoints::action()
                .level(Perm::Config)
                .display("Create points from last uplink")
                .result(map),
        ),
    ]
}

/// The provisioning actions of a connection whose server has an API
/// (shown always; they answer `not_supported` while `api_url` is empty).
fn api_actions(
    kind: &str,
    map: ActionResult,
    list: ActionResult,
) -> Vec<(&'static str, ActionMeta)> {
    let chirpstack = kind == "chirpstack_connection";
    if !chirpstack && kind != "ttn_connection" {
        return Vec::new();
    }
    let mut v = vec![
        (
            LNS_DEVICES,
            LnsDevices::action()
                .level(Perm::Config)
                .display("Devices on the server")
                .group("Server API")
                .timeout_ms(API_MS)
                .result(list),
        ),
        (
            IMPORT_DEVICES,
            ImportDevices::action()
                .level(Perm::Config)
                .display("Add devices from the server")
                .group("Server API")
                .timeout_ms(API_MS)
                .result(map.clone()),
        ),
    ];
    if chirpstack {
        v.push((
            CREATE_LNS_DEVICE,
            CreateLnsDevice::action()
                .level(Perm::Config)
                .display("Create device on the server")
                .group("Server API")
                .timeout_ms(API_MS)
                .result(map),
        ));
    }
    v
}

pub struct LorawanDriver;

impl Driver for LorawanDriver {
    const NAME: &'static str = "lorawan";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");
    type Conn = Conn;
    type Dev = Dev;
    type Point = Point;
    type Transport = Transport;
    type Plan = Plan;

    const FOLDERS: bool = true;
    /// A poll reads what the session's task received: one that waits
    /// behind a downlink loses nothing.
    const STALE_WHILE_WAITING: bool = false;

    async fn open(conn: &Conn) -> Result<Transport, DriverError> {
        let s = match (conn, conn.mqtt()) {
            (_, Some(c)) => net::open(&c.broker(), conn.server(), c.add_devices).await,
            (Conn::Loriot(l), None) => {
                let b = l.broker();
                let ws = net::WsCfg {
                    broker: &b,
                    path: &l.path,
                };
                net::open_ws(&ws, conn.server(), l.add_devices).await
            }
            (_, None) => return Err(DriverError::Transport("no transport".into())),
        }
        .map_err(|e| DriverError::Transport(e.to_string()))?;
        let api = conn.api().map_err(DriverError::Transport)?;
        let (import_tx, import_rx) = tokio::sync::mpsc::channel(net::MAX_SEEN);
        Ok(Transport {
            s,
            opened: Instant::now(),
            api,
            application: conn.application().map(str::to_owned),
            import_tx,
            import_rx,
        })
    }

    /// A device is "there" while the session is: when it last spoke is
    /// the poll's business (`expect_s`).
    async fn ping(t: &mut Transport, _dev: &Dev) -> Result<(), DriverError> {
        t.check()
    }

    fn plan(_dev: &Dev, points: &[(PointId, Point)]) -> Plan {
        Plan {
            points: points.to_vec(),
            told: Mutex::new(false),
        }
    }

    async fn poll(
        t: &mut Transport,
        dev: &Dev,
        plan: &Plan,
    ) -> Vec<(PointId, Result<Value, DriverError>)> {
        let mut s = lock(&t.s.shared);
        s.claim(&dev.p.device);
        let all = |e: DriverError| {
            plan.points
                .iter()
                .map(|(id, _)| (id.clone(), Err(e.clone())))
                .collect()
        };
        if let Some(why) = &s.dead {
            return all(DriverError::Transport(why.clone()));
        }
        let seen = s.device(&dev.p.device);
        if dev.p.expect_s > 0 {
            let expect = Duration::from_secs(dev.p.expect_s.into());
            let since = seen.and_then(|d| d.at).unwrap_or(t.opened);
            let late = since.elapsed();
            let mut told = plan.told.lock().unwrap_or_else(|p| p.into_inner());
            if late >= expect {
                // told once at the first interval (`uncertain/stale`),
                // every poll from the second on (`bad/comm_fail`)
                if late < expect * 2 && *told {
                    return Vec::new();
                }
                *told = true;
                let what = if seen.and_then(|d| d.at).is_some() {
                    "no uplink"
                } else {
                    "no uplink since the connection opened"
                };
                return all(DriverError::Device(format!(
                    "{what} for {} s (expected every {} s)",
                    late.as_secs(),
                    dev.p.expect_s
                )));
            }
            *told = false;
        }
        plan.points
            .iter()
            .filter_map(|(id, p)| {
                let written = s.written.get(&(dev.p.device.clone(), id.to_string()));
                value_of(p, seen, written).map(|r| (id.clone(), r))
            })
            .collect()
    }

    async fn write(
        t: &mut Transport,
        dev: &Dev,
        id: &str,
        p: &Point,
        v: &Value,
    ) -> Result<(), DriverError> {
        if !p.is_downlink() {
            return Err(DriverError::Point(
                "read-only: only a downlink point takes a value".into(),
            ));
        }
        let payload = encode(p, v).map_err(DriverError::Point)?;
        t.downlink(dev, p.f_port, p.confirmed, false, &payload)
            .await?;
        lock(&t.s.shared)
            .written
            .insert((dev.p.device.clone(), id.to_owned()), v.clone());
        Ok(())
    }

    fn point_meta(p: &Point) -> NodeMeta {
        let (ty, unit) = match &p.source {
            Source::Decoded(_) => match p.value_type {
                ValueType::Auto => (TypeCode::Dynamic, ""),
                ValueType::Number => (TypeCode::Number, ""),
                ValueType::String => (TypeCode::String, ""),
                ValueType::Bool => (TypeCode::Bool, ""),
            },
            Source::Meta(m) => match m {
                Meta::Payload => (TypeCode::Binary, ""),
                Meta::Rssi => (TypeCode::Number, "dBm"),
                Meta::Snr | Meta::Margin => (TypeCode::Number, "dB"),
                Meta::Frequency => (TypeCode::Number, "Hz"),
                Meta::Battery => (TypeCode::Number, "%"),
                Meta::Received => (TypeCode::Number, "µs"),
                Meta::DownlinkState => (TypeCode::Enum, ""),
                Meta::LastError => (TypeCode::String, ""),
                Meta::Downlink => match p.format {
                    DownFormat::Hex => (TypeCode::String, ""),
                    DownFormat::Json => (TypeCode::Dynamic, ""),
                    DownFormat::Number => (TypeCode::Number, ""),
                },
                Meta::Bytes
                | Meta::Gateways
                | Meta::FCnt
                | Meta::FPort
                | Meta::Dr
                | Meta::SpreadingFactor
                | Meta::Uplinks => (TypeCode::Number, ""),
            },
        };
        let mut m = NodeMeta::leaf(ty);
        if ty == TypeCode::Enum {
            m = m.enum_values(DownState::NAMES.iter().copied());
        }
        let unit = if p.unit.is_empty() { unit } else { &p.unit };
        if !unit.is_empty() {
            m = m.unit(unit);
        }
        m.writable(if p.is_downlink() {
            Writable::Write
        } else {
            Writable::Never
        })
    }

    fn poll_period(_p: &Point) -> Duration {
        TICK
    }

    fn ping_period(_dev: &Dev) -> Option<Duration> {
        Some(PING)
    }

    /// Bound on opening the session (CONNACK and every SUBACK).
    fn io_timeout(conn: &Conn) -> Duration {
        conn.timeout() + Duration::from_secs(2)
    }

    fn write_timeout(conn: &Conn, _p: &Point) -> Duration {
        conn.timeout() + Duration::from_secs(1)
    }

    fn listens(conn: &Conn) -> bool {
        conn.add_devices() || conn.has_api()
    }

    async fn arrivals(t: &mut Transport) -> Result<Arrival<Dev>, DriverError> {
        // the devices of the tree claim their names on their first polls
        tokio::time::sleep_until(t.opened + CLAIM).await;
        let by_id = matches!(t.s.server, Server::Ttn { .. });
        let (ids, expect_s, imported) = loop {
            // both receipts are cancel-safe
            let (ids, expect_s, imported) = tokio::select! {
                Some(i) = t.import_rx.recv() => (i.ids, i.expect_s, true),
                h = next_heard(&mut t.s.heard) => match h {
                    Some(h) => (h.ids, 0, false),
                    None => return Err(DriverError::Transport("the session ended".into())),
                },
            };
            if !lock(&t.s.shared).claimed(&ids) {
                break (ids, expect_s, imported);
            }
        };
        let name = arrival_name(&ids, by_id).ok_or_else(|| {
            DriverError::Device(format!(
                "a device whose id is no key segment: {:?}",
                ids.device_id
            ))
        })?;
        // a device of The Things Stack's list goes by its id: a downlink
        // before its first uplink needs it
        let device = if imported && by_id {
            ids.device_id.clone().or_else(|| ids.eui.clone())
        } else {
            ids.eui.clone().or_else(|| ids.device_id.clone())
        };
        let dev = Dev {
            p: DevFields {
                device: device.unwrap_or_default(),
                expect_s,
            },
        };
        Ok(Arrival {
            name,
            dev,
            display: ids.name.clone(),
        })
    }

    fn max_devices(conn: &Conn) -> usize {
        usize::try_from(conn.max_devices()).unwrap_or(1000)
    }

    fn actions(level: Level, kind: &str) -> Vec<(&'static str, ActionMeta)> {
        let map = ActionResult::Type(TypeCode::Map);
        let list = ActionResult::Type(TypeCode::Array);
        match level {
            Level::Connection => {
                let mut v = connection_actions(map.clone(), list.clone());
                v.extend(api_actions(kind, map, list));
                v
            }
            Level::Device => device_actions(map),
        }
    }

    fn reads_folder(action: &str) -> bool {
        action == CREATE_POINTS
    }

    fn invoke_later(
        t: &mut Transport,
        _conn: &Conn,
        target: Target<'_, Self>,
        action: &str,
        args: &Value,
    ) -> Option<Later> {
        let args = args.clone();
        let started: Result<Later, LinkError> = match (target, action) {
            (Target::Connection, LNS_DEVICES) => LnsDevices::decode(args)
                .map_err(LinkError::from)
                .and_then(|a| ApiJob::of(t, a.application_id))
                .map(|job| -> Later { Box::pin(lns_devices(job)) }),
            (Target::Connection, IMPORT_DEVICES) => ImportDevices::decode(args)
                .map_err(LinkError::from)
                .and_then(|a| {
                    let expect_s = u32::try_from(a.expect_s).unwrap_or(0);
                    ApiJob::of(t, a.application_id).map(|job| (job, expect_s))
                })
                .map(|(job, e)| -> Later { Box::pin(import_devices(job, e)) }),
            (Target::Connection, CREATE_LNS_DEVICE) => CreateLnsDevice::decode(args)
                .map_err(LinkError::from)
                .and_then(|a| ApiJob::of(t, a.application_id.clone()).map(|job| (job, a)))
                .map(|(job, a)| -> Later { Box::pin(create_lns_device(job, a)) }),
            _ => return None,
        };
        Some(started.unwrap_or_else(|e| Box::pin(std::future::ready(Err(e)))))
    }

    fn convert_folder(action: &str, args: &Value) -> Result<FolderImport, LinkError> {
        if action != CREATE_POINTS {
            return Err(LinkError::not_supported(format!("action {action}")));
        }
        folder_of(args)
    }

    async fn invoke(
        t: &mut Transport,
        _conn: &Conn,
        target: Target<'_, Self>,
        action: &str,
        args: &Value,
    ) -> Result<Value, LinkError> {
        if let Some(why) = lock(&t.s.shared).dead.clone() {
            return Err(LinkError::new(Status::Disconnected, why));
        }
        let args = args.clone();
        match (target, action) {
            (Target::Connection, SEEN_DEVICES) => {
                <()>::decode(args)?;
                let s = lock(&t.s.shared);
                Ok(Value::Array(
                    s.devices().into_iter().map(seen_row).collect(),
                ))
            }
            (Target::Connection, RECENT_EVENTS) => {
                Ok(recent_events(t, &RecentEvents::decode(args)?))
            }
            (Target::Connection, CONNECTION_INFO) => {
                <()>::decode(args)?;
                Ok(connection_info(t))
            }
            (Target::Device { dev, .. }, LAST_UPLINK) => {
                <()>::decode(args)?;
                let s = lock(&t.s.shared);
                s.device(&dev.p.device)
                    .and_then(|d| uplink_row(d, 0))
                    .ok_or_else(|| {
                        LinkError::not_found("no uplink of this device since the connection opened")
                    })
            }
            (Target::Device { dev, .. }, SEND_DOWNLINK) => {
                send_downlink(t, dev, SendDownlink::decode(args)?).await
            }
            (Target::Device { dev, .. }, CREATE_POINTS) => {
                create_points(t, dev, &CreatePoints::decode(args)?)
            }
            _ => Err(LinkError::not_supported(format!("action {action}"))),
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "test code")]
    use super::*;

    fn point(kv: &[(&str, Value)]) -> wyrm_link_sdk::Result<Point> {
        Point::from_value(&Value::Map(
            kv.iter()
                .map(|(k, v)| ((*k).to_owned(), v.clone()))
                .collect(),
        ))
    }

    #[test]
    fn every_name_people_read_has_the_style() {
        let mut bad = Vec::new();
        for level in [Level::Connection, Level::Device] {
            for (name, a) in LorawanDriver::actions(level, "") {
                bad.extend(wyrm_core::display::lint(name, &a));
            }
        }
        let specs = ChirpConn::schema()
            .into_iter()
            .chain(TtnConn::schema())
            .chain(Dev::schema())
            .chain(Point::schema());
        for s in specs {
            if let Err(e) = wyrm_core::display::check(s.display) {
                bad.push(e.to_string());
            }
        }
        for (_, d) in [
            ("", "ChirpStack connection"),
            ("", "Add The Things Stack connection"),
        ] {
            if let Err(e) = wyrm_core::display::check(d) {
                bad.push(e.to_string());
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

    #[test]
    fn point_rules() {
        assert!(point(&[("field", "downlink".into())]).is_err(), "port 0");
        assert!(point(&[("field", "downlink".into()), ("f_port", Value::UInt(1))]).is_ok());
        assert!(point(&[
            ("field", "bytes".into()),
            ("byte", Value::UInt(240)),
            ("dtype", "u32".into())
        ])
        .is_err());
        assert!(point(&[("field", "nothing".into())]).is_err());
        assert!(point(&[("field", "rssi".into()), ("scale", Value::Float(0.0))]).is_err());
        let p = point(&[("field", "decoded.a.b".into())]).unwrap();
        assert_eq!(Point::from_value(&p.to_value()).unwrap(), p);
    }

    #[test]
    fn downlink_values() {
        let mut p = point(&[("field", "downlink".into()), ("f_port", Value::UInt(1))]).unwrap();
        assert_eq!(
            encode(&p, &"01 0a:ff".into()),
            Ok(DownPayload::Bytes(vec![1, 10, 255]))
        );
        assert!(encode(&p, &"zz".into()).is_err());
        p.format = DownFormat::Number;
        p.dtype = Dtype::U16;
        p.byte = 1;
        p.scale = 0.1;
        assert_eq!(
            encode(&p, &Value::Float(21.5)),
            Ok(DownPayload::Bytes(vec![0, 0, 215]))
        );
        p.format = DownFormat::Json;
        let ok = encode(&p, &Value::Str(r#"{"interval": 600}"#.into()));
        assert!(matches!(ok, Ok(DownPayload::Object(_))));
        assert!(encode(&p, &Value::Str("[1]".into())).is_err());
    }

    #[test]
    fn ids_of_created_points() {
        let mut taken = std::collections::BTreeSet::new();
        assert_eq!(point_id(&["Temp C".into()], &mut taken), "temp_c");
        assert_eq!(point_id(&["temp_c".into()], &mut taken), "temp_c_2");
        assert_eq!(point_id(&["a".into(), "0".into()], &mut taken), "a_0");
        assert_eq!(
            arrival_name(
                &Ids {
                    device_id: Some("Dev-1".into()),
                    ..Ids::default()
                },
                true
            )
            .as_deref(),
            Some("dev-1")
        );
        assert_eq!(
            arrival_name(
                &Ids {
                    eui: Some("0101010101010101".into()),
                    ..Ids::default()
                },
                true
            )
            .as_deref(),
            Some("eui-0101010101010101")
        );
        assert_eq!(
            arrival_name(
                &Ids {
                    device_id: Some("a@b".into()),
                    ..Ids::default()
                },
                true
            ),
            None
        );
    }
}
