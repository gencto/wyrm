//! The link registry: control-plane state persisted with `wyrm-state`.

use crate::acl::Section;
use crate::control::OwnLink;
use crate::logs::LogLevel;
use minicbor::{Decode, Encode};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use wyrm_core::keyspace::{self, validate_segment};
use wyrm_core::profile::{self, ProfileDef};

/// Why a name is no link id. The text is shown as it is by many callers, in
/// this crate and outside it (`wyrmd.json5` errors, package manifests,
/// action answers).
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum LinkIdError {
    /// No key segment.
    #[error("link id: {0}")]
    Segment(#[source] keyspace::KeyError),
    /// `.`, `..` or a hidden directory name; holds the id.
    #[error("link id {0:?} may not start with '.'")]
    Dot(String),
    /// A name the broker keeps for itself; holds the id.
    #[error("link id {0:?} is reserved")]
    Reserved(String),
}

/// An action that names a link id that is none: `InvalidParameter`.
impl From<LinkIdError> for wyrm_link_sdk::LinkError {
    fn from(e: LinkIdError) -> Self {
        wyrm_link_sdk::LinkError::invalid_parameter(e.to_string())
    }
}

/// For two steps of [`wyrm_state::State::apply`] only (`install_link`,
/// `quarantine_seen`): that trait fixes their error as `String`, and
/// `validate_link_id(id)?` reads there as before. Every other
/// caller keeps the type (`LinkError::from`, `InstallError::LinkId`,
/// `RestoreError::LinkId`); docs/rust-rules.md rule 8, "Left as text on
/// purpose".
impl From<LinkIdError> for String {
    fn from(e: LinkIdError) -> Self {
        e.to_string()
    }
}

/// A link id is a key segment, a certificate CN and a directory name under
/// `data_dir/links`: no leading `.` (rejects `.` and `..`), no reserved names.
pub fn validate_link_id(id: &str) -> Result<(), LinkIdError> {
    validate_segment(id).map_err(LinkIdError::Segment)?;
    if id.starts_with('.') {
        return Err(LinkIdError::Dot(id.to_owned()));
    }
    if ReservedId::from_name(id).is_some() {
        return Err(LinkIdError::Reserved(id.to_owned()));
    }
    Ok(())
}

wyrm_core::name_enum! {
    /// Ids no link has, a stored one neither.
    enum ReservedId as "reserved link id" without codec {
        Admin => "admin",
        Broker => "broker",
        Dataflows => "dataflows",
    }
}

/// [`validate_link_id`] for a link that does not exist yet. The ids of the broker's own
/// links ([`OwnLink`]) were taken by a later broker version and are refused for new links
/// only: a link stored under one still replays (`storage`: spec 01 0.2.2, ADR 0017;
/// `scheduler`: the embedded scheduler, ADR 0022; `dql`: ADR 0025; `alarm`: ADR 0034).
/// `uplink` is free again: the platform links are ordinary links (ADR 0074).
pub fn validate_new_link_id(id: &str) -> Result<(), LinkIdError> {
    validate_link_id(id)?;
    if OwnLink::from_name(id).is_some() {
        return Err(LinkIdError::Reserved(id.to_owned()));
    }
    Ok(())
}

/// Certificate CN of a downstream broker (ADR 0015): `broker:<site>`.
pub fn broker_cn(site: &str) -> String {
    format!("broker:{site}")
}

/// The site of a `broker:<site>` CN.
pub fn broker_site(cn: &str) -> Option<&str> {
    cn.strip_prefix("broker:")
        .filter(|s| validate_segment(s).is_ok())
}

wyrm_core::name_enum! {
    /// How a link runs (wiki "Режими розгортання").
    #[derive(Serialize, Deserialize, Encode, Decode)]
    #[cbor(index_only)]
    pub enum Mode as "link mode" without codec {
        /// In-process, started by the broker.
        #[n(0)]
        Embedded => "embedded",
        /// Child process supervised by the broker (mTLS client, CN = link id).
        #[n(1)]
        Process => "process",
        /// Runs elsewhere (MCU, remote host) with a CA-issued certificate.
        #[n(2)]
        External => "external",
    }
}

impl Mode {
    /// Connects over the network with its own certificate (gets an ACL rule).
    pub fn is_remote(self) -> bool {
        !matches!(self, Mode::Embedded)
    }
}

/// Where a registry entry came from: `wyrmd.json5` entries follow the file,
/// runtime entries follow `sys/links/~act/*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Encode, Decode)]
#[cbor(index_only)]
pub enum Origin {
    #[n(0)]
    Config,
    #[n(1)]
    Runtime,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Encode, Decode)]
pub struct LinkDef {
    #[n(0)]
    pub id: String,
    #[n(1)]
    pub driver: String,
    #[n(2)]
    pub mode: Mode,
    /// `~def.params` as canonical CBOR (a `Value` map).
    #[n(3)]
    #[cbor(with = "minicbor::bytes")]
    pub params: Vec<u8>,
    /// argon2id PHC string of the link token; empty for embedded links.
    #[n(4)]
    pub token_hash: String,
    #[n(5)]
    pub rev: u32,
    #[n(6)]
    pub origin: Origin,
    /// Unix seconds.
    #[n(7)]
    pub created: u64,
    /// Name for people (`sys/links/<id>` display); the id stays the
    /// certificate CN.
    #[n(8)]
    #[serde(default)]
    pub display: Option<String>,
    /// Gateway role that Authorize `group` gave `write` on this link's
    /// branch; that one grant is revoked with the link.
    #[n(9)]
    #[serde(default)]
    pub granted: Option<String>,
    /// Log level of this link (by its name, as the `String` it was); `None`: the
    /// broker's (embedded) or the process default.
    #[n(10)]
    #[serde(default)]
    pub log_level: Option<LogLevel>,
    /// What this link may reach as a requester (as DSA `isRequester`):
    /// `(path, Perm code)`, the path a node key prefix with `{site}`.
    #[n(11)]
    #[cbor(default)]
    #[serde(default)]
    pub grants: Vec<LinkGrant>,
}

/// One requester grant of a link, or one a package asks for: a node key
/// prefix (`{site}` for the site) and its level.
///
/// Stored as before, the pair `(path, level code)`, so older WAL records and
/// snapshots open unchanged (registry SCHEMA stays). A code this build does
/// not know refuses the record, so the store does not open: a grant is never
/// dropped on read (typing audit 2026-11-15, T4; as the gateway's role
/// grants since #108, ADR 0029 item 12).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LinkGrant {
    pub path: String,
    pub perm: wyrm_core::Perm,
}

impl LinkGrant {
    pub fn new(path: impl Into<String>, perm: wyrm_core::Perm) -> Self {
        Self {
            path: path.into(),
            perm,
        }
    }
}

fn unknown_grant_code(path: &str, code: u8) -> String {
    format!("link grant on {path}: unknown level code {code} (written by a newer WYRM?)")
}

impl<C> minicbor::Encode<C> for LinkGrant {
    fn encode<W: minicbor::encode::Write>(
        &self,
        e: &mut minicbor::Encoder<W>,
        _ctx: &mut C,
    ) -> Result<(), minicbor::encode::Error<W::Error>> {
        e.array(2)?.str(&self.path)?.u8(self.perm.code())?;
        Ok(())
    }
}

impl<'b, C> minicbor::Decode<'b, C> for LinkGrant {
    fn decode(
        d: &mut minicbor::Decoder<'b>,
        _ctx: &mut C,
    ) -> Result<Self, minicbor::decode::Error> {
        if d.array()? != Some(2) {
            return Err(minicbor::decode::Error::message(
                "link grant: [path, level code] expected",
            ));
        }
        let path = d.str()?.to_owned();
        let code = d.u8()?;
        let perm = wyrm_core::Perm::try_from(code)
            .map_err(|c| minicbor::decode::Error::message(unknown_grant_code(&path, c)))?;
        Ok(Self { path, perm })
    }
}

impl Serialize for LinkGrant {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        (&self.path, self.perm.code()).serialize(s)
    }
}

impl<'de> Deserialize<'de> for LinkGrant {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let (path, code) = <(String, u8)>::deserialize(d)?;
        let perm = wyrm_core::Perm::try_from(code)
            .map_err(|c| serde::de::Error::custom(unknown_grant_code(&path, c)))?;
        Ok(Self { path, perm })
    }
}

/// Highest level a link grant gives: `config` stays with people.
pub const MAX_LINK_GRANT: wyrm_core::Perm = wyrm_core::Perm::Write;

/// Why a link may not hold a grant. A path variant holds the path as given.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum GrantError {
    /// The path does not begin with `wy/{site}/`.
    #[error(
        "{0}: starts with wy/{{site}}/downstream, wy/{{site}}/dataflows or wy/{{site}}/storage"
    )]
    Root(String),
    /// A section no link is granted (`sys`, `upstream`, …).
    #[error("{0}: only downstream, dataflows or storage (never sys)")]
    Section(String),
    /// A part of the path is no key segment (a wildcard, an empty one).
    #[error("{path}: {source}")]
    Segment {
        path: String,
        #[source]
        source: keyspace::KeyError,
    },
    /// The path names a `~` suffix, not a node.
    #[error("{0}: a node path, no suffix")]
    Suffix(String),
    /// Above [`MAX_LINK_GRANT`].
    #[error("level {}: at most write", .0.name())]
    Level(wyrm_core::Perm),
    /// More than `read` on `dataflows`.
    #[error("flows: at most read (flows are commanded by people)")]
    FlowsLevel,
    /// More than `read` on the whole of the site's storage (ADR 0046).
    #[error("{0}: write on storage needs a folder below it (wy/{{site}}/storage/<folder>)")]
    StorageRoot(String),
}

/// `links/<id> ▸ grant` with a path or level no link is granted:
/// `InvalidParameter`.
impl From<GrantError> for wyrm_link_sdk::LinkError {
    fn from(e: GrantError) -> Self {
        wyrm_link_sdk::LinkError::invalid_parameter(e.to_string())
    }
}

/// A link grant path: `wy/{site}/downstream[/…]` or `wy/{site}/dataflows[/…]`, plain
/// segments (no wildcards, no suffixes). `dataflows` grants stop at `read`.
pub fn check_grant(path: &str, level: wyrm_core::Perm) -> Result<(), GrantError> {
    use wyrm_core::Perm;
    let rest = path
        .strip_prefix("wy/{site}/")
        .ok_or_else(|| GrantError::Root(path.to_owned()))?;
    let mut segs = rest.split('/');
    let root = segs.next().unwrap_or_default();
    if !Section::from_name(root).is_some_and(Section::is_commanded) {
        return Err(GrantError::Section(path.to_owned()));
    }
    let mut depth = 0;
    for seg in segs {
        validate_segment(seg).map_err(|source| GrantError::Segment {
            path: path.to_owned(),
            source,
        })?;
        if seg.starts_with('~') {
            return Err(GrantError::Suffix(path.to_owned()));
        }
        depth += 1;
    }
    if level > MAX_LINK_GRANT {
        return Err(GrantError::Level(level));
    }
    if root == "dataflows" && level > Perm::Read {
        return Err(GrantError::FlowsLevel);
    }
    // ADR 0046: the site's storage is shared; a link writes only into a folder
    // of its own grant, never over the whole of it.
    if root == "storage" && level > Perm::Read && depth == 0 {
        return Err(GrantError::StorageRoot(path.to_owned()));
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct QuarantineEntry {
    pub first_seen: u64,
    pub last_seen: u64,
    pub attempts: u64,
}

#[derive(Debug, Encode, Decode)]
pub enum Op {
    #[n(0)]
    Install(#[n(0)] LinkDef),
    #[n(1)]
    Remove(#[n(0)] String),
    /// Replace params (and mode) of an existing link; bumps `rev`.
    #[n(2)]
    Update {
        #[n(0)]
        id: String,
        #[n(1)]
        mode: Mode,
        #[n(2)]
        #[cbor(with = "minicbor::bytes")]
        params: Vec<u8>,
    },
    #[n(3)]
    SetTokenHash {
        #[n(0)]
        id: String,
        #[n(1)]
        hash: String,
    },
    /// A session with an unknown CN was seen at `seen`.
    #[n(4)]
    Quarantine {
        #[n(0)]
        cn: String,
        #[n(1)]
        seen: u64,
    },
    /// Leave quarantine (followed by an `Install` of the same id).
    #[n(5)]
    Approve(#[n(0)] String),
    /// Leave quarantine and never record this CN again.
    #[n(6)]
    Reject(#[n(0)] String),
    /// Add or replace a profile (`pub/<name>/~meta`, CBOR `ProfileDef`).
    #[n(7)]
    PutProfile {
        #[n(0)]
        name: String,
        #[n(1)]
        #[cbor(with = "minicbor::bytes")]
        cbor: Vec<u8>,
    },
    #[n(8)]
    RemoveProfile(#[n(0)] String),
    /// A broker option (`sys/<name>`, see [`Options`]).
    #[n(9)]
    SetOption {
        /// By name; a name that is no option does not decode.
        #[n(0)]
        name: OptionName,
        #[n(1)]
        on: bool,
    },
    /// Add a peer broker: an upstream site (`sys/upstream`), or a downstream
    /// broker installed or authorized (`sys/links`, quarantine; ADR 0015).
    #[n(10)]
    AddPeer(#[n(0)] PeerDef),
    #[n(11)]
    RemovePeer(#[n(0)] String),
    /// Connect to an upstream site or not (it stays configured).
    #[n(12)]
    SetPeerEnabled {
        #[n(0)]
        site: String,
        #[n(1)]
        on: bool,
    },
    /// DSA Deauthorize: an external runtime link goes back to quarantine
    /// (not retired); only a manual Authorize admits it again.
    #[n(13)]
    Deauthorize {
        #[n(0)]
        id: String,
        #[n(1)]
        seen: u64,
    },
    /// Install or replace a link package (ADR 0011).
    #[n(14)]
    PutPackage(#[n(0)] PackageDef),
    /// Refused while a link runs the package.
    #[n(15)]
    RemovePackage(#[n(0)] String),
    /// Log level of the broker (`link: None`) or of one link; `level: None`
    /// goes back to the default.
    #[n(16)]
    SetLogLevel {
        #[n(0)]
        link: Option<String>,
        /// By name; a name that is not a level does not decode.
        #[n(1)]
        level: Option<LogLevel>,
    },
    /// Add, change or (level `none`) remove one grant of a link.
    #[n(17)]
    SetLinkGrant {
        #[n(0)]
        id: String,
        #[n(1)]
        path: String,
        #[n(2)]
        level: u8,
    },
    /// Add a history watch group or change its settings (its watches stay).
    #[n(18)]
    PutWatchGroup {
        #[n(0)]
        name: String,
        /// `wyrm_history::Logging` code.
        #[n(1)]
        logging: u8,
        #[n(2)]
        interval_ms: u64,
        #[n(3)]
        flush_ms: u64,
    },
    #[n(19)]
    RemoveWatchGroup(#[n(0)] String),
    /// Watch a point key in a group; the watch gets the next id `w<N>`.
    #[n(20)]
    AddWatch {
        #[n(0)]
        group: String,
        #[n(1)]
        key: String,
    },
    #[n(21)]
    SetWatchEnabled {
        #[n(0)]
        group: String,
        #[n(1)]
        id: String,
        #[n(2)]
        on: bool,
    },
    #[n(22)]
    RemoveWatch {
        #[n(0)]
        group: String,
        #[n(1)]
        id: String,
    },
    #[n(23)]
    SetHistoryOptions {
        #[n(0)]
        auto_purge: bool,
        #[n(1)]
        keep_free_mib: u64,
        #[n(2)]
        retention_days: u32,
    },
    /// Our CA issued `broker:<site>` (ADR 0015); the name never becomes an
    /// upstream site.
    #[n(24)]
    IssueBroker(#[n(0)] String),
    /// Remove a runtime downstream broker: its CN goes to quarantine and is
    /// admitted again only by a manual Authorize (its certificate stays
    /// valid).
    #[n(25)]
    HoldBroker {
        #[n(0)]
        site: String,
        #[n(1)]
        seen: u64,
    },
    /// A downstream broker asks for a certificate and waits in quarantine.
    /// A request with another key for a waiting name only counts as a
    /// conflict; the first request stays.
    #[n(26)]
    EnrollRequest {
        #[n(0)]
        site: String,
        #[n(1)]
        csr_pem: String,
        #[n(2)]
        key_sha256: String,
        #[n(3)]
        via: Vec<String>,
        #[n(4)]
        seen: u64,
    },
    /// Admit a downstream broker with the certificate our CA signed for it
    /// (or by name, empty): it leaves quarantine and becomes a runtime peer.
    #[n(27)]
    AdmitBroker {
        #[n(0)]
        site: String,
        #[n(1)]
        via: Vec<String>,
        #[n(2)]
        key_sha256: String,
        #[n(3)]
        cert_pem: String,
        #[n(4)]
        seen: u64,
    },
    /// Our certificate from an upstream site arrived (enrollment).
    #[n(28)]
    SetPeerCert {
        #[n(0)]
        site: String,
        #[n(1)]
        endpoint: String,
        #[n(2)]
        cert_pem: String,
    },
    #[n(29)]
    AddToken {
        #[n(0)]
        id: String,
        #[n(1)]
        def: TokenDef,
    },
    /// One admission with the token; at its last use it goes.
    #[n(30)]
    UseToken(#[n(0)] String),
    #[n(31)]
    RemoveToken(#[n(0)] String),
    /// A request nobody asked again for a while: it leaves quarantine (not
    /// a held broker's).
    #[n(32)]
    DropEnrollment(#[n(0)] String),
    /// Let an upstream site run `config` actions on our `sys` or not.
    #[n(33)]
    SetPeerAllowConfig {
        #[n(0)]
        site: String,
        #[n(1)]
        on: bool,
    },
    /// The keys an upstream site signs requests with, by signing site (its
    /// own and those above it), as it publishes them; empty: none
    /// (ADR 0018).
    #[n(34)]
    SetSigners {
        #[n(0)]
        upstream: String,
        /// Signing site → Ed25519 public keys (hex), for `write`.
        #[n(1)]
        keys: BTreeMap<String, Vec<String>>,
        /// The keys it lets reach `config`: its own, and those of upstream
        /// sites it allows `config` (so no hop is skipped).
        #[n(2)]
        #[cbor(default)]
        config: BTreeMap<String, Vec<String>>,
        /// The flow keys it lets reach `config` (ADR 0075): its own while it has a flow with
        /// config targets below, and those of upstream sites it allows `allow_flow_config`.
        #[n(3)]
        #[cbor(default)]
        flow_config: BTreeMap<String, Vec<String>>,
    },
    /// A watch's key, as a route copied from an explorer's tree (stored
    /// before routes resolved) becomes the key of its site.
    #[n(35)]
    SetWatchKey {
        #[n(0)]
        group: String,
        #[n(1)]
        id: String,
        #[n(2)]
        key: String,
    },
    /// Add a history sink or change it (ADR 0026): the link that reads its
    /// feed and the watch groups it takes (empty = all).
    #[n(36)]
    PutSink {
        #[n(0)]
        name: String,
        #[n(1)]
        link: String,
        #[n(2)]
        groups: Vec<String>,
    },
    #[n(37)]
    RemoveSink(#[n(0)] String),
    /// Days kept after every sink confirmed them; `None` = no such rule.
    #[n(38)]
    SetKeepAfterSync(#[n(0)] Option<u32>),
    /// A new certificate for an admitted downstream broker, signed for the key it was admitted
    /// with, because the old one ends soon (security review D-1).
    #[n(39)]
    RenewBroker {
        #[n(0)]
        site: String,
        #[n(1)]
        cert_pem: String,
    },
    /// Let the dataflows of an upstream site run `config` actions here or not (ADR 0075); in
    /// force only while its `allow_config` is on.
    #[n(40)]
    SetPeerAllowFlowConfig {
        #[n(0)]
        site: String,
        #[n(1)]
        on: bool,
    },
    /// `sys/links/<id>` ▸ `stop` (true) and `start` (false): a stopped link stays stopped
    /// over a restart of the broker and a rebuild of its router.
    #[n(41)]
    SetLinkStopped {
        #[n(0)]
        id: String,
        #[n(1)]
        stopped: bool,
    },
    /// A link on a driver of the build goes onto the installed package of that driver
    /// (ADR 0083): its params, grants and data stay, so `rev` does too.
    #[n(42)]
    SetLinkPackage {
        #[n(0)]
        id: String,
        #[n(1)]
        package: String,
        #[n(2)]
        mode: Mode,
        /// Of the link's token; empty for an embedded link.
        #[n(3)]
        token_hash: String,
    },
}

/// At most this many signing sites per upstream site, and keys per site.
pub const MAX_SIGNER_SITES: usize = 16;
pub const MAX_SIGNER_KEYS: usize = 8;

/// Signing keys as an upstream publishes them: valid site names, at most
/// [`MAX_SIGNER_SITES`] sites of at most [`MAX_SIGNER_KEYS`] Ed25519 keys
/// (hex), each a valid point.
pub fn check_signers(keys: &BTreeMap<String, Vec<String>>) -> Result<(), SignersError> {
    if keys.len() > MAX_SIGNER_SITES {
        return Err(SignersError::Sites);
    }
    for (site, ks) in keys {
        validate_segment(site).map_err(SignersError::Site)?;
        if ks.is_empty() || ks.len() > MAX_SIGNER_KEYS {
            return Err(SignersError::Keys { site: site.clone() });
        }
        for k in ks {
            let raw: [u8; 32] = hex::decode(k)
                .ok()
                .and_then(|b| b.try_into().ok())
                .ok_or_else(|| SignersError::KeyHex(site.clone()))?;
            ed25519_dalek::VerifyingKey::from_bytes(&raw).map_err(|source| {
                SignersError::KeyPoint {
                    site: site.clone(),
                    source,
                }
            })?;
        }
    }
    Ok(())
}

/// Why the signing keys an upstream published are not taken. The keys are
/// public; none is in an error.
#[derive(Debug, thiserror::Error)]
pub enum SignersError {
    #[error("more than {} signing sites", MAX_SIGNER_SITES)]
    Sites,
    /// A site name that is no key segment.
    #[error("signing site: {0}")]
    Site(#[source] keyspace::KeyError),
    /// No key or too many for the site named.
    #[error("{site}: 1 to {} keys", MAX_SIGNER_KEYS)]
    Keys { site: String },
    /// A key of the site named is no hex of 32 bytes.
    #[error("{0}: a key is not 32 bytes of hex")]
    KeyHex(String),
    /// 32 bytes that are no point of the curve.
    #[error("{site}: not an Ed25519 key")]
    KeyPoint {
        site: String,
        #[source]
        source: ed25519_dalek::SignatureError,
    },
}

/// How a package's links run (ADR 0011).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Encode, Decode)]
#[cbor(index_only)]
pub enum PackageKind {
    /// A binary on `wyrm-link-sdk`, supervised as a process link.
    #[n(0)]
    Process,
    /// A `wyrm:link/point` component in the broker (ADR 0010).
    #[n(1)]
    Wasm,
}

impl PackageKind {
    pub fn name(self) -> &'static str {
        match self {
            PackageKind::Process => "process",
            PackageKind::Wasm => "wasm",
        }
    }

    /// How its links run (ADR 0011): a component in the broker's space.
    pub fn mode(self) -> Mode {
        match self {
            PackageKind::Process => Mode::Process,
            PackageKind::Wasm => Mode::Embedded,
        }
    }
}

/// An installed link package, unpacked under
/// `data_dir/packages/<name>/<version>/` (ADR 0011).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Encode, Decode)]
pub struct PackageDef {
    #[n(0)]
    pub name: String,
    #[n(1)]
    pub version: String,
    #[n(2)]
    pub kind: PackageKind,
    /// Entry for this host, relative to the package directory.
    #[n(3)]
    pub entry: String,
    #[n(4)]
    pub args: Vec<String>,
    /// SHA-256 (hex) of the zip it came from.
    #[n(5)]
    pub sha256: String,
    /// `zip`, `url <url>`, `git <url> <ref>` or `repository <url>`.
    #[n(6)]
    pub source: String,
    #[n(7)]
    pub description: String,
    /// Unix seconds.
    #[n(8)]
    pub installed: u64,
    /// Grants the package asks for (`wyrm-link.json` `requester`): each new
    /// link of the package gets them, shown in the install result.
    #[n(9)]
    #[cbor(default)]
    #[serde(default)]
    pub requester: Vec<LinkGrant>,
    /// The store format this version writes (`wyrm-link.json` `state`, ADR
    /// 0048); 0 in a record written before SCHEMA 20: read it with
    /// [`PackageDef::state`].
    #[n(10)]
    #[cbor(default)]
    #[serde(default)]
    pub state: u32,
    /// The version this one replaced, kept for a rollback until
    /// `keep_until` (ADR 0048 §1.4). Only one is kept.
    #[n(11)]
    #[cbor(default)]
    #[serde(default)]
    pub previous: Option<Box<PreviousDef>>,
    /// The last update or rollback of the package (`sys/packages/<name>/last_update`).
    #[n(12)]
    #[cbor(default)]
    #[serde(default)]
    pub last_update: Option<UpdateReport>,
}

impl PackageDef {
    /// The store format of this version: 1 when the package names none.
    pub fn state(&self) -> u32 {
        self.state.max(1)
    }

    /// This version as it is kept in [`PreviousDef`]: without its own
    /// `previous` and `last_update`.
    pub fn bare(&self) -> PackageDef {
        PackageDef {
            previous: None,
            last_update: None,
            ..self.clone()
        }
    }
}

/// A replaced version of a package whose directory is still on disk
/// (`data_dir/packages/<name>/<version>`), for `rollback` (ADR 0048 §1.4).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Encode, Decode)]
pub struct PreviousDef {
    /// The replaced version ([`PackageDef::bare`]).
    #[n(0)]
    pub def: PackageDef,
    /// Unix seconds: the directory is removed after it.
    #[n(1)]
    pub keep_until: u64,
    /// Unix seconds of the update that replaced it: a rollback restores each
    /// link from its newest restore point taken at or before it.
    #[n(2)]
    pub replaced: u64,
    /// The update changed the store format (the new version's `reads_state`
    /// lacked this version's `state`): a rollback needs the restore points.
    #[n(3)]
    #[cbor(default)]
    #[serde(default)]
    pub changes_state: bool,
    /// The restore points this update took: `(link, point id)`. A rollback
    /// applies exactly these; a record written before the field existed has
    /// none and falls back to the newest point at or before `replaced`.
    #[n(4)]
    #[cbor(default)]
    #[serde(default)]
    pub points: Vec<(String, String)>,
}

/// Most keys of `new` and of `gone` kept in an [`UpdateReport`].
pub const UPDATE_REPORT_KEYS: usize = 200;

wyrm_core::name_enum! {
    /// What the last update of a package did (`result` of an [`UpdateReport`]). Kept
    /// by its name in the registry, as the `String` it was.
    #[derive(Default)]
    pub enum UpdateResult as "package update result" {
        /// The health check runs (also a report not yet decided: a start that finds
        /// one turns it into `failed`).
        #[default]
        Checking => "checking",
        Ok => "ok",
        /// `from` runs again.
        RolledBack => "rolled_back",
        Failed => "failed",
    }
}

/// What the last update of a package did (ADR 0048 §1.1, §1.5): shown as
/// the map `sys/packages/<name>/last_update`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, Encode, Decode)]
pub struct UpdateReport {
    /// The version before the update.
    #[n(0)]
    pub from: String,
    /// The version the update installed.
    #[n(1)]
    pub to: String,
    /// Unix seconds.
    #[n(2)]
    pub at: u64,
    #[n(3)]
    pub result: UpdateResult,
    /// Keys the links had before and have now.
    #[n(4)]
    pub kept: u32,
    /// Keys they have now and did not have before.
    #[n(5)]
    pub new: u32,
    /// Keys they had before and did not declare again.
    #[n(6)]
    pub gone: u32,
    /// At most [`UPDATE_REPORT_KEYS`] of each, as `<link>/<path>`.
    #[n(7)]
    pub new_keys: Vec<String>,
    #[n(8)]
    pub gone_keys: Vec<String>,
    /// Why it was rolled back or failed; a note otherwise.
    #[n(9)]
    pub reason: String,
    /// The links of the package at the update.
    #[n(10)]
    pub links: Vec<String>,
    /// The update changed the store format.
    #[n(11)]
    pub changes_state: bool,
    /// A restore point was taken of every link.
    #[n(12)]
    pub restore_point: bool,
}

/// The embedded historian's settings (`sys/history`, ADR 0014). The rows
/// live in `data_dir/history`, not here.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HistorianDef {
    pub groups: BTreeMap<String, WatchGroupDef>,
    /// Delete the oldest day while the disk has less than `keep_free_mib`.
    pub auto_purge: bool,
    pub keep_free_mib: u64,
    /// Delete days older than this many days; 0 keeps them.
    pub retention_days: u32,
    /// Links that read the history to send it on (ADR 0026), by name.
    #[serde(default)]
    pub sinks: BTreeMap<String, SinkDef>,
    /// With at least one sink: delete a day every sink confirmed once it is
    /// older than this many days (ADR 0026, owner decision 2: 90).
    #[serde(default)]
    pub keep_after_sync_days: Option<u32>,
}

impl Default for HistorianDef {
    fn default() -> Self {
        Self {
            groups: BTreeMap::new(),
            auto_purge: true,
            keep_free_mib: 1024,
            retention_days: 0,
            sinks: BTreeMap::new(),
            keep_after_sync_days: Some(DEFAULT_KEEP_AFTER_SYNC_DAYS),
        }
    }
}

/// A history sink (ADR 0026). Its cursor lives in the history store, not
/// here: it moves with every batch.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SinkDef {
    /// The link that reads the feed, signing as `link:<link>`.
    pub link: String,
    /// Watch groups it takes; empty = all.
    pub groups: Vec<String>,
}

pub const DEFAULT_KEEP_AFTER_SYNC_DAYS: u32 = 90;
pub const MAX_SINKS: usize = 16;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WatchGroupDef {
    /// `wyrm_history::Logging` code.
    pub logging: u8,
    pub interval_ms: u64,
    pub flush_ms: u64,
    /// By id (`w1`, `w2`, …).
    pub watches: BTreeMap<String, WatchDef>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WatchDef {
    /// Point key `wy/<site>/downstream/…` or `wy/<site>/dataflows/…`.
    pub key: String,
    pub enabled: bool,
}

/// At most this many watch groups and watches in all.
pub const MAX_WATCH_GROUPS: usize = 64;
pub const MAX_WATCHES: usize = 10_000;
/// Bounds of a group's intervals (ms).
pub const INTERVAL_MS: std::ops::RangeInclusive<u64> = 100..=86_400_000;
pub const FLUSH_MS: std::ops::RangeInclusive<u64> = 100..=600_000;

/// A watch key: `wy/<site>/downstream/<link>[/…]`, `wy/<site>/dataflows/<flow>[/…]`
/// or `wy/<site>/storage/<node>[/…]`, plain segments (no wildcards, no `~`
/// suffixes). Which sites are allowed is the caller's check.
pub fn check_watch_key(key: &str) -> Result<(), WatchKeyError> {
    let segs: Vec<&str> = key.split('/').collect();
    if segs.len() < 4
        || segs[0] != "wy"
        || !Section::from_name(segs[2]).is_some_and(Section::is_commanded)
    {
        return Err(WatchKeyError::Place(key.to_owned()));
    }
    for s in &segs[1..] {
        validate_segment(s).map_err(|source| WatchKeyError::Segment {
            key: key.to_owned(),
            source,
        })?;
        if s.starts_with('~') {
            return Err(WatchKeyError::Suffix(key.to_owned()));
        }
    }
    Ok(())
}

/// `add_watch` with a key the historian does not watch.
impl From<WatchKeyError> for wyrm_link_sdk::LinkError {
    fn from(e: WatchKeyError) -> Self {
        wyrm_link_sdk::LinkError::invalid_parameter(e.to_string())
    }
}

/// Why a key is not watched by the historian; each holds the key as given.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum WatchKeyError {
    /// Not below a link, a flow or the storage of a site.
    #[error(
        "{0}: a point under wy/<site>/downstream/<link>, wy/<site>/dataflows/<flow> or wy/<site>/storage"
    )]
    Place(String),
    /// A part of the key is no key segment (a wildcard, an empty one).
    #[error("{key}: {source}")]
    Segment {
        key: String,
        #[source]
        source: keyspace::KeyError,
    },
    /// The key names a `~` suffix, not a node.
    #[error("{0}: a node key, no suffix")]
    Suffix(String),
}

/// Which side a peer broker is on (ADR 0007).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Encode, Decode)]
#[cbor(index_only)]
pub enum PeerDir {
    /// We connect to it and it reads our `downstream/**`, `dataflows/**`.
    #[n(0)]
    Upstream,
    /// It connects to us and serves its own `wy/<site>/**`.
    #[n(1)]
    Downstream,
}

/// A peer broker added at runtime, as DSA's `/sys/upstream` (peers from
/// `wyrmd.json5` are not stored here).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Encode, Decode)]
pub struct PeerDef {
    #[n(0)]
    pub site: String,
    #[n(1)]
    pub dir: PeerDir,
    /// `quic/<host>:<port>` of an upstream site; empty for downstream.
    #[n(2)]
    pub endpoint: String,
    /// Upstream: that site's CA certificate (PEM), trusted only on its
    /// connect endpoint. Downstream entries before ADR 0015 carry their CA;
    /// it is no longer trusted.
    #[n(3)]
    pub ca_pem: String,
    /// Upstream only: connect to it.
    #[n(4)]
    pub enabled: bool,
    #[n(5)]
    pub created: u64,
    /// Downstream only: sites it relays from further down (a chain); it may
    /// serve their keys, and our upstream may read them.
    #[n(6)]
    #[cbor(default)]
    #[serde(default)]
    pub via: Vec<String>,
    /// Upstream only: the certificate that site issued for this broker
    /// (`broker:<site>`, ADR 0015); its key is in the secret store.
    #[n(7)]
    #[cbor(default)]
    #[serde(default)]
    pub cert_pem: String,
    /// Upstream added at runtime: its enrollment endpoint (`peers.enroll`
    /// there), where this broker asks for `cert_pem` (ADR 0015).
    #[n(8)]
    #[cbor(default)]
    #[serde(default)]
    pub enroll: String,
    /// SHA-256 (hex) of the broker key: ours towards an upstream site, the
    /// admitted one of a downstream broker (empty: admitted by name).
    #[n(9)]
    #[cbor(default)]
    #[serde(default)]
    pub key_sha256: String,
    /// Upstream only: its users may run `config` actions on our `sys`
    /// (ADR 0018); `write` on devices, flows and storage they always have.
    #[n(10)]
    #[cbor(default)]
    #[serde(default)]
    pub allow_config: bool,
    /// Upstream only: its dataflows may run `config` actions on our `sys` and `downstream`
    /// (ADR 0075); in force only together with `allow_config`.
    #[n(11)]
    #[cbor(default)]
    #[serde(default)]
    pub allow_flow_config: bool,
}

/// A downstream broker's request for a certificate, waiting in quarantine
/// (`broker:<site>`, ADR 0015), or a Deauthorized broker's last grant.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct Enrollment {
    /// The request (empty for a held broker that did not ask again).
    pub csr_pem: String,
    pub key_sha256: String,
    /// Sites it says it relays.
    pub via: Vec<String>,
    /// Requests for this name with another key: refused, never swapped in.
    pub conflicts: u64,
    /// The certificate it held when it was Deauthorized (same key).
    pub cert_pem: String,
}

/// A token that admits a downstream broker at once (DSA `/sys/tokens`),
/// kept as the SHA-256 of the whole token.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Encode, Decode)]
pub struct TokenDef {
    #[n(0)]
    pub sha256: String,
    /// Admissions left; 0 = no limit.
    #[n(1)]
    pub uses: u32,
    /// Unix seconds after which it is refused; 0 = never.
    #[n(2)]
    pub expires: u64,
    #[n(3)]
    pub created: u64,
    #[n(4)]
    pub by: String,
}

/// At most this many brokers wait in quarantine at a time.
pub const MAX_ENROLLMENTS: usize = 64;

/// Broker options changed at runtime, as DSA's `allowAllLinks` and
/// `quarantine` (`wy/<site>/sys/allow_all_links`, `.../enable_quarantine`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Options {
    /// Install every unknown certificate CN signed by our CA as an
    /// external link, without quarantine. Off by default.
    pub allow_all_links: bool,
    /// Record unknown CNs in `sys/quarantine` (off: drop them unrecorded).
    pub enable_quarantine: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            allow_all_links: false,
            enable_quarantine: true,
        }
    }
}

impl Options {
    pub fn get(&self, name: OptionName) -> bool {
        match name {
            OptionName::AllowAllLinks => self.allow_all_links,
            OptionName::EnableQuarantine => self.enable_quarantine,
        }
    }

    fn set(&mut self, name: OptionName, on: bool) {
        match name {
            OptionName::AllowAllLinks => self.allow_all_links = on,
            OptionName::EnableQuarantine => self.enable_quarantine = on,
        }
    }
}

wyrm_core::name_enum! {
    /// The [`Options`] fields, as `SetOption` takes them (`sys/<name>`).
    pub enum OptionName as "broker option" {
        AllowAllLinks => "allow_all_links",
        EnableQuarantine => "enable_quarantine",
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Registry {
    pub links: BTreeMap<String, LinkDef>,
    pub quarantine: BTreeMap<String, QuarantineEntry>,
    pub blocklist: BTreeSet<String>,
    /// Ids of removed links. Their certificates stay valid until expiry (no
    /// CRL yet), so an id is never handed out again.
    #[serde(default)]
    pub retired: BTreeSet<String>,
    /// Profiles beside the built-in ones: name → CBOR `ProfileDef`.
    #[serde(default)]
    pub profiles: BTreeMap<String, Vec<u8>>,
    /// Replaced params per link, oldest first: `(rev, params CBOR)`, at most
    /// [`LINK_HISTORY`] (T11: version history and rollback).
    #[serde(default)]
    pub history: BTreeMap<String, Vec<(u32, Vec<u8>)>>,
    #[serde(default)]
    pub options: Options,
    /// Peer brokers added at runtime, by site.
    #[serde(default)]
    pub peers: BTreeMap<String, PeerDef>,
    /// Deauthorized CNs: in quarantine, admitted again only by a manual
    /// Authorize (never by `allow_all_links`).
    #[serde(default)]
    pub held: BTreeSet<String>,
    /// Link packages by name (ADR 0011).
    #[serde(default)]
    pub packages: BTreeMap<String, PackageDef>,
    /// Log level of the broker set from `sys/log_level` (by its name); `None`: `RUST_LOG`.
    #[serde(default)]
    pub log_level: Option<LogLevel>,
    /// Watch groups and purge settings of the embedded historian.
    #[serde(default)]
    pub historian: HistorianDef,
    /// Sites our CA issued a `broker:<site>` certificate for (ADR 0015).
    #[serde(default)]
    pub issued_brokers: BTreeSet<String>,
    /// Downstream brokers waiting in quarantine (or held), by site.
    #[serde(default)]
    pub enrollments: BTreeMap<String, Enrollment>,
    /// Admission tokens for downstream brokers, by id.
    #[serde(default)]
    pub tokens: BTreeMap<String, TokenDef>,
    /// Upstream site → the keys it signs requests with, by signing site
    /// (hex), as last published there (ADR 0018).
    #[serde(default)]
    pub signers: BTreeMap<String, BTreeMap<String, Vec<String>>>,
    /// Upstream site → those of its keys it lets reach `config`.
    #[serde(default)]
    pub config_signers: BTreeMap<String, BTreeMap<String, Vec<String>>>,
    /// Upstream site → the flow keys it lets reach `config` on sites below (ADR 0075).
    #[serde(default)]
    pub flow_config_signers: BTreeMap<String, BTreeMap<String, Vec<String>>>,
    /// Links an operator stopped: not started until `start` (`Op::SetLinkStopped`).
    #[serde(default)]
    pub stopped: BTreeSet<String>,
}

/// Replaced params kept per link.
pub const LINK_HISTORY: usize = 10;

impl Registry {
    /// Whether a link with this id is stored.
    pub fn has_link(&self, id: &str) -> bool {
        self.links.contains_key(id)
    }

    /// A profile by name: built-in or stored.
    pub fn profile(&self, name: &str) -> Option<ProfileDef> {
        if let Some((_, p)) = profile::builtins().into_iter().find(|(n, _)| *n == name) {
            return Some(p);
        }
        self.profiles
            .get(name)
            .and_then(|b| wyrm_core::codec::from_slice(b).ok())
    }

    /// Why a profile is not put; a text of the registry's own refusals (the
    /// error of [`wyrm_state::State::apply`] is text by that trait).
    fn check_profile(&self, name: &str, def: &ProfileDef) -> Result<(), String> {
        profile::validate_name(name).map_err(|e| e.to_string())?;
        if profile::builtins().iter().any(|(n, _)| *n == name) {
            return Err(format!("profile {name} is built in"));
        }
        // the parent exists and the chain does not come back to `name`
        let mut next = def.extends.clone();
        for _ in 0..profile::MAX_DEPTH {
            let Some(p) = next.take() else {
                return Ok(());
            };
            if p == name {
                return Err(format!("profile {name}: extends cycle"));
            }
            next = self
                .profile(&p)
                .ok_or_else(|| format!("profile {name}: extends unknown {p}"))?
                .extends;
        }
        Err(format!(
            "profile {name}: extends chain longer than {}",
            profile::MAX_DEPTH
        ))
    }
}

/// An op with keys stored before spec 0.2.0 (`down`, `up`, `flows`) under
/// their new names, so old WAL records replay as current ones; `None` when
/// the op carries no key.
fn renamed_keys(op: &Op) -> Option<Op> {
    let rn = |p: &str| keyspace::renamed(p).into_owned();
    let grants = |g: &[LinkGrant]| {
        g.iter()
            .map(|g| LinkGrant::new(rn(&g.path), g.perm))
            .collect()
    };
    match op {
        Op::Install(def) if !def.grants.is_empty() => Some(Op::Install(LinkDef {
            grants: grants(&def.grants),
            ..def.clone()
        })),
        Op::PutPackage(def) if !def.requester.is_empty() => Some(Op::PutPackage(PackageDef {
            requester: grants(&def.requester),
            ..def.clone()
        })),
        Op::SetLinkGrant { id, path, level } => Some(Op::SetLinkGrant {
            id: id.clone(),
            path: rn(path),
            level: *level,
        }),
        Op::AddWatch { group, key } => Some(Op::AddWatch {
            group: group.clone(),
            key: rn(key),
        }),
        _ => None,
    }
}

/// The steps of [`wyrm_state::State::apply`] that check more than one thing:
/// one per op, each with the op's own refusals in the order `apply` had them.
impl Registry {
    /// `Op::Install`: a new link under an id that no peer, retired link or
    /// installed link has.
    fn install_link(&mut self, def: &LinkDef) -> Result<(), String> {
        validate_link_id(&def.id)?;
        if self
            .peers
            .get(&def.id)
            .is_some_and(|p| p.dir == PeerDir::Downstream)
        {
            return Err(format!("{} is a downstream site", def.id));
        }
        if self.retired.contains(&def.id) {
            return Err(format!(
                "link id {} was removed before; its certificate may still be valid, choose a new id",
                def.id
            ));
        }
        if self.links.contains_key(&def.id) {
            return Err(format!("link {} already installed", def.id));
        }
        if def.mode.is_remote() && def.token_hash.is_empty() {
            return Err(format!("{} link needs a token", def.mode.name()));
        }
        if let Some(p) = def.driver.strip_prefix("pkg:") {
            if !self.packages.contains_key(p) {
                return Err(format!("no package {p}"));
            }
        }
        self.quarantine.remove(&def.id);
        self.held.remove(&def.id);
        self.links.insert(def.id.clone(), def.clone());
        Ok(())
    }

    /// `Op::Remove`: the link, its params history and its sinks; an id that
    /// had a certificate is retired.
    fn remove_link(&mut self, id: &str) -> Result<(), String> {
        self.history.remove(id);
        self.stopped.remove(id);
        // its sinks read for a link that is gone
        self.historian.sinks.retain(|_, s| s.link != *id);
        let def = self
            .links
            .remove(id)
            .ok_or_else(|| format!("no link {id}"))?;
        // A token hash exists iff the link was ever remote, i.e. a
        // certificate was issued (Update to embedded keeps it).
        if def.mode.is_remote() || !def.token_hash.is_empty() {
            self.retired.insert(id.to_owned());
        }
        Ok(())
    }

    /// `Op::Update`: new mode and params; the replaced params go to the
    /// link's history.
    fn update_link(&mut self, id: &str, mode: Mode, params: &Vec<u8>) -> Result<(), String> {
        let def = self
            .links
            .get_mut(id)
            .ok_or_else(|| format!("no link {id}"))?;
        if mode.is_remote() && def.token_hash.is_empty() {
            return Err(format!("{} link needs a token", mode.name()));
        }
        let h = self.history.entry(id.to_owned()).or_default();
        h.push((def.rev, def.params.clone()));
        if h.len() > LINK_HISTORY {
            h.remove(0);
        }
        def.mode = mode;
        // `clone_from` reuses the buffer: why `params` is a `&Vec`, not a slice
        def.params.clone_from(params);
        def.rev += 1;
        Ok(())
    }

    /// `Op::SetLinkPackage`: the link `id` runs from the installed `package`.
    fn set_link_package(
        &mut self,
        id: &str,
        package: &str,
        mode: Mode,
        token_hash: &str,
    ) -> Result<(), String> {
        let p = self
            .packages
            .get(package)
            .ok_or_else(|| format!("no package {package}"))?;
        if mode != p.kind.mode() {
            return Err(format!("package {package} runs as {} links", p.kind.name()));
        }
        if mode.is_remote() && token_hash.is_empty() {
            return Err(format!("{} link needs a token", mode.name()));
        }
        let def = self
            .links
            .get_mut(id)
            .ok_or_else(|| format!("no link {id}"))?;
        def.driver = format!("{}{package}", crate::packages::DRIVER_PREFIX);
        def.mode = mode;
        token_hash.clone_into(&mut def.token_hash);
        Ok(())
    }

    /// `Op::Quarantine`: an unknown CN seen once more.
    fn quarantine_seen(&mut self, cn: &str, seen: u64) -> Result<(), String> {
        match broker_site(cn) {
            Some(site) if self.peers.contains_key(site) => {
                return Err(format!("{site} is a peer"));
            }
            Some(_) => {}
            None => validate_link_id(cn)?,
        }
        if self.links.contains_key(cn) || self.blocklist.contains(cn) || self.retired.contains(cn) {
            return Err(format!("{cn} is known"));
        }
        let e = self
            .quarantine
            .entry(cn.to_owned())
            .or_insert(QuarantineEntry {
                first_seen: seen,
                ..Default::default()
            });
        e.last_seen = seen;
        e.attempts += 1;
        Ok(())
    }

    /// `Op::Reject`: out of quarantine onto the blocklist.
    fn reject(&mut self, cn: &str) -> Result<(), String> {
        self.quarantine
            .remove(cn)
            .ok_or_else(|| format!("{cn} is not in quarantine"))?;
        self.held.remove(cn);
        if let Some(site) = broker_site(cn) {
            self.enrollments.remove(site);
        }
        self.blocklist.insert(cn.to_owned());
        Ok(())
    }

    /// `Op::SetLinkGrant`: one grant of a link set, or taken away by `none`.
    fn set_link_grant(&mut self, id: &str, path: &str, level: u8) -> Result<(), String> {
        let level = wyrm_core::Perm::try_from(level).map_err(|c| format!("bad level code {c}"))?;
        let def = self
            .links
            .get_mut(id)
            .ok_or_else(|| format!("no link {id}"))?;
        def.grants.retain(|g| g.path != path);
        if level != wyrm_core::Perm::None {
            check_grant(path, level).map_err(|e| e.to_string())?;
            def.grants.push(LinkGrant::new(path.to_owned(), level));
            def.grants.sort();
        }
        Ok(())
    }

    /// `Op::PutWatchGroup`: a new watch group, or new settings of one.
    fn put_watch_group(
        &mut self,
        name: &str,
        logging: u8,
        interval_ms: u64,
        flush_ms: u64,
    ) -> Result<(), String> {
        validate_segment(name).map_err(|e| format!("group: {e}"))?;
        if name.starts_with('.') || name.starts_with('~') {
            return Err(format!("group {name:?}: starts with a letter or digit"));
        }
        if wyrm_history::Logging::try_from(logging).is_err() {
            return Err(format!("logging code {logging}?"));
        }
        if !INTERVAL_MS.contains(&interval_ms) || !FLUSH_MS.contains(&flush_ms) {
            return Err(format!(
                "interval {interval_ms} ms (100 ms to 1 day), flush {flush_ms} ms (100 ms to 10 min)"
            ));
        }
        let h = &mut self.historian;
        if !h.groups.contains_key(name) && h.groups.len() >= MAX_WATCH_GROUPS {
            return Err(format!("at most {MAX_WATCH_GROUPS} watch groups"));
        }
        let g = h.groups.entry(name.to_owned()).or_insert(WatchGroupDef {
            logging,
            interval_ms,
            flush_ms,
            watches: BTreeMap::new(),
        });
        g.logging = logging;
        g.interval_ms = interval_ms;
        g.flush_ms = flush_ms;
        Ok(())
    }

    /// `Op::PutSink`: a history sink of a link over existing watch groups.
    fn put_sink(&mut self, name: &str, link: &str, groups: &[String]) -> Result<(), String> {
        validate_segment(name).map_err(|e| format!("sink: {e}"))?;
        if name.starts_with('.') || name.starts_with('~') {
            return Err(format!("sink {name:?}: starts with a letter or digit"));
        }
        if !self.links.contains_key(link) {
            return Err(format!("no link {link}"));
        }
        let h = &mut self.historian;
        if let Some(g) = groups.iter().find(|g| !h.groups.contains_key(*g)) {
            return Err(format!("no watch group {g}"));
        }
        if !h.sinks.contains_key(name) && h.sinks.len() >= MAX_SINKS {
            return Err(format!("at most {MAX_SINKS} sinks"));
        }
        let mut groups = groups.to_vec();
        groups.sort();
        groups.dedup();
        h.sinks.insert(
            name.to_owned(),
            SinkDef {
                link: link.to_owned(),
                groups,
            },
        );
        Ok(())
    }

    /// `Op::SetWatchKey`: a watch follows another key, which no other watch
    /// of its group follows.
    fn set_watch_key(&mut self, group: &str, id: &str, key: &str) -> Result<(), String> {
        check_watch_key(key).map_err(|e| e.to_string())?;
        let g = self
            .historian
            .groups
            .get_mut(group)
            .ok_or_else(|| format!("no watch group {group}"))?;
        if g.watches.iter().any(|(i, w)| i != id && w.key == *key) {
            return Err(format!("{key} is watched in {group}"));
        }
        g.watches
            .get_mut(id)
            .ok_or_else(|| format!("no watch {group}/{id}"))?
            .key = key.to_owned();
        Ok(())
    }

    /// `Op::AddWatch`: a new watch `w<n>` of a group, within the bound of
    /// all watches.
    fn add_watch(&mut self, group: &str, key: &str) -> Result<(), String> {
        check_watch_key(key).map_err(|e| e.to_string())?;
        let total: usize = self
            .historian
            .groups
            .values()
            .map(|g| g.watches.len())
            .sum();
        if total >= MAX_WATCHES {
            return Err(format!("at most {MAX_WATCHES} watches"));
        }
        let g = self
            .historian
            .groups
            .get_mut(group)
            .ok_or_else(|| format!("no watch group {group}"))?;
        if g.watches.values().any(|w| w.key == *key) {
            return Err(format!("{key} is watched in {group}"));
        }
        let next = g
            .watches
            .keys()
            .filter_map(|id| id.strip_prefix('w')?.parse::<u32>().ok())
            .max()
            .unwrap_or(0)
            + 1;
        g.watches.insert(
            format!("w{next}"),
            WatchDef {
                key: key.to_owned(),
                enabled: true,
            },
        );
        Ok(())
    }

    /// `Op::Deauthorize`: an external link installed at runtime goes back
    /// to quarantine, held.
    fn deauthorize(&mut self, id: &str, seen: u64) -> Result<(), String> {
        let def = self.links.get(id).ok_or_else(|| format!("no link {id}"))?;
        if def.mode != Mode::External || def.origin != Origin::Runtime {
            return Err(format!(
                "{id} is not an authorized external link (installed at runtime)"
            ));
        }
        self.links.remove(id);
        self.history.remove(id);
        // a link that is no longer admitted reads no history
        self.historian.sinks.retain(|_, s| s.link != *id);
        self.quarantine.insert(
            id.to_owned(),
            QuarantineEntry {
                first_seen: seen,
                last_seen: seen,
                attempts: 0,
            },
        );
        self.held.insert(id.to_owned());
        Ok(())
    }

    /// `Op::RemoveProfile`: a stored profile that no other one extends.
    fn remove_profile(&mut self, name: &str) -> Result<(), String> {
        if !self.profiles.contains_key(name) {
            return Err(format!("no profile {name}"));
        }
        let child = self.profiles.iter().find(|(n, b)| {
            *n != name
                && wyrm_core::codec::from_slice::<ProfileDef>(b)
                    .is_ok_and(|p| p.extends.as_deref() == Some(name))
        });
        if let Some((c, _)) = child {
            return Err(format!("profile {c} extends {name}"));
        }
        self.profiles.remove(name);
        Ok(())
    }

    /// Why `via` cannot be the sites that `site` relays: a name that is no
    /// segment, `site` itself, a peer site, a site another peer relays, or
    /// one named twice; checked name by name.
    fn check_via(&self, site: &str, via: &[String]) -> Result<(), String> {
        for v in via {
            validate_segment(v).map_err(|e| format!("via: {e}"))?;
            let taken = v == site
                || self
                    .peers
                    .values()
                    .any(|p| p.site == *v || p.via.contains(v))
                || via.iter().filter(|x| *x == v).count() > 1;
            if taken {
                return Err(format!("via {v}: already a peer site or relayed"));
            }
        }
        Ok(())
    }

    /// `Op::AddPeer`: an upstream with an endpoint, or a downstream without
    /// one that may relay sites.
    fn add_peer(&mut self, def: &PeerDef) -> Result<(), String> {
        validate_segment(&def.site).map_err(|e| format!("site: {e}"))?;
        if self.peers.contains_key(&def.site) {
            return Err(format!("peer {} exists", def.site));
        }
        if self.peers.values().any(|p| p.via.contains(&def.site)) {
            return Err(format!("{} is relayed by another peer", def.site));
        }
        if def.dir == PeerDir::Downstream && self.links.contains_key(&def.site) {
            return Err(format!(
                "{} is a link id (downstream/{} would be both)",
                def.site, def.site
            ));
        }
        let reach = !def.endpoint.is_empty() || !def.enroll.is_empty();
        if (def.dir == PeerDir::Upstream) != reach {
            return Err("an upstream peer needs an endpoint, a downstream one none".into());
        }
        if def.dir == PeerDir::Upstream && !def.via.is_empty() {
            return Err("only a downstream peer relays sites".into());
        }
        // its certificate would match this upstream's ACL subject
        if def.dir == PeerDir::Upstream && self.issued_brokers.contains(&def.site) {
            return Err(format!(
                "{} was a downstream broker of ours (its certificate stays valid)",
                def.site
            ));
        }
        self.check_via(&def.site, &def.via)?;
        self.peers.insert(def.site.clone(), def.clone());
        Ok(())
    }

    /// `Op::HoldBroker`: a downstream broker goes back to quarantine, held,
    /// with what Authorize gives back.
    fn hold_broker(&mut self, site: &str, seen: u64) -> Result<(), String> {
        let def = match self.peers.get(site) {
            Some(p) if p.dir == PeerDir::Downstream => p.clone(),
            _ => return Err(format!("{site} is not a runtime downstream broker")),
        };
        self.peers.remove(site);
        // what Authorize gives back: the same key and certificate
        self.enrollments.insert(
            site.to_owned(),
            Enrollment {
                key_sha256: def.key_sha256,
                via: def.via,
                cert_pem: def.cert_pem,
                ..Default::default()
            },
        );
        let cn = broker_cn(site);
        self.quarantine.insert(
            cn.clone(),
            QuarantineEntry {
                first_seen: seen,
                last_seen: seen,
                attempts: 0,
            },
        );
        self.held.insert(cn);
        Ok(())
    }

    /// `Op::EnrollRequest`: a downstream broker's request waits; another key
    /// for the same name is counted as a conflict.
    fn enroll_request(
        &mut self,
        site: &str,
        csr_pem: &str,
        key_sha256: &str,
        via: &[String],
        seen: u64,
    ) -> Result<(), String> {
        validate_segment(site).map_err(|e| format!("site: {e}"))?;
        let cn = broker_cn(site);
        if self.peers.contains_key(site) {
            return Err(format!("{site} is a peer"));
        }
        if self.blocklist.contains(&cn) || self.links.contains_key(site) {
            return Err(format!("{site} is refused here"));
        }
        if !self.enrollments.contains_key(site) && self.enrollments.len() >= MAX_ENROLLMENTS {
            return Err(format!("at most {MAX_ENROLLMENTS} brokers wait"));
        }
        let e = self.enrollments.entry(site.to_owned()).or_default();
        if e.key_sha256.is_empty() || e.key_sha256 == *key_sha256 {
            e.key_sha256 = key_sha256.to_owned();
            e.csr_pem = csr_pem.to_owned();
            e.via = via.to_vec();
        } else {
            e.conflicts += 1;
        }
        let q = self.quarantine.entry(cn).or_insert(QuarantineEntry {
            first_seen: seen,
            ..Default::default()
        });
        q.last_seen = seen;
        q.attempts += 1;
        Ok(())
    }

    /// `Op::AdmitBroker`: a downstream broker becomes a peer with the sites
    /// it relays.
    fn admit_broker(
        &mut self,
        site: &str,
        via: &[String],
        key_sha256: &str,
        cert_pem: &str,
        seen: u64,
    ) -> Result<(), String> {
        validate_segment(site).map_err(|e| format!("site: {e}"))?;
        if self.peers.contains_key(site) || self.links.contains_key(site) {
            return Err(format!("{site} is a peer or a link"));
        }
        self.check_via(site, via)?;
        let cn = broker_cn(site);
        self.quarantine.remove(&cn);
        self.held.remove(&cn);
        self.enrollments.remove(site);
        self.issued_brokers.insert(site.to_owned());
        self.peers.insert(
            site.to_owned(),
            PeerDef {
                site: site.to_owned(),
                dir: PeerDir::Downstream,
                endpoint: String::new(),
                ca_pem: String::new(),
                enabled: true,
                created: seen,
                via: via.to_vec(),
                cert_pem: cert_pem.to_owned(),
                enroll: String::new(),
                key_sha256: key_sha256.to_owned(),
                allow_config: false,
                allow_flow_config: false,
            },
        );
        Ok(())
    }

    /// `Op::UseToken`: one use of a token; its last use removes it.
    fn use_token(&mut self, id: &str) -> Result<(), String> {
        let t = self
            .tokens
            .get_mut(id)
            .ok_or_else(|| format!("no token {id}"))?;
        match t.uses {
            0 => {}
            1 => {
                self.tokens.remove(id);
            }
            _ => t.uses -= 1,
        }
        Ok(())
    }

    /// `Op::DropEnrollment`: a waiting broker that is not held is forgotten.
    fn drop_enrollment(&mut self, site: &str) -> Result<(), String> {
        let cn = broker_cn(site);
        if self.held.contains(&cn) {
            return Err(format!("{site} is held"));
        }
        self.enrollments
            .remove(site)
            .ok_or_else(|| format!("{site} does not wait"))?;
        self.quarantine.remove(&cn);
        Ok(())
    }

    /// `Op::SetSigners`: the keys an upstream signs with, and those of them
    /// that reach `config`; an empty list removes its entry.
    fn set_signers(
        &mut self,
        upstream: &str,
        keys: &BTreeMap<String, Vec<String>>,
        config: &BTreeMap<String, Vec<String>>,
        flow_config: &BTreeMap<String, Vec<String>>,
    ) -> Result<(), String> {
        validate_segment(upstream).map_err(|e| format!("upstream: {e}"))?;
        check_signers(keys).map_err(|e| e.to_string())?;
        check_signers(config).map_err(|e| e.to_string())?;
        check_signers(flow_config).map_err(|e| e.to_string())?;
        for (map, v) in [
            (&mut self.signers, keys),
            (&mut self.config_signers, config),
            (&mut self.flow_config_signers, flow_config),
        ] {
            if v.is_empty() {
                map.remove(upstream);
            } else {
                map.insert(upstream.to_owned(), v.clone());
            }
        }
        Ok(())
    }

    /// `Op::SetLogLevel`: the broker's level (`None` link) or a link's.
    fn set_log_level(&mut self, link: Option<&str>, level: Option<LogLevel>) -> Result<(), String> {
        match link {
            None => self.log_level = level,
            Some(id) => {
                self.links
                    .get_mut(id)
                    .ok_or_else(|| format!("no link {id}"))?
                    .log_level = level;
            }
        }
        Ok(())
    }

    /// `Op::SetLinkStopped`: whether an operator stopped a link.
    fn set_link_stopped(&mut self, id: &str, stopped: bool) -> Result<(), String> {
        if !self.links.contains_key(id) {
            return Err(format!("no link {id}"));
        }
        if stopped {
            self.stopped.insert(id.to_owned());
        } else {
            self.stopped.remove(id);
        }
        Ok(())
    }

    /// `Op::RemovePackage`: a package that no link runs.
    fn remove_package(&mut self, name: &str) -> Result<(), String> {
        let driver = format!("pkg:{name}");
        if let Some(l) = self.links.values().find(|l| l.driver == driver) {
            return Err(format!("link {} runs package {name}", l.id));
        }
        self.packages
            .remove(name)
            .ok_or_else(|| format!("no package {name}"))?;
        Ok(())
    }

    /// `Op::PutProfile`: a profile that decodes and passes its checks.
    fn put_profile(&mut self, name: &str, cbor: &[u8]) -> Result<(), String> {
        let def: ProfileDef =
            wyrm_core::codec::from_slice(cbor).map_err(|e| format!("profile {name}: {e}"))?;
        self.check_profile(name, &def)?;
        self.profiles.insert(name.to_owned(), cbor.to_vec());
        Ok(())
    }

    /// `Op::IssueBroker`: a site our CA issued a broker certificate for;
    /// never an upstream site.
    fn issue_broker(&mut self, site: &str) -> Result<(), String> {
        validate_segment(site).map_err(|e| format!("site: {e}"))?;
        if self
            .peers
            .get(site)
            .is_some_and(|p| p.dir == PeerDir::Upstream)
        {
            return Err(format!("{site} is an upstream site"));
        }
        self.issued_brokers.insert(site.to_owned());
        Ok(())
    }

    /// `Op::RenewBroker`: a downstream peer's new certificate.
    fn renew_broker(&mut self, site: &str, cert_pem: &str) -> Result<(), String> {
        let p = self
            .peers
            .get_mut(site)
            .filter(|p| p.dir == PeerDir::Downstream)
            .ok_or_else(|| format!("no downstream peer {site}"))?;
        p.cert_pem = cert_pem.to_owned();
        Ok(())
    }

    /// `Op::SetPeerCert`: an upstream peer's endpoint and our certificate
    /// from it.
    fn set_peer_cert(&mut self, site: &str, endpoint: &str, cert_pem: &str) -> Result<(), String> {
        let p = self
            .peers
            .get_mut(site)
            .filter(|p| p.dir == PeerDir::Upstream)
            .ok_or_else(|| format!("no upstream peer {site}"))?;
        p.endpoint = endpoint.to_owned();
        p.cert_pem = cert_pem.to_owned();
        Ok(())
    }

    /// `Op::SetPeerAllowFlowConfig`: whether an upstream peer's flows reach `config`.
    fn set_peer_allow_flow_config(&mut self, site: &str, on: bool) -> Result<(), String> {
        let p = self
            .peers
            .get_mut(site)
            .filter(|p| p.dir == PeerDir::Upstream)
            .ok_or_else(|| format!("no upstream peer {site}"))?;
        p.allow_flow_config = on;
        Ok(())
    }

    /// `Op::SetPeerAllowConfig`: whether an upstream peer reaches `config`.
    fn set_peer_allow_config(&mut self, site: &str, on: bool) -> Result<(), String> {
        let p = self
            .peers
            .get_mut(site)
            .filter(|p| p.dir == PeerDir::Upstream)
            .ok_or_else(|| format!("no upstream peer {site}"))?;
        p.allow_config = on;
        Ok(())
    }

    /// `Op::AddToken`: a new admission token under an id no token has.
    fn add_token(&mut self, id: &str, def: &TokenDef) -> Result<(), String> {
        validate_segment(id).map_err(|e| format!("token id: {e}"))?;
        if self.tokens.contains_key(id) {
            return Err(format!("token {id} exists"));
        }
        self.tokens.insert(id.to_owned(), def.clone());
        Ok(())
    }
}

impl wyrm_state::State for Registry {
    // 14: keys renamed by spec 0.2.0 (snapshots rebuilt through `renamed_keys`);
    // 15: `PeerDef::cert_pem`; 16: enrollments and tokens (ADR 0015);
    // 17: `PeerDef::allow_config`, `signers`; 18: `config_signers` (ADR 0018);
    // 19: history sinks and `keep_after_sync_days` (ADR 0026);
    // 20: `PackageDef::{state, previous, last_update}` (ADR 0048);
    // 21: `PeerDef::allow_flow_config`, `flow_config_signers` (ADR 0075);
    // 22: `stopped`; 23: `SetLinkPackage` (ADR 0083): an older build does not have the
    // package's driver name of such a link, so an update back restores its own registry
    const SCHEMA: u32 = 23;
    type Op = Op;

    fn apply(&mut self, op: &Op) -> Result<(), String> {
        let renamed = renamed_keys(op);
        match renamed.as_ref().unwrap_or(op) {
            Op::Install(def) => self.install_link(def)?,
            Op::Remove(id) => self.remove_link(id)?,
            Op::Update { id, mode, params } => self.update_link(id, *mode, params)?,
            Op::SetTokenHash { id, hash } => {
                self.links
                    .get_mut(id)
                    .ok_or_else(|| format!("no link {id}"))?
                    .token_hash = hash.clone();
            }
            Op::Quarantine { cn, seen } => self.quarantine_seen(cn, *seen)?,
            Op::Approve(cn) => {
                self.held.remove(cn);
                self.quarantine
                    .remove(cn)
                    .ok_or_else(|| format!("{cn} is not in quarantine"))?;
            }
            Op::Reject(cn) => self.reject(cn)?,
            Op::SetLinkGrant { id, path, level } => self.set_link_grant(id, path, *level)?,
            Op::PutWatchGroup {
                name,
                logging,
                interval_ms,
                flush_ms,
            } => self.put_watch_group(name, *logging, *interval_ms, *flush_ms)?,
            Op::RemoveWatchGroup(name) => {
                self.historian
                    .groups
                    .remove(name)
                    .ok_or_else(|| format!("no watch group {name}"))?;
            }
            Op::PutSink { name, link, groups } => self.put_sink(name, link, groups)?,
            Op::RemoveSink(name) => {
                self.historian
                    .sinks
                    .remove(name)
                    .ok_or_else(|| format!("no sink {name}"))?;
            }
            Op::RenewBroker { site, cert_pem } => self.renew_broker(site, cert_pem)?,
            Op::SetKeepAfterSync(days) => {
                if days.is_some_and(|d| d > 36_500) {
                    return Err("keep_after_sync_days: 0 to 36500".into());
                }
                self.historian.keep_after_sync_days = *days;
            }
            Op::SetWatchKey { group, id, key } => self.set_watch_key(group, id, key)?,
            Op::AddWatch { group, key } => self.add_watch(group, key)?,
            Op::SetWatchEnabled { group, id, on } => {
                self.historian
                    .groups
                    .get_mut(group)
                    .and_then(|g| g.watches.get_mut(id))
                    .ok_or_else(|| format!("no watch {group}/{id}"))?
                    .enabled = *on;
            }
            Op::RemoveWatch { group, id } => {
                self.historian
                    .groups
                    .get_mut(group)
                    .and_then(|g| g.watches.remove(id))
                    .ok_or_else(|| format!("no watch {group}/{id}"))?;
            }
            Op::SetHistoryOptions {
                auto_purge,
                keep_free_mib,
                retention_days,
            } => {
                let h = &mut self.historian;
                h.auto_purge = *auto_purge;
                h.keep_free_mib = *keep_free_mib;
                h.retention_days = *retention_days;
            }
            Op::SetLinkPackage {
                id,
                package,
                mode,
                token_hash,
            } => self.set_link_package(id, package, *mode, token_hash)?,
            Op::SetLinkStopped { id, stopped } => self.set_link_stopped(id, *stopped)?,
            Op::SetLogLevel { link, level } => self.set_log_level(link.as_deref(), *level)?,
            Op::PutPackage(def) => {
                validate_link_id(&def.name).map_err(|e| format!("package {e}"))?;
                self.packages.insert(def.name.clone(), def.clone());
            }
            Op::RemovePackage(name) => self.remove_package(name)?,
            Op::Deauthorize { id, seen } => self.deauthorize(id, *seen)?,
            Op::PutProfile { name, cbor } => self.put_profile(name, cbor)?,
            Op::RemoveProfile(name) => self.remove_profile(name)?,
            Op::AddPeer(def) => self.add_peer(def)?,
            Op::RemovePeer(site) => {
                self.peers
                    .remove(site)
                    .ok_or_else(|| format!("no peer {site}"))?;
                self.signers.remove(site);
                self.config_signers.remove(site);
                self.flow_config_signers.remove(site);
            }
            Op::IssueBroker(site) => self.issue_broker(site)?,
            Op::HoldBroker { site, seen } => self.hold_broker(site, *seen)?,
            Op::EnrollRequest {
                site,
                csr_pem,
                key_sha256,
                via,
                seen,
            } => self.enroll_request(site, csr_pem, key_sha256, via, *seen)?,
            Op::AdmitBroker {
                site,
                via,
                key_sha256,
                cert_pem,
                seen,
            } => self.admit_broker(site, via, key_sha256, cert_pem, *seen)?,
            Op::SetPeerCert {
                site,
                endpoint,
                cert_pem,
            } => self.set_peer_cert(site, endpoint, cert_pem)?,
            Op::AddToken { id, def } => self.add_token(id, def)?,
            Op::UseToken(id) => self.use_token(id)?,
            Op::DropEnrollment(site) => self.drop_enrollment(site)?,
            Op::RemoveToken(id) => {
                self.tokens
                    .remove(id)
                    .ok_or_else(|| format!("no token {id}"))?;
            }
            Op::SetPeerEnabled { site, on } => {
                self.peers
                    .get_mut(site)
                    .ok_or_else(|| format!("no peer {site}"))?
                    .enabled = *on;
            }
            Op::SetPeerAllowConfig { site, on } => self.set_peer_allow_config(site, *on)?,
            Op::SetSigners {
                upstream,
                keys,
                config,
                flow_config,
            } => self.set_signers(upstream, keys, config, flow_config)?,
            Op::SetPeerAllowFlowConfig { site, on } => {
                self.set_peer_allow_flow_config(site, *on)?
            }
            Op::SetOption { name, on } => self.options.set(*name, *on),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wyrm_state::State;

    /// Review T5: a package's update result and a log level were `String`s. Typed, they
    /// keep their names in the WAL (CBOR) and the snapshot (postcard): a record written
    /// with the `String`s reads back as the same bytes, and another name does not decode.
    #[test]
    fn update_results_and_log_levels_keep_their_bytes() {
        #[derive(Encode, Serialize)]
        struct OldReport {
            #[n(0)]
            from: String,
            #[n(1)]
            to: String,
            #[n(2)]
            at: u64,
            #[n(3)]
            result: String,
            #[n(4)]
            kept: u32,
            #[n(5)]
            new: u32,
            #[n(6)]
            gone: u32,
            #[n(7)]
            new_keys: Vec<String>,
            #[n(8)]
            gone_keys: Vec<String>,
            #[n(9)]
            reason: String,
            #[n(10)]
            links: Vec<String>,
            #[n(11)]
            changes_state: bool,
            #[n(12)]
            restore_point: bool,
        }
        #[derive(Encode)]
        enum OldOp {
            #[n(16)]
            SetLogLevel {
                #[n(0)]
                link: Option<String>,
                #[n(1)]
                level: Option<String>,
            },
        }
        let old = |result: &str| OldReport {
            from: "1.0.0".into(),
            to: "1.1.0".into(),
            at: 5,
            result: result.into(),
            kept: 1,
            new: 2,
            gone: 0,
            new_keys: vec!["l1/a".into()],
            gone_keys: vec![],
            reason: String::new(),
            links: vec!["l1".into()],
            changes_state: false,
            restore_point: true,
        };
        for r in ["checking", "ok", "rolled_back", "failed"] {
            let cbor = minicbor::to_vec(old(r)).unwrap();
            let new: UpdateReport = minicbor::decode(&cbor).unwrap();
            assert_eq!(new.result.name(), r);
            assert_eq!(minicbor::to_vec(&new).unwrap(), cbor);
            let pc = postcard::to_stdvec(&old(r)).unwrap();
            let new: UpdateReport = postcard::from_bytes(&pc).unwrap();
            assert_eq!(postcard::to_stdvec(&new).unwrap(), pc);
        }
        assert!(minicbor::decode::<UpdateReport>(&minicbor::to_vec(old("")).unwrap()).is_err());
        assert!(
            postcard::from_bytes::<UpdateReport>(&postcard::to_stdvec(&old("done")).unwrap())
                .is_err()
        );
        for level in [
            None,
            Some("error"),
            Some("warn"),
            Some("info"),
            Some("debug"),
            Some("trace"),
        ] {
            let cbor = minicbor::to_vec(OldOp::SetLogLevel {
                link: Some("l1".into()),
                level: level.map(str::to_owned),
            })
            .unwrap();
            let op: Op = minicbor::decode(&cbor).unwrap();
            let Op::SetLogLevel { level: l, .. } = &op else {
                panic!("not SetLogLevel")
            };
            assert_eq!(l.map(LogLevel::name), level);
            assert_eq!(minicbor::to_vec(&op).unwrap(), cbor);
        }
        let bad = minicbor::to_vec(OldOp::SetLogLevel {
            link: None,
            level: Some("WARN".into()),
        })
        .unwrap();
        assert!(minicbor::decode::<Op>(&bad).is_err());
    }

    fn def(id: &str, mode: Mode) -> LinkDef {
        LinkDef {
            id: id.into(),
            driver: "d".into(),
            mode,
            params: vec![0xa0],
            token_hash: "h".into(),
            rev: 1,
            origin: Origin::Runtime,
            created: 0,
            display: None,
            granted: None,
            log_level: None,
            grants: Vec::new(),
        }
    }

    /// The mark of a stopped link needs a link and goes with it: a new link of the same id
    /// starts.
    #[test]
    fn a_stopped_mark_goes_with_its_link() {
        let stop = |stopped| Op::SetLinkStopped {
            id: "l1".into(),
            stopped,
        };
        let install = || Op::Install(def("l1", Mode::Embedded));
        let mut r = Registry::default();
        assert!(r.apply(&stop(true)).is_err(), "no such link");
        r.apply(&install()).unwrap();
        r.apply(&stop(true)).unwrap();
        assert!(r.stopped.contains("l1"));
        r.apply(&stop(false)).unwrap();
        assert!(r.stopped.is_empty());
        r.apply(&stop(true)).unwrap();
        r.apply(&Op::Remove("l1".into())).unwrap();
        assert!(r.stopped.is_empty());
    }

    /// ADR 0018: an upstream's signing keys are checked, stored by
    /// upstream, cleared by an empty map and dropped with the peer.
    #[test]
    fn signers_are_checked_and_follow_the_peer() {
        let key = hex::encode(
            ed25519_dalek::SigningKey::from_bytes(&[3; 32])
                .verifying_key()
                .to_bytes(),
        );
        let one = |site: &str, keys: Vec<String>| BTreeMap::from([(site.to_owned(), keys)]);
        let mut r = Registry::default();
        let set = |r: &mut Registry, keys: BTreeMap<String, Vec<String>>| {
            r.apply(&Op::SetSigners {
                upstream: "hq".into(),
                keys: keys.clone(),
                config: keys.clone(),
                flow_config: keys,
            })
        };
        assert!(
            set(&mut r, one("hq", vec!["00".into()])).is_err(),
            "not a key"
        );
        assert!(set(&mut r, one("h q", vec![key.clone()])).is_err(), "site");
        assert!(set(&mut r, one("hq", vec![key.clone(); MAX_SIGNER_KEYS + 1])).is_err());
        let many = (0..=MAX_SIGNER_SITES)
            .map(|i| (format!("s{i}"), vec![key.clone()]))
            .collect();
        assert!(set(&mut r, many).is_err(), "too many sites");
        set(&mut r, one("hq", vec![key.clone()])).unwrap();
        assert_eq!(r.signers["hq"]["hq"], std::slice::from_ref(&key));
        assert_eq!(r.config_signers["hq"]["hq"], std::slice::from_ref(&key));
        assert_eq!(
            r.flow_config_signers["hq"]["hq"],
            std::slice::from_ref(&key)
        );
        set(&mut r, BTreeMap::new()).unwrap();
        assert!(r.signers.is_empty() && r.config_signers.is_empty());
        assert!(r.flow_config_signers.is_empty());
        r.apply(&Op::AddPeer(PeerDef {
            site: "hq".into(),
            dir: PeerDir::Upstream,
            endpoint: "quic/hq:1".into(),
            ca_pem: String::new(),
            enabled: true,
            created: 0,
            via: Vec::new(),
            cert_pem: String::new(),
            enroll: String::new(),
            key_sha256: String::new(),
            allow_config: false,
            allow_flow_config: false,
        }))
        .unwrap();
        set(&mut r, one("hq", vec![key])).unwrap();
        r.apply(&Op::SetPeerAllowConfig {
            site: "hq".into(),
            on: true,
        })
        .unwrap();
        assert!(r.peers["hq"].allow_config);
        // ADR 0075: the switch of its flows, stored on the peer
        r.apply(&Op::SetPeerAllowFlowConfig {
            site: "hq".into(),
            on: true,
        })
        .unwrap();
        assert!(r.peers["hq"].allow_flow_config);
        assert!(r
            .apply(&Op::SetPeerAllowFlowConfig {
                site: "nowhere".into(),
                on: true,
            })
            .is_err());
        r.apply(&Op::RemovePeer("hq".into())).unwrap();
        assert!(r.signers.is_empty(), "gone with the peer");
        assert!(r.config_signers.is_empty());
        assert!(r.flow_config_signers.is_empty());
    }

    /// A watch stored with a route gets its key; a key already watched in
    /// the group is refused.
    #[test]
    fn watch_keys_change_in_place() {
        let mut r = Registry::default();
        r.apply(&Op::PutWatchGroup {
            name: "g".into(),
            logging: 2,
            interval_ms: 1000,
            flush_ms: 1000,
        })
        .unwrap();
        for key in [
            "wy/c/downstream/edge/downstream/lab/x",
            "wy/edge/downstream/lab/y",
        ] {
            r.apply(&Op::AddWatch {
                group: "g".into(),
                key: key.into(),
            })
            .unwrap();
        }
        r.apply(&Op::SetWatchKey {
            group: "g".into(),
            id: "w1".into(),
            key: "wy/edge/downstream/lab/x".into(),
        })
        .unwrap();
        assert_eq!(
            r.historian.groups["g"].watches["w1"].key,
            "wy/edge/downstream/lab/x"
        );
        assert!(r
            .apply(&Op::SetWatchKey {
                group: "g".into(),
                id: "w1".into(),
                key: "wy/edge/downstream/lab/y".into(),
            })
            .is_err());
    }

    #[test]
    fn link_ids() {
        assert!(validate_link_id("plc1").is_ok());
        for bad in [".", "..", ".hidden"] {
            assert_eq!(
                validate_link_id(bad),
                Err(LinkIdError::Dot(bad.into())),
                "{bad:?}"
            );
        }
        for bad in ["a/b", "~x", ""] {
            assert!(
                matches!(validate_link_id(bad), Err(LinkIdError::Segment(_))),
                "{bad:?}"
            );
        }
        for bad in ["admin", "broker", "dataflows"] {
            assert_eq!(
                validate_link_id(bad),
                Err(LinkIdError::Reserved(bad.into())),
                "{bad:?}"
            );
        }
        for kept in OwnLink::NAMES
            .iter()
            .copied()
            .filter(|n| *n != crate::control::FLOWS_LINK)
        {
            assert!(validate_link_id(kept).is_ok(), "{kept} replays");
            assert_eq!(
                validate_new_link_id(kept),
                Err(LinkIdError::Reserved(kept.into()))
            );
        }
        assert!(validate_new_link_id("plc1").is_ok());
        assert_eq!(
            validate_new_link_id(".x"),
            Err(LinkIdError::Dot(".x".into()))
        );
    }

    /// Every text of the validators, byte for byte as before they had a type:
    /// each is shown as it is by callers in this crate and outside it.
    #[test]
    fn validator_errors_read_as_before() {
        use std::error::Error as _;
        use wyrm_core::Perm;
        let seg = || validate_segment("").unwrap_err();
        let seg_text = seg().to_string();
        let said = |e: &dyn std::error::Error, text: &str| assert_eq!(e.to_string(), text);

        said(
            &LinkIdError::Segment(seg()),
            &format!("link id: {seg_text}"),
        );
        assert!(LinkIdError::Segment(seg()).source().is_some());
        said(
            &LinkIdError::Dot("..".into()),
            "link id \"..\" may not start with '.'",
        );
        said(
            &LinkIdError::Reserved("admin".into()),
            "link id \"admin\" is reserved",
        );
        assert_eq!(
            String::from(LinkIdError::Reserved("dql".into())),
            "link id \"dql\" is reserved"
        );

        said(
            &GrantError::Root("x/y".into()),
            "x/y: starts with wy/{site}/downstream, wy/{site}/dataflows or wy/{site}/storage",
        );
        said(
            &GrantError::Section("wy/{site}/sys".into()),
            "wy/{site}/sys: only downstream, dataflows or storage (never sys)",
        );
        said(
            &GrantError::Segment {
                path: "wy/{site}/downstream/".into(),
                source: seg(),
            },
            &format!("wy/{{site}}/downstream/: {seg_text}"),
        );
        said(
            &GrantError::Suffix("wy/{site}/downstream/a/~val".into()),
            "wy/{site}/downstream/a/~val: a node path, no suffix",
        );
        said(
            &GrantError::Level(Perm::Config),
            "level config: at most write",
        );
        said(
            &GrantError::FlowsLevel,
            "flows: at most read (flows are commanded by people)",
        );
        said(
            &GrantError::StorageRoot("wy/{site}/storage".into()),
            "wy/{site}/storage: write on storage needs a folder below it \
             (wy/{site}/storage/<folder>)",
        );

        said(&SignersError::Sites, "more than 16 signing sites");
        said(
            &SignersError::Site(seg()),
            &format!("signing site: {seg_text}"),
        );
        said(&SignersError::Keys { site: "hq".into() }, "hq: 1 to 8 keys");
        said(
            &SignersError::KeyHex("hq".into()),
            "hq: a key is not 32 bytes of hex",
        );

        said(
            &WatchKeyError::Place("a/b".into()),
            "a/b: a point under wy/<site>/downstream/<link>, wy/<site>/dataflows/<flow> or \
             wy/<site>/storage",
        );
        said(
            &WatchKeyError::Segment {
                key: "wy/s/downstream/".into(),
                source: seg(),
            },
            &format!("wy/s/downstream/: {seg_text}"),
        );
        said(
            &WatchKeyError::Suffix("wy/s/downstream/l/~val".into()),
            "wy/s/downstream/l/~val: a node key, no suffix",
        );
    }

    /// Each refusal of the validators is its own variant, in the order the
    /// checks run.
    #[test]
    fn validators_refuse_by_variant() {
        use wyrm_core::Perm;
        let g = |p: &str, l| check_grant(p, l);
        assert_eq!(
            g("wy/s/downstream", Perm::Read),
            Err(GrantError::Root("wy/s/downstream".into()))
        );
        assert_eq!(
            g("wy/{site}/sys", Perm::Read),
            Err(GrantError::Section("wy/{site}/sys".into()))
        );
        assert!(matches!(
            g("wy/{site}/downstream/*", Perm::Read),
            Err(GrantError::Segment { .. })
        ));
        assert!(matches!(
            g("wy/{site}/downstream//a", Perm::Read),
            Err(GrantError::Segment { .. })
        ));
        // the path is checked before the level
        assert_eq!(
            g("wy/{site}/sys", Perm::Config),
            Err(GrantError::Section("wy/{site}/sys".into()))
        );
        assert_eq!(
            g("wy/{site}/downstream/a", Perm::Config),
            Err(GrantError::Level(Perm::Config))
        );
        assert_eq!(
            g("wy/{site}/dataflows/f", Perm::Write),
            Err(GrantError::FlowsLevel)
        );
        assert_eq!(
            g("wy/{site}/storage", Perm::Write),
            Err(GrantError::StorageRoot("wy/{site}/storage".into()))
        );
        assert_eq!(g("wy/{site}/storage", Perm::Read), Ok(()));
        assert_eq!(g("wy/{site}/storage/own", Perm::Write), Ok(()));

        let w = check_watch_key;
        assert_eq!(
            w("wy/s/sys/x"),
            Err(WatchKeyError::Place("wy/s/sys/x".into()))
        );
        assert_eq!(
            w("wy/s/downstream"),
            Err(WatchKeyError::Place("wy/s/downstream".into()))
        );
        assert!(matches!(
            w("wy/s/downstream/*"),
            Err(WatchKeyError::Segment { .. })
        ));
        assert_eq!(w("wy/s/downstream/l/p"), Ok(()));

        let keys = |site: &str, ks: &[&str]| {
            BTreeMap::from([(
                site.to_owned(),
                ks.iter().map(|k| (*k).to_owned()).collect::<Vec<_>>(),
            )])
        };
        let good = hex::encode(
            ed25519_dalek::SigningKey::from_bytes(&[7; 32])
                .verifying_key()
                .to_bytes(),
        );
        assert!(check_signers(&keys("hq", &[&good])).is_ok());
        assert!(matches!(
            check_signers(&keys("h/q", &[&good])),
            Err(SignersError::Site(_))
        ));
        assert!(matches!(
            check_signers(&keys("hq", &[])),
            Err(SignersError::Keys { site }) if site == "hq"
        ));
        assert!(matches!(
            check_signers(&keys("hq", &[good.as_str(); 9])),
            Err(SignersError::Keys { .. })
        ));
        for bad in ["zz", "00", &good[2..]] {
            assert!(
                matches!(
                    check_signers(&keys("hq", &[bad])),
                    Err(SignersError::KeyHex(site)) if site == "hq"
                ),
                "{bad}"
            );
        }
        let many: BTreeMap<String, Vec<String>> = (0..=MAX_SIGNER_SITES)
            .map(|i| (format!("s{i}"), vec![good.clone()]))
            .collect();
        assert!(matches!(check_signers(&many), Err(SignersError::Sites)));
    }

    #[test]
    fn peers_and_link_ids_do_not_overlap() {
        let mut r = Registry::default();
        let peer = |site: &str, dir, endpoint: &str| PeerDef {
            site: site.into(),
            dir,
            endpoint: endpoint.into(),
            ca_pem: "pem".into(),
            enabled: true,
            created: 0,
            via: Vec::new(),
            cert_pem: String::new(),
            enroll: String::new(),
            key_sha256: String::new(),
            allow_config: false,
            allow_flow_config: false,
        };
        r.apply(&Op::AddPeer(peer("edge", PeerDir::Downstream, "")))
            .unwrap();
        // a site edge relays cannot become a peer of its own
        let mut relay = peer("hub", PeerDir::Downstream, "");
        relay.via = vec!["cell".into()];
        r.apply(&Op::AddPeer(relay)).unwrap();
        assert!(r
            .apply(&Op::AddPeer(peer("cell", PeerDir::Downstream, "")))
            .is_err());
        let mut twice = peer("hub2", PeerDir::Downstream, "");
        twice.via = vec!["cell".into()];
        assert!(r.apply(&Op::AddPeer(twice)).is_err(), "relayed twice");
        r.apply(&Op::AddPeer(peer(
            "cloud",
            PeerDir::Upstream,
            "quic/c:7448",
        )))
        .unwrap();
        assert!(r
            .apply(&Op::AddPeer(peer("x", PeerDir::Upstream, "")))
            .is_err());
        assert!(r
            .apply(&Op::AddPeer(peer("edge", PeerDir::Downstream, "")))
            .is_err());
        let mut d = def("edge", Mode::External);
        assert!(r.apply(&Op::Install(d.clone())).is_err(), "downstream name");
        d.id = "plc".into();
        r.apply(&Op::Install(d)).unwrap();
        assert!(r
            .apply(&Op::AddPeer(peer("plc", PeerDir::Downstream, "")))
            .is_err());
        r.apply(&Op::SetPeerEnabled {
            site: "cloud".into(),
            on: false,
        })
        .unwrap();
        assert!(!r.peers["cloud"].enabled);
        r.apply(&Op::RemovePeer("edge".into())).unwrap();
        assert!(r.apply(&Op::RemovePeer("edge".into())).is_err());
    }

    /// Fields added later must not break older WAL records (a field that
    /// is not an `Option` needs `#[cbor(default)]`).
    #[test]
    fn older_records_still_decode() {
        #[derive(minicbor::Encode)]
        struct LinkDefV1 {
            #[n(0)]
            id: String,
            #[n(1)]
            driver: String,
            #[n(2)]
            mode: Mode,
            #[n(3)]
            #[cbor(with = "minicbor::bytes")]
            params: Vec<u8>,
            #[n(4)]
            token_hash: String,
            #[n(5)]
            rev: u32,
            #[n(6)]
            origin: Origin,
            #[n(7)]
            created: u64,
        }
        let old = LinkDefV1 {
            id: "plc1".into(),
            driver: "modbus".into(),
            mode: Mode::Process,
            params: vec![0xa0],
            token_hash: "h".into(),
            rev: 3,
            origin: Origin::Runtime,
            created: 7,
        };
        let bytes = minicbor::to_vec(&old).unwrap();
        let d: LinkDef = minicbor::decode(&bytes).expect("an older LinkDef decodes");
        assert_eq!((d.id.as_str(), d.rev), ("plc1", 3));
        assert!(d.grants.is_empty() && d.display.is_none() && d.log_level.is_none());

        #[derive(minicbor::Encode)]
        struct PackageDefV1 {
            #[n(0)]
            name: String,
            #[n(1)]
            version: String,
            #[n(2)]
            kind: PackageKind,
            #[n(3)]
            entry: String,
            #[n(4)]
            args: Vec<String>,
            #[n(5)]
            sha256: String,
            #[n(6)]
            source: String,
            #[n(7)]
            description: String,
            #[n(8)]
            installed: u64,
        }
        let old = PackageDefV1 {
            name: "p".into(),
            version: "1".into(),
            kind: PackageKind::Process,
            entry: "bin/x".into(),
            args: vec![],
            sha256: "00".into(),
            source: "zip".into(),
            description: String::new(),
            installed: 1,
        };
        let p: PackageDef = minicbor::decode(&minicbor::to_vec(&old).unwrap()).unwrap();
        assert!(p.requester.is_empty());
        // SCHEMA 20 (ADR 0048): a package stored before it has no previous
        // version, no update report, and writes store format 1
        assert_eq!((p.state, p.state()), (0, 1));
        assert!(p.previous.is_none() && p.last_update.is_none());

        // a PackageDef as SCHEMA 19 wrote it (with `requester`), inside its op
        #[derive(minicbor::Encode)]
        struct PackageDefV19 {
            #[n(0)]
            name: String,
            #[n(1)]
            version: String,
            #[n(2)]
            kind: PackageKind,
            #[n(3)]
            entry: String,
            #[n(4)]
            args: Vec<String>,
            #[n(5)]
            sha256: String,
            #[n(6)]
            source: String,
            #[n(7)]
            description: String,
            #[n(8)]
            installed: u64,
            #[n(9)]
            requester: Vec<(String, u8)>,
        }
        #[derive(minicbor::Encode)]
        enum OpV19 {
            #[n(14)]
            PutPackage(#[n(0)] PackageDefV19),
        }
        let old = OpV19::PutPackage(PackageDefV19 {
            name: "p".into(),
            version: "1.2.0".into(),
            kind: PackageKind::Wasm,
            entry: "p.wasm".into(),
            args: vec![],
            sha256: "00".into(),
            source: "repository https://r/index.json".into(),
            description: "d".into(),
            installed: 9,
            requester: vec![("wy/{site}/downstream/mock".into(), 2)],
        });
        let op: Op = minicbor::decode(&minicbor::to_vec(&old).unwrap())
            .expect("a SCHEMA 19 PutPackage record decodes");
        let mut r = Registry::default();
        r.apply(&op).unwrap();
        let p = &r.packages["p"];
        assert_eq!((p.version.as_str(), p.state()), ("1.2.0", 1));
        assert_eq!(p.requester.len(), 1);
        assert!(p.previous.is_none() && p.last_update.is_none());

        // and the new fields go through a record and back
        let mut new = p.clone();
        new.version = "1.3.0".into();
        new.state = 2;
        new.previous = Some(Box::new(PreviousDef {
            def: p.bare(),
            keep_until: 700,
            replaced: 100,
            changes_state: true,
            points: vec![("l1".into(), "20261113T101502Z".into())],
        }));
        new.last_update = Some(UpdateReport {
            from: "1.2.0".into(),
            to: "1.3.0".into(),
            at: 100,
            result: UpdateResult::Ok,
            kept: 3,
            new: 1,
            gone: 0,
            new_keys: vec!["l1/a".into()],
            links: vec!["l1".into()],
            changes_state: true,
            restore_point: true,
            ..UpdateReport::default()
        });
        let bytes = minicbor::to_vec(Op::PutPackage(new.clone())).unwrap();
        let Op::PutPackage(back) = minicbor::decode::<Op>(&bytes).unwrap() else {
            panic!("PutPackage")
        };
        assert_eq!(back, new);
    }

    #[test]
    fn link_grants() {
        use wyrm_core::Perm;
        let mut r = Registry::default();
        r.apply(&Op::Install(def("rec", Mode::External))).unwrap();
        let grant = |path: &str, level: Perm| Op::SetLinkGrant {
            id: "rec".into(),
            path: path.into(),
            level: level.code(),
        };
        r.apply(&grant("wy/{site}/downstream/mock", Perm::Read))
            .unwrap();
        r.apply(&grant("wy/{site}/downstream/plc1/c1", Perm::Write))
            .unwrap();
        r.apply(&grant("wy/{site}/dataflows", Perm::List)).unwrap();
        assert_eq!(r.links["rec"].grants.len(), 3);
        // a new level replaces, none removes
        r.apply(&grant("wy/{site}/downstream/mock", Perm::Write))
            .unwrap();
        r.apply(&grant("wy/{site}/dataflows", Perm::None)).unwrap();
        assert_eq!(
            r.links["rec"].grants,
            [
                LinkGrant::new("wy/{site}/downstream/mock", Perm::Write),
                LinkGrant::new("wy/{site}/downstream/plc1/c1", Perm::Write)
            ]
        );
        for (path, level) in [
            ("wy/{site}/sys/links", Perm::Read),
            ("wy/other/downstream/x", Perm::Read),
            ("wy/{site}/downstream/**", Perm::Read),
            ("wy/{site}/downstream/x/~set", Perm::Read),
            ("wy/{site}/downstream/x", Perm::Config),
            ("wy/{site}/dataflows/f1", Perm::Write),
            // ADR 0046: write on storage only into a folder, never all of it
            ("wy/{site}/storage", Perm::Write),
            ("wy/{site}/storage/dvpsm", Perm::Config),
            ("wy/{site}/storage/dvpsm/~set", Perm::Write),
        ] {
            assert!(r.apply(&grant(path, level)).is_err(), "{path} {level:?}");
        }
        // ADR 0046: storage, read anywhere in it, write in a folder
        r.apply(&grant("wy/{site}/storage", Perm::Read)).unwrap();
        r.apply(&grant("wy/{site}/storage/dvpsm/cmd", Perm::Write))
            .unwrap();
        assert_eq!(r.links["rec"].grants.len(), 4);
    }

    /// ADR 0015: a name our CA issued `broker:<site>` for never becomes an
    /// upstream site; a removed downstream broker waits in quarantine, held.
    /// ADR 0015: a request waits; another key for the same name only
    /// counts; admission clears it; held brokers keep their grant; tokens.
    #[test]
    fn enrollments_and_tokens() {
        let mut r = Registry::default();
        let ask = |site: &str, key: &str| Op::EnrollRequest {
            site: site.into(),
            csr_pem: format!("csr-{key}"),
            key_sha256: key.into(),
            via: vec!["cell".into()],
            seen: 1,
        };
        r.apply(&ask("edge", "k1")).unwrap();
        r.apply(&ask("edge", "k2")).unwrap();
        let e = &r.enrollments["edge"];
        assert_eq!(
            (e.key_sha256.as_str(), e.csr_pem.as_str(), e.conflicts),
            ("k1", "csr-k1", 1)
        );
        assert_eq!(r.quarantine["broker:edge"].attempts, 2);
        for i in 1..MAX_ENROLLMENTS {
            r.apply(&ask(&format!("s{i}"), "k")).unwrap();
        }
        assert!(
            r.apply(&ask("one-more", "k")).is_err(),
            "at most {MAX_ENROLLMENTS}"
        );
        r.apply(&Op::AdmitBroker {
            site: "edge".into(),
            via: vec!["cell".into()],
            key_sha256: "k1".into(),
            cert_pem: "cert".into(),
            seen: 2,
        })
        .unwrap();
        assert!(!r.enrollments.contains_key("edge") && !r.quarantine.contains_key("broker:edge"));
        assert!(r.issued_brokers.contains("edge"));
        assert!(r.apply(&ask("edge", "k1")).is_err(), "a peer does not wait");
        // a renewed certificate replaces the old one (review D-1); only for a downstream peer
        r.apply(&Op::RenewBroker {
            site: "edge".into(),
            cert_pem: "cert2".into(),
        })
        .unwrap();
        assert_eq!(r.peers["edge"].cert_pem, "cert2");
        assert!(r
            .apply(&Op::RenewBroker {
                site: "nobody".into(),
                cert_pem: "c".into(),
            })
            .is_err());
        r.apply(&Op::RenewBroker {
            site: "edge".into(),
            cert_pem: "cert".into(),
        })
        .unwrap();
        r.apply(&Op::HoldBroker {
            site: "edge".into(),
            seen: 3,
        })
        .unwrap();
        let held = &r.enrollments["edge"];
        assert_eq!(
            (held.key_sha256.as_str(), held.cert_pem.as_str()),
            ("k1", "cert")
        );
        r.apply(&Op::Reject("broker:edge".into())).unwrap();
        assert!(!r.enrollments.contains_key("edge"));
        assert!(r.apply(&ask("edge", "k1")).is_err(), "rejected");

        let token = |uses| TokenDef {
            sha256: "h".into(),
            uses,
            expires: 0,
            created: 0,
            by: "admin".into(),
        };
        r.apply(&Op::AddToken {
            id: "t1".into(),
            def: token(2),
        })
        .unwrap();
        r.apply(&Op::UseToken("t1".into())).unwrap();
        assert_eq!(r.tokens["t1"].uses, 1);
        r.apply(&Op::UseToken("t1".into())).unwrap();
        assert!(!r.tokens.contains_key("t1"), "used up");
        r.apply(&Op::AddToken {
            id: "t2".into(),
            def: token(0),
        })
        .unwrap();
        r.apply(&Op::UseToken("t2".into())).unwrap();
        assert_eq!(r.tokens["t2"].uses, 0, "no limit");
        r.apply(&Op::RemoveToken("t2".into())).unwrap();
        assert!(r.tokens.is_empty());
    }

    #[test]
    fn downstream_brokers_issued_and_held() {
        let mut r = Registry::default();
        let peer = |site: &str, dir, endpoint: &str| PeerDef {
            site: site.into(),
            dir,
            endpoint: endpoint.into(),
            ca_pem: String::new(),
            enabled: true,
            created: 0,
            via: Vec::new(),
            cert_pem: String::new(),
            enroll: String::new(),
            key_sha256: String::new(),
            allow_config: false,
            allow_flow_config: false,
        };
        r.apply(&Op::IssueBroker("edge".into())).unwrap();
        r.apply(&Op::AddPeer(peer("edge", PeerDir::Downstream, "")))
            .unwrap();
        // its certificate would match an upstream subject `broker:edge`
        r.apply(&Op::RemovePeer("edge".into())).unwrap();
        assert!(r
            .apply(&Op::AddPeer(peer("edge", PeerDir::Upstream, "quic/e:1")))
            .is_err());
        r.apply(&Op::AddPeer(peer("cloud", PeerDir::Upstream, "quic/c:1")))
            .unwrap();
        assert!(
            r.apply(&Op::IssueBroker("cloud".into())).is_err(),
            "upstream"
        );

        r.apply(&Op::AddPeer(peer("edge", PeerDir::Downstream, "")))
            .unwrap();
        assert!(
            r.apply(&Op::Quarantine {
                cn: "broker:edge".into(),
                seen: 1
            })
            .is_err(),
            "a peer is not quarantined"
        );
        r.apply(&Op::HoldBroker {
            site: "edge".into(),
            seen: 2,
        })
        .unwrap();
        assert!(!r.peers.contains_key("edge"));
        assert!(r.quarantine.contains_key("broker:edge") && r.held.contains("broker:edge"));
        assert!(
            r.apply(&Op::HoldBroker {
                site: "cloud".into(),
                seen: 3
            })
            .is_err(),
            "upstream sites are not held"
        );
        r.apply(&Op::Approve("broker:edge".into())).unwrap();
        assert!(!r.held.contains("broker:edge"));
        assert!(r
            .apply(&Op::Quarantine {
                cn: "broker:no/site".into(),
                seen: 4
            })
            .is_err());
    }

    /// The store in `dir` opened again just after this thread dropped it. A test of this
    /// binary that starts a process (`git`, a link) gives the child a copy of every descriptor
    /// from its fork to its exec: `O_CLOEXEC` closes them only at the exec, and the copy of
    /// `LOCK` keeps the `flock` of the store just dropped for that moment (issue #203). So an
    /// `InUse` is tried again, for at most one second.
    fn reopen(dir: &std::path::Path) -> wyrm_state::Result<wyrm_state::Store<Registry>> {
        let mut tries = 0;
        loop {
            match wyrm_state::Store::<Registry>::open(dir, b"state-key") {
                Err(wyrm_state::StateError::InUse(_)) if tries < 100 => {
                    tries += 1;
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                r => return r,
            }
        }
    }

    /// Typing audit T4 for link grants. They were `(path, code)` pairs, and a code this build
    /// did not know was skipped where a grant was read (`filter_map(.. .ok()?)`). Now a
    /// grant holds its `Perm`, an older store opens unchanged (its WAL records and snapshot
    /// have the pair's bytes), and an unknown code refuses the store instead of vanishing.
    #[test]
    fn link_grants_of_an_older_store_load_typed_and_an_unknown_code_refuses_it() {
        use wyrm_core::Perm;
        // the stored form is the pair's, byte for byte
        let g = LinkGrant::new("wy/{site}/downstream/plc", Perm::Write);
        let pair = ("wy/{site}/downstream/plc".to_string(), Perm::Write.code());
        assert_eq!(
            minicbor::to_vec(&g).unwrap(),
            minicbor::to_vec(&pair).unwrap()
        );
        assert_eq!(
            postcard::to_stdvec(&g).unwrap(),
            postcard::to_stdvec(&pair).unwrap()
        );

        // a WAL written by the code before: `Install` with the grants as pairs
        #[derive(minicbor::Encode)]
        struct LinkDefPairs {
            #[n(0)]
            id: String,
            #[n(1)]
            driver: String,
            #[n(2)]
            mode: Mode,
            #[n(3)]
            #[cbor(with = "minicbor::bytes")]
            params: Vec<u8>,
            #[n(4)]
            token_hash: String,
            #[n(5)]
            rev: u32,
            #[n(6)]
            origin: Origin,
            #[n(7)]
            created: u64,
            #[n(11)]
            grants: Vec<(String, u8)>,
        }
        #[derive(minicbor::Encode)]
        enum OpPairs {
            #[n(0)]
            Install(#[n(0)] LinkDefPairs),
        }
        impl<'b, C> minicbor::Decode<'b, C> for OpPairs {
            fn decode(
                _: &mut minicbor::Decoder<'b>,
                _: &mut C,
            ) -> Result<Self, minicbor::decode::Error> {
                Err(minicbor::decode::Error::message("written only"))
            }
        }
        #[derive(Clone, Default, Serialize, Deserialize)]
        struct Writer;
        impl wyrm_state::State for Writer {
            const SCHEMA: u32 = Registry::SCHEMA;
            type Op = OpPairs;
            fn apply(&mut self, _: &OpPairs) -> Result<(), String> {
                Ok(())
            }
        }
        let old_wal = |name: &str, grants: Vec<(String, u8)>| {
            let dir = std::env::temp_dir().join(format!("wyrm-reg-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            let mut s = wyrm_state::Store::<Writer>::open(&dir, b"state-key").unwrap();
            s.apply(OpPairs::Install(LinkDefPairs {
                id: "rec".into(),
                driver: "d".into(),
                mode: Mode::External,
                params: vec![0xa0],
                token_hash: "h".into(),
                rev: 1,
                origin: Origin::Runtime,
                created: 0,
                grants,
            }))
            .unwrap();
            dir
        };
        let pairs = vec![
            ("wy/{site}/downstream/plc".to_string(), Perm::Write.code()),
            ("wy/{site}/dataflows".to_string(), Perm::List.code()),
        ];
        let dir = old_wal("pairs", pairs);
        let s = reopen(&dir).unwrap();
        let grants = s.state().links["rec"].grants.clone();
        drop(s);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(
            grants,
            [
                LinkGrant::new("wy/{site}/downstream/plc", Perm::Write),
                LinkGrant::new("wy/{site}/dataflows", Perm::List)
            ]
        );
        // the same WAL with a code this build does not know: the store does not open
        let dir = old_wal("unknown", vec![("wy/{site}/downstream/plc".to_string(), 9)]);
        let r = reopen(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        match r {
            Ok(s) => panic!(
                "opened with {:?}",
                s.state().links.get("rec").map(|d| &d.grants)
            ),
            Err(e) => assert!(e.to_string().contains("unknown level code 9"), "{e}"),
        }

        // a snapshot body with an unknown code does not decode (else the store would rebuild
        // from the WAL without a word): today's registry with one code byte changed
        let mut r = Registry::default();
        let mut d = def("rec", Mode::External);
        d.grants = vec![LinkGrant::new(
            "wy/{site}/downstream/unique-path",
            Perm::Read,
        )];
        r.links.insert("rec".into(), d);
        let mut bytes = postcard::to_stdvec(&r).unwrap();
        assert!(postcard::from_bytes::<Registry>(&bytes).is_ok());
        let path = b"wy/{site}/downstream/unique-path";
        let at = bytes.windows(path.len()).position(|w| w == path).unwrap() + path.len();
        assert_eq!(bytes[at], Perm::Read.code());
        bytes[at] = 9;
        // (postcard keeps no message of a custom error: the refusal is the proof)
        assert!(postcard::from_bytes::<Registry>(&bytes).is_err());
    }

    /// WAL records written before spec 0.2.0 replay under the new section
    /// names: grants, package requests and watches.
    #[test]
    fn keys_before_spec_0_2_replay_renamed() {
        use wyrm_core::Perm;
        let mut r = Registry::default();
        let mut d = def("rec", Mode::External);
        d.grants = vec![LinkGrant::new("wy/{site}/flows/f1", Perm::Read)];
        r.apply(&Op::Install(d)).unwrap();
        r.apply(&Op::SetLinkGrant {
            id: "rec".into(),
            path: "wy/{site}/down/plc1".into(),
            level: Perm::Write.code(),
        })
        .unwrap();
        assert_eq!(
            r.links["rec"].grants,
            [
                LinkGrant::new("wy/{site}/dataflows/f1", Perm::Read),
                LinkGrant::new("wy/{site}/downstream/plc1", Perm::Write)
            ]
        );
        r.apply(&Op::PutWatchGroup {
            name: "g".into(),
            logging: 2,
            interval_ms: 1000,
            flush_ms: 1000,
        })
        .unwrap();
        r.apply(&Op::AddWatch {
            group: "g".into(),
            key: "wy/s/down/mock/p0".into(),
        })
        .unwrap();
        let w: Vec<&str> = r.historian.groups["g"]
            .watches
            .values()
            .map(|w| w.key.as_str())
            .collect();
        assert_eq!(w, ["wy/s/downstream/mock/p0"]);
    }

    #[test]
    fn watch_groups_and_watches() {
        let mut r = Registry::default();
        let group = |name: &str, logging: u8, interval_ms: u64| Op::PutWatchGroup {
            name: name.into(),
            logging,
            interval_ms,
            flush_ms: 1000,
        };
        let watch = |key: &str| Op::AddWatch {
            group: "g".into(),
            key: key.into(),
        };
        r.apply(&group("g", 2, 60_000)).unwrap();
        r.apply(&watch("wy/s/downstream/mock/g0/p0")).unwrap();
        r.apply(&watch("wy/s/dataflows/f1/out")).unwrap();
        assert!(
            r.apply(&watch("wy/s/downstream/mock/g0/p0")).is_err(),
            "twice"
        );
        for bad in [
            "wy/s/sys/links",
            "wy/s/downstream",
            "wy/s/downstream/mock/**",
            "wy/s/downstream/mock/p/~val",
            "downstream/mock/p",
        ] {
            assert!(r.apply(&watch(bad)).is_err(), "{bad}");
        }
        let g = &r.historian.groups["g"];
        assert_eq!(g.watches.keys().collect::<Vec<_>>(), ["w1", "w2"]);
        // ids are not reused after a removal of an earlier one
        r.apply(&Op::RemoveWatch {
            group: "g".into(),
            id: "w1".into(),
        })
        .unwrap();
        r.apply(&watch("wy/s/downstream/mock/g0/p1")).unwrap();
        assert!(r.historian.groups["g"].watches.contains_key("w3"));
        r.apply(&Op::SetWatchEnabled {
            group: "g".into(),
            id: "w3".into(),
            on: false,
        })
        .unwrap();
        assert!(!r.historian.groups["g"].watches["w3"].enabled);
        // an edit keeps the watches
        r.apply(&group("g", 1, 5_000)).unwrap();
        assert_eq!(r.historian.groups["g"].watches.len(), 2);
        assert_eq!(r.historian.groups["g"].logging, 1);
        assert!(r.apply(&group("bad", 9, 1000)).is_err(), "logging code");
        assert!(r.apply(&group("bad", 1, 10)).is_err(), "interval");
        assert!(r.apply(&group("~x", 1, 1000)).is_err(), "name");
        r.apply(&Op::RemoveWatchGroup("g".into())).unwrap();
        assert!(r.historian.groups.is_empty());
        r.apply(&Op::SetHistoryOptions {
            auto_purge: false,
            keep_free_mib: 10,
            retention_days: 30,
        })
        .unwrap();
        assert_eq!(r.historian.retention_days, 30);
    }

    #[test]
    fn history_sinks() {
        let mut r = Registry::default();
        assert_eq!(
            r.historian.keep_after_sync_days,
            Some(90),
            "owner decision 2"
        );
        r.links.insert("rec".into(), def("rec", Mode::External));
        r.apply(&Op::PutWatchGroup {
            name: "g".into(),
            logging: 2,
            interval_ms: 60_000,
            flush_ms: 1000,
        })
        .unwrap();
        let sink = |name: &str, link: &str, groups: &[&str]| Op::PutSink {
            name: name.into(),
            link: link.into(),
            groups: groups.iter().map(|g| (*g).to_owned()).collect(),
        };
        r.apply(&sink("cloud", "rec", &["g", "g"])).unwrap();
        assert_eq!(r.historian.sinks["cloud"].groups, ["g"], "deduplicated");
        assert!(r.apply(&sink("x", "nope", &[])).is_err(), "no such link");
        assert!(
            r.apply(&sink("x", "rec", &["nope"])).is_err(),
            "no such group"
        );
        assert!(r.apply(&sink("~x", "rec", &[])).is_err(), "name");
        for i in 1..MAX_SINKS {
            r.apply(&sink(&format!("s{i}"), "rec", &[])).unwrap();
        }
        assert!(
            r.apply(&sink("one_more", "rec", &[])).is_err(),
            "at most {MAX_SINKS}"
        );
        // an edit of an existing one is not one more
        r.apply(&sink("cloud", "rec", &[])).unwrap();
        r.apply(&Op::RemoveSink("s1".into())).unwrap();
        assert!(r.apply(&Op::RemoveSink("s1".into())).is_err());
        r.apply(&Op::SetKeepAfterSync(None)).unwrap();
        assert_eq!(r.historian.keep_after_sync_days, None);
        assert!(r.apply(&Op::SetKeepAfterSync(Some(40_000))).is_err());
        // deauthorizing the link removes its sinks, so does removing it
        let mut held = r.clone();
        held.links.get_mut("rec").unwrap().origin = Origin::Runtime;
        held.apply(&Op::Deauthorize {
            id: "rec".into(),
            seen: 1,
        })
        .unwrap();
        assert!(held.historian.sinks.is_empty());
        r.apply(&Op::Remove("rec".into())).unwrap();
        assert!(r.historian.sinks.is_empty());
    }

    #[test]
    fn deauthorized_links_go_back_to_quarantine() {
        let mut r = Registry::default();
        r.apply(&Op::Install(def("dev", Mode::External))).unwrap();
        r.apply(&Op::Install(def("emb", Mode::Embedded))).unwrap();
        assert!(r
            .apply(&Op::Deauthorize {
                id: "emb".into(),
                seen: 5
            })
            .is_err());
        r.apply(&Op::Deauthorize {
            id: "dev".into(),
            seen: 5,
        })
        .unwrap();
        assert!(!r.links.contains_key("dev") && !r.retired.contains("dev"));
        assert!(r.quarantine.contains_key("dev") && r.held.contains("dev"));
        // a manual Authorize (approve + install) clears the hold
        r.apply(&Op::Approve("dev".into())).unwrap();
        assert!(!r.held.contains("dev"));
        r.apply(&Op::Install(def("dev", Mode::External))).unwrap();
    }

    #[test]
    fn removed_remote_ids_are_retired() {
        let mut r = Registry::default();
        r.apply(&Op::Install(def("plc1", Mode::Process))).unwrap();
        r.apply(&Op::Remove("plc1".into())).unwrap();
        assert!(r.apply(&Op::Install(def("plc1", Mode::Process))).is_err());
        assert!(r
            .apply(&Op::Quarantine {
                cn: "plc1".into(),
                seen: 1
            })
            .is_err());
        // embedded links have no certificate: the id may come back
        let mut e = def("emb", Mode::Embedded);
        e.token_hash.clear();
        r.apply(&Op::Install(e.clone())).unwrap();
        r.apply(&Op::Remove("emb".into())).unwrap();
        r.apply(&Op::Install(e)).unwrap();
        assert!(r.apply(&Op::Install(def("..", Mode::External))).is_err());
        // remote, then switched to embedded: the certificate still exists
        r.apply(&Op::Install(def("sw", Mode::Process))).unwrap();
        r.apply(&Op::Update {
            id: "sw".into(),
            mode: Mode::Embedded,
            params: vec![0xa0],
        })
        .unwrap();
        r.apply(&Op::Remove("sw".into())).unwrap();
        assert!(r.retired.contains("sw"));
    }
}
