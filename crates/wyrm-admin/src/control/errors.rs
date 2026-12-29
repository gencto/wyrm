//! Typed errors of the control plane: role grants, components, CA files,
//! enrollment, relay lists and installs.

use super::*;

/// Why the user gateway did not change a role's grants: the gateway's own
/// error, said as it says it.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct RoleGrantsError(#[source] pub Box<dyn std::error::Error + Send + Sync>);

/// `update_permissions` refused by the gateway: the role or grant asked for
/// is not one it takes.
impl From<RoleGrantsError> for LinkError {
    fn from(e: RoleGrantsError) -> Self {
        LinkError::invalid_parameter(e.to_string())
    }
}

/// Why a `wasm` package's entry was not put into the component store.
#[derive(Debug, thiserror::Error)]
pub enum ComponentError {
    /// The entry was not read from the package's directory.
    #[error(transparent)]
    Read(backups::FileError),
    /// The component store was not made or written.
    #[error("{0}")]
    Store(#[source] std::io::Error),
}

/// Why a PEM text is not the CA certificate of an upstream site.
#[derive(Debug, thiserror::Error)]
pub enum CaPemError {
    #[error("CA certificate: larger than 16 KiB")]
    TooLarge,
    #[error("CA certificate: {0}")]
    Pem(#[source] x509_parser::nom::Err<x509_parser::error::PEMError>),
    /// Another PEM block, or more than one.
    #[error("CA certificate: expected exactly one PEM CERTIFICATE")]
    NotOne,
    #[error("CA certificate: {0}")]
    Parse(#[source] x509_parser::nom::Err<x509_parser::error::X509Error>),
    #[error("not a CA certificate (no CA basic constraint)")]
    NotCa,
}

/// `sys/upstream ▸ add` with a CA that is not one.
impl From<CaPemError> for LinkError {
    fn from(e: CaPemError) -> Self {
        LinkError::invalid_parameter(e.to_string())
    }
}

/// Why an upstream site gave no answer to an enrollment request, or one
/// that is not taken. The text is `sys/upstream/<site>/status`. No variant
/// holds the key or the token.
#[derive(Debug, thiserror::Error)]
pub enum EnrollError {
    #[error("no key for this upstream site: add it again")]
    NoKey,
    /// The certificate request was not made from the key.
    #[error("{0}")]
    Csr(#[source] Error),
    /// The upstream site's CA was not written for the TLS client.
    #[error("{0}")]
    CaFile(#[source] std::io::Error),
    /// The client's configuration was refused.
    #[error("{0}")]
    Config(#[source] Error),
    #[error("unreachable: {enroll}: {source}")]
    Open {
        enroll: String,
        #[source]
        source: zenoh::Error,
    },
    #[error("no answer")]
    NoAnswer,
    #[error("unreachable: {0}")]
    Call(#[source] wyrm_client::ClientError),
    #[error("bad answer: no certificate")]
    NoCertificate,
    #[error("bad answer: certificate: {0}")]
    CertPem(#[source] x509_parser::nom::Err<x509_parser::error::PEMError>),
    #[error("bad answer: certificate: {0}")]
    CertParse(#[source] x509_parser::nom::Err<x509_parser::error::X509Error>),
    /// The certificate names another subject; holds its CN (`?` for none).
    #[error("bad answer: certificate for {0}")]
    CertFor(String),
    #[error("bad answer: certificate for another key")]
    CertKey,
    #[error("bad answer: no port")]
    NoPort,
    /// No status this broker knows, or a field of the wrong type (an extra name of another
    /// version is left).
    #[error("bad answer: {0}")]
    BadAnswer(#[source] wyrm_core::decode::DecodeError),
}

/// Why the sites a downstream broker relays are not free here.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ViaError {
    #[error("via: {0}")]
    Segment(#[source] wyrm_core::keyspace::KeyError),
    /// This site, the broker itself, a peer, a site a peer relays, or named
    /// twice; holds the site.
    #[error("via {0}: this broker, a peer or already relayed")]
    Taken(String),
}

/// Authorize or admit a broker that relays sites that are not free.
impl From<ViaError> for LinkError {
    fn from(e: ViaError) -> Self {
        LinkError::invalid_parameter(e.to_string())
    }
}

/// Why a package or its link was not installed. The text is the `message`
/// of the install result (`success: false`).
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error(transparent)]
    LinkId(#[from] crate::registry::LinkIdError),
    /// The task that unpacked the package ended.
    #[error("{0}")]
    Join(#[source] tokio::task::JoinError),
    /// The zip is no package, or its files were not put in place.
    #[error(transparent)]
    Package(#[from] packages::PackageError),
    #[error("process links need a tls/ listener on the broker")]
    NoListener,
    /// The same file was not installed since the broker started ([`Control::install_file`]).
    #[error("this file was not installed before: {0}")]
    FailedBefore(String),
    /// Another operation holds the package.
    #[error("{}", .0.message)]
    Claimed(LinkError),
    /// The link is there and runs another driver.
    #[error("link {link} exists and runs {driver}")]
    OtherDriver { link: String, driver: String },
    /// Rights the package asks for and the caller did not accept.
    #[error(
        "{name} {version} asks for: {}. Nothing is installed: read them, then install again \
         with Accept Requested Rights",
        .asks.join("; ")
    )]
    Asks {
        name: String,
        version: String,
        asks: Vec<String>,
    },
    #[error("{name} {version} is installed with other content")]
    OtherContent { name: String, version: String },
    #[error(transparent)]
    Component(#[from] ComponentError),
    #[error(transparent)]
    Update(#[from] updates::UpdateError),
    /// What an earlier install left in the version's place was not removed.
    #[error(transparent)]
    Left(backups::FileError),
    /// The registry did not take the package.
    #[error("{0}")]
    Registry(#[source] StateError),
    /// The package's node was not declared.
    #[error("{0}")]
    Declare(#[source] LinkError),
    /// The link was not installed.
    #[error("{0}")]
    Link(#[source] LinkError),
    /// A grant the package asks for was not set.
    #[error("{0}")]
    Grant(#[source] LinkError),
    /// The link did not start again with its grants.
    #[error("{0}")]
    Restart(#[source] LinkError),
    #[error("no packages.repository")]
    NoRepository,
    /// The index was not read; holds why, as the catalogue shows it.
    #[error("repository unreachable: {0}")]
    RepoUnreachable(String),
    #[error("the repository index is still loading")]
    RepoLoading,
    #[error("no package {0} in the repository")]
    NotInRepo(String),
    #[error("{package}: no build for this host ({host})")]
    NoBuild { package: String, host: String },
    /// The asset's URL does not resolve against the index's (as
    /// `wyrm_link_sdk::package::resolve` says it).
    #[error("{0}")]
    AssetUrl(String),
    #[error(transparent)]
    Fetch(#[from] crate::fetch::FetchError),
    #[error(transparent)]
    Git(#[from] crate::git::GitError),
    /// The zip is not the one the index names; holds what was fetched.
    #[error("{package}: sha256 {got} does not match the index")]
    Sha { package: String, got: String },
    #[error(transparent)]
    NoUpdate(#[from] updates::NoUpdate),
}
