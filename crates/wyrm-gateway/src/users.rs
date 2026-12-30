//! User accounts, persisted with `wyrm-state` (the broker owns them, ADR
//! 0003). Passwords are argon2id PHC strings; hashing happens before the
//! operation is logged, so the WAL never sees a plaintext password.

pub(crate) mod api;

use crate::devices::{KeyAlg, Platform};
use crate::signin::store::{AccessRequest, Answer, LocalMode, Method, SignIn};
use crate::viewers::Viewer;
use argon2::password_hash::{PasswordHash, PasswordHasher, SaltString};
use argon2::{Argon2, PasswordVerifier};
use minicbor::{decode, encode, Decode, Decoder, Encode, Encoder};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeMap;
use wyrm_core::Perm;

/// Longest accepted password: argon2 input is bounded to keep logins cheap.
pub const MAX_PASSWORD: usize = 1024;
pub const MIN_PASSWORD: usize = 8;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct User {
    /// argon2id PHC string; empty for a company user (no local password).
    pub hash: String,
    /// A local user's roles. For a company user: the roles its groups gave at the last
    /// sign-in or check (`role_map`); the roles by hand are in [`Company::by_hand`].
    pub roles: Vec<String>,
    pub disabled: bool,
    /// Set from the store-wide counter at creation, password change and
    /// disable: older sessions stop, also those of an earlier user with the
    /// same name (the counter never goes back).
    pub gen: u64,
    /// The record of a company sign-in (ADR 0060 §3); `None` for a local account.
    #[serde(default)]
    pub company: Option<Company>,
}

/// What the gateway keeps of a person who signs in with a company account (ADR 0060 §3).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Company {
    /// The id of the sign-in method.
    pub source: String,
    /// The id the source gives the person and never changes (the IdP's subject claim, the
    /// directory entry's unique id, else its DN): a renamed account stays the same person.
    pub subject: String,
    /// Roles an admin added on top of the groups.
    pub by_hand: Vec<HandRole>,
    /// The groups as last read (shown to admins and to the person without a role).
    pub groups: Vec<String>,
    /// The IdP's refresh token, sealed (`signin::seal`); never returned by any call.
    pub refresh: Option<Vec<u8>>,
    /// The last company sign-in, Unix seconds.
    pub signed_in: u64,
    /// The last time the groups were read (a sign-in or a re-check).
    pub checked: u64,
}

/// A role an admin gave by hand (ADR 0060 §3.2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandRole {
    pub role: String,
    /// Unix seconds; `None` = no end.
    pub until: Option<u64>,
    /// `user:<admin>`.
    pub by: String,
    pub at: u64,
}

impl User {
    /// The roles that count at `now`: the user's own (a company user's from its groups)
    /// and the roles by hand that have not ended.
    pub fn roles_at(&self, now: u64) -> Vec<String> {
        let mut out = self.roles.clone();
        if let Some(c) = &self.company {
            for h in &c.by_hand {
                if h.until.is_none_or(|u| u > now) && !out.contains(&h.role) {
                    out.push(h.role.clone());
                }
            }
        }
        out
    }

    /// A role by hand has reached its end at `now`.
    pub fn hand_role_ended(&self, now: u64) -> bool {
        self.company
            .as_ref()
            .is_some_and(|c| c.by_hand.iter().any(|h| h.until.is_some_and(|u| u <= now)))
    }
}

#[derive(Debug, Encode, Decode)]
pub enum Op {
    #[n(0)]
    AddUser {
        #[n(0)]
        name: String,
        #[n(1)]
        hash: String,
        #[n(2)]
        roles: Vec<String>,
    },
    #[n(1)]
    SetPassword {
        #[n(0)]
        name: String,
        #[n(1)]
        hash: String,
    },
    #[n(2)]
    SetRoles {
        #[n(0)]
        name: String,
        #[n(1)]
        roles: Vec<String>,
    },
    #[n(3)]
    Disable {
        #[n(0)]
        name: String,
        #[n(1)]
        disabled: bool,
    },
    #[n(4)]
    RemoveUser(#[n(0)] String),
    /// Replace the grants of one role (`sys/~act/update_permissions`); the
    /// stored list overrides the configured role of the same name.
    #[n(5)]
    SetRole {
        #[n(0)]
        role: String,
        /// In match order.
        #[n(1)]
        grants: Vec<RoleGrant>,
    },
    /// A device key of `user` (ADR 0050): only its public key.
    #[n(6)]
    AddDevice {
        #[n(0)]
        id: String,
        #[n(1)]
        user: String,
        #[n(2)]
        name: String,
        /// By name, as the `String` it was.
        #[n(3)]
        platform: Platform,
        /// By name (`es256`, `rs256`), as the `String` it was.
        #[n(4)]
        alg: KeyAlg,
        #[n(5)]
        public_key: Vec<u8>,
        #[n(6)]
        attestation: Option<Vec<u8>>,
        /// Also the time the password was last used with this device.
        #[n(7)]
        at: u64,
    },
    /// A device login.
    #[n(7)]
    DeviceUsed {
        #[n(0)]
        id: String,
        #[n(1)]
        at: u64,
    },
    /// The password was used on the device (a password login that named it).
    #[n(8)]
    DevicePassword {
        #[n(0)]
        id: String,
        #[n(1)]
        at: u64,
    },
    /// An admin removed another user's device: the record stays as a tombstone, so the
    /// device hears why and its owner sees who.
    #[n(9)]
    RemoveDevice {
        #[n(0)]
        id: String,
        #[n(1)]
        by: String,
        #[n(2)]
        at: u64,
    },
    /// The record goes (its owner turned it off, or forgot a tombstone).
    #[n(10)]
    ForgetDevice(#[n(0)] String),
    /// Sign out everywhere: a new generation ends every session and signs every device
    /// out, as a password change does.
    #[n(11)]
    EndSessions(#[n(0)] String),
    /// Add or replace a sign-in method (ADR 0060 §2), its secret sealed.
    #[n(12)]
    PutMethod(#[n(0)] Method),
    #[n(13)]
    RemoveMethod(#[n(0)] String),
    /// The local-account mode an admin chose; `None` = the default by rule.
    #[n(14)]
    SetLocal(#[n(0)] Option<LocalMode>),
    /// A company sign-in or re-check of `name` (ADR 0060 §3): the record is made at the
    /// first one, found again by `(source, subject)` under a new name, and its roles from
    /// groups replaced. Roles that end with none left end the person's sessions.
    #[n(15)]
    Company {
        #[n(0)]
        name: String,
        #[n(1)]
        source: String,
        #[n(2)]
        subject: String,
        /// From the groups, by the method's `role_map`.
        #[n(3)]
        roles: Vec<String>,
        #[n(4)]
        groups: Vec<String>,
        #[n(5)]
        at: u64,
        /// A sign-in (the person proved who they are), not a re-check.
        #[n(6)]
        sign_in: bool,
    },
    /// The sealed refresh token of a company user; `None` forgets it.
    #[n(16)]
    SetRefresh {
        #[n(0)]
        name: String,
        #[n(1)]
        refresh: Option<Vec<u8>>,
    },
    /// A role by hand for a company user (replaces the same role).
    #[n(17)]
    HandRole {
        #[n(0)]
        name: String,
        #[n(1)]
        role: String,
        #[n(2)]
        until: Option<u64>,
        #[n(3)]
        by: String,
        #[n(4)]
        at: u64,
    },
    /// Remove a role by hand; with no role left the person's sessions end.
    #[n(18)]
    DropHandRole {
        #[n(0)]
        name: String,
        #[n(1)]
        role: String,
    },
    /// Roles by hand that ended by `now` go, and the person's sessions end.
    #[n(19)]
    ExpireHandRoles {
        #[n(0)]
        name: String,
        #[n(1)]
        now: u64,
    },
    /// A person without a role asks for access (one request per person).
    #[n(20)]
    AskAccess {
        #[n(0)]
        id: String,
        #[n(1)]
        name: String,
        #[n(2)]
        message: String,
        #[n(3)]
        at: u64,
    },
    /// An admin answers a request; `role` gives it by hand (until `until`), none declines.
    #[n(21)]
    AnswerAccess {
        #[n(0)]
        id: String,
        #[n(1)]
        by: String,
        #[n(2)]
        at: u64,
        #[n(3)]
        role: Option<String>,
        #[n(4)]
        until: Option<u64>,
    },
    /// Requests asked before `before` go.
    #[n(22)]
    PurgeRequests(#[n(0)] u64),
    /// A new viewer server (ADR 0078 §1); refused for a known id or key.
    #[n(23)]
    AddViewer {
        #[n(0)]
        id: String,
        #[n(1)]
        viewer: Viewer,
    },
    #[n(24)]
    EnableViewer {
        #[n(0)]
        id: String,
        #[n(1)]
        enabled: bool,
    },
    #[n(25)]
    RemoveViewer(#[n(0)] String),
}

/// Device records one user may have, tombstones and signed-out ones included; past it the
/// oldest that cannot log in go first.
pub const MAX_DEVICE_RECORDS: usize = 32;

/// A device key (ADR 0050 §1.1). The gateway keeps the public key only.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Device {
    pub user: String,
    /// The user's generation at registration: a later one signs the device out.
    pub user_gen: u64,
    pub name: String,
    pub platform: Platform,
    pub alg: KeyAlg,
    pub public_key: Vec<u8>,
    pub attestation: Option<Vec<u8>>,
    pub added: u64,
    pub last_used: u64,
    /// When the password was last used on this device.
    pub password_at: u64,
    /// `(by, at)` when an admin removed it.
    pub removed: Option<(String, u64)>,
}

/// One grant of a role as the store keeps it. The level is a [`Perm`] in
/// memory and its wire code on disk, in the layout SCHEMA 5 wrote for
/// `(String, u8)`: CBOR `[key, code]` in the WAL, the same tuple in the
/// snapshot. A code this build does not know refuses the record, so the
/// store does not open (ADR 0029 item 12): a grant is never dropped on
/// read, and a role never widens because a restricting grant before a broad
/// one went missing (typing audit 2026-11-15, T4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoleGrant {
    /// Key expression; `{site}` stands for the gateway's site.
    pub key: String,
    pub perm: Perm,
}

fn unknown_code(key: &str, code: u8) -> String {
    format!("role grant on {key}: unknown level code {code} (written by a newer WYRM?)")
}

impl<C> Encode<C> for RoleGrant {
    fn encode<W: encode::Write>(
        &self,
        e: &mut Encoder<W>,
        _ctx: &mut C,
    ) -> Result<(), encode::Error<W::Error>> {
        e.array(2)?.str(&self.key)?.u8(self.perm.code())?;
        Ok(())
    }
}

impl<'b, C> Decode<'b, C> for RoleGrant {
    fn decode(d: &mut Decoder<'b>, _ctx: &mut C) -> Result<Self, decode::Error> {
        if d.array()? != Some(2) {
            return Err(decode::Error::message(
                "role grant: [key, level code] expected",
            ));
        }
        let key = d.str()?.to_owned();
        let code = d.u8()?;
        let perm =
            Perm::try_from(code).map_err(|c| decode::Error::message(unknown_code(&key, c)))?;
        Ok(Self { key, perm })
    }
}

impl Serialize for RoleGrant {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        (&self.key, self.perm.code()).serialize(s)
    }
}

impl<'de> Deserialize<'de> for RoleGrant {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let (key, code) = <(String, u8)>::deserialize(d)?;
        let perm =
            Perm::try_from(code).map_err(|c| serde::de::Error::custom(unknown_code(&key, c)))?;
        Ok(Self { key, perm })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct UserDb {
    pub users: BTreeMap<String, User>,
    /// Next generation; survives `RemoveUser`.
    pub next_gen: u64,
    /// Roles changed at runtime: role → grants in match order.
    #[serde(default)]
    pub roles: BTreeMap<String, Vec<RoleGrant>>,
    /// Device keys by id (ADR 0050).
    #[serde(default)]
    pub devices: BTreeMap<String, Device>,
    /// Company sign-in methods and the local-account mode (ADR 0060 §2).
    #[serde(default)]
    pub sign_in: SignIn,
    /// Access requests by id (ADR 0060 §3.3).
    #[serde(default)]
    pub requests: BTreeMap<String, AccessRequest>,
    /// Viewer servers by id (ADR 0078).
    #[serde(default)]
    pub viewers: BTreeMap<String, Viewer>,
}

impl UserDb {
    fn bump(&mut self) -> u64 {
        self.next_gen += 1;
        self.next_gen
    }

    fn get_mut(&mut self, name: &str) -> Result<&mut User, String> {
        self.users
            .get_mut(name)
            .ok_or_else(|| format!("no user {name}"))
    }

    fn company_mut(&mut self, name: &str) -> Result<&mut Company, String> {
        self.get_mut(name)?
            .company
            .as_mut()
            .ok_or_else(|| format!("{name} is a local account"))
    }

    /// The name of the company user `(source, subject)`.
    pub fn company_name(&self, source: &str, subject: &str) -> Option<&str> {
        self.users
            .iter()
            .find(|(_, u)| {
                u.company
                    .as_ref()
                    .is_some_and(|c| c.source == source && c.subject == subject)
            })
            .map(|(n, _)| n.as_str())
    }

    /// New generation for `name` when it has no role left at `now` and had one.
    fn end_if_no_role(&mut self, name: &str, had: bool, now: u64) -> Result<(), String> {
        if had && self.get_mut(name)?.roles_at(now).is_empty() {
            let gen = self.bump();
            self.get_mut(name)?.gen = gen;
        }
        Ok(())
    }

    fn device_mut(&mut self, id: &str) -> Result<&mut Device, String> {
        self.devices
            .get_mut(id)
            .ok_or_else(|| format!("no device {id}"))
    }

    /// Can `d` log in now: not removed, and its owner's generation has not moved.
    pub fn device_active(&self, d: &Device) -> bool {
        d.removed.is_none() && self.users.get(&d.user).is_some_and(|u| u.gen == d.user_gen)
    }

    /// Keep `user` within [`MAX_DEVICE_RECORDS`]: drop the oldest records that cannot log in.
    fn prune_devices(&mut self, user: &str) {
        loop {
            let mine: Vec<(&String, &Device)> = self
                .devices
                .iter()
                .filter(|(_, d)| d.user == user)
                .collect();
            if mine.len() <= MAX_DEVICE_RECORDS {
                return;
            }
            let Some(oldest) = mine
                .iter()
                .filter(|(_, d)| !self.device_active(d))
                .min_by_key(|(id, d)| (d.removed.as_ref().map_or(d.added, |r| r.1), *id))
                .map(|(id, _)| (*id).clone())
            else {
                return;
            };
            self.devices.remove(&oldest);
        }
    }
}

impl wyrm_state::State for UserDb {
    // 4: grant keys renamed by spec 0.2.0 (`SetRole` replays them renamed)
    // 5: device keys (ADR 0050)
    // 6: company sign-in (ADR 0060): methods, company records, roles by hand, requests
    // 7: a sign-in method can be off (ADR 0060 §2.6)
    // 8: a sign-in method can map identity attributes (ADR 0061); the values are never here
    // 9: viewer servers (ADR 0078)
    const SCHEMA: u32 = 9;
    type Op = Op;

    fn apply(&mut self, op: &Op) -> Result<(), String> {
        match op {
            Op::AddUser { name, hash, roles } => {
                if self.users.contains_key(name) {
                    return Err(format!("user {name} exists"));
                }
                let gen = self.bump();
                self.users.insert(
                    name.clone(),
                    User {
                        hash: hash.clone(),
                        roles: roles.clone(),
                        disabled: false,
                        gen,
                        company: None,
                    },
                );
            }
            Op::SetPassword { name, hash } => {
                if self.get_mut(name)?.company.is_some() {
                    return Err(format!(
                        "{name} signs in with a company account: no password"
                    ));
                }
                let gen = self.bump();
                let u = self.get_mut(name)?;
                u.hash = hash.clone();
                u.gen = gen;
            }
            Op::SetRoles { name, roles } => {
                let u = self.get_mut(name)?;
                if u.company.is_some() {
                    return Err(format!(
                        "{name} signs in with a company account: its roles come from its \
                         groups, add a role by hand instead"
                    ));
                }
                u.roles = roles.clone();
            }
            Op::Disable { name, disabled } => {
                let was = self.get_mut(name)?.disabled;
                let gen = (*disabled && !was).then(|| self.bump());
                let u = self.get_mut(name)?;
                if let Some(g) = gen {
                    u.gen = g;
                }
                u.disabled = *disabled;
            }
            Op::RemoveUser(name) => {
                self.users
                    .remove(name)
                    .ok_or_else(|| format!("no user {name}"))?;
                self.devices.retain(|_, d| &d.user != name);
                self.requests.retain(|_, r| &r.name != name);
            }
            Op::AddDevice {
                id,
                user,
                name,
                platform,
                alg,
                public_key,
                attestation,
                at,
            } => {
                if self.devices.contains_key(id) {
                    return Err(format!("device {id} exists"));
                }
                let user_gen = self.get_mut(user)?.gen;
                self.devices.insert(
                    id.clone(),
                    Device {
                        user: user.clone(),
                        user_gen,
                        name: name.clone(),
                        platform: *platform,
                        alg: *alg,
                        public_key: public_key.clone(),
                        attestation: attestation.clone(),
                        added: *at,
                        last_used: *at,
                        password_at: *at,
                        removed: None,
                    },
                );
                self.prune_devices(user);
            }
            Op::DeviceUsed { id, at } => self.device_mut(id)?.last_used = *at,
            Op::DevicePassword { id, at } => self.device_mut(id)?.password_at = *at,
            Op::RemoveDevice { id, by, at } => {
                let d = self.device_mut(id)?;
                if d.removed.is_none() {
                    d.removed = Some((by.clone(), *at));
                }
                let user = d.user.clone();
                self.prune_devices(&user);
            }
            Op::ForgetDevice(id) => {
                self.devices
                    .remove(id)
                    .ok_or_else(|| format!("no device {id}"))?;
            }
            Op::EndSessions(name) => {
                let gen = self.bump();
                self.get_mut(name)?.gen = gen;
            }
            Op::PutMethod(_)
            | Op::RemoveMethod(_)
            | Op::SetLocal(_)
            | Op::Company { .. }
            | Op::SetRefresh { .. } => self.apply_company(op)?,
            Op::HandRole { .. }
            | Op::DropHandRole { .. }
            | Op::ExpireHandRoles { .. }
            | Op::AskAccess { .. }
            | Op::AnswerAccess { .. }
            | Op::PurgeRequests(_) => self.apply_access(op)?,
            Op::AddViewer { id, viewer } => {
                if self.viewers.contains_key(id)
                    || self.viewers.values().any(|v| v.key == viewer.key)
                {
                    return Err(format!("viewer server {id} exists"));
                }
                self.viewers.insert(id.clone(), viewer.clone());
            }
            Op::EnableViewer { id, enabled } => {
                self.viewers
                    .get_mut(id)
                    .ok_or_else(|| format!("no viewer server {id}"))?
                    .enabled = *enabled;
            }
            Op::RemoveViewer(id) => {
                self.viewers
                    .remove(id)
                    .ok_or_else(|| format!("no viewer server {id}"))?;
            }
            Op::SetRole { role, grants } => {
                if !valid_name(role) {
                    return Err(format!("bad role name {role:?}"));
                }
                // keys stored before spec 0.2.0 under their new names
                let grants = grants
                    .iter()
                    .map(|g| RoleGrant {
                        key: wyrm_core::keyspace::renamed(&g.key).into_owned(),
                        perm: g.perm,
                    })
                    .collect();
                self.roles.insert(role.clone(), grants);
            }
        }
        Ok(())
    }
}

impl UserDb {
    /// The changes of sign-in methods and of company records (ADR 0060).
    fn apply_company(&mut self, op: &Op) -> Result<(), String> {
        match op {
            Op::PutMethod(m) => {
                m.check().map_err(|e| e.0)?;
                self.sign_in.put(m.clone());
            }
            Op::RemoveMethod(id) => {
                if !self.sign_in.remove(id) {
                    return Err(format!("no sign-in method {id}"));
                }
            }
            Op::SetLocal(mode) => self.sign_in.local = *mode,
            Op::Company {
                name,
                source,
                subject,
                roles,
                groups,
                at,
                sign_in,
            } => {
                if !valid_name(name) {
                    return Err(format!("invalid user name {name:?}"));
                }
                // the same person under another name: the record moves, with its devices
                let known = self.company_name(source, subject).map(str::to_owned);
                if let Some(old) = known.filter(|old| old != name) {
                    if self.users.contains_key(name) {
                        return Err(format!("user {name} exists"));
                    }
                    if let Some(u) = self.users.remove(&old) {
                        self.users.insert(name.clone(), u);
                    }
                    for d in self.devices.values_mut().filter(|d| d.user == old) {
                        d.user.clone_from(name);
                    }
                    for r in self.requests.values_mut().filter(|r| r.name == old) {
                        r.name.clone_from(name);
                    }
                }
                match self.users.get_mut(name) {
                    Some(u) => {
                        let had = !u.roles_at(*at).is_empty();
                        let Some(c) = u
                            .company
                            .as_mut()
                            .filter(|c| &c.source == source && &c.subject == subject)
                        else {
                            return Err(format!("user {name} exists"));
                        };
                        c.groups.clone_from(groups);
                        c.checked = *at;
                        if *sign_in {
                            c.signed_in = *at;
                        }
                        u.roles.clone_from(roles);
                        self.end_if_no_role(name, had, *at)?;
                    }
                    None => {
                        if !*sign_in {
                            return Err(format!("no user {name}"));
                        }
                        let gen = self.bump();
                        self.users.insert(
                            name.clone(),
                            User {
                                hash: String::new(),
                                roles: roles.clone(),
                                disabled: false,
                                gen,
                                company: Some(Company {
                                    source: source.clone(),
                                    subject: subject.clone(),
                                    by_hand: Vec::new(),
                                    groups: groups.clone(),
                                    refresh: None,
                                    signed_in: *at,
                                    checked: *at,
                                }),
                            },
                        );
                    }
                }
            }
            Op::SetRefresh { name, refresh } => {
                self.company_mut(name)?.refresh.clone_from(refresh);
            }
            _ => return Err("not a change of this kind".into()),
        }
        Ok(())
    }

    /// The changes of roles by hand and of access requests (ADR 0060).
    fn apply_access(&mut self, op: &Op) -> Result<(), String> {
        match op {
            Op::HandRole {
                name,
                role,
                until,
                by,
                at,
            } => {
                let c = self.company_mut(name)?;
                c.by_hand.retain(|h| &h.role != role);
                c.by_hand.push(HandRole {
                    role: role.clone(),
                    until: *until,
                    by: by.clone(),
                    at: *at,
                });
            }
            Op::DropHandRole { name, role } => {
                let c = self.company_mut(name)?;
                let n = c.by_hand.len();
                c.by_hand.retain(|h| &h.role != role);
                if c.by_hand.len() == n {
                    return Err(format!("{name} has no role {role} by hand"));
                }
                // the role counted until now whatever its end: `had` is true
                self.end_if_no_role(name, true, u64::MAX)?;
            }
            Op::ExpireHandRoles { name, now } => {
                let c = self.company_mut(name)?;
                let n = c.by_hand.len();
                c.by_hand.retain(|h| h.until.is_none_or(|u| u > *now));
                if c.by_hand.len() != n {
                    let gen = self.bump();
                    self.get_mut(name)?.gen = gen;
                }
            }
            Op::AskAccess {
                id,
                name,
                message,
                at,
            } => {
                self.get_mut(name)?;
                self.requests.retain(|_, r| &r.name != name);
                self.requests.insert(
                    id.clone(),
                    AccessRequest {
                        name: name.clone(),
                        message: message.clone(),
                        at: *at,
                        answer: None,
                    },
                );
            }
            Op::AnswerAccess {
                id,
                by,
                at,
                role,
                until,
            } => {
                let r = self
                    .requests
                    .get_mut(id)
                    .ok_or_else(|| format!("no request {id}"))?;
                if r.answer.is_some() {
                    return Err(format!("request {id} is answered"));
                }
                r.answer = Some(Answer {
                    by: by.clone(),
                    at: *at,
                    role: role.clone(),
                    until: *until,
                });
                let name = r.name.clone();
                if let Some(role) = role {
                    let c = self.company_mut(&name)?;
                    c.by_hand.retain(|h| &h.role != role);
                    c.by_hand.push(HandRole {
                        role: role.clone(),
                        until: *until,
                        by: by.clone(),
                        at: *at,
                    });
                }
            }
            Op::PurgeRequests(before) => self.requests.retain(|_, r| r.at >= *before),
            _ => return Err("not a change of this kind".into()),
        }
        Ok(())
    }
}

/// User names: 1–64 of `[A-Za-z0-9._-]`, not starting with `.` or `-`.
pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && !name.starts_with(['.', '-'])
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// Why a password is not taken, or not hashed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PasswordError {
    #[error("password shorter than {MIN_PASSWORD}")]
    Short,
    #[error("password longer than {MAX_PASSWORD} bytes")]
    Long,
    #[error("{0}")]
    NoRandomness(wyrm_core::rand::NoRandomness),
    /// argon2's own refusal, as its text.
    #[error("argon2: {0}")]
    Argon2(String),
}

pub fn check_password(pw: &str) -> Result<(), PasswordError> {
    if pw.chars().count() < MIN_PASSWORD {
        return Err(PasswordError::Short);
    }
    if pw.len() > MAX_PASSWORD {
        return Err(PasswordError::Long);
    }
    Ok(())
}

/// argon2id with a fresh salt. CPU-heavy: call from a blocking thread.
pub fn hash_password(pw: &str) -> Result<String, PasswordError> {
    // 16 bytes (the recommended salt length) from the one source; no panic when it fails
    let salt = wyrm_core::rand::bytes::<16>().map_err(PasswordError::NoRandomness)?;
    let salt = SaltString::encode_b64(&salt).map_err(|e| PasswordError::Argon2(e.to_string()))?;
    Argon2::default()
        .hash_password(pw.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| PasswordError::Argon2(e.to_string()))
}

/// Verify against a PHC string; `None` runs a dummy verify of the same cost
/// so unknown names take as long as wrong passwords.
pub fn verify_password(pw: &str, hash: Option<&str>) -> bool {
    static DUMMY: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let dummy = DUMMY.get_or_init(|| hash_password("wyrm-gateway-dummy").unwrap_or_default());
    let (phc, real) = match hash {
        Some(h) => (h, true),
        None => (dummy.as_str(), false),
    };
    let ok = PasswordHash::new(phc)
        .map(|h| Argon2::default().verify_password(pw.as_bytes(), &h).is_ok())
        .unwrap_or(false);
    ok && real
}

#[cfg(test)]
mod tests {
    use super::*;
    use wyrm_state::State;

    fn grant(key: &str, perm: Perm) -> RoleGrant {
        RoleGrant {
            key: key.into(),
            perm,
        }
    }

    #[test]
    fn grant_keys_before_spec_0_2_replay_renamed() {
        let mut db = UserDb::default();
        db.apply(&Op::SetRole {
            role: "ops".into(),
            grants: vec![
                grant("wy/{site}/down/**", Perm::Write),
                grant("wy/**", Perm::List),
            ],
        })
        .unwrap();
        assert_eq!(
            db.roles["ops"],
            [
                grant("wy/{site}/downstream/**", Perm::Write),
                grant("wy/**", Perm::List)
            ]
        );
    }

    /// The users store as SCHEMA 5 wrote it: the same snapshot layout and the same `SetRole`
    /// record, the level a bare code that nothing checks.
    mod old {
        use super::super::User;
        use minicbor::{Decode, Encode};
        use serde::{Deserialize, Serialize};
        use std::collections::BTreeMap;

        #[derive(Debug, Clone, Default, Serialize, Deserialize)]
        pub struct Db {
            pub users: BTreeMap<String, User>,
            pub next_gen: u64,
            pub roles: BTreeMap<String, Vec<(String, u8)>>,
            pub devices: BTreeMap<String, Device>,
        }

        /// A device record before its platform and algorithm were typed.
        #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
        pub struct Device {
            pub user: String,
            pub user_gen: u64,
            pub name: String,
            pub platform: String,
            pub alg: String,
            pub public_key: Vec<u8>,
            pub attestation: Option<Vec<u8>>,
            pub added: u64,
            pub last_used: u64,
            pub password_at: u64,
            pub removed: Option<(String, u64)>,
        }

        #[derive(Debug, Encode, Decode)]
        pub enum Op {
            #[n(0)]
            AddUser {
                #[n(0)]
                name: String,
                #[n(1)]
                hash: String,
                #[n(2)]
                roles: Vec<String>,
            },
            #[n(5)]
            SetRole {
                #[n(0)]
                role: String,
                #[n(1)]
                grants: Vec<(String, u8)>,
            },
            #[n(6)]
            AddDevice {
                #[n(0)]
                id: String,
                #[n(1)]
                user: String,
                #[n(2)]
                name: String,
                #[n(3)]
                platform: String,
                #[n(4)]
                alg: String,
                #[n(5)]
                public_key: Vec<u8>,
                #[n(6)]
                attestation: Option<Vec<u8>>,
                #[n(7)]
                at: u64,
            },
        }

        impl wyrm_state::State for Db {
            const SCHEMA: u32 = 5;
            type Op = Op;
            fn apply(&mut self, op: &Op) -> Result<(), String> {
                match op {
                    Op::AddUser { name, hash, roles } => {
                        self.next_gen += 1;
                        let user = User {
                            hash: hash.clone(),
                            roles: roles.clone(),
                            disabled: false,
                            gen: self.next_gen,
                            company: None,
                        };
                        self.users.insert(name.clone(), user);
                    }
                    Op::SetRole { role, grants } => {
                        self.roles.insert(role.clone(), grants.clone());
                    }
                    Op::AddDevice {
                        id,
                        user,
                        name,
                        platform,
                        alg,
                        public_key,
                        attestation,
                        at,
                    } => {
                        let user_gen = self.users.get(user).map_or(0, |u| u.gen);
                        self.devices.insert(
                            id.clone(),
                            Device {
                                user: user.clone(),
                                user_gen,
                                name: name.clone(),
                                platform: platform.clone(),
                                alg: alg.clone(),
                                public_key: public_key.clone(),
                                attestation: attestation.clone(),
                                added: *at,
                                last_used: *at,
                                password_at: *at,
                                removed: None,
                            },
                        );
                    }
                }
                Ok(())
            }
        }
    }

    fn old_device_op(platform: &str, alg: &str) -> old::Op {
        old::Op::AddDevice {
            id: "d1".into(),
            user: "olena".into(),
            name: "Mac".into(),
            platform: platform.into(),
            alg: alg.into(),
            public_key: vec![4; 65],
            attestation: Some(vec![1, 2]),
            at: 7,
        }
    }

    fn old_device_store(name: &str, platform: &str, snapshot: bool) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("wyrm-users-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut s = wyrm_state::Store::<old::Db>::open(&dir, b"users-key").unwrap();
        s.apply(old::Op::AddUser {
            name: "olena".into(),
            hash: "$argon2id$x".into(),
            roles: vec!["operator".into()],
        })
        .unwrap();
        s.apply(old_device_op(platform, "es256")).unwrap();
        if snapshot {
            s.snapshot().unwrap();
        }
        dir
    }

    /// Review T5: a device's platform and key algorithm were `String`s, the algorithm parsed
    /// again at every login. A store written then opens with them typed, from its WAL and
    /// from its snapshot, and each record is the same bytes in both forms.
    #[test]
    fn devices_of_an_older_store_load_typed() {
        for platform in Platform::NAMES {
            for snapshot in [false, true] {
                let dir = old_device_store("dev", platform, snapshot);
                let s = wyrm_state::Store::<UserDb>::open(&dir, b"users-key").unwrap();
                let d = s.state().devices["d1"].clone();
                drop(s);
                let _ = std::fs::remove_dir_all(&dir);
                assert_eq!(
                    (d.platform.name(), d.alg),
                    (*platform, KeyAlg::Es256),
                    "snapshot {snapshot}"
                );
            }
        }
        for (platform, alg) in [("macos", "es256"), ("windows", "rs256"), ("ios", "es256")] {
            // WAL record
            let bytes = minicbor::to_vec(old_device_op(platform, alg)).unwrap();
            let op: Op = minicbor::decode(&bytes).unwrap();
            assert!(matches!(&op, Op::AddDevice { platform: p, alg: a, .. }
                if p.name() == platform && a.name() == alg));
            assert_eq!(minicbor::to_vec(&op).unwrap(), bytes);
            // snapshot body (postcard)
            let old = old::Device {
                user: "olena".into(),
                user_gen: 3,
                name: "Mac".into(),
                platform: platform.into(),
                alg: alg.into(),
                public_key: vec![4; 65],
                attestation: None,
                added: 1,
                last_used: 2,
                password_at: 3,
                removed: Some(("root".into(), 4)),
            };
            let bytes = postcard::to_stdvec(&old).unwrap();
            let new: Device = postcard::from_bytes(&bytes).unwrap();
            assert_eq!((new.platform.name(), new.alg.name()), (platform, alg));
            assert_eq!(postcard::to_stdvec(&new).unwrap(), bytes);
        }
    }

    /// A platform or algorithm this build does not know refuses the record and the store:
    /// never read as some other platform, never a device that cannot be checked.
    #[test]
    fn unknown_device_names_refuse_the_store() {
        for snapshot in [false, true] {
            let dir = old_device_store("devbad", "web", snapshot);
            let r = wyrm_state::Store::<UserDb>::open(&dir, b"users-key");
            let _ = std::fs::remove_dir_all(&dir);
            match r {
                Ok(s) => panic!("snapshot {snapshot}: opened {:?}", s.state().devices),
                Err(e) => assert!(e.to_string().contains("device platform"), "{e}"),
            }
        }
        let bytes = minicbor::to_vec(old_device_op("macos", "ed25519")).unwrap();
        assert!(minicbor::decode::<Op>(&bytes).is_err());
    }

    /// The store as SCHEMA 8 wrote it, before viewer servers (ADR 0078): today's operations
    /// but the new ones, and the snapshot without `viewers`.
    #[derive(Debug, Clone, Default, Serialize, Deserialize)]
    struct Db8 {
        users: BTreeMap<String, User>,
        next_gen: u64,
        roles: BTreeMap<String, Vec<RoleGrant>>,
        devices: BTreeMap<String, Device>,
        sign_in: SignIn,
        requests: BTreeMap<String, AccessRequest>,
    }

    impl wyrm_state::State for Db8 {
        const SCHEMA: u32 = 8;
        type Op = Op;
        fn apply(&mut self, op: &Op) -> Result<(), String> {
            let mut now = UserDb {
                users: std::mem::take(&mut self.users),
                next_gen: self.next_gen,
                roles: std::mem::take(&mut self.roles),
                devices: std::mem::take(&mut self.devices),
                sign_in: std::mem::take(&mut self.sign_in),
                requests: std::mem::take(&mut self.requests),
                viewers: BTreeMap::new(),
            };
            let r = now.apply(op);
            *self = Db8 {
                users: now.users,
                next_gen: now.next_gen,
                roles: now.roles,
                devices: now.devices,
                sign_in: now.sign_in,
                requests: now.requests,
            };
            r
        }
    }

    fn viewer(key: u8) -> Viewer {
        Viewer {
            name: "Desk".into(),
            names: vec!["10.0.0.7".into()],
            port: 8447,
            key: vec![key; 91],
            by: "user:root".into(),
            at: 7,
            enabled: true,
        }
    }

    /// ADR 0078: a store of SCHEMA 8 opens with its people, roles and devices, from its WAL
    /// and with a snapshot beside it, and takes viewer servers, which are there after a
    /// restart.
    #[test]
    fn a_store_of_schema_8_keeps_its_people_and_takes_viewers() {
        use wyrm_state::State as _;
        assert_eq!(UserDb::SCHEMA, 9);
        for snapshot in [false, true] {
            let dir = std::env::temp_dir().join(format!("wyrm-users-s8-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            let mut s = wyrm_state::Store::<Db8>::open(&dir, b"users-key").unwrap();
            s.apply(Op::AddUser {
                name: "olena".into(),
                hash: "$argon2id$x".into(),
                roles: vec!["operator".into()],
            })
            .unwrap();
            s.apply(Op::SetRole {
                role: "ops".into(),
                grants: vec![grant("wy/{site}/downstream/**", Perm::Read)],
            })
            .unwrap();
            if snapshot {
                s.snapshot().unwrap();
            }
            drop(s);
            let mut s = wyrm_state::Store::<UserDb>::open(&dir, b"users-key").unwrap();
            assert_eq!(s.state().users["olena"].roles, ["operator"]);
            assert_eq!(s.state().roles["ops"].len(), 1);
            assert!(s.state().viewers.is_empty());
            let add = |id: &str, key| Op::AddViewer {
                id: id.into(),
                viewer: viewer(key),
            };
            s.apply(add("a", 1)).unwrap();
            assert!(s.apply(add("a", 2)).is_err(), "a known id");
            assert!(s.apply(add("b", 1)).is_err(), "a known key");
            s.apply(add("b", 2)).unwrap();
            s.apply(Op::EnableViewer {
                id: "a".into(),
                enabled: false,
            })
            .unwrap();
            s.apply(Op::RemoveViewer("b".into())).unwrap();
            assert!(s.apply(Op::RemoveViewer("b".into())).is_err());
            if snapshot {
                s.snapshot().unwrap();
            }
            drop(s);
            let s = wyrm_state::Store::<UserDb>::open(&dir, b"users-key").unwrap();
            let off = Viewer {
                enabled: false,
                ..viewer(1)
            };
            assert_eq!(s.state().viewers, BTreeMap::from([("a".to_owned(), off)]));
            assert!(s.state().users.contains_key("olena"));
            drop(s);
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    fn old_store(name: &str, grants: Vec<(String, u8)>, snapshot: bool) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("wyrm-users-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut s = wyrm_state::Store::<old::Db>::open(&dir, b"users-key").unwrap();
        s.apply(old::Op::SetRole {
            role: "ops".into(),
            grants,
        })
        .unwrap();
        if snapshot {
            s.snapshot().unwrap();
        }
        dir
    }

    /// Review T4: grants were read with `filter_map(Perm::try_from(c).ok())`, so a restricting
    /// grant with an unknown code was dropped and the broad one after it decided. A SCHEMA 5
    /// snapshot with such a code opened, its grants kept as bare codes; now no form of that
    /// store opens.
    #[test]
    fn unknown_level_code_refuses_the_store() {
        let grants = vec![
            ("wy/s/downstream/plc/secret".to_string(), 9),
            ("wy/s/**".to_string(), Perm::Config.code()),
        ];
        for snapshot in [false, true] {
            let dir = old_store("unknown", grants.clone(), snapshot);
            let r = wyrm_state::Store::<UserDb>::open(&dir, b"users-key");
            let _ = std::fs::remove_dir_all(&dir);
            match r {
                Ok(s) => panic!("snapshot {snapshot}: opened {:?}", s.state().roles),
                Err(e) => assert!(e.to_string().contains("unknown level code 9"), "{e}"),
            }
        }
        // the API cannot make one: a record with the code does not decode
        let bytes = minicbor::to_vec(old::Op::SetRole {
            role: "ops".into(),
            grants,
        })
        .unwrap();
        assert!(minicbor::decode::<Op>(&bytes).is_err());
    }

    /// A store written before the grants were typed opens as it was, from its WAL and from
    /// its snapshot, and its restricting grant still decides first.
    #[test]
    fn grants_of_an_older_store_load_typed() {
        let grants = vec![
            ("wy/s/downstream/plc/secret".to_string(), Perm::None.code()),
            ("wy/s/**".to_string(), Perm::Config.code()),
        ];
        for snapshot in [false, true] {
            let dir = old_store("typed", grants.clone(), snapshot);
            let s = wyrm_state::Store::<UserDb>::open(&dir, b"users-key").unwrap();
            let ops = s.state().roles["ops"].clone();
            drop(s);
            let _ = std::fs::remove_dir_all(&dir);
            assert_eq!(
                ops,
                [
                    grant("wy/s/downstream/plc/secret", Perm::None),
                    grant("wy/s/**", Perm::Config)
                ],
                "snapshot {snapshot}"
            );
            let level =
                |k| wyrm_core::ptok::level_on(ops.iter().map(|g| (g.key.as_str(), g.perm)), k);
            assert_eq!(level("wy/s/downstream/plc/secret"), Perm::None);
            assert_eq!(level("wy/s/downstream/plc/t"), Perm::Config);
        }
        // the WAL record of a grant is the tuple's, byte for byte
        let g = grant("wy/s/**", Perm::Read);
        let tuple = ("wy/s/**".to_string(), Perm::Read.code());
        assert_eq!(
            minicbor::to_vec(&g).unwrap(),
            minicbor::to_vec(&tuple).unwrap()
        );
        // and the roles of a SCHEMA 5 snapshot decode as today's (the snapshot itself is of
        // another SCHEMA now, so the store rebuilds from the WAL), unless a code is unknown
        let snapshot = |grants: &[(String, u8)]| {
            let mut db = old::Db::default();
            db.roles.insert("ops".into(), grants.to_vec());
            postcard::to_stdvec(&db.roles).unwrap()
        };
        type Roles = BTreeMap<String, Vec<RoleGrant>>;
        let roles: Roles = postcard::from_bytes(&snapshot(&grants)).unwrap();
        assert_eq!(
            roles["ops"][0],
            grant("wy/s/downstream/plc/secret", Perm::None)
        );
        let unknown = [("wy/s/**".to_string(), 9)];
        assert!(postcard::from_bytes::<Roles>(&snapshot(&unknown)).is_err());
    }

    #[test]
    fn ops_and_generations() {
        let mut db = UserDb::default();
        let add = Op::AddUser {
            name: "olena".into(),
            hash: "h".into(),
            roles: vec!["viewer".into()],
        };
        db.apply(&add).unwrap();
        assert!(db.apply(&add).is_err(), "duplicate");
        db.apply(&Op::SetPassword {
            name: "olena".into(),
            hash: "h2".into(),
        })
        .unwrap();
        db.apply(&Op::Disable {
            name: "olena".into(),
            disabled: true,
        })
        .unwrap();
        assert_eq!(db.users["olena"].gen, 3);
        db.apply(&Op::RemoveUser("olena".into())).unwrap();
        assert!(db.apply(&Op::RemoveUser("olena".into())).is_err());
        // a new user with the same name never reuses a generation
        db.apply(&add).unwrap();
        assert_eq!(db.users["olena"].gen, 4);
    }

    #[test]
    fn names_and_passwords() {
        assert!(valid_name("olena.k_1"));
        assert!(!valid_name("") && !valid_name("-x") && !valid_name("a/b"));
        assert!(check_password("short").is_err());
        let h = hash_password("correct horse").unwrap();
        assert!(h.starts_with("$argon2id$"));
        assert!(verify_password("correct horse", Some(&h)));
        assert!(!verify_password("wrong horse", Some(&h)));
        assert!(!verify_password("wyrm-gateway-dummy", None));
    }
}
