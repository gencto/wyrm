//! The SDO client of CiA 301 §7.2.4, expedited and segmented, as a pure
//! state machine: [`Client::start`] gives the first request, every answer
//! of the server goes to [`Client::on_answer`], which gives the next
//! request or the end. The bus does the sending and the waiting.
//! Block transfer is not done.

use std::fmt;
use wyrm_core::hex::encode_upper as hex;

/// Most bytes one upload takes.
pub const MAX_BYTES: usize = 65_536;

/// Abort code: toggle bit not alternated.
pub const ABORT_TOGGLE: u32 = 0x0503_0000;
/// Abort code: SDO protocol timed out.
pub const ABORT_TIMEOUT: u32 = 0x0504_0000;
/// Abort code: client/server command specifier not valid or unknown.
pub const ABORT_COMMAND: u32 = 0x0504_0001;
/// Abort code: out of memory (an upload past [`MAX_BYTES`]).
pub const ABORT_MEMORY: u32 = 0x0504_0005;

/// Why a transfer ended without its data.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SdoError {
    /// The server aborted it.
    #[error("SDO abort 0x{0:08X}: {text}", text = abort_text(*.0))]
    Abort(u32),
    /// The server's answer broke the protocol: the client aborts with
    /// the code.
    #[error("SDO: {why}")]
    Protocol { code: u32, why: String },
    /// No answer in time.
    #[error("SDO: no answer from node {0}")]
    Timeout(u8),
    /// Another transfer to the node is under way.
    #[error("SDO: another transfer to node {0} is under way")]
    Busy(u8),
    /// The request was not sent.
    #[error("{0}")]
    Send(String),
}

/// What an abort code says (CiA 301 table 22).
pub fn abort_text(code: u32) -> &'static str {
    match code {
        0x0503_0000 => "toggle bit not alternated",
        0x0504_0000 => "SDO protocol timed out",
        0x0504_0001 => "client/server command specifier not valid or unknown",
        0x0504_0002 => "invalid block size",
        0x0504_0003 => "invalid sequence number",
        0x0504_0004 => "CRC error",
        0x0504_0005 => "out of memory",
        0x0601_0000 => "unsupported access to an object",
        0x0601_0001 => "attempt to read a write only object",
        0x0601_0002 => "attempt to write a read only object",
        0x0602_0000 => "object does not exist in the object dictionary",
        0x0604_0041 => "object cannot be mapped to the PDO",
        0x0604_0042 => "the mapped objects would exceed the PDO length",
        0x0604_0043 => "general parameter incompatibility",
        0x0604_0047 => "general internal incompatibility in the device",
        0x0606_0000 => "access failed due to a hardware error",
        0x0607_0010 => "data type does not match, length of service parameter does not match",
        0x0607_0012 => "data type does not match, length of service parameter too high",
        0x0607_0013 => "data type does not match, length of service parameter too low",
        0x0609_0011 => "sub-index does not exist",
        0x0609_0030 => "invalid value for parameter",
        0x0609_0031 => "value of parameter written too high",
        0x0609_0032 => "value of parameter written too low",
        0x0609_0036 => "maximum value is less than minimum value",
        0x060A_0023 => "resource not available: SDO connection",
        0x0800_0000 => "general error",
        0x0800_0020 => "data cannot be transferred or stored to the application",
        0x0800_0021 => "data cannot be transferred or stored because of local control",
        0x0800_0022 => "data cannot be transferred or stored because of the present device state",
        0x0800_0023 => "object dictionary dynamic generation fails or no object dictionary",
        0x0800_0024 => "no data available",
        _ => "unknown abort code",
    }
}

/// The next thing to do after an answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Send this request and wait for the next answer.
    Send([u8; 8]),
    /// The transfer is over: the uploaded bytes (empty for a download).
    Done(Vec<u8>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Phase {
    Initiate,
    Segments,
}

/// One transfer to one object.
#[derive(Debug, Clone)]
pub struct Client {
    index: u16,
    sub: u8,
    /// `Some`: a download of these bytes.
    down: Option<Vec<u8>>,
    phase: Phase,
    toggle: bool,
    /// Upload: what came; download: bytes sent so far.
    buf: Vec<u8>,
    sent: usize,
    size: Option<usize>,
}

/// The abort request the client sends with `code`.
pub fn abort(index: u16, sub: u8, code: u32) -> [u8; 8] {
    let [lo, hi] = index.to_le_bytes();
    let [c0, c1, c2, c3] = code.to_le_bytes();
    [0x80, lo, hi, sub, c0, c1, c2, c3]
}

fn mux(index: u16, sub: u8) -> [u8; 3] {
    let [lo, hi] = index.to_le_bytes();
    [lo, hi, sub]
}

fn protocol(code: u32, why: impl Into<String>) -> SdoError {
    SdoError::Protocol {
        code,
        why: why.into(),
    }
}

impl Client {
    pub fn upload(index: u16, sub: u8) -> Client {
        Client {
            index,
            sub,
            down: None,
            phase: Phase::Initiate,
            toggle: false,
            buf: Vec::new(),
            sent: 0,
            size: None,
        }
    }

    pub fn download(index: u16, sub: u8, data: Vec<u8>) -> Client {
        Client {
            down: Some(data),
            ..Client::upload(index, sub)
        }
    }

    pub fn index(&self) -> u16 {
        self.index
    }

    pub fn sub(&self) -> u8 {
        self.sub
    }

    /// The first request.
    pub fn start(&self) -> [u8; 8] {
        let [lo, hi, sub] = mux(self.index, self.sub);
        match &self.down {
            None => [0x40, lo, hi, sub, 0, 0, 0, 0],
            Some(d) if !d.is_empty() && d.len() <= 4 => {
                // expedited, size indicated: n = 4 - len unused bytes
                let n = u8::try_from(4 - d.len()).unwrap_or(0);
                let mut out = [0x23 | (n << 2), lo, hi, sub, 0, 0, 0, 0];
                for (o, b) in out.iter_mut().skip(4).zip(d) {
                    *o = *b;
                }
                out
            }
            Some(d) => {
                let [s0, s1, s2, s3] = u32::try_from(d.len()).unwrap_or(u32::MAX).to_le_bytes();
                [0x21, lo, hi, sub, s0, s1, s2, s3]
            }
        }
    }

    /// The server's answer `r` (8 bytes of an SDO frame).
    pub fn on_answer(&mut self, r: &[u8]) -> Result<Step, SdoError> {
        let Some(&cs) = r.first() else {
            return Err(protocol(ABORT_COMMAND, "an empty answer"));
        };
        if cs >> 5 == 4 {
            let code = r
                .get(4..8)
                .and_then(|b| b.try_into().ok())
                .map_or(0, u32::from_le_bytes);
            return Err(SdoError::Abort(code));
        }
        if r.len() < 8 {
            return Err(protocol(ABORT_COMMAND, "an answer shorter than 8 bytes"));
        }
        match (self.down.is_some(), &self.phase) {
            (false, Phase::Initiate) => self.upload_initiated(cs, r),
            (false, Phase::Segments) => self.upload_segment(cs, r),
            (true, Phase::Initiate) => self.download_initiated(cs, r),
            (true, Phase::Segments) => self.download_segment(cs),
        }
    }

    fn check_mux(&self, r: &[u8]) -> Result<(), SdoError> {
        if r.get(1..4) != Some(&mux(self.index, self.sub)[..]) {
            return Err(protocol(ABORT_COMMAND, "the answer names another object"));
        }
        Ok(())
    }

    fn segment_request(&self) -> [u8; 8] {
        [0x60 | (u8::from(self.toggle) << 4), 0, 0, 0, 0, 0, 0, 0]
    }

    fn upload_initiated(&mut self, cs: u8, r: &[u8]) -> Result<Step, SdoError> {
        if cs >> 5 != 2 {
            return Err(protocol(
                ABORT_COMMAND,
                format!("answer 0x{} to an upload", hex([cs])),
            ));
        }
        self.check_mux(r)?;
        let expedited = cs & 0x02 != 0;
        let sized = cs & 0x01 != 0;
        let data = r.get(4..8).unwrap_or(&[]);
        if expedited {
            let n = if sized {
                usize::from((cs >> 2) & 0x03)
            } else {
                0
            };
            return Ok(Step::Done(data.get(..4 - n).unwrap_or(data).to_vec()));
        }
        if sized {
            let size = data
                .try_into()
                .map(u32::from_le_bytes)
                .ok()
                .and_then(|s| usize::try_from(s).ok())
                .unwrap_or(usize::MAX);
            if size > MAX_BYTES {
                return Err(protocol(
                    ABORT_MEMORY,
                    format!("{size} bytes, more than {MAX_BYTES}"),
                ));
            }
            self.size = Some(size);
        }
        self.phase = Phase::Segments;
        Ok(Step::Send(self.segment_request()))
    }

    fn upload_segment(&mut self, cs: u8, r: &[u8]) -> Result<Step, SdoError> {
        if cs >> 5 != 0 {
            return Err(protocol(
                ABORT_COMMAND,
                format!("answer 0x{} to a segment", hex([cs])),
            ));
        }
        if (cs & 0x10 != 0) != self.toggle {
            return Err(protocol(ABORT_TOGGLE, "toggle bit not alternated"));
        }
        let unused = usize::from((cs >> 1) & 0x07);
        let last = cs & 0x01 != 0;
        let data = r.get(1..8 - unused).unwrap_or(&[]);
        if self.buf.len() + data.len() > MAX_BYTES {
            return Err(protocol(
                ABORT_MEMORY,
                format!("more than {MAX_BYTES} bytes"),
            ));
        }
        self.buf.extend_from_slice(data);
        if last {
            if let Some(size) = self.size {
                if size != self.buf.len() {
                    return Err(protocol(
                        ABORT_COMMAND,
                        format!("{} bytes came, {size} were told", self.buf.len()),
                    ));
                }
            }
            return Ok(Step::Done(std::mem::take(&mut self.buf)));
        }
        self.toggle = !self.toggle;
        Ok(Step::Send(self.segment_request()))
    }

    fn download_initiated(&mut self, cs: u8, r: &[u8]) -> Result<Step, SdoError> {
        if cs != 0x60 {
            return Err(protocol(
                ABORT_COMMAND,
                format!("answer 0x{} to a download", hex([cs])),
            ));
        }
        self.check_mux(r)?;
        let d = self.down.as_deref().unwrap_or(&[]);
        if !d.is_empty() && d.len() <= 4 {
            return Ok(Step::Done(Vec::new()));
        }
        self.phase = Phase::Segments;
        Ok(Step::Send(self.next_segment()))
    }

    fn next_segment(&mut self) -> [u8; 8] {
        let d = self.down.as_deref().unwrap_or(&[]);
        let rest = d.get(self.sent..).unwrap_or(&[]);
        let chunk = rest.get(..rest.len().min(7)).unwrap_or(&[]);
        let last = chunk.len() == rest.len();
        let unused = u8::try_from(7 - chunk.len()).unwrap_or(0);
        let mut out = [0u8; 8];
        out[0] = (u8::from(self.toggle) << 4) | (unused << 1) | u8::from(last);
        for (o, b) in out.iter_mut().skip(1).zip(chunk) {
            *o = *b;
        }
        self.sent += chunk.len();
        out
    }

    fn download_segment(&mut self, cs: u8) -> Result<Step, SdoError> {
        if cs & 0xE0 != 0x20 {
            return Err(protocol(
                ABORT_COMMAND,
                format!("answer 0x{} to a segment", hex([cs])),
            ));
        }
        if (cs & 0x10 != 0) != self.toggle {
            return Err(protocol(ABORT_TOGGLE, "toggle bit not alternated"));
        }
        let total = self.down.as_ref().map_or(0, Vec::len);
        if self.sent >= total {
            return Ok(Step::Done(Vec::new()));
        }
        self.toggle = !self.toggle;
        Ok(Step::Send(self.next_segment()))
    }
}

/// The server side of one object, for the simulator and the tests: the
/// answers a CiA 301 server gives to the requests of [`Client`].
#[derive(Debug, Default, Clone)]
pub struct Server {
    /// An upload under way: the data and how much is sent.
    upload: Option<(Vec<u8>, usize, bool)>,
    /// A download under way: object, bytes so far, toggle.
    download: Option<(u16, u8, Vec<u8>, bool)>,
}

/// What the server does with a request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Served {
    /// Answer with this.
    Answer([u8; 8]),
    /// A download is complete: store the bytes, then answer.
    Stored {
        index: u16,
        sub: u8,
        data: Vec<u8>,
        answer: [u8; 8],
    },
}

impl Server {
    /// Answer `req`; `read(index, sub)` is the object's value or an abort
    /// code, `writable(index, sub)` an abort code when it may not be
    /// written.
    pub fn on_request(
        &mut self,
        req: &[u8],
        read: impl Fn(u16, u8) -> Result<Vec<u8>, u32>,
        writable: impl Fn(u16, u8) -> Result<(), u32>,
    ) -> Option<Served> {
        let cs = *req.first()?;
        let index = u16::from_le_bytes([*req.get(1)?, *req.get(2)?]);
        let sub = *req.get(3)?;
        let ab = |code| Some(Served::Answer(abort(index, sub, code)));
        match cs >> 5 {
            2 => {
                let data = match read(index, sub) {
                    Ok(d) => d,
                    Err(code) => return ab(code),
                };
                let [lo, hi, s] = mux(index, sub);
                if data.len() <= 4 && !data.is_empty() {
                    let n = u8::try_from(4 - data.len()).unwrap_or(0);
                    let mut out = [0x43 | (n << 2), lo, hi, s, 0, 0, 0, 0];
                    for (o, b) in out.iter_mut().skip(4).zip(&data) {
                        *o = *b;
                    }
                    return Some(Served::Answer(out));
                }
                let [s0, s1, s2, s3] = u32::try_from(data.len()).unwrap_or(0).to_le_bytes();
                self.upload = Some((data, 0, false));
                Some(Served::Answer([0x41, lo, hi, s, s0, s1, s2, s3]))
            }
            3 => {
                let (data, sent, toggle) = self.upload.as_mut()?;
                if (cs & 0x10 != 0) != *toggle {
                    let (i, s) = (0, 0);
                    self.upload = None;
                    return Some(Served::Answer(abort(i, s, ABORT_TOGGLE)));
                }
                let rest = data.get(*sent..).unwrap_or(&[]);
                let chunk = rest.get(..rest.len().min(7)).unwrap_or(&[]).to_vec();
                let last = chunk.len() == rest.len();
                let unused = u8::try_from(7 - chunk.len()).unwrap_or(0);
                let mut out = [0u8; 8];
                out[0] = (u8::from(*toggle) << 4) | (unused << 1) | u8::from(last);
                for (o, b) in out.iter_mut().skip(1).zip(&chunk) {
                    *o = *b;
                }
                *sent += chunk.len();
                *toggle = !*toggle;
                if last {
                    self.upload = None;
                }
                Some(Served::Answer(out))
            }
            1 => {
                if let Err(code) = writable(index, sub) {
                    return ab(code);
                }
                let [lo, hi, s] = mux(index, sub);
                let ok = [0x60, lo, hi, s, 0, 0, 0, 0];
                if cs & 0x02 != 0 {
                    let n = if cs & 0x01 != 0 {
                        usize::from((cs >> 2) & 0x03)
                    } else {
                        0
                    };
                    let data = req.get(4..8 - n).unwrap_or(&[]).to_vec();
                    return Some(Served::Stored {
                        index,
                        sub,
                        data,
                        answer: ok,
                    });
                }
                self.download = Some((index, sub, Vec::new(), false));
                Some(Served::Answer(ok))
            }
            0 => {
                let (index, sub, buf, toggle) = self.download.as_mut()?;
                let (index, sub) = (*index, *sub);
                if (cs & 0x10 != 0) != *toggle {
                    self.download = None;
                    return Some(Served::Answer(abort(index, sub, ABORT_TOGGLE)));
                }
                let unused = usize::from((cs >> 1) & 0x07);
                buf.extend_from_slice(req.get(1..8 - unused).unwrap_or(&[]));
                let answer = [0x20 | (u8::from(*toggle) << 4), 0, 0, 0, 0, 0, 0, 0];
                *toggle = !*toggle;
                if cs & 0x01 != 0 {
                    let data = std::mem::take(buf);
                    self.download = None;
                    return Some(Served::Stored {
                        index,
                        sub,
                        data,
                        answer,
                    });
                }
                Some(Served::Answer(answer))
            }
            4 => {
                self.upload = None;
                self.download = None;
                None
            }
            _ => ab(ABORT_COMMAND),
        }
    }
}

impl fmt::Display for Step {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Step::Send(r) => write!(f, "send {}", wyrm_core::hex::encode_upper(r)),
            Step::Done(d) => write!(f, "done {}", wyrm_core::hex::encode_upper(d)),
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic, reason = "test code")]
    use super::*;
    use std::cell::RefCell;
    use std::collections::BTreeMap;

    /// Run a client against a server holding `od`.
    fn run(
        client: &mut Client,
        od: &RefCell<BTreeMap<(u16, u8), Vec<u8>>>,
    ) -> Result<Vec<u8>, SdoError> {
        let mut server = Server::default();
        let mut req = client.start();
        for _ in 0..20_000 {
            let served = server
                .on_request(
                    &req,
                    |i, s| od.borrow().get(&(i, s)).cloned().ok_or(0x0602_0000),
                    |i, _| {
                        if i == 0x1000 {
                            Err(0x0601_0002)
                        } else {
                            Ok(())
                        }
                    },
                )
                .unwrap();
            let answer = match served {
                Served::Answer(a) => a,
                Served::Stored {
                    index,
                    sub,
                    data,
                    answer,
                } => {
                    od.borrow_mut().insert((index, sub), data);
                    answer
                }
            };
            match client.on_answer(&answer)? {
                Step::Send(next) => req = next,
                Step::Done(d) => return Ok(d),
            }
        }
        panic!("no end")
    }

    #[test]
    fn expedited_and_segmented_both_ways() {
        let od = RefCell::new(BTreeMap::from([
            ((0x1000, 0), vec![0x91, 0x01, 0x0F, 0x00]),
            ((0x1008, 0), b"WYRM test device".to_vec()),
        ]));
        assert_eq!(
            Client::upload(0x1000, 0).start(),
            [0x40, 0x00, 0x10, 0, 0, 0, 0, 0]
        );
        assert_eq!(
            run(&mut Client::upload(0x1000, 0), &od).unwrap(),
            vec![0x91, 0x01, 0x0F, 0x00]
        );
        assert_eq!(
            run(&mut Client::upload(0x1008, 0), &od).unwrap(),
            b"WYRM test device".to_vec()
        );
        // expedited download of two bytes: 0x2B
        let d = Client::download(0x6200, 1, vec![0x34, 0x12]);
        assert_eq!(d.start(), [0x2B, 0x00, 0x62, 1, 0x34, 0x12, 0, 0]);
        run(&mut Client::download(0x6200, 1, vec![0x34, 0x12]), &od).unwrap();
        assert_eq!(od.borrow()[&(0x6200, 1)], vec![0x34, 0x12]);
        let long: Vec<u8> = (0..100).collect();
        run(&mut Client::download(0x2000, 0, long.clone()), &od).unwrap();
        assert_eq!(od.borrow()[&(0x2000, 0)], long);
        assert_eq!(run(&mut Client::upload(0x2000, 0), &od).unwrap(), long);
        // exactly 7 and 14 bytes: the last segment is full
        for n in [7usize, 14] {
            let v: Vec<u8> = (0..u8::try_from(n).unwrap()).collect();
            run(&mut Client::download(0x2001, 0, v.clone()), &od).unwrap();
            assert_eq!(run(&mut Client::upload(0x2001, 0), &od).unwrap(), v);
        }
    }

    #[test]
    fn aborts_and_broken_answers() {
        let od = RefCell::new(BTreeMap::new());
        assert_eq!(
            run(&mut Client::upload(0x1234, 5), &od),
            Err(SdoError::Abort(0x0602_0000))
        );
        assert_eq!(
            SdoError::Abort(0x0602_0000).to_string(),
            "SDO abort 0x06020000: object does not exist in the object dictionary"
        );
        let mut c = Client::upload(0x1000, 0);
        assert!(matches!(
            c.on_answer(&[0x43, 0x01, 0x10, 0, 1, 2, 3, 4]),
            Err(SdoError::Protocol {
                code: ABORT_COMMAND,
                ..
            })
        ));
        let mut c = Client::upload(0x1000, 0);
        c.on_answer(&[0x41, 0x00, 0x10, 0, 20, 0, 0, 0]).unwrap();
        // toggle 1 on the first segment
        assert!(matches!(
            c.on_answer(&[0x10, 1, 2, 3, 4, 5, 6, 7]),
            Err(SdoError::Protocol {
                code: ABORT_TOGGLE,
                ..
            })
        ));
        let mut c = Client::upload(0x1000, 0);
        assert!(matches!(
            c.on_answer(&[0x41, 0x00, 0x10, 0, 0, 0, 0x10, 0]),
            Err(SdoError::Protocol {
                code: ABORT_MEMORY,
                ..
            })
        ));
        assert_eq!(
            abort(0x1000, 0, ABORT_TIMEOUT),
            [0x80, 0, 0x10, 0, 0, 0, 4, 5]
        );
    }
}
