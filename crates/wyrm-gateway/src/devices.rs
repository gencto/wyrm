//! Device keys (ADR 0050 §1): a person unlocks a key in the device's secure hardware with a
//! biometric, the device signs a single-use challenge, and the gateway checks the signature
//! against the public key it stored at registration. The gateway decides who is in; the
//! device only decides that the person is there.
//!
//! * `POST /api/device/challenge {device}` → `{nonce, exp}` for a login; with a bearer
//!   session and `{purpose: "register" | "confirm"}` → a nonce bound to that session's user.
//!   A nonce is sealed, not stored ([`Nonces`]), single use (spent on its first use, also
//!   when that use fails) and lives [`CHALLENGE_TTL_S`].
//! * `POST /api/devices {name, platform, alg, public_key, attestation?, origin, nonce,
//!   signature}` (bearer session that checked the password in the last [`FRESH_S`]) → `{device}`
//! * `POST /api/device/login {device, origin, nonce, signature, session?}` → `{session, exp}`
//!   as `/api/login`; with a `session` of the same user that one is kept (the idle lock).
//! * `POST /api/device/confirm {device, origin, nonce, request, signature}` and
//!   `POST /api/confirm {password}` (bearer session): the step-up (`step_up: "config"`).
//! * `GET /api/devices`, `DELETE /api/devices/{id}`, `GET /api/users/{name}/devices` (admin).
//!
//! Signed bytes are canonical CBOR arrays with a label first ([`login_message`],
//! [`register_message`], [`confirm_message`]): no field can run into the next one.
//!
//! Refusals carry `status: permission_denied` (spec 04) and a `code` (see [`Refused`]). An
//! unknown device, a bad signature, an origin this gateway does not serve and a nonce that
//! is unknown, used or old get one bare refusal without a code, counted by the login
//! limiter: they tell a caller nothing about which device ids exist.

pub(crate) mod api;

use crate::client::ClientAddr;
use crate::session::{self, Amr, SessionClaims};
use crate::users::{Device, Op};
use crate::{AuditEvent, Gateway, Principal};
use sha2::Sha256;
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Mutex;
use wyrm_core::weburl::{Host, HttpUrl, SchemeCase};
use wyrm_core::Value;
use zeroize::Zeroizing;

/// Lifetime of a challenge.
pub const CHALLENGE_TTL_S: u64 = 60;
/// How recent the password must be to register a device, and how long a step-up holds.
pub const FRESH_S: u64 = 300;
/// Sessions whose confirmations are remembered.
const MAX_FRESH: usize = 10_000;
/// Longest device name and platform text, in bytes.
const MAX_NAME: usize = 64;
/// Largest attestation kept (recorded, not checked: ADR 0050 "Not decided here").
const MAX_ATTESTATION: usize = 16 * 1024;
/// Largest public key accepted (an RSA-4096 key in SPKI DER is about 550 bytes).
const MAX_PUBLIC_KEY: usize = 1024;

pub const LOGIN_LABEL: &str = "wyrm-device-login/1";
pub const REGISTER_LABEL: &str = "wyrm-device-register/1";
pub const CONFIRM_LABEL: &str = "wyrm-device-confirm/1";

wyrm_core::name_enum! {
    /// The platform a device record names (`web` is for passkeys later). Kept as its
    /// name in the users store, as the `String` it was (an unknown name refuses the
    /// store, ADR 0029 item 12).
    pub enum Platform as "device platform" {
        Macos => "macos",
        Windows => "windows",
        Ios => "ios",
        Android => "android",
    }
}

/// `gateway.devices.step_up`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StepUp {
    /// Nothing more than the session.
    #[default]
    None,
    /// Every request at `config` level needs a session confirmed in the last [`FRESH_S`].
    Config,
}

impl StepUp {
    pub fn name(self) -> &'static str {
        match self {
            StepUp::None => "none",
            StepUp::Config => "config",
        }
    }
}

/// `gateway.devices` in `wyrmd.json5` (ADR 0050 §1.6).
#[derive(Debug, Clone, PartialEq)]
pub struct DevicePolicy {
    /// `false` refuses device logins (`devices_off`) and keeps the records.
    pub enabled: bool,
    /// Devices that can log in, per user.
    pub max_per_user: usize,
    /// A device must see the password at least this often (`password_due`).
    pub password_every_days: u64,
    /// Studio's idle lock may be set up to this.
    pub idle_lock_max_min: u64,
    pub step_up: StepUp,
    /// A screen PIN or a computer's login password may stand in for biometrics (told to
    /// the client; the gateway cannot see which one unlocked the key).
    pub allow_device_credential: bool,
    /// The origins (`https://host[:port]`) a device may sign for. Empty: the DNS and IP
    /// names of the gateway's own certificate on the port it listens on, or the loopback
    /// names over plain HTTP on loopback.
    pub origins: Vec<String>,
    /// How long a login, a step-up or a password check counts as fresh: [`FRESH_S`]
    /// (`wyrmd` keeps it there; tests shorten it).
    pub fresh_s: u64,
}

impl Default for DevicePolicy {
    fn default() -> Self {
        Self {
            enabled: true,
            max_per_user: 5,
            password_every_days: 30,
            idle_lock_max_min: 30,
            step_up: StepUp::None,
            allow_device_credential: false,
            origins: Vec::new(),
            fresh_s: FRESH_S,
        }
    }
}

impl DevicePolicy {
    pub fn to_value(&self) -> Value {
        map([
            ("enabled", Value::Bool(self.enabled)),
            ("max_per_user", Value::UInt(self.max_per_user as u64)),
            ("password_every_days", Value::UInt(self.password_every_days)),
            ("idle_lock_max_min", Value::UInt(self.idle_lock_max_min)),
            ("step_up", Value::from(self.step_up.name())),
            (
                "allow_device_credential",
                Value::Bool(self.allow_device_credential),
            ),
        ])
    }
}

wyrm_core::name_enum! {
    /// The signature scheme of a device key. Kept as its name in the users store.
    pub enum KeyAlg as "device key algorithm" {
        /// ECDSA P-256 with SHA-256, signature in ASN.1 DER (Secure Enclave, Android
        /// Keystore). The key is kept as the 65-byte uncompressed point.
        Es256 => "es256",
        /// RSASSA-PKCS1-v1_5 with SHA-256, 2048 bits or more (Windows Hello's
        /// `KeyCredentialManager` makes RSA-2048 keys only). The key is kept as PKCS#1
        /// `RSAPublicKey` DER.
        Rs256 => "rs256",
    }
}

/// Why a public key is not one of its algorithm ([`KeyAlg::normalize`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PublicKeyError {
    #[error("public_key: wrong size")]
    Size,
    #[error("public_key: a P-256 point or SPKI DER")]
    NoPoint,
    #[error("public_key: not a P-256 key")]
    NotP256,
    #[error("public_key: not an RSA key")]
    NotRsa,
    #[error("public_key: PKCS#1 or SPKI DER")]
    NoRsaDer,
}

impl KeyAlg {
    /// The key as the gateway keeps it: an ES256 key as the uncompressed point (also from
    /// SPKI DER), an RS256 key as PKCS#1 DER (also from SPKI DER). Whether it is a valid
    /// key shows at the registration's signature check.
    pub fn normalize(self, raw: &[u8]) -> Result<Vec<u8>, PublicKeyError> {
        if raw.is_empty() || raw.len() > MAX_PUBLIC_KEY {
            return Err(PublicKeyError::Size);
        }
        let spki = || {
            use x509_parser::prelude::FromDer;
            x509_parser::x509::SubjectPublicKeyInfo::from_der(raw)
                .ok()
                .filter(|(rest, _)| rest.is_empty())
                .map(|(_, k)| k)
        };
        match self {
            KeyAlg::Es256 => {
                if raw.len() == 65 && raw[0] == 0x04 {
                    return Ok(raw.to_vec());
                }
                let k = spki().ok_or(PublicKeyError::NoPoint)?;
                let ec = x509_parser::oid_registry::OID_KEY_TYPE_EC_PUBLIC_KEY;
                let p256 = x509_parser::oid_registry::OID_EC_P256;
                let curve = k
                    .algorithm
                    .parameters
                    .as_ref()
                    .and_then(|p| p.as_oid().ok());
                let point = k.subject_public_key.data.as_ref();
                if k.algorithm.algorithm != ec
                    || curve.as_ref() != Some(&p256)
                    || point.len() != 65
                    || point[0] != 0x04
                {
                    return Err(PublicKeyError::NotP256);
                }
                Ok(point.to_vec())
            }
            KeyAlg::Rs256 => match spki() {
                Some(k) => {
                    if k.algorithm.algorithm != x509_parser::oid_registry::OID_PKCS1_RSAENCRYPTION {
                        return Err(PublicKeyError::NotRsa);
                    }
                    Ok(k.subject_public_key.data.to_vec())
                }
                // PKCS#1 RSAPublicKey: a SEQUENCE; ring checks the rest
                None if raw[0] == 0x30 => Ok(raw.to_vec()),
                None => Err(PublicKeyError::NoRsaDer),
            },
        }
    }

    /// Check `sig` over `msg` with a key in the form of [`KeyAlg::normalize`].
    pub fn verify(self, public_key: &[u8], msg: &[u8], sig: &[u8]) -> bool {
        use ring::signature::{
            UnparsedPublicKey, ECDSA_P256_SHA256_ASN1, RSA_PKCS1_2048_8192_SHA256,
        };
        match self {
            KeyAlg::Es256 => UnparsedPublicKey::new(&ECDSA_P256_SHA256_ASN1, public_key)
                .verify(msg, sig)
                .is_ok(),
            KeyAlg::Rs256 => UnparsedPublicKey::new(&RSA_PKCS1_2048_8192_SHA256, public_key)
                .verify(msg, sig)
                .is_ok(),
        }
    }
}

fn array(items: Vec<Value>) -> Vec<u8> {
    wyrm_core::codec::value_to_vec(&Value::Array(items))
}

/// What a device signs to log in: `["wyrm-device-login/1", site, origin, user, device,
/// nonce]`, canonical CBOR (nonce as a byte string).
pub fn login_message(site: &str, origin: &str, user: &str, device: &str, nonce: &[u8]) -> Vec<u8> {
    array(vec![
        Value::from(LOGIN_LABEL),
        Value::from(site),
        Value::from(origin),
        Value::from(user),
        Value::from(device),
        Value::Bytes(nonce.to_vec()),
    ])
}

/// What a new key signs at registration (proof that the device holds it):
/// `["wyrm-device-register/1", site, origin, user, nonce, public_key]` with the key bytes as
/// sent.
pub fn register_message(
    site: &str,
    origin: &str,
    user: &str,
    nonce: &[u8],
    public_key: &[u8],
) -> Vec<u8> {
    array(vec![
        Value::from(REGISTER_LABEL),
        Value::from(site),
        Value::from(origin),
        Value::from(user),
        Value::Bytes(nonce.to_vec()),
        Value::Bytes(public_key.to_vec()),
    ])
}

/// What a device signs for a step-up: `["wyrm-device-confirm/1", site, origin, user,
/// device, nonce, request]` with `request` the 32-byte hash the `confirm_required` refusal
/// named.
pub fn confirm_message(
    site: &str,
    origin: &str,
    user: &str,
    device: &str,
    nonce: &[u8],
    request: &[u8],
) -> Vec<u8> {
    array(vec![
        Value::from(CONFIRM_LABEL),
        Value::from(site),
        Value::from(origin),
        Value::from(user),
        Value::from(device),
        Value::Bytes(nonce.to_vec()),
        Value::Bytes(request.to_vec()),
    ])
}

wyrm_core::name_enum! {
    /// Fields of a refused request that are left out of its hash: secrets, which would make
    /// the hash (signed by the device, written to the audit) a test for a guessed value.
    enum SecretField as "secret field" without codec {
        Password => "password",
        Secret => "secret",
        Token => "token",
        Passphrase => "passphrase",
    }
}

/// `request` with every [`SecretField`] key removed from its maps, at any depth.
fn without_secrets(v: &Value) -> Value {
    match v {
        Value::Map(m) => Value::Map(
            m.iter()
                .filter(|(k, _)| SecretField::from_name(k).is_none())
                .map(|(k, v)| (k.clone(), without_secrets(v)))
                .collect(),
        ),
        Value::Array(a) => Value::Array(a.iter().map(without_secrets).collect()),
        o => o.clone(),
    }
}

/// `first 16 bytes of SHA-256(DER)` in lower-case hex: the code a person compares on the
/// Trust screen (`ca_fp`, the `fp` TXT key, `wyrmd ca fingerprint`).
pub fn ca_fingerprint(der: &[u8]) -> String {
    wyrm_core::hex::encode(&wyrm_core::hex::sha256(der)[..16])
}

/// [`ca_fingerprint`] in 8 groups of 4, as people read it.
pub fn grouped(fp: &str) -> String {
    fp.as_bytes()
        .chunks(4)
        .map(|c| String::from_utf8_lossy(c).into_owned())
        .collect::<Vec<_>>()
        .join(" ")
}

fn map<const N: usize>(fields: [(&str, Value); N]) -> Value {
    Value::Map(fields.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}

/// Why the gateway refused a device request.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Refused {
    /// The same answer for an unknown device, a bad signature, a foreign origin and an
    /// unknown, used or old nonce (counted by the login limiter).
    Bare,
    /// A known device with a good signature that may not log in (`device_removed`,
    /// `password_changed`, `password_due`, `devices_off`), or another refusal a client acts
    /// on (`password_required`, `too_many_devices`, `bad_password`).
    Code(&'static str),
    /// `confirm_required`: the client signs `nonce` and `request` (or asks for the
    /// password) and sends the request again. No `nonce` for a session that cannot confirm
    /// (an MCP token).
    ConfirmRequired {
        nonce: Option<Vec<u8>>,
        request: [u8; 32],
    },
    RateLimited,
    Busy,
    Bad(String),
    NotFound,
}

impl From<crate::rng::NoRandomness> for Refused {
    fn from(_: crate::rng::NoRandomness) -> Self {
        // logged where it happened (`rng::fill`); the client may try again
        Refused::Busy
    }
}

/// What a nonce may be used for; it is part of the nonce's MAC, never stored.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Purpose {
    Login {
        device: String,
    },
    Register {
        user: String,
        jti: [u8; 16],
    },
    /// Bound to the hash of the refused request (security review of PR 86, L3): the
    /// device signs, and the audit keeps, exactly the request the gateway named.
    Confirm {
        user: String,
        jti: [u8; 16],
        request: [u8; 32],
    },
}

/// How spending a nonce went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Spend {
    Ok,
    /// Not made here for this purpose, expired, or spent before.
    Refused,
    /// The table of spent nonces is full (security review of PR 86, L2): `busy`, not a
    /// failure of the caller.
    Busy,
}

/// The device id form (`POST /api/devices` makes 128-bit ids in hex): anything else is
/// refused before a limiter or the audit sees it (security review of PR 86, H1).
pub fn valid_device_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

impl Purpose {
    fn bytes(&self) -> Vec<u8> {
        let v = match self {
            Purpose::Login { device } => vec![Value::from("login"), Value::from(device.as_str())],
            Purpose::Register { user, jti } => vec![
                Value::from("register"),
                Value::from(user.as_str()),
                Value::Bytes(jti.to_vec()),
            ],
            Purpose::Confirm { user, jti, request } => vec![
                Value::from("confirm"),
                Value::from(user.as_str()),
                Value::Bytes(jti.to_vec()),
                Value::Bytes(request.to_vec()),
            ],
        };
        array(v)
    }
}

/// Bytes of a nonce: 16 random, 8 of expiry (big endian), 32 of MAC.
pub const NONCE_LEN: usize = 16 + 8 + 32;
/// Nonces spent and not yet expired that are remembered (single use); past it a device
/// request is refused (`busy`) until some expire. Filling it takes valid nonces, each a
/// request under the per-address limits.
const MAX_SPENT: usize = 100_000;

/// Challenges without a table (security review of PR 86, item 2): a nonce is
/// `random ‖ exp ‖ HMAC(key, purpose ‖ random ‖ exp)` under a key made when the gateway
/// opens. Issuing one stores nothing, so nobody can evict or crowd out another caller's
/// nonce, and a nonce for an unknown device looks like one for a known device. Only a
/// spent nonce is remembered, until it would have expired. A nonce is good on the gateway
/// process that made it only.
pub(crate) struct Nonces {
    key: Zeroizing<[u8; 32]>,
    spent: Mutex<HashMap<[u8; 16], u64>>,
    max_spent: usize,
}

impl Nonces {
    /// A new MAC key from the OS. Without randomness the gateway does not start: a zero
    /// key would let anyone mint valid challenges.
    pub(crate) fn new() -> Result<Self, crate::rng::NoRandomness> {
        let mut key = Zeroizing::new([0u8; 32]);
        crate::rng::fill(key.as_mut())?;
        Ok(Self {
            key,
            spent: Mutex::new(HashMap::new()),
            max_spent: MAX_SPENT,
        })
    }
}

impl Nonces {
    /// HMAC-SHA256 under this gateway's nonce key.
    fn keyed(&self) -> hmac::Hmac<Sha256> {
        wyrm_core::mac::hmac_sha256(self.key.as_ref())
    }

    fn mac(&self, purpose: &Purpose, head: &[u8]) -> hmac::Hmac<Sha256> {
        use hmac::Mac;
        let mut m = self.keyed();
        m.update(b"wyrm-device-nonce/1");
        m.update(&purpose.bytes());
        m.update(head);
        m
    }

    /// A new nonce for `purpose` and its expiry; `None` without randomness.
    pub(crate) fn issue(&self, purpose: &Purpose, now: u64) -> Option<(Vec<u8>, u64)> {
        use hmac::Mac;
        let exp = now + CHALLENGE_TTL_S;
        let mut n = crate::rng::bytes::<16>().ok()?.to_vec();
        n.extend(exp.to_be_bytes());
        let tag = self.mac(purpose, &n).finalize().into_bytes();
        n.extend(tag);
        Some((n, exp))
    }

    /// Spend `nonce` for `purpose`: [`Spend::Ok`] when this gateway made it for that
    /// purpose, it has not expired and it was not spent before (the MAC is checked in
    /// constant time).
    pub(crate) fn take(&self, nonce: &[u8], purpose: &Purpose, now: u64) -> Spend {
        use hmac::Mac;
        if nonce.len() != NONCE_LEN {
            return Spend::Refused;
        }
        let (head, tag) = nonce.split_at(24);
        let Some(exp) = head.get(16..24).and_then(|b| <[u8; 8]>::try_from(b).ok()) else {
            return Spend::Refused;
        };
        let exp = u64::from_be_bytes(exp);
        if exp <= now || exp > now + CHALLENGE_TTL_S {
            return Spend::Refused;
        }
        if self.mac(purpose, head).verify_slice(tag).is_err() {
            return Spend::Refused;
        }
        let Some(id) = head.get(..16).and_then(|b| <[u8; 16]>::try_from(b).ok()) else {
            return Spend::Refused;
        };
        let mut spent = self.spent.lock().unwrap_or_else(|p| p.into_inner());
        if spent.len() >= self.max_spent {
            spent.retain(|_, e| *e > now);
            if spent.len() >= self.max_spent {
                return Spend::Busy;
            }
        }
        if spent.insert(id, exp).is_none() {
            Spend::Ok
        } else {
            Spend::Refused
        }
    }

    #[cfg(test)]
    fn take_ok(&self, nonce: &[u8], purpose: &Purpose, now: u64) -> bool {
        self.take(nonce, purpose, now) == Spend::Ok
    }

    /// The hash a step-up names (security review of PR 86, item 3): HMAC-SHA256 under this
    /// gateway's own key of the canonical CBOR of the refused request with its secret
    /// fields left out. The device signs it and the audit keeps it; without the key nobody
    /// can test a guess against it, and a new password is never in it.
    pub(crate) fn request_hash(&self, request: &Value) -> [u8; 32] {
        use hmac::Mac;
        let mut m = self.keyed();
        m.update(b"wyrm-step-up-request/1");
        m.update(&wyrm_core::codec::value_to_vec(&without_secrets(request)));
        m.finalize().into_bytes().into()
    }
}

/// What a session proved after its login: a step-up, the password again. In memory: a
/// restart asks again.
#[derive(Default)]
pub(crate) struct Fresh(Mutex<HashMap<[u8; 16], Proved>>);

/// What a session proved again after its login.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Proof {
    /// A device key (a step-up, an idle unlock).
    Key,
    /// The password (`/api/confirm`): also lets the session register a device.
    Password,
}

#[derive(Clone, Copy, Default)]
struct Proved {
    confirmed_at: u64,
    password_at: u64,
}

impl Fresh {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<[u8; 16], Proved>> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn note(&self, jti: [u8; 16], now: u64, how: Proof) {
        let mut m = self.lock();
        if !m.contains_key(&jti) && m.len() >= MAX_FRESH {
            m.retain(|_, p| now.saturating_sub(p.confirmed_at) < FRESH_S);
            if m.len() >= MAX_FRESH {
                return; // the session asks again; nothing is given away
            }
        }
        let p = m.entry(jti).or_default();
        p.confirmed_at = now;
        if how == Proof::Password {
            p.password_at = now;
        }
    }

    fn get(&self, jti: &[u8; 16]) -> Proved {
        self.lock().get(jti).copied().unwrap_or_default()
    }
}

/// An origin as `(scheme, host, port)`, host in lower case, IPv6 without brackets: an
/// `http(s)://host[:port]` URL (scheme in any case) without path, query or fragment, read
/// by [`wyrm_core::weburl`].
pub fn parse_origin(s: &str) -> Option<(String, String, u16)> {
    let o = Origin::parse(s)?;
    let scheme = if o.tls { "https" } else { "http" };
    Some((scheme.to_owned(), o.host.text(), o.port))
}

/// An origin by its typed parts (see [`parse_origin`]).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Origin {
    tls: bool,
    host: Host,
    port: u16,
}

impl Origin {
    fn parse(s: &str) -> Option<Self> {
        let u = HttpUrl::parse(s, SchemeCase::Any).ok()?;
        if !u.url.path.is_empty() || u.url.query.is_some() || u.url.fragment.is_some() {
            return None;
        }
        Some(Self {
            tls: u.tls,
            port: u.port,
            host: u.url.host,
        })
    }
}

/// The names of a certificate (its DNS and IP subject alternative names, lower case), the
/// default origins of device keys.
pub(crate) fn cert_names(pem: &[u8]) -> Vec<String> {
    use rustls_pki_types::pem::PemObject;
    let Some(Ok(der)) = rustls_pki_types::CertificateDer::pem_slice_iter(pem).next() else {
        return Vec::new();
    };
    let Ok((_, cert)) = x509_parser::parse_x509_certificate(&der) else {
        return Vec::new();
    };
    let Ok(Some(san)) = cert.subject_alternative_name() else {
        return Vec::new();
    };
    san.value
        .general_names
        .iter()
        .filter_map(|n| match n {
            x509_parser::extensions::GeneralName::DNSName(d) => Some(d.to_ascii_lowercase()),
            x509_parser::extensions::GeneralName::IPAddress(b) => match b.len() {
                4 => Some(IpAddr::from(<[u8; 4]>::try_from(*b).ok()?).to_string()),
                16 => Some(IpAddr::from(<[u8; 16]>::try_from(*b).ok()?).to_string()),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

/// `host` matches a certificate name, `*.example.com` covering one label.
pub(crate) fn name_matches(name: &str, host: &str) -> bool {
    match name.strip_prefix("*.") {
        Some(base) => host
            .split_once('.')
            .is_some_and(|(label, rest)| !label.is_empty() && rest == base),
        None => name == host,
    }
}

impl Gateway {
    pub fn device_policy(&self) -> &DevicePolicy {
        &self.cfg.devices
    }

    /// The gateway's own address behind Cloudflare Tunnel; `None` without a tunnel (ADR 0080).
    pub(crate) fn tunnel_origin(&self) -> Option<String> {
        self.cfg.tunnel.as_ref().map(crate::TunnelConfig::origin)
    }

    /// May a device sign for `origin` on this gateway (see [`DevicePolicy::origins`]).
    pub(crate) fn origin_allowed(&self, origin: &str) -> bool {
        let Some(o) = Origin::parse(origin) else {
            return false;
        };
        // the public name of the tunnel, whatever else is listed (ADR 0080)
        if self
            .cfg
            .tunnel
            .as_ref()
            .is_some_and(|t| o.tls && o.port == 443 && o.host.text() == t.hostname)
        {
            return true;
        }
        if !self.cfg.devices.origins.is_empty() {
            return self
                .cfg
                .devices
                .origins
                .iter()
                .filter_map(|a| Origin::parse(a))
                .any(|a| a == o);
        }
        let Some(port) = self.bound_addr().map(|a| a.port()) else {
            return false;
        };
        if o.port != port {
            return false;
        }
        if self.cfg.tls.is_some() {
            let host = o.host.text();
            o.tls && self.tls_names().iter().any(|n| name_matches(n, &host))
        } else {
            !o.tls && o.host.is_local()
        }
    }

    /// The session proved who the person is in the last [`FRESH_S`]: its login (password or
    /// device), a step-up, or the password again. An MCP token never has.
    pub(crate) fn confirmed(&self, p: &Principal) -> bool {
        if !p.claims.amr.is_person() {
            return false;
        }
        let (now, fresh) = (wyrm_core::clock::now_s(), self.cfg.devices.fresh_s);
        now.saturating_sub(p.claims.auth_at) < fresh
            || now.saturating_sub(self.fresh.get(&p.claims.jti).confirmed_at) < fresh
    }

    /// The session checked the password in the last [`FRESH_S`] (to register a device).
    pub(crate) fn password_fresh(&self, p: &Principal) -> bool {
        let (now, fresh) = (wyrm_core::clock::now_s(), self.cfg.devices.fresh_s);
        (matches!(p.claims.amr, Amr::Password | Amr::Sso)
            && now.saturating_sub(p.claims.auth_at) < fresh)
            || now.saturating_sub(self.fresh.get(&p.claims.jti).password_at) < fresh
    }

    /// `Ok` when `p` may send a request at `config` level now; else the refusal that tells
    /// the client what to sign. `request` is the refused request (its hash travels).
    pub(crate) fn step_up(&self, p: &Principal, request: &Value) -> Result<(), Refused> {
        if self.cfg.devices.step_up == StepUp::None || self.confirmed(p) {
            return Ok(());
        }
        let request = self.nonces.request_hash(request);
        let nonce = p
            .claims
            .amr
            .is_person()
            .then(|| {
                self.nonces.issue(
                    &Purpose::Confirm {
                        user: p.name.clone(),
                        jti: p.claims.jti,
                        request,
                    },
                    wyrm_core::clock::now_s(),
                )
            })
            .flatten()
            .map(|(n, _)| n);
        Err(Refused::ConfirmRequired { nonce, request })
    }

    pub(crate) fn step_up_on(&self) -> bool {
        self.cfg.devices.step_up == StepUp::Config
    }

    /// `POST /api/device/challenge`: a login nonce for `device` (whether or not it exists),
    /// or with a session a nonce to register or confirm.
    pub(crate) fn device_challenge(
        &self,
        purpose: Purpose,
        ip: ClientAddr,
    ) -> Result<(Vec<u8>, u64), Refused> {
        if !self.challenge_limit.allowed(ip) {
            return Err(Refused::RateLimited);
        }
        self.nonces
            .issue(&purpose, wyrm_core::clock::now_s())
            .ok_or(Refused::Busy)
    }

    /// A bare refusal of a device request, counted against `(device, ip)` and audited.
    fn bare(&self, device: &str, user: Option<&str>, ip: ClientAddr, why: &'static str) -> Refused {
        self.limiter.failed(&limit_key(device), ip);
        self.audit(AuditEvent::DeviceRefused {
            user: user.map(str::to_owned),
            device: device.to_owned(),
            ip,
            code: why,
        });
        Refused::Bare
    }

    /// A good signature for an address this gateway does not serve (a relay, or a forwarded
    /// port): counted and recorded as a bare refusal, but with its code, as only the holder of
    /// the key gets here.
    fn foreign_origin(&self, device: &str, user: &str, ip: ClientAddr) -> Refused {
        const CODE: &str = "origin_not_allowed";
        let _ = self.bare(device, Some(user), ip, CODE);
        Refused::Code(CODE)
    }

    /// Spend a nonce: a refused one is a bare refusal (counted), a full table is `busy`
    /// (not counted: no fault of the caller).
    fn spend(
        &self,
        nonce: &[u8],
        purpose: &Purpose,
        now: u64,
        device: &str,
        user: Option<&str>,
        ip: ClientAddr,
    ) -> Result<(), Refused> {
        match self.nonces.take(nonce, purpose, now) {
            Spend::Ok => Ok(()),
            Spend::Busy => Err(Refused::Busy),
            Spend::Refused => Err(self.bare(device, user, ip, "bad_nonce")),
        }
    }

    fn device_limited(&self, device: &str, ip: ClientAddr) -> Result<(), Refused> {
        if self.limiter.allowed(&limit_key(device), ip) {
            return Ok(());
        }
        if self.limiter.note_refusal(&limit_key(device), ip) {
            self.audit(AuditEvent::DeviceRefused {
                user: None,
                device: device.to_owned(),
                ip,
                code: "rate_limited",
            });
        }
        Err(Refused::RateLimited)
    }

    fn device(&self, id: &str) -> Option<Device> {
        self.store().state().devices.get(id).cloned()
    }

    pub(crate) fn devices_owner(&self, id: &str) -> Option<String> {
        self.store().state().devices.get(id).map(|d| d.user.clone())
    }

    /// `POST /api/devices`: register a key of `p`'s device. The key signs a `register`
    /// challenge of this session, so it is a valid key the device holds.
    #[allow(
        clippy::too_many_arguments,
        reason = "one argument per part of the HTTP request; a struct for one call site would only rename them"
    )]
    pub(crate) fn register_device(
        &self,
        p: &Principal,
        name: &str,
        platform: &str,
        alg: &str,
        public_key: &[u8],
        attestation: Option<Vec<u8>>,
        origin: &str,
        nonce: &[u8],
        signature: &[u8],
        ip: ClientAddr,
    ) -> Result<String, Refused> {
        if !p.claims.amr.is_person() {
            return Err(Refused::Code("password_required"));
        }
        if !self.cfg.devices.enabled {
            return Err(Refused::Code("devices_off"));
        }
        if !self.password_fresh(p) {
            return Err(Refused::Code("password_required"));
        }
        if name.trim().is_empty() || name.len() > MAX_NAME || name.chars().any(char::is_control) {
            return Err(Refused::Bad("name: 1 to 64 bytes of text".into()));
        }
        let platform = Platform::from_name(platform).ok_or_else(|| {
            Refused::Bad(format!("platform: one of {}", Platform::NAMES.join(", ")))
        })?;
        let alg =
            KeyAlg::from_name(alg).ok_or_else(|| Refused::Bad("alg: es256 or rs256".into()))?;
        let key = alg
            .normalize(public_key)
            .map_err(|e| Refused::Bad(e.to_string()))?;
        if attestation
            .as_ref()
            .is_some_and(|a| a.len() > MAX_ATTESTATION)
        {
            return Err(Refused::Bad("attestation: larger than 16 KiB".into()));
        }
        let now = wyrm_core::clock::now_s();
        let ours = Purpose::Register {
            user: p.name.clone(),
            jti: p.claims.jti,
        };
        let msg = register_message(&self.cfg.site, origin, &p.name, nonce, public_key);
        self.spend(nonce, &ours, now, "(new)", Some(&p.name), ip)?;
        if !alg.verify(&key, &msg, signature) {
            return Err(self.bare("(new)", Some(&p.name), ip, "bad_registration"));
        }
        if !self.origin_allowed(origin) {
            return Err(self.foreign_origin("(new)", &p.name, ip));
        }
        let mut raw = [0u8; 16];
        crate::rng::fill(&mut raw)?;
        let id = wyrm_core::hex::encode(raw);
        {
            let mut store = self.store();
            let db = store.state();
            let active = db
                .devices
                .values()
                .filter(|d| d.user == p.name && db.device_active(d))
                .count();
            if active >= self.cfg.devices.max_per_user {
                return Err(Refused::Code("too_many_devices"));
            }
            store
                .apply(Op::AddDevice {
                    id: id.clone(),
                    user: p.name.clone(),
                    name: name.to_owned(),
                    platform,
                    alg,
                    public_key: key,
                    attestation,
                    at: now,
                })
                .map_err(|e| Refused::Bad(e.to_string()))?;
        }
        self.audit(AuditEvent::DeviceAdded {
            user: p.name.clone(),
            device: id.clone(),
            name: name.to_owned(),
            platform,
            ip,
        });
        Ok(id)
    }

    /// `POST /api/device/login`. Order: limiter, nonce (spent), record, origin and
    /// signature, then the coded refusals; a good login mints the claims a password login
    /// would (same roles, same generation), with `amr: dev`.
    #[allow(
        clippy::too_many_arguments,
        reason = "one argument per part of the HTTP request; a struct for one call site would only rename them"
    )]
    pub(crate) fn device_login(
        &self,
        device: &str,
        origin: &str,
        nonce: &[u8],
        signature: &[u8],
        keep: Option<&str>,
        ip: ClientAddr,
    ) -> Result<(String, u64), Refused> {
        self.device_limited(device, ip)?;
        let now = wyrm_core::clock::now_s();
        let ours = Purpose::Login {
            device: device.to_owned(),
        };
        self.spend(nonce, &ours, now, device, None, ip)?;
        let Some(d) = self.device(device) else {
            return Err(self.bare(device, None, ip, "unknown_device"));
        };
        let msg = login_message(&self.cfg.site, origin, &d.user, device, nonce);
        if !d.alg.verify(&d.public_key, &msg, signature) {
            return Err(self.bare(device, Some(&d.user), ip, "bad_signature"));
        }
        if !self.origin_allowed(origin) {
            return Err(self.foreign_origin(device, &d.user, ip));
        }
        // a good signature from a known key: the refusals that say why
        let user = self.user(&d.user);
        let code = if !self.cfg.devices.enabled {
            Some("devices_off")
        } else if d.removed.is_some() {
            Some("device_removed")
        } else if user
            .as_ref()
            .is_none_or(|u| u.disabled || u.gen != d.user_gen)
        {
            Some("password_changed")
        } else if now.saturating_sub(d.password_at)
            > self
                .password_every_days(user.as_ref())
                .saturating_mul(86_400)
        {
            Some("password_due")
        } else {
            None
        };
        if let Some(code) = code {
            self.audit(AuditEvent::DeviceRefused {
                user: Some(d.user.clone()),
                device: device.to_owned(),
                ip,
                code,
            });
            return Err(Refused::Code(code));
        }
        // no user always has a code above ("password_changed")
        let Some(u) = user else {
            return Err(Refused::Code("password_changed"));
        };
        self.limiter.succeeded(&limit_key(device), ip);
        self.store()
            .apply(Op::DeviceUsed {
                id: device.to_owned(),
                at: now,
            })
            .map_err(|e| Refused::Bad(e.to_string()))?;
        self.audit(AuditEvent::DeviceLogin {
            user: d.user.clone(),
            device: device.to_owned(),
            ip,
        });
        // the idle lock: the session stays, now confirmed
        if let Some(p) = keep.and_then(|t| self.authenticate(t)) {
            if p.name == d.user {
                self.fresh.note(p.claims.jti, now, Proof::Key);
                return Ok((keep.unwrap_or_default().to_owned(), p.claims.exp));
            }
        }
        let exp = now + self.cfg.session_ttl.as_secs().max(1);
        let claims = SessionClaims {
            sub: d.user.clone(),
            roles: u.roles,
            exp,
            iat: now,
            jti: session::new_jti()?,
            gen: u.gen,
            amr: Amr::Device,
            auth_at: now,
            dev: Some(device.to_owned()),
        };
        Ok((self.session_key.mint(&claims), exp))
    }

    /// `POST /api/device/confirm`: a step-up of `p`'s session with one of `p`'s devices.
    #[allow(
        clippy::too_many_arguments,
        reason = "one argument per part of the HTTP request; a struct for one call site would only rename them"
    )]
    pub(crate) fn confirm_device(
        &self,
        p: &Principal,
        device: &str,
        origin: &str,
        nonce: &[u8],
        request: &[u8],
        signature: &[u8],
        ip: ClientAddr,
    ) -> Result<(), Refused> {
        self.device_limited(device, ip)?;
        let now = wyrm_core::clock::now_s();
        let Ok(request32) = <[u8; 32]>::try_from(request) else {
            return Err(self.bare(device, Some(&p.name), ip, "bad_nonce"));
        };
        let ours = Purpose::Confirm {
            user: p.name.clone(),
            jti: p.claims.jti,
            request: request32,
        };
        if !p.claims.amr.is_person() {
            return Err(self.bare(device, Some(&p.name), ip, "bad_nonce"));
        }
        self.spend(nonce, &ours, now, device, Some(&p.name), ip)?;
        let d = match self.device(device) {
            Some(d) if d.user == p.name => d,
            _ => return Err(self.bare(device, Some(&p.name), ip, "unknown_device")),
        };
        let msg = confirm_message(&self.cfg.site, origin, &p.name, device, nonce, request);
        if !d.alg.verify(&d.public_key, &msg, signature) {
            return Err(self.bare(device, Some(&p.name), ip, "bad_signature"));
        }
        if !self.origin_allowed(origin) {
            return Err(self.foreign_origin(device, &p.name, ip));
        }
        if !self.cfg.devices.enabled {
            return Err(Refused::Code("devices_off"));
        }
        if !self.store().state().device_active(&d) {
            return Err(Refused::Code(if d.removed.is_some() {
                "device_removed"
            } else {
                "password_changed"
            }));
        }
        self.limiter.succeeded(&limit_key(device), ip);
        self.fresh.note(p.claims.jti, now, Proof::Key);
        self.audit(AuditEvent::StepUp {
            user: p.name.clone(),
            method: "device",
            request: wyrm_core::hex::encode(request),
        });
        Ok(())
    }

    /// How often a device of `user` must see a full sign-in: the policy's days, or for a
    /// company account its method's `reauth_days` (ADR 0060 §3.5).
    pub(crate) fn password_every_days(&self, user: Option<&crate::users::User>) -> u64 {
        user.and_then(|u| u.company.as_ref())
            .and_then(|c| self.sign_in_method(&c.source))
            .map_or(self.cfg.devices.password_every_days, |m| {
                u64::from(m.reauth_days())
            })
    }

    /// The session of `p` checked its password again (a company LDAP bind included).
    pub(crate) fn note_password(&self, p: &Principal) {
        self.fresh
            .note(p.claims.jti, wyrm_core::clock::now_s(), Proof::Password);
        self.audit(AuditEvent::StepUp {
            user: p.name.clone(),
            method: "password",
            request: String::new(),
        });
    }

    /// The session `jti` signed in again at the IdP (a step-up by OIDC, ADR 0060 §4).
    pub(crate) fn note_fresh(&self, jti: [u8; 16]) {
        self.fresh
            .note(jti, wyrm_core::clock::now_s(), Proof::Password);
    }

    /// The device records of `user`, as `GET /api/devices` shows them; `this` marks the
    /// caller's own device.
    pub fn devices_of(&self, user: &str, this: Option<&str>) -> Vec<Value> {
        let every = self
            .password_every_days(self.user(user).as_ref())
            .saturating_mul(86_400);
        let store = self.store();
        let db = store.state();
        db.devices
            .iter()
            .filter(|(_, d)| d.user == user)
            .map(|(id, d)| {
                let state = if d.removed.is_some() {
                    "removed"
                } else if db.device_active(d) {
                    "active"
                } else {
                    "signed_out"
                };
                let mut m = vec![
                    ("id", Value::from(id.as_str())),
                    ("name", Value::from(d.name.as_str())),
                    ("platform", Value::from(d.platform.name())),
                    ("alg", Value::from(d.alg.name())),
                    ("added", Value::UInt(d.added)),
                    ("last_used", Value::UInt(d.last_used)),
                    ("password_at", Value::UInt(d.password_at)),
                    ("password_due_at", Value::UInt(d.password_at + every)),
                    ("state", Value::from(state)),
                    ("this", Value::Bool(this == Some(id.as_str()))),
                ];
                if let Some((by, at)) = &d.removed {
                    m.push(("removed_by", Value::from(by.as_str())));
                    m.push(("removed_at", Value::UInt(*at)));
                }
                Value::Map(m.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
            })
            .collect()
    }

    /// Devices of `user` that can log in now.
    pub fn active_devices(&self, user: &str) -> usize {
        let store = self.store();
        let db = store.state();
        db.devices
            .values()
            .filter(|d| d.user == user && db.device_active(d))
            .count()
    }

    /// `DELETE /api/devices/{id}` by `by`: its owner (or anyone on a tombstone) forgets the
    /// record; an admin removing another user's device leaves a tombstone that names them.
    /// Either way the device's sessions end. `NotFound` for a device `by` may not see.
    pub(crate) fn remove_device(&self, by: &Principal, id: &str) -> Result<(), Refused> {
        let d = self.device(id).ok_or(Refused::NotFound)?;
        let own = d.user == by.name;
        if !own && !self.is_admin(by) {
            return Err(Refused::NotFound);
        }
        let op = if own || d.removed.is_some() {
            Op::ForgetDevice(id.to_owned())
        } else {
            Op::RemoveDevice {
                id: id.to_owned(),
                by: format!("user:{}", by.name),
                at: wyrm_core::clock::now_s(),
            }
        };
        self.store()
            .apply(op)
            .map_err(|e| Refused::Bad(e.to_string()))?;
        self.audit(AuditEvent::DeviceRemoved {
            user: d.user,
            device: id.to_owned(),
            by: format!("user:{}", by.name),
        });
        Ok(())
    }

    /// Sign out everywhere (`POST /api/me/sign-out`): every session of the user ends and
    /// every device is signed out.
    pub fn end_sessions(&self, user: &str) -> crate::Result<()> {
        self.store().apply(Op::EndSessions(user.to_owned()))?;
        Ok(())
    }

    /// A password login that names its device: the device saw the password now.
    pub(crate) fn password_seen(&self, user: &str, device: &str) -> crate::Result<()> {
        let mut store = self.store();
        let ok = store
            .state()
            .devices
            .get(device)
            .is_some_and(|d| d.user == user && d.removed.is_none());
        if ok {
            store.apply(Op::DevicePassword {
                id: device.to_owned(),
                at: wyrm_core::clock::now_s(),
            })?;
        }
        Ok(())
    }
}

fn limit_key(device: &str) -> String {
    format!("device:{device}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Issue #215.6: the origins a device may sign for follow the certificate served: after
    /// `reload_tls` a name of the new certificate is taken and a name only the old one had
    /// is refused.
    #[tokio::test(flavor = "multi_thread")]
    async fn origins_follow_a_reloaded_certificate() {
        let dir = std::env::temp_dir().join(format!("wyrm-gw-origins-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let pair = |names: &[&str]| {
            let ck = rcgen::generate_simple_self_signed(
                names.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>(),
            )
            .unwrap();
            (ck.cert.pem(), ck.signing_key.serialize_pem())
        };
        let (a_pem, a_key) = pair(&["localhost", "gw-a.example"]);
        let (b_pem, b_key) = pair(&["localhost", "gw-b.example"]);
        let (cert, key) = (dir.join("gw.crt"), dir.join("gw.key"));
        std::fs::write(&cert, &a_pem).unwrap();
        std::fs::write(&key, &a_key).unwrap();
        let mut cfg = crate::GatewayConfig::new(
            wyrm_link_sdk::harness::SITE,
            dir.join("state"),
            "127.0.0.1:0".parse().unwrap(),
        );
        cfg.tls = Some((cert, key));
        let gw = Gateway::open(cfg, b"k").unwrap();
        let session = zenoh::open(wyrm_link_sdk::harness::isolated_config())
            .await
            .unwrap();
        let (stop, rx) = tokio::sync::oneshot::channel::<()>();
        let server = tokio::spawn(gw.clone().serve(session, async {
            let _ = rx.await;
        }));
        let port = gw.local_addr().await.port();
        let origin = |host: &str| format!("https://{host}:{port}");
        assert!(gw.origin_allowed(&origin("gw-a.example")));
        assert!(!gw.origin_allowed(&origin("gw-b.example")));
        assert!(!gw.origin_allowed(&format!("http://gw-a.example:{port}")));

        gw.reload_tls(b_pem.into_bytes(), b_key.into_bytes())
            .unwrap();
        assert!(gw.origin_allowed(&origin("gw-b.example")));
        assert!(gw.origin_allowed(&origin("localhost")));
        assert!(
            !gw.origin_allowed(&origin("gw-a.example")),
            "a name only the old certificate had"
        );

        let _ = stop.send(());
        let _ = tokio::time::timeout(std::time::Duration::from_secs(10), server).await;
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// ADR 0050 decision 6, ADR 0060 (a company sign-in counts as the password): a sign-in
    /// that names a device moves `password_at` only for a device of the account that signed
    /// in. A device of another account, a removed device and an unknown id stay as they are,
    /// so nobody clears another person's `password_due` by naming their device.
    #[test]
    fn a_sign_in_counts_only_for_a_device_of_its_own_account() {
        let dir = std::env::temp_dir().join(format!("wyrm-gw-seen-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cfg = crate::GatewayConfig::new(
            wyrm_link_sdk::harness::SITE,
            dir.join("state"),
            "127.0.0.1:0".parse().unwrap(),
        );
        let gw = Gateway::open(cfg, b"k").unwrap();
        for name in ["olena", "ivan"] {
            // the record alone: nobody logs in with a password in this test
            gw.store()
                .apply(Op::AddUser {
                    name: name.into(),
                    hash: "h".into(),
                    roles: vec!["viewer".into()],
                })
                .unwrap();
        }
        let add = |id: &str, user: &str| {
            gw.store()
                .apply(Op::AddDevice {
                    id: id.into(),
                    user: user.into(),
                    name: "laptop".into(),
                    platform: Platform::Macos,
                    alg: KeyAlg::Es256,
                    public_key: vec![4; 65],
                    attestation: None,
                    at: 5,
                })
                .unwrap();
        };
        add("d-olena", "olena");
        add("d-gone", "olena");
        gw.store()
            .apply(Op::RemoveDevice {
                id: "d-gone".into(),
                by: "user:root".into(),
                at: 6,
            })
            .unwrap();
        let seen = |id: &str| gw.device(id).unwrap().password_at;

        // another account names the device: nothing moves
        gw.password_seen("ivan", "d-olena").unwrap();
        assert_eq!(seen("d-olena"), 5);
        // a removed device, and an id nobody has
        gw.password_seen("olena", "d-gone").unwrap();
        assert_eq!(seen("d-gone"), 5);
        gw.password_seen("olena", "d-none").unwrap();
        assert!(gw.device("d-none").is_none());
        // the account's own device
        gw.password_seen("olena", "d-olena").unwrap();
        assert!(seen("d-olena") > 5);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The parser before review S4, kept to compare.
    /// An origin as `(scheme, host, port)`, host in lower case, IPv6 without brackets.
    fn old_parse_origin(s: &str) -> Option<(String, String, u16)> {
        let (scheme, rest) = s.split_once("://")?;
        let scheme = scheme.to_ascii_lowercase();
        let default = match scheme.as_str() {
            "https" => 443,
            "http" => 80,
            _ => return None,
        };
        if rest.is_empty() || rest.contains(['/', '?', '#', '@']) {
            return None;
        }
        let (host, port) = if let Some(v6) = rest.strip_prefix('[') {
            let (h, after) = v6.split_once(']')?;
            let port = match after {
                "" => default,
                p => p.strip_prefix(':')?.parse().ok()?,
            };
            (h.to_owned(), port)
        } else {
            match rest.rsplit_once(':') {
                Some((h, p)) => (h.to_owned(), p.parse().ok()?),
                None => (rest.to_owned(), default),
            }
        };
        if host.is_empty() {
            return None;
        }
        Some((scheme, host.to_ascii_lowercase(), port))
    }

    /// Review S4: every origin the old parser took parses the same; what it refused stays
    /// refused.
    #[test]
    fn origins_parse_as_before() {
        for s in [
            "https://Broker.Example:8443",
            "https://broker.example",
            "http://[::1]:8080",
            "HTTP://127.0.0.1:8445",
            "http://localhost",
            "https://10.1.2.3:443",
            "https://[FE80::1]",
        ] {
            assert_eq!(parse_origin(s), old_parse_origin(s), "{s}");
        }
        for s in [
            "broker.example",
            "ftp://x",
            "https://x/path",
            "https://x/",
            "https://x?q",
            "https://x#f",
            "https://user@x",
            "https://:1",
            "https://x:port",
            "https://x:99999",
            "https://",
            "https://[::1",
        ] {
            assert_eq!(old_parse_origin(s), None, "old took {s}");
            assert_eq!(parse_origin(s), None, "{s}");
        }
        // refused now, taken before: port 0, a sign, a host that is no host
        for s in [
            "https://x:0",
            "https://x:+1",
            "https://a b",
            "https://[zz]",
            "https://x:",
        ] {
            assert_eq!(parse_origin(s), None, "{s}");
        }
    }

    #[test]
    fn origins_parse() {
        assert_eq!(
            parse_origin("https://Broker.Example:8443"),
            Some(("https".into(), "broker.example".into(), 8443))
        );
        assert_eq!(
            parse_origin("https://broker.example"),
            Some(("https".into(), "broker.example".into(), 443))
        );
        assert_eq!(
            parse_origin("http://[::1]:8080"),
            Some(("http".into(), "::1".into(), 8080))
        );
        for bad in [
            "broker.example",
            "ftp://x",
            "https://x/path",
            "https://user@x",
            "https://:1",
            "https://x:port",
        ] {
            assert_eq!(parse_origin(bad), None, "{bad}");
        }
        assert!(name_matches("*.plant.example", "gw.plant.example"));
        assert!(!name_matches("*.plant.example", "a.gw.plant.example"));
        assert!(!name_matches("*.plant.example", "plant.example"));
    }

    #[test]
    fn nonces_are_single_use_bound_and_expire() {
        let n = Nonces::new().unwrap();
        let login = |d: &str| Purpose::Login { device: d.into() };
        let (a, exp) = n.issue(&login("d1"), 100).unwrap();
        assert_eq!((a.len(), exp), (NONCE_LEN, 100 + CHALLENGE_TTL_S));
        assert!(!n.take_ok(&a, &login("d2"), 101), "another device");
        assert!(n.take_ok(&a, &login("d1"), 101));
        assert!(!n.take_ok(&a, &login("d1"), 101), "single use");
        let (old, _) = n.issue(&login("d1"), 100).unwrap();
        assert!(
            !n.take_ok(&old, &login("d1"), 100 + CHALLENGE_TTL_S),
            "expired"
        );
        // another gateway process (another key), a changed byte, a stretched expiry
        let (b, _) = n.issue(&login("d1"), 200).unwrap();
        assert!(!Nonces::new().unwrap().take_ok(&b, &login("d1"), 201));
        let mut t = b.clone();
        t[3] ^= 1;
        assert!(!n.take_ok(&t, &login("d1"), 201));
        let mut t = b.clone();
        t[16..24].copy_from_slice(&(200u64 + 10 * CHALLENGE_TTL_S).to_be_bytes());
        assert!(!n.take_ok(&t, &login("d1"), 201));
        assert!(!n.take_ok(&[0; 5], &login("d1"), 201), "not a nonce");
        // security review of PR 86, item 2: nonces asked by anyone for a device (one
        // address or many) never take the place of one a person holds
        let (mine, _) = n.issue(&login("victim"), 300).unwrap();
        for _ in 0..20_000 {
            n.issue(&login("victim"), 300).unwrap();
        }
        assert!(n.take_ok(&mine, &login("victim"), 301));
        // a session's nonce is the session's
        let reg = |jti: u8| Purpose::Register {
            user: "olena".into(),
            jti: [jti; 16],
        };
        let (r, _) = n.issue(&reg(1), 300).unwrap();
        assert!(!n.take_ok(&r, &reg(2), 301));
        assert!(!n.take_ok(
            &r,
            &Purpose::Confirm {
                user: "olena".into(),
                jti: [1; 16],
                request: [0; 32],
            },
            301
        ));
    }

    /// Security review of PR 86, L2 and L3: a full table of spent nonces is `busy` (the
    /// caller did nothing wrong), and a confirm nonce is good for the request it was made
    /// for only.
    #[test]
    fn a_full_spent_table_is_busy_and_confirms_are_bound_to_their_request() {
        let n = Nonces {
            max_spent: 1,
            ..Nonces::new().unwrap()
        };
        let login = || Purpose::Login {
            device: "d1".into(),
        };
        let (a, _) = n.issue(&login(), 100).unwrap();
        let (b, _) = n.issue(&login(), 100).unwrap();
        assert_eq!(n.take(&a, &login(), 101), Spend::Ok);
        assert_eq!(n.take(&b, &login(), 101), Spend::Busy);
        assert_eq!(n.take(&[0; 3], &login(), 101), Spend::Refused);
        let n = Nonces::new().unwrap();
        let confirm = |request: [u8; 32]| Purpose::Confirm {
            user: "root".into(),
            jti: [1; 16],
            request,
        };
        let (c, _) = n.issue(&confirm([7; 32]), 100).unwrap();
        assert_eq!(
            n.take(&c, &confirm([8; 32]), 101),
            Spend::Refused,
            "another request"
        );
        assert_eq!(n.take(&c, &confirm([7; 32]), 101), Spend::Ok);
    }

    #[test]
    fn device_ids_have_one_form() {
        assert!(valid_device_id("0123456789abcdef0123456789abcdef"));
        for bad in [
            "",
            "d1",
            "0123456789ABCDEF0123456789abcdef",
            &"a".repeat(33),
            &"a".repeat(65_000),
        ] {
            assert!(!valid_device_id(bad), "{bad:.40}");
        }
    }

    /// Security review of PR 86, item 3: the hash a step-up names (and the audit keeps)
    /// leaves secret fields out and is keyed.
    #[test]
    fn request_hashes_hold_no_secret() {
        let n = Nonces::new().unwrap();
        let req = |pw: &str| {
            map([
                ("method", Value::from("POST")),
                ("path", Value::from("/api/users/olena/password")),
                ("body", map([("password", Value::from(pw))])),
            ])
        };
        assert_eq!(
            n.request_hash(&req("first secret")),
            n.request_hash(&req("other one!"))
        );
        assert_ne!(
            n.request_hash(&req("x")),
            Nonces::new().unwrap().request_hash(&req("x")),
            "keyed per gateway"
        );
        let plain: [u8; 32] = wyrm_core::hex::sha256(wyrm_core::codec::to_vec(&req("x")).unwrap());
        assert_ne!(n.request_hash(&req("x")), plain);
        let deep = Value::Array(vec![map([("token", Value::from("t"))])]);
        assert_eq!(without_secrets(&deep), Value::Array(vec![map([])]));
    }

    #[test]
    fn messages_are_canonical_cbor_arrays() {
        // the vector Studio's encoder is checked against (docs/broker.md, device keys)
        let m = login_message("plant", "https://gw:8443", "olena", "d1", &[7; 4]);
        assert_eq!(
            wyrm_core::hex::encode(&m),
            "86737779726d2d6465766963652d6c6f67696e2f3165706c616e746f68747470733a2f2f67773a3834\
             3433656f6c656e616264314407070707"
        );
        assert_ne!(
            confirm_message("plant", "https://gw:8443", "olena", "d1", &[7; 4], &[1; 32]),
            m
        );
    }

    #[test]
    fn keys_normalize_and_verify() {
        use ring::signature::{EcdsaKeyPair, KeyPair, ECDSA_P256_SHA256_ASN1_SIGNING};
        let rng = wyrm_core::rand::secure_random();
        let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &rng).unwrap();
        let kp = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, pkcs8.as_ref(), &rng)
            .unwrap();
        let point = kp.public_key().as_ref().to_vec();
        assert_eq!(KeyAlg::Es256.normalize(&point).unwrap(), point);
        // the SPKI DER Android exports
        let mut spki = vec![
            0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06,
            0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00,
        ];
        spki.extend(&point);
        assert_eq!(KeyAlg::Es256.normalize(&spki).unwrap(), point);
        assert!(KeyAlg::Es256.normalize(&point[..64]).is_err());
        assert!(KeyAlg::Rs256.normalize(&[1, 2, 3]).is_err());
        let sig = kp.sign(&rng, b"hello").unwrap();
        assert!(KeyAlg::Es256.verify(&point, b"hello", sig.as_ref()));
        assert!(!KeyAlg::Es256.verify(&point, b"hellO", sig.as_ref()));
        assert!(!KeyAlg::Rs256.verify(&point, b"hello", sig.as_ref()));
    }

    #[test]
    fn fingerprints() {
        let fp = ca_fingerprint(b"der");
        assert_eq!(fp.len(), 32);
        assert_eq!(
            &fp,
            &wyrm_core::hex::encode(&wyrm_core::hex::sha256(b"der")[..16])
        );
        let g = grouped(&fp);
        assert_eq!(g.split(' ').count(), 8);
        assert!(g.split(' ').all(|p| p.len() == 4));
    }
}
