//! Mock connector: `points` numeric points on a tree of `depth` folder levels
//! with `fanout` folders per level, each updated `rate_hz` times per second.
//!
//! Layout (`depth = 2`, `fanout = 2`): `g0/g0/p0`, `g0/g1/p1`, `g1/g0/p2`, …
//! Points go round-robin over the leaf folders. Paths are deterministic, see
//! [`point_paths`], so tests and `wyr bench` can address points directly.
//!
//! Writable points hold a written value until `reset`. Root actions:
//! `reset` (drop all written values) and `count` (stream `0..n`).

#![forbid(unsafe_code)]

pub mod df;
#[cfg(feature = "native")]
mod mock;
#[cfg(feature = "native")]
pub use mock::*;

// Only on wasm32: natively the exports would be bare global `open`/`close`… symbols.
#[cfg(all(feature = "wasm", target_arch = "wasm32"))]
wyrm_link_guest::export_driver!(df::MockDev);
