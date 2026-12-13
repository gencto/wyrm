//! What the users store keeps of company sign-in (ADR 0060 §2, §3): the methods with
//! their sealed secrets, the local-account mode and the access requests. The types are
//! written into the WAL (minicbor) and the snapshot (serde), so the standby has them.

use super::attrs::{self, AttrMapping};
use minicbor::{Decode, Encode};
use serde::{Deserialize, Serialize};
use wyrm_core::weburl::{HttpUrl, SchemeCase, Url};

/// An access request lives this long (ADR 0060 §3.3).
pub const REQUEST_TTL_S: u64 = 7 * 86_400;
/// Longest message of an access request, in characters.
pub const MAX_MESSAGE: usize = 500;
/// Sign-in methods one gateway holds.
pub const MAX_METHODS: usize = 16;
/// Rows of one method's group map.
pub const MAX_ROLE_MAP: usize = 256;
/// The `method` of `POST /api/login` that names the local accounts; no method has this id.
pub const LOCAL: &str = "local";

wyrm_core::name_enum! {
    /// Who may log in with a local account (ADR 0060 §2).
    pub enum LocalMode as "local account mode" {
        On => "on",
        AdminsOnly => "admins_only",
        Off => "off",
    }
}

wyrm_core::name_enum! {
    pub enum MethodKind as "sign-in method kind" {
        Oidc => "oidc",
        Ldap => "ldap",
    }
}

wyrm_core::name_enum! {
    /// The mark a log-in page shows on a method's button (`/api/info`).
    pub enum Icon as "sign-in icon" {
        Microsoft => "microsoft",
        Google => "google",
        Keycloak => "keycloak",
        Generic => "generic",
        Directory => "directory",
    }
}

wyrm_core::name_enum! {
    /// How an LDAP connection is protected.
    pub enum LdapTls as "ldap tls" {
        /// `ldaps://`: TLS from the first byte.
        Ldaps => "ldaps",
        /// `ldap://` upgraded with StartTLS before anything is sent.
        StartTls => "starttls",
        /// No TLS: a loopback server only.
        Plain => "plain",
    }
}

wyrm_core::name_enum! {
    /// Where an LDAP method reads a user's groups.
    pub enum GroupsBy as "ldap groups" {
        /// The user entry's `memberOf` attribute.
        MemberOf => "memberOf",
        /// The group entries that name the user (`member`, `uniqueMember`, `memberUid`).
        Member => "member",
    }
}

/// One row of a method's map: people of `group` get `role`.
#[derive(Debug, Clone, PartialEq, Eq, Encode, Decode, Serialize, Deserialize)]
pub struct RoleMap {
    /// OIDC: a value of the groups claim. LDAP: a group's DN (any case) or its first RDN
    /// value (`OT-Engineers` for `CN=OT-Engineers,OU=…`).
    #[n(0)]
    pub group: String,
    #[n(1)]
    pub role: String,
}

/// An OpenID Connect method: the gateway is a confidential client of one issuer.
/// `off` of a method: `false` (on) is the nil value, so it is not written at the end of
/// the array and is read back when absent.
mod off_cbor {
    use minicbor::{Decoder, Encoder};

    pub fn encode<C, W: minicbor::encode::Write>(
        v: &bool,
        e: &mut Encoder<W>,
        _: &mut C,
    ) -> Result<(), minicbor::encode::Error<W::Error>> {
        e.bool(*v)?;
        Ok(())
    }

    pub fn decode<C>(d: &mut Decoder<'_>, _: &mut C) -> Result<bool, minicbor::decode::Error> {
        d.bool()
    }

    pub fn is_nil(v: &bool) -> bool {
        !*v
    }

    pub fn nil() -> Option<bool> {
        Some(false)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Encode, Decode, Serialize, Deserialize)]
pub struct Oidc {
    #[n(0)]
    pub id: String,
    #[n(1)]
    pub label: String,
    #[n(2)]
    pub issuer: String,
    #[n(3)]
    pub client_id: String,
    /// The client secret, sealed ([`crate::signin::seal`]); empty = not set.
    #[n(4)]
    pub secret: Vec<u8>,
    /// When the secret was set, Unix seconds.
    #[n(5)]
    pub secret_at: u64,
    #[n(6)]
    pub scopes: Vec<String>,
    #[n(7)]
    pub name_claim: String,
    #[n(8)]
    pub groups_claim: String,
    #[n(9)]
    pub recheck_h: u32,
    #[n(10)]
    pub reauth_days: u32,
    #[n(11)]
    pub role_map: Vec<RoleMap>,
    /// Extra roots for an IdP with a private CA (PEM), beside the public ones.
    #[n(12)]
    pub ca_pem: Option<String>,
    /// Seeded from `wyrmd.json5` (ADR 0060 §6): the mark of the file's method as it was
    /// last applied, so only a changed file wins over an edit made in Studio.
    #[n(13)]
    pub seed: Option<Vec<u8>>,
    /// Turned off (ADR 0060 §2.6): kept with its map and secret, offered to nobody.
    /// On writes nothing, so a method's bytes (and the seed mark of a file's method)
    /// stay those of before the field.
    #[n(14)]
    #[cbor(with = "off_cbor", has_nil)]
    pub off: bool,
    /// The identity attributes it reads (ADR 0061); `None` maps nothing and writes
    /// nothing, so the bytes of a method without one stay those of SCHEMA 7.
    #[n(15)]
    pub attributes: Option<Box<AttrMapping>>,
}

/// An LDAP method: search under a service account, bind as the person, read the groups.
#[derive(Debug, Clone, PartialEq, Eq, Encode, Decode, Serialize, Deserialize)]
pub struct Ldap {
    #[n(0)]
    pub id: String,
    #[n(1)]
    pub label: String,
    /// `ldap://host[:port]` or `ldaps://host[:port]`, tried in order.
    #[n(2)]
    pub urls: Vec<String>,
    #[n(3)]
    pub tls: LdapTls,
    #[n(4)]
    pub ca_pem: Option<String>,
    #[n(5)]
    pub bind_dn: String,
    /// The service account's password, sealed; empty = not set.
    #[n(6)]
    pub secret: Vec<u8>,
    #[n(7)]
    pub secret_at: u64,
    #[n(8)]
    pub user_base: String,
    /// `{user}` = the name without its `@suffix`, `{login}` = the name as typed; both
    /// escaped per RFC 4515.
    #[n(9)]
    pub user_filter: String,
    #[n(10)]
    pub groups: GroupsBy,
    /// Groups of groups too, with Active Directory's `LDAP_MATCHING_RULE_IN_CHAIN`.
    #[n(11)]
    pub nested: bool,
    #[n(12)]
    pub timeout_s: u32,
    #[n(13)]
    pub reauth_days: u32,
    #[n(14)]
    pub role_map: Vec<RoleMap>,
    /// As [`Oidc::seed`].
    #[n(15)]
    pub seed: Option<Vec<u8>>,
    /// The base DN group entries are searched under; the users base when absent.
    #[n(16)]
    pub group_base: Option<String>,
    /// As [`Oidc::off`].
    #[n(17)]
    #[cbor(with = "off_cbor", has_nil)]
    pub off: bool,
    /// As [`Oidc::attributes`].
    #[n(18)]
    pub attributes: Option<Box<AttrMapping>>,
}

/// The filter of an LDAP method that names none.
pub const DEFAULT_USER_FILTER: &str =
    "(&(|(objectClass=person)(objectClass=user))(|(sAMAccountName={user})(uid={user})(userPrincipalName={login})))";
/// The scopes of an OIDC method that names none, as a `scope` parameter (RFC 6749 §3.3).
pub const DEFAULT_SCOPE: &str = "openid profile offline_access";

/// [`DEFAULT_SCOPE`] as the list a method keeps.
pub fn default_scopes() -> Vec<String> {
    DEFAULT_SCOPE.split(' ').map(str::to_owned).collect()
}
pub const DEFAULT_NAME_CLAIM: &str = "preferred_username";
pub const DEFAULT_GROUPS_CLAIM: &str = "groups";
pub const DEFAULT_RECHECK_H: u32 = 4;
pub const DEFAULT_REAUTH_DAYS: u32 = 30;
pub const DEFAULT_TIMEOUT_S: u32 = 5;

#[derive(Debug, Clone, PartialEq, Eq, Encode, Decode, Serialize, Deserialize)]
pub enum Method {
    #[n(0)]
    Oidc(#[n(0)] Oidc),
    #[n(1)]
    Ldap(#[n(0)] Ldap),
}

/// Why a sign-in method is not accepted, in words for the person who wrote it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invalid(pub String);

impl std::fmt::Display for Invalid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Invalid {}

fn text_ok(what: &str, s: &str, max: usize) -> Result<(), String> {
    if s.is_empty() || s.len() > max || s.chars().any(char::is_control) {
        return Err(format!("{what}: 1 to {max} bytes of text"));
    }
    Ok(())
}

/// Whether `host` (a name or an address, IPv6 with or without brackets) is this machine.
pub(crate) fn loopback(host: &str) -> bool {
    host == "localhost"
        || host
            .trim_start_matches('[')
            .trim_end_matches(']')
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
}

/// `(tls, host, port)` of an LDAP server URL: `ldap://` or `ldaps://`, a host, an optional
/// port and nothing else.
pub fn ldap_url(u: &str) -> Result<(bool, String, u16), Invalid> {
    ldap_url_parts(u).map_err(Invalid)
}

fn ldap_url_parts(u: &str) -> Result<(bool, String, u16), String> {
    let url = Url::parse(u).map_err(|e| format!("{u}: {e}"))?;
    let tls = match url.scheme.as_str() {
        "ldaps" => true,
        "ldap" => false,
        _ => return Err(format!("{u}: ldap:// or ldaps://")),
    };
    if !(url.path.is_empty() || url.path == "/") || url.query.is_some() || url.fragment.is_some() {
        return Err(format!("{u}: a server address only (no base, no query)"));
    }
    let port = url.port.unwrap_or(if tls { 636 } else { 389 });
    Ok((tls, url.host.text(), port))
}

impl Oidc {
    fn check(&self) -> Result<(), String> {
        text_ok("label", &self.label, 64)?;
        text_ok("client_id", &self.client_id, 256)?;
        text_ok("name_claim", &self.name_claim, 64)?;
        text_ok("groups_claim", &self.groups_claim, 64)?;
        let u =
            HttpUrl::parse(&self.issuer, SchemeCase::Lower).map_err(|e| format!("issuer: {e}"))?;
        if u.url.query.is_some() || u.url.fragment.is_some() {
            return Err("issuer: no query or fragment".into());
        }
        if !u.tls && !loopback(&u.url.host.text()) {
            return Err("issuer: https:// (plain http only to a loopback address)".into());
        }
        if !self.scopes.iter().any(|s| s == "openid") {
            return Err("scopes: openid is required".into());
        }
        if self.scopes.len() > 16
            || self
                .scopes
                .iter()
                .any(|s| s.is_empty() || s.len() > 64 || !s.bytes().all(|b| b.is_ascii_graphic()))
        {
            return Err("scopes: up to 16 words".into());
        }
        if !(1..=168).contains(&self.recheck_h) {
            return Err("recheck_h: 1 to 168".into());
        }
        Ok(())
    }

    /// The mark of the issuer's host.
    pub fn icon(&self) -> Icon {
        let Ok(u) = HttpUrl::parse(&self.issuer, SchemeCase::Lower) else {
            return Icon::Generic;
        };
        let host = u.url.host.text();
        let ends = |d: &str| host == d || host.ends_with(&format!(".{d}"));
        if ends("microsoftonline.com") || ends("microsoft.com") || ends("windows.net") {
            Icon::Microsoft
        } else if ends("google.com") {
            Icon::Google
        } else if u.url.path.contains("/realms/") || host.contains("keycloak") {
            Icon::Keycloak
        } else {
            Icon::Generic
        }
    }
}

impl Ldap {
    fn check(&self) -> Result<(), String> {
        text_ok("label", &self.label, 64)?;
        text_ok("bind_dn", &self.bind_dn, 512)?;
        text_ok("user_base", &self.user_base, 512)?;
        text_ok("user_filter", &self.user_filter, 1024)?;
        if let Some(b) = &self.group_base {
            text_ok("group_base", b, 512)?;
        }
        if !self.user_filter.contains("{user}") && !self.user_filter.contains("{login}") {
            return Err("user_filter: {user} or {login} stands for the name".into());
        }
        if self.urls.is_empty() || self.urls.len() > 8 {
            return Err("urls: 1 to 8 servers".into());
        }
        for u in &self.urls {
            let (tls, host, _) = ldap_url_parts(u)?;
            match (self.tls, tls) {
                (LdapTls::Ldaps, false) => return Err(format!("{u}: ldaps:// with tls \"ldaps\"")),
                (LdapTls::StartTls | LdapTls::Plain, true) => {
                    return Err(format!("{u}: ldap:// with tls \"{}\"", self.tls.name()))
                }
                (LdapTls::Plain, false) if !loopback(&host) => {
                    return Err(format!(
                        "{u}: plain ldap:// without StartTLS only to a loopback address"
                    ))
                }
                _ => {}
            }
        }
        if !(1..=60).contains(&self.timeout_s) {
            return Err("timeout_s: 1 to 60".into());
        }
        Ok(())
    }
}

impl Method {
    pub fn id(&self) -> &str {
        match self {
            Method::Oidc(m) => &m.id,
            Method::Ldap(m) => &m.id,
        }
    }

    pub fn label(&self) -> &str {
        match self {
            Method::Oidc(m) => &m.label,
            Method::Ldap(m) => &m.label,
        }
    }

    pub fn kind(&self) -> MethodKind {
        match self {
            Method::Oidc(_) => MethodKind::Oidc,
            Method::Ldap(_) => MethodKind::Ldap,
        }
    }

    pub fn icon(&self) -> Icon {
        match self {
            Method::Oidc(m) => m.icon(),
            Method::Ldap(_) => Icon::Directory,
        }
    }

    pub fn role_map(&self) -> &[RoleMap] {
        match self {
            Method::Oidc(m) => &m.role_map,
            Method::Ldap(m) => &m.role_map,
        }
    }

    pub fn reauth_days(&self) -> u32 {
        match self {
            Method::Oidc(m) => m.reauth_days,
            Method::Ldap(m) => m.reauth_days,
        }
    }

    pub fn seed(&self) -> Option<&[u8]> {
        match self {
            Method::Oidc(m) => m.seed.as_deref(),
            Method::Ldap(m) => m.seed.as_deref(),
        }
    }

    /// Turned off: no sign-in, no re-check, not offered (ADR 0060 §2.6).
    pub fn off(&self) -> bool {
        match self {
            Method::Oidc(m) => m.off,
            Method::Ldap(m) => m.off,
        }
    }

    pub fn set_off(&mut self, off: bool) {
        match self {
            Method::Oidc(m) => m.off = off,
            Method::Ldap(m) => m.off = off,
        }
    }

    /// The identity attributes the method reads (ADR 0061).
    pub fn attributes(&self) -> Option<&AttrMapping> {
        match self {
            Method::Oidc(m) => m.attributes.as_deref(),
            Method::Ldap(m) => m.attributes.as_deref(),
        }
    }

    /// Set the mapping; one with no row is kept as none.
    pub fn set_attributes(&mut self, a: Option<AttrMapping>) {
        let a = a.and_then(AttrMapping::normalized).map(Box::new);
        match self {
            Method::Oidc(m) => m.attributes = a,
            Method::Ldap(m) => m.attributes = a,
        }
    }

    pub fn set_seed(&mut self, seed: Option<Vec<u8>>) {
        match self {
            Method::Oidc(m) => m.seed = seed,
            Method::Ldap(m) => m.seed = seed,
        }
    }

    /// `(sealed secret, set at)`; the secret empty when none is set.
    pub fn secret(&self) -> (&[u8], u64) {
        match self {
            Method::Oidc(m) => (&m.secret, m.secret_at),
            Method::Ldap(m) => (&m.secret, m.secret_at),
        }
    }

    pub fn set_secret(&mut self, sealed: Vec<u8>, at: u64) {
        match self {
            Method::Oidc(m) => (m.secret, m.secret_at) = (sealed, at),
            Method::Ldap(m) => (m.secret, m.secret_at) = (sealed, at),
        }
    }

    /// What does not depend on anything outside the method (the roles of its map are
    /// checked against the role table where it is saved).
    pub fn check(&self) -> Result<(), Invalid> {
        self.checked().map_err(Invalid)
    }

    fn checked(&self) -> Result<(), String> {
        let id = self.id();
        if !crate::users::valid_name(id) || id == LOCAL {
            return Err(format!("invalid method id {id:?}"));
        }
        if !(1..=3650).contains(&self.reauth_days()) {
            return Err("reauth_days: 1 to 3650".into());
        }
        let map = self.role_map();
        if map.len() > MAX_ROLE_MAP {
            return Err(format!("role_map: at most {MAX_ROLE_MAP} rows"));
        }
        for r in map {
            text_ok("role_map group", &r.group, 512)?;
            if !crate::users::valid_name(&r.role) {
                return Err(format!("role_map: invalid role name {:?}", r.role));
            }
        }
        if let Some(a) = self.attributes() {
            attrs::check(self.kind(), a).map_err(|e| e.0)?;
        }
        match self {
            Method::Oidc(m) => m.check(),
            Method::Ldap(m) => m.check(),
        }
    }

    /// The roles `groups` map to, in the order of the map, each once.
    pub fn roles_for(&self, groups: &[String]) -> Vec<String> {
        let ldap = matches!(self, Method::Ldap(_));
        let mut out: Vec<String> = Vec::new();
        for r in self.role_map() {
            let hit = groups.iter().any(|g| {
                if ldap {
                    ldap_group_is(g, &r.group)
                } else {
                    g == &r.group
                }
            });
            if hit && !out.contains(&r.role) {
                out.push(r.role.clone());
            }
        }
        out
    }
}

/// Is the group DN `dn` the group a map row names: the DN in any case, or the value of
/// its first RDN.
fn ldap_group_is(dn: &str, named: &str) -> bool {
    if dn.eq_ignore_ascii_case(named) {
        return true;
    }
    first_rdn_value(dn).is_some_and(|v| v.eq_ignore_ascii_case(named))
}

/// `OT-Engineers` of `CN=OT-Engineers,OU=Groups,DC=corp`; an escaped comma stays in.
pub fn first_rdn_value(dn: &str) -> Option<String> {
    let (_, rest) = dn.split_once('=')?;
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => out.push(chars.next()?),
            ',' | '+' => break,
            c => out.push(c),
        }
    }
    let out = out.trim().to_owned();
    (!out.is_empty()).then_some(out)
}

/// The methods in the order they were added, and the mode an admin chose.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SignIn {
    pub methods: Vec<Method>,
    /// `None`: the default by rule ([`SignIn::local_mode`]).
    pub local: Option<LocalMode>,
}

impl SignIn {
    pub fn get(&self, id: &str) -> Option<&Method> {
        self.methods.iter().find(|m| m.id() == id)
    }

    pub(crate) fn put(&mut self, m: Method) {
        match self.methods.iter_mut().find(|x| x.id() == m.id()) {
            Some(slot) => *slot = m,
            None => self.methods.push(m),
        }
    }

    pub(crate) fn remove(&mut self, id: &str) -> bool {
        let n = self.methods.len();
        self.methods.retain(|m| m.id() != id);
        self.methods.len() != n
    }

    pub fn has_ldap(&self) -> bool {
        self.methods.iter().any(|m| m.kind() == MethodKind::Ldap)
    }

    /// The mode in force: the admin's choice, else `admins_only` as soon as one company
    /// method exists and `on` while there is none (owner, ADR 0060 §2).
    /// The mode in force: the chosen one, else by rule — admins only while some company
    /// method is on (one turned off does not count).
    pub fn local_mode(&self) -> LocalMode {
        self.local
            .unwrap_or(if self.methods.iter().all(Method::off) {
                LocalMode::On
            } else {
                LocalMode::AdminsOnly
            })
    }
}

/// A person without a role asked for access (ADR 0060 §3.3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccessRequest {
    pub name: String,
    pub message: String,
    pub at: u64,
    pub answer: Option<Answer>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer {
    /// `user:<admin>`.
    pub by: String,
    pub at: u64,
    /// The role given; `None` = declined.
    pub role: Option<String>,
    pub until: Option<u64>,
}

impl AccessRequest {
    /// Not answered and younger than [`REQUEST_TTL_S`].
    pub fn open(&self, now: u64) -> bool {
        self.answer.is_none() && now.saturating_sub(self.at) < REQUEST_TTL_S
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn ldap(id: &str) -> Ldap {
        Ldap {
            id: id.into(),
            label: "CORP".into(),
            urls: vec!["ldaps://dc1.corp.example".into()],
            tls: LdapTls::Ldaps,
            ca_pem: None,
            bind_dn: "CN=svc,DC=corp".into(),
            secret: Vec::new(),
            secret_at: 0,
            user_base: "DC=corp".into(),
            user_filter: DEFAULT_USER_FILTER.into(),
            groups: GroupsBy::MemberOf,
            nested: false,
            timeout_s: 5,
            reauth_days: 30,
            role_map: vec![],
            seed: None,
            group_base: None,
            off: false,
            attributes: None,
        }
    }

    /// A method written before SCHEMA 7 (no `off`) reads back as on.
    #[test]
    fn a_method_from_before_off_is_on() {
        use wyrm_core::Value;
        let mut m = ldap("corp");
        m.group_base = Some("OU=groups,DC=corp".into());
        m.off = true;
        let bytes = minicbor::to_vec(&m).unwrap();
        let Value::Array(mut fields) = wyrm_core::codec::from_slice::<Value>(&bytes).unwrap()
        else {
            panic!("an array")
        };
        assert_eq!(fields.len(), 18);
        fields.truncate(17);
        let old = minicbor::to_vec(Value::Array(fields)).unwrap();
        let back: Ldap = minicbor::decode(&old).unwrap();
        assert!(!back.off);
        assert_eq!(back.group_base, m.group_base);
        let mut on = m.clone();
        on.off = false;
        assert_eq!(back, on);
        // on writes nothing: the bytes (and a file method's seed mark) of before
        assert_eq!(minicbor::to_vec(&on).unwrap(), old);
    }

    /// The methods of [`a_method_keeps_its_bytes`] and of the seed-mark test in
    /// `signin.rs`: every field set that a method of SCHEMA 7 had.
    pub(crate) fn golden_methods() -> [Method; 3] {
        let mut l = ldap("corp");
        l.group_base = Some("OU=groups,DC=corp".into());
        l.role_map = vec![RoleMap {
            group: "OT-Engineers".into(),
            role: "engineer".into(),
        }];
        let mut off = l.clone();
        off.id = "corp-off".into();
        off.off = true;
        let o = Oidc {
            id: "entra".into(),
            label: "Microsoft".into(),
            issuer: "https://login.microsoftonline.com/t/v2.0".into(),
            client_id: "wyrm".into(),
            secret: vec![1, 2, 3],
            secret_at: 7,
            scopes: default_scopes(),
            name_claim: DEFAULT_NAME_CLAIM.into(),
            groups_claim: DEFAULT_GROUPS_CLAIM.into(),
            recheck_h: 4,
            reauth_days: 30,
            role_map: vec![RoleMap {
                group: "g1".into(),
                role: "operator".into(),
            }],
            ca_pem: Some("PEM".into()),
            seed: Some(vec![9]),
            off: false,
            attributes: None,
        };
        [Method::Oidc(o), Method::Ldap(l), Method::Ldap(off)]
    }

    /// The CBOR of each golden method as SCHEMA 7 wrote it (commit 042e5f47).
    const GOLDEN_CBOR: [&str; 3] = [
        concat!(
            "8200818e65656e747261694d6963726f736f6674782868747470733a2f2f6c6f67696e2e6d696372",
            "6f736f66746f6e6c696e652e636f6d2f742f76322e30647779726d830102030783666f70656e6964",
            "6770726f66696c656e6f66666c696e655f616363657373727072656665727265645f757365726e61",
            "6d656667726f75707304181e8182626731686f70657261746f726350454d8109",
        ),
        concat!(
            "8201819164636f727064434f52508178186c646170733a2f2f6463312e636f72702e6578616d706c",
            "65656c64617073f66e434e3d7376632c44433d636f727080006744433d636f7270786d2826287c28",
            "6f626a656374436c6173733d706572736f6e29286f626a656374436c6173733d757365722929287c",
            "2873414d4163636f756e744e616d653d7b757365727d29287569643d7b757365727d292875736572",
            "5072696e636970616c4e616d653d7b6c6f67696e7d292929686d656d6265724f66f405181e81826c",
            "4f542d456e67696e6565727368656e67696e656572f6714f553d67726f7570732c44433d636f7270",
        ),
        concat!(
            "8201819268636f72702d6f666664434f52508178186c646170733a2f2f6463312e636f72702e6578",
            "616d706c65656c64617073f66e434e3d7376632c44433d636f727080006744433d636f7270786d28",
            "26287c286f626a656374436c6173733d706572736f6e29286f626a656374436c6173733d75736572",
            "2929287c2873414d4163636f756e744e616d653d7b757365727d29287569643d7b757365727d2928",
            "757365725072696e636970616c4e616d653d7b6c6f67696e7d292929686d656d6265724f66f40518",
            "1e81826c4f542d456e67696e6565727368656e67696e656572f6714f553d67726f7570732c44433d",
            "636f7270f5",
        ),
    ];

    /// A method that maps no attribute keeps the bytes it had before the mapping existed
    /// (ADR 0061 §2.1): the seed mark of a file's method is an HMAC over them, so a change
    /// here would make every seeded method win over Studio's edits once.
    #[test]
    fn a_method_keeps_its_bytes() {
        for (m, want) in golden_methods().iter().zip(GOLDEN_CBOR) {
            let bytes = minicbor::to_vec(m).unwrap();
            assert_eq!(wyrm_core::hex::encode(&bytes), want, "{}", m.id());
            let back: Method = minicbor::decode(&bytes).unwrap();
            assert_eq!(&back, m);
        }
    }

    /// A mapping after `off`: `off` on and off in the middle of the array reads back.
    #[test]
    fn a_method_with_a_mapping_reads_back() {
        let mapping = attrs::AttrMapping {
            rows: vec![attrs::AttrRow {
                name: "department".into(),
                from: "department".into(),
                kind: attrs::AttrType::Text,
                field: None,
                transform: None,
            }],
            from: attrs::AttrSource::IdToken,
            picture_hosts: vec![],
        };
        for mut m in golden_methods() {
            for off in [false, true] {
                m.set_off(off);
                m.set_attributes(Some(mapping.clone()));
                let bytes = minicbor::to_vec(&m).unwrap();
                let back: Method = minicbor::decode(&bytes).unwrap();
                assert_eq!(back, m, "{} off {off}", m.id());
                let snap = postcard::to_allocvec(&m).unwrap();
                assert_eq!(postcard::from_bytes::<Method>(&snap).unwrap(), m);
            }
            // an empty mapping is none: the bytes of before
            m.set_off(false);
            m.set_attributes(Some(attrs::AttrMapping {
                rows: vec![],
                ..mapping.clone()
            }));
            assert_eq!(m.attributes(), None);
        }
    }

    #[test]
    fn only_methods_that_are_on_set_the_default_local_mode() {
        let mut s = SignIn::default();
        assert_eq!(s.local_mode(), LocalMode::On);
        let mut m = ldap("corp");
        m.off = true;
        s.methods.push(Method::Ldap(m));
        assert_eq!(s.local_mode(), LocalMode::On);
        s.methods[0].set_off(false);
        assert_eq!(s.local_mode(), LocalMode::AdminsOnly);
    }

    #[test]
    fn plain_ldap_only_on_loopback() {
        let mut m = ldap("corp");
        assert_eq!(Method::Ldap(m.clone()).check(), Ok(()));
        m.urls = vec!["ldap://dc1.corp.example".into()];
        assert!(
            Method::Ldap(m.clone()).check().is_err(),
            "ldap:// with ldaps"
        );
        m.tls = LdapTls::StartTls;
        assert_eq!(Method::Ldap(m.clone()).check(), Ok(()));
        m.tls = LdapTls::Plain;
        let e = Method::Ldap(m.clone()).check().unwrap_err().0;
        assert!(e.contains("loopback"), "{e}");
        m.urls = vec!["ldap://127.0.0.1:3890".into()];
        assert_eq!(Method::Ldap(m.clone()).check(), Ok(()));
        m.urls = vec!["ldap://127.0.0.1:3890/dc=corp??sub".into()];
        assert!(Method::Ldap(m).check().is_err(), "a base in the URL");
    }

    #[test]
    fn groups_map_to_roles_by_dn_or_name() {
        let mut m = ldap("corp");
        m.role_map = vec![
            RoleMap {
                group: "OT-Engineers".into(),
                role: "engineer".into(),
            },
            RoleMap {
                group: "cn=admins,ou=groups,dc=corp".into(),
                role: "admin".into(),
            },
            RoleMap {
                group: "OT-Leads".into(),
                role: "engineer".into(),
            },
        ];
        let m = Method::Ldap(m);
        let groups = |g: &[&str]| g.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert_eq!(
            m.roles_for(&groups(&[
                "CN=OT-Engineers,OU=Groups,DC=corp",
                "CN=OT-Leads,OU=Groups,DC=corp",
                "CN=Admins,OU=Groups,DC=corp"
            ])),
            ["engineer", "admin"]
        );
        // a name inside another RDN is not the group
        assert!(m
            .roles_for(&groups(&["CN=x,OU=OT-Engineers,DC=corp"]))
            .is_empty());
        assert_eq!(first_rdn_value("CN=a\\,b,DC=c").as_deref(), Some("a,b"));
    }

    #[test]
    fn the_default_mode_follows_the_methods() {
        let mut s = SignIn::default();
        assert_eq!(s.local_mode(), LocalMode::On);
        s.put(Method::Ldap(ldap("corp")));
        assert_eq!(s.local_mode(), LocalMode::AdminsOnly);
        s.local = Some(LocalMode::On);
        assert_eq!(s.local_mode(), LocalMode::On);
        assert!(s.remove("corp") && !s.remove("corp"));
    }

    #[test]
    fn icons_follow_the_issuer() {
        let o = |issuer: &str| Oidc {
            id: "x".into(),
            label: "x".into(),
            issuer: issuer.into(),
            client_id: "c".into(),
            secret: vec![],
            secret_at: 0,
            scopes: vec!["openid".into()],
            name_claim: "sub".into(),
            groups_claim: "groups".into(),
            recheck_h: 4,
            reauth_days: 30,
            role_map: vec![],
            ca_pem: None,
            seed: None,
            off: false,
            attributes: None,
        };
        assert_eq!(
            o("https://login.microsoftonline.com/t/v2.0").icon(),
            Icon::Microsoft
        );
        assert_eq!(o("https://accounts.google.com").icon(), Icon::Google);
        assert_eq!(o("https://sso.corp/realms/plant").icon(), Icon::Keycloak);
        assert_eq!(o("https://idp.corp").icon(), Icon::Generic);
        // a plain issuer off loopback, and a look-alike host
        assert!(Method::Oidc(o("http://idp.corp")).check().is_err());
        assert_eq!(o("https://notgoogle.com").icon(), Icon::Generic);
        assert_eq!(Method::Oidc(o("http://127.0.0.1:9000")).check(), Ok(()));
    }
}
