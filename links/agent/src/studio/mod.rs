//! What Studio answers while the agent plans (ADR 0058, amendment 2): the person's view
//! projects and the drafts made for them. The broker holds no screens, so the tools that
//! read or change them are answered by the Studio that asked.
//!
//! - [`contract`]: the files of `contracts/studio/`, the names and the bounds.
//! - `decode`: every shape that comes in (the ask, a tool's input, a draft, an answer).
//! - `calls`: the calls of one task: one open at a time, answered once.
//! - `tools`: what the model is offered, and the tool the link answers itself.
//! - `error`: why a tool gives the model nothing, or an answer is refused.
//! - `run`: a call on its way to Studio and back; the task's two actions.

pub(crate) mod calls;
pub mod contract;
mod decode;
mod error;
pub(crate) mod run;
pub(crate) mod tools;

pub(crate) use calls::Calls;
pub(crate) use decode::{DraftSaid, StudioAsk};
