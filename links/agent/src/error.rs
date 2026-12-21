//! Why the agent refuses: typed errors whose text is what the model, the person and the log
//! get (docs/rust-rules.md rule 4). A caller that still passes text on takes it by
//! `String::from`.

use wyrm_core::decode::DecodeError;

/// A node the agent may not name, read or change ([`crate::tools::Policy`]).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PolicyError {
    #[error("{key}: this agent serves site {site:?} only")]
    OtherSite { key: String, site: String },
    #[error("{0}: give a node key (no empty, `~…` or wildcard segments)")]
    NotANode(String),
    #[error("{0}: the agent may not change its own subtree")]
    OwnChange(String),
    #[error("allowed_prefixes is empty: this agent may not change anything")]
    NothingAllowed,
    #[error("{node} is outside allowed_prefixes {allowed:?}")]
    OutsideChange { node: String, allowed: Vec<String> },
    #[error("{0}: the agent may not read its own subtree")]
    OwnRead(String),
    #[error(
        "{node} is outside allowed_prefixes {allowed:?} and {public}/**: the agent may not read it"
    )]
    OutsideRead {
        node: String,
        allowed: Vec<String>,
        public: String,
    },
}

/// A param `api_base` that is no base of the API.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BaseError {
    #[error("api_base must start with https:// and name a host")]
    Scheme,
    #[error("api_base: bad host")]
    Host,
}

/// Why no client of the model's API was made.
#[derive(Debug, thiserror::Error)]
pub enum ClientError {
    #[error(transparent)]
    Base(#[from] BaseError),
    #[error("tls: {0}")]
    Tls(#[from] rustls::Error),
}

/// A stored plan that does not read.
#[derive(Debug, thiserror::Error)]
pub enum PlanError {
    #[error("plan: {0}")]
    Codec(#[from] wyrm_core::codec::CodecError),
    #[error(transparent)]
    Record(#[from] DecodeError),
}

/// Why a step has no request body.
#[derive(Debug, thiserror::Error)]
pub enum PayloadError {
    #[error("the step sends no request")]
    NoRequest,
    #[error(transparent)]
    Encode(#[from] wyrm_client::ClientError),
}

/// A suggestion of the model that is not taken (tool `suggest`).
#[derive(Debug, thiserror::Error)]
pub enum SuggestError {
    #[error(transparent)]
    Input(#[from] DecodeError),
    #[error("`label` (text) is required")]
    Label,
    #[error("`changes` must be a number of changes, 0 to 50")]
    Changes,
    #[error("`step` must be the number of a plan step (1..{0})")]
    Step(usize),
    #[error("`rows` must be an array of at most {0} rows")]
    Rows(usize),
    #[error(transparent)]
    Policy(#[from] PolicyError),
    #[error("{0}: the asker of this task may not read it")]
    Asker(String),
    #[error("{0} is in two rows")]
    Twice(String),
    #[error("every row needs `path` and `label`")]
    Row,
}

macro_rules! as_text {
    ($($t:ty),*) => {$(
        impl From<$t> for String {
            fn from(e: $t) -> Self {
                e.to_string()
            }
        }
    )*};
}
as_text!(
    PolicyError,
    BaseError,
    ClientError,
    PlanError,
    PayloadError,
    SuggestError
);
