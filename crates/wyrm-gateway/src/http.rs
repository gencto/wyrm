//! HTTP(S) server: routes, CBOR bodies, bearer auth, TLS (rustls + ring).

use crate::client::ClientAddr;
use crate::cut::CutPath;
use crate::devices::{Purpose, Refused};
use crate::tunnel::OnTunnel;
use crate::users::MAX_PASSWORD;
use crate::{AuditEvent, Error, Gateway, LoginError, Principal, SetupError, SetupRefused};
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, FromRequestParts, Path, Query, State};
use axum::http::header::{AUTHORIZATION, CONTENT_TYPE};
use axum::http::request::Parts;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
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
use zeroize::Zeroizing;

/// Largest HTTP body.
const MAX_BODY: usize = 64 * 1024;
/// Largest `POST /api/invoke` body: a link package zip or a WASM component
/// (ADR 0011). WebSocket frames stay at 64 KiB. The same value as the Rust
/// client's, which refuses a larger one before it sends it (tested).
const MAX_INVOKE_BODY: usize = (64 << 20) + (64 << 10);
/// Longest setup code a person may type (26 characters with spaces or `-` between the
/// groups); `setup::code_hash` refuses anything longer too.
const MAX_SETUP_CODE: usize = 128;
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
        .route("/api/login", post(login))
        .route("/api/info", get(info))
        .route("/api/setup", post(setup))
        .route("/api/me", get(me))
        .route("/api/me/sign-out", post(sign_out))
        .route("/api/confirm", post(confirm_password))
        .route("/api/device/challenge", post(device_challenge))
        .route("/api/device/login", post(device_login))
        .route("/api/device/confirm", post(device_confirm))
        .route("/api/devices", get(my_devices).post(add_device))
        .route("/api/devices/{id}", delete(remove_device))
        .route("/api/users", get(list_users).post(add_user))
        .route("/api/users/{name}", delete(remove_user))
        .route("/api/users/{name}/devices", get(user_devices))
        .route("/api/users/{name}/password", post(set_password))
        .route("/api/users/{name}/roles", post(set_roles))
        .route("/api/users/{name}/disabled", post(set_disabled))
        .merge(crate::signin::api::routes())
        .merge(crate::viewers::routes())
        .merge(crate::cut::routes())
        .route("/api/ws-ticket", post(ws_ticket))
        .route("/api/ws", get(crate::ws::upgrade))
        // The body is read in the handler after the checks, with its own limit.
        .route("/api/invoke", post(invoke))
        // OAuth 2.1 of the remote MCP endpoint (ADR 0041); 404 while it is off
        .route(
            "/.well-known/oauth-protected-resource",
            get(crate::oauth::protected_resource),
        )
        .route(
            "/.well-known/oauth-protected-resource/mcp",
            get(crate::oauth::protected_resource),
        )
        .route(
            "/.well-known/oauth-authorization-server",
            get(crate::oauth::authorization_server),
        )
        .route("/oauth/register", post(crate::oauth::register))
        .route(
            "/oauth/authorize",
            get(crate::oauth::authorize_page).post(crate::oauth::authorize_submit),
        )
        .route("/oauth/token", post(crate::oauth::token))
        .route("/oauth/sso/{id}", post(crate::oauth::sso_begin))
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

/// `device`: a device id (32 lower-case hex digits), refused with `400` before any limiter
/// or audit record (security review of PR 86, H1).
fn device_id(m: &mut BTreeMap<String, Value>) -> Result<String, ApiError> {
    let d = text(m, "device")?;
    if !crate::devices::valid_device_id(&d) {
        return Err(ApiError::bad("device: a device id (32 hex digits)"));
    }
    Ok(d)
}

fn bytes(m: &mut BTreeMap<String, Value>, k: &str) -> Result<Vec<u8>, ApiError> {
    required(m, k, "bytes required")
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

fn roles(m: &mut BTreeMap<String, Value>) -> Result<Vec<String>, ApiError> {
    required(m, "roles", "array of text required")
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

async fn login(State(st): State<AppState>, from: ClientAddr, body: Bytes) -> ApiResult {
    let mut m = body_map(&body)?;
    let user = text(&mut m, "user")?;
    let password = Zeroizing::new(text(&mut m, "password")?);
    // the device this login is on (ADR 0050): its `password_due` starts again
    let device = opt_text(&mut m, "device")?;
    if user.len() > 64
        || password.len() > MAX_PASSWORD
        || device.as_ref().is_some_and(|d| d.len() > 64)
    {
        return Err(ApiError::bad("user or password too long"));
    }
    // which check the password goes to (ADR 0060 §4): `local`, an LDAP method's id, or
    // by the name
    let method = opt_text(&mut m, "method")?.filter(|m| m.len() <= 64);
    let who = st
        .gw
        .password_sign_in(&user, password, method.as_deref(), from)
        .await?;
    if let Some(d) = device.as_deref() {
        // the device saw the password: its `password_due` starts again (ADR 0050)
        st.gw.password_seen(&who.name, d)?;
    }
    let (session, exp) = st.gw.mint_session(&who)?;
    Ok(cbor(
        StatusCode::OK,
        &crate::signin::api::session_body(session, exp, &who),
    ))
}

/// `POST /api/setup {code, user, password}` (ADR 0051 §3), no session: the first admin of
/// a new broker from its one-time setup code → `204`. Refused: `409 no_setup`, `403
/// setup_code_wrong`, `400` for a user name or password `add_user` refuses, `429` from the
/// limiter of `/api/login` (the same budget per user and address).
async fn setup(State(st): State<AppState>, from: ClientAddr, body: Bytes) -> ApiResult {
    let mut m = body_map(&body)?;
    let code = Zeroizing::new(text(&mut m, "code")?);
    let user = text(&mut m, "user")?;
    let password = Zeroizing::new(text(&mut m, "password")?);
    if code.len() > MAX_SETUP_CODE || user.len() > 64 || password.len() > MAX_PASSWORD {
        return Err(ApiError::bad("code, user or password too long"));
    }
    // No setup (a broker with users, as most are): answered at once, without a hashing
    // permit, a blocking thread or a file removal. `complete_setup` checks again under
    // its lock for the calls that go on.
    if !st.gw.setup_pending() {
        return Err(SetupError::NoSetup.into());
    }
    // A locked caller never waits for (or holds) a hashing permit.
    st.gw.check_limit(&user, from)?;
    let _permit = st.gw.hashing.acquire().await?;
    let gw = st.gw.clone();
    tokio::task::spawn_blocking(move || gw.setup_from(&code, &user, &password, from)).await??;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn ws_ticket(State(st): State<AppState>, headers: HeaderMap) -> ApiResult {
    let session = bearer(&headers).ok_or_else(ApiError::unauthenticated)?;
    let p = st
        .gw
        .authenticate_any(&session)
        .ok_or_else(ApiError::unauthenticated)?;
    if !p.opens_socket() {
        return Err(ApiError::not_a_person());
    }
    has_role(&st.gw, &p)?;
    let (ticket, exp) = st
        .gw
        .ticket_for(p, &session)
        .ok_or_else(ApiError::unauthenticated)?;
    Ok(cbor(
        StatusCode::OK,
        &map([("ticket", Value::Str(ticket)), ("exp", Value::UInt(exp))]),
    ))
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

async fn me(State(st): State<AppState>, Auth(p): Auth) -> ApiResult {
    let mut doc = me_map(&st.gw, &p);
    // a person's own identity attributes (ADR 0061 §2.6): `GET /api/me` only (they may be
    // read from the directory on the way), never to an MCP token
    if p.is_person() {
        st.gw.my_attrs(&p.name).await.insert_into(&mut doc);
        // the gateway's address from the internet (ADR 0080, amendment 2026-12-27): only
        // somebody it knows learns that the two addresses are one gateway
        if let Some(origin) = st.gw.tunnel_origin() {
            doc.insert("tunnel".to_owned(), Value::Str(origin));
            // what a client compares with the CA it pinned for the main address: a gateway
            // that only passes a session on has another one
            if let Some(ca) = st.gw.presented_ca() {
                let code = crate::devices::ca_fingerprint(ca);
                doc.insert("ca_fp".to_owned(), Value::Str(code));
            }
        }
    }
    Ok(cbor(StatusCode::OK, &Value::Map(doc)))
}

/// The user's own document: `GET /api/me` and each event of the WebSocket `me` stream
/// (ADR 0062). One builder for both, so they never differ; `GET /api/me` adds a person's
/// identity attributes (ADR 0061).
pub(crate) fn me_value(gw: &Gateway, p: &Principal) -> Value {
    Value::Map(me_map(gw, p))
}

/// The fields of [`me_value`].
fn me_map(gw: &Gateway, p: &Principal) -> BTreeMap<String, Value> {
    let told: Vec<(String, Perm)> = if p.rights.cut().is_some() {
        p.rights.cut_grants(gw)
    } else {
        let all = p.rights.role_grants().list.iter();
        all.map(|g| (g.k.clone(), g.p)).collect()
    };
    let grants = told
        .into_iter()
        .map(|(k, p)| map([("k", Value::Str(k)), ("p", Value::from(p.name()))]))
        .collect();
    // A company user also learns where its roles come from (ADR 0060 §3.2): the Welcome
    // names them, and screens limited to company groups read the groups.
    let source: BTreeMap<String, Value> = gw
        .user(&p.name)
        .and_then(|u| {
            u.company
                .as_ref()
                .map(|c| crate::signin::api::role_source(gw, c, &u.roles))
        })
        .unwrap_or_default();
    let mut out = source;
    out.extend([
        ("sub".to_owned(), Value::Str(p.name.clone())),
        (
            "roles".to_owned(),
            Value::Array(p.roles.iter().cloned().map(Value::Str).collect()),
        ),
        ("grants".to_owned(), Value::Array(grants)),
        ("max".to_owned(), Value::from(p.rights.max().name())),
        ("exp".to_owned(), Value::UInt(p.claims.exp)),
        // The site the gateway serves (peer sites: its `upstream` and
        // `downstream` sections).
        ("site".to_owned(), Value::Str(gw.site().to_owned())),
        // what the grants reach per section, by the proxy's own check (ADR 0062)
        ("reach".to_owned(), gw.reach(&p.rights).to_value()),
        // the user management endpoints answer this user
        ("admin".to_owned(), Value::Bool(gw.is_admin(p))),
    ]);
    if let Some(v) = crate::cut::me_field(p) {
        out.insert("viewer".to_owned(), v);
    }
    out
}

async fn list_users(State(st): State<AppState>, _: Admin) -> ApiResult {
    let users = st
        .gw
        .list_users()
        .into_iter()
        .map(|(name, roles, disabled)| {
            let devices = st.gw.active_devices(&name) as u64;
            // where the account comes from: `local`, or a company method (ADR 0060)
            let mut m = crate::signin::api::source_of(&st.gw, &name);
            m.insert("devices".into(), Value::UInt(devices));
            m.insert(
                "roles".into(),
                Value::Array(roles.into_iter().map(Value::Str).collect()),
            );
            m.insert("disabled".into(), Value::Bool(disabled));
            m.insert("name".into(), Value::Str(name));
            Value::Map(m)
        })
        .collect();
    Ok(cbor(StatusCode::OK, &Value::Array(users)))
}

pub(crate) fn changed(gw: &Gateway, by: &Principal, user: &str, change: &'static str) {
    gw.audit(AuditEvent::UserChanged {
        by: format!("user:{}", by.name),
        user: user.to_owned(),
        change,
    });
}

/// Run argon2 work off the async runtime, bounded like logins.
async fn hashing<T: Send + 'static>(
    gw: &Arc<Gateway>,
    f: impl FnOnce(&Gateway) -> crate::Result<T> + Send + 'static,
) -> Result<T, ApiError> {
    let _permit = gw.hashing.acquire().await?;
    let gw = gw.clone();
    tokio::task::spawn_blocking(move || f(&gw))
        .await?
        .map_err(Into::into)
}

async fn add_user(State(st): State<AppState>, Admin(by): Admin, body: Bytes) -> ApiResult {
    step_up(&st.gw, &by, http_request("POST", "/api/users", &body))?;
    let mut m = body_map(&body)?;
    let name = text(&mut m, "name")?;
    let password = Zeroizing::new(text(&mut m, "password")?);
    let roles = roles(&mut m)?;
    let n = name.clone();
    hashing(&st.gw, move |gw| gw.add_user(&n, &password, roles)).await?;
    changed(&st.gw, &by, &name, "add");
    Ok(ok())
}

async fn set_password(
    State(st): State<AppState>,
    Admin(by): Admin,
    Path(name): Path<String>,
    body: Bytes,
) -> ApiResult {
    step_up(
        &st.gw,
        &by,
        http_request("POST", &format!("/api/users/{name}/password"), &body),
    )?;
    let mut m = body_map(&body)?;
    let password = Zeroizing::new(text(&mut m, "password")?);
    let n = name.clone();
    hashing(&st.gw, move |gw| gw.set_password(&n, &password)).await?;
    changed(&st.gw, &by, &name, "password");
    Ok(ok())
}

async fn set_roles(
    State(st): State<AppState>,
    Admin(by): Admin,
    Path(name): Path<String>,
    body: Bytes,
) -> ApiResult {
    step_up(
        &st.gw,
        &by,
        http_request("POST", &format!("/api/users/{name}/roles"), &body),
    )?;
    let roles = roles(&mut body_map(&body)?)?;
    st.gw.set_roles(&name, roles)?;
    changed(&st.gw, &by, &name, "roles");
    Ok(ok())
}

async fn set_disabled(
    State(st): State<AppState>,
    Admin(by): Admin,
    Path(name): Path<String>,
    body: Bytes,
) -> ApiResult {
    step_up(
        &st.gw,
        &by,
        http_request("POST", &format!("/api/users/{name}/disabled"), &body),
    )?;
    let disabled: bool = required(&mut body_map(&body)?, "disabled", "bool required")?;
    st.gw.set_disabled(&name, disabled)?;
    changed(
        &st.gw,
        &by,
        &name,
        if disabled { "disabled" } else { "enabled" },
    );
    Ok(ok())
}

async fn remove_user(
    State(st): State<AppState>,
    Admin(by): Admin,
    Path(name): Path<String>,
) -> ApiResult {
    step_up(
        &st.gw,
        &by,
        http_request("DELETE", &format!("/api/users/{name}"), &[]),
    )?;
    st.gw.remove_user(&name)?;
    changed(&st.gw, &by, &name, "remove");
    Ok(ok())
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

/// `POST /api/me/sign-out`: sign out everywhere (every session, every device key).
/// A session for one project ends itself alone (ADR 0078).
async fn sign_out(State(st): State<AppState>, from: ClientAddr, Auth(p): Auth) -> ApiResult {
    if let Some(c) = p.rights.cut() {
        st.gw.end_cut(&p, c, from);
        return Ok(ok());
    }
    st.gw.end_sessions(&p.name)?;
    changed(&st.gw, &p, &p.name, "sign_out");
    Ok(ok())
}

/// `POST /api/device/challenge {device}` → `{nonce, exp}`; with a bearer session
/// `{purpose: "register" | "confirm"}` instead.
async fn device_challenge(
    State(st): State<AppState>,
    from: ClientAddr,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult {
    let mut m = body_map(&body)?;
    let purpose = match opt_text(&mut m, "purpose")?.as_deref() {
        None | Some("login") => Purpose::Login {
            device: device_id(&mut m)?,
        },
        // a confirm nonce comes with its `confirm_required` refusal, bound to the request
        Some("register") => {
            let p = bearer(&headers)
                .and_then(|t| st.gw.authenticate(&t))
                .ok_or_else(ApiError::unauthenticated)?;
            Purpose::Register {
                user: p.name,
                jti: p.claims.jti,
            }
        }
        Some(_) => return Err(ApiError::bad("purpose: login or register")),
    };
    let (nonce, exp) = st.gw.device_challenge(purpose, from)?;
    Ok(cbor(
        StatusCode::OK,
        &map([
            ("nonce", Value::Bytes(nonce.to_vec())),
            ("exp", Value::UInt(exp)),
        ]),
    ))
}

/// `POST /api/devices {name, platform, alg, public_key, attestation?, origin, nonce,
/// signature}` → `{device}`.
async fn add_device(
    State(st): State<AppState>,
    from: ClientAddr,
    Auth(p): Auth,
    body: Bytes,
) -> ApiResult {
    let mut m = body_map(&body)?;
    let name = text(&mut m, "name")?;
    let platform = text(&mut m, "platform")?;
    let alg = text(&mut m, "alg")?;
    let public_key = bytes(&mut m, "public_key")?;
    let attestation: Option<Vec<u8>> = field(&mut m, "attestation", "bytes")?;
    let origin = text(&mut m, "origin")?;
    let nonce = bytes(&mut m, "nonce")?;
    let signature = bytes(&mut m, "signature")?;
    let id = st.gw.register_device(
        &p,
        &name,
        &platform,
        &alg,
        &public_key,
        attestation,
        &origin,
        &nonce,
        &signature,
        from,
    )?;
    Ok(cbor(StatusCode::OK, &map([("device", Value::Str(id))])))
}

/// `POST /api/device/login {device, origin, nonce, signature, session?}` → `{session, exp}`.
async fn device_login(State(st): State<AppState>, from: ClientAddr, body: Bytes) -> ApiResult {
    let mut m = body_map(&body)?;
    let device = device_id(&mut m)?;
    let origin = text(&mut m, "origin")?;
    let nonce = bytes(&mut m, "nonce")?;
    let signature = bytes(&mut m, "signature")?;
    let keep = opt_text(&mut m, "session")?.map(Zeroizing::new);
    let (session, exp) = st.gw.device_login(
        &device,
        &origin,
        &nonce,
        &signature,
        keep.as_ref().map(|s| s.as_str()),
        from,
    )?;
    Ok(cbor(
        StatusCode::OK,
        &map([("session", Value::Str(session)), ("exp", Value::UInt(exp))]),
    ))
}

/// `POST /api/device/confirm {device, origin, nonce, request, signature}`.
async fn device_confirm(
    State(st): State<AppState>,
    from: ClientAddr,
    Auth(p): Auth,
    body: Bytes,
) -> ApiResult {
    let mut m = body_map(&body)?;
    let device = device_id(&mut m)?;
    let origin = text(&mut m, "origin")?;
    let nonce = bytes(&mut m, "nonce")?;
    let request = bytes(&mut m, "request")?;
    let signature = bytes(&mut m, "signature")?;
    st.gw
        .confirm_device(&p, &device, &origin, &nonce, &request, &signature, from)?;
    Ok(ok())
}

/// `POST /api/confirm {password}`.
async fn confirm_password(
    State(st): State<AppState>,
    from: ClientAddr,
    Auth(p): Auth,
    body: Bytes,
) -> ApiResult {
    let password = Zeroizing::new(text(&mut body_map(&body)?, "password")?);
    if password.len() > MAX_PASSWORD {
        return Err(ApiError::bad("password too long"));
    }
    st.gw.confirm_password_any(&p, password, from).await?;
    Ok(ok())
}

async fn my_devices(State(st): State<AppState>, Auth(p): Auth) -> ApiResult {
    let rows = st.gw.devices_of(&p.name, p.claims.dev.as_deref());
    Ok(cbor(StatusCode::OK, &Value::Array(rows)))
}

async fn user_devices(State(st): State<AppState>, _: Admin, Path(name): Path<String>) -> ApiResult {
    if st.gw.user(&name).is_none() {
        return Err(ApiError::new(
            StatusCode::NOT_FOUND,
            Status::NotFound,
            format!("no user {name}"),
        ));
    }
    Ok(cbor(
        StatusCode::OK,
        &Value::Array(st.gw.devices_of(&name, None)),
    ))
}

/// `DELETE /api/devices/{id}`: its owner turns it off; an admin removes another user's
/// device (a `config` change: the step-up applies).
async fn remove_device(
    State(st): State<AppState>,
    Auth(p): Auth,
    Path(id): Path<String>,
) -> ApiResult {
    let theirs = st
        .gw
        .devices_owner(&id)
        .is_some_and(|owner| owner != p.name);
    if theirs && st.gw.is_admin(&p) {
        step_up(
            &st.gw,
            &p,
            http_request("DELETE", &format!("/api/devices/{id}"), &[]),
        )?;
    }
    st.gw.remove_device(&p, &id)?;
    Ok(ok())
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
