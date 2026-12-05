//! ACSE of DLMS/COSEM (IEC 62056-5-3 / Green Book 9.4.2): the AARQ a
//! client opens an association with, the AARE that answers it, and the
//! release (RLRQ/RLRE). Logical name referencing only, without ciphering;
//! authentication none or low (LLS, a password).
//!
//! The server side (AARQ decode, AARE encode) serves the simulator.

use crate::axdr::put_len;
use std::fmt;
use std::sync::Arc;
use thiserror::Error;
use wyrm_core::secret::Secret;

/// `application-context-name` LN referencing, no ciphering
/// (2.16.756.5.8.1.1).
pub const CONTEXT_LN: [u8; 7] = [0x60, 0x85, 0x74, 0x05, 0x08, 0x01, 0x01];
/// `mechanism-name` of low level security (2.16.756.5.8.2.1).
pub const MECHANISM_LLS: [u8; 7] = [0x60, 0x85, 0x74, 0x05, 0x08, 0x02, 0x01];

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

/// The release request and response (reason normal).
pub const RLRQ: [u8; 5] = [0x62, 0x03, 0x80, 0x01, 0x00];
pub const RLRE: [u8; 5] = [0x63, 0x03, 0x80, 0x01, 0x00];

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
}

/// The authentication of an association. The password is shared, not
/// copied, by every request that opens an association with it.
#[derive(Debug, Clone)]
pub enum Auth {
    None,
    /// LLS with this password.
    Low(Arc<Secret>),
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
fn initiate_request(conformance: Conformance, max_pdu: u16) -> Vec<u8> {
    let [c1, c2, c3] = conformance.octets();
    let [m0, m1] = max_pdu.to_be_bytes();
    vec![
        0x01, 0x00, 0x00, 0x00, 0x06, 0x5F, 0x1F, 0x04, 0x00, c1, c2, c3, m0, m1,
    ]
}

/// An AARQ (LN referencing).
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

/// Read an AARE.
pub fn parse_aare(apdu: &[u8]) -> Result<Aare, AcseError> {
    let (tag, body, _) = read_tlv(apdu)?;
    if tag != 0x61 {
        return Err(AcseError::NotAare(tag));
    }
    let mut result = None;
    let mut diagnostic = Diagnostic::None;
    let mut initiate = None;
    for (tag, value) in tlvs(body)? {
        match tag {
            0xA2 => result = small_int(value),
            0xA3 => diagnostic = read_diagnostic(value),
            0xBE => initiate = Some(value),
            _ => {}
        }
    }
    match result.map(AssociationResult::try_from) {
        Some(Ok(AssociationResult::Accepted)) => {}
        Some(result) => {
            return Ok(Aare::Rejected(Rejection {
                result,
                diagnostic,
                service_error: initiate.and_then(service_error),
            }));
        }
        None => return Err(AcseError::Malformed("AARE result")),
    }
    let user = initiate.ok_or(AcseError::Malformed("AARE user information"))?;
    let (_, response, _) = read_tlv(user)?;
    parse_initiate_response(response, diagnostic)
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

/// The `(kind, code)` of a ConfirmedServiceError in the user information.
fn service_error(user: &[u8]) -> Option<(u8, u8)> {
    let (_, v, _) = read_tlv(user).ok()?;
    initiate_error(v)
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
    pub auth: Auth,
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
        auth: Auth::None,
        conformance: Conformance(0),
        max_pdu: 0,
    };
    let mut mechanism = false;
    for (tag, value) in tlvs(body)? {
        match tag {
            0xA1 => info.ln = value.get(2..) == Some(&CONTEXT_LN[..]),
            0x8B => mechanism = value == MECHANISM_LLS,
            0xAC => {
                let (_, password, _) = read_tlv(value)?;
                info.auth = Auth::low(password);
            }
            0xBE => {
                let (_, req, _) = read_tlv(value)?;
                if let [0x01, 0x00, 0x00, 0x00, _v, 0x5F, 0x1F, 0x04, _, c1, c2, c3, m0, m1] = req {
                    info.conformance = Conformance::of_octets(*c1, *c2, *c3);
                    info.max_pdu = u16::from_be_bytes([*m0, *m1]);
                }
            }
            _ => {}
        }
    }
    if !mechanism {
        info.auth = Auth::None;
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
        let [c1, c2, c3] = conformance.octets();
        let [m0, m1] = max_pdu.to_be_bytes();
        let init = [
            0x08, 0x00, 0x06, 0x5F, 0x1F, 0x04, 0x00, c1, c2, c3, m0, m1, 0x00, 0x07,
        ];
        let mut user = Vec::new();
        tlv(0x04, &init, &mut user);
        tlv(0xBE, &user, &mut body);
    }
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
}
