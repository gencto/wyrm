//! Viewer servers an administrator told the gateway about (ADR 0078): computers that serve
//! published views to browsers and pass `/api/*` on to the gateway. A record gives such a
//! server a certificate from the site's CA for its names ([`ViewerCa`], held by `wyrmd`),
//! lets it name the address of a browser ([`crate::client`]) and lets a company sign-in
//! return to it (`signin::sso`). A removed or disabled record ends all three at once.

use crate::client::ClientAddr;
use crate::devices::{valid_device_id, KeyAlg, Refused};
use crate::http::{
    body_map, cbor, http_request, map, ok, required, step_up, text, Admin, ApiError, ApiResult,
    AppState,
};
use crate::signin::sso::Return;
use crate::users::Op;
use crate::{AuditEvent, Gateway, Principal};
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{delete, get, post};
use axum::Router;
use minicbor::{Decode, Encode};
use serde::{Deserialize, Serialize};
use std::net::IpAddr;
use std::sync::Arc;
use wyrm_core::weburl::Url;
use wyrm_core::{Status, Value};

/// Records in all.
pub const MAX_VIEWERS: usize = 32;
/// Names of one record.
const MAX_NAMES: usize = 16;
/// Characters of the name a person gives a record.
const MAX_LABEL: usize = 64;
/// Longest certificate request read (the CA refuses a longer one too).
const MAX_CSR: usize = 16 * 1024;

/// A viewer server (ADR 0078 §1). The gateway keeps its public key only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Encode, Decode)]
pub struct Viewer {
    /// What a person calls it.
    #[n(0)]
    pub name: String,
    /// The hosts browsers reach it at, in the form of [`host_of`].
    #[n(1)]
    pub names: Vec<String>,
    #[n(2)]
    pub port: u16,
    /// SPKI DER of its P-256 key.
    #[n(3)]
    pub key: Vec<u8>,
    /// `user:<admin>`.
    #[n(4)]
    pub by: String,
    #[n(5)]
    pub at: u64,
    #[n(6)]
    pub enabled: bool,
}

/// A certificate of the site's CA for a viewer server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issued {
    /// PEM, the leaf alone.
    pub certificate: String,
    /// The DER of the CA.
    pub ca: Vec<u8>,
    /// Unix seconds.
    pub not_after: u64,
}

/// Why the CA gave nothing.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ViewerCaError {
    /// The request is not one, or its signature is wrong.
    #[error("{0}")]
    Request(String),
    #[error("{0}")]
    Failed(String),
    /// The broker's host did not tell what it is reached at.
    #[error("cannot read {0}")]
    OwnUnknown(String),
}

/// What the broker's own host is reached at: a viewer server gets none of it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OwnNames {
    /// Names, `*.<name>` for one label below, and addresses, as text.
    pub names: Vec<String>,
    /// Short host names: such a name alone and every name it is the first label of.
    pub hosts: Vec<String>,
}

impl OwnNames {
    /// `host`, in the form a record holds, is one of these.
    pub fn has(&self, host: &str) -> bool {
        let first = match host.parse::<IpAddr>() {
            Ok(_) => None,
            Err(_) => host.split('.').next(),
        };
        self.names.iter().any(|o| is_own(o, host))
            || first.is_some_and(|f| self.hosts.iter().any(|h| h.eq_ignore_ascii_case(f)))
    }
}

/// The site's CA as the gateway uses it: `wyrmd` gives it ([`Gateway::set_viewer_ca`]), the
/// gateway holds no CA key.
pub trait ViewerCa: Send + Sync + 'static {
    /// The SPKI DER of the key a certificate request is for, once its signature by that key
    /// holds. The caller checks which kind of key it is.
    fn key_of(&self, csr_pem: &str) -> Result<Vec<u8>, ViewerCaError>;
    /// Server auth only, CN `viewer:<id>`, exactly `names`; nothing of the request but its
    /// key.
    fn issue(&self, id: &str, names: &[String], csr_pem: &str) -> Result<Issued, ViewerCaError>;
    /// The names and addresses of the broker's own host: the CA vouches for none of them to
    /// a viewer server. Read again at each issue; one that cannot be read whole is an error,
    /// and nothing is issued.
    fn own_names(&self) -> Result<OwnNames, ViewerCaError>;
}

/// Why a call about viewer servers was refused.
#[derive(Debug, thiserror::Error)]
pub(crate) enum ViewerError {
    #[error("this gateway has no CA for viewer servers")]
    Off,
    /// A name the gateway does not vouch for, as it was sent.
    #[error("{0}: not a name a viewer server can have")]
    Name(String),
    #[error("the names of the broker's own host are not known: {0}")]
    OwnUnknown(String),
    #[error("csr: {0}")]
    Csr(String),
    #[error("{0}")]
    Bad(&'static str),
    #[error("a viewer server with this key exists")]
    Exists,
    #[error("{MAX_VIEWERS} viewer servers: remove one first")]
    TooMany,
    #[error("no such viewer server")]
    NotFound,
    /// A renewal by an unknown or disabled record, or by another key: one answer.
    #[error("not accepted")]
    Refused,
    #[error(transparent)]
    Gateway(#[from] crate::Error),
}

impl From<wyrm_state::StateError> for ViewerError {
    fn from(e: wyrm_state::StateError) -> Self {
        Self::Gateway(e.into())
    }
}

impl From<ViewerCaError> for ViewerError {
    fn from(e: ViewerCaError) -> Self {
        match e {
            ViewerCaError::Request(why) => Self::Csr(why),
            ViewerCaError::Failed(why) => Self::Gateway(crate::Error::Config(why)),
            e @ ViewerCaError::OwnUnknown(_) => Self::OwnUnknown(e.to_string()),
        }
    }
}

impl From<ViewerError> for ApiError {
    fn from(e: ViewerError) -> Self {
        let text = e.to_string();
        let bad = |code| {
            ApiError::coded(
                StatusCode::BAD_REQUEST,
                Status::InvalidParameter,
                code,
                &text,
            )
        };
        let conflict =
            |code| ApiError::coded(StatusCode::CONFLICT, Status::InvalidParameter, code, &text);
        match e {
            ViewerError::Off => ApiError::coded(
                StatusCode::NOT_FOUND,
                Status::NotFound,
                "viewers_off",
                &text,
            ),
            ViewerError::Name(name) => {
                let mut e = bad("name_refused");
                e.extra.push(("name", Value::Str(name)));
                e
            }
            ViewerError::OwnUnknown(_) => ApiError::coded(
                StatusCode::SERVICE_UNAVAILABLE,
                Status::Busy,
                "own_names_unknown",
                &text,
            ),
            ViewerError::Csr(_) => bad("csr_refused"),
            ViewerError::Bad(m) => ApiError::bad(m),
            ViewerError::Exists => conflict("viewer_exists"),
            ViewerError::TooMany => conflict("too_many_viewers"),
            ViewerError::NotFound => ApiError::new(StatusCode::NOT_FOUND, Status::NotFound, text),
            ViewerError::Refused => ApiError::coded(
                StatusCode::FORBIDDEN,
                Status::PermissionDenied,
                "viewer_refused",
                &text,
            ),
            ViewerError::Gateway(e) => e.into(),
        }
    }
}

/// The host `raw` as a record holds it: an address in its one text form (IPv4-mapped as
/// IPv4), a DNS name in lower case without the trailing dot. `None` for what no viewer
/// server is reached at: this computer (loopback, unspecified, `localhost`), a group of
/// hosts (multicast, broadcast, a wildcard), an address that needs a zone, or no host at
/// all. A last label that is a number is none: a browser reads `127.1` as an address.
pub(crate) fn host_of(raw: &str) -> Option<String> {
    let s = raw.strip_suffix('.').unwrap_or(raw).to_ascii_lowercase();
    if let Ok(ip) = s.parse::<IpAddr>() {
        let ip = ip.to_canonical();
        let refused = ip.is_loopback()
            || ip.is_unspecified()
            || ip.is_multicast()
            || match ip {
                IpAddr::V4(a) => a.is_broadcast() || a.octets()[0] == 0,
                IpAddr::V6(a) => a.segments()[0] & 0xffc0 == 0xfe80,
            };
        return (!refused).then(|| ip.to_string());
    }
    let label = |l: &str| {
        (1..=63).contains(&l.len())
            && !l.starts_with('-')
            && !l.ends_with('-')
            && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    };
    let last = s.rsplit('.').next().unwrap_or_default();
    let number = last.bytes().all(|b| b.is_ascii_digit())
        || last
            .strip_prefix("0x")
            .is_some_and(|h| h.bytes().all(|b| b.is_ascii_hexdigit()));
    (s.len() <= 253 && s.split('.').all(label) && !number && last != "localhost").then_some(s)
}

/// `host` (of [`host_of`]) is the broker's `own` name: the same name or address, or below a
/// wildcard of its certificate.
fn is_own(own: &str, host: &str) -> bool {
    let own = own.trim_end_matches('.').to_ascii_lowercase();
    match (own.parse::<IpAddr>(), host.parse::<IpAddr>()) {
        (Ok(a), Ok(b)) => a.to_canonical() == b,
        (Err(_), Err(_)) => crate::devices::name_matches(&own, host),
        _ => false,
    }
}

impl Gateway {
    /// The site's CA for viewer servers. Without one their routes answer `viewers_off`.
    pub fn set_viewer_ca(&self, ca: Arc<dyn ViewerCa>) {
        *self.viewer_ca.write().unwrap_or_else(|p| p.into_inner()) = Some(ca);
    }

    fn ca_for_viewers(&self) -> Result<Arc<dyn ViewerCa>, ViewerError> {
        self.viewer_ca
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
            .ok_or(ViewerError::Off)
    }

    /// The gateway has a CA for viewer servers (`features.viewers` of `/api/info`).
    pub(crate) fn viewers_on(&self) -> bool {
        self.ca_for_viewers().is_ok()
    }

    /// The record `id` while it is enabled: the one look-up of what a record gives.
    pub(crate) fn viewer(&self, id: &str) -> Option<Viewer> {
        if !self.viewers_on() {
            return None;
        }
        self.store()
            .state()
            .viewers
            .get(id)
            .filter(|v| v.enabled)
            .cloned()
    }

    /// A company sign-in from the page of the record `id` returns to it: `on` is the host of
    /// the browser's address bar, and must be one of the record's names.
    pub(crate) fn viewer_name(&self, id: &str, on: &str) -> Option<Return> {
        let bare = on
            .strip_prefix('[')
            .and_then(|h| h.strip_suffix(']'))
            .unwrap_or(on);
        let name = host_of(bare)?;
        self.viewer_return(id, &name)?;
        Some(Return::Viewer {
            id: id.to_owned(),
            name,
        })
    }

    /// Where a sign-in of [`Gateway::viewer_name`] returns, from the record as it is now;
    /// `None` once it is removed, disabled or without that name.
    pub(crate) fn viewer_return(&self, id: &str, name: &str) -> Option<String> {
        let v = self.viewer(id)?;
        let host = v.names.iter().find(|n| *n == name)?;
        let port = v.port;
        Some(if host.contains(':') {
            format!("https://[{host}]:{port}/viewer/sso")
        } else {
            format!("https://{host}:{port}/viewer/sso")
        })
    }

    /// Refuse a name of the broker's own host among `names` (all of [`host_of`]).
    fn refuse_own(&self, ca: &dyn ViewerCa, names: &[String]) -> Result<(), ViewerError> {
        let mut own = ca.own_names()?;
        own.names.extend(self.tls_names());
        own.names.push(self.cfg.listen.ip().to_string());
        let urls = [
            self.public_base(),
            self.cfg.mcp.as_ref().map(|m| m.public_url.clone()),
        ];
        own.names.extend(
            urls.into_iter()
                .flatten()
                .filter_map(|u| Url::parse(&u).ok())
                .map(|u| u.host.text()),
        );
        match names.iter().find(|n| own.has(n)) {
            Some(n) => Err(ViewerError::Name(n.clone())),
            None => Ok(()),
        }
    }

    /// The key of `csr`: P-256 only (what the signed headers are checked with).
    fn viewer_key(ca: &dyn ViewerCa, csr: &str) -> Result<Vec<u8>, ViewerError> {
        if csr.len() > MAX_CSR {
            return Err(ViewerError::Csr("larger than 16 KiB".into()));
        }
        let key = ca.key_of(csr)?;
        KeyAlg::Es256
            .normalize(&key)
            .map_err(|e| ViewerError::Csr(e.to_string()))?;
        Ok(key)
    }

    /// `POST /api/viewers`, the caller an administrator who passed the step-up.
    fn add_viewer(
        &self,
        by: &Principal,
        name: String,
        names: &[String],
        port: u16,
        csr: &str,
    ) -> Result<(String, Viewer, Issued), ViewerError> {
        let ca = self.ca_for_viewers()?;
        if name.trim().is_empty()
            || name.chars().count() > MAX_LABEL
            || name.chars().any(char::is_control)
        {
            return Err(ViewerError::Bad("name: 1 to 64 characters"));
        }
        if port == 0 {
            return Err(ViewerError::Bad("port: 1 to 65535"));
        }
        if !(1..=MAX_NAMES).contains(&names.len()) {
            return Err(ViewerError::Bad("names: 1 to 16"));
        }
        let mut hosts: Vec<String> = Vec::new();
        for n in names {
            let host =
                host_of(n).ok_or_else(|| ViewerError::Name(n.chars().take(253).collect()))?;
            if !hosts.contains(&host) {
                hosts.push(host);
            }
        }
        self.refuse_own(&*ca, &hosts)?;
        let key = Self::viewer_key(&*ca, csr)?;
        let id = wyrm_core::hex::encode(
            crate::rng::bytes::<16>().map_err(|e| crate::Error::Config(e.to_string()))?,
        );
        let viewer = Viewer {
            name,
            names: hosts,
            port,
            key,
            by: format!("user:{}", by.name),
            at: wyrm_core::clock::now_s(),
            enabled: true,
        };
        let refused = |known: &std::collections::BTreeMap<String, Viewer>| {
            if known.values().any(|v| v.key == viewer.key) {
                return Err(ViewerError::Exists);
            }
            if known.len() >= MAX_VIEWERS {
                return Err(ViewerError::TooMany);
            }
            Ok(())
        };
        refused(&self.store().state().viewers)?;
        // the certificate first: a record is kept only with one
        let issued = ca.issue(&id, &viewer.names, csr)?;
        {
            let mut store = self.store();
            refused(&store.state().viewers)?;
            store.apply(Op::AddViewer {
                id: id.clone(),
                viewer: viewer.clone(),
            })?;
        }
        self.viewer_changed(&viewer.by, &id, "add");
        Ok((id, viewer, issued))
    }

    /// `POST /api/viewers/<id>/certificate`: the request's own signature proves the key; a
    /// replayed request gives its sender a certificate for a key it does not hold.
    fn renew_viewer(&self, id: &str, csr: &str) -> Result<Issued, ViewerError> {
        let ca = self.ca_for_viewers()?;
        let key = Self::viewer_key(&*ca, csr)?;
        let v = self
            .viewer(id)
            .filter(|v| v.key == key)
            .ok_or(ViewerError::Refused)?;
        self.refuse_own(&*ca, &v.names)?;
        let issued = ca.issue(id, &v.names, csr)?;
        self.viewer_changed(&format!("viewer:{id}"), id, "certificate");
        Ok(issued)
    }

    fn enable_viewer(&self, by: &Principal, id: &str, enabled: bool) -> Result<(), ViewerError> {
        self.change_viewer(Op::EnableViewer {
            id: id.to_owned(),
            enabled,
        })?;
        let change = if enabled { "enabled" } else { "disabled" };
        self.viewer_changed(&format!("user:{}", by.name), id, change);
        Ok(())
    }

    fn remove_viewer(&self, by: &Principal, id: &str) -> Result<(), ViewerError> {
        self.change_viewer(Op::RemoveViewer(id.to_owned()))?;
        self.viewer_changed(&format!("user:{}", by.name), id, "remove");
        Ok(())
    }

    fn change_viewer(&self, op: Op) -> Result<(), ViewerError> {
        self.store().apply(op).map(|_| ()).map_err(|e| match e {
            // the one reason to refuse these two: no such record
            wyrm_state::StateError::Rejected(_) => ViewerError::NotFound,
            e => e.into(),
        })
    }

    fn viewer_changed(&self, by: &str, id: &str, change: &'static str) {
        self.audit(AuditEvent::ViewerChanged {
            by: by.to_owned(),
            viewer: id.to_owned(),
            change,
        });
    }
}

// ---------- routes ----------

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/viewers", get(list).post(add))
        .route("/api/viewers/{id}", delete(remove))
        .route("/api/viewers/{id}/enabled", post(enable))
        .route("/api/viewers/{id}/certificate", post(renew))
}

fn viewer_value(id: &str, v: &Viewer) -> Value {
    map([
        ("id", Value::from(id)),
        ("name", Value::from(v.name.as_str())),
        (
            "names",
            Value::Array(v.names.iter().map(|n| Value::from(n.as_str())).collect()),
        ),
        ("port", Value::UInt(v.port.into())),
        ("by", Value::from(v.by.as_str())),
        ("at", Value::UInt(v.at)),
        ("enabled", Value::Bool(v.enabled)),
        ("key_sha256", Value::Str(wyrm_core::hex::sha256_hex(&v.key))),
    ])
}

fn issued_fields(i: Issued) -> [(&'static str, Value); 3] {
    [
        ("certificate", Value::Str(i.certificate)),
        ("ca", Value::Bytes(i.ca)),
        ("not_after", Value::UInt(i.not_after)),
    ]
}

/// The id of a path, in the one form ids have: no other text reaches the audit.
fn id_of(id: &str) -> Result<&str, ViewerError> {
    if valid_device_id(id) {
        Ok(id)
    } else {
        Err(ViewerError::NotFound)
    }
}

async fn list(State(st): State<AppState>, _: Admin) -> ApiResult {
    if !st.gw.viewers_on() {
        return Err(ViewerError::Off.into());
    }
    let mut all: Vec<(String, Viewer)> = {
        let store = st.gw.store();
        let known = &store.state().viewers;
        known.iter().map(|(i, v)| (i.clone(), v.clone())).collect()
    };
    all.sort_by(|a, b| (a.1.at, &a.0).cmp(&(b.1.at, &b.0)));
    let rows = all.iter().map(|(i, v)| viewer_value(i, v)).collect();
    Ok(cbor(StatusCode::OK, &Value::Array(rows)))
}

async fn add(State(st): State<AppState>, Admin(by): Admin, body: Bytes) -> ApiResult {
    step_up(&st.gw, &by, http_request("POST", "/api/viewers", &body))?;
    let mut m = body_map(&body)?;
    let name = text(&mut m, "name")?;
    let names: Vec<String> = required(&mut m, "names", "array of text required")?;
    let port: u16 = required(&mut m, "port", "1 to 65535")?;
    let csr = text(&mut m, "csr")?;
    let (id, viewer, issued) = st.gw.add_viewer(&by, name, &names, port, &csr)?;
    let [a, b, c] = issued_fields(issued);
    Ok(cbor(
        StatusCode::OK,
        &map([("viewer", viewer_value(&id, &viewer)), a, b, c]),
    ))
}

async fn enable(
    State(st): State<AppState>,
    Admin(by): Admin,
    Path(id): Path<String>,
    body: Bytes,
) -> ApiResult {
    let id = id_of(&id)?;
    let path = format!("/api/viewers/{id}/enabled");
    step_up(&st.gw, &by, http_request("POST", &path, &body))?;
    let enabled: bool = required(&mut body_map(&body)?, "enabled", "bool required")?;
    st.gw.enable_viewer(&by, id, enabled)?;
    Ok(ok())
}

async fn remove(State(st): State<AppState>, Admin(by): Admin, Path(id): Path<String>) -> ApiResult {
    let id = id_of(&id)?;
    let path = format!("/api/viewers/{id}");
    step_up(&st.gw, &by, http_request("DELETE", &path, &[]))?;
    st.gw.remove_viewer(&by, id)?;
    Ok(ok())
}

async fn renew(
    State(st): State<AppState>,
    from: ClientAddr,
    Path(id): Path<String>,
    body: Bytes,
) -> ApiResult {
    if !st.gw.challenge_limit.allowed(from) {
        return Err(Refused::RateLimited.into());
    }
    let csr = text(&mut body_map(&body)?, "csr")?;
    let issued = st
        .gw
        .renew_viewer(id_of(&id).map_err(|_other| ViewerError::Refused)?, &csr)?;
    Ok(cbor(StatusCode::OK, &map(issued_fields(issued))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts_have_one_form() {
        for (raw, want) in [
            ("Desk.Example.", "desk.example"),
            ("studio-pc", "studio-pc"),
            ("10.0.0.7", "10.0.0.7"),
            ("::ffff:10.0.0.7", "10.0.0.7"),
            ("2001:DB8:0:0::7", "2001:db8::7"),
            ("1a.example", "1a.example"),
        ] {
            assert_eq!(host_of(raw).as_deref(), Some(want), "{raw}");
        }
        for bad in [
            "",
            ".",
            "*",
            "*.example",
            "localhost",
            "LOCALHOST.",
            "a.localhost",
            "127.0.0.1",
            "127.9.9.9",
            "::1",
            "::ffff:127.0.0.1",
            "127.1",
            "2130706433",
            "0x7f000001",
            "10.0.0.0x7",
            "0.0.0.0",
            "0.1.2.3",
            "::",
            "224.0.0.1",
            "ff02::1",
            "255.255.255.255",
            "fe80::1",
            "fe80::1%en0",
            "[2001:db8::7]",
            "10.0.0.7:8447",
            "a..b",
            "-a.example",
            "a-.example",
            "a_b.example",
            "a b",
            "a/b",
            "user@host",
            "приклад.ua",
        ] {
            assert_eq!(host_of(bad), None, "{bad}");
        }
        assert_eq!(host_of(&"a".repeat(64)), None);
        assert_eq!(host_of(&vec!["abcdefg"; 32].join(".")), None);
    }

    #[test]
    fn own_names_are_told_in_every_form() {
        assert!(is_own("Plant.Example.", "plant.example"));
        assert!(is_own("*.plant.example", "desk.plant.example"));
        assert!(!is_own("*.plant.example", "a.desk.plant.example"));
        assert!(is_own("::ffff:10.0.0.7", "10.0.0.7"));
        assert!(is_own("2001:db8:0::7", "2001:db8::7"));
        assert!(!is_own("10.0.0.7", "10.0.0.70"));
        assert!(!is_own("plant", "10.0.0.7"));
        let own = OwnNames {
            names: Vec::new(),
            hosts: vec!["Hall-PC".into(), "10".into()],
        };
        for raw in [
            "hall-pc",
            "HALL-PC.",
            "hall-pc.local",
            "Hall-Pc.any.example.",
        ] {
            assert!(own.has(&host_of(raw).unwrap()), "{raw}");
        }
        for raw in ["views.hall-pc", "hall-pc2.local", "10.0.0.7"] {
            assert!(!own.has(&host_of(raw).unwrap()), "{raw}");
        }
    }
}
