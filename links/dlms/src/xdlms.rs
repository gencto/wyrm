//! xDLMS services of logical name referencing (IEC 62056-5-3 / Green Book
//! 9.3): Get (normal, with list, next block), Set normal, Action normal,
//! their responses, the exception response and the confirmed service
//! error. Each request carries an invoke id; a response with another one
//! (a late answer to an earlier request) is told apart by
//! [`Response::invoke`].
//!
//! The server side (request decode, response encode) serves the simulator.

use crate::axdr::{put_len, AxdrError, Data, Reader};
use crate::obis::{ClassId, Obis};
use std::fmt;
use thiserror::Error;

wyrm_core::wire_enum! {
    /// The tags of the xDLMS APDUs the link sends and reads.
    pub enum ApduTag {
        GetRequest = 0xC0 => "get-request",
        SetRequest = 0xC1 => "set-request",
        ActionRequest = 0xC3 => "action-request",
        GetResponse = 0xC4 => "get-response",
        SetResponse = 0xC5 => "set-response",
        ActionResponse = 0xC7 => "action-response",
        ExceptionResponse = 0xD8 => "exception-response",
        ConfirmedServiceError = 0x0E => "confirmedServiceError",
        DataNotification = 0x0F => "data-notification",
    }
}

wyrm_core::wire_enum! {
    /// `state-error` of an `ExceptionResponse`.
    pub enum StateError {
        ServiceNotAllowed = 1 => "service-not-allowed",
        ServiceUnknown = 2 => "service-unknown",
    }
}

wyrm_core::wire_enum! {
    /// `service-error` of an `ExceptionResponse`.
    pub enum ExceptionService {
        OperationNotPossible = 1 => "operation-not-possible",
        ServiceNotSupported = 2 => "service-not-supported",
        OtherReason = 3 => "other-reason",
        PduTooLong = 4 => "pdu-too-long",
        DecipheringError = 5 => "deciphering-error",
        InvocationCounterError = 6 => "invocation-counter-error",
    }
}

wyrm_core::wire_enum! {
    /// The service a `ConfirmedServiceError` answers.
    pub enum ConfirmedService {
        InitiateError = 1 => "initiateError",
        GetStatus = 2 => "getStatus",
        GetNameList = 3 => "getNameList",
        GetVariableAttribute = 4 => "getVariableAttribute",
        Read = 5 => "read",
        Write = 6 => "write",
        GetDataSetAttribute = 7 => "getDataSetAttribute",
        GetTiAttribute = 8 => "getTIAttribute",
        ChangeScope = 9 => "changeScope",
        Start = 10 => "start",
        Stop = 11 => "stop",
        Resume = 12 => "resume",
        MakeUsable = 13 => "makeUsable",
        InitiateLoad = 14 => "initiateLoad",
        LoadSegment = 15 => "loadSegment",
        TerminateLoad = 16 => "terminateLoad",
        InitiateUpLoad = 17 => "initiateUpLoad",
        UpLoadSegment = 18 => "upLoadSegment",
        TerminateUpLoad = 19 => "terminateUpLoad",
    }
}

wyrm_core::wire_enum! {
    /// The kind of a `ServiceError` (its CHOICE).
    pub enum ServiceErrorKind {
        ApplicationReference = 0 => "application-reference",
        HardwareResource = 1 => "hardware-resource",
        VdeStateError = 2 => "vde-state-error",
        Service = 3 => "service",
        Definition = 4 => "definition",
        Access = 5 => "access",
        Initiate = 6 => "initiate",
        LoadDataSet = 7 => "load-data-set",
        ChangeScope = 8 => "change-scope",
        Task = 9 => "task",
        Other = 10 => "other",
    }
}

/// The name of a decoded code, or the text of an unknown one.
fn code_text<T: wyrm_core::named::Named>(
    f: &mut fmt::Formatter<'_>,
    code: Result<T, u8>,
    what: &str,
) -> fmt::Result {
    match code {
        Ok(c) => f.write_str(c.name()),
        Err(c) => write!(f, "{what} {c}"),
    }
}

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

/// A `Data-Access-Result` that is not success (the raw code of one the
/// link does not know).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Refusal(pub Result<AccessResult, u8>);

impl Refusal {
    /// The refusal of a wire code.
    pub fn of(code: u8) -> Refusal {
        Refusal(AccessResult::try_from(code))
    }

    /// Its wire code.
    pub fn code(self) -> u8 {
        match self.0 {
            Ok(r) => r.code(),
            Err(c) => c,
        }
    }
}

impl From<AccessResult> for Refusal {
    fn from(r: AccessResult) -> Refusal {
        Refusal(Ok(r))
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        code_text(f, self.0, "data-access-result")
    }
}

/// An `Action-Result` that is not success.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionFailure(pub Result<ActionResult, u8>);

impl fmt::Display for ActionFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        code_text(f, self.0, "action-result")
    }
}

/// An `ExceptionResponse`: the server could not take the request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Exception {
    pub state: Result<StateError, u8>,
    pub service: Result<ExceptionService, u8>,
}

impl Exception {
    pub fn new(state: StateError, service: ExceptionService) -> Exception {
        Exception {
            state: Ok(state),
            service: Ok(service),
        }
    }
}

impl fmt::Display for Exception {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("exception: ")?;
        code_text(f, self.state, "state-error")?;
        f.write_str(", ")?;
        code_text(f, self.service, "service-error")
    }
}

/// A `ConfirmedServiceError`: the service, the kind of error and its code
/// (whose meaning depends on the kind).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServiceError {
    pub service: Result<ConfirmedService, u8>,
    pub kind: Result<ServiceErrorKind, u8>,
    pub code: u8,
}

impl fmt::Display for ServiceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("confirmed service error ")?;
        code_text(f, self.service, "service")?;
        f.write_str("/")?;
        code_text(f, self.kind, "kind")?;
        write!(f, "/{}", self.code)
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
    pub class_id: ClassId,
    pub obis: Obis,
    pub attr: i8,
}

/// The `class_id`, the logical name and a member id (an attribute or a
/// method) as a request carries them.
fn put_member(class_id: ClassId, obis: Obis, member: i8, out: &mut Vec<u8>) {
    out.extend_from_slice(&class_id.0.to_be_bytes());
    out.extend_from_slice(&obis.0);
    out.extend_from_slice(&member.to_be_bytes());
}

fn read_member(r: &mut Reader<'_>) -> Result<(ClassId, Obis, i8), AxdrError> {
    let class_id = ClassId(r.u16()?);
    let obis = Obis(r.array()?);
    let member = i8::from_be_bytes(r.array()?);
    Ok((class_id, obis, member))
}

impl AttrRef {
    pub fn new(class_id: ClassId, obis: Obis, attr: i8) -> Self {
        AttrRef {
            class_id,
            obis,
            attr,
        }
    }

    fn encode(&self, out: &mut Vec<u8>) {
        put_member(self.class_id, self.obis, self.attr, out);
    }

    fn read(r: &mut Reader<'_>) -> Result<AttrRef, AxdrError> {
        let (class_id, obis, attr) = read_member(r)?;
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

/// One method of one object.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MethodRef {
    pub class_id: ClassId,
    pub obis: Obis,
    pub method: i8,
}

impl MethodRef {
    pub fn new(class_id: ClassId, obis: Obis, method: i8) -> Self {
        MethodRef {
            class_id,
            obis,
            method,
        }
    }

    fn encode(&self, out: &mut Vec<u8>) {
        put_member(self.class_id, self.obis, self.method, out);
    }

    fn read(r: &mut Reader<'_>) -> Result<MethodRef, AxdrError> {
        let (class_id, obis, method) = read_member(r)?;
        Ok(MethodRef {
            class_id,
            obis,
            method,
        })
    }
}

impl fmt::Display for MethodRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}/m{}", self.class_id, self.obis, self.method)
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
        Data::LongUnsigned(ClassId::CLOCK.0),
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
    let mut out = vec![ApduTag::GetRequest.code(), 0x01, invoke_byte(invoke)];
    attr.encode(&mut out);
    put_access(access, &mut out);
    out
}

/// `Get-Request-Next` for a block.
pub fn get_next(invoke: u8, block: u32) -> Vec<u8> {
    let mut out = vec![ApduTag::GetRequest.code(), 0x02, invoke_byte(invoke)];
    out.extend_from_slice(&block.to_be_bytes());
    out
}

/// `Get-Request-With-List`.
pub fn get_with_list(invoke: u8, attrs: &[AttrRef]) -> Vec<u8> {
    let mut out = vec![ApduTag::GetRequest.code(), 0x03, invoke_byte(invoke)];
    put_len(&mut out, attrs.len());
    for a in attrs {
        a.encode(&mut out);
        out.push(0);
    }
    out
}

/// `Set-Request-Normal`.
pub fn set_normal(invoke: u8, attr: &AttrRef, value: &Data) -> Vec<u8> {
    let mut out = vec![ApduTag::SetRequest.code(), 0x01, invoke_byte(invoke)];
    attr.encode(&mut out);
    out.push(0);
    value.encode(&mut out);
    out
}

/// `Action-Request-Normal`: `method` with its argument.
pub fn action_normal(invoke: u8, method: &MethodRef, args: Option<&Data>) -> Vec<u8> {
    let mut out = vec![ApduTag::ActionRequest.code(), 0x01, invoke_byte(invoke)];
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

/// A `DataBlock-SA`: last-block, block-number, raw-data.
fn put_block(last: bool, block: u32, raw: &[u8], out: &mut Vec<u8>) {
    out.push(u8::from(last));
    out.extend_from_slice(&block.to_be_bytes());
    put_len(out, raw.len());
    out.extend_from_slice(raw);
}

fn read_block(r: &mut Reader<'_>) -> Result<(bool, u32, Vec<u8>), AxdrError> {
    let last = r.u8()? != 0;
    let block = r.u32()?;
    let n = r.length()?;
    Ok((last, block, r.take(n)?.to_vec()))
}

/// Octets a block request adds to its raw data at most: the APDU's tag,
/// kind and invoke id, a descriptor and its access selection, and the
/// `DataBlock-SA` header with a length of up to three octets.
pub const BLOCK_HEADER: usize = 3 + 9 + 1 + 1 + 4 + 3;

/// `Set-Request-With-First-Datablock`: `attr`, then the first part of the
/// value's encoding.
pub fn set_first_block(invoke: u8, attr: &AttrRef, last: bool, block: u32, raw: &[u8]) -> Vec<u8> {
    let mut out = vec![ApduTag::SetRequest.code(), 0x02, invoke_byte(invoke)];
    attr.encode(&mut out);
    out.push(0);
    put_block(last, block, raw, &mut out);
    out
}

/// `Set-Request-With-Datablock`: the next part.
pub fn set_block(invoke: u8, last: bool, block: u32, raw: &[u8]) -> Vec<u8> {
    let mut out = vec![ApduTag::SetRequest.code(), 0x03, invoke_byte(invoke)];
    put_block(last, block, raw, &mut out);
    out
}

/// `Action-Request-With-First-Pblock`: `method`, then the first part of
/// the argument's encoding.
pub fn action_first_block(
    invoke: u8,
    method: &MethodRef,
    last: bool,
    block: u32,
    raw: &[u8],
) -> Vec<u8> {
    let mut out = vec![ApduTag::ActionRequest.code(), 0x04, invoke_byte(invoke)];
    method.encode(&mut out);
    put_block(last, block, raw, &mut out);
    out
}

/// `Action-Request-With-Pblock`: the next part.
pub fn action_block(invoke: u8, last: bool, block: u32, raw: &[u8]) -> Vec<u8> {
    let mut out = vec![ApduTag::ActionRequest.code(), 0x06, invoke_byte(invoke)];
    put_block(last, block, raw, &mut out);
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
        result: Result<AccessResult, u8>,
    },
    /// `Set-Response-Datablock`: a block of a long Set taken, send the next.
    SetBlock {
        invoke: u8,
        block: u32,
    },
    /// `Set-Response-Last-Datablock`: the last block taken, the result.
    SetLast {
        invoke: u8,
        result: Result<AccessResult, u8>,
        block: u32,
    },
    Action {
        invoke: u8,
        result: Result<ActionResult, u8>,
        data: Option<GetResult>,
    },
    /// `Action-Response-Next-Pblock`: a block of a long argument taken,
    /// send the next.
    ActionBlock {
        invoke: u8,
        block: u32,
    },
    /// `ExceptionResponse`: the server could not take the request.
    Exception(Exception),
    /// A `ConfirmedServiceError`.
    ServiceError(ServiceError),
    /// An APDU the link does not ask for (a `DataNotification` push), by
    /// its tag.
    Other(Result<ApduTag, u8>),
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
            | Response::SetBlock { invoke, .. }
            | Response::SetLast { invoke, .. }
            | Response::Action { invoke, .. }
            | Response::ActionBlock { invoke, .. } => Some(*invoke),
            _ => None,
        }
    }
}

impl Response {
    /// The name of the kind of response, for errors.
    pub fn kind(&self) -> &'static str {
        match self {
            Response::Get { .. } => "Get-Response-Normal",
            Response::GetBlock { .. } => "Get-Response-With-Datablock",
            Response::GetList { .. } => "Get-Response-With-List",
            Response::Set { .. } => "Set-Response-Normal",
            Response::SetBlock { .. } => "Set-Response-Datablock",
            Response::SetLast { .. } => "Set-Response-Last-Datablock",
            Response::Action { .. } => "Action-Response-Normal",
            Response::ActionBlock { .. } => "Action-Response-Next-Pblock",
            Response::Exception(_) => "ExceptionResponse",
            Response::ServiceError(_) => "ConfirmedServiceError",
            Response::Other(_) => "an APDU not asked for",
        }
    }
}

fn get_result(r: &mut Reader<'_>) -> Result<GetResult, AxdrError> {
    Ok(match r.u8()? {
        0 => Ok(r.data()?),
        _ => Err(Refusal::of(r.u8()?)),
    })
}

/// Read a response APDU.
pub fn parse_response(apdu: &[u8]) -> Result<Response, XdlmsError> {
    let mut r = Reader::new(apdu);
    let tag = r.u8().map_err(|_e| XdlmsError::Empty)?;
    Ok(match ApduTag::try_from(tag) {
        Ok(ApduTag::GetResponse) => parse_get(&mut r)?,
        Ok(ApduTag::SetResponse) => {
            let kind = r.u8()?;
            let invoke = r.u8()? & 0x0F;
            match kind {
                1 => Response::Set {
                    invoke,
                    result: AccessResult::try_from(r.u8()?),
                },
                2 => Response::SetBlock {
                    invoke,
                    block: r.u32()?,
                },
                3 => Response::SetLast {
                    invoke,
                    result: AccessResult::try_from(r.u8()?),
                    block: r.u32()?,
                },
                other => return Err(XdlmsError::Unexpected(other)),
            }
        }
        Ok(ApduTag::ActionResponse) => {
            let kind = r.u8()?;
            if kind == 4 {
                return Ok(Response::ActionBlock {
                    invoke: r.u8()? & 0x0F,
                    block: r.u32()?,
                });
            }
            if kind != 1 {
                return Err(XdlmsError::Unexpected(kind));
            }
            let invoke = r.u8()? & 0x0F;
            let result = ActionResult::try_from(r.u8()?);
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
        Ok(ApduTag::ExceptionResponse) => Response::Exception(Exception {
            state: StateError::try_from(r.u8()?),
            service: ExceptionService::try_from(r.u8()?),
        }),
        Ok(ApduTag::ConfirmedServiceError) => Response::ServiceError(ServiceError {
            service: ConfirmedService::try_from(r.u8()?),
            kind: ServiceErrorKind::try_from(r.u8()?),
            code: r.u8()?,
        }),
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
                _ => Err(Refusal::of(r.u8()?)),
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
        method: MethodRef,
        args: Option<Data>,
    },
    /// The first block of a long Set (`attr`) or Action (`method`).
    FirstBlock {
        invoke: u8,
        target: Target,
        last: bool,
        block: u32,
        raw: Vec<u8>,
    },
    /// A next block of a long Set (`set`) or Action.
    Block {
        invoke: u8,
        set: bool,
        last: bool,
        block: u32,
        raw: Vec<u8>,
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

/// What a long request writes or invokes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Target {
    Set(AttrRef),
    Action(MethodRef),
}

/// Read a request (the simulator).
pub fn parse_request(apdu: &[u8]) -> Result<Request, AxdrError> {
    let mut r = Reader::new(apdu);
    let tag = r.u8()?;
    let kind = r.u8()?;
    let invoke = r.u8()? & 0x0F;
    Ok(match (ApduTag::try_from(tag), kind) {
        (Ok(ApduTag::GetRequest), 1) => Request::Get {
            invoke,
            attr: AttrRef::read(&mut r)?,
            access: read_access(&mut r)?,
        },
        (Ok(ApduTag::GetRequest), 2) => Request::GetNext {
            invoke,
            block: r.u32()?,
        },
        (Ok(ApduTag::GetRequest), 3) => {
            let n = r.length()?;
            let mut attrs = Vec::with_capacity(n.min(64));
            for _ in 0..n {
                attrs.push(AttrRef::read(&mut r)?);
                read_access(&mut r)?;
            }
            Request::GetList { invoke, attrs }
        }
        (Ok(ApduTag::SetRequest), 1) => {
            let attr = AttrRef::read(&mut r)?;
            read_access(&mut r)?;
            Request::Set {
                invoke,
                attr,
                value: r.data()?,
            }
        }
        (Ok(ApduTag::SetRequest), 2) => {
            let attr = AttrRef::read(&mut r)?;
            read_access(&mut r)?;
            let (last, block, raw) = read_block(&mut r)?;
            Request::FirstBlock {
                invoke,
                target: Target::Set(attr),
                last,
                block,
                raw,
            }
        }
        (Ok(ApduTag::ActionRequest), 4) => {
            let method = MethodRef::read(&mut r)?;
            let (last, block, raw) = read_block(&mut r)?;
            Request::FirstBlock {
                invoke,
                target: Target::Action(method),
                last,
                block,
                raw,
            }
        }
        (Ok(t @ (ApduTag::SetRequest | ApduTag::ActionRequest)), 3 | 6)
            if (t == ApduTag::SetRequest) == (kind == 3) =>
        {
            let (last, block, raw) = read_block(&mut r)?;
            Request::Block {
                invoke,
                set: t == ApduTag::SetRequest,
                last,
                block,
                raw,
            }
        }
        (Ok(ApduTag::ActionRequest), 1) => {
            let method = MethodRef::read(&mut r)?;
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
        _ => Request::Unknown(tag, kind),
    })
}

fn put_result(result: &GetResult, out: &mut Vec<u8>) {
    match result {
        Ok(d) => {
            out.push(0);
            d.encode(out);
        }
        Err(refusal) => out.extend_from_slice(&[1, refusal.code()]),
    }
}

/// `Get-Response-Normal`.
pub fn get_response(invoke: u8, result: &GetResult) -> Vec<u8> {
    let mut out = vec![ApduTag::GetResponse.code(), 0x01, invoke_byte(invoke)];
    put_result(result, &mut out);
    out
}

/// `Get-Response-With-List`.
pub fn get_list_response(invoke: u8, results: &[GetResult]) -> Vec<u8> {
    let mut out = vec![ApduTag::GetResponse.code(), 0x03, invoke_byte(invoke)];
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
    let mut out = vec![
        ApduTag::GetResponse.code(),
        0x02,
        invoke_byte(invoke),
        u8::from(last),
    ];
    out.extend_from_slice(&block.to_be_bytes());
    out.push(0);
    put_len(&mut out, raw.len());
    out.extend_from_slice(raw);
    out
}

/// `Set-Response-Normal`.
pub fn set_response(invoke: u8, result: AccessResult) -> Vec<u8> {
    vec![
        ApduTag::SetResponse.code(),
        0x01,
        invoke_byte(invoke),
        result.code(),
    ]
}

/// `Set-Response-Datablock`: block `block` taken.
pub fn set_block_response(invoke: u8, block: u32) -> Vec<u8> {
    let mut out = vec![ApduTag::SetResponse.code(), 0x02, invoke_byte(invoke)];
    out.extend_from_slice(&block.to_be_bytes());
    out
}

/// `Set-Response-Last-Datablock`.
pub fn set_last_response(invoke: u8, result: AccessResult, block: u32) -> Vec<u8> {
    let mut out = vec![
        ApduTag::SetResponse.code(),
        0x03,
        invoke_byte(invoke),
        result.code(),
    ];
    out.extend_from_slice(&block.to_be_bytes());
    out
}

/// `Action-Response-Next-Pblock`: block `block` taken.
pub fn action_block_response(invoke: u8, block: u32) -> Vec<u8> {
    let mut out = vec![ApduTag::ActionResponse.code(), 0x04, invoke_byte(invoke)];
    out.extend_from_slice(&block.to_be_bytes());
    out
}

/// `Action-Response-Normal`.
pub fn action_response(invoke: u8, result: ActionResult, data: Option<&GetResult>) -> Vec<u8> {
    let mut out = vec![
        ApduTag::ActionResponse.code(),
        0x01,
        invoke_byte(invoke),
        result.code(),
    ];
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
pub fn exception(state: StateError, service: ExceptionService) -> Vec<u8> {
    vec![
        ApduTag::ExceptionResponse.code(),
        state.code(),
        service.code(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clock() -> AttrRef {
        AttrRef::new(ClassId::CLOCK, Obis::CLOCK, 2)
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
                result: Err(Refusal::from(AccessResult::ObjectUndefined))
            }
        );
        assert_eq!(Refusal::of(4).to_string(), "object-undefined");
        assert_eq!(Refusal::of(77).to_string(), "data-access-result 77");
        assert_eq!(Refusal::of(77).code(), 77);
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
        let attrs = [
            clock(),
            AttrRef::new(ClassId::REGISTER, Obis([1, 0, 1, 8, 0, 255]), 2),
        ];
        let req = get_with_list(5, &attrs);
        assert_eq!(&req[..4], &[0xC0, 0x03, 0xC5, 0x02]);
        assert_eq!(
            parse_request(&req).unwrap(),
            Request::GetList {
                invoke: 5,
                attrs: attrs.to_vec()
            }
        );
        let results = vec![
            Ok(Data::Unsigned(1)),
            Err(Refusal::from(AccessResult::ReadWriteDenied)),
        ];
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
            parse_response(&set_response(2, AccessResult::Success)).unwrap(),
            Response::Set {
                invoke: 2,
                result: Ok(AccessResult::Success)
            }
        );
        // remote_disconnect of the disconnect control (Green Book):
        // C3 01 C1 00 46 00 00 60 03 0A FF 01 01 0F 00
        let m = MethodRef::new(ClassId::DISCONNECT_CONTROL, Obis([0, 0, 96, 3, 10, 255]), 1);
        let req = action_normal(1, &m, Some(&Data::Integer(0)));
        assert_eq!(
            req,
            [
                0xC3, 0x01, 0xC1, 0x00, 0x46, 0x00, 0x00, 0x60, 0x03, 0x0A, 0xFF, 0x01, 0x01, 0x0F,
                0x00
            ]
        );
        assert_eq!(
            parse_response(&action_response(1, ActionResult::Success, None)).unwrap(),
            Response::Action {
                invoke: 1,
                result: Ok(ActionResult::Success),
                data: None
            }
        );
        let d = Some(Ok(Data::Bool(true)));
        assert_eq!(
            parse_response(&action_response(1, ActionResult::Success, d.as_ref())).unwrap(),
            Response::Action {
                invoke: 1,
                result: Ok(ActionResult::Success),
                data: d
            }
        );
        let e = Exception::new(
            StateError::ServiceNotAllowed,
            ExceptionService::ServiceNotSupported,
        );
        assert_eq!(
            parse_response(&exception(
                StateError::ServiceNotAllowed,
                ExceptionService::ServiceNotSupported
            ))
            .unwrap(),
            Response::Exception(e)
        );
        assert_eq!(
            e.to_string(),
            "exception: service-not-allowed, service-not-supported"
        );
        let Response::Exception(odd) = parse_response(&[0xD8, 9, 0]).unwrap() else {
            panic!()
        };
        assert_eq!(odd.to_string(), "exception: state-error 9, service-error 0");
        let Response::ServiceError(se) = parse_response(&[0x0E, 6, 5, 3]).unwrap() else {
            panic!()
        };
        assert_eq!(se.to_string(), "confirmed service error write/access/3");
        assert_eq!(
            parse_response(&[0x0F, 0]).unwrap(),
            Response::Other(Ok(ApduTag::DataNotification))
        );
    }

    /// A Set and an Action of 100 octets in blocks as Gurux DLMS
    /// (`gurux_dlms` 1.0.208 for Python, `GXDLMSClient::write`/`method`
    /// with a PDU of 64) sends them over the wrapper: the same octets.
    #[test]
    fn long_requests_as_gurux_sends_them() {
        let attr = AttrRef::new(ClassId::DATA, Obis([0, 0, 96, 1, 0, 255]), 2);
        let value = Data::OctetString((0u8..100).collect());
        let raw = value.to_bytes();
        let (a, b, c) = (&raw[..45], &raw[45..100], &raw[100..]);
        let hex = |v: Vec<u8>| wyrm_core::hex::encode(v);
        assert_eq!(
            hex(set_first_block(1, &attr, false, 1, a)),
            "c102c100010000600100ff020000000000012d0964000102030405060708090a0b0c0d0e0f\
             101112131415161718191a1b1c1d1e1f202122232425262728292a"
        );
        assert_eq!(
            hex(set_block(1, false, 2, b)),
            "c103c10000000002372b2c2d2e2f303132333435363738393a3b3c3d3e3f40414243444546\
             4748494a4b4c4d4e4f505152535455565758595a5b5c5d5e5f6061"
        );
        assert_eq!(hex(set_block(1, true, 3, c)), "c103c10100000003026263");
        let method = MethodRef::new(ClassId::DATA, Obis([0, 0, 96, 1, 0, 255]), 1);
        assert_eq!(
            hex(action_first_block(1, &method, false, 1, &raw[..46])),
            "c304c100010000600100ff0100000000012e0964000102030405060708090a0b0c0d0e0f10\
             1112131415161718191a1b1c1d1e1f202122232425262728292a2b"
        );
        // and a server reads them back
        let Ok(Request::FirstBlock {
            invoke: 1,
            target: Target::Set(got),
            last: false,
            block: 1,
            raw: part,
        }) = parse_request(&set_first_block(1, &attr, false, 1, a))
        else {
            panic!("first block")
        };
        assert_eq!((got, part.as_slice()), (attr, a));
        assert!(matches!(
            parse_request(&action_block(2, true, 2, b)),
            Ok(Request::Block {
                invoke: 2,
                set: false,
                last: true,
                block: 2,
                ..
            })
        ));
        // the meter's answers
        assert_eq!(
            parse_response(&set_block_response(1, 2)),
            Ok(Response::SetBlock {
                invoke: 1,
                block: 2
            })
        );
        assert_eq!(
            parse_response(&set_last_response(1, AccessResult::Success, 3)),
            Ok(Response::SetLast {
                invoke: 1,
                result: Ok(AccessResult::Success),
                block: 3
            })
        );
        assert_eq!(
            parse_response(&action_block_response(4, 1)),
            Ok(Response::ActionBlock {
                invoke: 4,
                block: 1
            })
        );
    }
}
