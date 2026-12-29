//! Key material and private files of a broker (ADR 0084): the site CA, tokens and passwords
//! ([`secret`]), one EC key type ([`eckey`]), the keys a passphrase seals ([`keys`]) and file
//! access that follows no symlink ([`nofollow`]).
#![forbid(unsafe_code)]

pub mod eckey;
pub mod keys;
pub mod nofollow;
pub mod secret;
