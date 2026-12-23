//! What a flow may read (ADR 0040 §1, spec 06 0.2.22).
//!
//! The engine reads through the broker's own session, which no ACL sees. So every key a flow
//! reads is approved when it is deployed: a static key as before (security review FLOW-1), and
//! a key that arrives on a port (`subscribe.in.key`) through a **scope**, a key expression in
//! the node's config (`key_scope`). The deployer must read all of the scope; `watch` and
//! `preview` ask the same of their caller. At run time [`Scope::admit`] refuses every value
//! that is not one concrete key inside the scope and inside this site's `downstream`,
//! `dataflows` or `storage`.
//!
//! A flow also reads the sites below its broker (ADR 0075, amendment 2026-12-23): the same
//! three sections there and `sys`. The broker already reads them (ADR 0015); the deployer must
//! hold read on the key there, and `config` on a key of `sys`. The engine refuses a site that
//! is not below its broker ([`place`] gives the site of a key).

use crate::def::FlowDef;
use std::time::Duration;
use wyrm_core::Value;
use zenoh::key_expr::{keyexpr, OwnedKeyExpr};

wyrm_core::name_enum! {
    /// The site sections a flow reads.
    pub enum Section as "section" without codec {
        Downstream => "downstream",
        Dataflows => "dataflows",
        Storage => "storage",
    }
}
/// Longest key a port may bring, bytes.
pub const MAX_KEY: usize = 512;
/// Two changes of a dynamic key are at least this far apart; the latest value wins.
pub const RESUBSCRIBE: Duration = Duration::from_millis(100);

/// `downstream/x` → `wy/<site>/downstream/x`; an absolute `wy/…` key is kept.
pub fn full_key(site: &str, k: &str) -> String {
    if k.starts_with("wy/") {
        k.to_owned()
    } else {
        format!("wy/{site}/{}", k.trim_start_matches('/'))
    }
}

/// Whether `full` is one of this site's sections or a key below one.
pub fn in_sections(site: &str, full: &str) -> bool {
    Section::ALL.iter().any(|s| {
        full.strip_prefix(&format!("wy/{site}/{}", s.name()))
            .is_some_and(|r| r.is_empty() || r.starts_with('/'))
    })
}

/// The section of a site below that a flow reads besides [`Section`].
pub const SYS: &str = "sys";

/// The site and the section of a full key `wy/<site>/<section>[/…]`, both written out (no
/// wildcard in either).
pub fn place(full: &str) -> Option<(&str, &str)> {
    let mut parts = full.strip_prefix("wy/")?.split('/');
    let (site, section) = (parts.next()?, parts.next()?);
    let literal = |s: &str| !s.is_empty() && !s.contains(['*', '$']);
    (literal(site) && literal(section)).then_some((site, section))
}

/// Whether `full` is a key a flow of `site` reads by its place: a section of `site`
/// ([`in_sections`]), or a section or `sys` of another site. Whether that site is below the
/// broker is the engine's check.
pub fn readable(site: &str, full: &str) -> bool {
    match place(full) {
        Some((d, _)) if d == site => in_sections(site, full),
        Some((_, section)) => section == SYS || Section::from_name(section).is_some(),
        None => false,
    }
}

/// The level a reader of `full` holds on it: `config` on `sys` of a site below (only an
/// administrator reads `sys`), `read` on everything else.
pub fn read_level(full: &str) -> wyrm_core::Perm {
    match place(full) {
        Some((_, SYS)) => wyrm_core::Perm::Config,
        _ => wyrm_core::Perm::Read,
    }
}

/// Why a scope of a config is none.
#[derive(Debug, thiserror::Error)]
pub enum ScopeError {
    /// It names something outside this site's sections; holds the site and the full key.
    #[error(
        "a scope lies in this site's downstream, dataflows or storage \
         (wy/{site}/downstream/…), or in those or sys of a site below, not {full}"
    )]
    Outside { site: String, full: String },
    #[error("not a key expression: {}", reason(.0))]
    KeyExpr(#[source] zenoh::Error),
}

/// What a zenoh error says, without the source file and line it ends with (a path of the
/// machine that built the broker).
fn reason(e: &zenoh::Error) -> String {
    let text = e.to_string();
    match text.rsplit_once(" at ") {
        Some((said, at)) if at.contains(".rs:") => said.to_owned(),
        _ => text,
    }
}

/// Why a key from a port is not read.
#[derive(Debug, thiserror::Error)]
pub enum AdmitError {
    #[error("the key is not a text")]
    NotText,
    #[error("the key is empty")]
    Empty,
    #[error("the key is longer than {} bytes", MAX_KEY)]
    Long,
    #[error("not a concrete key: {0}")]
    NotConcrete(#[source] wyrm_core::keyspace::KeyError),
    #[error("the key is outside this site's downstream, dataflows and storage, and outside a site below")]
    OutsideSections,
    #[error("not a key: {}", reason(.0))]
    Key(#[source] zenoh::Error),
    /// Holds the scope as the config writes it.
    #[error("the key is outside the scope {0}")]
    OutsideScope(String),
    /// A value its typed decoder refused where no variant above says it.
    #[error(transparent)]
    Field(wyrm_core::decode::DecodeError),
}

/// The keys a dynamic field may name.
#[derive(Debug, Clone)]
pub struct Scope {
    site: String,
    written: String,
    pattern: OwnedKeyExpr,
}

impl Scope {
    /// `written`: a key expression as in the config, relative to `wy/<site>/` or absolute. It
    /// must lie inside one section of this site, or one section or `sys` of another site
    /// ([`readable`]): the site and the section are literal, so no wildcard of the scope can
    /// reach this site's `sys`, `pub` or `upstream`, or a second site.
    pub fn new(site: &str, written: &str) -> Result<Self, ScopeError> {
        let full = full_key(site, written);
        if !readable(site, &full) {
            return Err(ScopeError::Outside {
                site: site.to_owned(),
                full,
            });
        }
        let pattern = OwnedKeyExpr::new(full.as_str()).map_err(ScopeError::KeyExpr)?;
        Ok(Self {
            site: site.to_owned(),
            written: written.to_owned(),
            pattern,
        })
    }

    /// Whether `written` is a scope of some site: what a node checks by itself, before the
    /// compiler checks it for the site it runs on.
    pub fn check(written: &str) -> Result<(), ScopeError> {
        let site = written
            .strip_prefix("wy/")
            .and_then(|r| r.split('/').next())
            .unwrap_or("<site>");
        // the site it names may be the flow's own or one below it; `sys` is a scope only of
        // a site below, and the compiler refuses it on the flow's own site
        match Self::new(site, written) {
            Ok(_) => Ok(()),
            Err(e) => match Self::new("<site>", written) {
                Ok(_) => Ok(()),
                Err(_) => Err(e),
            },
        }
    }

    /// The scope as a full key expression: what the deployer must read.
    pub fn full(&self) -> &str {
        self.pattern.as_str()
    }

    /// The full key that `v` names, or why it is refused. A dynamic key is a text, one
    /// concrete node key (every segment `[A-Za-z0-9_.-]+`, so no wildcard, no `~` suffix,
    /// no empty segment), inside this site's sections and inside the scope.
    pub fn admit(&self, v: &Value) -> Result<String, AdmitError> {
        let k = wyrm_core::decode::item::<String>("key", v.clone()).map_err(|e| {
            if crate::decode::wrong_type(&e) {
                AdmitError::NotText
            } else {
                AdmitError::Field(e)
            }
        })?;
        if k.is_empty() {
            return Err(AdmitError::Empty);
        }
        if k.len() > MAX_KEY {
            return Err(AdmitError::Long);
        }
        let full = full_key(&self.site, &k);
        wyrm_core::keyspace::validate_path(&full).map_err(AdmitError::NotConcrete)?;
        if !readable(&self.site, &full) {
            return Err(AdmitError::OutsideSections);
        }
        let ke = keyexpr::new(full.as_str()).map_err(AdmitError::Key)?;
        if !self.pattern.includes(ke) {
            return Err(AdmitError::OutsideScope(self.written.clone()));
        }
        Ok(full)
    }
}

/// One thing a definition reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Read {
    pub node: String,
    /// The config key that names it (`key`, `key_scope`, …).
    pub param: &'static str,
    /// As written in the config.
    pub key: String,
    /// A scope (a key expression for a dynamic field), not a static key.
    pub scope: bool,
    /// The node lists the children of what it names (`list_children`): whoever may read the
    /// flow must read `<key>/*` too, as the rows show each child's name, type and unit.
    pub children: bool,
}

/// The children of `full` (a key or a scope) as a key expression in canonical form
/// (`a/**` → `a/*/**`).
pub fn children_of(full: &str) -> Option<String> {
    OwnedKeyExpr::autocanonize(format!("{full}/*"))
        .ok()
        .map(|k| k.as_str().to_owned())
}

/// Every static key and every scope the nodes of `def` read.
pub fn reads(def: &FlowDef) -> Vec<Read> {
    let mut out = Vec::new();
    for (id, n) in &def.nodes {
        for (field, scope) in crate::nodes::read_fields(&n.ty) {
            for (param, is_scope) in [(*field, false), (*scope, true)] {
                if let Some(key) = crate::nodes::text_field(&n.cfg, param) {
                    out.push(Read {
                        node: id.clone(),
                        param,
                        key,
                        scope: is_scope,
                        children: n.ty == "list_children",
                    });
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scope_lies_in_the_sites_sections() {
        assert!(Scope::new("s", "downstream/modbus/line1/**").is_ok());
        assert!(Scope::new("s", "wy/s/storage/**").is_ok());
        assert!(Scope::new("s", "dataflows/*/nodes/*").is_ok());
        for bad in [
            "sys/**",
            "**",
            "wy/other/upstream/**",
            "wy/other/pub/**",
            "wy/other",
            "wy/*/downstream/**",
            "wy/other/s*/**",
            "wy/s/down*/**",
            "upstream/x/**",
            "downstreamx/**",
            "pub/**",
        ] {
            assert!(Scope::new("s", bad).is_err(), "{bad}");
        }
        // a site below: the same sections and `sys` (the engine checks that it is below)
        for ok in [
            "wy/d/downstream/**",
            "wy/d/storage/a/*",
            "wy/d/sys/links/*",
            "wy/d/dataflows/**",
        ] {
            assert!(Scope::new("s", ok).is_ok(), "{ok}");
        }
        assert_eq!(place("wy/d/sys/links/x"), Some(("d", "sys")));
        assert_eq!(read_level("wy/d/sys/links/x"), wyrm_core::Perm::Config);
        assert_eq!(read_level("wy/d/downstream/x"), wyrm_core::Perm::Read);
        // a scope of a site below admits that site's keys only
        let low = Scope::new("s", "wy/d/downstream/m/**").unwrap();
        assert!(low.admit(&Value::from("wy/d/downstream/m/p")).is_ok());
        assert!(low.admit(&Value::from("downstream/m/p")).is_err());
        assert!(low.admit(&Value::from("wy/e/downstream/m/p")).is_err());
        // not a key expression
        assert!(Scope::new("s", "downstream//x").is_err());
        assert!(Scope::new("s", "downstream/a**").is_err());
    }

    #[test]
    fn a_dynamic_key_is_one_concrete_key_inside_the_scope() {
        let sc = Scope::new("s", "downstream/modbus/line1/**").unwrap();
        let ok = |k: &str| sc.admit(&Value::from(k));
        assert_eq!(
            ok("downstream/modbus/line1/t1").unwrap(),
            "wy/s/downstream/modbus/line1/t1"
        );
        assert_eq!(
            ok("wy/s/downstream/modbus/line1/a/b").unwrap(),
            "wy/s/downstream/modbus/line1/a/b"
        );
        for (bad, why) in [
            ("downstream/modbus/line2/t1", "outside the scope"),
            ("downstream/modbus/line1/*", "not a concrete key"),
            ("downstream/modbus/line1/**", "not a concrete key"),
            ("downstream/modbus/line1/$*", "not a concrete key"),
            ("downstream/modbus/line1/t1/~meta", "not a concrete key"),
            ("downstream/modbus/line1//t1", "not a concrete key"),
            ("downstream/modbus/line1/t 1", "not a concrete key"),
            ("downstream/modbus/line1/t1?x=1", "not a concrete key"),
            ("sys/audit/x", "outside this site"),
            ("wy/other/downstream/modbus/line1/t1", "outside the scope"),
            ("wy/other/upstream/x", "outside this site"),
            ("", "empty"),
        ] {
            let e = ok(bad).unwrap_err().to_string();
            assert!(e.contains(why), "{bad}: {e}");
        }
        assert!(sc.admit(&Value::UInt(1)).is_err());
        assert!(sc.admit(&Value::Null).is_err());
        assert!(ok(&format!("downstream/modbus/line1/{}", "a".repeat(600))).is_err());
        // a scope of one level admits that level only
        let one = Scope::new("s", "storage/rooms/*").unwrap();
        assert!(one.admit(&Value::from("storage/rooms/a")).is_ok());
        assert!(one.admit(&Value::from("storage/rooms/a/b")).is_err());
        assert!(one.admit(&Value::from("storage/rooms")).is_err());
    }
}
