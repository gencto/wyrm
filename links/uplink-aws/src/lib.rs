//! `uplink-aws`: live values to AWS IoT Core over HTTPS (ADR 0035), on the uplink core
//! (`wyrm-uplink`, ADR 0074).
//!
//! Each flush is one `POST /topics/<topic>?qos=1` on the account's IoT endpoint, signed with
//! Signature V4 (service `iotdata`; the secret access key is set with ▸ Set password): a JSON
//! array of `{"key", "v", "q", "t"}`.
//!
//! A driver of `wyrmd` (`Portable<AwsLink>`), a process (`--features process`) or a WASM
//! component (`--features wasm`).

use wyrm_core::{TypeCode, Value};
use wyrm_history_sync::{sigv4, TargetError};
use wyrm_link_api::Host;
use wyrm_uplink::platform::{check_topic_part, f, text, Map, ParseError, Transport};
use wyrm_uplink::{Ctx, Def, Field, Lost, Platform, Up, Uplink, SEND_CHUNK};

/// The link's app.
pub type AwsLink = Uplink<Aws>;

/// The platform: nothing is kept per upstream.
pub struct Aws;

pub const FIELDS: &[Field] = &[
    f(
        "region",
        TypeCode::String,
        true,
        "Region",
        "",
        "eu-central-1",
    ),
    f(
        "access_key_id",
        TypeCode::String,
        true,
        "Access key ID",
        "The secret access key goes in with Set password.",
        "AKIA…",
    ),
    f(
        "topic",
        TypeCode::String,
        false,
        "Topic",
        "Where the samples go, one JSON array per flush (default wyrm/<site>).",
        "wyrm/site",
    ),
];

/// `POST /topics/<topic>?qos=1` with Signature V4 (service `iotdata`).
fn publish(up: &mut Up, host: &mut dyn Host, now: u64, body: &[u8]) -> Result<(), Lost> {
    let secret = up
        .secret(host)
        .ok_or_else(|| Lost::Fatal("no secret".into()))?;
    let Up { http, def, .. } = up;
    let Some(http) = http.as_mut() else {
        return Err(Lost::Reconnect("no connection".into()));
    };
    let date = sigv4::amz_date(now);
    let host_header = http.host_header();
    let path = format!(
        "/topics/{}",
        wyrm_core::weburl::percent_encode(def.str("topic"))
    );
    let payload_hash = wyrm_core::hex::sha256_hex(body);
    let signed = [
        ("host", host_header.as_str()),
        ("x-amz-content-sha256", payload_hash.as_str()),
        ("x-amz-date", date.as_str()),
    ];
    let auth = sigv4::authorization(
        &sigv4::Signing {
            access_key: def.str("access_key_id"),
            secret_key: &secret,
            region: def.str("region"),
            service: "iotdata",
            amz_date: &date,
        },
        "POST",
        &path,
        "qos=1",
        &signed,
        body,
    );
    let headers = [
        ("Authorization", auth.as_str()),
        ("Content-Type", "application/json"),
        ("x-amz-content-sha256", payload_hash.as_str()),
        ("x-amz-date", date.as_str()),
    ];
    let r = http
        .request(host, "POST", &format!("{path}?qos=1"), &headers, body)
        .map_err(|e| match e {
            TargetError::Fatal(m) => Lost::Fatal(m),
            other => Lost::Reconnect(other.message().to_owned()),
        })?;
    match r.status {
        200..=299 => Ok(()),
        401 | 403 => Err(Lost::Fatal(format!("aws: {} {}", r.status, r.text(200)))),
        _ => Err(Lost::Reconnect(format!(
            "aws: {} {}",
            r.status,
            r.text(200)
        ))),
    }
}

impl Platform for Aws {
    const NAME: &'static str = "uplink-aws";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");
    const KIND: &'static str = "aws";
    const DISPLAY: &'static str = "AWS IoT Core";
    const SECRET_ABOUT: &'static str = "The secret access key of `access_key_id`.";
    const NEEDS_SECRET: bool = true;
    const TRANSPORT: Transport = Transport::Http;
    const FIELDS: &'static [&'static [Field]] = &[FIELDS];
    const URL_HINT: &'static str = "https://<endpoint>-ats.iot.<region>.amazonaws.com:8443";
    type Link = ();

    fn parse(
        m: &Map,
        site: Option<&str>,
        extra: &mut Map,
        _url: &mut Option<String>,
    ) -> Result<(), ParseError> {
        let region = text(m, "region")?.ok_or(ParseError::Required("region"))?;
        let key = text(m, "access_key_id")?.ok_or(ParseError::Required("access_key_id"))?;
        if !region
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return Err(ParseError::Takes {
                field: "region",
                takes: "letters, digits and -",
            });
        }
        if !key.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return Err(ParseError::Takes {
                field: "access_key_id",
                takes: "letters and digits",
            });
        }
        extra.insert("region".into(), Value::Str(region));
        extra.insert("access_key_id".into(), Value::Str(key));
        let topic = match text(m, "topic")? {
            Some(t) => t,
            None => format!("wyrm/{}", site.ok_or(ParseError::NeedsSite("topic"))?),
        };
        check_topic_part(&topic, "topic")?;
        extra.insert("topic".into(), Value::Str(topic));
        Ok(())
    }

    fn new(_def: &Def, _ctx: Ctx<'_>) -> Self {
        Aws
    }

    fn flush(
        &mut self,
        up: &mut Up,
        host: &mut dyn Host,
        now: u64,
        _ctx: Ctx<'_>,
        _link: &(),
    ) -> Result<(), Lost> {
        let mut sends = 0;
        while !up.queue.is_empty() && sends < 2 {
            let (body, n) = up.json_batch(SEND_CHUNK);
            publish(up, host, now, body.as_bytes())?;
            up.published += n;
            up.last_publish = now;
            sends += 1;
        }
        Ok(())
    }

    fn probe(&mut self, up: &mut Up, host: &mut dyn Host, now: u64) -> Result<String, Lost> {
        publish(up, host, now, b"[]")?;
        Ok(format!(
            "published an empty batch to {}",
            up.def.str("topic")
        ))
    }
}

// Only on wasm32: natively the exports would be bare global symbols.
#[cfg(all(feature = "wasm", target_arch = "wasm32"))]
wyrm_link_guest::export!(AwsLink);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_endpoint_is_https_and_the_topic_follows_the_site() {
        let aws: Map = [
            (
                "url",
                Value::from("https://abc-ats.iot.eu-central-1.amazonaws.com"),
            ),
            ("region", Value::from("eu-central-1")),
            ("access_key_id", Value::from("AKIAXXXX")),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v))
        .collect();
        let a = Def::parse::<Aws>("aws", &aws, Some("s"), None, false).unwrap();
        assert_eq!(a.endpoint().port, 8443);
        assert_eq!(a.str("topic"), "wyrm/s");
        assert!(
            Def::parse::<Aws>("aws", &aws, None, None, false).is_err(),
            "no site, no topic"
        );
    }
}
