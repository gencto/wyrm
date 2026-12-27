//! The pages the gateway itself shows in a browser: the consent page of a connector
//! ([`crate::oauth`]) and the words for a sign-in that has nowhere to return to. One shell in
//! the look of WYRM Studio: no script, nothing loaded from anywhere, no framing.

use axum::http::header::{HeaderValue, X_FRAME_OPTIONS};
use axum::http::header::{CACHE_CONTROL, CONTENT_SECURITY_POLICY, REFERRER_POLICY};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};

const CSS: &str = include_str!("pages.css");

/// The mark of WYRM.
const MARK: &str = "<svg viewBox=\"0 0 44 24\" fill=\"none\" stroke=\"currentColor\" \
stroke-width=\"2.6\" aria-hidden=\"true\"><circle cx=\"4\" cy=\"17\" r=\"3\"/>\
<circle cx=\"13\" cy=\"9\" r=\"3.5\"/><circle cx=\"23\" cy=\"6\" r=\"4\" fill=\"currentColor\"/>\
<circle cx=\"33\" cy=\"11\" r=\"3.5\"/><circle cx=\"40\" cy=\"20\" r=\"2.7\"/></svg>";

/// `s` as text or an attribute value of a page.
pub(crate) fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&#39;"),
            c => o.push(c),
        }
    }
    o
}

/// The document around `body`, which is HTML; `title` is text.
fn document(title: &str, body: &str) -> String {
    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
<title>{title} · WYRM</title><style>{CSS}</style></head><body><main>\
<div class=\"brand\">{MARK}<b>WYRM</b></div><section class=\"card\">{body}</section>\
</main></body></html>",
        title = esc(title),
    )
}

/// A page with `body`, which is HTML; `title` is text.
pub(crate) fn page(status: StatusCode, title: &str, body: &str) -> Response {
    let mut r = (status, Html(document(title, body))).into_response();
    let h = r.headers_mut();
    h.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert(X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    h.insert(REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    h.insert(
        CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(
            "default-src 'none'; style-src 'unsafe-inline'; frame-ancestors 'none'",
        ),
    );
    r
}

/// A page of plain words.
pub(crate) fn words(status: StatusCode, title: &str, text: &str) -> Response {
    let body = format!("<h1>{}</h1><p>{}</p>", esc(title), esc(text));
    page(status, title, &body)
}
