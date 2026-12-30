//! The OAuth 2.1 authorization server of the remote MCP endpoint (ADR 0041 stage B).
//!
//! Claude (web, Desktop, mobile) adds a connector by URL. It finds this server through
//! `/.well-known/oauth-protected-resource` (RFC 9728) and
//! `/.well-known/oauth-authorization-server` (RFC 8414), registers itself (RFC 7591), sends
//! the person to `/oauth/authorize` (PKCE S256 only), and trades the code at `/oauth/token`.
//!
//! * **Clients** are stateless: the `client_id` is a sealed token of the registered redirect
//!   URIs and name. Only redirect URIs on the allowlist (`McpConfig::redirect_uris`) register.
//! * **Login** is the gateway's own: the same users, argon2id, failure limits and audit.
//!   The person also chooses there whether Claude may change anything, and whether it may make
//!   config-level changes.
//! * **Codes** live in memory, 60 s, single use, bound to the client, the redirect URI and the
//!   PKCE challenge.
//! * **Access tokens** (≤ 1 h) and **refresh tokens** are sealed, carry the user's generation
//!   and are checked against the user store on every use: a password change, a disabled user
//!   or a removed one ends them. They are valid only on `/mcp`, never as a gateway session.
//!
//! OAuth and MCP are JSON by their own standards; this is the edge, the WYRM wire stays CBOR.

use crate::client::ClientAddr;
use crate::http::AppState;
use crate::pages::{self, esc};
use crate::session::Sealer;
use crate::LoginError;
use axum::extract::{Query, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE, LOCATION};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Form, Router};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;
use wyrm_core::clock::now_s;
use wyrm_core::decode::{self, DecodeError, Record};
use wyrm_core::weburl::{HttpUrl, SchemeCase};
use wyrm_core::Value;
use zeroize::Zeroizing;

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        // OAuth 2.1 of the remote MCP endpoint (ADR 0041); 404 while it is off
        .route(
            "/.well-known/oauth-protected-resource",
            get(crate::oauth::protected_resource),
        )
        .route(
            "/.well-known/oauth-protected-resource/mcp",
            get(crate::oauth::protected_resource),
        )
        .route(
            "/.well-known/oauth-authorization-server",
            get(crate::oauth::authorization_server),
        )
        .route("/oauth/register", post(crate::oauth::register))
        .route(
            "/oauth/authorize",
            get(crate::oauth::authorize_page).post(crate::oauth::authorize_submit),
        )
        .route("/oauth/token", post(crate::oauth::token))
        .route("/oauth/sso/{id}", post(crate::oauth::sso_begin))
}

/// The redirect URIs of Claude's connectors.
pub const CLAUDE_REDIRECTS: [&str; 2] = [
    "https://claude.ai/api/mcp/auth_callback",
    "https://claude.com/api/mcp/auth_callback",
];
/// An allowlist entry that admits loopback redirects on any port (RFC 8252 §7.3): MCP clients
/// on the person's own computer (Claude Code).
pub const LOOPBACK: &str = "loopback";
/// The one scope.
pub const SCOPE: &str = "wyrm";

const KIND_CLIENT: u8 = 0x21;
const KIND_ACCESS: u8 = 0x22;
const KIND_REFRESH: u8 = 0x23;
const CODE_TTL_S: u64 = 60;
/// Codes waiting to be traded.
const CODES_MAX: usize = 1024;
const ACCESS_TTL_MAX: Duration = Duration::from_secs(3600);
const URI_MAX: usize = 512;
const REDIRECTS_MAX: usize = 8;

#[derive(Debug, Clone)]
pub struct McpConfig {
    /// The gateway as Claude reaches it, `https://broker.example[:port]` (no path): the
    /// issuer; the protected resource is `<public_url>/mcp`. `http://` only on loopback.
    pub public_url: String,
    /// Redirect URIs a client may register: exact URIs, and [`LOOPBACK`].
    pub redirect_uris: Vec<String>,
    /// Access token lifetime, at most 1 h.
    pub access_ttl: Duration,
    /// Refresh token lifetime.
    pub refresh_ttl: Duration,
}

impl McpConfig {
    /// Claude's callbacks and loopback, 1 h access, 30 days refresh.
    pub fn new(public_url: impl Into<String>) -> Self {
        let mut redirect_uris: Vec<String> =
            CLAUDE_REDIRECTS.iter().map(|s| s.to_string()).collect();
        redirect_uris.push(LOOPBACK.into());
        Self {
            public_url: public_url.into(),
            redirect_uris,
            access_ttl: ACCESS_TTL_MAX,
            refresh_ttl: Duration::from_secs(30 * 24 * 3600),
        }
    }
}

/// An `http(s)://` URL (the scheme as written) without a fragment, read by
/// [`wyrm_core::weburl`]; `"`, `<` and `>` are refused too (a URL goes into a page).
fn split_url(u: &str) -> Option<HttpUrl> {
    if u.len() > URI_MAX || u.contains(['"', '<', '>']) {
        return None;
    }
    HttpUrl::parse(u, SchemeCase::Lower)
        .ok()
        .filter(|h| h.url.fragment.is_none())
}

/// What the person allowed on the consent page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Consent {
    pub write: bool,
    pub config: bool,
}

/// A verified access token.
#[derive(Debug, Clone)]
pub struct Access {
    pub sub: String,
    pub gen: u64,
    pub exp: u64,
    pub iat: u64,
    pub jti: [u8; 16],
    pub consent: Consent,
    /// The client's name as it registered.
    pub client: String,
}

/// Who a token is for, and what was allowed.
#[derive(Clone, Copy)]
struct Granted<'a> {
    sub: &'a str,
    gen: u64,
    consent: Consent,
    client: &'a str,
    client_id: &'a str,
}

struct Code {
    client_id: String,
    redirect_uri: String,
    challenge: String,
    sub: String,
    gen: u64,
    consent: Consent,
    client: String,
    exp: u64,
}

pub(crate) struct OAuth {
    cfg: McpConfig,
    issuer: String,
    sealer: Sealer,
    codes: Mutex<HashMap<String, Code>>,
}

/// `n` random bytes in base64url; `None` without randomness (a failing OS RNG would give
/// guessable codes: the caller refuses instead).
fn random_b64(n: usize) -> Option<String> {
    let mut b = vec![0u8; n];
    crate::rng::fill(&mut b).ok()?;
    Some(URL_SAFE_NO_PAD.encode(b))
}

fn map<const N: usize>(kv: [(&str, Value); N]) -> Value {
    Value::Map(kv.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}

/// A registered client as its sealed id holds it.
struct Client {
    redirect_uris: Vec<String>,
    name: String,
}

/// The value of a client id whose MAC held: `{u: [redirect URI…], n: name}`.
fn parse_client(v: Value) -> Option<Client> {
    let mut r = Record::new(v).ok()?;
    Some(Client {
        // an entry that is no text is left out, as it never matches a request's URI
        redirect_uris: r
            .req_list("u", |path, u| Ok(decode::item(&path, u).ok()))
            .ok()?
            .into_iter()
            .flatten()
            .collect(),
        name: r.opt("n").ok().flatten().unwrap_or_default(),
    })
}

/// The value of an access or refresh token whose MAC held, and the client a
/// refresh token is bound to (`k`, empty in an access token). The expiry is
/// the caller's check.
fn parse_token(v: Value) -> Option<(Access, String)> {
    read_token(Record::new(v).ok()?).ok()
}

fn read_token(mut r: Record) -> Result<(Access, String), DecodeError> {
    // a permission is there only as `true`
    let mut allowed = |name: &str| matches!(r.opt::<bool>(name), Ok(Some(true)));
    let consent = Consent {
        write: allowed("w"),
        config: allowed("c"),
    };
    Ok((
        Access {
            sub: r.req("s")?,
            gen: r.req("g")?,
            exp: r.req("e")?,
            iat: r.req("i")?,
            jti: r.req_with("j", decode::byte_array)?,
            consent,
            client: r.opt("n").ok().flatten().unwrap_or_default(),
        },
        r.opt("k").ok().flatten().unwrap_or_default(),
    ))
}

/// Why a `gateway.mcp` section is refused at start.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum McpConfigError {
    #[error("mcp.public_url {0:?}: https://host[:port]")]
    PublicUrl(String),
    #[error("mcp.public_url {0:?}: no path")]
    PublicUrlPath(String),
    #[error("mcp.public_url {0:?}: https (plain http only on loopback)")]
    PublicUrlPlain(String),
    #[error("mcp.redirect_uris: empty")]
    NoRedirects,
    #[error("mcp.redirect_uris {0:?}: https URL or \"loopback\"")]
    Redirect(String),
    #[error("mcp.access_ttl: 1 s … 1 h")]
    AccessTtl,
    #[error("mcp.refresh_ttl: at least the access lifetime")]
    RefreshTtl,
}

wyrm_core::name_enum! {
    /// The grants of the token endpoint (RFC 6749 §4.1.3, §6).
    enum GrantType as "grant type" without codec {
        AuthorizationCode => "authorization_code",
        RefreshToken => "refresh_token",
    }
}

impl OAuth {
    pub(crate) fn new(cfg: McpConfig, state_key: &[u8]) -> Result<Self, McpConfigError> {
        let issuer = cfg.public_url.trim_end_matches('/').to_owned();
        let Some(u) = split_url(&issuer) else {
            return Err(McpConfigError::PublicUrl(issuer));
        };
        if !u.url.path.is_empty() || u.url.query.is_some() {
            return Err(McpConfigError::PublicUrlPath(issuer));
        }
        if !u.tls && !u.host().is_local() {
            return Err(McpConfigError::PublicUrlPlain(issuer));
        }
        if cfg.redirect_uris.is_empty() {
            return Err(McpConfigError::NoRedirects);
        }
        for r in &cfg.redirect_uris {
            if r == LOOPBACK {
                continue;
            }
            match split_url(r) {
                Some(u) if u.tls => {}
                Some(u) if u.host().is_local() => {}
                _ => return Err(McpConfigError::Redirect(r.clone())),
            }
        }
        if cfg.access_ttl.is_zero() || cfg.access_ttl > ACCESS_TTL_MAX {
            return Err(McpConfigError::AccessTtl);
        }
        if cfg.refresh_ttl < cfg.access_ttl {
            return Err(McpConfigError::RefreshTtl);
        }
        Ok(Self {
            cfg,
            issuer,
            sealer: Sealer::derive(state_key, "wyrm-gateway/oauth/v1"),
            codes: Mutex::new(HashMap::new()),
        })
    }

    pub(crate) fn issuer(&self) -> &str {
        &self.issuer
    }

    pub(crate) fn resource(&self) -> String {
        format!("{}/mcp", self.issuer)
    }

    /// `host` and `host:port` of the public URL, for the MCP endpoint's `Host` check.
    pub(crate) fn hosts(&self) -> Vec<String> {
        // checked at start; a broken one gives no host, so every Host check fails
        let Some(u) = split_url(&self.issuer) else {
            return Vec::new();
        };
        let (auth, host) = (u.url.authority.clone(), u.url.host_as_written.clone());
        let mut v = vec![auth.clone()];
        if host != auth {
            v.push(host);
        }
        v
    }

    pub(crate) fn resource_metadata_url(&self) -> String {
        format!("{}/.well-known/oauth-protected-resource", self.issuer)
    }

    fn redirect_allowed(&self, uri: &str) -> bool {
        if self.cfg.redirect_uris.iter().any(|r| r == uri) {
            return true;
        }
        self.cfg.redirect_uris.iter().any(|r| r == LOOPBACK)
            && split_url(uri).is_some_and(|u| !u.tls && u.host().is_local() && u.url.port.is_some())
    }

    fn client(&self, client_id: &str) -> Option<(Vec<String>, String)> {
        let c = parse_client(self.sealer.open(KIND_CLIENT, client_id)?)?;
        Some((c.redirect_uris, c.name))
    }

    /// Check an authorization request; `Err` = show an error page, never redirect.
    fn check_request(&self, q: &AuthorizeQuery) -> Result<String, String> {
        let (uris, name) = self
            .client(&q.client_id)
            .ok_or("unknown client: add the connector again")?;
        if !uris.contains(&q.redirect_uri) || !self.redirect_allowed(&q.redirect_uri) {
            return Err("this redirect address is not registered for the client".into());
        }
        if q.response_type != "code" {
            return Err("response_type must be code".into());
        }
        if q.code_challenge_method.as_deref() != Some("S256")
            || !(43..=128).contains(&q.code_challenge.len())
        {
            return Err("PKCE with S256 is required".into());
        }
        if let Some(r) = q.resource.as_deref().filter(|r| !r.is_empty()) {
            if r.trim_end_matches('/') != self.resource() {
                return Err(format!("this server is the resource {}", self.resource()));
            }
        }
        Ok(name)
    }

    /// A new single-use code for `c`, or why there is none.
    fn new_code(&self, c: Code) -> Result<String, &'static str> {
        let mut m = self.codes.lock().unwrap_or_else(|p| p.into_inner());
        let now = now_s();
        m.retain(|_, c| c.exp > now);
        if m.len() >= CODES_MAX {
            return Err("too many sign-ins in progress: try again in a minute");
        }
        let code = random_b64(32).ok_or("no randomness on the gateway host: try again")?;
        m.insert(code.clone(), c);
        Ok(code)
    }

    fn take_code(&self, code: &str) -> Option<Code> {
        let mut m = self.codes.lock().unwrap_or_else(|p| p.into_inner());
        m.remove(code).filter(|c| c.exp > now_s())
    }

    /// A sealed token and its expiry; `None` without randomness for its id (a failing OS
    /// RNG would repeat token ids: the caller refuses).
    fn mint(&self, kind: u8, g: &Granted<'_>, ttl: Duration) -> Option<(String, u64)> {
        let Granted {
            sub,
            gen,
            consent,
            client,
            client_id,
        } = *g;
        let iat = now_s();
        let exp = iat + ttl.as_secs().max(1);
        let mut jti = [0u8; 16];
        crate::rng::fill(&mut jti).ok()?;
        let v = map([
            ("s", Value::from(sub)),
            ("g", Value::UInt(gen)),
            ("e", Value::UInt(exp)),
            ("i", Value::UInt(iat)),
            ("j", Value::Bytes(jti.to_vec())),
            ("w", Value::Bool(consent.write)),
            ("c", Value::Bool(consent.config)),
            ("n", Value::from(client)),
            // a refresh token is bound to its client
            (
                "k",
                Value::from(if kind == KIND_REFRESH { client_id } else { "" }),
            ),
        ]);
        Some((self.sealer.seal(kind, &v), exp))
    }

    fn open_token(&self, kind: u8, token: &str) -> Option<(Access, String)> {
        let (access, bound) = parse_token(self.sealer.open(kind, token)?)?;
        (now_s() < access.exp).then_some((access, bound))
    }

    /// A verified access token (MAC, expiry); the user is checked by the caller.
    pub(crate) fn access(&self, token: &str) -> Option<Access> {
        self.open_token(KIND_ACCESS, token).map(|(a, _)| a)
    }
}

// ---------- discovery ----------

fn json(status: StatusCode, v: serde_json::Value) -> Response {
    let mut r = (status, v.to_string()).into_response();
    let h = r.headers_mut();
    h.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    h.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

fn oauth_error(status: StatusCode, error: &str, description: &str) -> Response {
    json(
        status,
        serde_json::json!({ "error": error, "error_description": description }),
    )
}

fn not_enabled() -> Response {
    oauth_error(
        StatusCode::NOT_FOUND,
        "not_found",
        "the MCP endpoint is off",
    )
}

pub(crate) async fn protected_resource(State(st): State<AppState>) -> Response {
    let Some(o) = st.gw.oauth.as_ref() else {
        return not_enabled();
    };
    json(
        StatusCode::OK,
        serde_json::json!({
            "resource": o.resource(),
            "authorization_servers": [o.issuer()],
            "bearer_methods_supported": ["header"],
            "scopes_supported": [SCOPE],
            "resource_name": format!("WYRM {}", st.gw.site()),
        }),
    )
}

pub(crate) async fn authorization_server(State(st): State<AppState>) -> Response {
    let Some(o) = st.gw.oauth.as_ref() else {
        return not_enabled();
    };
    let i = o.issuer();
    json(
        StatusCode::OK,
        serde_json::json!({
            "issuer": i,
            "authorization_endpoint": format!("{i}/oauth/authorize"),
            "token_endpoint": format!("{i}/oauth/token"),
            "registration_endpoint": format!("{i}/oauth/register"),
            "response_types_supported": ["code"],
            "grant_types_supported": GrantType::NAMES,
            "code_challenge_methods_supported": ["S256"],
            "token_endpoint_auth_methods_supported": ["none"],
            "scopes_supported": [SCOPE],
            "authorization_response_iss_parameter_supported": true,
        }),
    )
}

// ---------- registration (RFC 7591) ----------

/// A JSON value that is text or anything else: the registration tells a list
/// whose entries are no text (`text URIs`) from no list, and takes a name that
/// is no text as no name.
#[derive(Default)]
struct Text(Option<String>);

impl<'de> Deserialize<'de> for Text {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum TextOr {
            Text(String),
            Other(serde::de::IgnoredAny),
        }
        Ok(Text(match TextOr::deserialize(d)? {
            TextOr::Text(s) => Some(s),
            TextOr::Other(_) => None,
        }))
    }
}

/// What a client registration (RFC 7591 §2) names, as far as this server reads it; other
/// metadata is left.
#[derive(Deserialize, Default)]
struct Registration {
    /// `None`: absent, or no list.
    #[serde(default, deserialize_with = "list_or_none")]
    redirect_uris: Option<Vec<Text>>,
    #[serde(default)]
    client_name: Text,
}

/// A JSON list, or `None` for any other value.
fn list_or_none<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Vec<Text>>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum ListOr {
        List(Vec<Text>),
        Other(serde::de::IgnoredAny),
    }
    Ok(match ListOr::deserialize(d)? {
        ListOr::List(v) => Some(v),
        ListOr::Other(_) => None,
    })
}

pub(crate) async fn register(State(st): State<AppState>, body: axum::body::Bytes) -> Response {
    let Some(o) = st.gw.oauth.as_ref() else {
        return not_enabled();
    };
    let Ok(req) = serde_json::from_slice::<serde_json::Value>(&body) else {
        return oauth_error(
            StatusCode::BAD_REQUEST,
            "invalid_client_metadata",
            "a JSON object",
        );
    };
    // JSON that is no object names no redirect URI: the same refusal
    let req = Registration::deserialize(req).unwrap_or_default();
    let uris: Vec<String> = match req.redirect_uris {
        Some(a) if !a.is_empty() && a.len() <= REDIRECTS_MAX => {
            match a.into_iter().map(|u| u.0).collect::<Option<Vec<_>>>() {
                Some(v) => v,
                None => {
                    return oauth_error(
                        StatusCode::BAD_REQUEST,
                        "invalid_redirect_uri",
                        "text URIs",
                    )
                }
            }
        }
        _ => {
            return oauth_error(
                StatusCode::BAD_REQUEST,
                "invalid_redirect_uri",
                "redirect_uris: 1 to 8 URIs",
            )
        }
    };
    if let Some(bad) = uris.iter().find(|u| !o.redirect_allowed(u)) {
        return oauth_error(
            StatusCode::BAD_REQUEST,
            "invalid_redirect_uri",
            &format!("{bad}: not on this gateway's allowlist (gateway.mcp.redirect_uris)"),
        );
    }
    let name: String = req
        .client_name
        .0
        .as_deref()
        .unwrap_or("MCP client")
        .chars()
        .filter(|c| !c.is_control())
        .take(64)
        .collect();
    let now = now_s();
    let client_id = o.sealer.seal(
        KIND_CLIENT,
        &map([
            (
                "u",
                Value::Array(uris.iter().map(|u| Value::from(u.as_str())).collect()),
            ),
            ("n", Value::from(name.as_str())),
            ("i", Value::UInt(now)),
        ]),
    );
    json(
        StatusCode::CREATED,
        serde_json::json!({
            "client_id": client_id,
            "client_id_issued_at": now,
            "client_name": name,
            "redirect_uris": uris,
            "token_endpoint_auth_method": "none",
            "grant_types": GrantType::NAMES,
            "response_types": ["code"],
            "scope": SCOPE,
        }),
    )
}

// ---------- authorization ----------

#[derive(Deserialize, serde::Serialize, Clone, Default)]
pub(crate) struct AuthorizeQuery {
    #[serde(default)]
    response_type: String,
    #[serde(default)]
    client_id: String,
    #[serde(default)]
    redirect_uri: String,
    #[serde(default)]
    code_challenge: String,
    code_challenge_method: Option<String>,
    state: Option<String>,
    scope: Option<String>,
    resource: Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct AuthorizeForm {
    #[serde(flatten)]
    q: AuthorizeQuery,
    #[serde(default)]
    user: String,
    #[serde(default)]
    password: String,
    /// After a company sign-in in the browser (ADR 0060 §5): the attempt and its one-time
    /// code stand for user and password.
    sso_attempt: Option<String>,
    sso_code: Option<String>,
    /// Checkboxes: present = on.
    write: Option<String>,
    config: Option<String>,
    /// The button; none (or `deny`) denies. Any other text refuses the form.
    #[serde(default)]
    decision: Option<Decision>,
}

wyrm_core::name_enum! {
    /// The consent page's two buttons (`name="decision"`).
    pub(crate) enum Decision as "consent decision" {
        Allow => "allow",
        Deny => "deny",
    }
}

fn error_page(msg: &str) -> Response {
    pages::page(
        StatusCode::BAD_REQUEST,
        "Cannot connect",
        &format!(
            "<h1>Cannot connect</h1><p class=\"error\" role=\"alert\">{}</p>",
            esc(msg)
        ),
    )
}

fn hidden_fields(q: &AuthorizeQuery) -> String {
    [
        ("response_type", q.response_type.as_str()),
        ("client_id", q.client_id.as_str()),
        ("redirect_uri", q.redirect_uri.as_str()),
        ("code_challenge", q.code_challenge.as_str()),
        (
            "code_challenge_method",
            q.code_challenge_method.as_deref().unwrap_or(""),
        ),
        ("state", q.state.as_deref().unwrap_or("")),
        ("scope", q.scope.as_deref().unwrap_or("")),
        ("resource", q.resource.as_deref().unwrap_or("")),
    ]
    .iter()
    .map(|(k, v)| format!("<input type=\"hidden\" name=\"{k}\" value=\"{}\">", esc(v)))
    .collect::<String>()
}

/// What the client may do: reading always, the rest by the person's choice. Config-level
/// changes count only with changes allowed (`authorize_submit`).
fn consent_boxes(client: &str) -> String {
    format!(
        "<h2>What {client} may do</h2><div class=\"may\">\
<div><svg viewBox=\"0 0 18 18\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" \
aria-hidden=\"true\"><path d=\"M3.5 9.5l3.5 3.5 7.5-8\"/></svg><b>Read</b>\
<small>The tree, values and history your role shows.</small></div>\
<label for=\"w\"><input id=\"w\" type=\"checkbox\" name=\"write\" value=\"on\" checked>\
<b>Allow changes</b><small>Write values and run actions, after a dry run you approve in the \
chat.</small></label>\
<label for=\"g\" class=\"needs-write\"><input id=\"g\" type=\"checkbox\" name=\"config\" \
value=\"on\"><b>Allow config-level changes</b><small>Devices, dataflow deploys and the broker's \
own settings. Needs changes allowed.</small></label></div>"
    )
}

/// The company sign-in buttons of the page (ADR 0060 §5): one form per OIDC method, which
/// carries the request to the IdP and back.
fn sso_buttons(st: &AppState, hidden: &str) -> String {
    st.gw
        .sign_in_methods()
        .iter()
        .filter(|m| m.kind() == crate::signin::store::MethodKind::Oidc && !m.off())
        .map(|m| {
            format!(
                "<form class=\"sso\" method=\"post\" action=\"/oauth/sso/{id}\">{hidden}\
<button type=\"submit\">Sign in with {label}</button></form>",
                id = esc(m.id()),
                label = esc(m.label()),
            )
        })
        .collect()
}

/// The title of the consent page and what it asks.
fn connect_head(client: &str, site: &str) -> String {
    format!(
        "<h1>Connect {client} to WYRM {site}</h1><p>{client} asks to work on this broker network \
as you. It can do what your role allows, and no more.</p>",
        client = esc(client),
        site = esc(site),
    )
}

/// The consent page after a company sign-in in the browser: the same choices, the person
/// already known by the attempt's one-time code.
fn consent_form(
    st: &AppState,
    q: &AuthorizeQuery,
    client: &str,
    attempt: &str,
    code: &str,
) -> Response {
    let who = match st.gw.signin.attempts.page_person(attempt) {
        Some(name) => format!("You are signed in as <b>{}</b>.", esc(&name)),
        None => "You are signed in with your company account.".to_owned(),
    };
    pages::page(
        StatusCode::OK,
        &format!("Connect {client}"),
        &format!(
            "{head}<p class=\"small\">{who}</p>\
<form method=\"post\" action=\"/oauth/authorize\">{hidden}\
<input type=\"hidden\" name=\"sso_attempt\" value=\"{attempt}\">\
<input type=\"hidden\" name=\"sso_code\" value=\"{code}\">{boxes}\
<div class=\"actions\">\
<button class=\"main\" type=\"submit\" name=\"decision\" value=\"allow\">Allow</button>\
<button type=\"submit\" name=\"decision\" value=\"deny\">Deny</button></div></form>",
            head = connect_head(client, st.gw.site()),
            hidden = hidden_fields(q),
            boxes = consent_boxes(&esc(client)),
            attempt = esc(attempt),
            code = esc(code),
        ),
    )
}

/// The browser is back from the IdP for the sign-in page (`CallbackEnd::Page`).
pub(crate) async fn after_sso(st: &AppState, attempt: &str, code: &str) -> Response {
    let Some(o) = st.gw.oauth.as_ref() else {
        return not_enabled();
    };
    let q = st
        .gw
        .signin
        .attempts
        .page_query(attempt)
        .and_then(|q| serde_json::from_str::<AuthorizeQuery>(&q).ok());
    let Some(q) = q else {
        return error_page("this sign-in is no longer open: start again from the app");
    };
    match o.check_request(&q) {
        Ok(name) => consent_form(st, &q, &name, attempt, code),
        Err(e) => error_page(&e),
    }
}

/// `POST /oauth/sso/<id>`: a company sign-in button of the page. The authorize request
/// waits in the attempt while the browser is at the IdP.
pub(crate) async fn sso_begin(
    State(st): State<AppState>,
    axum::extract::Path(id): axum::extract::Path<String>,
    from: ClientAddr,
    Form(q): Form<AuthorizeQuery>,
) -> Response {
    let Some(o) = st.gw.oauth.as_ref() else {
        return not_enabled();
    };
    let name = match o.check_request(&q) {
        Ok(n) => n,
        Err(e) => return error_page(&e),
    };
    if !st.gw.challenge_limit.allowed(from) {
        return login_form(&st, &q, &name, Some("too many requests: wait a minute"), "");
    }
    let Ok(query) = serde_json::to_string(&q) else {
        return error_page("the request cannot be kept");
    };
    let purpose = crate::signin::sso::Purpose::OAuth { query };
    match st
        .gw
        .sso_start(&id, purpose, crate::signin::sso::Return::Page, "")
        .await
    {
        Ok((url, _)) => {
            let mut r = StatusCode::SEE_OTHER.into_response();
            if let Ok(v) = HeaderValue::from_str(&url) {
                r.headers_mut().insert(LOCATION, v);
            }
            r.headers_mut()
                .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
            r
        }
        Err(e) => login_form(&st, &q, &name, Some(&login_words(&e)), ""),
    }
}

/// What the page says for a sign-in that did not go through.
fn login_words(e: &LoginError) -> String {
    match e {
        LoginError::Invalid | LoginError::NoMethod => "wrong user or password".into(),
        LoginError::RateLimited => "too many failed logins: wait a minute".into(),
        LoginError::Unavailable => "the gateway cannot sign in now: try again".into(),
        LoginError::LocalNotAllowed => {
            "local accounts are for administrators here: use your company account".into()
        }
        LoginError::DirectoryUnreachable { label, .. } => {
            format!("{label} did not answer: nothing was checked. Try again")
        }
        LoginError::IdpUnreachable { label, .. } => {
            format!("{label} did not answer. Try again")
        }
        LoginError::AccountDisabled => "this account is disabled on this gateway".into(),
        LoginError::NameClash(n) => {
            format!("the name {n} belongs to another account on this gateway: ask an administrator")
        }
        LoginError::SsoCancelled(_) => "the sign-in was not completed".into(),
        LoginError::SsoRefused(_) => "the company sign-in was not accepted".into(),
    }
}

fn login_form(
    st: &AppState,
    q: &AuthorizeQuery,
    client: &str,
    error: Option<&str>,
    user: &str,
) -> Response {
    let hidden = hidden_fields(q);
    let buttons = sso_buttons(st, &hidden);
    let err = error
        .map(|e| format!("<p class=\"error\" role=\"alert\">{}</p>", esc(e)))
        .unwrap_or_default();
    let or = if buttons.is_empty() {
        ""
    } else {
        "<div class=\"or\">or with a password</div>"
    };
    let redirect_host = split_url(&q.redirect_uri)
        .map(|u| u.url.authority)
        .unwrap_or_default();
    let status = if error.is_some() {
        StatusCode::UNAUTHORIZED
    } else {
        StatusCode::OK
    };
    pages::page(
        status,
        &format!("Connect {client}"),
        &format!(
            "{head}<p class=\"small\">Then you go back to <b>{rh}</b>.</p>{err}{buttons}{or}\
<form method=\"post\" action=\"/oauth/authorize\">{hidden}\
<label class=\"field\"><span>User</span><input type=\"text\" name=\"user\" value=\"{user}\" \
autocomplete=\"username\" autocapitalize=\"none\" spellcheck=\"false\" required></label>\
<label class=\"field\"><span>Password</span><input type=\"password\" name=\"password\" \
autocomplete=\"current-password\" required></label>{boxes}<div class=\"actions\">\
<button class=\"main\" type=\"submit\" name=\"decision\" value=\"allow\">Sign in and allow</button>\
<button type=\"submit\" name=\"decision\" value=\"deny\" formnovalidate>Deny</button></div></form>",
            head = connect_head(client, st.gw.site()),
            boxes = consent_boxes(&esc(client)),
            rh = esc(&redirect_host),
            user = esc(user),
        ),
    )
}

fn redirect(o: &OAuth, q: &AuthorizeQuery, params: &[(&str, &str)]) -> Response {
    let mut url = q.redirect_uri.clone();
    url.push(if url.contains('?') { '&' } else { '?' });
    let mut all: Vec<(&str, &str)> = params.to_vec();
    if let Some(s) = q.state.as_deref() {
        all.push(("state", s));
    }
    all.push(("iss", o.issuer()));
    url.push_str(
        &all.iter()
            .map(|(k, v)| format!("{k}={}", wyrm_core::weburl::percent_encode(v)))
            .collect::<Vec<_>>()
            .join("&"),
    );
    let mut r = StatusCode::FOUND.into_response();
    if let Ok(v) = HeaderValue::from_str(&url) {
        r.headers_mut().insert(LOCATION, v);
    }
    r.headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

pub(crate) async fn authorize_page(
    State(st): State<AppState>,
    Query(q): Query<AuthorizeQuery>,
) -> Response {
    let Some(o) = st.gw.oauth.as_ref() else {
        return not_enabled();
    };
    match o.check_request(&q) {
        Ok(name) => login_form(&st, &q, &name, None, ""),
        Err(e) => error_page(&e),
    }
}

pub(crate) async fn authorize_submit(
    State(st): State<AppState>,
    from: ClientAddr,
    Form(f): Form<AuthorizeForm>,
) -> Response {
    let Some(o) = st.gw.oauth.as_ref() else {
        return not_enabled();
    };
    let name = match o.check_request(&f.q) {
        Ok(n) => n,
        Err(e) => return error_page(&e),
    };
    if f.decision != Some(Decision::Allow) {
        return redirect(o, &f.q, &[("error", "access_denied")]);
    }
    let user = f.user.trim().to_owned();
    let password = Zeroizing::new(f.password);
    let signed = match (&f.sso_attempt, &f.sso_code) {
        (Some(attempt), Some(code)) if attempt.len() <= 64 && code.len() <= 64 => {
            st.gw.sso_page_take(attempt, code, from)
        }
        _ if user.is_empty() || user.len() > 64 || password.len() > crate::users::MAX_PASSWORD => {
            Err(LoginError::Invalid)
        }
        _ => st.gw.password_sign_in(&user, password, None, from).await,
    };
    let who = match signed {
        // signed in with no role: nothing a connector could be allowed
        Ok(who) if who.no_role() => {
            let words = "this account has no role on this gateway yet: ask for access in Studio";
            return login_form(&st, &f.q, &name, Some(words), &user);
        }
        Ok(who) => who,
        Err(e) => return login_form(&st, &f.q, &name, Some(&login_words(&e)), &user),
    };
    let (user, gen) = (who.name, who.gen);
    let consent = Consent {
        write: f.write.is_some(),
        config: f.write.is_some() && f.config.is_some(),
    };
    let code = match o.new_code(Code {
        client_id: f.q.client_id.clone(),
        redirect_uri: f.q.redirect_uri.clone(),
        challenge: f.q.code_challenge.clone(),
        sub: user.clone(),
        gen,
        consent,
        client: name.clone(),
        exp: now_s() + CODE_TTL_S,
    }) {
        Ok(code) => code,
        Err(why) => return error_page(why),
    };
    st.gw.audit(crate::AuditEvent::McpGranted {
        user: user.clone(),
        client: name.clone(),
        write: consent.write,
        config: consent.config,
    });
    redirect(o, &f.q, &[("code", &code)])
}

// ---------- token ----------

#[derive(Deserialize)]
pub(crate) struct TokenForm {
    #[serde(default)]
    grant_type: String,
    code: Option<String>,
    redirect_uri: Option<String>,
    client_id: Option<String>,
    code_verifier: Option<String>,
    refresh_token: Option<String>,
}

fn s256(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(wyrm_core::hex::sha256(verifier.as_bytes()))
}

/// Constant time on equal lengths.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |x, (p, q)| x | (p ^ q)) == 0
}

pub(crate) async fn token(
    State(st): State<AppState>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    let Some(o) = st.gw.oauth.as_ref() else {
        return not_enabled();
    };
    let form_ok = headers
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("application/x-www-form-urlencoded"));
    let Some(f) = form_ok
        .then(|| serde_urlencoded::from_bytes::<TokenForm>(&body).ok())
        .flatten()
    else {
        return oauth_error(StatusCode::BAD_REQUEST, "invalid_request", "a form body");
    };
    let client_id = f.client_id.clone().unwrap_or_default();
    let (sub, gen, consent, client) = match GrantType::from_name(&f.grant_type) {
        Some(GrantType::AuthorizationCode) => {
            let Some(c) = f.code.as_deref().and_then(|c| o.take_code(c)) else {
                return oauth_error(
                    StatusCode::BAD_REQUEST,
                    "invalid_grant",
                    "unknown or used code",
                );
            };
            let verifier = f.code_verifier.as_deref().unwrap_or("");
            if !same(&c.client_id, &client_id)
                || f.redirect_uri.as_deref() != Some(c.redirect_uri.as_str())
                || !(43..=128).contains(&verifier.len())
                || !same(&s256(verifier), &c.challenge)
            {
                return oauth_error(
                    StatusCode::BAD_REQUEST,
                    "invalid_grant",
                    "code, client, redirect URI or PKCE verifier do not match",
                );
            }
            (c.sub, c.gen, c.consent, c.client)
        }
        Some(GrantType::RefreshToken) => {
            let Some((a, bound)) = f
                .refresh_token
                .as_deref()
                .and_then(|t| o.open_token(KIND_REFRESH, t))
            else {
                return oauth_error(
                    StatusCode::BAD_REQUEST,
                    "invalid_grant",
                    "unknown or expired refresh token",
                );
            };
            if !same(&bound, &client_id) {
                return oauth_error(
                    StatusCode::BAD_REQUEST,
                    "invalid_grant",
                    "another client's token",
                );
            }
            (a.sub, a.gen, a.consent, a.client)
        }
        None => {
            return oauth_error(
                StatusCode::BAD_REQUEST,
                "unsupported_grant_type",
                "authorization_code or refresh_token",
            )
        }
    };
    // the user as now: removed, disabled or a new password ends the grant
    match st.gw.user(&sub) {
        Some(u) if !u.disabled && u.gen == gen => {}
        _ => {
            return oauth_error(
                StatusCode::BAD_REQUEST,
                "invalid_grant",
                "the user's sign-in is no longer valid",
            )
        }
    }
    let g = Granted {
        sub: &sub,
        gen,
        consent,
        client: &client,
        client_id: &client_id,
    };
    let (Some((access, exp)), Some((refresh, _))) = (
        o.mint(KIND_ACCESS, &g, o.cfg.access_ttl),
        o.mint(KIND_REFRESH, &g, o.cfg.refresh_ttl),
    ) else {
        return oauth_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "temporarily_unavailable",
            "no randomness on the gateway host",
        );
    };
    json(
        StatusCode::OK,
        serde_json::json!({
            "access_token": access,
            "token_type": "Bearer",
            "expires_in": exp.saturating_sub(now_s()),
            "refresh_token": refresh,
            "scope": SCOPE,
        }),
    )
}

/// `{access_token…}` claims for tests and the MCP endpoint.
pub(crate) fn session_claims(a: &Access) -> crate::SessionClaims {
    crate::SessionClaims {
        sub: a.sub.clone(),
        roles: Vec::new(),
        exp: a.exp,
        iat: a.iat,
        jti: a.jti,
        gen: a.gen,
        amr: crate::Amr::OAuth,
        auth_at: a.iat,
        dev: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn o() -> OAuth {
        OAuth::new(McpConfig::new("https://broker.example"), b"k").unwrap()
    }

    /// The splitter before review S4, kept to compare.
    /// `scheme://host[:port]` of a URL without query or fragment: `(scheme, authority, path)`.
    fn old_split_url(u: &str) -> Option<(&str, &str, &str)> {
        if u.len() > URI_MAX || u.contains(['#', ' ', '"', '<', '>', '\\']) {
            return None;
        }
        let (scheme, rest) = u.split_once("://")?;
        if !matches!(scheme, "http" | "https") {
            return None;
        }
        let (auth, path) = match rest.find(['/', '?']) {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, ""),
        };
        if auth.is_empty() || auth.contains('@') {
            return None;
        }
        Some((scheme, auth, path))
    }

    fn old_host_of(authority: &str) -> &str {
        if authority.starts_with('[') {
            return authority
                .split_once(']')
                .map(|(h, _)| &h[1..])
                .unwrap_or(authority);
        }
        authority
            .rsplit_once(':')
            .map(|(h, _)| h)
            .unwrap_or(authority)
    }

    /// Review S4: the URLs the OAuth server took read the same (scheme, authority, path
    /// and query, host); what it refused stays refused.
    #[test]
    fn urls_split_as_before() {
        for s in [
            "https://broker.example:8445",
            "https://claude.ai/api/mcp/auth_callback",
            "http://127.0.0.1:33418/callback?x=1",
            "http://localhost:9/cb",
            "http://[::1]:7/cb",
            "https://Broker.Example",
        ] {
            let (scheme, auth, path) = old_split_url(s).unwrap();
            let u = split_url(s).unwrap();
            let q = u
                .url
                .query
                .as_ref()
                .map(|q| format!("?{q}"))
                .unwrap_or_default();
            assert_eq!(
                (
                    if u.tls { "https" } else { "http" },
                    u.url.authority.as_str(),
                    format!("{}{q}", u.url.path)
                ),
                (scheme, auth, path.to_owned()),
                "{s}"
            );
            assert_eq!(
                u.host().text(),
                old_host_of(auth).to_ascii_lowercase(),
                "{s}"
            );
        }
        for s in [
            "ftp://h",
            "https://u@h/cb",
            "https://h/cb#x",
            "https://h/a b",
            "https://h/\"x\"",
            "https://h\\cb",
            "HTTPS://h",
            "https://",
        ] {
            assert!(old_split_url(s).is_none(), "old took {s}");
            assert!(split_url(s).is_none(), "{s}");
        }
        // refused now, taken before: a host that is no host, a bad port
        for s in ["https://[x/cb", "https://h:99999/cb", "https://h:0"] {
            assert!(old_split_url(s).is_some(), "{s}");
            assert!(split_url(s).is_none(), "{s}");
        }
    }

    /// Review T5: the consent button was a `String` compared with `"allow"`. Missing or
    /// `deny` still denies; a value that is neither is refused with the form.
    #[test]
    fn the_decision_is_one_of_two_buttons() {
        let form = |d: &str| {
            serde_urlencoded::from_str::<AuthorizeForm>(&format!("client_id=c&user=u{d}"))
                .map(|f| f.decision)
        };
        assert_eq!(form("&decision=allow").unwrap(), Some(Decision::Allow));
        assert_eq!(form("&decision=deny").unwrap(), Some(Decision::Deny));
        assert_eq!(form("").unwrap(), None);
        for bad in ["&decision=", "&decision=Allow", "&decision=yes"] {
            assert!(form(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn config_is_checked() {
        for bad in [
            "http://broker.example",
            "https://broker.example/x",
            "ftp://x",
            "https://",
        ] {
            assert!(OAuth::new(McpConfig::new(bad), b"k").is_err(), "{bad}");
        }
        assert!(OAuth::new(McpConfig::new("http://127.0.0.1:8445"), b"k").is_ok());
        let mut c = McpConfig::new("https://b.example");
        c.redirect_uris = vec!["http://evil.example/cb".into()];
        assert!(OAuth::new(c, b"k").is_err());
        assert_eq!(o().hosts(), vec!["broker.example".to_owned()]);
        assert_eq!(
            OAuth::new(McpConfig::new("https://b.example:8445"), b"k")
                .unwrap()
                .hosts(),
            vec!["b.example:8445".to_owned(), "b.example".to_owned()]
        );
    }

    #[test]
    fn redirects_on_the_allowlist_only() {
        let o = o();
        assert!(o.redirect_allowed("https://claude.ai/api/mcp/auth_callback"));
        assert!(o.redirect_allowed("http://localhost:33418/callback"));
        assert!(o.redirect_allowed("http://127.0.0.1:5000/cb?x=1"));
        for bad in [
            "https://claude.ai/api/mcp/auth_callback/x",
            "https://evil.example/api/mcp/auth_callback",
            "http://localhost/callback",
            "http://localhost.evil.example:80/cb",
            "http://user@127.0.0.1:1/cb",
            "https://claude.ai/api/mcp/auth_callback#f",
        ] {
            assert!(!o.redirect_allowed(bad), "{bad}");
        }
    }

    #[test]
    fn tokens_do_not_cross() {
        let o = o();
        let c = Consent {
            write: true,
            config: false,
        };
        let (a, _) = o
            .mint(
                KIND_ACCESS,
                &Granted {
                    sub: "olena",
                    gen: 3,
                    consent: c,
                    client: "Claude",
                    client_id: "cid",
                },
                Duration::from_secs(60),
            )
            .unwrap();
        let (r, _) = o
            .mint(
                KIND_REFRESH,
                &Granted {
                    sub: "olena",
                    gen: 3,
                    consent: c,
                    client: "Claude",
                    client_id: "cid",
                },
                Duration::from_secs(60),
            )
            .unwrap();
        let got = o.access(&a).unwrap();
        assert_eq!((got.sub.as_str(), got.gen, got.consent), ("olena", 3, c));
        assert!(o.access(&r).is_none(), "a refresh token is no access token");
        assert_eq!(o.open_token(KIND_REFRESH, &r).unwrap().1, "cid");
        assert!(o.client(&a).is_none());
    }

    #[test]
    fn pkce_and_escaping() {
        // RFC 7636 appendix B
        assert_eq!(
            s256("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
        assert_eq!(
            esc("<a href=\"x\">&'"),
            "&lt;a href=&quot;x&quot;&gt;&amp;&#39;"
        );
        assert_eq!(
            wyrm_core::weburl::percent_encode("a b/c?d"),
            "a%20b%2Fc%3Fd"
        );
    }

    /// The typed registration reads what the hand read of the JSON value read.
    #[test]
    fn a_registration_reads_as_the_json_value_did() {
        for body in [
            r#"{"redirect_uris":["https://a/cb","https://b/cb"],"client_name":"C"}"#,
            r#"{"redirect_uris":["https://a/cb",7]}"#,
            r#"{"redirect_uris":[]}"#,
            r#"{"redirect_uris":"https://a/cb","client_name":5}"#,
            r#"{"redirect_uris":null,"client_name":null}"#,
            r#"{"client_name":["x"],"other":{"a":1}}"#,
            r#"{}"#,
            r#"[1,2]"#,
            r#""text""#,
            r#"3"#,
        ] {
            let v: serde_json::Value = serde_json::from_str(body).unwrap();
            let uris_before = v.get("redirect_uris").and_then(|u| u.as_array()).map(|a| {
                a.iter()
                    .map(|u| u.as_str().map(str::to_owned))
                    .collect::<Vec<_>>()
            });
            let name_before = v
                .get("client_name")
                .and_then(|n| n.as_str())
                .map(str::to_owned);
            let r = Registration::deserialize(v).unwrap_or_default();
            let uris = r
                .redirect_uris
                .map(|a| a.into_iter().map(|u| u.0).collect::<Vec<_>>());
            assert_eq!(
                (uris, r.client_name.0),
                (uris_before, name_before),
                "{body}"
            );
        }
    }
}
