//! The OpenID Connect client (ADR 0060 §2): the gateway is a confidential client of one
//! issuer per method. Authorization code with PKCE S256, `state` and `nonce`; the ID token
//! checked against the issuer's discovered keys (RS256/ES256, [`super::jws`]) with `iss`,
//! `aud`, `exp` and `nonce`. Discovery is read at first use and every 24 h; the keys are
//! read again when a token names a key that is not known.
//!
//! The IdP's tokens never leave the gateway: the code is traded here, the ID token is
//! read here, and the refresh token is sealed into the users store.

use super::decode::{self, Claims, Discovery, TokenAnswer};
use super::jws::{self, Jwks, JwsError};
use super::store::Oidc;
use super::web::{self, Send};
use super::{Step, StepState};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use zeroize::Zeroizing;

/// Discovery is read again after this long.
const DISCOVERY_TTL_S: u64 = 24 * 3600;
/// The keys are read again for an unknown `kid` at most this often.
const KEYS_RETRY_S: u64 = 60;
/// Clock difference accepted between the IdP and the gateway.
const LEEWAY_S: u64 = 60;
const MAX_GROUPS: usize = 1000;

/// An issuer as discovered.
#[derive(Debug, Clone)]
pub(crate) struct Provider {
    pub issuer: String,
    pub authorization_endpoint: String,
    pub token_endpoint: String,
    /// Where the mapped claims of a method that reads UserInfo come from (ADR 0061).
    pub userinfo_endpoint: Option<String>,
    jwks_uri: String,
    /// The IdP takes the client secret only in the form body.
    post_auth: bool,
    pub keys: Jwks,
    pub read_at: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum OidcError {
    /// Discovery, the keys or the token endpoint did not answer: nothing was checked.
    Unreachable(String),
    /// The IdP answered and the sign-in does not stand (a refused code, a bad token).
    Refused(String),
}

impl From<web::Unreachable> for OidcError {
    fn from(e: web::Unreachable) -> Self {
        OidcError::Unreachable(e.to_string())
    }
}

/// The mapped claims of an ID token or a UserInfo answer (ADR 0061): only those a row of
/// the method names. Never printed.
#[derive(Clone, Default, PartialEq)]
pub(crate) struct Mapped(pub serde_json::Map<String, serde_json::Value>);

impl std::fmt::Debug for Mapped {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Mapped({} claims)", self.0.len())
    }
}

impl Mapped {
    /// The claims of `c` that a row of `m` names.
    pub(crate) fn of(m: &Oidc, c: &serde_json::Map<String, serde_json::Value>) -> Self {
        let Some(a) = &m.attributes else {
            return Self::default();
        };
        Self(
            a.sources()
                .filter_map(|k| Some((k.to_owned(), c.get(k)?.clone())))
                .collect(),
        )
    }
}

/// The person an ID token names.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Person {
    pub subject: String,
    /// The value of the method's `name_claim`.
    pub name: String,
    pub groups: Vec<String>,
    /// `auth_time`, when the IdP sends it.
    pub auth_time: Option<u64>,
    /// The claims a test shows (text, numbers and lists of text; nothing else).
    pub claims: Vec<(String, String)>,
    /// The claims the method's attribute mapping names, as they came (ADR 0061).
    pub mapped: Mapped,
    /// The attributes as read at the callback: `None` without a mapping, `Err` when they
    /// could not be read (the old values stay).
    pub attrs: Option<Result<super::attrs::Read, super::attrs::Problem>>,
}

pub(crate) struct Tokens {
    pub id_token: Option<String>,
    pub refresh_token: Option<Zeroizing<String>>,
    /// Used once, for UserInfo, then dropped (ADR 0061 §2.3).
    pub access_token: Option<Zeroizing<String>>,
}

/// The answer to a refresh.
pub(crate) enum Refreshed {
    Tokens(Tokens),
    /// The IdP refused the refresh token: the person is out.
    Refused,
    Unreachable(String),
}

/// The discovered issuers by method id, and when a miss last made each read its keys.
#[derive(Default)]
pub(crate) struct Providers {
    cache: Mutex<HashMap<String, Arc<Provider>>>,
    missed: Mutex<HashMap<String, u64>>,
}

/// The error an IdP's answer names, bounded for a message: in its body (RFC 6749 §5.2), or in
/// a redirect to the client, as Cloudflare Access answers a code it does not take.
fn idp_error(a: &web::Answer) -> String {
    let e = decode::json_as::<TokenAnswer>(&a.json)
        .error
        .or_else(|| a.redirect_error.clone())
        .unwrap_or_else(|| format!("HTTP {}", a.status));
    e.chars().filter(|c| !c.is_control()).take(80).collect()
}

async fn read_keys(jwks_uri: &str, ca: Option<&str>) -> Result<Jwks, OidcError> {
    let a = web::call(jwks_uri, ca, Send::Get).await?;
    if a.status != 200 {
        return Err(OidcError::Unreachable(format!(
            "{}: the keys answered HTTP {}",
            web::host_of(jwks_uri),
            a.status
        )));
    }
    let keys = Jwks::parse(&a.json);
    if keys.len() == 0 {
        return Err(OidcError::Unreachable(format!(
            "{}: no RS256 or ES256 signing key",
            web::host_of(jwks_uri)
        )));
    }
    Ok(keys)
}

async fn discover(m: &Oidc) -> Result<Provider, OidcError> {
    let url = format!(
        "{}/.well-known/openid-configuration",
        m.issuer.trim_end_matches('/')
    );
    let ca = m.ca_pem.as_deref();
    let a = web::call(&url, ca, Send::Get).await?;
    let host = web::host_of(&url);
    if a.status != 200 {
        return Err(OidcError::Unreachable(format!(
            "{host}: discovery answered HTTP {}",
            a.status
        )));
    }
    let doc: Discovery = decode::json_as(&a.json);
    let need = |v: Option<String>, k: &str| {
        v.ok_or_else(|| OidcError::Unreachable(format!("{host}: discovery has no {k}")))
    };
    let issuer = need(doc.issuer, "issuer")?;
    // one issuer per method: a document that names another is not this IdP's (mix-up)
    if issuer != m.issuer {
        return Err(OidcError::Unreachable(format!(
            "{host}: discovery names another issuer than the one configured"
        )));
    }
    let jwks_uri = need(doc.jwks_uri, "jwks_uri")?;
    let post_auth = doc.token_endpoint_auth_methods_supported.is_some_and(|l| {
        let has = |name: &str| l.iter().any(|m| m == name);
        has("client_secret_post") && !has("client_secret_basic")
    });
    Ok(Provider {
        issuer,
        authorization_endpoint: need(doc.authorization_endpoint, "authorization_endpoint")?,
        token_endpoint: need(doc.token_endpoint, "token_endpoint")?,
        userinfo_endpoint: doc.userinfo_endpoint,
        keys: read_keys(&jwks_uri, ca).await?,
        jwks_uri,
        post_auth,
        read_at: wyrm_core::clock::now_s(),
    })
}

impl Providers {
    fn cached(&self, m: &Oidc) -> Option<Arc<Provider>> {
        let c = self.cache.lock().unwrap_or_else(|p| p.into_inner());
        c.get(&m.id)
            .filter(|p| {
                p.issuer == m.issuer
                    && wyrm_core::clock::now_s().saturating_sub(p.read_at) < DISCOVERY_TTL_S
            })
            .cloned()
    }

    fn keep(&self, m: &Oidc, p: Provider) -> Arc<Provider> {
        let p = Arc::new(p);
        self.cache
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .insert(m.id.clone(), p.clone());
        p
    }

    /// The issuer of `m`: the one read in the last 24 h, else read now.
    pub(crate) async fn get(&self, m: &Oidc) -> Result<Arc<Provider>, OidcError> {
        if let Some(p) = self.cached(m) {
            return Ok(p);
        }
        Ok(self.keep(m, discover(m).await?))
    }

    /// Read the issuer again whatever is kept (a test, a changed method).
    pub(crate) async fn read(&self, m: &Oidc) -> Result<Arc<Provider>, OidcError> {
        Ok(self.keep(m, discover(m).await?))
    }

    /// What is kept of `m`'s issuer: `(read at, signing keys)`.
    pub(crate) fn seen(&self, m: &Oidc) -> Option<(u64, usize)> {
        self.cached(m).map(|p| (p.read_at, p.keys.len()))
    }

    pub(crate) fn forget(&self, id: &str) {
        self.cache
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(id);
    }

    /// The keys again after a token named one that is not known; `None` when they were
    /// read for a miss less than [`KEYS_RETRY_S`] ago (a forged `kid` cannot make the
    /// gateway hammer the IdP).
    async fn keys_again(&self, m: &Oidc, p: &Provider) -> Option<Arc<Provider>> {
        {
            let mut missed = self.missed.lock().unwrap_or_else(|p| p.into_inner());
            let now = wyrm_core::clock::now_s();
            if missed
                .get(&m.id)
                .is_some_and(|at| now.saturating_sub(*at) < KEYS_RETRY_S)
            {
                return None;
            }
            missed.insert(m.id.clone(), now);
        }
        let keys = read_keys(&p.jwks_uri, m.ca_pem.as_deref()).await.ok()?;
        Some(self.keep(m, Provider { keys, ..p.clone() }))
    }

    /// The person of `id_token`: its signature by a key of the issuer, then its claims.
    /// `nonce` is the one of the sign-in; a refreshed token has none to compare.
    pub(crate) async fn person(
        &self,
        m: &Oidc,
        p: &Arc<Provider>,
        id_token: &str,
        nonce: Option<&str>,
    ) -> Result<Person, OidcError> {
        let claims = match jws::verify(id_token, &p.keys) {
            Err(JwsError::UnknownKey) => match self.keys_again(m, p).await {
                Some(newer) => jws::verify(id_token, &newer.keys),
                None => Err(JwsError::UnknownKey),
            },
            r => r,
        }
        .map_err(|e| OidcError::Refused(format!("ID token: {e}")))?;
        check_claims(m, &claims, nonce, wyrm_core::clock::now_s())
    }
}

/// S256 of a PKCE verifier.
pub(crate) fn s256(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(wyrm_core::hex::sha256(verifier.as_bytes()))
}

/// Constant time on equal lengths.
pub(crate) fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |x, (p, q)| x | (p ^ q)) == 0
}

/// What an authorization request carries.
pub(crate) struct AuthRequest<'a> {
    pub redirect_uri: &'a str,
    pub state: &'a str,
    pub nonce: &'a str,
    /// The gateway's own PKCE verifier (its S256 goes out).
    pub verifier: &'a str,
    /// A fresh sign-in at the IdP (`prompt=login&max_age=0`): a step-up.
    pub fresh: bool,
}

/// The URL the person's browser opens.
pub(crate) fn auth_url(p: &Provider, m: &Oidc, r: &AuthRequest<'_>) -> String {
    let scope = m.scopes.join(" ");
    let challenge = s256(r.verifier);
    let mut q: Vec<(&str, &str)> = vec![
        ("response_type", "code"),
        ("client_id", &m.client_id),
        ("redirect_uri", r.redirect_uri),
        ("scope", &scope),
        ("state", r.state),
        ("nonce", r.nonce),
        ("code_challenge", &challenge),
        ("code_challenge_method", "S256"),
    ];
    if r.fresh {
        q.push(("prompt", "login"));
        q.push(("max_age", "0"));
    }
    let query = serde_urlencoded::to_string(&q).unwrap_or_default();
    let sep = if p.authorization_endpoint.contains('?') {
        '&'
    } else {
        '?'
    };
    format!("{}{sep}{query}", p.authorization_endpoint)
}

async fn token_call(
    p: &Provider,
    m: &Oidc,
    secret: &str,
    fields: &[(&str, &str)],
) -> Result<web::Answer, web::Unreachable> {
    let ca = m.ca_pem.as_deref();
    if p.post_auth {
        let mut all = fields.to_vec();
        all.push(("client_id", &m.client_id));
        all.push(("client_secret", secret));
        let send = Send::Form {
            fields: &all,
            basic: None,
        };
        web::call(&p.token_endpoint, ca, send).await
    } else {
        let send = Send::Form {
            fields,
            basic: Some((&m.client_id, secret)),
        };
        web::call(&p.token_endpoint, ca, send).await
    }
}

fn tokens_of(a: &web::Answer) -> Tokens {
    let t: TokenAnswer = decode::json_as(&a.json);
    Tokens {
        id_token: t.id_token,
        refresh_token: t.refresh_token.map(Zeroizing::new),
        access_token: t.access_token.map(Zeroizing::new),
    }
}

/// Trade the code of a callback for the IdP's tokens.
pub(crate) async fn redeem(
    p: &Provider,
    m: &Oidc,
    secret: &str,
    code: &str,
    verifier: &str,
    redirect_uri: &str,
) -> Result<Tokens, OidcError> {
    let fields = [
        ("grant_type", "authorization_code"),
        ("code", code),
        ("redirect_uri", redirect_uri),
        ("code_verifier", verifier),
    ];
    let a = token_call(p, m, secret, &fields).await?;
    match a.status {
        200 => Ok(tokens_of(&a)),
        s if s >= 500 => Err(OidcError::Unreachable(format!(
            "{}: the token endpoint answered HTTP {s}",
            web::host_of(&p.token_endpoint)
        ))),
        _ => Err(OidcError::Refused(format!(
            "the IdP refused the code ({})",
            idp_error(&a)
        ))),
    }
}

/// Ask the IdP whether the person is still there (ADR 0060 §2, `recheck_h`).
pub(crate) async fn refresh(
    p: &Provider,
    m: &Oidc,
    secret: &str,
    refresh_token: &str,
) -> Refreshed {
    let fields = [
        ("grant_type", "refresh_token"),
        ("refresh_token", refresh_token),
    ];
    match token_call(p, m, secret, &fields).await {
        Err(e) => Refreshed::Unreachable(e.to_string()),
        Ok(a) if a.status == 200 => Refreshed::Tokens(tokens_of(&a)),
        Ok(a) if a.status >= 500 || a.status == 429 => Refreshed::Unreachable(format!(
            "{}: the token endpoint answered HTTP {}",
            web::host_of(&p.token_endpoint),
            a.status
        )),
        // a wrong client secret is the site's fault, not the person's leaving
        Ok(a) if idp_error(&a) == "invalid_client" => {
            Refreshed::Unreachable("the IdP no longer accepts the client secret".into())
        }
        Ok(_) => Refreshed::Refused,
    }
}

/// The claims of a verified ID token (OpenID Connect Core §3.1.3.7): the issuer of this
/// method, this client as audience, not expired, the nonce of this sign-in.
pub(crate) fn check_claims(
    m: &Oidc,
    c: &Claims,
    nonce: Option<&str>,
    now: u64,
) -> Result<Person, OidcError> {
    let refused = |why: &str| OidcError::Refused(format!("ID token: {why}"));
    if c.text("iss") != Some(m.issuer.as_str()) {
        return Err(refused("another issuer"));
    }
    let me = m.client_id.as_str();
    let azp = c.text("azp");
    // several audiences: this client among them and named as the authorized party
    let aud_ok = c
        .audiences()
        .is_some_and(|a| a.contains(&me) && (a.len() == 1 || azp == Some(me)));
    if !aud_ok || azp.is_some_and(|z| z != me) {
        return Err(refused("made for another client"));
    }
    match c.num("exp") {
        Some(exp) if exp + LEEWAY_S > now => {}
        Some(_) => return Err(refused("expired")),
        None => return Err(refused("no exp")),
    }
    if c.num("iat").is_some_and(|iat| iat > now + 5 * LEEWAY_S) {
        return Err(refused("issued in the future (check the clocks)"));
    }
    if let Some(want) = nonce {
        if !c.text("nonce").is_some_and(|n| same(n, want)) {
            return Err(refused("not the nonce of this sign-in"));
        }
    }
    let subject = c
        .text("sub")
        .filter(|s| !s.is_empty() && s.len() <= 255)
        .ok_or_else(|| refused("no sub"))?
        .to_owned();
    let name = c
        .text(&m.name_claim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| refused(&format!("no {} claim (the name)", m.name_claim)))?
        .to_owned();
    let groups: Vec<String> = c
        .texts(&m.groups_claim)
        .into_iter()
        .filter(|g| !g.is_empty() && g.len() <= 512)
        .take(MAX_GROUPS)
        .map(str::to_owned)
        .collect();
    let claims = c.shown();
    let mapped = match &m.attributes {
        Some(a) if a.from == super::attrs::AttrSource::IdToken => Mapped::of(m, &c.0),
        _ => Mapped::default(),
    };
    Ok(Person {
        subject,
        name,
        groups,
        auth_time: c.num("auth_time"),
        claims,
        mapped,
        attrs: None,
    })
}

fn step(step: &'static str, at: Instant, r: Result<String, String>) -> Step {
    let (state, detail) = match r {
        Ok(d) => (StepState::Ok, d),
        Err(d) => (StepState::Failed, d),
    };
    Step {
        step,
        state,
        ms: u64::try_from(at.elapsed().as_millis()).unwrap_or(u64::MAX),
        detail,
    }
}

/// Does the token endpoint know this client and its secret (ADR 0060 §7, step 2)? A
/// `client_credentials` grant, or the answer to a code that does not exist: `invalid_grant`
/// (and `unauthorized_client`) come only after the client authenticated. The code goes with
/// the method's own `redirect_uri`: an IdP may refuse another one before it looks at the secret.
async fn prove_secret(
    p: &Provider,
    m: &Oidc,
    secret: &str,
    redirect_uri: &str,
) -> Result<String, String> {
    let host = web::host_of(&p.token_endpoint);
    let down = |e: web::Unreachable| e.to_string();
    let a = token_call(p, m, secret, &[("grant_type", "client_credentials")])
        .await
        .map_err(down)?;
    let first = idp_error(&a);
    if a.status == 200 || first == "unauthorized_client" {
        return Ok(format!("{host}: the client and its secret are accepted"));
    }
    if first == "invalid_client" || a.status == 401 {
        return Err(format!(
            "{host}: the client ID or its secret is not accepted"
        ));
    }
    let dummy = [
        ("grant_type", "authorization_code"),
        ("code", "wyrm-test-no-such-code"),
        ("redirect_uri", redirect_uri),
        (
            "code_verifier",
            "wyrm-test-wyrm-test-wyrm-test-wyrm-test-wyrm",
        ),
    ];
    let a = token_call(p, m, secret, &dummy).await.map_err(down)?;
    match idp_error(&a).as_str() {
        "invalid_grant" | "unauthorized_client" => {
            Ok(format!("{host}: the client and its secret are accepted"))
        }
        "invalid_client" => Err(format!(
            "{host}: the client ID or its secret is not accepted"
        )),
        other => Err(format!("{host}: the secret is not proven ({other})")),
    }
}

/// Test the method (ADR 0060 §7): discovery and keys, the client secret at the token
/// endpoint, and the step only a real sign-in proves. Nothing is stored.
pub(crate) async fn test(
    providers: &Providers,
    m: &Oidc,
    secret: Option<&str>,
    redirect_uri: &str,
) -> Vec<Step> {
    let mut out = Vec::new();
    let at = Instant::now();
    let p = match providers.read(m).await {
        Ok(p) => {
            out.push(step("discovery", at, Ok(web::host_of(&m.issuer))));
            out.push(Step {
                step: "keys",
                state: StepState::Ok,
                ms: 0,
                detail: format!("{} signing keys", p.keys.len()),
            });
            p
        }
        Err(OidcError::Unreachable(e) | OidcError::Refused(e)) => {
            out.push(step("discovery", at, Err(e)));
            return out;
        }
    };
    let at = Instant::now();
    match secret {
        Some(s) => {
            let r = prove_secret(&p, m, s, redirect_uri).await;
            out.push(step("client_secret", at, r));
        }
        None => out.push(step(
            "client_secret",
            at,
            Err("no client secret is set".into()),
        )),
    }
    out.push(Step {
        step: "redirect_uri",
        state: StepState::Pending,
        ms: 0,
        detail: format!("{redirect_uri}: proven only by a real sign-in"),
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn method() -> Oidc {
        Oidc {
            id: "entra".into(),
            label: "Entra ID".into(),
            issuer: "https://idp.example/t".into(),
            client_id: "wyrm".into(),
            secret: vec![],
            secret_at: 0,
            scopes: vec!["openid".into(), "profile".into()],
            name_claim: "preferred_username".into(),
            groups_claim: "groups".into(),
            recheck_h: 4,
            reauth_days: 30,
            role_map: vec![],
            ca_pem: None,
            seed: None,
            off: false,
            attributes: None,
        }
    }

    fn claims(v: Value) -> Claims {
        match v {
            Value::Object(m) => Claims(m),
            _ => panic!("an object"),
        }
    }

    fn good() -> Value {
        serde_json::json!({
            "iss": "https://idp.example/t", "aud": "wyrm", "exp": 2000, "iat": 990,
            "nonce": "n1", "sub": "s-1", "preferred_username": "olena.k@corp.example",
            "groups": ["g1", "g2"], "auth_time": 995,
        })
    }

    #[test]
    fn the_claims_of_this_sign_in_pass() {
        let p = check_claims(&method(), &claims(good()), Some("n1"), 1000).unwrap();
        assert_eq!(p.subject, "s-1");
        assert_eq!(p.name, "olena.k@corp.example");
        assert_eq!(p.groups, ["g1", "g2"]);
        assert_eq!(p.auth_time, Some(995));
        assert!(p.claims.iter().all(|(k, _)| k != "nonce"));
        assert!(p.claims.contains(&("groups".into(), "g1, g2".into())));
    }

    #[test]
    fn every_other_token_is_refused() {
        let m = method();
        let with = |k: &str, v: Value| {
            let mut c = claims(good());
            if v.is_null() {
                c.0.remove(k);
            } else {
                c.0.insert(k.into(), v);
            }
            check_claims(&m, &c, Some("n1"), 1000)
        };
        // another issuer (IdP mix-up), another client, expired, another sign-in's nonce
        assert!(with("iss", "https://evil.example/t".into()).is_err());
        assert!(with("aud", "other".into()).is_err());
        assert!(
            with("aud", serde_json::json!(["other", "wyrm"])).is_err(),
            "no azp"
        );
        assert!(with("azp", "other".into()).is_err());
        assert!(with("exp", 900.into()).is_err());
        assert!(with("exp", Value::Null).is_err());
        assert!(with("nonce", "n2".into()).is_err());
        assert!(with("nonce", Value::Null).is_err());
        assert!(with("sub", Value::Null).is_err());
        assert!(with("preferred_username", Value::Null).is_err());
        assert!(with("iat", 5000.into()).is_err());
        // several audiences with this client as the authorized party
        let mut c = claims(good());
        c.0.insert("aud".into(), serde_json::json!(["wyrm", "api"]));
        c.0.insert("azp".into(), "wyrm".into());
        assert!(check_claims(&m, &c, Some("n1"), 1000).is_ok());
        // a refreshed token is not compared with a nonce; no groups claim = no groups
        let mut c = claims(good());
        c.0.remove("nonce");
        c.0.remove("groups");
        assert_eq!(check_claims(&m, &c, None, 1000).unwrap().groups.len(), 0);
    }

    #[test]
    fn the_authorization_request_has_pkce_state_and_nonce() {
        let p = Provider {
            issuer: "https://idp.example/t".into(),
            authorization_endpoint: "https://idp.example/t/authorize".into(),
            token_endpoint: "https://idp.example/t/token".into(),
            userinfo_endpoint: None,
            jwks_uri: String::new(),
            post_auth: false,
            keys: Jwks::default(),
            read_at: 0,
        };
        let verifier = "v".repeat(43);
        let r = AuthRequest {
            redirect_uri: "https://plant.example:8445/api/sso/entra/callback",
            state: "st",
            nonce: "no",
            verifier: &verifier,
            fresh: true,
        };
        let u = auth_url(&p, &method(), &r);
        let q: HashMap<String, String> =
            serde_urlencoded::from_str(u.split_once('?').unwrap().1).unwrap();
        assert_eq!(q["response_type"], "code");
        assert_eq!(q["code_challenge_method"], "S256");
        assert_eq!(q["code_challenge"], s256(&"v".repeat(43)));
        assert_eq!((q["state"].as_str(), q["nonce"].as_str()), ("st", "no"));
        assert_eq!(q["scope"], "openid profile");
        assert_eq!(
            (q["prompt"].as_str(), q["max_age"].as_str()),
            ("login", "0")
        );
        assert!(!u.contains(&"v".repeat(43)), "the verifier stays here");
    }
}
