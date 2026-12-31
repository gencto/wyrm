//! The open receiver: a stick set up to listen, and a task of its own
//! that reads every telegram it hears into the table of meters heard
//! ([`Air`]). The driver's polls read that table; nothing they do goes on
//! the air.
//!
//! A telegram is kept as it came (CRCs cut): the meter's key is the
//! device's, so it is decrypted when a poll of that device reads it
//! (`lib.rs`). The table keeps the last [`FRAMES`] telegrams of each meter
//! and at most [`MAX_METERS`] meters (the one heard longest ago goes).

use crate::frame::{self, Dll};
use crate::stick::{amb8465, im871a, Decoder, Kind, LinkMode, Message};
use crate::telegram::{self, Peeked};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::sync::mpsc;
use tokio::time::Instant;
use wyrm_link_mbus::records::Id;
use wyrm_link_mbus::units::Manufacturer;

/// Telegrams kept per meter.
pub const FRAMES: usize = 8;
/// Meters kept in the table.
pub const MAX_METERS: usize = 5000;
/// Meters heard for the first time that wait for the framework.
const ARRIVALS: usize = 1024;

/// A byte stream to a receiver.
pub trait Wire: AsyncRead + AsyncWrite + Send + Unpin {}
impl<T: AsyncRead + AsyncWrite + Send + Unpin> Wire for T {}

/// A meter as the air names it.
pub type MeterKey = (Id, Manufacturer);

/// One telegram as it came.
#[derive(Debug, Clone)]
pub struct Frame {
    /// The table's count of telegrams when it came: it goes on when the
    /// meter left the table ([`MAX_METERS`]) and is heard again.
    pub seq: u64,
    pub at: Instant,
    /// Wall clock, µs since the epoch.
    pub at_us: u64,
    /// From the L field, CRCs cut.
    pub bytes: Arc<[u8]>,
    pub rssi: Option<i16>,
}

/// What the air knows of one meter.
#[derive(Debug, Clone)]
pub struct Entry {
    pub dll: Dll,
    /// The last telegram's layers, read without a key.
    pub peeked: Result<Peeked, String>,
    pub frames: VecDeque<Frame>,
    pub count: u64,
}

impl Entry {
    pub fn last(&self) -> Option<&Frame> {
        self.frames.back()
    }
}

/// The meters heard and what came of the bytes.
#[derive(Debug, Default)]
pub struct Air {
    pub meters: HashMap<MeterKey, Entry>,
    /// Telegrams taken.
    pub telegrams: u64,
    /// Telegrams that are no frame of a meter (bad length, CRC, C field).
    pub bad: u64,
    /// The reader stopped, and why.
    pub closed: Option<String>,
}

impl Air {
    /// Take one telegram; `true` when its meter is new to the table.
    fn take(&mut self, h: crate::stick::Heard) -> Option<MeterKey> {
        let bytes = match frame::without_crcs(&h.frame) {
            Ok(b) => b,
            Err(e) => {
                tracing::debug!("telegram dropped: {e}");
                self.bad += 1;
                return None;
            }
        };
        let (dll, rest) = match frame::parse(&bytes) {
            Ok((dll, rest)) if dll.c.from_meter() => (dll, rest),
            Ok(_) | Err(_) => {
                self.bad += 1;
                return None;
            }
        };
        self.telegrams += 1;
        let peeked = telegram::peek(rest).map_err(|e| e.to_string());
        let key = (dll.id(), dll.manufacturer());
        let now = Instant::now();
        let at_us = wyrm_core::clock::now_us();
        if !self.meters.contains_key(&key) && self.meters.len() >= MAX_METERS {
            let oldest = self
                .meters
                .iter()
                .min_by_key(|(_, e)| e.last().map(|f| f.at))
                .map(|(k, _)| *k);
            if let Some(k) = oldest {
                self.meters.remove(&k);
            }
        }
        let mut new = false;
        let e = self.meters.entry(key).or_insert_with(|| {
            new = true;
            Entry {
                dll: dll.clone(),
                peeked: peeked.clone(),
                frames: VecDeque::new(),
                count: 0,
            }
        });
        e.count += 1;
        e.dll = dll;
        e.peeked = peeked;
        if e.frames.len() >= FRAMES {
            e.frames.pop_front();
        }
        e.frames.push_back(Frame {
            seq: self.telegrams,
            at: now,
            at_us,
            bytes: bytes.into(),
            rssi: h.rssi,
        });
        new.then_some(key)
    }
}

/// Stops the reader when the transport goes.
struct Reader(tokio::task::JoinHandle<()>);

impl Drop for Reader {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// An open receiver.
pub struct Radio {
    air: Arc<Mutex<Air>>,
    /// Meters heard for the first time (with `auto_add`).
    pub new_meters: mpsc::Receiver<MeterKey>,
    _reader: Reader,
    /// What the stick said of itself at open.
    pub info: String,
}

/// Opening a receiver failed.
#[derive(Debug, Clone, thiserror::Error)]
pub enum OpenError {
    #[error("{0}")]
    Io(String),
    #[error("the stick did not answer {0} within the timeout")]
    NoAnswer(&'static str),
    #[error("the stick refused {what} (status {status})")]
    Refused { what: &'static str, status: u8 },
    #[error("{0}")]
    Unsupported(String),
}

fn lock(air: &Mutex<Air>) -> MutexGuard<'_, Air> {
    air.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The stick's answer `id`, reading (and keeping the telegrams that come
/// meanwhile) for at most `wait`.
async fn reply(
    io: &mut (dyn Wire + '_),
    dec: &mut Decoder,
    air: &Mutex<Air>,
    id: u8,
    what: &'static str,
    wait: Duration,
) -> Result<Vec<u8>, OpenError> {
    let deadline = Instant::now() + wait;
    let mut buf = [0u8; 512];
    let mut again = false;
    loop {
        while let Some(m) = dec.message() {
            match m {
                Message::Heard(h) => {
                    lock(air).take(h);
                }
                Message::Reply { id: got, payload } if got == id => return Ok(payload),
                Message::Reply { .. } => {}
            }
        }
        // `timeout_at` does not look at its timer while reads are ready
        if again && Instant::now() >= deadline {
            return Err(OpenError::NoAnswer(what));
        }
        again = true;
        let n = tokio::time::timeout_at(deadline, io.read(&mut buf))
            .await
            .map_err(|_e| OpenError::NoAnswer(what))?
            .map_err(|e| OpenError::Io(format!("read: {e}")))?;
        if n == 0 {
            return Err(OpenError::Io("the receiver closed the connection".into()));
        }
        dec.push(buf.get(..n).unwrap_or_default());
    }
}

async fn send(io: &mut (dyn Wire + '_), bytes: &[u8]) -> Result<(), OpenError> {
    io.write_all(bytes)
        .await
        .map_err(|e| OpenError::Io(format!("write: {e}")))?;
    io.flush()
        .await
        .map_err(|e| OpenError::Io(format!("write: {e}")))
}

/// Set an iM871A up: ping, device information, link mode with RSSI.
async fn setup_im871a(
    io: &mut (dyn Wire + '_),
    dec: &mut Decoder,
    air: &Mutex<Air>,
    mode: LinkMode,
    wait: Duration,
) -> Result<String, OpenError> {
    send(io, &im871a::request(im871a::DEVMGMT, im871a::PING_REQ, &[])).await?;
    reply(io, dec, air, im871a::PING_RSP, "a ping", wait).await?;
    send(
        io,
        &im871a::request(im871a::DEVMGMT, im871a::DEVICEINFO_REQ, &[]),
    )
    .await?;
    let info = reply(
        io,
        dec,
        air,
        im871a::DEVICEINFO_RSP,
        "device information",
        wait,
    )
    .await?;
    // [module type][device mode][firmware][HCI version][id × 4, LE]
    let firmware = info.get(2).copied().unwrap_or(0);
    if mode == LinkMode::C1T1 && firmware < im871a::FIRMWARE_C_AND_T {
        return Err(OpenError::Unsupported(format!(
            "C1 and T1 at once need iM871A firmware 1.4 or later, the stick has {}.{}",
            firmware >> 4,
            firmware & 0x0F
        )));
    }
    send(io, &im871a::set_config(mode)).await?;
    let status = reply(io, dec, air, im871a::SET_CONFIG_RSP, "the link mode", wait).await?;
    match status.first() {
        Some(0) | None => {}
        Some(&s) => {
            return Err(OpenError::Refused {
                what: "the link mode",
                status: s,
            })
        }
    }
    let id = info
        .get(4..8)
        .map(|b| b.iter().rev().copied().collect::<Vec<u8>>())
        .map(wyrm_core::hex::encode_upper)
        .unwrap_or_default();
    Ok(format!(
        "iM871A {id}, firmware {}.{}",
        firmware >> 4,
        firmware & 0x0F
    ))
}

/// Set an AMB8465 up: read whether it appends the RSSI, set the receive
/// mode.
async fn setup_amb8465(
    io: &mut (dyn Wire + '_),
    dec: &mut Decoder,
    air: &Mutex<Air>,
    mode: LinkMode,
    wait: Duration,
) -> Result<String, OpenError> {
    send(io, &amb8465::get_params()).await?;
    let params = reply(
        io,
        dec,
        air,
        amb8465::GET_REQ | amb8465::REPLY,
        "its parameters",
        wait,
    )
    .await?;
    // [first address][count][parameters…]
    let param = |n: usize| params.get(2 + n).copied();
    let rssi = param(amb8465::PARAM_RSSI) == Some(1);
    dec.set_amb_rssi(rssi);
    send(io, &amb8465::set_mode(mode)).await?;
    let status = reply(
        io,
        dec,
        air,
        amb8465::SET_MODE_REQ | amb8465::REPLY,
        "the receive mode",
        wait,
    )
    .await?;
    match status.first() {
        Some(0) | None => {}
        Some(&s) => {
            return Err(OpenError::Refused {
                what: "the receive mode",
                status: s,
            })
        }
    }
    Ok(format!(
        "AMB8465, RSSI {}, command output {}",
        if rssi { "on" } else { "off" },
        if param(amb8465::PARAM_CMD_OUT) == Some(1) {
            "on"
        } else {
            "off"
        }
    ))
}

/// The receiver behind `io`, set up for `mode` (a stick) and read by a
/// task of its own from then on. With `auto_add`, every meter heard for
/// the first time is told on [`Radio::new_meters`].
pub async fn open(
    mut io: Box<dyn Wire>,
    kind: Kind,
    mode: LinkMode,
    wait: Duration,
    auto_add: bool,
) -> Result<Radio, OpenError> {
    let air = Arc::new(Mutex::new(Air::default()));
    let mut dec = Decoder::new(kind);
    let info = match kind {
        Kind::Im871a => setup_im871a(&mut *io, &mut dec, &air, mode, wait).await?,
        Kind::Amb8465 { .. } => setup_amb8465(&mut *io, &mut dec, &air, mode, wait).await?,
        Kind::Hex => "hex telegrams".to_owned(),
    };
    let (tx, rx) = mpsc::channel(ARRIVALS);
    // the meters heard while the stick was set up
    if auto_add {
        for k in lock(&air).meters.keys() {
            if let Err(e) = tx.try_send(*k) {
                tracing::warn!("meter heard, not added: {e}");
            }
        }
    }
    let task = tokio::spawn(read_loop(io, dec, Arc::clone(&air), tx, auto_add));
    Ok(Radio {
        air,
        new_meters: rx,
        _reader: Reader(task),
        info,
    })
}

async fn read_loop(
    mut io: Box<dyn Wire>,
    mut dec: Decoder,
    air: Arc<Mutex<Air>>,
    tx: mpsc::Sender<MeterKey>,
    auto_add: bool,
) {
    let mut buf = [0u8; 1024];
    let why = loop {
        match io.read(&mut buf).await {
            Ok(0) => break "the receiver closed the connection".to_owned(),
            Ok(n) => dec.push(buf.get(..n).unwrap_or_default()),
            Err(e) => break format!("read: {e}"),
        }
        while let Some(m) = dec.message() {
            let Message::Heard(h) = m else {
                continue;
            };
            let new = lock(&air).take(h);
            if let Some(k) = new.filter(|_| auto_add) {
                if let Err(e) = tx.try_send(k) {
                    tracing::warn!(id = %k.0, "meter heard, not added: {e}");
                }
            }
        }
    };
    tracing::debug!("wireless M-Bus receiver: {why}");
    lock(&air).closed = Some(why);
    // the queue of new meters stays open until the transport goes: a
    // closed receiver is told by the polls, not by the arrivals
    tx.closed().await;
}

impl Radio {
    pub fn air(&self) -> MutexGuard<'_, Air> {
        lock(&self.air)
    }

    /// Why the receiver is gone, if it is.
    pub fn closed(&self) -> Option<String> {
        self.air().closed.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plain telegram of meter number `n`.
    fn heard(n: u32) -> crate::stick::Heard {
        let [a, b, c, d] = wyrm_core::hex::decode_array::<4>(&format!("{n:08}")).unwrap();
        let mut f = vec![0, 0x44, 0x2D, 0x2C, d, c, b, a, 1, 7];
        f.extend([0x7A, 1, 0, 0, 0, 0x04, 0x13, 1, 0, 0, 0]);
        f[0] = u8::try_from(f.len() - 1).unwrap();
        crate::stick::Heard {
            frame: f,
            rssi: None,
        }
    }

    /// A meter that left a full table and is heard again goes on with a
    /// later number: a device that read it before reads it again.
    #[test]
    fn a_meter_heard_again_has_a_later_number() {
        let mut air = Air::default();
        let k = air.take(heard(1)).unwrap();
        air.take(heard(1));
        let before = air.meters[&k].last().unwrap().seq;
        for n in 0..u32::try_from(MAX_METERS).unwrap() {
            air.take(heard(100 + n));
        }
        assert!(!air.meters.contains_key(&k), "left the table");
        assert_eq!(air.take(heard(1)), Some(k));
        let e = &air.meters[&k];
        assert_eq!(e.count, 1);
        assert!(e.last().unwrap().seq > before);
    }
}
