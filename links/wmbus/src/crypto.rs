//! The ciphers of wireless M-Bus: AES-128-CBC of the transport layer
//! (security modes 5 and 7, EN 13757-7 / OMS Vol. 2 §9), AES-128-CTR of
//! the extended link layer, and AES-CMAC (RFC 4493) for the key derivation
//! and the message authentication of mode 7. Over the RustCrypto `aes` and
//! `cmac` crates; the modes of operation are a few lines each here.

use aes::cipher::generic_array::GenericArray;
use aes::cipher::{BlockDecrypt, BlockEncrypt, KeyInit};
use aes::Aes128;
use cmac::{Cmac, Mac};
use wyrm_link_sdk::Secret;

/// An AES block.
pub const BLOCK: usize = 16;

/// A meter's AES-128 key: 16 bytes, never printed, zeroed when dropped.
#[derive(Clone)]
pub struct Key(std::sync::Arc<Secret>);

impl Key {
    /// The key of 32 hex digits (spaces allowed between them).
    pub fn parse(text: &str) -> Option<Key> {
        let digits: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        let bytes = wyrm_core::hex::decode_array::<BLOCK>(&digits)?;
        Some(Key::of(bytes))
    }

    pub fn of(bytes: [u8; BLOCK]) -> Key {
        Key(std::sync::Arc::new(Secret::new(bytes.to_vec())))
    }

    /// The 32 hex digits (the device's params keep the key as text).
    pub fn hex(&self) -> String {
        wyrm_core::hex::encode_upper(self.bytes())
    }

    fn bytes(&self) -> &[u8] {
        self.0.expose()
    }

    fn cipher(&self) -> Aes128 {
        // A key is made only of 16 bytes (`parse`, `of`): the length is right.
        Aes128::new(GenericArray::from_slice(self.bytes()))
    }
}

impl PartialEq for Key {
    fn eq(&self, other: &Self) -> bool {
        self.bytes() == other.bytes()
    }
}

impl std::fmt::Debug for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("***")
    }
}

/// Decrypt `data` (whole blocks) in place, AES-128-CBC from `iv`.
pub fn cbc_decrypt(key: &Key, iv: [u8; BLOCK], data: &mut [u8]) {
    let aes = key.cipher();
    let mut prev = iv;
    for block in data.as_chunks_mut::<BLOCK>().0 {
        let this = *block;
        aes.decrypt_block(GenericArray::from_mut_slice(block));
        for (b, p) in block.iter_mut().zip(prev) {
            *b ^= p;
        }
        prev = this;
    }
}

/// Encrypt `data` (whole blocks) in place, AES-128-CBC from `iv` (the
/// simulator's meters, tests).
pub fn cbc_encrypt(key: &Key, iv: [u8; BLOCK], data: &mut [u8]) {
    let aes = key.cipher();
    let mut prev = iv;
    for block in data.as_chunks_mut::<BLOCK>().0 {
        for (b, p) in block.iter_mut().zip(prev) {
            *b ^= p;
        }
        aes.encrypt_block(GenericArray::from_mut_slice(block));
        prev = *block;
    }
}

/// XOR `data` with the AES-128-CTR key stream from `iv`, the counter being
/// the whole block, big endian (ELL, EN 13757-4 §13.2.11). The same call
/// encrypts and decrypts.
pub fn ctr_apply(key: &Key, iv: [u8; BLOCK], data: &mut [u8]) {
    let aes = key.cipher();
    let mut counter = iv;
    for chunk in data.chunks_mut(BLOCK) {
        let mut stream = counter;
        aes.encrypt_block(GenericArray::from_mut_slice(&mut stream));
        for (b, s) in chunk.iter_mut().zip(stream) {
            *b ^= s;
        }
        for c in counter.iter_mut().rev() {
            let (next, carry) = c.overflowing_add(1);
            *c = next;
            if !carry {
                break;
            }
        }
    }
}

/// AES-CMAC of `parts` (RFC 4493).
pub fn cmac(key: &Key, parts: &[&[u8]]) -> [u8; BLOCK] {
    let mut mac = <Cmac<Aes128> as KeyInit>::new(GenericArray::from_slice(key.bytes()));
    for p in parts {
        mac.update(p);
    }
    mac.finalize().into_bytes().into()
}

/// What a key derived by the KDF of security mode 7 is for (OMS Vol. 2
/// §9.5.3, the derivation constant).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Derived {
    /// `Kenc` of a message from the meter (DC 00).
    Encryption,
    /// `Kmac` of a message from the meter (DC 01).
    Mac,
}

impl Derived {
    fn constant(self) -> u8 {
        match self {
            Derived::Encryption => 0x00,
            Derived::Mac => 0x01,
        }
    }
}

/// The ephemeral key of a message: CMAC(K, DC ‖ counter ‖ id ‖ 07×7), with
/// the message counter of the AFL and the meter's identification number,
/// both as on the wire.
pub fn derive(key: &Key, what: Derived, counter: [u8; 4], id: [u8; 4]) -> Key {
    let pad = [0x07u8; 7];
    Key::of(cmac(key, &[&[what.constant()], &counter, &id, &pad]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(s: &str) -> Vec<u8> {
        wyrm_core::hex::decode(&s.replace(' ', "")).unwrap()
    }

    #[test]
    fn cmac_matches_rfc_4493() {
        let k = Key::parse("2b7e151628aed2a6abf7158809cf4f3c").unwrap();
        assert_eq!(
            cmac(&k, &[]).to_vec(),
            hex("bb1d6929e9593728 7fa37d129b756746")
        );
        let m = hex("6bc1bee22e409f96e93d7e117393172a");
        assert_eq!(
            cmac(&k, &[&m]).to_vec(),
            hex("070a16b46b4d4144 f79bdd9dd04a287c")
        );
        // split across parts: the same MAC
        assert_eq!(
            cmac(&k, &[&m[..3], &m[3..]]).to_vec(),
            hex("070a16b46b4d4144f79bdd9dd04a287c")
        );
    }

    #[test]
    fn cbc_round_trip_and_nist_vector() {
        // NIST SP 800-38A F.2.1, first block
        let k = Key::parse("2b7e151628aed2a6abf7158809cf4f3c").unwrap();
        let iv: [u8; 16] = hex("000102030405060708090a0b0c0d0e0f").try_into().unwrap();
        let mut d = hex("6bc1bee22e409f96e93d7e117393172a");
        cbc_encrypt(&k, iv, &mut d);
        assert_eq!(d, hex("7649abac8119b246cee98e9b12e9197d"));
        cbc_decrypt(&k, iv, &mut d);
        assert_eq!(d, hex("6bc1bee22e409f96e93d7e117393172a"));
    }

    #[test]
    fn ctr_counts_over_the_whole_block() {
        // NIST SP 800-38A F.5.1: blocks 1 and 2
        let k = Key::parse("2b7e151628aed2a6abf7158809cf4f3c").unwrap();
        let iv: [u8; 16] = hex("f0f1f2f3f4f5f6f7f8f9fafbfcfdfeff").try_into().unwrap();
        let mut d = hex("6bc1bee22e409f96e93d7e117393172a ae2d8a571e03ac9c9eb76fac45af8e51");
        ctr_apply(&k, iv, &mut d);
        assert_eq!(
            d,
            hex("874d6191b620e3261bef6864990db6ce 9806f66b7970fdff8617187bb9fffdff")
        );
    }

    #[test]
    fn a_key_needs_32_hex_digits() {
        assert!(Key::parse("00112233445566778899AABBCCDDEEFF").is_some());
        assert!(Key::parse("0011 2233 4455 6677 8899 AABB CCDD EEFF").is_some());
        assert!(Key::parse("0011").is_none());
        assert!(Key::parse("").is_none());
        assert_eq!(
            format!(
                "{:?}",
                Key::parse("00112233445566778899AABBCCDDEEFF").unwrap()
            ),
            "***"
        );
    }
}
