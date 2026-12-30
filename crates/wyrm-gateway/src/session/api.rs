use crate::client::ClientAddr;
use crate::http::{
    bearer, body_map, cbor, changed, has_role, map, ok, opt_text, text, ApiError, ApiResult,
    AppState, Auth,
};
use crate::users::MAX_PASSWORD;
use crate::{Gateway, Principal};
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use axum::Router;
use std::collections::BTreeMap;
use wyrm_core::{Perm, Value};
use zeroize::Zeroizing;

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/login", post(login))
        .route("/api/me", get(me))
        .route("/api/me/sign-out", post(sign_out))
        .route("/api/ws-ticket", post(ws_ticket))
}

async fn login(State(st): State<AppState>, from: ClientAddr, body: Bytes) -> ApiResult {
    let mut m = body_map(&body)?;
    let user = text(&mut m, "user")?;
    let password = Zeroizing::new(text(&mut m, "password")?);
    // the device this login is on (ADR 0050): its `password_due` starts again
    let device = opt_text(&mut m, "device")?;
    if user.len() > 64
        || password.len() > MAX_PASSWORD
        || device.as_ref().is_some_and(|d| d.len() > 64)
    {
        return Err(ApiError::bad("user or password too long"));
    }
    // which check the password goes to (ADR 0060 §4): `local`, an LDAP method's id, or
    // by the name
    let method = opt_text(&mut m, "method")?.filter(|m| m.len() <= 64);
    let who = st
        .gw
        .password_sign_in(&user, password, method.as_deref(), from)
        .await?;
    if let Some(d) = device.as_deref() {
        // the device saw the password: its `password_due` starts again (ADR 0050)
        st.gw.password_seen(&who.name, d)?;
    }
    let (session, exp) = st.gw.mint_session(&who)?;
    Ok(cbor(
        StatusCode::OK,
        &crate::signin::api::session_body(session, exp, &who),
    ))
}

async fn ws_ticket(State(st): State<AppState>, headers: HeaderMap) -> ApiResult {
    let session = bearer(&headers).ok_or_else(ApiError::unauthenticated)?;
    let p = st
        .gw
        .authenticate_any(&session)
        .ok_or_else(ApiError::unauthenticated)?;
    if !p.opens_socket() {
        return Err(ApiError::not_a_person());
    }
    has_role(&st.gw, &p)?;
    let (ticket, exp) = st
        .gw
        .ticket_for(p, &session)
        .ok_or_else(ApiError::unauthenticated)?;
    Ok(cbor(
        StatusCode::OK,
        &map([("ticket", Value::Str(ticket)), ("exp", Value::UInt(exp))]),
    ))
}

async fn me(State(st): State<AppState>, Auth(p): Auth) -> ApiResult {
    let mut doc = me_map(&st.gw, &p);
    // a person's own identity attributes (ADR 0061 §2.6): `GET /api/me` only (they may be
    // read from the directory on the way), never to an MCP token
    if p.is_person() {
        st.gw.my_attrs(&p.name).await.insert_into(&mut doc);
        // the gateway's address from the internet (ADR 0080, amendment 2026-12-27): only
        // somebody it knows learns that the two addresses are one gateway
        if let Some(origin) = st.gw.tunnel_origin() {
            doc.insert("tunnel".to_owned(), Value::Str(origin));
            // what a client compares with the CA it pinned for the main address: a gateway
            // that only passes a session on has another one
            if let Some(ca) = st.gw.presented_ca() {
                let code = crate::devices::ca_fingerprint(ca);
                doc.insert("ca_fp".to_owned(), Value::Str(code));
            }
        }
    }
    Ok(cbor(StatusCode::OK, &Value::Map(doc)))
}

/// The user's own document: `GET /api/me` and each event of the WebSocket `me` stream
/// (ADR 0062). One builder for both, so they never differ; `GET /api/me` adds a person's
/// identity attributes (ADR 0061).
pub(crate) fn me_value(gw: &Gateway, p: &Principal) -> Value {
    Value::Map(me_map(gw, p))
}

/// The fields of [`me_value`].
fn me_map(gw: &Gateway, p: &Principal) -> BTreeMap<String, Value> {
    let told: Vec<(String, Perm)> = if p.rights.cut().is_some() {
        p.rights.cut_grants(gw)
    } else {
        let all = p.rights.role_grants().list.iter();
        all.map(|g| (g.k.clone(), g.p)).collect()
    };
    let grants = told
        .into_iter()
        .map(|(k, p)| map([("k", Value::Str(k)), ("p", Value::from(p.name()))]))
        .collect();
    // A company user also learns where its roles come from (ADR 0060 §3.2): the Welcome
    // names them, and screens limited to company groups read the groups.
    let source: BTreeMap<String, Value> = gw
        .user(&p.name)
        .and_then(|u| {
            u.company
                .as_ref()
                .map(|c| crate::signin::api::role_source(gw, c, &u.roles))
        })
        .unwrap_or_default();
    let mut out = source;
    out.extend([
        ("sub".to_owned(), Value::Str(p.name.clone())),
        (
            "roles".to_owned(),
            Value::Array(p.roles.iter().cloned().map(Value::Str).collect()),
        ),
        ("grants".to_owned(), Value::Array(grants)),
        ("max".to_owned(), Value::from(p.rights.max().name())),
        ("exp".to_owned(), Value::UInt(p.claims.exp)),
        // The site the gateway serves (peer sites: its `upstream` and
        // `downstream` sections).
        ("site".to_owned(), Value::Str(gw.site().to_owned())),
        // what the grants reach per section, by the proxy's own check (ADR 0062)
        ("reach".to_owned(), gw.reach(&p.rights).to_value()),
        // the user management endpoints answer this user
        ("admin".to_owned(), Value::Bool(gw.is_admin(p))),
    ]);
    if let Some(v) = crate::cut::me_field(p) {
        out.insert("viewer".to_owned(), v);
    }
    out
}

/// `POST /api/me/sign-out`: sign out everywhere (every session, every device key).
/// A session for one project ends itself alone (ADR 0078).
async fn sign_out(State(st): State<AppState>, from: ClientAddr, Auth(p): Auth) -> ApiResult {
    if let Some(c) = p.rights.cut() {
        st.gw.end_cut(&p, c, from);
        return Ok(ok());
    }
    st.gw.end_sessions(&p.name)?;
    changed(&st.gw, &p, &p.name, "sign_out");
    Ok(ok())
}
