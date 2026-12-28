//! Why one of Studio's tools gives the model nothing, and why an answer of Studio is refused.
//! The texts are what the model and Studio get.

use super::contract::{self, StudioError};
use wyrm_core::decode::DecodeError;
use wyrm_link_sdk::LinkError;

/// What the model reads instead of a tool's result.
#[derive(Debug, thiserror::Error)]
pub(crate) enum ToolError {
    #[error(transparent)]
    Input(#[from] DecodeError),
    #[error("the input: {0}")]
    Value(#[from] wyrm_mcp_core::json::JsonError),
    #[error("the contract with Studio: {0}")]
    Contract(#[from] serde_json::Error),
    #[error(
        "this Studio draws pages of the catalog {studio:?}, and the assistant knows {link:?}: do \
         not write A2UI pages, and tell the person that Studio and the broker are of different \
         versions"
    )]
    Catalog { studio: String, link: String },
    #[error("no such part; there are {0}, and the texts example, bridge")]
    NoPart(String),
    #[error(
        "this task already made {max} drafts, and no more are taken: tell the person how far you \
         came. Your last one: {0}",
        max = contract::MAX_DRAFTS
    )]
    Drafts(String),
    #[error("another call waits for Studio")]
    Waiting,
    #[error("this task already asked Studio {0} times")]
    Calls(usize),
    #[error("the task ended")]
    Ended,
    #[error("Studio is closed: it gave no answer in {} s", contract::WAIT_S)]
    Closed,
    #[error("Studio: {}: {why}", code.name())]
    Studio { code: StudioError, why: String },
    #[error("Studio answered something else")]
    OtherAnswer,
}

/// Why an answer, or the ask for a draft's text, is refused.
#[derive(Debug, PartialEq, thiserror::Error)]
pub(crate) enum CallError {
    #[error("only the Studio that asked answers this task")]
    Instance,
    #[error(
        "call {0} waits for no answer: it has one, its time is over, or there is no such call"
    )]
    NotOpen(u32),
    #[error("call {0} is no draft: its input is in the task's record")]
    NoBody(u32),
    #[error("give `result` or `error`")]
    OneOf,
    #[error("the answer has {0} bytes; at most {max}", max = contract::MAX_RESULT)]
    TooBig(usize),
    #[error(transparent)]
    Shape(#[from] DecodeError),
}

impl From<CallError> for LinkError {
    fn from(e: CallError) -> Self {
        let text = e.to_string();
        match e {
            CallError::Instance => LinkError::new(wyrm_core::Status::PermissionDenied, text),
            _ => LinkError::invalid_parameter(text),
        }
    }
}
