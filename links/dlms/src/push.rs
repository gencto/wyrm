//! Data notifications (push, IEC 62056-5-3 `DataNotification`, Blue Book
//! class 40 "Push setup"): a meter sends the values of its push object
//! list unasked, on a stream the link holds (a TCP connection, a serial
//! line, a meter that dialled in) or on a session it opens only to push.
//!
//! A notification is `0F ‖ long-invoke-id-and-priority (4) ‖ date-time ‖
//! notification-body`: the date-time is one octet `00` when absent, else
//! its 12 octets after their length (`0C`), which meters also send with the
//! octet-string tag (`09 0C`) or the A-XDR presence flag (`01 0C`) before
//! it; the body is one `Data`, usually a structure of the push object
//! list's values in order. A ciphered notification is a
//! `general-glo-ciphering` APDU (`DB ‖ system title ‖ SC ‖ IC ‖ body`)
//! with security suite 0 and the meter's global unicast key
//! ([`crate::cipher`]).
//!
//! The session keeps what came ([`Pushed`], bounded) and the driver reads
//! it at the poll of a point whose `source` is `push`: [`Image`] keeps the
//! last notification of each push setup.

use crate::axdr::{put_len, Data, DateTime, Reader};
use crate::cipher::{self, CipherError, Keys, Protection, SystemTitle};
use crate::hdlc::HdlcAddress;
use crate::obis::Obis;
use std::collections::BTreeMap;
use thiserror::Error;

/// Notifications a stream keeps until a poll takes them; beyond, the
/// oldest is dropped (and counted).
pub const MAX_KEPT: usize = 64;
/// Push setups whose last notification an image keeps.
pub const MAX_SETUPS: usize = 16;
/// The push setup a meter usually pushes with (`0.0.25.9.0.255`).
pub const SETUP: Obis = Obis([0, 0, 25, 9, 0, 255]);

/// The tag of a plain data notification.
pub const DATA_NOTIFICATION: u8 = 0x0F;
/// The tag of a `general-glo-ciphering` APDU.
pub const GENERAL_GLO: u8 = 0xDB;

/// Whether `apdu` is a push: a data notification, plain or in a
/// `general-glo-ciphering` (the link sends no request in that form, so
/// one is never an answer).
pub fn is_push(apdu: &[u8]) -> bool {
    matches!(apdu.first(), Some(&(DATA_NOTIFICATION | GENERAL_GLO)))
}

/// Who sent a notification on a shared stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sender {
    /// The wrapper's source port (the logical device).
    Wrapper(u16),
    /// The HDLC source address (the server's upper and lower address).
    Hdlc(HdlcAddress),
}

/// A notification as it came, kept until a poll reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pushed {
    pub from: Sender,
    pub apdu: Vec<u8>,
    /// When it came (µs since 1970).
    pub at_us: u64,
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum PushError {
    #[error("data notification: malformed {0}")]
    Malformed(&'static str),
    #[error("not a data notification (tag {0:#04x})")]
    NotPush(u8),
    #[error(transparent)]
    Cipher(#[from] CipherError),
    /// A ciphered notification for a meter without keys.
    #[error("a ciphered notification: give the meter its block_key and auth_key")]
    NoKeys,
    /// A plain notification from a meter that ciphers them: it has keys, or
    /// is known by its system title.
    #[error("a notification in the clear from a meter that ciphers its own: refused")]
    Plain,
    /// A ciphered notification of another system title than the meter's.
    #[error("a notification of system title {}: not this meter's", wyrm_core::hex::encode_upper(.0))]
    Title(SystemTitle),
    /// The protection is weaker than the meter's `security`.
    #[error("a notification {} where the meter's security is {}", got.name(), want.name())]
    Weaker { got: Protection, want: Protection },
}

/// How a ciphered notification was protected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sealed {
    pub title: SystemTitle,
    pub protection: Protection,
    pub ic: u32,
}

/// A data notification, read.
#[derive(Debug, Clone, PartialEq)]
pub struct Notification {
    pub invoke_id: u32,
    /// The meter's time of the values, when it sent one.
    pub time: Option<[u8; 12]>,
    pub body: Data,
    /// The protection of a ciphered notification.
    pub sealed: Option<Sealed>,
}

impl Notification {
    /// The push setup that sent it: the first element of the body when it
    /// is a logical name (the push object list usually starts with the
    /// push setup's own attribute 1).
    pub fn setup(&self) -> Option<Obis> {
        match self.body.items()?.first()? {
            Data::OctetString(ln) => Obis::from_slice(ln),
            _ => None,
        }
    }

    /// The meter's time as ISO 8601, when it sent one that is specified.
    pub fn time_text(&self) -> Option<String> {
        self.time
            .as_ref()
            .and_then(DateTime::parse)
            .map(|t| t.iso())
    }
}

/// The element `index` of a body: of a structure or an array; a body of
/// one value is its element 0.
pub fn element(body: &Data, index: usize) -> Option<&Data> {
    match body.items() {
        Some(items) => items.get(index),
        None => (index == 0).then_some(body),
    }
}

/// The system title of a `general-glo-ciphering` notification, without
/// opening it.
pub fn title_of(apdu: &[u8]) -> Option<SystemTitle> {
    let rest = apdu.strip_prefix(&[GENERAL_GLO])?;
    let mut r = Reader::new(rest);
    let len = r.length().ok()?;
    r.take(len).ok()?.try_into().ok()
}

/// What a meter takes: its keys (for a ciphered notification), the least
/// protection it takes (`None`: plain ones too) and the system title it
/// must have (`None`: any).
#[derive(Debug, Clone, Copy, Default)]
pub struct Policy<'a> {
    pub keys: Option<&'a Keys>,
    pub least: Option<Protection>,
    pub title: Option<SystemTitle>,
}

/// Read a notification (open it when it is ciphered).
pub fn read(apdu: &[u8], policy: Policy<'_>) -> Result<Notification, PushError> {
    match apdu.first() {
        Some(&DATA_NOTIFICATION) => {
            if policy.least.is_some() {
                return Err(PushError::Plain);
            }
            plain(apdu, None)
        }
        Some(&GENERAL_GLO) => {
            let keys = policy.keys.ok_or(PushError::NoKeys)?;
            let mut r = Reader::new(apdu.get(1..).unwrap_or(&[]));
            let title: SystemTitle = r
                .length()
                .and_then(|n| r.take(n))
                .ok()
                .and_then(|t| t.try_into().ok())
                .ok_or(PushError::Malformed("system title"))?;
            if policy.title.is_some_and(|want| want != title) {
                return Err(PushError::Title(title));
            }
            let protected = r
                .length()
                .and_then(|n| r.take(n))
                .map_err(|_e| PushError::Malformed("ciphered content"))?;
            let opened = cipher::open(keys, &title, protected)?;
            if let Some(want) = policy.least {
                if !covers(opened.protection, want) {
                    return Err(PushError::Weaker {
                        got: opened.protection,
                        want,
                    });
                }
            }
            let sealed = Sealed {
                title,
                protection: opened.protection,
                ic: opened.ic,
            };
            plain(&opened.plain, Some(sealed))
        }
        Some(t) => Err(PushError::NotPush(*t)),
        None => Err(PushError::Malformed("empty APDU")),
    }
}

/// Whether `got` protects at least what `want` does.
fn covers(got: Protection, want: Protection) -> bool {
    let has = |p: Protection, bit: u8| p.code() & bit != 0;
    [0x10, 0x20]
        .into_iter()
        .all(|bit| !has(want, bit) || has(got, bit))
}

fn plain(apdu: &[u8], sealed: Option<Sealed>) -> Result<Notification, PushError> {
    let mut r = Reader::new(apdu);
    let tag = r.u8().map_err(|_e| PushError::Malformed("empty APDU"))?;
    if tag != DATA_NOTIFICATION {
        return Err(PushError::NotPush(tag));
    }
    let invoke_id = r
        .u32()
        .map_err(|_e| PushError::Malformed("long-invoke-id"))?;
    let time = date_time(&mut r)?;
    let body = r.data().map_err(|_e| PushError::Malformed("body"))?;
    if !r.rest().is_empty() {
        return Err(PushError::Malformed("octets after the body"));
    }
    Ok(Notification {
        invoke_id,
        time,
        body,
        sealed,
    })
}

/// The optional date-time of a notification, in the forms meters send.
fn date_time(r: &mut Reader<'_>) -> Result<Option<[u8; 12]>, PushError> {
    let bad = |_e| PushError::Malformed("date-time");
    let mut first = r.u8().map_err(bad)?;
    if first == 0 {
        return Ok(None);
    }
    // the octet-string tag or the presence flag before the length
    if first == 0x09 || first == 0x01 {
        first = r.u8().map_err(bad)?;
    }
    if first != 12 {
        return Err(PushError::Malformed("date-time"));
    }
    r.array::<12>().map(Some).map_err(bad)
}

/// A plain data notification: `0F ‖ invoke id ‖ date-time ‖ body`.
pub fn encode(invoke_id: u32, time: Option<&[u8; 12]>, body: &Data) -> Vec<u8> {
    let mut out = vec![DATA_NOTIFICATION];
    out.extend_from_slice(&invoke_id.to_be_bytes());
    match time {
        None => out.push(0),
        Some(t) => {
            out.push(12);
            out.extend_from_slice(t);
        }
    }
    body.encode(&mut out);
    out
}

/// `plain` sealed by the meter `title` with counter `ic`, as a
/// `general-glo-ciphering` APDU.
pub fn seal(
    keys: &Keys,
    protection: Protection,
    title: &SystemTitle,
    ic: u32,
    plain: &[u8],
) -> Result<Vec<u8>, CipherError> {
    let sealed = cipher::seal(keys, protection, title, ic, plain)?;
    let mut out = vec![GENERAL_GLO];
    put_len(&mut out, title.len());
    out.extend_from_slice(title);
    put_len(&mut out, sealed.len());
    out.extend_from_slice(&sealed);
    Ok(out)
}

/// The last notification of one push setup.
#[derive(Debug, Clone, PartialEq)]
pub struct Last {
    pub notification: Notification,
    /// When it came (µs since 1970).
    pub at_us: u64,
}

/// What one meter pushed: the last notification of each push setup, the
/// counts and the last refusal.
#[derive(Debug, Clone, Default)]
pub struct Image {
    /// By push setup (`None`: a body that names none).
    setups: BTreeMap<Option<Obis>, Last>,
    /// The setup of the latest notification.
    latest: Option<Option<Obis>>,
    /// The highest counter of a ciphered notification taken.
    last_ic: Option<u32>,
    pub received: u64,
    pub refused: u64,
    /// Kept notifications dropped before a poll read them.
    pub dropped: u64,
    pub last_error: Option<String>,
}

impl Image {
    /// Take what came: a notification that cannot be read, or a ciphered
    /// one whose counter did not grow, is refused and counted. `true`: the meter's
    /// keys opened it and its counter grew, so the meter itself sent it.
    pub fn take(&mut self, pushed: &Pushed, policy: Policy<'_>) -> bool {
        let n = match read(&pushed.apdu, policy) {
            Ok(n) => n,
            Err(e) => {
                self.refuse(e.to_string());
                return false;
            }
        };
        let proven = n.sealed.is_some();
        if let Some(s) = &n.sealed {
            if self.last_ic.is_some_and(|last| s.ic <= last) {
                let last = self.last_ic.unwrap_or(0);
                self.refuse(CipherError::Replay { got: s.ic, last }.to_string());
                return false;
            }
            self.last_ic = Some(s.ic);
        }
        let setup = n.setup();
        if !self.setups.contains_key(&setup) && self.setups.len() >= MAX_SETUPS {
            self.refuse(format!("more than {MAX_SETUPS} push setups"));
            return proven;
        }
        self.received += 1;
        self.latest = Some(setup);
        self.setups.insert(
            setup,
            Last {
                notification: n,
                at_us: pushed.at_us,
            },
        );
        proven
    }

    fn refuse(&mut self, why: String) {
        tracing::debug!("push refused: {why}");
        self.refused += 1;
        self.last_error = Some(why);
    }

    /// The last notification of `setup`, or the latest of any.
    pub fn last(&self, setup: Option<Obis>) -> Option<&Last> {
        match setup {
            Some(s) => self.setups.get(&Some(s)),
            None => self.setups.get(self.latest.as_ref()?),
        }
    }

    /// The last notification of each setup.
    pub fn all(&self) -> impl Iterator<Item = &Last> {
        self.setups.values()
    }

    /// Forget the counter (the meter's keys changed).
    pub fn forget_counter(&mut self) {
        self.last_ic = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wyrm_core::hex;

    /// The keys of the Green Book's worked example, as Gurux uses them.
    fn keys() -> Keys {
        crate::cipher::tests::example().0
    }

    fn body() -> Data {
        Data::Structure(vec![
            Data::OctetString(SETUP.0.to_vec()),
            Data::DoubleLongUnsigned(12_345),
            Data::LongUnsigned(2301),
        ])
    }

    #[test]
    fn plain_notifications_in_every_date_time_form() {
        let time = DateTime::from_utc(1_796_083_200, Some(0), 0);
        let plain = encode(7, Some(&time), &body());
        let n = read(&plain, Policy::default()).unwrap();
        assert_eq!(n.invoke_id, 7);
        assert_eq!(n.time, Some(time));
        assert_eq!(n.time_text().as_deref(), Some("2026-12-01T00:00:00Z"));
        assert_eq!(n.setup(), Some(SETUP));
        assert_eq!(element(&n.body, 1), Some(&Data::DoubleLongUnsigned(12_345)));
        assert_eq!(element(&n.body, 3), None);
        // the tag or the presence flag before the length
        for prefix in [0x09u8, 0x01] {
            let mut other = plain.clone();
            other.insert(5, prefix);
            assert_eq!(read(&other, Policy::default()).unwrap().time, Some(time));
        }
        let none = encode(1, None, &Data::LongUnsigned(5));
        let n = read(&none, Policy::default()).unwrap();
        assert_eq!((n.time, n.setup()), (None, None));
        assert_eq!(element(&n.body, 0), Some(&Data::LongUnsigned(5)));
        // bounds
        for bad in [&plain[..3], &plain[..plain.len() - 1], &[0x0F][..]] {
            assert!(matches!(
                read(bad, Policy::default()),
                Err(PushError::Malformed(_))
            ));
        }
        let mut longer = plain.clone();
        longer.push(0);
        assert!(read(&longer, Policy::default()).is_err());
        assert_eq!(
            read(&[0xC4], Policy::default()),
            Err(PushError::NotPush(0xC4))
        );
        assert!(is_push(&plain) && !is_push(&[0xC4, 1]));
    }

    #[test]
    fn ciphered_notifications_and_the_policy() {
        let k = keys();
        let title = hex::decode_array::<8>("4D4D4D0000BC614E").unwrap();
        let plain = encode(1, None, &body());
        let apdu = seal(&k, Protection::AuthenticatedEncrypted, &title, 9, &plain).unwrap();
        assert!(is_push(&apdu));
        assert_eq!(title_of(&apdu), Some(title));
        let strict = Policy {
            keys: Some(&k),
            least: Some(Protection::AuthenticatedEncrypted),
            title: Some(title),
        };
        let n = read(&apdu, strict).unwrap();
        assert_eq!(n.body, body());
        assert_eq!(
            n.sealed,
            Some(Sealed {
                title,
                protection: Protection::AuthenticatedEncrypted,
                ic: 9
            })
        );
        assert_eq!(read(&apdu, Policy::default()), Err(PushError::NoKeys));
        assert_eq!(read(&plain, strict), Err(PushError::Plain));
        // weaker than the meter's security
        let signed = seal(&k, Protection::Authenticated, &title, 10, &plain).unwrap();
        assert!(matches!(
            read(&signed, strict),
            Err(PushError::Weaker { .. })
        ));
        let another = Policy {
            title: Some([7; 8]),
            ..strict
        };
        assert_eq!(read(&apdu, another), Err(PushError::Title(title)));
        let auth_only = Policy {
            keys: Some(&k),
            least: Some(Protection::Authenticated),
            title: None,
        };
        assert!(read(&signed, auth_only).is_ok());
        // another key
        let other = Keys::new([1; 16], [2; 16]);
        let wrong = Policy {
            keys: Some(&other),
            least: None,
            title: None,
        };
        assert_eq!(read(&apdu, wrong), Err(PushError::Cipher(CipherError::Tag)));
    }

    #[test]
    fn the_image_keeps_the_last_of_each_setup_and_refuses_replays() {
        let k = keys();
        let title = [1u8; 8];
        let policy = Policy {
            keys: Some(&k),
            least: None,
            title: None,
        };
        let pushed = |ic: u32, body: &Data| Pushed {
            from: Sender::Wrapper(1),
            apdu: seal(
                &k,
                Protection::AuthenticatedEncrypted,
                &title,
                ic,
                &encode(ic, None, body),
            )
            .unwrap(),
            at_us: u64::from(ic),
        };
        let mut img = Image::default();
        img.take(&pushed(5, &body()), policy);
        let other = Data::Structure(vec![
            Data::OctetString(vec![0, 1, 25, 9, 0, 255]),
            Data::Bool(true),
        ]);
        img.take(&pushed(6, &other), policy);
        // a replay, and a late one
        img.take(&pushed(6, &body()), policy);
        img.take(&pushed(4, &body()), policy);
        assert_eq!((img.received, img.refused), (2, 2));
        assert!(img.last_error.as_deref().unwrap().contains("not above 6"));
        assert_eq!(img.last(Some(SETUP)).unwrap().at_us, 5);
        assert_eq!(img.last(None).unwrap().at_us, 6);
        assert_eq!(img.all().count(), 2);
        img.forget_counter();
        img.take(&pushed(1, &body()), policy);
        assert_eq!(img.last(Some(SETUP)).unwrap().at_us, 1);
    }

    /// Notifications of Gurux DLMS (gurux_dlms 1.0.208 for Python,
    /// `GXDLMSNotify` / `GXDLMSSecureNotify::generate_push_setup_messages`
    /// over the wrapper, client 102, server 1): a push setup of its own
    /// logical name, the logical device name and an energy register;
    /// ciphered with the Green Book keys, system title `4D4D4D0000BC614E`
    /// and counter `01234567`.
    #[test]
    fn notifications_of_gurux() {
        let frames = [
            "00010001006600300fc00000010c07ea0c01ff00000000000000020309060000190900ff\
             090d57595230303132333435363738060012d687",
            "00010001006600240fc000000200020309060000190900ff090d575952303031323334\
             35363738060012d687",
            "000100010066004cdb084d4d4d0000bc614e4130012345678ed212ff9a5640bd6426c465bc\
             1e9ef80f634d077e203f740a52d5a307b78f979836715271964cf0bf9910feb91a9e2d0484\
             9d1cfe8b0ba1b58edb56",
            "0001000100660040db084d4d4d0000bc614e3510012345680fc000000200020309060000\
             190900ff090d57595230303132333435363738060012d687d90d1fbbff78fd3ed4a3e2e4",
        ];
        let k = keys();
        let policy = Policy {
            keys: Some(&k),
            least: None,
            title: None,
        };
        let want = Data::Structure(vec![
            Data::OctetString(SETUP.0.to_vec()),
            Data::OctetString(b"WYR0012345678".to_vec()),
            Data::DoubleLongUnsigned(1_234_567),
        ]);
        let mut read_all = Vec::new();
        for f in frames {
            let bytes = hex::decode(&f.split_whitespace().collect::<String>()).unwrap();
            let head: [u8; crate::wrapper::HEADER] =
                bytes[..crate::wrapper::HEADER].try_into().unwrap();
            let h = crate::wrapper::Header::parse(&head).unwrap();
            assert_eq!((h.source, h.dest), (1, 102));
            let apdu = &bytes[crate::wrapper::HEADER..];
            assert!(is_push(apdu));
            let n = read(apdu, policy).unwrap();
            assert_eq!(n.body, want);
            assert_eq!(n.setup(), Some(SETUP));
            read_all.push(n);
        }
        assert_eq!(read_all[0].invoke_id, 0xC000_0001);
        assert_eq!(
            read_all[0].time_text().as_deref(),
            Some("2026-12-01T00:00:00Z")
        );
        assert_eq!(read_all[1].time, None);
        let title = hex::decode_array::<8>("4D4D4D0000BC614E").unwrap();
        assert_eq!(
            read_all[2].sealed,
            Some(Sealed {
                title,
                protection: Protection::AuthenticatedEncrypted,
                ic: 0x0123_4567
            })
        );
        assert_eq!(read_all[2].time, read_all[0].time);
        assert_eq!(
            read_all[3].sealed.map(|s| (s.protection, s.ic)),
            Some((Protection::Authenticated, 0x0123_4568))
        );
        // what this crate seals, Gurux sealed the same
        let plain = encode(0xC000_0001, read_all[0].time.as_ref(), &want);
        let ours = seal(
            &k,
            Protection::AuthenticatedEncrypted,
            &title,
            0x0123_4567,
            &plain,
        )
        .unwrap();
        let theirs = hex::decode(&frames[2].split_whitespace().collect::<String>()).unwrap();
        assert_eq!(ours, theirs[crate::wrapper::HEADER..]);
    }
}
