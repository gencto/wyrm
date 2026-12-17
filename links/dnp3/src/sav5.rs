//! DNP3 Secure Authentication version 5 (IEEE 1815-2012 clause 7, SAv5):
//! the g120 objects, the MACs, the key wrap and the two sides' state.
//!
//! * **Session keys** ([`Master::status_request`], [`Master::key_change`],
//!   [`Master::confirm`]): the master asks the key status of its user
//!   (AUTH_REQUEST g120v4), the outstation answers g120v5 with challenge
//!   data; the master makes a control and a monitoring direction key and
//!   sends them wrapped under the user's update key (AES key wrap, RFC
//!   3394) together with that g120v5 (g120v6); the outstation answers a
//!   g120v5 with status OK and a MAC of the whole g120v6 request under the
//!   new monitoring key. The keys are changed again every `change_after`
//!   or after `change_count` authentications, and after any refusal.
//! * **Challenge** ([`Master::reply`]): the outstation answers a critical
//!   request with AUTH_RESPONSE g120v1; the master answers AUTH_REQUEST
//!   g120v2 with the MAC (control key) of the challenge fragment followed
//!   by the critical request, both as sent; then the outstation runs the
//!   request and answers it.
//! * **Aggressive mode** ([`Master::aggressive`], optional): a critical
//!   request carries g120v3 (challenge sequence + 1) first and g120v9 last,
//!   the MAC of the last challenge followed by the request up to the MAC
//!   value (its object header included).
//! * **Errors**: g120v7 (an [`AuthError`] code) ends the request.
//!
//! Symmetric update keys only: the update key is given to both sides, it
//! is never sent (no g120v8, g120v10–v15, no authority). MAC algorithms:
//! HMAC-SHA-256 truncated to 16 (network) or 8 (serial) octets, and
//! HMAC-SHA-1 truncated to 10 or 8 for old devices; no AES-GMAC.
//!
//! The wire layouts and MAC inputs follow IEEE 1815-2012 §7 and A.45, as
//! opendnp3 2.x (`secauth`) implemented them.

use crate::app::{self, Control, Function, Iin};
use crate::objects::Qualifier;
use aes::cipher::consts::U16;
use aes::cipher::{BlockDecrypt, BlockEncrypt, BlockSizeUser, KeyInit};
use hmac::Mac as _;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use subtle::ConstantTimeEq;
use tokio::time::Instant;
use wyrm_link_sdk::Secret;
use zeroize::Zeroizing;

/// The object group of Secure Authentication.
pub const GROUP: u8 = 120;
/// The challenge reason of a critical request (g120v1).
const REASON_CRITICAL: u8 = 1;
/// The MAC algorithm field of a g120v5 that carries no MAC.
const NO_MAC: u8 = 0;
/// Challenge data sent (IEEE 1815: at least 4 octets).
const CHALLENGE_LEN: usize = 16;
/// Challenge data taken from the far side at most.
const MAX_CHALLENGE: usize = 64;
/// The object header of a g120 object behind a size prefix.
const FREE_HEADER: usize = 6;
/// An aggressive mode request's g120v3: header and object.
const AGGRESSIVE_LEN: usize = 4 + 6;
/// The initial value of RFC 3394.
const KW_IV: [u8; 8] = [0xA6; 8];

wyrm_core::wire_enum! {
    /// MAC algorithms (IEEE 1815-2012 A.45.1).
    pub enum MacAlgo {
        Sha1Trunc10 = 2 => "HMAC_SHA1_TRUNC_10",
        Sha256Trunc8 = 3 => "HMAC_SHA256_TRUNC_8",
        Sha256Trunc16 = 4 => "HMAC_SHA256_TRUNC_16",
        Sha1Trunc8 = 5 => "HMAC_SHA1_TRUNC_8",
    }
}

wyrm_core::wire_enum! {
    /// Key wrap algorithms of the update key (A.45.5).
    pub enum KeyWrapAlgo {
        Aes128 = 1 => "AES_128",
        Aes256 = 2 => "AES_256",
    }
}

wyrm_core::wire_enum! {
    /// Session key status (A.45.5).
    pub enum KeyStatus {
        Ok = 1 => "OK",
        NotInit = 2 => "NOT_INIT",
        CommFail = 3 => "COMM_FAIL",
        AuthFail = 4 => "AUTH_FAIL",
    }
}

wyrm_core::wire_enum! {
    /// Error codes of g120v7 (A.45.7).
    pub enum AuthError {
        AuthenticationFailed = 1 => "AUTHENTICATION_FAILED",
        AggressiveModeUnsupported = 4 => "AGGRESSIVE_MODE_UNSUPPORTED",
        MacNotSupported = 5 => "MAC_NOT_SUPPORTED",
        KeyWrapNotSupported = 6 => "KEY_WRAP_NOT_SUPPORTED",
        AuthorizationFailed = 7 => "AUTHORIZATION_FAILED",
        UpdateKeyMethodNotPermitted = 8 => "UPDATE_KEY_METHOD_NOT_PERMITTED",
        InvalidSignature = 9 => "INVALID_SIGNATURE",
        InvalidCertificationData = 10 => "INVALID_CERTIFICATION_DATA",
        UnknownUser = 11 => "UNKNOWN_USER",
        MaxSessionKeyStatusRequestsExceeded = 12 => "MAX_SESSION_KEY_STATUS_REQUESTS_EXCEEDED",
    }
}

/// Diagnostic counter: challenges answered (master) or sent (outstation).
pub const CHALLENGES: &str = "auth_challenges";
/// Diagnostic counter: session keys changed.
pub const KEY_CHANGES: &str = "auth_key_changes";
/// Diagnostic counter: aggressive mode requests sent or taken.
pub const AGGRESSIVE: &str = "auth_aggressive";
/// Diagnostic counter: authentications refused or failed.
pub const FAILURES: &str = "auth_failures";

/// Why authentication did not succeed. The text never holds a key or a MAC.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SaError {
    #[error("the outstation refused authentication: {0}")]
    Refused(String),
    #[error("the outstation's MAC is wrong (the update keys differ?)")]
    BadMac,
    #[error("the outstation did not take the session keys: status {0} (the update keys differ?)")]
    KeysRefused(String),
    #[error("the outstation asks for {0}, which is not allowed (allow_sha1)")]
    MacRefused(&'static str),
    #[error("the outstation asks for MAC algorithm {0}, which this link does not have")]
    MacUnknown(u8),
    #[error("the outstation's update key is {want}, the one set is {have}")]
    KeyWrap {
        want: &'static str,
        have: &'static str,
    },
    #[error("the outstation answered for user {got}, not user {want}")]
    User { got: u16, want: u16 },
    #[error("a g120 object that does not parse: {0}")]
    Malformed(&'static str),
    #[error("no session keys")]
    NoKeys,
    #[error("the update key is not set (16 or 32 octets as hex)")]
    NoUpdateKey,
    #[error("update_key: {0}")]
    BadUpdateKey(String),
    #[error("key wrap: {0}")]
    Wrap(&'static str),
    #[error("no randomness for the session keys")]
    NoRandomness,
    #[error("the outstation challenged a request, and Secure Authentication is off for it")]
    Off,
    #[error("the outstation challenged the challenge reply")]
    Twice,
    #[error("the outstation does not take AUTH_REQUEST ({0}): it has no Secure Authentication")]
    NotSupported(String),
}

/// The update key of a user: the text given (hex) and its octets.
#[derive(Clone)]
pub struct UpdateKey {
    text: Arc<Secret>,
    bytes: Arc<Secret>,
}

impl UpdateKey {
    /// `text`: 32 or 64 hex digits (spaces and `:` between them are
    /// skipped); empty: no key.
    pub fn parse(text: &str) -> Result<UpdateKey, SaError> {
        let digits: Zeroizing<String> = Zeroizing::new(
            text.chars()
                .filter(|c| !c.is_whitespace() && *c != ':')
                .collect(),
        );
        let bytes = if digits.is_empty() {
            Vec::new()
        } else {
            let bytes = wyrm_core::hex::decode(&digits)
                .ok_or_else(|| SaError::BadUpdateKey("not hex".to_owned()))?;
            if !matches!(bytes.len(), 16 | 32) {
                return Err(SaError::BadUpdateKey(format!(
                    "{} octets; AES-128 takes 16, AES-256 32",
                    bytes.len()
                )));
            }
            bytes
        };
        Ok(UpdateKey {
            text: Arc::new(Secret::new(text.as_bytes().to_vec())),
            bytes: Arc::new(Secret::new(bytes)),
        })
    }

    /// The text as given, for the stored params.
    pub fn text(&self) -> String {
        String::from_utf8_lossy(self.text.expose()).into_owned()
    }

    pub fn is_empty(&self) -> bool {
        self.bytes.expose().is_empty()
    }

    fn bytes(&self) -> &[u8] {
        self.bytes.expose()
    }

    /// The key wrap algorithm of this key.
    pub fn algo(&self) -> Option<KeyWrapAlgo> {
        match self.bytes().len() {
            16 => Some(KeyWrapAlgo::Aes128),
            32 => Some(KeyWrapAlgo::Aes256),
            _ => None,
        }
    }
}

impl PartialEq for UpdateKey {
    fn eq(&self, other: &Self) -> bool {
        self.bytes().ct_eq(other.bytes()).into() && self.text.expose() == other.text.expose()
    }
}

impl std::fmt::Debug for UpdateKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("***")
    }
}

/// Control and monitoring direction session keys.
#[derive(Clone)]
struct Keys {
    control: Zeroizing<Vec<u8>>,
    monitor: Zeroizing<Vec<u8>>,
}

impl MacAlgo {
    /// Octets of the MAC.
    pub fn size(self) -> usize {
        match self {
            MacAlgo::Sha1Trunc10 => 10,
            MacAlgo::Sha256Trunc8 | MacAlgo::Sha1Trunc8 => 8,
            MacAlgo::Sha256Trunc16 => 16,
        }
    }

    pub fn is_sha1(self) -> bool {
        matches!(self, MacAlgo::Sha1Trunc10 | MacAlgo::Sha1Trunc8)
    }

    /// The MAC of `parts` (one after the other) under `key`, truncated.
    pub fn mac(self, key: &[u8], parts: &[&[u8]]) -> Vec<u8> {
        let full: Vec<u8> = if self.is_sha1() {
            let mut m = hmac_sha1(key);
            for p in parts {
                m.update(p);
            }
            m.finalize().into_bytes().to_vec()
        } else {
            let mut m = wyrm_core::mac::hmac_sha256(key);
            for p in parts {
                m.update(p);
            }
            m.finalize().into_bytes().to_vec()
        };
        full.into_iter().take(self.size()).collect()
    }

    /// `mac` is the MAC of `parts` under `key` (compared in constant time).
    fn verify(self, key: &[u8], parts: &[&[u8]], mac: &[u8]) -> bool {
        let want = self.mac(key, parts);
        want.len() == mac.len() && bool::from(want.ct_eq(mac))
    }
}

type HmacSha1 = hmac::Hmac<sha1::Sha1>;

/// HMAC-SHA-1 under `key` of any length, without a fallible call (as
/// `wyrm_core::mac::hmac_sha256`: the key brought to one block).
fn hmac_sha1(key: &[u8]) -> HmacSha1 {
    use sha1::Digest as _;
    let mut block = hmac::digest::Key::<HmacSha1>::default();
    let long;
    let key = if key.len() > block.len() {
        long = sha1::Sha1::digest(key);
        long.as_slice()
    } else {
        key
    };
    for (b, k) in block.iter_mut().zip(key) {
        *b = *k;
    }
    <HmacSha1 as KeyInit>::new(&block)
}

/// RFC 3394 AES key wrap of `data` (a multiple of 8 octets, at least 16)
/// under `kek` (16 or 32 octets).
pub fn key_wrap(kek: &[u8], data: &[u8]) -> Result<Vec<u8>, SaError> {
    match kek.len() {
        16 => aes::Aes128::new_from_slice(kek)
            .map_err(|_e| SaError::Wrap("key length"))
            .and_then(|c| wrap_with(&c, data)),
        32 => aes::Aes256::new_from_slice(kek)
            .map_err(|_e| SaError::Wrap("key length"))
            .and_then(|c| wrap_with(&c, data)),
        _ => Err(SaError::Wrap("the key is neither 16 nor 32 octets")),
    }
}

/// RFC 3394 AES key unwrap; the integrity check refuses a wrong key.
pub fn key_unwrap(kek: &[u8], data: &[u8]) -> Result<Zeroizing<Vec<u8>>, SaError> {
    match kek.len() {
        16 => aes::Aes128::new_from_slice(kek)
            .map_err(|_e| SaError::Wrap("key length"))
            .and_then(|c| unwrap_with(&c, data)),
        32 => aes::Aes256::new_from_slice(kek)
            .map_err(|_e| SaError::Wrap("key length"))
            .and_then(|c| unwrap_with(&c, data)),
        _ => Err(SaError::Wrap("the key is neither 16 nor 32 octets")),
    }
}

fn half(b: &[u8]) -> [u8; 8] {
    let mut out = [0u8; 8];
    for (o, x) in out.iter_mut().zip(b) {
        *o = *x;
    }
    out
}

fn wrap_with<C: BlockEncrypt + BlockSizeUser<BlockSize = U16>>(
    c: &C,
    data: &[u8],
) -> Result<Vec<u8>, SaError> {
    if data.len() < 16 || !data.len().is_multiple_of(8) {
        return Err(SaError::Wrap(
            "data is not a multiple of 8 octets of 16 or more",
        ));
    }
    let mut r: Vec<[u8; 8]> = data.as_chunks::<8>().0.to_vec();
    let mut a = KW_IV;
    let mut t = 0u64;
    for _ in 0..6 {
        for ri in &mut r {
            t += 1;
            let mut block = aes::Block::default();
            block[..8].copy_from_slice(&a);
            block[8..].copy_from_slice(ri);
            c.encrypt_block(&mut block);
            a = half(&block[..8]);
            for (x, y) in a.iter_mut().zip(t.to_be_bytes()) {
                *x ^= y;
            }
            *ri = half(&block[8..]);
        }
    }
    let mut out = Vec::with_capacity(data.len() + 8);
    out.extend_from_slice(&a);
    for ri in &r {
        out.extend_from_slice(ri);
    }
    Ok(out)
}

fn unwrap_with<C: BlockDecrypt + BlockSizeUser<BlockSize = U16>>(
    c: &C,
    data: &[u8],
) -> Result<Zeroizing<Vec<u8>>, SaError> {
    if data.len() < 24 || !data.len().is_multiple_of(8) {
        return Err(SaError::Wrap(
            "wrapped data is not a multiple of 8 octets of 24 or more",
        ));
    }
    let mut blocks = data.as_chunks::<8>().0.iter().copied();
    let mut a = blocks.next().unwrap_or_default();
    let mut r: Zeroizing<Vec<[u8; 8]>> = Zeroizing::new(blocks.collect());
    let n = u64::try_from(r.len()).map_err(|_e| SaError::Wrap("too long"))?;
    let mut t = 6 * n;
    for _ in 0..6 {
        for ri in r.iter_mut().rev() {
            for (x, y) in a.iter_mut().zip(t.to_be_bytes()) {
                *x ^= y;
            }
            let mut block = aes::Block::default();
            block[..8].copy_from_slice(&a);
            block[8..].copy_from_slice(ri);
            c.decrypt_block(&mut block);
            a = half(&block[..8]);
            *ri = half(&block[8..]);
            t -= 1;
        }
    }
    if !bool::from(a.ct_eq(&KW_IV)) {
        return Err(SaError::Wrap("integrity check failed (another key)"));
    }
    let mut out = Zeroizing::new(Vec::with_capacity(r.len() * 8));
    for ri in r.iter() {
        out.extend_from_slice(ri);
    }
    Ok(out)
}

/// A reader of little-endian fields.
struct Cursor<'a>(&'a [u8]);

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(head)
    }

    fn u8(&mut self) -> Option<u8> {
        self.take(1)?.first().copied()
    }

    fn u16(&mut self) -> Option<u16> {
        let b = self.take(2)?;
        Some(u16::from_le_bytes([*b.first()?, *b.get(1)?]))
    }

    fn u32(&mut self) -> Option<u32> {
        let b: [u8; 4] = self.take(4)?.try_into().ok()?;
        Some(u32::from_le_bytes(b))
    }

    fn u48(&mut self) -> Option<u64> {
        let b = self.take(6)?;
        let mut x = [0u8; 8];
        for (o, i) in x.iter_mut().zip(b) {
            *o = *i;
        }
        Some(u64::from_le_bytes(x))
    }

    fn rest(&mut self) -> &'a [u8] {
        std::mem::take(&mut self.0)
    }
}

/// The first g120 object of a fragment's objects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Obj<'a> {
    /// g120v1.
    Challenge {
        csq: u32,
        user: u16,
        mac: Result<MacAlgo, u8>,
        reason: u8,
        data: &'a [u8],
    },
    /// g120v2.
    Reply { csq: u32, user: u16, mac: &'a [u8] },
    /// g120v3.
    Aggressive { csq: u32, user: u16 },
    /// g120v4.
    StatusRequest { user: u16 },
    /// g120v5; `raw`: the object without its MAC value.
    Status {
        ksq: u32,
        user: u16,
        wrap: Result<KeyWrapAlgo, u8>,
        status: Result<KeyStatus, u8>,
        mac_algo: u8,
        challenge: &'a [u8],
        mac: &'a [u8],
        raw: &'a [u8],
    },
    /// g120v6.
    KeyChange {
        ksq: u32,
        user: u16,
        wrapped: &'a [u8],
    },
    /// g120v7.
    Error {
        csq: u32,
        user: u16,
        assoc: u16,
        code: Result<AuthError, u8>,
        time_ms: u64,
    },
}

/// Read the first object of `objects` if it is a g120 one.
pub fn first(objects: &[u8]) -> Result<Obj<'_>, SaError> {
    let mut c = Cursor(objects);
    let bad = SaError::Malformed;
    let (Some(group), Some(var), Some(q)) = (c.u8(), c.u8(), c.u8()) else {
        return Err(bad("no object header"));
    };
    if group != GROUP {
        return Err(bad("not group 120"));
    }
    let body = if q == Qualifier::FreeFormat.code() {
        if c.u8() != Some(1) {
            return Err(bad("free format count is not 1"));
        }
        let len = c.u16().ok_or(bad("short"))?;
        c.take(usize::from(len)).ok_or(bad("short"))?
    } else if q == Qualifier::Count8.code() {
        if c.u8() != Some(1) {
            return Err(bad("count is not 1"));
        }
        let len = match var {
            3 => 6,
            4 => 2,
            _ => return Err(bad("fixed-size qualifier on a variable object")),
        };
        c.take(len).ok_or(bad("short"))?
    } else {
        return Err(bad("qualifier"));
    };
    let mut b = Cursor(body);
    let short = || bad("short object");
    Ok(match var {
        1 => Obj::Challenge {
            csq: b.u32().ok_or_else(short)?,
            user: b.u16().ok_or_else(short)?,
            mac: MacAlgo::try_from(b.u8().ok_or_else(short)?),
            reason: b.u8().ok_or_else(short)?,
            data: b.rest(),
        },
        2 => Obj::Reply {
            csq: b.u32().ok_or_else(short)?,
            user: b.u16().ok_or_else(short)?,
            mac: b.rest(),
        },
        3 => Obj::Aggressive {
            csq: b.u32().ok_or_else(short)?,
            user: b.u16().ok_or_else(short)?,
        },
        4 => Obj::StatusRequest {
            user: b.u16().ok_or_else(short)?,
        },
        5 => {
            let ksq = b.u32().ok_or_else(short)?;
            let user = b.u16().ok_or_else(short)?;
            let wrap = KeyWrapAlgo::try_from(b.u8().ok_or_else(short)?);
            let status = KeyStatus::try_from(b.u8().ok_or_else(short)?);
            let mac_algo = b.u8().ok_or_else(short)?;
            let len = b.u16().ok_or_else(short)?;
            let challenge = b.take(usize::from(len)).ok_or_else(short)?;
            let mac = b.rest();
            let raw = body.get(..body.len() - mac.len()).ok_or_else(short)?;
            Obj::Status {
                ksq,
                user,
                wrap,
                status,
                mac_algo,
                challenge,
                mac,
                raw,
            }
        }
        6 => Obj::KeyChange {
            ksq: b.u32().ok_or_else(short)?,
            user: b.u16().ok_or_else(short)?,
            wrapped: b.rest(),
        },
        7 => Obj::Error {
            csq: b.u32().ok_or_else(short)?,
            user: b.u16().ok_or_else(short)?,
            assoc: b.u16().ok_or_else(short)?,
            code: AuthError::try_from(b.u8().ok_or_else(short)?),
            time_ms: b.u48().ok_or_else(short)?,
        },
        _ => return Err(bad("variation")),
    })
}

/// Append g120v`var` with `body` behind a size prefix.
fn free(out: &mut Vec<u8>, var: u8, body: &[u8]) {
    let len = u16::try_from(body.len()).unwrap_or(u16::MAX);
    out.extend_from_slice(&[GROUP, var, Qualifier::FreeFormat.code(), 1]);
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(body.get(..usize::from(len)).unwrap_or(body));
}

/// The name of an error code (`ERROR_<n>` for one this link does not know).
fn error_name(code: Result<AuthError, u8>) -> String {
    match code {
        Ok(c) => c.name().to_owned(),
        Err(n) => format!("ERROR_{n}"),
    }
}

/// A g120v7 as a refusal.
fn refusal(objects: &[u8]) -> Option<SaError> {
    match first(objects) {
        Ok(Obj::Error { code, .. }) => Some(SaError::Refused(error_name(code))),
        _ => None,
    }
}

/// The functions an outstation challenges (IEEE 1815-2012 Table 7-1, the
/// mandatory critical ones this link knows). READ, CONFIRM and
/// DELAY_MEASURE are not.
pub fn critical(f: Function) -> bool {
    !matches!(
        f,
        Function::Confirm
            | Function::Read
            | Function::DelayMeasure
            | Function::AuthRequest
            | Function::AuthRequestNoAck
            | Function::Response
            | Function::UnsolicitedResponse
            | Function::AuthResponse
    )
}

fn random(n: usize) -> Result<Zeroizing<Vec<u8>>, SaError> {
    let mut b = Zeroizing::new(vec![0u8; n]);
    wyrm_core::rand::fill(&mut b).map_err(|_e| SaError::NoRandomness)?;
    Ok(b)
}

/// A master's settings of one outstation.
#[derive(Debug, Clone, PartialEq)]
pub struct MasterCfg {
    pub user: u16,
    pub key: UpdateKey,
    /// HMAC-SHA-1 is taken when the outstation asks for it.
    pub allow_sha1: bool,
    pub change_after: Duration,
    pub change_count: u32,
    pub aggressive: bool,
}

/// The last challenge a master answered: aggressive mode goes on from it.
struct Challenge {
    apdu: Vec<u8>,
    csq: u32,
    algo: MacAlgo,
}

/// A master's authentication state with one outstation in one session.
pub struct Master {
    cfg: Arc<MasterCfg>,
    keys: Option<Keys>,
    keys_at: Instant,
    count: u32,
    /// Keys sent and not yet confirmed.
    sent: Option<Keys>,
    challenge: Option<Challenge>,
}

impl Master {
    pub fn new(cfg: Arc<MasterCfg>) -> Self {
        Master {
            cfg,
            keys: None,
            keys_at: Instant::now(),
            count: 0,
            sent: None,
            challenge: None,
        }
    }

    pub fn cfg(&self) -> &Arc<MasterCfg> {
        &self.cfg
    }

    /// No keys yet, or they are due for a change before request `f`. An
    /// OPERATE goes out with the keys of its SELECT: the outstation takes it
    /// only with the next application sequence, which a key change between
    /// the two would use.
    pub fn needs_keys(&self, at: Instant, f: Function) -> bool {
        let due =
            at >= self.keys_at + self.cfg.change_after || self.count >= self.cfg.change_count;
        self.keys.is_none() || (due && f != Function::Operate)
    }

    /// The keys go: the next request changes them first.
    pub fn drop_keys(&mut self) {
        self.keys = None;
        self.sent = None;
        self.challenge = None;
    }

    fn algo(&self, code: Result<MacAlgo, u8>) -> Result<MacAlgo, SaError> {
        let algo = code.map_err(SaError::MacUnknown)?;
        if algo.is_sha1() && !self.cfg.allow_sha1 {
            return Err(SaError::MacRefused(algo.name()));
        }
        Ok(algo)
    }

    /// The objects of a key status request (g120v4).
    pub fn status_request(&self) -> Vec<u8> {
        let mut out = vec![GROUP, 4, Qualifier::Count8.code(), 1];
        out.extend_from_slice(&self.cfg.user.to_le_bytes());
        out
    }

    /// From the outstation's key status (the objects of its answer to
    /// [`Master::status_request`]): the objects of the key change (g120v6)
    /// with new session keys.
    pub fn key_change(&mut self, objects: &[u8]) -> Result<Vec<u8>, SaError> {
        if let Some(e) = refusal(objects) {
            return Err(e);
        }
        let Obj::Status {
            ksq,
            user,
            wrap,
            challenge,
            raw,
            ..
        } = first(objects)?
        else {
            return Err(SaError::Malformed("no key status"));
        };
        if user != self.cfg.user {
            return Err(SaError::User {
                got: user,
                want: self.cfg.user,
            });
        }
        if challenge.len() < 4 || challenge.len() > MAX_CHALLENGE {
            return Err(SaError::Malformed("challenge data length"));
        }
        let have = self.cfg.key.algo().ok_or(SaError::NoUpdateKey)?;
        let want = wrap.map_err(|_e| SaError::Malformed("key wrap algorithm"))?;
        if want != have {
            return Err(SaError::KeyWrap {
                want: want.name(),
                have: have.name(),
            });
        }
        let len = match have {
            KeyWrapAlgo::Aes128 => 16,
            KeyWrapAlgo::Aes256 => 32,
        };
        let keys = Keys {
            control: random(len)?,
            monitor: random(len)?,
        };
        // length · control key · monitoring key · the key status as sent,
        // padded with zeros to a multiple of 8
        let mut data = Zeroizing::new(Vec::with_capacity(2 + 2 * len + raw.len() + 8));
        let key_len = u16::try_from(len).unwrap_or(32);
        data.extend_from_slice(&key_len.to_le_bytes());
        data.extend_from_slice(&keys.control);
        data.extend_from_slice(&keys.monitor);
        data.extend_from_slice(raw);
        while !data.len().is_multiple_of(8) {
            data.push(0);
        }
        let wrapped = key_wrap(self.cfg.key.bytes(), &data)?;
        let mut body = Vec::with_capacity(6 + wrapped.len());
        body.extend_from_slice(&ksq.to_le_bytes());
        body.extend_from_slice(&self.cfg.user.to_le_bytes());
        body.extend_from_slice(&wrapped);
        let mut out = Vec::with_capacity(body.len() + FREE_HEADER);
        free(&mut out, 6, &body);
        self.sent = Some(keys);
        Ok(out)
    }

    /// The outstation's answer to the key change (`sent`: the key change
    /// request as sent): the keys are taken when its MAC is right.
    pub fn confirm(&mut self, sent: &[u8], objects: &[u8], at: Instant) -> Result<(), SaError> {
        if let Some(e) = refusal(objects) {
            self.sent = None;
            return Err(e);
        }
        let Obj::Status {
            user,
            status,
            mac_algo,
            mac,
            ..
        } = first(objects)?
        else {
            return Err(SaError::Malformed("no key status"));
        };
        let keys = self.sent.take().ok_or(SaError::NoKeys)?;
        if user != self.cfg.user {
            return Err(SaError::User {
                got: user,
                want: self.cfg.user,
            });
        }
        match status {
            Ok(KeyStatus::Ok) => {}
            Ok(s) => return Err(SaError::KeysRefused(s.name().to_owned())),
            Err(n) => return Err(SaError::KeysRefused(format!("STATUS_{n}"))),
        }
        let algo = self.algo(MacAlgo::try_from(mac_algo))?;
        if !algo.verify(&keys.monitor, &[sent], mac) {
            return Err(SaError::BadMac);
        }
        self.keys = Some(keys);
        self.keys_at = at;
        self.count = 0;
        self.challenge = None;
        Ok(())
    }

    /// The challenge reply (g120v2 objects) to `challenge` (the whole
    /// AUTH_RESPONSE fragment, objects `objects`) of `request` (the whole
    /// request fragment as sent).
    pub fn reply(
        &mut self,
        challenge: &[u8],
        objects: &[u8],
        request: &[u8],
    ) -> Result<Vec<u8>, SaError> {
        let Obj::Challenge { csq, mac, data, .. } = first(objects)? else {
            return Err(SaError::Malformed("no challenge"));
        };
        if data.len() < 4 || data.len() > MAX_CHALLENGE {
            return Err(SaError::Malformed("challenge data length"));
        }
        let algo = self.algo(mac)?;
        let keys = self.keys.as_ref().ok_or(SaError::NoKeys)?;
        let value = algo.mac(&keys.control, &[challenge, request]);
        self.count = self.count.saturating_add(1);
        self.challenge = Some(Challenge {
            apdu: challenge.to_vec(),
            csq,
            algo,
        });
        let mut body = Vec::with_capacity(6 + value.len());
        body.extend_from_slice(&csq.to_le_bytes());
        body.extend_from_slice(&self.cfg.user.to_le_bytes());
        body.extend_from_slice(&value);
        let mut out = Vec::with_capacity(body.len() + FREE_HEADER);
        free(&mut out, 2, &body);
        Ok(out)
    }

    /// The whole request fragment in aggressive mode, when it is on, the
    /// function is critical and a challenge was answered with these keys.
    pub fn aggressive(&mut self, seq: u8, f: Function, objects: &[u8]) -> Option<Vec<u8>> {
        if !self.cfg.aggressive || !critical(f) {
            return None;
        }
        let keys = self.keys.as_ref()?;
        let last = self.challenge.as_mut()?;
        let csq = last.csq.wrapping_add(1);
        let mac_len = last.algo.size();
        let mut apdu = Vec::with_capacity(objects.len() + 2 + AGGRESSIVE_LEN + FREE_HEADER + 16);
        app::write_request(&mut apdu, seq, f, &[]);
        apdu.extend_from_slice(&[GROUP, 3, Qualifier::Count8.code(), 1]);
        apdu.extend_from_slice(&csq.to_le_bytes());
        apdu.extend_from_slice(&self.cfg.user.to_le_bytes());
        apdu.extend_from_slice(objects);
        let len = u16::try_from(mac_len).unwrap_or(16);
        apdu.extend_from_slice(&[GROUP, 9, Qualifier::FreeFormat.code(), 1]);
        apdu.extend_from_slice(&len.to_le_bytes());
        let value = last.algo.mac(&keys.control, &[&last.apdu, &apdu]);
        apdu.extend_from_slice(&value);
        last.csq = csq;
        self.count = self.count.saturating_add(1);
        Some(apdu)
    }

    /// The refusal a g120v7 in `objects` says, if it is one.
    pub fn refused(objects: &[u8]) -> Option<SaError> {
        refusal(objects)
    }
}

/// An outstation's settings.
#[derive(Debug, Clone, PartialEq)]
pub struct OutstationCfg {
    pub user: u16,
    pub key: UpdateKey,
    pub mac: MacAlgo,
    /// The master changes keys this often; they expire after twice.
    pub change_after: Duration,
    pub change_count: u32,
    pub aggressive: bool,
    /// How long a challenge waits for its reply.
    pub reply_wait: Duration,
}

/// Counters an outstation's sessions share.
#[derive(Debug, Default)]
pub struct Stats {
    pub challenges: AtomicU64,
    pub key_changes: AtomicU64,
    pub aggressive: AtomicU64,
    pub failures: AtomicU64,
}

impl Stats {
    fn add(c: &AtomicU64) {
        c.fetch_add(1, Ordering::Relaxed);
    }

    /// Each counter's increase since the last take, by its diagnostic name.
    pub fn take(&self) -> [(&'static str, u64); 4] {
        [
            (CHALLENGES, self.challenges.swap(0, Ordering::Relaxed)),
            (KEY_CHANGES, self.key_changes.swap(0, Ordering::Relaxed)),
            (AGGRESSIVE, self.aggressive.swap(0, Ordering::Relaxed)),
            (FAILURES, self.failures.swap(0, Ordering::Relaxed)),
        ]
    }
}

/// What an outstation does with a request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Run this request (authenticated, or not critical).
    Forward(Vec<u8>),
    /// Send this AUTH_RESPONSE (a challenge, a key status, an error).
    Reply(Vec<u8>),
    /// Nothing (an authentication message out of place).
    Drop,
}

/// A challenge sent and the request it holds.
struct Waiting {
    challenge: Vec<u8>,
    request: Vec<u8>,
    at: Instant,
}

/// An outstation's authentication state with one master in one session.
pub struct Outstation {
    cfg: Arc<OutstationCfg>,
    stats: Arc<Stats>,
    keys: Option<Keys>,
    keys_at: Instant,
    count: u32,
    status: KeyStatus,
    ksq: u32,
    /// The last key status sent, without its MAC.
    last_status: Option<Vec<u8>>,
    csq: u32,
    waiting: Option<Waiting>,
    /// The last challenge sent with these keys: aggressive mode's base.
    last_challenge: Option<Vec<u8>>,
}

impl Outstation {
    pub fn new(cfg: Arc<OutstationCfg>, stats: Arc<Stats>) -> Self {
        Outstation {
            cfg,
            stats,
            keys: None,
            keys_at: Instant::now(),
            count: 0,
            status: KeyStatus::NotInit,
            ksq: 0,
            last_status: None,
            csq: 0,
            waiting: None,
            last_challenge: None,
        }
    }

    /// What to do with `apdu`, a request fragment from the master.
    pub fn on_request(&mut self, apdu: &[u8], at: Instant) -> Step {
        let Ok(req) = app::parse_request(apdu) else {
            return Step::Drop;
        };
        if self.keys.is_some()
            && (at >= self.keys_at + self.cfg.change_after * 2
                || self.count >= self.cfg.change_count.saturating_mul(2))
        {
            self.keys = None;
            self.status = KeyStatus::NotInit;
            self.last_challenge = None;
        }
        let seq = req.control.seq;
        match req.function {
            Ok(Function::AuthRequest) => self.auth_request(seq, apdu, req.objects, at),
            Ok(Function::AuthRequestNoAck) => Step::Drop,
            Ok(Function::Confirm) | Err(_) => Step::Forward(apdu.to_vec()),
            Ok(f) if !critical(f) => {
                self.waiting = None;
                Step::Forward(apdu.to_vec())
            }
            Ok(_) => {
                self.waiting = None;
                if let Ok(Obj::Aggressive { csq, user }) = first(req.objects) {
                    return self.aggressive(seq, apdu, csq, user);
                }
                self.challenge(seq, apdu, at)
            }
        }
    }

    fn response(seq: u8, objects: &[u8]) -> Vec<u8> {
        app::response(
            Control::single(seq),
            Function::AuthResponse,
            Iin::NONE,
            objects,
        )
    }

    fn error(&self, seq: u8, csq: u32, code: AuthError) -> Step {
        Stats::add(&self.stats.failures);
        let mut body = Vec::with_capacity(15);
        body.extend_from_slice(&csq.to_le_bytes());
        body.extend_from_slice(&self.cfg.user.to_le_bytes());
        body.extend_from_slice(&0u16.to_le_bytes());
        body.push(code.code());
        let ms = wyrm_core::clock::now_ms().to_le_bytes();
        body.extend_from_slice(ms.get(..6).unwrap_or(&[0; 6]));
        let mut objects = Vec::with_capacity(body.len() + FREE_HEADER);
        free(&mut objects, 7, &body);
        Step::Reply(Self::response(seq, &objects))
    }

    fn challenge(&mut self, seq: u8, apdu: &[u8], at: Instant) -> Step {
        let Ok(data) = random(CHALLENGE_LEN) else {
            return Step::Drop;
        };
        self.csq = self.csq.wrapping_add(1);
        let mut body = Vec::with_capacity(8 + data.len());
        body.extend_from_slice(&self.csq.to_le_bytes());
        body.extend_from_slice(&self.cfg.user.to_le_bytes());
        body.push(self.cfg.mac.code());
        body.push(REASON_CRITICAL);
        body.extend_from_slice(&data);
        let mut objects = Vec::with_capacity(body.len() + FREE_HEADER);
        free(&mut objects, 1, &body);
        let challenge = Self::response(seq, &objects);
        Stats::add(&self.stats.challenges);
        self.waiting = Some(Waiting {
            challenge: challenge.clone(),
            request: apdu.to_vec(),
            at,
        });
        Step::Reply(challenge)
    }

    fn auth_request(&mut self, seq: u8, apdu: &[u8], objects: &[u8], at: Instant) -> Step {
        match first(objects) {
            Ok(Obj::StatusRequest { user }) => {
                self.waiting = None;
                if user != self.cfg.user {
                    return self.error(seq, 0, AuthError::UnknownUser);
                }
                self.key_status(seq, self.status, None)
            }
            Ok(Obj::KeyChange { ksq, user, wrapped }) => {
                self.waiting = None;
                self.key_change(seq, apdu, ksq, user, wrapped, at)
            }
            Ok(Obj::Reply { csq, user, mac }) => self.reply(seq, csq, user, mac, at),
            _ => Step::Drop,
        }
    }

    /// A key status (g120v5) with new challenge data and, after a key
    /// change, the MAC of the key change under the monitoring key.
    fn key_status(&mut self, seq: u8, status: KeyStatus, mac_of: Option<(&[u8], &[u8])>) -> Step {
        let Some(wrap) = self.cfg.key.algo() else {
            return self.error(seq, 0, AuthError::UnknownUser);
        };
        let Ok(data) = random(CHALLENGE_LEN) else {
            return Step::Drop;
        };
        self.ksq = self.ksq.wrapping_add(1);
        let mut body = Vec::with_capacity(11 + data.len() + 16);
        body.extend_from_slice(&self.ksq.to_le_bytes());
        body.extend_from_slice(&self.cfg.user.to_le_bytes());
        body.push(wrap.code());
        body.push(status.code());
        body.push(if mac_of.is_some() {
            self.cfg.mac.code()
        } else {
            NO_MAC
        });
        let len = u16::try_from(data.len()).unwrap_or(16);
        body.extend_from_slice(&len.to_le_bytes());
        body.extend_from_slice(&data);
        self.last_status = Some(body.clone());
        if let Some((key, sent)) = mac_of {
            body.extend_from_slice(&self.cfg.mac.mac(key, &[sent]));
        }
        let mut objects = Vec::with_capacity(body.len() + FREE_HEADER);
        free(&mut objects, 5, &body);
        Step::Reply(Self::response(seq, &objects))
    }

    fn key_change(
        &mut self,
        seq: u8,
        apdu: &[u8],
        ksq: u32,
        user: u16,
        wrapped: &[u8],
        at: Instant,
    ) -> Step {
        let Some(last) = self.last_status.take() else {
            return self.error(seq, ksq, AuthError::AuthenticationFailed);
        };
        if user != self.cfg.user {
            return self.error(seq, ksq, AuthError::UnknownUser);
        }
        let fail = |me: &mut Self| {
            me.keys = None;
            me.status = KeyStatus::AuthFail;
            me.last_challenge = None;
            me.error(seq, ksq, AuthError::AuthenticationFailed)
        };
        if ksq != self.ksq {
            return fail(self);
        }
        let Ok(data) = key_unwrap(self.cfg.key.bytes(), wrapped) else {
            return fail(self);
        };
        let mut c = Cursor(&data);
        let Some(len) = c.u16().map(usize::from).filter(|n| (16..=32).contains(n)) else {
            return fail(self);
        };
        let (Some(control), Some(monitor)) = (c.take(len), c.take(len)) else {
            return fail(self);
        };
        let status = c.rest();
        let same = status
            .get(..last.len())
            .is_some_and(|s| bool::from(s.ct_eq(&last)));
        if !same {
            return fail(self);
        }
        let keys = Keys {
            control: Zeroizing::new(control.to_vec()),
            monitor: Zeroizing::new(monitor.to_vec()),
        };
        let monitor = keys.monitor.clone();
        self.keys = Some(keys);
        self.keys_at = at;
        self.count = 0;
        self.status = KeyStatus::Ok;
        self.last_challenge = None;
        Stats::add(&self.stats.key_changes);
        self.key_status(seq, KeyStatus::Ok, Some((&monitor, apdu)))
    }

    fn reply(&mut self, seq: u8, csq: u32, user: u16, mac: &[u8], at: Instant) -> Step {
        let Some(w) = self.waiting.take() else {
            // no challenge waits: a reply replayed or too late
            Stats::add(&self.stats.failures);
            return Step::Drop;
        };
        if at > w.at + self.cfg.reply_wait {
            Stats::add(&self.stats.failures);
            return Step::Drop;
        }
        let Some(keys) = &self.keys else {
            return self.error(seq, csq, AuthError::AuthenticationFailed);
        };
        if csq != self.csq || user != self.cfg.user {
            return self.error(seq, csq, AuthError::AuthenticationFailed);
        }
        if !self
            .cfg
            .mac
            .verify(&keys.control, &[&w.challenge, &w.request], mac)
        {
            return self.error(seq, csq, AuthError::AuthenticationFailed);
        }
        self.count = self.count.saturating_add(1);
        self.last_challenge = Some(w.challenge);
        Step::Forward(w.request)
    }

    fn aggressive(&mut self, seq: u8, apdu: &[u8], csq: u32, user: u16) -> Step {
        if !self.cfg.aggressive {
            return self.error(seq, csq, AuthError::AggressiveModeUnsupported);
        }
        let (Some(keys), Some(last)) = (&self.keys, &self.last_challenge) else {
            return self.error(seq, csq, AuthError::AuthenticationFailed);
        };
        // a sequence already used (a replay) or out of order is refused
        if csq != self.csq.wrapping_add(1) || user != self.cfg.user {
            return self.error(seq, csq, AuthError::AuthenticationFailed);
        }
        let mac_len = self.cfg.mac.size();
        let Some(signed_len) = apdu.len().checked_sub(mac_len) else {
            return self.error(seq, csq, AuthError::AuthenticationFailed);
        };
        let (Some(signed), Some(mac)) = (apdu.get(..signed_len), apdu.get(signed_len..)) else {
            return self.error(seq, csq, AuthError::AuthenticationFailed);
        };
        let len = u16::try_from(mac_len).unwrap_or(16).to_le_bytes();
        let trailer = [GROUP, 9, Qualifier::FreeFormat.code(), 1, len[0], len[1]];
        let objects_end = signed_len.saturating_sub(FREE_HEADER);
        let body_start = 2 + AGGRESSIVE_LEN;
        if objects_end < body_start || signed.get(objects_end..) != Some(&trailer[..]) {
            return self.error(seq, csq, AuthError::AuthenticationFailed);
        }
        if !self.cfg.mac.verify(&keys.control, &[last, signed], mac) {
            return self.error(seq, csq, AuthError::AuthenticationFailed);
        }
        self.csq = csq;
        self.count = self.count.saturating_add(1);
        Stats::add(&self.stats.aggressive);
        let mut plain = Vec::with_capacity(objects_end - body_start + 2);
        plain.extend_from_slice(apdu.get(..2).unwrap_or_default());
        plain.extend_from_slice(apdu.get(body_start..objects_end).unwrap_or_default());
        Step::Forward(plain)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn h(s: &str) -> Vec<u8> {
        wyrm_core::hex::decode(&s.replace(' ', "")).unwrap()
    }

    /// RFC 3394 §4.1, §4.3, §4.6.
    #[test]
    fn rfc_3394_vectors() {
        let cases = [
            (
                "000102030405060708090A0B0C0D0E0F",
                "00112233445566778899AABBCCDDEEFF",
                "1FA68B0A8112B447AEF34BD8FB5A7B829D3E862371D2CFE5",
            ),
            (
                "000102030405060708090A0B0C0D0E0F101112131415161718191A1B1C1D1E1F",
                "00112233445566778899AABBCCDDEEFF",
                "64E8C3F9CE0F5BA263E9777905818A2A93C8191E7D6E8AE7",
            ),
            (
                "000102030405060708090A0B0C0D0E0F101112131415161718191A1B1C1D1E1F",
                "00112233445566778899AABBCCDDEEFF000102030405060708090A0B0C0D0E0F",
                "28C9F404C4B810F4CBCCB35CFB87F8263F5786E2D80ED326CBC7F0E71A99F43BFB988B9B7A02DD21",
            ),
        ];
        for (kek, data, wrapped) in cases {
            let (kek, data, wrapped) = (h(kek), h(data), h(wrapped));
            assert_eq!(key_wrap(&kek, &data).unwrap(), wrapped);
            assert_eq!(*key_unwrap(&kek, &wrapped).unwrap(), data);
        }
        // another key fails the integrity check
        let mut other = h("000102030405060708090A0B0C0D0E0F");
        other[0] ^= 1;
        let wrapped = h("1FA68B0A8112B447AEF34BD8FB5A7B829D3E862371D2CFE5");
        assert!(key_unwrap(&other, &wrapped).is_err());
        assert!(key_wrap(&other, &[0; 12]).is_err());
    }

    /// RFC 4231 cases 1, 2 (HMAC-SHA-256) and RFC 2202 cases 1, 2
    /// (HMAC-SHA-1), truncated as SAv5 does.
    #[test]
    fn hmac_vectors() {
        let k = [0x0b; 20];
        let sha256 = h("b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7");
        assert_eq!(
            MacAlgo::Sha256Trunc16.mac(&k, &[b"Hi ", b"There"]),
            sha256[..16]
        );
        assert_eq!(MacAlgo::Sha256Trunc8.mac(&k, &[b"Hi There"]), sha256[..8]);
        let sha256 = h("5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843");
        assert_eq!(
            MacAlgo::Sha256Trunc16.mac(b"Jefe", &[b"what do ya want for nothing?"]),
            sha256[..16]
        );
        let sha1 = h("b617318655057264e28bc0b6fb378c8ef146be00");
        assert_eq!(MacAlgo::Sha1Trunc10.mac(&k, &[b"Hi There"]), sha1[..10]);
        let sha1 = h("effcdf6ae5eb2fa2d27416d5f184df9c259a7c79");
        assert_eq!(
            MacAlgo::Sha1Trunc8.mac(b"Jefe", &[b"what do ya want", b" for nothing?"]),
            sha1[..8]
        );
    }

    fn key() -> UpdateKey {
        UpdateKey::parse("00112233445566778899AABBCCDDEEFF 00112233445566778899AABBCCDDEEFF")
            .unwrap()
    }

    fn master(aggressive: bool) -> Master {
        Master::new(Arc::new(MasterCfg {
            user: 1,
            key: key(),
            allow_sha1: false,
            change_after: Duration::from_secs(900),
            change_count: 1000,
            aggressive,
        }))
    }

    fn outstation(aggressive: bool) -> Outstation {
        Outstation::new(
            Arc::new(OutstationCfg {
                user: 1,
                key: key(),
                mac: MacAlgo::Sha256Trunc16,
                change_after: Duration::from_secs(900),
                change_count: 1000,
                aggressive,
                reply_wait: Duration::from_secs(5),
            }),
            Arc::new(Stats::default()),
        )
    }

    fn reply_of(step: Step) -> Vec<u8> {
        match step {
            Step::Reply(r) => r,
            other => panic!("not a reply: {other:?}"),
        }
    }

    /// The master's key change as the outstation sees it.
    fn keyed(m: &mut Master, o: &mut Outstation) {
        let at = Instant::now();
        let req = app::request(1, Function::AuthRequest, &m.status_request());
        let status = reply_of(o.on_request(&req, at));
        let change = m.key_change(&status[4..]).unwrap();
        let req = app::request(2, Function::AuthRequest, &change);
        let ok = reply_of(o.on_request(&req, at));
        m.confirm(&req, &ok[4..], at).unwrap();
        assert!(!m.needs_keys(at, Function::Read));
    }

    #[test]
    fn key_change_challenge_and_aggressive_mode() {
        let mut m = master(true);
        let mut o = outstation(true);
        assert!(m.needs_keys(Instant::now(), Function::Operate));
        keyed(&mut m, &mut o);
        // a read is not challenged
        let read = app::request(3, Function::Read, &[60, 1, 6]);
        assert_eq!(o.on_request(&read, Instant::now()), Step::Forward(read));
        // a direct operate is
        let op = app::request(
            4,
            Function::DirectOperate,
            &[12, 1, 0x17, 1, 0, 3, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        );
        let challenge = reply_of(o.on_request(&op, Instant::now()));
        assert_eq!(challenge[1], Function::AuthResponse.code());
        assert_eq!(challenge[0] & 0x0F, 4, "the request's sequence");
        let reply = m.reply(&challenge, &challenge[4..], &op).unwrap();
        let req = app::request(4, Function::AuthRequest, &reply);
        assert_eq!(
            o.on_request(&req, Instant::now()),
            Step::Forward(op.clone())
        );
        // the same reply again: no challenge waits, nothing runs
        assert_eq!(o.on_request(&req, Instant::now()), Step::Drop);
        // aggressive mode from the challenge just answered
        let objects = &op[2..];
        let aggr = m.aggressive(5, Function::DirectOperate, objects).unwrap();
        let mut plain = app::request(5, Function::DirectOperate, objects);
        assert_eq!(
            o.on_request(&aggr, Instant::now()),
            Step::Forward(plain.clone())
        );
        // replayed: its sequence is used, refused with an error
        let refused = reply_of(o.on_request(&aggr, Instant::now()));
        assert_eq!(
            Master::refused(&refused[4..]),
            Some(SaError::Refused("AUTHENTICATION_FAILED".into()))
        );
        // the next one goes on
        let aggr = m.aggressive(6, Function::DirectOperate, objects).unwrap();
        plain[0] = Control::single(6).byte();
        assert_eq!(o.on_request(&aggr, Instant::now()), Step::Forward(plain));
        // a read is never aggressive
        assert!(m.aggressive(7, Function::Read, &[]).is_none());
    }

    #[test]
    fn another_update_key_is_refused() {
        let mut m = master(false);
        let mut o = outstation(false);
        o.cfg = Arc::new(OutstationCfg {
            key: UpdateKey::parse(&"11".repeat(32)).unwrap(),
            ..(*o.cfg).clone()
        });
        let at = Instant::now();
        let req = app::request(1, Function::AuthRequest, &m.status_request());
        let status = reply_of(o.on_request(&req, at));
        let change = m.key_change(&status[4..]).unwrap();
        let req = app::request(2, Function::AuthRequest, &change);
        let answer = reply_of(o.on_request(&req, at));
        assert_eq!(
            m.confirm(&req, &answer[4..], at),
            Err(SaError::Refused("AUTHENTICATION_FAILED".into()))
        );
        assert!(m.needs_keys(at, Function::Select));
        // the outstation now says AUTH_FAIL
        let req = app::request(3, Function::AuthRequest, &m.status_request());
        let status = reply_of(o.on_request(&req, at));
        assert!(matches!(
            first(&status[4..]),
            Ok(Obj::Status {
                status: Ok(KeyStatus::AuthFail),
                ..
            })
        ));
    }

    #[test]
    fn a_reply_with_a_wrong_mac_or_a_stale_challenge_is_refused() {
        let mut m = master(false);
        let mut o = outstation(false);
        keyed(&mut m, &mut o);
        let op = app::request(4, Function::Write, &[80, 1, 0, 7, 7, 0]);
        let first_challenge = reply_of(o.on_request(&op, Instant::now()));
        // another request comes: the challenge is gone
        let op2 = app::request(5, Function::Write, &[80, 1, 0, 7, 7, 0]);
        let second = reply_of(o.on_request(&op2, Instant::now()));
        // a reply to the first (stale) challenge is refused
        let stale = m
            .reply(&first_challenge, &first_challenge[4..], &op)
            .unwrap();
        let req = app::request(5, Function::AuthRequest, &stale);
        let refused = reply_of(o.on_request(&req, Instant::now()));
        assert!(Master::refused(&refused[4..]).is_some());
        // a MAC of another request is refused too
        let third = reply_of(o.on_request(&op2, Instant::now()));
        let wrong = m.reply(&third, &third[4..], &op).unwrap();
        let req = app::request(5, Function::AuthRequest, &wrong);
        assert!(matches!(o.on_request(&req, Instant::now()), Step::Reply(_)));
        drop(second);
    }

    #[test]
    fn sha1_only_when_allowed() {
        let mut m = master(false);
        let mut o = outstation(false);
        o.cfg = Arc::new(OutstationCfg {
            mac: MacAlgo::Sha1Trunc10,
            ..(*o.cfg).clone()
        });
        let at = Instant::now();
        let req = app::request(1, Function::AuthRequest, &m.status_request());
        let status = reply_of(o.on_request(&req, at));
        let change = m.key_change(&status[4..]).unwrap();
        let req = app::request(2, Function::AuthRequest, &change);
        let ok = reply_of(o.on_request(&req, at));
        assert_eq!(
            m.confirm(&req, &ok[4..], at),
            Err(SaError::MacRefused("HMAC_SHA1_TRUNC_10"))
        );
    }

    #[test]
    fn update_keys_parse() {
        assert!(UpdateKey::parse("").unwrap().is_empty());
        assert_eq!(
            UpdateKey::parse(&"ab".repeat(16)).unwrap().algo(),
            Some(KeyWrapAlgo::Aes128)
        );
        assert!(UpdateKey::parse("abcd").is_err());
        assert!(UpdateKey::parse(&"zz".repeat(16)).is_err());
        assert_eq!(format!("{:?}", key()), "***");
    }
}
