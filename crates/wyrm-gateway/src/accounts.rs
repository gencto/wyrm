use crate::users::{self, Op, User, UserDb};
use crate::{roles, Error, Gateway, Grants, Result, RoleTable};
use tracing::info;
use wyrm_core::Perm;

/// Room a user's token keeps for the key of its request (its one grant) when the gateway
/// bounds the user's grants ([`Gateway::token_fits`]).
const REQUEST_KEY_ROOM: usize = 4096;

impl Gateway {
    pub fn user(&self, name: &str) -> Option<User> {
        self.store().state().users.get(name).cloned()
    }

    /// `(name, roles, disabled)` of every user.
    pub fn list_users(&self) -> Vec<(String, Vec<String>, bool)> {
        let now = wyrm_core::clock::now_s();
        self.store()
            .state()
            .users
            .iter()
            .map(|(n, u)| (n.clone(), u.roles_at(now), u.disabled))
            .collect()
    }

    /// Bootstrap: create `name` with the `admin` role if no such user exists.
    /// Returns `true` if it was created. Blocking (argon2).
    pub fn ensure_admin(&self, name: &str, password: &str) -> Result<bool> {
        if self.user(name).is_some() {
            return Ok(false);
        }
        if !self.role_table().contains("admin") {
            return Err(Error::Config("no `admin` role in the role table".into()));
        }
        self.add_user(name, password, vec!["admin".into()])?;
        info!(user = name, "gateway: bootstrap admin created");
        Ok(true)
    }

    pub(crate) fn check_roles(&self, roles: &[String]) -> Result<()> {
        let table = self.role_table();
        match roles.iter().find(|r| !table.contains(r)) {
            Some(r) => Err(Error::Rejected(format!("unknown role {r}"))),
            None => Ok(()),
        }
    }

    /// The longest token a user `name` with `grants` gets fits the length every responder
    /// reads (spec 04 0.2.36, [`wyrm_core::ptok::MAX_PTOK_LEN`]). A token of an action
    /// carries all the user's grants (claim `auth`), for this site or rewritten for the
    /// downstream site of the longest name, and keeps [`REQUEST_KEY_ROOM`] bytes for the
    /// key of its request. An edit that would make it longer is refused where it is made,
    /// not at the user's first action (issue #151).
    fn token_fits(&self, who: &str, name: &str, grants: &Grants) -> Result<()> {
        let own = self.cfg.site.as_str();
        let longest = self
            .downstream_sites
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .iter()
            .max_by_key(|s| s.len())
            .filter(|s| s.len() > own.len())
            .cloned();
        let site = longest.as_deref().unwrap_or(own);
        let auth = grants
            .list
            .iter()
            .map(|g| wyrm_core::ptok::Grant {
                k: wyrm_core::ptok::grant_for_site(&g.k, own, site),
                p: g.p,
            })
            .collect();
        let claims = wyrm_core::PtokClaims {
            sub: format!("user:{name}@{own}"),
            grants: vec![wyrm_core::ptok::Grant {
                k: String::new(),
                p: Perm::Config,
            }],
            max: Perm::Config,
            iat: u64::MAX,
            exp: u64::MAX,
            site: site.to_owned(),
            auth: Some(auth),
            args: Some([0; 32]),
            ..Default::default()
        };
        let len = 1
            + wyrm_core::codec::encode_to_vec(&claims).len()
            + wyrm_core::ptok::SIG_LEN
            + REQUEST_KEY_ROOM;
        if len > wyrm_core::ptok::MAX_PTOK_LEN {
            return Err(Error::Rejected(format!(
                "{who}: {} grants make a token of {len} bytes with room for its \
                 request key, more than the {} a responder reads; use fewer, wider grants",
                grants.list.len(),
                wyrm_core::ptok::MAX_PTOK_LEN
            )));
        }
        Ok(())
    }

    /// Blocking (argon2).
    pub fn add_user(&self, name: &str, password: &str, roles: Vec<String>) -> Result<()> {
        if !users::valid_name(name) {
            return Err(Error::Rejected(format!("invalid user name {name:?}")));
        }
        users::check_password(password).map_err(|e| Error::Rejected(e.to_string()))?;
        self.check_roles(&roles)?;
        self.token_fits(&format!("user {name}"), name, &self.grants_of(&roles))?;
        let hash = users::hash_password(password).map_err(|e| Error::Rejected(e.to_string()))?;
        self.store().apply(Op::AddUser {
            name: name.into(),
            hash,
            roles,
        })?;
        Ok(())
    }

    /// Blocking (argon2). Ends the user's sessions.
    pub fn set_password(&self, name: &str, password: &str) -> Result<()> {
        users::check_password(password).map_err(|e| Error::Rejected(e.to_string()))?;
        let hash = users::hash_password(password).map_err(|e| Error::Rejected(e.to_string()))?;
        self.store().apply(Op::SetPassword {
            name: name.into(),
            hash,
        })?;
        Ok(())
    }

    pub fn set_roles(&self, name: &str, roles: Vec<String>) -> Result<()> {
        self.check_roles(&roles)?;
        self.token_fits(&format!("user {name}"), name, &self.grants_of(&roles))?;
        self.store().apply(Op::SetRoles {
            name: name.into(),
            roles,
        })?;
        Ok(())
    }

    /// Disabling ends the user's sessions.
    pub fn set_disabled(&self, name: &str, disabled: bool) -> Result<()> {
        self.store().apply(Op::Disable {
            name: name.into(),
            disabled,
        })?;
        Ok(())
    }

    pub fn remove_user(&self, name: &str) -> Result<()> {
        self.store().apply(Op::RemoveUser(name.into()))?;
        self.drop_attrs(name);
        Ok(())
    }

    /// The level user `name` holds now on `key` (a key of this site or of a site below, read
    /// as the user's own-site grants rewritten there): what a flow the user deployed may still
    /// do there (ADR 0075 §5). `Perm::None` for a user that does not exist, is disabled, or
    /// whose account no longer holds (a company account's method and re-check, ADR 0060). Roles
    /// by hand count until their end; no session is needed.
    pub fn level_now(&self, name: &str, key: &str) -> Perm {
        self.grants_now(name)
            .map_or(Perm::None, |g| g.perm(&self.as_own(key)))
    }

    /// The grants user `name` holds now, as keys of this site: what [`Gateway::level_now`]
    /// reads. `None` for a user that does not exist, is disabled, or whose account no longer
    /// holds.
    pub fn grants_now(&self, name: &str) -> Option<Grants> {
        let now = wyrm_core::clock::now_s();
        let roles = {
            let store = self.store();
            let db = store.state();
            let u = db.users.get(name)?;
            if u.disabled || !self.account_holds(db, u, now) {
                return None;
            }
            u.roles_at(now)
        };
        Some(self.grants_of(&roles))
    }

    pub fn grants_of(&self, roles: &[String]) -> Grants {
        self.role_table().grants(&self.cfg.site, roles)
    }

    /// The configured roles with the runtime changes from the store on top.
    pub fn role_table(&self) -> RoleTable {
        self.table_of(self.store().state())
    }

    pub(crate) fn table_of(&self, db: &UserDb) -> RoleTable {
        let mut t = self.cfg.roles.clone();
        for (role, grants) in &db.roles {
            // typed in the store: an unknown code never loads (review T4)
            let grants = grants.iter().map(|g| (g.key.clone(), g.perm)).collect();
            t.insert(role.clone(), grants);
        }
        t
    }

    /// Remove each grant on exactly one of `keys` that gives its role more
    /// on `probe` than the role's other grants would (it widens access);
    /// restrictive and neutral grants stay. Returns `(role, key, level)` of
    /// each removed grant. Used when a link goes away (ADR 0006).
    pub fn revoke_widening(
        &self,
        keys: &[String],
        probe: &str,
    ) -> Result<Vec<(String, String, Perm)>> {
        let mut out = Vec::new();
        for (role, grants) in self.role_table().iter() {
            for (k, p) in grants.iter().filter(|(k, _)| keys.contains(k)) {
                let rest: Vec<(String, Perm)> =
                    grants.iter().filter(|(k2, _)| k2 != k).cloned().collect();
                let mut alone = RoleTable::empty();
                alone.insert(role, rest);
                let without = alone.grants(&self.cfg.site, &[role.to_owned()]).perm(probe);
                if *p > without {
                    out.push((role.to_owned(), k.clone(), *p));
                }
            }
        }
        for (role, k, _) in &out {
            self.set_grant(role, k, Perm::None)?;
        }
        Ok(out)
    }

    /// Add, change or (at `none`) remove the grant on `key` of `role`; a new
    /// role starts empty. Refused when no enabled user would keep `config`
    /// on `wy/<site>/sys/**` (user management needs one), and when a user of
    /// the role would get a token longer than a responder reads (spec 04 0.2.36).
    /// Sessions see the change on their next request.
    pub fn set_grant(&self, role: &str, key: &str, level: Perm) -> Result<()> {
        if !users::valid_name(role) {
            return Err(Error::Rejected(format!("invalid role name {role:?}")));
        }
        let concrete = key.replace("{site}", &self.cfg.site);
        if !concrete.starts_with("wy/") {
            return Err(Error::Rejected(format!("{key}: grants are on wy/**")));
        }
        zenoh::key_expr::keyexpr::new(&concrete)
            .map_err(|e| Error::Rejected(format!("{key}: {e}")))?;
        let mut store = self.store();
        let mut table = self.table_of(store.state());
        let grants = roles::with_grant(table.get(role).unwrap_or_default(), key, level)
            .map_err(|e| Error::Rejected(e.to_string()))?;
        table.insert(role, grants.clone());
        if level != Perm::None {
            // the role alone (a user given it later), and every user who holds it now
            let site = self.cfg.site.as_str();
            let alone = table.grants(site, &[role.to_owned()]);
            self.token_fits(&format!("role {role}"), "", &alone)?;
            for (name, u) in &store.state().users {
                if u.roles.iter().any(|r| r == role) {
                    let all = table.grants(site, &u.roles);
                    self.token_fits(&format!("user {name}"), name, &all)?;
                }
            }
        }
        let sys = format!("wy/{}/sys/**", self.cfg.site);
        let admin_left = store.state().users.values().any(|u| {
            !u.disabled
                && table
                    .grants(&self.cfg.site, &u.roles)
                    .covers(&sys, Perm::Config)
        });
        if !admin_left {
            return Err(Error::Rejected(
                "no enabled user would keep config on sys/** (user management)".into(),
            ));
        }
        store.apply(Op::SetRole {
            role: role.into(),
            grants: grants
                .iter()
                .map(|(k, p)| users::RoleGrant {
                    key: k.clone(),
                    perm: *p,
                })
                .collect(),
        })?;
        Ok(())
    }
}
