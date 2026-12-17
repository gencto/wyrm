//! The simulator's IEC 60870-5-101 side (feature `sim`): the station of
//! [`crate::sim`] behind an FT1.2 link layer on a TCP stream, as a serial
//! line behind a terminal server.
//!
//! * **Unbalanced** (a secondary station at `link_address`): answers the
//!   status of link, the reset, user data (ACK; its answers queued as
//!   class 1 data, ACD set while any waits) and the class 1 and 2 polls.
//!   Spontaneous values are class 2 data; a class 2 poll with none
//!   answers the single character 0xE5, or "no data" with ACD when class
//!   1 data waits. A frame with the FCB of the one before is answered
//!   again as it was, and not taken twice.
//! * **Balanced**: answers the master's frames as a secondary and sends
//!   its own answers and spontaneous values as a primary (status, reset
//!   of the master's link, then user data, each waiting for its
//!   acknowledgement, sent again three times at most). DIR is 0.
//! * [`crate::sim::Sim::set_silent`] makes it answer nothing.

use crate::asdu::{Asdu, Sizes};
use crate::ft12::{primary, secondary, Ctrl, Decoder, Frame, ACK};
use crate::sim::{Answers, Shared};
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::broadcast;
use tokio::time::Instant;
use tracing::debug;

/// The IEC 101 settings of a simulated station.
#[derive(Debug, Clone, Copy)]
pub struct Slave {
    pub link_address: u16,
    pub addr_size: u8,
    pub sizes: Sizes,
    pub balanced: bool,
}

impl Default for Slave {
    fn default() -> Self {
        Slave {
            link_address: 1,
            addr_size: 1,
            sizes: Sizes {
                cot: 1,
                ca: 1,
                ioa: 2,
            },
            balanced: false,
        }
    }
}

/// ASDUs queued at most per class.
const QUEUE: usize = 1000;
/// How long the balanced side waits for an acknowledgement.
const ACK_WAIT: Duration = Duration::from_millis(500);

struct Line {
    stream: TcpStream,
    shared: Arc<Shared>,
    cfg: Slave,
    class1: VecDeque<Asdu>,
    class2: VecDeque<Asdu>,
    reset: bool,
    /// The FCB the next frame with FCV must carry; the answer to the last
    /// one, sent again for a repeat.
    want_fcb: bool,
    last: Vec<u8>,
    /// Balanced primary side: the master's link is reset, the FCB to send,
    /// the frame waiting for its acknowledgement (bytes, when, tries).
    out_reset: u8,
    out_fcb: bool,
    waiting: Option<(Vec<u8>, Instant, u8)>,
}

/// Serve one IEC 101 line on `stream` until it closes.
pub(crate) async fn line(stream: TcpStream, shared: Arc<Shared>, cfg: Slave) {
    let mut spont = shared.spont.subscribe();
    let mut l = Line {
        stream,
        shared: shared.clone(),
        cfg,
        class1: VecDeque::new(),
        class2: VecDeque::new(),
        reset: false,
        want_fcb: true,
        last: Vec::new(),
        out_reset: 0,
        out_fcb: true,
        waiting: None,
    };
    let mut d = Decoder::new(cfg.addr_size);
    let mut buf = [0u8; 1024];
    let r: std::io::Result<()> = async {
        loop {
            if cfg.balanced && l.waiting.is_none() && l.reset {
                l.next_primary().await?;
            }
            let wake = l.waiting.as_ref().map(|(_, at, _)| *at + ACK_WAIT);
            tokio::select! {
                r = l.stream.read(&mut buf) => {
                    let n = r?;
                    if n == 0 {
                        return Ok(());
                    }
                    d.feed(buf.get(..n).unwrap_or_default());
                    while let Some(f) = d.next_frame() {
                        match f {
                            Ok(f) => l.on_frame(f).await?,
                            Err(e) => debug!("sim 101: {e}"),
                        }
                    }
                }
                a = spont.recv() => match a {
                    Ok(a) => push(&mut l.class2, a),
                    Err(broadcast::error::RecvError::Lagged(n)) => debug!("sim 101: {n} lost"),
                    Err(broadcast::error::RecvError::Closed) => return Ok(()),
                },
                () = sleep_until(wake) => l.again().await?,
                () = shared.kill.notified() => return Ok(()),
            }
        }
    }
    .await;
    if let Err(e) = r {
        debug!("sim 101: line ends: {e}");
    }
}

fn push(q: &mut VecDeque<Asdu>, a: Asdu) {
    if q.len() >= QUEUE {
        q.pop_front();
    }
    q.push_back(a);
}

async fn sleep_until(at: Option<Instant>) {
    match at {
        Some(at) => tokio::time::sleep_until(at).await,
        None => std::future::pending().await,
    }
}

fn io(e: impl std::fmt::Display) -> std::io::Error {
    std::io::Error::other(e.to_string())
}

impl Line {
    fn dir(&self) -> bool {
        false
    }

    async fn write(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        self.stream.write_all(bytes).await
    }

    fn fixed(&self, func: u8, acd: bool) -> std::io::Result<Vec<u8>> {
        Frame::Fixed {
            c: Ctrl::secondary(func, acd && !self.cfg.balanced, self.dir()),
            addr: self.cfg.link_address,
        }
        .encode(self.cfg.addr_size)
        .map_err(io)
    }

    fn user_data(&self, c: Ctrl, a: &Asdu) -> std::io::Result<Vec<u8>> {
        Frame::Variable {
            c,
            addr: self.cfg.link_address,
            asdu: a.encode_sized(self.cfg.sizes).map_err(io)?,
        }
        .encode(self.cfg.addr_size)
        .map_err(io)
    }

    /// Take a client's ASDU: its answers go to class 1 (unbalanced) or out
    /// as primary user data (balanced).
    fn take(&mut self, octets: &[u8]) -> std::io::Result<()> {
        match Asdu::decode_with(octets, self.cfg.sizes) {
            Ok(a) => {
                let mut ans = Answers::new(self.shared.clone());
                ans.on_asdu(a)?;
                for x in ans.out {
                    push(&mut self.class1, x);
                }
            }
            Err(e) => debug!("sim 101: {e}"),
        }
        Ok(())
    }

    async fn on_frame(&mut self, f: Frame) -> std::io::Result<()> {
        if self.shared.lock().silent {
            return Ok(());
        }
        let (c, addr, data) = match f {
            Frame::Ack => {
                // an acknowledgement of our primary frame (balanced)
                self.acknowledged();
                return Ok(());
            }
            Frame::Fixed { c, addr } => (c, addr, None),
            Frame::Variable { c, addr, asdu } => (c, addr, Some(asdu)),
        };
        if !c.prm {
            self.acknowledged();
            return Ok(());
        }
        if !self.cfg.balanced && addr != self.cfg.link_address {
            return Ok(());
        }
        if c.fcv_dfc {
            if !self.reset {
                let b = self.fixed(secondary::NOT_FUNCTIONING, false)?;
                return self.write(&b).await;
            }
            if c.fcb_acd != self.want_fcb {
                let last = self.last.clone();
                return self.write(&last).await;
            }
            self.want_fcb = !c.fcb_acd;
        }
        let acd = !self.class1.is_empty();
        let answer = match c.func {
            primary::RESET_LINK => {
                self.reset = true;
                self.want_fcb = true;
                self.fixed(secondary::ACK, acd)?
            }
            primary::LINK_STATUS => self.fixed(secondary::STATUS, acd)?,
            primary::TEST => self.fixed(secondary::ACK, acd)?,
            primary::USER_DATA => {
                if let Some(d) = data {
                    self.take(&d)?;
                }
                if self.cfg.balanced {
                    vec![ACK]
                } else {
                    let acd = !self.class1.is_empty();
                    self.fixed(secondary::ACK, acd)?
                }
            }
            primary::CLASS_1 | primary::CLASS_2 if !self.cfg.balanced => {
                let q = if c.func == primary::CLASS_1 {
                    self.class1.pop_front()
                } else {
                    self.class2.pop_front()
                };
                let acd = !self.class1.is_empty();
                match q {
                    Some(a) => {
                        self.user_data(Ctrl::secondary(secondary::USER_DATA, acd, false), &a)?
                    }
                    None if acd => self.fixed(secondary::NO_DATA, true)?,
                    None => vec![ACK],
                }
            }
            _ => self.fixed(secondary::NOT_IMPLEMENTED, acd)?,
        };
        if self.cfg.balanced && c.func == primary::RESET_LINK && self.out_reset == 0 {
            // the master is there: reset its link in turn
            self.out_reset = 1;
        }
        self.last.clone_from(&answer);
        self.write(&answer).await
    }

    /// Our primary frame is acknowledged.
    fn acknowledged(&mut self) {
        if self.waiting.take().is_some() && self.out_reset == 2 {
            self.out_reset = 3;
            self.out_fcb = true;
        }
    }

    async fn send_primary(&mut self, b: Vec<u8>) -> std::io::Result<()> {
        self.write(&b).await?;
        self.waiting = Some((b, Instant::now(), 1));
        Ok(())
    }

    /// Balanced: the next answer or spontaneous value as user data.
    async fn next_primary(&mut self) -> std::io::Result<()> {
        if self.shared.lock().silent {
            return Ok(());
        }
        if self.out_reset == 1 {
            self.out_reset = 2;
            let b = Frame::Fixed {
                c: Ctrl::primary(primary::RESET_LINK, false, false, false),
                addr: self.cfg.link_address,
            }
            .encode(self.cfg.addr_size)
            .map_err(io)?;
            return self.send_primary(b).await;
        }
        if self.out_reset < 3 {
            return Ok(());
        }
        let Some(a) = self.class1.pop_front().or_else(|| self.class2.pop_front()) else {
            return Ok(());
        };
        let c = Ctrl::primary(primary::USER_DATA, self.out_fcb, true, false);
        self.out_fcb = !self.out_fcb;
        let b = self.user_data(c, &a)?;
        self.send_primary(b).await
    }

    /// No acknowledgement in time: again, or give up and reset.
    async fn again(&mut self) -> std::io::Result<()> {
        let Some((b, _, tries)) = self.waiting.take() else {
            return Ok(());
        };
        if tries >= 3 {
            debug!("sim 101: no acknowledgement: the master's link is reset again");
            self.out_reset = 1;
            return Ok(());
        }
        self.write(&b).await?;
        self.waiting = Some((b, Instant::now(), tries + 1));
        Ok(())
    }
}
