//! The EtherNet/IP encapsulation layer (CIP Vol 2 chapter 2): the 24-byte
//! header, the common packet format (CPF) of `SendRRData` and
//! `SendUnitData`, and `RegisterSession`. Pure: no I/O.

use crate::cip::{CipError, Reader};

/// The length of an encapsulation header.
pub const HEADER: usize = 24;
/// The most data bytes of one encapsulation packet this link takes.
pub const MAX_DATA: usize = 65_511;

pub const NOP: u16 = 0x0000;
pub const LIST_IDENTITY: u16 = 0x0063;
pub const REGISTER_SESSION: u16 = 0x0065;
pub const UNREGISTER_SESSION: u16 = 0x0066;
pub const SEND_RR_DATA: u16 = 0x006F;
pub const SEND_UNIT_DATA: u16 = 0x0070;

/// CPF item types.
pub const ITEM_NULL: u16 = 0x0000;
pub const ITEM_IDENTITY: u16 = 0x000C;
pub const ITEM_CONNECTED_ADDRESS: u16 = 0x00A1;
pub const ITEM_CONNECTED_DATA: u16 = 0x00B1;
pub const ITEM_UNCONNECTED_DATA: u16 = 0x00B2;

/// One encapsulation packet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Packet {
    pub command: u16,
    pub session: u32,
    pub status: u32,
    pub context: [u8; 8],
    pub data: Vec<u8>,
}

impl Packet {
    pub fn new(command: u16, session: u32, context: [u8; 8], data: Vec<u8>) -> Packet {
        Packet {
            command,
            session,
            status: 0,
            context,
            data,
        }
    }

    pub fn encode(&self) -> Result<Vec<u8>, CipError> {
        let len = u16::try_from(self.data.len())
            .map_err(|e| CipError::Bad(format!("encapsulation data too long: {e}")))?;
        let mut out = Vec::with_capacity(HEADER + self.data.len());
        out.extend_from_slice(&self.command.to_le_bytes());
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&self.session.to_le_bytes());
        out.extend_from_slice(&self.status.to_le_bytes());
        out.extend_from_slice(&self.context);
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&self.data);
        Ok(out)
    }

    /// The whole packet at the start of `buf`, and its length; `None` when
    /// more bytes are needed.
    pub fn take(buf: &[u8]) -> Result<Option<(Packet, usize)>, CipError> {
        let Some(head) = buf.get(..HEADER) else {
            return Ok(None);
        };
        let mut r = Reader::new(head);
        let command = r.u16()?;
        let len = usize::from(r.u16()?);
        let session = r.u32()?;
        let status = r.u32()?;
        let mut context = [0u8; 8];
        context.copy_from_slice(r.bytes(8)?);
        r.skip(4)?; // options
        let Some(data) = buf.get(HEADER..HEADER + len) else {
            return Ok(None);
        };
        Ok(Some((
            Packet {
                command,
                session,
                status,
                context,
                data: data.to_vec(),
            },
            HEADER + len,
        )))
    }
}

/// The data of `RegisterSession`: protocol version 1, no options.
pub fn register_data() -> Vec<u8> {
    vec![1, 0, 0, 0]
}

/// The text of an encapsulation status.
pub fn status_text(status: u32) -> String {
    let what = match status {
        0x0001 => "invalid or unsupported command",
        0x0002 => "insufficient memory in the target",
        0x0003 => "poorly formed or incorrect data",
        0x0064 => "invalid session handle",
        0x0065 => "invalid length",
        0x0069 => "unsupported protocol version",
        _ => "unknown status",
    };
    format!("encapsulation status 0x{status:04X}: {what}")
}

/// One CPF item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub kind: u16,
    pub data: Vec<u8>,
}

/// The data of a `SendRRData`/`SendUnitData`: interface handle 0,
/// timeout 0, the items.
pub fn cpf(items: &[Item]) -> Result<Vec<u8>, CipError> {
    let count = u16::try_from(items.len()).map_err(|e| CipError::Bad(format!("items: {e}")))?;
    let mut out = Vec::new();
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    for it in items {
        let len = u16::try_from(it.data.len())
            .map_err(|e| CipError::Bad(format!("item too long: {e}")))?;
        out.extend_from_slice(&it.kind.to_le_bytes());
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&it.data);
    }
    Ok(out)
}

/// The items of a `SendRRData`/`SendUnitData`.
pub fn parse_cpf(data: &[u8]) -> Result<Vec<Item>, CipError> {
    let mut r = Reader::new(data);
    r.skip(6)?; // interface handle, timeout
    let count = r.u16()?;
    let mut items = Vec::with_capacity(usize::from(count).min(8));
    for _ in 0..count {
        let kind = r.u16()?;
        let len = usize::from(r.u16()?);
        items.push(Item {
            kind,
            data: r.bytes(len)?.to_vec(),
        });
    }
    Ok(items)
}

/// The items of an unconnected request.
pub fn unconnected(cip: Vec<u8>) -> [Item; 2] {
    [
        Item {
            kind: ITEM_NULL,
            data: Vec::new(),
        },
        Item {
            kind: ITEM_UNCONNECTED_DATA,
            data: cip,
        },
    ]
}

/// The items of a connected request on `conn_id` with `seq`.
pub fn connected(conn_id: u32, seq: u16, cip: &[u8]) -> [Item; 2] {
    let mut data = Vec::with_capacity(2 + cip.len());
    data.extend_from_slice(&seq.to_le_bytes());
    data.extend_from_slice(cip);
    [
        Item {
            kind: ITEM_CONNECTED_ADDRESS,
            data: conn_id.to_le_bytes().to_vec(),
        },
        Item {
            kind: ITEM_CONNECTED_DATA,
            data,
        },
    ]
}

/// The item of `kind`.
pub fn item(items: &[Item], kind: u16) -> Option<&[u8]> {
    items
        .iter()
        .find(|i| i.kind == kind)
        .map(|i| i.data.as_slice())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packets_and_items_round_trip() {
        let p = Packet::new(SEND_RR_DATA, 7, [1, 2, 3, 4, 5, 6, 7, 8], vec![9; 5]);
        let mut bytes = p.encode().unwrap();
        assert_eq!(bytes.len(), 29);
        assert_eq!(Packet::take(&bytes[..28]).unwrap(), None);
        bytes.push(0xEE);
        let (q, used) = Packet::take(&bytes).unwrap().unwrap();
        assert_eq!((q, used), (p, 29));

        let data = cpf(&connected(0x1122_3344, 5, &[0x4C, 0])).unwrap();
        let items = parse_cpf(&data).unwrap();
        assert_eq!(
            item(&items, ITEM_CONNECTED_ADDRESS),
            Some(&[0x44, 0x33, 0x22, 0x11][..])
        );
        assert_eq!(
            item(&items, ITEM_CONNECTED_DATA),
            Some(&[5, 0, 0x4C, 0][..])
        );
        assert!(parse_cpf(&data[..data.len() - 1]).is_err());
        assert!(status_text(0x64).contains("session"));
    }
}
