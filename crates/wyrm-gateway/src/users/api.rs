use crate::http::{
    body_map, cbor, changed, http_request, ok, required, step_up, text, Admin, ApiError, ApiResult,
    AppState,
};
use crate::Gateway;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{delete, get, post};
use axum::Router;
use std::collections::BTreeMap;
use std::sync::Arc;
use wyrm_core::Value;
use zeroize::Zeroizing;

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/users", get(list_users).post(add_user))
        .route("/api/users/{name}", delete(remove_user))
        .route("/api/users/{name}/password", post(set_password))
        .route("/api/users/{name}/roles", post(set_roles))
        .route("/api/users/{name}/disabled", post(set_disabled))
}

fn roles(m: &mut BTreeMap<String, Value>) -> Result<Vec<String>, ApiError> {
    required(m, "roles", "array of text required")
}

async fn list_users(State(st): State<AppState>, _: Admin) -> ApiResult {
    let users = st
        .gw
        .list_users()
        .into_iter()
        .map(|(name, roles, disabled)| {
            let devices = st.gw.active_devices(&name) as u64;
            // where the account comes from: `local`, or a company method (ADR 0060)
            let mut m = crate::signin::api::source_of(&st.gw, &name);
            m.insert("devices".into(), Value::UInt(devices));
            m.insert(
                "roles".into(),
                Value::Array(roles.into_iter().map(Value::Str).collect()),
            );
            m.insert("disabled".into(), Value::Bool(disabled));
            m.insert("name".into(), Value::Str(name));
            Value::Map(m)
        })
        .collect();
    Ok(cbor(StatusCode::OK, &Value::Array(users)))
}

/// Run argon2 work off the async runtime, bounded like logins.
async fn hashing<T: Send + 'static>(
    gw: &Arc<Gateway>,
    f: impl FnOnce(&Gateway) -> crate::Result<T> + Send + 'static,
) -> Result<T, ApiError> {
    let _permit = gw.hashing.acquire().await?;
    let gw = gw.clone();
    tokio::task::spawn_blocking(move || f(&gw))
        .await?
        .map_err(Into::into)
}

async fn add_user(State(st): State<AppState>, Admin(by): Admin, body: Bytes) -> ApiResult {
    step_up(&st.gw, &by, http_request("POST", "/api/users", &body))?;
    let mut m = body_map(&body)?;
    let name = text(&mut m, "name")?;
    let password = Zeroizing::new(text(&mut m, "password")?);
    let roles = roles(&mut m)?;
    let n = name.clone();
    hashing(&st.gw, move |gw| gw.add_user(&n, &password, roles)).await?;
    changed(&st.gw, &by, &name, "add");
    Ok(ok())
}

async fn set_password(
    State(st): State<AppState>,
    Admin(by): Admin,
    Path(name): Path<String>,
    body: Bytes,
) -> ApiResult {
    step_up(
        &st.gw,
        &by,
        http_request("POST", &format!("/api/users/{name}/password"), &body),
    )?;
    let mut m = body_map(&body)?;
    let password = Zeroizing::new(text(&mut m, "password")?);
    let n = name.clone();
    hashing(&st.gw, move |gw| gw.set_password(&n, &password)).await?;
    changed(&st.gw, &by, &name, "password");
    Ok(ok())
}

async fn set_roles(
    State(st): State<AppState>,
    Admin(by): Admin,
    Path(name): Path<String>,
    body: Bytes,
) -> ApiResult {
    step_up(
        &st.gw,
        &by,
        http_request("POST", &format!("/api/users/{name}/roles"), &body),
    )?;
    let roles = roles(&mut body_map(&body)?)?;
    st.gw.set_roles(&name, roles)?;
    changed(&st.gw, &by, &name, "roles");
    Ok(ok())
}

async fn set_disabled(
    State(st): State<AppState>,
    Admin(by): Admin,
    Path(name): Path<String>,
    body: Bytes,
) -> ApiResult {
    step_up(
        &st.gw,
        &by,
        http_request("POST", &format!("/api/users/{name}/disabled"), &body),
    )?;
    let disabled: bool = required(&mut body_map(&body)?, "disabled", "bool required")?;
    st.gw.set_disabled(&name, disabled)?;
    changed(
        &st.gw,
        &by,
        &name,
        if disabled { "disabled" } else { "enabled" },
    );
    Ok(ok())
}

async fn remove_user(
    State(st): State<AppState>,
    Admin(by): Admin,
    Path(name): Path<String>,
) -> ApiResult {
    step_up(
        &st.gw,
        &by,
        http_request("DELETE", &format!("/api/users/{name}"), &[]),
    )?;
    st.gw.remove_user(&name)?;
    changed(&st.gw, &by, &name, "remove");
    Ok(ok())
}
