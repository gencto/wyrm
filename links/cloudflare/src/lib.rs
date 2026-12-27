//! Cloudflare Tunnel on the driver framework (ADR 0004, ADR 0080): the gateway reached by a
//! public name without a public address or an open port, the nodes and routes of Cloudflare
//! Mesh (ADR 0081), and the state of both in the tree.
//!
//! Tree: `<conn>/<device>/<point>`. A connection ([`Conn`]) is one Cloudflare account with
//! an API token; a device ([`Dev`]) is one tunnel or one Mesh node; a point ([`Point`]) is
//! one thing Cloudflare tells of it ([`Field`]). Every point is read only.
//!
//! * `publish_gateway` (config) makes a tunnel, its one route to this host's loopback port
//!   where the gateway listens for the tunnel (`gateway.tunnel`), and the DNS record, then
//!   adds the tunnel as a device. It never changes what it did not make ([`api::Api::publish`]).
//! * `create_mesh_node` (config) makes a node of the Mesh and adds it as a device; its
//!   `open_route` / `close_route` (config) lead a private network to it.
//! * `open_access` / `close_access` (config) lead one private address to a tunnel or node for
//!   a limited time ([`access`]).
//! * `connector_token` (config) answers with the token the connector runs with. The link
//!   keeps it nowhere.
//! * `list_tunnels`, `list_mesh_nodes` (config), `read_routes` (read), `create_points` (config).
//!
//! The link runs no connector: `cloudflared` or the Mesh client is a service of its own,
//! so a crash of it or of the broker leaves the other alone. At most three requests per device
//! and poll period (default 30 s); an account's API takes 1200 requests in 5 minutes.

#![forbid(unsafe_code)]

pub mod access;
pub mod api;
pub mod decode;
#[cfg(feature = "sim")]
pub mod sim;

use api::{Api, ApiError, Connector};
use decode::{Connection, Network, Tunnel, TunnelStatus};
use std::collections::BTreeMap;
use std::net::Ipv4Addr;
use std::time::Duration;
use tokio::sync::mpsc;
use tokio::task::JoinSet;
use wyrm_core::meta::{ActionResult, Writable};
use wyrm_core::named::Named;
use wyrm_core::weburl::{HttpUrl, SchemeCase};
use wyrm_core::{ActionMeta, NodeMeta, Perm, Status, TypeCode, Value};
use wyrm_link_sdk::driver::branch::{Level as BLevel, Node};
use wyrm_link_sdk::driver::params::{field as pf, ParamSpec};
use wyrm_link_sdk::driver::{
    Arrival, Driver, DriverError, FolderImport, Framework, Later, Level, Params, PointId, Target,
};
use wyrm_link_sdk::{Args, LinkError, Params, Secret};

/// The `cloudflare` link: the framework running [`CloudflareDriver`].
pub type Cloudflare = Framework<CloudflareDriver>;

/// Cloudflare's client API.
pub const API_URL: &str = "https://api.cloudflare.com/client/v4";

const LIST_TUNNELS: &str = "list_tunnels";
const PUBLISH_GATEWAY: &str = "publish_gateway";
const CONNECTOR_TOKEN: &str = "connector_token";
const CREATE_MESH_NODE: &str = "create_mesh_node";
const LIST_MESH_NODES: &str = "list_mesh_nodes";
const OPEN_ROUTE: &str = "open_route";
const CLOSE_ROUTE: &str = "close_route";
const OPEN_ACCESS: &str = "open_access";
const CLOSE_ACCESS: &str = "close_access";
const READ_ROUTES: &str = "read_routes";
const CREATE_POINTS: &str = "create_points";
/// Bound on an action of several requests.
const ACTION_MS: u32 = 120_000;
/// Tunnels published and not yet added as devices.
const ARRIVALS: usize = 16;

fn bad(param: &str, e: impl std::fmt::Display) -> LinkError {
    LinkError::invalid_parameter(format!("{param}: {e}"))
}

/// An id of Cloudflare goes into a path as it is: 32 hex digits, or those of a UUID.
fn check_id(param: &str, id: &str, uuid: bool) -> Result<(), LinkError> {
    let digits = |s: &str, n: usize| {
        s.len() == n && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    };
    let groups = [8, 4, 4, 4, 12];
    let ok = if uuid {
        id.split('-').count() == groups.len()
            && id.split('-').zip(groups).all(|(s, n)| digits(s, n))
    } else {
        digits(id, 32)
    };
    if ok {
        return Ok(());
    }
    Err(bad(
        param,
        if uuid {
            "a tunnel ID (f70ff985-a4ef-4643-bbbc-4a0ed4fc8415)"
        } else {
            "32 hex digits, as the dashboard shows it"
        },
    ))
}

// ---------- nodes ----------

/// One account.
#[derive(Clone)]
pub struct Conn {
    pub account_id: String,
    api_token: Secret,
    pub api_url: String,
    /// Bound on each request.
    pub timeout_ms: u32,
}

impl std::fmt::Debug for Conn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "account at {} (secrets hidden)", self.api_url)
    }
}

impl PartialEq for Conn {
    fn eq(&self, other: &Self) -> bool {
        self.to_map() == other.to_map()
    }
}

impl Params for Conn {
    fn schema() -> Vec<ParamSpec> {
        vec![
            ParamSpec::new("account_id", TypeCode::String)
                .desc("32 hex digits, on the account's page of the dashboard")
                .display("Account ID")
                .dest(),
            ParamSpec::new("api_token", TypeCode::String)
                .secret()
                .desc(
                    "a token with Cloudflare Tunnel: Edit on the account and DNS: Edit on the zone",
                )
                .display("API token"),
            ParamSpec::new("api_url", TypeCode::String)
                .default(API_URL)
                .display("API URL")
                .dest(),
            ParamSpec::new("timeout_ms", TypeCode::Number)
                .default(10_000u64)
                .bounds(500.0, 60_000.0)
                .display("Timeout (ms)"),
        ]
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<Self> {
        let c = Conn {
            account_id: pf::string(m, "account_id")?.trim().to_owned(),
            api_token: Secret::new(pf::string(m, "api_token")?.trim().to_owned()),
            api_url: pf::string(m, "api_url")?.trim().to_owned(),
            timeout_ms: pf::int(m, "timeout_ms")?,
        };
        check_id("account_id", &c.account_id, false)?;
        api::parse_url(&c.api_url).map_err(|e| bad("api_url", e))?;
        // it goes into a header as it is; an imported connection has none yet
        if !c.api_token.expose().iter().all(u8::is_ascii_graphic) {
            return Err(bad("api_token", "printable ASCII without spaces"));
        }
        Ok(c)
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        let token = self.api_token.expose_str().unwrap_or_default().to_owned();
        BTreeMap::from([
            ("account_id".into(), Value::Str(self.account_id.clone())),
            ("api_token".into(), Value::Str(token)),
            ("api_url".into(), Value::Str(self.api_url.clone())),
            ("timeout_ms".into(), Value::UInt(self.timeout_ms.into())),
        ])
    }
}

/// The fields of a tunnel; [`TunnelDev`] checks them.
#[derive(Debug, Clone, PartialEq, Params)]
pub struct TunnelFields {
    #[param(display = "Tunnel ID")]
    pub tunnel_id: String,
    #[param(default = 60.0, min = 10.0, max = 3600.0, display = "Ping rate (s)")]
    pub ping_s: f64,
}

/// One tunnel.
#[derive(Debug, Clone, PartialEq)]
pub struct TunnelDev(TunnelFields);

impl Params for TunnelDev {
    fn schema() -> Vec<ParamSpec> {
        TunnelFields::schema()
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<Self> {
        let d = TunnelFields::from_map(m)?;
        check_id("tunnel_id", &d.tunnel_id, true)?;
        Ok(TunnelDev(d))
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        self.0.to_map()
    }
}

/// The fields of a Mesh node; [`MeshDev`] checks them.
#[derive(Debug, Clone, PartialEq, Params)]
pub struct MeshFields {
    #[param(display = "Node ID")]
    pub node_id: String,
    #[param(default = 60.0, min = 10.0, max = 3600.0, display = "Ping rate (s)")]
    pub ping_s: f64,
}

/// One node of Cloudflare Mesh.
#[derive(Debug, Clone, PartialEq)]
pub struct MeshDev(MeshFields);

impl Params for MeshDev {
    fn schema() -> Vec<ParamSpec> {
        MeshFields::schema()
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<Self> {
        let d = MeshFields::from_map(m)?;
        check_id("node_id", &d.node_id, true)?;
        Ok(MeshDev(d))
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        self.0.to_map()
    }
}

const MESH_NODE: &str = "mesh_node";

/// A device. The first kind is that of a device kept before there were two.
#[derive(Debug, Clone, PartialEq, Params)]
pub enum Dev {
    #[param(name = "tunnel", display = "Tunnel")]
    Tunnel(TunnelDev),
    #[param(name = "mesh_node", display = "Mesh node")]
    Mesh(MeshDev),
}

impl Dev {
    /// The device of what an action made.
    fn arrived(of: Connector, id: String) -> Self {
        let ping_s = 60.0;
        match of {
            Connector::Tunnel => Dev::Tunnel(TunnelDev(TunnelFields {
                tunnel_id: id,
                ping_s,
            })),
            Connector::Mesh => Dev::Mesh(MeshDev(MeshFields {
                node_id: id,
                ping_s,
            })),
        }
    }

    fn at(&self) -> (Connector, &str) {
        match self {
            Dev::Tunnel(d) => (Connector::Tunnel, &d.0.tunnel_id),
            Dev::Mesh(d) => (Connector::Mesh, &d.0.node_id),
        }
    }

    fn ping_s(&self) -> f64 {
        match self {
            Dev::Tunnel(d) => d.0.ping_s,
            Dev::Mesh(d) => d.0.ping_s,
        }
    }
}

wyrm_core::name_enum! {
    /// What a point shows of its tunnel or Mesh node.
    pub enum Field as "tunnel field" {
        /// [`TunnelStatus`].
        Status => "tunnel_status",
        /// Open connections of the connector; a healthy one has four.
        Connections => "connections",
        /// The Cloudflare locations they end at.
        Locations => "locations",
        /// Since when the tunnel is connected (RFC 3339, UTC).
        ConnectedSince => "connected_since",
        /// The public address the connector comes from.
        OriginIp => "origin_ip",
        /// The version of `cloudflared`, or of a node's client.
        ConnectorVersion => "connector_version",
        /// The addresses `open_access` opened, each with its end; empty when none is.
        OpenAccess => "open_access",
    }
}

/// One thing Cloudflare tells of a tunnel.
#[derive(Debug, Clone, PartialEq, Params)]
pub struct Point {
    #[param(named, display = "Field")]
    pub field: Field,
    #[param(default = 30.0, min = 10.0, max = 3600.0, display = "Poll rate (s)")]
    pub poll_s: f64,
}

/// An answer several points of one poll share.
type Shared<T> = Result<T, DriverError>;

/// What a poll asked, each a request of its own.
struct Answers {
    tunnel: Shared<Tunnel>,
    open: Shared<Vec<Connection>>,
    networks: Shared<Vec<Network>>,
}

/// The request that tells a field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ask {
    Tunnel,
    Connections,
    Networks,
}

/// In place of an answer that no point of the poll needs.
fn unasked() -> DriverError {
    DriverError::Point("not asked".into())
}

impl Field {
    fn ask(self) -> Ask {
        match self {
            Field::Status | Field::ConnectedSince => Ask::Tunnel,
            Field::Connections | Field::Locations | Field::OriginIp | Field::ConnectorVersion => {
                Ask::Connections
            }
            Field::OpenAccess => Ask::Networks,
        }
    }

    fn of(self, a: &Answers) -> Result<Value, DriverError> {
        let tunnel = || a.tunnel.as_ref().map_err(Clone::clone);
        let open = || a.open.as_ref().map_err(Clone::clone);
        // of the connections, without repeats, in one order
        let each = |f: fn(&Connection) -> &str| {
            let set: std::collections::BTreeSet<&str> =
                open()?.iter().map(f).filter(|s| !s.is_empty()).collect();
            Ok(Value::Str(set.into_iter().collect::<Vec<_>>().join(", ")))
        };
        match self {
            Field::Status => {
                let status = &tunnel()?.status;
                TunnelStatus::from_name(status)
                    .map(|s| Value::UInt(u64::try_from(s.index()).unwrap_or(u64::MAX)))
                    .ok_or_else(|| DriverError::Point(format!("unknown state {status:?}")))
            }
            Field::ConnectedSince => Ok(Value::Str(tunnel()?.connected_since.clone())),
            Field::Connections => Ok(Value::UInt(
                u64::try_from(open()?.len()).unwrap_or(u64::MAX),
            )),
            Field::Locations => each(|c| &c.colo),
            Field::OriginIp => each(|c| &c.origin_ip),
            Field::ConnectorVersion => each(|c| &c.version),
            Field::OpenAccess => {
                let all = a.networks.as_ref().map_err(Clone::clone)?;
                Ok(Value::Str(access::shown(all)))
            }
        }
    }
}

// ---------- actions ----------

/// `publish_gateway`.
#[derive(Args)]
struct PublishGateway {
    #[param(
        display = "Public name",
        trim,
        nonempty,
        placeholder = "plant.example.com",
        desc = "The name people open; the same as gateway.tunnel.hostname of the broker's file."
    )]
    hostname: String,
    #[param(
        display = "Zone ID",
        trim,
        desc = "Of the domain the name is in (32 hex digits)."
    )]
    zone_id: String,
    #[param(
        display = "Tunnel name",
        trim,
        desc = "Empty: wyrm- and the public name."
    )]
    tunnel_name: Option<String>,
    #[param(
        display = "Gateway port",
        default = 8446,
        min = 1,
        max = 65535,
        desc = "Of gateway.tunnel.listen, on the loopback address of the host cloudflared runs on."
    )]
    port: u64,
}

/// The largest name of a tunnel.
const MAX_TUNNEL_NAME: usize = 100;

/// A public DNS name in lower case, with a dot, and nothing beside it.
fn check_hostname(h: &str) -> Result<(), LinkError> {
    let ok = h.len() <= 253
        && h.contains('.')
        && h.split('.').all(|l| {
            !l.is_empty()
                && l.len() <= 63
                && !l.starts_with('-')
                && !l.ends_with('-')
                && l.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
        && HttpUrl::parse(&format!("https://{h}"), SchemeCase::Lower)
            .is_ok_and(|u| !matches!(u.host(), wyrm_core::weburl::Host::Ip(_)));
    if ok {
        Ok(())
    } else {
        Err(bad(
            "hostname",
            "a public name in lower case (plant.example.com)",
        ))
    }
}

async fn publish_gateway(
    api: Api,
    added: mpsc::Sender<Added>,
    a: PublishGateway,
) -> Result<Value, LinkError> {
    check_hostname(&a.hostname)?;
    check_id("zone_id", &a.zone_id, false)?;
    let name = a
        .tunnel_name
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| format!("wyrm-{}", a.hostname));
    if name.chars().count() > MAX_TUNNEL_NAME || name.chars().any(char::is_control) {
        return Err(bad(
            "tunnel_name",
            format!("at most {MAX_TUNNEL_NAME} characters"),
        ));
    }
    let service = format!("http://127.0.0.1:{}", a.port);
    let p = api
        .publish(&name, &a.zone_id, &a.hostname, &service)
        .await
        .map_err(link_error)?;
    let device = a.hostname.replace('.', "_");
    let row = Value::Map(BTreeMap::from([
        ("tunnel_id".into(), Value::Str(p.tunnel.id.clone())),
        ("tunnel_name".into(), Value::Str(name)),
        ("url".into(), Value::Str(format!("https://{}", a.hostname))),
        ("service".into(), Value::Str(service)),
        ("device".into(), Value::Str(device.clone())),
        ("created".into(), Value::Bool(p.created)),
    ]));
    // full: the tunnel stands, and list_tunnels names it
    let _full = added.try_send(Added {
        device,
        of: Connector::Tunnel,
        tunnel: p.tunnel,
    });
    Ok(row)
}

/// `create_mesh_node`.
#[derive(Args)]
struct CreateMeshNode {
    #[param(
        display = "Name",
        trim,
        nonempty,
        placeholder = "plant",
        desc = "Of the node in the Mesh and of its device here: a-z, 0-9, _ and -."
    )]
    name: String,
}

/// `open_route`.
#[derive(Args)]
struct OpenRoute {
    #[param(
        display = "Network",
        trim,
        nonempty,
        placeholder = "192.168.10.0/24",
        desc = "A private IPv4 network the node's host reaches; everyone in the Mesh can then reach it."
    )]
    network: String,
    #[param(display = "Comment", trim, desc = "Shown in Cloudflare's dashboard.")]
    comment: Option<String>,
}

/// `close_route`.
#[derive(Args)]
struct CloseRoute {
    #[param(display = "Network", trim, nonempty, placeholder = "192.168.10.0/24")]
    network: String,
}

/// Cloudflare's bound on a route's comment.
const MAX_COMMENT: usize = 100;

/// A private IPv4 network as Cloudflare writes it (`192.168.10.0/24`; one address is a /32).
/// A public one would take the traffic of everyone in the Mesh for those addresses.
fn private_network(text: &str) -> Result<String, LinkError> {
    let wrong = || {
        bad(
            "network",
            "a private IPv4 network (10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16 or a part of one)",
        )
    };
    let (addr, prefix) = text.split_once('/').unwrap_or((text, "32"));
    let addr: Ipv4Addr = addr.parse().map_err(|_e| wrong())?;
    let prefix: u32 = prefix.parse().map_err(|_e| wrong())?;
    let host_bits = 32u32.checked_sub(prefix).ok_or_else(wrong)?;
    let hosts = u32::MAX.checked_shr(prefix).unwrap_or(0);
    let last = Ipv4Addr::from(u32::from(addr) | hosts);
    if host_bits > 24 || !addr.is_private() || !last.is_private() {
        return Err(wrong());
    }
    let first = Ipv4Addr::from(u32::from(addr) & !hosts);
    if first != addr {
        return Err(bad("network", format!("did you mean {first}/{prefix}?")));
    }
    Ok(format!("{addr}/{prefix}"))
}

async fn create_mesh_node(
    api: Api,
    added: mpsc::Sender<Added>,
    a: CreateMeshNode,
) -> Result<Value, LinkError> {
    let ok = a.name.len() <= 63
        && a.name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-'));
    if !ok {
        return Err(bad("name", "a-z, 0-9, _ and -, at most 63 characters"));
    }
    let (node, created) = api.mesh_node(&a.name).await.map_err(link_error)?;
    let row = Value::Map(BTreeMap::from([
        ("node_id".into(), Value::Str(node.id.clone())),
        ("name".into(), Value::Str(node.name.clone())),
        ("device".into(), Value::Str(a.name.clone())),
        ("created".into(), Value::Bool(created)),
    ]));
    // full: the node stands, and list_mesh_nodes names it
    let _full = added.try_send(Added {
        device: a.name,
        of: Connector::Mesh,
        tunnel: node,
    });
    Ok(row)
}

async fn open_route(api: Api, node: String, a: OpenRoute) -> Result<Value, LinkError> {
    let network = private_network(&a.network)?;
    let comment = a
        .comment
        .filter(|c| !c.is_empty())
        .unwrap_or_else(|| "made by WYRM".to_owned());
    if comment.chars().count() > MAX_COMMENT || comment.chars().any(char::is_control) {
        return Err(bad("comment", format!("at most {MAX_COMMENT} characters")));
    }
    let there = api.network(&node, &network).await.map_err(link_error)?;
    if let Some(end) = there.as_ref().and_then(access::until) {
        return Err(bad(
            "network",
            format!("open until {end}: close that access first"),
        ));
    }
    if there.is_none() {
        api.add_network(&node, &network, &comment)
            .await
            .map_err(link_error)?;
    }
    Ok(Value::Map(BTreeMap::from([
        ("network".into(), Value::Str(network)),
        ("created".into(), Value::Bool(there.is_none())),
    ])))
}

async fn close_route(api: Api, node: String, a: CloseRoute) -> Result<Value, LinkError> {
    // as Cloudflare tells it, also a network this link would not open
    let there = api.network(&node, &a.network).await.map_err(link_error)?;
    let Some(n) = there else {
        return Err(LinkError::not_found(format!(
            "a route of {} here",
            a.network
        )));
    };
    api.delete_network(&n.id).await.map_err(link_error)?;
    Ok(Value::Null)
}

/// `open_access`.
#[derive(Args)]
struct OpenAccess {
    #[param(
        display = "Address",
        trim,
        nonempty,
        placeholder = "192.168.10.5",
        desc = "The private IPv4 address of one device that the connector's host reaches."
    )]
    address: String,
    #[param(
        display = "Minutes",
        default = 60,
        min = 5,
        max = 1440,
        desc = "Then the way closes by itself. Again for an open one: from now on."
    )]
    minutes: u64,
}

/// `close_access`.
#[derive(Args)]
struct CloseAccess {
    #[param(display = "Address", trim, nonempty, placeholder = "192.168.10.5")]
    address: String,
}

/// One private address as a network.
fn one_address(text: &str) -> Result<String, LinkError> {
    let addr: Option<Ipv4Addr> = text.parse().ok();
    addr.filter(Ipv4Addr::is_private)
        .map(|a| format!("{a}/32"))
        .ok_or_else(|| bad("address", "one private IPv4 address (192.168.10.5)"))
}

async fn open_access(api: Api, to: String, a: OpenAccess) -> Result<Value, LinkError> {
    let network = one_address(&a.address)?;
    let end = access::this_second()
        .checked_add(Duration::from_secs(a.minutes.saturating_mul(60)))
        .map_err(|e| bad("minutes", e))?;
    let mark = access::mark(end);
    match api.network(&to, &network).await.map_err(link_error)? {
        None => api.add_network(&to, &network, &mark).await,
        Some(n) if access::until(&n).is_some() => api.comment_network(&n.id, &mark).await,
        // an end would close what somebody opened for good
        Some(_) => {
            return Err(bad(
                "address",
                "it is open without an end: close that route first",
            ))
        }
    }
    .map_err(link_error)?;
    Ok(Value::Map(BTreeMap::from([
        ("address".into(), Value::Str(a.address)),
        ("until".into(), Value::Str(end.to_string())),
    ])))
}

async fn close_access(api: Api, to: String, a: CloseAccess) -> Result<Value, LinkError> {
    let network = one_address(&a.address)?;
    let there = api.network(&to, &network).await.map_err(link_error)?;
    let Some(n) = there.filter(|n| access::until(n).is_some()) else {
        return Err(LinkError::not_found(format!(
            "an open access to {}",
            a.address
        )));
    };
    api.delete_network(&n.id).await.map_err(link_error)?;
    Ok(Value::Null)
}

/// `read_routes`: the names of a tunnel, or the networks behind a Mesh node.
async fn read_routes(api: Api, of: Connector, id: String) -> Result<Value, LinkError> {
    let row = |cells: Vec<(&str, String)>| {
        let cells = cells.into_iter().map(|(k, v)| (k.into(), Value::Str(v)));
        Value::Map(cells.collect())
    };
    let rows = match of {
        Connector::Tunnel => {
            let all = api.routes(&id).await.map_err(link_error)?;
            all.into_iter()
                .map(|r| {
                    row(vec![
                        ("hostname", r.hostname),
                        ("path", r.path),
                        ("service", r.service),
                    ])
                })
                .collect()
        }
        Connector::Mesh => {
            let all = api.networks(Some(&id)).await.map_err(link_error)?;
            all.into_iter()
                .map(|n| row(vec![("network", n.network), ("comment", n.comment)]))
                .collect()
        }
    };
    Ok(Value::Array(rows))
}

fn node_row(t: Tunnel) -> Value {
    Value::Map(BTreeMap::from([
        ("id".into(), Value::Str(t.id)),
        ("name".into(), Value::Str(t.name)),
        ("status".into(), Value::Str(t.status)),
    ]))
}

fn tunnel_row(t: Tunnel) -> Value {
    Value::Map(BTreeMap::from([
        ("id".into(), Value::Str(t.id)),
        ("name".into(), Value::Str(t.name)),
        ("status".into(), Value::Str(t.status)),
        ("remote_config".into(), Value::Bool(t.remote_config)),
    ]))
}

/// `create_points`: one point per [`Field`], those the tunnel lacks.
fn all_points() -> Result<FolderImport, LinkError> {
    let children = Field::NAMES
        .iter()
        .map(|name| {
            let field = BTreeMap::from([("field".to_owned(), Value::Str((*name).to_owned()))]);
            Ok(Node {
                level: BLevel::Point,
                name: (*name).to_owned(),
                params: Point::from_value(&Value::Map(field))?.to_map(),
                enabled: true,
                children: Vec::new(),
            })
        })
        .collect::<Result<Vec<Node>, LinkError>>()?;
    Ok(FolderImport {
        folder: Node {
            level: BLevel::Folder,
            name: "tunnel".into(),
            params: BTreeMap::new(),
            enabled: true,
            children,
        },
        overwrite: false,
        merge: true,
        report: BTreeMap::new(),
    })
}

/// An API failure as the caller of an action reads it.
fn link_error(e: ApiError) -> LinkError {
    let status = match &e {
        ApiError::Bad(_) | ApiError::Conflict(_) => Status::InvalidParameter,
        ApiError::Timeout(_) => Status::Timeout,
        ApiError::Status { status, .. } => match status {
            401 | 403 => Status::PermissionDenied,
            404 => Status::NotFound,
            429 => Status::RateLimited,
            _ => Status::InternalError,
        },
        ApiError::Transport(_) | ApiError::Answer { .. } => Status::InternalError,
    };
    LinkError::new(status, e.to_string())
}

/// The same failure of a read: a token that no longer holds or an API out of reach fails
/// the connection, a tunnel that is gone its device.
fn driver_error(e: ApiError) -> DriverError {
    match &e {
        ApiError::Transport(_)
        | ApiError::Status {
            status: 401 | 403, ..
        } => DriverError::Transport(e.to_string()),
        _ => DriverError::Device(e.to_string()),
    }
}

// ---------- driver ----------

/// An account whose token was good when it was opened; no connection stands between two
/// requests.
pub struct Transport {
    api: Api,
    added: mpsc::Sender<Added>,
    arrived: mpsc::Receiver<Added>,
    /// [`access::sweep`]; it ends with the connection.
    _sweep: JoinSet<()>,
}

/// A tunnel or Mesh node an action made, on its way to become a device.
struct Added {
    device: String,
    of: Connector,
    tunnel: Tunnel,
}

pub struct CloudflareDriver;

impl Driver for CloudflareDriver {
    const NAME: &'static str = "cloudflare";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");
    type Conn = Conn;
    type Dev = Dev;
    type Point = Point;
    type Transport = Transport;
    /// At most three requests answer every point of a tunnel.
    type Plan = Vec<(PointId, Field)>;

    const FOLDERS: bool = true;

    async fn open(conn: &Conn) -> Result<Transport, DriverError> {
        let failed = |e: ApiError| DriverError::Transport(e.to_string());
        if conn.api_token.expose().is_empty() {
            return Err(DriverError::Transport("api_token: not set".into()));
        }
        let api = Api::new(
            &conn.api_url,
            &conn.account_id,
            conn.api_token.clone(),
            Duration::from_millis(conn.timeout_ms.into()),
        )
        .map_err(failed)?;
        api.check().await.map_err(failed)?;
        let (added, arrived) = mpsc::channel(ARRIVALS);
        let mut sweep = JoinSet::new();
        sweep.spawn(access::sweep(api.clone(), access::SWEEP));
        Ok(Transport {
            api,
            added,
            arrived,
            _sweep: sweep,
        })
    }

    /// The tunnel exists; that nothing runs it is its `status`, not a failure of the read.
    async fn ping(t: &mut Transport, dev: &Dev) -> Result<(), DriverError> {
        let (of, id) = dev.at();
        let read = t.api.tunnel(of, id).await;
        read.map(drop).map_err(driver_error)
    }

    fn plan(_dev: &Dev, points: &[(PointId, Point)]) -> Self::Plan {
        points.iter().map(|(id, p)| (id.clone(), p.field)).collect()
    }

    async fn poll(
        t: &mut Transport,
        dev: &Dev,
        plan: &Self::Plan,
    ) -> Vec<(PointId, Result<Value, DriverError>)> {
        let (of, id) = dev.at();
        let api = &t.api;
        let asked = |ask: Ask| plan.iter().any(|(_, f)| f.ask() == ask);
        let tunnel = async {
            if !asked(Ask::Tunnel) {
                return Err(unasked());
            }
            api.tunnel(of, id).await.map_err(driver_error)
        };
        let open = async {
            if !asked(Ask::Connections) {
                return Err(unasked());
            }
            api.connections(of, id).await.map_err(driver_error)
        };
        let networks = async {
            if !asked(Ask::Networks) {
                return Err(unasked());
            }
            api.networks(Some(id)).await.map_err(driver_error)
        };
        // beside each other: all within the one bound of a poll
        let (tunnel, open, networks) = tokio::join!(tunnel, open, networks);
        let answers = Answers {
            tunnel,
            open,
            networks,
        };
        plan.iter()
            .map(|(id, f)| (id.clone(), f.of(&answers)))
            .collect()
    }

    async fn write(
        _t: &mut Transport,
        _dev: &Dev,
        _id: &str,
        _point: &Point,
        _v: &Value,
    ) -> Result<(), DriverError> {
        Err(DriverError::Point("read-only".into()))
    }

    fn point_meta(p: &Point) -> NodeMeta {
        let m = match p.field {
            Field::Status => {
                NodeMeta::leaf(TypeCode::Enum).enum_values(TunnelStatus::NAMES.iter().copied())
            }
            Field::Connections => NodeMeta::number(),
            Field::Locations
            | Field::ConnectedSince
            | Field::OriginIp
            | Field::ConnectorVersion
            | Field::OpenAccess => NodeMeta::leaf(TypeCode::String),
        };
        m.writable(Writable::Never)
    }

    fn poll_period(p: &Point) -> Duration {
        Duration::from_secs_f64(p.poll_s)
    }

    fn ping_period(dev: &Dev) -> Option<Duration> {
        Some(Duration::from_secs_f64(dev.ping_s()))
    }

    /// The request's own bound comes first and says what was asked.
    fn io_timeout(conn: &Conn) -> Duration {
        Duration::from_millis(conn.timeout_ms.into()) + Duration::from_secs(1)
    }

    /// The tunnels and Mesh nodes the actions made come in as devices.
    fn listens(_conn: &Conn) -> bool {
        true
    }

    async fn arrivals(t: &mut Transport) -> Result<Arrival<Dev>, DriverError> {
        let Some(new) = t.arrived.recv().await else {
            // the transport keeps a sender of its own
            return std::future::pending().await;
        };
        Ok(Arrival {
            name: new.device,
            dev: Dev::arrived(new.of, new.tunnel.id),
            display: Some(new.tunnel.name),
        })
    }

    fn actions(level: Level, kind: &str) -> Vec<(&'static str, ActionMeta)> {
        let map = || ActionResult::Type(TypeCode::Map);
        let list = || ActionResult::Type(TypeCode::Array);
        match level {
            Level::Connection => vec![
                (
                    PUBLISH_GATEWAY,
                    PublishGateway::action()
                        .level(Perm::Config)
                        .display("Publish gateway")
                        .group("Tunnels")
                        .timeout_ms(ACTION_MS)
                        .result(map()),
                ),
                (
                    LIST_TUNNELS,
                    ActionMeta::new()
                        .level(Perm::Config)
                        .display("List tunnels")
                        .group("Tunnels")
                        .timeout_ms(ACTION_MS)
                        .result(list()),
                ),
                (
                    CREATE_MESH_NODE,
                    CreateMeshNode::action()
                        .level(Perm::Config)
                        .display("Create mesh node")
                        .group("Mesh")
                        .timeout_ms(ACTION_MS)
                        .result(map()),
                ),
                (
                    LIST_MESH_NODES,
                    ActionMeta::new()
                        .level(Perm::Config)
                        .display("List mesh nodes")
                        .group("Mesh")
                        .timeout_ms(ACTION_MS)
                        .result(list()),
                ),
            ],
            Level::Device => {
                let mut all = vec![
                    (
                        CONNECTOR_TOKEN,
                        ActionMeta::new()
                            .level(Perm::Config)
                            .display("Show connector token")
                            .timeout_ms(ACTION_MS)
                            .result(map()),
                    ),
                    (
                        READ_ROUTES,
                        ActionMeta::new()
                            .level(Perm::Read)
                            .display("Read routes")
                            .timeout_ms(ACTION_MS)
                            .result(list()),
                    ),
                    (
                        OPEN_ACCESS,
                        OpenAccess::action()
                            .level(Perm::Config)
                            .display("Open access")
                            .timeout_ms(ACTION_MS)
                            .result(map()),
                    ),
                    (
                        CLOSE_ACCESS,
                        CloseAccess::action()
                            .level(Perm::Config)
                            .display("Close access")
                            .timeout_ms(ACTION_MS),
                    ),
                ];
                if kind == MESH_NODE {
                    all.extend([
                        (
                            OPEN_ROUTE,
                            OpenRoute::action()
                                .level(Perm::Config)
                                .display("Open route")
                                .timeout_ms(ACTION_MS)
                                .result(map()),
                        ),
                        (
                            CLOSE_ROUTE,
                            CloseRoute::action()
                                .level(Perm::Config)
                                .display("Close route")
                                .timeout_ms(ACTION_MS),
                        ),
                    ]);
                }
                all
            }
        }
    }

    fn device_imports() -> Vec<(&'static str, ActionMeta)> {
        vec![(
            CREATE_POINTS,
            ActionMeta::new()
                .level(Perm::Config)
                .display("Create points")
                .result(ActionResult::Type(TypeCode::Map)),
        )]
    }

    fn convert_folder(action: &str, args: &Value) -> Result<FolderImport, LinkError> {
        if action != CREATE_POINTS {
            return Err(LinkError::not_supported(format!("action {action}")));
        }
        <()>::decode(args.clone())?;
        all_points()
    }

    /// Every action only asks the API, so the account's polls go on beside it.
    fn invoke_later(
        t: &mut Transport,
        _conn: &Conn,
        target: Target<'_, Self>,
        action: &str,
        args: &Value,
    ) -> Option<Later> {
        let api = t.api.clone();
        let args = args.clone();
        let started: Result<Later, LinkError> =
            match (target, action) {
                (Target::Connection, PUBLISH_GATEWAY) => PublishGateway::decode(args)
                    .map_err(LinkError::from)
                    .map(|a| -> Later { Box::pin(publish_gateway(api, t.added.clone(), a)) }),
                (Target::Connection, LIST_TUNNELS) => <()>::decode(args)
                    .map_err(LinkError::from)
                    .map(|()| -> Later {
                        Box::pin(async move {
                            let all = api
                                .tunnels(Connector::Tunnel, None)
                                .await
                                .map_err(link_error)?;
                            Ok(Value::Array(all.into_iter().map(tunnel_row).collect()))
                        })
                    }),
                (Target::Connection, CREATE_MESH_NODE) => CreateMeshNode::decode(args)
                    .map_err(LinkError::from)
                    .map(|a| -> Later { Box::pin(create_mesh_node(api, t.added.clone(), a)) }),
                (Target::Connection, LIST_MESH_NODES) => <()>::decode(args)
                    .map_err(LinkError::from)
                    .map(|()| -> Later {
                        Box::pin(async move {
                            let all = api.tunnels(Connector::Mesh, None).await;
                            let all = all.map_err(link_error)?;
                            Ok(Value::Array(all.into_iter().map(node_row).collect()))
                        })
                    }),
                (Target::Device { dev, .. }, _) => {
                    let (of, id) = dev.at();
                    return device_action(api, of, id.to_owned(), action, args);
                }
                _ => return None,
            };
        Some(started.unwrap_or_else(|e| Box::pin(std::future::ready(Err(e)))))
    }
}

/// An action of a tunnel or Mesh node.
fn device_action(api: Api, of: Connector, id: String, action: &str, args: Value) -> Option<Later> {
    let started: Result<Later, LinkError> = match (of, action) {
        (_, CONNECTOR_TOKEN) => <()>::decode(args)
            .map_err(LinkError::from)
            .map(|()| -> Later {
                Box::pin(async move {
                    let token = api.connector_token(of, &id).await.map_err(link_error)?;
                    Ok(Value::Map(BTreeMap::from([(
                        "token".into(),
                        Value::Str(token),
                    )])))
                })
            }),
        (_, READ_ROUTES) => <()>::decode(args)
            .map_err(LinkError::from)
            .map(|()| -> Later { Box::pin(read_routes(api, of, id)) }),
        (_, OPEN_ACCESS) => OpenAccess::decode(args)
            .map_err(LinkError::from)
            .map(|a| -> Later { Box::pin(open_access(api, id, a)) }),
        (_, CLOSE_ACCESS) => CloseAccess::decode(args)
            .map_err(LinkError::from)
            .map(|a| -> Later { Box::pin(close_access(api, id, a)) }),
        (Connector::Mesh, OPEN_ROUTE) => OpenRoute::decode(args)
            .map_err(LinkError::from)
            .map(|a| -> Later { Box::pin(open_route(api, id, a)) }),
        (Connector::Mesh, CLOSE_ROUTE) => CloseRoute::decode(args)
            .map_err(LinkError::from)
            .map(|a| -> Later { Box::pin(close_route(api, id, a)) }),
        _ => return None,
    };
    Some(started.unwrap_or_else(|e| Box::pin(std::future::ready(Err(e)))))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "test code")]
    use super::*;

    #[test]
    fn every_name_people_read_has_the_style() {
        let mut out = Vec::new();
        for level in [Level::Connection, Level::Device] {
            for (name, a) in CloudflareDriver::actions(level, MESH_NODE) {
                out.extend(wyrm_core::display::lint(name, &a));
            }
        }
        let specs = Conn::schema()
            .into_iter()
            .chain(TunnelDev::schema())
            .chain(MeshDev::schema())
            .chain(Point::schema());
        for s in specs {
            if let Err(e) = wyrm_core::display::check(s.display) {
                out.push(e.to_string());
            }
        }
        assert!(out.is_empty(), "{out:#?}");
    }

    #[test]
    fn ids_go_into_a_path_only_when_they_are_ids() {
        assert!(check_id("x", "0123456789abcdef0123456789abcdef", false).is_ok());
        assert!(check_id("x", "f70ff985-a4ef-4643-bbbc-4a0ed4fc8415", true).is_ok());
        for id in ["", "../zones", "0123456789ABCDEF0123456789abcdef"] {
            assert!(check_id("x", id, false).is_err(), "{id}");
            assert!(check_id("x", id, true).is_err(), "{id}");
        }
    }

    #[test]
    fn a_public_name_is_one() {
        for ok in ["plant.example.com", "a-1.b.co"] {
            assert!(check_hostname(ok).is_ok(), "{ok}");
        }
        for no in [
            "",
            "plant",
            "Plant.example.com",
            "*.example.com",
            "a..b",
            "-a.b",
            "a.b/c",
            "1.2.3.4",
            "a.b:443",
            "a b.c",
        ] {
            assert!(check_hostname(no).is_err(), "{no}");
        }
    }

    #[test]
    fn only_private_networks_go_into_the_mesh() {
        for (text, kept) in [
            ("192.168.10.0/24", "192.168.10.0/24"),
            ("10.0.0.0/8", "10.0.0.0/8"),
            ("172.16.0.0/12", "172.16.0.0/12"),
            ("192.168.10.5", "192.168.10.5/32"),
        ] {
            assert_eq!(private_network(text).unwrap(), kept);
        }
        for no in [
            "",
            "0.0.0.0/0",
            "10.0.0.0/7",
            "172.16.0.0/11",
            "192.168.0.0/15",
            "8.8.8.0/24",
            "100.96.0.0/12",
            "127.0.0.1",
            "10.0.0.0/33",
            "10.0.0.0/-1",
            "fd00::/8",
            "plant",
        ] {
            assert!(private_network(no).is_err(), "{no}");
        }
        let e = private_network("192.168.10.5/24").unwrap_err().to_string();
        assert!(e.contains("192.168.10.0/24"), "{e}");
    }

    #[test]
    fn the_token_goes_over_https_only() {
        assert!(api::parse_url(API_URL).is_ok());
        assert!(api::parse_url("http://127.0.0.1:8787").is_ok());
        assert!(api::parse_url("http://api.cloudflare.com/client/v4").is_err());
    }

    #[test]
    fn a_state_cloudflare_adds_later_is_an_error_of_its_point() {
        let t = |status: &str| Answers {
            tunnel: Ok(Tunnel {
                id: String::new(),
                name: String::new(),
                status: status.into(),
                remote_config: true,
                connected_since: String::new(),
            }),
            open: Err(unasked()),
            networks: Err(unasked()),
        };
        assert_eq!(Field::Status.of(&t("healthy")), Ok(Value::UInt(2)));
        assert!(matches!(
            Field::Status.of(&t("sleepy")),
            Err(DriverError::Point(_))
        ));
    }
}
