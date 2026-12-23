//! How this program and Studio know each other without the token going over the wire
//! (ADR 0079 §2a). A port on loopback can be taken by another program or another user while
//! Studio is closed, so Studio proves itself first and every request is signed.
//!
//! The key is made of the token by [`ClientKey::new`]; Studio keeps it in a file of its owner
//! alone, and it does not follow from the token's SHA-256 in Studio's settings. The port is part of what is signed:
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
            key: Zeroizing::new(hmac_sha256_of(
                token.as_bytes(),
                format!("{LEAD} key").as_bytes(),
            )),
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
        assert_eq!(k.name(), "dd27c5633909cf998906713d8eb2387a");
        let proof = b"1883fe39c1672a670d312fa5dabdacb89f6aab934ef54d77340875e65dad8b2b";
        assert!(k.proves(&nonce, proof));
        assert!(!ClientKey::new("0123456789abcdef", 8482).proves(&nonce, proof));
        assert!(!k.proves(&"ac".repeat(32), proof));
        assert!(!k.proves(&nonce, b""));
        let signed = k.sign(1_700_000_000_000, &nonce, b"{}");
        assert!(
            signed
                .ends_with("mac=536bbebaacd078114d199e3ae7195d890efb5965f3bef8374a0233b35f414b40"),
            "{signed}"
        );
    }
}
