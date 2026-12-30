//! Stateless session tokens:
//! `base64url(0x01 || cbor({sub, roles, exp, iat, jti, gen}) || hmac_sha256)`.
//! The MAC key is derived from the gateway's state key, never the key itself.

pub(crate) mod api;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use hmac::{Hmac, Mac};
use sha2::Sha256;
use std::collections::BTreeMap;
use wyrm_core::decode::{self, DecodeError, Record};
use wyrm_core::Value;
use zeroize::Zeroizing;

type HmacSha256 = Hmac<Sha256>;

/// HMAC-SHA256 under `key`.
fn hmac(key: &[u8]) -> HmacSha256 {
    wyrm_core::mac::hmac_sha256(key)
}

pub const SESSION_VERSION: u8 = 0x01;
const TAG_LEN: usize = 32;
/// Upper bound on an encoded token; anything longer is not ours.
const MAX_TOKEN: usize = 4096;

#[derive(Debug, Clone, PartialEq)]
pub struct SessionClaims {
    /// User name (the ptok subject is `user:<sub>`).
    pub sub: String,
    /// Roles at login; informational, the store decides on every request.
    pub roles: Vec<String>,
    pub exp: u64,
    pub iat: u64,
    pub jti: [u8; 16],
    /// User generation at login (see `users::User::gen`).
    pub gen: u64,
    /// How the session was made (ADR 0050).
    pub amr: Amr,
    /// When the person last proved who they are for this session: the password or the
    /// device key at login (seconds since the epoch).
    pub auth_at: u64,
    /// The device key a device login used: the session ends when that device is removed.
    pub dev: Option<String>,
}

wyrm_core::name_enum! {
    /// How a session was made. Tokens from before ADR 0050 carry none and are password logins.
    pub enum Amr as "amr" {
        /// `POST /api/login` with the password.
        Password => "pwd",
        /// `POST /api/device/login` with a device key.
        Device => "dev",
        /// An access token of the MCP endpoint (ADR 0041): never registers a device or passes a
        /// step-up.
        OAuth => "oauth",
        /// A company sign-in in the browser (OIDC, ADR 0060). A company LDAP sign-in is a
        /// password login.
        Sso => "sso",
        /// A session for one project (ADR 0078, [`crate::cut`]), made from a person's session:
        /// kept by the gateway, never the claims of a signed token.
        Viewer => "view",
    }
}

impl Amr {
    /// The person proved who they are for this session (password or device key). Only such
    /// a session opens a WebSocket, gets an agent's plan approved or passes a step-up
    /// (ADR 0049): the decision is by how the session was made, not by the transport it
    /// came over. No wildcard arm: a new method is not a person until it is written here.
    #[allow(
        clippy::match_like_matches_macro,
        reason = "exhaustive on purpose: no `_` arm, so a new variant must be decided here"
    )]
    pub fn is_person(self) -> bool {
        match self {
            Amr::Password | Amr::Device | Amr::Sso => true,
            Amr::OAuth | Amr::Viewer => false,
        }
    }
}

pub struct SessionKey(Zeroizing<Vec<u8>>);

impl SessionKey {
    /// `HMAC(state_key, "wyrm-gateway/session/v1")`.
    pub fn derive(state_key: &[u8]) -> Self {
        let mut m = hmac(state_key);
        m.update(b"wyrm-gateway/session/v1");
        Self(Zeroizing::new(m.finalize().into_bytes().to_vec()))
    }

    fn mac(&self) -> HmacSha256 {
        hmac(&self.0)
    }

    pub fn mint(&self, c: &SessionClaims) -> String {
        let mut tok = vec![SESSION_VERSION];
        tok.extend(wyrm_core::codec::value_to_vec(&encode(c)));
        let mut m = self.mac();
        m.update(&tok);
        tok.extend(m.finalize().into_bytes());
        URL_SAFE_NO_PAD.encode(tok)
    }

    /// Check the MAC (constant time) and expiry. `None` on any failure.
    pub fn verify(&self, token: &str, now: u64) -> Option<SessionClaims> {
        if token.len() > MAX_TOKEN {
            return None;
        }
        let raw = URL_SAFE_NO_PAD.decode(token.trim()).ok()?;
        if raw.len() < 1 + TAG_LEN + 1 || raw[0] != SESSION_VERSION {
            return None;
        }
        let (signed, tag) = raw.split_at(raw.len() - TAG_LEN);
        let mut m = self.mac();
        m.update(signed);
        m.verify_slice(tag).ok()?;
        let c = parse_claims(wyrm_core::codec::from_slice(&signed[1..]).ok()?)?;
        (now < c.exp).then_some(c)
    }
}

fn encode(c: &SessionClaims) -> Value {
    let mut m = BTreeMap::from([
        ("sub".to_owned(), Value::from(c.sub.as_str())),
        (
            "roles".to_owned(),
            Value::Array(c.roles.iter().map(|r| Value::from(r.as_str())).collect()),
        ),
        ("exp".to_owned(), Value::UInt(c.exp)),
        ("iat".to_owned(), Value::UInt(c.iat)),
        ("jti".to_owned(), Value::Bytes(c.jti.to_vec())),
        ("gen".to_owned(), Value::UInt(c.gen)),
        ("amr".to_owned(), Value::from(c.amr.name())),
        ("auth_at".to_owned(), Value::UInt(c.auth_at)),
    ]);
    if let Some(d) = &c.dev {
        m.insert("dev".to_owned(), Value::from(d.as_str()));
    }
    Value::Map(m)
}

/// The claims of a token whose MAC held ([`Signer::verify`]): one reader over
/// [`Record`], every field through the argument decoders. `None` on a field
/// that is missing or of another type.
fn parse_claims(v: Value) -> Option<SessionClaims> {
    read_claims(Record::new(v).ok()?).ok()
}

fn read_claims(mut r: Record) -> Result<SessionClaims, DecodeError> {
    let iat: u64 = r.req("iat")?;
    Ok(SessionClaims {
        sub: r.req("sub")?,
        roles: r.req_list("roles", |path, v| decode::item(&path, v))?,
        exp: r.req("exp")?,
        iat,
        jti: r.req_with("jti", decode::byte_array)?,
        gen: r.req("gen")?,
        // absent in tokens from before ADR 0050: the login at `iat`, by password; a `null`
        // is no absence here (`present`): it is refused as any other type is
        auth_at: match r.present("auth_at") {
            None => iat,
            Some(v) => decode::item(&r.path_of("auth_at"), v)?,
        },
        amr: match r.present("amr") {
            None => Amr::Password,
            Some(mut v) => decode::by_name(&mut v)
                .map_err(|fault| DecodeError::new(r.path_of("amr"), fault))?,
        },
        dev: match r.present("dev") {
            None => None,
            Some(v) => Some(decode::item(&r.path_of("dev"), v)?),
        },
    })
}

/// A new session id. Without randomness there is none: the login is refused
/// (every session of a user would share a zero id, and the device
/// registration purpose binds it).
pub fn new_jti() -> Result<[u8; 16], crate::rng::NoRandomness> {
    crate::rng::bytes()
}

/// Other signed tokens of the gateway (the OAuth tokens of the MCP endpoint, ADR 0041):
/// `base64url(kind || cbor(value) || hmac_sha256)` under a key of its own label. `kind` keeps
/// one sort of token from passing as another; session tokens (version 0x01, their own key)
/// never verify here.
pub struct Sealer(Zeroizing<Vec<u8>>);

impl Sealer {
    pub fn derive(state_key: &[u8], label: &str) -> Self {
        let mut m = hmac(state_key);
        m.update(label.as_bytes());
        Self(Zeroizing::new(m.finalize().into_bytes().to_vec()))
    }

    fn mac(&self) -> HmacSha256 {
        hmac(&self.0)
    }

    pub fn seal(&self, kind: u8, v: &Value) -> String {
        let mut tok = vec![kind];
        tok.extend(wyrm_core::codec::value_to_vec(v));
        let mut m = self.mac();
        m.update(&tok);
        tok.extend(m.finalize().into_bytes());
        URL_SAFE_NO_PAD.encode(tok)
    }

    /// The value of a token of `kind` with a good MAC (constant time); `None` otherwise.
    pub fn open(&self, kind: u8, token: &str) -> Option<Value> {
        if token.len() > MAX_TOKEN {
            return None;
        }
        let raw = URL_SAFE_NO_PAD.decode(token.trim()).ok()?;
        if raw.len() < 1 + TAG_LEN + 1 || raw[0] != kind {
            return None;
        }
        let (signed, tag) = raw.split_at(raw.len() - TAG_LEN);
        let mut m = self.mac();
        m.update(signed);
        m.verify_slice(tag).ok()?;
        wyrm_core::codec::from_slice(&signed[1..]).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn claims(exp: u64) -> SessionClaims {
        SessionClaims {
            sub: "olena".into(),
            roles: vec!["operator".into()],
            exp,
            iat: 100,
            jti: [3; 16],
            gen: 1,
            amr: Amr::Device,
            auth_at: 120,
            dev: Some("d1".into()),
        }
    }

    /// A person's methods are the password and the device key; an MCP access token is not.
    #[test]
    fn only_a_password_or_a_device_is_a_person() {
        for (amr, person) in [
            (Amr::Password, true),
            (Amr::Device, true),
            (Amr::OAuth, false),
        ] {
            assert_eq!(amr.is_person(), person, "{}", amr.name());
        }
    }

    #[test]
    fn tokens_before_adr_0050_are_password_logins() {
        let k = SessionKey::derive(b"state key");
        let mut v = encode(&claims(200));
        if let Value::Map(m) = &mut v {
            for f in ["amr", "auth_at", "dev"] {
                m.remove(f);
            }
        }
        let mut tok = vec![SESSION_VERSION];
        tok.extend(wyrm_core::codec::to_vec(&v).unwrap());
        let mut mac = k.mac();
        mac.update(&tok);
        tok.extend(mac.finalize().into_bytes());
        let c = k.verify(&URL_SAFE_NO_PAD.encode(tok), 150).unwrap();
        assert_eq!((c.amr, c.auth_at, c.dev), (Amr::Password, 100, None));
    }

    #[test]
    fn sealed_tokens_keep_their_kind() {
        let s = Sealer::derive(b"state key", "a");
        let v = Value::from("x");
        let t = s.seal(0x21, &v);
        assert_eq!(s.open(0x21, &t), Some(v.clone()));
        assert_eq!(s.open(0x22, &t), None, "another kind");
        assert_eq!(Sealer::derive(b"state key", "b").open(0x21, &t), None);
        let k = SessionKey::derive(b"state key");
        assert_eq!(k.verify(&t, 0), None);
    }

    #[test]
    fn round_trip_tamper_expiry() {
        let k = SessionKey::derive(b"state key");
        let t = k.mint(&claims(200));
        assert_eq!(k.verify(&t, 150), Some(claims(200)));
        assert_eq!(k.verify(&t, 200), None, "expired at exp");
        assert_eq!(SessionKey::derive(b"other").verify(&t, 150), None);
        let mut raw = URL_SAFE_NO_PAD.decode(&t).unwrap();
        raw[5] ^= 1;
        assert_eq!(k.verify(&URL_SAFE_NO_PAD.encode(&raw), 150), None);
        assert_eq!(k.verify("not a token", 150), None);
    }
}
