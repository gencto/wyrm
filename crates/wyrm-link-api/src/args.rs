//! Reading action arguments the way the SDK delivers them.

use wyrm_core::Value;

/// A value that is none of an enum argument's choices; `Display` names them.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("one of {}", .names.join(", "))]
pub struct NotAChoice {
    /// The choices, in the order the action's meta declares them.
    pub names: Vec<String>,
}

impl From<NotAChoice> for String {
    fn from(e: NotAChoice) -> Self {
        e.to_string()
    }
}

/// A typed enum argument (spec 02, `TypeCode::Enum`): the SDK checks it as an
/// index into the list the action's meta declares ([names], in that order),
/// so through an action it arrives as that index; a stored map, an import or
/// a hand-written plan may carry the name. `Ok(None)` when absent or null;
/// `Err` names the choices when the index is out of range or the name unknown.
///
/// One reading for every portable link (ADR 0023): a link that read only the
/// name refused every form Studio or the MCP connector sent (messenger
/// `format`, 2026-11-13; the scheduler's `confirm`, 2026-10-29).
pub fn enum_name<'a>(v: Option<&Value>, names: &[&'a str]) -> Result<Option<&'a str>, NotAChoice> {
    let bad = || NotAChoice {
        names: names.iter().map(|n| (*n).to_owned()).collect(),
    };
    let at = |i: u64| {
        usize::try_from(i)
            .ok()
            .and_then(|i| names.get(i).copied())
            .ok_or_else(bad)
    };
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(v @ (Value::UInt(_) | Value::Int(_) | Value::Float(_))) => v
            .to_int::<u64>()
            .ok()
            .ok_or_else(bad)
            .and_then(at)
            .map(Some),
        Some(Value::Str(s)) if s.trim().is_empty() => Ok(None),
        Some(Value::Str(s)) => names
            .iter()
            .copied()
            .find(|n| *n == s.trim())
            .map(Some)
            .ok_or_else(bad),
        Some(_) => Err(bad()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_or_name() {
        let n = ["html", "markdown", "plain"];
        assert_eq!(enum_name(Some(&Value::UInt(0)), &n), Ok(Some("html")));
        assert_eq!(enum_name(Some(&Value::Int(2)), &n), Ok(Some("plain")));
        assert_eq!(
            enum_name(Some(&Value::Float(1.0)), &n),
            Ok(Some("markdown"))
        );
        assert_eq!(
            enum_name(Some(&Value::Str("plain".into())), &n),
            Ok(Some("plain"))
        );
        assert_eq!(enum_name(None, &n), Ok(None));
        assert_eq!(enum_name(Some(&Value::Str(" ".into())), &n), Ok(None));
        let bad = Err(NotAChoice {
            names: n.iter().map(|n| (*n).to_owned()).collect(),
        });
        assert_eq!(
            enum_name(Some(&Value::UInt(3)), &n)
                .unwrap_err()
                .to_string(),
            "one of html, markdown, plain"
        );
        assert_eq!(enum_name(Some(&Value::UInt(3)), &n), bad);
        assert_eq!(enum_name(Some(&Value::Int(-1)), &n), bad);
        assert_eq!(enum_name(Some(&Value::Str("rich".into())), &n), bad);
        assert_eq!(enum_name(Some(&Value::Bool(true)), &n), bad);
    }
}
