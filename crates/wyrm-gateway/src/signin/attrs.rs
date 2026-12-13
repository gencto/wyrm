//! Identity attributes from company sign-in (ADR 0061): the mapping a method carries, its
//! checks, and how a claim or a directory attribute becomes a value.
//!
//! * The mapping is configuration: it lives on the method record, in the users store.
//! * The values are personal data: they live in memory only ([`super::people`]), never in
//!   the WAL, the snapshot, the audit, a log line, a token or a backup.
//! * A value never decides a right: no role, grant or `ptok` claim comes from it.
//!
//! Nothing here logs a value at any level; a message names the method, the attribute
//! name and a [`Problem`].

use super::store::{Invalid, MethodKind};
use base64::Engine;
use minicbor::{Decode, Encode};
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use wyrm_core::Value;

/// Rows of one method's mapping.
pub const MAX_ROWS: usize = 32;
/// Characters of one text value; a longer value is left out, never cut.
pub const MAX_TEXT: usize = 256;
/// Values of one list; the rest are left out and counted.
pub const MAX_LIST: usize = 32;
/// The values of one person, photo aside (about their CBOR size).
pub const MAX_PERSON: usize = 4 * 1024;
/// One photo, in bytes (ADR 0061, owner decision 2026-12-08).
pub const MAX_IMAGE: usize = 64 * 1024;
/// Hosts a method may list for pictures.
pub const MAX_PICTURE_HOSTS: usize = 16;

wyrm_core::name_enum! {
    /// What a mapped value becomes.
    pub enum AttrType as "attribute type" {
        Text => "text",
        List => "list",
        Bool => "bool",
        Number => "number",
        /// A photo: LDAP bytes, or an OIDC picture URL fetched from a listed host.
        Image => "image",
    }
}

wyrm_core::name_enum! {
    /// A change of a value read.
    pub enum AttrTransform as "attribute transform" {
        /// The value of the first RDN of a DN (`manager` gives the manager's `cn`).
        Rdn => "rdn",
    }
}

wyrm_core::name_enum! {
    /// Where an OIDC method reads its mapped claims.
    pub enum AttrSource as "attribute source" {
        IdToken => "id_token",
        UserInfo => "userinfo",
    }
}

/// One row of a mapping: the WYRM name, where its value comes from and what it becomes.
#[derive(Debug, Clone, PartialEq, Eq, Encode, Decode, Serialize, Deserialize)]
pub struct AttrRow {
    #[n(0)]
    pub name: String,
    /// OIDC: a top-level claim name. LDAP: an attribute description.
    #[n(1)]
    pub from: String,
    #[n(2)]
    pub kind: AttrType,
    /// OIDC only: one key inside a claim that is an object (`address` → `country`).
    #[n(3)]
    pub field: Option<String>,
    #[n(4)]
    pub transform: Option<AttrTransform>,
}

/// The attributes a method reads (ADR 0061 §2.1). A method without one maps nothing; the
/// method keeps `None`, never an empty mapping, so its bytes stay those of before.
#[derive(Debug, Clone, PartialEq, Eq, Encode, Decode, Serialize, Deserialize)]
pub struct AttrMapping {
    #[n(0)]
    pub rows: Vec<AttrRow>,
    /// OIDC: the ID token or the UserInfo endpoint. LDAP: always the ID token's place
    /// holder ([`AttrSource::IdToken`]); the directory entry is read.
    #[n(1)]
    pub from: AttrSource,
    /// OIDC: the hosts a picture URL may be fetched from (`host` or `host:port`); none =
    /// no picture is fetched.
    #[n(2)]
    pub picture_hosts: Vec<String>,
}

impl AttrMapping {
    /// `None` for a mapping with no row: what a method keeps.
    pub fn normalized(self) -> Option<Self> {
        (!self.rows.is_empty()).then_some(self)
    }

    /// A fingerprint of the mapping, for the memory table: values read under another
    /// mapping are not given out.
    pub fn mark(m: Option<&Self>) -> [u8; 32] {
        // names and claims only, no value; the mark lives in memory with the table
        wyrm_core::hex::sha256(format!("{m:?}").as_bytes())
    }

    /// The claim or attribute names this mapping reads.
    pub fn sources(&self) -> impl Iterator<Item = &str> {
        self.rows.iter().map(|r| r.from.as_str())
    }
}

wyrm_core::name_enum! {
    /// OIDC claims about the token or the session, not the person: never mapped. Compared
    /// in lower case.
    enum ProtocolClaim as "protocol claim" without codec {
        Iss => "iss",
        Sub => "sub",
        Aud => "aud",
        Azp => "azp",
        Exp => "exp",
        Nbf => "nbf",
        Iat => "iat",
        AuthTime => "auth_time",
        Nonce => "nonce",
        Acr => "acr",
        Amr => "amr",
        AtHash => "at_hash",
        CHash => "c_hash",
        SHash => "s_hash",
        Sid => "sid",
        Jti => "jti",
        Cnf => "cnf",
        ClaimNames => "_claim_names",
        ClaimSources => "_claim_sources",
        Aio => "aio",
        Rh => "rh",
        Uti => "uti",
    }
}

wyrm_core::name_enum! {
    /// LDAP attributes that can hold a secret (principle 6: secrets never in the tree):
    /// never mapped, never named by a test. Compared in lower case. Not complete: a name is
    /// cheap to add.
    enum SecretAttr as "secret attribute" without codec {
        UserPassword => "userpassword",
        AuthPassword => "authpassword",
        UnicodePwd => "unicodepwd",
        DbcsPwd => "dbcspwd",
        NtPwdHistory => "ntpwdhistory",
        LmPwdHistory => "lmpwdhistory",
        SupplementalCredentials => "supplementalcredentials",
        PwdHistory => "pwdhistory",
        MsMcsAdmPwd => "ms-mcs-admpwd",
        MsLapsPassword => "mslaps-password",
        MsLapsEncryptedPassword => "mslaps-encryptedpassword",
        MsLapsEncryptedPasswordHistory => "mslaps-encryptedpasswordhistory",
        MsLapsEncryptedDsrmPassword => "mslaps-encrypteddsrmpassword",
        MsLapsEncryptedDsrmPasswordHistory => "mslaps-encrypteddsrmpasswordhistory",
        MsDsManagedPassword => "msds-managedpassword",
        MsDsKeyCredentialLink => "msds-keycredentiallink",
        MsFveRecoveryPassword => "msfve-recoverypassword",
        MsFveKeyPackage => "msfve-keypackage",
        MsPkiAccountCredentials => "mspkiaccountcredentials",
        MsPkiDpapiMasterKeys => "mspkidpapimasterkeys",
        CurrentValue => "currentvalue",
        PriorValue => "priorvalue",
        TrustAuthIncoming => "trustauthincoming",
        TrustAuthOutgoing => "trustauthoutgoing",
        InitialAuthIncoming => "initialauthincoming",
        InitialAuthOutgoing => "initialauthoutgoing",
        UserPkcs12 => "userpkcs12",
        SambaNtPassword => "sambantpassword",
        SambaLmPassword => "sambalmpassword",
        SambaPasswordHistory => "sambapasswordhistory",
        UnixUserPassword => "unixuserpassword",
        KrbPrincipalKey => "krbprincipalkey",
    }
}

/// Is the LDAP attribute `name` (any case, any option) one that can hold a secret?
pub fn secret_attr(name: &str) -> bool {
    let base = name.split(';').next().unwrap_or(name);
    SecretAttr::from_name(&base.to_ascii_lowercase()).is_some()
}

fn name_ok(n: &str) -> bool {
    let mut b = n.bytes();
    n.len() <= 32
        && b.next().is_some_and(|c| c.is_ascii_lowercase())
        && b.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
}

/// `[A-Za-z][A-Za-z0-9-]{0,63}` with at most one option `;lang-<tag>`.
fn ldap_name_ok(from: &str) -> bool {
    let (base, opt) = match from.split_once(';') {
        Some((b, o)) => (b, Some(o)),
        None => (from, None),
    };
    let mut b = base.bytes();
    let base_ok = base.len() <= 64
        && b.next().is_some_and(|c| c.is_ascii_alphabetic())
        && b.all(|c| c.is_ascii_alphanumeric() || c == b'-');
    let opt_ok = opt.is_none_or(|o| {
        let lower = o.to_ascii_lowercase();
        lower.strip_prefix("lang-").is_some_and(|t| {
            !t.is_empty()
                && t.len() <= 32
                && t.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
        })
    });
    base_ok && opt_ok
}

fn claim_ok(s: &str) -> bool {
    !s.is_empty() && s.chars().count() <= 128 && !s.chars().any(char::is_control)
}

/// `host` or `host:port`, lower case, a DNS name.
fn host_ok(h: &str) -> bool {
    let (host, port) = match h.rsplit_once(':') {
        Some((n, p)) => (n, Some(p)),
        None => (h, None),
    };
    !host.is_empty()
        && host.len() <= 253
        && host
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'.' || c == b'-')
        && port.is_none_or(|p| p.parse::<u16>().is_ok_and(|p| p > 0))
}

fn row_check(kind: MethodKind, r: &AttrRow) -> Result<(), String> {
    let at = &r.name;
    if !name_ok(&r.name) {
        return Err(format!(
            "attributes: {at:?} is not a name ([a-z][a-z0-9_], at most 32)"
        ));
    }
    match kind {
        MethodKind::Oidc => {
            if !claim_ok(&r.from) {
                return Err(format!("attributes {at}: from: 1 to 128 characters"));
            }
            if ProtocolClaim::from_name(&r.from.to_ascii_lowercase()).is_some() {
                return Err(format!(
                    "attributes {at}: {} is a claim of the token, not of the person",
                    r.from
                ));
            }
            if r.field.as_deref().is_some_and(|f| !claim_ok(f)) {
                return Err(format!("attributes {at}: field: 1 to 128 characters"));
            }
        }
        MethodKind::Ldap => {
            if !ldap_name_ok(&r.from) {
                return Err(format!(
                    "attributes {at}: from: an attribute name, with at most the option ;lang-<tag>"
                ));
            }
            if secret_attr(&r.from) {
                return Err(format!("attributes {at}: {} can hold a secret", r.from));
            }
            if r.field.is_some() {
                return Err(format!("attributes {at}: field is for OIDC claims only"));
            }
        }
    }
    if r.transform.is_some() && !matches!(r.kind, AttrType::Text | AttrType::List) {
        return Err(format!(
            "attributes {at}: a transform works on text and list only"
        ));
    }
    Ok(())
}

fn mapping_check(kind: MethodKind, m: &AttrMapping) -> Result<(), String> {
    if m.rows.len() > MAX_ROWS {
        return Err(format!("attributes: at most {MAX_ROWS} rows"));
    }
    for (i, r) in m.rows.iter().enumerate() {
        row_check(kind, r)?;
        if m.rows[..i].iter().any(|o| o.name == r.name) {
            return Err(format!("attributes: {} is named twice", r.name));
        }
    }
    if m.rows.iter().filter(|r| r.kind == AttrType::Image).count() > 1 {
        return Err("attributes: at most one image".into());
    }
    match kind {
        MethodKind::Ldap if m.from != AttrSource::IdToken => {
            return Err("attributes_from: for OIDC methods only".into())
        }
        MethodKind::Ldap if !m.picture_hosts.is_empty() => {
            return Err("picture_hosts: for OIDC methods only".into())
        }
        _ => {}
    }
    if m.picture_hosts.len() > MAX_PICTURE_HOSTS {
        return Err(format!("picture_hosts: at most {MAX_PICTURE_HOSTS}"));
    }
    if let Some(h) = m.picture_hosts.iter().find(|h| !host_ok(h)) {
        return Err(format!(
            "picture_hosts: {h:?} is not a host name in lower case (host or host:port)"
        ));
    }
    Ok(())
}

/// The checks of a mapping that do not depend on the other methods.
pub fn check(kind: MethodKind, m: &AttrMapping) -> Result<(), Invalid> {
    mapping_check(kind, m).map_err(Invalid)
}

/// A row of `m` that gives a name another method gives another type: a page bound to
/// the name reads one type whichever method the person used.
pub fn type_clash<'a>(
    m: &AttrMapping,
    others: impl Iterator<Item = &'a AttrMapping>,
) -> Option<Invalid> {
    for o in others {
        for r in &m.rows {
            if let Some(x) = o.rows.iter().find(|x| x.name == r.name && x.kind != r.kind) {
                return Some(Invalid(format!(
                    "attributes {}: another method gives it the type {}",
                    r.name,
                    x.kind.name()
                )));
            }
        }
    }
    None
}

// ---------- values ----------

wyrm_core::name_enum! {
    /// The image types a photo may have, told by its first bytes.
    pub enum ImageType as "image type" without codec {
        Jpeg => "image/jpeg",
        Png => "image/png",
        Webp => "image/webp",
    }
}

impl ImageType {
    /// The type of `b` by its magic bytes; `None` for anything else.
    pub fn sniff(b: &[u8]) -> Option<Self> {
        if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
            Some(Self::Jpeg)
        } else if b.starts_with(b"\x89PNG\r\n\x1a\n") {
            Some(Self::Png)
        } else if b.len() >= 12 && b.starts_with(b"RIFF") && b.get(8..12) == Some(b"WEBP") {
            Some(Self::Webp)
        } else {
            None
        }
    }
}

/// A value read for one row.
#[derive(Clone, PartialEq)]
pub enum AttrValue {
    Text(String),
    List(Vec<String>),
    Bool(bool),
    Int(i64),
    Float(f64),
    Image { kind: ImageType, data: Vec<u8> },
}

impl std::fmt::Debug for AttrValue {
    /// Never the value: a debug print of a read must not put personal data in a log.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Text(_) => "Text(…)",
            Self::List(_) => "List(…)",
            Self::Bool(_) => "Bool(…)",
            Self::Int(_) => "Int(…)",
            Self::Float(_) => "Float(…)",
            Self::Image { .. } => "Image(…)",
        })
    }
}

impl AttrValue {
    /// About the CBOR size of the value, for [`MAX_PERSON`].
    fn size(&self) -> usize {
        match self {
            Self::Text(s) => s.len() + 3,
            Self::List(l) => l.iter().map(|s| s.len() + 3).sum::<usize>() + 3,
            Self::Bool(_) => 1,
            Self::Int(_) | Self::Float(_) => 9,
            Self::Image { data, .. } => data.len() + 32,
        }
    }

    /// What `/api/me` gives: text, a list of text, a bool, a number, or a photo as a
    /// `data:` URL.
    pub fn to_value(&self) -> Value {
        match self {
            Self::Text(s) => Value::from(s.as_str()),
            Self::List(l) => Value::Array(l.iter().map(|s| Value::from(s.as_str())).collect()),
            Self::Bool(b) => Value::Bool(*b),
            Self::Int(n) => Value::from(*n),
            Self::Float(x) => Value::Float(*x),
            Self::Image { kind, data } => Value::Str(format!(
                "data:{};base64,{}",
                kind.name(),
                base64::engine::general_purpose::STANDARD.encode(data)
            )),
        }
    }
}

wyrm_core::name_enum! {
    /// Why a row gives no value. A log line and a test name it; never the value.
    pub enum Problem as "attribute problem" without codec {
        /// The claim or attribute is not there.
        Missing => "missing",
        /// The attribute is binary and the row is not an image.
        Binary => "binary",
        TooLong => "too_long",
        WrongType => "wrong_type",
        /// C0/C1 control characters or bidi controls.
        ControlChars => "control_chars",
        /// The values of the person are over 4 KiB: the last rows are left out.
        OverBudget => "over_budget",
        /// The UserInfo answer is not JSON (a signed or encrypted one is not read).
        NotJson => "not_json",
        /// The UserInfo answer names another person than the ID token.
        SubMismatch => "sub_mismatch",
        /// The picture URL's host is not listed in `picture_hosts` (or it is not https).
        HostNotListed => "host_not_listed",
        /// The bytes are not a JPEG, PNG or WebP image.
        NotImage => "not_image",
        /// The image is over 64 KiB.
        TooLarge => "too_large",
        /// The place the value comes from did not answer.
        Unreachable => "unreachable",
    }
}

/// One row as read: its value, or why it has none; `cut` values left out of a list.
#[derive(Debug, Clone, PartialEq)]
pub struct RowRead {
    pub name: String,
    pub from: String,
    pub value: Result<AttrValue, Problem>,
    pub cut: usize,
}

/// The rows of a mapping as read for one person, in the mapping's order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Read {
    pub rows: Vec<RowRead>,
}

impl Read {
    /// The values that are there, by name.
    pub fn values(&self) -> Vec<(String, AttrValue)> {
        self.rows
            .iter()
            .filter_map(|r| Some((r.name.clone(), r.value.clone().ok()?)))
            .collect()
    }

    /// The whole read failed: every row has `p`.
    pub fn failed(m: &AttrMapping, p: Problem) -> Self {
        Self {
            rows: m
                .rows
                .iter()
                .map(|r| RowRead {
                    name: r.name.clone(),
                    from: r.from.clone(),
                    value: Err(p),
                    cut: 0,
                })
                .collect(),
        }
    }

    /// Leave rows out, last first, until the values (photo aside) fit [`MAX_PERSON`].
    fn fit(mut self) -> Self {
        let text_size = |rows: &[RowRead]| {
            rows.iter()
                .filter_map(|r| r.value.as_ref().ok())
                .filter(|v| !matches!(v, AttrValue::Image { .. }))
                .map(AttrValue::size)
                .sum::<usize>()
        };
        while text_size(&self.rows) > MAX_PERSON {
            let Some(last) = self.rows.iter_mut().rev().find(|r| {
                r.value
                    .as_ref()
                    .is_ok_and(|v| !matches!(v, AttrValue::Image { .. }))
            }) else {
                break;
            };
            last.value = Err(Problem::OverBudget);
        }
        self
    }

    /// The bytes the values hold in memory.
    pub fn size(&self) -> usize {
        self.rows
            .iter()
            .filter_map(|r| r.value.as_ref().ok())
            .map(AttrValue::size)
            .sum()
    }
}

/// C0/C1 controls and the bidi controls U+202A–U+202E, U+2066–U+2069.
fn bad_chars(s: &str) -> bool {
    s.chars().any(|c| {
        c.is_control()
            || ('\u{202A}'..='\u{202E}').contains(&c)
            || ('\u{2066}'..='\u{2069}').contains(&c)
    })
}

fn text_ok(s: &str) -> Result<(), Problem> {
    if bad_chars(s) {
        return Err(Problem::ControlChars);
    }
    if s.chars().count() > MAX_TEXT {
        return Err(Problem::TooLong);
    }
    Ok(())
}

fn transformed(s: String, t: Option<AttrTransform>) -> String {
    match t {
        Some(AttrTransform::Rdn) => super::store::first_rdn_value(&s).unwrap_or(s),
        None => s,
    }
}

fn number_of(s: &str) -> Result<AttrValue, Problem> {
    let s = s.trim();
    if let Ok(n) = s.parse::<i64>() {
        return Ok(AttrValue::Int(n));
    }
    match s.parse::<f64>() {
        Ok(x) if x.is_finite() => Ok(AttrValue::Float(x)),
        _ => Err(Problem::WrongType),
    }
}

fn bool_of(s: &str) -> Result<AttrValue, Problem> {
    if s.eq_ignore_ascii_case("true") {
        Ok(AttrValue::Bool(true))
    } else if s.eq_ignore_ascii_case("false") {
        Ok(AttrValue::Bool(false))
    } else {
        Err(Problem::WrongType)
    }
}

/// A list of texts as the row's type. `None` = no value at all.
fn of_texts(r: &AttrRow, texts: Vec<String>) -> (Result<AttrValue, Problem>, usize) {
    let mut texts: Vec<String> = texts
        .into_iter()
        .map(|s| transformed(s, r.transform))
        .collect();
    if let Err(p) = texts.iter().try_for_each(|s| text_ok(s)) {
        return (Err(p), 0);
    }
    match r.kind {
        AttrType::Text => match texts.into_iter().next() {
            Some(s) => (Ok(AttrValue::Text(s)), 0),
            None => (Err(Problem::Missing), 0),
        },
        AttrType::List => {
            let cut = texts.len().saturating_sub(MAX_LIST);
            texts.truncate(MAX_LIST);
            (Ok(AttrValue::List(texts)), cut)
        }
        AttrType::Bool => match texts.first() {
            Some(s) => (bool_of(s), 0),
            None => (Err(Problem::Missing), 0),
        },
        AttrType::Number => match texts.first() {
            Some(s) => (number_of(s), 0),
            None => (Err(Problem::Missing), 0),
        },
        AttrType::Image => (Err(Problem::WrongType), 0),
    }
}

fn json_text(v: &Json) -> Option<String> {
    match v {
        Json::String(s) => Some(s.clone()),
        Json::Number(n) => Some(n.to_string()),
        Json::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// A claim's value as the row's type.
fn from_json(r: &AttrRow, v: &Json) -> (Result<AttrValue, Problem>, usize) {
    let v = match (&r.field, v) {
        (Some(f), Json::Object(o)) => match o.get(f.as_str()) {
            Some(x) => x,
            None => return (Err(Problem::Missing), 0),
        },
        (Some(_), _) | (None, Json::Object(_)) => return (Err(Problem::WrongType), 0),
        (None, x) => x,
    };
    match (r.kind, v) {
        (_, Json::Null) => (Err(Problem::Missing), 0),
        (AttrType::Bool, Json::Bool(b)) => (Ok(AttrValue::Bool(*b)), 0),
        (AttrType::Number, Json::Number(n)) => {
            let n = n
                .as_i64()
                .map(AttrValue::Int)
                .or_else(|| n.as_f64().filter(|x| x.is_finite()).map(AttrValue::Float));
            (n.ok_or(Problem::WrongType), 0)
        }
        (_, Json::Array(a)) => {
            let texts: Option<Vec<String>> = a.iter().map(json_text).collect();
            match texts {
                Some(t) => of_texts(r, t),
                None => (Err(Problem::WrongType), 0),
            }
        }
        (_, x) => match json_text(x) {
            Some(t) => of_texts(r, vec![t]),
            None => (Err(Problem::WrongType), 0),
        },
    }
}

/// A picture URL a mapped image row asks for, and the row's index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PictureAsk {
    pub row: usize,
    pub url: String,
}

/// The mapped claims of `claims` (an ID token's or a UserInfo answer's) as values; an
/// image row gives a URL to fetch ([`PictureAsk`]) and waits as [`Problem::Missing`].
pub fn read_claims(
    m: &AttrMapping,
    claims: &serde_json::Map<String, Json>,
) -> (Read, Option<PictureAsk>) {
    let mut ask = None;
    let rows = m
        .rows
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let (value, cut) = match claims.get(r.from.as_str()) {
                None => (Err(Problem::Missing), 0),
                Some(v) if r.kind == AttrType::Image => match v {
                    Json::String(u) => {
                        ask = Some(PictureAsk {
                            row: i,
                            url: u.clone(),
                        });
                        (Err(Problem::Missing), 0)
                    }
                    _ => (Err(Problem::WrongType), 0),
                },
                Some(v) => from_json(r, v),
            };
            RowRead {
                name: r.name.clone(),
                from: r.from.clone(),
                value,
                cut,
            }
        })
        .collect();
    (Read { rows }, ask)
}

/// Is `url` an https URL on one of `hosts`? Only then is a picture fetched.
pub fn picture_allowed(url: &str, hosts: &[String]) -> bool {
    use wyrm_core::weburl::{HttpUrl, SchemeCase};
    let Ok(u) = HttpUrl::parse(url, SchemeCase::Lower) else {
        return false;
    };
    if !u.tls {
        return false;
    }
    let host = u.url.host.text().to_ascii_lowercase();
    hosts.iter().any(|h| match h.rsplit_once(':') {
        Some((n, p)) => n == host && p.parse::<u16>().ok() == Some(u.port),
        None => *h == host && u.port == 443,
    })
}

/// The bytes of a photo as a value: a known image type within [`MAX_IMAGE`].
pub fn image_of(bytes: Vec<u8>) -> Result<AttrValue, Problem> {
    if bytes.len() > MAX_IMAGE {
        return Err(Problem::TooLarge);
    }
    let kind = ImageType::sniff(&bytes).ok_or(Problem::NotImage)?;
    Ok(AttrValue::Image { kind, data: bytes })
}

impl Read {
    /// Put the outcome of a picture fetch into its row, then fit the person's budget.
    pub fn with_picture(mut self, ask: Option<(usize, Result<AttrValue, Problem>)>) -> Self {
        if let Some((i, v)) = ask {
            if let Some(r) = self.rows.get_mut(i) {
                r.value = v;
            }
        }
        self.fit()
    }
}

/// The mapped attributes of one directory entry: text values and binary values by the
/// description the directory sent (a ranged one, `member;range=0-1499`, as it came).
#[derive(Clone, Default, PartialEq, Eq)]
pub struct LdapAttrs {
    pub texts: Vec<(String, Vec<String>)>,
    pub bins: Vec<(String, Vec<Vec<u8>>)>,
}

impl std::fmt::Debug for LdapAttrs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("LdapAttrs(…)")
    }
}

/// Does the description `got` (as the directory sent it) answer the row's `from`? Any
/// case; a range option is not part of the name.
pub fn ldap_same(got: &str, from: &str) -> bool {
    let got = match got.split_once(';') {
        Some((base, opt)) if opt.to_ascii_lowercase().starts_with("range") => base,
        _ => got,
    };
    got.eq_ignore_ascii_case(from)
}

/// The mapped attributes of a directory entry as values.
pub fn read_ldap(m: &AttrMapping, a: &LdapAttrs) -> Read {
    let rows = m
        .rows
        .iter()
        .map(|r| {
            let texts = a.texts.iter().find(|(k, _)| ldap_same(k, &r.from));
            let bins = a.bins.iter().find(|(k, _)| ldap_same(k, &r.from));
            let (value, cut) = match (r.kind, texts, bins) {
                (AttrType::Image, _, Some((_, b))) => match b.first() {
                    Some(x) => (image_of(x.clone()), 0),
                    None => (Err(Problem::Missing), 0),
                },
                (AttrType::Image, Some(_), None) => (Err(Problem::NotImage), 0),
                (_, _, Some(_)) => (Err(Problem::Binary), 0),
                (_, Some((_, t)), None) => of_texts(r, t.clone()),
                (_, None, None) => (Err(Problem::Missing), 0),
            };
            RowRead {
                name: r.name.clone(),
                from: r.from.clone(),
                value,
                cut,
            }
        })
        .collect();
    Read { rows }.fit()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(name: &str, from: &str, kind: AttrType) -> AttrRow {
        AttrRow {
            name: name.into(),
            from: from.into(),
            kind,
            field: None,
            transform: None,
        }
    }

    fn mapping(rows: Vec<AttrRow>) -> AttrMapping {
        AttrMapping {
            rows,
            from: AttrSource::IdToken,
            picture_hosts: vec![],
        }
    }

    #[test]
    fn names_and_rows_are_checked() {
        let ok = mapping(vec![row("department", "department", AttrType::Text)]);
        assert!(check(MethodKind::Oidc, &ok).is_ok());
        for bad in ["Department", "1x", "a-b", "", &"x".repeat(33)] {
            let m = mapping(vec![row(bad, "department", AttrType::Text)]);
            assert!(check(MethodKind::Oidc, &m).is_err(), "{bad:?}");
        }
        let twice = mapping(vec![
            row("a", "x", AttrType::Text),
            row("a", "y", AttrType::Text),
        ]);
        assert!(check(MethodKind::Oidc, &twice).is_err());
        let many = mapping(
            (0..33)
                .map(|i| row(&format!("a{i}"), "x", AttrType::Text))
                .collect(),
        );
        assert!(check(MethodKind::Oidc, &many).is_err());
        let two_images = mapping(vec![
            row("a", "x", AttrType::Image),
            row("b", "y", AttrType::Image),
        ]);
        assert!(check(MethodKind::Oidc, &two_images).is_err());
        let mut t = row("a", "x", AttrType::Bool);
        t.transform = Some(AttrTransform::Rdn);
        assert!(check(MethodKind::Oidc, &mapping(vec![t])).is_err());
    }

    #[test]
    fn protocol_claims_are_refused_in_any_case() {
        for c in ProtocolClaim::NAMES {
            for name in [c.to_string(), c.to_ascii_uppercase()] {
                let m = mapping(vec![row("a", &name, AttrType::Text)]);
                assert!(check(MethodKind::Oidc, &m).is_err(), "{name}");
            }
        }
        // a dot is part of a claim name, not a path
        let m = mapping(vec![row("a", "ext.department", AttrType::Text)]);
        assert!(check(MethodKind::Oidc, &m).is_ok());
    }

    #[test]
    fn ldap_secrets_and_forms_are_refused() {
        for s in SecretAttr::NAMES {
            for name in [
                s.to_string(),
                s.to_ascii_uppercase(),
                format!("{s};lang-en"),
            ] {
                let m = mapping(vec![row("a", &name, AttrType::Text)]);
                assert!(check(MethodKind::Ldap, &m).is_err(), "{name}");
            }
        }
        for bad in [
            "*",
            "+",
            "1.1",
            "2.5.4.3",
            "cn;binary",
            "jpegPhoto;binary",
            "cn;x-opt",
            "a b",
        ] {
            let m = mapping(vec![row("a", bad, AttrType::Text)]);
            assert!(check(MethodKind::Ldap, &m).is_err(), "{bad}");
        }
        for good in [
            "displayName",
            "cn;lang-uk",
            "extensionAttribute1",
            "ms-DS-x",
        ] {
            let m = mapping(vec![row("a", good, AttrType::Text)]);
            assert!(check(MethodKind::Ldap, &m).is_ok(), "{good}");
        }
        let mut f = row("a", "address", AttrType::Text);
        f.field = Some("country".into());
        assert!(check(MethodKind::Ldap, &mapping(vec![f.clone()])).is_err());
        assert!(check(MethodKind::Oidc, &mapping(vec![f])).is_ok());
        let mut m = mapping(vec![row("a", "mail", AttrType::Text)]);
        m.from = AttrSource::UserInfo;
        assert!(check(MethodKind::Ldap, &m).is_err());
        m.from = AttrSource::IdToken;
        m.picture_hosts = vec!["x.example".into()];
        assert!(check(MethodKind::Ldap, &m).is_err());
    }

    #[test]
    fn types_must_agree_across_methods() {
        let a = mapping(vec![row("dept", "department", AttrType::Text)]);
        let b = mapping(vec![row("dept", "departmentNumber", AttrType::Number)]);
        assert!(type_clash(&a, [&b].into_iter()).is_some());
        let c = mapping(vec![row("dept", "departmentNumber", AttrType::Text)]);
        assert!(type_clash(&a, [&c].into_iter()).is_none());
    }

    #[test]
    fn claims_convert_by_type() {
        let mut country = row("country", "address", AttrType::Text);
        country.field = Some("country".into());
        let m = mapping(vec![
            row("display_name", "name", AttrType::Text),
            row("email_ok", "email_verified", AttrType::Bool),
            row("floor", "floor", AttrType::Number),
            row("ratio", "ratio", AttrType::Number),
            row("teams", "teams", AttrType::List),
            row("one", "one", AttrType::List),
            row("employee_id", "employee_id", AttrType::Text),
            country,
            row("gone", "gone", AttrType::Text),
            row("long", "long", AttrType::Text),
            row("bidi", "bidi", AttrType::Text),
            row("obj", "address", AttrType::Text),
            row("flag", "flag_text", AttrType::Bool),
        ]);
        let teams: Vec<String> = (0..40).map(|i| format!("t{i}")).collect();
        let claims = serde_json::json!({
            "name": "Olena K", "email_verified": true, "floor": 3, "ratio": 0.5,
            "teams": teams, "one": "solo", "employee_id": "007",
            "address": {"country": "UA"}, "long": "x".repeat(257),
            "bidi": "a\u{202E}b", "flag_text": "TRUE",
        });
        let serde_json::Value::Object(c) = claims else {
            panic!()
        };
        let (r, ask) = read_claims(&m, &c);
        assert!(ask.is_none());
        let v = |n: &str| r.rows.iter().find(|x| x.name == n).unwrap().clone();
        assert_eq!(
            v("display_name").value,
            Ok(AttrValue::Text("Olena K".into()))
        );
        assert_eq!(v("email_ok").value, Ok(AttrValue::Bool(true)));
        assert_eq!(v("floor").value, Ok(AttrValue::Int(3)));
        assert_eq!(v("ratio").value, Ok(AttrValue::Float(0.5)));
        let teams = v("teams");
        assert_eq!(teams.cut, 8);
        assert!(matches!(teams.value, Ok(AttrValue::List(ref l)) if l.len() == 32));
        assert_eq!(v("one").value, Ok(AttrValue::List(vec!["solo".into()])));
        assert_eq!(v("employee_id").value, Ok(AttrValue::Text("007".into())));
        assert_eq!(v("country").value, Ok(AttrValue::Text("UA".into())));
        assert_eq!(v("gone").value, Err(Problem::Missing));
        assert_eq!(v("long").value, Err(Problem::TooLong));
        assert_eq!(v("bidi").value, Err(Problem::ControlChars));
        assert_eq!(v("obj").value, Err(Problem::WrongType));
        assert_eq!(v("flag").value, Ok(AttrValue::Bool(true)));
    }

    #[test]
    fn a_person_over_budget_loses_the_last_rows() {
        let m = mapping(
            (0..30)
                .map(|i| row(&format!("a{i}"), &format!("c{i}"), AttrType::Text))
                .collect(),
        );
        let c: serde_json::Map<String, Json> = (0..30)
            .map(|i| (format!("c{i}"), Json::from("y".repeat(250))))
            .collect();
        let (r, _) = read_claims(&m, &c);
        let r = r.with_picture(None);
        assert!(r.size() <= MAX_PERSON + 300);
        let kept = r.rows.iter().filter(|x| x.value.is_ok()).count();
        assert!(kept > 10 && kept < 30, "{kept}");
        assert!(r.rows[0].value.is_ok());
        assert_eq!(r.rows[29].value, Err(Problem::OverBudget));
    }

    #[test]
    fn directory_values_convert_by_type() {
        let mut manager = row("manager", "manager", AttrType::Text);
        manager.transform = Some(AttrTransform::Rdn);
        let m = mapping(vec![
            row("display_name", "displayName", AttrType::Text),
            manager,
            row("photo_as_text", "jpegPhoto", AttrType::Text),
            row("photo", "thumbnailPhoto", AttrType::Image),
            row("members", "member", AttrType::List),
            row("ok", "isOk", AttrType::Bool),
        ]);
        let jpeg = [&[0xFF, 0xD8, 0xFF, 0xE0][..], &[0u8; 100]].concat();
        let a = LdapAttrs {
            texts: vec![
                ("displayname".into(), vec!["Olena K".into()]),
                (
                    "manager".into(),
                    vec!["CN=Boss Man,OU=People,DC=corp".into()],
                ),
                ("member;range=0-1499".into(), vec!["a".into(), "b".into()]),
                ("isOk".into(), vec!["TRUE".into()]),
            ],
            bins: vec![
                ("jpegPhoto".into(), vec![jpeg.clone()]),
                ("thumbnailPhoto".into(), vec![jpeg.clone()]),
            ],
        };
        let r = read_ldap(&m, &a);
        let v = |n: &str| r.rows.iter().find(|x| x.name == n).unwrap().value.clone();
        assert_eq!(v("display_name"), Ok(AttrValue::Text("Olena K".into())));
        assert_eq!(v("manager"), Ok(AttrValue::Text("Boss Man".into())));
        assert_eq!(v("photo_as_text"), Err(Problem::Binary));
        assert_eq!(
            v("photo"),
            Ok(AttrValue::Image {
                kind: ImageType::Jpeg,
                data: jpeg
            })
        );
        assert_eq!(
            v("members"),
            Ok(AttrValue::List(vec!["a".into(), "b".into()]))
        );
        assert_eq!(v("ok"), Ok(AttrValue::Bool(true)));
    }

    #[test]
    fn images_are_checked_by_their_bytes() {
        assert_eq!(image_of(b"GIF89a....".to_vec()), Err(Problem::NotImage));
        let png = [&b"\x89PNG\r\n\x1a\n"[..], &[0u8; 10]].concat();
        assert!(matches!(
            image_of(png),
            Ok(AttrValue::Image {
                kind: ImageType::Png,
                ..
            })
        ));
        let webp = [&b"RIFF\0\0\0\0WEBP"[..], &[0u8; 10]].concat();
        assert!(matches!(
            image_of(webp),
            Ok(AttrValue::Image {
                kind: ImageType::Webp,
                ..
            })
        ));
        let big = [&[0xFF, 0xD8, 0xFF][..], &vec![0u8; MAX_IMAGE]].concat();
        assert_eq!(image_of(big), Err(Problem::TooLarge));
        let v = image_of([0xFF, 0xD8, 0xFF, 1].to_vec()).unwrap().to_value();
        assert_eq!(v, Value::from("data:image/jpeg;base64,/9j/AQ=="));
    }

    #[test]
    fn pictures_only_from_listed_https_hosts() {
        let hosts = vec!["lh3.googleusercontent.com".into(), "img.corp:8443".into()];
        assert!(picture_allowed(
            "https://lh3.googleusercontent.com/a/x",
            &hosts
        ));
        assert!(picture_allowed(
            "https://LH3.googleusercontent.com/a/x",
            &hosts
        ));
        assert!(picture_allowed("https://img.corp:8443/p.png", &hosts));
        assert!(!picture_allowed(
            "http://lh3.googleusercontent.com/a/x",
            &hosts
        ));
        assert!(!picture_allowed("https://img.corp/p.png", &hosts));
        assert!(!picture_allowed(
            "https://evil.lh3.googleusercontent.com/x",
            &hosts
        ));
        assert!(!picture_allowed("https://127.0.0.1/x", &hosts));
        assert!(!picture_allowed("https://lh3.googleusercontent.com/x", &[]));
        let mut m = mapping(vec![row("photo", "picture", AttrType::Image)]);
        m.picture_hosts = vec!["Bad Host".into()];
        assert!(check(MethodKind::Oidc, &m).is_err());
    }

    #[test]
    fn a_value_is_not_in_a_debug_print() {
        let v = AttrValue::Text("secret-ish phone".into());
        assert!(!format!("{v:?}").contains("phone"));
        let a = LdapAttrs {
            texts: vec![("x".into(), vec!["phone".into()])],
            bins: vec![],
        };
        assert!(!format!("{a:?}").contains("phone"));
    }
}
