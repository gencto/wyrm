//! What a `wyrmd.json5` text says under a key, told without a JSON5 parser.
//!
//! The device puts `setup` and `seed.json` at fixed paths, and the broker reads them only
//! from where its configuration says. A configuration that does not name the path would
//! carry a file nobody takes, so the assembler refuses it. The device also reads the member
//! `site` of the outermost object (`site.sh`), and so does this crate ([`members`]). The
//! check reads tokens: comments and the content of strings never count as a key or a value.

/// What the check tells apart in the text.
#[derive(PartialEq, Eq)]
enum Token {
    /// A name without quotes: a key, `true`, a number.
    Word(String),
    /// A string in either kind of quotes, without them. `None` when it holds an escape:
    /// such a string is never taken for a key or a path.
    Text(Option<String>),
    Colon,
    /// `{` or `[`: one level deeper.
    Open,
    /// `}` or `]`: one level up.
    Close,
    /// Any other character outside strings and comments.
    Other,
}

/// Where a `//` comment ends in JSON5.
fn ends_line(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

fn tokens(text: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '/' if chars.peek() == Some(&'/') => {
                for c in chars.by_ref() {
                    if ends_line(c) {
                        break;
                    }
                }
            }
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                let mut star = false;
                for c in chars.by_ref() {
                    if star && c == '/' {
                        break;
                    }
                    star = c == '*';
                }
            }
            '"' | '\'' => {
                let mut content = Some(String::new());
                loop {
                    match chars.next() {
                        None => break,
                        Some(end) if end == c => break,
                        Some('\\') => {
                            chars.next();
                            content = None;
                        }
                        Some(other) => {
                            if let Some(content) = content.as_mut() {
                                content.push(other);
                            }
                        }
                    }
                }
                out.push(Token::Text(content));
            }
            ':' => out.push(Token::Colon),
            '{' | '[' => out.push(Token::Open),
            '}' | ']' => out.push(Token::Close),
            c if c.is_whitespace() => {}
            c if c.is_alphanumeric() || c == '_' || c == '$' => {
                let mut word = String::from(c);
                while let Some(next) = chars.peek() {
                    if next.is_alphanumeric() || *next == '_' || *next == '$' {
                        word.push(*next);
                        chars.next();
                    } else {
                        break;
                    }
                }
                out.push(Token::Word(word));
            }
            _ => out.push(Token::Other),
        }
    }
    out
}

/// `text` holds the member `key: "path"` of the section `section` (a member of the outermost
/// object): the keys bare or quoted, the path a string in either kind of quotes without an
/// escape. A comment does not count, nor does the same text inside a string or in another
/// object.
pub(crate) fn names(text: &str, section: &str, key: &str, path: &str) -> bool {
    let is = |t: Option<&Token>, name: &str| matches!(t, Some(Token::Word(k) | Token::Text(Some(k))) if k == name);
    let tokens = tokens(text);
    let mut depth = 0usize;
    // the level below the outermost object that is open is `section`
    let mut inside = false;
    for (i, token) in tokens.iter().enumerate() {
        let before = |n: usize| i.checked_sub(n).and_then(|at| tokens.get(at));
        match token {
            Token::Open => {
                if depth == 1 {
                    inside = before(1) == Some(&Token::Colon) && is(before(2), section);
                }
                depth = depth.saturating_add(1);
            }
            Token::Close => depth = depth.saturating_sub(1),
            Token::Colon if depth == 2 && inside && is(before(1), key) => {
                if matches!(tokens.get(i + 1), Some(Token::Text(Some(p))) if p == path) {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

/// The values of the members `key` of the outermost object of `text`, in their order, as
/// `site.sh` of the device reads them: a level is opened by `{` and by `[`, and only a member
/// one level deep counts. A value is `Some` when it is a string without an escape, `None`
/// otherwise (a number, an object, a string with an escape).
pub(crate) fn members(text: &str, key: &str) -> Vec<Option<String>> {
    let tokens = tokens(text);
    let mut depth = 0usize;
    let mut out = Vec::new();
    let mut before: Option<&Token> = None;
    let mut iter = tokens.iter().peekable();
    while let Some(token) = iter.next() {
        match token {
            Token::Open => depth = depth.saturating_add(1),
            Token::Close => depth = depth.saturating_sub(1),
            Token::Colon if depth == 1 => {
                let named =
                    matches!(before, Some(Token::Word(k) | Token::Text(Some(k))) if k == key);
                if named {
                    out.push(match iter.peek() {
                        Some(Token::Text(Some(value))) => Some(value.clone()),
                        _ => None,
                    });
                }
            }
            _ => {}
        }
        before = Some(token);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{members, names};

    #[test]
    fn members_of_the_outermost_object_only() {
        let text =
            "{ a: \"1\", b: { a: \"2\" }, c: [ { a: \"3\" } ], 'a': 4, \"a\": \"x\\ty\", a: '5' }";
        assert_eq!(
            members(text, "a"),
            [Some("1".to_owned()), None, None, Some("5".to_owned())]
        );
        assert!(members("a: \"1\"", "a").is_empty());
    }

    #[test]
    fn a_member_is_found_in_every_spelling() {
        for text in [
            r#"{ gateway: { setup_file: "/p" } }"#,
            r#"{ gateway: { setup_file:'/p' } }"#,
            r#"{ "gateway": { "setup_file" : "/p" } }"#,
            "{ gateway: {\n  // the hash\n  setup_file /* here */ : /* it */ \"/p\",\n} }",
            r#"{ note: "setup_file: '/x'", gateway: { 'setup_file': "/p" } }"#,
        ] {
            assert!(names(text, "gateway", "setup_file", "/p"), "{text}");
        }
    }

    #[test]
    fn a_member_of_another_section_is_not_the_one() {
        for text in [
            r#"{ packages: { setup_file: "/p" } }"#,
            r#"{ setup_file: "/p" }"#,
            r#"{ gateway: { mcp: { setup_file: "/p" } } }"#,
            r#"{ gateway: { }, packages: { setup_file: "/p" } }"#,
            r#"{ peers: { gateway: { setup_file: "/p" } } }"#,
            r#"{ gateway: "x", links: [{ setup_file: "/p" }] }"#,
        ] {
            assert!(!names(text, "gateway", "setup_file", "/p"), "{text}");
        }
        let text = r#"{ links: [{ a: 1 }], gateway: { mcp: { a: 1 }, setup_file: "/p" } }"#;
        assert!(names(text, "gateway", "setup_file", "/p"));
    }

    #[test]
    fn a_comment_or_a_string_is_no_member() {
        for text in [
            r#"{ gateway: { } }"#,
            r#"{ gateway: { setup_file: "/other" } }"#,
            r#"{ gateway: { setup_file: "/p/more" } }"#,
            r#"{ gateway: { my_setup_file: "/p" } }"#,
            "{ gateway: { // setup_file: \"/p\"\n } }",
            "{ gateway: { /* setup_file: \"/p\" */ } }",
            "{ gateway: { // off\r setup_fil: 1 } } // setup_file: \"/p\"",
            r#"{ note: "setup_file: '/p'" }"#,
            r#"{ note: 'setup_file: "/p"' }"#,
            r#"{ note: "\" setup_file: '/p'" }"#,
            r#"{ gateway: { setup_file: "\/p" } }"#,
            r#"{ gateway: { setup_file: /p } }"#,
            r#"{ gateway: { setup_file: ["/p"] } }"#,
            r#"{ gateway: { setup_file "/p" } }"#,
            "",
            "/* never closed setup_file: \"/p\"",
        ] {
            assert!(!names(text, "gateway", "setup_file", "/p"), "{text}");
        }
        // an unclosed string ends the text: what it holds is a string
        assert!(names(
            "{ gateway: { setup_file: \"/p",
            "gateway",
            "setup_file",
            "/p"
        ));
    }
}
