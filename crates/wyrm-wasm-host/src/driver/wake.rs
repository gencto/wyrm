//! A wait for sockets that another thread can end: `poll` over the sockets and one end of a pair
//! of local sockets, whose other end is written to. So a datagram wakes the thread of the
//! connection by itself, with no other thread between.

use rustix::event::{poll, PollFd, PollFlags, Timespec};
use std::io::{Read, Write};
use std::os::fd::BorrowedFd;
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

/// Without the pair (no descriptor was left) a flag is seen this late.
const BLIND: Duration = Duration::from_millis(50);

pub(super) struct Wake(Option<(UnixStream, UnixStream)>);

fn pair() -> std::io::Result<(UnixStream, UnixStream)> {
    let (tx, rx) = UnixStream::pair()?;
    tx.set_nonblocking(true)?;
    rx.set_nonblocking(true)?;
    Ok((tx, rx))
}

impl Wake {
    pub fn new() -> Self {
        Self(
            pair()
                .inspect_err(|e| tracing::warn!("driver: a cut is seen late: {e}"))
                .ok(),
        )
    }

    /// End the wait that runs, or the next one.
    pub fn wake(&self) {
        if let Some((tx, _)) = &self.0 {
            let mut tx = tx;
            // full: it is awake already
            if let Err(e) = tx.write(&[0]) {
                tracing::trace!("driver: wake: {e}");
            }
        }
    }

    /// Forget the wakes so far.
    fn clear(&self) {
        if let Some((_, rx)) = &self.0 {
            let mut rx = rx;
            let mut buf = [0; 64];
            while rx.read(&mut buf).is_ok_and(|n| n == buf.len()) {}
        }
    }

    /// Those of `fds` for which something came, at most `left` later; none after [`Self::wake`],
    /// also one from before this wait, and at times none for no reason.
    pub fn wait(&self, fds: &[(u32, Option<BorrowedFd<'_>>)], left: Duration) -> Vec<u32> {
        let left = match self.0 {
            Some(_) => left,
            None => left.min(BLIND),
        };
        let open = || fds.iter().filter_map(|(h, fd)| fd.map(|fd| (*h, fd)));
        let mut set: Vec<PollFd<'_>> = open()
            .map(|(_, fd)| PollFd::from_borrowed_fd(fd, PollFlags::IN))
            .chain(self.0.iter().map(|(_, rx)| PollFd::new(rx, PollFlags::IN)))
            .collect();
        let begun = Instant::now();
        let timeout = Timespec::try_from(left).ok();
        if let Err(e) = poll(&mut set, timeout.as_ref()) {
            if e != rustix::io::Errno::INTR {
                // do not turn at full speed
                std::thread::sleep(BLIND.min(left.saturating_sub(begun.elapsed())));
            }
            return Vec::new();
        }
        // the caller looks at the flags after this
        if self.0.is_some() && set.last().is_some_and(|p| !p.revents().is_empty()) {
            self.clear();
        }
        open()
            .zip(&set)
            .filter(|(_, p)| !p.revents().is_empty())
            .map(|((h, _), _)| h)
            .collect()
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    reason = "test code: a failed step fails the test"
)]
mod tests {
    use super::*;
    use std::net::UdpSocket;
    use std::os::fd::AsFd;

    const LONG: Duration = Duration::from_secs(20);

    fn socket() -> UdpSocket {
        UdpSocket::bind("127.0.0.1:0").unwrap()
    }

    #[test]
    fn a_datagram_names_its_socket() {
        let (w, a, b) = (Wake::new(), socket(), socket());
        a.send_to(b"x", b.local_addr().unwrap()).unwrap();
        let fds = [(7, Some(a.as_fd())), (8, None), (9, Some(b.as_fd()))];
        assert_eq!(w.wait(&fds, LONG), [9]);
        // nothing for the other one, for as long as it was asked
        let begun = Instant::now();
        assert!(w.wait(&fds[..2], Duration::from_millis(60)).is_empty());
        assert!(begun.elapsed() >= Duration::from_millis(50));
    }

    /// A cut that comes before the wait is not slept through, and it ends one wait only.
    #[test]
    fn a_wake_ends_the_wait() {
        let (w, a) = (Wake::new(), socket());
        let fds = [(1, Some(a.as_fd()))];
        // more wakes than one read takes
        for _ in 0..200 {
            w.wake();
        }
        let begun = Instant::now();
        assert!(w.wait(&fds, LONG).is_empty());
        assert!(begun.elapsed() < LONG / 2);
        let begun = Instant::now();
        assert!(w.wait(&fds, Duration::from_millis(60)).is_empty());
        assert!(begun.elapsed() >= Duration::from_millis(50));
        std::thread::scope(|s| {
            s.spawn(|| {
                std::thread::sleep(Duration::from_millis(50));
                w.wake();
            });
            assert!(w.wait(&fds, LONG).is_empty());
        });
        assert!(begun.elapsed() < LONG / 2);
    }
}
