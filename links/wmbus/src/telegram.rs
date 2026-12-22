//! What follows the link layer of a wireless M-Bus frame, up to its data
//! records: the extended link layer (ELL, EN 13757-4 §13.2), the
//! authentication and fragmentation layer (AFL, EN 13757-7 §6), the
//! transport layer header (TPL, EN 13757-7 §7) with its security modes 0,
//! 5 and 7, then the records of EN 13757-3, read by the wired link's codec.
//!
//! [`peek`] reads what needs no key (a meter heard before it is known);
//! [`decode`] decrypts with the meter's key and checks what can be checked:
//! the `2F 2F` that starts a payload of mode 5 and 7, the payload CRC of an
//! ELL with AES-CTR, the AFL's MAC of mode 7 with a derived key.
//!
//! Not supported (refused with a reason, the meter is still heard): compact
//! frames (CI 79, they need the meter's format frame), fragmented AFL
//! messages, ELL with a security other than AES-CTR, TPL security modes
//! other than 0, 5 and 7 (mode 10, AES-CCM, of OMS 5 among them),
//! manufacturer specific application layers.

use crate::crypto::{self, Derived, Key, BLOCK};
use crate::frame::Dll;
use wyrm_link_mbus::frame::Ci;
use wyrm_link_mbus::records::{self, Header, Id, Ident, RecordError, Telegram};
use wyrm_link_mbus::units::{Manufacturer, Medium};

/// CI: TPL with the short header (ACC, STS, CFG).
const CI_SHORT: u8 = 0x7A;
/// CI: TPL with the long header (ID, M, version, type, ACC, STS, CFG).
const CI_LONG: u8 = 0x72;
/// CI: application data without a TPL header.
const CI_NONE: u8 = 0x78;
/// CI: a compact frame.
const CI_COMPACT: u8 = 0x79;
/// CI: AFL.
const CI_AFL: u8 = 0x90;
/// CI: ELL I to IV (2, 8, 10, 16 bytes after the CI).
const CI_ELL: std::ops::RangeInclusive<u8> = 0x8C..=0x8F;
/// The two bytes a decrypted payload of modes 5 and 7 starts with.
const VERIFY: [u8; 2] = [0x2F, 0x2F];

wyrm_core::name_enum! {
    /// How a telegram is protected.
    pub enum Security as "wireless M-Bus security" without codec {
        None => "none",
        /// TPL mode 5: AES-128-CBC with the IV of the meter's address.
        Mode5 => "mode_5",
        /// TPL mode 7: AES-128-CBC, IV 0, key derived per message (OMS 4).
        Mode7 => "mode_7",
        /// ELL: AES-128-CTR.
        EllCtr => "ell_ctr",
    }
}

/// A telegram that cannot be read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DecodeError {
    #[error("the telegram ends early")]
    Truncated,
    #[error("the telegram is encrypted ({0}) and the meter has no key")]
    NoKey(Security),
    #[error("the telegram does not decrypt with the meter's key ({0}): wrong key?")]
    WrongKey(Security),
    #[error("the telegram's MAC does not check with the meter's key")]
    BadMac,
    /// The device has a key and does not take plain telegrams.
    #[error("the telegram is not encrypted, and the device has a key (accept_plain takes it)")]
    Plain,
    #[error("not supported: {0}")]
    Unsupported(String),
    #[error("records: {0}")]
    Records(#[from] RecordError),
}

/// What [`peek`] tells of a telegram without a key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Peeked {
    pub security: Security,
    /// The CI of the application layer (after ELL and AFL), if any.
    pub ci: Option<u8>,
    /// The meter behind a radio converter: the TPL's long header names it.
    pub inner: Option<Ident>,
}

/// A cursor over the bytes after the link layer.
struct Cur<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> Cur<'a> {
    fn byte(&mut self) -> Result<u8, DecodeError> {
        let v = *self.b.get(self.at).ok_or(DecodeError::Truncated)?;
        self.at += 1;
        Ok(v)
    }

    fn take<const N: usize>(&mut self) -> Result<[u8; N], DecodeError> {
        let s = self
            .b
            .get(self.at..self.at + N)
            .ok_or(DecodeError::Truncated)?;
        self.at += N;
        <[u8; N]>::try_from(s).map_err(|_e| DecodeError::Truncated)
    }

    fn peek(&self) -> Option<u8> {
        self.b.get(self.at).copied()
    }

    fn rest(&self) -> &'a [u8] {
        self.b.get(self.at..).unwrap_or_default()
    }
}

/// The extended link layer.
struct Ell {
    cc: u8,
    /// Session number with its security bits, if the ELL carries one.
    sn: Option<[u8; 4]>,
}

impl Ell {
    /// ELL security: the top three bits of the session number.
    fn security(&self) -> Result<Security, DecodeError> {
        let Some(sn) = self.sn else {
            return Ok(Security::None);
        };
        match sn[3] >> 5 {
            0 => Ok(Security::None),
            1 => Ok(Security::EllCtr),
            n => Err(DecodeError::Unsupported(format!("ELL security {n}"))),
        }
    }
}

fn read_ell(c: &mut Cur<'_>) -> Result<Option<Ell>, DecodeError> {
    let Some(ci) = c.peek().filter(|ci| CI_ELL.contains(ci)) else {
        return Ok(None);
    };
    c.byte()?;
    let cc = c.byte()?;
    let _acc = c.byte()?;
    // III and IV carry the address of the target.
    if ci & 0x02 != 0 {
        c.take::<8>()?;
    }
    // II and IV carry the session number and the payload CRC.
    let sn = if ci & 0x01 != 0 {
        Some(c.take::<4>()?)
    } else {
        None
    };
    Ok(Some(Ell { cc, sn }))
}

/// The authentication and fragmentation layer.
#[derive(Default)]
struct Afl {
    mcl: u8,
    counter: Option<[u8; 4]>,
    mac: Vec<u8>,
}

fn read_afl(c: &mut Cur<'_>) -> Result<Option<Afl>, DecodeError> {
    if c.peek() != Some(CI_AFL) {
        return Ok(None);
    }
    c.byte()?;
    let len = usize::from(c.byte()?);
    let end = c.at + len;
    let fc = u16::from_le_bytes(c.take::<2>()?);
    if fc & 0x4000 != 0 || fc & 0x00FF != 0 {
        return Err(DecodeError::Unsupported("a fragmented AFL message".into()));
    }
    let mut afl = Afl::default();
    if fc & 0x2000 != 0 {
        afl.mcl = c.byte()?;
    }
    if fc & 0x0200 != 0 {
        c.take::<2>()?;
    }
    if fc & 0x0800 != 0 {
        afl.counter = Some(c.take::<4>()?);
    }
    if fc & 0x0400 != 0 {
        let n = match afl.mcl & 0x0F {
            3 => 2,
            4 => 4,
            5 => 8,
            6 => 12,
            7 => 16,
            t => return Err(DecodeError::Unsupported(format!("AFL authentication {t}"))),
        };
        for _ in 0..n {
            afl.mac.push(c.byte()?);
        }
    }
    if fc & 0x1000 != 0 {
        c.take::<2>()?;
    }
    if c.at > end {
        return Err(DecodeError::Truncated);
    }
    c.at = end;
    Ok(Some(afl))
}

/// The TPL header.
struct Tpl {
    ci: u8,
    /// The long header's identification (8 bytes as on the wire).
    long: Option<[u8; 8]>,
    acc: u8,
    sts: u8,
    cfg: u16,
    /// The extension of mode 7.
    cfg_ext: Option<u8>,
}

impl Tpl {
    fn mode(&self) -> u16 {
        (self.cfg >> 8) & 0x1F
    }

    /// Encrypted blocks (modes 5 and 7); 0 = every whole block.
    fn blocks(&self) -> usize {
        usize::from((self.cfg >> 4) & 0x0F)
    }

    fn security(&self) -> Result<Security, DecodeError> {
        match self.mode() {
            0 => Ok(Security::None),
            5 => Ok(Security::Mode5),
            7 => Ok(Security::Mode7),
            m => Err(DecodeError::Unsupported(format!("TPL security mode {m}"))),
        }
    }
}

fn ident_of(long: [u8; 8]) -> Ident {
    let [i0, i1, i2, i3, m0, m1, v, t] = long;
    Ident {
        id: Id([i3, i2, i1, i0]),
        manufacturer: Manufacturer(u16::from_le_bytes([m0, m1])),
        version: v,
        medium: Medium(t),
    }
}

fn read_tpl(c: &mut Cur<'_>) -> Result<Tpl, DecodeError> {
    let ci = c.byte()?;
    let long = match ci {
        CI_SHORT => None,
        CI_LONG => Some(c.take::<8>()?),
        CI_NONE => {
            return Ok(Tpl {
                ci,
                long: None,
                acc: 0,
                sts: 0,
                cfg: 0,
                cfg_ext: None,
            })
        }
        CI_COMPACT => {
            return Err(DecodeError::Unsupported(
                "a compact frame (CI 79): it needs the meter's format frame".into(),
            ))
        }
        other => {
            return Err(DecodeError::Unsupported(format!(
                "application layer CI {}",
                wyrm_core::hex::encode_upper([other])
            )))
        }
    };
    let acc = c.byte()?;
    let sts = c.byte()?;
    let cfg = u16::from_le_bytes(c.take::<2>()?);
    let mut tpl = Tpl {
        ci,
        long,
        acc,
        sts,
        cfg,
        cfg_ext: None,
    };
    if tpl.mode() == 7 {
        tpl.cfg_ext = Some(c.byte()?);
    }
    Ok(tpl)
}

/// What can be read of `rest` (the bytes after the link layer) without a
/// key.
pub fn peek(rest: &[u8]) -> Result<Peeked, DecodeError> {
    let mut c = Cur { b: rest, at: 0 };
    let ell = read_ell(&mut c)?;
    if let Some(e) = &ell {
        let s = e.security()?;
        if s != Security::None {
            return Ok(Peeked {
                security: s,
                ci: None,
                inner: None,
            });
        }
        if e.sn.is_some() {
            c.take::<2>()?;
        }
    }
    read_afl(&mut c)?;
    let ci = c.peek();
    let tpl = read_tpl(&mut c)?;
    Ok(Peeked {
        security: tpl.security()?,
        ci,
        inner: tpl.long.map(ident_of),
    })
}

/// A telegram read to its records.
#[derive(Debug, Clone, PartialEq)]
pub struct Decoded {
    /// Its records, with the header of the TPL (the identification of the
    /// long header, else of the link layer).
    pub telegram: Telegram,
    pub security: Security,
}

/// The IV of mode 5: M, A of the TPL's long header (else the link layer's),
/// then the access number eight times.
fn iv_mode5(dll: &Dll, tpl: &Tpl) -> [u8; BLOCK] {
    let mut iv = [tpl.acc; BLOCK];
    let (m, a) = match tpl.long {
        Some([i0, i1, i2, i3, m0, m1, v, t]) => ([m0, m1], [i0, i1, i2, i3, v, t]),
        None => (dll.m, dll.a),
    };
    iv[..2].copy_from_slice(&m);
    iv[2..8].copy_from_slice(&a);
    iv
}

/// The identification for the KDF of mode 7, as on the wire.
fn id_bytes(dll: &Dll, tpl: &Tpl) -> [u8; 4] {
    match tpl.long {
        Some([i0, i1, i2, i3, ..]) => [i0, i1, i2, i3],
        None => {
            let [a0, a1, a2, a3, ..] = dll.a;
            [a0, a1, a2, a3]
        }
    }
}

/// Decrypt the encrypted blocks at the start of `payload` (modes 5 and 7).
fn decrypt_blocks(
    payload: &mut [u8],
    blocks: usize,
    key: &Key,
    iv: [u8; BLOCK],
    s: Security,
) -> Result<(), DecodeError> {
    let n = if blocks == 0 {
        payload.len() - payload.len() % BLOCK
    } else {
        blocks * BLOCK
    };
    let enc = payload.get_mut(..n).ok_or(DecodeError::Truncated)?;
    crypto::cbc_decrypt(key, iv, enc);
    if !enc.starts_with(&VERIFY) {
        return Err(DecodeError::WrongKey(s));
    }
    Ok(())
}

/// Read `rest` (the bytes after `dll`) to its records, decrypting with
/// `key`.
pub fn decode(dll: &Dll, rest: &[u8], key: Option<&Key>) -> Result<Decoded, DecodeError> {
    let mut buf = rest.to_vec();
    let mut c = Cur { b: &buf, at: 0 };
    let ell = read_ell(&mut c)?;
    let mut security = Security::None;
    if let Some(e) = ell {
        let s = e.security()?;
        let at = c.at;
        if let (Security::EllCtr, Some(sn)) = (s, e.sn) {
            let key = key.ok_or(DecodeError::NoKey(s))?;
            let mut iv = [0u8; BLOCK];
            iv[..2].copy_from_slice(&dll.m);
            iv[2..8].copy_from_slice(&dll.a);
            // the hop count and repeated access bits are not part of the IV
            iv[8] = e.cc & !0x12;
            iv[9..13].copy_from_slice(&sn);
            let tail = buf.get_mut(at..).unwrap_or_default();
            crypto::ctr_apply(key, iv, tail);
            security = s;
        }
        c = Cur { b: &buf, at };
        if e.sn.is_some() {
            let pl = u16::from_le_bytes(c.take::<2>()?);
            if crypto_crc(c.rest()) != pl {
                return Err(if s == Security::EllCtr {
                    DecodeError::WrongKey(s)
                } else {
                    DecodeError::Unsupported("an ELL payload whose CRC does not check".into())
                });
            }
        }
    }
    let afl_end = {
        let afl = read_afl(&mut c)?;
        afl.map(|a| (a, c.at))
    };
    let tpl = read_tpl(&mut c)?;
    let s = tpl.security()?;
    let at = c.at;
    let mut payload = buf.split_off(at);
    match s {
        Security::None | Security::EllCtr => {}
        Security::Mode5 => {
            let key = key.ok_or(DecodeError::NoKey(s))?;
            decrypt_blocks(&mut payload, tpl.blocks(), key, iv_mode5(dll, &tpl), s)?;
            security = s;
        }
        Security::Mode7 => {
            let key = key.ok_or(DecodeError::NoKey(s))?;
            let kdf = tpl.cfg_ext.map_or(0, |e| (e >> 4) & 0x03);
            let id = id_bytes(dll, &tpl);
            let enc = match (kdf, &afl_end) {
                (0, _) => key.clone(),
                (1, Some((afl, afl_at))) => {
                    let counter = afl.counter.ok_or_else(|| {
                        DecodeError::Unsupported("mode 7 with a KDF and no AFL counter".into())
                    })?;
                    if !afl.mac.is_empty() {
                        let kmac = crypto::derive(key, Derived::Mac, counter, id);
                        let after = buf.get(*afl_at..).unwrap_or_default();
                        let mac = crypto::cmac(&kmac, &[&[afl.mcl], &counter, after, &payload]);
                        if mac.get(..afl.mac.len()) != Some(afl.mac.as_slice()) {
                            return Err(DecodeError::BadMac);
                        }
                    }
                    crypto::derive(key, Derived::Encryption, counter, id)
                }
                (1, None) => {
                    return Err(DecodeError::Unsupported(
                        "mode 7 with a KDF and no AFL".into(),
                    ))
                }
                (k, _) => return Err(DecodeError::Unsupported(format!("mode 7 KDF {k}"))),
            };
            decrypt_blocks(&mut payload, tpl.blocks(), &enc, [0; BLOCK], s)?;
            security = s;
        }
    }
    // The records' codec reads a header of the wired link: the long one
    // (CI 72) as it is, else the short one (ACC, STS, signature).
    let (ci, mut data) = match tpl.long {
        Some(long) => (Ci::Long { msb: false }, long.to_vec()),
        None => (Ci::Short, Vec::new()),
    };
    data.extend_from_slice(&[tpl.acc, tpl.sts]);
    data.extend_from_slice(&tpl.cfg.to_le_bytes());
    data.extend_from_slice(&payload);
    let mut telegram = records::parse_telegram(0, ci, data)?;
    if tpl.ci != CI_LONG {
        telegram.header = Header {
            ident: Some(dll.ident()),
            ..telegram.header
        };
    }
    Ok(Decoded { telegram, security })
}

fn crypto_crc(b: &[u8]) -> u16 {
    crate::frame::crc(b)
}

/// Build the bytes after the link layer of a telegram from a meter: the
/// short TPL header with `security` (none, mode 5 or mode 7 with the KDF
/// and an AFL), then `records` (the simulator, tests). `counter` is the
/// message counter of mode 7.
pub fn encode(
    dll: &Dll,
    acc: u8,
    records: &[u8],
    security: Security,
    key: Option<&Key>,
    counter: u32,
) -> Vec<u8> {
    let mut plain = VERIFY.to_vec();
    plain.extend_from_slice(records);
    let blocks = plain.len().div_ceil(BLOCK);
    plain.resize(blocks * BLOCK, 0x2F);
    let n = u16::try_from(blocks.min(15)).unwrap_or(15);
    match (security, key) {
        (Security::Mode5, Some(k)) => {
            let tpl = Tpl {
                ci: CI_SHORT,
                long: None,
                acc,
                sts: 0,
                cfg: 0x0500 | (n << 4),
                cfg_ext: None,
            };
            crypto::cbc_encrypt(k, iv_mode5(dll, &tpl), &mut plain);
            let mut out = vec![CI_SHORT, acc, 0];
            out.extend_from_slice(&tpl.cfg.to_le_bytes());
            out.extend_from_slice(&plain);
            out
        }
        (Security::Mode7, Some(k)) => {
            let ctr = counter.to_le_bytes();
            let tpl = Tpl {
                ci: CI_SHORT,
                long: None,
                acc,
                sts: 0,
                cfg: 0x0700 | (n << 4),
                cfg_ext: Some(0x10),
            };
            let id = id_bytes(dll, &tpl);
            let kenc = crypto::derive(k, Derived::Encryption, ctr, id);
            crypto::cbc_encrypt(&kenc, [0; BLOCK], &mut plain);
            let mut after = vec![CI_SHORT, acc, 0];
            after.extend_from_slice(&tpl.cfg.to_le_bytes());
            after.push(0x10);
            after.extend_from_slice(&plain);
            // AFL: FC with MCL, counter and an 8-byte MAC; MCL: CMAC-8, counter present
            let mcl = 0x25;
            let kmac = crypto::derive(k, Derived::Mac, ctr, id);
            let mac = crypto::cmac(&kmac, &[&[mcl], &ctr, &after]);
            let mut out = vec![CI_AFL, 0x0F, 0x00, 0x2C, mcl];
            out.extend_from_slice(&ctr);
            out.extend_from_slice(mac.get(..8).unwrap_or_default());
            out.extend_from_slice(&after);
            out
        }
        _ => {
            let mut out = vec![CI_SHORT, acc, 0, 0, 0];
            out.extend_from_slice(records);
            out
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame;
    use wyrm_core::Value;

    fn hex(s: &str) -> Vec<u8> {
        wyrm_core::hex::decode(&s.replace(' ', "")).unwrap()
    }

    fn run(t: &str, key: Option<&str>) -> Result<Decoded, DecodeError> {
        let raw = hex(t);
        let (dll, rest) = frame::parse(&raw).unwrap();
        let key = key.map(|k| Key::parse(k).unwrap());
        decode(&dll, rest, key.as_ref())
    }

    fn values(d: &Decoded) -> Vec<(String, Value)> {
        d.telegram
            .records
            .iter()
            .map(|r| (r.address.hex(), r.value().unwrap_or(Value::Null)))
            .collect()
    }

    fn find(d: &Decoded, addr: &str) -> Value {
        values(d)
            .into_iter()
            .find(|(a, _)| a == addr)
            .unwrap_or_else(|| panic!("no record {addr} in {:?}", values(d)))
            .1
    }

    // Vectors of wmbusmeters (drivers/src/*.xmq, tests/test_aes.sh): real
    // telegrams with their keys and the values wmbusmeters reads.

    /// Qundis Caltos (HCA), short TPL, mode 5, 5 blocks.
    const CALTOSE: &str = "5e44496a91190880fc087a744050052f05bf0c6baf613a078098e048ae47ffb93083b455065e03de9b7878c8b3bb063637ea5693160e831cc3d4e0470fabbcd4fedb09d289a0025ca7960d5c7b8064b1093037e7a0a57908edb554d17ad587";
    const CALTOSE_KEY: &str = "6B6B5EB80884328A7B1E45043D39FAAD";

    #[test]
    fn mode5_short_header_caltose() {
        let d = run(CALTOSE, Some(CALTOSE_KEY)).unwrap();
        assert_eq!(d.security, Security::Mode5);
        let ident = d.telegram.header.ident.as_ref().unwrap();
        assert_eq!(ident.id.to_string(), "80081991");
        // wmbusmeters: "consumption_hca":225 — current HCA units, VIF 6E
        assert_eq!(find(&d, "0B6E"), Value::Int(225));
    }

    #[test]
    fn mode5_without_or_with_a_wrong_key() {
        assert_eq!(
            run(CALTOSE, None).unwrap_err(),
            DecodeError::NoKey(Security::Mode5)
        );
        assert_eq!(
            run(CALTOSE, Some("00000000000000000000000000000000")).unwrap_err(),
            DecodeError::WrongKey(Security::Mode5)
        );
    }

    /// Aventies water meter, long TPL (radio converter), mode 5, 6 blocks.
    #[test]
    fn mode5_long_header_aventies() {
        let d = run(
            "76442104710007612507727100076121042507B5006005E2E95A3C2A1279A5415E6732679B43369FD5FDDDD783EEEBB48236D34E7C94AF0A18A5FDA5F7D64111EB42D4D891622139F2952F9D12A20088DFA4CF8123871123EE1F6C1DCEA414879DDB4E05E508F1826D7EFBA6964DF804C9261EA23BBF03",
            Some("A004EB23329A477F1DD2D7820B56EB3D"),
        )
        .unwrap();
        assert_eq!(d.security, Security::Mode5);
        // "total_m3":466.472
        assert_eq!(find(&d, "0413"), Value::Float(466.472));
    }

    /// Kamstrup Multical 21: ELL II with AES-CTR, then CI 78.
    #[test]
    fn ell_ctr_kamstrup() {
        let t = "2A442D2C998734761B168D2091D37CAC21E1D68CDAFFCD3DC452BD802913FF7B1706CA9E355D6C2701CC24";
        let d = run(t, Some("28F64A24988064A079AA2C807D6102AE")).unwrap();
        assert_eq!(d.security, Security::EllCtr);
        // "total_m3":6.408
        assert_eq!(find(&d, "0413"), Value::Float(6.408));
        assert_eq!(
            run(t, Some("00000000000000000000000000000000")).unwrap_err(),
            DecodeError::WrongKey(Security::EllCtr)
        );
        assert_eq!(
            run(t, None).unwrap_err(),
            DecodeError::NoKey(Security::EllCtr)
        );
        let raw = hex(t);
        assert_eq!(peek(&raw[10..]).unwrap().security, Security::EllCtr);
    }

    /// Ebeco: ELL I (no security), then a short TPL with mode 5.
    #[test]
    fn ell_then_mode5_ebeco() {
        let d = run(
            "31444514e301000001028c20807a2e002025e25dea4f2bc8ec94920260443a95c2bf3856e3e380e889cc8233ca5d9771f289",
            Some("FCC9B808216D9D1F5FF6E1A3CF7D3084"),
        )
        .unwrap();
        assert_eq!(d.security, Security::Mode5);
        assert!(!d.telegram.records.is_empty());
    }

    #[test]
    fn mode7_round_trip_and_tampering() {
        let raw = hex("2A442D2C998734761B168D2091D37CAC21E1D68CDAFFCD3DC452BD802913FF7B1706CA9E355D6C2701CC24");
        let (dll, _) = frame::parse(&raw).unwrap();
        let key = Key::parse("000102030405060708090A0B0C0D0E0F").unwrap();
        let records = hex("0413 39300000 02FD1700 00");
        let rest = encode(&dll, 7, &records, Security::Mode7, Some(&key), 42);
        assert_eq!(peek(&rest).unwrap().security, Security::Mode7);
        let d = decode(&dll, &rest, Some(&key)).unwrap();
        assert_eq!(d.security, Security::Mode7);
        assert_eq!(find(&d, "0413"), Value::Float(12.345));
        let mut bad = rest.clone();
        let last = bad.len() - 1;
        bad[last] ^= 0x01;
        assert_eq!(
            decode(&dll, &bad, Some(&key)).unwrap_err(),
            DecodeError::BadMac
        );
        let other = Key::parse("0F0E0D0C0B0A09080706050403020100").unwrap();
        assert_eq!(
            decode(&dll, &rest, Some(&other)).unwrap_err(),
            DecodeError::BadMac
        );
    }

    #[test]
    fn mode5_and_plain_round_trip() {
        let raw = hex(CALTOSE);
        let (dll, _) = frame::parse(&raw).unwrap();
        let key = Key::parse(CALTOSE_KEY).unwrap();
        let records = hex("0413 39300000");
        for s in [Security::Mode5, Security::None] {
            let rest = encode(&dll, 9, &records, s, Some(&key), 0);
            let d = decode(&dll, &rest, Some(&key)).unwrap();
            assert_eq!(d.security, s);
            assert_eq!(find(&d, "0413"), Value::Float(12.345));
        }
    }

    #[test]
    fn unsupported_layers_say_why() {
        let raw = hex(CALTOSE);
        let (dll, _) = frame::parse(&raw).unwrap();
        for (rest, why) in [
            (hex("79 0102 0304"), "compact"),
            (hex("A0 0102 0304"), "CI A0"),
            (hex("7A 01 00 000A 00"), "mode 10"),
        ] {
            let e = decode(&dll, &rest, None).unwrap_err().to_string();
            assert!(e.contains(why), "{e}");
        }
    }
}
