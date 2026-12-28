//! Backups as files (ADR 0048 §3, 0084): their format ([`backup`]) and the directory of the
//! restore points of links ([`restore_point`]), and which stores the control plane has ([`stores`]). Taking and applying them is the admin's.
#![forbid(unsafe_code)]

pub mod backup;
pub mod restore_point;
pub mod stores;
