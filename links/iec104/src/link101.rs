//! The controlling station of IEC 60870-5-101 (ADR 0064 amendment
//! 2026-12-16): the ASDUs of IEC 104 ([`crate::channel::Requests`]) over
//! the FT1.2 link layer of IEC 60870-5-2 ([`crate::ft12`]) on a serial
//! line (or a TCP terminal server).
//!
//! * **Unbalanced** (the usual multi-drop line): this side is the only
//!   primary station. Each station's link is first asked for its status
//!   and reset (FCB starts at 1 after the reset); then it is polled for
//!   class 2 data every `poll`, and for class 1 data at once while it
//!   sets ACD. A request goes out as user data (SEND/CONFIRM, function
//!   3) and its confirmations come back in the polls; while a request
//!   waits, its station is polled without a pause.
//! * **Balanced** (point to point): both sides are primary. This side
//!   resets the station's link, sends requests as user data and a test
//!   function after `poll` without a frame; the station's own primary
//!   frames (its user data, reset, status and test) are answered at once,
//!   a repeated frame (same FCB) acknowledged and not taken twice. DIR is
//!   1 on every frame this side sends.
//! * Every frame that expects an answer waits `link_timeout` and is sent
//!   again with the same FCB up to `retries` times; a station that never
//!   answers has its link marked down (its points fail with the reason,
//!   `link_down`), is reset again at its next poll and, once it answers,
//!   interrogated again. A request whose caller stopped waiting is not
//!   sent, and not repeated. A frame with a wrong checksum is skipped, never
//!   the end of the line; only an I/O error ends it.

use crate::asdu::Sizes;
use crate::channel::{Chan, ChanError, Cmd, End, Io, Requests, Shared};
use crate::ft12::{self, primary, secondary, Ctrl, Decoder, Frame};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt, ReadHalf, WriteHalf};
use tokio::sync::mpsc;
use tokio::time::Instant;
use tracing::{debug, trace};
use wyrm_link_sdk::driver::Outcome;

/// The pause between polls of a station while a request waits for it.
const BUSY_POLL: Duration = Duration::from_millis(20);

/// The link transmission procedure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Unbalanced,
    Balanced,
}

/// Settings of a line.
#[derive(Debug, Clone, Copy)]
pub struct Cfg {
    pub mode: Mode,
    /// Octets of the link address: 0 (balanced only), 1 or 2.
    pub addr_size: u8,
    pub sizes: Sizes,
    pub originator: u8,
    /// How long a frame waits for its answer.
    pub link_timeout: Duration,
    /// Repeats of a frame not answered.
    pub retries: u8,
    /// Unbalanced: class 2 polls of each station this often; balanced: a
    /// test function after this long without a frame.
    pub poll: Duration,
    /// Bound on each confirmation of a request, as for IEC 104.
    pub timeout: Duration,
}

/// What this side keeps of one station's link.
#[derive(Debug)]
struct Link {
    /// Status asked and reset done.
    reset: bool,
    /// The FCB of the next frame with FCV.
    fcb: bool,
    /// The station has class 1 data (ACD).
    acd: bool,
    next: Instant,
    /// It answered nothing: why.
    down: Option<String>,
}

impl Link {
    fn new() -> Link {
        Link {
            reset: false,
            fcb: true,
            acd: false,
            next: Instant::now(),
            down: None,
        }
    }
}

/// The task of a line on `io`, for the caller to spawn: it takes
/// requests at once (no STARTDT in IEC 101).
pub fn start(
    io: Box<dyn Io>,
    cfg: Cfg,
    shared: Arc<Shared>,
) -> (Chan, impl std::future::Future<Output = ()> + Send + 'static) {
    let (chan, rx) = Chan::pair(cfg.timeout);
    let (rd, wr) = tokio::io::split(io);
    let task = Task {
        rd,
        wr,
        cfg,
        req: Requests::new(shared.clone(), cfg.timeout, cfg.originator),
        shared,
        decoder: Decoder::new(cfg.addr_size),
        links: BTreeMap::new(),
        rx_fcb: BTreeMap::new(),
        heard_at: Instant::now(),
    };
    (chan, task.run(rx))
}

struct Task {
    rd: ReadHalf<Box<dyn Io>>,
    wr: WriteHalf<Box<dyn Io>>,
    cfg: Cfg,
    req: Requests,
    shared: Arc<Shared>,
    decoder: Decoder,
    links: BTreeMap<u16, Link>,
    /// Balanced: the FCB of the last frame with FCV the station sent, per
    /// link address (`None` after its reset).
    rx_fcb: BTreeMap<u16, Option<bool>>,
    /// When the last frame came (balanced: the test function's idle).
    heard_at: Instant,
}

/// The answer of a frame, or why there was none.
type Answer = Result<Frame, String>;

impl Task {
    async fn run(mut self, mut rx: mpsc::Receiver<Cmd>) {
        let why = loop {
            if let Err(why) = self.step(&mut rx).await {
                break why;
            }
        };
        debug!("line ends: {why}");
        self.req.end(why);
    }

    fn balanced(&self) -> bool {
        self.cfg.mode == Mode::Balanced
    }

    /// The link address of station `ca` (its own when the driver gave
    /// none).
    fn link_of(&self, ca: u16) -> u16 {
        self.shared.lock().links.get(&ca).copied().unwrap_or(ca)
    }

    /// Every link address the driver asked for has its state.
    fn sync_links(&mut self) {
        let wanted: Vec<u16> = self.shared.lock().links.values().copied().collect();
        for l in wanted {
            self.links.entry(l).or_insert_with(Link::new);
        }
    }

    /// One turn: a request, a due poll, or a wait for either.
    async fn step(&mut self, rx: &mut mpsc::Receiver<Cmd>) -> Result<(), End> {
        self.req.expire(Instant::now());
        self.sync_links();
        if self.req.idle() {
            match rx.try_recv() {
                Ok(cmd) => return self.send(cmd).await,
                Err(mpsc::error::TryRecvError::Empty) => {}
                Err(mpsc::error::TryRecvError::Disconnected) => return Err(End::Released),
            }
        }
        let now = Instant::now();
        let due = self
            .links
            .iter()
            .find(|(_, l)| l.next <= now)
            .map(|(addr, _)| *addr);
        if let Some(addr) = due {
            return self.service(addr).await;
        }
        let wake = self
            .links
            .values()
            .map(|l| l.next)
            .chain(self.req.deadline())
            .min();
        let mut buf = [0u8; 512];
        tokio::select! {
            r = self.rd.read(&mut buf) => {
                let n = r.map_err(|e| End::Read(e.kind()))?;
                if n == 0 {
                    return Err(End::FarSide);
                }
                self.decoder.feed(buf.get(..n).unwrap_or_default());
                while let Some(f) = self.decoder.next_frame() {
                    match f {
                        Ok(f) => self.unasked(f).await?,
                        Err(e) => debug!("frame skipped: {e}"),
                    }
                }
            }
            cmd = rx.recv(), if self.req.idle() => match cmd {
                Some(cmd) => self.send(cmd).await?,
                None => return Err(End::Released),
            },
            () = sleep_until(wake) => {}
        }
        Ok(())
    }

    /// A frame that came while this side asked nothing.
    async fn unasked(&mut self, f: Frame) -> Result<(), End> {
        self.heard_at = Instant::now();
        match f.ctrl() {
            Some(c) if c.prm && self.balanced() => self.primary_frame(f).await,
            _ => {
                trace!("frame not asked for: skipped");
                Ok(())
            }
        }
    }

    async fn write(&mut self, bytes: &[u8]) -> Result<(), End> {
        match tokio::time::timeout(self.cfg.timeout, self.wr.write_all(bytes)).await {
            Ok(Ok(())) => Ok(()),
            Ok(Err(e)) => Err(End::Write(e.kind())),
            Err(_elapsed) => Err(End::WriteTimeout),
        }
    }

    /// Answer a balanced station's primary frame (as its secondary).
    async fn primary_frame(&mut self, f: Frame) -> Result<(), End> {
        let (c, addr, data) = match f {
            Frame::Fixed { c, addr } => (c, addr, None),
            Frame::Variable { c, addr, asdu } => (c, addr, Some(asdu)),
            Frame::Ack => return Ok(()),
        };
        let repeated = c.fcv_dfc && self.rx_fcb.get(&addr).copied().flatten() == Some(c.fcb_acd);
        if c.fcv_dfc && !repeated {
            self.rx_fcb.insert(addr, Some(c.fcb_acd));
        }
        let reply = match c.func {
            primary::RESET_LINK => {
                self.rx_fcb.insert(addr, None);
                Some(secondary::ACK)
            }
            primary::LINK_STATUS => Some(secondary::STATUS),
            primary::TEST => Some(secondary::ACK),
            primary::USER_DATA | primary::USER_DATA_NO_REPLY => {
                match data {
                    Some(d) if !repeated => self.req.on_octets(&d, self.cfg.sizes),
                    Some(_) => debug!("repeated frame: acknowledged, not taken again"),
                    None => {}
                }
                (c.func == primary::USER_DATA).then_some(secondary::ACK)
            }
            _ => Some(secondary::NOT_IMPLEMENTED),
        };
        let Some(func) = reply else {
            return Ok(());
        };
        let frame = Frame::Fixed {
            c: Ctrl::secondary(func, false, true),
            addr,
        };
        match frame.encode(self.cfg.addr_size) {
            Ok(bytes) => self.write(&bytes).await,
            Err(e) => {
                debug!("answer not sent: {e}");
                Ok(())
            }
        }
    }

    /// The secondary frame that answers this side's frame to `addr`, by
    /// `deadline`; the station's own primary frames on the way are
    /// answered (balanced) or skipped. `None`: nothing in time.
    async fn answer(&mut self, addr: u16, deadline: Instant) -> Result<Option<Frame>, End> {
        let mut buf = [0u8; 512];
        let mut again = false;
        loop {
            while let Some(f) = self.decoder.next_frame() {
                let f = match f {
                    Ok(f) => f,
                    Err(e) => {
                        debug!("frame skipped: {e}");
                        continue;
                    }
                };
                self.heard_at = Instant::now();
                match f.ctrl() {
                    None => return Ok(Some(f)),
                    Some(c) if c.prm => {
                        if self.balanced() {
                            self.primary_frame(f).await?;
                        }
                    }
                    Some(_) if self.balanced() || f.addr() == Some(addr) => return Ok(Some(f)),
                    Some(_) => trace!("answer of another link address: skipped"),
                }
            }
            // `timeout_at` does not look at its timer while reads are ready
            if again && Instant::now() >= deadline {
                return Ok(None);
            }
            again = true;
            let read = tokio::time::timeout_at(deadline, self.rd.read(&mut buf)).await;
            let Ok(r) = read else {
                return Ok(None);
            };
            let n = r.map_err(|e| End::Read(e.kind()))?;
            if n == 0 {
                return Err(End::FarSide);
            }
            self.decoder.feed(buf.get(..n).unwrap_or_default());
        }
    }

    /// Send a frame to `addr` and wait for its answer, again up to
    /// `retries` times with the same FCB; FCB turns after an answer.
    async fn exchange(
        &mut self,
        addr: u16,
        func: u8,
        fcv: bool,
        data: Option<Vec<u8>>,
    ) -> Result<Answer, End> {
        let fcb = fcv && self.links.get(&addr).is_none_or(|l| l.fcb);
        let c = Ctrl::primary(func, fcb, fcv, self.balanced());
        let frame = match data {
            Some(asdu) => Frame::Variable { c, addr, asdu },
            None => Frame::Fixed { c, addr },
        };
        let bytes = match frame.encode(self.cfg.addr_size) {
            Ok(b) => b,
            Err(e) => return Ok(Err(e.to_string())),
        };
        let request = matches!(frame, Frame::Variable { .. });
        for attempt in 0..=self.cfg.retries {
            if attempt > 0 {
                if request && self.req.given_up() {
                    return Ok(Err(format!(
                        "link address {addr}: no answer to a request, not repeated: its caller \
                         stopped waiting"
                    )));
                }
                trace!(addr, attempt, "frame sent again");
            }
            self.write(&bytes).await?;
            let deadline = Instant::now() + self.cfg.link_timeout;
            if let Some(f) = self.answer(addr, deadline).await? {
                if fcv {
                    if let Some(l) = self.links.get_mut(&addr) {
                        l.fcb = !l.fcb;
                    }
                }
                return Ok(Ok(f));
            }
        }
        self.shared.lock().record(Outcome::Timeout);
        Ok(Err(format!(
            "link address {addr}: no answer to {} frames",
            u32::from(self.cfg.retries) + 1
        )))
    }

    /// Ask the link's status and reset it.
    async fn reset(&mut self, addr: u16) -> Result<Result<(), String>, End> {
        if let Err(why) = self
            .exchange(addr, primary::LINK_STATUS, false, None)
            .await?
        {
            return Ok(Err(why));
        }
        match self
            .exchange(addr, primary::RESET_LINK, false, None)
            .await?
        {
            Ok(f) if refused(&f) => Ok(Err(format!("link address {addr}: reset refused"))),
            Ok(_) => {
                if let Some(l) = self.links.get_mut(&addr) {
                    l.reset = true;
                    l.fcb = true;
                    l.acd = false;
                }
                self.up(addr);
                Ok(Ok(()))
            }
            Err(why) => Ok(Err(why)),
        }
    }

    /// The stations of link `addr` answer again: interrogated anew.
    fn up(&mut self, addr: u16) {
        let was = self.links.get_mut(&addr).and_then(|l| l.down.take());
        if was.is_none() {
            return;
        }
        debug!(addr, "link answers again");
        let mut st = self.shared.lock();
        let cas: Vec<u16> = st
            .links
            .iter()
            .filter(|(_, l)| **l == addr)
            .map(|(ca, _)| *ca)
            .collect();
        for ca in cas {
            let s = st.station(ca);
            s.link_down = None;
            s.restarted = true;
        }
    }

    /// Link `addr` does not answer: its stations' points fail, the request
    /// for one of them fails, and the link is reset at its next poll.
    fn down(&mut self, addr: u16, why: String) {
        debug!(addr, "link down: {why}");
        if let Some(l) = self.links.get_mut(&addr) {
            l.reset = false;
            l.acd = false;
            l.down = Some(why.clone());
            l.next = Instant::now() + self.cfg.poll;
        }
        let pending = self.req.pending_ca();
        let mut st = self.shared.lock();
        let cas: Vec<u16> = st
            .links
            .iter()
            .filter(|(_, l)| **l == addr)
            .map(|(ca, _)| *ca)
            .collect();
        for ca in &cas {
            st.station(*ca).link_down = Some(why.clone());
        }
        drop(st);
        if let Some(ca) = pending.filter(|ca| cas.contains(ca) || *ca == addr) {
            self.req.fail(ChanError::Link { ca, why });
        }
    }

    /// Send a request as user data to its station's link.
    async fn send(&mut self, cmd: Cmd) -> Result<(), End> {
        if cmd.abandoned() {
            debug!("{cmd:?} not sent: its caller stopped waiting");
            return Ok(());
        }
        let ca = cmd.asdu.ca;
        let addr = self.link_of(ca);
        self.links.entry(addr).or_insert_with(Link::new);
        let asdu = self.req.open(cmd);
        let octets = match asdu.encode_sized(self.cfg.sizes) {
            Ok(o) if o.len() <= ft12::max_user_data(self.cfg.addr_size) => o,
            Ok(o) => {
                let why = format!("an ASDU of {} octets does not fit in a frame", o.len());
                self.req.fail(ChanError::Link { ca, why });
                return Ok(());
            }
            Err(e) => {
                self.req.fail(ChanError::Link {
                    ca,
                    why: e.to_string(),
                });
                return Ok(());
            }
        };
        trace!("send {} to {ca}", asdu.ty.name());
        if self.links.get(&addr).is_some_and(|l| !l.reset) {
            if let Err(why) = self.reset(addr).await? {
                self.down(addr, why);
                return Ok(());
            }
            if self.req.given_up() {
                // the reset took longer than its caller waited
                let why = format!("link address {addr}: not sent in time");
                self.req.fail(ChanError::Link { ca, why });
                return Ok(());
            }
        }
        match self
            .exchange(addr, primary::USER_DATA, true, Some(octets))
            .await?
        {
            Ok(f) if refused(&f) => {
                let why = format!("link address {addr}: user data refused (busy)");
                self.req.fail(ChanError::Link { ca, why });
            }
            Ok(f) => {
                if let Some(l) = self.links.get_mut(&addr) {
                    l.acd = acd(&f);
                    l.next = Instant::now();
                }
            }
            Err(why) => self.down(addr, why),
        }
        Ok(())
    }

    /// A due turn of link `addr`: its reset, a class 1 or 2 poll
    /// (unbalanced) or a test (balanced, after `poll` of silence).
    async fn service(&mut self, addr: u16) -> Result<(), End> {
        if self.links.get(&addr).is_some_and(|l| !l.reset) {
            if let Err(why) = self.reset(addr).await? {
                self.down(addr, why);
                return Ok(());
            }
        }
        let poll = self.cfg.poll;
        if self.balanced() {
            let idle = self.heard_at.elapsed() >= poll;
            if idle {
                match self.exchange(addr, primary::TEST, true, None).await? {
                    Ok(_) => self.up(addr),
                    Err(why) => {
                        self.down(addr, why);
                        return Ok(());
                    }
                }
            }
            if let Some(l) = self.links.get_mut(&addr) {
                l.next = Instant::now() + poll;
            }
            return Ok(());
        }
        let class = if self.links.get(&addr).is_some_and(|l| l.acd) {
            primary::CLASS_1
        } else {
            primary::CLASS_2
        };
        match self.exchange(addr, class, true, None).await? {
            Ok(f) if refused(&f) => {
                self.down(addr, format!("link address {addr}: the link does not work"));
            }
            Ok(f) => {
                self.up(addr);
                let more = acd(&f);
                if let Frame::Variable { c, asdu, .. } = &f {
                    if c.func == secondary::USER_DATA {
                        self.req.on_octets(asdu, self.cfg.sizes);
                    }
                }
                let busy = self.req.pending_ca().map(|ca| self.link_of(ca)) == Some(addr);
                if let Some(l) = self.links.get_mut(&addr) {
                    l.acd = more;
                    // class 1 data waits: at once; a request waits for its
                    // confirmations: soon
                    l.next = Instant::now()
                        + match (more, busy) {
                            (true, _) => Duration::ZERO,
                            (false, true) => BUSY_POLL.min(poll),
                            (false, false) => poll,
                        };
                }
            }
            Err(why) => self.down(addr, why),
        }
        Ok(())
    }
}

/// ACD of an unbalanced answer (the single character has none).
fn acd(f: &Frame) -> bool {
    f.ctrl().is_some_and(|c| !c.prm && c.fcb_acd)
}

/// A NACK, or a link that does not work.
fn refused(f: &Frame) -> bool {
    f.ctrl().is_some_and(|c| {
        matches!(
            c.func,
            secondary::NACK | secondary::NOT_FUNCTIONING | secondary::NOT_IMPLEMENTED
        )
    })
}

async fn sleep_until(at: Option<Instant>) {
    match at {
        Some(at) => tokio::time::sleep_until(at).await,
        None => std::future::pending().await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::asdu::{Asdu, Cause, Cot, Element, TypeId};
    use crate::channel::{object, Keep, Want};

    const ADDR: u16 = 5;
    const SIZES: Sizes = Sizes {
        cot: 1,
        ca: 1,
        ioa: 2,
    };

    fn command(on: bool) -> Asdu {
        Asdu::single(
            TypeId::CScNa1,
            Cot::new(Cause::Activation, 0),
            ADDR,
            object(
                200,
                Element::SingleCmd {
                    on,
                    qu: 0,
                    select: false,
                },
            ),
        )
    }

    /// A line to a secondary station that confirms every frame but user
    /// data when `deaf`, has no data, and tells the user data it got.
    fn line(
        timeout: Duration,
        deaf: bool,
    ) -> (
        Chan,
        mpsc::UnboundedReceiver<Asdu>,
        tokio::task::JoinSet<()>,
    ) {
        let (ours, mut far) = tokio::io::duplex(4096);
        let cfg = Cfg {
            mode: Mode::Unbalanced,
            addr_size: 1,
            sizes: SIZES,
            originator: 0,
            link_timeout: Duration::from_millis(60),
            retries: 10,
            poll: Duration::from_millis(50),
            timeout,
        };
        let (chan, task) = start(Box::new(ours), cfg, Arc::new(Shared::default()));
        let mut tasks = tokio::task::JoinSet::new();
        tasks.spawn(task);
        let (seen_tx, seen) = mpsc::unbounded_channel();
        tasks.spawn(async move {
            let mut d = Decoder::new(1);
            let mut buf = [0u8; 512];
            loop {
                let n = far.read(&mut buf).await.unwrap();
                if n == 0 {
                    return;
                }
                d.feed(&buf[..n]);
                while let Some(f) = d.next_frame() {
                    let f = f.unwrap();
                    if let Frame::Variable { asdu, .. } = &f {
                        seen_tx
                            .send(Asdu::decode_with(asdu, SIZES).unwrap())
                            .unwrap();
                        if deaf {
                            continue;
                        }
                    }
                    let func = match f.ctrl().unwrap().func {
                        primary::LINK_STATUS => secondary::STATUS,
                        primary::CLASS_1 | primary::CLASS_2 => secondary::NO_DATA,
                        _ => secondary::ACK,
                    };
                    let c = Ctrl::secondary(func, false, false);
                    let a = Frame::Fixed { c, addr: ADDR }.encode(1).unwrap();
                    far.write_all(&a).await.unwrap();
                }
            }
        });
        (chan, seen, tasks)
    }

    #[tokio::test]
    async fn a_request_given_up_in_the_queue_is_not_sent() {
        let ms = Duration::from_millis;
        let (chan, mut seen, _tasks) = line(ms(400), false);
        let gi = Asdu::single(
            TypeId::CIcNa1,
            Cot::new(Cause::Activation, 0),
            ADDR,
            object(0, Element::Interrogation { qoi: 20 }),
        );
        let busy = tokio::spawn({
            let chan = chan.clone();
            async move { chan.request(gi, Want::ConTerm, Keep::Nothing).await }
        });
        assert_eq!(seen.recv().await.unwrap().ty, TypeId::CIcNa1);
        let r = chan.request(command(true), Want::Con, Keep::Nothing);
        assert!(tokio::time::timeout(ms(100), r).await.is_err());
        assert!(busy.await.unwrap().is_err(), "no confirmation");
        let r = chan.request(command(false), Want::Con, Keep::Nothing);
        assert!(r.await.is_err());
        let next = seen.recv().await.unwrap();
        assert_eq!(next.objects, command(false).objects);
        assert!(seen.try_recv().is_err());
    }

    /// A station that sends frames of another link address without end: the request fails as with
    /// a silent station, the stations of the link are told, and the line goes on.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_request_ends_while_the_station_keeps_sending() {
        let (ours, far) = tokio::io::duplex(256 * 1024);
        let cfg = Cfg {
            mode: Mode::Unbalanced,
            addr_size: 1,
            sizes: SIZES,
            originator: 0,
            link_timeout: Duration::from_millis(60),
            retries: 1,
            poll: Duration::from_millis(50),
            timeout: Duration::from_secs(5),
        };
        let shared = Arc::new(Shared::default());
        shared.lock().links.insert(ADDR, ADDR);
        let (chan, task) = start(Box::new(ours), cfg, shared.clone());
        let mut tasks = tokio::task::JoinSet::new();
        tasks.spawn(task);
        let other = Frame::Fixed {
            c: Ctrl::secondary(secondary::ACK, false, false),
            addr: ADDR + 1,
        };
        let many = other.encode(1).unwrap().repeat(1000);
        let (mut rd, mut wr) = tokio::io::split(far);
        tasks.spawn(async move { while wr.write_all(&many).await.is_ok() {} });
        // what the line sends is taken off it
        tasks.spawn(async move { while matches!(rd.read(&mut [0u8; 512]).await, Ok(1..)) {} });
        for _ in 0..2 {
            let r = chan.request(command(true), Want::Con, Keep::Nothing);
            // well before the bound of the caller itself (5 s)
            let r = tokio::time::timeout(Duration::from_secs(4), r).await;
            let r = r.expect("the request goes on");
            assert!(matches!(r, Err(ChanError::Link { ca: ADDR, .. })), "{r:?}");
            assert!(shared.lock().station(ADDR).link_down.is_some());
        }
    }

    #[tokio::test]
    async fn a_request_given_up_is_not_repeated() {
        let ms = Duration::from_millis;
        let (chan, mut seen, _tasks) = line(Duration::from_secs(5), true);
        let r = chan.request(command(true), Want::Con, Keep::Nothing);
        assert!(tokio::time::timeout(ms(150), r).await.is_err());
        // far longer than the repeats would take
        tokio::time::sleep(ms(900)).await;
        let mut sent = 0;
        while seen.try_recv().is_ok() {
            sent += 1;
        }
        assert!((1..=5).contains(&sent), "sent {sent} times");
    }
}
