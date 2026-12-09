//! The type a field's `type` or a collector's `returns` spells, as a JSON
//! Schema.
//!
//! [`Shape`] is the closed set of shapes `mt` reads: a scalar atom, a list, a
//! record and a reference to another schema file. [`Shape::from_schema`] reads a
//! JSON Schema into it, refusing what the set cannot express. [`DeclaredType`]
//! wraps a shape with whether the config wrote the key.
//!
//! A `$ref` resolves against the directory of the config file that declared the
//! field, which a deserializer never sees. [`DeclaredType`] keeps the schema a
//! `$ref` wrote until [`resolve_field_types`] passes it that directory. A load
//! that skips the step reports the miss under the field's key.
//!
//! A record whose schema doesn't write `additionalProperties` takes the project's
//! `[tasks.schema] additional-properties`, which a deserializer never sees
//! either. [`resolve_field_types`] applies it to every record a field's `type`
//! holds, a record a `$ref` file holds included.
//!
//! Files: `atoms.rs` holds the scalar vocabulary a `type` spells. `shape.rs`
//! holds the enum, the reads and `describe`. `record.rs` holds the record shape.
//! `parse.rs` reads a schema into it and writes it back, and `refusals.rs` draws
//! the refusal each miss earns. `reference.rs` resolves the file a `$ref` names,
//! and `union.rs` reads the branches `oneOf` and `anyOf` list.

mod atoms;
mod constraints;
mod parse;
mod record;
mod reference;
mod refusals;
mod shape;
mod union;

pub use atoms::{Atom, Atoms};
pub use constraints::Constraints;
pub use record::{Additional, Record};
pub use shape::{Shape, UnionKind};

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::config::tasks::FieldConfig;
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
/// it stands for, a `date-time` included: it has no shorthand.
impl Serialize for Shape {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if let Self::Atom(atoms, constraints) = self
            && constraints.is_empty()
            && let Some(atom) = atoms.bare()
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
    /// The schema a `$ref` wrote, kept until a load passes it the directory the
    /// reference resolves against. `None` for a schema with no `$ref`, and once
    /// [`DeclaredType::resolve`] has run.
    deferred: Option<serde_json::Value>,
}

impl DeclaredType {
    /// The shape the field holds.
    #[must_use]
    pub const fn ty(&self) -> &Shape {
        &self.ty
    }

    /// The shape the field holds, for a writer. Config load expands an
    /// `@dicts.<name>` entry of `enum` through this.
    pub const fn ty_mut(&mut self) -> &mut Shape {
        &mut self.ty
    }

    /// Whether the config wrote the `type` key.
    #[must_use]
    pub const fn is_declared(&self) -> bool {
        self.declared
    }

    /// Read `schema` as a declared type, with the serde message a refusal
    /// becomes. A schema that writes a `$ref` waits for
    /// [`DeclaredType::resolve`], because only a load knows the directory the
    /// reference resolves against.
    fn read(schema: &serde_json::Value) -> Result<Self, String> {
        if reference::holds_ref(schema) {
            return Ok(Self {
                ty: Shape::atom(Atom::String),
                declared: true,
                deferred: Some(schema.clone()),
            });
        }
        Ok(Self {
            ty: Shape::from_schema(schema).map_err(|problem| message(&problem))?,
            declared: true,
            deferred: None,
        })
    }

    /// Resolve the `$ref` this `type` wrote against `base`, the directory of the
    /// config file that declared it, and apply the project's `[tasks.schema]
    /// additional-properties` to every record it holds. A `type` with no `$ref`
    /// is already resolved.
    ///
    /// # Errors
    /// A `$ref` file that is missing, that doesn't hold JSON, or that reaches
    /// itself.
    pub(crate) fn resolve(
        &mut self,
        base: &Path,
        additional_properties: bool,
    ) -> Result<(), Problem> {
        if let Some(schema) = self.deferred.take() {
            self.ty = Shape::from_schema_at(&schema, base)?;
        }
        self.ty.apply_default(additional_properties);
        Ok(())
    }
}

/// Resolve the `$ref` each field's `type` wrote, against the directory `base`
/// answers for the field's name, and apply the project's `[tasks.schema]
/// additional-properties` to every record a field's `type` holds.
///
/// # Errors
/// Returns the first [`Problem`], led by the config key of the field it belongs
/// to.
pub(crate) fn resolve_field_types(
    fields: &mut BTreeMap<String, FieldConfig>,
    base: impl Fn(&str) -> PathBuf,
    additional_properties: bool,
) -> Result<(), Problem> {
    for (name, field) in fields {
        field
            .ty
            .resolve(&base(name), additional_properties)
            .map_err(|problem| problem.under(&format!("tasks.fields.{name}.type")))?;
    }
    Ok(())
}

impl Default for DeclaredType {
    fn default() -> Self {
        Self {
            ty: Shape::atom(Atom::String),
            declared: false,
            deferred: None,
        }
    }
}

/// A shape a caller names is a declared one, so a programmatically built config
/// reads what a parsed one reads.
impl From<Shape> for DeclaredType {
    fn from(ty: Shape) -> Self {
        Self {
            ty,
            declared: true,
            deferred: None,
        }
    }
}

impl<'de> Deserialize<'de> for DeclaredType {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let schema = serde_json::Value::deserialize(deserializer)?;
        Self::read(&schema).map_err(serde::de::Error::custom)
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
mod tests_reference;
#[cfg(test)]
mod tests_refusals;
#[cfg(test)]
mod tests_refusals_reference;
#[cfg(test)]
mod tests_union;
