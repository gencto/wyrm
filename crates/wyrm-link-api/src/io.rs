//! UDP sockets and serial ports of an app (ADR 0086): the types of [`Host::udp_bind`],
//! [`Host::serial_open`] and [`Host::watch`]. The WASM world has them as `wyrm:io@0.1.0`.
//!
//! [`Host::udp_bind`]: crate::Host::udp_bind
//! [`Host::serial_open`]: crate::Host::serial_open
//! [`Host::watch`]: crate::Host::watch

use core::net::IpAddr;

use crate::ConnId;

/// Largest datagram a socket sends or receives (UDP over IPv4).
pub const MAX_DATAGRAM: usize = 65_507;
/// Groups one socket may have joined.
pub const MAX_GROUPS: usize = 4;
/// Longest [`SerialSettings::quiet_us`], [`Rs485::before_us`], [`Rs485::after_us`] and gap of
/// [`crate::Host::serial_recv`].
pub const MAX_LINE_US: u32 = 1_000_000;
/// Longest [`crate::Host::serial_break`].
pub const MAX_BREAK_MS: u32 = 1_000;

/// Handle of a UDP socket opened with [`crate::Host::udp_bind`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SockId(pub u32);

/// Handle of a serial port opened with [`crate::Host::serial_open`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PortId(pub u32);

/// Any open handle of the app. All kinds share one number space, and a number is not used again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Handle(pub u32);

impl From<ConnId> for Handle {
    fn from(c: ConnId) -> Self {
        Self(c.0)
    }
}

impl From<SockId> for Handle {
    fn from(s: SockId) -> Self {
        Self(s.0)
    }
}

impl From<PortId> for Handle {
    fn from(p: PortId) -> Self {
        Self(p.0)
    }
}

/// How to open a UDP socket.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UdpOptions {
    /// 0: any free port. Another port needs a `udp:bind:<port>` entry of the link's `net` list.
    pub port: u16,
    /// The local address; `None`: all of the family.
    pub addr: Option<IpAddr>,
    /// Without `addr`: an IPv6 socket. A socket serves one family.
    pub ipv6: bool,
    /// May send to broadcast addresses; needs a `udp:broadcast:<port>` entry, and reaches the
    /// ports of such entries only.
    pub broadcast: bool,
    /// Share the port with other sockets of this host (multicast groups).
    pub reuse: bool,
}

/// One received datagram.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Datagram {
    pub addr: IpAddr,
    pub port: u16,
    pub data: Vec<u8>,
    /// It was longer than asked for and the rest is lost: an error for the protocol, never a
    /// message to parse.
    pub truncated: bool,
}

wyrm_core::name_enum! {
    /// Parity of a serial character.
    #[derive(Default)]
    pub enum Parity as "parity" without codec {
        #[default]
        None => "none",
        Even => "even",
        Odd => "odd",
    }
}

wyrm_core::name_enum! {
    /// Flow control of a serial port.
    #[derive(Default)]
    pub enum Flow as "flow control" without codec {
        #[default]
        None => "none",
        Software => "software",
        Hardware => "hardware",
    }
}

/// A half-duplex line (RS-485): the host turns it and drops the echo.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rs485 {
    /// The level of RTS while sending; `None`: the adapter turns the line by itself.
    pub rts_when_sending: Option<bool>,
    /// From setting RTS to the first character.
    pub before_us: u32,
    /// From the last character to turning RTS back.
    pub after_us: u32,
    /// The adapter echoes, so our own bytes come back: the host drops them when all came. Not for an
    /// adapter without echo, where an answer that repeats the request would be dropped.
    pub echo: bool,
}

/// Settings of a serial port. Times are in the host's hands, because a guest cannot keep them:
/// at 9 600 baud a character takes about 1 ms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SerialSettings {
    pub baud: u32,
    /// 5 to 8.
    pub data_bits: u8,
    pub parity: Parity,
    /// 1 or 2.
    pub stop_bits: u8,
    pub flow: Flow,
    /// Silence on the line before each write (Modbus RTU: 3.5 characters).
    pub quiet_us: u32,
    pub rs485: Option<Rs485>,
}

impl Default for SerialSettings {
    /// 9 600 baud, 8N1, no flow control, no line timing.
    fn default() -> Self {
        Self {
            baud: 9_600,
            data_bits: 8,
            parity: Parity::None,
            stop_bits: 1,
            flow: Flow::None,
            quiet_us: 0,
            rs485: None,
        }
    }
}

/// The input lines of a serial port.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ModemLines {
    pub cts: bool,
    pub dsr: bool,
    pub ri: bool,
    pub cd: bool,
}
