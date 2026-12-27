//! Sign-ins through the browser in progress (ADR 0060 §4, RFC 8252). An attempt is made
//! by `start`, found again by the `state` the IdP returns, and ended by `exchange`:
//!
//! * the return address is one of two forms ([`Return::parse`]) or a viewer server an
//!   administrator told the gateway about (ADR 0078): no open redirect;
//! * the `state` of an attempt is taken once: a second callback with it finds nothing;
//! * the one-time code of a finished attempt lives 60 s, is bound to the attempt and to
//!   the client's PKCE verifier, and any try to exchange it ends the attempt (a replayed
//!   or guessed code gets nothing and burns it);
//! * everything is in memory and bounded: a restart, or a standby taking over, ends the
//!   attempts in progress and the person starts again.

use super::oidc::{same, Person};
use std::collections::HashMap;
use std::sync::Mutex;
use zeroize::Zeroizing;

/// The person has this long at the IdP.
pub(crate) const ATTEMPT_TTL_S: u64 = 600;
/// The one-time code of a native client.
pub(crate) const CODE_TTL_S: u64 = 60;
/// The one-time code under the consent page of `/oauth/authorize` (a person reads it).
pub(crate) const PAGE_CODE_TTL_S: u64 = 300;
const MAX_ATTEMPTS: usize = 1024;

/// Where a finished attempt returns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Return {
    /// `wyrm-studio://sso` (mobile, macOS).
    Scheme,
    /// `http://127.0.0.1:<port>/sso`, the port chosen by the client (Windows, Linux).
    Loopback(u16),
    /// The page of a viewer server (ADR 0078 §5): its record and the one of the record's
    /// names the browser is on. The address is made from the record at the callback
    /// ([`crate::Gateway::viewer_return`]).
    Viewer { id: String, name: String },
    /// The gateway's own sign-in page (`/oauth/authorize`): no redirect leaves it.
    Page,
}

impl Return {
    /// One of the two forms a native client may name, written exactly so; anything else
    /// (another host, another path, a query, `localhost`, a userinfo) is `None`.
    pub(crate) fn parse(s: &str) -> Option<Self> {
        if s == "wyrm-studio://sso" {
            return Some(Return::Scheme);
        }
        let port = wyrm_core::weburl::Url::parse(s).ok()?.port?;
        // the canonical text only: `:08080`, `:+80` and the like are not it
        (port >= 1024 && s == format!("http://127.0.0.1:{port}/sso"))
            .then_some(Return::Loopback(port))
    }

    /// The address of a native client the browser is sent to with the attempt and its
    /// one-time code; the other forms have none of their own.
    pub(crate) fn url(&self, attempt: &str, code: &str) -> Option<String> {
        let base = match self {
            Return::Scheme => "wyrm-studio://sso".to_owned(),
            Return::Loopback(port) => format!("http://127.0.0.1:{port}/sso"),
            Return::Viewer { .. } | Return::Page => return None,
        };
        with_code(&base, attempt, code)
    }
}

/// `base` with the attempt and its one-time code.
pub(crate) fn with_code(base: &str, attempt: &str, code: &str) -> Option<String> {
    let query = serde_urlencoded::to_string([("attempt", attempt), ("code", code)]).ok()?;
    Some(format!("{base}?{query}"))
}

/// What an attempt is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Purpose {
    /// A session; `device` is the device key the sign-in is on.
    Login { device: Option<String> },
    /// *Sign in as you to test* by the admin `by`: shows the claims, starts no session.
    Test { by: String },
    /// A fresh sign-in confirms the session `jti` of `user` (step-up).
    StepUp { user: String, jti: [u8; 16] },
    /// The gateway's own OAuth sign-in page: the authorize request as it came.
    OAuth { query: String },
}

/// Why an attempt gave no person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Failure {
    /// The person (or the IdP) ended it: the IdP's `error`.
    Cancelled(String),
    /// The IdP could not be reached.
    Unreachable(String),
    /// The IdP answered and the sign-in does not stand.
    Refused(String),
}

/// What a callback found.
pub(crate) type Outcome = Result<(Person, Option<Zeroizing<String>>), Failure>;

struct Attempt {
    method: String,
    purpose: Purpose,
    ret: Return,
    /// S256 of the client's PKCE verifier; empty for the gateway's own page.
    challenge: String,
    /// Taken by the callback.
    state: Option<String>,
    nonce: String,
    /// The gateway's PKCE verifier towards the IdP.
    verifier: Zeroizing<String>,
    exp: u64,
    done: Option<Done>,
}

struct Done {
    code: String,
    exp: u64,
    outcome: Outcome,
}

/// What `start` hands out.
pub(crate) struct Opened {
    pub attempt: String,
    pub state: String,
    pub nonce: String,
    pub verifier: Zeroizing<String>,
}

/// What a callback needs of its attempt.
pub(crate) struct Returned {
    pub attempt: String,
    pub method: String,
    pub nonce: String,
    pub verifier: Zeroizing<String>,
    pub fresh: bool,
}

/// A finished attempt, taken by its code.
pub(crate) struct Taken {
    pub method: String,
    pub purpose: Purpose,
    pub ret: Return,
    pub outcome: Outcome,
}

#[derive(Default)]
pub(crate) struct Attempts(Mutex<HashMap<String, Attempt>>);

fn random(n: usize) -> Option<String> {
    use base64::Engine;
    let mut b = vec![0u8; n];
    crate::rng::fill(&mut b).ok()?;
    Some(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b))
}

impl Attempts {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, Attempt>> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// A new attempt; `None` at [`MAX_ATTEMPTS`] or without randomness.
    pub(crate) fn open(
        &self,
        method: &str,
        purpose: Purpose,
        ret: Return,
        challenge: &str,
    ) -> Option<Opened> {
        let now = wyrm_core::clock::now_s();
        let mut m = self.lock();
        m.retain(|_, a| a.exp > now);
        if m.len() >= MAX_ATTEMPTS {
            return None;
        }
        let opened = Opened {
            attempt: random(16)?,
            state: random(32)?,
            nonce: random(32)?,
            verifier: Zeroizing::new(random(48)?),
        };
        m.insert(
            opened.attempt.clone(),
            Attempt {
                method: method.to_owned(),
                purpose,
                ret,
                challenge: challenge.to_owned(),
                state: Some(opened.state.clone()),
                nonce: opened.nonce.clone(),
                verifier: opened.verifier.clone(),
                exp: now + ATTEMPT_TTL_S,
                done: None,
            },
        );
        Some(opened)
    }

    /// The attempt of method `method` the IdP returned `state` for; its state is taken, so
    /// a second callback finds nothing. A state of another method's attempt finds nothing
    /// and leaves that attempt as it is (one issuer per method: no mix-up).
    pub(crate) fn returned(&self, method: &str, state: &str) -> Option<Returned> {
        let now = wyrm_core::clock::now_s();
        let mut m = self.lock();
        let (id, a) = m.iter_mut().find(|(_, a)| {
            a.exp > now && a.method == method && a.state.as_deref().is_some_and(|s| same(s, state))
        })?;
        a.state = None;
        Some(Returned {
            attempt: id.clone(),
            method: a.method.clone(),
            nonce: a.nonce.clone(),
            verifier: a.verifier.clone(),
            fresh: matches!(a.purpose, Purpose::StepUp { .. }),
        })
    }

    /// Keep what the callback found; the one-time code and where the browser goes.
    pub(crate) fn finish(&self, attempt: &str, outcome: Outcome) -> Option<(String, Return)> {
        let code = random(32)?;
        let mut m = self.lock();
        let a = m.get_mut(attempt)?;
        let ttl = if a.ret == Return::Page {
            PAGE_CODE_TTL_S
        } else {
            CODE_TTL_S
        };
        a.done = Some(Done {
            code: code.clone(),
            exp: wyrm_core::clock::now_s() + ttl,
            outcome,
        });
        Some((code, a.ret.clone()))
    }

    /// The authorize request of an attempt of the gateway's own page.
    pub(crate) fn page_query(&self, attempt: &str) -> Option<String> {
        match &self.lock().get(attempt)?.purpose {
            Purpose::OAuth { query } => Some(query.clone()),
            _ => None,
        }
    }

    /// The name the IdP gave for the person who signed in for the gateway's own page.
    pub(crate) fn page_person(&self, attempt: &str) -> Option<String> {
        let attempts = self.lock();
        let a = attempts.get(attempt)?;
        match (&a.purpose, a.done.as_ref()?.outcome.as_ref()) {
            (Purpose::OAuth { .. }, Ok((person, _))) => Some(person.name.clone()),
            _ => None,
        }
    }

    /// Forget `attempt`: nobody can exchange it.
    pub(crate) fn drop_attempt(&self, attempt: &str) {
        self.lock().remove(attempt);
    }

    /// End `attempt` with its `code` (and the verifier of the client that started it; the
    /// gateway's own page has none). The attempt is removed whatever was sent: a wrong
    /// code, a wrong verifier or a late one gets `None` and nothing is left to try again.
    pub(crate) fn take(&self, attempt: &str, code: &str, verifier: Option<&str>) -> Option<Taken> {
        let a = self.lock().remove(attempt)?;
        let done = a.done?;
        if wyrm_core::clock::now_s() >= done.exp || !same(&done.code, code) {
            return None;
        }
        let bound = match (&a.ret, verifier) {
            (Return::Page, None) => a.challenge.is_empty(),
            (Return::Page, Some(_)) | (_, None) => false,
            (_, Some(v)) => {
                (43..=128).contains(&v.len()) && same(&super::oidc::s256(v), &a.challenge)
            }
        };
        bound.then_some(Taken {
            method: a.method,
            purpose: a.purpose,
            ret: a.ret,
            outcome: done.outcome,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signin::oidc::s256;

    fn person() -> Person {
        Person {
            subject: "s".into(),
            name: "olena".into(),
            groups: vec![],
            auth_time: None,
            claims: vec![],
            mapped: Default::default(),
            attrs: None,
        }
    }

    /// The open-redirect threat: two return forms, written exactly.
    #[test]
    fn only_the_two_return_forms_are_accepted() {
        assert_eq!(Return::parse("wyrm-studio://sso"), Some(Return::Scheme));
        assert_eq!(
            Return::parse("http://127.0.0.1:49152/sso"),
            Some(Return::Loopback(49152))
        );
        for bad in [
            "https://evil.example/sso",
            "http://127.0.0.1:49152/sso?x=1",
            "http://127.0.0.1:49152/sso/",
            "http://127.0.0.1:49152/other",
            "http://127.0.0.1:80/sso",
            "http://127.0.0.1:049152/sso",
            "http://127.0.0.1:+8080/sso",
            "http://127.0.0.1:8080@evil.example/sso",
            "http://127.0.0.1.evil.example:8080/sso",
            "http://localhost:49152/sso",
            "http://[::1]:49152/sso",
            "wyrm-studio://sso/",
            "wyrm-studio://sso?next=https://evil.example",
            "wyrm-studio://other",
            "WYRM-STUDIO://sso",
            "",
        ] {
            assert_eq!(Return::parse(bad), None, "{bad}");
        }
        let u = Return::Loopback(49152).url("a1", "c1").unwrap();
        assert_eq!(u, "http://127.0.0.1:49152/sso?attempt=a1&code=c1");
        assert_eq!(Return::Page.url("a", "c"), None);
    }

    fn opened(a: &Attempts, verifier: &str) -> Opened {
        let purpose = Purpose::Login { device: None };
        a.open("entra", purpose, Return::Scheme, &s256(verifier))
            .unwrap()
    }

    /// Replay of the one-time code: one exchange, bound to the attempt and the verifier.
    #[test]
    fn the_one_time_code_is_single_use_and_bound() {
        let v = "v".repeat(43);
        let a = Attempts::default();
        let o = opened(&a, &v);
        let r = a.returned("entra", &o.state).unwrap();
        assert_eq!(r.attempt, o.attempt);
        assert!(
            a.returned("entra", &o.state).is_none(),
            "the state is taken"
        );
        let (code, ret) = a.finish(&o.attempt, Ok((person(), None))).unwrap();
        assert_eq!(ret, Return::Scheme);
        let t = a.take(&o.attempt, &code, Some(&v)).unwrap();
        assert_eq!(t.purpose, Purpose::Login { device: None });
        assert!(t.outcome.is_ok());
        assert!(a.take(&o.attempt, &code, Some(&v)).is_none(), "replayed");

        // a wrong verifier, a wrong code, another attempt's code: nothing, and it is burnt
        for (code_of, verifier) in [(0, "w".repeat(43)), (1, v.clone()), (2, v.clone())] {
            let o = opened(&a, &v);
            let other = opened(&a, &v);
            a.returned("entra", &o.state).unwrap();
            a.returned("entra", &other.state).unwrap();
            let (code, _) = a.finish(&o.attempt, Ok((person(), None))).unwrap();
            let (other_code, _) = a.finish(&other.attempt, Ok((person(), None))).unwrap();
            let sent = match code_of {
                0 => code.clone(),
                1 => "x".repeat(code.len()),
                _ => other_code,
            };
            assert!(a.take(&o.attempt, &sent, Some(&verifier)).is_none());
            assert!(a.take(&o.attempt, &code, Some(&v)).is_none(), "burnt");
        }
        // no verifier at all for a native client's attempt
        let o = opened(&a, &v);
        let (code, _) = a.finish(&o.attempt, Ok((person(), None))).unwrap();
        assert!(a.take(&o.attempt, &code, None).is_none());
        // not finished yet
        let o = opened(&a, &v);
        assert!(a.take(&o.attempt, "", Some(&v)).is_none());
    }

    /// IdP mix-up: a state returned to another method's callback finds no attempt and
    /// does not spend it.
    #[test]
    fn a_state_belongs_to_its_method() {
        let a = Attempts::default();
        let o = opened(&a, &"v".repeat(43));
        assert!(a.returned("other-idp", &o.state).is_none());
        assert!(a.returned("entra", "another state").is_none());
        assert!(a.returned("entra", &o.state).is_some());
    }

    #[test]
    fn attempts_are_bounded() {
        let a = Attempts::default();
        for _ in 0..MAX_ATTEMPTS {
            assert!(a
                .open("m", Purpose::Login { device: None }, Return::Scheme, "c")
                .is_some());
        }
        assert!(a
            .open("m", Purpose::Login { device: None }, Return::Scheme, "c")
            .is_none());
    }
}
