//! Secrets of the sign-in methods in the users store (ADR 0060 §6): the OIDC client
//! secret, the LDAP service password and the refresh tokens, sealed with
//! ChaCha20-Poly1305 under a key derived from the state key
//! (`HMAC(state_key, "wyrm-gateway/sign-in/v1")`). The standby holds the same state key,
//! so it opens what the active sealed. A sealed value is `nonce(12) || ciphertext || tag`,
//! bound to what it is for (its `aad`): a secret copied to another method does not open.

use hmac::Mac;
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, CHACHA20_POLY1305, NONCE_LEN};
use zeroize::Zeroizing;

const LABEL: &[u8] = b"wyrm-gateway/sign-in/v1";

pub(crate) struct SecretKey(LessSafeKey);

impl SecretKey {
    /// `None` when ring refuses the key (it never does for 32 bytes).
    pub(crate) fn derive(state_key: &[u8]) -> Option<Self> {
        let mut m = wyrm_core::mac::hmac_sha256(state_key);
        m.update(LABEL);
        let key = Zeroizing::new(m.finalize().into_bytes().to_vec());
        let key = UnboundKey::new(&CHACHA20_POLY1305, &key).ok()?;
        Some(Self(LessSafeKey::new(key)))
    }

    /// `plain` sealed for `aad`; `None` without randomness for the nonce.
    pub(crate) fn seal(&self, aad: &str, plain: &[u8]) -> Option<Vec<u8>> {
        let nonce: [u8; NONCE_LEN] = crate::rng::bytes().ok()?;
        let mut data = plain.to_vec();
        let sealed = self.0.seal_in_place_append_tag(
            Nonce::assume_unique_for_key(nonce),
            Aad::from(aad.as_bytes()),
            &mut data,
        );
        if sealed.is_err() {
            zeroize::Zeroize::zeroize(&mut data);
            return None;
        }
        let mut out = nonce.to_vec();
        out.extend(data);
        Some(out)
    }

    /// The secret sealed for `aad`; `None` for anything else.
    pub(crate) fn open(&self, aad: &str, sealed: &[u8]) -> Option<Zeroizing<String>> {
        let (nonce, body) = sealed.split_at_checked(NONCE_LEN)?;
        let nonce = Nonce::try_assume_unique_for_key(nonce).ok()?;
        let mut data = Zeroizing::new(body.to_vec());
        let plain = self
            .0
            .open_in_place(nonce, Aad::from(aad.as_bytes()), &mut data)
            .ok()?;
        String::from_utf8(plain.to_vec()).ok().map(Zeroizing::new)
    }
}

/// What a method's secret is sealed for.
pub(crate) fn method_aad(id: &str) -> String {
    format!("method:{id}")
}

/// What a user's refresh token is sealed for.
pub(crate) fn refresh_aad(source: &str, subject: &str) -> String {
    format!("refresh:{source}:{subject}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_secret_opens_only_for_what_it_was_sealed_for() {
        let k = SecretKey::derive(b"state key").unwrap();
        let s = k.seal(&method_aad("entra"), b"client secret").unwrap();
        assert!(!s.windows(13).any(|w| w == b"client secret"));
        assert_eq!(
            k.open(&method_aad("entra"), &s)
                .as_deref()
                .map(String::as_str),
            Some("client secret")
        );
        assert!(k.open(&method_aad("other"), &s).is_none(), "another method");
        let other = SecretKey::derive(b"another key").unwrap();
        assert!(other.open(&method_aad("entra"), &s).is_none());
        let mut bad = s.clone();
        bad[NONCE_LEN] ^= 1;
        assert!(k.open(&method_aad("entra"), &bad).is_none());
        assert!(k.open(&method_aad("entra"), &s[..5]).is_none());
        // two seals of one secret differ (fresh nonce)
        assert_ne!(k.seal(&method_aad("entra"), b"client secret").unwrap(), s);
    }
}
