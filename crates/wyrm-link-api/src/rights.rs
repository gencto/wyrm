//! What the author of a stored definition may do (spec 04 `auth`): an app that acts later for its
//! author (a DQL query, a scheduler target) keeps it with the definition and checks the keys it
//! reads or writes against it.

use std::collections::BTreeMap;

use wyrm_core::args::Fault;
use wyrm_core::decode::{item, list, DecodeError, Record};
use wyrm_core::{Perm, Value};

use crate::Who;

/// The author's rights (`Who::authority`) and the site they were given on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rights {
    pub site: String,
    pub grants: Vec<(String, Perm)>,
}

impl Rights {
    /// The caller's rights; `None` when its token carries no `auth` (its rights are unknown).
    /// The site is the request's own, from the grant that let the call in.
    pub fn of(who: &Who) -> Option<Self> {
        let grants = who.authority.clone()?;
        let site = who
            .grants
            .first()
            .and_then(|(k, _)| k.strip_prefix("wy/")?.split('/').next())
            .filter(|s| !s.is_empty() && !s.contains('*'))?;
        Some(Self {
            site: site.to_owned(),
            grants,
        })
    }

    /// They give `need` on `key`; a key of another site is checked with the grants rewritten to
    /// it, as the gateway mints a user's tokens for a downstream site (ADR 0018).
    pub fn may(&self, key: &str, need: Perm) -> bool {
        let site = key.strip_prefix("wy/").and_then(|r| r.split('/').next());
        let grants = match site {
            Some(site) if site != self.site => self
                .grants
                .iter()
                .map(|(k, p)| (wyrm_core::ptok::grant_for_site(k, &self.site, site), *p))
                .collect(),
            _ => self.grants.clone(),
        };
        Who {
            authority: Some(grants),
            ..Who::default()
        }
        .may_for(key, need)
    }

    /// `{site, grants: [[key, level], …]}` for the app's store.
    pub fn to_value(&self) -> Value {
        Value::Map(BTreeMap::from([
            ("site".to_owned(), Value::Str(self.site.clone())),
            (
                "grants".to_owned(),
                Value::Array(
                    self.grants
                        .iter()
                        .map(|(k, p)| {
                            Value::Array(vec![Value::Str(k.clone()), Value::UInt(p.code().into())])
                        })
                        .collect(),
                ),
            ),
        ]))
    }

    /// A grant it cannot read makes the whole thing unreadable: never widened.
    pub fn from_value(v: &Value) -> Option<Self> {
        Self::decode(v.clone()).ok()
    }

    /// `{site, grants: [[<key>, <perm code>], …]}`; a field of another shape is refused with
    /// its path (`grants[2]`).
    pub fn decode(v: Value) -> Result<Self, DecodeError> {
        let mut r = Record::new(v)?;
        let site: String = r.req("site")?;
        let path = r.path_of("grants");
        let grants = r
            .opt_list("grants", |at, g| {
                let pair = list(&at, g, |_at, x| Ok(x))?;
                let [k, p] = <[Value; 2]>::try_from(pair)
                    .map_err(|_not_a_pair| DecodeError::new(&at, Fault::Type("[key, perm]")))?;
                let code: u8 = item(&at, p)?;
                let perm = Perm::try_from(code)
                    .map_err(|_no_perm| DecodeError::new(&at, Fault::Type("a permission code")))?;
                Ok((item::<String>(&at, k)?, perm))
            })?
            .ok_or_else(|| DecodeError::new(path, Fault::Missing))?;
        Ok(Self { site, grants })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rights_of_a_caller_round_trip_and_decide() {
        let who = Who {
            subject: Some("user:ann".into()),
            grants: vec![("wy/s/downstream/dql/**".into(), Perm::Config)],
            authority: Some(vec![
                ("wy/s/downstream/plc/secret".into(), Perm::None),
                ("wy/s/downstream/plc/**".into(), Perm::Write),
            ]),
        };
        let r = Rights::of(&who).unwrap();
        assert_eq!(r.site, "s");
        assert_eq!(Rights::from_value(&r.to_value()), Some(r.clone()));
        // a grant it cannot read makes the whole thing unreadable, naming where
        let mut bad = r.to_value();
        if let Value::Map(m) = &mut bad {
            m.insert(
                "grants".into(),
                Value::Array(vec![Value::Array(vec![Value::from("k"), Value::UInt(99)])]),
            );
        }
        assert_eq!(Rights::from_value(&bad), None);
        assert_eq!(Rights::decode(bad).unwrap_err().path, "grants[0]");
        assert!(r.may("wy/s/downstream/plc/heat", Perm::Write));
        assert!(!r.may("wy/s/downstream/plc/secret", Perm::Read));
        assert!(!r.may("wy/s/downstream/ahu/fan", Perm::Read));
        // review DQL-2: a grant shadowed by an earlier, wider one is dead, as at the gateway
        let shadowed = Rights {
            site: "s".into(),
            grants: vec![
                ("wy/s/**".into(), Perm::Read),
                ("wy/s/downstream/plc/**".into(), Perm::Write),
            ],
        };
        assert!(!shadowed.may("wy/s/downstream/plc/heat", Perm::Write));
        assert!(shadowed.may("wy/s/downstream/plc/heat", Perm::Read));
        // another site: the grants of `s` read as that site's
        assert!(r.may("wy/d/downstream/plc/heat", Perm::Write));
        // no `auth`: unknown rights
        assert_eq!(
            Rights::of(&Who {
                authority: None,
                ..who
            }),
            None
        );
    }
}
