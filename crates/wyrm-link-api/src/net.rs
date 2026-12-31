//! Network allowlist of a link (ADR 0012), shared by every host. `core::net` only, so it builds for wasm32.

use core::net::IpAddr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Allow {
    net: IpAddr,
    prefix: u8,
    port: u16,
}

/// A host name entry: `db.example.com:5432`, or `*.example.com:443` for
/// every name below `example.com` (ADR 0026).
#[derive(Debug, Clone, PartialEq, Eq)]
struct NameAllow {
    /// Lowercase, without the `*.` of a wildcard.
    name: String,
    wildcard: bool,
    port: u16,
}

impl NameAllow {
    fn matches(&self, host: &str, port: u16) -> bool {
        self.port == port && self.matches_name(host)
    }

    fn matches_name(&self, host: &str) -> bool {
        let host = host.trim_end_matches('.').to_ascii_lowercase();
        if self.wildcard {
            // `name` keeps its leading dot: `a.example.com`, never `example.com`
            host.strip_suffix(self.name.as_str())
                .is_some_and(|rest| !rest.is_empty())
        } else {
            host == self.name
        }
    }
}

/// Where a `driver` instance may connect: `<ip>/<prefix>:<port>` entries
/// (ADR 0012) and host names for TLS connections (`<name>:<port>`,
/// `*.<domain>:<port>`, ADR 0026). Entries that start with `udp:` are for
/// datagrams (ADR 0086). Empty: no network.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NetPolicy {
    ips: Vec<Allow>,
    names: Vec<NameAllow>,
    udp: UdpPolicy,
}

/// The `udp:` entries. They are apart from the TCP ones, so a TCP entry never opens UDP and a
/// `udp:` entry never opens TCP.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct UdpPolicy {
    ips: Vec<Allow>,
    names: Vec<NameAllow>,
    /// `udp:bind:<port>`.
    bind: Vec<u16>,
    /// `udp:broadcast:<port>`.
    broadcast: Vec<u16>,
}

/// The mark of a datagram entry, and the two words that are no host names after it.
const UDP: &str = "udp:";
const BIND: &str = "bind";
const BROADCAST: &str = "broadcast";

/// A DNS name: labels of letters, digits and `-`, 1–63 bytes each, 253 in all.
fn host_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 253
        && s.split('.').all(|l| {
            !l.is_empty()
                && l.len() <= 63
                && !l.starts_with('-')
                && !l.ends_with('-')
                && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
        // not an IPv4 literal written as a name
        && !s.split('.').all(|l| l.bytes().all(|b| b.is_ascii_digit()))
}

/// An IPv4-mapped IPv6 address is its IPv4 address.
fn plain(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(a) => a.to_ipv4_mapped().map_or(ip, IpAddr::V4),
        v4 => v4,
    }
}

/// The special class of an address and the prefix length of that class:
/// loopback 1, link-local (and IPv6 site-local) 2, multicast 3, broadcast
/// 4, "this network" 5, IPv6 that carries an IPv4 address (IPv4-compatible,
/// NAT64, 6to4) 6, cloud metadata 7. Everything else, private ranges
/// included, is ordinary.
fn class(ip: IpAddr) -> Option<(u8, u8)> {
    match ip {
        IpAddr::V4(a) if a.is_loopback() => Some((1, 8)),
        IpAddr::V4(a) if a.is_link_local() => Some((2, 16)),
        IpAddr::V4(a) if a.is_multicast() => Some((3, 4)),
        IpAddr::V4(a) if a.is_broadcast() => Some((4, 32)),
        IpAddr::V4(a) if a.octets()[0] == 0 => Some((5, 8)),
        IpAddr::V6(a) => {
            let s = a.segments();
            if a.is_loopback() {
                Some((1, 128))
            } else if a.is_unspecified() {
                Some((5, 128))
            } else if (s[0] & 0xffc0) == 0xfe80 || (s[0] & 0xffc0) == 0xfec0 {
                Some((2, 10))
            } else if a.is_multicast() {
                Some((3, 8))
            } else if s[..6] == [0; 6] || s[..6] == [0x64, 0xff9b, 0, 0, 0, 0] {
                Some((6, 96)) // ::a.b.c.d, NAT64
            } else if s[..3] == [0x64, 0xff9b, 1] {
                Some((6, 48)) // local-use NAT64
            } else if s[0] == 0x2002 {
                Some((6, 16)) // 6to4
            } else if s[..2] == [0xfd00, 0x0ec2] {
                Some((7, 32)) // cloud metadata
            } else {
                None
            }
        }
        _ => None,
    }
}

/// A private address: RFC 1918, shared address space (`100.64.0.0/10`), IPv6 unique local
/// (`fc00::/7`). An IP entry reaches it; a name entry does not (security review NET-1).
fn private(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(a) => {
            let o = a.octets();
            a.is_private() || (o[0] == 100 && (o[1] & 0xc0) == 64)
        }
        IpAddr::V6(a) => (a.segments()[0] & 0xfe00) == 0xfc00,
    }
}

fn bits(ip: IpAddr) -> (u128, u8) {
    match ip {
        IpAddr::V4(a) => (u32::from(a) as u128, 32),
        IpAddr::V6(a) => (u128::from(a), 128),
    }
}

/// `ip` (already [`plain`]) is inside the network of `e`, whatever the port. A special address
/// only inside an entry of the same class that is no wider than the class.
fn covers(e: &Allow, ip: IpAddr) -> bool {
    let (a, n) = bits(ip);
    let (b, m) = bits(e.net);
    if n != m {
        return false;
    }
    if let Some((c, len)) = class(ip) {
        if class(e.net).map(|x| x.0) != Some(c) || e.prefix < len {
            return false;
        }
    }
    let shift = u32::from(n - e.prefix);
    shift >= 128 || (a >> shift) == (b >> shift)
}

/// One `<address>:<port>` entry, either form.
enum Entry {
    Ip(Allow),
    Name(NameAllow),
}

/// `udp`, `bind` or `broadcast` at the head of an entry, in another case than ours. A host name is
/// read without regard to case and written in lower case, so such a "name" would come back from
/// [`NetPolicy::text`] as a right that nobody gave.
fn miswritten(e: &str, words: &[&str]) -> bool {
    e.split_once(':')
        .is_some_and(|(l, _)| words.iter().any(|w| l != *w && l.eq_ignore_ascii_case(w)))
}

/// `e` without its `udp:` mark; `whole` is what an error names.
fn entry(e: &str, whole: &str) -> Result<Entry, NetError> {
    let (addr, port) = e
        .rsplit_once(':')
        .ok_or_else(|| NetError::Form(whole.to_owned()))?;
    let port = port_of(port, whole)?;
    let (wildcard, name) = match addr.strip_prefix("*.") {
        Some(n) => (true, n),
        None => (false, addr),
    };
    if host_name(name) {
        return Ok(Entry::Name(NameAllow {
            name: if wildcard {
                format!(".{}", name.to_ascii_lowercase())
            } else {
                name.to_ascii_lowercase()
            },
            wildcard,
            port,
        }));
    }
    if wildcard {
        return Err(NetError::Wildcard(whole.to_owned()));
    }
    let (ip, prefix) = match addr.split_once('/') {
        Some((ip, p)) => (ip, Some(p)),
        None => (addr, None),
    };
    let ip: IpAddr = ip
        .trim_start_matches('[')
        .trim_end_matches(']')
        .parse()
        .map_err(|_: std::net::AddrParseError| NetError::Address(whole.to_owned()))?;
    let ip = plain(ip);
    let max = bits(ip).1;
    let prefix = match prefix {
        Some(p) => p
            .trim_end_matches(']')
            .parse::<u8>()
            .ok()
            .filter(|p| *p <= max)
            .ok_or_else(|| NetError::Prefix(whole.to_owned()))?,
        None => max,
    };
    Ok(Entry::Ip(Allow {
        net: ip,
        prefix,
        port,
    }))
}

fn port_of(text: &str, whole: &str) -> Result<u16, NetError> {
    text.parse()
        .map_err(|_: std::num::ParseIntError| NetError::Port(whole.to_owned()))
}

/// The entries of a network list, as [`NetPolicy::parse`] takes them apart.
pub fn entries(text: &str) -> impl Iterator<Item = &str> {
    text.split([',', ' ', '\n', '\r', '\t'])
        .filter(|e| !e.is_empty())
}

fn entry_text(ips: &[Allow], names: &[NameAllow], mark: &str) -> Vec<String> {
    let ips = ips.iter().map(|a| match a.net {
        IpAddr::V4(ip) => format!("{mark}{ip}/{}:{}", a.prefix, a.port),
        IpAddr::V6(ip) => format!("{mark}[{ip}]/{}:{}", a.prefix, a.port),
    });
    let names = names.iter().map(|n| {
        if n.wildcard {
            format!("{mark}*{}:{}", n.name, n.port)
        } else {
            format!("{mark}{}:{}", n.name, n.port)
        }
    });
    ips.chain(names).collect()
}

/// Why an entry of an allowlist does not parse ([`NetPolicy::parse`]); each names the entry.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NetError {
    #[error("{0}: <ip>[/<prefix>]:<port> or <host>:<port>")]
    Form(String),
    #[error("{0}: bad port")]
    Port(String),
    #[error("{0}: *. goes before a host name")]
    Wildcard(String),
    #[error("{0}: an IP literal or a host name")]
    Address(String),
    #[error("{0}: udp, bind and broadcast are written in lower case")]
    Word(String),
    #[error("{0}: bad prefix")]
    Prefix(String),
}

impl From<NetError> for String {
    fn from(e: NetError) -> Self {
        e.to_string()
    }
}

impl NetPolicy {
    /// Entries separated by commas, spaces or new lines:
    /// `10.0.5.0/24:502`, `192.168.1.20:502` (one address), `[fd00::]/64:502`,
    /// and host names for TLS: `db.example.com:5432`, `*.example.com:443`.
    ///
    /// For datagrams the same with the mark `udp:` (`udp:10.0.5.0/24:161`,
    /// `udp:224.0.23.12:3671`), `udp:bind:<port>` to bind a local port and
    /// `udp:broadcast:<port>` to send broadcasts to a port (ADR 0086).
    pub fn parse(text: &str) -> Result<Self, NetError> {
        let mut out = Self::default();
        for e in entries(text) {
            let Some(udp) = e.strip_prefix(UDP) else {
                if miswritten(e, &[UDP.trim_end_matches(':')]) {
                    return Err(NetError::Word(e.to_owned()));
                }
                match entry(e, e)? {
                    Entry::Ip(a) => out.ips.push(a),
                    Entry::Name(n) => out.names.push(n),
                }
                continue;
            };
            let word = |w: &str| -> Result<Option<u16>, NetError> {
                match udp.split_once(':') {
                    Some((l, port)) if l == w => port_of(port, e).map(Some),
                    _ => Ok(None),
                }
            };
            if let Some(port) = word(BIND)? {
                out.udp.bind.push(port);
            } else if let Some(port) = word(BROADCAST)? {
                out.udp.broadcast.push(port);
            } else if miswritten(udp, &[BIND, BROADCAST]) {
                return Err(NetError::Word(e.to_owned()));
            } else {
                match entry(udp, e)? {
                    Entry::Ip(a) => out.udp.ips.push(a),
                    Entry::Name(n) => out.udp.names.push(n),
                }
            }
        }
        Ok(out)
    }

    /// No entry at all, for TCP or for datagrams.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// The policy as text [`Self::parse`] reads back to the same policy: one entry per
    /// address or name, joined by `,`. For an app that is told its allowlist
    /// ([`crate::App::PLACE`]).
    pub fn text(&self) -> String {
        let mut out = entry_text(&self.ips, &self.names, "");
        out.extend(entry_text(&self.udp.ips, &self.udp.names, UDP));
        out.extend(self.udp.bind.iter().map(|p| format!("{UDP}{BIND}:{p}")));
        out.extend(
            self.udp
                .broadcast
                .iter()
                .map(|p| format!("{UDP}{BROADCAST}:{p}")),
        );
        out.join(",")
    }

    /// An entry for TCP is there.
    pub fn has_tcp(&self) -> bool {
        !(self.ips.is_empty() && self.names.is_empty())
    }

    /// A `udp:` entry of any kind is there.
    pub fn has_udp(&self) -> bool {
        self.udp != UdpPolicy::default()
    }

    /// A `udp:` entry names an address or a host: more than a local port or broadcasts.
    pub fn has_udp_peer(&self) -> bool {
        !(self.udp.ips.is_empty() && self.udp.names.is_empty())
    }

    /// A datagram may go to `ip:port`: it is inside a `udp:` address entry with this port, under
    /// the class rule of [`Self::allows`]. `255.255.255.255` needs [`Self::udp_broadcast`].
    pub fn udp_send(&self, ip: IpAddr, port: u16) -> bool {
        let ip = plain(ip);
        self.udp.ips.iter().any(|e| e.port == port && covers(e, ip))
    }

    /// A datagram from `ip` may be received: a `udp:` address entry covers it. The port of the
    /// sender is not looked at, because servers answer from other ports. The members of a
    /// multicast group send from their own addresses, so the group's entry does not cover them.
    pub fn udp_from(&self, ip: IpAddr) -> bool {
        let ip = plain(ip);
        self.udp.ips.iter().any(|e| covers(e, ip))
    }

    /// The local port `port` may be bound: `udp:bind:<port>`, or 0 (any free port).
    pub fn udp_bind(&self, port: u16) -> bool {
        port == 0 || self.udp.bind.contains(&port)
    }

    /// Broadcasts may go to `port` (`udp:broadcast:<port>`); `None`: to any port at all, which is
    /// what the `broadcast` option of a socket needs.
    pub fn udp_broadcast(&self, port: Option<u16>) -> bool {
        match port {
            Some(p) => self.udp.broadcast.contains(&p),
            None => !self.udp.broadcast.is_empty(),
        }
    }

    /// The multicast group `ip` may be joined: an entry names exactly this group. A network of
    /// groups (`udp:224.0.0.0/4:<port>`) allows sending to them, not joining one.
    pub fn udp_group(&self, ip: IpAddr) -> bool {
        let ip = plain(ip);
        ip.is_multicast()
            && self
                .udp
                .ips
                .iter()
                .any(|e| e.net == ip && e.prefix == bits(ip).1)
    }

    /// The ports that `udp:` name entries give for `host`; empty: the name may not be resolved.
    pub fn udp_name_ports(&self, host: &str) -> Vec<u16> {
        self.udp
            .names
            .iter()
            .filter(|n| n.matches_name(host))
            .map(|n| n.port)
            .collect()
    }

    /// A name entry for TCP matches `host` with this port. It opens the public addresses of the
    /// name only ([`Self::public`]).
    pub fn tcp_name(&self, host: &str, port: u16) -> bool {
        self.names.iter().any(|n| n.matches(host, port))
    }

    /// An address that a name entry may open: public, as for TCP ([`Self::allows_named`]).
    pub fn public(ip: IpAddr) -> bool {
        let ip = plain(ip);
        class(ip).is_none() && !private(ip)
    }

    /// An address of no special class (loopback, link-local, multicast, metadata, …): public or
    /// private. What a person types as the address of a device is a grant for such a one only.
    pub fn ordinary(ip: IpAddr) -> bool {
        class(plain(ip)).is_none()
    }

    /// `host` (a name the link asked for), resolved to `ip`, may be reached
    /// on `port` (plain TCP or TLS): `ip` is inside an IP entry, or `host`
    /// matches a name entry and `ip` is a public address. A name never opens
    /// a special address (loopback, link-local, metadata, …) nor a private
    /// one (RFC 1918, `100.64/10`, `fc00::/7`): a name that resolves there
    /// needs an IP entry for that address, so whoever answers for the name in
    /// DNS cannot point a link at the host or its LAN (security review NET-1).
    pub fn allows_named(&self, host: &str, ip: IpAddr, port: u16) -> bool {
        self.allows(ip, port) || (Self::public(ip) && self.tcp_name(host, port))
    }

    /// `ip:port` is inside an entry. A special address (loopback,
    /// link-local, …) only inside an entry of the same class that is no
    /// wider than the class: `0.0.0.0/0` does not reach `127.0.0.1`.
    pub fn allows(&self, ip: IpAddr, port: u16) -> bool {
        let ip = plain(ip);
        self.ips.iter().any(|e| e.port == port && covers(e, ip))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Review of PR 301: what `text` writes gives no right that `parse` did not read.
    #[test]
    fn a_reserved_word_in_another_case_is_no_host_name() {
        for bad in [
            "udp:BIND:47808",
            "udp:Broadcast:47808",
            "UDP:5353",
            "Udp:bind:5353",
        ] {
            assert_eq!(
                NetPolicy::parse(bad),
                Err(NetError::Word(bad.to_owned())),
                "{bad}"
            );
        }
        // a name that only begins so, and the same words for TCP
        for ok in ["udp:bind.example.com:53", "BIND:80", "udp:binder:53"] {
            let p = NetPolicy::parse(ok).unwrap();
            assert_eq!(NetPolicy::parse(&p.text()).unwrap(), p, "{ok}");
            assert!(!p.udp_bind(53) && !p.udp_bind(80), "{ok}");
        }
    }

    #[test]
    fn the_text_of_a_policy_reads_back() {
        for text in [
            "",
            "10.0.5.0/24:502, 192.168.1.20:1502\n[fd00::]/64:502 127.0.0.1:9",
            "db.Example.com:5432,*.azure-devices.net:8883,[::1]:1883",
            "udp:10.0.5.0/24:161,udp:[fd00::]/64:161,udp:Agent.example.com:161,udp:*.x.org:53",
            "udp:bind:47808,udp:broadcast:47808,10.0.5.0/24:502,udp:224.0.23.12:3671",
        ] {
            let p = NetPolicy::parse(text).unwrap();
            assert_eq!(
                NetPolicy::parse(&p.text()).unwrap(),
                p,
                "{text}: {}",
                p.text()
            );
        }
    }

    #[test]
    fn net_policy() {
        let p = NetPolicy::parse("10.0.5.0/24:502, 192.168.1.20:1502\n[fd00::]/64:502 127.0.0.1:9")
            .unwrap();
        let ip = |s: &str| s.parse::<core::net::IpAddr>().unwrap();
        assert!(p.allows(ip("10.0.5.77"), 502));
        assert!(!p.allows(ip("10.0.6.1"), 502));
        assert!(!p.allows(ip("10.0.5.77"), 503));
        assert!(p.allows(ip("192.168.1.20"), 1502));
        assert!(!p.allows(ip("192.168.1.21"), 1502));
        assert!(p.allows(ip("fd00::1:2"), 502));
        assert!(p.allows(ip("127.0.0.1"), 9));
        assert!(p.allows(ip("::ffff:10.0.5.1"), 502), "v4-mapped is v4");
        let any = NetPolicy::parse("0.0.0.0/0:502, [::]/0:502").unwrap();
        assert!(any.allows(ip("8.8.8.8"), 502));
        for special in [
            "127.0.0.1",
            "169.254.169.254",
            "0.0.0.0",
            "0.1.2.3",
            "224.0.0.1",
            "::1",
            "fe80::1",
            "fec0::1",
            "::ffff:127.0.0.1",
            "::7f00:1",
            "64:ff9b::7f00:1",
            "64:ff9b:1::7f00:1",
            "2002:7f00:1::1",
            "fd00:ec2::254",
        ] {
            assert!(!any.allows(ip(special), 502), "{special}");
        }
        // private ranges are ordinary: devices live there
        for private in ["10.1.2.3", "192.168.1.5", "172.16.0.9", "fd12::5"] {
            assert!(any.allows(ip(private), 502), "{private}");
        }
        // a special address needs an entry of its class
        let nat64 = NetPolicy::parse("[64:ff9b::]/96:502").unwrap();
        assert!(nat64.allows(ip("64:ff9b::a00:5"), 502));
        for bad in [
            "10.0.0.1",
            "10.0.0.0/33:502",
            "10.0.0.1:99999",
            "*.10.0.0.1:443",
            "bad_name.example:443",
            "-x.example:443",
        ] {
            assert!(NetPolicy::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn host_names_for_tls() {
        let ip = |s: &str| s.parse::<core::net::IpAddr>().unwrap();
        let p = NetPolicy::parse("DB.example.com:5432, *.influx.cloud:443").unwrap();
        assert!(!p.is_empty());
        // a listed name, resolved to a public address
        assert!(p.allows_named("db.example.com", ip("203.0.113.7"), 5432));
        assert!(p.allows_named("db.example.com.", ip("203.0.113.7"), 5432));
        // a name never opens a private address (review NET-1): DNS could point it at the LAN
        for lan in [
            "10.0.0.7",
            "172.16.4.1",
            "192.168.1.9",
            "100.64.0.1",
            "fd12::5",
            "::ffff:10.0.0.7",
        ] {
            assert!(!p.allows_named("db.example.com", ip(lan), 5432), "{lan}");
        }
        // an IP entry for it does
        let lan = NetPolicy::parse("db.example.com:5432, 10.0.0.0/24:5432").unwrap();
        assert!(lan.allows_named("db.example.com", ip("10.0.0.7"), 5432));
        assert!(!lan.allows_named("db.example.com", ip("10.0.1.7"), 5432));
        assert!(!p.allows_named("db.example.com", ip("203.0.113.7"), 5433));
        assert!(!p.allows_named("other.example.com", ip("203.0.113.7"), 5432));
        // a wildcard covers names below it, not the domain itself
        assert!(p.allows_named("eu.influx.cloud", ip("203.0.113.8"), 443));
        assert!(p.allows_named("a.b.influx.cloud", ip("203.0.113.8"), 443));
        assert!(!p.allows_named("influx.cloud", ip("203.0.113.8"), 443));
        assert!(!p.allows_named("evilinflux.cloud", ip("203.0.113.8"), 443));
        // a name never opens a special address (DNS rebinding)
        for special in ["127.0.0.1", "169.254.169.254", "::1", "fd00:ec2::254"] {
            assert!(
                !p.allows_named("db.example.com", ip(special), 5432),
                "{special}"
            );
        }
        // unless an IP entry of that class allows it
        let local = NetPolicy::parse("localhost:5432, 127.0.0.1:5432").unwrap();
        assert!(local.allows_named("localhost", ip("127.0.0.1"), 5432));
        // an IP entry still works for any name
        let by_ip = NetPolicy::parse("203.0.113.0/24:443").unwrap();
        assert!(by_ip.allows_named("anything.example", ip("203.0.113.9"), 443));
        // a name entry is no IP entry: the address alone, without the name, is not allowed
        assert!(!p.allows(ip("203.0.113.7"), 5432));
    }

    #[test]
    fn datagram_entries_are_apart_from_tcp() {
        let ip = |s: &str| s.parse::<core::net::IpAddr>().unwrap();
        let tcp = NetPolicy::parse("10.0.5.0/24:161, agent.example.com:161").unwrap();
        assert!(tcp.allows(ip("10.0.5.1"), 161));
        assert!(!tcp.has_udp());
        assert!(!tcp.udp_send(ip("10.0.5.1"), 161), "TCP never opens UDP");
        assert!(!tcp.udp_from(ip("10.0.5.1")));
        assert!(tcp.udp_name_ports("agent.example.com").is_empty());
        let udp = NetPolicy::parse("udp:10.0.5.0/24:161 udp:agent.example.com:161").unwrap();
        assert!(udp.has_udp() && !udp.is_empty());
        assert!(udp.has_udp_peer());
        let own = NetPolicy::parse("udp:bind:161 udp:broadcast:161").unwrap();
        assert!(own.has_udp() && !own.has_udp_peer());
        assert!(!udp.allows(ip("10.0.5.1"), 161), "UDP never opens TCP");
        assert!(!udp.allows_named("agent.example.com", ip("203.0.113.7"), 161));
        assert!(udp.udp_send(ip("10.0.5.1"), 161));
        assert!(udp.udp_send(ip("::ffff:10.0.5.1"), 161), "v4-mapped is v4");
        assert!(!udp.udp_send(ip("10.0.5.1"), 162));
        assert!(!udp.udp_send(ip("10.0.6.1"), 161));
        assert!(udp.udp_from(ip("10.0.5.9")) && !udp.udp_from(ip("10.0.6.9")));
        assert_eq!(udp.udp_name_ports("Agent.example.com."), [161]);
        assert!(udp.udp_name_ports("other.example.com").is_empty());
        // no bind, broadcast or group by itself
        assert!(udp.udp_bind(0) && !udp.udp_bind(161));
        assert!(!udp.udp_broadcast(None) && !udp.udp_broadcast(Some(161)));
        for bad in [
            "udp:502",
            "udp:bind",
            "udp:bind:x",
            "udp:bind:70000",
            "udp:broadcast:",
            "udp:10.0.0.0/33:161",
            "udp:udp:10.0.0.1:161",
        ] {
            assert!(NetPolicy::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn special_datagram_addresses_need_their_own_entry() {
        let ip = |s: &str| s.parse::<core::net::IpAddr>().unwrap();
        let any = NetPolicy::parse("udp:0.0.0.0/0:161 udp:[::]/0:161").unwrap();
        assert!(any.udp_send(ip("8.8.8.8"), 161));
        for special in [
            "127.0.0.1",
            "169.254.169.254",
            "0.0.0.0",
            "224.0.23.12",
            "255.255.255.255",
            "::1",
            "fe80::1",
            "ff02::1",
            "::ffff:127.0.0.1",
        ] {
            assert!(!any.udp_send(ip(special), 161), "{special}");
            assert!(!any.udp_from(ip(special)), "{special}");
            assert!(!any.udp_group(ip(special)), "{special}");
        }
        let p = NetPolicy::parse(
            "udp:224.0.0.0/4:3671 udp:224.0.23.12:3671 udp:10.0.0.1:1 udp:broadcast:47808 \
             udp:bind:47808",
        )
        .unwrap();
        assert!(p.udp_send(ip("239.1.2.3"), 3671));
        assert!(p.udp_group(ip("224.0.23.12")));
        assert!(!p.udp_group(ip("239.1.2.3")), "a network of groups");
        assert!(!p.udp_group(ip("10.0.0.1")), "no group");
        assert!(p.udp_broadcast(None) && p.udp_broadcast(Some(47808)));
        assert!(!p.udp_broadcast(Some(161)));
        assert!(p.udp_bind(47808) && !p.udp_bind(47809));
        assert!(!p.udp_send(ip("255.255.255.255"), 47808));
    }
}
