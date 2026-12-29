//! Driver-facing error: a spec status plus a short message for `attachment.err`.

use wyrm_core::Status;

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[error("{status:?}: {message}")]
pub struct LinkError {
    pub status: Status,
    /// Goes to `attachment.err`. Must not contain secrets or `ptok`.
    pub message: String,
    /// A refusal of the SDK's own check of the token and the level (spec 04:
    /// `permission_denied`, no details in `err`): the message stays in the
    /// link's log and audit, never on the wire. A driver's refusal by its
    /// own rule, after that check, says why.
    quiet: bool,
}

impl LinkError {
    pub fn new(status: Status, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
            quiet: false,
        }
    }

    /// A refusal of the token or of the caller's level (spec 04): what the
    /// message says is logged, not sent.
    #[doc(hidden)]
    pub fn quiet(status: Status, message: impl Into<String>) -> Self {
        Self {
            quiet: true,
            ..Self::new(status, message)
        }
    }

    /// The message may go to `attachment.err`.
    pub fn is_quiet(&self) -> bool {
        self.quiet
    }

    pub fn not_found(what: impl Into<String>) -> Self {
        Self::new(Status::NotFound, what)
    }

    pub fn not_supported(what: impl Into<String>) -> Self {
        Self::new(Status::NotSupported, what)
    }

    pub fn invalid_parameter(what: impl Into<String>) -> Self {
        Self::new(Status::InvalidParameter, what)
    }

    pub fn internal(what: impl Into<String>) -> Self {
        Self::new(Status::InternalError, what)
    }

    pub fn timeout(what: impl Into<String>) -> Self {
        Self::new(Status::Timeout, what)
    }
}

/// A refused action argument (`wyrm_core::args`): `invalid_parameter` with
/// the field's name and why. One status for every refusal of an argument, as
/// the hand readers gave (a number above its bound was `invalid_parameter`
/// too); [`wyrm_core::args::Fault`] says which kind it is.
impl From<wyrm_core::args::ArgError> for LinkError {
    fn from(e: wyrm_core::args::ArgError) -> Self {
        Self::invalid_parameter(e.to_string())
    }
}

impl From<wyrm_core::decode::DecodeError> for LinkError {
    fn from(e: wyrm_core::decode::DecodeError) -> Self {
        Self::invalid_parameter(e.to_string())
    }
}

impl From<wyrm_core::keyspace::KeyError> for LinkError {
    fn from(e: wyrm_core::keyspace::KeyError) -> Self {
        Self::invalid_parameter(e.to_string())
    }
}

/// A failure of the transport: `zenoh::Error` is this type.
impl From<Box<dyn std::error::Error + Send + Sync>> for LinkError {
    fn from(e: Box<dyn std::error::Error + Send + Sync>) -> Self {
        Self::new(Status::Disconnected, e.to_string())
    }
}

pub type Result<T, E = LinkError> = core::result::Result<T, E>;
