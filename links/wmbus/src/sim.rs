//! A radio simulator for tests and demos: a receiver on TCP (an iM871A or
//! an AMB8465 as a serial-to-TCP bridge shows it, or a server of hex
//! lines) with meters that send their telegrams every period, plain or
//! encrypted (mode 5, mode 7 with an AFL), and frames injected as they
//! are (real telegrams of real meters).
//!
//! The stick answers the requests the link sends while it sets the stick
//! up (ping, device information and link mode of the iM871A; parameters
//! and receive mode of the AMB8465), as the sticks' manuals describe them.

use crate::crypto::Key;
use crate::frame::{self, Control, Dll};
use crate::stick::{amb8465, im871a, Decoder, Kind, Message};
use crate::telegram::{self, Security};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, Notify};

/// What the simulated receiver is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Proto {
    Im871a,
    Amb8465,
    /// `rtl_wmbus` lines, frames with their format A CRCs.
    Hex,
}

/// A simulated meter.
#[derive(Debug, Clone)]
pub struct Meter {
    pub dll: Dll,
    /// The data records it sends (EN 13757-3), as bytes.
    pub records: Vec<u8>,
    pub security: Security,
    pub key: Option<Key>,
    /// The RSSI byte the stick reports.
    pub rssi: u8,
    acc: u8,
    counter: u32,
}

impl Meter {
    /// A meter `id` (8 digits) of `manufacturer` (3 letters), sending
    /// `records` (hex) in plain.
    pub fn new(id: &str, manufacturer: &str, version: u8, medium: u8, records: &str) -> Meter {
        let id = wyrm_core::hex::decode_array::<4>(id).unwrap_or_default();
        let m = crate::manufacturer_of(manufacturer).map_or(0, |m| m.0);
        let [m0, m1] = m.to_le_bytes();
        Meter {
            dll: Dll {
                c: Control::SndNr,
                m: [m0, m1],
                a: [id[3], id[2], id[1], id[0], version, medium],
            },
            records: wyrm_core::hex::decode(&records.replace(' ', "")).unwrap_or_default(),
            security: Security::None,
            key: None,
            rssi: 200,
            acc: 0,
            counter: 0,
        }
    }

    /// Encrypted with `key` (32 hex digits) in `security` (mode 5 or 7).
    pub fn encrypted(mut self, security: Security, key: &str) -> Meter {
        self.security = security;
        self.key = Key::parse(key);
        self
    }

    /// Set the record bytes at `at` (a value changes).
    pub fn set(&mut self, at: usize, bytes: &[u8]) {
        if let Some(s) = self.records.get_mut(at..at + bytes.len()) {
            s.copy_from_slice(bytes);
        }
    }

    /// The next frame it sends (CRCs not added), from its L field.
    pub fn frame(&mut self) -> Vec<u8> {
        self.acc = self.acc.wrapping_add(1);
        self.counter = self.counter.wrapping_add(1);
        let rest = telegram::encode(
            &self.dll,
            self.acc,
            &self.records,
            self.security,
            self.key.as_ref(),
            self.counter,
        );
        let mut f = vec![0, 0x44, self.dll.m[0], self.dll.m[1]];
        f.extend_from_slice(&self.dll.a);
        f.extend_from_slice(&rest);
        f[0] = u8::try_from(f.len() - 1).unwrap_or(u8::MAX);
        f
    }
}

/// What the simulator holds.
#[derive(Debug)]
pub struct State {
    pub meters: Vec<Meter>,
    /// Frames (from their L field, no CRCs) sent once at the next burst.
    pub inject: Vec<Vec<u8>>,
    /// Requests the stick took (their ids), in order.
    pub requests: Vec<u8>,
    /// The AMB8465 appends the RSSI.
    pub amb_rssi: bool,
    /// A request is answered by the answers to another one, without end,
    /// until this is taken away.
    pub other_answers: bool,
}

/// A running simulator.
pub struct Sim {
    addr: SocketAddr,
    state: Arc<Mutex<State>>,
    wake: Arc<Notify>,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Sim {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn lock(s: &Mutex<State>) -> MutexGuard<'_, State> {
    s.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl Sim {
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    pub fn state(&self) -> MutexGuard<'_, State> {
        lock(&self.state)
    }

    /// Every meter sends now (and the injected frames go).
    pub fn send_now(&self) {
        self.wake.notify_waiters();
    }

    /// Send `frame` (hex, from its L field) once, at the next burst.
    pub fn inject(&self, frame: &str) {
        if let Some(f) = wyrm_core::hex::decode(&frame.replace(' ', "")) {
            self.state().inject.push(f);
        }
    }
}

/// A simulated receiver of `proto` on `addr` whose meters send every
/// `every` (and at each [`Sim::send_now`]).
pub async fn spawn(
    addr: &str,
    proto: Proto,
    meters: Vec<Meter>,
    every: Duration,
) -> std::io::Result<Sim> {
    let listener = TcpListener::bind(addr).await?;
    let addr = listener.local_addr()?;
    let state = Arc::new(Mutex::new(State {
        meters,
        inject: Vec::new(),
        requests: Vec::new(),
        amb_rssi: true,
        other_answers: false,
    }));
    let wake = Arc::new(Notify::new());
    let (s, w) = (Arc::clone(&state), Arc::clone(&wake));
    let task = tokio::spawn(async move {
        loop {
            let Ok((sock, _)) = listener.accept().await else {
                return;
            };
            tokio::spawn(serve(sock, proto, Arc::clone(&s), Arc::clone(&w), every));
        }
    });
    Ok(Sim {
        addr,
        state,
        wake,
        task,
    })
}

/// One burst: every meter's next frame and the injected ones, framed.
fn burst(proto: Proto, state: &Mutex<State>) -> Vec<Vec<u8>> {
    let mut st = lock(state);
    let rssi_on = st.amb_rssi;
    let mut frames: Vec<(Vec<u8>, u8)> =
        st.meters.iter_mut().map(|m| (m.frame(), m.rssi)).collect();
    frames.extend(st.inject.drain(..).map(|f| (f, 190)));
    frames
        .into_iter()
        .map(|(f, rssi)| {
            let body = f.get(1..).unwrap_or_default();
            match proto {
                Proto::Im871a => im871a::message(
                    im871a::RADIOLINK,
                    im871a::WMBUSMSG_IND,
                    body,
                    Some(rssi),
                    true,
                ),
                Proto::Amb8465 => {
                    let mut p = body.to_vec();
                    if rssi_on {
                        p.push(rssi);
                    }
                    amb8465::command(amb8465::DATA_IND, &p)
                }
                Proto::Hex => format!(
                    "T1;1;1;2026-12-16 12:00:00.000;97;148;00000000;0x{}\n",
                    wyrm_core::hex::encode_upper(frame::with_crcs_a(&f))
                )
                .into_bytes(),
            }
        })
        .collect()
}

/// The stick's answer to request `id` with `payload`.
fn answer(proto: Proto, id: u8, state: &Mutex<State>) -> Option<Vec<u8>> {
    lock(state).requests.push(id);
    match proto {
        Proto::Im871a => {
            let (rsp, payload): (u8, Vec<u8>) = match id {
                im871a::PING_REQ => (im871a::PING_RSP, vec![]),
                // module type iM871A, device mode, firmware 1.5, HCI 1, id
                im871a::DEVICEINFO_REQ => (
                    im871a::DEVICEINFO_RSP,
                    vec![0x33, 0x00, 0x15, 0x01, 0x78, 0x56, 0x34, 0x12],
                ),
                im871a::SET_CONFIG_REQ => (im871a::SET_CONFIG_RSP, vec![0x00]),
                _ => return None,
            };
            Some(im871a::message(im871a::DEVMGMT, rsp, &payload, None, false))
        }
        Proto::Amb8465 => match id {
            amb8465::GET_REQ => {
                let mut params = vec![0u8; 0x80];
                params[amb8465::PARAM_CMD_OUT] = 1;
                params[amb8465::PARAM_RSSI] = u8::from(lock(state).amb_rssi);
                let mut payload = vec![0x00, 0x80];
                payload.extend(params);
                Some(amb8465::command(
                    amb8465::GET_REQ | amb8465::REPLY,
                    &payload,
                ))
            }
            amb8465::SET_MODE_REQ => Some(amb8465::command(
                amb8465::SET_MODE_REQ | amb8465::REPLY,
                &[0x00],
            )),
            _ => None,
        },
        Proto::Hex => None,
    }
}

/// An answer to a request that the link does not send.
fn other_answer(proto: Proto) -> Vec<u8> {
    match proto {
        Proto::Im871a => im871a::message(im871a::DEVMGMT, 0x7E, &[], None, false),
        Proto::Amb8465 => amb8465::command(0x7E | amb8465::REPLY, &[0]),
        Proto::Hex => Vec::new(),
    }
}

async fn serve(
    sock: TcpStream,
    proto: Proto,
    state: Arc<Mutex<State>>,
    wake: Arc<Notify>,
    every: Duration,
) {
    let (mut rd, mut wr) = sock.into_split();
    let (tx, mut rx) = mpsc::channel::<Vec<u8>>(256);
    let writer = tokio::spawn(async move {
        while let Some(b) = rx.recv().await {
            if wr.write_all(&b).await.is_err() {
                return;
            }
        }
    });
    let ticker = {
        let (state, tx) = (Arc::clone(&state), tx.clone());
        tokio::spawn(async move {
            let mut tick = tokio::time::interval(every);
            loop {
                tokio::select! {
                    _ = tick.tick() => {}
                    () = wake.notified() => {}
                }
                for b in burst(proto, &state) {
                    if tx.send(b).await.is_err() {
                        return;
                    }
                }
            }
        })
    };
    // requests: the decoders of the link read the sticks' frames, which
    // have the same shape as their requests
    let mut dec = Decoder::new(match proto {
        Proto::Im871a => Kind::Im871a,
        Proto::Amb8465 => Kind::Amb8465 { rssi: false },
        Proto::Hex => Kind::Hex,
    });
    let mut buf = [0u8; 512];
    loop {
        match rd.read(&mut buf).await {
            Ok(0) | Err(_) => break,
            Ok(n) => dec.push(buf.get(..n).unwrap_or_default()),
        }
        while let Some(m) = dec.message() {
            if let Message::Reply { id, .. } = m {
                // many at a time: the reader must never find the stream empty
                let many = other_answer(proto).repeat(4096);
                while lock(&state).other_answers {
                    if tx.send(many.clone()).await.is_err() {
                        break;
                    }
                }
                if let Some(b) = answer(proto, id, &state) {
                    if tx.send(b).await.is_err() {
                        break;
                    }
                }
            }
        }
    }
    ticker.abort();
    writer.abort();
}
