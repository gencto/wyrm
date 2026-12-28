//! What the MCP servers of WYRM share with the gateway and the agent, and what no tool should
//! be a library for: the JSON form of the wire types ([`json`]), the checks before a request
//! ([`check`]), the spec as text ([`spec`]) and, with feature `gateway`, the operations and
//! MCP tools over a user gateway (`gw`, `gateway`; ADR 0033, 0041).
//!
//! `tools/wyrm-mcp` is the program: its command line, the server over a router and the tools
//! of a WYRM Studio.

#![forbid(unsafe_code)]

/// The text of a typed error for a caller that still carries text: an MCP tool's answer is
/// the error's words, and so is a line of `wyrm-agent`.
macro_rules! as_text {
    ($($error:ty),+ $(,)?) => {$(
        impl From<$error> for String {
            fn from(e: $error) -> Self {
                e.to_string()
            }
        }
    )+};
}

pub mod check;
#[cfg(feature = "gateway")]
mod decode;
#[cfg(feature = "gateway")]
pub mod gateway;
#[cfg(feature = "gateway")]
pub mod gw;
pub mod json;
pub mod spec;
