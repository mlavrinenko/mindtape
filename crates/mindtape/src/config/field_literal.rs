//! One `enum`, `default` or `examples` entry: the literal a field's `type`
//! spells, before the type reads it.
//!
//! A `[tasks.fields.<name>]` entry writes the value its field holds, so a
//! `number` field's `values = [1, 2]` holds numbers and a `bool` field's
//! `default = true` holds a boolean. The type check that reads them lives in
//! [`crate::model::field_descriptor::canonical_text`], the one normalization
//! every reader shares, so this module carries no text accessor of its own.

use std::collections::BTreeMap;
use std::fmt;

use schemars::json_schema;
use serde::{Deserialize, Serialize};
use typst_harvest::HVal;

use crate::config::dict_ref::{self, DictRef};
use crate::config::schema::hand_written_schema;
use crate::model::numeric::format_num;

/// One literal a `[tasks.fields.<name>]` `enum`, `default` or `examples`
/// writes: a string, an integer, a float, a boolean, a list of them or a record
/// of them.
///
/// The config's own spelling, not the field's type: a `number` field's
/// `values = [1, 2]` holds two integers, and `values = ["1"]` holds a string
/// the type reads as a number.
/// [`crate::model::field_descriptor::canonical_text`] is the one place the two
/// become the same value.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(untagged, try_from = "toml::Value")]
pub enum FieldLiteral {
    /// Text, which a `string`, `path` or `date` field holds as written and any
    /// other type reads.
    Str(String),
    /// A whole number.
    Int(i64),
    /// A whole or fractional number.
    Float(f64),
    /// `true` or `false`.
    Bool(bool),
    /// A list of literals, which a list field's `default` and `examples` hold.
    List(Vec<Self>),
    /// A record of named literals, which a record field's `default` and
    /// `examples` hold.
    Record(BTreeMap<String, Self>),
}

/// A literal is a string, a number, a boolean, a list of literals or a record
/// of them, recursively. Every other value a config writes is a mistake, and
/// the refusal says so in a sentence rather than naming a serde variant.
impl TryFrom<toml::Value> for FieldLiteral {
    type Error = &'static str;

    fn try_from(value: toml::Value) -> Result<Self, Self::Error> {
        match value {
            toml::Value::String(text) => Ok(Self::Str(text)),
            toml::Value::Integer(num) => Ok(Self::Int(num)),
            toml::Value::Float(num) => Ok(Self::Float(num)),
            toml::Value::Boolean(flag) => Ok(Self::Bool(flag)),
            toml::Value::Datetime(date) => Ok(Self::Str(date.to_string())),
            toml::Value::Array(items) => items
                .into_iter()
                .map(Self::try_from)
                .collect::<Result<Vec<_>, _>>()
                .map(Self::List),
            toml::Value::Table(entries) => entries
                .into_iter()
                .map(|(name, entry)| Ok((name, Self::try_from(entry)?)))
                .collect::<Result<BTreeMap<_, _>, _>>()
                .map(Self::Record),
        }
    }
}

impl FieldLiteral {
    /// The value this literal denotes, as a task field holds it.
    #[must_use]
    pub fn to_hval(&self) -> HVal {
        match self {
            Self::Str(text) => HVal::Str(text.clone()),
            Self::Int(num) => HVal::Int(*num),
            Self::Float(num) => HVal::Float(*num),
            Self::Bool(flag) => HVal::Bool(*flag),
            Self::List(items) => HVal::Array(items.iter().map(Self::to_hval).collect()),
            Self::Record(entries) => HVal::Dict(
                entries
                    .iter()
                    .map(|(name, entry)| (name.clone(), entry.to_hval()))
                    .collect(),
            ),
        }
    }

    /// How this entry reads as a dictionary reference. Only a string entry can
    /// reference one.
    #[must_use]
    pub(crate) fn dict_ref(&self) -> DictRef<'_> {
        match self {
            Self::Str(text) => dict_ref::read(text),
            Self::Int(_) | Self::Float(_) | Self::Bool(_) | Self::List(_) | Self::Record(_) => {
                DictRef::Value
            }
        }
    }
}

/// The literal as the config wrote it: text bare, a number canonically, a bool
/// as `true` or `false`, a list as `[a, b]` and a record as `{k = v}`. A
/// refusal shows an entry with this, and the reader sees what the project wrote
/// rather than a Rust variant. It is a display form, not a normalization, and
/// it doesn't read a field type.
impl fmt::Display for FieldLiteral {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Str(text) => formatter.write_str(text),
            Self::Int(num) => write!(formatter, "{num}"),
            Self::Float(num) => formatter.write_str(&format_num(*num)),
            Self::Bool(flag) => write!(formatter, "{flag}"),
            Self::List(items) => {
                let entries: Vec<String> = items.iter().map(Self::to_string).collect();
                write!(formatter, "[{}]", entries.join(", "))
            }
            Self::Record(entries) => {
                let pairs: Vec<String> = entries
                    .iter()
                    .map(|(name, entry)| format!("{name} = {entry}"))
                    .collect();
                write!(formatter, "{{{}}}", pairs.join(", "))
            }
        }
    }
}

hand_written_schema!(
    FieldLiteral,
    "FieldLiteral",
    "mindtape::config::field_literal::FieldLiteral",
    _generator,
    {
        json_schema!({
            "description": "One value a field's `type` spells: a string, a number, a \
                boolean, a list of them or a record of them. A `string`, `path` or `date` \
                field takes text, which the type reads; any other type takes its own \
                literal.",
            "oneOf": [
                { "type": "string" },
                { "type": "number" },
                { "type": "boolean" },
                {
                    "type": "array",
                    "items": { "$ref": "#/$defs/FieldLiteral" }
                },
                {
                    "type": "object",
                    "additionalProperties": { "$ref": "#/$defs/FieldLiteral" }
                }
            ]
        })
    }
);

#[cfg(test)]
#[path = "field_literal_tests.rs"]
mod tests;
