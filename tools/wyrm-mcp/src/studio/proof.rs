//! How this program and Studio know each other without the token going over the wire
//! (ADR 0079 §2a). A port on loopback can be taken by another program or another user while
//! Studio is closed, so Studio proves itself first and every request is signed.
//!
//! The key is the SHA-256 of the token, which Studio keeps. The port is part of what is signed:
//! a program on Studio's usual port cannot pass a proof on from Studio on another one. The same
//! texts are in `studio/business/lib/wyrm/mcp/client_proof.dart`; one vector is tested in both.

use subtle::ConstantTimeEq;
use wyrm_core::hex;
use wyrm_core::mac::hmac_sha256_of;
use zeroize::Zeroizing;

const LEAD: &str = "wyrm-studio/1";
/// The characters of a client's name on the wire: 128 bits.
const NAME: usize = 32;

/// What a client's token is good for here; the token itself is not kept.
pub(super) struct ClientKey {
    key: Zeroizing<[u8; 32]>,
    port: u16,
}

impl ClientKey {
    pub(super) fn new(token: &str, port: u16) -> Self {
        Self {
            key: Zeroizing::new(hex::sha256(token)),
            port,
        }
    }

    /// The client's name on the wire; it says nothing of the key.
    pub(super) fn name(&self) -> String {
        let mut name = hex::encode(self.mac("id"));
        name.truncate(NAME);
        name
    }

    /// Whether `proof` is Studio's answer to `nonce`.
    pub(super) fn proves(&self, nonce: &str, proof: &[u8]) -> bool {
        let want = hex::encode(self.studio(nonce));
        want.as_bytes().ct_eq(proof).into()
    }

    fn studio(&self, nonce: &str) -> [u8; 32] {
        self.mac(&format!("studio\n{}\n{nonce}", self.port))
    }

    /// The `Authorization` of a request with `body`, made `at` ms after the Unix epoch.
    pub(super) fn sign(&self, at: u64, nonce: &str, body: &[u8]) -> String {
        let mac = self.mac(&format!(
            "client\n{}\n{at}\n{nonce}\n{}",
            self.port,
            hex::sha256_hex(body)
        ));
        format!(
            "Wyrm id={},at={at},nonce={nonce},mac={}",
            self.name(),
            hex::encode(mac)
        )
    }

    fn mac(&self, text: &str) -> [u8; 32] {
        hmac_sha256_of(self.key.as_ref(), format!("{LEAD} {text}").as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_texts_are_those_of_studio() {
        // the same vector is in studio/business/test/studio_mcp_test.dart
        let k = ClientKey::new("0123456789abcdef", 8481);
        let nonce = "ab".repeat(32);
        assert_eq!(k.name(), "67108fb9751ed09cf3e7d688bcbcd655");
        let proof = b"00e446d8394a94bcaa085f57cbc9b8ecd6b070bca8cb7df2d7c94066f3425180";
        assert!(k.proves(&nonce, proof));
        assert!(!ClientKey::new("0123456789abcdef", 8482).proves(&nonce, proof));
        assert!(!k.proves(&"ac".repeat(32), proof));
        assert!(!k.proves(&nonce, b""));
        let signed = k.sign(1_700_000_000_000, &nonce, b"{}");
        assert!(
            signed
                .ends_with("mac=393369700bb1a85b2c7d0c9290722217b5065bb8720b0c9424382ae2002c5444"),
            "{signed}"
        );
    }
}
