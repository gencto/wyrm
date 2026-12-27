//! A service token of Cloudflare Access (ADR 0080): what a program shows to pass the Access
//! application in front of a gateway's public name, as two headers on every request. It
//! opens the door only; the login at the gateway comes after it.

use crate::{decode, Error};
use wyrm_core::{Status, Value};
use zeroize::Zeroizing;

/// The environment variables of a service token.
pub const ACCESS_ID_ENV: &str = "WYR_ACCESS_ID";
pub const ACCESS_SECRET_ENV: &str = "WYR_ACCESS_SECRET";

const ID: &str = "CF-Access-Client-Id";
const SECRET: &str = "CF-Access-Client-Secret";
/// Longest ID or secret taken; Cloudflare's are under 80 characters.
const MAX: usize = 256;

/// A service token. No `Debug`: it holds the secret.
#[derive(Clone)]
pub struct AccessToken {
    id: Zeroizing<String>,
    secret: Zeroizing<String>,
}

/// `s` as a header value, also when it was copied from the dashboard as a whole header
/// (`CF-Access-Client-Id: …`). The message never repeats it.
fn part(name: &str, s: &str) -> Result<Zeroizing<String>, Error> {
    let s = s.trim();
    let s = match s.split_once(':') {
        Some((n, v)) if n.trim().eq_ignore_ascii_case(name) => v.trim(),
        _ => s,
    };
    if s.is_empty() || s.len() > MAX || !s.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(Error::Transport(format!(
            "Cloudflare Access service token: no valid {name}"
        )));
    }
    Ok(Zeroizing::new(s.to_owned()))
}

impl AccessToken {
    /// From the client ID and the client secret Cloudflare showed.
    pub fn new(id: &str, secret: &str) -> Result<Self, Error> {
        Ok(Self {
            id: part(ID, id)?,
            secret: part(SECRET, secret)?,
        })
    }

    /// From [`ACCESS_ID_ENV`] and [`ACCESS_SECRET_ENV`]; `None` when neither is set. An
    /// empty one and a placeholder Claude Desktop left unfilled (`${user_config.x}`) are
    /// not set.
    pub fn from_env() -> Result<Option<Self>, Error> {
        let get = |name| std::env::var(name).map(Zeroizing::new).ok();
        Self::given(get(ACCESS_ID_ENV), get(ACCESS_SECRET_ENV))
    }

    fn given(
        id: Option<Zeroizing<String>>,
        secret: Option<Zeroizing<String>>,
    ) -> Result<Option<Self>, Error> {
        let set = |v: &Zeroizing<String>| !v.trim().is_empty() && !v.trim().starts_with("${");
        match (id.filter(set), secret.filter(set)) {
            (None, None) => Ok(None),
            (Some(id), Some(secret)) => Self::new(&id, &secret).map(Some),
            _ => Err(Error::Transport(format!(
                "Cloudflare Access service token: set both {ACCESS_ID_ENV} and {ACCESS_SECRET_ENV}"
            ))),
        }
    }

    /// The two headers.
    pub(crate) fn headers(&self) -> [(&'static str, &str); 2] {
        [(ID, &self.id), (SECRET, &self.secret)]
    }
}

/// Why an answer is a refusal of Cloudflare Access and not one of the gateway's own: a
/// redirect to its log-in page, a refusal without the CBOR every one of a gateway has, or its
/// `access_required` (Access let the request through without vouching for it).
pub(crate) fn refusal(status: u16, head: &str, body: &Value, token: bool) -> Option<Error> {
    let header = |name: &str| {
        head.lines()
            .filter_map(|l| l.split_once(':'))
            .find(|(n, _)| n.trim().eq_ignore_ascii_case(name))
            .map(|(_, v)| v.trim())
    };
    let theirs = match status {
        300..=399 => header("location").is_some_and(|l| l.contains("/cdn-cgi/access/")),
        401 | 403 => {
            decode::code(body).as_deref() == Some("access_required")
                || (header("cf-ray").is_some()
                    && header("content-type") != Some("application/cbor"))
        }
        _ => false,
    };
    theirs.then(|| {
        Error::refused(
            Status::PermissionDenied,
            if token {
                "Cloudflare Access refused the service token: expired, a wrong ID or secret, or \
                 the application has no Service Auth policy with this token"
                    .to_owned()
            } else {
                format!(
                    "Cloudflare Access is in front of this gateway: make a service token and set \
                     {ACCESS_ID_ENV} and {ACCESS_SECRET_ENV}"
                )
            },
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn z(s: &str) -> Option<Zeroizing<String>> {
        Some(Zeroizing::new(s.to_owned()))
    }

    #[test]
    fn a_token_as_the_dashboard_shows_it() {
        let t = AccessToken::new(
            "CF-Access-Client-Id: 88bf.access",
            " cf-access-client-secret: s3 \n",
        )
        .unwrap();
        assert_eq!(t.headers(), [(ID, "88bf.access"), (SECRET, "s3")]);
        for bad in ["", " ", "a b", "a\r\nX-Evil: 1", "é"] {
            assert!(AccessToken::new(bad, "s").is_err(), "{bad:?}");
            let e = AccessToken::new("id", bad).err().unwrap().to_string();
            assert!(!e.contains("Evil"), "{e}");
        }
    }

    #[test]
    fn both_variables_or_none() {
        assert!(AccessToken::given(None, None).unwrap().is_none());
        assert!(AccessToken::given(z(""), z("${user_config.access_secret}"))
            .unwrap()
            .is_none());
        assert!(AccessToken::given(z("id"), z("s")).unwrap().is_some());
        assert!(AccessToken::given(z("id"), z("")).is_err());
        assert!(AccessToken::given(None, z("s")).is_err());
    }

    #[test]
    fn a_refusal_of_access_is_told_from_one_of_the_gateway() {
        let is = |st, head: &str, v: &Value| refusal(st, head, v, false).is_some();
        let page = "HTTP/1.1 302 Found\r\nLocation: https://acme.cloudflareaccess.com/cdn-cgi/access/login/x";
        assert!(is(302, page, &Value::Null));
        assert!(!is(302, "HTTP/1.1 302 Found\r\nLocation: /x", &Value::Null));
        let cf = "HTTP/1.1 403 Forbidden\r\nCF-RAY: 1-FRA";
        assert!(is(403, cf, &Value::Null));
        // as a real application answers (2026-12-27): a page in chunks, and the size of the
        // first one reads as a CBOR number
        let real = "HTTP/1.1 403 Forbidden\r\nContent-Type: text/html;charset=UTF-8\r\n\
                    Server: cloudflare\r\nCF-RAY: 1-FRA\r\nCf-Access-Domain: plant.example.com";
        assert!(is(403, real, &Value::UInt(10)));
        assert!(is(401, real, &Value::UInt(10)));
        let coded = |c: &str| Value::Map([("code".to_owned(), Value::from(c))].into());
        assert!(is(403, "HTTP/1.1 403 Forbidden", &coded("access_required")));
        // the gateway's own answers pass through Cloudflare too
        let own = "HTTP/1.1 403 Forbidden\r\ncontent-type: application/cbor\r\nCF-RAY: 1-FRA";
        assert!(!is(403, own, &coded("account_disabled")));
        assert!(!is(401, own, &Value::Null));
        assert!(!is(401, "HTTP/1.1 401 Unauthorized", &Value::Null));
    }
}
