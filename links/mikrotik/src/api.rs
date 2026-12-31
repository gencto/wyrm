//! The RouterOS API (TCP 8728, TLS 8729): words, sentences and one tagged
//! command at a time.
//!
//! A word is its length (1 to 5 bytes, most significant first) and its
//! bytes; a sentence is words up to a word of length 0. A command is a
//! sentence whose first word is the command (`/interface/print`), then
//! attributes `=name=value`, API attributes (`.tag=`) and queries
//! (`?name=value`). The router answers each command with `!re` sentences
//! (one per item), then `!done`; an error is `!trap` (`=category=`,
//! `=message=`), then `!done`; `!fatal` closes the connection; `!empty`
//! (RouterOS 7.18) says that a print found nothing.
//!
//! Every command carries `.tag=<n>`, a number this connection never uses
//! twice, and its answer carries the same tag, so a reply that comes after
//! a timeout is never taken for the next command's.
//!
//! Cancellation: the framework drops a poll or a write that runs past its
//! bound. A read is safe to drop (the bytes already read stay in the
//! connection's buffer and the next command skips the late answer by its
//! tag); a write is not (half a sentence would join the next one), so a
//! connection whose last write was cut off refuses the next command and is
//! opened again.

use std::collections::BTreeMap;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::time::Instant;
use wyrm_link_sdk::driver::{Outcome, Outcomes};

/// The longest word taken from the router (a script's source, a long
/// comment).
pub const MAX_WORD: usize = 1 << 20;
/// The most bytes one sentence may take.
pub const MAX_SENTENCE: usize = 4 << 20;
/// The most words one sentence may have.
pub const MAX_WORDS: usize = 8192;

/// A word's length prefix (1 to 5 bytes).
pub fn encode_len(n: usize, out: &mut Vec<u8>) {
    // Every arm checks the range, so each `as` keeps the value.
    let n = u64::try_from(n).unwrap_or(u64::MAX);
    if n < 0x80 {
        out.push(byte(n));
    } else if n < 0x4000 {
        out.extend_from_slice(&[byte((n >> 8) | 0x80), byte(n)]);
    } else if n < 0x20_0000 {
        out.extend_from_slice(&[byte((n >> 16) | 0xC0), byte(n >> 8), byte(n)]);
    } else if n < 0x1000_0000 {
        out.extend_from_slice(&[byte((n >> 24) | 0xE0), byte(n >> 16), byte(n >> 8), byte(n)]);
    } else {
        out.extend_from_slice(&[0xF0, byte(n >> 24), byte(n >> 16), byte(n >> 8), byte(n)]);
    }
}

/// The low byte of `n`.
fn byte(n: u64) -> u8 {
    n.to_be_bytes()[7]
}

/// A sentence the router sent that this link cannot read.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ProtocolError {
    #[error("control byte {0} from the router")]
    ControlByte(u8),
    #[error("a word of {0} bytes (at most {MAX_WORD})")]
    WordTooLong(u64),
    #[error("a sentence of more than {MAX_WORDS} words")]
    TooManyWords,
    #[error("a sentence of more than {MAX_SENTENCE} bytes")]
    SentenceTooLong,
    #[error("a reply that starts with {0:?}")]
    NotAReply(String),
}

/// A word's length at the start of `buf`: `(length, prefix bytes)`, `None`
/// while the prefix is not all there.
pub fn decode_len(buf: &[u8]) -> Result<Option<(usize, usize)>, ProtocolError> {
    let Some(&b0) = buf.first() else {
        return Ok(None);
    };
    let (extra, first) = match b0 {
        0x00..=0x7F => (0, u64::from(b0)),
        0x80..=0xBF => (1, u64::from(b0 & 0x3F)),
        0xC0..=0xDF => (2, u64::from(b0 & 0x1F)),
        0xE0..=0xEF => (3, u64::from(b0 & 0x0F)),
        0xF0 => (4, 0),
        _ => return Err(ProtocolError::ControlByte(b0)),
    };
    let Some(rest) = buf.get(1..=extra) else {
        return Ok(None);
    };
    let n = rest.iter().fold(first, |acc, b| (acc << 8) | u64::from(*b));
    match usize::try_from(n) {
        Ok(len) if len <= MAX_WORD => Ok(Some((len, 1 + extra))),
        _ => Err(ProtocolError::WordTooLong(n)),
    }
}

/// A sentence as bytes on the wire.
pub fn encode_sentence<S: AsRef<str>>(words: &[S]) -> Vec<u8> {
    let mut out = Vec::new();
    for w in words {
        let w = w.as_ref().as_bytes();
        encode_len(w.len(), &mut out);
        out.extend_from_slice(w);
    }
    out.push(0);
    out
}

/// The first whole sentence of `buf`: its words and the bytes it took;
/// `None` while it is not all there.
pub fn parse_sentence(buf: &[u8]) -> Result<Option<(Vec<String>, usize)>, ProtocolError> {
    let mut at = 0;
    let mut words = Vec::new();
    loop {
        let Some((len, pre)) = decode_len(&buf[at..])? else {
            return Ok(None);
        };
        at += pre;
        if len == 0 {
            return Ok(Some((words, at)));
        }
        let Some(w) = buf.get(at..at + len) else {
            return Ok(None);
        };
        words.push(String::from_utf8_lossy(w).into_owned());
        at += len;
        if words.len() > MAX_WORDS {
            return Err(ProtocolError::TooManyWords);
        }
        if at > MAX_SENTENCE {
            return Err(ProtocolError::SentenceTooLong);
        }
    }
}

/// The first word of a reply.
#[derive(Debug, Clone, PartialEq)]
pub enum ReplyKind {
    /// One item.
    Re,
    /// The last reply of a command.
    Done,
    /// The command failed (`!done` follows).
    Trap,
    /// The router closes the connection.
    Fatal,
    /// A print found nothing (RouterOS 7.18; `!done` follows).
    Empty,
    /// A reply this link does not know.
    Other(String),
}

/// One item of an answer: its `.id` (none in a menu of one item) and its
/// properties.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Row {
    pub id: Option<String>,
    pub props: BTreeMap<String, String>,
}

/// One reply sentence, its words read once.
#[derive(Debug, Clone, PartialEq)]
pub struct Reply {
    pub kind: ReplyKind,
    /// `.tag=`.
    pub tag: Option<String>,
    /// `=.id=` and the other `=name=value` words.
    pub row: Row,
    /// `!trap`: `=category=`.
    pub category: Option<u8>,
    /// `!trap`, `!fatal`: `=message=`, or `!fatal`'s bare reason.
    pub message: Option<String>,
    /// `!done`: `=ret=` (an `add`'s new id, a legacy login's challenge).
    pub ret: Option<String>,
}

impl Reply {
    pub fn parse(words: Vec<String>) -> Result<Reply, ProtocolError> {
        let mut it = words.into_iter();
        let first = it.next().unwrap_or_default();
        let kind = match first.as_str() {
            "!re" => ReplyKind::Re,
            "!done" => ReplyKind::Done,
            "!trap" => ReplyKind::Trap,
            "!fatal" => ReplyKind::Fatal,
            "!empty" => ReplyKind::Empty,
            k if k.starts_with('!') => ReplyKind::Other(first),
            _ => return Err(ProtocolError::NotAReply(first)),
        };
        let mut r = Reply {
            kind,
            tag: None,
            row: Row::default(),
            category: None,
            message: None,
            ret: None,
        };
        let item = r.kind == ReplyKind::Re;
        for w in it {
            if let Some(a) = w.strip_prefix('=') {
                // `=name=value`; the value may hold `=` and be empty
                let (k, v) = a.split_once('=').unwrap_or((a, ""));
                match (k, item) {
                    (".id", _) => r.row.id = Some(v.to_owned()),
                    ("category", false) => r.category = v.parse().ok(),
                    ("message", false) => r.message = Some(v.to_owned()),
                    ("ret", false) => r.ret = Some(v.to_owned()),
                    _ => {
                        r.row.props.insert(k.to_owned(), v.to_owned());
                    }
                }
            } else if let Some(t) = w.strip_prefix(".tag=") {
                r.tag = Some(t.to_owned());
            } else if r.message.is_none() {
                r.message = Some(w);
            }
        }
        Ok(r)
    }
}

/// A `!trap`: the router refused the command.
#[derive(Debug, Clone, PartialEq)]
pub struct Trap {
    pub category: Option<u8>,
    pub message: String,
}

/// The `!trap` category of a cancelled command.
const INTERRUPTED: u8 = 2;

/// The answer of one command.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Answer {
    /// One per `!re`, at most the command's `max_rows`.
    pub rows: Vec<Row>,
    /// More `!re` came than `max_rows`.
    pub truncated: bool,
    /// A stream was cancelled (`/cancel`) at `max_rows` or at its bound.
    pub cut: bool,
    /// The other words of `!done`.
    pub done: Row,
    /// `!done`'s `=ret=`.
    pub ret: Option<String>,
    pub trap: Option<Trap>,
}

/// How a command failed.
#[derive(Debug, Clone, PartialEq)]
pub enum ApiError {
    /// No `!done` in time; the connection stays.
    Timeout,
    /// The connection is broken or must be opened again.
    Broken(String),
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ApiError::Timeout => f.write_str("no answer in time"),
            ApiError::Broken(m) => f.write_str(m),
        }
    }
}

/// A TCP or TLS stream.
pub trait Stream: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Stream for T {}

/// A logged-in API connection.
pub struct Api {
    io: Box<dyn Stream>,
    /// Bytes read and not yet parsed: kept across a dropped read.
    buf: Vec<u8>,
    tag: u64,
    /// A write was cut off: the stream holds half a sentence.
    cut: bool,
    timeout: Duration,
    outcomes: Outcomes,
    /// The tags of `/cancel` commands: their answers are not late ones.
    cancels: Vec<String>,
}

/// How long a cancelled stream may take to end.
const CANCEL_GRACE: Duration = Duration::from_secs(2);

wyrm_core::name_enum! {
    /// The driver's diagnostics counters beside the standard ones.
    pub enum Diag as "mikrotik diagnostics counter" without codec {
        /// Late answers skipped.
        Late => "late_answers",
    }
}

impl Api {
    pub fn new(io: Box<dyn Stream>, timeout: Duration) -> Api {
        Api {
            io,
            buf: Vec::new(),
            tag: 0,
            cut: false,
            timeout,
            outcomes: Outcomes::default(),
            cancels: Vec::new(),
        }
    }

    pub fn take_outcomes(&mut self) -> Outcomes {
        std::mem::take(&mut self.outcomes)
    }

    /// Log in (RouterOS 6.43 and later: name and password in one
    /// sentence). A refusal and a router that asks for the challenge of
    /// older versions are both [`ApiError::Broken`].
    pub async fn login(&mut self, user: &str, password: &str) -> Result<(), ApiError> {
        let words = [
            "/login".to_owned(),
            format!("=name={user}"),
            format!("=password={password}"),
        ];
        let a = self.command(&words, 0).await?;
        if let Some(t) = a.trap {
            return Err(ApiError::Broken(format!("login refused: {}", t.message)));
        }
        if a.ret.is_some() {
            return Err(ApiError::Broken(
                "the router asks for the login challenge of RouterOS before 6.43: \
                 update RouterOS"
                    .into(),
            ));
        }
        Ok(())
    }

    /// Send `words` with a tag of their own and read up to the `!done` of
    /// that tag, within the connection's timeout. At most `max_rows` rows
    /// are kept.
    pub async fn command<S: AsRef<str>>(
        &mut self,
        words: &[S],
        max_rows: usize,
    ) -> Result<Answer, ApiError> {
        self.command_within(words, max_rows, self.timeout, false)
            .await
    }

    /// [`Api::command`] with its own bound. A `stream` (a command that
    /// does not end by itself, `monitor-traffic` without `once`) is
    /// cancelled at `max_rows` rows or at the bound, and answers what it
    /// has ([`Answer::cut`]).
    pub async fn command_within<S: AsRef<str>>(
        &mut self,
        words: &[S],
        max_rows: usize,
        bound: Duration,
        stream: bool,
    ) -> Result<Answer, ApiError> {
        if self.cut {
            return Err(ApiError::Broken(
                "a request was cut off: the connection opens again".into(),
            ));
        }
        self.tag += 1;
        let tag = self.tag.to_string();
        let mut all: Vec<&str> = words.iter().map(AsRef::as_ref).collect();
        let tag_word = format!(".tag={tag}");
        all.push(&tag_word);
        let bytes = encode_sentence(&all);
        let started = Instant::now();
        let mut deadline = started + bound;
        self.cut = true;
        let sent = tokio::time::timeout_at(deadline, async {
            self.io.write_all(&bytes).await?;
            self.io.flush().await
        })
        .await;
        match sent {
            Ok(Ok(())) => self.cut = false,
            Ok(Err(e)) => return Err(self.broken(format!("write: {e}"))),
            // A write that does not finish in time: the router reads
            // nothing (or half a sentence). Open again.
            Err(elapsed) => return Err(self.broken(format!("write: {elapsed}"))),
        }
        let mut answer = Answer::default();
        let mut again = false;
        loop {
            // `timeout_at` does not look at its timer while reads are ready
            let next = if again && Instant::now() >= deadline {
                Ok(None)
            } else {
                self.next_reply(deadline).await
            };
            again = true;
            let reply = match next {
                Ok(Some(r)) => r,
                Err(e) => return Err(self.broken(e)),
                Ok(None) => {
                    if stream && !answer.cut {
                        self.cancel(&tag, &mut answer).await?;
                        deadline = Instant::now() + CANCEL_GRACE;
                        continue;
                    }
                    // A trap is the answer even when its `!done` is late.
                    if answer.trap.is_some() || answer.cut {
                        self.outcomes.push(Outcome::Exception(started.elapsed()));
                        return Ok(answer);
                    }
                    self.outcomes.push(Outcome::Timeout);
                    return Err(ApiError::Timeout);
                }
            };
            if reply.kind == ReplyKind::Fatal {
                let why = reply.message.unwrap_or_default();
                return Err(self.broken(format!("the router closed the session: {why}")));
            }
            if reply.tag.as_deref() != Some(tag.as_str()) {
                if !reply.tag.as_ref().is_some_and(|t| self.cancels.contains(t)) {
                    // an answer to a command that timed out before
                    self.outcomes.push(Outcome::count(Diag::Late));
                }
                continue;
            }
            match reply.kind {
                ReplyKind::Re => {
                    if answer.rows.len() < max_rows {
                        answer.rows.push(reply.row);
                    } else {
                        answer.truncated = true;
                    }
                    // a row past `max_rows`: a stream, or a long answer, ends here
                    if stream && !answer.cut && answer.truncated {
                        self.cancel(&tag, &mut answer).await?;
                        deadline = deadline.min(Instant::now() + CANCEL_GRACE);
                    }
                }
                // the trap of our own `/cancel` is not the command's error
                ReplyKind::Trap if answer.cut && reply.category == Some(INTERRUPTED) => {}
                ReplyKind::Trap => {
                    answer.trap = Some(Trap {
                        category: reply.category,
                        message: reply.message.unwrap_or_else(|| "refused".into()),
                    });
                }
                ReplyKind::Empty => {}
                ReplyKind::Done => {
                    answer.done = reply.row;
                    answer.ret = reply.ret;
                    let rtt = started.elapsed();
                    self.outcomes.push(if answer.trap.is_some() {
                        Outcome::Exception(rtt)
                    } else {
                        Outcome::Reply(rtt)
                    });
                    return Ok(answer);
                }
                ReplyKind::Fatal | ReplyKind::Other(_) => {
                    return Err(self.broken(format!("unknown reply {:?}", reply.kind)));
                }
            }
        }
    }

    /// `/cancel =tag=<tag>`: the router ends that command with a trap
    /// (`interrupted`) and `!done`.
    async fn cancel(&mut self, tag: &str, answer: &mut Answer) -> Result<(), ApiError> {
        answer.cut = true;
        self.tag += 1;
        let own = self.tag.to_string();
        if self.cancels.len() >= 16 {
            self.cancels.remove(0);
        }
        self.cancels.push(own.clone());
        let bytes = encode_sentence(&[
            "/cancel".to_owned(),
            format!("=tag={tag}"),
            format!(".tag={own}"),
        ]);
        self.cut = true;
        let sent = tokio::time::timeout(CANCEL_GRACE, async {
            self.io.write_all(&bytes).await?;
            self.io.flush().await
        })
        .await;
        match sent {
            Ok(Ok(())) => {
                self.cut = false;
                Ok(())
            }
            Ok(Err(e)) => Err(self.broken(format!("write: {e}"))),
            Err(elapsed) => Err(self.broken(format!("write: {elapsed}"))),
        }
    }

    fn broken(&mut self, m: String) -> ApiError {
        self.outcomes.push(Outcome::Error);
        // whatever comes next on this stream cannot be trusted
        self.cut = true;
        ApiError::Broken(m)
    }

    /// The next sentence, read into the connection's buffer; `None` when it is not there at
    /// `deadline` (what came of it stays in the buffer).
    async fn next_reply(&mut self, deadline: Instant) -> Result<Option<Reply>, String> {
        loop {
            if let Some((words, used)) = parse_sentence(&self.buf).map_err(|e| e.to_string())? {
                self.buf.drain(..used);
                if !words.is_empty() {
                    return Reply::parse(words).map(Some).map_err(|e| e.to_string());
                }
                // an empty sentence is ignored
                if Instant::now() >= deadline {
                    return Ok(None);
                }
                continue;
            }
            if self.buf.len() > MAX_SENTENCE + 16 {
                return Err(format!("a sentence of more than {MAX_SENTENCE} bytes"));
            }
            self.buf.reserve(16 * 1024);
            let read = tokio::time::timeout_at(deadline, self.io.read_buf(&mut self.buf));
            let Ok(got) = read.await else {
                return Ok(None);
            };
            let n = got.map_err(|e| format!("read: {e}"))?;
            if n == 0 {
                return Err("the router closed the connection".into());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "test code")]
    use super::*;

    #[test]
    fn lengths_round_trip_at_every_boundary() {
        for n in [
            0usize,
            1,
            0x7F,
            0x80,
            0x3FFF,
            0x4000,
            0x1F_FFFF,
            0x20_0000,
            0xFFF_FFFF,
            0x1000_0000,
        ] {
            let mut b = Vec::new();
            encode_len(n, &mut b);
            let want = match n {
                0..=0x7F => 1,
                0x80..=0x3FFF => 2,
                0x4000..=0x1F_FFFF => 3,
                0x20_0000..=0xFFF_FFFF => 4,
                _ => 5,
            };
            assert_eq!(b.len(), want, "{n:#x}");
            assert_eq!(decode_len(&b[..want - 1]).unwrap(), None);
            if n <= MAX_WORD {
                assert_eq!(decode_len(&b).unwrap(), Some((n, want)), "{n:#x}");
            } else {
                // a longer word is refused before it is read
                let long = u64::try_from(n).unwrap();
                assert_eq!(decode_len(&b), Err(ProtocolError::WordTooLong(long)));
            }
        }
        // the documented examples
        let mut b = Vec::new();
        encode_len(0x80, &mut b);
        assert_eq!(b, [0x80, 0x80]);
        assert!(decode_len(&[0xF8]).is_err());
    }

    #[test]
    fn sentences_parse_when_whole() {
        let s = encode_sentence(&["!re", "=name=ether1", "=comment=a=b", "=empty=", ".tag=7"]);
        assert_eq!(parse_sentence(&s[..s.len() - 1]).unwrap(), None);
        let (words, used) = parse_sentence(&s).unwrap().unwrap();
        assert_eq!(used, s.len());
        let r = Reply::parse(words).unwrap();
        assert_eq!(r.kind, ReplyKind::Re);
        assert_eq!(r.tag.as_deref(), Some("7"));
        let props: Vec<(&str, &str)> = r
            .row
            .props
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        assert_eq!(
            props,
            [("comment", "a=b"), ("empty", ""), ("name", "ether1")]
        );
        let f = Reply::parse(vec!["!fatal".into(), "session terminated".into()]).unwrap();
        assert_eq!(f.message.as_deref(), Some("session terminated"));
        let t = Reply::parse(vec![
            "!trap".into(),
            "=category=2".into(),
            "=message=x".into(),
        ])
        .unwrap();
        assert_eq!((t.category, t.message.as_deref()), (Some(2), Some("x")));
    }
}
