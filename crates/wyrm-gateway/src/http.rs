//! HTTP(S) server: routes, CBOR bodies, bearer auth, TLS (rustls + ring).

use crate::client::ClientAddr;
use crate::cut::CutPath;
use crate::devices::Refused;
use crate::setup::SetupRefused;
use crate::tunnel::OnTunnel;
use crate::{AuditEvent, Error, Gateway, LoginError, Principal, SetupError};
use axum::extract::{DefaultBodyLimit, FromRequestParts, Query, State};
use axum::http::header::{AUTHORIZATION, CONTENT_TYPE};
use axum::http::request::Parts;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Router};
use std::collections::BTreeMap;
use std::future::Future;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch;
use tracing::{info, warn};
use wyrm_core::decode::ArgValue;
use wyrm_core::{Perm, Status, Value};

pub(crate) use crate::session::api::me_value;

/// Largest HTTP body.
const MAX_BODY: usize = 64 * 1024;
/// Largest `POST /api/invoke` body: a link package zip or a WASM component
/// (ADR 0011). WebSocket frames stay at 64 KiB. The same value as the Rust
/// client's, which refuses a larger one before it sends it (tested).
const MAX_INVOKE_BODY: usize = (64 << 20) + (64 << 10);
/// Largest invoke arguments the clients send in a frame (the Rust client's
/// `MAX_FRAME_ARGS`, Dart's `maxFrameArgs`).
const MAX_FRAME_ARGS: usize = 60 * 1024;
/// Longest wait for an invoke over HTTP: install actions fetch and unpack.
const INVOKE_TIMEOUT: Duration = Duration::from_secs(180);
/// Longest upload of a `POST /api/invoke` body: a slow sender cannot hold
/// one of the two slots for long.
const BODY_TIMEOUT: Duration = Duration::from_secs(120);
/// Most refused `POST /api/invoke` bodies read to their end at once.
pub(crate) const MAX_DRAINS: usize = 4;

#[derive(Clone)]
pub(crate) struct AppState {
    pub gw: Arc<Gateway>,
    pub session: zenoh::Session,
    /// The sessions of the `list` and `subscribe` streams ([`crate::pool`]); one-shot
    /// requests stay on `session`.
    pub streams: Arc<crate::pool::Pool>,
    /// Flips to `true` on shutdown; open sockets close themselves.
    pub stop: watch::Receiver<bool>,
}

pub(crate) async fn serve(
    gw: Arc<Gateway>,
    session: zenoh::Session,
    opener: Option<crate::pool::SessionOpener>,
    shutdown: impl Future + Send,
) -> crate::Result<()> {
    let streams = crate::pool::Pool::new(session.clone(), opener);
    let r = serve_on(gw, session, streams.clone(), shutdown).await;
    // the sessions of this serve's runtime: a rebuild serves again on a new one
    streams.close().await;
    r
}

async fn serve_on(
    gw: Arc<Gateway>,
    session: zenoh::Session,
    streams: Arc<crate::pool::Pool>,
    shutdown: impl Future + Send,
) -> crate::Result<()> {
    // the files again (a router rebuild serves again): a renewed pair is served from now
    // on; one that cannot be read or is torn leaves the certificate in force. Read off the
    // runtime's threads: a slow card must not hold them (issue #215)
    if let Some((cert, key)) = gw.cfg.tls.clone() {
        let g = gw.clone();
        let job = tokio::task::spawn_blocking(move || {
            let read = |p: &std::path::Path| {
                std::fs::read(p).map_err(|e| Error::Config(format!("tls {}: {e}", p.display())))
            };
            let pair = read(&cert).and_then(|c| Ok((c, read(&key)?)));
            pair.and_then(|(c, k)| g.reload_tls(c, k))
        });
        match job.await {
            Ok(Ok(())) => {}
            Ok(Err(e)) => {
                warn!(error = %e, "gateway: the TLS files are not served; the certificate in force stays");
            }
            Err(e) => {
                warn!(error = %e, "gateway: the TLS files task ended; the certificate in force stays");
            }
        }
    }
    // the gateway's own: a reload (`Gateway::reload_tls`) reaches every serve after it
    let tls = gw.tls.clone();
    let listener = std::net::TcpListener::bind(gw.cfg.listen)?;
    listener.set_nonblocking(true)?;
    let addr = listener.local_addr()?;
    // both or none: a gateway that serves without the tunnel it was told to would look well
    let tunnel = match &gw.cfg.tunnel {
        Some(t) => {
            let l = std::net::TcpListener::bind(t.listen)
                .map_err(|e| Error::Config(format!("tunnel: listen {}: {e}", t.listen)))?;
            l.set_nonblocking(true)?;
            Some((l.local_addr()?, l, t.access.is_some()))
        }
        None => None,
    };
    let (stop_tx, stop) = watch::channel(false);
    // this session's view of the overlays; a rebuild serves again
    let _follow = AbortOnDrop(tokio::spawn(crate::overlay::follow(
        session.clone(),
        gw.cfg.site.clone(),
        gw.sites.clone(),
    )));
    // company sign-in's periodic work (ADR 0060 §3.5): re-checks, ends of roles by hand
    let _recheck = AbortOnDrop(tokio::spawn({
        let gw = gw.clone();
        async move {
            let mut tick = tokio::time::interval(Duration::from_secs(60));
            tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            loop {
                tick.tick().await;
                gw.recheck_company().await;
            }
        }
    }));
    // the counts of identical refusals whose window ended (ADR 0062)
    let _refusals = AbortOnDrop(tokio::spawn({
        let gw = gw.clone();
        async move {
            let mut tick = tokio::time::interval(crate::refusals::SWEEP);
            tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            loop {
                tick.tick().await;
                gw.flush_due_refusals();
            }
        }
    }));
    let app = router(AppState {
        gw: gw.clone(),
        session,
        streams,
        stop,
    });
    let handle = axum_server::Handle::new();
    // the same routes, each request marked before `identify` looks at it
    let _tunnel = match tunnel {
        Some((at, listener, access)) => {
            let app = app.clone().layer(Extension(OnTunnel));
            let served = axum_server::from_tcp(listener)?.handle(handle.clone());
            gw.tunnel_addr.send_replace(Some(at));
            info!(addr = %at, access, "gateway: listening for the tunnel");
            if !access {
                warn!("gateway: the tunnel takes requests without Cloudflare Access: anyone on the internet reaches the log-in");
            }
            Some(AbortOnDrop(tokio::spawn(async move {
                let app = app.into_make_service_with_connect_info::<SocketAddr>();
                if let Err(e) = served.serve(app).await {
                    tracing::error!(error = %e, "gateway: the tunnel's listener ended");
                }
            })))
        }
        None => None,
    };
    let app = app.into_make_service_with_connect_info::<SocketAddr>();
    let server = {
        let handle = handle.clone();
        async move {
            match tls {
                Some(cfg) => {
                    axum_server::from_tcp_rustls(listener, cfg)?
                        .handle(handle)
                        .serve(app)
                        .await
                }
                None => {
                    axum_server::from_tcp(listener)?
                        .handle(handle)
                        .serve(app)
                        .await
                }
            }
        }
    };
    gw.addr.send_replace(Some(addr));
    info!(%addr, tls = gw.cfg.tls.is_some(), "gateway: listening");
    let mut server = std::pin::pin!(server);
    tokio::select! {
        r = &mut server => {
            gw.flush_refusals();
            return r.map_err(Into::into);
        }
        _ = shutdown => {}
    }
    let _ = stop_tx.send(true);
    handle.graceful_shutdown(Some(Duration::from_secs(5)));
    let r = server.await;
    // after the last request: every count of an open refusal window is written
    gw.flush_refusals();
    r.map_err(Into::into)
}

struct AbortOnDrop(tokio::task::JoinHandle<()>);

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// The server's TLS settings for a certificate chain and its key (PEM): rustls with the
/// ring provider, HTTP/1.1. The one builder of the gateway's TLS, at open and at a reload.
pub(crate) fn tls_config(cert: &[u8], key: &[u8]) -> crate::Result<rustls::ServerConfig> {
    use rustls_pki_types::pem::PemObject;
    use rustls_pki_types::{CertificateDer, PrivateKeyDer};
    use wyrm_net::tls::pem_why;
    let bad = |what: &str, e: &dyn std::fmt::Display| Error::Config(format!("tls {what}: {e}"));
    let certs = CertificateDer::pem_slice_iter(cert)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| bad("certificate", &pem_why(&e)))?;
    if certs.is_empty() {
        return Err(bad("certificate", &"no certificate in the PEM"));
    }
    let key = PrivateKeyDer::from_pem_slice(key).map_err(|e| bad("key", &pem_why(&e)))?;
    let provider = Arc::new(wyrm_core::tls::provider());
    let mut c = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| bad("protocols", &e))?
        .with_no_client_auth()
        .with_single_cert(certs, key)
        .map_err(|e| bad("certificate", &e))?;
    c.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(c)
}

fn router(st: AppState) -> Router {
    let r: Router<AppState> = Router::new()
        .route("/api/info", get(info))
        .merge(crate::session::api::routes())
        .merge(crate::setup::routes())
        .merge(crate::devices::api::routes())
        .merge(crate::users::api::routes())
        .merge(crate::signin::api::routes())
        .merge(crate::viewers::routes())
        .merge(crate::cut::routes())
        .route("/api/ws", get(crate::ws::upgrade))
        // The body is read in the handler after the checks, with its own limit.
        .route("/api/invoke", post(invoke))
        .merge(crate::oauth::routes())
        .layer(DefaultBodyLimit::max(MAX_BODY));
    #[cfg(feature = "mcp")]
    let r = match crate::mcp::router(st.clone()) {
        Some(m) => r.merge(m),
        None => r,
    };
    r.layer(axum::middleware::from_fn_with_state(
        st.clone(),
        crate::client::identify,
    ))
    .with_state(st)
}

/// Error body: `{status: <spec-04 code>, message, code?, …}`; `code` names a refusal a
/// client acts on (ADR 0050: `device_removed`, `confirm_required`, …).
#[derive(Debug)]
pub(crate) struct ApiError {
    http: StatusCode,
    status: Status,
    message: String,
    pub(crate) extra: Vec<(&'static str, Value)>,
}

impl ApiError {
    pub(crate) fn new(http: StatusCode, status: Status, message: impl Into<String>) -> Self {
        Self {
            http,
            status,
            message: message.into(),
            extra: Vec::new(),
        }
    }

    pub fn unauthenticated() -> Self {
        Self::new(
            StatusCode::UNAUTHORIZED,
            Status::PermissionDenied,
            "not authenticated",
        )
    }

    /// A valid session that is not a person's own login ([`Principal::is_person`]): no
    /// WebSocket for it (ADR 0049).
    pub(crate) fn not_a_person() -> Self {
        let mut e = Self::new(
            StatusCode::FORBIDDEN,
            Status::PermissionDenied,
            "this session is not a person's login: log in with the password or a device",
        );
        e.extra.push(("code", Value::from("person_required")));
        e
    }

    pub(crate) fn forbidden() -> Self {
        Self::new(
            StatusCode::FORBIDDEN,
            Status::PermissionDenied,
            "permission denied",
        )
    }

    pub(crate) fn bad(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, Status::InvalidParameter, message)
    }

    /// A refusal a client acts on by its `code`.
    pub(crate) fn coded(
        http: StatusCode,
        status: Status,
        code: &'static str,
        message: &str,
    ) -> Self {
        let mut e = Self::new(http, status, message);
        e.extra.push(("code", Value::from(code)));
        e
    }
}

impl From<Error> for ApiError {
    fn from(e: Error) -> Self {
        match e {
            Error::Rejected(m) => Self::bad(m),
            Error::NotFound(m) => Self::new(StatusCode::NOT_FOUND, Status::NotFound, m),
            Error::Conflict(code) => {
                let mut e = Self::new(StatusCode::CONFLICT, Status::InvalidParameter, code);
                e.extra.push(("code", Value::from(code)));
                e
            }
            Error::State(wyrm_state::StateError::Rejected(m)) if m.starts_with("no user") => {
                Self::new(StatusCode::NOT_FOUND, Status::NotFound, m)
            }
            Error::State(wyrm_state::StateError::Rejected(m)) => Self::bad(m),
            e => {
                warn!(error = %e, "gateway: request failed");
                Self::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Status::InternalError,
                    "internal error",
                )
            }
        }
    }
}

impl From<Refused> for ApiError {
    fn from(r: Refused) -> Self {
        let coded = |code: &'static str, message: &str| {
            let mut e = Self::new(StatusCode::FORBIDDEN, Status::PermissionDenied, message);
            e.extra.push(("code", Value::from(code)));
            e
        };
        match r {
            Refused::Bare => Self::new(
                StatusCode::UNAUTHORIZED,
                Status::PermissionDenied,
                "device not accepted",
            ),
            Refused::Code(c) => coded(
                c,
                match c {
                    "device_removed" => "this device was removed",
                    "password_changed" => "the password changed: log in with it",
                    "password_due" => "log in with the password: it is due on this device",
                    "devices_off" => "device keys are off on this gateway",
                    "password_required" => "log in with the password first",
                    "too_many_devices" => "this user has as many devices as the gateway allows",
                    "bad_password" => "wrong password",
                    "origin_not_allowed" => {
                        "device keys work only at the gateway's own address: a name of its \
                         certificate on its own port, or one of gateway.devices.origins"
                    }
                    _ => "refused",
                },
            ),
            Refused::ConfirmRequired { nonce, request } => {
                let mut e = coded("confirm_required", "confirm this request");
                if let Some(n) = nonce {
                    e.extra.push(("nonce", Value::Bytes(n)));
                }
                e.extra.push(("request", Value::Bytes(request.to_vec())));
                e
            }
            Refused::RateLimited => Self::new(
                StatusCode::TOO_MANY_REQUESTS,
                Status::RateLimited,
                "too many requests",
            ),
            Refused::Busy => Self::new(StatusCode::SERVICE_UNAVAILABLE, Status::Busy, "busy"),
            Refused::Bad(m) => Self::bad(m),
            Refused::NotFound => {
                Self::new(StatusCode::NOT_FOUND, Status::NotFound, "no such device")
            }
        }
    }
}

impl From<LoginError> for ApiError {
    fn from(e: LoginError) -> Self {
        match e {
            LoginError::Invalid => Self::new(
                StatusCode::UNAUTHORIZED,
                Status::PermissionDenied,
                "invalid credentials",
            ),
            LoginError::RateLimited => Self::new(
                StatusCode::TOO_MANY_REQUESTS,
                Status::RateLimited,
                "too many failed logins",
            ),
            LoginError::Unavailable => Self::new(
                StatusCode::SERVICE_UNAVAILABLE,
                Status::Busy,
                "the gateway cannot start a session now: try again",
            ),
            LoginError::LocalNotAllowed => Self::coded(
                StatusCode::FORBIDDEN,
                Status::PermissionDenied,
                "local_not_allowed",
                "local accounts are for administrators on this gateway",
            ),
            LoginError::DirectoryUnreachable { label, timeout_s } => {
                let mut e = Self::coded(
                    StatusCode::SERVICE_UNAVAILABLE,
                    Status::Busy,
                    "directory_unreachable",
                    "the directory did not answer: nothing was checked",
                );
                e.extra.push(("label", Value::Str(label)));
                e.extra.push(("timeout_s", Value::UInt(timeout_s.into())));
                e
            }
            LoginError::IdpUnreachable { label } => {
                let mut e = Self::coded(
                    StatusCode::SERVICE_UNAVAILABLE,
                    Status::Busy,
                    "idp_unreachable",
                    "the identity provider did not answer",
                );
                e.extra.push(("label", Value::Str(label)));
                e
            }
            LoginError::AccountDisabled => Self::coded(
                StatusCode::FORBIDDEN,
                Status::PermissionDenied,
                "account_disabled",
                "this account is disabled on this gateway",
            ),
            LoginError::NameClash(name) => {
                let mut e = Self::coded(
                    StatusCode::CONFLICT,
                    Status::PermissionDenied,
                    "name_clash",
                    "the name belongs to another account on this gateway",
                );
                e.extra.push(("name", Value::Str(name)));
                e
            }
            LoginError::NoMethod => Self::new(
                StatusCode::NOT_FOUND,
                Status::NotFound,
                "no such sign-in method",
            ),
            LoginError::SsoCancelled(error) => {
                let mut e = Self::coded(
                    StatusCode::FORBIDDEN,
                    Status::PermissionDenied,
                    "sso_cancelled",
                    "the sign-in was not completed",
                );
                e.extra.push(("error", Value::Str(error)));
                e
            }
            LoginError::SsoRefused(why) => {
                let mut e = Self::coded(
                    StatusCode::FORBIDDEN,
                    Status::PermissionDenied,
                    "sso_refused",
                    "the company sign-in was not accepted",
                );
                e.extra.push(("detail", Value::Str(why)));
                e
            }
        }
    }
}

/// The hashing permits are closed: the gateway stops.
impl From<tokio::sync::AcquireError> for ApiError {
    fn from(_closed: tokio::sync::AcquireError) -> Self {
        Self::new(StatusCode::SERVICE_UNAVAILABLE, Status::Busy, "stopping")
    }
}

/// A blocking task that panicked or was cancelled: `500` in every handler (issue #215),
/// never a `400` that would blame the request.
impl From<tokio::task::JoinError> for ApiError {
    fn from(e: tokio::task::JoinError) -> Self {
        warn!(error = %e, "gateway: request task failed");
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            Status::InternalError,
            "internal error",
        )
    }
}

impl From<SetupRefused> for ApiError {
    fn from(r: SetupRefused) -> Self {
        match r {
            SetupRefused::Login(e) => e.into(),
            SetupRefused::Setup(e) => e.into(),
        }
    }
}

impl From<SetupError> for ApiError {
    fn from(e: SetupError) -> Self {
        let coded = |http, status, code: &'static str, message: &str| {
            let mut e = Self::new(http, status, message);
            e.extra.push(("code", Value::from(code)));
            e
        };
        match e {
            SetupError::NoSetup => coded(
                StatusCode::CONFLICT,
                Status::NotFound,
                "no_setup",
                "no setup is pending",
            ),
            SetupError::WrongCode => coded(
                StatusCode::FORBIDDEN,
                Status::PermissionDenied,
                "setup_code_wrong",
                "wrong setup code",
            ),
            SetupError::Rejected(m) => Self::bad(m),
            SetupError::Store(e) => e.into(),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let mut m = BTreeMap::from([
            ("status".to_owned(), Value::UInt(self.status.code().into())),
            ("message".to_owned(), Value::Str(self.message)),
        ]);
        for (k, v) in self.extra {
            m.insert(k.to_owned(), v);
        }
        cbor(self.http, &Value::Map(m))
    }
}

pub(crate) fn cbor(http: StatusCode, v: &Value) -> Response {
    match wyrm_core::codec::to_vec(v) {
        Ok(b) => (http, [(CONTENT_TYPE, "application/cbor")], b).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

pub(crate) fn map<const N: usize>(fields: [(&str, Value); N]) -> Value {
    Value::Map(fields.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}

pub(crate) fn ok() -> Response {
    cbor(StatusCode::OK, &map([("ok", Value::Bool(true))]))
}

pub(crate) type ApiResult = Result<Response, ApiError>;

pub(crate) fn body_map(body: &[u8]) -> Result<BTreeMap<String, Value>, ApiError> {
    match wyrm_core::codec::from_slice::<Value>(body) {
        Ok(Value::Map(m)) => Ok(m),
        Ok(_) => Err(ApiError::bad("body must be a CBOR map")),
        Err(e) => Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            Status::InvalidMessage,
            format!("body: {e}"),
        )),
    }
}

/// The field `k` of a body as a `T`, by the one decoder of its type
/// ([`ArgValue`]); absent and `null` are `None`. A value of another type is
/// refused as `<k>: <wants>`.
pub(crate) fn field<T: ArgValue>(
    m: &mut BTreeMap<String, Value>,
    k: &str,
    wants: &str,
) -> Result<Option<T>, ApiError> {
    // as `wyrm_core::decode::Record::any`: a `null` that is there is no value
    let Some(v) = m.remove(k).filter(|v| !matches!(v, Value::Null)) else {
        return Ok(None);
    };
    // `wants` names the type for the caller; the decoder's fault only repeats it
    match wyrm_core::decode::item::<T>(k, v) {
        Ok(t) => Ok(Some(t)),
        Err(_other_type) => Err(ApiError::bad(format!("{k}: {wants}"))),
    }
}

/// As [`field`], and a field that is absent or `null` is refused too.
pub(crate) fn required<T: ArgValue>(
    m: &mut BTreeMap<String, Value>,
    k: &str,
    wants: &str,
) -> Result<T, ApiError> {
    field(m, k, wants)?.ok_or_else(|| ApiError::bad(format!("{k}: {wants}")))
}

pub(crate) fn text(m: &mut BTreeMap<String, Value>, k: &str) -> Result<String, ApiError> {
    required(m, k, "text required")
}

pub(crate) fn opt_text(
    m: &mut BTreeMap<String, Value>,
    k: &str,
) -> Result<Option<String>, ApiError> {
    field(m, k, "text required")
}

/// The request a step-up names, for HTTP: `{method, path, body}` with the body as its
/// CBOR value, so the hash leaves its secret fields out (a new password).
pub(crate) fn http_request(method: &str, path: &str, body: &[u8]) -> Value {
    let body = wyrm_core::codec::from_slice::<Value>(body).unwrap_or(Value::Null);
    map([
        ("method", Value::from(method)),
        ("path", Value::from(path)),
        ("body", body),
    ])
}

/// Refuse a `config`-level change of a session that is not confirmed (`step_up: config`).
pub(crate) fn step_up(gw: &Gateway, p: &Principal, request: Value) -> Result<(), ApiError> {
    gw.step_up(p, &request).map_err(|r| {
        gw.audit(AuditEvent::Denied {
            user: p.name.clone(),
            op: crate::DeniedFor::ConfirmRequired,
            key: String::new(),
            repeats: 0,
        });
        ApiError::from(r)
    })
}

pub(crate) fn bearer(h: &HeaderMap) -> Option<String> {
    let v = h.get(AUTHORIZATION)?.to_str().ok()?;
    v.strip_prefix("Bearer ").map(|t| t.trim().to_owned())
}

wyrm_core::name_enum! {
    /// What a session without a role may call.
    enum NoRolePath as "path open without a role" without codec {
        Me => "/api/me",
        SignOut => "/api/me/sign-out",
        AccessRequest => "/api/access-request",
    }
}

/// Refuse `no_role`: a company account signed in with no role (ADR 0060 §3.3).
pub(crate) fn has_role(gw: &Gateway, p: &Principal) -> Result<(), ApiError> {
    if p.roles.is_empty() && gw.user(&p.name).is_some_and(|u| u.company.is_some()) {
        return Err(ApiError::coded(
            StatusCode::FORBIDDEN,
            Status::PermissionDenied,
            "no_role",
            "this account has no role yet: ask for access",
        ));
    }
    Ok(())
}

/// An authenticated request.
pub(crate) struct Auth(pub(crate) Principal);

impl FromRequestParts<AppState> for Auth {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, st: &AppState) -> Result<Self, ApiError> {
        let path = parts.uri.path();
        let p = bearer(&parts.headers)
            .and_then(|t| match CutPath::from_name(path) {
                Some(_) => st.gw.authenticate_any(&t),
                None => st.gw.authenticate(&t),
            })
            .ok_or_else(ApiError::unauthenticated)?;
        // a company account signed in with no role can only ask for access and look at
        // itself (ADR 0060 §3.3)
        if NoRolePath::from_name(path).is_none() {
            has_role(&st.gw, &p)?;
        }
        Ok(Auth(p))
    }
}

/// An authenticated request by a user who may manage users.
pub(crate) struct Admin(pub(crate) Principal);

impl FromRequestParts<AppState> for Admin {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, st: &AppState) -> Result<Self, ApiError> {
        let Auth(p) = Auth::from_request_parts(parts, st).await?;
        if st.gw.is_admin(&p) {
            Ok(Admin(p))
        } else {
            Err(ApiError::forbidden())
        }
    }
}

#[derive(serde::Deserialize)]
pub(crate) struct InvokeQuery {
    key: String,
    action: String,
}

/// Most CBOR data items in a `POST /api/invoke` body: its size is for file
/// contents (one byte string each), not for a tree that decodes to many
/// times its size.
const MAX_ARG_ITEMS: usize = 10_000;

/// Data items of `b`, refused past `max`, without building a value.
fn cbor_items(b: &[u8], max: usize) -> Result<usize, ApiError> {
    let mut d = minicbor::Decoder::new(b);
    let mut n = 0;
    for t in d.tokens() {
        t.map_err(|e| {
            ApiError::new(
                StatusCode::BAD_REQUEST,
                Status::InvalidMessage,
                format!("args: {e}"),
            )
        })?;
        n += 1;
        if n > max {
            return Err(ApiError::bad(format!("args: more than {max} items")));
        }
    }
    Ok(n)
}

fn client_failure(e: wyrm_client::ClientError) -> ApiError {
    let status = match e.status {
        wyrm_core::status::StatusCode::Known(s) => s,
        _ => Status::InternalError,
    };
    ApiError::new(StatusCode::BAD_GATEWAY, status, e.message)
}

/// `POST /api/invoke?key=<node>&action=<a>`, body = the CBOR `args` map: one
/// invoke of an action with an `editor: file` parameter (a file or a part of
/// one) whose arguments are too large for a WebSocket frame (ADR 0011, ADR
/// 0028). Before the body is read: its declared length, the key, the file
/// parameter (from the node's `~meta`) and the user's grant at the action's
/// level ([`check_invoke`]); a refusal reaches the client ([`refuse`]). Then
/// at most [`MAX_ARG_ITEMS`] items are decoded; two such calls run at a time.
/// Replies `{result}` with the last value.
async fn invoke(
    State(st): State<AppState>,
    Auth(p): Auth,
    Query(q): Query<InvokeQuery>,
    headers: HeaderMap,
    body: axum::body::Body,
) -> ApiResult {
    let too_large = || {
        ApiError::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            Status::InvalidParameter,
            format!("body over {} MiB", MAX_INVOKE_BODY >> 20),
        )
    };
    let len = headers
        .get(axum::http::header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok()?.parse::<u64>().ok());
    if len.is_some_and(|n| n > MAX_INVOKE_BODY as u64) {
        // not read: the client learns it only if it waits before sending
        return Err(too_large());
    }
    let waits = headers
        .get(axum::http::header::EXPECT)
        .is_some_and(|v| v.as_bytes().eq_ignore_ascii_case(b"100-continue"));
    let c = match check_invoke(&st, &p, &q).await {
        Ok(c) => c,
        Err(e) => return refuse(&st, body, waits, e).await,
    };
    let busy = |why: &str| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, Status::Busy, why);
    // One upload per user, two in all.
    let Some(slot) = st.gw.upload_slot(&p.name) else {
        let e = busy("an upload of this user is in progress");
        return refuse(&st, body, waits, e).await;
    };
    let Ok(_permit) = st.gw.bulk.try_acquire() else {
        drop(slot); // a refused body holds no slot
        return refuse(&st, body, waits, busy("too many uploads at once")).await;
    };
    let bytes = tokio::time::timeout(BODY_TIMEOUT, axum::body::to_bytes(body, MAX_INVOKE_BODY))
        .await
        .map_err(|_| {
            ApiError::new(
                StatusCode::REQUEST_TIMEOUT,
                Status::Timeout,
                format!("body not received in {} s", BODY_TIMEOUT.as_secs()),
            )
        })?
        .map_err(|_| too_large())?;
    cbor_items(&bytes, MAX_ARG_ITEMS)?;
    let args = match wyrm_core::codec::from_slice::<Value>(&bytes) {
        Ok(v @ Value::Map(_)) => v,
        Ok(_) => return Err(ApiError::bad("args: a CBOR map")),
        Err(e) => {
            return Err(ApiError::new(
                StatusCode::BAD_REQUEST,
                Status::InvalidMessage,
                format!("args: {e}"),
            ))
        }
    };
    let mut s = c
        .invoke(&q.key, &q.action, args)
        .await
        .map_err(client_failure)?;
    let mut last = None;
    while let Some(item) = futures_util::StreamExt::next(&mut s).await {
        match item {
            Ok(Some(v)) => last = Some(v),
            Ok(None) => {}
            Err(e) => return Err(client_failure(e)),
        }
    }
    Ok(cbor(
        StatusCode::OK,
        &map([("result", last.unwrap_or(Value::Null))]),
    ))
}

/// Answer a refused `POST /api/invoke` with `e` after its body is read and
/// dropped: a client that writes the whole body before it reads the answer
/// (Dart's `HttpClient`) would otherwise get a reset (a broken pipe), not the
/// refusal. Up to [`MAX_INVOKE_BODY`] within [`BODY_TIMEOUT`], one chunk in
/// memory at a time, at most [`MAX_DRAINS`] at once; the caller holds neither
/// the user's upload slot nor a bulk permit while it runs. Not read when the
/// client waits for `100 Continue` (it reads the answer first) or when all
/// drains are in use (cut off, as before).
async fn refuse(st: &AppState, body: axum::body::Body, waits: bool, e: ApiError) -> ApiResult {
    use futures_util::StreamExt;
    if waits {
        return Err(e);
    }
    let Ok(_drain) = st.gw.drains.try_acquire() else {
        return Err(e);
    };
    let mut s = body.into_data_stream();
    let mut n = 0usize;
    let _ = tokio::time::timeout(BODY_TIMEOUT, async {
        while let Some(Ok(chunk)) = s.next().await {
            n += chunk.len();
            if n > MAX_INVOKE_BODY {
                break;
            }
        }
    })
    .await;
    Err(e)
}

/// The checks of [`invoke`] before its body is read; returns the client
/// with the user's tokens.
async fn check_invoke(
    st: &AppState,
    p: &Principal,
    q: &InvokeQuery,
) -> Result<wyrm_client::WyrmClient, ApiError> {
    let gw = &st.gw;
    let (key, action) = (&q.key, &q.action);
    // A downstream site is checked as the own site (ADR 0018).
    crate::ws::check_key(gw.site(), &gw.as_own(key), false)
        .map_err(|e| ApiError::bad(e.to_string()))?;
    wyrm_core::keyspace::validate_segment(action)
        .map_err(|_| ApiError::bad("action: valid segment required"))?;
    let deny = || {
        gw.audit(AuditEvent::Denied {
            user: p.name.clone(),
            op: crate::DeniedFor::Invoke,
            key: key.clone(),
            repeats: 0,
        });
        ApiError::forbidden()
    };
    let act_key = format!("{key}/~act/{action}");
    if p.rights.perm(gw, &act_key) < Perm::Read {
        return Err(deny());
    }
    let c = wyrm_client::WyrmClient::new(st.session.clone())
        .with_tokens(Arc::new(gw.tokens_for(p)))
        .with_timeout(INVOKE_TIMEOUT);
    let meta = c.meta_expanded(key).await.map_err(client_failure)?;
    let Some(am) = meta.actions.as_ref().and_then(|a| a.get(action)) else {
        return Err(ApiError::bad(format!("no action {action} on {key}")));
    };
    if !am
        .params
        .values()
        .any(|p| p.has_editor(wyrm_core::meta::Editor::File))
    {
        // a `string` or `map` argument stays within a frame (ADR 0028 amendment)
        return Err(ApiError::bad(format!(
            "{action} takes no file: invoke it over the WebSocket, with arguments under {} KiB; \
             only a parameter with `editor: file` takes more",
            MAX_FRAME_ARGS >> 10
        )));
    }
    // The action's own level, before 64 MiB arrive (the link checks again).
    let level = am.level.unwrap_or(Perm::Read).max(Perm::Read);
    if p.rights.perm(gw, &act_key) < level {
        return Err(deny());
    }
    // a config action of a session not confirmed (ADR 0050 §1.3)
    if level >= Perm::Config {
        let req = map([
            ("op", Value::from("invoke")),
            ("key", Value::from(key.as_str())),
            ("action", Value::from(action.as_str())),
        ]);
        step_up(gw, p, req)?;
    }
    Ok(c)
}

pub(crate) fn changed(gw: &Gateway, by: &Principal, user: &str, change: &'static str) {
    gw.audit(AuditEvent::UserChanged {
        by: format!("user:{}", by.name),
        user: user.to_owned(),
        change,
    });
}

async fn info(
    State(st): State<AppState>,
    from: ClientAddr,
    on_tunnel: Option<Extension<OnTunnel>>,
) -> ApiResult {
    if !st.gw.info_limit.allowed(from) {
        return Err(Refused::RateLimited.into());
    }
    Ok(cbor(StatusCode::OK, &st.gw.info_for(on_tunnel.is_some())))
}

#[cfg(test)]
mod route_list;

#[cfg(all(test, feature = "mcp"))]
mod limits {
    /// The limits are the Rust client's, so it refuses what the gateway would.
    #[test]
    fn the_client_has_the_same_limits() {
        assert_eq!(super::MAX_INVOKE_BODY, wyrm_gateway_client::MAX_INVOKE_BODY);
        assert_eq!(super::MAX_FRAME_ARGS, wyrm_gateway_client::MAX_FRAME_ARGS);
        assert_eq!(crate::ws::MAX_FRAME, wyrm_gateway_client::MAX_FRAME);
    }
}
