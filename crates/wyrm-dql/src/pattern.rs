//! Key patterns of `list` and `sublist`: Zenoh key-expression wildcards over full keys
//! (`wy/<site>/…`). `*` is one segment, `**` any number of segments (at least one at the end).
//! A pattern without a wildcard lists the children of that node (DSA `list /x`).

use wyrm_core::keyspace;

use wyrm_link_api::Dot;

use crate::error::{KeyError, PatternError, ResolveError};

/// One segment of a pattern.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Seg {
    Lit(String),
    /// `*`: one segment.
    Star,
    /// `**`: zero or more segments (rows are always strictly below the pattern's top).
    DStar,
}

/// A pattern anchored at its top: the longest fixed prefix, the node whose children are listed
/// first. Rows match `segs` relative to `top`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pattern {
    pub top: String,
    pub segs: Vec<Seg>,
}

/// One segment of a pattern; a text that is no key segment is given back with why.
fn seg_of(s: &str) -> Result<Seg, (String, keyspace::KeyError)> {
    match s {
        "*" => Ok(Seg::Star),
        "**" => Ok(Seg::DStar),
        _ => {
            keyspace::validate_segment(s).map_err(|e| (s.to_owned(), e))?;
            Ok(Seg::Lit(s.to_owned()))
        }
    }
}

/// A full node key: `wy/<site>/<section>…`, plain segments.
pub fn check_key(key: &str) -> Result<(), KeyError> {
    let parts: Vec<&str> = key.split('/').collect();
    if parts.len() < 3 || parts[0] != keyspace::ROOT {
        return Err(KeyError::NotFull(key.to_owned()));
    }
    for p in &parts {
        keyspace::validate_segment(p).map_err(|error| KeyError::Seg {
            key: key.to_owned(),
            seg: (*p).to_owned(),
            error,
        })?;
    }
    Ok(())
}

impl Pattern {
    /// A full pattern: `wy/<site>/<section>[/…]` with `*`/`**` after the site and section.
    pub fn parse(text: &str) -> Result<Self, PatternError> {
        let text = text.trim().trim_end_matches('/');
        let parts: Vec<&str> = text.split('/').collect();
        if parts.len() < 3 || parts[0] != keyspace::ROOT {
            return Err(PatternError::NotFull(text.to_owned()));
        }
        let segs = parts
            .iter()
            .map(|p| seg_of(p))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|(seg, error)| PatternError::Seg {
                text: text.to_owned(),
                seg,
                error,
            })?;
        if segs[..3].iter().any(|s| !matches!(s, Seg::Lit(_))) {
            return Err(PatternError::Wildcard(text.to_owned()));
        }
        Ok(Self::anchored(segs))
    }

    /// A pattern relative to a row (`sublist`): `./*`, `**`, `a/*`, `a/b`.
    pub fn relative(text: &str) -> Result<Vec<Seg>, PatternError> {
        let text = text.trim().trim_start_matches("./").trim_end_matches('/');
        if text.is_empty() || Dot::from_name(text) == Some(Dot::This) {
            return Err(PatternError::NoRelative);
        }
        text.split('/')
            .map(|p| {
                if Dot::from_name(p).is_some() {
                    Err(PatternError::Above(text.to_owned()))
                } else {
                    seg_of(p).map_err(|(seg, error)| PatternError::RelativeSeg { seg, error })
                }
            })
            .collect()
    }

    /// `segs` (a relative pattern) below `base`.
    pub fn below(base: &str, segs: &[Seg]) -> Self {
        let mut all: Vec<Seg> = base.split('/').map(|s| Seg::Lit(s.to_owned())).collect();
        all.extend(segs.iter().cloned());
        Self::anchored(all)
    }

    fn anchored(all: Vec<Seg>) -> Self {
        // the literal head is the top; the rest (from the first wildcard) the segments
        let lits: Vec<&str> = all
            .iter()
            .map_while(|s| match s {
                Seg::Lit(l) => Some(l.as_str()),
                _ => None,
            })
            .collect();
        let top = lits.join("/");
        let mut segs = match all.get(lits.len()..) {
            // no wildcard: the node's children
            Some([]) | None => vec![Seg::Star],
            Some(rest) => rest.to_vec(),
        };
        // `**/**` is `**`
        segs.dedup_by(|a, b| *a == Seg::DStar && *b == Seg::DStar);
        Self { top, segs }
    }

    /// `rel`: the segments of a key below `top`.
    pub fn matches(&self, rel: &[&str]) -> bool {
        !rel.is_empty() && full(&self.segs, rel)
    }

    /// Some key below `rel` (one or more segments more) could match: list `rel`'s children.
    pub fn may_descend(&self, rel: &[&str]) -> bool {
        prefix(&self.segs, rel)
    }

    /// The segments of `key` below `top`; `None` when `key` is not below it.
    pub fn rel<'a>(&self, key: &'a str) -> Option<Vec<&'a str>> {
        let rest = key.strip_prefix(&self.top)?;
        if rest.is_empty() {
            return Some(Vec::new());
        }
        let rest = rest.strip_prefix('/')?;
        Some(rest.split('/').collect())
    }

    /// The deepest level a match can have below `top`; `None` with `**`.
    pub fn depth(&self) -> Option<usize> {
        (!self.segs.contains(&Seg::DStar)).then_some(self.segs.len())
    }
}

fn full(p: &[Seg], r: &[&str]) -> bool {
    match p.first() {
        None => r.is_empty(),
        Some(Seg::DStar) => full(&p[1..], r) || (!r.is_empty() && full(p, &r[1..])),
        Some(_) if r.is_empty() => false,
        Some(Seg::Star) => full(&p[1..], &r[1..]),
        Some(Seg::Lit(l)) => l == r[0] && full(&p[1..], &r[1..]),
    }
}

/// `p` matches `r` followed by one or more segments.
fn prefix(p: &[Seg], r: &[&str]) -> bool {
    match p.first() {
        None => false,
        Some(_) if r.is_empty() => true,
        Some(Seg::DStar) => prefix(&p[1..], r) || prefix(p, &r[1..]),
        Some(Seg::Star) => prefix(&p[1..], &r[1..]),
        Some(Seg::Lit(l)) => l == r[0] && prefix(&p[1..], &r[1..]),
    }
}

/// A node named relative to a row: a full key (`wy/…`) as it is, else `.`, `..` and plain
/// segments from `row`. The result stays a full key of the same site.
pub fn resolve(row: &str, target: &str) -> Result<String, ResolveError> {
    let target = target.trim();
    if target.starts_with("wy/") {
        check_key(target)?;
        return Ok(target.to_owned());
    }
    let mut parts: Vec<&str> = row.split('/').collect();
    for p in target.split('/') {
        match Dot::from_name(p) {
            Some(Dot::This) => {}
            Some(Dot::Up) => {
                parts.pop();
            }
            None if p.is_empty() => {}
            None => parts.push(p),
        }
    }
    let key = parts.join("/");
    if key.split('/').count() < 3 || !key.starts_with("wy/") {
        return Err(ResolveError::Leaves {
            target: target.to_owned(),
            row: row.to_owned(),
        });
    }
    check_key(&key).map_err(|error| ResolveError::Below {
        target: target.to_owned(),
        row: row.to_owned(),
        error: Box::new(error),
    })?;
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rel(s: &str) -> Vec<&str> {
        s.split('/').collect()
    }

    #[test]
    fn tops_and_matches() {
        let p = Pattern::parse("wy/s/downstream/plc/**").unwrap();
        assert_eq!(p.top, "wy/s/downstream/plc");
        assert!(p.matches(&rel("a")) && p.matches(&rel("a/b/c")));
        assert!(!p.matches(&[]));
        assert!(p.may_descend(&rel("a/b")));

        let p = Pattern::parse("wy/s/downstream/plc").unwrap();
        assert_eq!(p.segs, vec![Seg::Star]);
        assert!(p.matches(&rel("a")) && !p.matches(&rel("a/b")));
        assert!(p.may_descend(&[]) && !p.may_descend(&rel("a")));

        let p = Pattern::parse("wy/s/downstream/*/line1/*/fan").unwrap();
        assert_eq!(p.top, "wy/s/downstream");
        assert!(p.matches(&rel("plc1/line1/ahu1/fan")));
        assert!(!p.matches(&rel("plc1/line2/ahu1/fan")));
        assert!(p.may_descend(&rel("plc1/line1")));
        assert!(!p.may_descend(&rel("plc1/line2")));
        assert!(!p.may_descend(&rel("plc1/line1/ahu1/fan")));
        assert_eq!(p.depth(), Some(4));

        let p = Pattern::parse("wy/s/downstream/**/temp").unwrap();
        assert!(p.matches(&rel("temp")) && p.matches(&rel("a/b/temp")));
        assert!(!p.matches(&rel("a/temp/x")));
        assert!(p.may_descend(&rel("a/temp")));

        for bad in [
            "downstream/x",
            "wy/*/downstream",
            "wy/s/**",
            "wy/s/a b",
            "wy/s",
        ] {
            assert!(Pattern::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn relative_patterns_and_keys() {
        let p = Pattern::below("wy/s/downstream/plc", &Pattern::relative("./*").unwrap());
        assert_eq!(p.top, "wy/s/downstream/plc");
        assert!(p.matches(&rel("x")));
        assert!(Pattern::relative("../x").is_err());
        assert!(resolve("wy/s/downstream/plc/p1", "./~x").is_err());
        assert_eq!(
            resolve("wy/s/downstream/plc/p1", "../sp").unwrap(),
            "wy/s/downstream/plc/sp"
        );
        assert_eq!(
            resolve("wy/s/downstream/p", ".").unwrap(),
            "wy/s/downstream/p"
        );
        assert_eq!(
            resolve("wy/s/downstream/p", "wy/t/storage/x").unwrap(),
            "wy/t/storage/x"
        );
        assert!(resolve("wy/s/downstream", "../..").is_err());
    }
}
