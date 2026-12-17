//! Signed requests (ADR 0069 amendment 2026-12-17): an HMAC-SHA-256 over the timestamp and the
//! exact body, so a receiver can tell the request came from who holds the signing secret and
//! refuse a replay of an old one.
//!
//! - `hmac`: one header (`X-Wyrm-Signature` unless `signature_header` names another),
//!   `t=<unix seconds>,v1=<hex HMAC-SHA-256(secret, "<t>.<body>")>` — the form Stripe uses.
//! - `standard`: Standard Webhooks (standardwebhooks.com) — `webhook-id`, `webhook-timestamp`,
//!   `webhook-signature: v1,<base64 HMAC-SHA-256(key, "<id>.<t>.<body>")>`, the key the base64
//!   after `whsec_`.
//!
//! The secret is Set Token's `signing_secret`: sealed, never shown or logged.

#[cfg(test)]
use std::collections::BTreeMap;

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine as _;
use wyrm_core::hex;
use wyrm_core::mac::hmac_sha256_of;
use wyrm_core::time::US_PER_S;
use wyrm_messenger::api::{Outbound, Sign};
use wyrm_messenger::model::{BotDef, Map};

use crate::decode;

/// The header of `hmac` when `signature_header` names none.
pub const DEFAULT_HEADER: &str = "X-Wyrm-Signature";
/// The name of the signing secret among the bot's secrets.
pub const SIGNING_SECRET: &str = "signing_secret";

wyrm_core::name_enum! {
    /// How a bot signs its requests.
    pub enum Signature as "webhook signature" {
        None => "none",
        Hmac => "hmac",
        Standard => "standard",
    }
}

wyrm_core::name_enum! {
    /// Headers the HTTP client writes itself or the receiver reads otherwise.
    enum Reserved as "reserved header" {
        Host => "host",
        ContentLength => "content-length",
        ContentType => "content-type",
        TransferEncoding => "transfer-encoding",
        Connection => "connection",
        Authorization => "authorization",
        Cookie => "cookie",
    }
}

/// `t=<ts>,v1=<hex>` over `<ts>.<body>`.
pub fn hmac_value(secret: &[u8], ts: u64, body: &[u8]) -> String {
    let mut data = format!("{ts}.").into_bytes();
    data.extend_from_slice(body);
    format!("t={ts},v1={}", hex::encode(hmac_sha256_of(secret, &data)))
}

/// `v1,<base64>` over `<id>.<ts>.<body>` (Standard Webhooks).
pub fn standard_value(key: &[u8], id: &str, ts: u64, body: &[u8]) -> String {
    let mut data = format!("{id}.{ts}.").into_bytes();
    data.extend_from_slice(body);
    format!("v1,{}", B64.encode(hmac_sha256_of(key, &data)))
}

/// The key of a Standard Webhooks secret: the base64 after `whsec_`.
fn standard_key(secret: &str) -> Option<Vec<u8>> {
    B64.decode(secret.strip_prefix("whsec_").unwrap_or(secret))
        .ok()
        .filter(|k| !k.is_empty())
}

/// [`wyrm_messenger::api::Extra::headers`] of the webhook link.
pub const HEADERS: Sign = headers;
/// [`wyrm_messenger::api::Extra::check_bot`] of the webhook link.
pub const CHECK_BOT: fn(&BotDef, Option<&str>, &Map) -> Result<(), String> = check_bot;

fn headers(o: &Outbound<'_>) -> Result<Vec<(String, String)>, String> {
    let how = decode::signature(o.fields);
    if how == Signature::None {
        return Ok(Vec::new());
    }
    let Some(secret) = decode::secret(o.secrets) else {
        return Err("signature: no signing secret (Set token: signing_secret)".into());
    };
    let ts = o.now_us / US_PER_S;
    Ok(match how {
        Signature::None => Vec::new(),
        Signature::Hmac => vec![(
            decode::header(o.fields).to_owned(),
            hmac_value(secret.as_bytes(), ts, o.body),
        )],
        Signature::Standard => {
            // the message's id: new for each attempt (the timestamp is in it)
            let mut seed = format!("{ts}.").into_bytes();
            seed.extend_from_slice(o.body);
            let digest = hex::sha256(&seed);
            let id = format!(
                "msg_{}",
                hex::encode(digest.get(..16).unwrap_or(&digest[..]))
            );
            let key = standard_key(secret)
                .ok_or("signing_secret: whsec_<base64> for standard signatures")?;
            let sig = standard_value(&key, &id, ts, o.body);
            vec![
                ("webhook-id".to_owned(), id),
                ("webhook-timestamp".to_owned(), ts.to_string()),
                ("webhook-signature".to_owned(), sig),
            ]
        }
    })
}

/// Add's and Edit's check: a header name the HTTP client does not write itself.
fn check_bot(def: &BotDef, _net: Option<&str>, _params: &Map) -> Result<(), String> {
    let h = decode::header(&def.more);
    let token = !h.is_empty()
        && h.len() <= 64
        && h.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    if !token {
        return Err("signature_header: a header name (letters, digits, - and _)".into());
    }
    if Reserved::from_name(&h.to_ascii_lowercase()).is_some()
        || h.to_ascii_lowercase().starts_with("webhook-")
    {
        return Err(format!("signature_header: {h} is not free to use"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "test code")]
    use super::*;

    fn fields(how: Signature) -> BTreeMap<String, String> {
        BTreeMap::from([("signature".to_owned(), how.name().to_owned())])
    }

    const BODY: &[u8] = br#"{"schema":"wyrm-message/1","text":"hi"}"#;

    #[test]
    fn the_hmac_header_of_a_fixed_vector() {
        // python3: hmac.new(b"whsec-test", b"1800000000." + BODY, hashlib.sha256).hexdigest()
        assert_eq!(
            hmac_value(b"whsec-test", 1_800_000_000, BODY),
            "t=1800000000,v1=9521bffe9d4f8aa59b6e210a0ebe82864f661522be46e090b0ea38e422be22e4"
        );
    }

    #[test]
    fn standard_webhooks_vector() {
        // the specification's own example
        let key = standard_key("whsec_MfKQ9r8GKYqrTwjUPD8ILPZIo2LaLaSw").unwrap();
        assert_eq!(
            standard_value(
                &key,
                "msg_p5jXN8AQM9LWM0D4loKWxJek",
                1_614_265_330,
                br#"{"test": 2432232314}"#
            ),
            "v1,g0hM9SsE+OTPJTGt/tmIKtSyZlE3uFJELVlNIOLJ1OE="
        );
    }

    #[test]
    fn headers_of_a_request() {
        let secrets = BTreeMap::from([(SIGNING_SECRET.to_owned(), "whsec-test".to_owned())]);
        let f = fields(Signature::Hmac);
        let o = Outbound {
            body: BODY,
            now_us: 1_800_000_000 * US_PER_S + 5,
            secrets: &secrets,
            fields: &f,
        };
        let h = headers(&o).unwrap();
        assert_eq!(h[0].0, DEFAULT_HEADER);
        assert!(h[0].1.ends_with("e422be22e4"));
        // no secret: refused (the bot stops rather than send unsigned)
        let none = BTreeMap::new();
        assert!(headers(&Outbound {
            secrets: &none,
            ..o
        })
        .is_err());
        // standard needs a base64 key
        let f = fields(Signature::Standard);
        assert!(headers(&Outbound { fields: &f, ..o }).is_err());
        let good = BTreeMap::from([(
            SIGNING_SECRET.to_owned(),
            "whsec_MfKQ9r8GKYqrTwjUPD8ILPZIo2LaLaSw".to_owned(),
        )]);
        let h = headers(&Outbound {
            fields: &f,
            secrets: &good,
            ..o
        })
        .unwrap();
        let names: Vec<&str> = h.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(
            names,
            ["webhook-id", "webhook-timestamp", "webhook-signature"]
        );
        assert_eq!(h[1].1, "1800000000");
        let key = standard_key("whsec_MfKQ9r8GKYqrTwjUPD8ILPZIo2LaLaSw").unwrap();
        assert_eq!(h[2].1, standard_value(&key, &h[0].1, 1_800_000_000, BODY));
    }
}
