//! Minimal Modbus TCP device simulator (feature `sim`): 1000 coils, discrete
//! inputs, input and holding registers, all zero at start. Addresses outside
//! the tables answer `IllegalDataAddress`. Supports FC1–6, 15, 16, 17, 22
//! and 43/14 Read Device Identification (basic and regular objects; FC22
//! and FC43 can be switched off). Every unit id is served by the same
//! tables unless [`Tables::answer_units`] names the units that answer; the
//! ids seen are recorded. Faults for tests: a fixed latency on every reply,
//! one late reply, one exception and dropped (unanswered) requests, keyed by
//! unit and address. Stand-in for `diagslave` in tests.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::future::Future;
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::net::TcpListener;
use tokio_modbus::prelude::{
    ConformityLevel, DeviceIdObject, ReadCode, ReadDeviceIdentificationResponse,
};
use tokio_modbus::server::tcp::{accept_tcp_connection, Server};
use tokio_modbus::server::Service;
use tokio_modbus::{ExceptionCode, Request, Response, SlaveRequest};

pub const SIZE: usize = 1000;

#[derive(Debug)]
pub struct Tables {
    pub coils: Vec<bool>,
    pub discrete: Vec<bool>,
    pub input: Vec<u16>,
    pub holding: Vec<u16>,
    /// Requests served (all function codes).
    pub requests: u64,
    /// Answer FC22 (mask write) with `IllegalFunction`.
    pub no_fc22: bool,
    /// Unit ids of the requests served.
    pub units: BTreeSet<u8>,
    /// `(unit, function code, start address)` of the last [`LOG_MAX`]
    /// requests, in order (the start address is 0 for FC17).
    pub log: VecDeque<(u8, u8, u16)>,
    /// Requests served by function code.
    pub by_fc: BTreeMap<u8, u64>,
    /// Delay before every reply (a slow bus or device).
    pub latency: Duration,
    /// Answer the next request to `(unit, addr)` that much later (once).
    pub delay_once: Option<(u8, u16, Duration)>,
    /// Leave the next `n` requests to `(unit, addr)` unanswered.
    pub drop_next: Option<(u8, u16, u32)>,
    /// Answer the next request to `(unit, addr)` with this exception (once).
    pub except_once: Option<(u8, u16, ExceptionCode)>,
    /// Requests left unanswered so far.
    pub dropped: u64,
    /// TCP connections accepted.
    pub connections: u64,
    /// Units that answer (`None` = every unit); requests to others are
    /// left unanswered (counted in `dropped`).
    pub answer_units: Option<BTreeSet<u8>>,
    /// Answer FC43 with `IllegalFunction` (a device without identification).
    pub no_fc43: bool,
    /// FC43/14 objects by id: 0–2 basic (vendor name, product code,
    /// revision), 3–6 regular (vendor URL, product name, model name, user
    /// application name).
    pub device_id: BTreeMap<u8, String>,
    /// Objects per FC43 reply (0 = all); fewer sets `more follows`.
    pub id_per_reply: usize,
    /// Holding registers beyond the table (a SunSpec map at 40000): a
    /// request wholly inside is served from here.
    pub region: Option<Region>,
}

/// Holding registers from `base` on, beside the table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Region {
    pub base: u16,
    pub words: Vec<u16>,
}

impl Region {
    /// Set the registers from `addr` on; false when they are not all
    /// inside.
    pub fn set(&mut self, addr: u16, w: &[u16]) -> bool {
        let Some(span) = self.span(addr, w.len()) else {
            return false;
        };
        self.words[span].copy_from_slice(w);
        true
    }

    /// The words of `addr..addr + n`, when all are inside.
    fn span(&self, addr: u16, n: usize) -> Option<std::ops::Range<usize>> {
        let from = usize::from(addr.checked_sub(self.base)?);
        (from + n <= self.words.len()).then_some(from..from + n)
    }
}

/// Entries kept in [`Tables::log`] (a long-running simulator stays bounded).
pub const LOG_MAX: usize = 10_000;

impl Tables {
    /// Requests of function code `fc` served so far.
    pub fn count(&self, fc: u8) -> u64 {
        self.by_fc.get(&fc).copied().unwrap_or(0)
    }
}

impl Default for Tables {
    fn default() -> Self {
        Self {
            coils: vec![false; SIZE],
            discrete: vec![false; SIZE],
            input: vec![0; SIZE],
            holding: vec![0; SIZE],
            requests: 0,
            no_fc22: false,
            units: BTreeSet::new(),
            log: VecDeque::new(),
            by_fc: BTreeMap::new(),
            latency: Duration::ZERO,
            delay_once: None,
            drop_next: None,
            except_once: None,
            dropped: 0,
            connections: 0,
            answer_units: None,
            no_fc43: false,
            device_id: BTreeMap::from([
                (0, "WYRM".to_owned()),
                (1, "WYRM-SIM".to_owned()),
                (2, "1.0".to_owned()),
                (3, "https://wyrm.invalid".to_owned()),
                (4, "Modbus Simulator".to_owned()),
                (5, "SIM-1000".to_owned()),
            ]),
            id_per_reply: 0,
            region: None,
        }
    }
}

pub type Device = Arc<Mutex<Tables>>;

fn range<T: Clone>(t: &[T], addr: u16, n: u16) -> Result<Vec<T>, ExceptionCode> {
    let (a, n) = (addr as usize, n as usize);
    t.get(a..a + n)
        .map(<[T]>::to_vec)
        .ok_or(ExceptionCode::IllegalDataAddress)
}

fn slot<T>(t: &mut [T], addr: u16) -> Result<&mut T, ExceptionCode> {
    t.get_mut(addr as usize)
        .ok_or(ExceptionCode::IllegalDataAddress)
}

/// The region's words of a holding request, when wholly inside it.
fn region(t: &Tables, addr: u16, n: usize) -> Option<&[u16]> {
    let r = t.region.as_ref()?;
    r.words.get(r.span(addr, n)?)
}

fn region_mut(t: &mut Tables, addr: u16, n: usize) -> Option<&mut [u16]> {
    let r = t.region.as_mut()?;
    let span = r.span(addr, n)?;
    r.words.get_mut(span)
}

/// One holding register, in the region or the table.
fn holding_slot(t: &mut Tables, addr: u16) -> Result<&mut u16, ExceptionCode> {
    if region(t, addr, 1).is_some() {
        return region_mut(t, addr, 1)
            .and_then(|w| w.first_mut())
            .ok_or(ExceptionCode::IllegalDataAddress);
    }
    slot(&mut t.holding, addr)
}

struct Sim(Device);

/// The start address of a request (0 when it has none).
fn start_addr(r: &Request<'_>) -> u16 {
    match r {
        Request::ReadCoils(a, _)
        | Request::ReadDiscreteInputs(a, _)
        | Request::ReadInputRegisters(a, _)
        | Request::ReadHoldingRegisters(a, _)
        | Request::WriteSingleCoil(a, _)
        | Request::WriteSingleRegister(a, _)
        | Request::WriteMultipleRegisters(a, _)
        | Request::WriteMultipleCoils(a, _)
        | Request::MaskWriteRegister(a, _, _) => *a,
        _ => 0,
    }
}

type Answer = Result<Option<Response>, ExceptionCode>;

impl Service for Sim {
    type Request = SlaveRequest<'static>;
    type Response = Option<Response>;
    type Exception = ExceptionCode;
    type Future = Pin<Box<dyn Future<Output = Answer> + Send>>;

    fn call(&self, req: SlaveRequest<'static>) -> Self::Future {
        let mut t = self.0.lock().unwrap_or_else(|p| p.into_inner());
        let (unit, addr) = (req.slave, start_addr(&req.request));
        t.requests += 1;
        t.units.insert(unit);
        let fc = req.request.function_code().value();
        if t.log.len() == LOG_MAX {
            t.log.pop_front();
        }
        t.log.push_back((unit, fc, addr));
        *t.by_fc.entry(fc).or_default() += 1;
        if t.answer_units.as_ref().is_some_and(|u| !u.contains(&unit)) {
            t.dropped += 1;
            return Box::pin(std::future::ready(Ok(None)));
        }
        if let Some((u, a, n)) = t.drop_next {
            if (u, a) == (unit, addr) && n > 0 {
                t.drop_next = (n > 1).then_some((u, a, n - 1));
                t.dropped += 1;
                return Box::pin(std::future::ready(Ok(None)));
            }
        }
        let mut delay = t.latency;
        if let Some((u, a, d)) = t.delay_once {
            if (u, a) == (unit, addr) {
                t.delay_once = None;
                delay += d;
            }
        }
        let answer = match t.except_once {
            Some((u, a, e)) if (u, a) == (unit, addr) => {
                t.except_once = None;
                Err(e)
            }
            _ => Self::answer(&mut t, req.request).map(Some),
        };
        drop(t);
        Box::pin(async move {
            if !delay.is_zero() {
                tokio::time::sleep(delay).await;
            }
            answer
        })
    }
}

impl Sim {
    fn answer(t: &mut Tables, req: Request<'static>) -> Result<Response, ExceptionCode> {
        match req {
            Request::ReadCoils(a, n) => range(&t.coils, a, n).map(Response::ReadCoils),
            Request::ReadDiscreteInputs(a, n) => {
                range(&t.discrete, a, n).map(Response::ReadDiscreteInputs)
            }
            Request::ReadInputRegisters(a, n) => {
                range(&t.input, a, n).map(Response::ReadInputRegisters)
            }
            Request::ReadHoldingRegisters(a, n) => match region(t, a, n.into()) {
                Some(r) => Ok(Response::ReadHoldingRegisters(r.to_vec())),
                None => range(&t.holding, a, n).map(Response::ReadHoldingRegisters),
            },
            Request::WriteSingleCoil(a, v) => slot(&mut t.coils, a)
                .map(|c| *c = v)
                .map(|_| Response::WriteSingleCoil(a, v)),
            Request::WriteSingleRegister(a, v) => holding_slot(t, a)
                .map(|r| *r = v)
                .map(|_| Response::WriteSingleRegister(a, v)),
            Request::WriteMultipleRegisters(a, words) => {
                let end = a as usize + words.len();
                let dst = match region(t, a, words.len()) {
                    Some(_) => region_mut(t, a, words.len()),
                    None => t.holding.get_mut(a as usize..end),
                };
                match (dst, u16::try_from(words.len())) {
                    (Some(dst), Ok(n)) => {
                        dst.copy_from_slice(&words);
                        Ok(Response::WriteMultipleRegisters(a, n))
                    }
                    (None, _) => Err(ExceptionCode::IllegalDataAddress),
                    (Some(_), Err(std::num::TryFromIntError { .. })) => {
                        Err(ExceptionCode::IllegalDataValue)
                    }
                }
            }
            Request::WriteMultipleCoils(a, bits) => {
                let end = a as usize + bits.len();
                match (t.coils.get_mut(a as usize..end), u16::try_from(bits.len())) {
                    (Some(dst), Ok(n)) => {
                        dst.copy_from_slice(&bits);
                        Ok(Response::WriteMultipleCoils(a, n))
                    }
                    (None, _) => Err(ExceptionCode::IllegalDataAddress),
                    (Some(_), Err(std::num::TryFromIntError { .. })) => {
                        Err(ExceptionCode::IllegalDataValue)
                    }
                }
            }
            Request::MaskWriteRegister(a, and, or) => {
                if t.no_fc22 {
                    Err(ExceptionCode::IllegalFunction)
                } else {
                    holding_slot(t, a)
                        .map(|r| *r = (*r & and) | (or & !and))
                        .map(|_| Response::MaskWriteRegister(a, and, or))
                }
            }
            // FC17 Report Server ID: id 1, run indicator on.
            Request::Custom(0x11, _) => Ok(Response::Custom(0x11, vec![2, 1, 0xFF].into())),
            Request::ReadDeviceIdentification(code, start) if !t.no_fc43 => {
                Self::device_id(t, code, start)
            }
            _ => Err(ExceptionCode::IllegalFunction),
        }
    }

    /// FC43/14 stream access from object `start` within the category of
    /// `code` (basic 0–2, regular 3–6; extended has none), at most
    /// `id_per_reply` objects per reply; individual access: one object.
    fn device_id(t: &Tables, code: ReadCode, start: u8) -> Result<Response, ExceptionCode> {
        let ids = match code {
            ReadCode::Basic => 0..=2,
            ReadCode::Regular => 3..=6,
            ReadCode::Extended => 0x80..=0xFF,
            ReadCode::Specific => start..=start,
        };
        let mut objects: Vec<DeviceIdObject> = t
            .device_id
            .range(ids)
            .filter(|(id, _)| **id >= start)
            .map(|(id, v)| DeviceIdObject {
                id: *id,
                value: v.clone().into_bytes().into(),
            })
            .collect();
        if code == ReadCode::Specific && objects.is_empty() {
            return Err(ExceptionCode::IllegalDataAddress);
        }
        let more = t.id_per_reply > 0 && objects.len() > t.id_per_reply;
        let next = if more {
            objects.truncate(t.id_per_reply + 1);
            objects.pop().map_or(0, |o| o.id)
        } else {
            0
        };
        Ok(Response::ReadDeviceIdentification(
            ReadDeviceIdentificationResponse {
                read_code: code,
                conformity_level: ConformityLevel::RegularIdentification,
                more_follows: more,
                next_object_id: next,
                device_id_objects: objects,
            },
        ))
    }
}

/// Serve `device` on `listener` until the task is dropped or aborted.
pub async fn serve(listener: TcpListener, device: Device) -> std::io::Result<()> {
    let server = Server::new(listener);
    let on_connected = |stream, addr: SocketAddr| {
        let device = device.clone();
        device.lock().unwrap_or_else(|p| p.into_inner()).connections += 1;
        async move { accept_tcp_connection(stream, addr, move |_| Ok(Some(Sim(device.clone())))) }
    };
    server
        .serve(&on_connected, |e| tracing::debug!("sim connection: {e}"))
        .await
}

/// Serve `device` with RTU framing over TCP (what serial-to-Ethernet
/// gateways send) until the task is dropped or aborted.
pub async fn serve_rtu_over_tcp(listener: TcpListener, device: Device) -> std::io::Result<()> {
    use tokio_modbus::server::rtu_over_tcp;
    let server = rtu_over_tcp::Server::new(listener);
    let on_connected = |stream, addr: SocketAddr| {
        let device = device.clone();
        device.lock().unwrap_or_else(|p| p.into_inner()).connections += 1;
        async move {
            rtu_over_tcp::accept_tcp_connection(stream, addr, move |_| {
                Ok(Some(Sim(device.clone())))
            })
        }
    };
    server
        .serve(&on_connected, |e| {
            tracing::debug!("sim rtu connection: {e}")
        })
        .await
}

/// Like [`spawn`], with RTU framing over TCP.
pub async fn spawn_rtu_over_tcp(
    addr: &str,
) -> std::io::Result<(SocketAddr, Device, tokio::task::JoinHandle<()>)> {
    let listener = TcpListener::bind(addr).await?;
    let local = listener.local_addr()?;
    let device = Device::default();
    let d = device.clone();
    let task = tokio::spawn(async move {
        if let Err(e) = serve_rtu_over_tcp(listener, d).await {
            tracing::debug!("Modbus simulator (RTU over TCP): {e}");
        }
    });
    Ok((local, device, task))
}

/// Bind `addr` (use port 0 for a free port) and serve in a task.
pub async fn spawn(
    addr: &str,
) -> std::io::Result<(SocketAddr, Device, tokio::task::JoinHandle<()>)> {
    let listener = TcpListener::bind(addr).await?;
    let local = listener.local_addr()?;
    let device = Device::default();
    let d = device.clone();
    let task = tokio::spawn(async move {
        if let Err(e) = serve(listener, d).await {
            tracing::debug!("Modbus simulator: {e}");
        }
    });
    Ok((local, device, task))
}

/// How fast a serial line is: a request takes its time on it, and so does the answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pace {
    /// Characters of 10 bits (8N1) at this rate; 0: at once.
    pub baud: u32,
    /// The adapter hands over what came in this time (a USB adapter: 16 ms); zero: each character.
    pub every: Duration,
}

impl Pace {
    pub const NONE: Pace = Pace {
        baud: 0,
        every: Duration::ZERO,
    };

    /// The time of `n` characters.
    fn line(self, n: usize) -> Duration {
        match u64::from(self.baud) {
            0 => Duration::ZERO,
            baud => Duration::from_micros(n as u64 * 10_000_000 / baud),
        }
    }

    /// Send `bytes`, whose first character leaves the device at `begun`.
    async fn send<S: tokio::io::AsyncWrite + Unpin>(
        self,
        to: &mut S,
        bytes: &[u8],
        begun: tokio::time::Instant,
    ) -> std::io::Result<()> {
        use tokio::io::AsyncWriteExt as _;
        if self.baud == 0 {
            return to.write_all(bytes).await;
        }
        let mut sent = 0;
        while let Some(rest) = bytes.get(sent..).filter(|r| !r.is_empty()) {
            // so many characters come in one turn of the adapter
            let n = (1..rest.len())
                .find(|n| self.line(*n) >= self.every)
                .unwrap_or(rest.len());
            sent += n;
            tokio::time::sleep_until(begun + self.line(sent)).await;
            to.write_all(rest.get(..n).unwrap_or(rest)).await?;
        }
        Ok(())
    }
}

/// A running serial line (RTU) with one device behind it.
#[cfg(unix)]
pub struct SerialSim {
    path: String,
    device: Device,
    kick: Arc<tokio::sync::Notify>,
    // Held open: the line does not end when the master closes its side.
    _near: serialport::TTYPort,
}

#[cfg(unix)]
impl SerialSim {
    /// The device a master opens: a pseudo-terminal. On macOS it takes no baud rate but 0.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// The tables, to change them while the line runs.
    pub fn device(&self) -> &Device {
        &self.device
    }

    /// The adapter is pulled out.
    pub fn stop(&self) {
        self.kick.notify_one();
    }
}

#[cfg(unix)]
impl Drop for SerialSim {
    fn drop(&mut self) {
        self.stop();
    }
}

/// A serial line to a simulated device: what [`spawn_rtu_over_tcp`] serves, behind a
/// pseudo-terminal. With a `pace` the request and its answer take the time of their characters,
/// and the answer comes in the pieces that an adapter hands over.
#[cfg(unix)]
pub fn spawn_serial(pace: Pace) -> std::io::Result<SerialSim> {
    use serialport::SerialPort;
    let (far, near) = serialport::TTYPort::pair()?;
    let path = near
        .name()
        .ok_or_else(|| std::io::Error::other("the pseudo-terminal has no name"))?;
    let device = Device::default();
    let kick = Arc::new(tokio::sync::Notify::new());
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let (d, k) = (device.clone(), kick.clone());
    // a thread of its own: a native master waits in the system until the line has its bytes, and
    // may hold a worker meanwhile
    std::thread::Builder::new()
        .name("modbus-line".into())
        .spawn(move || {
            runtime.block_on(async move {
                if let Err(e) = line(far, pace, d, k).await {
                    tracing::debug!("modbus line: {e}");
                }
            });
        })?;
    Ok(SerialSim {
        path,
        device,
        kick,
        _near: near,
    })
}

/// Carry the bytes between the far end of the line and the device, until `kick`.
#[cfg(unix)]
async fn line(
    far: serialport::TTYPort,
    pace: Pace,
    device: Device,
    kick: Arc<tokio::sync::Notify>,
) -> std::io::Result<()> {
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    let mut far = tokio_serial::SerialStream::try_from(far).map_err(std::io::Error::other)?;
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let mut dev = tokio::net::TcpStream::connect(listener.local_addr()?).await?;
    tokio::spawn(async move {
        if let Err(e) = serve_rtu_over_tcp(listener, device).await {
            tracing::debug!("Modbus simulator (serial): {e}");
        }
    });
    let (mut request, mut answer) = ([0u8; 512], [0u8; 512]);
    let past = || std::io::Error::other("a read past its buffer");
    // when the request on the line began, and how long it is so far
    let mut asked: Option<(tokio::time::Instant, usize)> = None;
    loop {
        tokio::select! {
            r = far.read(&mut request) => {
                let n = r?;
                if n == 0 {
                    return Ok(());
                }
                let (began, len) = asked.unwrap_or((tokio::time::Instant::now(), 0));
                asked = Some((began, len + n));
                dev.write_all(request.get(..n).ok_or_else(past)?).await?;
            }
            r = dev.read(&mut answer) => {
                let n = r?;
                if n == 0 {
                    return Ok(());
                }
                // a pseudo-terminal has the request at once, a device after its last character
                let heard = asked.take().map_or_else(tokio::time::Instant::now, |(began, len)| {
                    began + pace.line(len)
                });
                let begun = heard.max(tokio::time::Instant::now());
                pace.send(&mut far, answer.get(..n).ok_or_else(past)?, begun)
                    .await?;
            }
            () = kick.notified() => return Ok(()),
        }
    }
}

/// A SunSpec map for the simulator's [`Region`]: `SunS`, models, the end
/// model.
#[derive(Debug, Clone)]
pub struct SunSpecMap {
    base: u16,
    words: Vec<u16>,
    missing: Vec<String>,
}

/// One model of a [`SunSpecMap`]: its registers from `ID` on, set by the
/// point ids the link gives them (`w`, `module_1_dca`).
#[derive(Debug, Clone)]
pub struct SunSpecModel {
    id: u16,
    words: Vec<u16>,
    /// Points set that the model does not have.
    missing: Vec<String>,
}

impl SunSpecModel {
    /// Model `id` with `len` registers after `ID` and `L`, all zero.
    pub fn new(id: u16, len: u16) -> Self {
        let mut words = vec![0; usize::from(len) + 2];
        words[0] = id;
        words[1] = len;
        Self {
            id,
            words,
            missing: Vec::new(),
        }
    }

    /// Set point `id` (its tree id without the model's prefix) to `w`. A
    /// point the model does not have is named by [`SunSpecMap::region`].
    #[must_use]
    pub fn set(mut self, id: &str, w: &[u16]) -> Self {
        let want = format!("x_{id}");
        let at = crate::sunspec::model(self.id).and_then(|m| {
            let laid = crate::sunspec::layout(m, "x", 0, &self.words);
            laid.points
                .iter()
                .find(|l| l.id == want)
                .map(|l| (usize::from(l.addr), usize::from(l.pt.size)))
        });
        match at {
            Some((from, size)) => {
                let n = w.len().min(size);
                self.words[from..from + n].copy_from_slice(&w[..n]);
            }
            None => self.missing.push(format!("{}.{id}", self.id)),
        }
        self
    }

    /// Set a string point.
    #[must_use]
    pub fn text(self, id: &str, s: &str) -> Self {
        let mut b = s.as_bytes().to_vec();
        if b.len() % 2 == 1 {
            b.push(0);
        }
        let w: Vec<u16> = b
            .chunks(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        self.set(id, &w)
    }
}

impl SunSpecMap {
    pub fn new(base: u16) -> Self {
        Self {
            base,
            words: crate::sunspec::MARKER.to_vec(),
            missing: Vec::new(),
        }
    }

    #[must_use]
    pub fn model(mut self, m: SunSpecModel) -> Self {
        self.words.extend_from_slice(&m.words);
        self.missing.extend(m.missing);
        self
    }

    /// The region, closed by the end model; the points set that their
    /// model does not have, as `<model>.<id>`, when there are any.
    pub fn region(mut self) -> Result<Region, Vec<String>> {
        if !self.missing.is_empty() {
            return Err(self.missing);
        }
        self.words.extend_from_slice(&[crate::sunspec::END, 0]);
        Ok(Region {
            base: self.base,
            words: self.words,
        })
    }
}

/// The register that holds the int16 `v`.
pub fn word(v: i16) -> u16 {
    u16::from_be_bytes(v.to_be_bytes())
}

/// A three-phase inverter at 40000: common (model 1), inverter (103,
/// scale factors), MPPT with two modules (160), battery (802), the end.
/// `Err` names a point set that its model lacks (a mistake here).
pub fn sunspec_inverter() -> Result<Region, Vec<String>> {
    let common = SunSpecModel::new(1, 66)
        .text("mn", "WYRM")
        .text("md", "SIM-INV-10K")
        .text("vr", "1.2.3")
        .text("sn", "SN0001");
    let inverter = SunSpecModel::new(103, 50)
        .set("a", &[421])
        .set("a_sf", &[word(-1)])
        .set("ph_vph_a", &[2301])
        .set("v_sf", &[word(-1)])
        .set("w", &[315])
        .set("w_sf", &[1])
        .set("hz", &[5001])
        .set("hz_sf", &[word(-2)])
        .set("wh", &[0, 12_345])
        .set("wh_sf", &[0])
        // not implemented: reactive power and its scale factor
        .set("v_ar", &[0x8000])
        .set("v_ar_sf", &[0x8000])
        .set("tmp_cab", &[452])
        .set("tmp_sf", &[word(-1)])
        .set("st", &[4]);
    let mppt = SunSpecModel::new(160, 8 + 2 * 20)
        .set("dca_sf", &[word(-2)])
        .set("dcv_sf", &[word(-1)])
        .set("dcw_sf", &[0])
        .set("dcwh_sf", &[0])
        .set("n", &[2])
        .text("module_1_id_str", "PV1")
        .set("module_1_dca", &[812])
        .set("module_1_dcv", &[3905])
        .set("module_1_dcw", &[3170])
        .text("module_2_id_str", "PV2")
        .set("module_2_dca", &[0xFFFF])
        .set("module_2_dcv", &[3880])
        .set("module_2_dcw", &[0]);
    let battery = SunSpecModel::new(802, 62)
        .set("ah_rtg", &[100])
        .set("w_cha_rte_max", &[5000])
        .set("w_dis_cha_rte_max", &[5000])
        .set("soc", &[875])
        .set("soc_sf", &[word(-1)])
        // not implemented: the state of health
        .set("soh", &[0xFFFF])
        .set("w_cha_dis_cha_max_sf", &[0]);
    SunSpecMap::new(40_000)
        .model(common)
        .model(inverter)
        .model(mppt)
        .model(battery)
        .region()
}
