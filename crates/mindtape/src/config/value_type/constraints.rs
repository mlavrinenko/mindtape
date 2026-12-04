//! [`Constraints`]: the keywords a
//! [`Shape`](crate::config::value_type::Shape) carries that its reads never look
//! at, and the `enum` a dictionary reference expands to.
//!
//! A shape's `enum` is the list a validator enforces. When the project writes
//! `@dicts.<name>` entries, the loader expands them and keeps the written list
//! in `enum_written`. `mt config show --resolved` then prints the
//! reference on its `enum` line and the expanded values on a `values` line
//! beside it. Reading a resolved config back puts `values` in the effective
//! `enum`, so the document round-trips with no dictionary in hand.

use std::collections::BTreeMap;

use serde_json::{Map, Value};

use super::shape::toml_value;
use crate::config::dict_ref;
use crate::config::field_literal::FieldLiteral;
use crate::problem::Problem;

/// The key a resolved config writes the expanded `enum` under, beside the
/// `enum` the project wrote. The loader reads it back as the effective list.
pub(super) const RESOLVED_ENUM: &str = "values";

/// The keywords a [`Shape`](crate::config::value_type::Shape) carries that the
/// reads never look at: the constraints the validator enforces and the
/// annotations a reader sees.
///
/// A `const` sits in the map as the one-element `enum` it means.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Constraints {
    keywords: BTreeMap<String, Value>,
    /// The `enum` the project wrote, kept when it references a dictionary. The
    /// expanded values sit in `keywords["enum"]`.
    enum_written: Option<Value>,
}

impl Constraints {
    /// Whether the shape carries no keyword at all.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.keywords.is_empty()
    }

    /// `keyword` set to `value`. Setting `enum` drops the list the project
    /// wrote, because the value is the one a reader enforces.
    pub fn insert(&mut self, keyword: impl Into<String>, value: Value) {
        let keyword = keyword.into();
        if keyword == "enum" {
            self.enum_written = None;
        }
        self.keywords.insert(keyword, value);
    }

    /// The values `enum` holds, as the literals a field's `type` spells. Empty
    /// when the shape writes no `enum`, and an entry that is not a string, a
    /// number or a boolean drops out, since a config cannot spell it.
    #[must_use]
    pub fn enum_literals(&self) -> Vec<FieldLiteral> {
        let Some(Value::Array(items)) = self.keywords.get("enum") else {
            return Vec::new();
        };
        items.iter().filter_map(literal).collect()
    }

    /// The dictionaries the written `enum` references, in order. Empty when
    /// the project doesn't write a reference.
    #[must_use]
    pub fn dicts(&self) -> Vec<&str> {
        let Some(Value::Array(items)) = &self.enum_written else {
            return Vec::new();
        };
        items
            .iter()
            .filter_map(Value::as_str)
            .filter_map(|text| text.strip_prefix(dict_ref::PREFIX))
            .collect()
    }

    /// Every keyword and its value, in name order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Value)> {
        self.keywords
            .iter()
            .map(|(keyword, value)| (keyword.as_str(), value))
    }

    /// Set the effective `enum` and, when the project's list referenced a
    /// dictionary, the list it wrote.
    pub(crate) fn set_enum(&mut self, written: Option<Value>, resolved: Value) {
        self.enum_written = written;
        self.keywords.insert("enum".to_owned(), resolved);
    }

    /// Set the effective `enum`, keeping the list the project wrote.
    pub(crate) fn set_enum_values(&mut self, resolved: Value) {
        self.keywords.insert("enum".to_owned(), resolved);
    }

    /// Read the resolved `values` a config shows beside its `enum`: `values`
    /// becomes the effective list, and the written `enum` stays.
    pub(super) fn carry_resolved(
        &mut self,
        values: &Value,
        written: Option<&Value>,
        at: &str,
    ) -> Result<(), Problem> {
        if !values.is_array() {
            return Err(Problem::new(format!(
                "{at}/{RESOLVED_ENUM}: `{RESOLVED_ENUM}` is an array"
            )));
        }
        self.enum_written = written.cloned();
        self.keywords.insert("enum".to_owned(), values.clone());
        Ok(())
    }

    /// Every keyword as `name = value`, in name order.
    pub(super) fn spelled(&self) -> Vec<String> {
        self.iter()
            .map(|(keyword, value)| format!("{keyword} = {}", toml_value(value)))
            .collect()
    }

    /// Every keyword into `out`, the schema
    /// [`Shape::to_schema`](crate::config::value_type::Shape::to_schema) builds.
    pub(super) fn write_map(&self, out: &mut Map<String, Value>) {
        for (keyword, value) in self.iter() {
            out.insert(keyword.to_owned(), value.clone());
        }
    }

    /// Every keyword into `out`, with `enum` as the project wrote it and
    /// `values` as the list it expands to.
    pub(super) fn write_config_map(&self, out: &mut Map<String, Value>) {
        for (keyword, value) in self.iter() {
            let written = keyword == "enum" && self.enum_written.is_some();
            if !written {
                out.insert(keyword.to_owned(), value.clone());
            }
        }
        if let Some(written) = &self.enum_written {
            out.insert("enum".to_owned(), written.clone());
            if let Some(resolved) = self.keywords.get("enum") {
                out.insert(RESOLVED_ENUM.to_owned(), resolved.clone());
            }
        }
    }
}

/// One `enum` entry as the literal it spells, or `None` for a value a config
/// cannot write.
fn literal(value: &Value) -> Option<FieldLiteral> {
    match value {
        Value::String(text) => Some(FieldLiteral::Str(text.clone())),
        Value::Bool(flag) => Some(FieldLiteral::Bool(*flag)),
        Value::Number(num) => match num.as_i64() {
            Some(int) => Some(FieldLiteral::Int(int)),
            None => num.as_f64().map(FieldLiteral::Float),
        },
        Value::Null | Value::Array(_) | Value::Object(_) => None,
    }
}

#[cfg(test)]
#[path = "constraints_tests.rs"]
mod tests;
