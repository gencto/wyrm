//! WYRM connector SDK.
//!
//! A driver implements [`Link`]; the SDK owns everything else for its subtree
//! `wy/<site>/downstream/<link>/**`: the [`NodeTree`](tree::NodeTree), one queryable
//! routed by suffix (`~meta` / `~set` / `~act/<a>`), `ptok` checks before any
//! driver call, value validation, liveliness, and `~meta`/`~val` publication
//! with the QoS from spec 05.
//!
//! QoS of `~set`/`~act` replies follows the query (Zenoh ≥ 1.10), so the
//! requester (`wyrm-client`) sets `InteractiveHigh + Block`.

#![forbid(unsafe_code)]

pub mod agent;
pub mod auth;
pub mod ctx;
pub mod driver;
pub mod feed;
pub mod guard;
#[cfg(feature = "harness")]
pub mod harness;
mod keys;
pub mod limits;
pub mod link;
#[cfg(feature = "package")]
pub mod official;
pub use wyrm_net::outbound;
#[cfg(feature = "package")]
pub mod package;
pub mod params;
#[cfg(feature = "process")]
pub mod process;
pub mod runtime;
pub mod seal;
pub mod support;
#[cfg(feature = "tls62351")]
pub mod tls62351;
pub mod tree;

pub use auth::{Caller, LimitedKey, Signer, Subject};
pub use ctx::{LinkCtx, PointPublisher};
/// Admin `ptok` public key type (Ed25519).
pub use ed25519_dalek::VerifyingKey;
pub use wyrm_driver_api::error::{self, LinkError, Result};
#[cfg(feature = "harness")]
pub use harness::TestHarness;
pub use keys::{LONGEST_LIST, LONGEST_PATH, MOST_FOLDERS, MOST_TOLD, WIDEST};
pub use link::{Link, ReplySink};
pub use params::{Fields, FromParams};
pub use runtime::{spawn, LinkConfig, LinkHandle};
pub use support::{Metrics, Secret, SecretBytes, SecretLine, SecretStore};
pub use wyrm_client::KeyIds;
/// The clock of value timestamps (µs since the Unix epoch): `wyrm_core::clock::now_us`,
/// re-exported so that a link needs no direct `wyrm-core` dependency for it. Code inside the
/// workspace's own crates may use either path; there is no third one.
pub use wyrm_core::clock::now_us;
/// `#[derive(Params)]` / `#[derive(ParamEnum)]` for driver parameters (ADR 0004).
mod args_rules;
pub use wyrm_core::args::{Args, Patch};
pub use wyrm_link_sdk_derive::{Args, ParamEnum, Params};

/// Version of the contract between the broker and a process link: the
/// environment it is started with and the shape of the `hello` reply (params,
/// secrets, trust lists). A link package names the version it was built for
/// (`wyrm-link.json` `wyrm_link`, ADR 0011); the broker refuses another one.
pub const LINK_PROTOCOL: u32 = 1;

/// Link secret with the signing key (32 bytes) of a link that has grants
/// (a requester, as DSA `isRequester`): its `ptok`s for `~set`/`~act` on
/// other links, which trust the key only up to each grant's level and
/// path. Created by the broker; see [`LinkCtx::requester_key`].
pub const REQUESTER_KEY: &str = ".requester_key";
