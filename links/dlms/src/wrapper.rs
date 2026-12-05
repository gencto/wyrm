//! The TCP/UDP wrapper of IEC 62056-47 (DLMS UA Green Book, 7.3.3.4):
//! an 8-octet header before each APDU.
//!
//! ```text
//! version (2) = 0x0001 | source wPort (2) | destination wPort (2) | length (2) | APDU
//! ```
//!
//! The client's wPort is its client SAP (16 for the public client), the
//! server's the logical device's address (1 for the management device).

use thiserror::Error;

pub const VERSION: u16 = 1;
pub const HEADER: usize = 8;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum WrapperError {
    #[error("wrapper version {0}, not 1")]
    Version(u16),
}

/// A wrapper header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    pub source: u16,
    pub dest: u16,
    pub len: u16,
}

impl Header {
    pub fn parse(b: &[u8; HEADER]) -> Result<Header, WrapperError> {
        let [v0, v1, s0, s1, d0, d1, l0, l1] = *b;
        let version = u16::from_be_bytes([v0, v1]);
        if version != VERSION {
            return Err(WrapperError::Version(version));
        }
        Ok(Header {
            source: u16::from_be_bytes([s0, s1]),
            dest: u16::from_be_bytes([d0, d1]),
            len: u16::from_be_bytes([l0, l1]),
        })
    }
}

/// One wrapped APDU; `None` when it is longer than a wrapper can say.
pub fn wrap(source: u16, dest: u16, apdu: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(HEADER + apdu.len());
    wrap_into(&mut out, source, dest, apdu).then_some(out)
}

/// Append one wrapped APDU to `out`; `false` (nothing appended) when it
/// is longer than a wrapper can say.
pub fn wrap_into(out: &mut Vec<u8>, source: u16, dest: u16, apdu: &[u8]) -> bool {
    let Ok(len) = u16::try_from(apdu.len()) else {
        return false;
    };
    out.reserve(HEADER + apdu.len());
    out.extend_from_slice(&VERSION.to_be_bytes());
    out.extend_from_slice(&source.to_be_bytes());
    out.extend_from_slice(&dest.to_be_bytes());
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(apdu);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Get request of the clock from client 16 to server 1 as Gurux
    /// traces show it over TCP:
    /// `00 01 00 10 00 01 00 0D C0 01 C1 00 08 00 00 01 00 00 FF 02 00`.
    #[test]
    fn wrapper_vector() {
        let apdu = [
            0xC0, 0x01, 0xC1, 0x00, 0x08, 0x00, 0x00, 0x01, 0x00, 0x00, 0xFF, 0x02, 0x00,
        ];
        let w = wrap(16, 1, &apdu).unwrap();
        assert_eq!(&w[..8], &[0x00, 0x01, 0x00, 0x10, 0x00, 0x01, 0x00, 0x0D]);
        let h = Header::parse(&w[..8].try_into().unwrap()).unwrap();
        assert_eq!(
            h,
            Header {
                source: 16,
                dest: 1,
                len: 13
            }
        );
        assert_eq!(
            Header::parse(&[0, 2, 0, 1, 0, 16, 0, 0]),
            Err(WrapperError::Version(2))
        );
    }
}
