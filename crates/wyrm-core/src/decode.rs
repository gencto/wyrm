//! Typed readers of a [`Value`] map that is no action's arguments: a stored
//! record, a payload between brokers, an answer of a gateway (typing audit
//! 2026-11-15, T3; docs/rust-rules.md rule 7).
//!
//! A crate's `decode.rs` turns such a map into its struct with a [`Record`]:
//! each field is taken by name into a Rust type through the same decoders as
//! the action arguments ([`ArgValue`]), so a value of the wrong type is refused
//! with the field's path (`steps[2].level: expected a number`), never read as a
//! default. Unlike an action's arguments, a name that no field takes is left:
//! a newer writer may add a field that an older reader does not know.

use crate::args::{ArgValue, Fault};
use crate::value::Value;
use std::collections::BTreeMap;
use std::fmt;

/// A refused field: where it is (`steps[2].level`, empty for the whole value)
/// and why.
#[derive(Debug, Clone, PartialEq)]
pub struct DecodeError {
    pub path: String,
    pub fault: Fault,
}

impl DecodeError {
    pub fn new(path: impl Into<String>, fault: Fault) -> Self {
        Self {
            path: path.into(),
            fault,
        }
    }
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.path.is_empty() {
            true => write!(f, "{}", self.fault),
            false => write!(f, "{}: {}", self.path, self.fault),
        }
    }
}

impl std::error::Error for DecodeError {}

/// `name` below `path`.
fn join(path: &str, name: &str) -> String {
    match path.is_empty() {
        true => name.to_owned(),
        false => format!("{path}.{name}"),
    }
}

/// One map while a struct takes its fields out of it.
#[derive(Debug, Default)]
pub struct Record {
    map: BTreeMap<String, Value>,
    path: String,
}

impl Record {
    /// The map `v`; anything else is refused.
    pub fn new(v: Value) -> Result<Self, DecodeError> {
        Self::at(String::new(), v)
    }

    /// The map `v`, its errors under `path` (`plan`, `rows[3]`).
    pub fn at(path: impl Into<String>, v: Value) -> Result<Self, DecodeError> {
        let path = path.into();
        match v {
            Value::Map(map) => Ok(Self { map, path }),
            _ => Err(DecodeError::new(path, Fault::Type("a map"))),
        }
    }

    /// A map that is already one.
    pub fn of(map: BTreeMap<String, Value>) -> Self {
        Self {
            map,
            path: String::new(),
        }
    }

    /// Where a field `name` of this map is.
    pub fn path_of(&self, name: &str) -> String {
        join(&self.path, name)
    }

    /// The field is there and not `null`.
    pub fn has(&self, name: &str) -> bool {
        self.map
            .get(name)
            .is_some_and(|v| !matches!(v, Value::Null))
    }

    /// The value of `name` as it is, `null` included; `None` when absent.
    pub fn present(&mut self, name: &str) -> Option<Value> {
        self.map.remove(name)
    }

    /// The value of `name`, any type; absent and `null` are `None`.
    pub fn any(&mut self, name: &str) -> Option<Value> {
        self.map.remove(name).filter(|v| !matches!(v, Value::Null))
    }

    /// The field `name` through `f`; absent and `null` are `None`.
    pub fn opt_with<T>(
        &mut self,
        name: &str,
        f: impl FnOnce(&mut Value) -> Result<T, Fault>,
    ) -> Result<Option<T>, DecodeError> {
        match self.any(name) {
            None => Ok(None),
            Some(mut v) => f(&mut v)
                .map(Some)
                .map_err(|fault| DecodeError::new(self.path_of(name), fault)),
        }
    }

    /// The field `name` through `f`; absent and `null` are refused.
    pub fn req_with<T>(
        &mut self,
        name: &str,
        f: impl FnOnce(&mut Value) -> Result<T, Fault>,
    ) -> Result<T, DecodeError> {
        self.opt_with(name, f)?
            .ok_or_else(|| DecodeError::new(self.path_of(name), Fault::Missing))
    }

    /// The field `name` as a `T`; absent and `null` are `None`.
    pub fn opt<T: ArgValue>(&mut self, name: &str) -> Result<Option<T>, DecodeError> {
        self.opt_with(name, T::from_value)
    }

    /// The field `name` as a `T`; absent and `null` are refused.
    pub fn req<T: ArgValue>(&mut self, name: &str) -> Result<T, DecodeError> {
        self.req_with(name, T::from_value)
    }

    /// The field `name` as a `T`; absent and `null` are `default`.
    pub fn or<T: ArgValue>(&mut self, name: &str, default: T) -> Result<T, DecodeError> {
        Ok(self.opt(name)?.unwrap_or(default))
    }

    /// The field `name` as a map read by `f`; absent and `null` are `None`.
    pub fn opt_record<T>(
        &mut self,
        name: &str,
        f: impl FnOnce(Record) -> Result<T, DecodeError>,
    ) -> Result<Option<T>, DecodeError> {
        let path = self.path_of(name);
        match self.any(name) {
            None => Ok(None),
            Some(v) => f(Record::at(path, v)?).map(Some),
        }
    }

    /// The field `name` as a list, each element through `f` with its path
    /// (`rows[3]`); absent and `null` are `None`.
    pub fn opt_list<T>(
        &mut self,
        name: &str,
        f: impl FnMut(String, Value) -> Result<T, DecodeError>,
    ) -> Result<Option<Vec<T>>, DecodeError> {
        let path = self.path_of(name);
        match self.any(name) {
            None => Ok(None),
            Some(v) => list(&path, v, f).map(Some),
        }
    }

    /// The field `name` as a list, each element through `f`; absent and `null`
    /// are the empty list.
    pub fn list<T>(
        &mut self,
        name: &str,
        f: impl FnMut(String, Value) -> Result<T, DecodeError>,
    ) -> Result<Vec<T>, DecodeError> {
        let path = self.path_of(name);
        match self.any(name) {
            None => Ok(Vec::new()),
            Some(v) => list(&path, v, f),
        }
    }

    /// The field `name` as a list of maps, each read by `f`; absent and `null`
    /// are the empty list.
    pub fn records<T>(
        &mut self,
        name: &str,
        mut f: impl FnMut(Record) -> Result<T, DecodeError>,
    ) -> Result<Vec<T>, DecodeError> {
        self.list(name, |path, v| f(Record::at(path, v)?))
    }

    /// The field `name` as a list of `T`; absent and `null` are the empty list.
    pub fn items<T: ArgValue>(&mut self, name: &str) -> Result<Vec<T>, DecodeError> {
        self.list(name, |path, v| item(&path, v))
    }

    /// The field `name` as a map of `T` by name; absent and `null` are the
    /// empty map.
    pub fn entries<T: ArgValue>(&mut self, name: &str) -> Result<BTreeMap<String, T>, DecodeError> {
        let path = self.path_of(name);
        match self.any(name) {
            None => Ok(BTreeMap::new()),
            Some(Value::Map(m)) => m
                .into_iter()
                .map(|(k, v)| {
                    let t = item(&join(&path, &k), v)?;
                    Ok((k, t))
                })
                .collect(),
            Some(_) => Err(DecodeError::new(path, Fault::Type("a map"))),
        }
    }

    /// What no field took.
    pub fn rest(self) -> BTreeMap<String, Value> {
        self.map
    }
}

/// `v` as a list, each element through `f` with its path (`<path>[i]`).
pub fn list<T>(
    path: &str,
    v: Value,
    mut f: impl FnMut(String, Value) -> Result<T, DecodeError>,
) -> Result<Vec<T>, DecodeError> {
    match v {
        Value::Array(a) => a
            .into_iter()
            .enumerate()
            .map(|(i, v)| f(format!("{path}[{i}]"), v))
            .collect(),
        _ => Err(DecodeError::new(path, Fault::Type("a list"))),
    }
}

/// One value as a `T`, refused at `path`.
pub fn item<T: ArgValue>(path: &str, mut v: Value) -> Result<T, DecodeError> {
    T::from_value(&mut v).map_err(|fault| DecodeError::new(path, fault))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(items: Vec<(&str, Value)>) -> Value {
        Value::Map(items.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
    }

    #[test]
    fn a_field_of_the_wrong_type_is_refused_with_its_path() {
        let v = map(vec![
            ("name", Value::from("a")),
            ("n", Value::from("3")),
            (
                "steps",
                Value::Array(vec![map(vec![("level", Value::UInt(1))]), map(vec![])]),
            ),
        ]);
        let mut r = Record::at("plan", v).unwrap();
        assert_eq!(r.req::<String>("name").unwrap(), "a");
        let e = r.req::<u64>("n").unwrap_err();
        assert_eq!(e.to_string(), "plan.n: expected a number");
        let e = r
            .records("steps", |mut s| s.req::<u8>("level"))
            .unwrap_err();
        assert_eq!(e.to_string(), "plan.steps[1].level: required");
    }

    #[test]
    fn absent_and_null_are_none_and_unknown_names_stay() {
        let v = map(vec![("a", Value::Null), ("extra", Value::Bool(true))]);
        let mut r = Record::new(v).unwrap();
        assert_eq!(r.opt::<String>("a").unwrap(), None);
        assert_eq!(r.or("b", 7u64).unwrap(), 7);
        assert!(r.items::<String>("c").unwrap().is_empty());
        assert!(Record::new(Value::from(1u64)).is_err());
        assert_eq!(r.rest().len(), 1);
    }

    #[test]
    fn a_map_of_values_by_name() {
        let v = map(vec![(
            "m",
            map(vec![("x", Value::UInt(2)), ("y", Value::from("no"))]),
        )]);
        let e = Record::new(v).unwrap().entries::<u32>("m").unwrap_err();
        assert_eq!(e.to_string(), "m.y: expected a number");
    }
}
