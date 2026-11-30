//! The type a field's `type` or a collector's `returns` spells, as a JSON
//! Schema.
//!
//! [`Shape`] is the closed set of shapes `Mindtape` reads: a scalar atom, a list
//! and a record. [`Shape::from_schema`] reads a JSON Schema into it, refusing
//! what the set cannot express. [`DeclaredType`] wraps a shape with whether the
//! config wrote the key.
//!
//! Files: `atoms.rs` holds the scalar vocabulary a `type` spells. `shape.rs`
//! holds the enum, the eight reads and `describe`. `parse.rs` reads a schema
//! into it and writes it back.

mod atoms;
mod parse;
mod shape;

pub use atoms::{Atom, Atoms};
pub use shape::{Constraints, Record, Shape};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::problem::Problem;

impl<'de> Deserialize<'de> for Shape {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let schema = serde_json::Value::deserialize(deserializer)?;
        Self::from_schema(&schema).map_err(|problem| serde::de::Error::custom(message(&problem)))
    }
}

/// `problem` as the one line a serde message holds. A [`Problem`] carries the
/// nearest name an unknown keyword could have been, and the next step, as data
/// the CLI prints under the problem as `hint:` lines. A serde message is one
/// string. The nearest name rides along inline, and the next step follows when
/// no name is near enough to offer.
fn message(problem: &Problem) -> String {
    let mut out = problem.text.clone();
    if let Some(nearest) = problem
        .unknown
        .as_ref()
        .and_then(|unknown| unknown.nearest.as_deref())
    {
        out.push_str(&format!("; did you mean {nearest}?"));
    } else if let Some(hint) = &problem.hint {
        out.push_str(&format!("; {hint}"));
    }
    out
}

/// A bare atom writes back as the shorthand the config wrote, so
/// `type = "number"` reads back unchanged. Every other shape writes the schema
/// it stands for.
impl Serialize for Shape {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if let Self::Atom(atoms, constraints) = self
            && constraints.is_empty()
            && !atoms.is_nullable()
            && let Some(atom) = atoms.single()
        {
            return serializer.serialize_str(atom.as_str());
        }
        self.to_schema().serialize(serializer)
    }
}

impl schemars::JsonSchema for Shape {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Shape".into()
    }

    fn schema_id() -> std::borrow::Cow<'static, str> {
        "mindtape::config::value_type::Shape".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "description": "A JSON Schema: the atom shorthand `\"number\"`, a `type` array \
                such as `[\"string\", \"null\"]`, or an inline table such as \
                `{ type = \"array\", items = \"path\" }`.",
            "oneOf": [
                {"enum": ["boolean", "integer", "number", "string", "path", "date"]},
                {
                    "type": "array",
                    "items": {"enum": ["null", "boolean", "integer", "number", "string"]},
                    "minItems": 1
                },
                {"type": "object"}
            ]
        })
    }
}

/// A field's `type`: the resolved [`Shape`] and whether the config wrote the
/// key. A refusal states the shape a project declared, or says the default
/// applies. The two cases read differently.
#[derive(Debug, Clone, PartialEq)]
pub struct DeclaredType {
    /// The shape the field holds, resolved.
    ty: Shape,
    /// Whether the config wrote the `type` key.
    declared: bool,
}

impl DeclaredType {
    /// The shape the field holds.
    #[must_use]
    pub const fn ty(&self) -> &Shape {
        &self.ty
    }

    /// The shape the field holds, for a writer. Config load expands an
    /// `@<dict>` entry of `enum` through this.
    pub const fn ty_mut(&mut self) -> &mut Shape {
        &mut self.ty
    }

    /// Whether the config wrote the `type` key.
    #[must_use]
    pub const fn is_declared(&self) -> bool {
        self.declared
    }
}

impl Default for DeclaredType {
    fn default() -> Self {
        Self {
            ty: Shape::atom(Atom::String),
            declared: false,
        }
    }
}

/// A shape a caller names is a declared one, so a programmatically built config
/// reads what a parsed one reads.
impl From<Shape> for DeclaredType {
    fn from(ty: Shape) -> Self {
        Self { ty, declared: true }
    }
}

impl<'de> Deserialize<'de> for DeclaredType {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        Ok(Self {
            ty: Shape::deserialize(deserializer)?,
            declared: true,
        })
    }
}

impl Serialize for DeclaredType {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.ty.serialize(serializer)
    }
}

impl schemars::JsonSchema for DeclaredType {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        Shape::schema_name()
    }

    fn schema_id() -> std::borrow::Cow<'static, str> {
        Shape::schema_id()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        Shape::json_schema(generator)
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_record;
#[cfg(test)]
mod tests_refusals;
