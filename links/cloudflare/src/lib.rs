//! Cloudflare Tunnel on the driver framework (ADR 0004, ADR 0080): the gateway reached by a
//! public name without a public address or an open port, and the state of the tunnels in
//! the tree.
//!
//! Tree: `<conn>/<device>/<point>`. A connection ([`Conn`]) is one Cloudflare account with
//! an API token; a device ([`Dev`]) is one tunnel; a point ([`Point`]) is one thing
//! Cloudflare tells of it ([`Field`]). Every point is read only.
//!
//! * `publish_gateway` (config) makes a tunnel, its one route to this host's loopback port
//!   where the gateway listens for the tunnel (`gateway.tunnel`), and the DNS record, then
//!   adds the tunnel as a device. It never changes what it did not make ([`api::Api::publish`]).
//! * `connector_token` (config) answers with the token `cloudflared` runs with. The link
//!   keeps it nowhere.
//! * `list_tunnels` (config), `read_routes` (read), `create_points` (config).
//!
//! The link runs no connector: `cloudflared` is a service of its own on the gateway's host,
//! so a crash of it or of the broker leaves the other alone. One request per device and
//! poll period (default 30 s); an account's API takes 1200 requests in 5 minutes.

#![forbid(unsafe_code)]

pub mod api;
pub mod decode;
#[cfg(feature = "sim")]
pub mod sim;

use api::{Api, ApiError};
use decode::{Connection, Tunnel, TunnelStatus};
use std::collections::BTreeMap;
use std::time::Duration;
use tokio::sync::mpsc;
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

/// The fields of a device; [`Dev`] checks them.
#[derive(Debug, Clone, PartialEq, Params)]
pub struct DevFields {
    #[param(display = "Tunnel ID")]
    pub tunnel_id: String,
    #[param(default = 60.0, min = 10.0, max = 3600.0, display = "Ping rate (s)")]
    pub ping_s: f64,
}

/// One tunnel.
#[derive(Debug, Clone, PartialEq)]
pub struct Dev(DevFields);

impl Params for Dev {
    fn schema() -> Vec<ParamSpec> {
        DevFields::schema()
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<Self> {
        let d = DevFields::from_map(m)?;
        check_id("tunnel_id", &d.tunnel_id, true)?;
        Ok(Dev(d))
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        self.0.to_map()
    }
}

wyrm_core::name_enum! {
    /// What a point shows of its tunnel.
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
        /// The version of `cloudflared`.
        ConnectorVersion => "connector_version",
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

/// In place of an answer that no point of the poll needs.
fn unasked() -> DriverError {
    DriverError::Point("not asked".into())
}

impl Field {
    /// Told by the tunnel itself; the others by its connections, a request of their own.
    fn of_tunnel(self) -> bool {
        matches!(self, Field::Status | Field::ConnectedSince)
    }

    fn of(self, t: &Shared<Tunnel>, open: &Shared<Vec<Connection>>) -> Result<Value, DriverError> {
        let tunnel = || t.as_ref().map_err(Clone::clone);
        let open = || open.as_ref().map_err(Clone::clone);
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
    added: mpsc::Sender<(String, Tunnel)>,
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
    let _full = added.try_send((device, p.tunnel));
    Ok(row)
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
    /// Tunnels `publish_gateway` made: `(device name, tunnel)`.
    added: mpsc::Sender<(String, Tunnel)>,
    arrived: mpsc::Receiver<(String, Tunnel)>,
}

pub struct CloudflareDriver;

impl Driver for CloudflareDriver {
    const NAME: &'static str = "cloudflare";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");
    type Conn = Conn;
    type Dev = Dev;
    type Point = Point;
    type Transport = Transport;
    /// At most two requests answer every point of a tunnel.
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
        Ok(Transport {
            api,
            added,
            arrived,
        })
    }

    /// The tunnel exists; that nothing runs it is its `status`, not a failure of the read.
    async fn ping(t: &mut Transport, dev: &Dev) -> Result<(), DriverError> {
        let read = t.api.tunnel(&dev.0.tunnel_id).await;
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
        let id = &dev.0.tunnel_id;
        let api = &t.api;
        let tunnel = async {
            if !plan.iter().any(|(_, f)| f.of_tunnel()) {
                return Err(unasked());
            }
            api.tunnel(id).await.map_err(driver_error)
        };
        let open = async {
            if plan.iter().all(|(_, f)| f.of_tunnel()) {
                return Err(unasked());
            }
            api.connections(id).await.map_err(driver_error)
        };
        // beside each other: both within the one bound of a poll
        let (tunnel, open) = tokio::join!(tunnel, open);
        plan.iter()
            .map(|(id, f)| (id.clone(), f.of(&tunnel, &open)))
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
            | Field::ConnectorVersion => NodeMeta::leaf(TypeCode::String),
        };
        m.writable(Writable::Never)
    }

    fn poll_period(p: &Point) -> Duration {
        Duration::from_secs_f64(p.poll_s)
    }

    fn ping_period(dev: &Dev) -> Option<Duration> {
        Some(Duration::from_secs_f64(dev.0.ping_s))
    }

    /// The request's own bound comes first and says what was asked.
    fn io_timeout(conn: &Conn) -> Duration {
        Duration::from_millis(conn.timeout_ms.into()) + Duration::from_secs(1)
    }

    /// The tunnels `publish_gateway` made come in as devices.
    fn listens(_conn: &Conn) -> bool {
        true
    }

    async fn arrivals(t: &mut Transport) -> Result<Arrival<Dev>, DriverError> {
        let Some((name, tunnel)) = t.arrived.recv().await else {
            // the transport keeps a sender of its own
            return std::future::pending().await;
        };
        Ok(Arrival {
            name,
            dev: Dev(DevFields {
                tunnel_id: tunnel.id,
                ping_s: 60.0,
            }),
            display: Some(tunnel.name),
        })
    }

    fn actions(level: Level, _kind: &str) -> Vec<(&'static str, ActionMeta)> {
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
            ],
            Level::Device => vec![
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
            ],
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
                            let all = api.tunnels(None).await.map_err(link_error)?;
                            Ok(Value::Array(all.into_iter().map(tunnel_row).collect()))
                        })
                    }),
                (Target::Device { dev, .. }, CONNECTOR_TOKEN) => {
                    let id = dev.0.tunnel_id.clone();
                    <()>::decode(args)
                        .map_err(LinkError::from)
                        .map(|()| -> Later {
                            Box::pin(async move {
                                let token = api.connector_token(&id).await.map_err(link_error)?;
                                Ok(Value::Map(BTreeMap::from([(
                                    "token".into(),
                                    Value::Str(token),
                                )])))
                            })
                        })
                }
                (Target::Device { dev, .. }, READ_ROUTES) => {
                    let id = dev.0.tunnel_id.clone();
                    <()>::decode(args)
                        .map_err(LinkError::from)
                        .map(|()| -> Later {
                            Box::pin(async move {
                                let all = api.routes(&id).await.map_err(link_error)?;
                                let row = |r: decode::Route| {
                                    Value::Map(BTreeMap::from([
                                        ("hostname".into(), Value::Str(r.hostname)),
                                        ("path".into(), Value::Str(r.path)),
                                        ("service".into(), Value::Str(r.service)),
                                    ]))
                                };
                                Ok(Value::Array(all.into_iter().map(row).collect()))
                            })
                        })
                }
                _ => return None,
            };
        Some(started.unwrap_or_else(|e| Box::pin(std::future::ready(Err(e)))))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "test code")]
    use super::*;

    #[test]
    fn every_name_people_read_has_the_style() {
        let mut out = Vec::new();
        for level in [Level::Connection, Level::Device] {
            for (name, a) in CloudflareDriver::actions(level, "") {
                out.extend(wyrm_core::display::lint(name, &a));
            }
        }
        let specs = Conn::schema()
            .into_iter()
            .chain(Dev::schema())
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
    fn the_token_goes_over_https_only() {
        assert!(api::parse_url(API_URL).is_ok());
        assert!(api::parse_url("http://127.0.0.1:8787").is_ok());
        assert!(api::parse_url("http://api.cloudflare.com/client/v4").is_err());
    }

    #[test]
    fn a_state_cloudflare_adds_later_is_an_error_of_its_point() {
        let t = |status: &str| {
            Ok(Tunnel {
                id: String::new(),
                name: String::new(),
                status: status.into(),
                remote_config: true,
                connected_since: String::new(),
            })
        };
        let none = Ok(Vec::new());
        assert_eq!(Field::Status.of(&t("healthy"), &none), Ok(Value::UInt(2)));
        assert!(matches!(
            Field::Status.of(&t("sleepy"), &none),
            Err(DriverError::Point(_))
        ));
    }
}
