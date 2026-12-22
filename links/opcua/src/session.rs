//! One OPC UA session per client connection (the driver's `Transport::Client`): open with
//! the configured security and identity, batched Read, Write with the
//! server's data type, Browse and GetEndpoints.
//!
//! The library's own reconnect is off (`session_retry_limit(0)`): when the
//! connection is lost, the session's event loop ends and every later call
//! answers `Transport`, so the framework reopens with its own backoff and a
//! new session reads the namespace array again. Secure channel renewals
//! happen inside the event loop and never end it.

use crate::conv::{self, NodeRef};
use crate::pki::{self, Trust};
use crate::{Client as Conn, Dev, Identity, Mode, Point, Policy};
use futures_util::StreamExt;
use opcua::client::{
    Client, ClientBuilder, IdentityToken, MonitoredItem, Session, SessionPollResult,
    SubscriptionActivity, SubscriptionCallbacks,
};
use opcua::crypto::{CertificateValidationContext, PrivateKey, SecurityPolicy, X509};
use opcua::types::{
    AttributeId, BrowseDescription, BrowseDirection, BrowseResultMaskFlags, DataChangeFilter,
    DataChangeTrigger, DataValue, EndpointDescription, ExtensionObject, MessageSecurityMode,
    MonitoredItemCreateRequest, MonitoringMode, MonitoringParameters, NamespaceMap, NodeClass,
    NodeId, ReadValueId, ReferenceTypeId, StatusChangeNotification, StatusCode, SubStatusCode,
    TimestampsToReturn, UserTokenType, VariableId, Variant, VariantScalarTypeId, WriteValue,
};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::net::IpAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::{oneshot, watch};
use tokio::task::JoinHandle;
use tracing::{debug, warn};
use wyrm_core::{Status, Value};
use wyrm_link_sdk::driver::{DriverError, Outcome, PointId};
use wyrm_link_sdk::LinkError;

/// The server's `MaxNodesPerRead` by endpoint ([`endpoint_key`]), as the
/// last open read it, for [`crate::OpcuaDriver::poll_timeout`] (which gets
/// no transport).
static LIMITS: Mutex<BTreeMap<String, usize>> = Mutex::new(BTreeMap::new());

/// The server limit last read at `url` (0: none known or no limit).
pub fn server_limit(url: &str) -> usize {
    LIMITS
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get(&endpoint_key(url))
        .copied()
        .unwrap_or(0)
}

fn set_server_limit(url: &str, n: usize) {
    LIMITS
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .insert(endpoint_key(url), n);
}

/// The open session of one connection.
pub struct ClientSession {
    client: Client,
    session: Arc<Session>,
    /// The event loop task; aborted on drop.
    task: Option<JoinHandle<()>>,
    /// `Some(code)` once the event loop ended (connection lost).
    dead: watch::Receiver<Option<StatusCode>>,
    nss: NamespaceMap,
    /// The server's MaxNodesPerRead (0: no limit given).
    max_read: usize,
    url: String,
    request_timeout: Duration,
    /// Write target types by node: (type, array).
    types: HashMap<NodeId, (VariantScalarTypeId, bool)>,
    outcomes: Vec<Outcome>,
    note: Option<String>,
    /// Subscriptions and monitored items of subscribed devices (ADR 0066).
    subs: Subs,
}

impl Drop for ClientSession {
    fn drop(&mut self) {
        let Some(task) = self.task.take() else {
            return;
        };
        // Close the session politely when the loop still runs, then stop it.
        let alive = self.dead.borrow().is_none();
        match tokio::runtime::Handle::try_current() {
            Ok(rt) if alive => {
                let session = self.session.clone();
                rt.spawn(async move {
                    match tokio::time::timeout(Duration::from_secs(2), session.disconnect()).await {
                        Ok(Ok(())) => {}
                        Ok(Err(e)) => debug!("opc ua: disconnect: {e}"),
                        Err(e) => debug!("opc ua: disconnect: {e}"),
                    }
                    task.abort();
                });
            }
            _ => task.abort(),
        }
    }
}

/// Aborts the event loop task if `open` is dropped half-way (its timeout).
struct AbortOnDrop(Option<JoinHandle<()>>);

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        if let Some(t) = self.0.take() {
            t.abort();
        }
    }
}

/// Why an endpoint URL is refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EndpointError {
    #[error("not a URL: {0}")]
    NotAUrl(url::ParseError),
    #[error("expected opc.tcp://host:port/path")]
    Scheme,
    #[error("no host")]
    NoHost,
    #[error("user info (user@host) is not allowed")]
    UserInfo,
    #[error("a query or fragment is not allowed")]
    QueryOrFragment,
}

/// The user identities that are sent to a server, by the names the errors
/// use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sent {
    Username,
    Certificate,
}

impl std::fmt::Display for Sent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Sent::Username => "username",
            Sent::Certificate => "certificate",
        })
    }
}

/// Why a user identity is not sent on an endpoint.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum IdentityError {
    #[error(
        "identity {identity} to {host} needs security mode sign or sign_and_encrypt (only \
         loopback takes a user identity without one)"
    )]
    NoSecurity { identity: Sent, host: String },
    #[error("the endpoint has no {0} user token")]
    NoToken(Sent),
    #[error(
        "the server's {0} token policy has security policy None: on a sign-only channel the \
         token would travel unprotected; use security mode sign_and_encrypt"
    )]
    PolicyNone(Sent),
    #[error(
        "the server's {identity} token policy {uri} is deprecated or unknown; use security \
         mode sign_and_encrypt"
    )]
    PolicyWeak { identity: Sent, uri: String },
}

/// Parse an endpoint URL with the parser the library connects with
/// (`url::Url`, host from `host_str`), so that the host checked here is the
/// host it connects to. Refused: another scheme than `opc.tcp`, no host,
/// user info (`opc.tcp://127.0.0.1@evil/`), a query or a fragment.
pub fn parse_endpoint(s: &str) -> Result<url::Url, EndpointError> {
    let u = url::Url::parse(s).map_err(EndpointError::NotAUrl)?;
    if u.scheme() != "opc.tcp" {
        return Err(EndpointError::Scheme);
    }
    if u.host_str().is_none_or(str::is_empty) {
        return Err(EndpointError::NoHost);
    }
    if !u.username().is_empty() || u.password().is_some() {
        return Err(EndpointError::UserInfo);
    }
    if u.query().is_some() || u.fragment().is_some() {
        return Err(EndpointError::QueryOrFragment);
    }
    Ok(u)
}

/// The endpoint as one key for the files and limits kept per endpoint:
/// `opc.tcp://<host, lower case>:<port, 4840 when absent><path, / when
/// empty>`, so that `opc.tcp://PLC1:4840` and `opc.tcp://plc1/` are one
/// endpoint. (The URL parser keeps a non-special scheme's host and path as
/// written.) A URL that is not an endpoint is its own key.
pub fn endpoint_key(url: &str) -> String {
    let Ok(u) = parse_endpoint(url) else {
        return url.to_owned();
    };
    let host = u.host_str().unwrap_or_default().to_ascii_lowercase();
    let path = match u.path() {
        "" => "/",
        p => p,
    };
    format!("opc.tcp://{host}:{}{path}", u.port().unwrap_or(4840))
}

/// The host the library connects to (IPv6 without brackets); empty when
/// the URL is not a valid endpoint.
pub fn host_of(url: &str) -> String {
    parse_endpoint(url)
        .ok()
        .and_then(|u| u.host_str().map(|h| h.trim_matches(['[', ']']).to_owned()))
        .unwrap_or_default()
}

/// The endpoint's host is this machine (`localhost`, 127.0.0.0/8, ::1).
pub fn is_loopback(url: &str) -> bool {
    let host = host_of(url);
    host.eq_ignore_ascii_case("localhost") || host.parse::<IpAddr>().is_ok_and(|a| a.is_loopback())
}

/// A user identity leaves this host only over a channel with security. On
/// a channel without it, how a token is protected comes from the endpoint
/// description of GetEndpoints, which arrives before any trusted channel: a
/// man in the middle could name its own certificate and get the password
/// (or a signature with the user's key). Loopback is the exception.
pub fn identity_allowed(identity: Identity, mode: Mode, url: &str) -> Result<(), IdentityError> {
    let identity = match identity {
        Identity::Anonymous => return Ok(()),
        Identity::Username => Sent::Username,
        Identity::Certificate => Sent::Certificate,
    };
    if mode != Mode::None || is_loopback(url) {
        return Ok(());
    }
    Err(IdentityError::NoSecurity {
        identity,
        host: host_of(url),
    })
}

/// How a user identity travels on the chosen endpoint: the token policy
/// the library will use (`find_policy`, the first of that token type) must
/// protect it. On a `sign` channel the channel does not encrypt, so the
/// token policy does: empty means the channel's policy (OPC UA Part 4,
/// 7.41; [`fill_token_policies`] writes it in before this check) and is
/// taken, as are the strong policies; None (a password in clear text, an X.509 token without a
/// signature) and deprecated or unknown policies are refused before
/// ActivateSession. `sign_and_encrypt` and loopback are not limited.
///
/// The token policy comes from GetEndpoints (the library uses that
/// endpoint description and offers no hook between CreateSession and
/// ActivateSession). Whatever a man in the middle writes there, the result
/// is a refusal or a password encrypted with a strong policy to the server
/// certificate that CreateSession checked.
pub fn token_policy_allowed(
    identity: Identity,
    mode: Mode,
    url: &str,
    ep: &EndpointDescription,
) -> Result<(), IdentityError> {
    let (ty, name) = match identity {
        Identity::Anonymous => return Ok(()),
        Identity::Username => (UserTokenType::UserName, Sent::Username),
        Identity::Certificate => (UserTokenType::Certificate, Sent::Certificate),
    };
    let Some(policy) = ep.find_policy(ty) else {
        return Err(IdentityError::NoToken(name));
    };
    if mode != Mode::Sign || is_loopback(url) {
        return Ok(());
    }
    let uri = policy.security_policy_uri.as_ref();
    if uri.is_empty() {
        return Ok(());
    }
    match SecurityPolicy::from_uri(uri) {
        SecurityPolicy::Basic256Sha256
        | SecurityPolicy::Aes128Sha256RsaOaep
        | SecurityPolicy::Aes256Sha256RsaPss => Ok(()),
        SecurityPolicy::None => Err(IdentityError::PolicyNone(name)),
        _ => Err(IdentityError::PolicyWeak {
            identity: name,
            uri: uri.to_owned(),
        }),
    }
}

/// Write the channel's policy into user token policies with an empty
/// security policy URI. Part 4 (7.41) says empty means the channel's
/// policy. async-opcua reads it so since 0.20 (0.19 took None for X.509
/// tokens and sent them without a signature); the link's own check of the
/// token policy reads the URI as written here. A channel without security
/// keeps empty URIs.
pub fn fill_token_policies(ep: &mut EndpointDescription, channel: SecurityPolicy) {
    if channel == SecurityPolicy::None {
        return;
    }
    for t in ep.user_identity_tokens.iter_mut().flatten() {
        if t.security_policy_uri.is_empty() {
            t.security_policy_uri = channel.to_uri().into();
        }
    }
}

fn policy_of(p: Policy) -> SecurityPolicy {
    match p {
        Policy::None => SecurityPolicy::None,
        Policy::Basic256Sha256 => SecurityPolicy::Basic256Sha256,
        Policy::Aes128Sha256RsaOaep => SecurityPolicy::Aes128Sha256RsaOaep,
        Policy::Aes256Sha256RsaPss => SecurityPolicy::Aes256Sha256RsaPss,
    }
}

fn mode_of(m: Mode) -> MessageSecurityMode {
    match m {
        Mode::None => MessageSecurityMode::None,
        Mode::Sign => MessageSecurityMode::Sign,
        Mode::SignAndEncrypt => MessageSecurityMode::SignAndEncrypt,
    }
}

fn transport(e: impl std::fmt::Display) -> DriverError {
    DriverError::Transport(e.to_string())
}

/// A value that does not convert fails its point.
fn point_err(e: conv::ConvError) -> DriverError {
    DriverError::Point(e.to_string())
}

/// Why an open failed, for the connection's `error` leaf. On a secured
/// connection the advice comes from the server's certificate (from
/// GetEndpoints) and this client's trust store, not from file times: a
/// certificate the store does not trust names the server's thumbprint on
/// every attempt; a trusted one that fails a check names both; otherwise
/// the server refused this client, and the advice names the client's.
fn open_error(
    code: StatusCode,
    conn: &Conn,
    prep: Option<&pki::Prepared>,
    server: Option<&X509>,
) -> String {
    let sub = code.sub_code();
    let name = sub.name();
    let mut msg = format!("connect to {}: {name}", conn.p.endpoint);
    let Some(prep) = prep.filter(|_| conn.p.security_policy != Policy::None) else {
        return msg;
    };
    let Some(cert) = server else {
        return msg;
    };
    let server_thumb = cert.thumbprint().as_hex_string();
    tracing::info!(
        endpoint = %conn.p.endpoint,
        server = %server_thumb,
        client = %prep.thumbprint,
        store = %prep.store.display(),
        "opc ua secured open failed: {name}"
    );
    if !prep.accepts(cert) {
        msg.push_str(&format!(
            "; the server certificate (thumbprint {server_thumb}) is not trusted: pin it \
             (server_cert_pem) or set trust_on_first_use"
        ));
    } else if matches!(
        sub,
        SubStatusCode::BadCertificateTimeInvalid
            | SubStatusCode::BadCertificateIssuerTimeInvalid
            | SubStatusCode::BadCertificateHostNameInvalid
            | SubStatusCode::BadCertificateUriInvalid
            | SubStatusCode::BadCertificateInvalid
    ) {
        msg.push_str(&format!(
            "; a certificate check failed: the server certificate (thumbprint \
             {server_thumb}) needs this host name, the server's application URI and a \
             valid date, and so does this client's (thumbprint {}) on the server",
            prep.thumbprint
        ));
    } else {
        msg.push_str(&format!(
            "; if the server does not trust this client yet, trust its application \
             certificate (thumbprint {}) on the server",
            prep.thumbprint
        ));
    }
    msg
}

fn identity(conn: &Conn) -> Result<IdentityToken, DriverError> {
    let p = &conn.p;
    Ok(match p.identity {
        Identity::Anonymous => IdentityToken::Anonymous,
        Identity::Username => IdentityToken::new_user_name(p.username.clone(), p.password.clone()),
        Identity::Certificate => {
            let cert = X509::from_pem(p.user_cert_pem.as_bytes()).map_err(
                |opcua::crypto::X509Error| transport("user_cert_pem: not a PEM certificate"),
            )?;
            // the library's error is a bare name (`PKeyError`), never the key
            let key = PrivateKey::from_pem(p.user_key_pem.as_bytes())
                .map_err(|e| transport(format!("user_key_pem: not a PEM RSA private key ({e})")))?;
            IdentityToken::new_x509(cert, key)
        }
    })
}

impl ClientSession {
    pub async fn open(conn: &Conn) -> Result<ClientSession, DriverError> {
        if conn.tofu_block.is_set() {
            return Err(transport(
                "the first use of this server's certificate could not be kept: the \
                 connection does not open again (it would trust any server). Make the link's \
                 data directory writable, then Edit or Start the connection",
            ));
        }
        let p = &conn.p;
        let policy = policy_of(p.security_policy);
        let mode = mode_of(p.security_mode);
        identity_allowed(p.identity, p.security_mode, &p.endpoint).map_err(transport)?;
        let prep = match (&conn.pki, p.security_policy) {
            (Some(root), _) => {
                let root = root.clone();
                let url = endpoint_key(&p.endpoint);
                let uri = p.application_uri.clone();
                let own = (!p.cert_pem.is_empty()).then(|| (p.cert_pem.clone(), p.key_pem.clone()));
                let pin = p.server_cert_pem.clone();
                let tofu = p.trust_on_first_use;
                // Key generation and file I/O: off the async workers. A cut
                // open lets it finish, and the next open finds the files.
                let prep = tokio::task::spawn_blocking(move || {
                    let trust = if !pin.is_empty() {
                        Trust::Pin(&pin)
                    } else if tofu {
                        Trust::FirstUse
                    } else {
                        Trust::Strict
                    };
                    pki::prepare(
                        &root,
                        &pki::Request {
                            url: &url,
                            application_uri: &uri,
                            own: own.as_ref().map(|(c, k)| (c.as_str(), k.as_str())),
                            trust,
                        },
                    )
                })
                .await
                .map_err(transport)?
                .map_err(transport)?;
                Some(prep)
            }
            (None, Policy::None) => None,
            (None, _) => {
                return Err(transport(
                    "a secured connection needs the link's data_dir for its certificates",
                ))
            }
        };
        let request_timeout = Duration::from_millis(p.request_timeout_ms.into());
        let mut b = ClientBuilder::new()
            .application_name("WYRM OPC UA Client")
            .application_uri(p.application_uri.clone())
            .product_uri("urn:wyrm:opcua")
            .session_name("wyrm")
            .create_sample_keypair(false)
            .verify_server_certs(true)
            .session_retry_limit(0)
            .session_timeout(p.session_timeout_ms)
            .request_timeout(request_timeout)
            .keep_alive_interval(Duration::from_millis(
                (u64::from(p.session_timeout_ms) / 3).clamp(1000, 30_000),
            ));
        match &prep {
            Some(prep) => {
                b = b
                    .pki_dir(prep.store.clone())
                    .certificate_path(prep.cert.clone())
                    .private_key_path(prep.key.clone())
                    .trust_server_certs(prep.trust_unknown);
            }
            None => {
                b = b
                    .pki_dir(pki::plain_store().map_err(transport)?)
                    .trust_server_certs(false);
            }
        }
        // A channel without security checks no certificate. Since 0.20 the
        // library checks the server's before it protects a user token with
        // it on such a channel; `identity_allowed` lets a user identity onto
        // one only to this host, where the certificate is taken as before.
        // A pin or trust on first use still decides.
        if p.security_mode == Mode::None
            && is_loopback(&p.endpoint)
            && p.server_cert_pem.is_empty()
            && !p.trust_on_first_use
        {
            b = b.certificate_validator(
                |_: &X509,
                 _: &CertificateValidationContext<'_>|
                 -> Result<(), opcua::types::Error> { Ok(()) },
            );
        }
        let mut client = b.client().map_err(|e| transport(e.join("; ")))?;
        let id = identity(conn)?;

        // GetEndpoints, then the endpoint of the configured policy and mode,
        // reached at the configured URL (a server behind NAT or a relay
        // advertises an address the client cannot reach).
        let eps = client
            .get_server_endpoints_from_url(p.endpoint.as_str())
            .await
            .map_err(|e| transport(open_error(e.status(), conn, prep.as_ref(), None)))?;
        let mut ep = Client::find_matching_endpoint(&eps, &p.endpoint, policy, mode, None)
            .ok_or_else(|| {
                transport(format!(
                    "the server has no endpoint {} / {mode:?} at {}",
                    policy.to_str(),
                    p.endpoint
                ))
            })?;
        ep.endpoint_url = p.endpoint.as_str().into();
        fill_token_policies(&mut ep, policy);
        token_policy_allowed(p.identity, p.security_mode, &p.endpoint, &ep).map_err(transport)?;
        // The certificate the server will present (CreateSession checks it
        // is the same), for the advice when the open fails.
        let server_cert = X509::from_byte_string(&ep.server_certificate).ok();
        let fail = |code: StatusCode| {
            transport(open_error(code, conn, prep.as_ref(), server_cert.as_ref()))
        };
        let (session, event_loop) = client
            .connect_to_endpoint_directly(ep, id)
            .map_err(|e| fail(e.status()))?;
        let (up_tx, up_rx) = oneshot::channel::<Result<(), StatusCode>>();
        let (dead_tx, dead_rx) = watch::channel(None);
        let subs = Subs::default();
        let pulse = subs.pulse.clone();
        let task = tokio::spawn(async move {
            let events = event_loop.enter();
            let mut events = std::pin::pin!(events);
            let mut up = Some(up_tx);
            let end = loop {
                match events.next().await {
                    Some(Ok(SessionPollResult::Reconnected(_))) => {
                        if let Some(tx) = up.take() {
                            if tx.send(Ok(())).is_err() {
                                debug!("opc ua: connected, but the opener has gone");
                            }
                        }
                    }
                    Some(Ok(SessionPollResult::ConnectionLost(code))) => break code,
                    Some(Ok(SessionPollResult::Subscription(a))) => pulse
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .activity(&a, Instant::now()),
                    Some(Ok(_)) => {}
                    Some(Err(code)) => break code,
                    None => break StatusCode::BadConnectionClosed,
                }
            };
            debug!("opc ua session ended: {end}");
            if let Some(tx) = up.take() {
                if tx.send(Err(end)).is_err() {
                    debug!("opc ua: the opener has gone");
                }
            }
            if dead_tx.send(Some(end)).is_err() {
                debug!("opc ua: the session has gone");
            }
        });
        let mut guard = AbortOnDrop(Some(task));
        match up_rx.await {
            Ok(Ok(())) => {}
            Ok(Err(code)) => return Err(fail(code)),
            Err(_) => return Err(transport("session event loop stopped")),
        }
        if let Some(mut prep) = prep {
            if let Err(e) = prep.opened() {
                // until an operator acts: see `TofuBlock`
                conn.tofu_block.set();
                return Err(transport(format!(
                    "the server's certificate is not kept for the next connection ({e}): the \
                     session is not used, and the connection does not open again until it is \
                     edited or started"
                )));
            }
            // The library read the key file when it built the channel and
            // for ActivateSession; renewals use the key in memory, and its
            // own reconnect is off. The plain-text copy goes now.
            prep.lease = None;
        }
        let nss = session
            .read_namespace_array()
            .await
            .map_err(|e| transport(format!("read the namespace array: {}", e.status())))?;
        let max_read = read_max_nodes(&session).await;
        set_server_limit(&p.endpoint, max_read);
        let note = (p.security_mode == Mode::None && !is_loopback(&p.endpoint)).then(|| {
            format!(
                "security mode None to {}: values travel unsigned and unencrypted",
                host_of(&p.endpoint)
            )
        });
        Ok(ClientSession {
            client,
            session,
            task: guard.0.take(),
            dead: dead_rx,
            nss,
            max_read,
            url: p.endpoint.clone(),
            request_timeout,
            types: HashMap::new(),
            outcomes: Vec::new(),
            note,
            subs,
        })
    }

    pub fn note(&self) -> Option<String> {
        self.note.clone()
    }

    pub fn take_outcomes(&mut self) -> Vec<Outcome> {
        std::mem::take(&mut self.outcomes)
    }

    fn check_alive(&self) -> Result<(), DriverError> {
        match *self.dead.borrow() {
            Some(code) => Err(DriverError::Transport(format!(
                "session lost: {}",
                code.sub_code().name()
            ))),
            None => Ok(()),
        }
    }

    /// Nodes per Read request: the device's limit, lowered to the server's.
    pub fn chunk(&self, dev: &Dev) -> usize {
        let d = dev.max_nodes_per_read.max(1) as usize;
        if self.max_read == 0 {
            d
        } else {
            d.min(self.max_read)
        }
    }

    /// One Read request; counts its outcome.
    async fn read(&mut self, ids: &[ReadValueId]) -> Result<Vec<DataValue>, DriverError> {
        self.read_coded(ids).await.map_err(|(e, _)| e)
    }

    /// [`ClientSession::read`], with the service fault's code when the server
    /// answered with one.
    async fn read_coded(
        &mut self,
        ids: &[ReadValueId],
    ) -> Result<Vec<DataValue>, (DriverError, Option<StatusCode>)> {
        self.check_alive().map_err(|e| (e, None))?;
        let t0 = Instant::now();
        let r = self
            .session
            .read(ids, TimestampsToReturn::Neither, 0.0)
            .await;
        match r {
            Ok(v) if v.len() == ids.len() => {
                self.outcomes.push(Outcome::Reply(t0.elapsed()));
                Ok(v)
            }
            Ok(v) => {
                self.outcomes.push(Outcome::Error);
                Err((
                    DriverError::Device(format!(
                        "read: {} results for {} nodes",
                        v.len(),
                        ids.len()
                    )),
                    None,
                ))
            }
            Err(e) => {
                let code = e.status();
                let mut err = conv::service_error(code, "read");
                if code.sub_code() == SubStatusCode::BadTooManyOperations {
                    if let DriverError::Point(m) = &mut err {
                        m.push_str(&format!(
                            " ({} nodes in one Read; lower the device's max_nodes_per_read)",
                            ids.len()
                        ));
                    }
                }
                self.outcomes.push(match err {
                    DriverError::Device(_) => Outcome::Timeout,
                    DriverError::Point(_) => Outcome::Exception(t0.elapsed()),
                    DriverError::Transport(_) => Outcome::Error,
                });
                Err((self.check_alive().err().unwrap_or(err), Some(code)))
            }
        }
    }

    /// Liveness: read `Server_ServerStatus_State` (i=2259). Any answer is
    /// alive.
    pub async fn ping(&mut self) -> Result<(), DriverError> {
        let id = ReadValueId::from(NodeId::from(VariableId::Server_ServerStatus_State));
        match self.read(&[id]).await {
            Ok(_) | Err(DriverError::Point(_)) => Ok(()),
            Err(e) => Err(e),
        }
    }

    /// The values of `points`: by reads, or (a device with `subscribe`)
    /// from the device's subscription.
    pub async fn poll(
        &mut self,
        dev: &Dev,
        points: &[(PointId, Point)],
    ) -> Vec<(PointId, Result<Value, DriverError>)> {
        if dev.subscribe {
            self.poll_subscribed(dev, points).await
        } else {
            let out = self.poll_reads(dev, points).await;
            // items of a device that subscribed before an edit
            if !self.subs.items.is_empty() {
                self.drop_unused(Instant::now()).await;
            }
            out
        }
    }

    /// Read every point of `points` in Read requests of at most `chunk`
    /// nodes.
    async fn poll_reads(
        &mut self,
        dev: &Dev,
        points: &[(PointId, Point)],
    ) -> Vec<(PointId, Result<Value, DriverError>)> {
        let mut out = Vec::with_capacity(points.len());
        let mut todo: Vec<(&PointId, &Point, NodeId)> = Vec::with_capacity(points.len());
        for (id, p) in points {
            match p.node.resolve(&dev.namespace_uri, &self.nss) {
                Ok(n) => todo.push((id, p, n)),
                Err(e) => out.push((id.clone(), Err(DriverError::Point(e.to_string())))),
            }
        }
        let mut queue: VecDeque<&[(&PointId, &Point, NodeId)]> =
            todo.chunks(self.chunk(dev)).collect();
        while let Some(batch) = queue.pop_front() {
            let ids: Vec<ReadValueId> = batch
                .iter()
                .map(|(_, _, n)| ReadValueId::from(n.clone()))
                .collect();
            match self.read_coded(&ids).await {
                Ok(values) => {
                    for ((id, p, _), dv) in batch.iter().zip(values) {
                        out.push(((*id).clone(), point_value(p, dv)));
                    }
                }
                // A server that enforces a lower limit than it publishes
                // (or publishes none): halve the requests for this session
                // and read the batch again in halves.
                Err((_, Some(code)))
                    if code.sub_code() == SubStatusCode::BadTooManyOperations
                        && batch.len() > 1 =>
                {
                    let half = batch.len() / 2;
                    debug!(nodes = batch.len(), "BadTooManyOperations: {half} per Read");
                    self.max_read = half;
                    set_server_limit(&self.url, half);
                    for part in batch.chunks(half).rev() {
                        queue.push_front(part);
                    }
                }
                Err((e, _)) => {
                    let broken = matches!(e, DriverError::Transport(_));
                    out.extend(
                        batch
                            .iter()
                            .map(|(id, _, _)| ((*id).clone(), Err(e.clone()))),
                    );
                    if broken {
                        // The session is gone: the rest fails with it.
                        for rest in queue.drain(..) {
                            out.extend(
                                rest.iter()
                                    .map(|(id, _, _)| ((*id).clone(), Err(e.clone()))),
                            );
                        }
                    }
                }
            }
        }
        out
    }

    /// The type a write to `node` needs: its DataType (built-in), else the
    /// type of its current value; array or scalar from its ValueRank.
    async fn write_type(
        &mut self,
        node: &NodeId,
    ) -> Result<(VariantScalarTypeId, bool), DriverError> {
        if let Some(t) = self.types.get(node) {
            return Ok(*t);
        }
        let attr = |a: AttributeId| ReadValueId {
            node_id: node.clone(),
            attribute_id: a as u32,
            ..Default::default()
        };
        let r = self
            .read(&[
                attr(AttributeId::DataType),
                attr(AttributeId::ValueRank),
                attr(AttributeId::Value),
            ])
            .await?;
        if !r[0].status().is_good() {
            return Err(DriverError::Point(format!(
                "read the data type: {}",
                r[0].status().sub_code().name()
            )));
        }
        let current = r[2].value.as_ref();
        let current_array = matches!(current, Some(Variant::Array(_)));
        let builtin = match &r[0].value {
            Some(Variant::NodeId(dt)) => conv::builtin_type(dt),
            _ => None,
        };
        let t = builtin
            .or_else(|| current.and_then(|v| v.scalar_type_id()))
            .ok_or_else(|| {
                DriverError::Point(format!(
                    "data type {:?} is not a built-in type this link writes",
                    r[0].value
                ))
            })?;
        let rank = match &r[1].value {
            Some(Variant::Int32(n)) => *n,
            _ => -1,
        };
        if rank >= 2 {
            // Array::new would send a flat one-dimensional array.
            return Err(DriverError::Point(format!(
                "multi-dimensional writes are not supported (ValueRank {rank})"
            )));
        }
        let array = match rank {
            n if n >= 0 => true,
            -1 => false,
            _ => current_array,
        };
        self.types.insert(node.clone(), (t, array));
        Ok((t, array))
    }

    pub async fn write(&mut self, dev: &Dev, point: &Point, v: &Value) -> Result<(), DriverError> {
        self.check_alive()?;
        let node = point
            .node
            .resolve(&dev.namespace_uri, &self.nss)
            .map_err(|e| DriverError::Point(e.to_string()))?;
        let (t, array) = self.write_type(&node).await?;
        let raw = conv::unscale(v, point.p.scale, point.p.offset).map_err(point_err)?;
        let variant = conv::to_variant(&raw, t, array).map_err(point_err)?;
        let wv = WriteValue {
            node_id: node,
            attribute_id: AttributeId::Value as u32,
            index_range: Default::default(),
            value: DataValue {
                value: Some(variant),
                ..Default::default()
            },
        };
        let t0 = Instant::now();
        match self.session.write(&[wv]).await {
            Ok(codes) => {
                let code = codes
                    .first()
                    .copied()
                    .unwrap_or(StatusCode::BadUnexpectedError);
                if code.is_good() {
                    self.outcomes.push(Outcome::Reply(t0.elapsed()));
                    Ok(())
                } else {
                    self.outcomes.push(Outcome::Exception(t0.elapsed()));
                    Err(DriverError::Point(format!(
                        "write: {}",
                        code.sub_code().name()
                    )))
                }
            }
            Err(e) => {
                let err = conv::service_error(e.status(), "write");
                self.outcomes.push(match err {
                    DriverError::Device(_) => Outcome::Timeout,
                    _ => Outcome::Error,
                });
                Err(self.check_alive().err().unwrap_or(err))
            }
        }
    }

    // ---------- actions ----------

    /// `browse {node, depth, limit}`: hierarchical references forward from
    /// `node`, `depth` levels, at most `limit` entries.
    pub async fn browse(
        &mut self,
        dev: &Dev,
        start: &NodeRef,
        depth: u32,
        limit: usize,
    ) -> Result<Value, LinkError> {
        self.check_alive().map_err(link_error)?;
        // The start node is any node of the server: without ns= it is in
        // namespace 0 (the device's namespace is for its points).
        let start = start
            .resolve("", &self.nss)
            .map_err(|e| LinkError::invalid_parameter(e.to_string()))?;
        // Nodes queued or listed: a node reached by two hierarchical
        // references (Organizes and HasComponent) is listed once.
        let mut seen = HashSet::from([start.clone()]);
        let mut queue = VecDeque::from([(start, 1u32)]);
        let mut found: Vec<(NodeId, BTreeMap<String, Value>, NodeClass)> = Vec::new();
        'outer: while let Some((node, level)) = queue.pop_front() {
            let desc = BrowseDescription {
                node_id: node,
                browse_direction: BrowseDirection::Forward,
                reference_type_id: ReferenceTypeId::HierarchicalReferences.into(),
                include_subtypes: true,
                node_class_mask: 0,
                // every field of a reference: the six flags, 63 as `BrowseResultMask::All`
                result_mask: BrowseResultMaskFlags::all().bits(),
            };
            let t0 = Instant::now();
            let mut results = self
                .session
                .browse(&[desc], u32::try_from(limit).unwrap_or(u32::MAX), None)
                .await
                .map_err(|e| self.action_error(e.status(), "browse"))?;
            self.outcomes.push(Outcome::Reply(t0.elapsed()));
            while let Some(r) = results.pop() {
                if !r.status_code.is_good() {
                    return Err(LinkError::new(
                        Status::InvalidParameter,
                        format!("browse: {}", r.status_code.sub_code().name()),
                    ));
                }
                for rd in r.references.unwrap_or_default() {
                    if found.len() >= limit {
                        if !r.continuation_point.is_null() {
                            // release the server's continuation point
                            if let Err(e) = self
                                .session
                                .browse_next(true, &[r.continuation_point])
                                .await
                            {
                                debug!("opc ua: browse: continuation point not released: {e}");
                            }
                        }
                        break 'outer;
                    }
                    if rd.node_id.server_index != 0 {
                        continue;
                    }
                    let id = rd.node_id.node_id.clone();
                    if !seen.insert(id.clone()) {
                        continue;
                    }
                    let mut m = BTreeMap::new();
                    m.insert("node_id".into(), Value::Str(id.to_string()));
                    let uri = self
                        .nss
                        .known_namespaces()
                        .iter()
                        .find(|(_, i)| **i == id.namespace)
                        .map(|(u, _)| u.clone())
                        .unwrap_or_default();
                    m.insert("namespace_uri".into(), Value::Str(uri));
                    m.insert(
                        "browse_name".into(),
                        Value::Str(rd.browse_name.name.value().clone().unwrap_or_default()),
                    );
                    m.insert(
                        "display_name".into(),
                        Value::Str(rd.display_name.text.value().clone().unwrap_or_default()),
                    );
                    m.insert(
                        "node_class".into(),
                        Value::Str(format!("{:?}", rd.node_class)),
                    );
                    if level < depth && matches!(rd.node_class, NodeClass::Object | NodeClass::View)
                    {
                        queue.push_back((id.clone(), level + 1));
                    }
                    found.push((id, m, rd.node_class));
                }
                if r.continuation_point.is_null() {
                    break;
                }
                let t0 = Instant::now();
                results = self
                    .session
                    .browse_next(false, &[r.continuation_point])
                    .await
                    .map_err(|e| self.action_error(e.status(), "browse_next"))?;
                self.outcomes.push(Outcome::Reply(t0.elapsed()));
            }
        }
        // data types of the variables, in batches
        let vars: Vec<usize> = (0..found.len())
            .filter(|i| found[*i].2 == NodeClass::Variable)
            .collect();
        let chunk = self.chunk(dev);
        for batch in vars.chunks(chunk) {
            let ids: Vec<ReadValueId> = batch
                .iter()
                .map(|i| ReadValueId {
                    node_id: found[*i].0.clone(),
                    attribute_id: AttributeId::DataType as u32,
                    ..Default::default()
                })
                .collect();
            let values = self.read(&ids).await.map_err(link_error)?;
            for (i, dv) in batch.iter().zip(values) {
                let dt = match &dv.value {
                    Some(Variant::NodeId(n)) => conv::builtin_type(n)
                        .map(|t| conv::type_name(t).to_owned())
                        .unwrap_or_else(|| n.to_string()),
                    _ => String::new(),
                };
                found[*i].1.insert("data_type".into(), Value::Str(dt));
            }
        }
        Ok(Value::Array(
            found
                .into_iter()
                .map(|(_, mut m, _)| {
                    m.entry("data_type".into())
                        .or_insert_with(|| Value::Str(String::new()));
                    Value::Map(m)
                })
                .collect(),
        ))
    }

    /// `get_endpoints`: the server's endpoints, policies and user tokens.
    pub async fn get_endpoints(&mut self) -> Result<Value, LinkError> {
        let t0 = Instant::now();
        let eps = tokio::time::timeout(
            self.request_timeout * 2,
            self.client.get_server_endpoints_from_url(self.url.as_str()),
        )
        .await
        .map_err(|tokio::time::error::Elapsed { .. }| LinkError::timeout("get_endpoints"))?
        .map_err(|e| {
            LinkError::new(
                Status::InvalidParameter,
                format!("get_endpoints: {}", e.status().sub_code().name()),
            )
        })?;
        self.outcomes.push(Outcome::Reply(t0.elapsed()));
        Ok(Value::Array(eps.iter().map(endpoint_value).collect()))
    }

    fn action_error(&self, code: StatusCode, what: &str) -> LinkError {
        match self.check_alive() {
            Err(e) => link_error(e),
            Ok(()) => link_error(conv::service_error(code, what)),
        }
    }
}

// ---------- subscriptions (ADR 0066) ----------

/// A monitored item as configured: the node, the subscription it is in
/// (by publishing interval), its sampling interval and its deadband.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct ItemKey {
    node: NodeId,
    publish_ms: u32,
    sampling_ms: u128,
    /// `f64::to_bits` of the absolute deadband (0: none).
    deadband: u64,
}

/// A monitored item on the server.
#[derive(Debug)]
struct Item {
    /// Our handle: the notifications carry it.
    handle: u32,
    /// The server's id of the item.
    id: u32,
    /// The subscription it is in.
    sub: u32,
    /// The last poll that asked for it.
    used: Instant,
    /// Unused this long: deleted.
    keep: Duration,
    /// When its node was last seen on the server (created, or a check).
    checked: Instant,
}

/// The last value of each item (by handle), written by the session's
/// notification callback, read by the polls.
type Last = Arc<Mutex<HashMap<u32, DataValue>>>;

/// The subscriptions of one session.
#[derive(Default)]
struct Subs {
    /// Subscription id by publishing interval (ms).
    ids: HashMap<u32, u32>,
    items: HashMap<ItemKey, Item>,
    /// Items the server refused: the error, and when to ask again.
    refused: HashMap<ItemKey, (Instant, String)>,
    last: Last,
    pulse: Arc<Mutex<Pulse>>,
    next_handle: u32,
}

/// What the event loop and the subscriptions' callbacks heard of publishing.
#[derive(Debug, Default)]
struct Pulse {
    /// A subscription status change that ends a subscription.
    lost: Option<StatusCode>,
    /// The last answer to a Publish (a keep-alive too), or when the first
    /// subscription was made.
    heard: Option<Instant>,
    /// The server answers Publish with BadNoSubscription since then.
    none: Option<Instant>,
}

impl Pulse {
    fn activity(&mut self, a: &SubscriptionActivity, now: Instant) {
        match a {
            SubscriptionActivity::Publish => {
                self.heard = Some(now);
                self.none = None;
            }
            SubscriptionActivity::PublishFailed(StatusCode::BadNoSubscription) => {
                self.none.get_or_insert(now);
            }
            SubscriptionActivity::PublishFailed(_) | SubscriptionActivity::FatalFailure(_) => {}
        }
    }

    /// Why the subscriptions (of the longest publishing `interval`, kept by
    /// the server for `lifetime`) are gone. BadNoSubscription may still
    /// answer a Publish sent before a new subscription was made, so it
    /// counts once no other answer came for two intervals.
    fn gone(&self, now: Instant, interval: Duration, lifetime: Duration) -> Option<String> {
        if let Some(code) = self.lost {
            return Some(code.sub_code().name().to_owned());
        }
        let grace = interval * 2 + NONE_GRACE;
        if self.none.is_some_and(|t| now.duration_since(t) >= grace) {
            return Some(StatusCode::BadNoSubscription.sub_code().name().to_owned());
        }
        self.heard
            .is_some_and(|t| now.duration_since(t) >= lifetime)
            .then(|| format!("no Publish answer for {} s", lifetime.as_secs()))
    }
}

/// See [`Pulse::gone`].
const NONE_GRACE: Duration = Duration::from_secs(2);

/// An item the server refused is asked for again after this.
const REFUSED_RETRY: Duration = Duration::from_secs(30);
/// An item no poll asked for this long (at least) is deleted.
const KEEP_MIN: Duration = Duration::from_secs(60);
/// Keep-alive of a subscription with nothing to send (about).
const KEEP_ALIVE: Duration = Duration::from_secs(10);

/// The deadband filter of a monitored item (absolute; none for 0).
fn deadband_filter(deadband: f64) -> ExtensionObject {
    if deadband > 0.0 {
        ExtensionObject::from_message(DataChangeFilter {
            trigger: DataChangeTrigger::StatusValue,
            // DeadbandType Absolute
            deadband_type: 1,
            deadband_value: deadband,
        })
    } else {
        ExtensionObject::null()
    }
}

/// Keep-alive and lifetime counts for a publishing interval: a keep-alive
/// about every [`KEEP_ALIVE`], the lifetime ten keep-alives.
fn sub_counts(publish_ms: u32) -> (u32, u32) {
    let keep_alive = u32::try_from(KEEP_ALIVE.as_millis() / u128::from(publish_ms.max(1)))
        .unwrap_or(1)
        .clamp(1, 1000);
    (keep_alive * 10, keep_alive)
}

impl ClientSession {
    /// The values of `points` of a subscribed device: each point is a
    /// monitored item (sampled at its poll rate, in the subscription of the
    /// device's publishing interval), and its value is the last
    /// notification. A point whose item has sent nothing yet is read once.
    async fn poll_subscribed(
        &mut self,
        dev: &Dev,
        points: &[(PointId, Point)],
    ) -> Vec<(PointId, Result<Value, DriverError>)> {
        let mut out = Vec::with_capacity(points.len());
        if let Err(e) = self.check_alive().and_then(|()| self.check_subs()) {
            return points
                .iter()
                .map(|(id, _)| (id.clone(), Err(e.clone())))
                .collect();
        }
        let now = Instant::now();
        let mut todo: Vec<(&PointId, &Point, ItemKey)> = Vec::with_capacity(points.len());
        for (id, p) in points {
            match p.node.resolve(&dev.namespace_uri, &self.nss) {
                Ok(node) => todo.push((
                    id,
                    p,
                    ItemKey {
                        node,
                        publish_ms: dev.publish_ms,
                        sampling_ms: Duration::from_secs_f64(p.p.poll_s).as_millis(),
                        deadband: p.p.deadband.to_bits(),
                    },
                )),
                Err(e) => out.push((id.clone(), Err(DriverError::Point(e.to_string())))),
            }
        }
        // Items to create: not there, not refused a moment ago.
        let missing: Vec<(&Point, ItemKey)> = todo
            .iter()
            .filter(|(_, _, k)| {
                !self.subs.items.contains_key(k)
                    && self.subs.refused.get(k).is_none_or(|(at, _)| *at <= now)
            })
            .map(|(_, p, k)| (*p, k.clone()))
            .collect();
        if !missing.is_empty() {
            if let Err(e) = self.create_items(dev, &missing).await {
                let broken = matches!(e, DriverError::Transport(_));
                if broken {
                    out.extend(
                        todo.iter()
                            .map(|(id, _, _)| ((*id).clone(), Err(e.clone()))),
                    );
                    return out;
                }
                for (_, k) in &missing {
                    self.subs
                        .refused
                        .insert(k.clone(), (now + REFUSED_RETRY, e.to_string()));
                }
            }
        }
        let keys: Vec<&ItemKey> = todo.iter().map(|(_, _, k)| k).collect();
        if let Err(e) = self.drop_gone(dev, &keys, now).await {
            if matches!(e, DriverError::Transport(_)) {
                out.extend(
                    todo.iter()
                        .map(|(id, _, _)| ((*id).clone(), Err(e.clone()))),
                );
                return out;
            }
        }
        let mut unread: Vec<(PointId, Point)> = Vec::new();
        {
            let last = self.subs.last.lock().unwrap_or_else(|p| p.into_inner());
            for (id, p, k) in &todo {
                if let Some(item) = self.subs.items.get_mut(k) {
                    item.used = now;
                    match last.get(&item.handle) {
                        Some(dv) => out.push(((*id).clone(), point_value(p, dv.clone()))),
                        None => unread.push(((*id).clone(), (*p).clone())),
                    }
                } else if let Some((_, why)) = self.subs.refused.get(k) {
                    out.push(((*id).clone(), Err(DriverError::Point(why.clone()))));
                } else {
                    unread.push(((*id).clone(), (*p).clone()));
                }
            }
        }
        if !unread.is_empty() {
            out.extend(self.poll_reads(dev, &unread).await);
        }
        self.drop_unused(now).await;
        out
    }

    /// Items whose node is gone from the server: a notification said so
    /// (`BadNodeIdUnknown`/`BadNodeIdInvalid`), or a Read of the nodes'
    /// NodeClass, every `node_check_s`, does (a server may delete a node
    /// without a word to its monitored items). Each is deleted and its
    /// point fails with why until it is asked for again after
    /// [`REFUSED_RETRY`] (a node back on the server is monitored again).
    async fn drop_gone(
        &mut self,
        dev: &Dev,
        keys: &[&ItemKey],
        now: Instant,
    ) -> Result<(), DriverError> {
        let mut gone: Vec<(ItemKey, StatusCode)> = Vec::new();
        {
            let last = self.subs.last.lock().unwrap_or_else(|p| p.into_inner());
            for k in keys {
                let code = self
                    .subs
                    .items
                    .get(*k)
                    .and_then(|i| last.get(&i.handle))
                    .and_then(|dv| dv.status);
                if let Some(code) = code.filter(|c| node_gone(*c)) {
                    gone.push(((*k).clone(), code));
                }
            }
        }
        let every = Duration::from_secs_f64(dev.node_check_s);
        let due: Vec<ItemKey> = if dev.node_check_s > 0.0 {
            keys.iter()
                .filter(|k| !gone.iter().any(|(g, _)| g == **k))
                .filter(|k| {
                    self.subs
                        .items
                        .get(**k)
                        .is_some_and(|i| now.duration_since(i.checked) >= every)
                })
                .map(|k| (*k).clone())
                .collect()
        } else {
            Vec::new()
        };
        let chunk = self.chunk(dev);
        let mut failed = None;
        for part in due.chunks(chunk) {
            let ids: Vec<ReadValueId> = part
                .iter()
                .map(|k| ReadValueId::new(k.node.clone(), AttributeId::NodeClass))
                .collect();
            match self.read(&ids).await {
                Ok(values) => {
                    for (k, dv) in part.iter().zip(values) {
                        match dv.status.filter(|c| node_gone(*c)) {
                            Some(code) => gone.push((k.clone(), code)),
                            None => {
                                if let Some(i) = self.subs.items.get_mut(k) {
                                    i.checked = now;
                                }
                            }
                        }
                    }
                }
                Err(e) => {
                    debug!("opc ua node check: {e}");
                    failed = Some(e);
                    break;
                }
            }
        }
        if !gone.is_empty() {
            let mut by_sub: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
            {
                let mut last = self.subs.last.lock().unwrap_or_else(|p| p.into_inner());
                for (k, code) in gone {
                    if let Some(i) = self.subs.items.remove(&k) {
                        last.remove(&i.handle);
                        by_sub.entry(i.sub).or_default().push(i.id);
                    }
                    let why = format!(
                        "the node is gone from the server ({})",
                        code.sub_code().name()
                    );
                    warn!(node = %k.node, "opc ua monitored item: {why}");
                    self.subs.refused.insert(k, (now + REFUSED_RETRY, why));
                }
            }
            for (sub, ids) in by_sub {
                // Best effort, as for unused items.
                if let Err(e) = self.session.delete_monitored_items(sub, &ids).await {
                    debug!("delete monitored items of gone nodes: {}", e.status());
                }
            }
        }
        failed.map_or(Ok(()), Err)
    }

    /// A subscription the server ended (its lifetime ran out, the server
    /// lost it) or no longer answers for: the session reopens and makes
    /// them again, so no point keeps its last notification as good.
    fn check_subs(&self) -> Result<(), DriverError> {
        if self.subs.ids.is_empty() {
            return Ok(());
        }
        let (mut interval, mut lifetime) = (Duration::ZERO, Duration::ZERO);
        {
            // as the server revised them
            let state = self.session.subscription_state().lock();
            for s in self.subs.ids.values().filter_map(|id| state.get(*id)) {
                let every = s.publishing_interval();
                interval = interval.max(every);
                lifetime = lifetime.max(every.saturating_mul(s.lifetime_count()));
            }
        }
        let pulse = self.subs.pulse.lock().unwrap_or_else(|p| p.into_inner());
        match pulse.gone(Instant::now(), interval, lifetime) {
            Some(why) => Err(DriverError::Transport(format!("subscription lost: {why}"))),
            None => Ok(()),
        }
    }

    /// The subscription of `publish_ms`, made on first use.
    async fn subscription(&mut self, publish_ms: u32) -> Result<u32, DriverError> {
        if let Some(id) = self.subs.ids.get(&publish_ms) {
            return Ok(*id);
        }
        let (lifetime, keep_alive) = sub_counts(publish_ms);
        let last = self.subs.last.clone();
        let pulse = self.subs.pulse.clone();
        let callbacks = SubscriptionCallbacks::new(
            move |n: StatusChangeNotification| {
                if n.status.is_bad() {
                    debug!("opc ua subscription ended: {}", n.status);
                    pulse.lock().unwrap_or_else(|p| p.into_inner()).lost = Some(n.status);
                }
            },
            move |dv: DataValue, item: &MonitoredItem| {
                last.lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .insert(item.client_handle(), dv);
            },
            |_, _| {},
        );
        let t0 = Instant::now();
        let r = self
            .session
            .create_subscription(
                Duration::from_millis(publish_ms.into()),
                lifetime,
                keep_alive,
                0,
                0,
                true,
                callbacks,
            )
            .await;
        match r {
            Ok(id) => {
                self.outcomes.push(Outcome::Reply(t0.elapsed()));
                if self.subs.ids.is_empty() {
                    let mut p = self.subs.pulse.lock().unwrap_or_else(|p| p.into_inner());
                    p.heard = Some(Instant::now());
                    p.none = None;
                }
                self.subs.ids.insert(publish_ms, id);
                Ok(id)
            }
            Err(e) => {
                let err = conv::service_error(e.status(), "create subscription");
                self.outcomes.push(Outcome::Error);
                Err(self.check_alive().err().unwrap_or(err))
            }
        }
    }

    /// Create the monitored items of `missing` (requests of at most the
    /// device's chunk). Items the server refuses are kept in `refused`.
    async fn create_items(
        &mut self,
        dev: &Dev,
        missing: &[(&Point, ItemKey)],
    ) -> Result<(), DriverError> {
        let sub = self.subscription(dev.publish_ms).await?;
        let chunk = self.chunk(dev);
        for part in missing.chunks(chunk) {
            let mut handles = Vec::with_capacity(part.len());
            let requests: Vec<MonitoredItemCreateRequest> = part
                .iter()
                .map(|(p, k)| {
                    self.subs.next_handle = self.subs.next_handle.wrapping_add(1).max(1);
                    let handle = self.subs.next_handle;
                    handles.push(handle);
                    MonitoredItemCreateRequest {
                        item_to_monitor: ReadValueId::from(k.node.clone()),
                        monitoring_mode: MonitoringMode::Reporting,
                        requested_parameters: MonitoringParameters {
                            client_handle: handle,
                            sampling_interval: p.p.poll_s * 1000.0,
                            filter: deadband_filter(p.p.deadband),
                            queue_size: 1,
                            discard_oldest: true,
                        },
                    }
                })
                .collect();
            let t0 = Instant::now();
            let r = self
                .session
                .create_monitored_items(sub, TimestampsToReturn::Neither, requests)
                .await;
            let results = match r {
                Ok(v) if v.len() == part.len() => {
                    self.outcomes.push(Outcome::Reply(t0.elapsed()));
                    v
                }
                Ok(_) => {
                    self.outcomes.push(Outcome::Error);
                    return Err(DriverError::Device(
                        "create monitored items: wrong number of results".into(),
                    ));
                }
                Err(e) => {
                    let err = conv::service_error(e.status(), "create monitored items");
                    self.outcomes.push(Outcome::Error);
                    return Err(self.check_alive().err().unwrap_or(err));
                }
            };
            let now = Instant::now();
            for (((p, k), handle), created) in part.iter().zip(handles).zip(results) {
                let code = created.result.status_code;
                if code.is_good() {
                    self.subs.refused.remove(k);
                    let period = Duration::from_secs_f64(p.p.poll_s);
                    self.subs.items.insert(
                        k.clone(),
                        Item {
                            handle,
                            id: created.result.monitored_item_id,
                            sub,
                            used: now,
                            keep: (period * 3).max(KEEP_MIN),
                            checked: now,
                        },
                    );
                } else {
                    self.subs.refused.insert(
                        k.clone(),
                        (
                            now + REFUSED_RETRY,
                            format!("monitored item: {}", code.sub_code().name()),
                        ),
                    );
                }
            }
        }
        Ok(())
    }

    /// Delete the items no poll asked for a while (a point removed or
    /// edited), and subscriptions left without items.
    async fn drop_unused(&mut self, now: Instant) {
        let old: Vec<ItemKey> = self
            .subs
            .items
            .iter()
            .filter(|(_, i)| now.duration_since(i.used) > i.keep)
            .map(|(k, _)| k.clone())
            .collect();
        if old.is_empty() {
            return;
        }
        let mut by_sub: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        {
            let mut last = self.subs.last.lock().unwrap_or_else(|p| p.into_inner());
            for k in old {
                if let Some(i) = self.subs.items.remove(&k) {
                    last.remove(&i.handle);
                    by_sub.entry(i.sub).or_default().push(i.id);
                }
            }
        }
        for (sub, ids) in by_sub {
            let used = self.subs.items.values().any(|i| i.sub == sub);
            // Best effort: an item left on the server only costs it a sample.
            let r = if used {
                self.session
                    .delete_monitored_items(sub, &ids)
                    .await
                    .map(|_| ())
            } else {
                self.subs.ids.retain(|_, id| *id != sub);
                self.session.delete_subscription(sub).await.map(|_| ())
            };
            if let Err(e) = r {
                debug!("delete unused monitored items: {}", e.status());
            }
        }
    }
}

/// A status that says the node is not (or no longer) on the server.
fn node_gone(code: StatusCode) -> bool {
    matches!(
        code.sub_code(),
        SubStatusCode::BadNodeIdUnknown | SubStatusCode::BadNodeIdInvalid
    )
}

/// A driver error as an action reply; `disconnected` makes the framework
/// reconnect.
fn link_error(e: DriverError) -> LinkError {
    match e {
        DriverError::Transport(m) => LinkError::new(Status::Disconnected, m),
        DriverError::Device(m) => LinkError::timeout(m),
        DriverError::Point(m) => LinkError::new(Status::InvalidParameter, m),
    }
}

fn endpoint_value(e: &EndpointDescription) -> Value {
    let mut m = BTreeMap::new();
    m.insert(
        "endpoint_url".into(),
        Value::Str(e.endpoint_url.to_string()),
    );
    let policy = SecurityPolicy::from_uri(e.security_policy_uri.as_ref());
    m.insert(
        "security_policy".into(),
        Value::Str(policy.to_str().to_owned()),
    );
    let mode = match e.security_mode {
        MessageSecurityMode::None => "none",
        MessageSecurityMode::Sign => "sign",
        MessageSecurityMode::SignAndEncrypt => "sign_and_encrypt",
        _ => "invalid",
    };
    m.insert("security_mode".into(), Value::Str(mode.into()));
    m.insert(
        "security_level".into(),
        Value::UInt(u64::from(e.security_level)),
    );
    let tokens = e
        .user_identity_tokens
        .as_deref()
        .unwrap_or_default()
        .iter()
        .map(|t| {
            Value::Str(
                match t.token_type {
                    UserTokenType::Anonymous => "anonymous",
                    UserTokenType::UserName => "username",
                    UserTokenType::Certificate => "certificate",
                    UserTokenType::IssuedToken => "issued_token",
                }
                .into(),
            )
        })
        .collect();
    m.insert("user_tokens".into(), Value::Array(tokens));
    let thumb = X509::from_byte_string(&e.server_certificate)
        .map(|c| c.thumbprint().as_hex_string())
        .unwrap_or_default();
    m.insert("server_certificate_thumbprint".into(), Value::Str(thumb));
    Value::Map(m)
}

/// The server's `MaxNodesPerRead` (i=11705); 0 when it gives none.
async fn read_max_nodes(session: &Session) -> usize {
    let id = ReadValueId::from(NodeId::from(
        VariableId::Server_ServerCapabilities_OperationLimits_MaxNodesPerRead,
    ));
    match session.read(&[id], TimestampsToReturn::Neither, 0.0).await {
        Ok(v) => match v.first().and_then(|d| d.value.as_ref()) {
            Some(Variant::UInt32(n)) => *n as usize,
            _ => 0,
        },
        Err(_) => 0,
    }
}

/// One read item as the point's value: Good only, scaled.
fn point_value(p: &Point, dv: DataValue) -> Result<Value, DriverError> {
    conv::item_status(dv.status)?;
    let v = match &dv.value {
        Some(v) => conv::to_value(v).map_err(point_err)?,
        None => Value::Null,
    };
    conv::scale(v, p.p.scale, p.p.offset).map_err(point_err)
}

/// Where the PKI of a link lives under its `data_dir`, as an absolute path:
/// async-opcua joins its own certificate paths under each server store, so
/// a relative `data_dir` (`./data/plant`) would point at a path that does
/// not exist.
pub fn pki_root(data_dir: &std::path::Path) -> PathBuf {
    let root = data_dir.join("opcua-pki");
    std::path::absolute(&root).unwrap_or(root)
}

#[cfg(test)]
mod tests {
    use super::*;
    use opcua::types::UserTokenPolicy;

    /// A relative `data_dir` (the demo's `./data/plant`) gives an absolute
    /// PKI root under the current directory.
    #[test]
    fn pki_root_is_absolute() {
        let root = pki_root(std::path::Path::new("./data/plant/links/ua/data"));
        assert!(root.is_absolute(), "{root:?}");
        assert!(
            root.ends_with("data/plant/links/ua/data/opcua-pki"),
            "{root:?}"
        );
    }

    fn endpoint_with(ty: UserTokenType, uri: &str) -> EndpointDescription {
        EndpointDescription {
            user_identity_tokens: Some(vec![UserTokenPolicy {
                policy_id: "p".into(),
                token_type: ty,
                security_policy_uri: uri.into(),
                ..Default::default()
            }]),
            ..Default::default()
        }
    }

    /// On a sign-only channel to another host, the token policy decides how
    /// a password travels: None (clear text) and deprecated or unknown
    /// policies are refused before ActivateSession; empty means the
    /// channel's policy encrypts it (Part 4, 7.41), and the strong policies
    /// are taken.
    #[test]
    fn token_policies_on_a_sign_only_channel() {
        let remote = "opc.tcp://plc1:4840/";
        let none = SecurityPolicy::None.to_uri();
        let b256 = SecurityPolicy::Basic256Sha256.to_uri();
        let b128 = SecurityPolicy::Basic128Rsa15.to_uri();
        for ty in [UserTokenType::UserName, UserTokenType::Certificate] {
            let id = if ty == UserTokenType::UserName {
                Identity::Username
            } else {
                Identity::Certificate
            };
            let check =
                |mode, url, uri: &str| token_policy_allowed(id, mode, url, &endpoint_with(ty, uri));
            assert!(check(Mode::Sign, remote, none).is_err(), "{ty:?} None");
            assert!(
                check(Mode::Sign, remote, b128).is_err(),
                "{ty:?} deprecated"
            );
            assert!(
                check(Mode::Sign, remote, "urn:nonsense").is_err(),
                "{ty:?} unknown"
            );
            assert!(
                check(Mode::Sign, remote, "").is_ok(),
                "{ty:?} channel policy"
            );
            assert!(check(Mode::Sign, remote, b256).is_ok(), "{ty:?} strong");
            // the channel encrypts everything; loopback is exempt
            assert!(check(Mode::SignAndEncrypt, remote, none).is_ok());
            assert!(check(Mode::Sign, "opc.tcp://127.0.0.1:4840/", none).is_ok());
        }
        // no token of that type: refused here with a clear text
        let anon = endpoint_with(UserTokenType::Anonymous, "");
        assert!(token_policy_allowed(Identity::Username, Mode::Sign, remote, &anon).is_err());
        assert!(token_policy_allowed(Identity::Anonymous, Mode::Sign, remote, &anon).is_ok());
    }

    /// An empty token policy URI means the channel's policy (Part 4, 7.41),
    /// but the library reads it as None for X.509 tokens and sends them
    /// unsigned: the link writes the channel's policy in, so the token is
    /// signed (and a password is encrypted as before).
    #[test]
    fn empty_token_policies_take_the_channel_policy() {
        let b256 = SecurityPolicy::Basic256Sha256;
        let mut ep = endpoint_with(UserTokenType::Certificate, "");
        fill_token_policies(&mut ep, b256);
        let uri = ep
            .find_policy(UserTokenType::Certificate)
            .unwrap()
            .security_policy_uri
            .as_ref()
            .to_owned();
        assert_eq!(uri, b256.to_uri());
        // the library signs with it (with None it would not)
        let (cert, key) = X509::cert_and_pkey(&opcua::crypto::X509Data {
            key_size: 2048,
            common_name: "u".into(),
            organization: String::new(),
            organizational_unit: String::new(),
            country: String::new(),
            state: String::new(),
            alt_host_names: opcua::crypto::X509Data::alt_host_names(
                "urn:u", None, false, false, false,
            ),
            certificate_duration_days: 1,
        })
        .unwrap();
        let nonce = opcua::types::ByteString::from(vec![7u8; 32]);
        let sign = |p: SecurityPolicy| {
            opcua::crypto::create_signature_data(&key, p, &cert.as_byte_string(), &nonce)
                .unwrap()
                .signature
        };
        assert!(!sign(SecurityPolicy::from_uri(&uri)).is_null_or_empty());
        assert!(sign(SecurityPolicy::None).is_null_or_empty());
        // a policy the server named stays; a None channel keeps empty
        let mut ep = endpoint_with(
            UserTokenType::UserName,
            SecurityPolicy::Aes256Sha256RsaPss.to_uri(),
        );
        fill_token_policies(&mut ep, b256);
        assert_eq!(
            ep.find_policy(UserTokenType::UserName)
                .unwrap()
                .security_policy_uri
                .as_ref(),
            SecurityPolicy::Aes256Sha256RsaPss.to_uri()
        );
        let mut ep = endpoint_with(UserTokenType::UserName, "");
        fill_token_policies(&mut ep, SecurityPolicy::None);
        assert!(ep
            .find_policy(UserTokenType::UserName)
            .unwrap()
            .security_policy_uri
            .is_empty());
    }

    /// What the rule above relies on: on a sign-only channel the library
    /// refuses a None token policy and encrypts with the channel's policy
    /// when the token policy is empty, so a password never travels in
    /// clear text there.
    #[test]
    fn the_library_encrypts_a_password_on_a_sign_only_channel() {
        let (cert, _key) = X509::cert_and_pkey(&opcua::crypto::X509Data {
            key_size: 2048,
            common_name: "srv".into(),
            organization: String::new(),
            organizational_unit: String::new(),
            country: String::new(),
            state: String::new(),
            alt_host_names: opcua::crypto::X509Data::alt_host_names(
                "urn:srv", None, false, false, false,
            ),
            certificate_duration_days: 1,
        })
        .unwrap();
        let cert = Some(cert);
        let nonce = [7u8; 32];
        let policy = |uri: &str| UserTokenPolicy {
            policy_id: "p".into(),
            token_type: UserTokenType::UserName,
            security_policy_uri: uri.into(),
            ..Default::default()
        };
        let enc = |uri: &str| {
            opcua::crypto::legacy_encrypt_secret(
                SecurityPolicy::Basic256Sha256,
                MessageSecurityMode::Sign,
                &policy(uri),
                &nonce,
                &cert,
                b"pw-secret",
            )
        };
        assert!(enc(SecurityPolicy::None.to_uri()).is_err());
        let e = enc("").unwrap();
        assert!(!e.encryption_algorithm.is_empty());
        let secret = e.secret.value.clone().unwrap_or_default();
        assert!(!secret.windows(9).any(|w| w == b"pw-secret"));
    }

    #[test]
    fn hosts() {
        assert_eq!(host_of("opc.tcp://plc1:4840/path"), "plc1");
        assert_eq!(host_of("opc.tcp://10.0.0.5:4840"), "10.0.0.5");
        assert_eq!(host_of("opc.tcp://[::1]:4840/"), "::1");
        assert!(is_loopback("opc.tcp://127.0.0.1:4840/"));
        assert!(is_loopback("opc.tcp://127.1.2.3:4840/"));
        assert!(is_loopback("opc.tcp://LOCALHOST:4840/"));
        assert!(is_loopback("opc.tcp://[::1]:4840/"));
        assert!(!is_loopback("opc.tcp://plc1:4840/"));
        assert!(!is_loopback("opc.tcp://[::ffff:10.0.0.1]:4840/"));
        // the host checked is the host the library connects to
        for (url, host) in [
            ("opc.tcp://plc1:4840/a/b", "plc1"),
            ("opc.tcp://plc1/", "plc1"),
            ("opc.tcp://[fe80::1]:4840/", "fe80::1"),
        ] {
            assert_eq!(host_of(url), host);
            let lib = opcua::core::comms::url::hostname_from_url(url)
                .ok()
                .map(|h| h.trim_matches(['[', ']']).to_owned());
            assert_eq!(lib.as_deref(), Some(host), "{url}");
        }
        // differentials are refused, never read as loopback
        for bad in [
            "opc.tcp://127.0.0.1@evil:4840/",
            "opc.tcp://user:pw@127.0.0.1:4840/",
            "opc.tcp://evil:4840/?127.0.0.1",
            "opc.tcp://evil:4840/#127.0.0.1",
            "opc.tcp://[::1:4840/",
            "opc.tcp://",
            "opc.tcp:///path",
            "http://127.0.0.1:4840/",
            "127.0.0.1:4840",
        ] {
            assert!(parse_endpoint(bad).is_err(), "{bad}");
            assert!(!is_loopback(bad), "{bad}");
            assert_eq!(host_of(bad), "", "{bad}");
        }
    }

    #[test]
    fn endpoint_keys_are_normalised() {
        let k = endpoint_key("opc.tcp://plc1:4840/");
        assert_eq!(k, "opc.tcp://plc1:4840/");
        for same in [
            "opc.tcp://plc1:4840",
            "opc.tcp://PLC1:4840/",
            "opc.tcp://plc1/",
            "opc.tcp://plc1",
        ] {
            assert_eq!(endpoint_key(same), k, "{same}");
        }
        assert_ne!(endpoint_key("opc.tcp://plc1:4841/"), k);
        assert_ne!(endpoint_key("opc.tcp://plc1:4840/a"), k);
        assert_eq!(
            endpoint_key("opc.tcp://[::1]:4840"),
            "opc.tcp://[::1]:4840/"
        );
    }

    #[test]
    fn identities_need_security_off_loopback() {
        let remote = "opc.tcp://plc1:4840/";
        let local = "opc.tcp://127.0.0.1:4840/";
        assert!(identity_allowed(Identity::Anonymous, Mode::None, remote).is_ok());
        // whatever a server's token policy says: refused before GetEndpoints
        assert!(identity_allowed(Identity::Username, Mode::None, remote).is_err());
        assert!(identity_allowed(Identity::Certificate, Mode::None, remote).is_err());
        assert!(identity_allowed(Identity::Username, Mode::Sign, remote).is_ok());
        assert!(identity_allowed(Identity::Certificate, Mode::SignAndEncrypt, remote).is_ok());
        assert!(identity_allowed(Identity::Username, Mode::None, local).is_ok());
        assert!(
            identity_allowed(Identity::Username, Mode::None, "opc.tcp://127.0.0.1@plc1/").is_err()
        );
    }

    #[test]
    fn publishing_that_stops_is_heard() {
        let ms = Duration::from_millis;
        let t0 = Instant::now();
        let gone = |p: &Pulse, at: u64| p.gone(t0 + ms(at), ms(1000), ms(30_000));
        let mut p = Pulse {
            heard: Some(t0),
            ..Pulse::default()
        };
        assert_eq!(gone(&p, 29_000), None);
        assert!(gone(&p, 30_000).is_some(), "no answer for the lifetime");
        // an answer to a Publish of before a new subscription: the next answer clears it
        let none = SubscriptionActivity::PublishFailed(StatusCode::BadNoSubscription);
        p.activity(&none, t0 + ms(1000));
        assert_eq!(gone(&p, 4000), None);
        p.activity(&SubscriptionActivity::Publish, t0 + ms(4000));
        assert_eq!(gone(&p, 10_000), None);
        p.activity(&none, t0 + ms(10_000));
        p.activity(&none, t0 + ms(13_000));
        assert_eq!(gone(&p, 14_000).as_deref(), Some("BadNoSubscription"));
        let ended = Pulse {
            lost: Some(StatusCode::BadTimeout),
            ..Pulse::default()
        };
        assert_eq!(gone(&ended, 0).as_deref(), Some("BadTimeout"));
    }

    /// The server lost the subscription and tells only the next Publish
    /// (BadNoSubscription): the polls fail instead of repeating the last
    /// notification as good.
    #[cfg(feature = "sim")]
    #[tokio::test(flavor = "multi_thread")]
    async fn a_subscription_the_server_lost_fails_the_polls() {
        use crate::sim;
        use opcua::client::{services::DeleteSubscriptions, UARequest};
        let dir = std::env::temp_dir().join(format!("wyrm-opcua-lost-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        sim::ensure_server_cert(&dir).unwrap();
        let s = sim::spawn(sim::Options {
            pki_dir: dir.clone(),
            ..Default::default()
        })
        .await
        .unwrap();
        let map = |kv: &[(&str, Value)]| {
            Value::Map(
                kv.iter()
                    .map(|(k, v)| ((*k).to_owned(), v.clone()))
                    .collect(),
            )
        };
        use wyrm_link_sdk::driver::Params;
        let conn = Conn::from_value(&map(&[("endpoint", s.url().into())])).unwrap();
        let dev = Dev::from_value(&map(&[
            ("namespace_uri", sim::NS.into()),
            ("subscribe", Value::Bool(true)),
            ("publish_ms", Value::UInt(100)),
        ]))
        .unwrap();
        let p = Point::from_value(&map(&[("node_id", "s=Line1.Double".into())])).unwrap();
        let points = vec![("dbl".to_owned(), p)];
        let mut c = ClientSession::open(&conn).await.unwrap();
        assert!(c.poll_subscribed(&dev, &points).await[0].1.is_ok());
        let ids: Vec<u32> = c.subs.ids.values().copied().collect();
        assert_eq!(ids.len(), 1);
        DeleteSubscriptions::new(&c.session)
            .subscription_ids(ids)
            .send(c.session.channel())
            .await
            .unwrap();
        let until = Instant::now() + Duration::from_secs(20);
        let why = loop {
            match c.poll_subscribed(&dev, &points).await.remove(0).1 {
                Err(e) => break e.to_string(),
                Ok(_) => assert!(Instant::now() < until, "the last value stays good"),
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        };
        assert!(why.contains("subscription lost"), "{why}");
        drop(c);
        s.stop().await;
        let _ = std::fs::remove_dir_all(&dir);
    }
}
