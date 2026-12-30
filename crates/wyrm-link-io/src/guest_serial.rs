//! The serial port of a component, as a stream of tokio, over `wyrm:io/serial`.
//!
//! The host opens only the path that a person entered in the connection. It keeps the times of the
//! line: a guest cannot, because a character takes less than a turn of its executor.

use crate::guest::{unwatch, watch};
use std::cell::Cell;
use std::io::{Error, ErrorKind, Result};
use std::pin::Pin;
use std::task::{Context, Poll};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use wyrm_link_api::io::{Parity, SerialSettings};

/// The serial ports of the host (`wyrm:io/serial`).
pub trait Ports: Sync {
    fn open(&self, name: &str, s: &SerialSettings) -> Result<u32>;
    /// Returns when the last character has left the line.
    fn write(&self, port: u32, data: &[u8], timeout_ms: u32) -> Result<()>;
    /// What is there, at most `max` bytes; empty: nothing. It does not wait.
    fn recv(&self, port: u32, max: u32) -> Result<Vec<u8>>;
    fn set_rts(&self, port: u32, level: bool) -> Result<()>;
    fn close(&self, port: u32);
}

thread_local!(static HOST: Cell<Option<&'static dyn Ports>> = const { Cell::new(None) });

/// The serial ports of this instance, set once (`export_driver!(…, serial)`).
pub fn install_serial(host: &'static dyn Ports) {
    HOST.set(Some(host));
}

fn host() -> Result<&'static dyn Ports> {
    HOST.get().ok_or_else(|| {
        Error::new(
            ErrorKind::Unsupported,
            "this component has no serial port: export_driver!(Driver, serial)",
        )
    })
}

/// Largest `serial.write` of the host.
const MAX_WRITE: usize = 64 << 10;
/// A write may take this long beside its time on the line. A cut ends it before.
const SLACK_MS: u32 = 5_000;

/// The serial port of the connection. One task at a time reads it.
#[derive(Debug)]
pub struct SerialPort {
    id: u32,
    settings: SerialSettings,
}

impl SerialPort {
    /// The host keeps `rs485` and `quiet_us` of the settings.
    pub const KEEPS_LINE: bool = true;

    /// Open the port at `path`, as it was entered in the connection.
    pub fn open(path: &str, s: &SerialSettings) -> Result<Self> {
        Ok(Self {
            id: host()?.open(path, s)?,
            settings: *s,
        })
    }

    pub fn set_rts(&mut self, level: bool) -> Result<()> {
        host()?.set_rts(self.id, level)
    }

    /// The most that `n` characters may take: twice their time, and [`SLACK_MS`].
    fn write_ms(&self, n: usize) -> u32 {
        let s = &self.settings;
        let bits = 1
            + u64::from(s.data_bits)
            + u64::from(s.parity != Parity::None)
            + u64::from(s.stop_bits);
        let ms = (n as u64 * bits * 2_000).div_ceil(u64::from(s.baud.max(1)));
        u32::try_from(ms)
            .unwrap_or(u32::MAX)
            .saturating_add(SLACK_MS)
    }
}

impl AsyncRead for SerialPort {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<Result<()>> {
        if buf.remaining() == 0 {
            return Poll::Ready(Ok(()));
        }
        let max = u32::try_from(buf.remaining()).unwrap_or(u32::MAX);
        let got = host()?.recv(self.id, max)?;
        if got.is_empty() {
            // no bytes would say that the port has ended
            watch(self.id, cx.waker());
            return Poll::Pending;
        }
        unwatch(self.id);
        buf.put_slice(got.get(..buf.remaining()).unwrap_or(&got));
        Poll::Ready(Ok(()))
    }
}

impl AsyncWrite for SerialPort {
    /// It holds the instance until the last character has left the line.
    fn poll_write(self: Pin<&mut Self>, _: &mut Context<'_>, data: &[u8]) -> Poll<Result<usize>> {
        let part = data.get(..MAX_WRITE).unwrap_or(data);
        host()?.write(self.id, part, self.write_ms(part.len()))?;
        Poll::Ready(Ok(part.len()))
    }

    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Result<()>> {
        Poll::Ready(Ok(()))
    }

    fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Result<()>> {
        Poll::Ready(Ok(()))
    }
}

impl Drop for SerialPort {
    fn drop(&mut self) {
        unwatch(self.id);
        if let Ok(h) = host() {
            h.close(self.id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guest::{install, run, timeout, Flags, System, Until};
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::time::Duration;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    thread_local! {
        static NOW: Cell<u64> = const { Cell::new(0) };
        /// What comes, and when.
        static LINE: RefCell<VecDeque<(u64, Vec<u8>)>> = RefCell::default();
        static SENT: RefCell<Vec<(Vec<u8>, u32)>> = RefCell::default();
        static CLOSED: Cell<u32> = const { Cell::new(0) };
    }

    struct Fake;

    impl System for Fake {
        fn monotonic_us(&self) -> u64 {
            NOW.get()
        }
        fn random(&self, _: &mut [u8]) -> Result<()> {
            Ok(())
        }
        fn wait(&self, handles: &[u32], timeout_ms: u32, ready: &mut Vec<u32>) -> Flags {
            let end = NOW.get() + u64::from(timeout_ms) * 1000;
            let next = LINE.with_borrow(|n| n.front().map(|d| d.0));
            match next.filter(|at| *at <= end && handles.contains(&3)) {
                Some(at) => {
                    NOW.set(at.max(NOW.get()));
                    ready.push(3);
                }
                None => NOW.set(end),
            }
            Flags::default()
        }
    }

    impl Ports for Fake {
        fn open(&self, name: &str, _: &SerialSettings) -> Result<u32> {
            match name {
                "/dev/ttyUSB0" => Ok(3),
                _ => Err(ErrorKind::PermissionDenied.into()),
            }
        }
        fn write(&self, _: u32, data: &[u8], timeout_ms: u32) -> Result<()> {
            SENT.with_borrow_mut(|s| s.push((data.to_vec(), timeout_ms)));
            Ok(())
        }
        fn recv(&self, _: u32, max: u32) -> Result<Vec<u8>> {
            Ok(LINE.with_borrow_mut(|n| {
                let Some((_, b)) = n.front_mut().filter(|d| d.0 <= NOW.get()) else {
                    return Vec::new();
                };
                let rest = b.split_off(b.len().min(max as usize));
                let got = std::mem::replace(b, rest);
                if b.is_empty() {
                    n.pop_front();
                }
                got
            }))
        }
        fn set_rts(&self, _: u32, _: bool) -> Result<()> {
            Ok(())
        }
        fn close(&self, port: u32) {
            CLOSED.set(port);
        }
    }

    #[test]
    fn a_silent_port_is_no_end_and_a_drop_closes_it() {
        install(&Fake);
        install_serial(&Fake);
        LINE.with_borrow_mut(|n| n.extend([(1000, vec![1, 2, 3]), (9000, vec![4])]));
        let s = SerialSettings {
            baud: 300,
            ..SerialSettings::default()
        };
        let until = Until {
            limit: Duration::from_secs(60),
            asked: false,
        };
        let got = run(
            async {
                assert!(SerialPort::open("/dev/ttyUSB1", &s).is_err());
                let mut p = SerialPort::open("/dev/ttyUSB0", &s)?;
                p.write_all(&[9; 30]).await?;
                p.flush().await?;
                let mut buf = [0; 2];
                let first = p.read(&mut buf).await?;
                assert_eq!((first, buf), (2, [1, 2]));
                assert_eq!(p.read(&mut buf).await?, 1);
                let late = timeout(Duration::from_millis(5), p.read(&mut buf)).await;
                assert!(late.is_err(), "nothing yet, and no end of the port");
                assert_eq!(p.read(&mut buf).await?, 1);
                Ok::<_, Error>(())
            },
            until,
        );
        got.unwrap().unwrap();
        // 30 characters of 10 bits take a second at 300 baud
        assert_eq!(SENT.take(), [(vec![9; 30], 2_000 + SLACK_MS)]);
        assert_eq!((NOW.get(), CLOSED.get()), (9000, 3));
    }
}
