//! OPC UA client connector on the driver framework (ADR 0004), on
//! `async-opcua` (MPL-2.0, RustCrypto: no OpenSSL).
//!
//! Tree: `<conn>/<device>/<point>`. A connection is one session to an
//! endpoint (`opc.tcp://host:4840/path`) with a security policy and mode, a
//! user identity (anonymous, user name + password, X.509) and the
//! application instance certificate. A device is a group of nodes with an
//! optional namespace URI; a point is one node's Value attribute.
//!
//! The framework owns the tree, the generated actions, states, polling and
//! read-back writes. This crate does the protocol: batched Read requests
//! (at most the device's `max_nodes_per_read`, lowered to the server's
//! `MaxNodesPerRead`), Write with the server's data type, a ping that reads
//! `Server_ServerStatus_State` (i=2259), and the driver actions `browse`
//! (device) and `get_endpoints` (connection).
//!
//! Quality: only a `Good` status gives a value. `Uncertain` and `Bad` fail
//! the point (`bad/device_error`, last value kept): the framework has no
//! `uncertain` quality for a fresh value, and a non-Good status is never
//! shown as `good`. A Read request that times out answers
//! `DriverError::Device` for its points: when another request of the poll
//! answered, only those points take the ladder (`uncertain/stale`, then
//! `bad/comm_fail`); when none answered, it is a device miss. A lost
//! session fails the connection and the framework reopens it with its
//! backoff.
//!
//! Certificates live in the link's `data_dir` (see [`pki`]). The
//! [`Opcua`] link puts that directory in scope while connection params
//! are parsed, so each connection knows where its files are.

#![forbid(unsafe_code)]

pub mod conv;
pub mod mirror;
pub mod pki;
pub mod server;
mod session;
#[cfg(feature = "sim")]
pub mod sim;

use conv::NodeRef;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use wyrm_core::meta::{ActionResult, ParamMeta, Writable};
use wyrm_core::{ActionMeta, NodeMeta, Perm, Status, TypeCode, Value};
use wyrm_link_sdk::driver::params::{field, Kind, ParamSpec};
use wyrm_link_sdk::driver::{
    Changed, Driver, DriverError, Framework, Level, Outcome, Params, PointId, Remote, Served,
    Target, Tree,
};
use wyrm_link_sdk::{Caller, Link, LinkCtx, LinkError, ReplySink, Secret};

tokio::task_local! {
    /// The link's PKI directory while connection params are parsed.
    static PKI: Option<PathBuf>;
    /// What a server's mirror devices read the tree with, while connection
    /// params are parsed.
    static MIRROR: Option<mirror::Env>;
    /// Who invokes the action whose params are parsed (unset at start: the
    /// stored config is the broker's).
    static AUTHOR: Caller;
}

// ---------- parameters ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, wyrm_link_sdk::ParamEnum)]
pub enum Policy {
    #[param(name = "None")]
    None,
    #[param(name = "Basic256Sha256")]
    Basic256Sha256,
    #[param(name = "Aes128_Sha256_RsaOaep")]
    Aes128Sha256RsaOaep,
    #[param(name = "Aes256_Sha256_RsaPss")]
    Aes256Sha256RsaPss,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, wyrm_link_sdk::ParamEnum)]
pub enum Mode {
    None,
    Sign,
    SignAndEncrypt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, wyrm_link_sdk::ParamEnum)]
pub enum Identity {
    Anonymous,
    Username,
    Certificate,
}

/// The params of a client connection as entered (see [`Client`]).
#[derive(Clone, PartialEq, wyrm_link_sdk::Params)]
pub struct ConnParams {
    #[param(
        dest,
        display = "Endpoint URL",
        placeholder = "opc.tcp://plc1:4840/",
        desc = "opc.tcp://host:port/path"
    )]
    pub endpoint: String,
    #[param(enum, dest, default = "None", display = "Security policy")]
    pub security_policy: Policy,
    #[param(enum, dest, default = "none", display = "Security mode")]
    pub security_mode: Mode,
    #[param(enum, default = "anonymous", display = "User identity")]
    pub identity: Identity,
    #[param(default = "", display = "User name")]
    pub username: String,
    #[param(default = "", secret, display = "Password")]
    pub password: String,
    #[param(
        default = "",
        editor = "textarea",
        display = "User certificate (PEM)",
        desc = "identity certificate: X.509 user token"
    )]
    pub user_cert_pem: String,
    #[param(default = "", secret, display = "User key (PEM)")]
    pub user_key_pem: String,
    #[param(
        default = "",
        editor = "textarea",
        display = "Application certificate (PEM)",
        desc = "empty: a self-signed one is made in the link's data_dir"
    )]
    pub cert_pem: String,
    #[param(default = "", secret, display = "Application key (PEM)")]
    pub key_pem: String,
    #[param(
        default = "",
        dest,
        editor = "textarea",
        display = "Server certificate (PEM)",
        desc = "pin: only this server certificate is trusted"
    )]
    pub server_cert_pem: String,
    #[param(
        default = false,
        dest,
        display = "Trust on first use",
        desc = "trust the first server certificate seen, then only that one"
    )]
    pub trust_on_first_use: bool,
    #[param(default = "urn:wyrm:opcua:client", display = "Application URI")]
    pub application_uri: String,
    #[param(
        default = 60000,
        min = 10000,
        max = 3600000,
        display = "Session timeout (ms)"
    )]
    pub session_timeout_ms: u32,
    #[param(
        default = 5000,
        min = 100,
        max = 60000,
        display = "Request timeout (ms)"
    )]
    pub request_timeout_ms: u32,
    #[param(
        default = 15000,
        min = 1000,
        max = 120000,
        display = "Connect timeout (ms)",
        desc = "bound on GetEndpoints + CreateSession + ActivateSession, and on a ping"
    )]
    pub connect_timeout_ms: u32,
}

/// Never prints a secret.
impl std::fmt::Debug for ConnParams {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConnParams")
            .field("endpoint", &self.endpoint)
            .field("security_policy", &self.security_policy)
            .field("security_mode", &self.security_mode)
            .field("identity", &self.identity)
            .finish_non_exhaustive()
    }
}

/// A client connection: its params and the link's PKI directory (`None`:
/// no `data_dir`; only security None then).
#[derive(Debug, Clone, PartialEq)]
pub struct Client {
    pub p: ConnParams,
    pub pki: Option<PathBuf>,
    /// Set when a first use could not be kept ([`pki::NotKept`]).
    pub tofu_block: TofuBlock,
}

/// A first use of this connection's trust store made a session but could not
/// be kept: the owner of the connection does not open it again (each open
/// would trust any server and send it the user's credentials). The framework
/// gives each owner its own copy of the connection, at Start and after Edit;
/// a copy starts clear, so an operator's Edit or Start is what opens it again.
#[derive(Debug, Default)]
pub struct TofuBlock(std::sync::atomic::AtomicBool);

impl TofuBlock {
    pub fn set(&self) {
        self.0.store(true, std::sync::atomic::Ordering::SeqCst);
    }

    pub fn is_set(&self) -> bool {
        self.0.load(std::sync::atomic::Ordering::SeqCst)
    }
}

impl Clone for TofuBlock {
    /// A new owner's copy starts clear (see the type).
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl PartialEq for TofuBlock {
    /// Not a parameter: two connections with the same params are equal.
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

fn bad(name: &str, what: impl std::fmt::Display) -> LinkError {
    LinkError::invalid_parameter(format!("{name}: {what}"))
}

impl Params for Client {
    fn schema() -> Vec<ParamSpec> {
        ConnParams::schema()
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<Self> {
        let p = ConnParams::from_map(m)?;
        session::parse_endpoint(&p.endpoint).map_err(|e| bad("endpoint", e))?;
        if (p.security_policy == Policy::None) != (p.security_mode == Mode::None) {
            return Err(bad(
                "security_mode",
                "None goes with security policy None, Sign/SignAndEncrypt with the others",
            ));
        }
        match p.identity {
            Identity::Anonymous => {}
            Identity::Username if p.username.is_empty() => {
                return Err(bad("username", "required for identity username"))
            }
            Identity::Username => {}
            Identity::Certificate => {
                if p.user_cert_pem.is_empty() || p.user_key_pem.is_empty() {
                    return Err(bad(
                        "user_cert_pem",
                        "identity certificate needs user_cert_pem and user_key_pem",
                    ));
                }
                let cert = opcua::crypto::X509::from_pem(p.user_cert_pem.as_bytes()).map_err(
                    |opcua::crypto::X509Error| bad("user_cert_pem", "not a PEM certificate"),
                )?;
                // the library's error is a bare name (`PKeyError`), never the key
                let key = opcua::crypto::PrivateKey::from_pem(p.user_key_pem.as_bytes())
                    .map_err(|e| bad("user_key_pem", format!("not a PEM RSA private key ({e})")))?;
                if !pki::key_matches(&cert, &key) {
                    return Err(bad("user_key_pem", "does not belong to user_cert_pem"));
                }
            }
        }
        session::identity_allowed(p.identity, p.security_mode, &p.endpoint)
            .map_err(|e| bad("identity", e))?;
        if p.cert_pem.is_empty() != p.key_pem.is_empty() {
            return Err(bad("cert_pem", "cert_pem and key_pem go together"));
        }
        if !p.cert_pem.is_empty() {
            let cert = opcua::crypto::X509::from_pem(p.cert_pem.as_bytes())
                .map_err(|opcua::crypto::X509Error| bad("cert_pem", "not a PEM certificate"))?;
            // the library's error is a bare name (`PKeyError`), never the key
            let key = opcua::crypto::PrivateKey::from_pem(p.key_pem.as_bytes())
                .map_err(|e| bad("key_pem", format!("not a PEM RSA private key ({e})")))?;
            if !pki::key_matches(&cert, &key) {
                return Err(bad("key_pem", "does not belong to cert_pem"));
            }
        }
        if !p.server_cert_pem.is_empty() {
            opcua::crypto::X509::from_pem(p.server_cert_pem.as_bytes()).map_err(
                |opcua::crypto::X509Error| bad("server_cert_pem", "not a PEM certificate"),
            )?;
        }
        if !p.application_uri.contains(':') {
            return Err(bad("application_uri", "expected a URI (urn:…)"));
        }
        let pki = PKI.try_with(|d| d.clone()).ok().flatten();
        Ok(Client {
            p,
            pki,
            tofu_block: TofuBlock::default(),
        })
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        self.p.to_map()
    }
}

/// The params of a server connection (ADR 0066): an OPC UA server that
/// serves its devices' points to OPC UA clients (SCADA, HMI) as variables.
#[derive(Clone, PartialEq, wyrm_link_sdk::Params)]
pub struct ServerParams {
    #[param(
        dest,
        default = "127.0.0.1",
        display = "Listen host",
        desc = "address to listen on; 0.0.0.0 or :: for every address"
    )]
    pub listen_host: String,
    #[param(dest, default = 4840, min = 1, max = 65535, display = "Listen port")]
    pub listen_port: u32,
    #[param(
        enum,
        dest,
        default = "sign_and_encrypt",
        display = "Minimum security mode",
        desc = "none: one plain endpoint (loopback only); sign: signed and encrypted endpoints; sign_and_encrypt: encrypted only"
    )]
    pub security_mode: Mode,
    #[param(
        default = false,
        display = "Anonymous clients",
        desc = "anonymous sessions may read and subscribe, never write"
    )]
    pub allow_anonymous: bool,
    #[param(
        default = "",
        display = "User name",
        desc = "the user that may write the points marked writable"
    )]
    pub username: String,
    #[param(
        default = "",
        editor = "textarea",
        display = "User certificates (PEM)",
        desc = "X.509 user identities that log in with the writer's rights (the client proves its key)"
    )]
    pub user_certs_pem: String,
    #[param(
        default = "",
        dest,
        editor = "textarea",
        display = "Trusted client certificates (PEM)",
        desc = "application certificates of the clients allowed on secured endpoints"
    )]
    pub client_certs_pem: String,
    #[param(
        default = false,
        dest,
        display = "Trust every client certificate",
        desc = "commissioning only: any client certificate is taken and kept as trusted"
    )]
    pub trust_all_clients: bool,
    #[param(default = "urn:wyrm:opcua:server", display = "Application URI")]
    pub application_uri: String,
    #[param(
        default = "urn:wyrm:opcua:server:data",
        display = "Namespace URI",
        desc = "the namespace of the served variables"
    )]
    pub namespace_uri: String,
    #[param(
        default = "WYRM",
        display = "Root folder",
        desc = "folder under Objects that holds one folder per device"
    )]
    pub root_name: String,
    #[param(default = 20, min = 1, max = 1000, display = "Max sessions")]
    pub max_sessions: u32,
}

/// Never prints a secret.
impl std::fmt::Debug for ServerParams {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ServerParams")
            .field("listen_host", &self.listen_host)
            .field("listen_port", &self.listen_port)
            .field("security_mode", &self.security_mode)
            .field("allow_anonymous", &self.allow_anonymous)
            .finish_non_exhaustive()
    }
}

/// The writer's password of a server (a hand-written param: the derive
/// takes no `Secret` yet). Compared by its bytes, never printed.
#[derive(Clone)]
pub struct Password(Arc<Secret>);

impl Password {
    pub fn bytes(&self) -> &[u8] {
        self.0.expose()
    }

    pub fn is_empty(&self) -> bool {
        self.0.expose().is_empty()
    }
}

impl PartialEq for Password {
    fn eq(&self, other: &Self) -> bool {
        self.0.expose() == other.0.expose()
    }
}

impl std::fmt::Debug for Password {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("***")
    }
}

/// A server connection: its params, the writer's password, the parsed
/// trusted client certificates and the link's PKI directory.
#[derive(Debug, Clone, PartialEq)]
pub struct Server {
    /// Boxed: a connection of either kind stays small.
    pub p: Box<ServerParams>,
    pub password: Password,
    /// DER of each certificate of `client_certs_pem`.
    pub clients: Vec<Vec<u8>>,
    /// DER of each certificate of `user_certs_pem`.
    pub users: Vec<Vec<u8>>,
    pub pki: Option<PathBuf>,
    /// The broker side of mirror devices (none outside a link).
    pub env: mirror::EnvSlot,
}

/// The server's params: the derived ones with `password` after `username`.
fn server_schema() -> Vec<ParamSpec> {
    let mut schema = ServerParams::schema();
    let at = schema
        .iter()
        .position(|s| s.name == "username")
        .map_or(schema.len(), |i| i + 1);
    schema.insert(
        at,
        ParamSpec::new("password", TypeCode::String)
            .default("")
            .secret()
            .display("Password"),
    );
    schema
}

impl Params for Server {
    fn schema() -> Vec<ParamSpec> {
        server_schema()
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<Self> {
        let password = Password(Arc::new(Secret::new(
            field::string(m, "password")?.into_bytes(),
        )));
        // the derived params read their own fields only
        let p = ServerParams::from_map(m)?;
        let host = p.listen_host.trim();
        if host.is_empty() || host.contains(['/', ' ']) {
            return Err(bad("listen_host", "expected a host name or an address"));
        }
        if !(1..=65535).contains(&p.listen_port) {
            return Err(bad("listen_port", "1…65535"));
        }
        if p.security_mode == Mode::None && !server::is_loopback_host(host) {
            return Err(bad(
                "security_mode",
                "none only on a loopback listen_host: off this host values and passwords would travel in clear",
            ));
        }
        if p.username.is_empty() != password.is_empty() {
            return Err(bad("password", "username and password go together"));
        }
        let users = server::certs_of("user_certs_pem", &p.user_certs_pem)?;
        if p.username.is_empty() && !p.allow_anonymous && users.is_empty() {
            return Err(bad(
                "username",
                "no client could open a session: set a username, user_certs_pem or allow_anonymous",
            ));
        }
        let clients = server::client_certs(&p.client_certs_pem)?;
        for (name, uri) in [
            ("application_uri", &p.application_uri),
            ("namespace_uri", &p.namespace_uri),
        ] {
            if !uri.contains(':') {
                return Err(bad(name, "expected a URI (urn:…)"));
            }
        }
        if p.root_name.trim().is_empty() {
            return Err(bad("root_name", "must not be empty"));
        }
        let pki = PKI.try_with(|d| d.clone()).ok().flatten();
        let env = mirror::EnvSlot(MIRROR.try_with(|e| e.clone()).ok().flatten());
        Ok(Server {
            p: Box::new(p),
            password,
            clients,
            users,
            pki,
            env,
        })
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        let mut m = self.p.to_map();
        m.insert(
            "password".into(),
            Value::Str(String::from_utf8_lossy(self.password.bytes()).into_owned()),
        );
        m
    }
}

/// A connection of the link: a client of an OPC UA server (`connection`,
/// the first kind: a stored connection without a kind is one) or an OPC
/// UA server (`server`, ADR 0066).
#[derive(Debug, Clone, PartialEq)]
pub enum Conn {
    Client(Client),
    Server(Server),
}

/// The kind ids of [`Conn`].
const KIND_CLIENT: &str = "connection";
const KIND_SERVER: &str = "server";

impl Params for Conn {
    fn schema() -> Vec<ParamSpec> {
        ConnParams::schema()
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<Self> {
        Client::from_map(m).map(Conn::Client)
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        match self {
            Conn::Client(c) => c.to_map(),
            Conn::Server(s) => s.to_map(),
        }
    }

    fn kinds() -> Vec<Kind> {
        vec![
            Kind {
                id: KIND_CLIENT,
                display: "Connection",
                schema: ConnParams::schema(),
            },
            Kind {
                id: KIND_SERVER,
                display: "Server",
                schema: server_schema(),
            },
        ]
    }

    fn kind(&self) -> &'static str {
        match self {
            Conn::Client(_) => KIND_CLIENT,
            Conn::Server(_) => KIND_SERVER,
        }
    }

    fn from_kind_map(kind: &str, m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<Self> {
        match kind {
            "" | KIND_CLIENT => Client::from_map(m).map(Conn::Client),
            KIND_SERVER => Server::from_map(m).map(Conn::Server),
            _ => Err(LinkError::invalid_parameter(format!(
                "kind: unknown {kind:?}"
            ))),
        }
    }
}

/// The params of a device as entered (see [`Dev`]).
#[derive(Debug, Clone, PartialEq, wyrm_link_sdk::Params)]
pub struct DevParams {
    #[param(
        default = "",
        display = "Namespace URI",
        desc = "points without ns=/nsu= are in this namespace, found by URI on each connect"
    )]
    pub namespace_uri: String,
    #[param(
        default = 500,
        min = 1,
        max = 10000,
        display = "Max nodes per read",
        desc = "lowered to the server's MaxNodesPerRead"
    )]
    pub max_nodes_per_read: u32,
    #[param(default = 5.0, min = 0.1, max = 3600.0, display = "Ping rate (s)")]
    pub ping_s: f64,
    #[param(
        default = false,
        display = "Subscribe",
        desc = "values by an OPC UA subscription (monitored items sampled at each point's poll rate) instead of reads"
    )]
    pub subscribe: bool,
    #[param(
        default = 1000,
        min = 50,
        max = 60000,
        display = "Publishing interval (ms)",
        desc = "with subscribe: how often the server sends the changes"
    )]
    pub publish_ms: u32,
    #[param(
        default = 30.0,
        min = 0.0,
        max = 3600.0,
        display = "Node check (s)",
        desc = "with subscribe: how often the nodes of the monitored items are read again to find nodes deleted on the server; 0: never"
    )]
    pub node_check_s: f64,
    #[param(
        default = "",
        display = "Mirror (server)",
        placeholder = "wy/{site}/downstream/modbus",
        desc = "on a server connection: serve this subtree of the tree as it is (needs a read grant); the device has no points then"
    )]
    pub mirror: String,
    #[param(
        default = false,
        display = "Mirror writable (server)",
        desc = "the writer's Writes go out as ~set to nodes writable at level write, within the link's write grant"
    )]
    pub mirror_writable: bool,
    #[param(
        default = 1000,
        min = 1,
        max = 10000,
        display = "Mirror max nodes (server)",
        desc = "folders and variables served; more are left out"
    )]
    pub mirror_max_nodes: u32,
    #[param(
        default = 500,
        min = 1,
        max = 10000,
        display = "Mirror max monitored (server)",
        desc = "variables followed at once (monitored or just read)"
    )]
    pub mirror_max_monitored: u32,
}

/// A device: a group of nodes on the connection, or a mirror. A mirror opens
/// a subtree to the server's clients, so who defines or edits one holds that
/// subtree (ADR 0029, ADR 0066).
#[derive(Debug, Clone, PartialEq)]
pub struct Dev(pub DevParams);

impl std::ops::Deref for Dev {
    type Target = DevParams;
    fn deref(&self) -> &DevParams {
        &self.0
    }
}

impl Params for Dev {
    fn schema() -> Vec<ParamSpec> {
        DevParams::schema()
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<Self> {
        let p = DevParams::from_map(m)?;
        let env = MIRROR.try_with(|e| e.clone()).ok().flatten();
        let who = AUTHOR.try_with(|w| w.clone()).ok();
        if let (Some(env), Some(who)) = (env, who) {
            env.held_by(&who, &p.mirror, p.mirror_writable)?;
        }
        Ok(Dev(p))
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        self.0.to_map()
    }
}

/// The params of a point as entered (see [`Point`]).
#[derive(Debug, Clone, PartialEq, wyrm_link_sdk::Params)]
pub struct PointParams {
    #[param(
        display = "Node ID",
        placeholder = "ns=2;s=Line1.Temp",
        desc = "ns=<n>;s=…, nsu=<uri>;i=…, or s=… in the device's namespace"
    )]
    pub node_id: String,
    #[param(default = 1.0, min = 0.01, max = 86400.0, display = "Poll rate (s)")]
    pub poll_s: f64,
    #[param(default = false, display = "Writable")]
    pub writable: bool,
    #[param(default = 1.0, display = "Scaling")]
    pub scale: f64,
    #[param(default = 0.0, display = "Scaling offset")]
    pub offset: f64,
    #[param(default = "", display = "Unit")]
    pub unit: String,
    #[param(
        default = 0.0,
        min = 0.0,
        display = "Deadband",
        desc = "with subscribe: a change smaller than this (absolute, raw value) is not sent"
    )]
    pub deadband: f64,
    #[param(
        enum,
        default = "auto",
        display = "Data type (server)",
        desc = "on a server connection: the variable's DataType; auto follows the tree's value"
    )]
    pub data_type: DataType,
    #[param(
        default = false,
        display = "Array (server)",
        desc = "on a server connection with a data type: a one-dimensional array of it"
    )]
    pub array: bool,
}

/// The DataType of a served variable (ADR 0066).
#[derive(Debug, Clone, Copy, PartialEq, Eq, wyrm_link_sdk::ParamEnum)]
pub enum DataType {
    #[param(name = "auto")]
    Auto,
    #[param(name = "Boolean")]
    Boolean,
    #[param(name = "SByte")]
    SByte,
    #[param(name = "Byte")]
    Byte,
    #[param(name = "Int16")]
    Int16,
    #[param(name = "UInt16")]
    UInt16,
    #[param(name = "Int32")]
    Int32,
    #[param(name = "UInt32")]
    UInt32,
    #[param(name = "Int64")]
    Int64,
    #[param(name = "UInt64")]
    UInt64,
    #[param(name = "Float")]
    Float,
    #[param(name = "Double")]
    Double,
    #[param(name = "String")]
    String,
    #[param(name = "DateTime")]
    DateTime,
    #[param(name = "ByteString")]
    ByteString,
}

/// A point: its params and the parsed node id.
#[derive(Debug, Clone, PartialEq)]
pub struct Point {
    pub p: PointParams,
    pub node: NodeRef,
}

impl Params for Point {
    fn schema() -> Vec<ParamSpec> {
        PointParams::schema()
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<Self> {
        let p = PointParams::from_map(m)?;
        let node = conv::parse_node(&p.node_id).map_err(|e| bad("node_id", e))?;
        if p.scale == 0.0 {
            return Err(bad("scale", "must not be 0"));
        }
        if p.array && p.data_type == DataType::Auto {
            return Err(bad(
                "array",
                "goes with a data type (auto follows the value)",
            ));
        }
        if !p.deadband.is_finite() {
            return Err(bad("deadband", "must be a finite number"));
        }
        Ok(Point { p, node })
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        self.p.to_map()
    }
}

// ---------- driver ----------

/// The points of one `(device, poll period)` group.
pub struct Plan {
    points: Vec<(PointId, Point)>,
    /// The device's `max_nodes_per_read`.
    per: usize,
}

impl Plan {
    /// Read requests of one poll: chunks of the device's limit, lowered to
    /// the server's (`server`, 0: none known).
    fn chunks(&self, server: usize) -> usize {
        let per = match server {
            0 => self.per,
            s => self.per.min(s),
        };
        self.points.len().div_ceil(per.max(1)).max(1)
    }
}

/// Bound on `browse` and `get_endpoints`.
const ACTION_MS: u32 = 30_000;

pub struct OpcuaDriver;

/// The transport of a connection: a client session, or the running server.
pub enum Transport {
    Client(Box<session::ClientSession>),
    Server(Box<server::Serving>),
}

impl Driver for OpcuaDriver {
    const NAME: &'static str = "opcua";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");
    type Conn = Conn;
    type Dev = Dev;
    type Point = Point;
    type Transport = Transport;
    type Plan = Plan;

    async fn open(conn: &Conn) -> Result<Transport, DriverError> {
        match conn {
            Conn::Client(c) => session::ClientSession::open(c)
                .await
                .map(|s| Transport::Client(Box::new(s))),
            Conn::Server(s) => server::Serving::open(s)
                .await
                .map(|s| Transport::Server(Box::new(s))),
        }
    }

    async fn ping(t: &mut Transport, _dev: &Dev) -> Result<(), DriverError> {
        match t {
            Transport::Client(c) => c.ping().await,
            // never pinged (a server kind)
            Transport::Server(_) => Ok(()),
        }
    }

    fn plan(dev: &Dev, points: &[(PointId, Point)]) -> Plan {
        Plan {
            points: points.to_vec(),
            per: usize::try_from(dev.max_nodes_per_read.max(1)).unwrap_or(usize::MAX),
        }
    }

    async fn poll(
        t: &mut Transport,
        dev: &Dev,
        plan: &Plan,
    ) -> Vec<(PointId, Result<Value, DriverError>)> {
        match t {
            Transport::Client(c) => c.poll(dev, &plan.points).await,
            // never polled (a server kind)
            Transport::Server(_) => Vec::new(),
        }
    }

    async fn write(
        t: &mut Transport,
        dev: &Dev,
        id: &str,
        point: &Point,
        v: &Value,
    ) -> Result<(), DriverError> {
        match t {
            Transport::Client(c) => {
                if !point.p.writable {
                    return Err(DriverError::Point("point is read-only".into()));
                }
                c.write(dev, point, v).await
            }
            // The value set is the value served (no I/O).
            Transport::Server(s) => s.set(dev, id, point, v),
        }
    }

    fn point_meta(p: &Point) -> NodeMeta {
        let scaled = p.p.scale != 1.0 || p.p.offset != 0.0;
        // The type comes from the server; a scaled point is a number.
        let mut m = if scaled {
            NodeMeta::number()
        } else {
            NodeMeta::leaf(TypeCode::Dynamic)
        }
        .writable(if p.p.writable {
            Writable::Write
        } else {
            Writable::Never
        });
        if !p.p.unit.is_empty() {
            m = m.unit(p.p.unit.clone());
        }
        m
    }

    fn poll_period(p: &Point) -> Duration {
        Duration::from_secs_f64(p.p.poll_s)
    }

    fn ping_period(dev: &Dev) -> Option<Duration> {
        Some(Duration::from_secs_f64(dev.ping_s))
    }

    fn io_timeout(conn: &Conn) -> Duration {
        match conn {
            Conn::Client(c) => Duration::from_millis(c.p.connect_timeout_ms.into()),
            Conn::Server(_) => server::OPEN_TIMEOUT,
        }
    }

    fn poll_timeout(conn: &Conn, plan: &Plan) -> Duration {
        let Conn::Client(c) = conn else {
            return server::OPEN_TIMEOUT;
        };
        // the server's limit as the last open of this endpoint read it
        let chunks = plan.chunks(session::server_limit(&c.p.endpoint));
        let per = Duration::from_millis(u64::from(c.p.request_timeout_ms) + 1000);
        // a subscribed device may first create its monitored items
        per * u32::try_from(chunks.saturating_mul(2)).unwrap_or(u32::MAX)
    }

    fn write_timeout(conn: &Conn, _point: &Point) -> Duration {
        match conn {
            // the data type read, then the write
            Conn::Client(c) => Duration::from_millis(2 * u64::from(c.p.request_timeout_ms) + 1000),
            Conn::Server(_) => server::OPEN_TIMEOUT,
        }
    }

    fn actions(level: Level, _kind: &str) -> Vec<(&'static str, ActionMeta)> {
        match level {
            Level::Device => vec![(
                "browse",
                // Commissioning: it walks the server's address space (not
                // only the configured points) and holds the connection.
                ActionMeta::new()
                    .level(Perm::Config)
                    .display("Browse")
                    .timeout_ms(ACTION_MS)
                    .result(ActionResult::Type(TypeCode::Array))
                    .param(
                        "node",
                        ParamMeta {
                            default: Some(Value::Str("i=85".into())),
                            ..ParamMeta::of(TypeCode::String)
                                .display("Node ID")
                                .description("start node; i=85 is the Objects folder")
                        },
                    )
                    .param(
                        "depth",
                        ParamMeta {
                            default: Some(Value::UInt(1)),
                            ..ParamMeta::of(TypeCode::Number)
                                .display("Depth")
                                .description("levels below the node, 1…5")
                        },
                    )
                    .param(
                        "limit",
                        ParamMeta {
                            default: Some(Value::UInt(500)),
                            ..ParamMeta::of(TypeCode::Number)
                                .display("Limit")
                                .description("at most this many nodes, 1…5000")
                        },
                    ),
            )],
            Level::Connection => vec![(
                "get_endpoints",
                // Commissioning: opens a second TCP connection.
                ActionMeta::new()
                    .level(Perm::Config)
                    .display("Get endpoints")
                    .timeout_ms(ACTION_MS)
                    .result(ActionResult::Type(TypeCode::Array)),
            )],
        }
    }

    fn server_actions(level: Level, _kind: &str) -> Vec<(&'static str, ActionMeta)> {
        match level {
            Level::Device => vec![(
                "mirror_status",
                // What a mirror device serves: counts and the last error.
                ActionMeta::new()
                    .level(Perm::Read)
                    .display("Mirror status")
                    .result(ActionResult::Type(TypeCode::Map)),
            )],
            Level::Connection => vec![
                (
                    "rejected_clients",
                    // Commissioning: client certificates the server refused.
                    ActionMeta::new()
                        .level(Perm::Config)
                        .display("Rejected client certificates")
                        .result(ActionResult::Type(TypeCode::Array)),
                ),
                (
                    "trust_client",
                    // Changes who may open a session: config.
                    ActionMeta::new()
                        .level(Perm::Config)
                        .display("Trust client certificate")
                        .param(
                            "thumbprint",
                            ParamMeta::of(TypeCode::String)
                                .display("Thumbprint")
                                .description("SHA-1 hex of a rejected certificate"),
                        ),
                ),
            ],
        }
    }

    async fn invoke(
        t: &mut Transport,
        _conn: &Conn,
        target: Target<'_, Self>,
        action: &str,
        args: &Value,
    ) -> Result<Value, LinkError> {
        let empty = BTreeMap::new();
        let args = match args {
            Value::Map(m) => m,
            _ => &empty,
        };
        let t = match t {
            Transport::Client(c) => c,
            Transport::Server(s) => {
                let device = match target {
                    Target::Device { id, .. } => Some(id),
                    _ => None,
                };
                return s.invoke(device, action, args).await;
            }
        };
        match (target, action) {
            (Target::Device { dev, .. }, "browse") => {
                let node = match args.get("node") {
                    None | Some(Value::Null) => "i=85".to_owned(),
                    Some(Value::Str(s)) => s.clone(),
                    Some(_) => return Err(bad("node", "expected a node id")),
                };
                let node = conv::parse_node(&node).map_err(|e| bad("node", e))?;
                let depth = u32::try_from(arg_uint(args, "depth", 1, (1, 5))?)
                    .map_err(|e| bad("depth", e.to_string()))?;
                let limit = usize::try_from(arg_uint(args, "limit", 500, (1, 5000))?)
                    .map_err(|e| bad("limit", e.to_string()))?;
                t.browse(dev, &node, depth, limit).await
            }
            (Target::Connection, "get_endpoints") => t.get_endpoints().await,
            _ => Err(LinkError::not_supported(format!("action {action}"))),
        }
    }

    const DIAGNOSTICS: bool = true;

    fn take_outcomes(t: &mut Transport) -> Vec<Outcome> {
        match t {
            Transport::Client(c) => c.take_outcomes(),
            Transport::Server(s) => s.take_outcomes(),
        }
    }

    fn status_note(t: &Transport) -> Option<String> {
        match t {
            Transport::Client(c) => c.note(),
            Transport::Server(s) => s.note(),
        }
    }

    fn is_server(conn: &Conn) -> bool {
        matches!(conn, Conn::Server(_))
    }

    fn serve(t: &mut Transport, devs: &[Served<'_, Self>]) -> Vec<(String, String)> {
        match t {
            Transport::Server(s) => s.serve(devs),
            Transport::Client(_) => Vec::new(),
        }
    }

    async fn remote(t: &mut Transport) -> Result<(), DriverError> {
        match t {
            Transport::Server(s) => s.remote().await,
            Transport::Client(_) => std::future::pending().await,
        }
    }

    fn apply_remote(t: &mut Transport, since: tokio::time::Instant) -> Remote {
        match t {
            Transport::Server(s) => s.apply_remote(since),
            Transport::Client(_) => Remote {
                dev: None,
                done: None,
            },
        }
    }

    fn take_changed(t: &mut Transport) -> Vec<Changed> {
        match t {
            Transport::Server(s) => s.take_changed(),
            Transport::Client(_) => Vec::new(),
        }
    }
}

/// A whole-number arg in `min..=max`, `default` when absent.
fn arg_uint(
    args: &BTreeMap<String, Value>,
    name: &str,
    default: u64,
    (min, max): (u64, u64),
) -> Result<u64, LinkError> {
    let n = match args.get(name) {
        None | Some(Value::Null) => default,
        Some(v) => v
            .to_int()
            .map_err(|e| bad(name, format!("expected a whole number ({e})")))?,
    };
    if n < min || n > max {
        return Err(bad(name, format!("{n} not in {min}…{max}")));
    }
    Ok(n)
}

// ---------- the link ----------

/// The `opcua` link: [`Framework`] running [`OpcuaDriver`], with the link's
/// PKI directory (`<data_dir>/opcua-pki`) in scope while connection params
/// are parsed (start, `add_connection`, `edit`, imports).
pub struct Opcua {
    inner: Framework<OpcuaDriver>,
    pki: Option<PathBuf>,
    env: mirror::Env,
    ctx: LinkCtx,
}

wyrm_core::name_enum! {
    /// The connection actions that change who opens sessions on a server:
    /// whoever runs one holds every mirror of it.
    enum SessionGate as "server session action" without codec {
        Edit => "edit",
        TrustClient => "trust_client",
    }
}

impl Opcua {
    /// Who may open sessions on a server (its params, `trust_client`) is
    /// who reads, and writes, its mirrors: the caller holds each of them.
    fn check_mirrors(&self, conn: &str, who: &Caller) -> wyrm_link_sdk::Result<()> {
        let devs = self.ctx.meta(conn).and_then(|m| m.children);
        for dev in devs.unwrap_or_default() {
            let cfg = self.ctx.meta(&format!("{conn}/{dev}")).and_then(|m| m.cfg);
            let Some(cfg) = cfg else { continue };
            // a stored device that no longer reads is held as a whole
            let p = DevParams::from_map(&cfg).map_err(|e| {
                LinkError::new(Status::PermissionDenied, format!("device {dev}: {e}"))
            })?;
            self.env.held_by(who, &p.mirror, p.mirror_writable)?;
        }
        Ok(())
    }
}

impl Link for Opcua {
    const NAME: &'static str = OpcuaDriver::NAME;
    const VERSION: &'static str = OpcuaDriver::VERSION;
    type Config = Tree;

    async fn start(tree: Tree, ctx: LinkCtx) -> wyrm_link_sdk::Result<Self> {
        let pki = ctx.data_dir().map(session::pki_root);
        if let Some(root) = &pki {
            // supplied keys a stopped process left on disk
            let root = root.clone();
            if let Err(e) = tokio::task::spawn_blocking(move || pki::sweep(&root)).await {
                tracing::warn!("opc ua: the key sweep did not finish: {e}");
            }
        }
        let env = mirror::Env::of(&ctx);
        let kept = ctx.clone();
        let inner = PKI
            .scope(
                pki.clone(),
                MIRROR.scope(
                    Some(env.clone()),
                    <Framework<OpcuaDriver> as Link>::start(tree, ctx),
                ),
            )
            .await?;
        Ok(Self {
            inner,
            pki,
            env,
            ctx: kept,
        })
    }

    async fn on_set(
        &mut self,
        path: &str,
        value: Value,
        who: &Caller,
    ) -> wyrm_link_sdk::Result<()> {
        PKI.scope(
            self.pki.clone(),
            MIRROR.scope(
                Some(self.env.clone()),
                // a param set through a leaf is checked as an edit is
                AUTHOR.scope(who.clone(), self.inner.on_set(path, value, who)),
            ),
        )
        .await
    }

    async fn on_invoke(
        &mut self,
        path: &str,
        action: &str,
        args: Value,
        who: &Caller,
        out: ReplySink,
    ) -> wyrm_link_sdk::Result<()> {
        if SessionGate::from_name(action).is_some() && !path.contains('/') {
            self.check_mirrors(path, who)?;
        }
        PKI.scope(
            self.pki.clone(),
            MIRROR.scope(
                Some(self.env.clone()),
                AUTHOR.scope(
                    who.clone(),
                    self.inner.on_invoke(path, action, args, who, out),
                ),
            ),
        )
        .await
    }

    async fn stop(&mut self) {
        self.inner.stop().await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(kv: &[(&str, Value)]) -> Value {
        Value::Map(
            kv.iter()
                .map(|(k, v)| ((*k).to_owned(), v.clone()))
                .collect(),
        )
    }

    #[test]
    fn conn_rules() {
        let ok =
            Client::from_value(&map(&[("endpoint", "opc.tcp://127.0.0.1:4840/".into())])).unwrap();
        assert_eq!(ok.p.security_policy, Policy::None);
        assert_eq!(ok.p.request_timeout_ms, 5000);
        assert_eq!(ok.pki, None, "outside a link: no PKI directory");
        for bad in [
            map(&[]),
            map(&[("endpoint", "http://x".into())]),
            map(&[("endpoint", "opc.tcp://".into())]),
            map(&[
                ("endpoint", "opc.tcp://h:1/".into()),
                ("security_policy", "Basic256Sha256".into()),
            ]),
            map(&[
                ("endpoint", "opc.tcp://h:1/".into()),
                ("security_mode", "sign".into()),
            ]),
            map(&[
                ("endpoint", "opc.tcp://h:1/".into()),
                ("identity", "username".into()),
            ]),
            map(&[
                ("endpoint", "opc.tcp://h:1/".into()),
                ("identity", "certificate".into()),
            ]),
            map(&[
                ("endpoint", "opc.tcp://h:1/".into()),
                ("cert_pem", "x".into()),
            ]),
            map(&[
                ("endpoint", "opc.tcp://h:1/".into()),
                ("server_cert_pem", "x".into()),
            ]),
            map(&[
                ("endpoint", "opc.tcp://h:1/".into()),
                ("request_timeout_ms", 50u64.into()),
            ]),
            map(&[
                ("endpoint", "opc.tcp://h:1/".into()),
                ("session_timeout_ms", 99_999_999u64.into()),
            ]),
            map(&[
                ("endpoint", "opc.tcp://h:1/".into()),
                ("application_uri", "nouri".into()),
            ]),
        ] {
            assert!(Client::from_value(&bad).is_err(), "{bad:?}");
        }
        // a key's content never appears in an error
        let e = Client::from_value(&map(&[
            ("endpoint", "opc.tcp://h:1/".into()),
            ("cert_pem", "not-a-cert".into()),
            ("key_pem", "very-private".into()),
        ]))
        .unwrap_err();
        assert!(!e.message.contains("very-private"), "{}", e.message);
        let c = Client::from_value(&map(&[
            ("endpoint", "opc.tcp://127.0.0.1:1/".into()),
            ("identity", "username".into()),
            ("username", "u".into()),
            ("password", "pw-secret".into()),
        ]))
        .unwrap();
        assert!(!format!("{c:?}").contains("pw-secret"));
        assert!(!c
            .public_map()
            .values()
            .any(|v| *v == Value::from("pw-secret")));
    }

    /// A key that is not its certificate's is refused at param time, for
    /// the application certificate and for the X.509 user identity.
    #[test]
    fn keys_must_belong_to_their_certificates() {
        let gen = || {
            let (x, k) = opcua::crypto::X509::cert_and_pkey(&opcua::crypto::X509Data {
                key_size: 2048,
                common_name: "t".into(),
                organization: String::new(),
                organizational_unit: String::new(),
                country: String::new(),
                state: String::new(),
                alt_host_names: opcua::crypto::X509Data::alt_host_names(
                    "urn:t", None, false, false, false,
                ),
                certificate_duration_days: 1,
            })
            .unwrap();
            (
                pki::pem("CERTIFICATE", &x.to_der().unwrap()),
                pki::pem("PRIVATE KEY", k.to_der().unwrap().as_bytes()),
            )
        };
        let (cert_a, key_a) = gen();
        let (_, key_b) = gen();
        let app = |key: &str| {
            Client::from_value(&map(&[
                ("endpoint", "opc.tcp://127.0.0.1:1/".into()),
                ("cert_pem", cert_a.as_str().into()),
                ("key_pem", key.into()),
            ]))
        };
        assert!(app(&key_a).is_ok());
        let e = app(&key_b).unwrap_err();
        assert!(e.message.contains("does not belong"), "{}", e.message);
        let user = |key: &str| {
            Client::from_value(&map(&[
                ("endpoint", "opc.tcp://127.0.0.1:1/".into()),
                ("identity", "certificate".into()),
                ("user_cert_pem", cert_a.as_str().into()),
                ("user_key_pem", key.into()),
            ]))
        };
        assert!(user(&key_a).is_ok());
        assert!(user(&key_b).is_err());
    }

    #[tokio::test]
    async fn conn_takes_the_pki_directory_in_scope() {
        let v = map(&[("endpoint", "opc.tcp://h:1/".into())]);
        let c = PKI
            .scope(Some(PathBuf::from("/x/opcua-pki")), async {
                Client::from_value(&v)
            })
            .await
            .unwrap();
        assert_eq!(c.pki, Some(PathBuf::from("/x/opcua-pki")));
    }

    /// Re-audit of #125: a first use that could not be kept refused its session, and the
    /// next open trusted any server again. A blocked connection opens nothing (no network:
    /// the endpoint's host does not resolve and is never asked), until the framework gives a
    /// new owner a copy, at Start or after Edit.
    #[tokio::test]
    async fn a_blocked_first_use_opens_nothing_until_start_or_edit() {
        let v = map(&[("endpoint", "opc.tcp://never.invalid:4840/".into())]);
        let client = Client::from_value(&v).unwrap();
        client.tofu_block.set();
        let c = Conn::Client(client);
        let e = OpcuaDriver::open(&c).await.err().map(|e| e.to_string());
        let e = e.unwrap_or_default();
        assert!(e.contains("does not open again"), "{e}");
        // a new owner (Start, or Edit: a new value) starts clear
        let Conn::Client(client) = &c else {
            panic!("a client connection")
        };
        assert!(!client.clone().tofu_block.is_set());
        assert_eq!(c.clone(), c, "the block is not a parameter");
    }

    #[test]
    fn point_rules() {
        let p = Point::from_value(&map(&[("node_id", "ns=2;s=a".into())])).unwrap();
        assert_eq!(p.p.poll_s, 1.0);
        assert_eq!(Point::from_value(&p.to_value()).unwrap(), p);
        for bad in [
            map(&[]),
            map(&[("node_id", "x".into())]),
            map(&[("node_id", "ns=2;s=a".into()), ("scale", 0.0.into())]),
            map(&[("node_id", "ns=2;s=a".into()), ("poll_s", 0.0.into())]),
        ] {
            assert!(Point::from_value(&bad).is_err(), "{bad:?}");
        }
        let meta = OpcuaDriver::point_meta(&p);
        assert_eq!(meta.ty, Some(TypeCode::Dynamic));
    }

    #[test]
    fn plans_count_chunks() {
        let dev = Dev::from_value(&map(&[("max_nodes_per_read", 2u64.into())])).unwrap();
        let p = Point::from_value(&map(&[("node_id", "i=1".into())])).unwrap();
        let pts: Vec<_> = (0..5).map(|i| (format!("p{i}"), p.clone())).collect();
        assert_eq!(OpcuaDriver::plan(&dev, &pts).chunks(0), 3);
        assert_eq!(OpcuaDriver::plan(&dev, &[]).chunks(0), 1);
        // the server's limit lowers the device's
        assert_eq!(OpcuaDriver::plan(&dev, &pts).chunks(1), 5);
        assert_eq!(OpcuaDriver::plan(&dev, &pts).chunks(100), 3);
        assert!(Dev::from_value(&map(&[("max_nodes_per_read", 0u64.into())])).is_err());
    }
}
