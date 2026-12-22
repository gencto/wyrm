//! The HTTP routes of company sign-in (ADR 0060 §4, §6, §7). CBOR bodies like the rest of
//! `/api`; the one page a browser sees is the end of a callback that has nowhere to return.

use super::attrs;
use super::decode::{method_from, opt_bool, opt_until};
use super::store::{LocalMode, Method, RoleMap};
use super::{ldap, oidc, sso, CallbackEnd, Exchanged, SignedIn, Step};
use crate::client::ClientAddr;
use crate::http::{
    self, body_map, cbor, http_request, map, ok, opt_text, step_up, text, Admin, ApiError,
    ApiResult, AppState, Auth,
};
use crate::{AuditEvent, Gateway, Principal};
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE, LOCATION};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post, put};
use axum::Router;
use std::collections::BTreeMap;
use std::time::Duration;
use wyrm_core::Value;
use zeroize::Zeroizing;

/// The longest a waiting screen's `GET /api/access-request?wait=` is held.
const MAX_WAIT_S: u64 = 25;

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/sso/exchange", post(exchange))
        .route("/api/sso/{id}/start", post(start))
        .route("/api/sso/{id}/callback", get(callback))
        .route("/api/sign-in/methods", get(methods).post(add_method))
        .route(
            "/api/sign-in/methods/{id}",
            put(edit_method).delete(remove_method),
        )
        .route("/api/sign-in/methods/{id}/test", post(test_method))
        .route("/api/sign-in/local", put(set_local))
        .route("/api/access-request", get(my_request).post(ask))
        .route("/api/access-requests", get(requests))
        .route("/api/access-requests/{id}/give", post(give))
        .route("/api/access-requests/{id}/decline", post(decline))
        .route("/api/users/{name}", get(user_detail))
        .route("/api/users/{name}/hand-roles", post(add_hand_role))
        .route(
            "/api/users/{name}/hand-roles/{role}",
            delete(drop_hand_role),
        )
        .route("/api/users/{name}/sign-out", post(sign_out_user))
}

fn strs(v: &[String]) -> Value {
    Value::Array(v.iter().map(|s| Value::from(s.as_str())).collect())
}

fn by(p: &Principal) -> String {
    format!("user:{}", p.name)
}

/// The body of a session answer: `/api/login` and `/api/sso/exchange` give the same.
pub(crate) fn session_body(session: String, exp: u64, who: &SignedIn) -> Value {
    let mut m = BTreeMap::from([
        ("session".to_owned(), Value::Str(session)),
        ("exp".to_owned(), Value::UInt(exp)),
    ]);
    if who.no_role() {
        // signed in, no grants: the session can only ask (ADR 0060 §3.3)
        m.insert("code".into(), Value::from("no_role"));
        m.insert("groups".into(), strs(&who.groups));
    }
    Value::Map(m)
}

// ---------- the browser flow ----------

/// `POST /api/sso/<id>/start {client, return, viewer_name?, challenge, device?, purpose?}` →
/// `{url, attempt}`. `purpose`: `login` (default, no session), `test` (an admin's *Sign in
/// as you to test*) or `confirm` (a step-up of the caller's session).
async fn start(
    State(st): State<AppState>,
    Path(id): Path<String>,
    from: ClientAddr,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult {
    if !st.gw.challenge_limit.allowed(from) {
        return Err(crate::devices::Refused::RateLimited.into());
    }
    let mut m = body_map(&body)?;
    let ret = text(&mut m, "return")?;
    let challenge = text(&mut m, "challenge")?;
    let device = opt_text(&mut m, "device")?.filter(|d| d.len() <= 64);
    let purpose = opt_text(&mut m, "purpose")?;
    let ret = match ret.strip_prefix("viewer:") {
        // the record and one of its names; the address itself is never the client's
        Some(viewer) => {
            let on = opt_text(&mut m, "viewer_name")?.unwrap_or_default();
            st.gw.viewer_name(viewer, &on).ok_or_else(|| {
                ApiError::coded(
                    StatusCode::BAD_REQUEST,
                    wyrm_core::Status::InvalidParameter,
                    "viewer_return",
                    "return: not a name of a viewer server of this gateway",
                )
            })?
        }
        None => sso::Return::parse(&ret).ok_or_else(|| {
            ApiError::bad("return: wyrm-studio://sso, http://127.0.0.1:<port>/sso or viewer:<id>")
        })?,
    };
    // S256 of 32..96 bytes is 43 characters of base64url
    if challenge.len() != 43
        || !challenge
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err(ApiError::bad("challenge: S256 of the verifier, base64url"));
    }
    let who = || {
        http::bearer(&headers)
            .and_then(|t| st.gw.authenticate(&t))
            .ok_or_else(ApiError::unauthenticated)
    };
    let purpose = match purpose.as_deref() {
        None | Some("login") => sso::Purpose::Login { device },
        Some("test") if matches!(ret, sso::Return::Viewer { .. }) => {
            return Err(ApiError::bad("purpose: login or confirm"))
        }
        Some("test") => {
            let p = who()?;
            if !st.gw.is_admin(&p) {
                return Err(ApiError::forbidden());
            }
            sso::Purpose::Test { by: p.name }
        }
        Some("confirm") => {
            let p = who()?;
            if !p.is_person() {
                return Err(ApiError::not_a_person());
            }
            sso::Purpose::StepUp {
                user: p.name,
                jti: p.claims.jti,
            }
        }
        Some(_) => return Err(ApiError::bad("purpose: login, test or confirm")),
    };
    let (url, attempt) = st.gw.sso_start(&id, purpose, ret, &challenge).await?;
    Ok(cbor(
        StatusCode::OK,
        &map([("url", Value::Str(url)), ("attempt", Value::Str(attempt))]),
    ))
}

#[derive(serde::Deserialize)]
struct CallbackQuery {
    state: Option<String>,
    code: Option<String>,
    error: Option<String>,
    iss: Option<String>,
}

/// A page for a browser that has nowhere to return: plain words, no script, nothing of
/// the request echoed.
pub(crate) fn plain_page(status: StatusCode, title: &str, text: &str) -> Response {
    let body = format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <title>{title}</title><style>body{{font:16px system-ui,sans-serif;margin:15vh auto;\
         max-width:28rem;padding:0 1rem;color:#1c2024}}h1{{font-size:1.25rem}}\
         @media(prefers-color-scheme:dark){{body{{background:#111316;color:#e6e8eb}}}}\
         </style></head><body><h1>{title}</h1><p>{text}</p></body></html>"
    );
    (
        status,
        [
            (CONTENT_TYPE, "text/html; charset=utf-8"),
            (CACHE_CONTROL, "no-store"),
        ],
        body,
    )
        .into_response()
}

/// `GET /api/sso/<id>/callback`: where the IdP sends the browser back.
async fn callback(
    State(st): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<CallbackQuery>,
) -> Response {
    let lost = || {
        plain_page(
            StatusCode::BAD_REQUEST,
            "This sign-in is no longer open",
            "It was used already or took too long. Go back to the app and start again.",
        )
    };
    let Some(state) = q.state.filter(|s| s.len() <= 128) else {
        return lost();
    };
    let end = st
        .gw
        .sso_callback(
            &id,
            &state,
            q.code.as_deref(),
            q.error.as_deref(),
            q.iss.as_deref(),
        )
        .await;
    match end {
        CallbackEnd::Redirect(url) => (
            StatusCode::SEE_OTHER,
            [(LOCATION, url), (CACHE_CONTROL, "no-store".to_owned())],
        )
            .into_response(),
        CallbackEnd::Page { attempt, code } => crate::oauth::after_sso(&st, &attempt, &code).await,
        CallbackEnd::Lost => lost(),
    }
}

/// The rows of a mapping as a test read them (ADR 0061 §2.9): each with its value or the
/// reason it has none, and how many values a list left out. Only the admin who ran the
/// test sees them; nothing is kept.
fn attr_rows(r: &attrs::Read) -> Value {
    Value::Array(
        r.rows
            .iter()
            .map(|row| {
                let mut m = BTreeMap::from([
                    ("name".to_owned(), Value::from(row.name.as_str())),
                    ("from".to_owned(), Value::from(row.from.as_str())),
                ]);
                match &row.value {
                    Ok(v) => m.insert("value".into(), v.to_value()),
                    Err(p) => m.insert("problem".into(), Value::from(p.name())),
                };
                if row.cut > 0 {
                    m.insert("cut".into(), Value::UInt(row.cut as u64));
                }
                Value::Map(m)
            })
            .collect(),
    )
}

fn claims_value(person: &oidc::Person, roles: &[String], m: Option<&Method>) -> Value {
    let read = match (&person.attrs, m.and_then(Method::attributes)) {
        (Some(Ok(r)), _) => Some(r.clone()),
        (Some(Err(p)), Some(a)) => Some(attrs::Read::failed(a, *p)),
        _ => None,
    };
    let mut v = map([
        ("subject", Value::from(person.subject.as_str())),
        ("name", Value::from(person.name.as_str())),
        ("groups", strs(&person.groups)),
        ("roles", strs(roles)),
        (
            "claims",
            Value::Array(
                person
                    .claims
                    .iter()
                    .map(|(k, v)| {
                        map([
                            ("name", Value::from(k.as_str())),
                            ("value", Value::from(v.as_str())),
                        ])
                    })
                    .collect(),
            ),
        ),
    ]);
    if let (Value::Map(out), Some(r)) = (&mut v, read) {
        out.insert("attributes".into(), attr_rows(&r));
    }
    v
}

/// `POST /api/sso/exchange {attempt, code, verifier}` → the session of `/api/login`; for a
/// test `{test: {…}}`; for a step-up `{confirmed: true}`.
async fn exchange(State(st): State<AppState>, from: ClientAddr, body: Bytes) -> ApiResult {
    if !st.gw.challenge_limit.allowed(from) {
        return Err(crate::devices::Refused::RateLimited.into());
    }
    let mut m = body_map(&body)?;
    let attempt = text(&mut m, "attempt")?;
    let code = text(&mut m, "code")?;
    let verifier = text(&mut m, "verifier")?;
    if attempt.len() > 64 || code.len() > 64 || !(43..=128).contains(&verifier.len()) {
        return Err(ApiError::bad("attempt, code or verifier of a wrong length"));
    }
    let v = match st.gw.sso_exchange(&attempt, &code, &verifier, from)? {
        Exchanged::Session { session, exp, who } => session_body(session, exp, &who),
        Exchanged::Test {
            person,
            roles,
            method,
        } => map([("test", claims_value(&person, &roles, method.as_deref()))]),
        Exchanged::Confirmed => map([("confirmed", Value::Bool(true))]),
    };
    Ok(cbor(StatusCode::OK, &v))
}

// ---------- Access › Sign-in ----------

fn role_map_value(map_: &[RoleMap]) -> Value {
    Value::Array(
        map_.iter()
            .map(|r| {
                map([
                    ("group", Value::from(r.group.as_str())),
                    ("role", Value::from(r.role.as_str())),
                ])
            })
            .collect(),
    )
}

/// A method as an admin sees it: everything but the secret, of which only the day.
fn method_value(gw: &Gateway, m: &Method) -> Value {
    let (sealed, at) = m.secret();
    let mut v = BTreeMap::from([
        ("id".to_owned(), Value::from(m.id())),
        ("kind".to_owned(), Value::from(m.kind().name())),
        ("label".to_owned(), Value::from(m.label())),
        ("icon".to_owned(), Value::from(m.icon().name())),
        (
            "reauth_days".to_owned(),
            Value::UInt(m.reauth_days().into()),
        ),
        ("role_map".to_owned(), role_map_value(m.role_map())),
        ("secret_set".to_owned(), Value::Bool(!sealed.is_empty())),
        ("from_file".to_owned(), Value::Bool(m.seed().is_some())),
        ("enabled".to_owned(), Value::Bool(!m.off())),
    ]);
    if !sealed.is_empty() {
        v.insert("secret_at".into(), Value::UInt(at));
    }
    if let Some(a) = m.attributes() {
        v.extend(mapping_value(a));
    }
    let mut put = |k: &str, val: Value| {
        v.insert(k.to_owned(), val);
    };
    match m {
        Method::Oidc(o) => {
            put("issuer", Value::from(o.issuer.as_str()));
            put("client_id", Value::from(o.client_id.as_str()));
            put("scopes", strs(&o.scopes));
            put("name_claim", Value::from(o.name_claim.as_str()));
            put("groups_claim", Value::from(o.groups_claim.as_str()));
            put("recheck_h", Value::UInt(o.recheck_h.into()));
            if let Some(ca) = &o.ca_pem {
                put("ca_pem", Value::from(ca.as_str()));
            }
            if let Some(r) = gw.redirect_uri(&o.id) {
                put("redirect_uri", Value::Str(r));
            }
            if let Some((at, keys)) = gw.signin.providers.seen(o) {
                put("discovered_at", Value::UInt(at));
                put("keys", Value::UInt(keys as u64));
            }
        }
        Method::Ldap(l) => {
            put("urls", strs(&l.urls));
            put("tls", Value::from(l.tls.name()));
            put("bind_dn", Value::from(l.bind_dn.as_str()));
            put("user_base", Value::from(l.user_base.as_str()));
            put("user_filter", Value::from(l.user_filter.as_str()));
            put("groups", Value::from(l.groups.name()));
            put("nested", Value::Bool(l.nested));
            put("timeout_s", Value::UInt(l.timeout_s.into()));
            if let Some(ca) = &l.ca_pem {
                put("ca_pem", Value::from(ca.as_str()));
            }
            if let Some(b) = &l.group_base {
                put("group_base", Value::from(b.as_str()));
            }
        }
    }
    Value::Map(v)
}

/// `attributes`, `attributes_from` and `picture_hosts` of a method (ADR 0061 §2.1): the
/// names and claims it maps, never a value.
fn mapping_value(a: &attrs::AttrMapping) -> [(String, Value); 3] {
    let rows = a
        .rows
        .iter()
        .map(|r| {
            let mut m = BTreeMap::from([
                ("name".to_owned(), Value::from(r.name.as_str())),
                ("from".to_owned(), Value::from(r.from.as_str())),
                ("type".to_owned(), Value::from(r.kind.name())),
            ]);
            if let Some(f) = &r.field {
                m.insert("field".into(), Value::from(f.as_str()));
            }
            if let Some(t) = r.transform {
                m.insert("transform".into(), Value::from(t.name()));
            }
            Value::Map(m)
        })
        .collect();
    [
        ("attributes".to_owned(), Value::Array(rows)),
        ("attributes_from".to_owned(), Value::from(a.from.name())),
        ("picture_hosts".to_owned(), strs(&a.picture_hosts)),
    ]
}

/// `GET /api/sign-in/methods` → `{methods, local, local_set, roles}`.
async fn methods(State(st): State<AppState>, _: Admin) -> ApiResult {
    let all = st.gw.sign_in_methods();
    let set = st.gw.store().state().sign_in.local.is_some();
    Ok(cbor(
        StatusCode::OK,
        &map([
            (
                "methods",
                Value::Array(all.iter().map(|m| method_value(&st.gw, m)).collect()),
            ),
            ("local", Value::from(st.gw.local_mode().name())),
            // false: the mode follows the rule (on; admins_only once a method exists)
            ("local_set", Value::Bool(set)),
        ]),
    ))
}

/// The mapping of `method` changed from `old`: the audit gets the names it maps now.
fn attrs_changed(gw: &Gateway, p: &Principal, method: &str, old: Option<&attrs::AttrMapping>) {
    let now = gw.sign_in_method(method);
    let now = now.as_ref().and_then(Method::attributes);
    if now == old {
        return;
    }
    gw.audit(AuditEvent::SignInAttributes {
        by: by(p),
        method: method.to_owned(),
        names: now.map_or_else(Vec::new, |a| {
            a.rows.iter().map(|r| r.name.clone()).collect()
        }),
    });
}

fn sign_in_changed(gw: &Gateway, p: &Principal, method: &str, change: &'static str) {
    gw.audit(AuditEvent::SignInChanged {
        by: by(p),
        method: method.to_owned(),
        change,
    });
}

/// `POST /api/sign-in/methods {id, kind, …, secret?}`.
async fn add_method(State(st): State<AppState>, Admin(p): Admin, body: Bytes) -> ApiResult {
    step_up(
        &st.gw,
        &p,
        http_request("POST", "/api/sign-in/methods", &body),
    )?;
    let mut m = body_map(&body)?;
    let id = text(&mut m, "id")?;
    let kind = text(&mut m, "kind")?;
    let (method, secret, _) = method_from(id.clone(), &kind, &mut m)?;
    st.gw.put_method(method, secret, true)?;
    sign_in_changed(&st.gw, &p, &id, "add");
    attrs_changed(&st.gw, &p, &id, None);
    Ok(ok())
}

/// `PUT /api/sign-in/methods/<id> {…, secret?, enabled?}`: without `secret` the one set
/// stays, without `enabled` the method stays on or off.
async fn edit_method(
    State(st): State<AppState>,
    Admin(p): Admin,
    Path(id): Path<String>,
    body: Bytes,
) -> ApiResult {
    let path = format!("/api/sign-in/methods/{id}");
    step_up(&st.gw, &p, http_request("PUT", &path, &body))?;
    let mut m = body_map(&body)?;
    let Some(old) = st.gw.sign_in_method(&id) else {
        return Err(crate::Error::NotFound(format!("no sign-in method {id}")).into());
    };
    // without `enabled` the method stays as it is, as with `secret`
    let enabled = opt_bool(&mut m, "enabled")?;
    let (mut method, secret, named_mapping) = method_from(id.clone(), old.kind().name(), &mut m)?;
    method.set_off(enabled.map_or(old.off(), |on| !on));
    // without the mapping in the body the one stored stays, as the secret does (a Studio
    // that does not know it cannot wipe it)
    if !named_mapping {
        method.set_attributes(old.attributes().cloned());
    }
    let new_secret = secret.as_ref().is_some_and(|s| !s.is_empty());
    let switched = (method.off() != old.off()).then_some(if method.off() { "off" } else { "on" });
    if method.off() && st.gw.method_of_user(&p.name).as_deref() == Some(id.as_str()) {
        return Err(crate::Error::Rejected(format!(
            "you signed in with {}: turn it off from another account",
            old.label()
        ))
        .into());
    }
    st.gw.put_method(method, secret, false)?;
    sign_in_changed(&st.gw, &p, &id, switched.unwrap_or("edit"));
    attrs_changed(&st.gw, &p, &id, old.attributes());
    if new_secret {
        sign_in_changed(&st.gw, &p, &id, "secret");
    }
    Ok(ok())
}

async fn remove_method(
    State(st): State<AppState>,
    Admin(p): Admin,
    Path(id): Path<String>,
) -> ApiResult {
    let path = format!("/api/sign-in/methods/{id}");
    step_up(&st.gw, &p, http_request("DELETE", &path, &[]))?;
    st.gw.remove_method(&id)?;
    sign_in_changed(&st.gw, &p, &id, "remove");
    Ok(ok())
}

/// `PUT /api/sign-in/local {mode: "on" | "admins_only" | "off" | null}`.
async fn set_local(State(st): State<AppState>, Admin(p): Admin, body: Bytes) -> ApiResult {
    step_up(&st.gw, &p, http_request("PUT", "/api/sign-in/local", &body))?;
    let mut m = body_map(&body)?;
    let mode = match opt_text(&mut m, "mode")? {
        None => None,
        Some(s) => Some(
            LocalMode::from_name(&s)
                .ok_or_else(|| ApiError::bad("mode: on, admins_only or off"))?,
        ),
    };
    st.gw.set_local_mode(mode)?;
    let name = mode.map_or("default", LocalMode::name);
    sign_in_changed(&st.gw, &p, name, "local");
    Ok(ok())
}

fn steps_value(steps: &[Step]) -> Value {
    Value::Array(
        steps
            .iter()
            .map(|s| {
                map([
                    ("step", Value::from(s.step)),
                    ("state", Value::from(s.state.name())),
                    ("ms", Value::UInt(s.ms)),
                    ("detail", Value::from(s.detail.as_str())),
                ])
            })
            .collect(),
    )
}

/// `POST /api/sign-in/methods/<id>/test {user?, password?}` (ADR 0060 §7) → `{steps,
/// found?}`. LDAP: every server, the service account, then `user` looked up (and bound
/// when a password came), with the groups and the roles they give. OIDC: discovery, keys
/// and the secret; the sign-in itself is *Sign in as you to test* (`start` with `purpose:
/// "test"`).
async fn test_method(
    State(st): State<AppState>,
    Admin(p): Admin,
    Path(id): Path<String>,
    body: Bytes,
) -> ApiResult {
    let mut m = body_map(&body)?;
    let user = opt_text(&mut m, "user")?.filter(|u| !u.is_empty() && u.len() <= 256);
    let password = opt_text(&mut m, "password")?
        .filter(|p| !p.is_empty() && p.len() <= crate::users::MAX_PASSWORD)
        .map(Zeroizing::new);
    let Some(method) = st.gw.sign_in_method(&id) else {
        return Err(crate::Error::NotFound(format!("no sign-in method {id}")).into());
    };
    sign_in_changed(&st.gw, &p, &id, "test");
    let (steps, found) = st.gw.test_method(&method, user.as_deref(), password).await;
    let mut out = BTreeMap::from([("steps".to_owned(), steps_value(&steps))]);
    if let Some((found, roles, names)) = found {
        let mut f = BTreeMap::from([
            ("name".to_owned(), Value::from(found.name.as_str())),
            ("dn".to_owned(), Value::from(found.dn.as_str())),
            ("groups".to_owned(), strs(&found.groups)),
            ("roles".to_owned(), strs(&roles)),
            // the names on the entry, to map from (ADR 0061 §2.9)
            ("names".to_owned(), strs(&names)),
        ]);
        if let Some(a) = method.attributes() {
            f.insert(
                "attributes".into(),
                attr_rows(&attrs::read_ldap(a, &found.attrs)),
            );
        }
        out.insert("found".into(), Value::Map(f));
    }
    Ok(cbor(StatusCode::OK, &Value::Map(out)))
}

impl Gateway {
    /// Run the test of `method`: its steps, and for LDAP the person found with the roles
    /// their groups give.
    pub(crate) async fn test_method(
        &self,
        method: &Method,
        user: Option<&str>,
        password: Option<Zeroizing<String>>,
    ) -> (Vec<Step>, Option<(ldap::Found, Vec<String>, Vec<String>)>) {
        let secret = self.method_secret(method);
        match method {
            Method::Ldap(l) => {
                let Some(secret) = secret else {
                    return (vec![no_secret("bind")], None);
                };
                let t = ldap::test(l, secret, user.unwrap_or_default(), password).await;
                let names = t.names;
                let found = t.found.map(|f| {
                    let roles = self.known_roles(method.roles_for(&f.groups));
                    (f, roles, names)
                });
                (t.steps, found)
            }
            Method::Oidc(o) => {
                let redirect = self.redirect_uri(&o.id).unwrap_or_default();
                let steps = oidc::test(
                    &self.signin.providers,
                    o,
                    secret.as_ref().map(|s| s.as_str()),
                    &redirect,
                )
                .await;
                (steps, None)
            }
        }
    }
}

fn no_secret(step: &'static str) -> Step {
    Step {
        step,
        state: super::StepState::Failed,
        ms: 0,
        detail: "no secret is set".into(),
    }
}

// ---------- requests ----------

fn request_value(id: &str, r: &super::store::AccessRequest, now: u64) -> Value {
    let state = match &r.answer {
        Some(a) if a.role.is_some() => "given",
        Some(_) => "declined",
        None if r.open(now) => "open",
        None => "expired",
    };
    let mut m = BTreeMap::from([
        ("id".to_owned(), Value::from(id)),
        ("user".to_owned(), Value::from(r.name.as_str())),
        ("message".to_owned(), Value::from(r.message.as_str())),
        ("at".to_owned(), Value::UInt(r.at)),
        ("state".to_owned(), Value::from(state)),
    ]);
    if let Some(a) = &r.answer {
        m.insert("answered_by".into(), Value::from(a.by.as_str()));
        m.insert("answered_at".into(), Value::UInt(a.at));
        if let Some(role) = &a.role {
            m.insert("role".into(), Value::from(role.as_str()));
        }
        if let Some(u) = a.until {
            m.insert("until".into(), Value::UInt(u));
        }
    }
    Value::Map(m)
}

/// `POST /api/access-request {message}` by a session without a role.
async fn ask(State(st): State<AppState>, Auth(p): Auth, body: Bytes) -> ApiResult {
    let mut m = body_map(&body)?;
    let message = opt_text(&mut m, "message")?.unwrap_or_default();
    let id = st.gw.ask_access(&p, &message)?;
    Ok(cbor(StatusCode::OK, &map([("id", Value::Str(id))])))
}

#[derive(serde::Deserialize)]
struct Wait {
    wait: Option<u64>,
    /// The state the client has: the call is held while it stays.
    have: Option<String>,
}

/// `GET /api/access-request[?wait=<s>&have=<state>]`: the caller's request and whether
/// the session has a role now (`roles`). With `wait`, held up to 25 s until that changes:
/// this is how the waiting screen is told the answer over its open session.
async fn my_request(
    State(st): State<AppState>,
    Auth(p): Auth,
    Query(q): Query<Wait>,
    headers: HeaderMap,
) -> ApiResult {
    let look = |gw: &Gateway| {
        let now = wyrm_core::clock::now_s();
        let roles = gw
            .user(&p.name)
            .map(|u| u.roles_at(now))
            .unwrap_or_default();
        let req = gw.access_request_of(&p.name);
        let state = match &req {
            _ if !roles.is_empty() => "given",
            Some((_, r)) if r.answer.is_some() => "declined",
            Some((_, r)) if r.open(now) => "open",
            _ => "none",
        };
        let mut m = BTreeMap::from([
            ("state".to_owned(), Value::from(state)),
            ("roles".to_owned(), strs(&roles)),
        ]);
        if let Some((id, r)) = &req {
            m.insert("request".into(), request_value(id, r, now));
        }
        (state, Value::Map(m))
    };
    let mut seen = st.gw.signin.answered.subscribe();
    let until =
        tokio::time::Instant::now() + Duration::from_secs(q.wait.unwrap_or(0).min(MAX_WAIT_S));
    let mut stop = st.stop.clone();
    let token = http::bearer(&headers);
    loop {
        let (state, v) = look(&st.gw);
        if q.have.as_deref() != Some(state) || tokio::time::Instant::now() >= until {
            return Ok(cbor(StatusCode::OK, &v));
        }
        tokio::select! {
            r = seen.changed() => if r.is_err() { return Ok(cbor(StatusCode::OK, &v)) },
            () = tokio::time::sleep_until(until) => {}
            _ = stop.changed() => return Ok(cbor(StatusCode::OK, &v)),
        }
        // the session may have ended while it waited
        if token
            .as_deref()
            .and_then(|t| st.gw.authenticate(t))
            .is_none()
        {
            return Err(ApiError::unauthenticated());
        }
    }
}

/// `GET /api/access-requests` → the requests, the newest first.
async fn requests(State(st): State<AppState>, _: Admin) -> ApiResult {
    let now = wyrm_core::clock::now_s();
    let rows = st
        .gw
        .access_requests()
        .iter()
        .map(|(id, r)| {
            let mut v = request_value(id, r, now);
            // what the admin decides on: where the person came from and their groups
            if let (Value::Map(m), Some(u)) = (&mut v, st.gw.user(&r.name)) {
                if let Some(c) = u.company {
                    m.insert("source".into(), Value::Str(c.source));
                    m.insert("groups".into(), strs(&c.groups));
                }
            }
            v
        })
        .collect();
    Ok(cbor(StatusCode::OK, &Value::Array(rows)))
}

/// `POST /api/access-requests/<id>/give {role, until?}`.
async fn give(
    State(st): State<AppState>,
    Admin(p): Admin,
    Path(id): Path<String>,
    body: Bytes,
) -> ApiResult {
    let path = format!("/api/access-requests/{id}/give");
    step_up(&st.gw, &p, http_request("POST", &path, &body))?;
    let mut m = body_map(&body)?;
    let role = text(&mut m, "role")?;
    let until = opt_until(&mut m)?;
    st.gw.answer_access(&p, &id, Some((role, until)))?;
    Ok(ok())
}

async fn decline(State(st): State<AppState>, Admin(p): Admin, Path(id): Path<String>) -> ApiResult {
    st.gw.answer_access(&p, &id, None)?;
    Ok(ok())
}

// ---------- a user's page ----------

/// `GET /api/users/<name>` → the record as Access › Users shows it: where it comes from,
/// the roles from its groups, the roles by hand with their ends.
async fn user_detail(State(st): State<AppState>, _: Admin, Path(name): Path<String>) -> ApiResult {
    let Some(u) = st.gw.user(&name) else {
        return Err(crate::Error::NotFound(format!("no user {name}")).into());
    };
    let now = wyrm_core::clock::now_s();
    let mut m = BTreeMap::from([
        ("name".to_owned(), Value::Str(name.clone())),
        ("disabled".to_owned(), Value::Bool(u.disabled)),
        ("roles".to_owned(), strs(&u.roles_at(now))),
        (
            "devices".to_owned(),
            Value::UInt(st.gw.active_devices(&name) as u64),
        ),
    ]);
    match &u.company {
        None => {
            m.insert("source".into(), Value::from(super::store::LOCAL));
        }
        Some(c) => {
            m.extend(role_source(&st.gw, c, &u.roles));
            m.insert("subject".into(), Value::from(c.subject.as_str()));
            m.insert("signed_in".into(), Value::UInt(c.signed_in));
            m.insert("checked".into(), Value::UInt(c.checked));
        }
    }
    // what the memory table holds now; an admin's look starts no read (ADR 0061 §2.6)
    st.gw.attrs_seen(&name).insert_into(&mut m);
    Ok(cbor(StatusCode::OK, &Value::Map(m)))
}

/// Where the account `name` comes from, as each row of `GET /api/users` names it: `source`
/// (`local`, or the id of a company method) and, for a method the gateway still has, its
/// `source_label` and `source_kind`.
pub(crate) fn source_of(gw: &Gateway, name: &str) -> BTreeMap<String, Value> {
    let Some(c) = gw.user(name).and_then(|u| u.company) else {
        return BTreeMap::from([("source".to_owned(), Value::from(super::store::LOCAL))]);
    };
    let mut m = BTreeMap::new();
    if let Some(method) = gw.sign_in_method(&c.source) {
        m.insert("source_label".into(), Value::from(method.label()));
        m.insert("source_kind".into(), Value::from(method.kind().name()));
    }
    m.insert("source".into(), Value::Str(c.source));
    m
}

/// Where a company user's roles come from, as `GET /api/users/<name>` and `GET /api/me`
/// give it: the method (`source`, its `source_label` and `source_kind`), the `groups` as
/// last read, the roles they gave (`group_roles`) and the roles `by_hand` with their ends.
pub(crate) fn role_source(
    gw: &Gateway,
    c: &crate::users::Company,
    group_roles: &[String],
) -> BTreeMap<String, Value> {
    let mut m = BTreeMap::from([
        ("source".to_owned(), Value::from(c.source.as_str())),
        ("groups".to_owned(), strs(&c.groups)),
        ("group_roles".to_owned(), strs(group_roles)),
    ]);
    if let Some(method) = gw.sign_in_method(&c.source) {
        m.insert("source_label".into(), Value::from(method.label()));
        m.insert("source_kind".into(), Value::from(method.kind().name()));
    }
    let hand = c
        .by_hand
        .iter()
        .map(|h| {
            let mut r = BTreeMap::from([
                ("role".to_owned(), Value::from(h.role.as_str())),
                ("by".to_owned(), Value::from(h.by.as_str())),
                ("at".to_owned(), Value::UInt(h.at)),
            ]);
            if let Some(u) = h.until {
                r.insert("until".into(), Value::UInt(u));
            }
            Value::Map(r)
        })
        .collect();
    m.insert("by_hand".into(), Value::Array(hand));
    m
}

/// `POST /api/users/<name>/hand-roles {role, until?}`: a role by hand on a company user.
async fn add_hand_role(
    State(st): State<AppState>,
    Admin(p): Admin,
    Path(name): Path<String>,
    body: Bytes,
) -> ApiResult {
    let path = format!("/api/users/{name}/hand-roles");
    step_up(&st.gw, &p, http_request("POST", &path, &body))?;
    let mut m = body_map(&body)?;
    let role = text(&mut m, "role")?;
    let until = opt_until(&mut m)?;
    st.gw.add_hand_role(&p, &name, &role, until)?;
    st.gw.audit(AuditEvent::AccessGiven {
        user: name,
        role,
        until,
        by: by(&p),
    });
    st.gw.signin.answered.send_modify(|n| *n += 1);
    Ok(ok())
}

async fn drop_hand_role(
    State(st): State<AppState>,
    Admin(p): Admin,
    Path((name, role)): Path<(String, String)>,
) -> ApiResult {
    let path = format!("/api/users/{name}/hand-roles/{role}");
    step_up(&st.gw, &p, http_request("DELETE", &path, &[]))?;
    st.gw.drop_hand_role(&name, &role)?;
    http::changed(&st.gw, &p, &name, "roles");
    Ok(ok())
}

/// `POST /api/users/<name>/sign-out`: an admin ends every session of the user.
async fn sign_out_user(
    State(st): State<AppState>,
    Admin(p): Admin,
    Path(name): Path<String>,
) -> ApiResult {
    st.gw.end_sessions(&name)?;
    st.gw.audit(AuditEvent::SessionsEnded {
        user: name.clone(),
        why: "admin",
    });
    http::changed(&st.gw, &p, &name, "sign_out");
    Ok(ok())
}
