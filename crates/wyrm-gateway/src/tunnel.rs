//! The second listener for a tunnel (ADR 0080): plain HTTP on a loopback address, where a
//! connector on this host (`cloudflared`) hands over what people sent to a public name.
//! TLS ends at Cloudflare, so what comes in here is told apart from the plant network by
//! the socket it arrives on, never by a header.
//!
//! * With [`AccessConfig`] every request needs the signed assertion of Cloudflare Access
//!   (`Cf-Access-Jwt-Assertion`): checked against the team's published keys, its issuer,
//!   one of the application's audiences and its time. It opens the door and says nothing
//!   about the person: they still log in to the gateway.
//! * The address a request counts at is `Cf-Connecting-IP`, which Cloudflare sets. A
//!   process of this host could write it too, so the tunnel has a bound of its own over
//!   all addresses, as a viewer server has ([`crate::limit`]).
//! * A new broker's first admin is not made through a tunnel, and `/api/info` leaves out
//!   what describes the other listener's certificate.

use crate::client::one;
use crate::http::ApiError;
use crate::signin::decode::Claims;
use crate::signin::jws::{self, Jwks, JwsError};
use crate::signin::web;
use crate::{Error, Gateway};
use axum::http::{HeaderMap, StatusCode};
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};
use tracing::{debug, warn};
use wyrm_core::weburl::{HttpUrl, SchemeCase};
use wyrm_core::Status;

const ASSERTION: &str = "cf-access-jwt-assertion";
const CONNECTING_IP: &str = "cf-connecting-ip";
/// The path a new broker's first admin is made at.
const SETUP_PATH: &str = "/api/setup";
wyrm_core::name_enum! {
    /// What a remote MCP client calls itself (ADR 0041 stage B): the metadata, its
    /// registration, the token exchange and the endpoint, each with a check of its own.
    /// `/oauth/authorize` is not here: a person opens it in a browser, which can pass
    /// Access.
    enum McpPath as "path of a remote MCP client" without codec {
        Resource => "/.well-known/oauth-protected-resource",
        McpResource => "/.well-known/oauth-protected-resource/mcp",
        AuthServer => "/.well-known/oauth-authorization-server",
        Register => "/oauth/register",
        Token => "/oauth/token",
        Mcp => "/mcp",
    }
}

/// Keys older than this are read again (Access rotates them every 6 weeks and keeps the
/// one before for 7 days).
const KEYS_TTL_S: u64 = 3600;
/// Keys this old admit nobody: a key the team revoked must not live on because the
/// address of the keys is blocked.
const KEYS_MAX_AGE_S: u64 = 24 * 3600;
/// Between two reads of the keys, whatever asks for them.
const KEYS_RETRY_S: u64 = 10;
/// Seconds the clocks may differ.
const SKEW_S: u64 = 60;
/// Audiences (Access applications) one tunnel takes.
pub const MAX_AUDIENCES: usize = 8;

/// `gateway.tunnel` of the broker's file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TunnelConfig {
    /// A loopback address the connector on this host reaches.
    pub listen: SocketAddr,
    /// The public name people reach the tunnel at: a device key may sign for
    /// `https://<hostname>`.
    pub hostname: String,
    /// `None`: whoever reaches the public name reaches the gateway's log-in.
    pub access: Option<AccessConfig>,
}

/// The Cloudflare Access application in front of the public name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessConfig {
    /// `https://<team>.cloudflareaccess.com`: the issuer, and where its keys are.
    pub team_url: String,
    /// The AUD tags of the applications that may let a request through.
    pub audiences: Vec<String>,
    /// Let what Claude's servers call (`McpPath`) through without an assertion: they
    /// cannot pass Access. The sign-in page stays behind it.
    pub mcp_without_access: bool,
}

impl TunnelConfig {
    /// The origin a browser or Studio reaches this gateway at from the internet.
    pub fn origin(&self) -> String {
        format!("https://{}", self.hostname)
    }

    /// What the gateway refuses to open with.
    pub fn validate(&self) -> Result<(), Error> {
        let bad = |m: String| Err(Error::Config(format!("tunnel: {m}")));
        if !self.listen.ip().is_loopback() {
            return bad(format!(
                "listen {}: plain HTTP for a connector on this host, so a loopback address only",
                self.listen
            ));
        }
        let host = HttpUrl::parse(&format!("https://{}", self.hostname), SchemeCase::Lower);
        if !host.is_ok_and(|u| u.url.host.text() == self.hostname && !u.url.host.is_local()) {
            return bad(format!(
                "hostname {:?}: the public name alone, in lower case (plant.example.com)",
                self.hostname
            ));
        }
        let Some(a) = &self.access else {
            return Ok(());
        };
        let team = HttpUrl::parse(&a.team_url, SchemeCase::Lower);
        if !team.is_ok_and(|u| {
            (u.tls || u.url.host.is_local())
                && a.team_url
                    == format!(
                        "{}://{}",
                        if u.tls { "https" } else { "http" },
                        u.url.authority
                    )
        }) {
            return bad(format!(
                "access.team_url {:?}: https://<team>.cloudflareaccess.com, without a path",
                a.team_url
            ));
        }
        if a.audiences.is_empty() || a.audiences.len() > MAX_AUDIENCES {
            return bad(format!("access.audiences: 1 to {MAX_AUDIENCES} AUD tags"));
        }
        if a.audiences.iter().any(|t| t.trim().is_empty()) {
            return bad("access.audiences: an empty AUD tag".into());
        }
        Ok(())
    }
}

/// In the extensions of a request that came in on the tunnel's listener.
#[derive(Debug, Clone, Copy)]
pub(crate) struct OnTunnel;

/// The team's keys as last read.
#[derive(Default)]
struct Keys {
    set: Arc<Jwks>,
    read_at: u64,
    tried_at: u64,
}

/// What the gateway keeps for its tunnel.
#[derive(Default)]
pub(crate) struct State {
    keys: Mutex<Keys>,
    /// One read of the keys at a time; the others wait for it.
    reading: tokio::sync::Mutex<()>,
}

/// Why the tunnel lets a request not through.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum NotAdmitted {
    /// No assertion, or one that does not hold: why, for the log.
    Assertion(String),
    /// The team's keys could not be read: nothing was checked.
    KeysUnreachable,
    /// `/api/setup`.
    Setup,
}

impl From<NotAdmitted> for ApiError {
    fn from(e: NotAdmitted) -> Self {
        match e {
            NotAdmitted::Assertion(_) => ApiError::coded(
                StatusCode::FORBIDDEN,
                Status::PermissionDenied,
                "access_required",
                "Cloudflare Access did not vouch for this request",
            ),
            NotAdmitted::KeysUnreachable => ApiError::coded(
                StatusCode::SERVICE_UNAVAILABLE,
                Status::Busy,
                "access_unreachable",
                "the keys of Cloudflare Access cannot be read now",
            ),
            NotAdmitted::Setup => ApiError::coded(
                StatusCode::FORBIDDEN,
                Status::PermissionDenied,
                "setup_local_only",
                "the first admin is made on the plant network, not through a tunnel",
            ),
        }
    }
}

/// The claims of an assertion its team signed: issuer, audience and time.
fn check(a: &AccessConfig, c: &Claims, now: u64) -> Result<(), &'static str> {
    if c.text("iss") != Some(a.team_url.as_str()) {
        return Err("another issuer");
    }
    let aud = c.audiences().unwrap_or_default();
    if !aud.iter().any(|t| a.audiences.iter().any(|o| o == t)) {
        return Err("another application (aud)");
    }
    // both are required: an assertion without an end is none
    if c.num("exp").is_none_or(|t| t.saturating_add(SKEW_S) <= now) {
        return Err("expired");
    }
    if c.num("nbf").is_some_and(|t| t > now.saturating_add(SKEW_S)) {
        return Err("not valid yet");
    }
    Ok(())
}

impl State {
    fn lock(&self) -> std::sync::MutexGuard<'_, Keys> {
        self.keys.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// The keys in force, `None` when there are none young enough.
    fn usable(&self, now: u64) -> Option<(Arc<Jwks>, u64)> {
        let k = self.lock();
        (k.read_at > 0 && now.saturating_sub(k.read_at) < KEYS_MAX_AGE_S)
            .then(|| (k.set.clone(), k.read_at))
    }

    /// Read the keys, unless a read since `seen` has done it or the last try was a moment
    /// ago.
    async fn read(&self, a: &AccessConfig, seen: u64) {
        let _one = self.reading.lock().await;
        let now = wyrm_core::clock::now_s();
        {
            let mut k = self.lock();
            if k.read_at > seen || now.saturating_sub(k.tried_at) < KEYS_RETRY_S {
                return;
            }
            k.tried_at = now;
        }
        let url = format!("{}/cdn-cgi/access/certs", a.team_url);
        let why = match web::call(&url, None, web::Send::Get).await {
            Ok(r) if r.status == 200 => {
                let set = Jwks::parse(&r.json);
                if set.len() > 0 {
                    let mut k = self.lock();
                    k.set = Arc::new(set);
                    k.read_at = now;
                    return;
                }
                "no RS256 or ES256 key".to_owned()
            }
            Ok(r) => format!("HTTP {}", r.status),
            Err(e) => e.to_string(),
        };
        warn!(team = %a.team_url, error = %why, "gateway: the keys of Cloudflare Access were not read");
    }

    async fn admits(&self, a: &AccessConfig, headers: &HeaderMap) -> Result<(), NotAdmitted> {
        let no = |why: &str| NotAdmitted::Assertion(why.to_owned());
        let token = one(headers, ASSERTION).ok_or_else(|| no("no assertion"))?;
        let mut keys = self.usable(wyrm_core::clock::now_s());
        let old = |k: &Option<(Arc<Jwks>, u64)>| {
            k.as_ref()
                .is_none_or(|(_, at)| wyrm_core::clock::now_s().saturating_sub(*at) >= KEYS_TTL_S)
        };
        if old(&keys) {
            self.read(a, keys.as_ref().map_or(0, |(_, at)| *at)).await;
            keys = self.usable(wyrm_core::clock::now_s());
        }
        let (set, at) = keys.ok_or(NotAdmitted::KeysUnreachable)?;
        let claims = match jws::verify(token, &set) {
            // rotated since: the keys once more
            Err(JwsError::UnknownKey) => {
                self.read(a, at).await;
                let (set, _) = self
                    .usable(wyrm_core::clock::now_s())
                    .ok_or(NotAdmitted::KeysUnreachable)?;
                jws::verify(token, &set)
            }
            r => r,
        }
        .map_err(|e| no(&e.to_string()))?;
        check(a, &claims, wyrm_core::clock::now_s()).map_err(no)
    }
}

/// The address Cloudflare names, or the connector's own when it names none.
pub(crate) fn address(headers: &HeaderMap, peer: IpAddr) -> IpAddr {
    one(headers, CONNECTING_IP)
        .and_then(|t| t.parse::<IpAddr>().ok())
        .map(|ip| ip.to_canonical())
        .filter(|ip| !ip.is_loopback() && !ip.is_unspecified())
        .unwrap_or(peer)
}

impl Gateway {
    /// May a request that came in on the tunnel's listener go on.
    pub(crate) async fn tunnel_admits(
        &self,
        path: &str,
        headers: &HeaderMap,
    ) -> Result<(), NotAdmitted> {
        if path == SETUP_PATH {
            return Err(NotAdmitted::Setup);
        }
        let Some(a) = self.cfg.tunnel.as_ref().and_then(|t| t.access.as_ref()) else {
            return Ok(());
        };
        if a.mcp_without_access && McpPath::from_name(path).is_some() {
            return Ok(());
        }
        let r = self.tunnel.admits(a, headers).await;
        if let Err(NotAdmitted::Assertion(why)) = &r {
            debug!(%why, path, "gateway: refused on the tunnel");
        }
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> TunnelConfig {
        TunnelConfig {
            listen: "127.0.0.1:8446".parse().unwrap(),
            hostname: "plant.example.com".into(),
            access: Some(AccessConfig {
                team_url: "https://acme.cloudflareaccess.com".into(),
                audiences: vec!["aud1".into()],
                mcp_without_access: false,
            }),
        }
    }

    #[test]
    fn a_tunnel_listens_on_loopback_and_names_its_application() {
        cfg().validate().unwrap();
        let refused = |change: fn(&mut TunnelConfig)| {
            let mut c = cfg();
            change(&mut c);
            c.validate().unwrap_err().to_string()
        };
        assert!(refused(|c| c.listen = "0.0.0.0:8446".parse().unwrap()).contains("loopback"));
        for bad in [
            "",
            "Plant.example.com",
            "plant.example.com/x",
            "a.b:443",
            "localhost",
        ] {
            let mut c = cfg();
            c.hostname = bad.into();
            assert!(c.validate().is_err(), "{bad}");
        }
        for bad in [
            "acme.cloudflareaccess.com",
            "http://acme.cloudflareaccess.com",
            "https://acme.cloudflareaccess.com/",
            "https://acme.cloudflareaccess.com/x",
        ] {
            let mut c = cfg();
            c.access.as_mut().unwrap().team_url = bad.into();
            assert!(c.validate().is_err(), "{bad}");
        }
        assert!(refused(|c| c.access.as_mut().unwrap().audiences.clear()).contains("audiences"));
    }

    #[test]
    fn an_assertion_is_for_this_application_and_now() {
        let a = cfg().access.unwrap();
        let claims = |change: &dyn Fn(&mut serde_json::Value)| {
            let mut v = serde_json::json!({
                "iss": "https://acme.cloudflareaccess.com", "aud": ["aud0", "aud1"],
                "exp": 2000, "nbf": 1000,
            });
            change(&mut v);
            Claims(v.as_object().unwrap().clone())
        };
        assert_eq!(check(&a, &claims(&|_| {}), 1500), Ok(()));
        assert_eq!(check(&a, &claims(&|_| {}), 2059), Ok(()), "clocks differ");
        assert_eq!(check(&a, &claims(&|_| {}), 2060), Err("expired"));
        assert_eq!(check(&a, &claims(&|_| {}), 900), Err("not valid yet"));
        let e = |f: &dyn Fn(&mut serde_json::Value)| check(&a, &claims(f), 1500).is_err();
        assert!(e(&|v| v["iss"] = "https://evil.cloudflareaccess.com".into()));
        assert!(e(&|v| v["aud"] = "aud2".into()));
        assert!(e(&|v| {
            v.as_object_mut().unwrap().remove("aud");
        }));
        assert!(e(&|v| {
            v.as_object_mut().unwrap().remove("exp");
        }));
    }

    #[test]
    fn the_address_is_the_one_cloudflare_names_once() {
        let peer: IpAddr = "127.0.0.1".parse().unwrap();
        let of = |values: &[&str]| {
            let mut h = HeaderMap::new();
            for v in values {
                h.append(CONNECTING_IP, v.parse().unwrap());
            }
            address(&h, peer).to_string()
        };
        assert_eq!(of(&["203.0.113.7"]), "203.0.113.7");
        assert_eq!(of(&["::ffff:203.0.113.7"]), "203.0.113.7");
        for bad in [
            &[][..],
            &["x"],
            &["127.0.0.1"],
            &["203.0.113.7", "203.0.113.8"],
        ] {
            assert_eq!(of(bad), "127.0.0.1", "{bad:?}");
        }
    }
}
