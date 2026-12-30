//! WYRM data-flow engine (wiki "04 Дата-флоу", spec 06): flows are data
//! under `wy/<site>/dataflows/<id>/~def`; the engine compiles, runs and hot-swaps
//! them, persists definitions and node state, and exposes every flow as a
//! node with `start/stop/reload/remove`.

#![forbid(unsafe_code)]

mod actions;
pub mod artifacts;
pub mod blocks;
pub mod catalog;
pub mod catalog3;
pub mod codes;
mod commands;
mod cpu_clock;
pub mod decode;
pub mod def;
pub mod each;
pub mod edits;
pub mod engine;
mod family;
pub mod modes;
pub mod nodes;
pub mod payload;
pub mod preview;
pub mod progress;
mod readers;
pub mod repeat;
pub mod runtime;
pub mod scope;
pub mod script;
mod sources;
pub mod store;
pub mod trigger;
pub mod watch;

pub use artifacts::ArtifactError;
pub use engine::{
    command_targets, own_target, reach, Below, Engine, EngineStart, FlowHost, HostError, Reach,
};
pub use nodes::ConfigError;
pub use readers::QueryError;
