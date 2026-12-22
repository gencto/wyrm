//! Roles → grants (wiki "Користувачі — gateway чи mTLS", "Права"). A user's
//! grants are the grants of their roles, concatenated in role order; the
//! first grant whose key expression intersects a key decides its level.

use std::collections::BTreeMap;
use wyrm_core::ptok::Grant;
use wyrm_core::Perm;
use zenoh::key_expr::keyexpr;

/// Why a role table or a change of one grant is refused. The key expression's own error is
/// kept as its text: Zenoh gives it as a boxed error.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RoleError {
    #[error("role {role}: grant {key}: {error}")]
    Grant {
        role: String,
        key: String,
        error: String,
    },
    #[error("no grant on {0}")]
    NoGrant(String),
    #[error("{key}: {error}")]
    Key { key: String, error: String },
}

/// Role name → `(key expression, perm)`. `{site}` in a key expression is
/// replaced with the gateway's site.
#[derive(Debug, Clone, PartialEq)]
pub struct RoleTable {
    roles: BTreeMap<String, Vec<(String, Perm)>>,
}

impl Default for RoleTable {
    /// The example roles from the wiki, scoped to the gateway's own site.
    fn default() -> Self {
        let mut t = Self::empty();
        // `storage` (ADR 0017): roles changed in a users store keep their
        // own grants; an admin adds `storage` to them.
        t.insert(
            "viewer",
            vec![
                ("wy/{site}/downstream/**".into(), Perm::Read),
                ("wy/{site}/storage/**".into(), Perm::Read),
            ],
        );
        t.insert(
            "operator",
            vec![
                ("wy/{site}/downstream/**".into(), Perm::Write),
                ("wy/{site}/dataflows/**".into(), Perm::Read),
                ("wy/{site}/storage/**".into(), Perm::Write),
            ],
        );
        t.insert(
            "engineer",
            vec![
                ("wy/{site}/downstream/**".into(), Perm::Config),
                ("wy/{site}/dataflows/**".into(), Perm::Config),
                ("wy/{site}/storage/**".into(), Perm::Config),
            ],
        );
        t.insert("admin", vec![("wy/**".into(), Perm::Config)]);
        t
    }
}

impl RoleTable {
    pub fn empty() -> Self {
        Self {
            roles: BTreeMap::new(),
        }
    }

    /// Add or replace a role.
    pub fn insert(&mut self, role: impl Into<String>, grants: Vec<(String, Perm)>) {
        self.roles.insert(role.into(), grants);
    }

    pub fn contains(&self, role: &str) -> bool {
        self.roles.contains_key(role)
    }

    /// Grants of one role, in match order.
    pub fn get(&self, role: &str) -> Option<&[(String, Perm)]> {
        self.roles.get(role).map(Vec::as_slice)
    }

    /// Every role with its grants, by role name.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &[(String, Perm)])> {
        self.roles.iter().map(|(r, g)| (r.as_str(), g.as_slice()))
    }

    /// Check every key expression once `{site}` is filled in.
    pub fn validate(&self, site: &str) -> Result<(), RoleError> {
        for (role, grants) in &self.roles {
            for (k, _) in grants {
                let k = k.replace("{site}", site);
                if let Err(e) = keyexpr::new(&k) {
                    return Err(RoleError::Grant {
                        role: role.clone(),
                        error: e.to_string(),
                        key: k,
                    });
                }
            }
        }
        Ok(())
    }

    /// Grants of `roles` in order; unknown roles add nothing.
    pub fn grants(&self, site: &str, roles: &[String]) -> Grants {
        let list = roles
            .iter()
            .filter_map(|r| self.roles.get(r))
            .flatten()
            .map(|(k, p)| Grant {
                k: k.replace("{site}", site),
                p: *p,
            })
            .collect();
        Grants::new(list)
    }
}

/// `grants` with `key` set to `level`: an existing grant on the same key
/// changes (or, at `none`, goes away); a new one goes before the first grant
/// whose key expression includes it, so a narrower grant is not shadowed.
pub fn with_grant(
    grants: &[(String, Perm)],
    key: &str,
    level: Perm,
) -> Result<Vec<(String, Perm)>, RoleError> {
    let mut out = grants.to_vec();
    if let Some(i) = out.iter().position(|(k, _)| k == key) {
        if level == Perm::None {
            out.remove(i);
        } else {
            out[i].1 = level;
        }
        return Ok(out);
    }
    if level == Perm::None {
        return Err(RoleError::NoGrant(key.to_owned()));
    }
    // `{site}` stands for one segment in both, so it compares as one.
    let probe = |k: &str| k.replace("{site}", "site");
    let new = probe(key);
    let new = keyexpr::new(&new).map_err(|e| RoleError::Key {
        key: key.to_owned(),
        error: e.to_string(),
    })?;
    let at = out
        .iter()
        .position(|(k, _)| keyexpr::new(&probe(k)).is_ok_and(|k| k.includes(new)))
        .unwrap_or(out.len());
    out.insert(at, (key.to_owned(), level));
    Ok(out)
}

/// Effective grants of one user. `max` = the highest level among them.
#[derive(Debug, Clone, PartialEq)]
pub struct Grants {
    pub list: Vec<Grant>,
    pub max: Perm,
}

impl Grants {
    pub fn new(list: Vec<Grant>) -> Self {
        let max = list.iter().map(|g| g.p).max().unwrap_or(Perm::None);
        Self { list, max }
    }

    /// Level on a concrete key: the first intersecting grant, capped by `max`.
    pub fn perm(&self, key: &str) -> Perm {
        let Ok(target) = keyexpr::new(key) else {
            return Perm::None;
        };
        self.list
            .iter()
            .find(|g| keyexpr::new(&g.k).is_ok_and(|k| k.intersects(target)))
            .map_or(Perm::None, |g| g.p.min(self.max))
    }

    /// Some part of `pattern` is reachable at `need` (subscriptions; each
    /// sample is then filtered with [`Grants::perm`]): a grant at `need`
    /// touches it before a lower grant covers all of it.
    pub fn any(&self, pattern: &str, need: Perm) -> bool {
        let Ok(target) = keyexpr::new(pattern) else {
            return false;
        };
        if self.max < need {
            return false;
        }
        for g in &self.list {
            let Ok(k) = keyexpr::new(&g.k) else { continue };
            if !k.intersects(target) {
                continue;
            }
            if g.p >= need {
                return true;
            }
            if k.includes(target) {
                return false;
            }
        }
        false
    }

    /// All of `pattern` is at `need` or more: the first grant that touches
    /// it must also cover it.
    pub fn covers(&self, pattern: &str, need: Perm) -> bool {
        let Ok(target) = keyexpr::new(pattern) else {
            return false;
        };
        self.list
            .iter()
            .find_map(|g| {
                let k = keyexpr::new(&g.k).ok()?;
                k.intersects(target)
                    .then(|| k.includes(target) && g.p.min(self.max) >= need)
            })
            .unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roles(r: &[&str]) -> Vec<String> {
        r.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn default_roles() {
        let t = RoleTable::default();
        t.validate("s").unwrap();
        let v = t.grants("s", &roles(&["viewer"]));
        assert_eq!(v.max, Perm::Read);
        assert_eq!(v.perm("wy/s/downstream/mock/p0/~val"), Perm::Read);
        assert_eq!(v.perm("wy/s/downstream/mock/p0/~set"), Perm::Read);
        assert_eq!(v.perm("wy/other/downstream/mock/p0/~val"), Perm::None);
        assert_eq!(v.perm("wy/s/dataflows/f/~val"), Perm::None);
        assert_eq!(v.perm("wy/s/storage/a/~val"), Perm::Read);
        let o = t.grants("s", &roles(&["operator"]));
        assert_eq!(o.perm("wy/s/storage/a/~act/add_node"), Perm::Write);
        let e = t.grants("s", &roles(&["engineer"]));
        // the admin does not trust the gateway key (ADR 0009): no sys rights
        assert!(!e.covers("wy/s/sys/links/**", Perm::Write));
        let a = t.grants("s", &roles(&["admin"]));
        assert!(a.covers("wy/s/sys/**", Perm::Config));
    }

    #[test]
    fn grant_edits_keep_narrow_grants_first() {
        let op = RoleTable::default().get("operator").unwrap().to_vec();
        let narrow = with_grant(&op, "wy/{site}/downstream/plc1/**", Perm::Read).unwrap();
        assert_eq!(
            narrow[0],
            ("wy/{site}/downstream/plc1/**".into(), Perm::Read)
        );
        let mut t = RoleTable::empty();
        t.insert("operator", narrow.clone());
        let g = t.grants("s", &roles(&["operator"]));
        assert_eq!(
            g.perm("wy/s/downstream/plc1/p/~set"),
            Perm::Read,
            "not shadowed"
        );
        assert_eq!(g.perm("wy/s/downstream/plc2/p/~set"), Perm::Write);
        // broader than all: last
        let wide = with_grant(&op, "wy/**", Perm::List).unwrap();
        assert_eq!(wide.last().unwrap(), &("wy/**".to_string(), Perm::List));
        // change in place, then remove
        let changed = with_grant(&narrow, "wy/{site}/downstream/plc1/**", Perm::Write).unwrap();
        assert_eq!(changed[0].1, Perm::Write);
        let removed = with_grant(&changed, "wy/{site}/downstream/plc1/**", Perm::None).unwrap();
        assert_eq!(removed, op);
        assert!(with_grant(&op, "wy/{site}/nothing/**", Perm::None).is_err());
        assert!(with_grant(&op, "wy//bad", Perm::Read).is_err());
    }

    #[test]
    fn first_match_wins_and_max_caps() {
        let g = Grants::new(vec![
            Grant {
                k: "wy/s/downstream/mock/g1/**".into(),
                p: Perm::None,
            },
            Grant {
                k: "wy/s/downstream/**".into(),
                p: Perm::Write,
            },
        ]);
        assert_eq!(g.perm("wy/s/downstream/mock/g1/p1/~val"), Perm::None);
        assert_eq!(g.perm("wy/s/downstream/mock/g0/p0/~val"), Perm::Write);
        assert!(g.any("wy/s/downstream/mock/**/~val", Perm::Read));
        assert!(
            !g.any("wy/s/downstream/mock/g1/**/~val", Perm::Read),
            "shadowed"
        );
        let capped = Grants {
            max: Perm::Read,
            ..g
        };
        assert_eq!(capped.perm("wy/s/downstream/mock/g0/p0/~set"), Perm::Read);
        // roles concatenate in order
        let mut t = RoleTable::empty();
        t.insert("a", vec![("wy/{site}/downstream/**".into(), Perm::List)]);
        t.insert("b", vec![("wy/{site}/downstream/**".into(), Perm::Config)]);
        let ab = t.grants("s", &roles(&["a", "b"]));
        assert_eq!(ab.perm("wy/s/downstream/x/~meta"), Perm::List);
        assert_eq!(ab.max, Perm::Config);
    }
}
