//! The opening of an optical probe in IEC 62056-21 mode E: at 300 baud
//! 7E1 the client asks `/?!`, the meter tells its identification with the
//! highest rate it takes, the client acknowledges with `ACK 2 Z 2` (HDLC
//! protocol, rate `Z`), and both go on with HDLC at that rate, 8N1.

use std::time::Duration;
use thiserror::Error;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio_serial::SerialPort;

/// The sign-on request.
pub const REQUEST: &[u8] = b"/?!\r\n";
/// The opening's own rate.
pub const OPENING_BAUD: u32 = 300;
/// How long the meter takes to switch to the agreed rate after the
/// acknowledgement (IEC 62056-21: 200 ms at most… 1500 ms at most for the
/// reply; wait the usual 300 ms).
pub const SWITCH: Duration = Duration::from_millis(300);
/// The longest identification line.
const MAX_IDENT: usize = 64;

#[derive(Debug, Error)]
pub enum OpticalError {
    #[error("optical probe: {0}")]
    Io(#[from] std::io::Error),
    #[error("optical probe: serial port: {0}")]
    Serial(#[from] tokio_serial::Error),
    #[error("optical probe: no identification within {0:?}")]
    Silent(Duration),
    #[error("optical probe: identification {0:?} is not one of IEC 62056-21")]
    Ident(String),
}

/// The baud rate of a rate character (`0` = 300 … `6` = 19200).
pub fn baud_of(c: u8) -> Option<u32> {
    match c {
        b'0' => Some(300),
        b'1' => Some(600),
        b'2' => Some(1200),
        b'3' => Some(2400),
        b'4' => Some(4800),
        b'5' => Some(9600),
        b'6' => Some(19200),
        _ => None,
    }
}

/// The rate character of the highest rate up to `baud`.
pub fn char_of(baud: u32) -> u8 {
    b"654321"
        .iter()
        .copied()
        .find(|c| baud_of(*c).is_some_and(|b| b <= baud))
        .unwrap_or(b'0')
}

/// The rate character of an identification line `/XXXZ<ident>\r\n`.
pub fn ident_rate(line: &[u8]) -> Option<u8> {
    match line {
        [b'/', m1, m2, m3, z, ..] if [m1, m2, m3].iter().all(|c| c.is_ascii_alphanumeric()) => {
            baud_of(*z).map(|_| *z)
        }
        _ => None,
    }
}

/// The acknowledgement of mode E: HDLC (`2`) at rate `z`.
pub fn ack(z: u8) -> [u8; 6] {
    [0x06, b'2', z, b'2', b'\r', b'\n']
}

/// Run the opening on `port` and leave it at the agreed rate, 8N1. The
/// rate is the meter's highest, at most `max_baud`. Returns the meter's
/// identification.
pub async fn open(
    port: &mut tokio_serial::SerialStream,
    max_baud: u32,
    timeout: Duration,
) -> Result<String, OpticalError> {
    port.set_baud_rate(OPENING_BAUD)?;
    port.set_data_bits(tokio_serial::DataBits::Seven)?;
    port.set_parity(tokio_serial::Parity::Even)?;
    port.set_stop_bits(tokio_serial::StopBits::One)?;
    port.write_all(REQUEST).await?;
    port.flush().await?;
    let line = tokio::time::timeout(timeout, read_line(port))
        .await
        .map_err(|_elapsed| OpticalError::Silent(timeout))??;
    let text: String = line
        .iter()
        .map(|b| char::from(*b & 0x7F))
        .filter(|c| !c.is_control())
        .collect();
    let z = ident_rate(&line).ok_or_else(|| OpticalError::Ident(text.clone()))?;
    let z = z.min(char_of(max_baud));
    port.write_all(&ack(z)).await?;
    port.flush().await?;
    tokio::time::sleep(SWITCH).await;
    port.set_baud_rate(baud_of(z).unwrap_or(OPENING_BAUD))?;
    port.set_data_bits(tokio_serial::DataBits::Eight)?;
    port.set_parity(tokio_serial::Parity::None)?;
    Ok(text)
}

/// One line up to CR LF (7 data bits: the parity bit is cut off).
async fn read_line(port: &mut tokio_serial::SerialStream) -> Result<Vec<u8>, OpticalError> {
    let mut line = Vec::new();
    loop {
        let b = port.read_u8().await? & 0x7F;
        if line.is_empty() && b != b'/' {
            continue; // the echo of our request or noise
        }
        line.push(b);
        if line.ends_with(b"\r\n") || line.len() >= MAX_IDENT {
            return Ok(line);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// IEC 62056-21 annex examples: `/LGZ5\2ZMD3104407.B32` offers 9600
    /// baud (`5`); the mode E acknowledgement is `ACK 2 5 2 CR LF`.
    #[test]
    fn mode_e_messages() {
        let line = b"/LGZ5\\2ZMD3104407.B32\r\n";
        assert_eq!(ident_rate(line), Some(b'5'));
        assert_eq!(baud_of(b'5'), Some(9600));
        assert_eq!(ack(b'5'), [0x06, 0x32, 0x35, 0x32, 0x0D, 0x0A]);
        assert_eq!(char_of(4800), b'4');
        assert_eq!(char_of(100), b'0');
        assert_eq!(ident_rate(b"garbage"), None);
        assert_eq!(REQUEST, [0x2F, 0x3F, 0x21, 0x0D, 0x0A]);
    }
}
