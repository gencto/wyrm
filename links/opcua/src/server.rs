//! The OPC UA server kind (ADR 0066): a connection of kind `server` serves
//! its devices' points to OPC UA clients (SCADA, HMI, historians) as
//! variables, the way the Modbus slave serves registers (ADR 0024).
//!
//! Address space, in the server's own namespace (`namespace_uri`):
//! `Objects/<root_name>/<device>/<point>`. A point is a variable with the
//! point's `node_id` (no `ns=`/`nsu=` part, or `nsu=` of the server's
//! namespace), its `data_type` (`auto`: BaseDataType, the variant follows
//! the tree's value) and `array`; `writable` makes it writable for the
//! user that logs in with `username`/`password`. Anonymous sessions (with
//! `allow_anonymous`) read and subscribe only.
//!
//! Values come from the tree: a `~set` of a point is the value served
//! ([`Serving::set`], no I/O), converted to the variable's type and scaled
//! back (`raw = (v − offset) / scale`), lossy conversions refused like the
//! client's writes. A point the tree never set reads
//! `BadWaitingForInitialData`. A client's Write goes through a channel to
//! the connection's owner task ([`Serving::remote`],
//! [`Serving::apply_remote`]): one order with the tree's sets, the
//! framework publishes the new value, then the client gets `Good`. Reads
//! and subscriptions are answered by the library from the address space,
//! which only the owner task changes.

use crate::conv;
use crate::mirror::{self, Hub, Watch};
use crate::pki;
use crate::{DataType, Dev, OpcuaDriver, Point, Server};
use async_trait::async_trait;
use opcua::crypto::Thumbprint;
use opcua::crypto::{SecurityPolicy, X509};
use opcua::server::address_space::{AccessLevel, AddressSpace, VariableBuilder};
use opcua::server::authenticator::{
    user_pass_security_policy_id, user_pass_security_policy_uri, AuthManager, Password, UserToken,
};
use opcua::server::diagnostics::NamespaceMetadata;
use opcua::server::node_manager::memory::{
    InMemoryNodeManager, InMemoryNodeManagerBuilder, InMemoryNodeManagerImpl,
};
use opcua::server::node_manager::{
    MonitoredItemRef, ParsedReadValueId, RequestContext, ServerContext, WriteNode,
};
use opcua::server::{
    CreateMonitoredItem, ServerBuilder, ServerEndpoint, ServerHandle, ServerUserToken,
    ANONYMOUS_USER_TOKEN_ID,
};
use opcua::sync::RwLock;
use opcua::types::{
    AttributeId, DataTypeId, DataValue, Error, MessageSecurityMode, NodeClass, NodeId,
    NumericRange, ObjectId, StatusCode, TimestampsToReturn, UAString, UserTokenPolicy,
    UserTokenType, Variant, VariantScalarTypeId,
};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::net::IpAddr;
use std::path::PathBuf;
use std::sync::{Arc, Weak};
use std::time::Duration;
use subtle::ConstantTimeEq;
use tokio::net::TcpListener;
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;
use tokio::time::Instant;
use tracing::{debug, info, warn};
use wyrm_core::Value;
use wyrm_link_sdk::driver::params::field;
use wyrm_link_sdk::driver::{Changed, DriverError, Outcome, Outcomes, PointId, Remote, Served};
use wyrm_link_sdk::LinkError;

/// Bound on opening the server (the first open makes an RSA key, seconds
/// on a small board), on a tree set and on a server action.
pub const OPEN_TIMEOUT: Duration = Duration::from_secs(30);
/// How long a client's Write waits for the owner task.
const WRITE_WAIT: Duration = Duration::from_secs(5);
/// Client writes waiting for the owner task.
const QUEUE: usize = 64;
/// The user token id of the writer.
const WRITER: &str = "writer";
/// The user token id of the X.509 users (they have the writer's rights).
const X509_USERS: &str = "x509";
/// The policy id of an X.509 user token policy: the library's server
/// accepts a token only with this id (its own constant is private).
const POLICY_ID_X509: &str = "x509";
/// A wrong user name or password answers this late.
const LOGIN_DELAY: Duration = Duration::from_secs(1);
/// The name of our node manager.
const NM: &str = "wyrm";
/// The security policies of the secured endpoints.
const POLICIES: [SecurityPolicy; 3] = [
    SecurityPolicy::Basic256Sha256,
    SecurityPolicy::Aes128Sha256RsaOaep,
    SecurityPolicy::Aes256Sha256RsaPss,
];

/// `localhost`, `127.x`, `::1` (also in brackets).
pub fn is_loopback_host(h: &str) -> bool {
    let h = h.trim().trim_start_matches('[').trim_end_matches(']');
    h.eq_ignore_ascii_case("localhost") || h.parse::<IpAddr>().is_ok_and(|a| a.is_loopback())
}

/// `0.0.0.0` or `::`: every address.
fn is_unspecified(h: &str) -> bool {
    h.trim_start_matches('[')
        .trim_end_matches(']')
        .parse::<IpAddr>()
        .is_ok_and(|a| a.is_unspecified())
}

/// The DER of every certificate of param `client_certs_pem` (PEM blocks;
/// empty: none).
pub fn client_certs(text: &str) -> Result<Vec<Vec<u8>>, LinkError> {
    certs_of("client_certs_pem", text)
}

/// The DER of every certificate of param `name` (PEM blocks; empty: none).
pub fn certs_of(name: &str, text: &str) -> Result<Vec<Vec<u8>>, LinkError> {
    parse_pems(text).map_err(|e| LinkError::invalid_parameter(format!("{name}: {e}")))
}

fn parse_pems(text: &str) -> Result<Vec<Vec<u8>>, String> {
    const BEGIN: &str = "-----BEGIN CERTIFICATE-----";
    const END: &str = "-----END CERTIFICATE-----";
    let mut out = Vec::new();
    let mut rest = text.trim();
    while !rest.is_empty() {
        let Some((before, after)) = rest.split_once(BEGIN) else {
            return Err("expected PEM certificates (-----BEGIN CERTIFICATE-----)".into());
        };
        if !before.trim().is_empty() {
            return Err("text between the certificates".into());
        }
        let Some((body, tail)) = after.split_once(END) else {
            return Err("a certificate without its END line".into());
        };
        let n = out.len() + 1;
        let block = format!("{BEGIN}{body}{END}");
        let x = X509::from_pem(block.as_bytes()).map_err(|e| format!("certificate {n}: {e}"))?;
        out.push(x.to_der().map_err(|e| format!("certificate {n}: {e}"))?);
        rest = tail.trim();
    }
    Ok(out)
}

// ---------- users ----------

/// Who may open a session: anonymous (reads only), one writer by name
/// and password, and X.509 users with the writer's rights.
struct Auth {
    anonymous: bool,
    /// SHA-256 of the user name and of the password.
    writer: Option<([u8; 32], [u8; 32])>,
    /// The user certificates.
    users: Vec<X509>,
}

#[async_trait]
impl AuthManager for Auth {
    async fn authenticate_anonymous_token(&self, endpoint: &ServerEndpoint) -> Result<(), Error> {
        if self.anonymous && endpoint.user_token_ids.contains(ANONYMOUS_USER_TOKEN_ID) {
            Ok(())
        } else {
            Err(Error::new(
                StatusCode::BadIdentityTokenRejected,
                "anonymous sessions are not allowed",
            ))
        }
    }

    async fn authenticate_username_identity_token(
        &self,
        endpoint: &ServerEndpoint,
        username: &str,
        password: &Password,
    ) -> Result<UserToken, Error> {
        let ok = match &self.writer {
            Some((user, pass)) if endpoint.user_token_ids.contains(WRITER) => {
                let u = wyrm_core::hex::sha256(username.as_bytes());
                let p = wyrm_core::hex::sha256(password.get().as_bytes());
                // both compared, in constant time
                bool::from(u.ct_eq(user) & p.ct_eq(pass))
            }
            _ => false,
        };
        if ok {
            return Ok(UserToken(WRITER.to_owned()));
        }
        // a guess costs a second (per connection)
        tokio::time::sleep(LOGIN_DELAY).await;
        Err(Error::new(
            StatusCode::BadUserAccessDenied,
            "wrong user name or password",
        ))
    }

    /// The library has verified the token's signature with the user
    /// certificate's key (over the server certificate and nonce, with the
    /// policy of [`Auth::user_token_policies`]); the certificate must be
    /// one of `user_certs_pem` and within its validity dates.
    async fn authenticate_x509_identity_token(
        &self,
        endpoint: &ServerEndpoint,
        signing_thumbprint: &Thumbprint,
    ) -> Result<UserToken, Error> {
        let known = self
            .users
            .iter()
            .filter(|_| endpoint.user_token_ids.contains(X509_USERS))
            .find(|x| x.thumbprint() == *signing_thumbprint);
        if known.is_some_and(|x| {
            x.is_time_valid(&opcua::types::DateTime::now().as_chrono())
                .is_ok()
        }) {
            return Ok(UserToken(WRITER.to_owned()));
        }
        tokio::time::sleep(LOGIN_DELAY).await;
        Err(Error::new(
            StatusCode::BadIdentityTokenRejected,
            "unknown user certificate, or one outside its validity dates",
        ))
    }

    fn effective_user_access_level(
        &self,
        token: &UserToken,
        user_access_level: AccessLevel,
        _node_id: &NodeId,
    ) -> AccessLevel {
        if token.0 == WRITER {
            user_access_level
        } else {
            user_access_level - AccessLevel::CURRENT_WRITE
        }
    }

    fn user_token_policies(&self, endpoint: &ServerEndpoint) -> Vec<UserTokenPolicy> {
        let mut out = Vec::with_capacity(3);
        if self.anonymous && endpoint.user_token_ids.contains(ANONYMOUS_USER_TOKEN_ID) {
            out.push(UserTokenPolicy {
                policy_id: UAString::from("anonymous"),
                token_type: UserTokenType::Anonymous,
                issued_token_type: UAString::null(),
                issuer_endpoint_url: UAString::null(),
                security_policy_uri: UAString::null(),
            });
        }
        if self.writer.is_some() && endpoint.user_token_ids.contains(WRITER) {
            out.push(UserTokenPolicy {
                policy_id: user_pass_security_policy_id(endpoint),
                token_type: UserTokenType::UserName,
                issued_token_type: UAString::null(),
                issuer_endpoint_url: UAString::null(),
                security_policy_uri: user_pass_security_policy_uri(endpoint),
            });
        }
        if !self.users.is_empty() && endpoint.user_token_ids.contains(X509_USERS) {
            // The token is signed with this policy: the channel's, or
            // Basic256Sha256 on a plain (loopback) endpoint.
            let policy = match endpoint.security_policy() {
                SecurityPolicy::None | SecurityPolicy::Unknown => SecurityPolicy::Basic256Sha256,
                p => p,
            };
            out.push(UserTokenPolicy {
                policy_id: UAString::from(POLICY_ID_X509),
                token_type: UserTokenType::Certificate,
                issued_token_type: UAString::null(),
                issuer_endpoint_url: UAString::null(),
                security_policy_uri: UAString::from(policy.to_uri()),
            });
        }
        out
    }
}

// ---------- the node manager ----------

/// A client's Write of one variable's Value, for the owner task.
struct Ask {
    node: NodeId,
    value: Variant,
    at: Instant,
    reply: oneshot::Sender<StatusCode>,
}

enum Msg {
    Ask(Ask),
    /// The server stopped (why).
    Down(String),
}

/// Our part of the address space: the variables the owner task puts in,
/// and Writes handed to it.
pub struct Nodes {
    ns: NamespaceMetadata,
    tx: mpsc::Sender<Msg>,
    /// The mirror devices (weak: the hub holds the node manager).
    hub: Weak<Hub>,
}

#[async_trait]
impl InMemoryNodeManagerImpl for Nodes {
    async fn init(&self, _address_space: &mut AddressSpace, _context: ServerContext) {}

    fn name(&self) -> &str {
        NM
    }

    fn namespaces(&self) -> Vec<NamespaceMetadata> {
        vec![self.ns.clone()]
    }

    async fn read_values(
        &self,
        context: &RequestContext,
        address_space: &RwLock<AddressSpace>,
        nodes: &[&ParsedReadValueId],
        max_age: f64,
        timestamps_to_return: TimestampsToReturn,
    ) -> Vec<DataValue> {
        // A mirror variable is followed for a while and its first value
        // awaited, outside the address space lock.
        let mut full = HashSet::new();
        if let Some(h) = self.hub.upgrade() {
            let ids: Vec<&NodeId> = nodes.iter().map(|n| &n.node_id).collect();
            full = h.lease(&ids);
            h.first_values(&ids).await;
        }
        let a = address_space.read();
        nodes
            .iter()
            .map(|n| {
                if full.contains(&n.node_id) {
                    DataValue::new_now_status(Variant::Empty, StatusCode::BadResourceUnavailable)
                } else {
                    a.read(context, n, max_age, timestamps_to_return)
                }
            })
            .collect()
    }

    async fn create_value_monitored_items(
        &self,
        context: &RequestContext,
        address_space: &RwLock<AddressSpace>,
        items: &mut [&mut &mut CreateMonitoredItem],
    ) {
        let mut refused = HashSet::new();
        if let Some(h) = self.hub.upgrade() {
            let mut watched: Vec<NodeId> = Vec::new();
            for (i, it) in items.iter().enumerate() {
                let id = &it.item_to_monitor().node_id;
                match h.monitor(id, it.handle()) {
                    Watch::Yes => watched.push(id.clone()),
                    Watch::Full => {
                        refused.insert(i);
                    }
                    Watch::No => {}
                }
            }
            let ids: Vec<&NodeId> = watched.iter().collect();
            h.first_values(&ids).await;
        }
        let a = address_space.read();
        for (i, it) in items.iter_mut().enumerate() {
            if refused.contains(&i) {
                it.set_status(StatusCode::BadTooManyMonitoredItems);
                continue;
            }
            let value = a.read(context, it.item_to_monitor(), 0.0, TimestampsToReturn::Both);
            if value.status() != StatusCode::BadAttributeIdInvalid {
                it.set_initial_value(value);
            }
            it.set_status(StatusCode::Good);
        }
    }

    async fn delete_monitored_items(&self, _context: &RequestContext, items: &[&MonitoredItemRef]) {
        if let Some(h) = self.hub.upgrade() {
            for it in items {
                h.unmonitor(it.node_id(), it.handle());
            }
        }
    }

    async fn write(
        &self,
        context: &RequestContext,
        address_space: &RwLock<AddressSpace>,
        nodes_to_write: &mut [&mut WriteNode],
    ) -> Result<(), StatusCode> {
        // Checked under the lock (access levels, this user's included), sent
        // after it: the owner task takes the lock to serve the new value.
        let mut taken: Vec<(usize, NodeId, Variant)> = Vec::new();
        {
            let mut a = address_space.write();
            let type_tree = context.type_tree.read();
            for (i, w) in nodes_to_write.iter_mut().enumerate() {
                let node = match a.validate_node_write(context, w.value(), &*type_tree) {
                    Ok(n) => n,
                    Err(e) => {
                        w.set_status(e);
                        continue;
                    }
                };
                if node.node_class() != NodeClass::Variable
                    || w.value().attribute_id != AttributeId::Value
                {
                    w.set_status(StatusCode::BadNotWritable);
                } else if w.value().index_range != NumericRange::None {
                    w.set_status(StatusCode::BadWriteNotSupported);
                } else if let Some(v) = w.value().value.value.clone() {
                    taken.push((i, node.as_node().node_id().clone(), v));
                } else {
                    w.set_status(StatusCode::BadNothingToDo);
                }
            }
        }
        // The hub is asked without the address space lock: it takes that lock
        // while it holds its own.
        let hub = self.hub.upgrade();
        let (mirrored, asks): (Vec<_>, Vec<_>) = taken
            .into_iter()
            .partition(|(_, id, _)| hub.as_ref().is_some_and(|h| h.owns(id)));
        if let Some(h) = &hub {
            for (i, id, v) in mirrored {
                let code = h.write(&id, &v).await;
                if let Some(w) = nodes_to_write.get_mut(i) {
                    w.set_status(code);
                }
            }
        }
        let deadline = Instant::now() + WRITE_WAIT;
        let mut waits = Vec::with_capacity(asks.len());
        for (i, node, value) in asks {
            let (reply, rx) = oneshot::channel();
            let ask = Msg::Ask(Ask {
                node,
                value,
                at: Instant::now(),
                reply,
            });
            match tokio::time::timeout_at(deadline, self.tx.send(ask)).await {
                Ok(Ok(())) => waits.push((i, Some(rx))),
                Ok(Err(_)) => waits.push((i, None)),
                Err(_) => waits.push((i, None)),
            }
        }
        for (i, rx) in waits {
            let code = match rx {
                None => StatusCode::BadResourceUnavailable,
                Some(rx) => match tokio::time::timeout_at(deadline, rx).await {
                    Ok(Ok(code)) => code,
                    Ok(Err(_)) => StatusCode::BadResourceUnavailable,
                    Err(_) => StatusCode::BadTimeout,
                },
            };
            if let Some(w) = nodes_to_write.get_mut(i) {
                w.set_status(code);
            }
        }
        Ok(())
    }
}

pub(crate) type Nm = InMemoryNodeManager<Nodes>;

// ---------- the running server ----------

/// One served variable.
#[derive(Debug, Clone)]
struct Entry {
    dev: String,
    id: PointId,
    devp: Dev,
    point: Point,
    /// What the tree sees of the value served (`None`: never set).
    value: Option<Value>,
}

/// The running server of one connection (the driver's `Transport::Server`).
pub struct Serving {
    handle: ServerHandle,
    nm: Arc<Nm>,
    ns: u16,
    namespace_uri: String,
    root: NodeId,
    rx: mpsc::Receiver<Msg>,
    pending: Option<Ask>,
    /// Served variables by node id.
    points: HashMap<NodeId, Entry>,
    /// Device folders by device name.
    folders: HashMap<String, NodeId>,
    changed: Vec<Changed>,
    outcomes: Outcomes,
    note: Option<String>,
    /// The server's certificate store (for the actions).
    store: Option<PathBuf>,
    task: Option<JoinHandle<()>>,
    /// Keeps `rejected/` of the store bounded.
    _prune: Abort,
    /// The mirror devices.
    hub: Arc<Hub>,
}

impl Drop for Serving {
    fn drop(&mut self) {
        self.hub.shutdown();
        self.handle.cancel();
        if let Some(t) = self.task.take() {
            t.abort();
        }
    }
}

/// The host clients are told to connect to.
fn advertised(listen: &str) -> String {
    if is_unspecified(listen) {
        opcua::crypto::X509Data::computer_hostnames()
            .into_iter()
            .next()
            .unwrap_or_else(|| "localhost".to_owned())
    } else {
        listen
            .trim_start_matches('[')
            .trim_end_matches(']')
            .to_owned()
    }
}

/// `opc.tcp://host:port/` (an IPv6 address in brackets).
fn endpoint_url(host: &str, port: u16) -> String {
    if host.contains(':') {
        format!("opc.tcp://[{host}]:{port}/")
    } else {
        format!("opc.tcp://{host}:{port}/")
    }
}

impl Serving {
    pub async fn open(conn: &Server) -> Result<Serving, DriverError> {
        let p = &conn.p;
        let transport = |e: String| DriverError::Transport(e);
        let port = u16::try_from(p.listen_port).map_err(|e| transport(e.to_string()))?;
        let host = advertised(&p.listen_host);
        let Some(root) = conn.pki.clone() else {
            return Err(transport(
                "an OPC UA server needs the link's data_dir for its certificate".into(),
            ));
        };
        let store = {
            let mut hosts = vec![host.clone()];
            if !is_unspecified(&p.listen_host) {
                hosts.push(p.listen_host.trim().to_owned());
            }
            let uri = p.application_uri.clone();
            let pins = conn.clients.clone();
            tokio::task::spawn_blocking(move || pki::server_store(&root, &uri, &hosts, &pins))
                .await
                .map_err(|e| transport(e.to_string()))?
                .map_err(|e| transport(e.to_string()))?
        };
        let bind_host = p
            .listen_host
            .trim()
            .trim_start_matches('[')
            .trim_end_matches(']');
        let listener = TcpListener::bind((bind_host, port))
            .await
            .map_err(|e| transport(format!("listen on {}:{port}: {e}", p.listen_host)))?;
        let mut ids: Vec<&str> = Vec::with_capacity(3);
        if p.allow_anonymous {
            ids.push(ANONYMOUS_USER_TOKEN_ID);
        }
        if !p.username.is_empty() {
            ids.push(WRITER);
        }
        if !conn.users.is_empty() {
            ids.push(X509_USERS);
        }
        let (tx, rx) = mpsc::channel(QUEUE);
        let hub = Hub::new(conn.env.0.clone());
        let ns_meta = NamespaceMetadata {
            namespace_uri: p.namespace_uri.clone(),
            ..Default::default()
        };
        let nodes = {
            let tx = tx.clone();
            let meta = ns_meta.clone();
            let weak = Arc::downgrade(&hub);
            // as the library's own node managers register their namespace
            move |ctx: ServerContext, a: &mut AddressSpace| {
                let mut ns = meta;
                ns.namespace_index = ctx
                    .type_tree
                    .write()
                    .namespaces_mut()
                    .add_namespace(&ns.namespace_uri);
                a.add_namespace(&ns.namespace_uri, ns.namespace_index);
                Nodes { ns, tx, hub: weak }
            }
        };
        let auth = Auth {
            anonymous: p.allow_anonymous,
            writer: (!p.username.is_empty()).then(|| {
                (
                    wyrm_core::hex::sha256(p.username.as_bytes()),
                    wyrm_core::hex::sha256(conn.password.bytes()),
                )
            }),
            users: conn
                .users
                .iter()
                .filter_map(|der| X509::from_der(der).ok())
                .collect(),
        };
        let (server, handle) =
            build(conn, store.clone(), &host, port, auth, nodes, &ids).map_err(transport)?;
        let down = tx.clone();
        let task = tokio::spawn(async move {
            let why = match server.run_with(listener).await {
                Ok(()) => "the OPC UA server stopped".to_owned(),
                Err(e) => format!("the OPC UA server stopped: {e}"),
            };
            if down.send(Msg::Down(why)).await.is_err() {
                debug!("opc ua server stopped after its connection");
            }
        });
        let mut guard = Abort(Some(task));
        // The node managers are ready once the server runs.
        let started = Instant::now();
        let (nm, ns) = loop {
            if let (Some(nm), Some(ns)) = (
                handle.node_managers().get_by_name::<Nm>(NM),
                handle.get_namespace_index(&p.namespace_uri),
            ) {
                break (nm, ns);
            }
            if started.elapsed() > OPEN_TIMEOUT {
                return Err(transport("the OPC UA server did not start".into()));
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        };
        hub.attach(nm.clone(), handle.subscriptions().clone(), ns);
        let root_id = NodeId::new(ns, "wyrm:root");
        {
            let mut a = nm.address_space().write();
            a.add_folder(
                &root_id,
                p.root_name.as_str(),
                p.root_name.as_str(),
                &ObjectId::ObjectsFolder.into(),
            );
        }
        let note = note_of(conn);
        if let Some(n) = &note {
            warn!(listen = %p.listen_host, port, "opc ua server: {n}");
        }
        info!(listen = %p.listen_host, port, "opc ua server listening");
        let prune = Abort(Some(tokio::spawn(prune_rejected(store.clone()))));
        Ok(Serving {
            handle,
            nm,
            ns,
            namespace_uri: p.namespace_uri.clone(),
            root: root_id,
            rx,
            pending: None,
            points: HashMap::new(),
            folders: HashMap::new(),
            changed: Vec::new(),
            outcomes: Outcomes::default(),
            note,
            store: Some(store),
            task: guard.0.take(),
            _prune: prune,
            hub,
        })
    }

    pub fn note(&self) -> Option<String> {
        self.note.clone()
    }

    pub fn take_outcomes(&mut self) -> Outcomes {
        std::mem::take(&mut self.outcomes)
    }

    /// The changes since the last call, each point once with its last value.
    pub fn take_changed(&mut self) -> Vec<Changed> {
        let mut seen = HashSet::new();
        let mut last: Vec<Changed> = std::mem::take(&mut self.changed)
            .into_iter()
            .rev()
            .filter(|(dev, id, _)| seen.insert((dev.clone(), id.clone())))
            .collect();
        last.reverse();
        last
    }

    /// The node id a point is served at (the server's namespace only).
    fn node_of(&self, p: &Point) -> Result<NodeId, String> {
        if let opcua::types::Identifier::String(s) = &p.node.id {
            if s.as_ref().starts_with("wy/") {
                return Err(format!(
                    "node id {}: string ids that start with wy/ are the mirrors' (tree keys)",
                    p.p.node_id
                ));
            }
        }
        match &p.node.ns {
            conv::Ns::Device => Ok(NodeId::new(self.ns, p.node.id.clone())),
            conv::Ns::Uri(u) if *u == self.namespace_uri => {
                Ok(NodeId::new(self.ns, p.node.id.clone()))
            }
            _ => Err(format!(
                "node id {}: a served node id takes no ns= part (or nsu= of the server's \
                 namespace {})",
                p.p.node_id, self.namespace_uri
            )),
        }
    }

    /// The devices and points to serve. A device whose node ids cannot be
    /// served (another namespace, one taken by another point or a folder)
    /// is refused whole. A variable whose point is new or changed starts
    /// without a value (the framework writes the tree's next); the others
    /// keep what they serve.
    pub fn serve(&mut self, devs: &[Served<'_, OpcuaDriver>]) -> Vec<(String, String)> {
        let mut refused = Vec::new();
        let mut want: HashMap<NodeId, Entry> = HashMap::new();
        let mut folders: HashMap<String, NodeId> = HashMap::new();
        let mut mirrors: Vec<(String, mirror::Spec, NodeId)> = Vec::new();
        for d in devs {
            let folder = NodeId::new(self.ns, format!("wyrm:dev:{}", d.name));
            match self.mirror_of(d, &mirrors) {
                Err(e) => {
                    refused.push((d.name.to_owned(), e));
                    continue;
                }
                Ok(Some(spec)) => {
                    folders.insert(d.name.to_owned(), folder.clone());
                    mirrors.push((d.name.to_owned(), spec, folder));
                    continue;
                }
                Ok(None) => {}
            }
            let mut mine: Vec<(NodeId, Entry)> = Vec::with_capacity(d.points.len());
            let mut why = None;
            for (id, p) in d.points {
                let node = match self.node_of(p) {
                    Ok(n) => n,
                    Err(e) => {
                        why = Some(e);
                        break;
                    }
                };
                let taken = node == self.root
                    || node == folder
                    || want.contains_key(&node)
                    || folders.values().any(|f| *f == node)
                    || mine.iter().any(|(n, _)| *n == node);
                if taken {
                    why = Some(format!(
                        "node id {} of point {id} is served by another point or folder",
                        p.p.node_id
                    ));
                    break;
                }
                mine.push((
                    node,
                    Entry {
                        dev: d.name.to_owned(),
                        id: id.clone(),
                        devp: d.dev.clone(),
                        point: p.clone(),
                        value: None,
                    },
                ));
            }
            if want.contains_key(&folder) {
                why = Some("its folder's node id is a point's node id".into());
            }
            match why {
                Some(e) => refused.push((d.name.to_owned(), e)),
                None => {
                    folders.insert(d.name.to_owned(), folder);
                    want.extend(mine);
                }
            }
        }
        // What stays as it was keeps its variable and value.
        let mut keep: HashSet<NodeId> = HashSet::new();
        for (node, e) in &mut want {
            if let Some(old) = self.points.get(node) {
                let same = old.dev == e.dev
                    && old.id == e.id
                    && old.devp == e.devp
                    && old.point == e.point
                    && self.folders.get(&e.dev) == folders.get(&e.dev);
                if same {
                    e.value = old.value.clone();
                    keep.insert(node.clone());
                }
            }
        }
        {
            // a variable that goes reads BadNodeIdUnknown first: its
            // monitored items are told (ADR 0066 amendment)
            let gone: Vec<(&NodeId, Option<&NumericRange>, DataValue)> = self
                .points
                .keys()
                .filter(|n| !keep.contains(*n))
                .map(|n| (n, None, removed()))
                .collect();
            if !gone.is_empty() {
                if let Err(e) = self
                    .nm
                    .set_values(self.handle.subscriptions(), gone.into_iter())
                {
                    debug!("opc ua server: removed variables: {e}");
                }
            }
            let mut a = self.nm.address_space().write();
            for node in self.points.keys().filter(|n| !keep.contains(*n)) {
                a.delete(node, true);
            }
            for (dev, f) in &self.folders {
                if folders.get(dev) != Some(f) {
                    a.delete(f, true);
                }
            }
            for (dev, f) in &folders {
                if self.folders.get(dev) != Some(f) {
                    a.add_folder(f, dev.as_str(), dev.as_str(), &self.root);
                }
            }
            for (node, e) in want.iter().filter(|(n, _)| !keep.contains(*n)) {
                let Some(folder) = folders.get(&e.dev) else {
                    continue;
                };
                variable(node, e)
                    .organized_by(folder.clone())
                    .insert(&mut *a);
            }
        }
        let fresh: Vec<(&NodeId, Option<&NumericRange>, DataValue)> = want
            .keys()
            .filter(|n| !keep.contains(*n))
            .map(|n| (n, None, waiting()))
            .collect();
        if let Err(e) = self
            .nm
            .set_values(self.handle.subscriptions(), fresh.into_iter())
        {
            warn!("opc ua server: new variables: {e}");
        }
        for e in want.values() {
            if let Some(v) = &e.value {
                self.changed.push((e.dev.clone(), e.id.clone(), v.clone()));
            }
        }
        self.points = want;
        self.folders = folders;
        self.hub.plan(mirrors);
        refused
    }

    /// The mirror of device `d` (`None`: a device of points), or why it
    /// is refused: no read grant, points beside a mirror, a prefix that
    /// overlaps another mirror's of this server.
    fn mirror_of(
        &self,
        d: &Served<'_, OpcuaDriver>,
        planned: &[(String, mirror::Spec, NodeId)],
    ) -> Result<Option<mirror::Spec>, String> {
        let Some(spec) = mirror::spec_of(d.dev, self.hub.env()).map_err(|e| e.0)? else {
            return Ok(None);
        };
        if !d.points.is_empty() {
            return Err("a mirror device serves its prefix and has no points".into());
        }
        if let Some((other, _, _)) = planned
            .iter()
            .find(|(_, s, _)| mirror::overlaps(&s.prefix, &spec.prefix))
        {
            return Err(format!(
                "mirror {} overlaps the mirror of device {other}",
                spec.prefix
            ));
        }
        Ok(Some(spec))
    }

    /// A value set in the tree: the value served. Refused, changing
    /// nothing, for a point not served and a value that does not fit the
    /// variable's type.
    pub fn set(&mut self, dev: &Dev, id: &str, p: &Point, v: &Value) -> Result<(), DriverError> {
        let node = self.node_of(p).map_err(DriverError::Point)?;
        match self.points.get(&node) {
            Some(e) if e.id == id && e.devp == *dev && e.point == *p => {}
            _ => return Err(DriverError::Point("the point is not served".into())),
        }
        self.serve_value(&node, v).map_err(DriverError::Point)
    }

    /// Serve tree value `v` at `node`; `changed` gets what a client reads,
    /// as the tree sees it.
    fn serve_value(&mut self, node: &NodeId, v: &Value) -> Result<(), String> {
        let Some(e) = self.points.get_mut(node) else {
            return Err("the point is not served".into());
        };
        let p = &e.point.p;
        let text = |e: conv::ConvError| e.to_string();
        let raw = conv::unscale(v, p.scale, p.offset).map_err(text)?;
        let variant = match scalar_type(p.data_type) {
            None => auto_variant(&raw)?,
            Some(t) => conv::to_variant(&raw, t, p.array).map_err(text)?,
        };
        let seen = conv::to_value(&variant)
            .and_then(|v| conv::scale(v, p.scale, p.offset))
            .map_err(text)?;
        self.nm
            .set_value(
                self.handle.subscriptions(),
                node,
                None,
                DataValue::new_now(variant),
            )
            .map_err(|c| format!("serve: {c}"))?;
        e.value = Some(seen.clone());
        self.changed.push((e.dev.clone(), e.id.clone(), seen));
        Ok(())
    }

    /// Wait for the next client Write (cancel-safe: only the receipt is
    /// awaited, and a request is kept once taken). One whose client stopped
    /// waiting is dropped.
    pub async fn remote(&mut self) -> Result<(), DriverError> {
        if self.pending.is_some() {
            return Ok(());
        }
        loop {
            match self.rx.recv().await {
                Some(Msg::Ask(a)) if a.reply.is_closed() => {
                    debug!("opc ua write dropped: its client gave up");
                }
                Some(Msg::Ask(a)) => {
                    self.pending = Some(a);
                    return Ok(());
                }
                Some(Msg::Down(why)) => return Err(DriverError::Transport(why)),
                None => return Err(DriverError::Transport("server stopped".into())),
            }
        }
    }

    /// Answer the Write [`Serving::remote`] took. One received before
    /// `since` (the start of the plan in force) was asked of an older plan:
    /// busy, nothing applied. The reply goes out in [`Remote::done`].
    pub fn apply_remote(&mut self, since: Instant) -> Remote {
        let idle = Remote {
            dev: None,
            done: None,
        };
        let Some(Ask {
            node,
            value,
            at,
            reply,
        }) = self.pending.take()
        else {
            return idle;
        };
        if reply.is_closed() {
            return idle;
        }
        let dev = self.points.get(&node).map(|e| e.dev.clone());
        let code = if at < since {
            debug!("opc ua write of an older plan: busy");
            StatusCode::BadResourceUnavailable
        } else {
            self.client_write(&node, &value)
        };
        if code.is_good() {
            self.outcomes.push(Outcome::Reply(at.elapsed()));
        } else {
            self.outcomes.push(Outcome::Exception(at.elapsed()));
        }
        Remote {
            dev,
            done: Some(Box::new(move || {
                if reply.send(code).is_err() {
                    debug!("opc ua write answered after its client gave up");
                }
            })),
        }
    }

    /// A client's value for `node`, as the tree would set it.
    fn client_write(&mut self, node: &NodeId, value: &Variant) -> StatusCode {
        let Some(e) = self.points.get(node) else {
            return StatusCode::BadNodeIdUnknown;
        };
        if !e.point.p.writable {
            return StatusCode::BadNotWritable;
        }
        let (dev, id) = (e.dev.clone(), e.id.clone());
        let p = &e.point.p;
        let tree = conv::to_value(value).and_then(|v| conv::scale(v, p.scale, p.offset));
        let r = tree
            .map_err(|e| e.to_string())
            .and_then(|v| self.serve_value(node, &v));
        match r {
            Ok(()) => {
                info!(dev = %dev, point = %id, "opc ua client wrote a point");
                StatusCode::Good
            }
            Err(why) => {
                debug!(dev = %dev, point = %id, "opc ua client write refused: {why}");
                StatusCode::BadTypeMismatch
            }
        }
    }

    /// The server actions (ADR 0066): `rejected_clients`, `trust_client`.
    pub async fn invoke(
        &mut self,
        device: Option<&str>,
        action: &str,
        args: &BTreeMap<String, Value>,
    ) -> Result<Value, LinkError> {
        if action == "mirror_status" {
            let dev = device.unwrap_or_default();
            return self
                .hub
                .status(dev)
                .ok_or_else(|| LinkError::not_found(format!("device {dev} is no running mirror")));
        }
        let Some(store) = self.store.clone() else {
            return Err(LinkError::not_supported("no certificate store"));
        };
        let io = |e: String| LinkError::internal(e);
        let store_err = |e: pki::StoreError| LinkError::internal(e.to_string());
        match action {
            "rejected_clients" => {
                let list = tokio::task::spawn_blocking(move || pki::rejected(&store))
                    .await
                    .map_err(|e| io(e.to_string()))?
                    .map_err(store_err)?;
                Ok(Value::Array(
                    list.into_iter()
                        .map(|r| {
                            Value::Map(BTreeMap::from([
                                ("file".to_owned(), Value::Str(r.file)),
                                ("thumbprint".to_owned(), Value::Str(r.thumbprint)),
                            ]))
                        })
                        .collect(),
                ))
            }
            "trust_client" => {
                let thumb = field::string(args, "thumbprint")?.trim().to_owned();
                if !wyrm_core::hex::is_hex(&thumb, 20) {
                    return Err(LinkError::invalid_parameter(
                        "thumbprint: expected the hex thumbprint of a rejected certificate",
                    ));
                }
                let moved =
                    tokio::task::spawn_blocking(move || pki::trust_rejected(&store, &thumb))
                        .await
                        .map_err(|e| io(e.to_string()))?
                        .map_err(store_err)?;
                if moved {
                    info!("opc ua server: a rejected client certificate is trusted now");
                    Ok(Value::Map(BTreeMap::from([(
                        "trusted".to_owned(),
                        Value::Bool(true),
                    )])))
                } else {
                    Err(LinkError::not_found(
                        "no rejected certificate with that thumbprint",
                    ))
                }
            }
            _ => Err(LinkError::not_supported(format!("action {action}"))),
        }
    }
}

/// The library's server of a connection (no I/O: the listener is bound by
/// the caller).
fn build(
    conn: &Server,
    store: PathBuf,
    host: &str,
    port: u16,
    auth: Auth,
    nodes: impl FnOnce(ServerContext, &mut AddressSpace) -> Nodes + Send + Sync + 'static,
    ids: &[&str],
) -> Result<(opcua::server::Server, ServerHandle), String> {
    let p = &conn.p;
    let mut b = ServerBuilder::new()
        .application_name("WYRM OPC UA Server")
        .application_uri(p.application_uri.clone())
        .product_uri("urn:wyrm:opcua")
        .create_sample_keypair(false)
        .pki_dir(store)
        .certificate_path("own/cert.der")
        .private_key_path("private/private.pem")
        .trust_client_certs(p.trust_all_clients)
        .host(host)
        .port(port)
        .discovery_urls(vec![endpoint_url(host, port)])
        .max_sessions(usize::try_from(p.max_sessions).unwrap_or(usize::MAX))
        .with_authenticator(Arc::new(auth))
        .with_node_manager(InMemoryNodeManagerBuilder::new(nodes));
    if !p.username.is_empty() {
        // The library checks that an endpoint's token ids exist; [`Auth`]
        // checks the user, so the password is not kept here.
        b = b.add_user_token(WRITER, ServerUserToken::user_pass(p.username.as_str(), "-"));
    }
    if !conn.users.is_empty() {
        // As for the writer: [`Auth`] checks the certificate, no file here.
        b = b.add_user_token(
            X509_USERS,
            ServerUserToken::x509("x509", std::path::Path::new("-")),
        );
    }
    if p.security_mode == crate::Mode::None {
        b = b.add_endpoint(
            "none",
            ("/", SecurityPolicy::None, MessageSecurityMode::None, ids),
        );
    } else {
        for policy in POLICIES {
            if p.security_mode == crate::Mode::Sign {
                b = b.add_endpoint(
                    format!("{}_sign", policy.to_str()),
                    ("/", policy, MessageSecurityMode::Sign, ids),
                );
            }
            b = b.add_endpoint(
                format!("{}_encrypt", policy.to_str()),
                ("/", policy, MessageSecurityMode::SignAndEncrypt, ids),
            );
        }
    }
    b.build()
}

/// Aborts the server task if `open` is dropped half-way.
struct Abort(Option<JoinHandle<()>>);

/// How often the refused client certificates are counted.
const PRUNE: Duration = Duration::from_secs(10);

/// The library keeps every client certificate it refuses: only the newest
/// [`pki::MAX_REJECTED`] stay.
async fn prune_rejected(store: PathBuf) {
    let mut tick = tokio::time::interval(PRUNE);
    loop {
        tick.tick().await;
        let store = store.clone();
        match tokio::task::spawn_blocking(move || pki::prune_rejected(&store)).await {
            Ok(Ok(0)) => {}
            Ok(Ok(n)) => debug!("opc ua server: {n} old rejected client certificates removed"),
            Ok(Err(e)) => warn!("opc ua server: rejected client certificates: {e}"),
            Err(e) => warn!("opc ua server: rejected client certificates: {e}"),
        }
    }
}

impl Drop for Abort {
    fn drop(&mut self) {
        if let Some(t) = self.0.take() {
            t.abort();
        }
    }
}

/// What the connection's `status` shows as `attr.warning`.
fn note_of(conn: &Server) -> Option<String> {
    let p = &conn.p;
    let mut notes = Vec::new();
    if p.trust_all_clients {
        notes.push("every client certificate is trusted (commissioning)".to_owned());
    }
    if p.allow_anonymous && !is_loopback_host(&p.listen_host) {
        notes.push(format!(
            "anonymous clients on {} read every served value",
            p.listen_host
        ));
    }
    (!notes.is_empty()).then(|| notes.join("; "))
}

/// A variable without a value yet (an empty variant: the library keeps the
/// status of a value only).
pub(crate) fn waiting() -> DataValue {
    DataValue {
        value: Some(Variant::Empty),
        status: Some(StatusCode::BadWaitingForInitialData),
        ..Default::default()
    }
}

/// The variant of a tree value for a variable of variant type `ty`
/// (`None`: follows the value, as `auto`).
pub(crate) fn variant_of(
    ty: Option<VariantScalarTypeId>,
    v: &Value,
) -> Result<Variant, mirror::Refused> {
    match ty {
        None => auto_variant(v),
        Some(t) => conv::to_variant(v, t, false).map_err(|e| e.to_string()),
    }
    .map_err(mirror::Refused)
}

/// The last value of a variable that is taken away.
pub(crate) fn removed() -> DataValue {
    DataValue {
        value: Some(Variant::Empty),
        status: Some(StatusCode::BadNodeIdUnknown),
        server_timestamp: Some(opcua::types::DateTime::now()),
        ..Default::default()
    }
}

/// The variable of a served point.
fn variable(node: &NodeId, e: &Entry) -> VariableBuilder {
    let p = &e.point.p;
    let mut access = AccessLevel::CURRENT_READ;
    if p.writable {
        access |= AccessLevel::CURRENT_WRITE;
    }
    let mut v = VariableBuilder::new(node, e.id.as_str(), e.id.as_str())
        .access_level(access)
        .user_access_level(access);
    if !p.unit.is_empty() {
        v = v.description(format!("unit: {}", p.unit));
    }
    match scalar_type(p.data_type) {
        None => v.data_type(DataTypeId::BaseDataType).value_rank(-2),
        Some(t) => {
            let v = v.data_type(data_type_id(t));
            if p.array {
                v.value_rank(1).array_dimensions(&[0])
            } else {
                v.value_rank(-1)
            }
        }
    }
}

/// The variant type of a data type (`None`: auto).
fn scalar_type(t: DataType) -> Option<VariantScalarTypeId> {
    use VariantScalarTypeId as T;
    Some(match t {
        DataType::Auto => return None,
        DataType::Boolean => T::Boolean,
        DataType::SByte => T::SByte,
        DataType::Byte => T::Byte,
        DataType::Int16 => T::Int16,
        DataType::UInt16 => T::UInt16,
        DataType::Int32 => T::Int32,
        DataType::UInt32 => T::UInt32,
        DataType::Int64 => T::Int64,
        DataType::UInt64 => T::UInt64,
        DataType::Float => T::Float,
        DataType::Double => T::Double,
        DataType::String => T::String,
        DataType::DateTime => T::DateTime,
        DataType::ByteString => T::ByteString,
    })
}

pub(crate) fn data_type_id(t: VariantScalarTypeId) -> DataTypeId {
    use VariantScalarTypeId as T;
    match t {
        T::Boolean => DataTypeId::Boolean,
        T::SByte => DataTypeId::SByte,
        T::Byte => DataTypeId::Byte,
        T::Int16 => DataTypeId::Int16,
        T::UInt16 => DataTypeId::UInt16,
        T::Int32 => DataTypeId::Int32,
        T::UInt32 => DataTypeId::UInt32,
        T::Int64 => DataTypeId::Int64,
        T::UInt64 => DataTypeId::UInt64,
        T::Float => DataTypeId::Float,
        T::String => DataTypeId::String,
        T::DateTime => DataTypeId::DateTime,
        T::ByteString => DataTypeId::ByteString,
        _ => DataTypeId::Double,
    }
}

/// The variant of a tree value under `auto`: bool → Boolean, a negative
/// integer → Int64, another → UInt64, float → Double, text → String, bytes
/// → ByteString, null → empty; an array of one of these (integers and
/// floats mixed → Double). A map is refused.
fn auto_variant(v: &Value) -> Result<Variant, String> {
    use VariantScalarTypeId as T;
    let kind =
        |x: &Value| -> Result<T, String> {
            Ok(match x {
                Value::Bool(_) => T::Boolean,
                Value::Int(_) => T::Int64,
                Value::UInt(_) => T::UInt64,
                Value::Float(_) => T::Double,
                Value::Str(_) => T::String,
                Value::Bytes(_) => T::ByteString,
                _ => return Err(
                    "a served value is a bool, a number, a text, bytes or an array of one of them"
                        .into(),
                ),
            })
        };
    match v {
        Value::Null => Ok(Variant::Empty),
        Value::Array(items) => {
            let mut t: Option<T> = None;
            for x in items {
                let k = kind(x)?;
                t = Some(match (t, k) {
                    (None, k) => k,
                    (Some(a), b) if a == b => a,
                    (Some(a), b) if is_number(a) && is_number(b) => T::Double,
                    _ => return Err("an array of mixed types cannot be served".into()),
                });
            }
            conv::to_variant(v, t.unwrap_or(T::Double), true).map_err(|e| e.to_string())
        }
        x => conv::to_variant(x, kind(x)?, false).map_err(|e| e.to_string()),
    }
}

fn is_number(t: VariantScalarTypeId) -> bool {
    matches!(
        t,
        VariantScalarTypeId::Int64 | VariantScalarTypeId::UInt64 | VariantScalarTypeId::Double
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts() {
        assert!(is_loopback_host("127.0.0.1"));
        assert!(is_loopback_host("localhost"));
        assert!(is_loopback_host("[::1]"));
        assert!(!is_loopback_host("0.0.0.0"));
        assert!(!is_loopback_host("10.0.0.5"));
        assert!(is_unspecified("0.0.0.0") && is_unspecified("::"));
        assert_eq!(endpoint_url("::1", 4840), "opc.tcp://[::1]:4840/");
        assert_eq!(endpoint_url("plc", 4841), "opc.tcp://plc:4841/");
    }

    #[test]
    fn auto_variants() {
        assert_eq!(auto_variant(&Value::Bool(true)), Ok(Variant::Boolean(true)));
        assert_eq!(auto_variant(&Value::Int(-3)), Ok(Variant::Int64(-3)));
        assert_eq!(auto_variant(&Value::UInt(3)), Ok(Variant::UInt64(3)));
        assert_eq!(auto_variant(&Value::Float(1.5)), Ok(Variant::Double(1.5)));
        assert_eq!(auto_variant(&Value::Null), Ok(Variant::Empty));
        let mixed = Value::Array(vec![Value::UInt(1), Value::Float(2.5)]);
        assert_eq!(
            conv::to_value(&auto_variant(&mixed).unwrap()).unwrap(),
            Value::Array(vec![Value::Float(1.0), Value::Float(2.5)])
        );
        assert!(auto_variant(&Value::Array(vec![Value::UInt(1), Value::Str("x".into())])).is_err());
        assert!(auto_variant(&Value::Map(BTreeMap::new())).is_err());
    }

    #[test]
    fn pems() {
        assert_eq!(parse_pems("  ").unwrap(), Vec::<Vec<u8>>::new());
        assert!(parse_pems("hello").is_err());
        assert!(parse_pems("-----BEGIN CERTIFICATE-----\nAAAA").is_err());
    }
}
