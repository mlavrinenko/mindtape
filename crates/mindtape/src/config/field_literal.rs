//! One `values`, `default` or `example` entry: the literal a field's `type`
//! spells, before the type reads it.
//!
//! A `[tasks.fields.<name>]` entry writes the value its field holds, so a
//! `number` field's `values = [1, 2]` holds numbers and a `bool` field's
//! `default = true` holds a boolean. The type check that reads them lives in
//! [`crate::model::field_descriptor::canonical_text`], the one normalization
//! every reader shares, so this module carries no text accessor of its own.

use std::fmt;

use schemars::json_schema;
use serde::{Deserialize, Serialize};
use typst_harvest::HVal;

use crate::config::schema::hand_written_schema;
use crate::model::numeric::format_num;

/// One literal a `[tasks.fields.<name>]` `values`, `default` or `example`
/// writes: a string, an integer, a float or a boolean.
///
/// The config's own spelling, not the field's type: a `number` field's
/// `values = [1, 2]` holds two integers, and `values = ["1"]` holds a string
/// the type reads as a number.
/// [`crate::model::field_descriptor::canonical_text`] is the one place the two
/// become the same value.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(untagged)]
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
        }
    }

    /// The dictionary an `@<dict>` entry references, or `None` for a literal.
    /// Only a string entry can reference one.
    #[must_use]
    pub(crate) fn dict_ref(&self) -> Option<&str> {
        match self {
            Self::Str(text) => text.strip_prefix('@'),
            Self::Int(_) | Self::Float(_) | Self::Bool(_) => None,
        }
    }
}

/// The literal as the config wrote it: text bare, a number canonically, a bool
/// as `true` or `false`. A refusal shows an entry with this, and the reader sees
/// what the project wrote rather than a Rust variant. It is a display form, not
/// a normalization, and it doesn't read a field type.
impl fmt::Display for FieldLiteral {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Str(text) => formatter.write_str(text),
            Self::Int(num) => write!(formatter, "{num}"),
            Self::Float(num) => formatter.write_str(&format_num(*num)),
            Self::Bool(flag) => write!(formatter, "{flag}"),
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
            "description": "One value a field's `type` spells: a string, a number or a \
                boolean. A `string`, `path` or `date` field takes text, which the type \
                reads; any other type takes its own literal.",
            "oneOf": [
                { "type": "string" },
                { "type": "number" },
                { "type": "boolean" }
            ]
        })
    }
);

#[cfg(test)]
#[path = "field_literal_tests.rs"]
mod tests;
