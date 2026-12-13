//! Security suite 0 of DLMS/COSEM (IEC 62056-5-3 / Green Book 9.2.7):
//! AES-GCM-128 with 12-octet tags, for HLS mechanism 5 (GMAC) and
//! ciphered APDUs with a global unicast key.
//!
//! A protected APDU is `SC ‖ IC ‖ body`: the security control octet, the
//! sender's invocation counter (4 octets, big-endian) and
//!
//! * authenticated: `plain ‖ T`, `T` over `SC ‖ AK ‖ plain`;
//! * encrypted: `C`;
//! * authenticated and encrypted: `C ‖ T`, `T` over `SC ‖ AK` and `C`.
//!
//! The key is the block cipher key (EK), the IV the sender's system title
//! and the invocation counter (8 + 4 octets), and `AK` the authentication
//! key. HLS GMAC answers a challenge with `0x10 ‖ IC ‖ T`, `T` over
//! `0x10 ‖ AK ‖ challenge` with no plain text.
//!
//! Only a global unicast key: no dedicated key, broadcast key or
//! compression (an SC with one of those is refused).

use crate::axdr::{put_len, Reader};
use aes_gcm::aead::consts::U12;
use aes_gcm::aead::{AeadInPlace, KeyInit};
use aes_gcm::aes::Aes128;
use aes_gcm::{AesGcm, Nonce, Tag};
use std::fmt;
use thiserror::Error;
use wyrm_core::secret::Secret;

/// AES-128-GCM with a 96-bit IV and a 96-bit tag.
type Gcm = AesGcm<Aes128, U12, U12>;

/// Octets of a tag.
pub const TAG_LEN: usize = 12;
/// Octets of a key.
pub const KEY_LEN: usize = 16;

/// The system title of a party (8 octets: manufacturer and serial).
pub type SystemTitle = [u8; 8];

wyrm_core::wire_enum! {
    /// The security control octet of suite 0 with a unicast key and no
    /// compression: what is protected.
    pub enum Protection {
        Authenticated = 0x10 => "authenticated",
        Encrypted = 0x20 => "encrypted",
        AuthenticatedEncrypted = 0x30 => "authenticated_encrypted",
    }
}

wyrm_core::wire_enum! {
    /// The tags of the glo-ciphered APDUs (global key), each the ciphered
    /// form of one plain APDU.
    pub enum GloTag {
        InitiateRequest = 0x21 => "glo-initiateRequest",
        InitiateResponse = 0x28 => "glo-initiateResponse",
        ConfirmedServiceError = 0x2E => "glo-confirmedServiceError",
        GetRequest = 0xC8 => "glo-get-request",
        SetRequest = 0xC9 => "glo-set-request",
        ActionRequest = 0xCB => "glo-action-request",
        GetResponse = 0xCC => "glo-get-response",
        SetResponse = 0xCD => "glo-set-response",
        ActionResponse = 0xCF => "glo-action-response",
    }
}

/// The plain tags the glo tags stand for (InitiateRequest 0x01,
/// InitiateResponse 0x08, ConfirmedServiceError 0x0E, the xDLMS services
/// 0xC0…0xC7).
const PLAIN_OF_GLO: [(GloTag, u8); 9] = [
    (GloTag::InitiateRequest, 0x01),
    (GloTag::InitiateResponse, 0x08),
    (GloTag::ConfirmedServiceError, 0x0E),
    (GloTag::GetRequest, 0xC0),
    (GloTag::SetRequest, 0xC1),
    (GloTag::ActionRequest, 0xC3),
    (GloTag::GetResponse, 0xC4),
    (GloTag::SetResponse, 0xC5),
    (GloTag::ActionResponse, 0xC7),
];

impl GloTag {
    /// The glo tag of a plain APDU's first octet; `None` for one that has
    /// no glo form (an exception response, a release).
    pub fn of_plain(tag: u8) -> Option<GloTag> {
        PLAIN_OF_GLO
            .iter()
            .find(|(_, p)| *p == tag)
            .map(|(g, _)| *g)
    }

    /// The tag of the plain APDU it carries.
    pub fn plain(self) -> u8 {
        PLAIN_OF_GLO
            .iter()
            .find(|(g, _)| *g == self)
            .map_or(0, |(_, p)| *p)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CipherError {
    #[error("ciphered APDU: malformed {0}")]
    Malformed(&'static str),
    /// A security control the link does not take (another suite, a
    /// broadcast or dedicated key, compression).
    #[error("ciphered APDU: security control {0:#04x} not supported")]
    Unsupported(u8),
    /// The tag does not match: another key, or a changed APDU.
    #[error("ciphered APDU: authentication tag does not match (wrong keys?)")]
    Tag,
    /// The protection is not the one the association agreed on.
    #[error("ciphered APDU: {} where {} was agreed", got.name(), want.name())]
    Protection { got: Protection, want: Protection },
    /// The sender's counter did not grow: a replay or a late APDU.
    #[error("ciphered APDU: invocation counter {got} not above {last}")]
    Replay { got: u32, last: u32 },
    /// The link's own counter has run out: the meter needs new keys.
    #[error("invocation counter exhausted")]
    Exhausted,
}

/// The global unicast encryption key (EK) and the authentication key (AK)
/// of a client, 16 octets each. Never printed; compared by their octets.
#[derive(Clone)]
pub struct Keys {
    ek: Secret,
    ak: Secret,
}

impl Keys {
    pub fn new(ek: [u8; KEY_LEN], ak: [u8; KEY_LEN]) -> Keys {
        Keys {
            ek: Secret::new(ek.to_vec()),
            ak: Secret::new(ak.to_vec()),
        }
    }

    fn gcm(&self) -> Result<Gcm, CipherError> {
        Gcm::new_from_slice(self.ek.expose()).map_err(|_len| CipherError::Malformed("key"))
    }

    fn ak(&self) -> &[u8] {
        self.ak.expose()
    }
}

impl PartialEq for Keys {
    fn eq(&self, other: &Self) -> bool {
        self.ek.expose() == other.ek.expose() && self.ak.expose() == other.ak.expose()
    }
}

impl fmt::Debug for Keys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Keys(***)")
    }
}

fn iv(title: &SystemTitle, ic: u32) -> [u8; 12] {
    let mut iv = [0u8; 12];
    let (t, c) = iv.split_at_mut(8);
    t.copy_from_slice(title);
    c.copy_from_slice(&ic.to_be_bytes());
    iv
}

fn header(p: Protection, ic: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity(5);
    out.push(p.code());
    out.extend_from_slice(&ic.to_be_bytes());
    out
}

/// Protect `plain` as the sender of `title` with counter `ic`:
/// `SC ‖ IC ‖ body`.
pub fn seal(
    keys: &Keys,
    p: Protection,
    title: &SystemTitle,
    ic: u32,
    plain: &[u8],
) -> Result<Vec<u8>, CipherError> {
    let gcm = keys.gcm()?;
    let iv = iv(title, ic);
    let nonce = Nonce::<U12>::from_slice(&iv);
    let mut out = header(p, ic);
    match p {
        Protection::Authenticated => {
            let aad = [&[p.code()][..], keys.ak(), plain].concat();
            let tag = gcm
                .encrypt_in_place_detached(nonce, &aad, &mut [])
                .map_err(|_e| CipherError::Malformed("length"))?;
            out.extend_from_slice(plain);
            out.extend_from_slice(&tag);
        }
        Protection::Encrypted => {
            let mut body = plain.to_vec();
            // GCM without its tag is the counter mode of the standard
            gcm.encrypt_in_place_detached(nonce, &[], &mut body)
                .map_err(|_e| CipherError::Malformed("length"))?;
            out.extend_from_slice(&body);
        }
        Protection::AuthenticatedEncrypted => {
            let aad = [&[p.code()][..], keys.ak()].concat();
            let mut body = plain.to_vec();
            let tag = gcm
                .encrypt_in_place_detached(nonce, &aad, &mut body)
                .map_err(|_e| CipherError::Malformed("length"))?;
            out.extend_from_slice(&body);
            out.extend_from_slice(&tag);
        }
    }
    Ok(out)
}

/// What [`open`] read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opened {
    pub protection: Protection,
    pub ic: u32,
    pub plain: Vec<u8>,
}

/// The security control and counter of `SC ‖ IC ‖ body`, and the body.
fn split(bytes: &[u8]) -> Result<(Protection, u32, &[u8]), CipherError> {
    let [sc, c0, c1, c2, c3, body @ ..] = bytes else {
        return Err(CipherError::Malformed("security header"));
    };
    let p = Protection::try_from(*sc).map_err(|_e| CipherError::Unsupported(*sc))?;
    Ok((p, u32::from_be_bytes([*c0, *c1, *c2, *c3]), body))
}

fn tag_of(b: &[u8]) -> Result<(&[u8], Tag<U12>), CipherError> {
    let at = b
        .len()
        .checked_sub(TAG_LEN)
        .ok_or(CipherError::Malformed("tag"))?;
    let (body, tag) = b.split_at(at);
    Ok((body, *Tag::<U12>::from_slice(tag)))
}

/// Read `SC ‖ IC ‖ body` from the sender of `title`; the tag (when there
/// is one) is checked in constant time.
pub fn open(keys: &Keys, title: &SystemTitle, bytes: &[u8]) -> Result<Opened, CipherError> {
    let (p, ic, body) = split(bytes)?;
    let gcm = keys.gcm()?;
    let iv = iv(title, ic);
    let nonce = Nonce::<U12>::from_slice(&iv);
    let plain = match p {
        Protection::Authenticated => {
            let (plain, tag) = tag_of(body)?;
            let aad = [&[p.code()][..], keys.ak(), plain].concat();
            gcm.decrypt_in_place_detached(nonce, &aad, &mut [], &tag)
                .map_err(|_e| CipherError::Tag)?;
            plain.to_vec()
        }
        Protection::Encrypted => {
            let mut plain = body.to_vec();
            // the counter mode is its own inverse
            gcm.encrypt_in_place_detached(nonce, &[], &mut plain)
                .map_err(|_e| CipherError::Malformed("length"))?;
            plain
        }
        Protection::AuthenticatedEncrypted => {
            let (c, tag) = tag_of(body)?;
            let aad = [&[p.code()][..], keys.ak()].concat();
            let mut plain = c.to_vec();
            gcm.decrypt_in_place_detached(nonce, &aad, &mut plain, &tag)
                .map_err(|_e| CipherError::Tag)?;
            plain
        }
    };
    Ok(Opened {
        protection: p,
        ic,
        plain,
    })
}

/// The answer to an HLS challenge (`f(StoC)` of the client, `f(CtoS)` of
/// the server): `0x10 ‖ IC ‖ GMAC`.
pub fn hls_answer(
    keys: &Keys,
    title: &SystemTitle,
    ic: u32,
    challenge: &[u8],
) -> Result<Vec<u8>, CipherError> {
    let gcm = keys.gcm()?;
    let iv = iv(title, ic);
    let p = Protection::Authenticated;
    let aad = [&[p.code()][..], keys.ak(), challenge].concat();
    let tag = gcm
        .encrypt_in_place_detached(Nonce::<U12>::from_slice(&iv), &aad, &mut [])
        .map_err(|_e| CipherError::Malformed("length"))?;
    let mut out = header(p, ic);
    out.extend_from_slice(&tag);
    Ok(out)
}

/// Check the other party's answer to our `challenge` (constant time).
pub fn check_hls_answer(
    keys: &Keys,
    title: &SystemTitle,
    challenge: &[u8],
    answer: &[u8],
) -> Result<(), CipherError> {
    let (p, ic, body) = split(answer)?;
    if p != Protection::Authenticated || body.len() != TAG_LEN {
        return Err(CipherError::Malformed("HLS answer"));
    }
    let (_, tag) = tag_of(body)?;
    let gcm = keys.gcm()?;
    let iv = iv(title, ic);
    let aad = [&[p.code()][..], keys.ak(), challenge].concat();
    gcm.decrypt_in_place_detached(Nonce::<U12>::from_slice(&iv), &aad, &mut [], &tag)
        .map_err(|_e| CipherError::Tag)
}

/// A glo APDU: the tag, the A-XDR length and `SC ‖ IC ‖ body`.
pub fn wrap(tag: GloTag, protected: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(protected.len() + 4);
    out.push(tag.code());
    put_len(&mut out, protected.len());
    out.extend_from_slice(protected);
    out
}

/// The tag and the `SC ‖ IC ‖ body` of a glo APDU; `None` when `apdu` is
/// not one.
pub fn unwrap(apdu: &[u8]) -> Option<Result<(GloTag, &[u8]), CipherError>> {
    let tag = GloTag::try_from(*apdu.first()?).ok()?;
    let mut r = Reader::new(apdu.get(1..)?);
    let protected = r
        .length()
        .and_then(|len| r.take(len))
        .map_err(|_e| CipherError::Malformed("length"));
    Some(protected.map(|p| (tag, p)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use wyrm_core::hex;

    /// The worked example of the Green Book (DLMS UA 1000-2, 9.2.7.2.4):
    /// EK `000102…0F`, AK `D0D1…DF`, system title `4D4D4D0000BC614E`,
    /// IC `01234567`, the plain text a Get of the clock's time.
    fn example() -> (Keys, SystemTitle, u32, Vec<u8>) {
        let ek = hex::decode_array::<16>("000102030405060708090A0B0C0D0E0F").unwrap();
        let ak = hex::decode_array::<16>("D0D1D2D3D4D5D6D7D8D9DADBDCDDDEDF").unwrap();
        let title = hex::decode_array::<8>("4D4D4D0000BC614E").unwrap();
        let plain = hex::decode("C0010000080000010000FF0200").unwrap();
        (Keys::new(ek, ak), title, 0x0123_4567, plain)
    }

    #[test]
    fn green_book_vectors() {
        let (keys, title, ic, plain) = example();
        let cases = [
            (
                Protection::Authenticated,
                "1001234567C0010000080000010000FF020006725D910F9221D263877516",
            ),
            (
                Protection::Encrypted,
                "2001234567411312FF935A47566827C467BC",
            ),
            (
                Protection::AuthenticatedEncrypted,
                "3001234567411312FF935A47566827C467BC7D825C3BE4A77C3FCC056B6B",
            ),
        ];
        for (p, want) in cases {
            let sealed = seal(&keys, p, &title, ic, &plain).unwrap();
            assert_eq!(hex::encode_upper(&sealed), want, "{p:?}");
            let opened = open(&keys, &title, &sealed).unwrap();
            assert_eq!((opened.protection, opened.ic), (p, ic));
            assert_eq!(opened.plain, plain);
        }
    }

    #[test]
    fn a_changed_octet_or_another_key_is_refused() {
        let (keys, title, ic, plain) = example();
        for p in [
            Protection::Authenticated,
            Protection::AuthenticatedEncrypted,
        ] {
            let sealed = seal(&keys, p, &title, ic, &plain).unwrap();
            for at in [0usize, 4, 7, sealed.len() - 1] {
                let mut bad = sealed.clone();
                if let Some(b) = bad.get_mut(at) {
                    *b ^= 0x01;
                }
                assert!(open(&keys, &title, &bad).is_err(), "{p:?} octet {at}");
            }
            let other = Keys::new([7; 16], [8; 16]);
            assert_eq!(open(&other, &title, &sealed), Err(CipherError::Tag));
        }
        assert_eq!(
            open(&keys, &title, &[0x31, 0, 0, 0, 1, 2]),
            Err(CipherError::Unsupported(0x31))
        );
        assert!(open(&keys, &title, &[0x30, 0, 0]).is_err());
    }

    #[test]
    fn hls_answers() {
        let (keys, title, ic, _) = example();
        let challenge = b"P6wRJ21F";
        let f = hls_answer(&keys, &title, ic, challenge).unwrap();
        assert_eq!(f.len(), 5 + TAG_LEN);
        assert_eq!(f.first(), Some(&0x10));
        check_hls_answer(&keys, &title, challenge, &f).unwrap();
        assert_eq!(
            check_hls_answer(&keys, &title, b"otherone", &f),
            Err(CipherError::Tag)
        );
        let other_title = [0x4D, 0x4D, 0x4D, 0, 0, 0, 0, 1];
        assert!(check_hls_answer(&keys, &other_title, challenge, &f).is_err());
        // the tag is the GMAC of an authenticated-only seal of the challenge
        let sealed = seal(&keys, Protection::Authenticated, &title, ic, challenge).unwrap();
        assert_eq!(sealed.get(5 + challenge.len()..), f.get(5..));
    }

    #[test]
    fn glo_apdus() {
        assert_eq!(GloTag::of_plain(0xC0), Some(GloTag::GetRequest));
        assert_eq!(GloTag::of_plain(0x01), Some(GloTag::InitiateRequest));
        assert_eq!(GloTag::of_plain(0xD8), None);
        assert_eq!(GloTag::ActionResponse.plain(), 0xC7);
        let w = wrap(GloTag::GetRequest, &[0x30, 1, 2, 3, 4, 9]);
        assert_eq!(w, [0xC8, 0x06, 0x30, 1, 2, 3, 4, 9]);
        let (tag, p) = unwrap(&w).unwrap().unwrap();
        assert_eq!((tag, p), (GloTag::GetRequest, &[0x30, 1, 2, 3, 4, 9][..]));
        assert!(unwrap(&[0xC0, 0x01]).is_none());
        assert!(unwrap(&[0xC8, 0x09, 0x30]).unwrap().is_err());
    }
}
