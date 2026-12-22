//! The one typed boundary of the Slack link (docs/rust-rules.md rule 7): the answers of the Web
//! API it reads. A field that is absent or of another type is none, and the others still count.

use serde_json::Value as Json;

/// A reply of any method: `{ok: true, …}` or `{ok: false, error}`.
pub(crate) struct Reply<'a> {
    pub ok: bool,
    pub error: Option<&'a str>,
}

/// The answer of `auth.test`: who the token is.
pub(crate) struct Me<'a> {
    pub user: &'a str,
    pub team: &'a str,
}

fn text<'a>(j: &'a Json, name: &str) -> Option<&'a str> {
    j.get(name)?.as_str()
}

pub(crate) fn reply(j: &Json) -> Reply<'_> {
    Reply {
        ok: j.get("ok").and_then(Json::as_bool) == Some(true),
        error: text(j, "error"),
    }
}

pub(crate) fn me(j: &Json) -> Me<'_> {
    Me {
        user: text(j, "user").unwrap_or_default(),
        team: text(j, "team").unwrap_or_default(),
    }
}

/// The `ts` of a posted message.
pub(crate) fn message_ts(j: &Json) -> Option<String> {
    text(j, "ts").map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_field_of_another_type_is_none_and_the_others_count() {
        let j = json!({"ok": 1, "error": "ratelimited", "user": "bot", "team": 7, "ts": 1.2});
        assert!(!reply(&j).ok);
        assert_eq!(reply(&j).error, Some("ratelimited"));
        assert_eq!((me(&j).user, me(&j).team), ("bot", ""));
        assert_eq!(message_ts(&j), None);
        // a body that is no map holds none of them
        for j in [json!(["ok"]), json!(true), Json::Null] {
            assert!(!reply(&j).ok && reply(&j).error.is_none());
            assert_eq!((me(&j).user, message_ts(&j)), ("", None));
        }
        assert!(reply(&json!({"ok": true})).ok);
    }
}
