//! The JSON this crate reads back: what [`smtp::deliver`](crate::smtp::deliver) answered for
//! a sign-in, and the queued message [`mail::request`](crate::mail::request) made.

use serde_json::Value as Json;

/// The bot's `username` after a sign-in: `<login> at <server>`.
pub fn identity(me: &Json) -> String {
    format!(
        "{} at {}",
        me["user"].as_str().unwrap_or(""),
        me["server"].as_str().unwrap_or("")
    )
}

/// One queued message.
pub struct Queued {
    pub to: String,
    pub subject: String,
    pub text: String,
    pub html: bool,
}

pub fn queued(body: &Json) -> Queued {
    let field = |n: &str| body[n].as_str().unwrap_or_default().to_owned();
    Queued {
        to: field("to"),
        subject: field("subject"),
        text: field("text"),
        html: body["html"].as_bool().unwrap_or(false),
    }
}
