//! What every native client of WYRM shares below its own protocol (ADR 0082): the
//! addresses a link may reach ([`outbound`]), client TLS (`tls`), and one HTTP/1.1
//! connection (`http`).
//!
//! It holds mechanism only. What a client does with a connection stays with the client:
//! its URL rules, redirects, retries, keep-alive, rate limit, time limit and the words of
//! its errors. A portable link (`wyrm-link-api`) has no sockets of its own and uses the
//! client of `wyrm-link-net` over its host.

pub mod outbound;

#[cfg(feature = "http")]
pub mod dial;
#[cfg(feature = "http")]
pub mod http;
#[cfg(feature = "tls")]
pub mod tls;
