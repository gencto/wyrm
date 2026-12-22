//! What a user's grants reach, one answer per section of a site (ADR 0062): the
//! `reach` of `GET /api/me` and of the WebSocket `me` stream.
//!
//! The answer comes from the same functions the proxy checks a request with:
//! [`Rights::any`] (some part of the section, as a `subscribe` of a pattern) and
//! [`Rights::covers`] (all of it), on the section's key as the own site's
//! ([`crate::Gateway::as_own`]). A downstream site is checked as the own site, so one
//! answer per section holds for the own site and for every downstream site the
//! gateway reaches. A cap that the gateway does not hold (a downstream broker's
//! `allow_config`, the level of each action) is not in it: a client still tries
//! and shows the refusal.

use crate::{Gateway, Rights};
use std::collections::BTreeMap;
use wyrm_core::{Perm, Value};

wyrm_core::name_enum! {
    /// The sections of a site (spec 01) a reach is told for.
    #[derive(PartialOrd, Ord)]
    pub enum Section as "site section" without codec {
        Downstream => "downstream",
        Dataflows => "dataflows",
        Storage => "storage",
        Upstream => "upstream",
        Pub => "pub",
        Sys => "sys",
    }
}

/// The levels from the highest down; `none` when none holds.
const LEVELS: [Perm; 4] = [Perm::Config, Perm::Write, Perm::Read, Perm::List];

/// What the grants reach in one section.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SectionReach {
    /// The highest level at which some part of the section is reachable.
    pub any: Perm,
    /// The highest level that covers all of the section.
    pub all: Perm,
}

/// What the grants reach, per section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reach(pub BTreeMap<Section, SectionReach>);

impl Reach {
    /// The reach on `sites`: `any` and `covers` answer for the key of a section of one of
    /// them, as the proxy asks for a request's key. `any` of a section is the highest over
    /// the sites, `all` the lowest.
    fn of(
        sites: &[&str],
        any: impl Fn(&str, Perm) -> bool,
        covers: impl Fn(&str, Perm) -> bool,
    ) -> Self {
        let sections = Section::ALL
            .iter()
            .map(|s| {
                let keys: Vec<String> = sites
                    .iter()
                    .map(|site| format!("wy/{site}/{}/**", s.name()))
                    .collect();
                let highest = |holds: &dyn Fn(Perm) -> bool| {
                    LEVELS
                        .iter()
                        .copied()
                        .find(|p| holds(*p))
                        .unwrap_or(Perm::None)
                };
                let reach = SectionReach {
                    any: highest(&|p| keys.iter().any(|k| any(k, p))),
                    all: highest(&|p| keys.iter().all(|k| covers(k, p))),
                };
                (*s, reach)
            })
            .collect();
        Self(sections)
    }

    /// One section's reach (`none` for both when it is not told).
    pub fn get(&self, s: Section) -> SectionReach {
        self.0.get(&s).copied().unwrap_or(SectionReach {
            any: Perm::None,
            all: Perm::None,
        })
    }

    /// `{<section>: {any, all}}` with the level names `max` uses.
    pub fn to_value(&self) -> Value {
        Value::Map(
            self.0
                .iter()
                .map(|(s, r)| {
                    let levels = BTreeMap::from([
                        ("any".to_owned(), Value::from(r.any.name())),
                        ("all".to_owned(), Value::from(r.all.name())),
                    ]);
                    (s.name().to_owned(), Value::Map(levels))
                })
                .collect(),
        )
    }
}

impl Gateway {
    /// What `rights` reach on this gateway's site, and through it on every downstream
    /// site (see the module doc). The keys of a session for one project name their site, so
    /// its answer is over all of them.
    pub fn reach(&self, rights: &Rights) -> Reach {
        let below = if rights.cut().is_some() {
            self.downstream_sites
                .read()
                .unwrap_or_else(|p| p.into_inner())
                .clone()
        } else {
            Vec::new()
        };
        let sites: Vec<&str> = std::iter::once(self.site())
            .chain(below.iter().map(String::as_str))
            .collect();
        Reach::of(
            &sites,
            |k, p| rights.any(self, k, p),
            |k, p| rights.covers(self, k, p),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Grants, RoleTable};
    use wyrm_core::ptok::Grant;

    fn reach(g: &Grants) -> Reach {
        Reach::of(&["s"], |k, p| g.any(k, p), |k, p| g.covers(k, p))
    }

    fn at(any: Perm, all: Perm) -> SectionReach {
        SectionReach { any, all }
    }

    #[test]
    fn default_roles_reach_their_sections() {
        let t = RoleTable::default();
        let of = |role: &str| reach(&t.grants("s", &[role.to_owned()]));
        let v = of("viewer");
        assert_eq!(v.get(Section::Downstream), at(Perm::Read, Perm::Read));
        assert_eq!(v.get(Section::Storage), at(Perm::Read, Perm::Read));
        assert_eq!(v.get(Section::Dataflows), at(Perm::None, Perm::None));
        assert_eq!(v.get(Section::Sys), at(Perm::None, Perm::None));
        let o = of("operator");
        assert_eq!(o.get(Section::Dataflows), at(Perm::Read, Perm::Read));
        assert_eq!(o.get(Section::Downstream), at(Perm::Write, Perm::Write));
        assert_eq!(o.get(Section::Upstream), at(Perm::None, Perm::None));
        let e = of("engineer");
        assert_eq!(e.get(Section::Dataflows), at(Perm::Config, Perm::Config));
        assert_eq!(e.get(Section::Sys), at(Perm::None, Perm::None), "no sys");
        let a = of("admin");
        for s in Section::ALL {
            assert_eq!(a.get(*s), at(Perm::Config, Perm::Config), "{}", s.name());
        }
    }

    #[test]
    fn a_narrow_grant_first_and_a_cap() {
        let g = Grants::new(vec![
            Grant {
                k: "wy/s/dataflows/f1/**".into(),
                p: Perm::Read,
            },
            Grant {
                k: "wy/s/downstream/plc1/**".into(),
                p: Perm::None,
            },
            Grant {
                k: "wy/s/downstream/**".into(),
                p: Perm::Write,
            },
        ]);
        let r = reach(&g);
        // some of the flows, not all of them
        assert_eq!(r.get(Section::Dataflows), at(Perm::Read, Perm::None));
        // the first grant that touches all of downstream is the `none` one
        assert_eq!(r.get(Section::Downstream), at(Perm::Write, Perm::None));
        let capped = Grants {
            max: Perm::Read,
            ..g
        };
        assert_eq!(
            reach(&capped).get(Section::Downstream),
            at(Perm::Read, Perm::None),
            "`any` holds no level above `max`"
        );
    }

    #[test]
    fn the_value_names_every_section_with_level_names() {
        let t = RoleTable::default();
        let v = reach(&t.grants("s", &["viewer".to_owned()])).to_value();
        let Value::Map(m) = v else { panic!("map") };
        assert_eq!(m.len(), Section::ALL.len());
        let Some(Value::Map(d)) = m.get("downstream") else {
            panic!("downstream")
        };
        assert_eq!(d.get("any"), Some(&Value::from("read")));
        assert_eq!(d.get("all"), Some(&Value::from("read")));
    }

    /// The cases Studio's fallback is checked against too
    /// (`tests/fixtures/reach_cases.json`, `studio/business/test/reach_cases_test.dart`).
    #[test]
    fn the_shared_cases() {
        let perm = |v: &serde_json::Value| {
            v.as_str()
                .and_then(Perm::from_name)
                .unwrap_or_else(|| panic!("a level: {v}"))
        };
        let doc: serde_json::Value =
            serde_json::from_str(include_str!("../tests/fixtures/reach_cases.json")).unwrap();
        let site = doc["site"].as_str().unwrap();
        for case in doc["cases"].as_array().unwrap() {
            let name = case["name"].as_str().unwrap();
            let list = case["grants"]
                .as_array()
                .unwrap()
                .iter()
                .map(|g| Grant {
                    k: g[0].as_str().unwrap().to_owned(),
                    p: perm(&g[1]),
                })
                .collect();
            let mut grants = Grants::new(list);
            if let Some(max) = case.get("max") {
                grants.max = perm(max);
            }
            let r = Reach::of(&[site], |k, p| grants.any(k, p), |k, p| grants.covers(k, p));
            for s in Section::ALL {
                let want = match case["reach"].get(s.name()) {
                    Some(w) => at(perm(&w[0]), perm(&w[1])),
                    None => at(Perm::None, Perm::None),
                };
                assert_eq!(r.get(*s), want, "{name}: {}", s.name());
            }
        }
    }
}
