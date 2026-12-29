//! Link packages as files and names (ADR 0011, 0043, 0084): what a link is called and may
//! reach ([`link`]), what the registry keeps of a package ([`def`]), a zip checked and
//! unpacked ([`packages`]), and where one comes from ([`fetch`], [`git`], [`official`]).
//! Nothing here knows the registry or runs a link.
#![forbid(unsafe_code)]

pub mod def;
pub mod fetch;
pub mod git;
pub mod link;
pub mod official;
pub mod packages;
