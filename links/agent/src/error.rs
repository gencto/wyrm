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

/// Why a step is not added to the plan (tool `propose`).
#[derive(Debug, thiserror::Error)]
pub enum ProposeError {
    #[error(transparent)]
    Input(#[from] DecodeError),
    #[error("flow_apply is not supported by this agent yet")]
    FlowApply,
    #[error("unknown op {0:?}; use set, invoke, wait, expect or sleep")]
    UnknownOp(String),
    #[error("`path` (string) is required")]
    Path,
    #[error("`action` (string) is required")]
    Action,
    #[error("`value` is required for set")]
    Value,
    #[error("`{0}` must be a number of seconds")]
    Seconds(&'static str),
    #[error("`after`: numbers of earlier steps (1..{0}) are expected")]
    After(usize),
    #[error(transparent)]
    Policy(#[from] PolicyError),
    /// The action's name is no key segment.
    #[error(transparent)]
    ActionName(#[from] wyrm_core::keyspace::KeyError),
    /// The node's `~meta` was not read.
    #[error("{node}: {cause}")]
    Meta {
        node: String,
        cause: wyrm_client::ClientError,
    },
    #[error(transparent)]
    Level(#[from] wyrm_mcp::check::LevelError),
    #[error(transparent)]
    NotTheValue(#[from] wyrm_mcp::check::ValueError),
    #[error(transparent)]
    Args(#[from] wyrm_mcp::check::ArgsError),
    /// A person's approval would be asked after waits longer than it lasts.
    #[error(
        "this step needs a person's approval, and an approval is good for a few minutes \
         only: the waits before it add up to {waits} s (at most {max} s). Shorten the \
         timeouts, put the step before the waits, or end the plan before this step and tell \
         the person to ask for the rest as a follow-up when this plan is done"
    )]
    Waits { waits: f64, max: f64 },
}

/// Why a key was not read (the agent's own `get`).
#[derive(Debug, thiserror::Error)]
pub enum ReadError {
    /// The request's attachment, or the answer's.
    #[error(transparent)]
    Codec(#[from] wyrm_core::codec::CodecError),
    #[error("{0}")]
    Get(zenoh::Error),
    #[error("{0}: no reply")]
    NoReply(String),
    /// The reply is an error; `text` is its payload.
    #[error("{key}: {text}")]
    Reply { key: String, text: String },
    /// An answer with an error status.
    #[error("{key}: {status:?} {message}")]
    Status {
        key: String,
        status: wyrm_core::status::StatusCode,
        message: String,
    },
    /// The payload of `key` is not what the key holds.
    #[error("{key}: {cause}")]
    Payload {
        key: String,
        cause: wyrm_core::codec::CodecError,
    },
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
    SuggestError,
    ProposeError,
    ReadError
);

#[cfg(test)]
mod tests {
    use super::*;

    /// What the model reads when a step would wait past an approval.
    #[test]
    fn a_long_wait_reads_as_before() {
        let e = ProposeError::Waits {
            waits: 300.5,
            max: 240.0,
        };
        assert_eq!(
            e.to_string(),
            "this step needs a person's approval, and an approval is good for a few minutes only: \
             the waits before it add up to 300.5 s (at most 240 s). Shorten the timeouts, put the \
             step before the waits, or end the plan before this step and tell the person to ask \
             for the rest as a follow-up when this plan is done"
        );
        assert_eq!(
            String::from(ProposeError::UnknownOp("fly".into())),
            "unknown op \"fly\"; use set, invoke, wait, expect or sleep"
        );
        assert_eq!(
            ProposeError::After(3).to_string(),
            "`after`: numbers of earlier steps (1..3) are expected"
        );
        assert_eq!(
            ProposeError::Seconds("timeout_s").to_string(),
            "`timeout_s` must be a number of seconds"
        );
    }
}
