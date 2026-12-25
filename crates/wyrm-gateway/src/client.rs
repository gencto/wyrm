//! Whose address a request has (ADR 0078 §3). A viewer server passes the requests of many
//! browsers on, so it names the browser's address in `Wyrm-Client` and signs that name with
//! the key of its record in `Wyrm-Viewer`. The pair says an address and nothing else: no
//! right, session or body hangs on it. One that does not hold is as absent: the request
//! counts at the address of its connection.

use crate::cut::{is_cut_token, not_here, CutPath};
use crate::devices::{valid_device_id, KeyAlg};
use crate::http::{bearer, ApiError, AppState};
use crate::tunnel::OnTunnel;
use crate::Gateway;
use axum::extract::{ConnectInfo, FromRequestParts, Request, State};
use axum::http::request::Parts;
use axum::http::{HeaderMap, Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use std::fmt;
use std::net::{IpAddr, SocketAddr};
use wyrm_core::{Status, Value};

const VIEWER: &str = "wyrm-viewer";
const CLIENT: &str = "wyrm-client";
const LABEL: &str = "wyrm-viewer-request/1";
/// Seconds a signed time may differ from the gateway's clock.
const SKEW_S: u64 = 60;
/// Longest signature text: an ASN.1 DER P-256 signature is at most 72 bytes.
const MAX_SIGNATURE: usize = 96;

/// Who named the address of a request in place of its connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Via {
    /// A viewer server, by its record (ADR 0078).
    Viewer([u8; 16]),
    /// Cloudflare, through the tunnel's listener (ADR 0080).
    Tunnel,
}

/// The address the limits and the audit count a request at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClientAddr {
    ip: IpAddr,
    via: Option<Via>,
}

impl ClientAddr {
    #[cfg(test)]
    pub(crate) fn through(ip: IpAddr, viewer: [u8; 16]) -> Self {
        Self {
            ip,
            via: Some(Via::Viewer(viewer)),
        }
    }

    pub fn ip(self) -> IpAddr {
        self.ip
    }

    /// The id of the viewer server that passed the request on.
    pub fn viewer(self) -> Option<[u8; 16]> {
        match self.via {
            Some(Via::Viewer(id)) => Some(id),
            Some(Via::Tunnel) | None => None,
        }
    }

    /// Who named the address; `None`: it is the connection's own.
    pub fn via(self) -> Option<Via> {
        self.via
    }

    /// The address a request on the tunnel's listener counts at.
    pub(crate) fn tunnel(ip: IpAddr) -> Self {
        Self {
            ip,
            via: Some(Via::Tunnel),
        }
    }

    /// `rest` of an audit detail about a request from here: the address first, the viewer
    /// server last.
    pub fn detail(self, rest: &str) -> String {
        let mut out = self.ip.to_string();
        if !rest.is_empty() {
            out.push(' ');
            out.push_str(rest);
        }
        match self.via {
            Some(Via::Viewer(id)) => {
                out.push_str(" via=viewer:");
                out.push_str(&wyrm_core::hex::encode(id));
            }
            Some(Via::Tunnel) => out.push_str(" via=tunnel"),
            None => {}
        }
        out
    }
}

/// The address of the connection itself.
impl From<IpAddr> for ClientAddr {
    fn from(ip: IpAddr) -> Self {
        Self { ip, via: None }
    }
}

impl fmt::Display for ClientAddr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.detail(""))
    }
}

/// What a viewer server signs for a request it passes on: canonical CBOR of
/// `["wyrm-viewer-request/1", site, id, time, address, method, target]`, `address` the text
/// of `Wyrm-Client`, `target` the path and query as sent.
pub fn viewer_request(
    site: &str,
    id: &str,
    time: u64,
    address: &str,
    method: &str,
    target: &str,
) -> Vec<u8> {
    wyrm_core::codec::value_to_vec(&Value::Array(vec![
        Value::from(LABEL),
        Value::from(site),
        Value::from(id),
        Value::UInt(time),
        Value::from(address),
        Value::from(method),
        Value::from(target),
    ]))
}

/// The value of header `name` when it is there once and is text.
pub(crate) fn one<'a>(h: &'a HeaderMap, name: &str) -> Option<&'a str> {
    let mut all = h.get_all(name).iter();
    let v = all.next()?;
    if all.next().is_some() {
        return None;
    }
    v.to_str().ok()
}

/// `<id>.<time>.<signature>` of `Wyrm-Viewer`.
fn parts(text: &str) -> Option<(&str, u64, Vec<u8>)> {
    let mut it = text.split('.');
    let (id, time, sig) = (it.next()?, it.next()?, it.next()?);
    if it.next().is_some() || !valid_device_id(id) || sig.len() > MAX_SIGNATURE {
        return None;
    }
    // one form of a number: digits, no sign, no leading zero
    let t: u64 = time.parse().ok()?;
    if t.to_string() != time {
        return None;
    }
    Some((id, t, URL_SAFE_NO_PAD.decode(sig).ok()?))
}

impl Gateway {
    /// The address a request from `peer` counts at (on the tunnel's listener the viewer
    /// server is behind the address Cloudflare names).
    pub(crate) fn client_addr(
        &self,
        method: &Method,
        target: &str,
        headers: &HeaderMap,
        peer: IpAddr,
        on_tunnel: bool,
        now: u64,
    ) -> ClientAddr {
        let own = if on_tunnel {
            ClientAddr::tunnel(crate::tunnel::address(headers, peer))
        } else {
            peer.into()
        };
        self.named_addr(method, target, headers, own.ip(), now)
            .unwrap_or(own)
    }

    fn named_addr(
        &self,
        method: &Method,
        target: &str,
        headers: &HeaderMap,
        peer: IpAddr,
        now: u64,
    ) -> Option<ClientAddr> {
        let (id, time, sig) = parts(one(headers, VIEWER)?)?;
        let address = one(headers, CLIENT)?;
        let ip = address.parse::<IpAddr>().ok()?.to_canonical();
        if now.abs_diff(time) > SKEW_S {
            return None;
        }
        // an unknown record costs no signature check
        let key = KeyAlg::Es256.normalize(&self.viewer(id)?.key).ok()?;
        let msg = viewer_request(&self.cfg.site, id, time, address, method.as_str(), target);
        if !KeyAlg::Es256.verify(&key, &msg, &sig) {
            return None;
        }
        Some(ClientAddr {
            // a browser on the viewer server's own computer: the address of that computer
            ip: if ip.is_loopback() || ip.is_unspecified() {
                peer
            } else {
                ip
            },
            via: Some(Via::Viewer(wyrm_core::hex::decode_array(id)?)),
        })
    }
}

/// Before every route: who the request counts at, once, for the handlers' [`ClientAddr`];
/// and a session for one project is refused on every path that is not open to it, so no
/// route has to know of it.
pub(crate) async fn identify(State(st): State<AppState>, mut req: Request, next: Next) -> Response {
    if CutPath::from_name(req.uri().path()).is_none()
        && bearer(req.headers()).is_some_and(|t| is_cut_token(&t))
    {
        return not_here().into_response();
    }
    let on_tunnel = req.extensions().get::<OnTunnel>().is_some();
    if on_tunnel {
        let r = st.gw.tunnel_admits(req.uri().path(), req.headers()).await;
        if let Err(e) = r {
            return ApiError::from(e).into_response();
        }
    }
    let peer = req
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|c| c.0.ip());
    if let Some(peer) = peer {
        let target = req
            .uri()
            .path_and_query()
            .map_or("/", axum::http::uri::PathAndQuery::as_str);
        let now = wyrm_core::clock::now_s();
        let addr = st
            .gw
            .client_addr(req.method(), target, req.headers(), peer, on_tunnel, now);
        req.extensions_mut().insert(addr);
    }
    next.run(req).await
}

impl FromRequestParts<AppState> for ClientAddr {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, _: &AppState) -> Result<Self, ApiError> {
        // set by `identify`: a server without the connection's address answers nothing
        parts.extensions.get::<Self>().copied().ok_or_else(|| {
            ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                Status::InternalError,
                "internal error",
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bytes ADR 0078 (amendment 1) lists: another implementation signs the same.
    #[test]
    fn the_signed_bytes_of_the_adr() {
        let got = viewer_request(
            "s",
            "00112233445566778899aabbccddeeff",
            1_766_448_000,
            "10.0.0.7",
            "GET",
            "/api/me",
        );
        assert_eq!(
            wyrm_core::hex::encode(got),
            "87757779726d2d7669657765722d726571756573742f31617378203030313132\
             3233333434353536363737383839396161626263636464656566661a6949db80\
             6831302e302e302e3763474554672f6170692f6d65"
        );
    }

    #[test]
    fn the_header_has_one_form() {
        let id = "0".repeat(32);
        assert!(parts(&format!("{id}.12.AAAA")).is_some());
        for bad in [
            format!("{id}.012.AAAA"),
            format!("{id}.+12.AAAA"),
            format!("{id}.12.AAAA.x"),
            format!("{id}.12"),
            format!("{id}.12.A=AA"),
            format!("{id}.99999999999999999999.AAAA"),
            format!("{id}.12.{}", "A".repeat(97)),
            format!("{}.12.AAAA", "A".repeat(32)),
            "x.12.AAAA".into(),
            String::new(),
        ] {
            assert!(parts(&bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn an_audit_detail_names_the_viewer_last() {
        let ip: IpAddr = "10.0.0.7".parse().unwrap();
        assert_eq!(ClientAddr::from(ip).detail("bad"), "10.0.0.7 bad");
        let via = ClientAddr {
            ip,
            via: Some(Via::Viewer([0xab; 16])),
        };
        let id = "ab".repeat(16);
        assert_eq!(via.detail("x y"), format!("10.0.0.7 x y via=viewer:{id}"));
        assert_eq!(via.to_string(), format!("10.0.0.7 via=viewer:{id}"));
    }
}
