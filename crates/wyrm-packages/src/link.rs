//! What a link is by name: its id, how it runs, the sections of a site and the grants on them.

use minicbor::{Decode, Encode};
use serde::{Deserialize, Serialize};
use wyrm_core::keyspace::{self, validate_segment};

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

wyrm_core::name_enum! {
    /// The links the broker serves itself, in its own process: none is in the registry, and
    /// no link of the registry takes the id of one.
    pub enum OwnLink as "the broker's own link" without codec {
        Dataflows => "dataflows",
        Storage => "storage",
        Scheduler => "scheduler",
        Dql => "dql",
        Alarm => "alarm",
    }
}

impl OwnLink {
    /// A built-in link under `downstream`: its id is reserved there, and the admin makes its
    /// own keys.
    pub fn is_builtin(self) -> bool {
        match self {
            OwnLink::Scheduler | OwnLink::Dql | OwnLink::Alarm => true,
            OwnLink::Dataflows | OwnLink::Storage => false,
        }
    }

    /// `true` for the id of a built-in link ([`OwnLink::is_builtin`]).
    pub fn builtin_id(id: &str) -> bool {
        Self::from_name(id).is_some_and(Self::is_builtin)
    }
}

/// Link id of the flow engine (rooted at `wy/<site>/dataflows`); reserved.
pub const FLOWS_LINK: &str = OwnLink::Dataflows.name();
/// Link id of the broker storage (rooted at `wy/<site>/storage`, ADR 0017).
pub const STORAGE_LINK: &str = OwnLink::Storage.name();
/// Link id of the embedded scheduler (`wy/<site>/downstream/scheduler`, ADR 0022): not a
/// registry link; it signs its writes with its own requester key, trusted by every link.
pub const SCHEDULER_LINK: &str = OwnLink::Scheduler.name();
/// Link id of the embedded DQL link (`wy/<site>/downstream/dql`, ADR 0025): a built-in link as
/// the scheduler, with its own requester key for its sinks.
pub const DQL_LINK: &str = OwnLink::Dql.name();
/// Link id of the embedded alarm link (`wy/<site>/downstream/alarm`, ADR 0034): a built-in
/// link as the scheduler; it reads the tree and writes nothing, so links need not trust its key.
pub const ALARM_LINK: &str = OwnLink::Alarm.name();
wyrm_core::name_enum! {
    /// A section of a site an upstream site reads (spec 01), in the order of the rules.
    pub enum Section as "site section" without codec {
        Downstream => "downstream",
        Dataflows => "dataflows",
        Sys => "sys",
        Upstream => "upstream",
        Storage => "storage",
    }
}

impl Section {
    /// Sections an upstream site may send `~set`/`~act` queries to (ADR 0018); `sys` only
    /// with `allow_config`. Also the sections a link's grant and a historian watch may name.
    pub const COMMANDED: [Section; 3] = [Section::Downstream, Section::Dataflows, Section::Storage];

    /// `true` for a section of [`Section::COMMANDED`].
    pub fn is_commanded(self) -> bool {
        Self::COMMANDED.contains(&self)
    }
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

/// What a process link reaches on the host beyond its own directory (ADR 0085). A grant is a
/// class, not a port or a device: those are added later, inside the link's own tree.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Encode, Decode)]
pub struct HostGrants {
    /// `/dev`: the serial ports the broker's user may open.
    #[n(0)]
    pub serial: bool,
    /// Binding a TCP port, any.
    #[n(1)]
    pub listen: bool,
    /// The parameter of the link that lists directories it reads and writes, one absolute
    /// path per line.
    #[n(2)]
    pub paths_param: Option<String>,
}

impl HostGrants {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// What of these `have` lacks.
    pub fn beyond(&self, have: &HostGrants) -> HostGrants {
        HostGrants {
            serial: self.serial && !have.serial,
            listen: self.listen && !have.listen,
            paths_param: self
                .paths_param
                .clone()
                .filter(|p| have.paths_param.as_ref() != Some(p)),
        }
    }

    /// Each grant in words, for the person who gives it and for the audit journal.
    pub fn in_words(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.serial {
            out.push("serial ports of this host".to_owned());
        }
        if self.listen {
            out.push("binding a TCP port".to_owned());
        }
        if let Some(p) = &self.paths_param {
            out.push(format!("reading and writing the directories in {p}"));
        }
        out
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
