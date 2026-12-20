//! The typed readers of what `wyr` reads back from the broker that is no tree
//! node's meta (docs/rust-rules.md rule 7): a flow's `~val` and the answer of
//! the engine's `validate`. Each field is taken by name into its type; a value
//! of the wrong type is refused with the field's name, never read as a default.

use wyrm_core::decode::{DecodeError, Record};
use wyrm_core::Value;

/// A flow's `~val` (`dataflows/<id>`), the fields `wyr flow` shows.
#[derive(Debug)]
pub(crate) struct FlowVal {
    /// The engine's state code: 0 running, 1 stopped, 2 error.
    pub state: Option<u64>,
    pub version: Option<Value>,
    pub error: Option<String>,
}

pub(crate) fn flow_val(v: Value) -> Result<FlowVal, DecodeError> {
    let mut r = Record::new(v)?;
    Ok(FlowVal {
        state: r.opt("state")?,
        version: r.any("version"),
        error: r.opt("error")?,
    })
}

/// The answer of `dataflows ▸ validate`: `{ok}` or `{ok: false, error}`.
#[derive(Debug)]
pub(crate) struct Validated {
    pub ok: bool,
    pub error: Option<String>,
}

pub(crate) fn validated(v: Value) -> Result<Validated, DecodeError> {
    let mut r = Record::new(v)?;
    Ok(Validated {
        ok: r.or("ok", false)?,
        error: r.opt("error")?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn map(kv: &[(&str, Value)]) -> Value {
        Value::Map(
            kv.iter()
                .map(|(k, v)| ((*k).to_owned(), v.clone()))
                .collect::<BTreeMap<_, _>>(),
        )
    }

    #[test]
    fn a_field_of_the_wrong_type_is_refused_with_its_name() {
        let v = flow_val(map(&[("state", Value::UInt(2)), ("error", "boom".into())])).unwrap();
        assert_eq!((v.state, v.error.as_deref()), (Some(2), Some("boom")));
        let e = flow_val(map(&[("state", "running".into())])).unwrap_err();
        assert_eq!(e.path, "state");
        let e = validated(map(&[("ok", Value::UInt(1))])).unwrap_err();
        assert_eq!(e.path, "ok");
        assert!(!validated(map(&[])).unwrap().ok);
    }
}
