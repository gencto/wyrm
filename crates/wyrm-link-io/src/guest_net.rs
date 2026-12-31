//! Datagrams of a component, as tokio's `UdpSocket` has them, over `wyrm:io/udp`.
//!
//! The host checks every address against the grants of the link. It does not look at the port that
//! a datagram came from, so a connected socket does that here.

use crate::guest::{timers_are_set, until_next, unwatch, watch};
use std::cell::Cell;
use std::future::poll_fn;
use std::io::{Error, ErrorKind, Result};
use std::net::{IpAddr, SocketAddr};
use std::sync::OnceLock;
use std::task::Poll;

/// The datagrams of the host (`wyrm:io/udp`).
pub trait Datagrams: Sync {
    /// `broadcast`: the socket may send broadcasts too.
    fn bind(&self, at: SocketAddr, broadcast: bool) -> Result<u32>;
    fn local_addr(&self, sock: u32) -> Result<SocketAddr>;
    fn send(&self, sock: u32, to: SocketAddr, data: &[u8]) -> Result<()>;
    /// What came, cut to `max` bytes; `None`: nothing. It does not wait.
    fn recv(&self, sock: u32, max: u32) -> Result<Option<(SocketAddr, Vec<u8>)>>;
    /// The addresses of `host`, at most `timeout_ms` later.
    fn resolve(&self, host: &str, timeout_ms: u32) -> Result<Vec<IpAddr>>;
    fn close(&self, sock: u32);
}

thread_local!(static HOST: Cell<Option<&'static dyn Datagrams>> = const { Cell::new(None) });

/// The datagrams of this instance, set once (`export_driver!(…, udp)`).
pub fn install_udp(host: &'static dyn Datagrams) {
    HOST.set(Some(host));
}

fn host() -> Result<&'static dyn Datagrams> {
    HOST.get().ok_or_else(|| {
        Error::new(
            ErrorKind::Unsupported,
            "this component has no UDP: export_driver!(Driver, udp)",
        )
    })
}

/// The longest that a name may take; less when a timer of the driver is due before.
const RESOLVE_MS: u32 = 10_000;

/// The addresses of `<host>:<port>`. It holds the instance until the host has them, or until the
/// next timer (`timeout` around this call).
pub async fn lookup_host(target: &str) -> Result<std::vec::IntoIter<SocketAddr>> {
    if let Ok(at) = target.parse::<SocketAddr>() {
        return Ok(vec![at].into_iter());
    }
    let bad = || Error::new(ErrorKind::InvalidInput, "invalid socket address");
    let (name, port) = target.rsplit_once(':').ok_or_else(bad)?;
    let port: u16 = port.parse().map_err(|_not_a_port| bad())?;
    if let Ok(ip) = name.parse::<IpAddr>() {
        return Ok(vec![SocketAddr::new(ip, port)].into_iter());
    }
    timers_are_set().await;
    let found = host()?.resolve(name, until_next(RESOLVE_MS))?;
    let all: Vec<SocketAddr> = found
        .into_iter()
        .map(|ip| SocketAddr::new(ip, port))
        .collect();
    Ok(all.into_iter())
}

/// A UDP socket of the host. One task at a time waits for its datagrams.
#[derive(Debug)]
pub struct UdpSocket {
    id: u32,
    peer: OnceLock<SocketAddr>,
}

/// Ends the watch of a receive on every way out.
struct Watch(u32);

impl Drop for Watch {
    fn drop(&mut self) {
        unwatch(self.0);
    }
}

fn same(a: SocketAddr, b: SocketAddr) -> bool {
    a.port() == b.port() && a.ip().to_canonical() == b.ip().to_canonical()
}

impl UdpSocket {
    pub async fn bind(at: SocketAddr) -> Result<Self> {
        Self::bound(at, false)
    }

    fn bound(at: SocketAddr, broadcast: bool) -> Result<Self> {
        Ok(Self {
            id: host()?.bind(at, broadcast)?,
            peer: OnceLock::new(),
        })
    }

    /// The one peer of [`Self::send`] and [`Self::recv`]. Unlike a socket of the system, it stays,
    /// and a peer that answers "port unreachable" is not told.
    pub async fn connect(&self, to: SocketAddr) -> Result<()> {
        match *self.peer.get_or_init(|| to) == to {
            true => Ok(()),
            false => Err(Error::new(ErrorKind::Unsupported, "connected already")),
        }
    }

    pub fn local_addr(&self) -> Result<SocketAddr> {
        host()?.local_addr(self.id)
    }

    pub async fn send(&self, data: &[u8]) -> Result<usize> {
        let to = self.peer.get().ok_or(ErrorKind::NotConnected)?;
        self.send_to(data, *to).await
    }

    pub async fn send_to(&self, data: &[u8], to: SocketAddr) -> Result<usize> {
        host()?.send(self.id, to, data).map(|()| data.len())
    }

    /// The next datagram of the peer; what does not fit `buf` is lost.
    pub async fn recv(&self, buf: &mut [u8]) -> Result<usize> {
        let peer = *self.peer.get().ok_or(ErrorKind::NotConnected)?;
        loop {
            let (n, from) = self.recv_from(buf).await?;
            if same(from, peer) {
                return Ok(n);
            }
            // a `timeout` around this looks at the clock only when it has to wait
            let mut waited = false;
            poll_fn(|cx| match std::mem::replace(&mut waited, true) {
                true => Poll::Ready(()),
                false => {
                    cx.waker().wake_by_ref();
                    Poll::Pending
                }
            })
            .await;
        }
    }

    pub async fn recv_from(&self, buf: &mut [u8]) -> Result<(usize, SocketAddr)> {
        let host = host()?;
        let max = u32::try_from(buf.len()).unwrap_or(u32::MAX);
        let _watch = Watch(self.id);
        let (from, data) = poll_fn(|cx| match host.recv(self.id, max) {
            Ok(Some(d)) => Poll::Ready(Ok(d)),
            Ok(None) => {
                watch(self.id, cx.waker());
                Poll::Pending
            }
            Err(e) => Poll::Ready(Err(e)),
        })
        .await?;
        let n = data.len().min(buf.len());
        if let (Some(to), Some(data)) = (buf.get_mut(..n), data.get(..n)) {
            to.copy_from_slice(data);
        }
        Ok((n, from))
    }
}

/// A socket at `at` that may send broadcasts. `PermissionDenied`: the link's `net` list has no
/// `udp:broadcast` entry, or none for the port.
pub async fn bind_broadcast(at: SocketAddr) -> Result<UdpSocket> {
    UdpSocket::bound(at, true)
}

impl Drop for UdpSocket {
    fn drop(&mut self) {
        if let Ok(h) = host() {
            h.close(self.id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guest::{install, run, Flags, System, Until};
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::time::Duration;

    thread_local! {
        static NOW: Cell<u64> = const { Cell::new(0) };
        /// What comes, and when.
        static NET: RefCell<VecDeque<(u64, SocketAddr, Vec<u8>)>> = RefCell::default();
        static CLOSED: Cell<u32> = const { Cell::new(0) };
        static ASKED_MS: Cell<u32> = const { Cell::new(0) };
        /// A datagram of a stranger is there at once, whenever one is asked for.
        static CROWD: Cell<bool> = const { Cell::new(false) };
        static CAST: Cell<bool> = const { Cell::new(false) };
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
            let next = NET.with_borrow(|n| n.front().map(|d| d.0));
            match next.filter(|at| *at <= end && handles.contains(&5)) {
                Some(at) => {
                    NOW.set(at.max(NOW.get()));
                    ready.push(5);
                }
                None => NOW.set(end),
            }
            Flags::default()
        }
    }

    impl Datagrams for Fake {
        fn bind(&self, _: SocketAddr, broadcast: bool) -> Result<u32> {
            CAST.set(broadcast);
            Ok(5)
        }
        fn local_addr(&self, _: u32) -> Result<SocketAddr> {
            Err(ErrorKind::Unsupported.into())
        }
        fn send(&self, _: u32, _: SocketAddr, _: &[u8]) -> Result<()> {
            Ok(())
        }
        fn recv(&self, _: u32, _: u32) -> Result<Option<(SocketAddr, Vec<u8>)>> {
            if CROWD.get() {
                NOW.set(NOW.get() + 100);
                assert!(NOW.get() < 1_000_000, "the timeout does not come");
                return Ok(Some(("10.0.0.2:161".parse().unwrap(), vec![2])));
            }
            Ok(NET.with_borrow_mut(|n| {
                let due = n.front().is_some_and(|d| d.0 <= NOW.get());
                due.then(|| n.pop_front()).flatten().map(|d| (d.1, d.2))
            }))
        }
        fn resolve(&self, _: &str, timeout_ms: u32) -> Result<Vec<IpAddr>> {
            ASKED_MS.set(timeout_ms);
            Ok(vec![IpAddr::from([10, 0, 0, 1])])
        }
        fn close(&self, sock: u32) {
            CLOSED.set(sock);
        }
    }

    const LONG: Until = Until {
        limit: Duration::from_secs(60),
        asked: false,
    };

    /// Security: a connected socket takes the datagrams of its peer only, by address and port.
    #[test]
    fn a_connected_socket_hears_its_peer_only() {
        install(&Fake);
        install_udp(&Fake);
        let peer: SocketAddr = "10.0.0.1:161".parse().unwrap();
        NET.with_borrow_mut(|n| {
            n.extend([
                (1000, "10.0.0.1:162".parse().unwrap(), vec![1]),
                (2000, "10.0.0.2:161".parse().unwrap(), vec![2]),
                (3000, "[::ffff:10.0.0.1]:161".parse().unwrap(), vec![3; 9]),
            ]);
        });
        let got = run(
            async {
                let s = UdpSocket::bind("0.0.0.0:0".parse().unwrap()).await?;
                let mut buf = [0; 4];
                assert!(s.recv(&mut buf).await.is_err(), "no peer yet");
                s.connect(peer).await?;
                let n = s.recv(&mut buf).await?;
                assert_eq!((n, buf), (4, [3; 4]));
                let late = crate::guest::timeout(Duration::from_millis(5), s.recv(&mut buf)).await;
                assert!(late.is_err());
                Ok::<_, Error>(())
            },
            LONG,
        );
        assert!(got.unwrap().is_ok());
        assert_eq!(CLOSED.get(), 5);
        assert_eq!(NOW.get(), 8000);
    }

    /// The timeout of a `recv` comes also while the datagrams of others never stop.
    #[test]
    fn strangers_do_not_hold_a_receive() {
        install(&Fake);
        install_udp(&Fake);
        CROWD.set(true);
        let got = run(
            async {
                let s = UdpSocket::bind("0.0.0.0:0".parse().unwrap()).await?;
                s.connect("10.0.0.1:161".parse().unwrap()).await?;
                let mut buf = [0; 4];
                let late = crate::guest::timeout(Duration::from_millis(5), s.recv(&mut buf)).await;
                Ok::<_, Error>(late.is_err())
            },
            LONG,
        );
        assert!(got.unwrap().unwrap());
        assert!(NOW.get() < 6000, "{}", NOW.get());
    }

    #[test]
    fn only_a_broadcast_socket_asks_for_broadcasts() {
        install(&Fake);
        install_udp(&Fake);
        let at = "0.0.0.0:47808".parse().unwrap();
        run(UdpSocket::bind(at), LONG).unwrap().unwrap();
        assert!(!CAST.get());
        run(bind_broadcast(at), LONG).unwrap().unwrap();
        assert!(CAST.get());
    }

    #[test]
    fn a_name_is_asked_for_no_longer_than_its_timeout() {
        install(&Fake);
        install_udp(&Fake);
        let ask = |t: &'static str| {
            let d = Duration::from_millis(300);
            let r = run(crate::guest::timeout(d, lookup_host(t)), LONG);
            r.unwrap().unwrap().map(Iterator::collect::<Vec<_>>)
        };
        let at = |s: &str| vec![s.parse::<SocketAddr>().unwrap()];
        assert_eq!(ask("agent.example:161").unwrap(), at("10.0.0.1:161"));
        assert_eq!(ASKED_MS.replace(0), 300);
        for (t, want) in [
            ("10.0.0.7:161", "10.0.0.7:161"),
            ("::1:161", "[::1]:161"),
            ("[::1]:161", "[::1]:161"),
        ] {
            assert_eq!(ask(t).unwrap(), at(want), "{t}");
        }
        assert_eq!(ASKED_MS.get(), 0, "an address is not asked for");
        assert!(ask("agent.example").is_err());
    }
}
