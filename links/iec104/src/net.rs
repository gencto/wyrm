//! `allowed_peers` of the controlled station (`tcp_server`): IP addresses
//! and networks, as in the DNP3 link's listener.

use std::net::IpAddr;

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn networks() {
        let n = parse_allowed(" 10.0.0.0/8, 192.168.1.7 ,::1").unwrap();
        assert_eq!(n.len(), 3);
        let ip = |s: &str| s.parse::<IpAddr>().unwrap();
        assert!(n.iter().any(|x| x.contains(ip("10.1.2.3"))));
        assert!(n.iter().any(|x| x.contains(ip("192.168.1.7"))));
        assert!(!n.iter().any(|x| x.contains(ip("192.168.1.8"))));
        assert!(n.iter().any(|x| x.contains(ip("::1"))));
        assert!(n.iter().any(|x| x.contains(ip("::ffff:10.0.0.1"))));
        assert_eq!(parse_allowed("").unwrap(), vec![]);
        assert!(parse_allowed("10.0.0.0/33").is_err());
        assert!(parse_allowed("host").is_err());
        assert!(Net::parse("0.0.0.0/0").unwrap().contains(ip("8.8.8.8")));
    }
}
