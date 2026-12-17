//! One master's session with the outstation side (`tcp_server`,
//! [`crate::outstation`]): the link and transport layers, and the sending
//! of the application fragments the owner task builds.
//!
//! * Frames addressed to an outstation address the server serves and sent
//!   by the connection's master address are taken; others are counted and
//!   dropped. Link status, reset and test of link states and confirmed user
//!   data get their link-layer answer.
//! * A complete request (APDU) goes to the owner, which answers with the
//!   fragments to send. A CONFIRM is the session's own: it releases the
//!   next fragment of a multi-fragment response, and the events a confirmed
//!   fragment carried go back to the owner to be dropped.
//! * A new request cancels the rest of a response still waiting for a
//!   confirm (IEEE 1815 §4.5). An unsolicited response is sent again, with
//!   the same sequence number, every `timeout` until it is confirmed; each
//!   outstation address has its own.
//! * A write takes `timeout` at most. A master quiet for `keep_alive` is
//!   asked for its link status; any octets from it within `timeout` keep the
//!   session, else it ends and gives its place to another master.

use crate::app::{self, Function};
use crate::channel::Io;
use crate::link::{Control, Decoder, Frame, Primary, Secondary};
use crate::sav5::{self, Step};
use crate::transport::{self, Reassembly, Segment};
use std::collections::{HashMap, HashSet, VecDeque};
use std::net::SocketAddr;
use std::sync::{Arc, RwLock};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::mpsc;
use tokio::time::Instant;
use tracing::debug;

/// What a session tells the owner task.
pub enum Up {
    /// A master connected.
    Joined {
        client: u64,
        peer: SocketAddr,
        tx: mpsc::Sender<Down>,
    },
    /// Its session ended.
    Left { client: u64 },
    /// A complete request to outstation `addr`, received `at`.
    Request {
        client: u64,
        addr: u16,
        at: Instant,
        apdu: Vec<u8>,
    },
    /// The master confirmed a fragment: the events it carried, and whether
    /// it was an unsolicited response.
    Confirmed {
        client: u64,
        addr: u16,
        events: Vec<u64>,
        uns: bool,
    },
    /// The listener failed.
    Down(String),
}

/// What the owner task asks of a session.
pub enum Down {
    /// The fragments of a response, in order (a solicited response), or
    /// one unsolicited response.
    Send { addr: u16, frags: Vec<Fragment> },
}

/// One application fragment ready to send.
#[derive(Debug, Clone)]
pub struct Fragment {
    pub apdu: Vec<u8>,
    pub seq: u8,
    /// It asks for a confirm.
    pub con: bool,
    pub uns: bool,
    /// The events it carries (dropped once it is confirmed).
    pub events: Vec<u64>,
}

/// The addresses a session answers for, and the master it takes.
#[derive(Debug, Default)]
pub struct Served {
    pub addresses: HashSet<u16>,
}

#[derive(Clone)]
pub struct Cfg {
    pub master: u16,
    pub timeout: Duration,
    /// A master quiet this long is asked for its link status, and its
    /// session ends without an answer; `None`: never asked.
    pub keep_alive: Option<Duration>,
    pub served: Arc<RwLock<Served>>,
    /// Secure Authentication (SAv5), when it is on.
    pub sav5: Option<Arc<sav5::OutstationCfg>>,
    pub sav5_stats: Arc<sav5::Stats>,
}

/// A fragment waiting for its confirm.
struct Waiting {
    addr: u16,
    frag: Fragment,
    since: Instant,
}

struct Session<S> {
    stream: S,
    cfg: Cfg,
    client: u64,
    up: mpsc::Sender<Up>,
    /// Transport sequence by outstation address.
    tseq: HashMap<u16, u8>,
    /// The rest of a solicited response.
    rest: VecDeque<(u16, Fragment)>,
    solicited: Option<Waiting>,
    /// By outstation address: each has one unsolicited response in flight.
    unsolicited: HashMap<u16, Waiting>,
    /// When the master's last octets came.
    heard: Instant,
    /// A link status asked of a quiet master, not answered yet.
    asked: Option<Instant>,
    /// The outstation address the master last sent a frame to.
    spoken_to: Option<u16>,
    /// SAv5 state per outstation address (this session's keys).
    sa: HashMap<u16, sav5::Outstation>,
}

/// Run one session until the master leaves or the owner drops its sender
/// (the session was closed, or the server stopped).
pub async fn run<S: Io>(stream: S, cfg: Cfg, client: u64, peer: SocketAddr, up: mpsc::Sender<Up>) {
    let (tx, mut rx) = mpsc::channel(64);
    if up.send(Up::Joined { client, peer, tx }).await.is_err() {
        return;
    }
    let mut s = Session {
        stream,
        cfg,
        client,
        up: up.clone(),
        tseq: HashMap::new(),
        rest: VecDeque::new(),
        solicited: None,
        unsolicited: HashMap::new(),
        heard: Instant::now(),
        asked: None,
        spoken_to: None,
        sa: HashMap::new(),
    };
    let why = s.serve(&mut rx).await;
    debug!(client, %peer, "session ended: {why}");
    if up.send(Up::Left { client }).await.is_err() {
        debug!("the owner is gone");
    }
}

impl<S: Io> Session<S> {
    async fn serve(&mut self, rx: &mut mpsc::Receiver<Down>) -> String {
        let mut decoder = Decoder::default();
        let mut reasm: HashMap<u16, Reassembly> = HashMap::new();
        let mut buf = [0u8; 2048];
        let mut tick = tokio::time::interval(self.cfg.timeout.min(Duration::from_secs(1)));
        loop {
            let read = tokio::select! {
                r = self.stream.read(&mut buf) => r,
                d = rx.recv() => {
                    let Some(Down::Send { addr, frags }) = d else {
                        return "closed by the server".into();
                    };
                    if let Err(e) = self.queue(addr, frags).await {
                        return format!("write: {e}");
                    }
                    continue;
                }
                _ = tick.tick() => {
                    if let Err(e) = self.retry().await {
                        return format!("write: {e}");
                    }
                    if let Err(why) = self.check_alive().await {
                        return why;
                    }
                    continue;
                }
            };
            let n = match read {
                Ok(0) => return "the master closed the connection".into(),
                Err(e) => return format!("read: {e}"),
                Ok(n) => n,
            };
            self.heard = Instant::now();
            self.asked = None;
            if let Some(bytes) = buf.get(..n) {
                decoder.push(bytes);
            }
            while let Some(f) = decoder.next_frame() {
                let Ok(frame) = f else {
                    debug!(client = self.client, "a frame that does not parse");
                    continue;
                };
                if let Err(e) = self.on_frame(frame, &mut reasm).await {
                    return e;
                }
            }
        }
    }

    async fn send_frame(&mut self, f: Frame) -> std::io::Result<()> {
        let bytes = f
            .encode()
            .map_err(|e| std::io::Error::other(e.to_string()))?;
        match tokio::time::timeout(self.cfg.timeout, self.stream.write_all(&bytes)).await {
            Ok(r) => r,
            Err(_elapsed) => Err(std::io::ErrorKind::TimedOut.into()),
        }
    }

    /// Ask a quiet master for its link status (the keep-alive of IEEE 1815
    /// over TCP). `Err`: it did not answer, its session ends.
    async fn check_alive(&mut self) -> Result<(), String> {
        let Some(keep_alive) = self.cfg.keep_alive else {
            return Ok(());
        };
        if let Some(at) = self.asked {
            if at.elapsed() >= self.cfg.timeout {
                return Err("the master does not answer".into());
            }
            return Ok(());
        }
        if self.heard.elapsed() < keep_alive {
            return Ok(());
        }
        // from the address the master talks to: it may know no other
        let from = self
            .spoken_to
            .filter(|a| self.served(*a))
            .or_else(|| self.lowest_served());
        let Some(from) = from else {
            return Err("quiet, and no outstation is served".into());
        };
        self.asked = Some(Instant::now());
        self.send_frame(Frame::new(
            Control::primary(false, Primary::RequestLinkStatus),
            self.cfg.master,
            from,
            Vec::new(),
        ))
        .await
        .map_err(|e| format!("write: {e}"))
    }

    async fn send_apdu(&mut self, addr: u16, apdu: &[u8]) -> std::io::Result<()> {
        let seq = self.tseq.entry(addr).or_insert(0);
        let segs = transport::segments(apdu, seq);
        for seg in segs {
            let c = Control::primary(false, Primary::UnconfirmedUserData);
            self.send_frame(Frame::new(c, self.cfg.master, addr, seg))
                .await?;
        }
        Ok(())
    }

    /// Fragments from the owner: an unsolicited response goes out at once;
    /// a solicited response replaces what is left of the last one.
    async fn queue(&mut self, addr: u16, frags: Vec<Fragment>) -> std::io::Result<()> {
        if frags.first().is_some_and(|f| f.uns) {
            for f in frags {
                self.send_apdu(addr, &f.apdu).await?;
                let w = Waiting {
                    addr,
                    frag: f,
                    since: Instant::now(),
                };
                self.unsolicited.insert(addr, w);
            }
            return Ok(());
        }
        self.rest = frags.into_iter().map(|f| (addr, f)).collect();
        self.solicited = None;
        self.next().await
    }

    /// Send the next fragment of a solicited response; one that asks for a
    /// confirm waits for it.
    async fn next(&mut self) -> std::io::Result<()> {
        while let Some((addr, f)) = self.rest.pop_front() {
            self.send_apdu(addr, &f.apdu).await?;
            if f.con {
                self.solicited = Some(Waiting {
                    addr,
                    frag: f,
                    since: Instant::now(),
                });
                return Ok(());
            }
        }
        Ok(())
    }

    /// A solicited fragment not confirmed in time ends its response (the
    /// events stay for the next read); an unsolicited one is sent again.
    async fn retry(&mut self) -> std::io::Result<()> {
        let timeout = self.cfg.timeout;
        if self
            .solicited
            .as_ref()
            .is_some_and(|w| w.since.elapsed() >= timeout)
        {
            debug!(client = self.client, "response not confirmed");
            self.solicited = None;
            self.rest.clear();
        }
        let again: Vec<(u16, Vec<u8>)> = self
            .unsolicited
            .values_mut()
            .filter(|w| w.since.elapsed() >= timeout)
            .map(|w| {
                w.since = Instant::now();
                (w.addr, w.frag.apdu.clone())
            })
            .collect();
        for (addr, apdu) in again {
            debug!(client = self.client, "unsolicited response sent again");
            self.send_apdu(addr, &apdu).await?;
        }
        Ok(())
    }

    fn served(&self, addr: u16) -> bool {
        self.cfg
            .served
            .read()
            .map(|s| s.addresses.contains(&addr))
            .unwrap_or(false)
    }

    fn lowest_served(&self) -> Option<u16> {
        let served = self.cfg.served.read().ok()?;
        served.addresses.iter().min().copied()
    }

    async fn on_frame(
        &mut self,
        f: Frame,
        reasm: &mut HashMap<u16, Reassembly>,
    ) -> Result<(), String> {
        if !f.control.dir || f.src != self.cfg.master || !self.served(f.dest) {
            debug!(
                client = self.client,
                dest = f.dest,
                src = f.src,
                "frame dropped: not from the master to an outstation served"
            );
            return Ok(());
        }
        self.spoken_to = Some(f.dest);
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
                self.cfg.master,
                f.dest,
                Vec::new(),
            ))
            .await
            .map_err(|e| format!("write: {e}"))?;
        }
        if !matches!(
            func,
            Primary::ConfirmedUserData | Primary::UnconfirmedUserData
        ) {
            return Ok(());
        }
        let Segment::Done(apdu) = reasm.entry(f.dest).or_default().push(&f.data) else {
            return Ok(());
        };
        self.on_apdu(f.dest, apdu).await
    }

    async fn on_apdu(&mut self, addr: u16, apdu: Vec<u8>) -> Result<(), String> {
        let apdu = match &self.cfg.sav5 {
            None => apdu,
            Some(cfg) => {
                let stats = self.cfg.sav5_stats.clone();
                let sa = self
                    .sa
                    .entry(addr)
                    .or_insert_with(|| sav5::Outstation::new(cfg.clone(), stats));
                match sa.on_request(&apdu, Instant::now()) {
                    Step::Forward(apdu) => apdu,
                    Step::Reply(answer) => {
                        // an authentication step ends what is left of the
                        // last response
                        self.solicited = None;
                        self.rest.clear();
                        return self
                            .send_apdu(addr, &answer)
                            .await
                            .map_err(|e| format!("write: {e}"));
                    }
                    Step::Drop => {
                        debug!(client = self.client, "authentication message dropped");
                        return Ok(());
                    }
                }
            }
        };
        let Ok(req) = app::parse_request(&apdu) else {
            debug!(client = self.client, "a request that does not parse");
            return Ok(());
        };
        if req.function == Ok(Function::Confirm) {
            let (seq, uns) = (req.control.seq, req.control.uns);
            let ours = |w: &mut Waiting| w.addr == addr && w.frag.seq == seq;
            let confirmed = if !uns {
                self.solicited.take_if(ours)
            } else if self.unsolicited.get_mut(&addr).is_some_and(ours) {
                self.unsolicited.remove(&addr)
            } else {
                None
            };
            let Some(confirmed) = confirmed else {
                debug!(client = self.client, seq, uns, "a confirm of nothing sent");
                return Ok(());
            };
            let events = confirmed.frag.events;
            if uns || !events.is_empty() {
                self.up(Up::Confirmed {
                    client: self.client,
                    addr,
                    events,
                    uns,
                })
                .await?;
            }
            if !uns {
                self.next().await.map_err(|e| format!("write: {e}"))?;
            }
            return Ok(());
        }
        // a new request ends what is left of the last response
        self.solicited = None;
        self.rest.clear();
        self.up(Up::Request {
            client: self.client,
            addr,
            at: Instant::now(),
            apdu,
        })
        .await
    }

    async fn up(&self, m: Up) -> Result<(), String> {
        self.up
            .send(m)
            .await
            .map_err(|_e| "the server stopped".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A master that takes no octets ends its session once a write waited
    /// for `timeout`.
    #[tokio::test]
    async fn a_master_that_reads_nothing_ends_its_session() {
        let (io, _far) = tokio::io::duplex(64);
        let cfg = Cfg {
            master: 1,
            timeout: Duration::from_millis(200),
            keep_alive: None,
            served: Arc::default(),
            sav5: None,
            sav5_stats: Arc::default(),
        };
        let (up, mut ups) = mpsc::channel(4);
        let peer = "127.0.0.1:1".parse().unwrap();
        let task = tokio::spawn(run(io, cfg, 7, peer, up));
        let Some(Up::Joined { tx, .. }) = ups.recv().await else {
            panic!("no session");
        };
        let frag = Fragment {
            apdu: vec![0; 2000],
            seq: 0,
            con: false,
            uns: false,
            events: Vec::new(),
        };
        let send = Down::Send {
            addr: 1024,
            frags: vec![frag],
        };
        assert!(tx.send(send).await.is_ok());
        let left = tokio::time::timeout(Duration::from_secs(5), ups.recv()).await;
        assert!(matches!(left, Ok(Some(Up::Left { client: 7 }))));
        task.await.unwrap();
    }
}
