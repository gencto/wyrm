//! LDAP sign-in (ADR 0060 §2): find the person under the service account, bind as the
//! entry found with the password given, read the groups. `ldap3` over rustls (ring).
//!
//! * The name goes into the filter escaped per RFC 4515 ([`escape`]): a `*` or a `)` a
//!   person types is a character of the name, never part of the filter.
//! * An empty password is refused before any connection: a simple bind with an empty
//!   password is an unauthenticated bind, which many servers accept.
//! * Servers are tried in order and each gets `timeout_s`. When none answers nothing was
//!   checked: [`LdapFail::Unreachable`], never "wrong password".
//! * No password is logged or kept; errors name hosts, never a DN's password or a filter
//!   with a name.
//!
//! `ldap3` panics on a search entry that is not well formed BER. Every exchange with a
//! server therefore runs in a task of its own ([`guarded`]): such a server ends that task
//! and is reported as not reachable.

use super::attrs::{self, LdapAttrs};
use super::store::{GroupsBy, Ldap, LdapTls};
use ldap3::{LdapConnAsync, LdapConnSettings, Scope, SearchEntry, SearchOptions};
use std::sync::Arc;
use std::time::{Duration, Instant};
use zeroize::Zeroizing;

/// Active Directory's `LDAP_MATCHING_RULE_IN_CHAIN`.
pub const IN_CHAIN: &str = "1.2.840.113556.1.4.1941";
/// Longest name a person may type.
const MAX_NAME: usize = 256;
/// Most groups read for one person.
const MAX_GROUPS: i32 = 1000;

/// Escape a value for a search filter (RFC 4515 §3): `*`, `(`, `)`, `\` and NUL become
/// `\2a`, `\28`, `\29`, `\5c` and `\00`. Other bytes stay: the filter is UTF-8.
pub fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '*' => out.push_str("\\2a"),
            '(' => out.push_str("\\28"),
            ')' => out.push_str("\\29"),
            '\\' => out.push_str("\\5c"),
            '\0' => out.push_str("\\00"),
            c => out.push(c),
        }
    }
    out
}

/// The two forms of a typed name: `olena.k` and `olena.k@corp.example` both give the user
/// `olena.k`; the login is the name as typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Names {
    pub user: String,
    pub login: String,
}

impl Names {
    /// `None` for an empty name, one over [`MAX_NAME`] bytes or one with a control
    /// character.
    pub fn of(typed: &str) -> Option<Self> {
        let login = typed.trim();
        if login.is_empty() || login.len() > MAX_NAME || login.chars().any(char::is_control) {
            return None;
        }
        // `CORP\olena.k` is the Windows form of the same name
        let bare = login.rsplit_once('\\').map_or(login, |(_, n)| n);
        let user = bare.split_once('@').map_or(bare, |(n, _)| n);
        (!user.is_empty()).then(|| Self {
            user: user.to_owned(),
            login: login.to_owned(),
        })
    }
}

/// The search filter for `names`: every `{user}` and `{login}` of the template replaced
/// by the escaped name.
pub fn user_filter(template: &str, names: &Names) -> String {
    template
        .replace("{user}", &escape(&names.user))
        .replace("{login}", &escape(&names.login))
}

/// The person as the directory knows them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub dn: String,
    /// The account name of the entry, else the name typed.
    pub name: String,
    /// The entry's unique id in hex, else the DN.
    pub subject: String,
    /// Group DNs.
    pub groups: Vec<String>,
    /// The attributes the method maps, as the entry holds them (ADR 0061); read only from
    /// a search of the service account, kept only after the person's bind.
    pub attrs: LdapAttrs,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LdapFail {
    /// No server did the search: nothing was checked. The hosts tried, with why.
    Unreachable(Vec<String>),
    /// No entry (or more than one) for the name.
    NotFound,
    WrongPassword,
    /// The directory says the account is disabled.
    Disabled,
}

pub use super::{Step, StepState};

fn tls_config(m: &Ldap) -> Result<Arc<rustls::ClientConfig>, String> {
    use rustls_pki_types::pem::PemObject;
    let mut roots = rustls::RootCertStore::empty();
    match m.ca_pem.as_deref().filter(|p| !p.trim().is_empty()) {
        Some(pem) => {
            for c in rustls_pki_types::CertificateDer::pem_slice_iter(pem.as_bytes()) {
                let c = c.map_err(|e| format!("ca_pem: {e}"))?;
                roots.add(c).map_err(|e| format!("ca_pem: {e}"))?;
            }
            if roots.is_empty() {
                return Err("ca_pem: no certificate".into());
            }
        }
        None => roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned()),
    }
    let cfg = rustls::ClientConfig::builder_with_provider(Arc::new(wyrm_core::tls::provider()))
        .with_safe_default_protocol_versions()
        .map_err(|e| format!("tls: {e}"))?
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(Arc::new(cfg))
}

fn timeout(m: &Ldap) -> Duration {
    Duration::from_secs(u64::from(m.timeout_s.clamp(1, 60)))
}

/// A connection to `url`, TLS up as the method says.
async fn connect(m: &Ldap, url: &str) -> Result<ldap3::Ldap, String> {
    let t = timeout(m);
    let mut settings = LdapConnSettings::new()
        .set_conn_timeout(t)
        .set_starttls(m.tls == LdapTls::StartTls);
    if m.tls != LdapTls::Plain {
        settings = settings.set_config(tls_config(m)?);
    }
    let made = tokio::time::timeout(t, LdapConnAsync::with_settings(settings, url)).await;
    let (conn, mut ldap) = match made {
        Err(_) => return Err(format!("no answer in {} s", t.as_secs())),
        Ok(Err(e)) => return Err(e.to_string()),
        Ok(Ok(pair)) => pair,
    };
    tokio::spawn(async move {
        // ends when the handle is dropped or the server closes
        if let Err(e) = conn.drive().await {
            tracing::debug!(error = %e, "ldap: the connection ended");
        }
    });
    ldap.with_timeout(t);
    Ok(ldap)
}

/// A simple bind; `Ok(rc, text)` is the server's answer, `Err` no answer.
async fn bind(
    m: &Ldap,
    ldap: &mut ldap3::Ldap,
    dn: &str,
    pw: &str,
) -> Result<(u32, String), String> {
    let r = ldap
        .with_timeout(timeout(m))
        .simple_bind(dn, pw)
        .await
        .map_err(|e| e.to_string())?;
    Ok((r.rc, r.text))
}

/// Leave a server politely; one that already hung up is no news.
async fn unbind(ldap: &mut ldap3::Ldap) {
    if let Err(e) = ldap.unbind().await {
        tracing::debug!(error = %e, "ldap: unbind");
    }
}

fn host_of(url: &str) -> String {
    super::store::ldap_url(url).map_or_else(|_| url.to_owned(), |(_, h, p)| format!("{h}:{p}"))
}

/// The first server that takes the service account's bind, with its URL.
async fn service(m: &Ldap, service_pw: &str) -> Result<(ldap3::Ldap, String), LdapFail> {
    let mut tried = Vec::new();
    for url in &m.urls {
        let host = host_of(url);
        let mut ldap = match connect(m, url).await {
            Ok(l) => l,
            Err(e) => {
                tried.push(format!("{host}: {e}"));
                continue;
            }
        };
        match bind(m, &mut ldap, &m.bind_dn, service_pw).await {
            Ok((0, _)) => return Ok((ldap, url.clone())),
            Ok((rc, _)) => tried.push(format!("{host}: the service account was refused (rc {rc})")),
            Err(e) => tried.push(format!("{host}: {e}")),
        }
        unbind(&mut ldap).await;
    }
    Err(LdapFail::Unreachable(tried))
}

fn attr<'a>(e: &'a SearchEntry, name: &str) -> Option<&'a Vec<String>> {
    e.attrs
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v)
}

fn bin_attr<'a>(e: &'a SearchEntry, name: &str) -> Option<&'a [u8]> {
    e.bin_attrs
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .and_then(|(_, v)| v.first())
        .map(Vec::as_slice)
}

fn subject_of(e: &SearchEntry) -> String {
    // a GUID is 16 bytes that are text only by chance: both maps are read
    if let Some(g) = bin_attr(e, "objectGUID") {
        return wyrm_core::hex::encode(g);
    }
    if let Some(g) = attr(e, "objectGUID").and_then(|v| v.first()) {
        return wyrm_core::hex::encode(g.as_bytes());
    }
    if let Some(u) = attr(e, "entryUUID").and_then(|v| v.first()) {
        return u.to_ascii_lowercase();
    }
    e.dn.clone()
}

wyrm_core::name_enum! {
    /// The attributes read of a person's entry.
    enum UserAttr as "LDAP user attribute" without codec {
        SamAccountName => "sAMAccountName",
        Uid => "uid",
        ObjectGuid => "objectGUID",
        EntryUuid => "entryUUID",
        MemberOf => "memberOf",
        AccountControl => "userAccountControl",
    }
}

/// The attributes a search asks for: those a sign-in needs and those the method maps.
fn wanted(m: &Ldap) -> Vec<String> {
    let mut out: Vec<String> = UserAttr::NAMES.iter().map(|s| (*s).to_owned()).collect();
    if let Some(a) = &m.attributes {
        for s in a.sources() {
            if !out.iter().any(|o| o.eq_ignore_ascii_case(s)) {
                out.push(s.to_owned());
            }
        }
    }
    out
}

/// The mapped attributes of `e`, text and binary, and nothing else.
fn mapped(m: &Ldap, e: &SearchEntry) -> LdapAttrs {
    let Some(a) = &m.attributes else {
        return LdapAttrs::default();
    };
    let named = |k: &str| a.rows.iter().any(|r| attrs::ldap_same(k, &r.from));
    LdapAttrs {
        texts: e
            .attrs
            .iter()
            .filter(|(k, _)| named(k))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
        bins: e
            .bin_attrs
            .iter()
            .filter(|(k, _)| named(k))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
    }
}

/// The person of entry `e`: account name, subject, `memberOf`, mapped attributes, and
/// whether the directory has it disabled.
fn entry_of(m: &Ldap, e: SearchEntry, typed: Option<&Names>) -> Entry {
    let first = |a: &str| attr(&e, a).and_then(|v| v.first()).cloned();
    let uid = first("uid");
    let name = first("sAMAccountName")
        .or_else(|| uid.clone())
        .or_else(|| typed.map(|n| n.user.clone()))
        .unwrap_or_default();
    let disabled = first("userAccountControl")
        .and_then(|v| v.parse::<u32>().ok())
        .is_some_and(|uac| uac & 2 != 0);
    Entry {
        found: Found {
            subject: subject_of(&e),
            groups: attr(&e, "memberOf").cloned().unwrap_or_default(),
            attrs: mapped(m, &e),
            dn: e.dn,
            name,
        },
        disabled,
        uid,
    }
}

struct Entry {
    found: Found,
    /// `userAccountControl` has the ACCOUNTDISABLE bit.
    disabled: bool,
    uid: Option<String>,
}

/// The one entry for `names` under the users base.
async fn find(m: &Ldap, ldap: &mut ldap3::Ldap, names: &Names) -> Result<Option<Entry>, String> {
    let filter = user_filter(&m.user_filter, names);
    let (entries, _) = ldap
        .with_search_options(SearchOptions::new().sizelimit(2))
        .with_timeout(timeout(m))
        .search(&m.user_base, Scope::Subtree, &filter, wanted(m))
        .await
        .and_then(|r| r.non_error())
        .map_err(|e| e.to_string())?;
    let mut entries: Vec<SearchEntry> = entries
        .into_iter()
        .filter(|e| !e.is_ref() && !e.is_intermediate())
        .map(SearchEntry::construct)
        .collect();
    // none, or a name that is not one person: no one is signed in
    if entries.len() != 1 {
        return Ok(None);
    }
    let Some(e) = entries.pop() else {
        return Ok(None);
    };
    Ok(Some(entry_of(m, e, Some(names))))
}

/// How a stored subject names a directory entry ([`subject_of`] made it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubjectKind {
    /// Active Directory's `objectGUID`, 32 hex digits.
    Guid,
    /// `entryUUID` (any subject that is not a GUID and not a DN).
    Uuid,
    /// The entry had neither: its DN, which changes when it is renamed or moved.
    Dn,
}

impl SubjectKind {
    pub fn of(subject: &str) -> Self {
        if subject.len() == 32 && subject.bytes().all(|b| b.is_ascii_hexdigit()) {
            Self::Guid
        } else if subject.contains('=') {
            Self::Dn
        } else {
            Self::Uuid
        }
    }

    /// A stable id: a person not found by it is gone (ADR 0061, owner decision
    /// 2026-12-08). A DN is not: a renamed entry looks gone.
    pub fn stable(self) -> bool {
        self != Self::Dn
    }
}

/// The search that finds the entry of a stored subject: `(base, scope, filter)`.
fn subject_search(m: &Ldap, subject: &str) -> (String, Scope, String) {
    match SubjectKind::of(subject) {
        SubjectKind::Guid => {
            let bytes = wyrm_core::hex::decode(subject).unwrap_or_default();
            // RFC 4515: each byte as `\hh`
            let mut escaped = String::new();
            for (i, c) in wyrm_core::hex::encode(bytes).chars().enumerate() {
                if i % 2 == 0 {
                    escaped.push('\\');
                }
                escaped.push(c);
            }
            (
                m.user_base.clone(),
                Scope::Subtree,
                format!("(objectGUID={escaped})"),
            )
        }
        SubjectKind::Uuid => (
            m.user_base.clone(),
            Scope::Subtree,
            format!("(entryUUID={})", escape(subject)),
        ),
        SubjectKind::Dn => (
            subject.to_owned(),
            Scope::Base,
            "(objectClass=*)".to_owned(),
        ),
    }
}

async fn by_subject(m: &Ldap, ldap: &mut ldap3::Ldap, subject: &str) -> Result<Entry, LdapFail> {
    let (base, scope, filter) = subject_search(m, subject);
    let r = ldap
        .with_search_options(SearchOptions::new().sizelimit(2))
        .with_timeout(timeout(m))
        .search(&base, scope, &filter, wanted(m))
        .await
        .and_then(|r| r.success());
    let entries = match r {
        Ok((entries, _)) => entries,
        // a base read of a DN that is not there
        Err(ldap3::LdapError::LdapResult { result }) if result.rc == 32 => {
            return Err(LdapFail::NotFound)
        }
        Err(e) => return Err(LdapFail::Unreachable(vec![e.to_string()])),
    };
    let mut entries: Vec<SearchEntry> = entries
        .into_iter()
        .filter(|e| !e.is_ref() && !e.is_intermediate())
        .map(SearchEntry::construct)
        .collect();
    match entries.len() {
        0 => Err(LdapFail::NotFound),
        1 => match entries.pop() {
            Some(e) => Ok(entry_of(m, e, None)),
            None => Err(LdapFail::NotFound),
        },
        // two entries for one id is no answer about the person
        _ => Err(LdapFail::Unreachable(vec![
            "more than one entry for the subject".into(),
        ])),
    }
}

/// The entry of a stored subject (ADR 0061 §2.3): what a refill of the attributes reads,
/// without the person's bind and without the groups. A search by subject, not by name:
/// the method's filter may match only the name as typed, which the record does not keep.
pub async fn look_up_subject(
    m: &Ldap,
    service_pw: Zeroizing<String>,
    subject: &str,
) -> Result<Found, LdapFail> {
    let (m, subject) = (m.clone(), subject.to_owned());
    guarded(
        async move {
            let (mut ldap, _) = service(&m, &service_pw).await?;
            let r = match by_subject(&m, &mut ldap, &subject).await {
                Ok(e) if e.disabled => Err(LdapFail::Disabled),
                Ok(e) => Ok(e.found),
                Err(e) => Err(e),
            };
            unbind(&mut ldap).await;
            r
        },
        Err(LdapFail::Unreachable(vec![
            "the directory's answer was not readable".into(),
        ])),
    )
    .await
}

/// The names of the attributes the entry `dn` holds, the ones that can hold a secret
/// left out (a test, ADR 0061 §2.9): a read of the types only.
async fn attribute_names(m: &Ldap, ldap: &mut ldap3::Ldap, dn: &str) -> Vec<String> {
    let r = ldap
        .with_search_options(SearchOptions::new().sizelimit(1).typesonly(true))
        .with_timeout(timeout(m))
        .search(dn, Scope::Base, "(objectClass=*)", vec!["*"])
        .await
        .and_then(|r| r.success());
    let Ok((entries, _)) = r else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .into_iter()
        .map(SearchEntry::construct)
        .flat_map(|e| {
            e.attrs
                .into_keys()
                .chain(e.bin_attrs.into_keys())
                .collect::<Vec<_>>()
        })
        .filter(|n| !attrs::secret_attr(n))
        .collect();
    names.sort_by_key(|n| n.to_ascii_lowercase());
    names.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    names
}

/// How the groups of an entry were read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GroupsRead {
    /// Groups in groups, by Active Directory's rule.
    Nested,
    /// The groups that name the person, without the groups around them.
    Direct,
    /// `nested` was asked, but the directory gave none by that rule (it is not Active
    /// Directory, or the person is in no group): read directly instead.
    DirectAfterNested,
}

/// The groups of the entry, as the method reads them. A directory that does not know
/// `LDAP_MATCHING_RULE_IN_CHAIN` (OpenLDAP) answers it with no group or an error, so
/// `nested` falls back to the direct read.
async fn groups(m: &Ldap, ldap: &mut ldap3::Ldap, e: &Entry) -> Result<Vec<String>, String> {
    groups_read(m, ldap, e).await.map(|(g, _)| g)
}

async fn groups_read(
    m: &Ldap,
    ldap: &mut ldap3::Ldap,
    e: &Entry,
) -> Result<(Vec<String>, GroupsRead), String> {
    if m.nested {
        let dn = escape(&e.found.dn);
        match search_groups(m, ldap, &format!("(member:{IN_CHAIN}:={dn})")).await {
            Ok(g) if !g.is_empty() => return Ok((g, GroupsRead::Nested)),
            Ok(_) | Err(_) => {
                return direct_groups(m, ldap, e)
                    .await
                    .map(|g| (g, GroupsRead::DirectAfterNested))
            }
        }
    }
    direct_groups(m, ldap, e)
        .await
        .map(|g| (g, GroupsRead::Direct))
}

/// The groups that name the person: `memberOf` of the entry, or a search of `member`.
async fn direct_groups(m: &Ldap, ldap: &mut ldap3::Ldap, e: &Entry) -> Result<Vec<String>, String> {
    let dn = escape(&e.found.dn);
    let filter = match m.groups {
        GroupsBy::MemberOf => return Ok(e.found.groups.clone()),
        GroupsBy::Member => {
            let by_uid = e
                .uid
                .as_deref()
                .map(|u| format!("(memberUid={})", escape(u)))
                .unwrap_or_default();
            format!("(|(member={dn})(uniqueMember={dn}){by_uid})")
        }
    };
    search_groups(m, ldap, &filter).await
}

/// The DNs of the group entries `filter` finds under the group base.
async fn search_groups(
    m: &Ldap,
    ldap: &mut ldap3::Ldap,
    filter: &str,
) -> Result<Vec<String>, String> {
    let base = m.group_base.as_deref().unwrap_or(&m.user_base);
    let (entries, _) = ldap
        .with_search_options(SearchOptions::new().sizelimit(MAX_GROUPS))
        .with_timeout(timeout(m))
        .search(base, Scope::Subtree, filter, vec!["1.1"])
        .await
        .and_then(|r| r.non_error())
        .map_err(|e| e.to_string())?;
    Ok(entries
        .into_iter()
        .filter(|e| !e.is_ref() && !e.is_intermediate())
        .map(|e| SearchEntry::construct(e).dn)
        .collect())
}

/// Is the refusal of a bind Active Directory's "account disabled" (`data 533`)?
fn says_disabled(text: &str) -> bool {
    text.contains("data 533")
}

/// Bind as `dn` on a connection of its own to `url`.
async fn bind_as(m: &Ldap, url: &str, dn: &str, password: &str) -> Result<(u32, String), String> {
    let mut ldap = connect(m, url).await?;
    let r = bind(m, &mut ldap, dn, password).await;
    unbind(&mut ldap).await;
    r
}

async fn sign_in_inner(
    m: Ldap,
    service_pw: Zeroizing<String>,
    typed: String,
    password: Zeroizing<String>,
) -> Result<Found, LdapFail> {
    let Some(names) = Names::of(&typed) else {
        return Err(LdapFail::NotFound);
    };
    let (mut ldap, url) = service(&m, &service_pw).await?;
    let down = |e: String| LdapFail::Unreachable(vec![format!("{}: {e}", host_of(&url))]);
    let Some(mut entry) = find(&m, &mut ldap, &names).await.map_err(down)? else {
        unbind(&mut ldap).await;
        return Err(LdapFail::NotFound);
    };
    let answer = bind_as(&m, &url, &entry.found.dn, &password).await;
    let r = match answer {
        Err(e) => Err(down(e)),
        Ok((0, _)) if entry.disabled => Err(LdapFail::Disabled),
        Ok((0, _)) => match groups(&m, &mut ldap, &entry).await {
            Ok(g) => {
                entry.found.groups = g;
                Ok(entry.found)
            }
            Err(e) => Err(down(e)),
        },
        Ok((49, text)) if says_disabled(&text) => Err(LdapFail::Disabled),
        Ok((49, _)) => Err(LdapFail::WrongPassword),
        // any other refusal of the bind (a policy, a locked account) signs nobody in
        Ok((_, _)) => Err(LdapFail::WrongPassword),
    };
    unbind(&mut ldap).await;
    r
}

/// Run `f` in a task of its own: a panic inside (see the module doc) is that server not
/// answering, not the gateway's.
async fn guarded<T, F>(f: F, on_panic: T) -> T
where
    F: std::future::Future<Output = T> + Send + 'static,
    T: Send + 'static,
{
    match tokio::spawn(f).await {
        Ok(v) => v,
        Err(e) => {
            tracing::warn!(error = %e, "ldap: an exchange with the directory ended");
            on_panic
        }
    }
}

/// Sign `typed` in with `password` (ADR 0060 §2, steps 1–3). The empty password is
/// refused here, before any connection.
pub async fn sign_in(
    m: &Ldap,
    service_pw: Zeroizing<String>,
    typed: &str,
    password: Zeroizing<String>,
) -> Result<Found, LdapFail> {
    if password.is_empty() {
        return Err(LdapFail::WrongPassword);
    }
    guarded(
        sign_in_inner(m.clone(), service_pw, typed.to_owned(), password),
        Err(LdapFail::Unreachable(vec![
            "the directory's answer was not readable".into(),
        ])),
    )
    .await
}

/// Is `typed` still in the directory, and with which groups: the search and the group
/// read of a sign-in, without the person's bind.
pub async fn look_up(
    m: &Ldap,
    service_pw: Zeroizing<String>,
    typed: &str,
) -> Result<Found, LdapFail> {
    let (m, typed) = (m.clone(), typed.to_owned());
    guarded(
        async move {
            let Some(names) = Names::of(&typed) else {
                return Err(LdapFail::NotFound);
            };
            let (mut ldap, url) = service(&m, &service_pw).await?;
            let down = |e: String| LdapFail::Unreachable(vec![format!("{}: {e}", host_of(&url))]);
            let r = match find(&m, &mut ldap, &names).await.map_err(down)? {
                None => Err(LdapFail::NotFound),
                Some(e) if e.disabled => Err(LdapFail::Disabled),
                Some(mut e) => match groups(&m, &mut ldap, &e).await {
                    Ok(g) => {
                        e.found.groups = g;
                        Ok(e.found)
                    }
                    Err(e) => Err(down(e)),
                },
            };
            unbind(&mut ldap).await;
            r
        },
        Err(LdapFail::Unreachable(vec![
            "the directory's answer was not readable".into(),
        ])),
    )
    .await
}

/// What a test found beyond its steps: the person and their groups, and the names of the
/// attributes their entry holds (the ones that can hold a secret left out).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tested {
    pub steps: Vec<Step>,
    pub found: Option<Found>,
    pub names: Vec<String>,
}

fn step(step: &'static str, at: Instant, r: Result<String, String>) -> Step {
    let (state, detail) = match r {
        Ok(d) => (StepState::Ok, d),
        Err(d) => (StepState::Failed, d),
    };
    step_as(step, at, state, detail)
}

fn step_as(step: &'static str, at: Instant, state: StepState, detail: String) -> Step {
    Step {
        step,
        state,
        ms: u64::try_from(at.elapsed().as_millis()).unwrap_or(u64::MAX),
        detail,
    }
}

async fn test_inner(
    m: Ldap,
    service_pw: Zeroizing<String>,
    user: String,
    password: Option<Zeroizing<String>>,
) -> Tested {
    let mut out = Tested::default();
    let mut live: Option<(ldap3::Ldap, String)> = None;
    // every server: its connection (with the TLS chain) and the service account's bind
    for url in &m.urls {
        let host = host_of(url);
        let at = Instant::now();
        let mut ldap = match connect(&m, url).await {
            Ok(l) => {
                let how = match m.tls {
                    LdapTls::Ldaps => "TLS, certificate chain checked",
                    LdapTls::StartTls => "StartTLS, certificate chain checked",
                    LdapTls::Plain => "no TLS (loopback)",
                };
                out.steps
                    .push(step("connect", at, Ok(format!("{host}: {how}"))));
                l
            }
            Err(e) => {
                out.steps
                    .push(step("connect", at, Err(format!("{host}: {e}"))));
                continue;
            }
        };
        let at = Instant::now();
        match bind(&m, &mut ldap, &m.bind_dn, &service_pw).await {
            Ok((0, _)) => {
                out.steps
                    .push(step("bind", at, Ok(format!("{host}: service account"))));
                if live.is_none() {
                    live = Some((ldap, url.clone()));
                    continue;
                }
            }
            Ok((rc, _)) => out.steps.push(step(
                "bind",
                at,
                Err(format!("{host}: the service account was refused (rc {rc})")),
            )),
            Err(e) => out
                .steps
                .push(step("bind", at, Err(format!("{host}: {e}")))),
        }
        unbind(&mut ldap).await;
    }
    let Some((mut ldap, url)) = live else {
        return out;
    };
    let at = Instant::now();
    if user.trim().is_empty() {
        // a test of the connection alone: the person's steps are not run
        let skipped = |s| step_as(s, at, StepState::Skipped, "name a person to run it".into());
        out.steps.push(skipped("find"));
        out.steps.push(skipped("groups"));
        unbind(&mut ldap).await;
        return out;
    }
    let Some(names) = Names::of(&user) else {
        out.steps.push(step("find", at, Err("a user name".into())));
        return out;
    };
    let entry = match find(&m, &mut ldap, &names).await {
        Ok(Some(e)) => {
            let note = if e.disabled { " (disabled)" } else { "" };
            out.steps
                .push(step("find", at, Ok(format!("{}{note}", e.found.dn))));
            e
        }
        Ok(None) => {
            out.steps.push(step(
                "find",
                at,
                Err("no single entry for this name".into()),
            ));
            return out;
        }
        Err(e) => {
            out.steps.push(step("find", at, Err(e)));
            return out;
        }
    };
    let at = Instant::now();
    let mut found = entry.found.clone();
    match groups_read(&m, &mut ldap, &entry).await {
        Ok((g, how)) => {
            let n = g.len();
            let (state, detail) = match (n, how) {
                (0, _) => (
                    StepState::Warning,
                    format!(
                        "no group: check how groups are read ({}) and the group base",
                        m.groups.name()
                    ),
                ),
                (_, GroupsRead::Nested) => (StepState::Ok, format!("{n} groups, groups in groups too")),
                (_, GroupsRead::Direct) => (StepState::Ok, format!("{n} groups")),
                (_, GroupsRead::DirectAfterNested) => (
                    StepState::Warning,
                    format!(
                        "{n} groups, read directly: the directory does not resolve groups in groups (not Active Directory); turn nested groups off"
                    ),
                ),
            };
            out.steps.push(step_as("groups", at, state, detail));
            found.groups = g;
        }
        Err(e) => out.steps.push(step("groups", at, Err(e))),
    }
    if let Some(pw) = password.filter(|p| !p.is_empty()) {
        let at = Instant::now();
        let r = match bind_as(&m, &url, &found.dn, &pw).await {
            Ok((0, _)) => Ok("the password is accepted".to_owned()),
            Ok((rc, _)) => Err(format!("the directory refused the password (rc {rc})")),
            Err(e) => Err(e),
        };
        out.steps.push(step("user_bind", at, r));
    }
    out.names = attribute_names(&m, &mut ldap, &found.dn).await;
    unbind(&mut ldap).await;
    out.found = Some(found);
    out
}

/// Test the method with a user name and an optional password (ADR 0060 §7): every server
/// (connection, TLS chain, service bind), then the person, the groups and, with a
/// password, the person's bind. Nothing is stored.
pub async fn test(
    m: &Ldap,
    service_pw: Zeroizing<String>,
    user: &str,
    password: Option<Zeroizing<String>>,
) -> Tested {
    let fallen = Tested {
        steps: vec![Step {
            step: "connect",
            state: StepState::Failed,
            ms: 0,
            detail: "the directory's answer was not readable".into(),
        }],
        found: None,
        names: Vec::new(),
    };
    guarded(
        test_inner(m.clone(), service_pw, user.to_owned(), password),
        fallen,
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    /// RFC 4515 §3: the five characters, and nothing a person types ends the value.
    #[test]
    fn the_five_special_characters_are_escaped() {
        assert_eq!(escape("olena.k"), "olena.k");
        assert_eq!(escape("a*b"), "a\\2ab");
        assert_eq!(escape("(x)"), "\\28x\\29");
        assert_eq!(escape("a\\b"), "a\\5cb");
        assert_eq!(escape("a\0b"), "a\\00b");
        assert_eq!(escape("Оле́на"), "Оле́на");
        let n = Names::of("*)(uid=*").unwrap();
        let f = user_filter("(&(objectClass=person)(uid={user}))", &n);
        assert_eq!(f, "(&(objectClass=person)(uid=\\2a\\29\\28uid=\\2a))");
        // the escaped filter is one equality on the literal name
        assert!(ldap3::parse_filter(&f).is_ok());
    }

    #[test]
    fn both_name_forms_give_the_same_user() {
        let a = Names::of("olena.k").unwrap();
        let b = Names::of(" olena.k@corp.example ").unwrap();
        let c = Names::of("CORP\\olena.k").unwrap();
        assert_eq!((a.user.as_str(), a.login.as_str()), ("olena.k", "olena.k"));
        assert_eq!(b.user, "olena.k");
        assert_eq!(b.login, "olena.k@corp.example");
        assert_eq!(c.user, "olena.k");
        for bad in ["", "  ", "@corp", "a\nb", &"x".repeat(MAX_NAME + 1)] {
            assert_eq!(Names::of(bad), None, "{bad:?}");
        }
        let f = user_filter(crate::signin::store::DEFAULT_USER_FILTER, &b);
        assert!(f.contains("(sAMAccountName=olena.k)"), "{f}");
        assert!(
            f.contains("(userPrincipalName=olena.k@corp.example)"),
            "{f}"
        );
    }
}
