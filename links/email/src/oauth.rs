//! XOAUTH2 (ADR 0069 amendment 2026-12-17): the access token SMTP signs in with, fetched from
//! the bot's `token_url` by the client credentials grant (Microsoft 365) or a refresh token
//! (Gmail, Microsoft 365 delegated) and kept in memory until shortly before it expires. The
//! client secret is Set Token's `token`, the refresh token Set Token's `refresh_token`; both
//! sealed, neither ever logged or put in an error. A refresh token the server rotates is
//! sealed in place of the old one.

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine as _;
use serde_json::json;
use wyrm_core::weburl::percent_encode;
use wyrm_history_sync::http::Client as HttpClient;
use wyrm_link_api::Host;
use wyrm_messenger::api::{Fail, Session};
use wyrm_messenger::model::parse_api;

use crate::decode;
use crate::Grant;

/// A token is fetched anew this long before it expires (µs).
const EARLY_US: u64 = 120_000_000;
/// The longest a token is kept, whatever the server says (µs).
const MAX_KEEP_US: u64 = 24 * 3600 * 1_000_000;
/// The name of the refresh token among the bot's secrets.
pub const REFRESH_TOKEN: &str = "refresh_token";

/// The access token to sign in with: the kept one while it is good, else a new one. `fresh`
/// says it was fetched just now (a refusal of a kept one may only mean it was revoked).
pub fn access_token(host: &mut dyn Host, s: &mut Session<'_>) -> Result<(String, bool), Fail> {
    let now = host.now_us();
    if let Some(t) = decode::kept_token(s.memo, now + EARLY_US) {
        return Ok((t, false));
    }
    let field = |n: &str| s.fields.get(n).cloned().unwrap_or_default();
    let grant = Grant::from_name(&field("grant")).unwrap_or(Grant::ClientCredentials);
    let mut form = vec![
        ("grant_type", grant.name().to_owned()),
        ("client_id", field("client_id")),
        ("client_secret", s.secret.to_owned()),
    ];
    if grant == Grant::RefreshToken {
        let Some(r) = decode::refresh_token(s.secrets) else {
            return Err(Fail::Auth(
                "xoauth2: no refresh token (Set token: refresh_token)".into(),
            ));
        };
        form.push((REFRESH_TOKEN, r.clone()));
    }
    let scope = field("scope");
    if !scope.is_empty() {
        form.push(("scope", scope));
    }
    let body = form
        .iter()
        .map(|(k, v)| format!("{k}={}", percent_encode(v)))
        .collect::<Vec<_>>()
        .join("&");
    let ep = parse_api(&field("token_url")).map_err(|e| Fail::Auth(e.to_string()))?;
    // the identity provider is trusted by the system roots, not the SMTP server's CA
    let mut http = HttpClient::new(ep.tls, ep.host.clone(), ep.port, None, s.timeout_ms);
    let path = if ep.base.is_empty() { "/" } else { &ep.base };
    let headers = [
        ("Content-Type", "application/x-www-form-urlencoded"),
        ("Accept", "application/json"),
    ];
    let r = http.request(host, "POST", path, &headers, body.as_bytes());
    http.close(host);
    let r = r.map_err(|e| Fail::Transient(format!("xoauth2 token: {}", e.message())))?;
    let reply = decode::token_reply(&r.body);
    match r.status {
        200..=299 => {}
        429 => {
            return Err(Fail::Retry {
                after_ms: 30_000,
                msg: "xoauth2 token: 429 too many requests".into(),
            })
        }
        // invalid_client, invalid_grant, unauthorized_client: Set token or Edit
        400 | 401 | 403 => {
            return Err(Fail::Auth(format!(
                "xoauth2 token: {} {}",
                r.status,
                reply.error_text()
            )))
        }
        s => {
            return Err(Fail::Transient(format!(
                "xoauth2 token: {s} {}",
                reply.error_text()
            )))
        }
    }
    let Some(token) = reply.access_token else {
        return Err(Fail::Transient("xoauth2 token: no access_token".into()));
    };
    let keep = reply
        .expires_in_s
        .unwrap_or(3600)
        .saturating_mul(1_000_000)
        .min(MAX_KEEP_US);
    *s.memo = json!({"access_token": token, "expires_us": now + keep});
    if let Some(r) = reply.refresh_token {
        if decode::refresh_token(s.secrets) != Some(&r) {
            s.renew.push((REFRESH_TOKEN.to_owned(), r));
        }
    }
    Ok((token, true))
}

/// Forget the kept token (the server refused it).
pub fn forget(s: &mut Session<'_>) {
    *s.memo = serde_json::Value::Null;
}

/// `AUTH XOAUTH2`'s argument: `user=<u>^Aauth=Bearer <token>^A^A` in base64.
pub fn sasl(user: &str, token: &str) -> String {
    B64.encode(format!("user={user}\x01auth=Bearer {token}\x01\x01"))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "test code")]
    use super::*;

    #[test]
    fn the_sasl_string() {
        // Google's example (developers.google.com/gmail/imap/xoauth2-protocol)
        assert_eq!(
            sasl("someuser@example.com", "ya29.vF9dft4qmTc2Nvb3RlckBhdHRhdmlzdGEuY29tCg"),
            "dXNlcj1zb21ldXNlckBleGFtcGxlLmNvbQFhdXRoPUJlYXJlciB5YTI5LnZGOWRmdDRxbVRjMk52YjNSbGNrQmhkSFJoZG1semRHRXVZMjl0Q2cBAQ=="
        );
    }
}
