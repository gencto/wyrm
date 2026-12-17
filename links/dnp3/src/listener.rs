//! A listening connection (`tcp_listener`): outstations dial in. Each TCP
//! session gets a channel task of its own ([`crate::channel`]), which
//! identifies the outstation and reports it as an arrival. Peers outside
//! `allowed_peers` are closed at once.

use crate::channel::{self, Listened, Role, Shared};
use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use tokio::task::JoinSet;
use tracing::{debug, info, warn};
use wyrm_link_sdk::driver::Arrival;

/// Session ids, unique in the process: a new session starts an
/// outstation's schedule again.
static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);

pub fn next_session() -> u64 {
    NEXT_SESSION.fetch_add(1, Ordering::Relaxed)
}

/// An IP network of `allowed_peers`: an address and a prefix length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Net {
    pub ip: IpAddr,
    pub prefix: u8,
}

/// Why `allowed_peers` does not parse.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NetError {
    #[error("{0:?} is not an IP address")]
    Address(String),
    #[error("{0:?}: the prefix length is too long for the address")]
    Prefix(String),
}

impl Net {
    pub fn parse(text: &str) -> Result<Net, NetError> {
        let text = text.trim();
        let (ip, prefix) = match text.split_once('/') {
            Some((ip, p)) => (ip.trim(), Some(p.trim())),
            None => (text, None),
        };
        let ip: IpAddr = ip
            .parse()
            .map_err(|_e: std::net::AddrParseError| NetError::Address(text.to_owned()))?;
        let max = if ip.is_ipv4() { 32 } else { 128 };
        let prefix = match prefix {
            None => max,
            Some(p) => p
                .parse::<u8>()
                .ok()
                .filter(|p| *p <= max)
                .ok_or_else(|| NetError::Prefix(text.to_owned()))?,
        };
        Ok(Net { ip, prefix })
    }

    pub fn contains(&self, ip: IpAddr) -> bool {
        let bits = |ip: IpAddr| -> (u128, u32) {
            match ip {
                IpAddr::V4(a) => (u128::from(u32::from(a)), 32),
                IpAddr::V6(a) => match a.to_ipv4_mapped() {
                    Some(v4) => (u128::from(u32::from(v4)), 32),
                    None => (u128::from(a), 128),
                },
            }
        };
        let (net, width) = bits(self.ip);
        let (peer, peer_width) = bits(ip);
        if width != peer_width {
            return false;
        }
        let keep = u32::from(self.prefix).min(width);
        if keep == 0 {
            return true;
        }
        let shift = width - keep;
        (net >> shift) == (peer >> shift)
    }
}

/// Every network of a comma-separated list (empty: none).
pub fn parse_allowed(text: &str) -> Result<Vec<Net>, NetError> {
    text.split(',')
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(Net::parse)
        .collect()
}

/// What the accept task needs.
pub struct Cfg {
    pub master: u16,
    pub timeout: Duration,
    pub identify_by: crate::IdentifyBy,
    pub identify: Duration,
    pub default_address: u16,
    pub allowed: Vec<Net>,
    pub arrivals: Option<mpsc::Sender<Arrival<crate::Dev>>>,
    /// Sessions open at once at most.
    pub max_sessions: usize,
    /// Sessions speak TLS (the handshake bounded by `timeout`).
    pub tls: Option<tokio_rustls::TlsAcceptor>,
}

/// Accept sessions until aborted (the transport is dropped): the sessions
/// end with this task.
pub async fn accept(listener: TcpListener, cfg: Cfg, shared: Arc<Shared>) {
    let mut sessions = JoinSet::new();
    loop {
        tokio::select! {
            r = listener.accept() => match r {
                Ok((stream, peer)) => open(stream, peer, &cfg, &shared, &mut sessions),
                Err(e) => {
                    warn!("accept: {e}");
                    tokio::time::sleep(Duration::from_millis(200)).await;
                }
            },
            Some(done) = sessions.join_next(), if !sessions.is_empty() => {
                if let Err(e) = done {
                    debug!("session task: {e}");
                }
            }
        }
    }
}

fn open(
    stream: tokio::net::TcpStream,
    peer: SocketAddr,
    cfg: &Cfg,
    shared: &Arc<Shared>,
    sessions: &mut JoinSet<()>,
) {
    if !cfg.allowed.is_empty() && !cfg.allowed.iter().any(|n| n.contains(peer.ip())) {
        debug!(%peer, "closed: not in allowed_peers");
        return;
    }
    // One extra socket may identify itself and replace an existing session.
    if sessions.len() > cfg.max_sessions {
        warn!(%peer, "closed: {} sessions are open", sessions.len());
        return;
    }
    if let Err(e) = stream.set_nodelay(true) {
        debug!(%peer, "nodelay: {e}");
    }
    let role = Role::Listened(Listened {
        peer,
        identify_by: cfg.identify_by,
        identify: cfg.identify,
        default_address: cfg.default_address,
        arrivals: cfg.arrivals.clone(),
        max_sessions: cfg.max_sessions,
    });
    let ch = channel::Cfg {
        master: cfg.master,
        timeout: cfg.timeout,
        id: next_session(),
    };
    let Some(tls) = cfg.tls.clone() else {
        let (_chan, task) = channel::start(Box::new(stream), ch, shared.clone(), role);
        sessions.spawn(task);
        return;
    };
    // The handshake runs in the session's own task: a slow peer holds no
    // other. A peer refused there never becomes a session.
    let (shared, timeout) = (shared.clone(), cfg.timeout);
    sessions.spawn(async move {
        let stream = match tokio::time::timeout(timeout, tls.accept(stream)).await {
            Ok(Ok(s)) => s,
            Ok(Err(e)) => {
                info!(%peer, "closed: TLS: {e}");
                return;
            }
            Err(_elapsed) => {
                info!(%peer, "closed: TLS handshake timed out");
                return;
            }
        };
        let (_chan, task) = channel::start(Box::new(stream), ch, shared, role);
        task.await;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn networks() {
        let n = parse_allowed(" 10.0.0.0/8, 192.168.1.7 ,::1").unwrap();
        assert_eq!(n.len(), 3);
        assert!(n[0].contains("10.20.30.40".parse().unwrap()));
        assert!(!n[0].contains("11.0.0.1".parse().unwrap()));
        assert!(n[1].contains("192.168.1.7".parse().unwrap()));
        assert!(!n[1].contains("192.168.1.8".parse().unwrap()));
        assert!(n[2].contains("::1".parse().unwrap()));
        // an IPv4 peer seen on an IPv6 socket
        assert!(n[0].contains("::ffff:10.1.2.3".parse().unwrap()));
        assert_eq!(parse_allowed("").unwrap(), vec![]);
        assert!(parse_allowed("10.0.0.0/33").is_err());
        assert!(parse_allowed("host").is_err());
        assert!(Net::parse("0.0.0.0/0")
            .unwrap()
            .contains("8.8.8.8".parse().unwrap()));
    }
}
