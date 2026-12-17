//! The mail a message becomes: what the queue keeps ([`request`]: recipient, subject, text,
//! HTML or not) and the RFC 5322 message [`smtp`](crate::smtp) sends ([`message`]): UTF-8 body
//! in base64, the subject RFC 2047-encoded when it is not ASCII, `Auto-Submitted:
//! auto-generated` (RFC 3834) so that auto-replies stay away. Pure: the date and the id come in.

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine as _;
use serde_json::{json, Value as Json};
use wyrm_core::time::{civil_from_days, US_PER_DAY, US_PER_S};
use wyrm_messenger::api::{Body, Outgoing};
use wyrm_messenger::model::Format;
use wyrm_messenger::render::{self, escape, Escape};

/// The longest text of one message.
pub const TEXT_MAX: usize = 64 << 10;
/// A subject made from the text is cut here (RFC 5322 §2.1.1 lines of 78).
pub const SUBJECT_MAX: usize = 78;
/// The subject when a message has no title and no text.
pub const NO_SUBJECT: &str = "Message from WYRM";

/// The method of every message in the queue.
pub const SEND: &str = "send";

/// `(method, body)` of a message: [`SEND`] with `{to, subject, text, html}`.
pub fn request(m: &Outgoing) -> (String, Json) {
    let (text, format) = match &m.body {
        Body::Text { text, format } => (text.clone(), *format),
        Body::Photo {
            media,
            caption,
            format,
        } => (media_text(caption, media, *format, true), *format),
        Body::Document {
            media,
            caption,
            format,
        } => (media_text(caption, media, *format, false), *format),
        Body::Location { lat, lon } => (
            format!("{lat}, {lon}\n{}", map_url(*lat, *lon)),
            Format::Plain,
        ),
        Body::Blocks { text, .. } => (text.clone(), Format::Plain),
        // nothing else is a mail; the transport refuses an empty `to`
        Body::Raw { .. } | Body::Answer { .. } | Body::Leave => {
            return (SEND.into(), json!({}));
        }
    };
    let html = format == Format::Html;
    let mut text = render::cut(&text, TEXT_MAX);
    let links: Vec<_> = m.buttons.iter().flatten().filter(|b| b.is_url()).collect();
    for b in links {
        if html {
            text.push_str(&format!(
                "<p><a href=\"{}\">{}</a></p>",
                escape(&b.target, Escape::Html),
                escape(&b.label, Escape::Html)
            ));
        } else {
            text.push_str(&format!("\n{}: {}", b.label, b.target));
        }
    }
    let subject = m.title.clone().unwrap_or_else(|| subject_of(&text, html));
    (
        SEND.into(),
        json!({"to": m.chat, "subject": subject, "text": text, "html": html}),
    )
}

/// A map at a place (the fragment form: no query to write).
pub fn map_url(lat: f64, lon: f64) -> String {
    format!("https://www.openstreetmap.org/#map=16/{lat}/{lon}")
}

fn media_text(caption: &str, media: &str, format: Format, image: bool) -> String {
    if format == Format::Html {
        let url = escape(media, Escape::Html);
        if image {
            format!("<p>{caption}</p><p><img src=\"{url}\" alt=\"\"></p>")
        } else {
            format!("<p>{caption}</p><p><a href=\"{url}\">{url}</a></p>")
        }
    } else if caption.is_empty() {
        media.to_owned()
    } else {
        format!("{caption}\n\n{media}")
    }
}

/// The first line of the text with any markup taken out, cut to [`SUBJECT_MAX`].
pub fn subject_of(text: &str, html: bool) -> String {
    let plain = if html {
        // `&amp;` last: a value's own `&lt;` stays as it was
        strip_tags(text)
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&#39;", "'")
            .replace("&amp;", "&")
    } else {
        text.to_owned()
    };
    let line = plain
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or(NO_SUBJECT);
    render::cut(line, SUBJECT_MAX)
}

fn strip_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut inside = false;
    for c in s.chars() {
        match c {
            '<' => {
                inside = true;
                out.push('\n');
            }
            '>' => inside = false,
            c if !inside => out.push(c),
            _ => {}
        }
    }
    out
}

/// One header line's value: no control character can end it.
fn one_line(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .trim()
        .to_owned()
}

/// `Subject:`'s value: as it is when printable ASCII, else RFC 2047 `B` words of whole
/// characters, folded.
pub fn encode_subject(s: &str) -> String {
    let s = one_line(s);
    if s.bytes().all(|b| (0x20..0x7f).contains(&b)) {
        return s;
    }
    let mut words = Vec::new();
    let mut chunk = String::new();
    for c in s.chars() {
        // 45 bytes of UTF-8 are 60 of base64: one word stays under 76
        if chunk.len() + c.len_utf8() > 45 {
            words.push(format!("=?UTF-8?B?{}?=", B64.encode(chunk.as_bytes())));
            chunk.clear();
        }
        chunk.push(c);
    }
    if !chunk.is_empty() {
        words.push(format!("=?UTF-8?B?{}?=", B64.encode(chunk.as_bytes())));
    }
    words.join("\r\n ")
}

/// RFC 5322's name of a weekday, day 0 (1970-01-01) a Thursday.
fn weekday(days: u64) -> &'static str {
    match days % 7 {
        0 => "Thu",
        1 => "Fri",
        2 => "Sat",
        3 => "Sun",
        4 => "Mon",
        5 => "Tue",
        _ => "Wed",
    }
}

/// RFC 5322's name of a month, 1–12.
fn month(m: u32) -> &'static str {
    match m {
        1 => "Jan",
        2 => "Feb",
        3 => "Mar",
        4 => "Apr",
        5 => "May",
        6 => "Jun",
        7 => "Jul",
        8 => "Aug",
        9 => "Sep",
        10 => "Oct",
        11 => "Nov",
        _ => "Dec",
    }
}

/// RFC 5322 `Date:` of UTC microseconds (`Wed, 16 Dec 2026 11:39:20 +0000`).
pub fn date(us: u64) -> String {
    let days = us / US_PER_DAY;
    let secs = (us % US_PER_DAY) / US_PER_S;
    let (y, m, d) = civil_from_days(i64::try_from(days).unwrap_or(0));
    let (wd, mon) = (weekday(days), month(m));
    format!(
        "{wd}, {d:02} {mon} {y} {:02}:{:02}:{:02} +0000",
        secs / 3600,
        (secs / 60) % 60,
        secs % 60
    )
}

/// What a message is made of.
pub struct Parts<'a> {
    pub from: &'a str,
    pub to: &'a str,
    pub subject: &'a str,
    pub text: &'a str,
    pub html: bool,
    /// [`date`] of the send.
    pub date: &'a str,
    /// `Message-ID` without the brackets (`<hex>@<domain of from>`).
    pub id: &'a str,
}

/// The message as SMTP `DATA` carries it, without the final `.`: CRLF lines, dot-stuffed.
pub fn message(p: &Parts<'_>) -> Vec<u8> {
    let kind = if p.html { "text/html" } else { "text/plain" };
    let mut out = String::new();
    for (k, v) in [
        ("Date", p.date.to_owned()),
        ("From", one_line(p.from)),
        ("To", one_line(p.to)),
        ("Subject", encode_subject(p.subject)),
        ("Message-ID", format!("<{}>", one_line(p.id))),
        ("MIME-Version", "1.0".to_owned()),
        ("Auto-Submitted", "auto-generated".to_owned()),
        ("Content-Type", format!("{kind}; charset=utf-8")),
        ("Content-Transfer-Encoding", "base64".to_owned()),
    ] {
        out.push_str(&format!("{k}: {v}\r\n"));
    }
    out.push_str("\r\n");
    let body = B64.encode(
        p.text
            .replace("\r\n", "\n")
            .replace('\n', "\r\n")
            .as_bytes(),
    );
    for line in body.as_bytes().chunks(76) {
        out.push_str(&String::from_utf8_lossy(line));
        out.push_str("\r\n");
    }
    // base64 and header lines never start with a dot; stuff one anyway (RFC 5321 §4.5.2)
    out.split("\r\n")
        .map(|l| {
            if l.starts_with('.') {
                format!(".{l}")
            } else {
                l.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\r\n")
        .into_bytes()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "test code")]
    use super::*;
    use wyrm_messenger::model::Button;

    #[test]
    fn requests() {
        let mut o = Outgoing::text("ops@example.com", "Boiler 2 is hot\n91 °C", "t");
        let (m, b) = request(&o);
        assert_eq!(m, SEND);
        assert_eq!(b["subject"], "Boiler 2 is hot");
        assert_eq!(b["html"], false);
        o.title = Some("Alarm".into());
        o.buttons = vec![vec![Button {
            label: "Trend".into(),
            target: "https://studio.example/t?a=1&b=2".into(),
        }]];
        o.body = Body::Text {
            text: "<b>91</b> °C".into(),
            format: Format::Html,
        };
        let (_, b) = request(&o);
        assert_eq!(b["subject"], "Alarm");
        assert_eq!(b["html"], true);
        assert!(b["text"]
            .as_str()
            .unwrap()
            .ends_with("<p><a href=\"https://studio.example/t?a=1&amp;b=2\">Trend</a></p>"));
        assert_eq!(subject_of("<h1>Hot</h1><p>x</p>", true), "Hot");
        assert_eq!(
            subject_of("<p>Boiler &quot;A&quot; &amp;lt; B</p>", true),
            "Boiler \"A\" &lt; B"
        );
        // a filled-in target or media stays inside its attribute
        let odd = "https://studio.example/\" title=\"x' y='z";
        let kept = "\"https://studio.example/&quot; title=&quot;x&#39; y=&#39;z\"";
        o.buttons[0][0].target = odd.into();
        let (_, b) = request(&o);
        assert!(b["text"]
            .as_str()
            .unwrap()
            .contains(&format!("<a href={kept}>")));
        for image in [true, false] {
            let t = media_text("c", odd, Format::Html, image);
            let attr = if image { "src" } else { "href" };
            assert!(t.contains(&format!("{attr}={kept}")), "{t}");
        }
        assert_eq!(subject_of("", false), NO_SUBJECT);
    }

    #[test]
    fn headers_cannot_be_injected_and_unicode_is_encoded() {
        assert_eq!(encode_subject("a\r\nBcc: x@y.z"), "a  Bcc: x@y.z");
        let s = encode_subject("Котел 2: 91 °C");
        assert!(s.starts_with("=?UTF-8?B?"));
        assert!(s.lines().all(|l| l.trim_end().len() <= 76));
        let decoded: String = s
            .split("\r\n ")
            .map(|w| {
                let b = w.trim_start_matches("=?UTF-8?B?").trim_end_matches("?=");
                String::from_utf8(B64.decode(b).unwrap()).unwrap()
            })
            .collect();
        assert_eq!(decoded, "Котел 2: 91 °C");
    }

    #[test]
    fn dates() {
        // 2026-12-16 11:39:20 UTC, a Wednesday
        let us = 1_797_421_160u64 * US_PER_S;
        assert_eq!(date(us), "Wed, 16 Dec 2026 11:39:20 +0000");
        assert_eq!(date(0), "Thu, 01 Jan 1970 00:00:00 +0000");
    }

    #[test]
    fn a_message() {
        let m = message(&Parts {
            from: "plant@example.com",
            to: "ops@example.com",
            subject: "Hot",
            text: "line 1\n.line 2",
            html: false,
            date: "Thu, 01 Jan 1970 00:00:00 +0000",
            id: "ab12@example.com",
        });
        let m = String::from_utf8(m).unwrap();
        assert!(m.contains("From: plant@example.com\r\nTo: ops@example.com\r\nSubject: Hot\r\n"));
        assert!(m.contains("Message-ID: <ab12@example.com>\r\n"));
        assert!(m.contains("Content-Type: text/plain; charset=utf-8\r\n"));
        let body = m.split("\r\n\r\n").nth(1).unwrap().replace("\r\n", "");
        assert_eq!(B64.decode(body).unwrap(), b"line 1\r\n.line 2");
    }
}
