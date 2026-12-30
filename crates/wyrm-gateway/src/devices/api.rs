use super::Purpose;
use crate::client::ClientAddr;
use crate::http::{
    bearer, body_map, cbor, field, http_request, map, ok, opt_text, required, step_up, text, Admin,
    ApiError, ApiResult, AppState, Auth,
};
use crate::users::MAX_PASSWORD;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{delete, get, post};
use axum::Router;
use std::collections::BTreeMap;
use wyrm_core::{Status, Value};
use zeroize::Zeroizing;

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/confirm", post(confirm_password))
        .route("/api/device/challenge", post(device_challenge))
        .route("/api/device/login", post(device_login))
        .route("/api/device/confirm", post(device_confirm))
        .route("/api/devices", get(my_devices).post(add_device))
        .route("/api/devices/{id}", delete(remove_device))
        .route("/api/users/{name}/devices", get(user_devices))
}

/// `device`: a device id (32 lower-case hex digits), refused with `400` before any limiter
/// or audit record (security review of PR 86, H1).
fn device_id(m: &mut BTreeMap<String, Value>) -> Result<String, ApiError> {
    let d = text(m, "device")?;
    if !crate::devices::valid_device_id(&d) {
        return Err(ApiError::bad("device: a device id (32 hex digits)"));
    }
    Ok(d)
}

fn bytes(m: &mut BTreeMap<String, Value>, k: &str) -> Result<Vec<u8>, ApiError> {
    required(m, k, "bytes required")
}

/// `POST /api/device/challenge {device}` → `{nonce, exp}`; with a bearer session
/// `{purpose: "register" | "confirm"}` instead.
async fn device_challenge(
    State(st): State<AppState>,
    from: ClientAddr,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult {
    let mut m = body_map(&body)?;
    let purpose = match opt_text(&mut m, "purpose")?.as_deref() {
        None | Some("login") => Purpose::Login {
            device: device_id(&mut m)?,
        },
        // a confirm nonce comes with its `confirm_required` refusal, bound to the request
        Some("register") => {
            let p = bearer(&headers)
                .and_then(|t| st.gw.authenticate(&t))
                .ok_or_else(ApiError::unauthenticated)?;
            Purpose::Register {
                user: p.name,
                jti: p.claims.jti,
            }
        }
        Some(_) => return Err(ApiError::bad("purpose: login or register")),
    };
    let (nonce, exp) = st.gw.device_challenge(purpose, from)?;
    Ok(cbor(
        StatusCode::OK,
        &map([
            ("nonce", Value::Bytes(nonce.to_vec())),
            ("exp", Value::UInt(exp)),
        ]),
    ))
}

/// `POST /api/devices {name, platform, alg, public_key, attestation?, origin, nonce,
/// signature}` → `{device}`.
async fn add_device(
    State(st): State<AppState>,
    from: ClientAddr,
    Auth(p): Auth,
    body: Bytes,
) -> ApiResult {
    let mut m = body_map(&body)?;
    let name = text(&mut m, "name")?;
    let platform = text(&mut m, "platform")?;
    let alg = text(&mut m, "alg")?;
    let public_key = bytes(&mut m, "public_key")?;
    let attestation: Option<Vec<u8>> = field(&mut m, "attestation", "bytes")?;
    let origin = text(&mut m, "origin")?;
    let nonce = bytes(&mut m, "nonce")?;
    let signature = bytes(&mut m, "signature")?;
    let id = st.gw.register_device(
        &p,
        &name,
        &platform,
        &alg,
        &public_key,
        attestation,
        &origin,
        &nonce,
        &signature,
        from,
    )?;
    Ok(cbor(StatusCode::OK, &map([("device", Value::Str(id))])))
}

/// `POST /api/device/login {device, origin, nonce, signature, session?}` → `{session, exp}`.
async fn device_login(State(st): State<AppState>, from: ClientAddr, body: Bytes) -> ApiResult {
    let mut m = body_map(&body)?;
    let device = device_id(&mut m)?;
    let origin = text(&mut m, "origin")?;
    let nonce = bytes(&mut m, "nonce")?;
    let signature = bytes(&mut m, "signature")?;
    let keep = opt_text(&mut m, "session")?.map(Zeroizing::new);
    let (session, exp) = st.gw.device_login(
        &device,
        &origin,
        &nonce,
        &signature,
        keep.as_ref().map(|s| s.as_str()),
        from,
    )?;
    Ok(cbor(
        StatusCode::OK,
        &map([("session", Value::Str(session)), ("exp", Value::UInt(exp))]),
    ))
}

/// `POST /api/device/confirm {device, origin, nonce, request, signature}`.
async fn device_confirm(
    State(st): State<AppState>,
    from: ClientAddr,
    Auth(p): Auth,
    body: Bytes,
) -> ApiResult {
    let mut m = body_map(&body)?;
    let device = device_id(&mut m)?;
    let origin = text(&mut m, "origin")?;
    let nonce = bytes(&mut m, "nonce")?;
    let request = bytes(&mut m, "request")?;
    let signature = bytes(&mut m, "signature")?;
    st.gw
        .confirm_device(&p, &device, &origin, &nonce, &request, &signature, from)?;
    Ok(ok())
}

/// `POST /api/confirm {password}`.
async fn confirm_password(
    State(st): State<AppState>,
    from: ClientAddr,
    Auth(p): Auth,
    body: Bytes,
) -> ApiResult {
    let password = Zeroizing::new(text(&mut body_map(&body)?, "password")?);
    if password.len() > MAX_PASSWORD {
        return Err(ApiError::bad("password too long"));
    }
    st.gw.confirm_password_any(&p, password, from).await?;
    Ok(ok())
}

async fn my_devices(State(st): State<AppState>, Auth(p): Auth) -> ApiResult {
    let rows = st.gw.devices_of(&p.name, p.claims.dev.as_deref());
    Ok(cbor(StatusCode::OK, &Value::Array(rows)))
}

async fn user_devices(State(st): State<AppState>, _: Admin, Path(name): Path<String>) -> ApiResult {
    if st.gw.user(&name).is_none() {
        return Err(ApiError::new(
            StatusCode::NOT_FOUND,
            Status::NotFound,
            format!("no user {name}"),
        ));
    }
    Ok(cbor(
        StatusCode::OK,
        &Value::Array(st.gw.devices_of(&name, None)),
    ))
}

/// `DELETE /api/devices/{id}`: its owner turns it off; an admin removes another user's
/// device (a `config` change: the step-up applies).
async fn remove_device(
    State(st): State<AppState>,
    Auth(p): Auth,
    Path(id): Path<String>,
) -> ApiResult {
    let theirs = st
        .gw
        .devices_owner(&id)
        .is_some_and(|owner| owner != p.name);
    if theirs && st.gw.is_admin(&p) {
        step_up(
            &st.gw,
            &p,
            http_request("DELETE", &format!("/api/devices/{id}"), &[]),
        )?;
    }
    st.gw.remove_device(&p, &id)?;
    Ok(ok())
}
