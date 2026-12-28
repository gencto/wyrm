//! The remote MCP endpoint `/mcp` (ADR 0041 stage B): streamable HTTP, a bearer from the
//! gateway's own OAuth server ([`crate::oauth`]), and the tools of `wyrm_mcp_core::gateway` run
//! in process over the WebSocket protocol handler, through a pipe instead of a socket.
//!
//! Every request is authenticated on its own: the bearer is checked (MAC, expiry, the user's
//! generation, enabled) and the user's current grants go with it. One pipe per access token
//! is kept while it lives; it closes with the token's expiry like any session.

use crate::http::{bearer, AppState};
use crate::oauth::{session_claims, Access};
use crate::ws::{serve_frames, WsIn, WsOut};
use crate::Principal;
use axum::extract::{Request, State};
use axum::http::header::WWW_AUTHENTICATE;
use axum::http::{HeaderValue, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::Router;
use futures_util::{SinkExt, StreamExt};
use rmcp::model::Extensions;
use rmcp::transport::streamable_http_server::{
    session::local::LocalSessionManager, StreamableHttpServerConfig, StreamableHttpService,
};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
use tokio_tungstenite::tungstenite::protocol::{CloseFrame, Role};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::WebSocketStream;
use wyrm_gateway_client::{Conn, Me};
use wyrm_mcp_core::gateway::{Backend, BoxFuture, GatewayMcp, Session, SessionError};

/// Pipes kept at once (one per live access token).
const PIPES_MAX: usize = 256;
const PIPE_BUF: usize = 256 * 1024;

/// The request's verified user and what the person allowed, put into the request by
/// [`authenticate`] and read by the tools.
#[derive(Clone)]
pub(crate) struct McpAuth {
    pub principal: Principal,
    pub access: Access,
}

struct InGateway {
    st: AppState,
    pipes: Mutex<HashMap<[u8; 16], Session>>,
}

impl InGateway {
    fn me(&self, p: &Principal) -> Me {
        Me {
            sub: p.name.clone(),
            roles: p.roles.clone(),
            grants: p
                .rights
                .role_grants()
                .list
                .iter()
                .map(|g| (g.k.clone(), g.p))
                .collect(),
            max: p.rights.max(),
            exp: p.claims.exp,
            site: self.st.gw.site().to_owned(),
        }
    }

    async fn open(&self, auth: &McpAuth) -> Result<Session, SessionError> {
        let p = &auth.principal;
        if let Some(s) = self.pipes_lock().get(&auth.access.jti) {
            if !s.conn.is_closed() {
                // the grants as now; the pipe re-reads them itself every 15 s
                let mut s = s.clone();
                s.me = self.me(p);
                return Ok(s);
            }
        }
        let slot = self
            .st
            .gw
            .socket_slot(&p.name)
            .ok_or(SessionError::TooManySockets)?;
        let (client, server) = tokio::io::duplex(PIPE_BUF);
        let ws = WebSocketStream::from_raw_socket(server, Role::Server, None).await;
        let (sink, stream) = ws.split();
        let sink = sink.with(|o: WsOut| {
            futures_util::future::ready(Ok::<_, tokio_tungstenite::tungstenite::Error>(match o {
                WsOut::Binary(b) => Message::Binary(b.into()),
                WsOut::Close(code, reason) => Message::Close(Some(CloseFrame {
                    code: CloseCode::from(code),
                    reason: reason.into(),
                })),
            }))
        });
        let stream = stream.map(|m| match m {
            Ok(Message::Binary(b)) => WsIn::Binary(b.to_vec()),
            Ok(Message::Text(_)) => WsIn::Text,
            Ok(Message::Close(_)) | Err(_) => WsIn::Close,
            Ok(_) => WsIn::Other,
        });
        let st = self.st.clone();
        let principal = p.clone();
        tokio::spawn(async move {
            serve_frames(st, principal, false, stream, sink).await;
            drop(slot);
        });
        let s = Session {
            conn: Arc::new(Conn::from_raw(client).await),
            me: self.me(p),
            read_only: !auth.access.consent.write,
            allow_config: auth.access.consent.config,
        };
        let mut m = self.pipes_lock();
        m.retain(|_, s| !s.conn.is_closed());
        if m.len() < PIPES_MAX {
            m.insert(auth.access.jti, s.clone());
        }
        Ok(s)
    }

    fn pipes_lock(&self) -> std::sync::MutexGuard<'_, HashMap<[u8; 16], Session>> {
        self.pipes.lock().unwrap_or_else(|p| p.into_inner())
    }
}

impl Backend for InGateway {
    fn session<'a>(&'a self, ext: &'a Extensions) -> BoxFuture<'a, Result<Session, SessionError>> {
        Box::pin(async move {
            let auth = ext
                .get::<axum::http::request::Parts>()
                .and_then(|p| p.extensions.get::<McpAuth>())
                .ok_or(SessionError::NotSignedIn)?;
            self.open(auth).await
        })
    }

    fn label(&self) -> String {
        self.st
            .gw
            .oauth
            .as_ref()
            .map(|o| o.issuer().to_owned())
            .unwrap_or_default()
    }
}

fn unauthorized(st: &AppState, error: Option<&str>) -> Response {
    let meta = st
        .gw
        .oauth
        .as_ref()
        .map(|o| o.resource_metadata_url())
        .unwrap_or_default();
    let mut v = format!("Bearer resource_metadata=\"{meta}\"");
    if let Some(e) = error {
        v.push_str(&format!(", error=\"{e}\""));
    }
    let mut r = StatusCode::UNAUTHORIZED.into_response();
    if let Ok(h) = HeaderValue::from_str(&v) {
        r.headers_mut().insert(WWW_AUTHENTICATE, h);
    }
    r
}

/// The bearer of every `/mcp` request: an access token of this gateway for a user as now.
async fn authenticate(State(st): State<AppState>, mut req: Request, next: Next) -> Response {
    let Some(o) = st.gw.oauth.as_ref() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Some(token) = bearer(req.headers()) else {
        return unauthorized(&st, None);
    };
    let Some(access) = o.access(&token) else {
        return unauthorized(&st, Some("invalid_token"));
    };
    let Some(principal) = st.gw.resolve(session_claims(&access)) else {
        return unauthorized(&st, Some("invalid_token"));
    };
    req.extensions_mut().insert(McpAuth { principal, access });
    next.run(req).await
}

/// `/mcp` with its bearer check; `None` when the endpoint is off.
pub(crate) fn router(st: AppState) -> Option<Router<AppState>> {
    let o = st.gw.oauth.as_ref()?;
    let backend: Arc<dyn Backend> = Arc::new(InGateway {
        st: st.clone(),
        pipes: Mutex::new(HashMap::new()),
    });
    let config = StreamableHttpServerConfig::default().with_allowed_hosts(o.hosts());
    let mut stop = st.stop.clone();
    let ct = config.cancellation_token.clone();
    tokio::spawn(async move {
        let _ = stop.changed().await;
        ct.cancel();
    });
    let service = StreamableHttpService::new(
        move || Ok(GatewayMcp::with_backend(backend.clone())),
        LocalSessionManager::default().into(),
        config,
    );
    Some(
        Router::<AppState>::new()
            .nest_service("/mcp", service)
            .layer(axum::middleware::from_fn_with_state(st, authenticate)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signin::attrs::{
        AttrMapping, AttrRow, AttrSource, AttrType, AttrValue, Read, RowRead,
    };
    use crate::signin::store::{tests::ldap, Method};
    use crate::users::Op;

    /// The MCP `whoami` never carries identity attributes (ADR 0061, owner decision
    /// 2026-12-08): they would go to the LLM provider. The table holds values for the user,
    /// and `whoami` still shows none of them.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn whoami_never_carries_attributes() {
        let dir = std::env::temp_dir().join(format!("wyrm-mcp-attrs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cfg = crate::GatewayConfig::new("plant", dir, "127.0.0.1:0".parse().unwrap());
        let gw = crate::Gateway::open(cfg, b"k").unwrap();
        let mut l = ldap("corp");
        l.attributes = Some(Box::new(AttrMapping {
            rows: vec![AttrRow {
                name: "department".into(),
                from: "department".into(),
                kind: AttrType::Text,
                field: None,
                transform: None,
            }],
            from: AttrSource::IdToken,
            picture_hosts: vec![],
        }));
        gw.put_method(Method::Ldap(l), None, true).unwrap();
        let now = wyrm_core::clock::now_s();
        gw.store()
            .apply(Op::Company {
                name: "olena".into(),
                source: "corp".into(),
                subject: "s-1".into(),
                roles: vec!["operator".into()],
                groups: vec![],
                at: now,
                sign_in: true,
            })
            .unwrap();
        let read = Read {
            rows: vec![RowRead {
                name: "department".into(),
                from: "department".into(),
                value: Ok(AttrValue::Text("Packaging-4417".into())),
                cut: 0,
            }],
        };
        gw.keep_attrs("olena", &Ok(read));
        assert_eq!(gw.attrs_seen("olena").values.len(), 1, "the table holds it");

        let u = gw.user("olena").unwrap();
        let who = crate::signin::SignedIn {
            name: "olena".into(),
            roles: u.roles.clone(),
            gen: u.gen,
            amr: crate::session::Amr::Password,
            groups: vec![],
        };
        let (token, _) = gw.mint_session(&who).unwrap();
        let p = gw.authenticate(&token).unwrap();
        let session = zenoh::open(wyrm_link_sdk::harness::isolated_config())
            .await
            .unwrap();
        let ig = InGateway {
            st: AppState {
                gw: gw.clone(),
                streams: crate::pool::Pool::new(session.clone(), None),
                session,
                stop: tokio::sync::watch::channel(false).1,
            },
            pipes: Mutex::default(),
        };
        let me = format!("{:?}", ig.me(&p));
        assert!(me.contains("olena"), "{me}");
        assert!(
            !me.contains("Packaging") && !me.contains("department"),
            "{me}"
        );
    }
}
