//! The one rustls crypto provider of the workspace (feature `tls`): ring, never
//! the process default (aws-lc is not used).
//!
//! The key exchange groups are in CNSA 2.0 order: P-384 first, then X25519 and
//! P-256 for a peer that has no P-384. A client offers its key share for P-384
//! first; a server picks P-384 whenever the client offers it.

use rustls::crypto::ring::{default_provider, kx_group};
use rustls::crypto::CryptoProvider;

/// ring with P-384 first among the key exchange groups.
pub fn provider() -> CryptoProvider {
    let mut p = default_provider();
    p.kx_groups = vec![kx_group::SECP384R1, kx_group::X25519, kx_group::SECP256R1];
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn p384_comes_first_and_nothing_is_lost() {
        let p = provider();
        let names: Vec<_> = p.kx_groups.iter().map(|g| g.name()).collect();
        assert_eq!(names.first(), Some(&rustls::NamedGroup::secp384r1));
        let mut ours = names.clone();
        let mut ring: Vec<_> = default_provider()
            .kx_groups
            .iter()
            .map(|g| g.name())
            .collect();
        ours.sort_by_key(|g| u16::from(*g));
        ring.sort_by_key(|g| u16::from(*g));
        assert_eq!(ours, ring);
    }
}
