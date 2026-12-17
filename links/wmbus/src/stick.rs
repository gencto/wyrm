//! What a receiver hands over and how it is told what to hear: the host
//! protocols of the IMST iM871A (WiMOD HCI, 57 600 Bd) and the Amber /
//! Würth AMB8465 (command mode, 9 600 Bd), and plain lines of hex
//! telegrams (`rtl_wmbus` output, or one telegram per line).
//!
//! Each [`Decoder`] takes bytes as they come ([`Decoder::push`]) and gives
//! whole messages ([`Decoder::message`]); a byte that starts no message is
//! dropped and counted, so a decoder finds the next message after noise.
//! A message is a telegram the radio heard ([`Heard`]: the frame from its
//! L field, CRCs cut, and the RSSI when the stick gives one) or the
//! stick's answer to a request ([`Message::Reply`]).

use wyrm_link_sdk::ParamEnum;

/// Most bytes kept while a message is incomplete.
const MAX_BUFFER: usize = 4096;

/// The radio modes a receiver listens in (EN 13757-4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, ParamEnum)]
pub enum LinkMode {
    /// T1: frequent transmit, 868.95 MHz, 3 of 6 coding, format A.
    T1,
    /// C1: compact, 868.95 MHz, formats A and B.
    C1,
    /// C1 and T1 at once (iM871A firmware 1.4 and later, AMB8465 C2/T2 other).
    #[param(name = "c1_t1")]
    C1T1,
    /// S1: stationary, 868.3 MHz, long preamble.
    S1,
}

/// A telegram the radio heard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heard {
    /// The frame from its L field (CRCs may still be there: see
    /// `frame::without_crcs`).
    pub frame: Vec<u8>,
    /// Signal strength in dBm, when the stick gives it.
    pub rssi: Option<i16>,
}

/// A whole message from a receiver.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    Heard(Heard),
    /// The stick's answer: its message id and payload.
    Reply {
        id: u8,
        payload: Vec<u8>,
    },
}

/// What the stick is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Im871a,
    /// `rssi`: the stick appends the RSSI to a telegram (its parameter 69).
    Amb8465 {
        rssi: bool,
    },
    Hex,
}

/// Bytes from a receiver, decoded as they come.
#[derive(Debug)]
pub struct Decoder {
    kind: Kind,
    buf: Vec<u8>,
    /// Bytes dropped as noise or broken messages.
    pub dropped: u64,
}

impl Decoder {
    pub fn new(kind: Kind) -> Decoder {
        Decoder {
            kind,
            buf: Vec::new(),
            dropped: 0,
        }
    }

    /// The AMB8465 appends the RSSI or not (read from the stick at open).
    pub fn set_amb_rssi(&mut self, rssi: bool) {
        if let Kind::Amb8465 { .. } = self.kind {
            self.kind = Kind::Amb8465 { rssi };
        }
    }

    pub fn push(&mut self, bytes: &[u8]) {
        self.buf.extend_from_slice(bytes);
        if self.buf.len() > MAX_BUFFER {
            let cut = self.buf.len() - MAX_BUFFER;
            self.drop_front(cut);
        }
    }

    fn drop_front(&mut self, n: usize) {
        let n = n.min(self.buf.len());
        self.buf.drain(..n);
        self.dropped += u64::try_from(n).unwrap_or(u64::MAX);
    }

    /// The next whole message, if the bytes so far hold one.
    pub fn message(&mut self) -> Option<Message> {
        loop {
            let step = match self.kind {
                Kind::Im871a => im871a::step(&self.buf),
                Kind::Amb8465 { rssi } => amb8465::step(&self.buf, rssi),
                Kind::Hex => hex_line::step(&self.buf),
            };
            match step {
                Step::Need => return None,
                Step::Noise(n) => self.drop_front(n.max(1)),
                Step::Done(used, msg) => {
                    self.buf.drain(..used.min(self.buf.len()));
                    match msg {
                        Some(m) => return Some(m),
                        None => continue,
                    }
                }
            }
        }
    }
}

/// What a decoder makes of the start of its buffer.
enum Step {
    /// More bytes are needed.
    Need,
    /// The first `n` bytes start no message: drop them.
    Noise(usize),
    /// A message of `n` bytes (none: one to skip).
    Done(usize, Option<Message>),
}

/// The IMST iM871A (and iM170A): WiMOD HCI frames.
pub mod im871a {
    use super::{Heard, LinkMode, Message, Step};

    const SOF: u8 = 0xA5;
    pub const DEVMGMT: u8 = 0x01;
    pub const RADIOLINK: u8 = 0x02;
    pub const PING_REQ: u8 = 0x01;
    pub const PING_RSP: u8 = 0x02;
    pub const SET_CONFIG_REQ: u8 = 0x03;
    pub const SET_CONFIG_RSP: u8 = 0x04;
    pub const DEVICEINFO_REQ: u8 = 0x0F;
    pub const DEVICEINFO_RSP: u8 = 0x10;
    pub const WMBUSMSG_IND: u8 = 0x03;
    /// Control bits of the first byte's high nibble.
    const TIMESTAMP: u8 = 0x2;
    const RSSI: u8 = 0x4;
    const CRC: u8 = 0x8;
    /// The first firmware that hears C1 and T1 at once.
    pub const FIRMWARE_C_AND_T: u8 = 0x14;

    /// The stick's code of a link mode (its HCI manual, table "link modes").
    pub fn mode_code(m: LinkMode) -> u8 {
        match m {
            LinkMode::S1 => 0,
            LinkMode::T1 => 3,
            LinkMode::C1 => 7,
            LinkMode::C1T1 => 10,
        }
    }

    /// CRC-16/CCITT as the HCI computes it (reflected 0x8408, initial
    /// FFFF), not yet inverted.
    pub fn crc(bytes: &[u8]) -> u16 {
        let mut crc: u16 = 0xFFFF;
        for &b in bytes {
            let mut b = b;
            for _ in 0..8 {
                crc = if (u16::from(b) ^ crc) & 1 != 0 {
                    (crc >> 1) ^ 0x8408
                } else {
                    crc >> 1
                };
                b >>= 1;
            }
        }
        crc
    }

    /// A request to the stick (without the optional CRC).
    pub fn request(endpoint: u8, id: u8, payload: &[u8]) -> Vec<u8> {
        let mut out = vec![
            SOF,
            endpoint,
            id,
            u8::try_from(payload.len()).unwrap_or(u8::MAX),
        ];
        out.extend_from_slice(payload);
        out
    }

    /// Set the link mode for receiving, the RSSI on and the timestamp off
    /// (in RAM: the stick forgets it at a power cycle).
    pub fn set_config(mode: LinkMode) -> Vec<u8> {
        // [store in RAM][IIFlag1: radio mode][mode][IIFlag2: RSSI + RTC][RSSI on][RTC off]
        request(
            DEVMGMT,
            SET_CONFIG_REQ,
            &[0x00, 0x02, mode_code(mode), 0x30, 0x01, 0x00],
        )
    }

    /// The RSSI byte in dBm (a coarse line of the stick's chart).
    pub fn dbm(rssi: u8) -> i16 {
        if rssi >= 230 {
            return 0;
        }
        -100 + (i16::from(rssi) - 45) / 2
    }

    /// A message from the stick (with the bits a test or the simulator
    /// sets): RSSI appended when `rssi` is given, a CRC when `crc`.
    pub fn message(
        endpoint: u8,
        id: u8,
        payload: &[u8],
        rssi: Option<u8>,
        crc_on: bool,
    ) -> Vec<u8> {
        let mut ctrl = 0;
        if rssi.is_some() {
            ctrl |= RSSI;
        }
        if crc_on {
            ctrl |= CRC;
        }
        let mut out = vec![
            SOF,
            (ctrl << 4) | endpoint,
            id,
            u8::try_from(payload.len()).unwrap_or(u8::MAX),
        ];
        out.extend_from_slice(payload);
        out.extend(rssi);
        if crc_on {
            let c = !crc(out.get(1..).unwrap_or_default());
            out.extend_from_slice(&c.to_le_bytes());
        }
        out
    }

    pub(super) fn step(b: &[u8]) -> Step {
        let Some(&first) = b.first() else {
            return Step::Need;
        };
        if first != SOF {
            let n = b.iter().position(|&x| x == SOF).unwrap_or(b.len());
            return Step::Noise(n);
        }
        let [_, ctl, id, len, ..] = *b else {
            return Step::Need;
        };
        let bits = ctl >> 4;
        let endpoint = ctl & 0x0F;
        if bits & 0x1 != 0 || !(1..=4).contains(&endpoint) {
            return Step::Noise(1);
        }
        let len = usize::from(len);
        let extra = if bits & TIMESTAMP != 0 { 4 } else { 0 }
            + if bits & RSSI != 0 { 1 } else { 0 }
            + if bits & CRC != 0 { 2 } else { 0 };
        let total = 4 + len + extra;
        let Some(whole) = b.get(..total) else {
            return Step::Need;
        };
        if bits & CRC != 0 {
            let (body, c) = whole.split_at(total - 2);
            let got = c.first().copied().map(u16::from).unwrap_or(0)
                | c.get(1).copied().map(u16::from).unwrap_or(0) << 8;
            if !crc(body.get(1..).unwrap_or_default()) != got {
                return Step::Noise(1);
            }
        }
        let payload = whole.get(4..4 + len).unwrap_or_default();
        let rssi = (bits & RSSI != 0)
            .then(|| whole.get(4 + len + if bits & TIMESTAMP != 0 { 4 } else { 0 }))
            .flatten()
            .map(|&r| dbm(r));
        let msg = if endpoint == RADIOLINK && id == WMBUSMSG_IND {
            // the payload is the frame without its L field
            let mut frame = Vec::with_capacity(len + 1);
            frame.push(u8::try_from(len).unwrap_or(u8::MAX));
            frame.extend_from_slice(payload);
            Some(Message::Heard(Heard { frame, rssi }))
        } else if endpoint == DEVMGMT {
            Some(Message::Reply {
                id,
                payload: payload.to_vec(),
            })
        } else {
            None
        };
        Step::Done(total, msg)
    }
}

/// The Amber / Würth Elektronik AMB8465 (and AMB8665): command mode
/// frames `FF cmd len payload cs`, or plain telegrams when its parameter
/// `UART_CMD_Out_Enable` is off.
pub mod amb8465 {
    use super::{Heard, LinkMode, Message, Step};
    use crate::frame::Control;

    pub const SOF: u8 = 0xFF;
    pub const DATA_IND: u8 = 0x03;
    pub const SET_MODE_REQ: u8 = 0x04;
    pub const GET_REQ: u8 = 0x0A;
    /// A reply's id: the request's with this bit.
    pub const REPLY: u8 = 0x80;
    /// Parameter offsets of the stick's memory (its manual, table 9).
    pub const PARAM_CMD_OUT: usize = 5;
    pub const PARAM_RSSI: usize = 69;

    /// The stick's code of a receive mode.
    pub fn mode_code(m: LinkMode) -> u8 {
        match m {
            // S2: collector, hears S1 and S1-m
            LinkMode::S1 => 0x03,
            // T2 other: collector, hears T1
            LinkMode::T1 => 0x08,
            // C2/T2 other: collector, hears C and T
            LinkMode::C1 | LinkMode::C1T1 => 0x09,
        }
    }

    fn xor(bytes: &[u8]) -> u8 {
        bytes.iter().fold(0, |a, b| a ^ b)
    }

    /// A command frame.
    pub fn command(cmd: u8, payload: &[u8]) -> Vec<u8> {
        let mut out = vec![SOF, cmd, u8::try_from(payload.len()).unwrap_or(u8::MAX)];
        out.extend_from_slice(payload);
        out.push(xor(&out));
        out
    }

    /// Set the receive mode (in RAM: `CMD_SET_MODE_REQ` is volatile).
    pub fn set_mode(mode: LinkMode) -> Vec<u8> {
        command(SET_MODE_REQ, &[mode_code(mode)])
    }

    /// Read the parameters 0..128 (`CMD_GET_REQ`).
    pub fn get_params() -> Vec<u8> {
        command(GET_REQ, &[0x00, 0x80])
    }

    /// The RSSI byte in dBm (the stick's manual: two's complement, half
    /// dB steps, offset −74).
    pub fn dbm(rssi: u8) -> i16 {
        let r = i16::from(rssi);
        if rssi >= 128 {
            (r - 256) / 2 - 74
        } else {
            r / 2 - 74
        }
    }

    pub(super) fn step(b: &[u8], rssi: bool) -> Step {
        let Some(&first) = b.first() else {
            return Step::Need;
        };
        if first == SOF {
            let [_, cmd, len, ..] = *b else {
                return Step::Need;
            };
            let len = usize::from(len);
            let total = 4 + len;
            let Some(whole) = b.get(..total) else {
                return Step::Need;
            };
            let (body, cs) = whole.split_at(total - 1);
            if cs.first() != Some(&xor(body)) {
                return Step::Noise(1);
            }
            let payload = body.get(3..).unwrap_or_default();
            let msg = if cmd == DATA_IND {
                let (frame, r) = match (rssi, payload.split_last()) {
                    (true, Some((r, f))) => (f, Some(dbm(*r))),
                    _ => (payload, None),
                };
                let mut out = Vec::with_capacity(frame.len() + 1);
                out.push(u8::try_from(frame.len()).unwrap_or(u8::MAX));
                out.extend_from_slice(frame);
                Message::Heard(Heard {
                    frame: out,
                    rssi: r,
                })
            } else {
                Message::Reply {
                    id: cmd,
                    payload: payload.to_vec(),
                }
            };
            return Step::Done(total, Some(msg));
        }
        // a plain telegram: L, then a C field of a meter
        let l = usize::from(first);
        match b.get(1) {
            None => return Step::Need,
            Some(&c) if l < 10 || !Control::of(c).from_meter() => return Step::Noise(1),
            Some(_) => {}
        }
        let total = 1 + l + usize::from(rssi);
        let Some(whole) = b.get(..total) else {
            return Step::Need;
        };
        let (frame, r) = if rssi {
            let (f, r) = whole.split_at(total - 1);
            (f, r.first().map(|&r| dbm(r)))
        } else {
            (whole, None)
        };
        Step::Done(
            total,
            Some(Message::Heard(Heard {
                frame: frame.to_vec(),
                rssi: r,
            })),
        )
    }
}

/// Lines of hex telegrams: `rtl_wmbus` output
/// (`T1;1;1;<time>;<rssi>;<rssi>;<id>;0x<frame>`), or a telegram per line
/// (spaces allowed). Lines that hold none are skipped.
pub mod hex_line {
    use super::{Heard, Message, Step};

    /// The longest line taken.
    const MAX_LINE: usize = 2048;

    pub(super) fn step(b: &[u8]) -> Step {
        let Some(end) = b.iter().position(|&c| c == b'\n') else {
            return if b.len() > MAX_LINE {
                Step::Noise(b.len())
            } else {
                Step::Need
            };
        };
        let line = String::from_utf8_lossy(b.get(..end).unwrap_or_default());
        Step::Done(end + 1, parse(&line).map(Message::Heard))
    }

    /// The telegram of one line.
    pub fn parse(line: &str) -> Option<Heard> {
        let line = line.trim();
        let last = line.rsplit(';').next()?;
        let data = last.strip_prefix("0x").unwrap_or(last);
        let digits: String = data.chars().filter(|c| !c.is_whitespace()).collect();
        let frame = wyrm_core::hex::decode(&digits)?;
        (frame.len() > 10).then_some(Heard { frame, rssi: None })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: &str =
        "2A442D2C998734761B168D2091D37CAC21E1D68CDAFFCD3DC452BD802913FF7B1706CA9E355D6C2701CC24";

    fn hex(s: &str) -> Vec<u8> {
        wyrm_core::hex::decode(&s.replace(' ', "")).unwrap()
    }

    #[test]
    fn im871a_telegram_with_rssi_and_crc_after_noise() {
        let t = hex(T);
        let msg = im871a::message(
            im871a::RADIOLINK,
            im871a::WMBUSMSG_IND,
            &t[1..],
            Some(205),
            true,
        );
        let mut d = Decoder::new(Kind::Im871a);
        d.push(&[0x00, 0x13]);
        d.push(&msg[..7]);
        assert_eq!(d.message(), None);
        d.push(&msg[7..]);
        assert_eq!(
            d.message(),
            Some(Message::Heard(Heard {
                frame: t.clone(),
                rssi: Some(-20)
            }))
        );
        assert_eq!(d.dropped, 2);
        assert_eq!(d.message(), None);
        // a broken CRC: the message is noise
        let mut bad = msg.clone();
        bad[10] ^= 1;
        d.push(&bad);
        d.push(&im871a::message(
            im871a::DEVMGMT,
            im871a::PING_RSP,
            &[],
            None,
            false,
        ));
        assert_eq!(
            d.message(),
            Some(Message::Reply {
                id: im871a::PING_RSP,
                payload: vec![]
            })
        );
    }

    #[test]
    fn im871a_set_config_bytes() {
        assert_eq!(
            im871a::set_config(LinkMode::C1T1),
            hex("A5 01 03 06 00 02 0A 30 01 00")
        );
        assert_eq!(im871a::dbm(45), -100);
        assert_eq!(im871a::dbm(250), 0);
    }

    #[test]
    fn amb8465_command_and_plain_telegrams() {
        let t = hex(T);
        let mut payload = t[1..].to_vec();
        payload.push(0xF0); // RSSI: -16 → -82 dBm
        let cmd = amb8465::command(amb8465::DATA_IND, &payload);
        let mut d = Decoder::new(Kind::Amb8465 { rssi: true });
        d.push(&cmd);
        assert_eq!(
            d.message(),
            Some(Message::Heard(Heard {
                frame: t.clone(),
                rssi: Some(-82)
            }))
        );
        // plain mode: L C ... then the RSSI
        let mut plain = t.clone();
        plain.push(0x10);
        d.push(&[0x01, 0x02]);
        d.push(&plain);
        assert_eq!(
            d.message(),
            Some(Message::Heard(Heard {
                frame: t.clone(),
                rssi: Some(-66)
            }))
        );
        assert_eq!(amb8465::get_params(), hex("FF 0A 02 00 80 77"));
        assert_eq!(amb8465::set_mode(LinkMode::T1), hex("FF 04 01 08 F2"));
    }

    #[test]
    fn hex_lines_of_rtl_wmbus_and_plain() {
        let mut d = Decoder::new(Kind::Hex);
        d.push(format!("C1;1;1;2020-01-23 10:25:13.000;97;148;76348799;0x{T}\n").as_bytes());
        d.push(b"not a telegram\n");
        d.push(format!("{}\r\n", T.to_lowercase()).as_bytes());
        let t = hex(T);
        for _ in 0..2 {
            assert_eq!(
                d.message(),
                Some(Message::Heard(Heard {
                    frame: t.clone(),
                    rssi: None
                }))
            );
        }
        assert_eq!(d.message(), None);
    }
}
