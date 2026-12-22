//! ACSE of DLMS/COSEM (IEC 62056-5-3 / Green Book 9.4.2): the AARQ a
//! client opens an association with, the AARE that answers it, and the
//! release (RLRQ/RLRE). Logical name referencing only; authentication none,
//! low (LLS, a password) or high with GMAC (HLS mechanism 5, security
//! suite 0: [`crate::cipher`]), whose association is ciphered.
//!
//! The server side (AARQ decode, AARE encode) serves the simulator.

use crate::axdr::put_len;
use crate::cipher::{Keys, Protection, SystemTitle};
use crate::obis::Obis;
use std::fmt;
use std::sync::Arc;
use thiserror::Error;
use wyrm_core::secret::Secret;

/// `application-context-name` LN referencing, no ciphering
/// (2.16.756.5.8.1.1).
pub const CONTEXT_LN: [u8; 7] = [0x60, 0x85, 0x74, 0x05, 0x08, 0x01, 0x01];
/// `application-context-name` LN referencing with ciphering
/// (2.16.756.5.8.1.3).
pub const CONTEXT_LN_CIPHERED: [u8; 7] = [0x60, 0x85, 0x74, 0x05, 0x08, 0x01, 0x03];
/// `mechanism-name` of low level security (2.16.756.5.8.2.1).
pub const MECHANISM_LLS: [u8; 7] = [0x60, 0x85, 0x74, 0x05, 0x08, 0x02, 0x01];
/// `mechanism-name` of high level security with GMAC (2.16.756.5.8.2.5).
pub const MECHANISM_HLS_GMAC: [u8; 7] = [0x60, 0x85, 0x74, 0x05, 0x08, 0x02, 0x05];

wyrm_core::wire_enum! {
    /// The authentication mechanism of an AARQ (the last arc of its
    /// name, 2.16.756.5.8.2.x).
    pub enum Mechanism {
        Lls = 1 => "lls",
        HlsGmac = 5 => "hls-gmac",
    }
}

impl Mechanism {
    fn of_name(name: &[u8]) -> Option<Mechanism> {
        match name {
            [0x60, 0x85, 0x74, 0x05, 0x08, 0x02, arc] => Mechanism::try_from(*arc).ok(),
            _ => None,
        }
    }
}

/// The conformance block of an association (Green Book 9.4.6.1): 24 bits,
/// counted from the first (bit 0 = `0x80_0000`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Conformance(pub u32);

impl Conformance {
    /// The link's proposal: priority management, attribute 0 with get,
    /// block transfer with get, set and action, multiple references, get,
    /// set, selective access, event notification, action (`00 7E 1F`, the
    /// usual client proposal).
    pub const PROPOSED: Conformance = Conformance(0x00_7E_1F);
    pub const BLOCK_GET: Conformance = Conformance::bit(11);
    pub const BLOCK_SET: Conformance = Conformance::bit(12);
    pub const BLOCK_ACTION: Conformance = Conformance::bit(13);
    pub const MULTIPLE_REFERENCES: Conformance = Conformance::bit(14);
    pub const SELECTIVE_ACCESS: Conformance = Conformance::bit(21);

    /// Bit `n` of the block (0 = the first).
    pub const fn bit(n: u32) -> Conformance {
        Conformance(1 << (23 - n))
    }

    /// Whether every bit of `c` is set.
    pub const fn has(self, c: Conformance) -> bool {
        self.0 & c.0 == c.0
    }

    /// The bits set in both.
    pub const fn and(self, c: Conformance) -> Conformance {
        Conformance(self.0 & c.0)
    }

    /// The bits of `self` without those of `c`.
    pub const fn without(self, c: Conformance) -> Conformance {
        Conformance(self.0 & !c.0)
    }

    fn octets(self) -> [u8; 3] {
        let [_, c1, c2, c3] = self.0.to_be_bytes();
        [c1, c2, c3]
    }

    fn of_octets(c1: u8, c2: u8, c3: u8) -> Conformance {
        Conformance(u32::from_be_bytes([0, c1, c2, c3]))
    }
}

/// The conformance the link proposes ([`Conformance::PROPOSED`]).
pub const PROPOSED: Conformance = Conformance::PROPOSED;

/// The release request and response (reason normal) of an association
/// without ciphering.
pub const RLRQ: [u8; 5] = [0x62, 0x03, 0x80, 0x01, 0x00];
pub const RLRE: [u8; 5] = [0x63, 0x03, 0x80, 0x01, 0x00];
/// The tag of an AARE.
pub const AARE_TAG: u8 = 0x61;
/// The tags of the release request and response.
pub const RLRQ_TAG: u8 = 0x62;
pub const RLRE_TAG: u8 = 0x63;

/// A release APDU with reason normal and, for a ciphered association,
/// the glo-initiate APDU `initiate` as its user information.
fn release_apdu(tag: u8, initiate: Option<&[u8]>) -> Vec<u8> {
    let mut body = vec![0x80, 0x01, 0x00];
    if let Some(initiate) = initiate {
        let mut user = Vec::new();
        tlv(0x04, initiate, &mut user);
        tlv(0xBE, &user, &mut body);
    }
    let mut out = Vec::new();
    tlv(tag, &body, &mut out);
    out
}

/// The RLRQ (reason normal). The one of a ciphered association carries
/// the glo-initiateRequest `initiate` as its user information, ciphered
/// as the AARQ's was (the protected release); `None` is [`RLRQ`].
pub fn rlrq(initiate: Option<&[u8]>) -> Vec<u8> {
    release_apdu(RLRQ_TAG, initiate)
}

/// The RLRE (reason normal), with the glo-initiateResponse `initiate` on
/// a ciphered association (the simulator's side); `None` is [`RLRE`].
pub fn rlre(initiate: Option<&[u8]>) -> Vec<u8> {
    release_apdu(RLRE_TAG, initiate)
}

/// What a release APDU (RLRQ or RLRE) carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    /// The reason (0: normal), when it is there.
    pub reason: Option<u8>,
    /// The user information: a glo-initiate APDU on a ciphered
    /// association.
    pub user_info: Option<Vec<u8>>,
}

/// Read a release APDU of tag `want`.
fn read_release(apdu: &[u8], want: u8) -> Result<Release, AcseError> {
    let (tag, body, _) = read_tlv(apdu)?;
    if tag != want {
        return Err(AcseError::NotRelease(tag));
    }
    let mut out = Release {
        reason: None,
        user_info: None,
    };
    for (tag, value) in tlvs(body)? {
        match (tag, value) {
            (0x80, [reason]) => out.reason = Some(*reason),
            (0xBE, value) => {
                let (_, user, _) = read_tlv(value)?;
                out.user_info = Some(user.to_vec());
            }
            _ => {}
        }
    }
    Ok(out)
}

/// Read an RLRE.
pub fn read_rlre(apdu: &[u8]) -> Result<Release, AcseError> {
    read_release(apdu, RLRE_TAG)
}

/// Read an RLRQ (the simulator's side).
pub fn read_rlrq(apdu: &[u8]) -> Result<Release, AcseError> {
    read_release(apdu, RLRQ_TAG)
}

wyrm_core::wire_enum! {
    /// `Association-result` of an AARE.
    pub enum AssociationResult {
        Accepted = 0 => "accepted",
        RejectedPermanent = 1 => "rejected-permanent",
        RejectedTransient = 2 => "rejected-transient",
    }
}

wyrm_core::wire_enum! {
    /// `acse-service-user` diagnostics of a refused association.
    pub enum UserDiagnostic {
        Null = 0 => "null",
        NoReasonGiven = 1 => "no-reason-given",
        ContextNotSupported = 2 => "application-context-name-not-supported",
        CallingApTitle = 3 => "calling-AP-title-not-recognized",
        CallingApInvocation = 4 => "calling-AP-invocation-identifier-not-recognized",
        CallingAeQualifier = 5 => "calling-AE-qualifier-not-recognized",
        CallingAeInvocation = 6 => "calling-AE-invocation-identifier-not-recognized",
        CalledApTitle = 7 => "called-AP-title-not-recognized",
        CalledApInvocation = 8 => "called-AP-invocation-identifier-not-recognized",
        CalledAeQualifier = 9 => "called-AE-qualifier-not-recognized",
        CalledAeInvocation = 10 => "called-AE-invocation-identifier-not-recognized",
        MechanismNotRecognised = 11 => "authentication-mechanism-name-not-recognised",
        MechanismRequired = 12 => "authentication-mechanism-name-required",
        AuthenticationFailure = 13 => "authentication-failure",
        AuthenticationRequired = 14 => "authentication-required",
    }
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum AcseError {
    #[error("malformed {0}")]
    Malformed(&'static str),
    #[error("not an AARE (tag {0:#04x})")]
    NotAare(u8),
    #[error("not a release (tag {0:#04x})")]
    NotRelease(u8),
}

/// Where the client's invocation counter of an HLS association starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Counter {
    /// Read from this object (class 1, attribute 2: the last counter the
    /// meter took from the client) through the public client, plus one.
    Read(Obis),
    /// Kept by the link: no counter of the meter is read. It starts from
    /// the wall clock ([`crate::cipher::kept_counter`]) and never below a
    /// counter this process has used, so a new stream or a restart does
    /// not use a counter (an IV) again.
    Kept,
}

/// The security of an HLS GMAC association: the client's keys, its system
/// title, what is protected, and where its invocation counter starts.
#[derive(Debug, Clone, PartialEq)]
pub struct Hls {
    pub keys: Keys,
    pub title: SystemTitle,
    pub protection: Protection,
    pub counter: Counter,
}

impl Hls {
    /// The next invocation counter of the client, given once ([`crate::counters`]).
    pub fn take_counter(&self) -> Result<u32, crate::cipher::CipherError> {
        crate::counters::take(&self.keys.counters(&self.title), 0)
    }
}

/// The authentication of an association. The password and the keys are
/// shared, not copied, by every request that opens an association with
/// them.
#[derive(Debug, Clone)]
pub enum Auth {
    None,
    /// LLS with this password.
    Low(Arc<Secret>),
    /// HLS mechanism 5 (GMAC), the association ciphered.
    HlsGmac(Arc<Hls>),
}

impl Auth {
    /// LLS with the password of these bytes.
    pub fn low(password: impl Into<Vec<u8>>) -> Auth {
        Auth::Low(Arc::new(Secret::new(password)))
    }
}

impl PartialEq for Auth {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Auth::None, Auth::None) => true,
            (Auth::Low(a), Auth::Low(b)) => a.expose() == b.expose(),
            (Auth::HlsGmac(a), Auth::HlsGmac(b)) => a == b,
            _ => false,
        }
    }
}

/// Encode a TLV with a definite length.
fn tlv(tag: u8, value: &[u8], out: &mut Vec<u8>) {
    out.push(tag);
    put_len(out, value.len());
    out.extend_from_slice(value);
}

/// The xDLMS InitiateRequest (A-XDR): no dedicated key, response allowed,
/// no quality of service, version 6, conformance, max receive PDU.
pub fn initiate_request(conformance: Conformance, max_pdu: u16) -> Vec<u8> {
    let [c1, c2, c3] = conformance.octets();
    let [m0, m1] = max_pdu.to_be_bytes();
    vec![
        0x01, 0x00, 0x00, 0x00, 0x06, 0x5F, 0x1F, 0x04, 0x00, c1, c2, c3, m0, m1,
    ]
}

/// The conformance and max receive PDU of an InitiateRequest (the
/// simulator's side).
pub fn parse_initiate_request(req: &[u8]) -> Option<(Conformance, u16)> {
    match req {
        [0x01, 0x00, 0x00, 0x00, _v, 0x5F, 0x1F, 0x04, _, c1, c2, c3, m0, m1] => Some((
            Conformance::of_octets(*c1, *c2, *c3),
            u16::from_be_bytes([*m0, *m1]),
        )),
        _ => None,
    }
}

/// The xDLMS InitiateResponse: version 6, conformance, max PDU, VAA name
/// 7 (LN).
pub fn initiate_response(conformance: Conformance, max_pdu: u16) -> Vec<u8> {
    let [c1, c2, c3] = conformance.octets();
    let [m0, m1] = max_pdu.to_be_bytes();
    vec![
        0x08, 0x00, 0x06, 0x5F, 0x1F, 0x04, 0x00, c1, c2, c3, m0, m1, 0x00, 0x07,
    ]
}

/// An AARQ (LN referencing) without ciphering: authentication none or low.
/// An HLS association is opened with [`aarq_hls`] (an `Auth::HlsGmac`
/// here asks for none).
pub fn aarq(auth: &Auth, conformance: Conformance, max_pdu: u16) -> Vec<u8> {
    let mut body = Vec::new();
    tlv(
        0xA1,
        &[[0x06, 0x07].as_slice(), &CONTEXT_LN].concat(),
        &mut body,
    );
    if let Auth::Low(password) = auth {
        // sender-acse-requirements: authentication (bit string, 1 bit)
        tlv(0x8A, &[0x07, 0x80], &mut body);
        tlv(0x8B, &MECHANISM_LLS, &mut body);
        let mut value = Vec::new();
        tlv(0x80, password.expose(), &mut value);
        tlv(0xAC, &value, &mut body);
    }
    let mut user = Vec::new();
    tlv(0x04, &initiate_request(conformance, max_pdu), &mut user);
    tlv(0xBE, &user, &mut body);
    let mut out = Vec::new();
    tlv(0x60, &body, &mut out);
    out
}

/// An AARQ of HLS GMAC: LN referencing with ciphering, the client's
/// system title (calling-AP-title), the challenge CtoS and the
/// glo-initiateRequest `initiate` as the user information.
pub fn aarq_hls(title: &SystemTitle, challenge: &[u8], initiate: &[u8]) -> Vec<u8> {
    let mut body = Vec::new();
    tlv(
        0xA1,
        &[[0x06, 0x07].as_slice(), &CONTEXT_LN_CIPHERED].concat(),
        &mut body,
    );
    let mut ap_title = Vec::new();
    tlv(0x04, title, &mut ap_title);
    tlv(0xA6, &ap_title, &mut body);
    tlv(0x8A, &[0x07, 0x80], &mut body);
    tlv(0x8B, &MECHANISM_HLS_GMAC, &mut body);
    let mut value = Vec::new();
    tlv(0x80, challenge, &mut value);
    tlv(0xAC, &value, &mut body);
    let mut user = Vec::new();
    tlv(0x04, initiate, &mut user);
    tlv(0xBE, &user, &mut body);
    let mut out = Vec::new();
    tlv(0x60, &body, &mut out);
    out
}

/// What an AARE says.
#[derive(Debug, Clone, PartialEq)]
pub enum Aare {
    Accepted {
        conformance: Conformance,
        /// The longest APDU the server takes.
        max_pdu: u16,
    },
    /// Refused, with the reason.
    Rejected(Rejection),
}

/// The diagnostic of a refused association.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Diagnostic {
    /// `acse-service-user` (the raw code of one the link does not know).
    User(Result<UserDiagnostic, u8>),
    /// `acse-service-provider` (2: no common ACSE version).
    Provider(u8),
    /// None the link can read.
    None,
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Diagnostic::User(Ok(d)) => f.write_str(d.name()),
            Diagnostic::User(Err(c)) => write!(f, "user diagnostic {c}"),
            Diagnostic::Provider(2) => f.write_str("no-common-acse-version"),
            Diagnostic::Provider(c) => write!(f, "provider diagnostic {c}"),
            Diagnostic::None => f.write_str("no diagnostic"),
        }
    }
}

/// Why a server refused an association: the AARE's result and
/// diagnostic, and the `(kind, code)` of a ConfirmedServiceError in its
/// user information (an InitiateResponse that refuses the xDLMS context
/// of an association the ACSE accepted).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rejection {
    pub result: Result<AssociationResult, u8>,
    pub diagnostic: Diagnostic,
    pub service_error: Option<(u8, u8)>,
}

impl Rejection {
    /// The meter refused the credentials (a wrong or missing password, a
    /// mechanism it does not take).
    pub fn authentication(&self) -> bool {
        matches!(
            self.diagnostic,
            Diagnostic::User(Ok(UserDiagnostic::AuthenticationFailure
                | UserDiagnostic::AuthenticationRequired
                | UserDiagnostic::MechanismRequired
                | UserDiagnostic::MechanismNotRecognised))
        )
    }
}

impl fmt::Display for Rejection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let kind = match self.result {
            Ok(AssociationResult::Accepted) => {
                f.write_str("association refused: ")?;
                return match self.service_error {
                    Some((kind, code)) => write!(f, "service error {kind}/{code}"),
                    None => f.write_str("service error"),
                };
            }
            Ok(AssociationResult::RejectedPermanent) => "permanent",
            Ok(AssociationResult::RejectedTransient) | Err(_) => "transient",
        };
        write!(f, "association refused ({kind}): {}", self.diagnostic)?;
        if let Some((kind, code)) = self.service_error {
            write!(f, ", service error {kind}/{code}")?;
        }
        Ok(())
    }
}

/// One TLV: `(tag, value, rest)`.
fn read_tlv(b: &[u8]) -> Result<(u8, &[u8], &[u8]), AcseError> {
    let mut r = crate::axdr::Reader::new(b);
    let tag = r.u8().map_err(|_e| AcseError::Malformed("tag"))?;
    let len = r.length().map_err(|_e| AcseError::Malformed("length"))?;
    let value = r.take(len).map_err(|_e| AcseError::Malformed("length"))?;
    Ok((tag, value, r.rest()))
}

/// The TLVs of a constructed value.
fn tlvs(mut b: &[u8]) -> Result<Vec<(u8, &[u8])>, AcseError> {
    let mut out = Vec::new();
    while !b.is_empty() {
        let (tag, value, rest) = read_tlv(b)?;
        out.push((tag, value));
        b = rest;
    }
    Ok(out)
}

/// The integer of `02 01 <n>` (in a result or a diagnostic).
fn small_int(b: &[u8]) -> Option<u8> {
    match b {
        [0x02, 0x01, n] => Some(*n),
        _ => None,
    }
}

/// The fields of an AARE, before its user information is read (that of
/// a ciphered association is a glo-initiateResponse).
#[derive(Debug, Clone, PartialEq)]
pub struct AareFields {
    result: Option<u8>,
    pub diagnostic: Diagnostic,
    /// The server's system title (responding-AP-title).
    pub title: Option<SystemTitle>,
    /// The server's challenge StoC (responding-authentication-value).
    pub challenge: Option<Vec<u8>>,
    /// The InitiateResponse, its glo form, or a ConfirmedServiceError.
    pub user_info: Option<Vec<u8>>,
}

impl AareFields {
    /// Whether the AARE accepts the association.
    pub fn accepted(&self) -> bool {
        self.result == Some(AssociationResult::Accepted.code())
    }
}

/// Read the fields of an AARE.
pub fn read_aare(apdu: &[u8]) -> Result<AareFields, AcseError> {
    let (tag, body, _) = read_tlv(apdu)?;
    if tag != AARE_TAG {
        return Err(AcseError::NotAare(tag));
    }
    let mut f = AareFields {
        result: None,
        diagnostic: Diagnostic::None,
        title: None,
        challenge: None,
        user_info: None,
    };
    for (tag, value) in tlvs(body)? {
        match tag {
            0xA2 => f.result = small_int(value),
            0xA3 => f.diagnostic = read_diagnostic(value),
            // Only an HLS association needs these two: one that is not a
            // system title or a challenge is passed over (as every AARE
            // was before HLS), and the HLS association then misses it.
            0xA4 => {
                f.title = read_tlv(value)
                    .ok()
                    .and_then(|(_, t, _)| SystemTitle::try_from(t).ok());
            }
            0xAA => {
                f.challenge = read_tlv(value).ok().map(|(_, c, _)| c.to_vec());
            }
            0xBE => {
                let (_, user, _) = read_tlv(value)?;
                f.user_info = Some(user.to_vec());
            }
            _ => {}
        }
    }
    if f.result.is_none() {
        return Err(AcseError::Malformed("AARE result"));
    }
    Ok(f)
}

/// What an AARE says, its user information `initiate` in the clear (the
/// deciphered glo-initiateResponse of a ciphered association; `None`:
/// the AARE's own).
pub fn aare_of(f: &AareFields, initiate: Option<&[u8]>) -> Result<Aare, AcseError> {
    let user = initiate.or(f.user_info.as_deref());
    match f.result.map(AssociationResult::try_from) {
        Some(Ok(AssociationResult::Accepted)) => {}
        Some(result) => {
            return Ok(Aare::Rejected(Rejection {
                result,
                diagnostic: f.diagnostic,
                service_error: user.and_then(initiate_error),
            }));
        }
        None => return Err(AcseError::Malformed("AARE result")),
    }
    let response = user.ok_or(AcseError::Malformed("AARE user information"))?;
    parse_initiate_response(response, f.diagnostic)
}

/// Read an AARE.
pub fn parse_aare(apdu: &[u8]) -> Result<Aare, AcseError> {
    aare_of(&read_aare(apdu)?, None)
}

/// The diagnostic of an AARE (`A1`: service user, `A2`: provider).
fn read_diagnostic(value: &[u8]) -> Diagnostic {
    match tlvs(value).ok().as_deref() {
        Some([(0xA1, v)]) => small_int(v).map_or(Diagnostic::None, |c| {
            Diagnostic::User(UserDiagnostic::try_from(c))
        }),
        Some([(0xA2, v)]) => small_int(v).map_or(Diagnostic::None, Diagnostic::Provider),
        _ => Diagnostic::None,
    }
}

fn initiate_error(v: &[u8]) -> Option<(u8, u8)> {
    match v {
        [0x0E, _service, kind, code, ..] => Some((*kind, *code)),
        _ => None,
    }
}

/// `InitiateResponse`: 08, quality of service (optional), version,
/// conformance, server max receive PDU, VAA name.
fn parse_initiate_response(b: &[u8], diagnostic: Diagnostic) -> Result<Aare, AcseError> {
    let rest = match b {
        [0x08, 0x00, rest @ ..] => rest,
        [0x08, 0x01, _qos, rest @ ..] => rest,
        [0x0E, ..] => {
            return Ok(Aare::Rejected(Rejection {
                result: Ok(AssociationResult::Accepted),
                diagnostic,
                service_error: initiate_error(b),
            }))
        }
        _ => return Err(AcseError::Malformed("InitiateResponse")),
    };
    match rest {
        [_version, 0x5F, 0x1F, 0x04, _unused, c1, c2, c3, m0, m1, ..] => Ok(Aare::Accepted {
            conformance: Conformance::of_octets(*c1, *c2, *c3),
            max_pdu: u16::from_be_bytes([*m0, *m1]),
        }),
        _ => Err(AcseError::Malformed("InitiateResponse")),
    }
}

/// What a server reads of an AARQ (the simulator).
#[derive(Debug, Clone, PartialEq)]
pub struct AarqInfo {
    pub ln: bool,
    /// The context is LN with ciphering.
    pub ciphered: bool,
    pub auth: Auth,
    pub mechanism: Option<Mechanism>,
    /// The client's system title (calling-AP-title).
    pub title: Option<SystemTitle>,
    /// The client's challenge CtoS (HLS).
    pub challenge: Vec<u8>,
    /// The user information as sent (a glo-initiateRequest when ciphered).
    pub user_info: Vec<u8>,
    pub conformance: Conformance,
    pub max_pdu: u16,
}

/// Read an AARQ (the simulator's side).
pub fn parse_aarq(apdu: &[u8]) -> Result<AarqInfo, AcseError> {
    let (tag, body, _) = read_tlv(apdu)?;
    if tag != 0x60 {
        return Err(AcseError::Malformed("AARQ tag"));
    }
    let mut info = AarqInfo {
        ln: false,
        ciphered: false,
        auth: Auth::None,
        mechanism: None,
        title: None,
        challenge: Vec::new(),
        user_info: Vec::new(),
        conformance: Conformance(0),
        max_pdu: 0,
    };
    for (tag, value) in tlvs(body)? {
        match tag {
            0xA1 => {
                let name = value.get(2..);
                info.ciphered = name == Some(&CONTEXT_LN_CIPHERED[..]);
                info.ln = info.ciphered || name == Some(&CONTEXT_LN[..]);
            }
            0xA6 => {
                let (_, t, _) = read_tlv(value)?;
                info.title = SystemTitle::try_from(t).ok();
            }
            0x8B => info.mechanism = Mechanism::of_name(value),
            0xAC => {
                let (_, v, _) = read_tlv(value)?;
                info.challenge = v.to_vec();
            }
            0xBE => {
                let (_, req, _) = read_tlv(value)?;
                info.user_info = req.to_vec();
                if let Some((c, m)) = parse_initiate_request(req) {
                    info.conformance = c;
                    info.max_pdu = m;
                }
            }
            _ => {}
        }
    }
    if info.mechanism == Some(Mechanism::Lls) {
        info.auth = Auth::low(std::mem::take(&mut info.challenge));
    }
    Ok(info)
}

/// An AARE: accepted with the server's conformance and max PDU, or
/// rejected (permanent) with a user diagnostic.
pub fn aare(result: Result<(Conformance, u16), UserDiagnostic>) -> Vec<u8> {
    let mut body = Vec::new();
    tlv(
        0xA1,
        &[[0x06, 0x07].as_slice(), &CONTEXT_LN].concat(),
        &mut body,
    );
    let (code, diag) = match result {
        Ok(_) => (AssociationResult::Accepted.code(), 0),
        Err(d) => (AssociationResult::RejectedPermanent.code(), d.code()),
    };
    tlv(0xA2, &[0x02, 0x01, code], &mut body);
    tlv(0xA3, &[0xA1, 0x03, 0x02, 0x01, diag], &mut body);
    if let Ok((conformance, max_pdu)) = result {
        let mut user = Vec::new();
        tlv(0x04, &initiate_response(conformance, max_pdu), &mut user);
        tlv(0xBE, &user, &mut body);
    }
    let mut out = Vec::new();
    tlv(0x61, &body, &mut out);
    out
}

/// The AARE of an accepted HLS GMAC association: authentication required
/// (pass 3 and 4 follow), the server's system title, its challenge StoC
/// and the glo-initiateResponse `initiate`.
pub fn aare_hls(title: &SystemTitle, challenge: &[u8], initiate: &[u8]) -> Vec<u8> {
    let mut body = Vec::new();
    tlv(
        0xA1,
        &[[0x06, 0x07].as_slice(), &CONTEXT_LN_CIPHERED].concat(),
        &mut body,
    );
    tlv(
        0xA2,
        &[0x02, 0x01, AssociationResult::Accepted.code()],
        &mut body,
    );
    tlv(
        0xA3,
        &[
            0xA1,
            0x03,
            0x02,
            0x01,
            UserDiagnostic::AuthenticationRequired.code(),
        ],
        &mut body,
    );
    let mut ap_title = Vec::new();
    tlv(0x04, title, &mut ap_title);
    tlv(0xA4, &ap_title, &mut body);
    tlv(0x88, &[0x07, 0x80], &mut body);
    tlv(0x89, &MECHANISM_HLS_GMAC, &mut body);
    let mut value = Vec::new();
    tlv(0x80, challenge, &mut value);
    tlv(0xAA, &value, &mut body);
    let mut user = Vec::new();
    tlv(0x04, initiate, &mut user);
    tlv(0xBE, &user, &mut body);
    let mut out = Vec::new();
    tlv(0x61, &body, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The AARQ of a public client (no authentication, conformance
    /// `00 7E 1F`, max PDU 1200) as in the Gurux DLMS traces.
    #[test]
    fn aarq_none_vector() {
        let want = [
            0x60, 0x1D, 0xA1, 0x09, 0x06, 0x07, 0x60, 0x85, 0x74, 0x05, 0x08, 0x01, 0x01, 0xBE,
            0x10, 0x04, 0x0E, 0x01, 0x00, 0x00, 0x00, 0x06, 0x5F, 0x1F, 0x04, 0x00, 0x00, 0x7E,
            0x1F, 0x04, 0xB0,
        ];
        assert_eq!(aarq(&Auth::None, PROPOSED, 1200), want);
        let info = parse_aarq(&want).unwrap();
        assert!(info.ln);
        assert_eq!((info.auth, info.max_pdu), (Auth::None, 1200));
    }

    /// The AARQ with LLS and password `12345678` (Gurux traces).
    #[test]
    fn aarq_low_vector() {
        let want = [
            0x60, 0x36, 0xA1, 0x09, 0x06, 0x07, 0x60, 0x85, 0x74, 0x05, 0x08, 0x01, 0x01, 0x8A,
            0x02, 0x07, 0x80, 0x8B, 0x07, 0x60, 0x85, 0x74, 0x05, 0x08, 0x02, 0x01, 0xAC, 0x0A,
            0x80, 0x08, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0xBE, 0x10, 0x04, 0x0E,
            0x01, 0x00, 0x00, 0x00, 0x06, 0x5F, 0x1F, 0x04, 0x00, 0x00, 0x7E, 0x1F, 0x04, 0xB0,
        ];
        let auth = Auth::low(b"12345678".to_vec());
        assert_eq!(aarq(&auth, PROPOSED, 1200), want);
        assert_eq!(parse_aarq(&want).unwrap().auth, auth);
    }

    /// An accepting AARE (Gurux traces): conformance `00 50 1F`, server
    /// max PDU 500, VAA name 7.
    #[test]
    fn aare_accepted_vector() {
        let bytes = [
            0x61, 0x29, 0xA1, 0x09, 0x06, 0x07, 0x60, 0x85, 0x74, 0x05, 0x08, 0x01, 0x01, 0xA2,
            0x03, 0x02, 0x01, 0x00, 0xA3, 0x05, 0xA1, 0x03, 0x02, 0x01, 0x00, 0xBE, 0x10, 0x04,
            0x0E, 0x08, 0x00, 0x06, 0x5F, 0x1F, 0x04, 0x00, 0x00, 0x50, 0x1F, 0x01, 0xF4, 0x00,
            0x07,
        ];
        let want = Aare::Accepted {
            conformance: Conformance(0x00_50_1F),
            max_pdu: 500,
        };
        assert_eq!(parse_aare(&bytes).unwrap(), want);
        assert_eq!(aare(Ok((Conformance(0x00_50_1F), 500))), bytes);
        assert!(Conformance(0x00_50_1F).has(Conformance::BLOCK_GET));
        assert!(!Conformance(0x00_50_1F).has(Conformance::MULTIPLE_REFERENCES));
        assert!(PROPOSED.has(Conformance::MULTIPLE_REFERENCES));
        assert_eq!(Conformance::MULTIPLE_REFERENCES, Conformance(1 << 9));
    }

    #[test]
    fn aare_rejected() {
        let bytes = aare(Err(UserDiagnostic::AuthenticationFailure));
        let Aare::Rejected(why) = parse_aare(&bytes).unwrap() else {
            panic!()
        };
        assert_eq!(
            why.diagnostic,
            Diagnostic::User(Ok(UserDiagnostic::AuthenticationFailure))
        );
        assert!(why.authentication());
        assert_eq!(
            why.to_string(),
            "association refused (permanent): authentication-failure"
        );
        let Aare::Rejected(other) =
            parse_aare(&aare(Err(UserDiagnostic::ContextNotSupported))).unwrap()
        else {
            panic!()
        };
        assert!(!other.authentication());
        assert!(parse_aare(&[0x62, 0x00]).is_err());
    }
    /// An HLS AARQ carries the ciphered context, the client's system
    /// title, the mechanism and the challenge; the AARE the meter's.
    #[test]
    fn hls_aarq_and_aare() {
        let title = [0x57, 0x59, 0x52, 0x4D, 0, 0, 0, 1];
        let glo = [0x21, 0x03, 0x30, 0x00, 0x01];
        let req = aarq_hls(&title, b"0123456789ABCDEF", &glo);
        let info = parse_aarq(&req).unwrap();
        assert!(info.ln && info.ciphered);
        assert_eq!(info.mechanism, Some(Mechanism::HlsGmac));
        assert_eq!(info.title, Some(title));
        assert_eq!(info.challenge, b"0123456789ABCDEF");
        assert_eq!(info.user_info, glo);
        assert_eq!(info.auth, Auth::None);

        let server = [0x57, 0x59, 0x52, 0, 0x12, 0x34, 0x56, 0x78];
        let res = aare_hls(&server, b"STOC0123", &[0x28, 0x01, 0x30]);
        let f = read_aare(&res).unwrap();
        assert!(f.accepted());
        assert_eq!(f.title, Some(server));
        assert_eq!(f.challenge.as_deref(), Some(&b"STOC0123"[..]));
        assert_eq!(f.user_info.as_deref(), Some(&[0x28, 0x01, 0x30][..]));
        assert_eq!(
            f.diagnostic,
            Diagnostic::User(Ok(UserDiagnostic::AuthenticationRequired))
        );
        let init = initiate_response(Conformance(0x00_50_1F), 500);
        assert_eq!(
            aare_of(&f, Some(&init)).unwrap(),
            Aare::Accepted {
                conformance: Conformance(0x00_50_1F),
                max_pdu: 500
            }
        );
        assert_eq!(
            parse_initiate_request(&initiate_request(PROPOSED, 1200)),
            Some((PROPOSED, 1200))
        );
    }

    /// The release of a ciphered association: the RLRQ and the RLRE of
    /// the Green Book (DLMS UA 1000-2 Ed. 12, clause 12 "Encoding
    /// examples: AARQ and AARE APDUs using a ciphered application
    /// context", "The RLRQ APDU (carrying a ciphered xDLMS InitiateRequest
    /// APDU)" and "The RLRE APDU (…InitiateResponse APDU)", tables 146 and
    /// 147). Their user information is the glo-initiate APDU of that
    /// clause's AARQ and AARE: the keys and the counter of
    /// [`crate::cipher`]'s example, the client's system title
    /// `4D4D4D0000BC614E`, an InitiateRequest with the dedicated key
    /// `00112233…FF`, and an InitiateResponse of conformance `00 7C 1F`
    /// and PDU 1024 sealed under the same title and counter. The ACSE
    /// envelope (reason normal, the user information an octet string) is
    /// also the one of Gurux's client (`GXDLMSClient.releaseRequest` with
    /// `useProtectedRelease`, `GXAPDU.generateUserInformation`,
    /// gurux.dlms.java).
    #[test]
    fn protected_release_vectors() {
        use crate::cipher::{self, GloTag, Protection};
        use wyrm_core::hex;
        let (keys, title, ic, _) = cipher::tests::example();
        let p = Protection::AuthenticatedEncrypted;

        let request =
            hex::decode("01011000112233445566778899AABBCCDDEEFF0000065F1F0400007E1F04B0").unwrap();
        let sealed = cipher::seal(&keys, p, &title, ic, &request).unwrap();
        let glo = cipher::wrap(GloTag::InitiateRequest, &sealed);
        let want = "6239800100BE34043221303001234567801302FF8A7874133D414CED25B42534D28D\
                    B0047720606B175BD52211BE6841DB204D39EE6FDB8E356855";
        assert_eq!(hex::encode_upper(rlrq(Some(&glo))), want);
        let read = read_rlrq(&hex::decode(want).unwrap()).unwrap();
        assert_eq!(read.reason, Some(0));
        let (tag, protected) = cipher::unwrap(read.user_info.as_deref().unwrap())
            .unwrap()
            .unwrap();
        assert_eq!(tag, GloTag::InitiateRequest);
        let opened = cipher::open(&keys, &title, protected).unwrap();
        assert_eq!((opened.protection, opened.ic), (p, ic));
        assert_eq!(opened.plain, request);

        let response = initiate_response(Conformance(0x00_7C_1F), 1024);
        assert_eq!(hex::encode_upper(&response), "0800065F1F0400007C1F04000007");
        let sealed = cipher::seal(&keys, p, &title, ic, &response).unwrap();
        let glo = cipher::wrap(GloTag::InitiateResponse, &sealed);
        let want = "6328800100BE230421281F3001234567891214A0845E475714383F65BC19745CA235\
                    906525E4F3E1C893";
        assert_eq!(hex::encode_upper(rlre(Some(&glo))), want);
        let read = read_rlre(&hex::decode(want).unwrap()).unwrap();
        assert_eq!(read.user_info.as_deref(), Some(&glo[..]));
        assert_eq!(
            read_rlrq(&hex::decode(want).unwrap()),
            Err(AcseError::NotRelease(0x63))
        );
    }

    /// The release of an association without ciphering is what it was:
    /// the five octets, no user information.
    #[test]
    fn plain_release() {
        assert_eq!(rlrq(None), RLRQ);
        assert_eq!(rlre(None), RLRE);
        let read = read_rlre(&RLRE).unwrap();
        assert_eq!((read.reason, read.user_info), (Some(0), None));
        // a release without a reason (the field is optional)
        let read = read_rlre(&[0x63, 0x00]).unwrap();
        assert_eq!((read.reason, read.user_info), (None, None));
        assert!(read_rlre(&[0x63, 0x05, 0xBE, 0x09]).is_err());
    }

    /// An AARE without HLS whose responding-AP-title is not a system
    /// title (or whose authentication value is empty) is read as it was
    /// before HLS: those fields are passed over.
    #[test]
    fn a_plain_aare_with_an_odd_title_is_still_read() {
        let mut body = Vec::new();
        tlv(0xA2, &[0x02, 0x01, 0x00], &mut body);
        tlv(0xA3, &[0xA1, 0x03, 0x02, 0x01, 0x00], &mut body);
        tlv(0xA4, &[0x04, 0x03, 1, 2, 3], &mut body);
        tlv(0xAA, &[], &mut body);
        let mut user = Vec::new();
        tlv(
            0x04,
            &initiate_response(Conformance(0x00_50_1F), 500),
            &mut user,
        );
        tlv(0xBE, &user, &mut body);
        let mut odd = Vec::new();
        tlv(0x61, &body, &mut odd);
        let f = read_aare(&odd).unwrap();
        assert_eq!((f.title, f.challenge), (None, None));
        assert_eq!(
            parse_aare(&odd).unwrap(),
            Aare::Accepted {
                conformance: Conformance(0x00_50_1F),
                max_pdu: 500
            }
        );
    }
}
