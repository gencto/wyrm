//! xDLMS services of logical name referencing (IEC 62056-5-3 / Green Book
//! 9.3): Get (normal, with list, next block), Set normal, Action normal,
//! their responses, the exception response and the confirmed service
//! error. Each request carries an invoke id; a response with another one
//! (a late answer to an earlier request) is told apart by
//! [`Response::invoke`].
//!
//! The server side (request decode, response encode) serves the simulator.

use crate::axdr::{put_len, AxdrError, Data, Reader};
use crate::obis::Obis;
use std::fmt;
use thiserror::Error;

pub const GET_REQUEST: u8 = 0xC0;
pub const SET_REQUEST: u8 = 0xC1;
pub const ACTION_REQUEST: u8 = 0xC3;
pub const GET_RESPONSE: u8 = 0xC4;
pub const SET_RESPONSE: u8 = 0xC5;
pub const ACTION_RESPONSE: u8 = 0xC7;
pub const EXCEPTION_RESPONSE: u8 = 0xD8;
pub const CONFIRMED_SERVICE_ERROR: u8 = 0x0E;
pub const DATA_NOTIFICATION: u8 = 0x0F;

wyrm_core::wire_enum! {
    /// `Data-Access-Result` (and the results of Set).
    pub enum AccessResult {
        Success = 0 => "success",
        HardwareFault = 1 => "hardware-fault",
        TemporaryFailure = 2 => "temporary-failure",
        ReadWriteDenied = 3 => "read-write-denied",
        ObjectUndefined = 4 => "object-undefined",
        ClassInconsistent = 9 => "object-class-inconsistent",
        ObjectUnavailable = 11 => "object-unavailable",
        TypeUnmatched = 12 => "type-unmatched",
        ScopeViolated = 13 => "scope-of-access-violated",
        BlockUnavailable = 14 => "data-block-unavailable",
        LongGetAborted = 15 => "long-get-aborted",
        NoLongGet = 16 => "no-long-get-in-progress",
        LongSetAborted = 17 => "long-set-aborted",
        NoLongSet = 18 => "no-long-set-in-progress",
        BlockNumberInvalid = 19 => "data-block-number-invalid",
        OtherReason = 250 => "other-reason",
    }
}

wyrm_core::wire_enum! {
    /// `Action-Result`.
    pub enum ActionResult {
        Success = 0 => "success",
        HardwareFault = 1 => "hardware-fault",
        TemporaryFailure = 2 => "temporary-failure",
        ReadWriteDenied = 3 => "read-write-denied",
        ObjectUndefined = 4 => "object-undefined",
        ClassInconsistent = 9 => "object-class-inconsistent",
        ObjectUnavailable = 11 => "object-unavailable",
        TypeUnmatched = 12 => "type-unmatched",
        ScopeViolated = 13 => "scope-of-access-violated",
        BlockUnavailable = 14 => "data-block-unavailable",
        LongActionAborted = 15 => "long-action-aborted",
        NoLongAction = 16 => "no-long-action-in-progress",
        OtherReason = 250 => "other-reason",
    }
}

/// A result code that is not success, by its name when known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Refusal(pub u8);

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match AccessResult::try_from(self.0) {
            Ok(r) => f.write_str(r.name()),
            Err(c) => write!(f, "data-access-result {c}"),
        }
    }
}

/// The text of an `Action-Result`.
pub fn action_result_name(code: u8) -> String {
    match ActionResult::try_from(code) {
        Ok(r) => r.name().to_owned(),
        Err(c) => format!("action-result {c}"),
    }
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum XdlmsError {
    #[error("malformed response: {0}")]
    Data(#[from] AxdrError),
    #[error("unexpected APDU {0:#04x}")]
    Unexpected(u8),
    #[error("empty APDU")]
    Empty,
}

/// One attribute of one object.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AttrRef {
    pub class_id: u16,
    pub obis: Obis,
    pub attr: i8,
}

impl AttrRef {
    pub fn new(class_id: u16, obis: Obis, attr: i8) -> Self {
        AttrRef {
            class_id,
            obis,
            attr,
        }
    }

    fn encode(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.class_id.to_be_bytes());
        out.extend_from_slice(&self.obis.0);
        out.extend_from_slice(&self.attr.to_be_bytes());
    }

    fn read(r: &mut Reader<'_>) -> Result<AttrRef, AxdrError> {
        let class_id = r.u16()?;
        let obis = Obis(r.array()?);
        let attr = i8::from_be_bytes(r.array()?);
        Ok(AttrRef {
            class_id,
            obis,
            attr,
        })
    }
}

impl fmt::Display for AttrRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}/{}", self.class_id, self.obis, self.attr)
    }
}

/// `invoke-id-and-priority`: high priority, confirmed, the id.
fn invoke_byte(id: u8) -> u8 {
    0xC0 | (id & 0x0F)
}

/// Selective access: `(selector, parameters)`.
pub type Access = (u8, Data);

/// A range selection of a profile's buffer by the clock column (selector
/// 1): from, to (date-time octets), all columns.
pub fn range_access(from: [u8; 12], to: [u8; 12]) -> Access {
    let clock = Data::Structure(vec![
        Data::LongUnsigned(8),
        Data::OctetString(Obis::CLOCK.0.to_vec()),
        Data::Integer(2),
        Data::LongUnsigned(0),
    ]);
    (
        1,
        Data::Structure(vec![
            clock,
            Data::OctetString(from.to_vec()),
            Data::OctetString(to.to_vec()),
            Data::Array(Vec::new()),
        ]),
    )
}

fn put_access(access: Option<&Access>, out: &mut Vec<u8>) {
    match access {
        None => out.push(0),
        Some((selector, params)) => {
            out.extend_from_slice(&[1, *selector]);
            params.encode(out);
        }
    }
}

/// `Get-Request-Normal`.
pub fn get_normal(invoke: u8, attr: &AttrRef, access: Option<&Access>) -> Vec<u8> {
    let mut out = vec![GET_REQUEST, 0x01, invoke_byte(invoke)];
    attr.encode(&mut out);
    put_access(access, &mut out);
    out
}

/// `Get-Request-Next` for a block.
pub fn get_next(invoke: u8, block: u32) -> Vec<u8> {
    let mut out = vec![GET_REQUEST, 0x02, invoke_byte(invoke)];
    out.extend_from_slice(&block.to_be_bytes());
    out
}

/// `Get-Request-With-List`.
pub fn get_with_list(invoke: u8, attrs: &[AttrRef]) -> Vec<u8> {
    let mut out = vec![GET_REQUEST, 0x03, invoke_byte(invoke)];
    put_len(&mut out, attrs.len());
    for a in attrs {
        a.encode(&mut out);
        out.push(0);
    }
    out
}

/// `Set-Request-Normal`.
pub fn set_normal(invoke: u8, attr: &AttrRef, value: &Data) -> Vec<u8> {
    let mut out = vec![SET_REQUEST, 0x01, invoke_byte(invoke)];
    attr.encode(&mut out);
    out.push(0);
    value.encode(&mut out);
    out
}

/// `Action-Request-Normal`: method `method` of the object `attr` names
/// (its `attr` is the method id).
pub fn action_normal(invoke: u8, method: &AttrRef, args: Option<&Data>) -> Vec<u8> {
    let mut out = vec![ACTION_REQUEST, 0x01, invoke_byte(invoke)];
    method.encode(&mut out);
    match args {
        None => out.push(0),
        Some(d) => {
            out.push(1);
            d.encode(&mut out);
        }
    }
    out
}

/// A `Get-Data-Result`: the value or why there is none.
pub type GetResult = Result<Data, Refusal>;

/// A response to a confirmed service.
#[derive(Debug, Clone, PartialEq)]
pub enum Response {
    Get {
        invoke: u8,
        result: GetResult,
    },
    /// One block of a long answer: the raw bytes of a part of its
    /// encoding.
    GetBlock {
        invoke: u8,
        last: bool,
        block: u32,
        raw: Result<Vec<u8>, Refusal>,
    },
    GetList {
        invoke: u8,
        results: Vec<GetResult>,
    },
    Set {
        invoke: u8,
        result: u8,
    },
    Action {
        invoke: u8,
        result: u8,
        data: Option<GetResult>,
    },
    /// `ExceptionResponse`: the server could not take the request.
    Exception {
        state: u8,
        service: u8,
    },
    /// A `ConfirmedServiceError`.
    ServiceError {
        service: u8,
        kind: u8,
        code: u8,
    },
    /// An APDU the link does not ask for (a `DataNotification` push).
    Other(u8),
}

impl Response {
    /// The invoke id of a response to a request (`None`: no id, an
    /// exception or an error answers the last request).
    pub fn invoke(&self) -> Option<u8> {
        match self {
            Response::Get { invoke, .. }
            | Response::GetBlock { invoke, .. }
            | Response::GetList { invoke, .. }
            | Response::Set { invoke, .. }
            | Response::Action { invoke, .. } => Some(*invoke),
            _ => None,
        }
    }
}

/// The text of an `ExceptionResponse`.
pub fn exception_text(state: u8, service: u8) -> String {
    let state = match state {
        1 => "service-not-allowed",
        2 => "service-unknown",
        _ => "state-error",
    };
    let service = match service {
        1 => "operation-not-possible",
        2 => "service-not-supported",
        3 => "other-reason",
        4 => "pdu-too-long",
        5 => "deciphering-error",
        6 => "invocation-counter-error",
        _ => "service-error",
    };
    format!("exception: {state}, {service}")
}

fn get_result(r: &mut Reader<'_>) -> Result<GetResult, AxdrError> {
    Ok(match r.u8()? {
        0 => Ok(r.data()?),
        _ => Err(Refusal(r.u8()?)),
    })
}

/// Read a response APDU.
pub fn parse_response(apdu: &[u8]) -> Result<Response, XdlmsError> {
    let mut r = Reader::new(apdu);
    let tag = r.u8().map_err(|_e| XdlmsError::Empty)?;
    Ok(match tag {
        GET_RESPONSE => parse_get(&mut r)?,
        SET_RESPONSE => {
            let kind = r.u8()?;
            if kind != 1 {
                return Err(XdlmsError::Unexpected(kind));
            }
            Response::Set {
                invoke: r.u8()? & 0x0F,
                result: r.u8()?,
            }
        }
        ACTION_RESPONSE => {
            let kind = r.u8()?;
            if kind != 1 {
                return Err(XdlmsError::Unexpected(kind));
            }
            let invoke = r.u8()? & 0x0F;
            let result = r.u8()?;
            let data = match r.rest() {
                [] | [0, ..] => None,
                _ => {
                    r.u8()?;
                    Some(get_result(&mut r)?)
                }
            };
            Response::Action {
                invoke,
                result,
                data,
            }
        }
        EXCEPTION_RESPONSE => Response::Exception {
            state: r.u8()?,
            service: r.u8()?,
        },
        CONFIRMED_SERVICE_ERROR => Response::ServiceError {
            service: r.u8()?,
            kind: r.u8()?,
            code: r.u8()?,
        },
        other => Response::Other(other),
    })
}

fn parse_get(r: &mut Reader<'_>) -> Result<Response, XdlmsError> {
    let kind = r.u8()?;
    let invoke = r.u8()? & 0x0F;
    Ok(match kind {
        1 => Response::Get {
            invoke,
            result: get_result(r)?,
        },
        2 => {
            let last = r.u8()? != 0;
            let block = r.u32()?;
            let raw = match r.u8()? {
                0 => {
                    let n = r.length()?;
                    Ok(r.take(n)?.to_vec())
                }
                _ => Err(Refusal(r.u8()?)),
            };
            Response::GetBlock {
                invoke,
                last,
                block,
                raw,
            }
        }
        3 => {
            let n = r.length()?;
            let mut results = Vec::with_capacity(n.min(64));
            for _ in 0..n {
                results.push(get_result(r)?);
            }
            Response::GetList { invoke, results }
        }
        other => return Err(XdlmsError::Unexpected(other)),
    })
}

/// The results of a with-list answer that came in blocks: the raw bytes
/// joined are the list (a length, then each `Get-Data-Result`).
pub fn parse_list_body(raw: &[u8]) -> Result<Vec<GetResult>, AxdrError> {
    let mut r = Reader::new(raw);
    let n = r.length()?;
    let mut out = Vec::with_capacity(n.min(64));
    for _ in 0..n {
        out.push(get_result(&mut r)?);
    }
    Ok(out)
}

/// A request as a server reads it (the simulator).
#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    Get {
        invoke: u8,
        attr: AttrRef,
        access: Option<Access>,
    },
    GetNext {
        invoke: u8,
        block: u32,
    },
    GetList {
        invoke: u8,
        attrs: Vec<AttrRef>,
    },
    Set {
        invoke: u8,
        attr: AttrRef,
        value: Data,
    },
    Action {
        invoke: u8,
        method: AttrRef,
        args: Option<Data>,
    },
    /// Anything else, by its tag and kind.
    Unknown(u8, u8),
}

fn read_access(r: &mut Reader<'_>) -> Result<Option<Access>, AxdrError> {
    Ok(match r.u8()? {
        0 => None,
        _ => Some((r.u8()?, r.data()?)),
    })
}

/// Read a request (the simulator).
pub fn parse_request(apdu: &[u8]) -> Result<Request, AxdrError> {
    let mut r = Reader::new(apdu);
    let tag = r.u8()?;
    let kind = r.u8()?;
    let invoke = r.u8()? & 0x0F;
    Ok(match (tag, kind) {
        (GET_REQUEST, 1) => Request::Get {
            invoke,
            attr: AttrRef::read(&mut r)?,
            access: read_access(&mut r)?,
        },
        (GET_REQUEST, 2) => Request::GetNext {
            invoke,
            block: r.u32()?,
        },
        (GET_REQUEST, 3) => {
            let n = r.length()?;
            let mut attrs = Vec::with_capacity(n.min(64));
            for _ in 0..n {
                attrs.push(AttrRef::read(&mut r)?);
                read_access(&mut r)?;
            }
            Request::GetList { invoke, attrs }
        }
        (SET_REQUEST, 1) => {
            let attr = AttrRef::read(&mut r)?;
            read_access(&mut r)?;
            Request::Set {
                invoke,
                attr,
                value: r.data()?,
            }
        }
        (ACTION_REQUEST, 1) => {
            let method = AttrRef::read(&mut r)?;
            let args = match r.u8()? {
                0 => None,
                _ => Some(r.data()?),
            };
            Request::Action {
                invoke,
                method,
                args,
            }
        }
        (t, k) => Request::Unknown(t, k),
    })
}

fn put_result(result: &GetResult, out: &mut Vec<u8>) {
    match result {
        Ok(d) => {
            out.push(0);
            d.encode(out);
        }
        Err(Refusal(code)) => out.extend_from_slice(&[1, *code]),
    }
}

/// `Get-Response-Normal`.
pub fn get_response(invoke: u8, result: &GetResult) -> Vec<u8> {
    let mut out = vec![GET_RESPONSE, 0x01, invoke_byte(invoke)];
    put_result(result, &mut out);
    out
}

/// `Get-Response-With-List`.
pub fn get_list_response(invoke: u8, results: &[GetResult]) -> Vec<u8> {
    let mut out = vec![GET_RESPONSE, 0x03, invoke_byte(invoke)];
    out.extend_from_slice(&list_body(results));
    out
}

/// The body of a with-list answer: a length and each result.
pub fn list_body(results: &[GetResult]) -> Vec<u8> {
    let mut out = Vec::new();
    put_len(&mut out, results.len());
    for r in results {
        put_result(r, &mut out);
    }
    out
}

/// `Get-Response-With-Datablock`.
pub fn get_block_response(invoke: u8, last: bool, block: u32, raw: &[u8]) -> Vec<u8> {
    let mut out = vec![GET_RESPONSE, 0x02, invoke_byte(invoke), u8::from(last)];
    out.extend_from_slice(&block.to_be_bytes());
    out.push(0);
    put_len(&mut out, raw.len());
    out.extend_from_slice(raw);
    out
}

/// `Set-Response-Normal`.
pub fn set_response(invoke: u8, result: u8) -> Vec<u8> {
    vec![SET_RESPONSE, 0x01, invoke_byte(invoke), result]
}

/// `Action-Response-Normal`.
pub fn action_response(invoke: u8, result: u8, data: Option<&GetResult>) -> Vec<u8> {
    let mut out = vec![ACTION_RESPONSE, 0x01, invoke_byte(invoke), result];
    match data {
        None => out.push(0),
        Some(d) => {
            out.push(1);
            put_result(d, &mut out);
        }
    }
    out
}

/// `ExceptionResponse`.
pub fn exception(state: u8, service: u8) -> Vec<u8> {
    vec![EXCEPTION_RESPONSE, state, service]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clock() -> AttrRef {
        AttrRef::new(8, Obis::CLOCK, 2)
    }

    /// Get of the clock's time (Gurux traces, Green Book 9.3 examples):
    /// `C0 01 C1 00 08 00 00 01 00 00 FF 02 00`.
    #[test]
    fn get_vectors() {
        let want = [
            0xC0, 0x01, 0xC1, 0x00, 0x08, 0x00, 0x00, 0x01, 0x00, 0x00, 0xFF, 0x02, 0x00,
        ];
        assert_eq!(get_normal(1, &clock(), None), want);
        assert_eq!(
            parse_request(&want).unwrap(),
            Request::Get {
                invoke: 1,
                attr: clock(),
                access: None
            }
        );
        // the answer: C4 01 C1 00 09 0C <date-time>
        let mut resp = vec![0xC4, 0x01, 0xC1, 0x00, 0x09, 0x0C];
        resp.extend_from_slice(&[0x07, 0xEA, 12, 5, 6, 10, 0, 0, 0, 0x80, 0x00, 0]);
        let Response::Get { invoke, result } = parse_response(&resp).unwrap() else {
            panic!()
        };
        assert_eq!(invoke, 1);
        assert!(matches!(result, Ok(Data::OctetString(b)) if b.len() == 12));
        // an error: C4 01 C1 01 04 (object-undefined)
        assert_eq!(
            parse_response(&[0xC4, 0x01, 0xC1, 0x01, 0x04]).unwrap(),
            Response::Get {
                invoke: 1,
                result: Err(Refusal(4))
            }
        );
        assert_eq!(Refusal(4).to_string(), "object-undefined");
        // the next block: C0 02 C1 00 00 00 01
        assert_eq!(get_next(1, 1), [0xC0, 0x02, 0xC1, 0, 0, 0, 1]);
    }

    #[test]
    fn block_and_list() {
        let raw = [0x09, 0x02, 0xAA, 0xBB];
        let b = get_block_response(3, true, 2, &raw);
        assert_eq!(
            parse_response(&b).unwrap(),
            Response::GetBlock {
                invoke: 3,
                last: true,
                block: 2,
                raw: Ok(raw.to_vec())
            }
        );
        let attrs = [clock(), AttrRef::new(3, Obis([1, 0, 1, 8, 0, 255]), 2)];
        let req = get_with_list(5, &attrs);
        assert_eq!(&req[..4], &[0xC0, 0x03, 0xC5, 0x02]);
        assert_eq!(
            parse_request(&req).unwrap(),
            Request::GetList {
                invoke: 5,
                attrs: attrs.to_vec()
            }
        );
        let results = vec![Ok(Data::Unsigned(1)), Err(Refusal(3))];
        let resp = get_list_response(5, &results);
        assert_eq!(
            parse_response(&resp).unwrap(),
            Response::GetList {
                invoke: 5,
                results: results.clone()
            }
        );
        assert_eq!(parse_list_body(&list_body(&results)).unwrap(), results);
    }

    #[test]
    fn set_and_action() {
        let req = set_normal(2, &clock(), &Data::Unsigned(7));
        assert_eq!(
            parse_request(&req).unwrap(),
            Request::Set {
                invoke: 2,
                attr: clock(),
                value: Data::Unsigned(7)
            }
        );
        assert_eq!(
            parse_response(&set_response(2, 0)).unwrap(),
            Response::Set {
                invoke: 2,
                result: 0
            }
        );
        // remote_disconnect of the disconnect control (Green Book):
        // C3 01 C1 00 46 00 00 60 03 0A FF 01 01 0F 00
        let m = AttrRef::new(70, Obis([0, 0, 96, 3, 10, 255]), 1);
        let req = action_normal(1, &m, Some(&Data::Integer(0)));
        assert_eq!(
            req,
            [
                0xC3, 0x01, 0xC1, 0x00, 0x46, 0x00, 0x00, 0x60, 0x03, 0x0A, 0xFF, 0x01, 0x01, 0x0F,
                0x00
            ]
        );
        assert_eq!(
            parse_response(&action_response(1, 0, None)).unwrap(),
            Response::Action {
                invoke: 1,
                result: 0,
                data: None
            }
        );
        let d = Some(Ok(Data::Bool(true)));
        assert_eq!(
            parse_response(&action_response(1, 0, d.as_ref())).unwrap(),
            Response::Action {
                invoke: 1,
                result: 0,
                data: d
            }
        );
        assert_eq!(
            parse_response(&exception(1, 2)).unwrap(),
            Response::Exception {
                state: 1,
                service: 2
            }
        );
    }
}
