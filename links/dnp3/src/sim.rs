//! A DNP3 outstation simulator (feature `sim`) for tests and demos.
//!
//! It serves `points` points of every type (binary and double-bit inputs,
//! binary outputs, counters, frozen counters, analog inputs and outputs)
//! over TCP, either listening for a master ([`listen`]) or dialling out to
//! a master's listener ([`dial`]). It answers link status, integrity and
//! event reads (static g1 v2, g3 v2, g10 v2, g20 v1, g21 v1, g30 v5, g40 v3;
//! events g2 v2, g4 v2, g11 v2, g22 v5, g23 v5, g32 v7, g42 v7, all class 1
//! and with their time, dropped once a confirm comes), ranges of one type,
//! device attributes, CROB and analog output commands (select-before-operate
//! or direct), counter freezes (IMMED_FREEZE, FREEZE_CLEAR and their _NR
//! forms; FREEZE_AT_TIME is only recorded), writes of the time and of
//! IIN1.7, restarts, delay measurement and
//! enable/disable unsolicited; with unsolicited responses enabled, events
//! go out by themselves. At the start of every session it sends a null
//! unsolicited response (IIN1.7 DEVICE_RESTART until the master clears it).
//!
//! [`listen_tls`] and [`dial_tls`] run it over TLS. With
//! [`Config::sav5`] it asks the master for Secure Authentication v5
//! ([`crate::sav5`]): it challenges every critical request and runs it only
//! after a good reply (or a good aggressive mode request).
//!
//! Faults: `silent` (answers nothing), `wrong_seq` (answers with the next
//! sequence number), `command_status` (every command answers that status),
//! [`Outstation::drop_sessions`] and [`Outstation::stop`].

use crate::app::{self, CommandStatus, Function, Iin, IinBit};
use crate::channel::Io;
use crate::link::{Control, Decoder, Frame, Primary, Secondary};
use crate::objects::{
    self, time_octets, Crob, Data, Flags, OpType, PointType, Qualifier, TripClose,
};
use crate::transport::{self, Reassembly, Segment};
use std::collections::VecDeque;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{watch, Notify};
use tokio::task::JoinSet;
use tracing::debug;

/// Events kept at most (the oldest go, IIN2.3 EVENT_BUFFER_OVERFLOW).
const MAX_EVENTS: usize = 1000;
/// Octets of events in one response: with the static data of an integrity
/// poll it stays a fragment a master takes. The rest goes with the next one.
const EVENT_OCTETS: usize = 1024;

/// What the outstation is.
#[derive(Debug, Clone)]
pub struct Config {
    pub address: u16,
    pub master: u16,
    /// Points of every type.
    pub points: u16,
    /// Secure Authentication (SAv5) of the master, when it is on.
    pub sav5: Option<Arc<crate::sav5::OutstationCfg>>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            address: 1024,
            master: 1,
            points: 10,
            sav5: None,
        }
    }
}

/// One event of class 1.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Event {
    ty: PointType,
    index: u16,
    value: f64,
    flags: u8,
    time: u64,
}

/// The outstation's points and behaviour.
#[derive(Debug)]
pub struct State {
    pub address: u16,
    pub master: u16,
    /// Values by type, index: the value as a number (states 0/1, double
    /// bits 0–3) and the flags.
    pub values: Vec<(PointType, Vec<(f64, u8)>)>,
    /// Unsolicited responses enabled by the master.
    pub unsolicited: bool,
    /// IIN1.7 DEVICE_RESTART is set.
    pub restart: bool,
    /// IIN1.4 NEED_TIME is set.
    pub need_time: bool,
    /// The last time the master wrote (ms since 1970).
    pub time_ms: Option<u64>,
    /// Answer nothing.
    pub silent: bool,
    /// Answer with the next sequence number.
    pub wrong_seq: bool,
    /// Every command answers this status (`None`: SUCCESS when it can).
    pub command_status: Option<u8>,
    /// Application requests taken.
    pub requests: u64,
    /// The commands operated, as text (`crob 0 0x03`, `ao 1 12.5`).
    pub operated: Vec<String>,
    /// Restarts asked for.
    pub restarts: u32,
    /// The product name (attribute 250).
    pub name: String,
    /// The time of new events (ms since 1970); `None`: the clock's.
    pub event_time_ms: Option<u64>,
    /// Freezes taken (immediate, with or without clear).
    pub freezes: u32,
    /// The last FREEZE_AT_TIME: its time and interval (ms).
    pub freeze_at: Option<(u64, u32)>,
    events: VecDeque<Event>,
    overflow: bool,
    sav5: Option<Arc<crate::sav5::OutstationCfg>>,
    /// SAv5 counters of every session.
    pub sav5_stats: Arc<crate::sav5::Stats>,
}

impl State {
    fn new(cfg: &Config) -> Self {
        let n = usize::from(cfg.points);
        let values = PointType::ALL
            .iter()
            .map(|ty| {
                let start = match ty {
                    PointType::DoubleBitInput => 1.0, // off
                    _ => 0.0,
                };
                (*ty, vec![(start, Flags::ONLINE.bits()); n])
            })
            .collect();
        State {
            address: cfg.address,
            master: cfg.master,
            values,
            unsolicited: false,
            restart: true,
            need_time: false,
            time_ms: None,
            silent: false,
            wrong_seq: false,
            command_status: None,
            requests: 0,
            operated: Vec::new(),
            restarts: 0,
            name: "WYRM DNP3 simulator".into(),
            event_time_ms: None,
            freezes: 0,
            freeze_at: None,
            events: VecDeque::new(),
            overflow: false,
            sav5: cfg.sav5.clone(),
            sav5_stats: Arc::default(),
        }
    }

    fn points(&self, ty: PointType) -> &[(f64, u8)] {
        self.values
            .iter()
            .find(|(t, _)| *t == ty)
            .map_or(&[][..], |(_, v)| v.as_slice())
    }

    fn point_mut(&mut self, ty: PointType, index: u16) -> Option<&mut (f64, u8)> {
        self.values
            .iter_mut()
            .find(|(t, _)| *t == ty)
            .and_then(|(_, v)| v.get_mut(usize::from(index)))
    }

    /// Set a value (and flags), with an event when either changed.
    pub fn set(&mut self, ty: PointType, index: u16, value: f64, flags: u8) {
        let Some(p) = self.point_mut(ty, index) else {
            return;
        };
        if *p == (value, flags) {
            return;
        }
        *p = (value, flags);
        if self.events.len() >= MAX_EVENTS {
            self.events.pop_front();
            self.overflow = true;
        }
        self.events.push_back(Event {
            ty,
            index,
            value,
            flags,
            time: self.event_time_ms.unwrap_or_else(wyrm_core::clock::now_ms),
        });
    }

    /// Freeze the counters of `range` (every one when `None`): each
    /// frozen counter takes its counter's value (an event when it
    /// changed), and with `clear` the counter goes to 0.
    pub fn freeze(&mut self, range: Option<(u16, u16)>, clear: bool) {
        let counters: Vec<(f64, u8)> = self.points(PointType::Counter).to_vec();
        let (start, stop) = range.unwrap_or((0, u16::MAX));
        for (index, (value, flags)) in counters.into_iter().enumerate() {
            let Ok(index) = u16::try_from(index) else {
                break;
            };
            if !(start..=stop).contains(&index) {
                continue;
            }
            self.set(PointType::FrozenCounter, index, value, flags);
            if clear {
                self.set(PointType::Counter, index, 0.0, flags);
            }
        }
        self.freezes += 1;
    }

    pub fn value(&self, ty: PointType, index: u16) -> Option<f64> {
        self.points(ty).get(usize::from(index)).map(|p| p.0)
    }

    pub fn events(&self) -> usize {
        self.events.len()
    }

    fn iin(&self) -> Iin {
        let mut iin = Iin::NONE;
        if self.restart {
            iin.insert(IinBit::DeviceRestart);
        }
        if self.need_time {
            iin.insert(IinBit::NeedTime);
        }
        if !self.events.is_empty() {
            iin.insert(IinBit::Class1Events);
        }
        if self.overflow {
            iin.insert(IinBit::EventBufferOverflow);
        }
        iin
    }
}

/// A running outstation.
pub struct Outstation {
    state: Arc<Mutex<State>>,
    changed: Arc<Notify>,
    kick: watch::Sender<u64>,
    addr: Option<SocketAddr>,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Outstation {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn lock(s: &Mutex<State>) -> MutexGuard<'_, State> {
    s.lock().unwrap_or_else(|p| p.into_inner())
}

impl Outstation {
    /// The address it listens on ([`listen`]).
    pub fn addr(&self) -> Option<SocketAddr> {
        self.addr
    }

    /// Look at or change the state; events go out unsolicited afterwards
    /// when enabled.
    pub fn with<T>(&self, f: impl FnOnce(&mut State) -> T) -> T {
        let r = f(&mut lock(&self.state));
        self.changed.notify_waiters();
        r
    }

    pub fn set(&self, ty: PointType, index: u16, value: f64) {
        self.with(|s| {
            let flags = s
                .points(ty)
                .get(usize::from(index))
                .map_or(Flags::ONLINE.bits(), |p| p.1);
            s.set(ty, index, value, flags);
        });
    }

    pub fn set_flags(&self, ty: PointType, index: u16, flags: u8) {
        self.with(|s| {
            if let Some(v) = s.value(ty, index) {
                s.set(ty, index, v, flags);
            }
        });
    }

    pub fn value(&self, ty: PointType, index: u16) -> Option<f64> {
        lock(&self.state).value(ty, index)
    }

    pub fn set_silent(&self, on: bool) {
        self.with(|s| s.silent = on);
    }

    pub fn set_wrong_seq(&self, on: bool) {
        self.with(|s| s.wrong_seq = on);
    }

    /// Close every session (a listening outstation keeps listening, one
    /// that dials out dials again).
    pub fn drop_sessions(&self) {
        self.kick.send_modify(|g| *g += 1);
    }

    /// Stop: close the listener and every session.
    pub fn stop(&self) {
        self.task.abort();
    }
}

fn new_outstation(cfg: &Config) -> (Arc<Mutex<State>>, Arc<Notify>, watch::Sender<u64>) {
    let (kick, _) = watch::channel(0);
    (
        Arc::new(Mutex::new(State::new(cfg))),
        Arc::new(Notify::new()),
        kick,
    )
}

/// An outstation that listens on `addr` (`127.0.0.1:0` for a free port).
pub async fn listen(addr: &str, cfg: Config) -> std::io::Result<Outstation> {
    listen_with(addr, cfg, None).await
}

/// [`listen`] over TLS: masters connect with TLS by `tls` (which may ask
/// for their certificate). A handshake that fails closes that socket only.
pub async fn listen_tls(
    addr: &str,
    cfg: Config,
    tls: Arc<rustls::ServerConfig>,
) -> std::io::Result<Outstation> {
    listen_with(addr, cfg, Some(tokio_rustls::TlsAcceptor::from(tls))).await
}

async fn listen_with(
    addr: &str,
    cfg: Config,
    tls: Option<tokio_rustls::TlsAcceptor>,
) -> std::io::Result<Outstation> {
    let listener = TcpListener::bind(addr).await?;
    let local = listener.local_addr()?;
    let (state, changed, kick) = new_outstation(&cfg);
    let (s, c, k) = (state.clone(), changed.clone(), kick.subscribe());
    let task = tokio::spawn(async move {
        let mut sessions = JoinSet::new();
        loop {
            tokio::select! {
                r = listener.accept() => match r {
                    Ok((stream, _)) => {
                        let (s, c, k, tls) = (s.clone(), c.clone(), k.clone(), tls.clone());
                        sessions.spawn(async move {
                            let io: Box<dyn Io> = match tls {
                                None => Box::new(stream),
                                Some(tls) => match tls.accept(stream).await {
                                    Ok(t) => Box::new(t),
                                    Err(e) => {
                                        debug!("sim TLS: {e}");
                                        return;
                                    }
                                },
                            };
                            serve(io, s, c, k).await;
                        });
                    }
                    Err(e) => {
                        debug!("sim accept: {e}");
                        tokio::time::sleep(Duration::from_millis(100)).await;
                    }
                },
                Some(_) = sessions.join_next(), if !sessions.is_empty() => {}
            }
        }
    });
    Ok(Outstation {
        state,
        changed,
        kick,
        addr: Some(local),
        task,
    })
}

/// An outstation that dials out to a master's listener at `to`, again
/// whenever its session ends.
pub fn dial(to: SocketAddr, cfg: Config) -> Outstation {
    dial_with(to, cfg, None)
}

/// [`dial`] over TLS: `tls` (with the outstation's certificate, when the
/// master asks for one), checking the master's certificate for `name`.
pub fn dial_tls(
    to: SocketAddr,
    cfg: Config,
    tls: Arc<rustls::ClientConfig>,
    name: rustls_pki_types::ServerName<'static>,
) -> Outstation {
    dial_with(to, cfg, Some((tokio_rustls::TlsConnector::from(tls), name)))
}

fn dial_with(
    to: SocketAddr,
    cfg: Config,
    tls: Option<(
        tokio_rustls::TlsConnector,
        rustls_pki_types::ServerName<'static>,
    )>,
) -> Outstation {
    let (state, changed, kick) = new_outstation(&cfg);
    let (s, c, k) = (state.clone(), changed.clone(), kick.subscribe());
    let task = tokio::spawn(async move {
        loop {
            if let Ok(Ok(stream)) =
                tokio::time::timeout(Duration::from_secs(2), TcpStream::connect(to)).await
            {
                let io: Option<Box<dyn Io>> = match &tls {
                    None => Some(Box::new(stream)),
                    Some((connector, name)) => {
                        match connector.connect(name.clone(), stream).await {
                            Ok(t) => Some(Box::new(t)),
                            Err(e) => {
                                debug!("sim TLS: {e}");
                                None
                            }
                        }
                    }
                };
                if let Some(io) = io {
                    serve(io, s.clone(), c.clone(), k.clone()).await;
                }
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    });
    Outstation {
        state,
        changed,
        kick,
        addr: None,
        task,
    }
}

/// One session with a master.
struct Session {
    stream: Box<dyn Io>,
    state: Arc<Mutex<State>>,
    tseq: u8,
    /// The sequence of our next unsolicited response.
    useq: u8,
    /// Events sent and not confirmed: (sequence, unsolicited, how many).
    sent: Option<(u8, bool, usize, tokio::time::Instant)>,
    /// The objects of the last SELECT.
    selected: Option<Vec<u8>>,
    /// SAv5 of this session, when it is on.
    sa: Option<crate::sav5::Outstation>,
}

async fn serve(
    stream: Box<dyn Io>,
    state: Arc<Mutex<State>>,
    changed: Arc<Notify>,
    mut kick: watch::Receiver<u64>,
) {
    kick.mark_unchanged();
    let sa = {
        let st = lock(&state);
        st.sav5
            .clone()
            .map(|cfg| crate::sav5::Outstation::new(cfg, st.sav5_stats.clone()))
    };
    let mut s = Session {
        stream,
        state,
        tseq: 0,
        useq: 0,
        sent: None,
        selected: None,
        sa,
    };
    let mut decoder = Decoder::default();
    let mut reasm = Reassembly::default();
    let mut buf = [0u8; 1024];
    // the null unsolicited response of a start
    if s.unsolicited(true).await.is_err() {
        return;
    }
    let mut tick = tokio::time::interval(Duration::from_millis(500));
    loop {
        let read = tokio::select! {
            r = s.stream.read(&mut buf) => r,
            () = changed.notified() => {
                if s.unsolicited(false).await.is_err() {
                    return;
                }
                continue;
            }
            _ = tick.tick() => {
                if s.unsolicited(false).await.is_err() {
                    return;
                }
                continue;
            }
            _ = kick.changed() => return,
        };
        let n = match read {
            Ok(0) | Err(_) => return,
            Ok(n) => n,
        };
        if let Some(bytes) = buf.get(..n) {
            decoder.push(bytes);
        }
        while let Some(f) = decoder.next_frame() {
            let Ok(frame) = f else { continue };
            if s.on_frame(frame, &mut reasm).await.is_err() {
                return;
            }
        }
    }
}

impl Session {
    fn lock(&self) -> MutexGuard<'_, State> {
        lock(&self.state)
    }

    async fn send_frame(&mut self, f: Frame) -> std::io::Result<()> {
        let bytes = f
            .encode()
            .map_err(|e| std::io::Error::other(e.to_string()))?;
        self.stream.write_all(&bytes).await
    }

    async fn send_apdu(&mut self, apdu: &[u8]) -> std::io::Result<()> {
        let (address, master) = {
            let st = self.lock();
            (st.address, st.master)
        };
        for seg in transport::segments(apdu, &mut self.tseq) {
            let c = Control::primary(false, Primary::UnconfirmedUserData);
            self.send_frame(Frame::new(c, master, address, seg)).await?;
        }
        Ok(())
    }

    /// An unsolicited response: the null one of a start, or the events
    /// waiting while unsolicited responses are enabled.
    async fn unsolicited(&mut self, null: bool) -> std::io::Result<()> {
        if let Some((_, true, _, at)) = self.sent {
            if at.elapsed() < Duration::from_secs(2) {
                return Ok(());
            }
            self.sent = None; // not confirmed: send again
        }
        let (objects, n, iin) = {
            let st = self.lock();
            if st.silent || (!null && (!st.unsolicited || st.events.is_empty())) {
                return Ok(());
            }
            let (objects, n) = if null { (Vec::new(), 0) } else { events(&st) };
            (objects, n, st.iin())
        };
        let seq = self.useq;
        self.useq = (seq + 1) & 0x0F;
        let c = app::Control {
            fir: true,
            fin: true,
            con: true,
            uns: true,
            seq,
        };
        if n > 0 {
            self.sent = Some((seq, true, n, tokio::time::Instant::now()));
        }
        self.send_apdu(&app::response(
            c,
            Function::UnsolicitedResponse,
            iin,
            &objects,
        ))
        .await
    }

    async fn on_frame(&mut self, f: Frame, reasm: &mut Reassembly) -> std::io::Result<()> {
        let (address, master, silent) = {
            let st = self.lock();
            (st.address, st.master, st.silent)
        };
        if f.dest != address || !f.control.dir || silent {
            return Ok(());
        }
        let Some(func) = f.control.primary_func() else {
            return Ok(());
        };
        let answer = match func {
            Primary::RequestLinkStatus => Some(Secondary::LinkStatus),
            Primary::ResetLinkStates | Primary::TestLinkStates | Primary::ConfirmedUserData => {
                Some(Secondary::Ack)
            }
            Primary::UnconfirmedUserData => None,
        };
        if let Some(a) = answer {
            self.send_frame(Frame::new(
                Control::secondary(false, a),
                master,
                address,
                Vec::new(),
            ))
            .await?;
        }
        if matches!(
            func,
            Primary::ConfirmedUserData | Primary::UnconfirmedUserData
        ) {
            if let Segment::Done(apdu) = reasm.push(&f.data) {
                self.on_request(&apdu).await?;
            }
        }
        Ok(())
    }

    async fn on_request(&mut self, apdu: &[u8]) -> std::io::Result<()> {
        let forwarded;
        let apdu = match self
            .sa
            .as_mut()
            .map(|sa| sa.on_request(apdu, tokio::time::Instant::now()))
        {
            None => apdu,
            Some(crate::sav5::Step::Forward(a)) => {
                forwarded = a;
                &forwarded[..]
            }
            Some(crate::sav5::Step::Reply(r)) => return self.send_apdu(&r).await,
            Some(crate::sav5::Step::Drop) => return Ok(()),
        };
        let Ok(req) = app::parse_request(apdu) else {
            return Ok(());
        };
        self.lock().requests += 1;
        let Ok(function) = req.function else {
            return self
                .respond(
                    req.control.seq,
                    Vec::new(),
                    IinBit::NoFuncCodeSupport.into(),
                    false,
                )
                .await;
        };
        if function == Function::Confirm {
            if let Some((seq, uns, n, _)) = self.sent {
                if seq == req.control.seq && uns == req.control.uns {
                    {
                        let mut st = self.lock();
                        for _ in 0..n {
                            st.events.pop_front();
                        }
                        st.overflow = false;
                    }
                    self.sent = None;
                    // more events than one response carried
                    return self.unsolicited(false).await;
                }
            }
            return Ok(());
        }
        let (objects, errors, with_events) = match function {
            Function::Read => self.read(req.objects),
            Function::Write => (Vec::new(), self.write(req.objects), 0),
            Function::Select | Function::Operate | Function::DirectOperate => {
                let (o, e) = self.command(function, req.objects);
                (o, e, 0)
            }
            Function::EnableUnsolicited | Function::DisableUnsolicited => {
                self.lock().unsolicited = function == Function::EnableUnsolicited;
                (Vec::new(), Iin::NONE, 0)
            }
            Function::ColdRestart | Function::WarmRestart => {
                let mut st = self.lock();
                st.restarts += 1;
                st.restart = true;
                (
                    vec![52, 2, Qualifier::Count8.code(), 1, 100, 0],
                    Iin::NONE,
                    0,
                )
            }
            Function::DelayMeasure => {
                (vec![52, 2, Qualifier::Count8.code(), 1, 0, 0], Iin::NONE, 0)
            }
            Function::RecordCurrentTime => (Vec::new(), Iin::NONE, 0),
            Function::ImmedFreeze
            | Function::ImmedFreezeNoAck
            | Function::FreezeClear
            | Function::FreezeClearNoAck => {
                let clear = matches!(function, Function::FreezeClear | Function::FreezeClearNoAck);
                let errors = self.freeze(req.objects, clear);
                if matches!(
                    function,
                    Function::ImmedFreezeNoAck | Function::FreezeClearNoAck
                ) {
                    return Ok(());
                }
                (Vec::new(), errors, 0)
            }
            Function::FreezeAtTime => (Vec::new(), self.freeze_at_time(req.objects), 0),
            _ => (Vec::new(), IinBit::NoFuncCodeSupport.into(), 0),
        };
        let mut seq = req.control.seq;
        if with_events > 0 {
            self.sent = Some((seq, false, with_events, tokio::time::Instant::now()));
        }
        if self.lock().wrong_seq {
            seq = (seq + 1) & 0x0F;
        }
        self.respond(seq, objects, errors, with_events > 0).await
    }

    async fn respond(
        &mut self,
        seq: u8,
        objects: Vec<u8>,
        errors: Iin,
        con: bool,
    ) -> std::io::Result<()> {
        let iin = self.lock().iin() | errors;
        let c = app::Control {
            fir: true,
            fin: true,
            con,
            uns: false,
            seq,
        };
        self.send_apdu(&app::response(c, Function::Response, iin, &objects))
            .await
    }

    /// The objects a READ asks for, the IIN2 bits of what it cannot give,
    /// and the events it holds.
    fn read(&mut self, req: &[u8]) -> (Vec<u8>, Iin, usize) {
        let st = self.lock();
        let mut out = Vec::new();
        let mut errors = Iin::NONE;
        let mut n_events = 0;
        let Some(headers) = headers(req) else {
            return (out, IinBit::ParameterError.into(), 0);
        };
        for (g, v, range) in headers {
            match (g, v) {
                (60, 1) => {
                    for ty in PointType::ALL {
                        static_objects(&st, ty, None, &mut out);
                    }
                }
                (60, 2) => {
                    let (o, n) = events(&st);
                    out.extend(o);
                    n_events = n;
                }
                (60, 3 | 4) => {}
                (0, 254) => attributes(&st, &mut out),
                (g, 0) => match PointType::ALL.iter().find(|t| t.static_group() == g) {
                    Some(ty) => static_objects(&st, *ty, range, &mut out),
                    None => errors.insert(IinBit::ObjectUnknown),
                },
                _ => errors.insert(IinBit::ObjectUnknown),
            }
        }
        (out, errors, n_events)
    }

    /// A freeze of the counters its headers name (g20 v0, every one or a
    /// range).
    fn freeze(&mut self, req: &[u8], clear: bool) -> Iin {
        let Some(headers) = headers(req) else {
            return IinBit::ParameterError.into();
        };
        let mut st = self.lock();
        let mut errors = Iin::NONE;
        for (g, v, range) in headers {
            match (g, v) {
                (20, 0) => st.freeze(range, clear),
                _ => errors.insert(IinBit::ObjectUnknown),
            }
        }
        errors
    }

    /// FREEZE_AT_TIME: the time and interval (g50 v2) are recorded.
    fn freeze_at_time(&mut self, req: &[u8]) -> Iin {
        let p = objects::parse(req);
        match p.items.first().map(|i| &i.data) {
            Some(Data::TimeInterval(at, interval)) => {
                self.lock().freeze_at = Some((*at, *interval));
                Iin::NONE
            }
            _ => IinBit::ParameterError.into(),
        }
    }

    /// WRITE of the time (g50 v1, v3) or of IIN1.7 (g80 v1).
    fn write(&mut self, req: &[u8]) -> Iin {
        let p = objects::parse(req);
        let mut st = self.lock();
        let mut errors = if p.error.is_some() {
            IinBit::ParameterError.into()
        } else {
            Iin::NONE
        };
        for i in p.items {
            match (i.group, i.data) {
                (80, Data::Bit(false)) if i.index == 7 => st.restart = false,
                (50, Data::Time(t)) => {
                    st.time_ms = Some(t);
                    st.need_time = false;
                }
                _ => errors.insert(IinBit::ObjectUnknown),
            }
        }
        errors
    }

    /// SELECT, OPERATE or DIRECT_OPERATE of CROBs and analog outputs: the
    /// echo with each command's status.
    fn command(&mut self, f: Function, req: &[u8]) -> (Vec<u8>, Iin) {
        let p = objects::parse(req);
        if p.error.is_some() {
            return (Vec::new(), IinBit::ParameterError.into());
        }
        let no_select = f == Function::Operate && self.selected.as_deref() != Some(req);
        if f == Function::Select {
            self.selected = Some(req.to_vec());
        } else {
            self.selected = None;
        }
        let mut st = self.lock();
        let mut out = Vec::new();
        for i in p.items {
            let Ok(index) = u16::try_from(i.index) else {
                continue;
            };
            let (ty, value) = match i.data {
                Data::Crob(c) => (PointType::BinaryOutput, Some(crob_state(&c))),
                Data::Analog { command, .. } => (PointType::AnalogOutput, Some(command.number())),
                _ => continue,
            };
            let exists = st.value(ty, index).is_some();
            let status = match (st.command_status, exists, value) {
                (Some(s), _, _) => CommandStatus::try_from(s),
                (None, false, _) | (None, _, None) => Ok(CommandStatus::NotSupported),
                (None, true, Some(_)) if no_select => Ok(CommandStatus::NoSelect),
                (None, true, Some(_)) => Ok(CommandStatus::Success),
            };
            if status == Ok(CommandStatus::Success) && f != Function::Select {
                if let Some(v) = value {
                    let flags = st
                        .points(ty)
                        .get(usize::from(index))
                        .map_or(Flags::ONLINE.bits(), |p| p.1);
                    st.set(ty, index, v, flags);
                    st.operated.push(match i.data {
                        Data::Crob(c) => format!("crob {index} {:#04x}", c.code()),
                        _ => format!("ao {index} {v}"),
                    });
                }
            }
            match i.data {
                Data::Crob(c) => out.extend(objects::crob(index, &Crob { status, ..c })),
                Data::Analog { command, .. } => {
                    out.extend(objects::analog_echo(index, command, status))
                }
                _ => {}
            }
        }
        (out, Iin::NONE)
    }
}

/// An object header without objects: group, variation and range (`None`:
/// every object).
type Header = (u8, u8, Option<(u16, u16)>);

/// The headers of a request without objects (a READ, a freeze); `None`
/// when one does not parse.
fn headers(req: &[u8]) -> Option<Vec<Header>> {
    let mut out = Vec::new();
    let mut rest = req;
    while let [g, v, q, tail @ ..] = rest {
        let (range, tail) = match (Qualifier::try_from(*q), tail) {
            (Ok(Qualifier::All), t) => (None, t),
            (Ok(Qualifier::Range8), [a, b, t @ ..]) => (Some((u16::from(*a), u16::from(*b))), t),
            (Ok(Qualifier::Range16), [a0, a1, b0, b1, t @ ..]) => (
                Some((
                    u16::from_le_bytes([*a0, *a1]),
                    u16::from_le_bytes([*b0, *b1]),
                )),
                t,
            ),
            _ => return None,
        };
        out.push((*g, *v, range));
        rest = tail;
    }
    rest.is_empty().then_some(out)
}

/// The state a CROB sets: on for LATCH_ON, PULSE_ON and CLOSE, off for the
/// rest.
fn crob_state(c: &Crob) -> f64 {
    let on = match c.tcc {
        Ok(TripClose::Close) => true,
        Ok(TripClose::Trip) => false,
        _ => matches!(c.op, Ok(OpType::LatchOn | OpType::PulseOn)),
    };
    if on {
        1.0
    } else {
        0.0
    }
}

/// The value octets of a point of `ty` after its flags.
fn value_octets(ty: PointType, value: f64, out: &mut Vec<u8>) {
    match ty {
        PointType::Counter | PointType::FrozenCounter => {
            let v = wyrm_core::value::whole(value.max(0.0))
                .ok()
                .and_then(|v| u32::try_from(v).ok())
                .unwrap_or(u32::MAX);
            out.extend_from_slice(&v.to_le_bytes());
        }
        PointType::AnalogInput | PointType::AnalogOutput => {
            out.extend_from_slice(&objects::single(value).unwrap_or(f32::NAN).to_le_bytes());
        }
        _ => {}
    }
}

/// The flags octet of a point, with the state bits of binary types.
fn flags_octet(ty: PointType, value: f64, flags: u8) -> u8 {
    match ty {
        PointType::BinaryInput | PointType::BinaryOutput => {
            (flags & 0x7F) | if value != 0.0 { 0x80 } else { 0 }
        }
        PointType::DoubleBitInput => {
            let state = wyrm_core::value::whole(value)
                .ok()
                .and_then(|v| u8::try_from(v & 0x03).ok())
                .unwrap_or(0);
            (flags & 0x3F) | (state << 6)
        }
        _ => flags,
    }
}

fn static_variation(ty: PointType) -> u8 {
    match ty {
        PointType::Counter | PointType::FrozenCounter => 1,
        PointType::AnalogInput => 5,
        PointType::AnalogOutput => 3,
        _ => 2,
    }
}

/// Static objects of `ty`, every index or `range`.
fn static_objects(st: &State, ty: PointType, range: Option<(u16, u16)>, out: &mut Vec<u8>) {
    let points = st.points(ty);
    let Some(last) = points
        .len()
        .checked_sub(1)
        .and_then(|l| u16::try_from(l).ok())
    else {
        return;
    };
    let (start, stop) = range.unwrap_or((0, last));
    let stop = stop.min(last);
    if start > stop {
        return;
    }
    out.extend(objects::range_header(
        ty.static_group(),
        static_variation(ty),
        start,
        stop,
    ));
    for (value, flags) in points
        .iter()
        .skip(usize::from(start))
        .take(usize::from(stop - start) + 1)
    {
        out.push(flags_octet(ty, *value, *flags));
        value_octets(ty, *value, out);
    }
}

/// The oldest events that fit in [`EVENT_OCTETS`], one object header each
/// (qualifier 0x28), and how many.
fn events(st: &State) -> (Vec<u8>, usize) {
    let mut out = Vec::new();
    let mut n = 0;
    for e in &st.events {
        let end = out.len();
        let (g, v, time) = match e.ty {
            PointType::BinaryInput => (2, 2, true),
            PointType::DoubleBitInput => (4, 2, true),
            PointType::BinaryOutput => (11, 2, true),
            PointType::Counter => (22, 5, true),
            PointType::FrozenCounter => (23, 5, true),
            PointType::AnalogInput => (32, 7, true),
            PointType::AnalogOutput => (42, 7, true),
        };
        out.extend_from_slice(&[g, v, Qualifier::Prefix16.code(), 1, 0]);
        out.extend_from_slice(&e.index.to_le_bytes());
        out.push(flags_octet(e.ty, e.value, e.flags));
        value_octets(e.ty, e.value, &mut out);
        if time {
            out.extend_from_slice(&time_octets(e.time));
        }
        if out.len() > EVENT_OCTETS {
            out.truncate(end);
            break;
        }
        n += 1;
    }
    (out, n)
}

/// Device attributes: v250 the product name, v252 the manufacturer, v240
/// the largest fragment it sends.
fn attributes(st: &State, out: &mut Vec<u8>) {
    let text = |out: &mut Vec<u8>, v: u8, s: &str| {
        let b = s.as_bytes();
        let len = u8::try_from(b.len()).unwrap_or(u8::MAX);
        out.extend_from_slice(&[0, v, Qualifier::Range8.code(), 0, 0, 1, len]);
        if let Some(b) = b.get(..usize::from(len)) {
            out.extend_from_slice(b);
        }
    };
    text(out, 250, &st.name);
    text(out, 252, "WYRM");
    out.extend_from_slice(&[0, 240, Qualifier::Range8.code(), 0, 0, 2, 2, 0x00, 0x08]);
}
