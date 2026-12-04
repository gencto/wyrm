//! The value a sample carries between blocks ([`crate::nodes::Msg::v`], issue #160).
//!
//! A list or a map (a table, an object, an array) is shared: the edges of one output, the
//! probe's last sample of each port (`watch`, spec 06 0.2.18), a block's last input and its
//! last output all hold the one value. It is copied only where a holder changes it
//! ([`Payload::make_mut`]) or takes it apart ([`Payload::into_value`]) while another holder
//! keeps it, so a block that changes its input never changes what a sibling edge got.
//!
//! A scalar (a number, a text, bytes) is held in place: sharing it would cost an allocation
//! per sample that copying it does not, and the pure blocks send one new number per sample.

use std::fmt;
use std::ops::Deref;
use std::sync::Arc;
use wyrm_core::Value;

/// A sample's value: a list or a map shared, any other value in place. Reads go through
/// [`Deref`] to [`Value`]; equality is the values' (two payloads that hold equal values are
/// equal, shared or not).
pub struct Payload(Repr);

enum Repr {
    Here(Value),
    Shared(Arc<Value>),
}

/// About what `v` holds in memory, in bytes, counted up to `stop` (the walk ends there):
/// each value's own place, a text's and bytes' content, a map key and a map entry's
/// overhead. An estimate for bounds (an inbox's bytes, #254), not an exact figure. No
/// allocation. A list or a map deeper than a wire value may nest (32, spec README rule 6)
/// is not walked: it weighs `stop`, so a bound never takes it for less than it holds.
pub fn weight(v: &Value, stop: usize) -> usize {
    let mut total = 0;
    add_weight(v, stop, 0, &mut total);
    total
}

fn add_weight(v: &Value, stop: usize, depth: usize, total: &mut usize) {
    const NODE: usize = std::mem::size_of::<Value>();
    // a BTreeMap entry: the key's place and the tree's share per entry, roughly
    const ENTRY: usize = std::mem::size_of::<String>() + 16;
    const DEPTH: usize = 32;
    *total = total.saturating_add(NODE);
    match v {
        Value::Str(s) => *total = total.saturating_add(s.len()),
        Value::Bytes(b) => *total = total.saturating_add(b.len()),
        Value::Array(a) if depth < DEPTH => {
            for e in a {
                if *total >= stop {
                    return;
                }
                add_weight(e, stop, depth + 1, total);
            }
        }
        Value::Map(m) if depth < DEPTH => {
            for (k, e) in m {
                if *total >= stop {
                    return;
                }
                *total = total.saturating_add(ENTRY + k.len());
                add_weight(e, stop, depth + 1, total);
            }
        }
        Value::Array(a) if !a.is_empty() => *total = (*total).max(stop),
        Value::Map(m) if !m.is_empty() => *total = (*total).max(stop),
        _ => {}
    }
}

impl Payload {
    /// `v` as a payload: shared when it is a list or a map.
    pub fn new(v: Value) -> Self {
        match v {
            Value::Array(_) | Value::Map(_) => Self(Repr::Shared(Arc::new(v))),
            v => Self(Repr::Here(v)),
        }
    }

    /// The value, read in place (shared or not): what [`Deref`] gives too.
    pub fn get(&self) -> &Value {
        match &self.0 {
            Repr::Here(v) => v,
            Repr::Shared(v) => v,
        }
    }

    /// The value itself: moved out when no one else holds it, else a copy.
    pub fn into_value(self) -> Value {
        match self.0 {
            Repr::Here(v) => v,
            Repr::Shared(v) => Arc::unwrap_or_clone(v),
        }
    }

    /// The value to change in place: copied first when another holder shares it.
    pub fn make_mut(&mut self) -> &mut Value {
        match &mut self.0 {
            Repr::Here(v) => v,
            Repr::Shared(v) => Arc::make_mut(v),
        }
    }

    /// Whether `self` and `other` are one value in memory (not only equal ones).
    pub fn shares(&self, other: &Payload) -> bool {
        match (&self.0, &other.0) {
            (Repr::Shared(a), Repr::Shared(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl Clone for Payload {
    /// A shared value is not copied; a scalar is.
    fn clone(&self) -> Self {
        Self(match &self.0 {
            Repr::Here(v) => Repr::Here(v.clone()),
            Repr::Shared(v) => Repr::Shared(Arc::clone(v)),
        })
    }

    /// A text or bytes in place over a text or bytes in place is written into the buffer
    /// `self` holds (no allocation while it is large enough); any other value is a
    /// [`Clone::clone`]. (`Value`'s own `clone_from` is the derived one and reuses nothing.)
    fn clone_from(&mut self, source: &Self) {
        match (&mut self.0, &source.0) {
            (Repr::Here(Value::Str(a)), Repr::Here(Value::Str(b))) => a.clone_from(b),
            (Repr::Here(Value::Bytes(a)), Repr::Here(Value::Bytes(b))) => a.clone_from(b),
            _ => *self = source.clone(),
        }
    }
}

impl Default for Payload {
    fn default() -> Self {
        Self(Repr::Here(Value::Null))
    }
}

impl Deref for Payload {
    type Target = Value;

    fn deref(&self) -> &Value {
        self.get()
    }
}

impl AsRef<Value> for Payload {
    fn as_ref(&self) -> &Value {
        self.get()
    }
}

impl From<Value> for Payload {
    fn from(v: Value) -> Self {
        Self::new(v)
    }
}

impl From<Payload> for Value {
    fn from(p: Payload) -> Self {
        p.into_value()
    }
}

impl PartialEq for Payload {
    fn eq(&self, other: &Self) -> bool {
        self.get() == other.get()
    }
}

impl PartialEq<Value> for Payload {
    fn eq(&self, other: &Value) -> bool {
        self.get() == other
    }
}

impl fmt::Debug for Payload {
    /// As the value: a payload prints as the [`Value`] it holds.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.get().fmt(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn table() -> Value {
        Value::Map(BTreeMap::from([(
            "rows".to_owned(),
            Value::Array(vec![Value::UInt(1), Value::UInt(2)]),
        )]))
    }

    #[test]
    fn a_list_or_a_map_is_shared_a_scalar_is_not() {
        let a = Payload::new(table());
        let b = a.clone();
        assert!(a.shares(&b));
        assert_eq!(a, b);
        let n = Payload::new(Value::Float(1.0));
        assert!(!n.shares(&n.clone()));
        assert_eq!(n, Value::Float(1.0));
    }

    #[test]
    fn a_change_copies_only_a_shared_value() {
        let a = Payload::new(table());
        let mut b = a.clone();
        if let Value::Map(m) = b.make_mut() {
            m.insert("x".to_owned(), Value::Null);
        }
        assert!(!a.shares(&b));
        assert_eq!(a, table());
        assert_ne!(a, b);
        // the only holder changes it in place
        let mut c = Payload::new(table());
        let before = c.get() as *const Value;
        c.make_mut();
        assert_eq!(before, c.get() as *const Value);
    }

    /// Issue #160: the doc said a text in place reused its buffer, but it called `Value`'s
    /// derived `clone_from`, which allocates a new one.
    #[test]
    fn clone_from_writes_a_text_into_the_buffer_it_holds() {
        let mut a = Payload::new(Value::Str(String::with_capacity(64)));
        let Value::Str(s) = a.get() else {
            panic!("{a:?}")
        };
        let before = s.as_ptr();
        a.clone_from(&Payload::new(Value::Str("a longer text".into())));
        match a.get() {
            Value::Str(s) => {
                assert_eq!(s, "a longer text");
                assert_eq!(s.as_ptr(), before, "the buffer was replaced");
            }
            v => panic!("{v:?}"),
        }
        // other values are a clone: a table stays shared
        let t = Payload::new(table());
        a.clone_from(&t);
        assert!(a.shares(&t));
        let mut b = Payload::new(Value::Bytes(Vec::with_capacity(8)));
        b.clone_from(&Payload::new(Value::Bytes(vec![1, 2])));
        assert_eq!(b, Value::Bytes(vec![1, 2]));
    }

    #[test]
    fn into_value_moves_the_only_holder_and_copies_a_shared_one() {
        let a = Payload::new(table());
        let b = a.clone();
        assert_eq!(b.into_value(), table());
        assert_eq!(a.into_value(), table());
    }

    #[test]
    fn equality_is_the_values_and_debug_prints_the_value() {
        let nan = Payload::new(Value::Array(vec![Value::Float(f64::NAN)]));
        // one value in memory, but NaN is no equal of itself: as the values compare
        assert_ne!(nan, nan.clone());
        assert_eq!(
            format!("{:?}", Payload::new(table())),
            format!("{:?}", table())
        );
    }
}
