//! DSA DQL compatibility (ADR 0025): the `filter` test syntax as CEL, and a whole DSA text as a
//! WYRM text (`convert_dsa`).
//!
//! Filter: tests separated by spaces all hold (`and`); `$x` is a meta field, `@x` an attribute,
//! `:name`/`:display` the node's name and display, anything else a column (subscribed first). A
//! test without an operator asks that the thing exists. Operators `= == equals is != < <= > >=
//! ~ like contains in anyContains`, logic `and && or || xor ^ not`, parentheses, lists `[…]`,
//! `#"col"` and a bare name on the right side refer to columns. `like` is SQL's: `%` is any
//! text and the whole value must match (DSA matched anywhere).

use std::fmt;

use crate::error::{DsaError, LexError};
use crate::parse::{split_top, Command, OptionKey};

#[derive(Clone, PartialEq)]
enum Tok {
    Word(String),
    Str(String),
    Op(Sign),
    LParen,
    RParen,
    LBracket,
    RBracket,
    Comma,
    Hash,
}

/// A token as an error names it: an operator by its sign (`Op("==")`).
impl fmt::Debug for Tok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Tok::Word(w) => f.debug_tuple("Word").field(w).finish(),
            Tok::Str(s) => f.debug_tuple("Str").field(s).finish(),
            Tok::Op(o) => f.debug_tuple("Op").field(&o.name()).finish(),
            Tok::LParen => f.write_str("LParen"),
            Tok::RParen => f.write_str("RParen"),
            Tok::LBracket => f.write_str("LBracket"),
            Tok::RBracket => f.write_str("RBracket"),
            Tok::Comma => f.write_str("Comma"),
            Tok::Hash => f.write_str("Hash"),
        }
    }
}

wyrm_core::name_enum! {
    /// The operator signs of a filter. The lexer takes the first that begins the text, so the
    /// signs of two characters stand before those of one.
    enum Sign as "filter operator" without codec {
        Same => "==",
        Differs => "!=",
        AtMost => "<=",
        AtLeast => ">=",
        And => "&&",
        Or => "||",
        Matches => "~",
        Less => "<",
        More => ">",
        Equals => "=",
        Xor => "^",
        Not => "!",
    }
}

wyrm_core::name_enum! {
    /// The comparisons a filter writes as a word.
    enum CompareWord as "filter comparison" without codec {
        Equals => "equals",
        Is => "is",
        Like => "like",
        Contains => "contains",
        In => "in",
        AnyContains => "anyContains",
    }
}

wyrm_core::name_enum! {
    /// The logic a filter writes as a word.
    enum LogicWord as "filter logic" without codec {
        And => "and",
        Or => "or",
        Xor => "xor",
    }
}

wyrm_core::name_enum! {
    /// The `:` keys of a node that have a WYRM form.
    enum NodeKey as "node key" without codec {
        Name => ":name",
        Display => ":display",
        DisplayName => ":displayName",
        Path => ":path",
    }
}

/// How a test compares its two sides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Compare {
    Equals,
    Matches,
    Like,
    Contains,
    In,
    AnyContains,
    /// A sign CEL writes the same way: `!=`, `<=`, `>=`, `<`, `>`.
    Sign(Sign),
}

/// How two tests combine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Logic {
    And,
    Or,
    Xor,
}

impl Sign {
    fn compare(self) -> Option<Compare> {
        match self {
            Sign::Same | Sign::Equals => Some(Compare::Equals),
            Sign::Matches => Some(Compare::Matches),
            Sign::Differs | Sign::AtMost | Sign::AtLeast | Sign::Less | Sign::More => {
                Some(Compare::Sign(self))
            }
            Sign::And | Sign::Or | Sign::Xor | Sign::Not => None,
        }
    }

    fn logic(self) -> Option<Logic> {
        match self {
            Sign::And => Some(Logic::And),
            Sign::Or => Some(Logic::Or),
            Sign::Xor => Some(Logic::Xor),
            _ => None,
        }
    }
}

impl From<CompareWord> for Compare {
    fn from(w: CompareWord) -> Self {
        match w {
            CompareWord::Equals | CompareWord::Is => Compare::Equals,
            CompareWord::Like => Compare::Like,
            CompareWord::Contains => Compare::Contains,
            CompareWord::In => Compare::In,
            CompareWord::AnyContains => Compare::AnyContains,
        }
    }
}

impl From<LogicWord> for Logic {
    fn from(w: LogicWord) -> Self {
        match w {
            LogicWord::And => Logic::And,
            LogicWord::Or => Logic::Or,
            LogicWord::Xor => Logic::Xor,
        }
    }
}

fn word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || "$@_:./-".contains(c)
}

fn lex(s: &str) -> Result<Vec<Tok>, DsaError> {
    let cs: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if c.is_whitespace() {
            i += 1;
        } else if matches!(c, '"' | '\'' | '`') {
            let mut j = i + 1;
            let mut t = String::new();
            while j < cs.len() && cs[j] != c {
                t.push(cs[j]);
                j += 1;
            }
            if j >= cs.len() {
                return Err(LexError::Quote.into());
            }
            out.push(Tok::Str(t));
            i = j + 1;
        } else if c == '(' {
            out.push(Tok::LParen);
            i += 1;
        } else if c == ')' {
            out.push(Tok::RParen);
            i += 1;
        } else if c == '[' {
            out.push(Tok::LBracket);
            i += 1;
        } else if c == ']' {
            out.push(Tok::RBracket);
            i += 1;
        } else if c == ',' {
            out.push(Tok::Comma);
            i += 1;
        } else if c == '#' {
            out.push(Tok::Hash);
            i += 1;
        } else if word_char(c) {
            let mut j = i;
            while j < cs.len() && word_char(cs[j]) {
                j += 1;
            }
            out.push(Tok::Word(cs[i..j].iter().collect()));
            i = j;
        } else {
            let two: String = cs[i..(i + 2).min(cs.len())].iter().collect();
            let op = Sign::ALL
                .iter()
                .copied()
                .find(|o| two.starts_with(o.name()))
                .ok_or(DsaError::NotFilter(c))?;
            out.push(Tok::Op(op));
            i += op.name().len();
        }
    }
    Ok(out)
}

struct P {
    toks: Vec<Tok>,
    i: usize,
    cols: Vec<String>,
}

fn cel_str(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

impl P {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.i)
    }

    fn next(&mut self) -> Option<Tok> {
        let t = self.toks.get(self.i).cloned();
        self.i += 1;
        t
    }

    fn col(&mut self, name: &str) -> String {
        if !self.cols.iter().any(|c| c == name) {
            self.cols.push(name.to_owned());
        }
        format!("({0} in row ? row[{0}] : null)", cel_str(name))
    }

    /// A key on the left side as a CEL value.
    fn key(&mut self, k: &str) -> String {
        if let Some(f) = k.strip_prefix('$') {
            return match f {
                "type" | "unit" | "writable" | "is" | "display" => f.to_owned(),
                "name" => "display".to_owned(),
                _ => "null".to_owned(),
            };
        }
        if let Some(a) = k.strip_prefix('@') {
            return format!("({0} in attr ? attr[{0}] : null)", cel_str(a));
        }
        match NodeKey::from_name(k) {
            Some(NodeKey::Name) => "name".into(),
            Some(NodeKey::Display | NodeKey::DisplayName) => "display".into(),
            Some(NodeKey::Path) => "path".into(),
            // other DSA `:` keys were the requester's own attributes: none here
            None if k.starts_with(':') => "null".into(),
            None => self.col(k),
        }
    }

    /// The test that a key exists.
    fn exists(&mut self, k: &str) -> String {
        if k.starts_with('$') {
            return format!("{} != null", self.key(k));
        }
        if let Some(a) = k.strip_prefix('@') {
            return format!("{} in attr", cel_str(a));
        }
        if k.starts_with(':') {
            return NodeKey::from_name(k).is_some().to_string();
        }
        format!("{} != null", self.col(k))
    }

    fn value(&mut self) -> Result<String, DsaError> {
        match self.next() {
            Some(Tok::Str(s)) => Ok(cel_str(&s)),
            Some(Tok::Hash) => match self.next() {
                Some(Tok::Str(s)) => Ok(self.col(&s)),
                _ => Err(DsaError::HashName),
            },
            Some(Tok::LBracket) => {
                let mut items = Vec::new();
                loop {
                    if self.peek() == Some(&Tok::RBracket) {
                        self.next();
                        break;
                    }
                    items.push(self.value()?);
                    match self.next() {
                        Some(Tok::Comma) => {}
                        Some(Tok::RBracket) => break,
                        _ => return Err(DsaError::ListEnd),
                    }
                }
                Ok(format!("[{}]", items.join(", ")))
            }
            Some(Tok::Word(w)) => Ok(match w.as_str() {
                "null" | "nil" => "null".into(),
                "true" | "false" => w,
                _ if w.parse::<i64>().is_ok() => w,
                _ if w.parse::<f64>().is_ok() => {
                    let f: f64 = w.parse().unwrap_or(0.0);
                    format!("{f:?}")
                }
                _ if self.peek() == Some(&Tok::LParen) => self.call(&w)?,
                _ => self.key(&w),
            }),
            t => Err(DsaError::NoValue(format!("{t:?}"))),
        }
    }

    fn call(&mut self, f: &str) -> Result<String, DsaError> {
        self.next();
        let mut args = Vec::new();
        loop {
            if self.peek() == Some(&Tok::RParen) {
                self.next();
                break;
            }
            args.push(self.value()?);
            match self.next() {
                Some(Tok::Comma) => {}
                Some(Tok::RParen) => break,
                _ => return Err(DsaError::ArgsEnd(f.to_owned())),
            }
        }
        Ok(format!("{f}({})", args.join(", ")))
    }

    fn compare(&mut self) -> Result<String, DsaError> {
        let left = match self.next() {
            Some(Tok::Word(w)) if self.peek() == Some(&Tok::LParen) => self.call(&w)?,
            Some(Tok::Word(w)) => w,
            Some(Tok::Str(s)) => s,
            t => return Err(DsaError::NoTest(format!("{t:?}"))),
        };
        let op = match self.peek() {
            Some(Tok::Op(o)) => o.compare(),
            Some(Tok::Word(w)) => CompareWord::from_name(w).map(Compare::from),
            _ => None,
        };
        let Some(op) = op else {
            return Ok(format!("({})", self.exists(&left)));
        };
        self.next();
        let l = if left.contains('(') {
            left
        } else {
            self.key(&left)
        };
        let r = self.value()?;
        Ok(format!(
            "({})",
            match op {
                Compare::Equals => format!("{l} == {r}"),
                Compare::Matches => format!("string({l}).matches({r})"),
                Compare::Like => {
                    let pat = r.trim_matches('"');
                    let mut re = String::from("^");
                    for c in pat.chars() {
                        if c == '%' {
                            re.push_str(".*");
                        } else if c.is_ascii_alphanumeric() || c == ' ' {
                            re.push(c);
                        } else {
                            re.push('\\');
                            re.push('\\');
                            re.push(c);
                        }
                    }
                    re.push('$');
                    format!("string({l}).matches(\"{re}\")")
                }
                Compare::Contains => format!("{l}.contains({r})"),
                Compare::In => format!("{l} in {r}"),
                Compare::AnyContains => format!("{l}.exists(e, e.contains({r}))"),
                Compare::Sign(o) => format!("{l} {o} {r}"),
            }
        ))
    }

    fn unary(&mut self) -> Result<String, DsaError> {
        match self.peek() {
            Some(Tok::Word(w)) if w == "not" => {
                self.next();
                Ok(format!("!({})", self.unary()?))
            }
            Some(Tok::Op(Sign::Not)) => {
                self.next();
                Ok(format!("!({})", self.unary()?))
            }
            Some(Tok::LParen) => {
                self.next();
                let e = self.expr()?;
                match self.next() {
                    Some(Tok::RParen) => Ok(format!("({e})")),
                    _ => Err(DsaError::Unclosed),
                }
            }
            _ => self.compare(),
        }
    }

    /// `a [logic b]…`, left to right as DSA's grammar (right-nested, no precedence).
    fn logical(&mut self) -> Result<String, DsaError> {
        let left = self.unary()?;
        let op = match self.peek() {
            Some(Tok::Word(w)) => LogicWord::from_name(w).map(Logic::from),
            Some(Tok::Op(o)) => o.logic(),
            _ => None,
        };
        let Some(op) = op else {
            return Ok(left);
        };
        self.next();
        let right = self.logical()?;
        Ok(match op {
            Logic::And => format!("({left} && {right})"),
            Logic::Or => format!("({left} || {right})"),
            Logic::Xor => format!("({left} != {right})"),
        })
    }

    /// Tests side by side: all hold.
    fn expr(&mut self) -> Result<String, DsaError> {
        let mut parts = vec![self.logical()?];
        while !matches!(self.peek(), None | Some(Tok::RParen)) {
            parts.push(self.logical()?);
        }
        Ok(parts.join(" && "))
    }
}

/// A DSA filter as CEL, and the columns it reads (to subscribe them first).
pub fn filter_to_cel(text: &str) -> Result<(String, Vec<String>), DsaError> {
    let mut p = P {
        toks: lex(text)?,
        i: 0,
        cols: Vec::new(),
    };
    if p.toks.is_empty() {
        return Err(DsaError::NoTests);
    }
    let e = p.expr()?;
    if p.i < p.toks.len() {
        return Err(DsaError::Unopened);
    }
    Ok((e, p.cols))
}

/// A DSA path (`/downstream/System/*`, `?`) as a WYRM pattern under `wy/<site>`.
fn dsa_path(path: &str, site: &str) -> Result<String, DsaError> {
    let p = path.trim();
    if p == "*" || p == "/*" || p == "/" {
        return Ok(format!("wy/{site}/downstream/**"));
    }
    let p = p.strip_prefix('/').unwrap_or(p);
    let segs = p
        .split('/')
        .map(|s| match s {
            "?" => Ok("*".to_owned()),
            "*" => Ok("**".to_owned()),
            s if s.contains(['*', '?']) => Err(DsaError::WildcardInside(s.to_owned())),
            s => Ok(s.to_owned()),
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(format!("wy/{site}/{}", segs.join("/")))
}

/// A whole DSA DQL text as a WYRM text for site `site`.
pub fn convert(text: &str, site: &str) -> Result<String, DsaError> {
    if site.is_empty() || site.contains('/') {
        return Err(DsaError::Site);
    }
    let mut out = Vec::new();
    for (i, part) in split_top(text, '|')?.iter().enumerate() {
        let part = part.trim();
        let (cmd, arg) = part
            .split_once(char::is_whitespace)
            .map(|(c, a)| (c, a.trim()))
            .unwrap_or((part, ""));
        let err = |e: DsaError| DsaError::Stage(i + 1, Box::new(e));
        let stage = match Command::from_name(&cmd.to_ascii_lowercase()) {
            Some(Command::List | Command::Lista) => {
                let mut ps = Vec::new();
                for p in split_top(arg, ',')? {
                    let p = p.trim();
                    ps.push(if p.eq_ignore_ascii_case("brokers") {
                        format!("sites wy/{site}")
                    } else {
                        dsa_path(p, site).map_err(err)?
                    });
                }
                format!("list {}", ps.join(", "))
            }
            Some(Command::Path) => format!("path {}", dsa_path(arg, site).map_err(err)?),
            Some(Command::Sublist) => {
                let rel = dsa_path(arg, site).map_err(err)?;
                let rel = rel
                    .strip_prefix(&format!("wy/{site}/"))
                    .unwrap_or(&rel)
                    .to_owned();
                format!("sublist ./{rel}")
            }
            Some(Command::Invoke) => {
                let open = arg.find('(').ok_or_else(|| err(DsaError::InvokeForm))?;
                let (target, params) = arg.split_at(open);
                let target = target.trim();
                let wyrm = match target.rsplit_once('/') {
                    Some((node, action)) if target.starts_with('/') => {
                        let node = dsa_path(node, site).map_err(err)?;
                        format!("{node}/~act/{action}")
                    }
                    Some((node, action)) => format!("{node}/~act/{action}"),
                    None => target.to_owned(),
                };
                format!("invoke {wyrm}{params}")
            }
            Some(Command::Option) => {
                let kept: Vec<String> = arg
                    .split_whitespace()
                    .filter_map(|kv| {
                        let k = kv.split('=').next().unwrap_or("");
                        match OptionKey::from_name(k) {
                            Some(
                                OptionKey::TraverseBrokers
                                | OptionKey::BrokersIncludeQuarantine
                                | OptionKey::ListActions
                                | OptionKey::Qos,
                            ) => None,
                            Some(OptionKey::InvokeAllowNullDsa) => {
                                Some(kv.replacen(k, OptionKey::InvokeAllowNull.name(), 1))
                            }
                            _ => Some(kv.to_owned()),
                        }
                    })
                    .collect();
                if kept.is_empty() {
                    continue;
                }
                format!("option {}", kept.join(" "))
            }
            _ => part.to_owned(),
        };
        out.push(stage);
    }
    Ok(out.join(" | "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_become_cel() {
        let (c, cols) = filter_to_cel(r#"$type="number" @unit!="%""#).unwrap();
        assert_eq!(
            c,
            r#"(type == "number") && (("unit" in attr ? attr["unit"] : null) != "%")"#
        );
        assert!(cols.is_empty());
        let (c, cols) = filter_to_cel("$type").unwrap();
        assert_eq!(c, "(type != null)");
        assert!(cols.is_empty());
        let (c, _) = filter_to_cel("@mytag").unwrap();
        assert_eq!(c, r#"("mytag" in attr)"#);
        let (c, cols) = filter_to_cel("value >= 20 and not (:name like 'Temp%')").unwrap();
        assert_eq!(cols, vec!["value"]);
        assert!(c.contains(">= 20") && c.contains("!("), "{c}");
        assert!(c.contains(r#"matches("^Temp.*$")"#), "{c}");
        assert!(filter_to_cel("value >").is_err());
        assert!(filter_to_cel("(a").is_err());
        assert!(filter_to_cel("").is_err());
    }

    #[test]
    fn dsa_texts_convert() {
        assert_eq!(
            convert(
                "list /downstream/System/* | filter $type | subscribe :name value",
                "s"
            )
            .unwrap(),
            "list wy/s/downstream/System/** | filter $type | subscribe :name value"
        );
        assert_eq!(
            convert("list brokers | sublist /downstream/?", "c").unwrap(),
            "list sites wy/c | sublist ./downstream/*"
        );
        assert_eq!(
            convert(
                "list /downstream/System | filter :metric | subscribe | invoke /downstream/MongoDB/local/SystemValues/publish(Path=%path, Value=%value)",
                "s"
            )
            .unwrap(),
            "list wy/s/downstream/System | filter :metric | subscribe | invoke wy/s/downstream/MongoDB/local/SystemValues/~act/publish(Path=%path, Value=%value)"
        );
        assert_eq!(
            convert("option traverseBrokers=true | list *", "s").unwrap(),
            "list wy/s/downstream/**"
        );
        assert!(convert("list /downstream/ahu*", "s").is_err());
    }
}
