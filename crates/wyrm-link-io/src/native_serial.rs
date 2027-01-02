//! A serial port of this machine, on tokio.

use std::io::{Error, ErrorKind, Result};
use std::pin::Pin;
use std::task::{Context, Poll};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio_serial::{SerialPort as _, SerialStream};
use wyrm_link_api::io::{Flow, Parity, SerialSettings};
use wyrm_link_api::serial::device_of;

/// Where Linux lists its serial ports for a build without libudev.
#[cfg(target_os = "linux")]
const PORTS_OF_LINUX: &str = "/sys/class/tty";

/// The serial ports of this machine by their device paths, for the choices of a param. None
/// when the system does not tell: a link that is held to its own files without the grant of
/// the serial ports (ADR 0085) may not read the list, and that is no fault of its start.
///
/// The one caller of the library's list: without libudev it panics when it cannot read the
/// directory of the ports (`serialport` 4.10, `expect` in `posix/enumerate.rs`; #353).
pub fn serial_ports() -> Vec<String> {
    #[cfg(target_os = "linux")]
    if !listable(std::path::Path::new(PORTS_OF_LINUX)) {
        return Vec::new();
    }
    // the directory it would panic on was just read
    let found = tokio_serial::available_ports().unwrap_or_default();
    found.into_iter().map(|p| p.port_name).collect()
}

/// Whether the directory of the ports can be read.
#[cfg(any(target_os = "linux", test))]
fn listable(ports: &std::path::Path) -> bool {
    ports.read_dir().is_ok()
}

/// A serial port, as a stream of bytes.
#[derive(Debug)]
pub struct SerialPort(SerialStream);

impl SerialPort {
    /// The times of a half-duplex line (`rs485`, `quiet_us` of the settings) are kept by whoever
    /// opens the port. Natively that is the driver, and [`Self::open`] refuses such settings.
    pub const KEEPS_LINE: bool = false;

    /// Open the serial device `path`: the rule for its path is that of the host of a component
    /// ([`device_of`]). The error is the system's text.
    pub fn open(path: &str, s: &SerialSettings) -> Result<Self> {
        if s.rs485.is_some() || s.quiet_us != 0 {
            return Err(Error::new(
                ErrorKind::Unsupported,
                "a native driver keeps the times of its line itself",
            ));
        }
        let bad = |what| Error::new(ErrorKind::InvalidInput, what);
        let data_bits = match s.data_bits {
            5 => tokio_serial::DataBits::Five,
            6 => tokio_serial::DataBits::Six,
            7 => tokio_serial::DataBits::Seven,
            8 => tokio_serial::DataBits::Eight,
            _ => return Err(bad("data bits: 5 to 8")),
        };
        let stop_bits = match s.stop_bits {
            1 => tokio_serial::StopBits::One,
            2 => tokio_serial::StopBits::Two,
            _ => return Err(bad("stop bits: 1 or 2")),
        };
        #[cfg(feature = "stand-in")]
        let (path, s) = &match stand_in::of(path) {
            // a pseudo-terminal of macOS takes no baud rate
            Some(pty) if cfg!(target_os = "macos") => (pty, SerialSettings { baud: 0, ..*s }),
            Some(pty) => (pty, *s),
            None => (device_of(path)?, *s),
        };
        #[cfg(not(feature = "stand-in"))]
        let path = device_of(path)?;
        let b = tokio_serial::new(path, s.baud)
            .data_bits(data_bits)
            .stop_bits(stop_bits)
            .parity(match s.parity {
                Parity::None => tokio_serial::Parity::None,
                Parity::Even => tokio_serial::Parity::Even,
                Parity::Odd => tokio_serial::Parity::Odd,
            })
            .flow_control(match s.flow {
                Flow::None => tokio_serial::FlowControl::None,
                Flow::Software => tokio_serial::FlowControl::Software,
                Flow::Hardware => tokio_serial::FlowControl::Hardware,
            });
        Ok(Self(SerialStream::open(&b)?))
    }

    pub fn set_rts(&mut self, level: bool) -> Result<()> {
        self.0.write_request_to_send(level).map_err(Error::other)
    }
}

impl AsyncRead for SerialPort {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<Result<()>> {
        Pin::new(&mut self.get_mut().0).poll_read(cx, buf)
    }
}

impl AsyncWrite for SerialPort {
    fn poll_write(self: Pin<&mut Self>, cx: &mut Context<'_>, b: &[u8]) -> Poll<Result<usize>> {
        Pin::new(&mut self.get_mut().0).poll_write(cx, b)
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<()>> {
        Pin::new(&mut self.get_mut().0).poll_flush(cx)
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<()>> {
        Pin::new(&mut self.get_mut().0).poll_shutdown(cx)
    }
}

/// Pseudo-terminals in place of devices, for tests and benches: only their dev-dependencies have
/// the feature `stand-in`, and only Rust code fills the table.
#[cfg(feature = "stand-in")]
pub mod stand_in {
    use std::collections::BTreeMap;
    use std::sync::{Mutex, PoisonError};

    static TABLE: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());

    /// From now on [`super::SerialPort::open`] of `device` opens `pty`.
    pub fn put(device: &str, pty: &str) {
        let mut t = TABLE.lock().unwrap_or_else(PoisonError::into_inner);
        t.insert(device.into(), pty.into());
    }

    pub(super) fn of(device: &str) -> Option<String> {
        let t = TABLE.lock().unwrap_or_else(PoisonError::into_inner);
        t.get(device).cloned()
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn only_a_serial_device_is_opened() {
        let kind = |p: &str| {
            SerialPort::open(p, &SerialSettings::default())
                .unwrap_err()
                .kind()
        };
        for p in ["/dev/null", "/dev/pts/0", "/etc/passwd", ""] {
            assert_eq!(kind(p), ErrorKind::PermissionDenied, "{p}");
        }
        assert_eq!(kind("/dev/ttyUSB987"), ErrorKind::NotFound);
    }

    /// A link without the grant of the serial ports cannot read their directory (#353).
    #[test]
    fn no_ports_are_listed_where_their_directory_is_closed() {
        let dir = std::env::temp_dir().join(format!("wyrm-ports-{}", std::process::id()));
        assert!(!listable(&dir));
        std::fs::create_dir(&dir).unwrap();
        assert!(listable(&dir));
        std::fs::remove_dir(&dir).unwrap();
        // whatever this machine has, the list comes back
        let _ = serial_ports();
    }
}
