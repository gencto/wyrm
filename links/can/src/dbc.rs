//! A bounded reader of DBC files (Vector's CAN database text format): the
//! messages, their signals, value tables, comments and the attributes the
//! link uses (`GenMsgCycleTime`, `GenSigStartValue`, `VFrameFormat`,
//! `ProtocolType`, `SPN`). Everything else is skipped and counted.
//! Extended multiplexing (`SG_MUL_VAL_`) is refused with its line.

use crate::frame::{MAX_EXT_ID, MAX_STD_ID};
use crate::signal::{ByteOrder, ValueType};
use std::collections::BTreeMap;

/// Largest DBC text.
pub const MAX_BYTES: usize = 4 * 1024 * 1024;
/// Most messages of one file.
pub const MAX_MESSAGES: usize = 10_000;
/// Most signals of one message.
pub const MAX_SIGNALS: usize = 512;

/// Why a DBC is refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("line {line}: {why}")]
pub struct DbcError {
    pub line: usize,
    pub why: String,
}

/// How a signal takes part in multiplexing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mux {
    None,
    /// The switch (`M`).
    Switch,
    /// Present when the switch has this value (`m<n>`).
    Value(u64),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Signal {
    pub name: String,
    pub mux: Mux,
    pub start: u16,
    pub len: u16,
    pub order: ByteOrder,
    pub ty: ValueType,
    pub factor: f64,
    pub offset: f64,
    pub min: f64,
    pub max: f64,
    pub unit: String,
    pub receivers: Vec<String>,
    /// The value table (`VAL_`), raw value → text.
    pub values: Vec<(i64, String)>,
    pub start_value: Option<f64>,
    pub spn: Option<u32>,
    pub comment: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    pub id: u32,
    pub extended: bool,
    pub name: String,
    pub length: usize,
    pub transmitter: String,
    pub signals: Vec<Signal>,
    pub cycle_ms: Option<u32>,
    /// What the `VFrameFormat` attribute says, when the message has one.
    pub frame_format: Option<FrameFormat>,
    pub comment: String,
}

/// The `VFrameFormat` of a message (`StandardCAN`, `J1939PG`,
/// `ExtendedCAN_FD`, …), as two facts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameFormat {
    pub j1939: bool,
    pub fd: bool,
}

impl FrameFormat {
    fn of(text: &str) -> FrameFormat {
        FrameFormat {
            j1939: text == "J1939PG",
            fd: text.ends_with("_FD"),
        }
    }
}

impl Message {
    /// Whether the message is CAN FD by its frame format or its length.
    pub fn fd(&self) -> bool {
        self.length > 8 || self.frame_format.is_some_and(|f| f.fd)
    }

    /// Whether the message is a J1939 parameter group.
    pub fn j1939(&self, database: bool) -> bool {
        match self.frame_format {
            Some(f) => f.j1939,
            None => database && self.extended,
        }
    }

    /// The name of the multiplexer switch, if any.
    pub fn switch(&self) -> Option<&str> {
        self.signals
            .iter()
            .find(|s| s.mux == Mux::Switch)
            .map(|s| s.name.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Dbc {
    pub nodes: Vec<String>,
    pub messages: Vec<Message>,
    /// `BA_ "ProtocolType" "J1939"`.
    pub j1939: bool,
    /// Statements read past (not used by the link).
    pub skipped: usize,
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Word(String),
    Num(String),
    Str(String),
    Punct(char),
    /// `@1+`: little endian, unsigned.
    Order(char, char),
}

#[derive(Debug, Clone)]
struct Token {
    tok: Tok,
    line: usize,
    /// The first token of its line.
    first: bool,
    /// Its line starts with blanks.
    indented: bool,
}

fn tokens(text: &str) -> Result<Vec<Token>, DbcError> {
    let mut out = Vec::new();
    let mut line = 1usize;
    let mut first = true;
    let mut indented = false;
    let mut it = text.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\n' {
            line += 1;
            first = true;
            indented = false;
            continue;
        }
        if c.is_whitespace() {
            if first {
                indented = true;
            }
            continue;
        }
        let at = line;
        let tok = if c == '"' {
            let mut s = String::new();
            loop {
                match it.next() {
                    None => {
                        return Err(DbcError {
                            line: at,
                            why: "a string is not closed".into(),
                        })
                    }
                    Some('"') => break,
                    Some('\\') => {
                        if let Some(n) = it.next() {
                            s.push(n);
                        }
                    }
                    Some(n) => {
                        if n == '\n' {
                            line += 1;
                        }
                        s.push(n);
                    }
                }
            }
            Tok::Str(s)
        } else if c == '@' {
            let order = it.next().unwrap_or(' ');
            let sign = it.next().unwrap_or(' ');
            Tok::Order(order, sign)
        } else if c.is_ascii_digit()
            || ((c == '-' || c == '+' || c == '.')
                && it.peek().is_some_and(|n| n.is_ascii_digit() || *n == '.'))
        {
            let mut s = String::from(c);
            while let Some(&n) = it.peek() {
                let exp_sign = (n == '-' || n == '+') && s.ends_with(['e', 'E']);
                if n.is_ascii_alphanumeric() || n == '.' || exp_sign {
                    s.push(n);
                    it.next();
                } else {
                    break;
                }
            }
            Tok::Num(s)
        } else if c.is_alphanumeric() || c == '_' {
            let mut s = String::from(c);
            while let Some(&n) = it.peek() {
                if n.is_alphanumeric() || n == '_' {
                    s.push(n);
                    it.next();
                } else {
                    break;
                }
            }
            Tok::Word(s)
        } else {
            Tok::Punct(c)
        };
        out.push(Token {
            tok,
            line: at,
            first,
            indented,
        });
        first = false;
    }
    Ok(out)
}

struct Reader {
    toks: Vec<Token>,
    at: usize,
}

impl Reader {
    fn peek(&self) -> Option<&Token> {
        self.toks.get(self.at)
    }

    fn line(&self) -> usize {
        self.peek()
            .or_else(|| self.toks.last())
            .map_or(0, |t| t.line)
    }

    fn err<T>(&self, why: impl Into<String>) -> Result<T, DbcError> {
        Err(DbcError {
            line: self.line(),
            why: why.into(),
        })
    }

    fn next(&mut self) -> Option<Tok> {
        let t = self.toks.get(self.at)?.tok.clone();
        self.at += 1;
        Some(t)
    }

    fn word(&mut self) -> Result<String, DbcError> {
        match self.next() {
            Some(Tok::Word(w)) => Ok(w),
            _ => {
                self.at = self.at.saturating_sub(1);
                self.err("expected a name")
            }
        }
    }

    fn string(&mut self) -> Result<String, DbcError> {
        match self.next() {
            Some(Tok::Str(s)) => Ok(s),
            _ => {
                self.at = self.at.saturating_sub(1);
                self.err("expected a string")
            }
        }
    }

    fn punct(&mut self, c: char) -> Result<(), DbcError> {
        match self.next() {
            Some(Tok::Punct(p)) if p == c => Ok(()),
            _ => {
                self.at = self.at.saturating_sub(1);
                self.err(format!("expected '{c}'"))
            }
        }
    }

    fn number(&mut self) -> Result<f64, DbcError> {
        match self.next() {
            Some(Tok::Num(n)) => match n.parse::<f64>() {
                Ok(v) if v.is_finite() => Ok(v),
                _ => self.err(format!("{n} is not a number")),
            },
            _ => {
                self.at = self.at.saturating_sub(1);
                self.err("expected a number")
            }
        }
    }

    fn uint(&mut self) -> Result<u64, DbcError> {
        match self.next() {
            Some(Tok::Num(n)) => match n.parse::<u64>() {
                Ok(v) => Ok(v),
                Err(e) => self.err(format!("{n}: {e}")),
            },
            _ => {
                self.at = self.at.saturating_sub(1);
                self.err("expected a whole number")
            }
        }
    }

    fn int(&mut self) -> Result<i64, DbcError> {
        match self.next() {
            Some(Tok::Num(n)) => match n.parse::<i64>() {
                Ok(v) => Ok(v),
                // a value table may write a whole number as 1.0
                Err(_) => match n.parse::<f64>().map(wyrm_core::value::whole) {
                    Ok(Ok(v)) => Ok(v),
                    _ => self.err(format!("{n} is not a whole number")),
                },
            },
            _ => {
                self.at = self.at.saturating_sub(1);
                self.err("expected a whole number")
            }
        }
    }

    /// Past the next `;`.
    fn skip_statement(&mut self) {
        while let Some(t) = self.next() {
            if t == Tok::Punct(';') {
                return;
            }
        }
    }

    /// Past the rest of the line of the token before.
    fn skip_line(&mut self) {
        while self.peek().is_some_and(|t| !t.first) {
            self.at += 1;
        }
    }

    fn eat(&mut self, c: char) {
        if self.peek().is_some_and(|t| t.tok == Tok::Punct(c)) {
            self.at += 1;
        }
    }
}

/// A `BO_` id: bit 31 marks an extended identifier.
fn message_id(raw: u64) -> Option<(u32, bool)> {
    let raw = u32::try_from(raw).ok()?;
    if raw & 0x8000_0000 != 0 {
        let id = raw & MAX_EXT_ID;
        Some((id, true))
    } else if raw <= MAX_STD_ID {
        Some((raw, false))
    } else {
        // some tools write extended ids without the bit
        (raw <= MAX_EXT_ID).then_some((raw, true))
    }
}

fn to_u16(r: &Reader, n: u64, what: &str) -> Result<u16, DbcError> {
    match u16::try_from(n) {
        Ok(v) => Ok(v),
        Err(e) => r.err(format!("{what} {n}: {e}")),
    }
}

/// A value table: raw value → text.
type ValueTable = Vec<(i64, String)>;
/// What an attribute is on: a message, or a signal of it.
type Target = (u64, Option<String>);

/// An attribute's value as written.
#[derive(Debug, Clone)]
enum AttrValue {
    Num(f64),
    Text(String),
}

/// Parse a DBC.
pub fn parse(text: &str) -> Result<Dbc, DbcError> {
    if text.len() > MAX_BYTES {
        return Err(DbcError {
            line: 0,
            why: format!("{} bytes, more than {MAX_BYTES}", text.len()),
        });
    }
    let mut r = Reader {
        toks: tokens(text)?,
        at: 0,
    };
    let mut dbc = Dbc::default();
    // message raw id → index
    let mut index: BTreeMap<u64, usize> = BTreeMap::new();
    // the names of the VFrameFormat enum, by index
    let mut frame_formats: Vec<String> = Vec::new();
    let mut val_types: Vec<(u64, String, u64)> = Vec::new();
    let mut values: Vec<(u64, String, ValueTable)> = Vec::new();
    let mut attrs: Vec<(String, Option<Target>, AttrValue)> = Vec::new();
    let mut comments: Vec<(u64, Option<String>, String)> = Vec::new();
    while let Some(t) = r.peek().cloned() {
        let Tok::Word(kw) = &t.tok else {
            r.at += 1;
            continue;
        };
        r.at += 1;
        match kw.as_str() {
            "VERSION" => {
                r.string()?;
            }
            "NS_" => {
                // the list of new symbols: indented lines below it
                r.skip_line();
                while r.peek().is_some_and(|t| !t.first || t.indented) {
                    r.at += 1;
                }
            }
            "BS_" => r.skip_line(),
            "BU_" => {
                r.eat(':');
                while let Some(Token {
                    tok: Tok::Word(w),
                    first: false,
                    ..
                }) = r.peek().cloned()
                {
                    dbc.nodes.push(w);
                    r.at += 1;
                }
            }
            "BO_" => {
                let raw = r.uint()?;
                let Some((id, extended)) = message_id(raw) else {
                    return r.err(format!("message id {raw} is not a CAN identifier"));
                };
                let name = r.word()?;
                r.punct(':')?;
                let length = usize::try_from(r.uint()?).unwrap_or(usize::MAX);
                if length > 1785 {
                    return r.err(format!("message {name}: length {length}"));
                }
                let transmitter = r.word()?;
                if dbc.messages.len() >= MAX_MESSAGES {
                    return r.err(format!("more than {MAX_MESSAGES} messages"));
                }
                index.insert(raw, dbc.messages.len());
                dbc.messages.push(Message {
                    id,
                    extended,
                    name,
                    length,
                    transmitter,
                    signals: Vec::new(),
                    cycle_ms: None,
                    frame_format: None,
                    comment: String::new(),
                });
            }
            "SG_" => {
                let s = signal(&mut r)?;
                let Some(m) = dbc.messages.last_mut() else {
                    return r.err("a signal before any message");
                };
                if m.signals.len() >= MAX_SIGNALS {
                    return r.err(format!(
                        "message {}: more than {MAX_SIGNALS} signals",
                        m.name
                    ));
                }
                m.signals.push(s);
            }
            "SG_MUL_VAL_" => {
                return Err(DbcError {
                    line: t.line,
                    why: "extended multiplexing (SG_MUL_VAL_) is not supported".into(),
                })
            }
            "VAL_" => {
                let id = r.uint()?;
                let sig = r.word()?;
                let mut table = Vec::new();
                while !r.peek().is_some_and(|t| t.tok == Tok::Punct(';')) {
                    if r.peek().is_none() {
                        return r.err("VAL_ without ';'");
                    }
                    let n = r.int()?;
                    let text = r.string()?;
                    table.push((n, text));
                }
                r.eat(';');
                values.push((id, sig, table));
            }
            "SIG_VALTYPE_" => {
                let id = r.uint()?;
                let sig = r.word()?;
                r.eat(':');
                let ty = r.uint()?;
                r.eat(';');
                val_types.push((id, sig, ty));
            }
            "CM_" => match r.peek().map(|t| t.tok.clone()) {
                Some(Tok::Word(w)) if w == "BO_" => {
                    r.at += 1;
                    let id = r.uint()?;
                    let text = r.string()?;
                    r.eat(';');
                    comments.push((id, None, text));
                }
                Some(Tok::Word(w)) if w == "SG_" => {
                    r.at += 1;
                    let id = r.uint()?;
                    let sig = r.word()?;
                    let text = r.string()?;
                    r.eat(';');
                    comments.push((id, Some(sig), text));
                }
                _ => {
                    dbc.skipped += 1;
                    r.skip_statement();
                }
            },
            "BA_DEF_" => {
                // BA_DEF_ [BO_|SG_|BU_|EV_] "Name" ENUM "a","b";
                if matches!(r.peek().map(|t| &t.tok), Some(Tok::Word(_))) {
                    r.at += 1;
                }
                let name = r.string()?;
                if matches!(r.peek().map(|t| &t.tok), Some(Tok::Word(w)) if w == "ENUM") {
                    r.at += 1;
                    let mut names = Vec::new();
                    while let Some(Tok::Str(s)) = r.peek().map(|t| t.tok.clone()) {
                        names.push(s);
                        r.at += 1;
                        r.eat(',');
                    }
                    if name == "VFrameFormat" {
                        frame_formats = names;
                    }
                }
                r.skip_statement();
            }
            "BA_" => {
                let name = r.string()?;
                let target = match r.peek().map(|t| t.tok.clone()) {
                    Some(Tok::Word(w)) if w == "BO_" => {
                        r.at += 1;
                        Some((r.uint()?, None))
                    }
                    Some(Tok::Word(w)) if w == "SG_" => {
                        r.at += 1;
                        let id = r.uint()?;
                        Some((id, Some(r.word()?)))
                    }
                    // on a node or an environment variable: not used
                    Some(Tok::Word(w)) if w.ends_with('_') => {
                        dbc.skipped += 1;
                        r.skip_statement();
                        continue;
                    }
                    _ => None,
                };
                let value = match r.next() {
                    Some(Tok::Num(n)) => match n.parse::<f64>() {
                        Ok(v) => AttrValue::Num(v),
                        Err(e) => return r.err(format!("{n}: {e}")),
                    },
                    Some(Tok::Str(s)) => AttrValue::Text(s),
                    _ => return r.err("expected an attribute value"),
                };
                r.eat(';');
                attrs.push((name, target, value));
            }
            _ => {
                dbc.skipped += 1;
                r.skip_statement();
            }
        }
    }
    let find = |dbc: &mut Dbc, id: u64, sig: Option<&str>| -> Option<(usize, Option<usize>)> {
        let m = *index.get(&id)?;
        match sig {
            None => Some((m, None)),
            Some(s) => {
                let i = dbc
                    .messages
                    .get(m)?
                    .signals
                    .iter()
                    .position(|x| x.name == s)?;
                Some((m, Some(i)))
            }
        }
    };
    for (id, sig, ty) in val_types {
        if let Some((m, Some(i))) = find(&mut dbc, id, Some(&sig)) {
            if let Some(s) = dbc.messages.get_mut(m).and_then(|m| m.signals.get_mut(i)) {
                s.ty = match ty {
                    1 => ValueType::Float32,
                    2 => ValueType::Float64,
                    _ => s.ty,
                };
            }
        }
    }
    for (id, sig, table) in values {
        if let Some((m, Some(i))) = find(&mut dbc, id, Some(&sig)) {
            if let Some(s) = dbc.messages.get_mut(m).and_then(|m| m.signals.get_mut(i)) {
                s.values = table;
            }
        }
    }
    for (id, sig, text) in comments {
        match find(&mut dbc, id, sig.as_deref()) {
            Some((m, None)) => {
                if let Some(m) = dbc.messages.get_mut(m) {
                    m.comment = text;
                }
            }
            Some((m, Some(i))) => {
                if let Some(s) = dbc.messages.get_mut(m).and_then(|m| m.signals.get_mut(i)) {
                    s.comment = text;
                }
            }
            None => {}
        }
    }
    for (name, target, value) in attrs {
        let num = match &value {
            AttrValue::Num(v) => Some(*v),
            AttrValue::Text(_) => None,
        };
        match (name.as_str(), target) {
            ("ProtocolType", None) => {
                dbc.j1939 = matches!(&value, AttrValue::Text(t) if t == "J1939");
            }
            ("GenMsgCycleTime", Some((id, None))) => {
                if let (Some((m, None)), Some(v)) = (find(&mut dbc, id, None), num) {
                    let ms = wyrm_core::value::whole(v)
                        .ok()
                        .and_then(|v| u32::try_from(v).ok());
                    if let Some(m) = dbc.messages.get_mut(m) {
                        m.cycle_ms = ms.filter(|ms| *ms > 0);
                    }
                }
            }
            ("VFrameFormat", Some((id, None))) => {
                let text = match &value {
                    AttrValue::Text(t) => Some(t.as_str()),
                    AttrValue::Num(v) => wyrm_core::value::whole(*v)
                        .ok()
                        .and_then(|i| usize::try_from(i).ok())
                        .and_then(|i| frame_formats.get(i))
                        .map(String::as_str),
                };
                if let Some((m, None)) = find(&mut dbc, id, None) {
                    if let Some(m) = dbc.messages.get_mut(m) {
                        m.frame_format = text.map(FrameFormat::of);
                    }
                }
            }
            ("GenSigStartValue" | "SPN", Some((id, Some(sig)))) => {
                if let (Some((m, Some(i))), Some(v)) = (find(&mut dbc, id, Some(&sig)), num) {
                    if let Some(s) = dbc.messages.get_mut(m).and_then(|m| m.signals.get_mut(i)) {
                        if name == "SPN" {
                            s.spn = wyrm_core::value::whole(v)
                                .ok()
                                .and_then(|v| u32::try_from(v).ok());
                        } else {
                            s.start_value = Some(v);
                        }
                    }
                }
            }
            _ => dbc.skipped += 1,
        }
    }
    Ok(dbc)
}

/// ` SG_ name [M|m<n>] : start|len@order sign (factor,offset) [min|max] "unit" receivers`
fn signal(r: &mut Reader) -> Result<Signal, DbcError> {
    let name = r.word()?;
    let mux = match r.peek().map(|t| t.tok.clone()) {
        Some(Tok::Word(w)) if w == "M" => {
            r.at += 1;
            Mux::Switch
        }
        Some(Tok::Word(w)) if w.starts_with('m') => {
            r.at += 1;
            let digits = w.trim_start_matches('m');
            if digits.ends_with('M') {
                return r.err("extended multiplexing (m<n>M) is not supported");
            }
            match digits.parse::<u64>() {
                Ok(n) => Mux::Value(n),
                Err(e) => return r.err(format!("multiplexer {w}: {e}")),
            }
        }
        _ => Mux::None,
    };
    r.punct(':')?;
    let start = r.uint()?;
    let start = to_u16(r, start, "start bit")?;
    r.punct('|')?;
    let len = r.uint()?;
    let len = to_u16(r, len, "length")?;
    let (order, signed) = match r.next() {
        Some(Tok::Order(o, s)) => {
            let order = match o {
                '0' => ByteOrder::Big,
                '1' => ByteOrder::Little,
                _ => return r.err(format!("byte order {o}")),
            };
            let signed = match s {
                '+' => false,
                '-' => true,
                _ => return r.err(format!("sign {s}")),
            };
            (order, signed)
        }
        _ => return r.err("expected @<order><sign>"),
    };
    r.punct('(')?;
    let factor = r.number()?;
    r.punct(',')?;
    let offset = r.number()?;
    r.punct(')')?;
    r.punct('[')?;
    let min = r.number()?;
    r.punct('|')?;
    let max = r.number()?;
    r.punct(']')?;
    let unit = r.string()?;
    let mut receivers = Vec::new();
    while let Some(t) = r.peek() {
        if t.first {
            break;
        }
        match t.tok.clone() {
            Tok::Word(w) => receivers.push(w),
            Tok::Punct(',') => {}
            _ => break,
        }
        r.at += 1;
    }
    let ty = if len == 1 && !signed {
        ValueType::Bool
    } else if signed {
        ValueType::Signed
    } else {
        ValueType::Unsigned
    };
    // a one-bit flag with a scale is a number, not a bool
    let ty = if ty == ValueType::Bool && (factor != 1.0 || offset != 0.0) {
        ValueType::Unsigned
    } else {
        ty
    };
    Ok(Signal {
        name,
        mux,
        start,
        len,
        order,
        ty,
        factor,
        offset,
        min,
        max,
        unit,
        receivers,
        values: Vec::new(),
        start_value: None,
        spn: None,
        comment: String::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    pub const SAMPLE: &str = r#"VERSION "1.0"

NS_ :
	NS_DESC_
	CM_
	BA_DEF_

BS_:

BU_: ECU1 Gateway

BO_ 291 EngineData: 8 ECU1
 SG_ Speed : 0|16@1+ (0.01,0) [0|655.35] "km/h" Gateway
 SG_ Temp : 16|8@1- (1,-40) [-40|215] "degC" Gateway
 SG_ Gear : 24|4@1+ (1,0) [0|15] "" Gateway
 SG_ Ok : 28|1@1+ (1,0) [0|1] "" Gateway
 SG_ Pressure : 39|16@0+ (0.1,0) [0|6553.5] "kPa" Gateway,ECU1

BO_ 2364540158 EEC1: 8 ECU1
 SG_ EngineSpeed : 24|16@1+ (0.125,0) [0|8031.875] "rpm" Vector__XXX

BO_ 1024 Muxed: 8 ECU1
 SG_ Page M : 0|8@1+ (1,0) [0|255] "" Gateway
 SG_ A m0 : 8|16@1+ (1,0) [0|65535] "" Gateway
 SG_ B m1 : 8|16@1+ (1,0) [0|65535] "" Gateway

BO_ 1100 Wide: 64 ECU1
 SG_ Level : 0|32@1- (1E-003,0) [0|0] "m" Gateway

CM_ BO_ 291 "Engine values";
CM_ SG_ 291 Speed "Vehicle speed
over two lines";
BA_DEF_ BO_ "GenMsgCycleTime" INT 0 10000;
BA_DEF_ BO_ "VFrameFormat" ENUM "StandardCAN","ExtendedCAN","reserved","J1939PG","reserved","reserved","reserved","reserved","reserved","reserved","reserved","reserved","reserved","reserved","StandardCAN_FD","ExtendedCAN_FD";
BA_DEF_ SG_ "SPN" INT 0 524287;
BA_DEF_DEF_ "GenMsgCycleTime" 0;
BA_ "ProtocolType" "J1939";
BA_ "GenMsgCycleTime" BO_ 291 100;
BA_ "VFrameFormat" BO_ 2364540158 3;
BA_ "VFrameFormat" BO_ 1100 14;
BA_ "SPN" SG_ 2364540158 EngineSpeed 190;
BA_ "GenSigStartValue" SG_ 291 Gear 3;
VAL_ 291 Gear 0 "Neutral" 1 "First" 2 "Second" ;
SIG_VALTYPE_ 1100 Level : 1;
"#;

    #[test]
    fn reads_a_sample() {
        let d = parse(SAMPLE).unwrap();
        assert_eq!(d.nodes, ["ECU1", "Gateway"]);
        assert!(d.j1939);
        assert_eq!(d.messages.len(), 4);
        let e = &d.messages[0];
        assert_eq!(
            (e.id, e.extended, e.length, e.cycle_ms),
            (291, false, 8, Some(100))
        );
        assert_eq!(e.comment, "Engine values");
        let speed = &e.signals[0];
        assert_eq!((speed.start, speed.len, speed.factor), (0, 16, 0.01));
        assert_eq!(speed.unit, "km/h");
        assert_eq!(speed.comment, "Vehicle speed\nover two lines");
        assert_eq!(e.signals[1].ty, ValueType::Signed);
        assert_eq!(e.signals[1].offset, -40.0);
        assert_eq!(e.signals[2].values[1], (1, "First".to_owned()));
        assert_eq!(e.signals[2].start_value, Some(3.0));
        assert_eq!(e.signals[3].ty, ValueType::Bool);
        assert_eq!(e.signals[4].order, ByteOrder::Big);
        assert_eq!(e.signals[4].receivers, ["Gateway", "ECU1"]);
        let eec1 = &d.messages[1];
        assert_eq!((eec1.id, eec1.extended), (0x0CF0_04FE, true));
        assert!(eec1.j1939(d.j1939));
        assert_eq!(eec1.signals[0].spn, Some(190));
        let mux = &d.messages[2];
        assert_eq!(mux.switch(), Some("Page"));
        assert_eq!(mux.signals[2].mux, Mux::Value(1));
        let wide = &d.messages[3];
        assert!(wide.fd());
        assert_eq!(wide.signals[0].ty, ValueType::Float32);
        assert_eq!(wide.signals[0].factor, 0.001);
    }

    #[test]
    fn errors_name_the_line() {
        let e = parse("BO_ 1 A: 8 X\n SG_ S : 0|8@2+ (1,0) [0|1] \"\" X\n").unwrap_err();
        assert_eq!(e.line, 2);
        let e = parse("BO_ 1 A: 8 X\n SG_MUL_VAL_ 1 S M 0-1;\n").unwrap_err();
        assert!(e.why.contains("extended multiplexing"));
        assert!(parse("CM_ \"open").is_err());
        assert!(parse(" SG_ S : 0|8@1+ (1,0) [0|1] \"\" X\n").is_err());
    }
}
