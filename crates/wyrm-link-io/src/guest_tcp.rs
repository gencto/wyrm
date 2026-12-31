//! A TCP connection of a component, as a stream of tokio, over `wyrm:io/tcp`.
//!
//! The host checks each address against the grants of the link, resolves the names itself and sets
//! `TCP_NODELAY`. A component opens connections only: it does not listen.

use crate::guest::{timers_are_set, until_next, unwatch, watch};
use std::cell::Cell;
use std::io::{Error, ErrorKind, Result};
use std::pin::Pin;
use std::task::{Context, Poll};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

/// The TCP connections of the host (`wyrm:io/tcp`).
pub trait Streams: Sync {
    /// `TimedOut`: not within `timeout_ms`.
    fn connect(&self, host: &str, port: u16, timeout_ms: u32) -> Result<u32>;
    /// Returns when the host's system has all of `data`.
    fn send(&self, conn: u32, data: &[u8], timeout_ms: u32) -> Result<()>;
    /// What is there, at most `max` bytes; empty: the peer closed; `None`: nothing yet. It does
    /// not wait.
    fn recv(&self, conn: u32, max: u32) -> Result<Option<Vec<u8>>>;
    fn close(&self, conn: u32);
}

thread_local!(static HOST: Cell<Option<&'static dyn Streams>> = const { Cell::new(None) });

/// The connections of this instance, set once (`export_driver!(…, tcp)`).
pub fn install_tcp(host: &'static dyn Streams) {
    HOST.set(Some(host));
}

fn host() -> Result<&'static dyn Streams> {
    HOST.get().ok_or_else(|| {
        Error::new(
            ErrorKind::Unsupported,
            "this component has no TCP: export_driver!(Driver, tcp)",
        )
    })
}

/// Largest `tcp.send` of the host.
const MAX_WRITE: usize = 64 << 10;
/// The longest that one write waits for a peer that takes nothing. A cut ends it before.
const WRITE_MS: u32 = 5_000;
/// The longest that a connect may take without a `timeout` around it.
const CONNECT_MS: u32 = 60_000;
/// How long the second try to connect lasts at least; each later one twice as long.
const AGAIN_MS: u32 = 100;

/// A TCP connection. One task at a time reads it.
#[derive(Debug)]
pub struct TcpStream {
    id: u32,
    /// Shut down: the host has closed it.
    over: bool,
}

/// `<host>:<port>`, an IPv6 address in brackets or not.
fn target(text: &str) -> Result<(&str, u16)> {
    let bad = || Error::new(ErrorKind::InvalidInput, "invalid socket address");
    let (host, port) = text.rsplit_once(':').ok_or_else(bad)?;
    let bare = host.strip_prefix('[').and_then(|h| h.strip_suffix(']'));
    let port = port.parse().map_err(|_not_a_port| bad())?;
    Ok((bare.unwrap_or(host), port))
}

impl TcpStream {
    /// Connect to `<host>:<port>`: a name or an address, as text or as a `SocketAddr`. It holds the
    /// instance until the host is connected, or until the next timer.
    ///
    /// The timer may be another task's: then it tries again, each time for longer, so that a
    /// connection opens beside a task that never rests.
    pub async fn connect(to: impl std::fmt::Display) -> Result<Self> {
        let text = to.to_string();
        let (name, port) = target(&text)?;
        let mut least = 0;
        loop {
            timers_are_set().await;
            let wait = until_next(CONNECT_MS).max(least);
            match host()?.connect(name, port, wait) {
                Ok(id) => return Ok(Self { id, over: false }),
                Err(e) if e.kind() == ErrorKind::TimedOut && wait < CONNECT_MS => {
                    least = (least * 2).clamp(AGAIN_MS, CONNECT_MS);
                }
                Err(e) => return Err(e),
            }
        }
    }

    /// The host sends each write at once, so there is nothing to turn on.
    pub fn set_nodelay(&self, on: bool) -> Result<()> {
        match on {
            true => Ok(()),
            false => Err(ErrorKind::Unsupported.into()),
        }
    }

    fn close(&mut self) {
        if !std::mem::replace(&mut self.over, true) {
            unwatch(self.id);
            if let Ok(h) = host() {
                h.close(self.id);
            }
        }
    }
}

impl AsyncRead for TcpStream {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<Result<()>> {
        if buf.remaining() == 0 || self.over {
            return Poll::Ready(Ok(()));
        }
        let max = u32::try_from(buf.remaining()).unwrap_or(u32::MAX);
        let Some(got) = host()?.recv(self.id, max)? else {
            watch(self.id, cx.waker());
            return Poll::Pending;
        };
        unwatch(self.id);
        buf.put_slice(got.get(..buf.remaining()).unwrap_or(&got));
        Poll::Ready(Ok(()))
    }
}

impl AsyncWrite for TcpStream {
    /// It holds the instance while the peer takes nothing. After an error the connection sends no
    /// more: a part may have gone out.
    fn poll_write(self: Pin<&mut Self>, _: &mut Context<'_>, data: &[u8]) -> Poll<Result<usize>> {
        if self.over {
            return Poll::Ready(Err(ErrorKind::BrokenPipe.into()));
        }
        let part = data.get(..MAX_WRITE).unwrap_or(data);
        host()?.send(self.id, part, WRITE_MS)?;
        Poll::Ready(Ok(part.len()))
    }

    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Result<()>> {
        Poll::Ready(Ok(()))
    }

    /// It closes both ways, unlike a socket of the system: a read after it finds the end.
    fn poll_shutdown(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Result<()>> {
        self.close();
        Poll::Ready(Ok(()))
    }
}

impl Drop for TcpStream {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guest::{install, run, sleep, spawn, timeout, Flags, System, Until};
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::time::Duration;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    thread_local! {
        static NOW: Cell<u64> = const { Cell::new(0) };
        /// What comes, and when; empty: the end.
        static PEER: RefCell<VecDeque<(u64, Vec<u8>)>> = RefCell::default();
        /// How long a connect takes, ms.
        static FAR: Cell<u32> = const { Cell::new(0) };
        static ASKED: RefCell<Vec<(String, u16, u32)>> = RefCell::default();
        static SENT: Cell<usize> = const { Cell::new(0) };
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
            let next = PEER.with_borrow(|n| n.front().map(|d| d.0));
            match next.filter(|at| *at <= end && handles.contains(&4)) {
                Some(at) => {
                    NOW.set(at.max(NOW.get()));
                    ready.push(4);
                }
                None => NOW.set(end),
            }
            Flags::default()
        }
    }

    impl Streams for Fake {
        fn connect(&self, host: &str, port: u16, timeout_ms: u32) -> Result<u32> {
            ASKED.with_borrow_mut(|a| a.push((host.into(), port, timeout_ms)));
            let took = FAR.get().min(timeout_ms);
            NOW.set(NOW.get() + u64::from(took) * 1000);
            match took < FAR.get() {
                true => Err(ErrorKind::TimedOut.into()),
                false => Ok(4),
            }
        }
        fn send(&self, _: u32, data: &[u8], _: u32) -> Result<()> {
            assert!(data.len() <= MAX_WRITE);
            SENT.set(SENT.get() + data.len());
            Ok(())
        }
        fn recv(&self, _: u32, max: u32) -> Result<Option<Vec<u8>>> {
            Ok(PEER.with_borrow_mut(|n| {
                let (_, b) = n.front_mut().filter(|d| d.0 <= NOW.get())?;
                let rest = b.split_off(b.len().min(max as usize));
                let got = std::mem::replace(b, rest);
                if b.is_empty() {
                    n.pop_front();
                }
                Some(got)
            }))
        }
        fn close(&self, _: u32) {
            CLOSED.set(CLOSED.get() + 1);
        }
    }

    const LONG: Until = Until {
        limit: Duration::from_secs(600),
        asked: false,
    };

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    fn start() {
        install(&Fake);
        install_tcp(&Fake);
    }

    #[test]
    fn silence_is_no_end_and_the_end_is_one() {
        start();
        PEER.with_borrow_mut(|n| n.extend([(1000, vec![1, 2, 3]), (9000, vec![])]));
        let got = run(
            async {
                let mut s = TcpStream::connect("10.0.0.1:102").await?;
                s.set_nodelay(true)?;
                s.write_all(&[9; 100_000]).await?;
                let mut buf = [0; 2];
                assert_eq!(s.read(&mut buf).await?, 2);
                assert_eq!(s.read(&mut buf).await?, 1);
                let late = timeout(ms(5), s.read(&mut buf)).await;
                assert!(late.is_err(), "nothing yet, and no end");
                assert_eq!(s.read(&mut buf).await?, 0);
                s.shutdown().await?;
                assert_eq!(s.read(&mut buf).await?, 0);
                assert!(s.write_all(&[1]).await.is_err());
                Ok::<_, Error>(())
            },
            LONG,
        );
        got.unwrap().unwrap();
        assert_eq!((SENT.get(), CLOSED.get(), NOW.get()), (100_000, 1, 9000));
    }

    /// The name goes to the host as it is, and a `timeout` around a connect ends it.
    #[test]
    fn a_connect_ends_with_its_timeout() {
        start();
        FAR.set(400);
        let dial = |t: &'static str| run(timeout(ms(300), TcpStream::connect(t)), LONG).unwrap();
        assert!(dial("plc.example:102").is_err());
        assert_eq!(ASKED.take(), [("plc.example".into(), 102, 300)]);
        FAR.set(200);
        assert!(dial("[::1]:102").unwrap().is_ok());
        assert_eq!(ASKED.take(), [("::1".into(), 102, 300)]);
        assert_eq!(CLOSED.get(), 1);
        assert!(dial("plc.example").unwrap().is_err());
        // without one it has a bound too
        FAR.set(u32::MAX);
        assert!(run(TcpStream::connect("10.0.0.1:1"), LONG)
            .unwrap()
            .is_err());
        assert_eq!(ASKED.take(), [("10.0.0.1".into(), 1, CONNECT_MS)]);
    }

    /// A task with a short timer does not keep a far peer from being reached.
    #[test]
    fn a_connect_beside_a_busy_task() {
        start();
        FAR.set(700);
        let task = spawn(async {
            loop {
                sleep(ms(20)).await;
            }
        });
        let got = run(timeout(ms(10_000), TcpStream::connect("10.0.0.1:1")), LONG);
        task.abort();
        assert!(got.unwrap().unwrap().is_ok());
        let asked: Vec<u32> = ASKED.take().iter().map(|a| a.2).collect();
        assert_eq!(asked, [20, 100, 200, 400, 800]);
    }
}
