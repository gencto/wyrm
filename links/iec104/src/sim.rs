//! An IEC 104 controlled station simulator (feature `sim`) for tests and
//! demos.
//!
//! One station (common address `ca`) on TCP with `points` objects of every
//! family, at these IOAs:
//!
//! | Family | Monitor IOAs | Command (type) → feedback |
//! |---|---|---|
//! | single | 1001… | 6001… (C_SC) |
//! | double | 2001… | 6101… (C_DC) |
//! | step | 3001… | 6201… (C_RC: higher +1, lower −1) |
//! | bitstring | 3501… | 7301… (C_BO) |
//! | normalized | 4001… | 7001… (C_SE_NA) |
//! | scaled | 4101… | 7101… (C_SE_NB) |
//! | float | 4201… | 7201… (C_SE_NC) |
//! | integrated total | 5001… | — |
//!
//! It answers STARTDT, STOPDT and TESTFR, the station and group
//! interrogation (every family but the totals, COT 20), the counter
//! interrogation (totals, COT 37), reads (COT 5, or 47 negative), the clock
//! sync, reset process, and commands with or without select (ACTCON, the
//! feedback value with COT 11, ACTTERM); an unknown IOA is a negative
//! confirmation with COT 47, an unknown common address COT 46. A value set
//! by [`Sim::set`] goes out spontaneously (COT 3; floats as M_ME_TF_1 with
//! a time tag) to every client in data transfer.
//!
//! Faults: [`Sim::set_silent`] (answers and acknowledges nothing, so the
//! client's t1 runs out), [`Sim::set_refuse`] (every command is confirmed
//! negative), [`Sim::end_of_init`], [`Sim::drop_sessions`], [`Sim::stop`].

use crate::apci::{self, Decoder, Frame, UFunction};
use crate::asdu::{Asdu, Cause, Cot, Double, Element, Object, Quality, TypeId};
use crate::decode::{clamped, single};
use crate::points::Family;
use crate::time::Cp56;
use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, MutexGuard};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{broadcast, Notify};
use tokio::task::JoinSet;
use tracing::debug;

/// Objects of one interrogation ASDU at most.
const PER_ASDU: usize = 20;

/// What the station is.
#[derive(Debug, Clone)]
pub struct Config {
    pub ca: u16,
    /// Objects of every family.
    pub points: u32,
}

impl Default for Config {
    fn default() -> Self {
        Config { ca: 1, points: 4 }
    }
}

/// The first monitor IOA of a family.
pub fn base(f: Family) -> u32 {
    match f {
        Family::Single => 1001,
        Family::Double => 2001,
        Family::Step => 3001,
        Family::Bits => 3501,
        Family::Normalized => 4001,
        Family::Scaled => 4101,
        Family::Float => 4201,
        Family::Total => 5001,
    }
}

/// The first command IOA and the family it feeds back to, per command
/// type.
fn command_base(ty: TypeId) -> Option<(u32, Family)> {
    Some(match ty {
        TypeId::CScNa1 => (6001, Family::Single),
        TypeId::CDcNa1 => (6101, Family::Double),
        TypeId::CRcNa1 => (6201, Family::Step),
        TypeId::CSeNa1 => (7001, Family::Normalized),
        TypeId::CSeNb1 => (7101, Family::Scaled),
        TypeId::CSeNc1 => (7201, Family::Float),
        TypeId::CBoNa1 => (7301, Family::Bits),
        _ => return None,
    })
}

/// The type a family is interrogated and read with.
fn plain_type(f: Family) -> TypeId {
    match f {
        Family::Single => TypeId::MSpNa1,
        Family::Double => TypeId::MDpNa1,
        Family::Step => TypeId::MStNa1,
        Family::Bits => TypeId::MBoNa1,
        Family::Normalized => TypeId::MMeNa1,
        Family::Scaled => TypeId::MMeNb1,
        Family::Float => TypeId::MMeNc1,
        Family::Total => TypeId::MItNa1,
    }
}

/// The element of a family for a value given as a number (rounded and
/// clamped into the type's range).
fn element(f: Family, v: f64, q: Quality) -> Element {
    let int16 = |x: f64| clamped(x, i16::MIN, i16::MAX).unwrap_or(0);
    match f {
        Family::Single => Element::Single { on: v != 0.0, q },
        Family::Double => Element::Double {
            state: Double::from_bits(clamped(v, 0u8, 3).unwrap_or(0)),
            q,
        },
        Family::Step => Element::Step {
            value: clamped(v, -64i8, 63).unwrap_or(0),
            transient: false,
            q,
        },
        Family::Bits => Element::Bits {
            bits: clamped(v, 0u32, u32::MAX).unwrap_or(0),
            q,
        },
        Family::Normalized => Element::Normalized {
            raw: int16(v * 32768.0),
            q,
        },
        Family::Scaled => Element::Scaled { raw: int16(v), q },
        Family::Float => Element::Float {
            value: single(v).unwrap_or(0.0),
            q,
        },
        Family::Total => Element::Total {
            count: clamped(v, i32::MIN, i32::MAX).unwrap_or(0),
            seq: 0,
            q,
        },
    }
}

/// A command the station took (executed), as tests read it.
#[derive(Debug, Clone, PartialEq)]
pub struct Taken {
    pub ty: TypeId,
    pub ioa: u32,
    pub element: Element,
    /// It was selected first.
    pub selected: bool,
}

/// The station's state.
#[derive(Debug)]
pub struct State {
    pub ca: u16,
    /// The values by family and IOA.
    pub values: BTreeMap<(Family, u32), Element>,
    /// The last time a client set.
    pub clock: Option<Cp56>,
    pub resets: u32,
    pub interrogations: u32,
    pub taken: Vec<Taken>,
    /// The last select per command IOA.
    selected: BTreeMap<u32, TypeId>,
    pub(crate) silent: bool,
    refuse: bool,
}

pub(crate) struct Shared {
    state: Mutex<State>,
    pub(crate) spont: broadcast::Sender<Asdu>,
    pub(crate) kill: Notify,
}

impl Shared {
    pub(crate) fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }
}

/// A running simulator.
pub struct Sim {
    shared: Arc<Shared>,
    addr: Option<SocketAddr>,
    tasks: Mutex<JoinSet<()>>,
}

/// Start a station listening on `addr` (IEC 104).
pub async fn listen(addr: &str, cfg: Config) -> std::io::Result<Sim> {
    listen_with(addr, cfg, Proto::Iec104).await
}

/// What the station speaks on its TCP port.
#[derive(Debug, Clone, Copy)]
pub enum Proto {
    Iec104,
    /// IEC 101 FT1.2 frames on the TCP stream, as behind a terminal
    /// server: one line per connection.
    Iec101(crate::sim101::Slave),
}

/// Start a station listening on `addr`, speaking `proto`.
pub async fn listen_with(addr: &str, cfg: Config, proto: Proto) -> std::io::Result<Sim> {
    let listener = TcpListener::bind(addr).await?;
    let local = listener.local_addr()?;
    let mut values = BTreeMap::new();
    for f in [
        Family::Single,
        Family::Double,
        Family::Step,
        Family::Bits,
        Family::Normalized,
        Family::Scaled,
        Family::Float,
        Family::Total,
    ] {
        for i in 0..cfg.points {
            let start = if f == Family::Double { 1.0 } else { 0.0 };
            values.insert((f, base(f) + i), element(f, start, Quality::GOOD));
        }
    }
    let (spont, _) = broadcast::channel(1024);
    let shared = Arc::new(Shared {
        state: Mutex::new(State {
            ca: cfg.ca,
            values,
            clock: None,
            resets: 0,
            interrogations: 0,
            taken: Vec::new(),
            selected: BTreeMap::new(),
            silent: false,
            refuse: false,
        }),
        spont,
        kill: Notify::new(),
    });
    let mut tasks = JoinSet::new();
    let s = shared.clone();
    tasks.spawn(async move {
        loop {
            match listener.accept().await {
                Ok((stream, peer)) => {
                    debug!("sim: client {peer}");
                    if let Err(e) = stream.set_nodelay(true) {
                        debug!("sim: nodelay: {e}");
                    }
                    match proto {
                        Proto::Iec104 => tokio::spawn(session(stream, s.clone())),
                        Proto::Iec101(slave) => {
                            tokio::spawn(crate::sim101::line(stream, s.clone(), slave))
                        }
                    };
                }
                Err(e) => {
                    debug!("sim: accept: {e}");
                    return;
                }
            }
        }
    });
    Ok(Sim {
        shared,
        addr: Some(local),
        tasks: Mutex::new(tasks),
    })
}

impl Sim {
    pub fn addr(&self) -> Option<SocketAddr> {
        self.addr
    }

    pub fn state(&self) -> MutexGuard<'_, State> {
        self.shared.lock()
    }

    /// Set a value and send it spontaneously.
    pub fn set(&self, f: Family, ioa: u32, v: f64) {
        self.set_with(f, ioa, v, Quality::GOOD);
    }

    /// [`Sim::set`] with quality flags.
    pub fn set_with(&self, f: Family, ioa: u32, v: f64, q: Quality) {
        let e = element(f, v, q);
        let ca = {
            let mut st = self.shared.lock();
            st.values.insert((f, ioa), e.clone());
            st.ca
        };
        let (ty, time) = if f == Family::Float {
            (
                TypeId::MMeTf1,
                Cp56::from_unix_ms(wyrm_core::clock::now_ms()).ok(),
            )
        } else {
            (plain_type(f), None)
        };
        let asdu = Asdu::single(
            ty,
            Cot::new(Cause::Spontaneous, 0),
            ca,
            Object {
                ioa,
                element: e,
                time,
            },
        );
        if self.shared.spont.send(asdu).is_err() {
            debug!("sim: no client for a spontaneous value");
        }
    }

    pub fn set_silent(&self, on: bool) {
        self.shared.lock().silent = on;
    }

    pub fn set_refuse(&self, on: bool) {
        self.shared.lock().refuse = on;
    }

    /// Send an end of initialisation (COI 0: power on).
    pub fn end_of_init(&self) {
        let ca = self.shared.lock().ca;
        let asdu = Asdu::single(
            TypeId::MEiNa1,
            Cot::new(Cause::Initialized, 0),
            ca,
            Object {
                ioa: 0,
                element: Element::EndOfInit { coi: 0 },
                time: None,
            },
        );
        if self.shared.spont.send(asdu).is_err() {
            debug!("sim: no client for the end of initialisation");
        }
    }

    /// Close every client connection.
    pub fn drop_sessions(&self) {
        self.shared.kill.notify_waiters();
    }

    /// Stop listening and close every connection.
    pub fn stop(&self) {
        self.drop_sessions();
        let mut tasks = self.tasks.lock().unwrap_or_else(|p| p.into_inner());
        tasks.abort_all();
    }
}

impl Drop for Sim {
    fn drop(&mut self) {
        self.stop();
    }
}

struct Session {
    stream: TcpStream,
    shared: Arc<Shared>,
    vs: u16,
    vr: u16,
    started: bool,
}

impl Session {
    async fn write(&mut self, f: Frame) -> std::io::Result<()> {
        let bytes = f
            .encode()
            .map_err(|e| std::io::Error::other(e.to_string()))?;
        self.stream.write_all(&bytes).await
    }

    async fn send(&mut self, a: &Asdu) -> std::io::Result<()> {
        let asdu = a
            .encode()
            .map_err(|e| std::io::Error::other(e.to_string()))?;
        let f = Frame::I {
            ns: self.vs,
            nr: self.vr,
            asdu,
        };
        self.vs = apci::next(self.vs);
        self.write(f).await
    }
}

/// What the station answers to one ASDU, whatever carries it (the IEC
/// 104 session or the IEC 101 slave).
pub(crate) struct Answers {
    shared: Arc<Shared>,
    pub(crate) out: Vec<Asdu>,
}

impl Answers {
    pub(crate) fn new(shared: Arc<Shared>) -> Answers {
        Answers {
            shared,
            out: Vec::new(),
        }
    }

    fn send(&mut self, a: &Asdu) -> std::io::Result<()> {
        self.out.push(a.clone());
        Ok(())
    }

    /// The echo of `a` with `cause` (negative with `negative`).
    fn echo(&mut self, a: &Asdu, cause: Cause, negative: bool) -> std::io::Result<()> {
        let mut e = a.clone();
        e.cot.cause = cause;
        e.cot.negative = negative;
        self.send(&e)
    }

    /// Answer `a` into `out`; `false`: nothing to answer.
    pub(crate) fn on_asdu(&mut self, a: Asdu) -> std::io::Result<bool> {
        let ca = self.shared.lock().ca;
        if a.ca != ca && a.ca != 0xFFFF {
            self.echo(&a, Cause::UnknownCa, true)?;
            return Ok(true);
        }
        let Some(o) = a.objects.first().cloned() else {
            return Ok(false);
        };
        match a.ty {
            TypeId::CIcNa1 => {
                let Element::Interrogation { qoi } = o.element else {
                    return Ok(false);
                };
                let cause = Cause::try_from(qoi).unwrap_or(Cause::Interrogated);
                self.echo(&a, Cause::ActivationCon, false)?;
                let families = [
                    Family::Single,
                    Family::Double,
                    Family::Step,
                    Family::Bits,
                    Family::Normalized,
                    Family::Scaled,
                    Family::Float,
                ];
                self.burst(&families, cause, ca)?;
                self.shared.lock().interrogations += 1;
                self.echo(&a, Cause::ActivationTerm, false)?;
            }
            TypeId::CCiNa1 => {
                self.echo(&a, Cause::ActivationCon, false)?;
                self.burst(&[Family::Total], Cause::CounterGeneral, ca)?;
                self.echo(&a, Cause::ActivationTerm, false)?;
            }
            TypeId::CRdNa1 => {
                let found = self
                    .shared
                    .lock()
                    .values
                    .iter()
                    .find(|((_, ioa), _)| *ioa == o.ioa)
                    .map(|((f, _), e)| (*f, e.clone()));
                match found {
                    Some((f, e)) => {
                        let r = Asdu::single(
                            plain_type(f),
                            Cot::new(Cause::Request, 0),
                            ca,
                            Object {
                                ioa: o.ioa,
                                element: e,
                                time: None,
                            },
                        );
                        self.send(&r)?;
                    }
                    None => self.echo(&a, Cause::UnknownIoa, true)?,
                }
            }
            TypeId::CCsNa1 => {
                self.shared.lock().clock = o.time;
                self.echo(&a, Cause::ActivationCon, false)?;
            }
            TypeId::CRpNa1 => {
                self.shared.lock().resets += 1;
                self.echo(&a, Cause::ActivationCon, false)?;
            }
            ty => {
                let plain = ty.without_time();
                let Some((first, family)) = command_base(plain) else {
                    self.echo(&a, Cause::UnknownType, true)?;
                    return Ok(true);
                };
                self.command(&a, &o, plain, first, family)?;
            }
        }
        Ok(true)
    }

    fn command(
        &mut self,
        a: &Asdu,
        o: &Object,
        plain: TypeId,
        first: u32,
        family: Family,
    ) -> std::io::Result<()> {
        let (points, refuse) = {
            let st = self.shared.lock();
            let n = st.values.keys().filter(|(f, _)| *f == family).count();
            (u32::try_from(n).unwrap_or(u32::MAX), st.refuse)
        };
        if !(first..first + points).contains(&o.ioa) {
            return self.echo(a, Cause::UnknownIoa, true);
        }
        if refuse {
            return self.echo(a, Cause::ActivationCon, true);
        }
        let select = match o.element {
            Element::SingleCmd { select, .. }
            | Element::DoubleCmd { select, .. }
            | Element::StepCmd { select, .. }
            | Element::SetNormalized { select, .. }
            | Element::SetScaled { select, .. }
            | Element::SetFloat { select, .. } => select,
            _ => false,
        };
        if select {
            self.shared.lock().selected.insert(o.ioa, plain);
            return self.echo(a, Cause::ActivationCon, false);
        }
        let feedback = base(family) + (o.ioa - first);
        let (new, selected) = {
            let mut st = self.shared.lock();
            let selected = st.selected.remove(&o.ioa) == Some(plain);
            let old = st.values.get(&(family, feedback)).cloned();
            let new = match (&o.element, old) {
                (Element::SingleCmd { on, .. }, _) => Element::Single {
                    on: *on,
                    q: Quality::GOOD,
                },
                (Element::DoubleCmd { state, .. }, _) => Element::Double {
                    state: *state,
                    q: Quality::GOOD,
                },
                (Element::StepCmd { state, .. }, Some(Element::Step { value, .. })) => {
                    let d: i8 = if *state == Double::On { 1 } else { -1 };
                    Element::Step {
                        value: value.saturating_add(d).clamp(-64, 63),
                        transient: false,
                        q: Quality::GOOD,
                    }
                }
                (Element::SetNormalized { raw, .. }, _) => Element::Normalized {
                    raw: *raw,
                    q: Quality::GOOD,
                },
                (Element::SetScaled { raw, .. }, _) => Element::Scaled {
                    raw: *raw,
                    q: Quality::GOOD,
                },
                (Element::SetFloat { value, .. }, _) => Element::Float {
                    value: *value,
                    q: Quality::GOOD,
                },
                (Element::BitsCmd { bits }, _) => Element::Bits {
                    bits: *bits,
                    q: Quality::GOOD,
                },
                (_, old) => old.unwrap_or_else(|| element(family, 0.0, Quality::GOOD)),
            };
            st.values.insert((family, feedback), new.clone());
            st.taken.push(Taken {
                ty: a.ty,
                ioa: o.ioa,
                element: o.element.clone(),
                selected,
            });
            (new, selected)
        };
        debug!(
            "sim: {} {} executed (selected {selected})",
            a.ty.name(),
            o.ioa
        );
        self.echo(a, Cause::ActivationCon, false)?;
        let ca = a.ca;
        let fb = Asdu::single(
            plain_type(family),
            Cot::new(Cause::ReturnRemote, 0),
            ca,
            Object {
                ioa: feedback,
                element: new,
                time: None,
            },
        );
        self.send(&fb)?;
        self.echo(a, Cause::ActivationTerm, false)
    }

    /// The values of `families`, `PER_ASDU` per ASDU, with `cause`.
    fn burst(&mut self, families: &[Family], cause: Cause, ca: u16) -> std::io::Result<()> {
        for f in families {
            let objects: Vec<Object> = self
                .shared
                .lock()
                .values
                .iter()
                .filter(|((g, _), _)| g == f)
                .map(|((_, ioa), e)| Object {
                    ioa: *ioa,
                    element: e.clone(),
                    time: None,
                })
                .collect();
            for chunk in objects.chunks(PER_ASDU) {
                let a = Asdu {
                    ty: plain_type(*f),
                    cot: Cot::new(cause, 0),
                    ca,
                    sequence: false,
                    objects: chunk.to_vec(),
                };
                self.send(&a)?;
            }
        }
        Ok(())
    }
}

async fn session(stream: TcpStream, shared: Arc<Shared>) {
    let mut spont = shared.spont.subscribe();
    let mut s = Session {
        stream,
        shared: shared.clone(),
        vs: 0,
        vr: 0,
        started: false,
    };
    let mut d = Decoder::default();
    let mut buf = [0u8; 2048];
    let r: std::io::Result<()> = async {
        loop {
            tokio::select! {
                r = s.stream.read(&mut buf) => {
                    let n = r?;
                    if n == 0 {
                        return Ok(());
                    }
                    d.feed(buf.get(..n).unwrap_or_default());
                    while let Some(f) = d.next_frame() {
                        let f = f.map_err(|e| std::io::Error::other(e.to_string()))?;
                        if s.shared.lock().silent {
                            continue;
                        }
                        match f {
                            Frame::U(UFunction::StartDtAct) => {
                                s.started = true;
                                s.write(Frame::U(UFunction::StartDtCon)).await?;
                            }
                            Frame::U(UFunction::StopDtAct) => {
                                s.started = false;
                                s.write(Frame::U(UFunction::StopDtCon)).await?;
                            }
                            Frame::U(UFunction::TestFrAct) => {
                                s.write(Frame::U(UFunction::TestFrCon)).await?;
                            }
                            Frame::U(_) | Frame::S { .. } => {}
                            Frame::I { ns, asdu, .. } => {
                                if ns != s.vr {
                                    return Err(std::io::Error::other("sequence"));
                                }
                                s.vr = apci::next(s.vr);
                                let answered = match Asdu::decode(&asdu) {
                                    Ok(a) => {
                                        let mut ans = Answers::new(s.shared.clone());
                                        let answered = ans.on_asdu(a)?;
                                        for x in ans.out {
                                            s.send(&x).await?;
                                        }
                                        answered
                                    }
                                    Err(e) => {
                                        debug!("sim: {e}");
                                        false
                                    }
                                };
                                if !answered {
                                    let nr = s.vr;
                                    s.write(Frame::S { nr }).await?;
                                }
                            }
                        }
                    }
                }
                a = spont.recv() => match a {
                    Ok(a) if s.started && !s.shared.lock().silent => s.send(&a).await?,
                    Ok(_) => {}
                    Err(broadcast::error::RecvError::Lagged(n)) => debug!("sim: {n} values lost"),
                    Err(broadcast::error::RecvError::Closed) => return Ok(()),
                },
                () = shared.kill.notified() => return Ok(()),
            }
        }
    }
    .await;
    if let Err(e) = r {
        debug!("sim: session ends: {e}");
    }
}
