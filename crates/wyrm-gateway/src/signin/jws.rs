//! The signature of an ID token (ADR 0059 §2): a compact JWS checked against the issuer's
//! keys (JWKS) with ring. RS256 and ES256 only: `none`, the HMAC algorithms (the client
//! secret as a key) and everything else are refused by name before any key is looked at.

use super::decode::{self, Claims, KeyDoc, TokenHeader};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use ring::signature;
use serde_json::Value;

/// Longest token read.
const MAX_TOKEN: usize = 16 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Alg {
    Rs256,
    Es256,
}

/// A public key of the issuer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Jwk {
    pub kid: Option<String>,
    alg: Alg,
    /// RS256: `(n, e)` big endian. ES256: the uncompressed point `0x04 || x || y`.
    key: KeyBytes,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum KeyBytes {
    Rsa { n: Vec<u8>, e: Vec<u8> },
    P256(Vec<u8>),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Jwks(pub Vec<Jwk>);

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum JwsError {
    Malformed,
    /// The header's `alg`, when it is not RS256 or ES256.
    Alg(String),
    /// No key of the set has the token's `kid`: the caller reads the keys again.
    UnknownKey,
    BadSignature,
}

impl std::fmt::Display for JwsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            JwsError::Malformed => f.write_str("not a signed token"),
            JwsError::Alg(a) => write!(f, "algorithm {a:?} is not accepted (RS256, ES256)"),
            JwsError::UnknownKey => f.write_str("signed with a key the issuer does not publish"),
            JwsError::BadSignature => f.write_str("the signature does not verify"),
        }
    }
}

fn b64(text: Option<&String>) -> Option<Vec<u8>> {
    URL_SAFE_NO_PAD.decode(text?.trim_end_matches('=')).ok()
}

/// The key of one JWKS entry, when this build can check signatures with it.
fn key_of(k: &KeyDoc) -> Option<(Alg, KeyBytes)> {
    let declared = k.alg.as_deref();
    match k.kty.as_deref()? {
        "RSA" if declared.is_none_or(|a| a == "RS256") => Some((
            Alg::Rs256,
            KeyBytes::Rsa {
                n: b64(k.n.as_ref())?,
                e: b64(k.e.as_ref())?,
            },
        )),
        "EC" if k.crv.as_deref() == Some("P-256") && declared.is_none_or(|a| a == "ES256") => {
            let (x, y) = (b64(k.x.as_ref())?, b64(k.y.as_ref())?);
            if x.len() != 32 || y.len() != 32 {
                return None;
            }
            let mut p = vec![4u8];
            p.extend(x);
            p.extend(y);
            Some((Alg::Es256, KeyBytes::P256(p)))
        }
        _ => None,
    }
}

impl Jwks {
    /// The signing keys of a JWKS document this build can check; others are left out.
    pub(crate) fn parse(doc: &Value) -> Self {
        let mut out = Vec::new();
        for k in decode::key_docs(doc) {
            // a key marked for encryption signs nothing
            if k.usage.as_deref().is_some_and(|u| u != "sig") {
                continue;
            }
            if let Some((alg, key)) = key_of(&k) {
                out.push(Jwk {
                    kid: k.kid,
                    alg,
                    key,
                });
            }
        }
        Self(out)
    }

    pub(crate) fn len(&self) -> usize {
        self.0.len()
    }
}

impl Jwk {
    fn verifies(&self, signed: &[u8], sig: &[u8]) -> bool {
        match &self.key {
            KeyBytes::Rsa { n, e } => signature::RsaPublicKeyComponents { n, e }
                .verify(&signature::RSA_PKCS1_2048_8192_SHA256, signed, sig)
                .is_ok(),
            KeyBytes::P256(p) => {
                signature::UnparsedPublicKey::new(&signature::ECDSA_P256_SHA256_FIXED, p)
                    .verify(signed, sig)
                    .is_ok()
            }
        }
    }
}

/// The claims of `token` when one of `keys` signed it.
pub(crate) fn verify(token: &str, keys: &Jwks) -> Result<Claims, JwsError> {
    if token.len() > MAX_TOKEN {
        return Err(JwsError::Malformed);
    }
    let mut parts = token.split('.');
    let (Some(h), Some(p), Some(s), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(JwsError::Malformed);
    };
    let dec = |part: &str| {
        URL_SAFE_NO_PAD
            .decode(part)
            .map_err(|_bad| JwsError::Malformed)
    };
    let header: TokenHeader =
        serde_json::from_slice(&dec(h)?).map_err(|_bad| JwsError::Malformed)?;
    let alg = match header.alg.as_deref() {
        Some("RS256") => Alg::Rs256,
        Some("ES256") => Alg::Es256,
        Some(other) => return Err(JwsError::Alg(other.to_owned())),
        None => return Err(JwsError::Malformed),
    };
    let kid = header.kid.as_deref();
    let sig = dec(s)?;
    let signed = &token.as_bytes()[..h.len() + 1 + p.len()];
    // with a `kid`, only the keys of that id; without one, every key of the algorithm
    let mut candidates = keys
        .0
        .iter()
        .filter(|k| k.alg == alg && kid.is_none_or(|id| k.kid.as_deref() == Some(id)))
        .peekable();
    if candidates.peek().is_none() {
        return Err(JwsError::UnknownKey);
    }
    if !candidates.any(|k| k.verifies(signed, &sig)) {
        return Err(JwsError::BadSignature);
    }
    serde_json::from_slice(&dec(p)?)
        .map(Claims)
        .map_err(|_bad| JwsError::Malformed)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use ring::signature::{EcdsaKeyPair, KeyPair, ECDSA_P256_SHA256_FIXED_SIGNING};

    /// A P-256 key of a test issuer: `(pkcs8, jwk)`.
    pub(crate) fn es256_key(kid: &str) -> (Vec<u8>, Value) {
        let rng = wyrm_core::rand::secure_random();
        let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &rng).unwrap();
        let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, pkcs8.as_ref(), &rng)
            .unwrap();
        let p = pair.public_key().as_ref();
        let jwk = serde_json::json!({
            "kty": "EC", "crv": "P-256", "use": "sig", "alg": "ES256", "kid": kid,
            "x": URL_SAFE_NO_PAD.encode(&p[1..33]),
            "y": URL_SAFE_NO_PAD.encode(&p[33..65]),
        });
        (pkcs8.as_ref().to_vec(), jwk)
    }

    pub(crate) fn sign_es256(pkcs8: &[u8], header: &Value, claims: &Value) -> String {
        let rng = wyrm_core::rand::secure_random();
        let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, pkcs8, &rng).unwrap();
        let signed = format!(
            "{}.{}",
            URL_SAFE_NO_PAD.encode(header.to_string()),
            URL_SAFE_NO_PAD.encode(claims.to_string())
        );
        let sig = pair.sign(&rng, signed.as_bytes()).unwrap();
        format!("{signed}.{}", URL_SAFE_NO_PAD.encode(sig.as_ref()))
    }

    #[test]
    fn only_a_published_key_of_an_accepted_algorithm_verifies() {
        let (k1, jwk1) = es256_key("k1");
        let (k2, jwk2) = es256_key("k2");
        let keys = Jwks::parse(&serde_json::json!({ "keys": [jwk1] }));
        assert_eq!(keys.len(), 1);
        let claims = serde_json::json!({ "sub": "u1" });
        let h = |kid: &str| serde_json::json!({ "alg": "ES256", "kid": kid });
        let t = sign_es256(&k1, &h("k1"), &claims);
        assert_eq!(verify(&t, &keys).unwrap().text("sub"), Some("u1"));
        // another key under the published id; a key the issuer does not publish
        assert_eq!(
            verify(&sign_es256(&k2, &h("k1"), &claims), &keys),
            Err(JwsError::BadSignature)
        );
        assert_eq!(
            verify(&sign_es256(&k2, &h("k2"), &claims), &keys),
            Err(JwsError::UnknownKey)
        );
        let both = Jwks::parse(&serde_json::json!({ "keys": [jwk1_again(&keys), jwk2] }));
        assert!(verify(&sign_es256(&k2, &h("k2"), &claims), &both).is_ok());
        // a changed payload under the old signature
        let mut parts: Vec<&str> = t.split('.').collect();
        let other = URL_SAFE_NO_PAD.encode(r#"{"sub":"admin"}"#);
        parts[1] = &other;
        assert_eq!(verify(&parts.join("."), &keys), Err(JwsError::BadSignature));
        // `none` and HMAC are refused by name
        for alg in ["none", "HS256", "RS512", "PS256"] {
            let forged = format!(
                "{}.{}.",
                URL_SAFE_NO_PAD.encode(format!(r#"{{"alg":"{alg}"}}"#)),
                URL_SAFE_NO_PAD.encode(claims.to_string())
            );
            assert_eq!(
                verify(&forged, &keys),
                Err(JwsError::Alg(alg.into())),
                "{alg}"
            );
        }
        assert_eq!(verify("a.b", &keys), Err(JwsError::Malformed));
        assert_eq!(verify("a.b.c.d", &keys), Err(JwsError::Malformed));
    }

    /// The set's first key as a JWK again (the test above keeps only the parsed set).
    fn jwk1_again(keys: &Jwks) -> Value {
        let k = &keys.0[0];
        let KeyBytes::P256(p) = &k.key else {
            panic!("an EC key")
        };
        serde_json::json!({
            "kty": "EC", "crv": "P-256", "kid": k.kid,
            "x": URL_SAFE_NO_PAD.encode(&p[1..33]),
            "y": URL_SAFE_NO_PAD.encode(&p[33..65]),
        })
    }

    #[test]
    fn keys_for_encryption_and_other_curves_are_left_out() {
        let (_, mut enc) = es256_key("e");
        enc["use"] = "enc".into();
        let doc = serde_json::json!({ "keys": [
            enc,
            { "kty": "EC", "crv": "P-384", "kid": "p384", "x": "AA", "y": "AA" },
            { "kty": "oct", "k": "AA" },
            { "kty": "RSA", "kid": "r", "n": "AQAB", "e": "AQAB" },
            { "kty": "RSA", "kid": "ps", "alg": "PS256", "n": "AQAB", "e": "AQAB" },
        ]});
        let keys = Jwks::parse(&doc);
        assert_eq!(keys.0.len(), 1);
        assert_eq!(keys.0[0].kid.as_deref(), Some("r"));
    }
}
