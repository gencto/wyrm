//! Company sign-in (ADR 0060): OpenID Connect and LDAP beside the gateway's own accounts.
//!
//! Identity becomes roles here and nowhere else: a client never talks to the IdP's token
//! endpoint and never holds its tokens, the client secret or the LDAP service password.
//!
//! * [`store`]: what the users store keeps (methods with sealed secrets, the local mode,
//!   access requests); [`seal`]: how the secrets are sealed.
//! * [`ldap`]: search, bind, groups. [`oidc`] with [`jws`] and [`web`]: the OIDC client.
//! * [`sso`]: browser sign-ins in progress (start, callback, exchange; RFC 8252).
//! * [`api`]: the HTTP routes.
//!
//! This file: what the gateway decides. Which check a password goes to, the record of a
//! person and the roles of their groups, the re-check, the local modes and the requests.

pub(crate) mod api;
pub mod attrs;
pub(crate) mod decode;
pub(crate) mod jws;
pub mod ldap;
pub(crate) mod oidc;
pub(crate) mod people;
mod seal;
pub(crate) mod sso;
pub mod store;
pub(crate) mod web;

use crate::client::ClientAddr;
use crate::session::{self, Amr, SessionClaims};
use crate::users::{self, Op};
use crate::{AuditEvent, Error, Gateway, LoginError, Principal, Result};
use hmac::Mac;
use std::sync::Arc;
use store::{AccessRequest, LocalMode, Method, MethodKind, REQUEST_TTL_S};
use tokio::sync::watch;
use tracing::{info, warn};
use wyrm_core::Perm;
use zeroize::Zeroizing;

wyrm_core::name_enum! {
    /// How a step of a test ended (ADR 0060 §7).
    pub enum StepState as "test step state" without codec {
        Ok => "ok",
        Failed => "failed",
        /// Only a real sign-in proves it.
        Pending => "pending",
        /// It answered, but what it found needs a look (no group read).
        Warning => "warning",
        /// Not run: the test was not given what it needs (no person named).
        Skipped => "skipped",
    }
}

/// One step of a test with its time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub step: &'static str,
    pub state: StepState,
    pub ms: u64,
    pub detail: String,
}

/// A secret read from a file named in `wyrmd.json5`; never printed.
#[derive(Clone)]
pub struct Secret(pub Zeroizing<String>);

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(…)")
    }
}

/// A method seeded from `wyrmd.json5` (ADR 0060 §6): its secret comes from a file.
#[derive(Debug, Clone)]
pub struct SeedMethod {
    /// The secret fields of the method are not read.
    pub method: Method,
    pub secret: Option<Secret>,
}

/// `gateway.sign_in` and `gateway.public_url` of the configuration.
#[derive(Debug, Clone, Default)]
pub struct SignInConfig {
    /// The address people's browsers reach the gateway at (`https://plant.example:8445`):
    /// the base of an OIDC method's redirect URI. Falls back to `mcp.public_url`.
    pub public_url: Option<String>,
    pub methods: Vec<SeedMethod>,
    /// The local-account mode the file asks for; applied when it names one.
    pub local: Option<LocalMode>,
}

/// What the gateway holds for sign-ins beside the store.
pub(crate) struct State {
    key: seal::SecretKey,
    seed_key: Zeroizing<Vec<u8>>,
    pub(crate) providers: oidc::Providers,
    pub(crate) attempts: sso::Attempts,
    /// Counts answers to access requests: a waiting screen's long poll wakes on it.
    pub(crate) answered: watch::Sender<u64>,
    /// The identity attributes of people, in memory only (ADR 0061).
    pub(crate) people: people::Table,
}

impl State {
    pub(crate) fn new(state_key: &[u8]) -> Result<Self> {
        let mut m = wyrm_core::mac::hmac_sha256(state_key);
        m.update(b"wyrm-gateway/sign-in/seed/v1");
        Ok(Self {
            key: seal::SecretKey::derive(state_key)
                .ok_or_else(|| Error::Config("sign-in secrets: no key".into()))?,
            seed_key: Zeroizing::new(m.finalize().into_bytes().to_vec()),
            providers: oidc::Providers::default(),
            attempts: sso::Attempts::default(),
            answered: watch::channel(0).0,
            people: people::Table::default(),
        })
    }

    /// The mark of a seeded method and its secret: keyed, so the mark in the store tests
    /// no guess of the secret.
    fn seed_mark(&self, m: &Method, secret: Option<&str>) -> Result<Vec<u8>> {
        let mut bare = m.clone();
        bare.set_secret(Vec::new(), 0);
        bare.set_seed(None);
        let bytes = minicbor::to_vec(&bare)
            .map_err(|e| Error::Config(format!("gateway.sign_in {}: {e}", m.id())))?;
        let mut mac = wyrm_core::mac::hmac_sha256(&self.seed_key);
        mac.update(&bytes);
        mac.update(&[0]);
        mac.update(secret.unwrap_or_default().as_bytes());
        Ok(mac.finalize().into_bytes().to_vec())
    }
}

/// A person signed in: the record's name, generation and the roles that count now.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SignedIn {
    pub name: String,
    pub roles: Vec<String>,
    pub gen: u64,
    pub amr: Amr,
    /// The groups the directory or the IdP sent (company sign-ins).
    pub groups: Vec<String>,
}

impl SignedIn {
    /// Signed in with no role: the session can only ask for access (ADR 0060 §3.3).
    pub(crate) fn no_role(&self) -> bool {
        self.roles.is_empty()
    }
}

/// What `POST /api/sso/exchange` gives.
pub(crate) enum Exchanged {
    Session {
        session: String,
        exp: u64,
        who: SignedIn,
    },
    /// *Sign in as you to test*: what came back, the roles it would give, and the method
    /// (its attribute mapping names the rows of the answer).
    Test {
        person: Box<oidc::Person>,
        roles: Vec<String>,
        method: Option<Box<Method>>,
    },
    /// A step-up: the session is confirmed.
    Confirmed,
}

/// Where the browser goes after a callback.
pub(crate) enum CallbackEnd {
    Redirect(String),
    /// The gateway's own sign-in page goes on with this attempt and code.
    Page {
        attempt: String,
        code: String,
    },
    /// No attempt for this state (unknown, used or too late).
    Lost,
}

/// The account name of a company person: the part before `@` (or after `DOMAIN\`), in
/// lower case, when it is a user name the store takes.
fn account_name(raw: &str) -> Option<String> {
    let n = ldap::Names::of(raw)?.user.to_lowercase();
    users::valid_name(&n).then_some(n)
}

impl Gateway {
    /// `sign_in` and `local` of `GET /api/info` (ADR 0060 §5): the buttons, the mode and
    /// each method's `reauth_days` (what [`Gateway::password_every_days`] counts for its
    /// people), no issuer, client id or server address.
    pub(crate) fn insert_sign_in(
        &self,
        m: &mut std::collections::BTreeMap<String, wyrm_core::Value>,
    ) {
        use wyrm_core::Value;
        let store = self.store();
        let s = &store.state().sign_in;
        let rows = s
            .methods
            .iter()
            .filter(|x| !x.off())
            .map(|x| {
                Value::Map(std::collections::BTreeMap::from([
                    ("id".to_owned(), Value::from(x.id())),
                    ("kind".to_owned(), Value::from(x.kind().name())),
                    ("label".to_owned(), Value::from(x.label())),
                    ("icon".to_owned(), Value::from(x.icon().name())),
                    (
                        "reauth_days".to_owned(),
                        Value::UInt(x.reauth_days().into()),
                    ),
                ]))
            })
            .collect();
        m.insert("sign_in".into(), Value::Array(rows));
        m.insert("local".into(), Value::from(s.local_mode().name()));
    }

    /// The sign-in methods in order.
    pub fn sign_in_methods(&self) -> Vec<Method> {
        self.store().state().sign_in.methods.clone()
    }

    pub fn sign_in_method(&self, id: &str) -> Option<Method> {
        self.store().state().sign_in.get(id).cloned()
    }

    /// The local-account mode in force.
    pub fn local_mode(&self) -> LocalMode {
        self.store().state().sign_in.local_mode()
    }

    /// The address browsers reach the gateway at: `gateway.public_url`, else the MCP
    /// endpoint's, else the bound loopback address of a gateway without TLS (tests, a
    /// developer's machine).
    pub(crate) fn public_base(&self) -> Option<String> {
        if let Some(u) = &self.cfg.sign_in.public_url {
            return Some(u.trim_end_matches('/').to_owned());
        }
        if let Some(o) = &self.oauth {
            return Some(o.issuer().trim_end_matches('/').to_owned());
        }
        let a = self.bound_addr()?;
        (self.cfg.tls.is_none() && a.ip().is_loopback()).then(|| format!("http://{a}"))
    }

    /// The redirect URI to register with the IdP of method `id`.
    pub fn redirect_uri(&self, id: &str) -> Option<String> {
        Some(format!("{}/api/sso/{id}/callback", self.public_base()?))
    }

    fn method_secret(&self, m: &Method) -> Option<Zeroizing<String>> {
        let (sealed, _) = m.secret();
        if sealed.is_empty() {
            return None;
        }
        self.signin.key.open(&seal::method_aad(m.id()), sealed)
    }

    /// The roles of `roles` the table has now: a role removed after the map was saved
    /// gives nothing.
    fn known_roles(&self, roles: Vec<String>) -> Vec<String> {
        let table = self.role_table();
        roles.into_iter().filter(|r| table.contains(r)).collect()
    }

    fn check_map_roles(&self, m: &Method) -> Result<()> {
        let table = self.role_table();
        match m.role_map().iter().find(|r| !table.contains(&r.role)) {
            Some(r) => Err(Error::Rejected(format!("unknown role {}", r.role))),
            None => Ok(()),
        }
    }

    /// Add (`create`) or change a method. `new_secret` replaces the secret; without one a
    /// changed method keeps the secret it has. The secret fields of `m` are not read.
    pub fn put_method(
        &self,
        mut m: Method,
        new_secret: Option<Zeroizing<String>>,
        create: bool,
    ) -> Result<()> {
        m.check().map_err(|e| Error::Rejected(e.0))?;
        self.check_map_roles(&m)?;
        let now = wyrm_core::clock::now_s();
        let old = self.sign_in_method(m.id());
        match (&old, create) {
            (Some(_), true) => {
                return Err(Error::Rejected(format!("sign-in method {} exists", m.id())))
            }
            (None, false) => return Err(Error::NotFound(format!("no sign-in method {}", m.id()))),
            (Some(o), false) if o.kind() != m.kind() => {
                return Err(Error::Rejected(
                    "a method keeps its kind: add another one instead".into(),
                ))
            }
            _ => {}
        }
        if old.is_none() && self.store().state().sign_in.methods.len() >= store::MAX_METHODS {
            return Err(Error::Rejected(format!(
                "at most {} sign-in methods",
                store::MAX_METHODS
            )));
        }
        // an id a local account or another record's source could be confused with
        match new_secret.filter(|s| !s.is_empty()) {
            Some(s) => {
                if s.len() > users::MAX_PASSWORD {
                    return Err(Error::Rejected("secret too long".into()));
                }
                let sealed = self
                    .signin
                    .key
                    .seal(&seal::method_aad(m.id()), s.as_bytes())
                    .ok_or_else(|| Error::Rejected("no randomness to seal the secret".into()))?;
                m.set_secret(sealed, now);
            }
            None => {
                let (sealed, at) = old.as_ref().map_or((&[][..], 0), |o| o.secret());
                m.set_secret(sealed.to_vec(), at);
            }
        }
        m.set_seed(old.as_ref().and_then(|o| o.seed().map(<[u8]>::to_vec)));
        self.check_attr_types(&m)?;
        let id = m.id().to_owned();
        let remapped = old.as_ref().map(Method::attributes) != Some(m.attributes());
        let turned_off = m.off() && old.as_ref().is_some_and(|o| !o.off());
        if turned_off {
            let store = self.store();
            let db = store.state();
            if db.sign_in.local == Some(LocalMode::Off) && !self.ldap_reaches_admin(db, Some(&id)) {
                return Err(Error::Rejected(format!(
                    "{}; turn local accounts on first",
                    Self::OFF_NEEDS_LDAP
                )));
            }
        }
        self.store().apply(Op::PutMethod(m))?;
        self.signin.providers.forget(&id);
        if remapped {
            // values read under another mapping are not given out (ADR 0061 §2.4)
            self.signin.people.drop_method(&id);
        }
        if turned_off {
            self.end_sessions_of_method(&id);
        }
        Ok(())
    }

    /// A name the other methods give another type is refused (ADR 0061 §2.1).
    fn check_attr_types(&self, m: &Method) -> Result<()> {
        let Some(a) = m.attributes() else {
            return Ok(());
        };
        let store = self.store();
        let others = store
            .state()
            .sign_in
            .methods
            .iter()
            .filter(|o| o.id() != m.id())
            .filter_map(Method::attributes);
        match attrs::type_clash(a, others) {
            Some(e) => Err(Error::Rejected(e.0)),
            None => Ok(()),
        }
    }

    /// The people who signed in with `id`: their sessions end (a new generation), so a
    /// method turned off and on again brings none back (ADR 0060 §2.6).
    fn end_sessions_of_method(&self, id: &str) {
        let names: Vec<String> = {
            let store = self.store();
            store
                .state()
                .users
                .iter()
                .filter(|(_, u)| u.company.as_ref().is_some_and(|c| c.source == id))
                .map(|(n, _)| n.clone())
                .collect()
        };
        for name in names {
            self.end_company_sessions(&name, "method_off");
        }
    }

    /// The company method `name` signed in with, if any.
    pub(crate) fn method_of_user(&self, name: &str) -> Option<String> {
        let store = self.store();
        let db = store.state();
        db.users
            .get(name)
            .and_then(|u| u.company.as_ref())
            .map(|c| c.source.clone())
    }

    /// Does some LDAP method map a group to a role that manages the gateway?
    fn ldap_reaches_admin(&self, db: &users::UserDb, without: Option<&str>) -> bool {
        let table = self.table_of(db);
        let sys = format!("wy/{}/sys/**", self.cfg.site);
        db.sign_in
            .methods
            .iter()
            .filter(|m| m.kind() == MethodKind::Ldap && !m.off() && Some(m.id()) != without)
            .flat_map(|m| m.role_map())
            .any(|r| {
                table
                    .grants(&self.cfg.site, std::slice::from_ref(&r.role))
                    .covers(&sys, Perm::Config)
            })
    }

    const OFF_NEEDS_LDAP: &'static str =
        "local accounts can be off only with an LDAP method that maps a group to an \
         administrator role: an IdP on the internet alone would lock everyone out of a \
         plant with no internet";

    /// Remove a method. Its people keep their records and can no longer sign in.
    pub fn remove_method(&self, id: &str) -> Result<()> {
        let mut store = self.store();
        let db = store.state();
        if db.sign_in.get(id).is_none() {
            return Err(Error::NotFound(format!("no sign-in method {id}")));
        }
        if db.sign_in.local == Some(LocalMode::Off) && !self.ldap_reaches_admin(db, Some(id)) {
            return Err(Error::Rejected(format!(
                "{}; turn local accounts on first",
                Self::OFF_NEEDS_LDAP
            )));
        }
        store.apply(Op::RemoveMethod(id.to_owned()))?;
        drop(store);
        self.signin.providers.forget(id);
        self.signin.people.drop_method(id);
        Ok(())
    }

    /// Choose the local-account mode; `None` goes back to the default by rule.
    pub fn set_local_mode(&self, mode: Option<LocalMode>) -> Result<()> {
        let mut store = self.store();
        if mode == Some(LocalMode::Off) && !self.ldap_reaches_admin(store.state(), None) {
            return Err(Error::Rejected(Self::OFF_NEEDS_LDAP.into()));
        }
        store.apply(Op::SetLocal(mode))?;
        Ok(())
    }

    /// Apply the methods of the configuration file (ADR 0060 §6): a method the file adds
    /// or changed since it was last applied replaces the stored one, secret included; an
    /// unchanged file leaves what Studio edited. At open, before the gateway serves.
    pub(crate) fn seed_sign_in(&self) -> Result<()> {
        let seed = self.cfg.sign_in.clone();
        for s in &seed.methods {
            let mut m = s.method.clone();
            m.check()
                .map_err(|e| Error::Config(format!("gateway.sign_in {}: {e}", m.id())))?;
            self.check_map_roles(&m)
                .map_err(|e| Error::Config(format!("gateway.sign_in {}: {e}", m.id())))?;
            self.check_attr_types(&m)
                .map_err(|e| Error::Config(format!("gateway.sign_in {}: {e}", m.id())))?;
            let secret = s.secret.as_ref().map(|s| s.0.as_str());
            let mark = self.signin.seed_mark(&m, secret)?;
            let old = self.sign_in_method(m.id());
            if old.as_ref().and_then(Method::seed) == Some(mark.as_slice()) {
                continue;
            }
            let now = wyrm_core::clock::now_s();
            match secret.filter(|s| !s.is_empty()) {
                Some(sec) => {
                    let sealed = self
                        .signin
                        .key
                        .seal(&seal::method_aad(m.id()), sec.as_bytes())
                        .ok_or_else(|| Error::Config("no randomness to seal a secret".into()))?;
                    m.set_secret(sealed, now);
                }
                // the file names no secret: one set in Studio stays
                None => {
                    let (sealed, at) = old
                        .as_ref()
                        .filter(|o| o.kind() == m.kind())
                        .map_or((&[][..], 0), |o| o.secret());
                    m.set_secret(sealed.to_vec(), at);
                }
            }
            m.set_seed(Some(mark));
            info!(
                method = m.id(),
                "gateway: sign-in method from the config file"
            );
            let id = m.id().to_owned();
            self.store().apply(Op::PutMethod(m))?;
            self.signin.people.drop_method(&id);
        }
        if let Some(mode) = seed.local {
            if self.store().state().sign_in.local != Some(mode) {
                self.set_local_mode(Some(mode))
                    .map_err(|e| Error::Config(format!("gateway.sign_in.local: {e}")))?;
            }
        }
        Ok(())
    }

    /// May a local account with `roles` log in under the mode in force?
    fn local_allowed(&self, db: &users::UserDb, roles: &[String]) -> bool {
        match db.sign_in.local_mode() {
            LocalMode::On => true,
            LocalMode::Off => false,
            LocalMode::AdminsOnly => self
                .table_of(db)
                .grants(&self.cfg.site, roles)
                .covers(&format!("wy/{}/sys/**", self.cfg.site), Perm::Config),
        }
    }

    /// May the account `u` hold a session now, beyond "exists, enabled, same generation":
    /// a local account under the local mode; a company account while its method exists
    /// and, for OIDC without a refresh token, within `recheck_h` of its sign-in.
    pub(crate) fn account_holds(&self, db: &users::UserDb, u: &users::User, now: u64) -> bool {
        match &u.company {
            None => self.local_allowed(db, &u.roles),
            Some(c) => match db.sign_in.get(&c.source) {
                None => false,
                Some(m) if m.off() => false,
                Some(Method::Ldap(_)) => true,
                Some(Method::Oidc(m)) => {
                    c.refresh.is_some()
                        || now.saturating_sub(c.signed_in) < u64::from(m.recheck_h) * 3600
                }
            },
        }
    }

    /// End the sessions of `name` (a new generation) and tell the audit why.
    pub(crate) fn end_company_sessions(&self, name: &str, why: &'static str) {
        match self.store().apply(Op::EndSessions(name.to_owned())) {
            Ok(_) => self.audit(AuditEvent::SessionsEnded {
                user: name.to_owned(),
                why,
            }),
            Err(e) => warn!(user = name, error = %e, "gateway: sessions not ended"),
        }
    }

    /// The record of a person who proved who they are with method `m` (ADR 0060 §3):
    /// made at the first sign-in, its roles from the groups replaced at every one.
    fn company_signed_in(
        &self,
        m: &Method,
        raw_name: &str,
        subject: &str,
        groups: Vec<String>,
        amr: Amr,
    ) -> Result<SignedIn, LoginError> {
        let Some(name) = account_name(raw_name) else {
            warn!(
                method = m.id(),
                "sign-in: the account name is not a user name the gateway takes"
            );
            return Err(LoginError::Invalid);
        };
        let roles = self.known_roles(m.roles_for(&groups));
        let now = wyrm_core::clock::now_s();
        let mut store = self.store();
        let db = store.state();
        let known = db.company_name(m.id(), subject).map(str::to_owned);
        if let Some(u) = db.users.get(&name) {
            let same = u
                .company
                .as_ref()
                .is_some_and(|c| c.source == m.id() && c.subject == subject);
            if !same {
                return Err(LoginError::NameClash(name));
            }
        }
        let record = known.as_deref().unwrap_or(&name);
        if db.users.get(record).is_some_and(|u| u.disabled) {
            return Err(LoginError::AccountDisabled);
        }
        let failed = |e: wyrm_state::StateError| {
            tracing::error!(error = %e, "sign-in: the record was not saved");
            LoginError::Unavailable
        };
        store
            .apply(Op::Company {
                name: name.clone(),
                source: m.id().to_owned(),
                subject: subject.to_owned(),
                roles,
                groups: groups.clone(),
                at: now,
                sign_in: true,
            })
            .map_err(failed)?;
        if store
            .state()
            .users
            .get(&name)
            .is_some_and(|u| u.hand_role_ended(now))
        {
            store
                .apply(Op::ExpireHandRoles {
                    name: name.clone(),
                    now,
                })
                .map_err(failed)?;
        }
        let Some(u) = store.state().users.get(&name) else {
            return Err(LoginError::Unavailable);
        };
        Ok(SignedIn {
            roles: u.roles_at(now),
            gen: u.gen,
            name,
            amr,
            groups,
        })
    }

    /// A session for `who`.
    pub(crate) fn mint_session(&self, who: &SignedIn) -> Result<(String, u64), LoginError> {
        let iat = wyrm_core::clock::now_s();
        let exp = iat + self.cfg.session_ttl.as_secs().max(1);
        let claims = SessionClaims {
            sub: who.name.clone(),
            roles: who.roles.clone(),
            exp,
            iat,
            jti: session::new_jti()?,
            gen: who.gen,
            amr: who.amr,
            auth_at: iat,
            dev: None,
        };
        Ok((self.session_key.mint(&claims), exp))
    }

    fn failed(&self, user: &str, ip: ClientAddr, reason: &'static str) {
        self.audit(AuditEvent::LoginFailed {
            user: user.to_owned(),
            ip,
            reason,
        });
    }

    /// A local account's password, on a blocking thread, then the local mode.
    async fn local_sign_in(
        self: &Arc<Self>,
        user: &str,
        password: Zeroizing<String>,
        ip: ClientAddr,
    ) -> Result<SignedIn, LoginError> {
        let _permit = self
            .hashing
            .acquire()
            .await
            .map_err(|_gone| LoginError::Unavailable)?;
        let (gw, name) = (self.clone(), user.to_owned());
        let (roles, gen) =
            tokio::task::spawn_blocking(move || gw.verify_login(&name, password, ip))
                .await
                .map_err(|_gone| LoginError::Unavailable)??;
        // the password was right: the answer may say why the account does not log in
        let allowed = {
            let store = self.store();
            self.local_allowed(store.state(), &roles)
        };
        if !allowed {
            self.failed(user, ip, "local_not_allowed");
            return Err(LoginError::LocalNotAllowed);
        }
        Ok(SignedIn {
            name: user.to_owned(),
            roles,
            gen,
            amr: Amr::Password,
            groups: Vec::new(),
        })
    }

    /// One LDAP method's answer for `user`; `Ok(None)` = not in this directory.
    async fn ldap_sign_in(
        &self,
        m: &store::Ldap,
        user: &str,
        password: Zeroizing<String>,
    ) -> Result<Option<SignedIn>, LoginError> {
        let method = Method::Ldap(m.clone());
        let unreachable = || LoginError::DirectoryUnreachable {
            label: m.label.clone(),
            timeout_s: m.timeout_s,
        };
        let Some(secret) = self.method_secret(&method) else {
            warn!(method = %m.id, "ldap: no service password is set");
            return Err(unreachable());
        };
        let gone = |why: &'static str| {
            // an account that left the directory loses what it holds here
            let name = account_name(user);
            let known = name.filter(|n| {
                self.user(n)
                    .and_then(|u| u.company)
                    .is_some_and(|c| c.source == m.id)
            });
            if let Some(n) = known {
                self.end_company_sessions(&n, why);
            }
        };
        match ldap::sign_in(m, secret, user, password).await {
            Ok(found) => {
                let read = m
                    .attributes
                    .as_ref()
                    .map(|a| attrs::read_ldap(a, &found.attrs));
                let who = self.company_signed_in(
                    &method,
                    &found.name,
                    &found.subject,
                    found.groups,
                    Amr::Password,
                )?;
                // kept only now: after the person's bind and their record (ADR 0061 §2.3)
                if let Some(r) = read {
                    self.keep_attrs(&who.name, &Ok(r));
                }
                Ok(Some(who))
            }
            Err(ldap::LdapFail::NotFound) => {
                gone("not_in_directory");
                Ok(None)
            }
            Err(ldap::LdapFail::Disabled) => {
                gone("disabled_in_directory");
                Err(LoginError::Invalid)
            }
            Err(ldap::LdapFail::WrongPassword) => Err(LoginError::Invalid),
            Err(ldap::LdapFail::Unreachable(tried)) => {
                warn!(method = %m.id, tried = ?tried, "ldap: no server did the search");
                Err(unreachable())
            }
        }
    }

    /// `POST /api/login {user, password, method?}` (ADR 0060 §4). `method` names the
    /// check: [`store::LOCAL`] or an LDAP method's id. Without one the name decides: a
    /// local record first, then the LDAP methods in order. One answer ([`LoginError::Invalid`])
    /// whichever check failed; other answers only when nothing was checked or the
    /// password was right.
    pub(crate) async fn password_sign_in(
        self: &Arc<Self>,
        user: &str,
        password: Zeroizing<String>,
        method: Option<&str>,
        ip: ClientAddr,
    ) -> Result<SignedIn, LoginError> {
        self.check_limit(user, ip)?;
        let (methods, is_local) = {
            let store = self.store();
            let db = store.state();
            let ldaps: Vec<store::Ldap> = db
                .sign_in
                .methods
                .iter()
                .filter_map(|m| match m {
                    Method::Ldap(l) if !l.off => Some(l.clone()),
                    _ => None,
                })
                .collect();
            let local = db.users.get(user).is_some_and(|u| u.company.is_none());
            (ldaps, local)
        };
        let ldaps: Vec<store::Ldap> = match method {
            Some(store::LOCAL) => Vec::new(),
            Some(id) => match methods.into_iter().find(|m| m.id == id) {
                Some(m) => vec![m],
                None => {
                    self.limiter.failed(user, ip);
                    self.failed(user, ip, "bad_credentials");
                    return Err(LoginError::Invalid);
                }
            },
            None if is_local => Vec::new(),
            None => methods,
        };
        if ldaps.is_empty() {
            return self.local_sign_in(user, password, ip).await;
        }
        let mut down = None;
        for m in &ldaps {
            match self.ldap_sign_in(m, user, password.clone()).await {
                Ok(Some(who)) => {
                    self.limiter.succeeded(user, ip);
                    self.audit(AuditEvent::LoginOk {
                        user: who.name.clone(),
                        ip,
                    });
                    return Ok(who);
                }
                Ok(None) => {}
                Err(e @ LoginError::DirectoryUnreachable { .. }) => down = Some(e),
                Err(e) => {
                    let reason = match &e {
                        LoginError::NameClash(_) => "name_clash",
                        LoginError::AccountDisabled => "disabled",
                        _ => {
                            self.limiter.failed(user, ip);
                            "bad_credentials"
                        }
                    };
                    self.failed(user, ip, reason);
                    return Err(e);
                }
            }
        }
        match down {
            // nothing was checked: not a failed login for the limiter
            Some(e) => {
                self.failed(user, ip, "directory_unreachable");
                Err(e)
            }
            None => {
                self.limiter.failed(user, ip);
                self.failed(user, ip, "bad_credentials");
                Err(LoginError::Invalid)
            }
        }
    }

    /// `POST /api/confirm {password}` for any account: a step-up with the password again
    /// (a company LDAP account: a bind in its directory).
    pub(crate) async fn confirm_password_any(
        self: &Arc<Self>,
        p: &Principal,
        password: Zeroizing<String>,
        ip: ClientAddr,
    ) -> Result<(), crate::devices::Refused> {
        use crate::devices::Refused;
        if !p.claims.amr.is_person() {
            return Err(Refused::Code("password_required"));
        }
        let source = self.user(&p.name).and_then(|u| u.company).map(|c| c.source);
        let method = match &source {
            None => store::LOCAL,
            Some(id) => match self.sign_in_method(id) {
                Some(Method::Ldap(_)) => id.as_str(),
                // an OIDC account has no password here: a fresh sign-in at the IdP
                _ => return Err(Refused::Code("sso_required")),
            },
        };
        match self
            .password_sign_in(&p.name, password, Some(method), ip)
            .await
        {
            Ok(who) if who.name == p.name => {
                self.note_password(p);
                Ok(())
            }
            Err(LoginError::RateLimited) => Err(Refused::RateLimited),
            _ => Err(Refused::Code("bad_password")),
        }
    }

    // ---------- OIDC ----------

    /// The OIDC method `id` while it is on: what a sign-in goes through.
    fn oidc_method(&self, id: &str) -> Result<store::Oidc, LoginError> {
        self.oidc_any(id).and_then(|m| {
            if m.off {
                Err(LoginError::NoMethod)
            } else {
                Ok(m)
            }
        })
    }

    /// The OIDC method `id`, on or off: an administrator tests one that is off before
    /// turning it on (ADR 0060 §2.6).
    fn oidc_any(&self, id: &str) -> Result<store::Oidc, LoginError> {
        match self.sign_in_method(id) {
            Some(Method::Oidc(m)) => Ok(m),
            _ => Err(LoginError::NoMethod),
        }
    }

    fn idp_down(m: &store::Oidc, why: String) -> LoginError {
        warn!(method = %m.id, why, "oidc: the IdP did not answer");
        LoginError::IdpUnreachable {
            label: m.label.clone(),
        }
    }

    /// `POST /api/sso/<id>/start` (ADR 0060 §4, RFC 8252): the URL for the system browser
    /// and the attempt. `challenge` is S256 of the client's PKCE verifier.
    pub(crate) async fn sso_start(
        &self,
        id: &str,
        purpose: sso::Purpose,
        ret: sso::Return,
        challenge: &str,
    ) -> Result<(String, String), LoginError> {
        let m = if matches!(purpose, sso::Purpose::Test { .. }) {
            self.oidc_any(id)?
        } else {
            self.oidc_method(id)?
        };
        let Some(redirect_uri) = self.redirect_uri(id) else {
            warn!("oidc: gateway.public_url is not set: no redirect URI");
            return Err(Self::idp_down(&m, "no gateway.public_url".into()));
        };
        let p = match self.signin.providers.get(&m).await {
            Ok(p) => p,
            Err(oidc::OidcError::Unreachable(e) | oidc::OidcError::Refused(e)) => {
                return Err(Self::idp_down(&m, e))
            }
        };
        let fresh = matches!(purpose, sso::Purpose::StepUp { .. });
        let opened = self
            .signin
            .attempts
            .open(id, purpose, ret, challenge)
            .ok_or(LoginError::Unavailable)?;
        let url = oidc::auth_url(
            &p,
            &m,
            &oidc::AuthRequest {
                redirect_uri: &redirect_uri,
                state: &opened.state,
                nonce: &opened.nonce,
                verifier: &opened.verifier,
                fresh,
            },
        );
        Ok((url, opened.attempt))
    }

    async fn callback_outcome(
        &self,
        r: &sso::Returned,
        code: Option<&str>,
        error: Option<&str>,
        iss: Option<&str>,
    ) -> sso::Outcome {
        use sso::Failure;
        if let Some(e) = error {
            let e: String = e
                .chars()
                .filter(|c| c.is_ascii_graphic())
                .take(64)
                .collect();
            return Err(Failure::Cancelled(e));
        }
        let Some(code) = code.filter(|c| !c.is_empty() && c.len() <= 4096) else {
            return Err(Failure::Refused("the IdP returned no code".into()));
        };
        // on or off: the exchange decides what the answer may do
        let Ok(m) = self.oidc_any(&r.method) else {
            return Err(Failure::Refused("the sign-in method is gone".into()));
        };
        // RFC 9207: an IdP that names itself must be this method's issuer
        if iss.is_some_and(|i| i != m.issuer) {
            return Err(Failure::Refused(
                "the answer came from another issuer".into(),
            ));
        }
        let secret = self.method_secret(&Method::Oidc(m.clone()));
        let Some(secret) = secret else {
            return Err(Failure::Refused("no client secret is set".into()));
        };
        let Some(redirect_uri) = self.redirect_uri(&m.id) else {
            return Err(Failure::Refused("no gateway.public_url".into()));
        };
        let of = |e: oidc::OidcError| match e {
            oidc::OidcError::Unreachable(e) => Failure::Unreachable(e),
            oidc::OidcError::Refused(e) => Failure::Refused(e),
        };
        let p = self.signin.providers.get(&m).await.map_err(of)?;
        let tokens = oidc::redeem(&p, &m, &secret, code, &r.verifier, &redirect_uri)
            .await
            .map_err(of)?;
        let Some(id_token) = tokens.id_token else {
            return Err(Failure::Refused("the IdP sent no ID token".into()));
        };
        let mut person = self
            .signin
            .providers
            .person(&m, &p, &id_token, Some(&r.nonce))
            .await
            .map_err(of)?;
        // a step-up proves presence and nothing else: no attribute is read for it
        if !r.fresh {
            let access = tokens.access_token.as_ref().map(|t| t.as_str());
            person.attrs = people::read_oidc(&m, &p, &person.subject, &person.mapped, access).await;
        }
        if r.fresh {
            let now = wyrm_core::clock::now_s();
            if !person
                .auth_time
                .is_some_and(|t| now.saturating_sub(t) <= 300)
            {
                return Err(Failure::Refused(
                    "the IdP did not ask for the sign-in again".into(),
                ));
            }
        }
        Ok((person, tokens.refresh_token))
    }

    /// `GET /api/sso/<id>/callback`: the IdP's return. The state is checked and the code
    /// traded here; the client gets a one-time code of the gateway's own.
    pub(crate) async fn sso_callback(
        &self,
        id: &str,
        state: &str,
        code: Option<&str>,
        error: Option<&str>,
        iss: Option<&str>,
    ) -> CallbackEnd {
        let Some(r) = self.signin.attempts.returned(id, state) else {
            return CallbackEnd::Lost;
        };
        let outcome = self.callback_outcome(&r, code, error, iss).await;
        if let Err(e) = &outcome {
            warn!(method = id, why = ?e, "oidc: a sign-in did not complete");
        }
        let Some((code, ret)) = self.signin.attempts.finish(&r.attempt, outcome) else {
            return CallbackEnd::Lost;
        };
        let url = match &ret {
            sso::Return::Page => {
                return CallbackEnd::Page {
                    attempt: r.attempt,
                    code,
                }
            }
            sso::Return::Viewer { id, name } => self
                .viewer_return(id, name)
                .and_then(|base| sso::with_code(&base, &r.attempt, &code)),
            sso::Return::Scheme | sso::Return::Loopback(_) => ret.url(&r.attempt, &code),
        };
        match url {
            Some(url) => CallbackEnd::Redirect(url),
            // the viewer server was removed or disabled while the person was at the IdP
            None => {
                self.signin.attempts.drop_attempt(&r.attempt);
                CallbackEnd::Lost
            }
        }
    }

    fn sso_failure(&self, method: &str, f: sso::Failure) -> LoginError {
        match f {
            sso::Failure::Cancelled(e) => LoginError::SsoCancelled(e),
            sso::Failure::Refused(e) => LoginError::SsoRefused(e),
            sso::Failure::Unreachable(_) => match self.oidc_any(method) {
                Ok(m) => LoginError::IdpUnreachable { label: m.label },
                Err(e) => e,
            },
        }
    }

    /// The record and the sealed refresh token of a person the IdP signed in.
    fn oidc_signed_in(
        &self,
        id: &str,
        person: &oidc::Person,
        refresh: Option<Zeroizing<String>>,
        ip: ClientAddr,
    ) -> Result<SignedIn, LoginError> {
        let m = Method::Oidc(self.oidc_method(id)?);
        let who = self
            .company_signed_in(
                &m,
                &person.name,
                &person.subject,
                person.groups.clone(),
                Amr::Sso,
            )
            .inspect_err(|e| {
                let reason = match e {
                    LoginError::NameClash(_) => "name_clash",
                    LoginError::AccountDisabled => "disabled",
                    _ => "bad_credentials",
                };
                self.failed(&person.name, ip, reason);
            })?;
        // a sign-in without a refresh token forgets an older one
        let sealed = refresh.and_then(|t| {
            self.signin
                .key
                .seal(&seal::refresh_aad(id, &person.subject), t.as_bytes())
        });
        self.store()
            .apply(Op::SetRefresh {
                name: who.name.clone(),
                refresh: sealed,
            })
            .map_err(|e| {
                tracing::error!(error = %e, "sign-in: the refresh token was not saved");
                LoginError::Unavailable
            })?;
        if let Some(r) = &person.attrs {
            self.keep_attrs(&who.name, r);
        }
        self.audit(AuditEvent::LoginOk {
            user: who.name.clone(),
            ip,
        });
        Ok(who)
    }

    /// `POST /api/sso/exchange {attempt, code, verifier}`.
    pub(crate) fn sso_exchange(
        &self,
        attempt: &str,
        code: &str,
        verifier: &str,
        ip: ClientAddr,
    ) -> Result<Exchanged, LoginError> {
        let Some(t) = self.signin.attempts.take(attempt, code, Some(verifier)) else {
            self.failed("", ip, "sso_code");
            return Err(LoginError::Invalid);
        };
        if let sso::Return::Viewer { id, name } = &t.ret {
            if self.viewer_return(id, name).is_none() {
                self.failed("", ip, "sso_viewer");
                return Err(LoginError::Invalid);
            }
        }
        let (person, refresh) = t.outcome.map_err(|f| self.sso_failure(&t.method, f))?;
        match t.purpose {
            sso::Purpose::Login { device } => {
                let who = self.oidc_signed_in(&t.method, &person, refresh, ip)?;
                if let Some(d) = device.as_deref() {
                    // the device saw a company sign-in: its `reauth_days` start again
                    self.password_seen(&who.name, d)
                        .map_err(|_gone| LoginError::Unavailable)?;
                }
                let (session, exp) = self.mint_session(&who)?;
                Ok(Exchanged::Session { session, exp, who })
            }
            sso::Purpose::Test { .. } => {
                let m = Method::Oidc(self.oidc_any(&t.method)?);
                let roles = self.known_roles(m.roles_for(&person.groups));
                Ok(Exchanged::Test {
                    person: Box::new(person),
                    roles,
                    method: Some(Box::new(m)),
                })
            }
            sso::Purpose::StepUp { user, jti } => {
                let known = {
                    let store = self.store();
                    let db = store.state();
                    db.company_name(&t.method, &person.subject) == Some(user.as_str())
                };
                if !known {
                    return Err(LoginError::SsoRefused(
                        "another account signed in at the IdP".into(),
                    ));
                }
                self.note_fresh(jti);
                self.audit(AuditEvent::StepUp {
                    user,
                    method: "sso",
                    request: String::new(),
                });
                Ok(Exchanged::Confirmed)
            }
            sso::Purpose::OAuth { .. } => Err(LoginError::Invalid),
        }
    }

    /// The person of the gateway's own sign-in page (`/oauth/authorize`) after the IdP.
    pub(crate) fn sso_page_take(
        &self,
        attempt: &str,
        code: &str,
        ip: ClientAddr,
    ) -> Result<SignedIn, LoginError> {
        let t = self
            .signin
            .attempts
            .take(attempt, code, None)
            .ok_or(LoginError::Invalid)?;
        if !matches!(t.purpose, sso::Purpose::OAuth { .. }) {
            return Err(LoginError::Invalid);
        }
        let (person, refresh) = t.outcome.map_err(|f| self.sso_failure(&t.method, f))?;
        self.oidc_signed_in(&t.method, &person, refresh, ip)
    }

    /// Ask the IdP about one person whose check is due, or whose attributes are read again
    /// (ADR 0061 §2.5). One refresh at a time for each person: a caller that waited for
    /// another one's refresh does not refresh again with the token that one replaced.
    pub(crate) async fn recheck_one(&self, name: &str, m: &store::Oidc, c: &users::Company) {
        let guard = self.signin.people.guard(&(m.id.clone(), c.subject.clone()));
        let _held = guard.lock().await;
        let now_c = self.user(name).and_then(|u| u.company).filter(|x| {
            x.source == m.id
                && x.subject == c.subject
                && x.checked == c.checked
                && x.refresh == c.refresh
        });
        let Some(c) = now_c else {
            return;
        };
        self.recheck_held(name, m, &c).await;
    }

    async fn recheck_held(&self, name: &str, m: &store::Oidc, c: &users::Company) {
        let Some(sealed) = c.refresh.as_deref() else {
            return;
        };
        let aad = seal::refresh_aad(&m.id, &c.subject);
        let (Some(token), Some(secret)) = (
            self.signin.key.open(&aad, sealed),
            self.method_secret(&Method::Oidc(m.clone())),
        ) else {
            warn!(
                user = name,
                "oidc: the refresh token or the client secret does not open"
            );
            self.attrs_failed(name);
            return;
        };
        let p = match self.signin.providers.get(m).await {
            Ok(p) => p,
            Err(e) => {
                warn!(method = %m.id, why = ?e, "oidc: re-check waits for the IdP");
                self.attrs_failed(name);
                return;
            }
        };
        let tokens = match oidc::refresh(&p, m, &secret, &token).await {
            oidc::Refreshed::Tokens(t) => t,
            oidc::Refreshed::Unreachable(why) => {
                warn!(method = %m.id, why, "oidc: re-check waits for the IdP");
                self.attrs_failed(name);
                return;
            }
            oidc::Refreshed::Refused => {
                // the person left the directory, or their access was taken away
                let dropped = self.store().apply(Op::SetRefresh {
                    name: name.to_owned(),
                    refresh: None,
                });
                if let Err(e) = dropped {
                    // the sessions end all the same; the next check is refused again
                    warn!(user = name, error = %e, "oidc: the refused token was not dropped");
                }
                self.end_company_sessions(name, "recheck_refused");
                return;
            }
        };
        // the groups as now, when the IdP sends a new ID token; else as they were
        let mut groups = c.groups.clone();
        let mut mapped = None;
        if let Some(id_token) = &tokens.id_token {
            match self.signin.providers.person(m, &p, id_token, None).await {
                Ok(person) if person.subject == c.subject => {
                    groups = person.groups;
                    mapped = Some(person.mapped);
                }
                Ok(_) => {
                    self.end_company_sessions(name, "recheck_refused");
                    return;
                }
                Err(e) => {
                    warn!(method = %m.id, why = ?e, "oidc: the refreshed ID token is not read");
                    self.attrs_failed(name);
                    return;
                }
            }
        }
        let Some(ended) = self.save_recheck(name, m, c, groups, tokens.refresh_token, &aad) else {
            return;
        };
        if ended {
            self.audit(AuditEvent::SessionsEnded {
                user: name.to_owned(),
                why: "no_role_left",
            });
            return;
        }
        let access = tokens.access_token.as_ref().map(|t| t.as_str());
        self.recheck_attrs(name, m, &p, &c.subject, mapped.as_ref(), access)
            .await;
    }

    /// The record after a re-check: the groups and their roles, and the new refresh token
    /// when the IdP sent one. `Some(true)` when no role is left (the sessions ended);
    /// `None` when the record was not saved.
    fn save_recheck(
        &self,
        name: &str,
        m: &store::Oidc,
        c: &users::Company,
        groups: Vec<String>,
        refresh: Option<Zeroizing<String>>,
        aad: &str,
    ) -> Option<bool> {
        let roles = self.known_roles(Method::Oidc(m.clone()).roles_for(&groups));
        let now = wyrm_core::clock::now_s();
        let mut store = self.store();
        let before = store.state().users.get(name).map(|u| u.gen);
        let applied = store.apply(Op::Company {
            name: name.to_owned(),
            source: m.id.clone(),
            subject: c.subject.clone(),
            roles,
            groups,
            at: now,
            sign_in: false,
        });
        if let Err(e) = applied {
            warn!(user = name, error = %e, "oidc: the re-check was not saved");
            return None;
        }
        if let Some(t) = refresh {
            if let Some(sealed) = self.signin.key.seal(aad, t.as_bytes()) {
                let kept = store.apply(Op::SetRefresh {
                    name: name.to_owned(),
                    refresh: Some(sealed),
                });
                if let Err(e) = kept {
                    warn!(user = name, error = %e, "oidc: the new refresh token was not saved");
                }
            }
        }
        let after = store.state().users.get(name).map(|u| u.gen);
        Some(before != after)
    }

    /// The attributes after a refresh (ADR 0061 §2.5): from the new ID token, or from
    /// UserInfo with the new access token. A refresh answer without an ID token is no
    /// failure: the values stay as they are.
    async fn recheck_attrs(
        &self,
        name: &str,
        m: &store::Oidc,
        p: &oidc::Provider,
        subject: &str,
        mapped: Option<&oidc::Mapped>,
        access: Option<&str>,
    ) {
        let Some(a) = &m.attributes else {
            return;
        };
        let none = oidc::Mapped::default();
        let mapped = match (a.from, mapped) {
            (attrs::AttrSource::IdToken, None) => return,
            (_, Some(x)) => x,
            (attrs::AttrSource::UserInfo, None) => &none,
        };
        if let Some(r) = people::read_oidc(m, p, subject, mapped, access).await {
            self.keep_attrs(name, &r);
        }
    }

    /// The periodic work of company sign-in (ADR 0060 §3.5): the OIDC re-check of people
    /// whose `recheck_h` is due, roles by hand that reached their end, and requests past
    /// their 7 days. Run every minute while the gateway serves.
    pub async fn recheck_company(&self) {
        self.recheck_at(wyrm_core::clock::now_s()).await;
    }

    /// [`Gateway::recheck_company`] as it will run `after_s` seconds from now (tests: a
    /// re-check that is due without the wait).
    #[cfg(feature = "testkit")]
    pub async fn recheck_company_after(&self, after_s: u64) {
        self.recheck_at(wyrm_core::clock::now_s() + after_s).await;
    }

    async fn recheck_at(&self, now: u64) {
        let (due, ended, purge) = {
            let store = self.store();
            let db = store.state();
            let mut due = Vec::new();
            let mut ended = Vec::new();
            for (name, u) in &db.users {
                if u.hand_role_ended(now) {
                    ended.push(name.clone());
                }
                let Some(c) = &u.company else { continue };
                if let Some(Method::Oidc(m)) = db.sign_in.get(&c.source).filter(|m| !m.off()) {
                    let every = u64::from(m.recheck_h) * 3600;
                    if !u.disabled && c.refresh.is_some() && now.saturating_sub(c.checked) >= every
                    {
                        due.push((name.clone(), m.clone(), c.clone()));
                    }
                }
            }
            let purge = db
                .requests
                .values()
                .any(|r| now.saturating_sub(r.at) >= REQUEST_TTL_S);
            (due, ended, purge)
        };
        for name in ended {
            let op = Op::ExpireHandRoles {
                name: name.clone(),
                now,
            };
            match self.store().apply(op) {
                Ok(_) => self.audit(AuditEvent::SessionsEnded {
                    user: name,
                    why: "hand_role_ended",
                }),
                // `roles_at` no longer counts the role; the record is cut at the next minute
                Err(e) => warn!(user = %name, error = %e, "an ended role was not cut"),
            }
        }
        if purge {
            let purged = self
                .store()
                .apply(Op::PurgeRequests(now.saturating_sub(REQUEST_TTL_S)));
            if let Err(e) = purged {
                warn!(error = %e, "old access requests were not removed");
            }
        }
        for (name, m, c) in due {
            self.recheck_one(&name, &m, &c).await;
        }
        self.sweep_attrs();
    }

    // ---------- requests and roles by hand ----------

    /// `POST /api/access-request {message}`: a person without a role asks (one open
    /// request per person). The request's id.
    pub fn ask_access(&self, p: &Principal, message: &str) -> Result<String> {
        let message = message.trim();
        if message.chars().count() > store::MAX_MESSAGE
            || message.chars().any(|c| c.is_control() && c != '\n')
        {
            return Err(Error::Rejected(format!(
                "message: at most {} characters",
                store::MAX_MESSAGE
            )));
        }
        let now = wyrm_core::clock::now_s();
        let mut store = self.store();
        let db = store.state();
        let Some(u) = db.users.get(&p.name).filter(|u| u.company.is_some()) else {
            return Err(Error::Rejected(
                "only a company account without a role asks for access".into(),
            ));
        };
        if !u.roles_at(now).is_empty() {
            return Err(Error::Rejected("this account has a role".into()));
        }
        if db
            .requests
            .values()
            .any(|r| r.name == p.name && r.open(now))
        {
            return Err(Error::Conflict("already_asked"));
        }
        let id = wyrm_core::hex::encode(
            crate::rng::bytes::<8>().map_err(|e| Error::Rejected(e.to_string()))?,
        );
        store.apply(Op::AskAccess {
            id: id.clone(),
            name: p.name.clone(),
            message: message.to_owned(),
            at: now,
        })?;
        drop(store);
        self.audit(AuditEvent::AccessRequested {
            user: p.name.clone(),
        });
        self.signin.answered.send_modify(|n| *n += 1);
        Ok(id)
    }

    /// The request of `name`, with its id.
    pub fn access_request_of(&self, name: &str) -> Option<(String, AccessRequest)> {
        let store = self.store();
        store
            .state()
            .requests
            .iter()
            .find(|(_, r)| r.name == name)
            .map(|(id, r)| (id.clone(), r.clone()))
    }

    /// Every request, the newest first.
    pub fn access_requests(&self) -> Vec<(String, AccessRequest)> {
        let store = self.store();
        let mut all: Vec<(String, AccessRequest)> = store
            .state()
            .requests
            .iter()
            .map(|(id, r)| (id.clone(), r.clone()))
            .collect();
        all.sort_by_key(|r| std::cmp::Reverse(r.1.at));
        all
    }

    /// An admin answers request `id`: `give` a role by hand (until `until`), or decline.
    /// The person's open session sees it at once; no generation moves.
    pub fn answer_access(
        &self,
        by: &Principal,
        id: &str,
        give: Option<(String, Option<u64>)>,
    ) -> Result<()> {
        let now = wyrm_core::clock::now_s();
        if let Some((role, until)) = &give {
            self.check_roles(std::slice::from_ref(role))?;
            if until.is_some_and(|u| u <= now) {
                return Err(Error::Rejected("until: a time to come".into()));
            }
        }
        let mut store = self.store();
        let Some(r) = store.state().requests.get(id) else {
            return Err(Error::NotFound(format!("no request {id}")));
        };
        if !r.open(now) {
            return Err(Error::Rejected(
                "the request is answered or older than 7 days".into(),
            ));
        }
        let user = r.name.clone();
        let (role, until) = give.clone().unzip();
        store.apply(Op::AnswerAccess {
            id: id.to_owned(),
            by: format!("user:{}", by.name),
            at: now,
            role,
            until: until.flatten(),
        })?;
        drop(store);
        let by = format!("user:{}", by.name);
        self.audit(match give {
            Some((role, until)) => AuditEvent::AccessGiven {
                user,
                role,
                until,
                by,
            },
            None => AuditEvent::AccessDeclined { user, by },
        });
        self.signin.answered.send_modify(|n| *n += 1);
        Ok(())
    }

    /// Add a role by hand to the company user `name` (ADR 0060 §3.2).
    pub fn add_hand_role(
        &self,
        by: &Principal,
        name: &str,
        role: &str,
        until: Option<u64>,
    ) -> Result<()> {
        let now = wyrm_core::clock::now_s();
        self.check_roles(&[role.to_owned()])?;
        if until.is_some_and(|u| u <= now) {
            return Err(Error::Rejected("until: a time to come".into()));
        }
        self.store().apply(Op::HandRole {
            name: name.to_owned(),
            role: role.to_owned(),
            until,
            by: format!("user:{}", by.name),
            at: now,
        })?;
        Ok(())
    }

    pub fn drop_hand_role(&self, name: &str, role: &str) -> Result<()> {
        self.store().apply(Op::DropHandRole {
            name: name.to_owned(),
            role: role.to_owned(),
        })?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The seed marks of methods without an attribute mapping as SCHEMA 7 made them (commit
    /// 042e5f47): an upgrade leaves every file's method that did not change as it is, so
    /// the file does not win over an edit made in Studio once (ADR 0061 §2.1).
    #[test]
    fn a_seed_mark_stays_what_it_was() {
        const MARKS: [&str; 3] = [
            "89af0a84340b04f172e4a83fa815417b1ec5ff7847dd055563599388ae6abe91",
            "2de9312bbc44d0e355b9f4c9160fbc05b8873422da3bace23c4bdf078dacc14c",
            "e686c46f03125d26931612136bb4069aa99210eddcb996e7bbac63230f578d03",
        ];
        let st = State::new(b"golden state key").unwrap();
        for (m, want) in store::tests::golden_methods().iter().zip(MARKS) {
            let mark = st.seed_mark(m, Some("file secret")).unwrap();
            assert_eq!(wyrm_core::hex::encode(&mark), want, "{}", m.id());
        }
    }

    #[test]
    fn account_names_come_from_both_forms() {
        assert_eq!(
            account_name("Olena.K@corp.example").as_deref(),
            Some("olena.k")
        );
        assert_eq!(account_name("CORP\\olena.k").as_deref(), Some("olena.k"));
        assert_eq!(account_name("olena k"), None, "a space is no user name");
        assert_eq!(account_name("@corp"), None);
    }
}
