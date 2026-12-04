//! [`Record`]: the named fields a record shape declares, the names it requires,
//! and what it does with a name it doesn't declare.
//!
//! A record whose schema writes `additionalProperties` carries its own answer.
//! A record that doesn't takes the project's `[tasks.schema]
//! additional-properties`, which closes it unless the project opens it.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value};
use typst_harvest::HVal;

use super::Shape;
use super::atoms::quoted;
use super::shape::{inline, toml_key};

/// What a record does with a name it doesn't declare.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Additional {
    /// The record refuses the name.
    #[default]
    Closed,
    /// The record allows the name, with any value.
    Open,
    /// Every undeclared name takes this shape.
    Shape(Box<Shape>),
}

/// A record's fields, the properties it requires, and what it does with a name
/// it doesn't declare.
///
/// `additional` holds the answer, resolved: the `additionalProperties` the
/// schema wrote, else the project's `[tasks.schema] additional-properties`.
/// `written` says whether the schema wrote the keyword, which is what
/// [`Shape::to_schema`] and [`Shape::describe`] print.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Record {
    /// The declared fields, by name.
    properties: BTreeMap<String, Shape>,
    /// The names a value must carry.
    required: BTreeSet<String>,
    /// What an undeclared name takes.
    additional: Additional,
    /// Whether the schema wrote `additionalProperties`.
    written: bool,
}

impl Record {
    /// A closed record with no required name, the shape a config that writes no
    /// `required` declares.
    #[must_use]
    pub fn new(properties: BTreeMap<String, Shape>) -> Self {
        Self {
            properties,
            required: BTreeSet::new(),
            additional: Additional::Closed,
            written: false,
        }
    }

    /// A record with the given `required` names and the `additionalProperties`
    /// keyword the schema wrote, the shape [`Shape::from_schema`] builds.
    #[must_use]
    pub(crate) fn with(
        properties: BTreeMap<String, Shape>,
        required: BTreeSet<String>,
        additional: Option<Additional>,
    ) -> Self {
        let written = additional.is_some();
        Self {
            properties,
            required,
            additional: additional.unwrap_or_default(),
            written,
        }
    }

    /// The declared fields, by name.
    #[must_use]
    pub const fn properties(&self) -> &BTreeMap<String, Shape> {
        &self.properties
    }

    /// The shape an undeclared name takes, or `None` when the record allows one
    /// with any value and when it refuses one.
    #[must_use]
    pub fn additional(&self) -> Option<&Shape> {
        match &self.additional {
            Additional::Shape(shape) => Some(shape),
            Additional::Closed | Additional::Open => None,
        }
    }

    /// Whether the record allows a name it doesn't declare.
    #[must_use]
    pub fn allows_undeclared(&self) -> bool {
        !matches!(&self.additional, Additional::Closed)
    }

    /// Whether the record's `properties` is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.properties.is_empty()
    }

    /// The shape `name` takes: its own property, else the shape every
    /// undeclared name takes.
    pub(super) fn field(&self, name: &str) -> Option<&Shape> {
        self.properties.get(name).or(self.additional())
    }

    /// Whether `value` is a dictionary this record holds.
    pub(super) fn accepts(&self, value: &HVal) -> bool {
        let HVal::Dict(entries) = value else {
            return false;
        };
        self.required.iter().all(|name| self.holds(entries, name))
            && entries
                .iter()
                .all(|(name, entry)| self.holds_entry(name, entry))
    }

    /// Whether `name` with `entry` is a value this record holds.
    fn holds_entry(&self, name: &str, entry: &HVal) -> bool {
        if let Some(shape) = self.properties.get(name) {
            return shape.accepts(entry);
        }
        match &self.additional {
            Additional::Closed => false,
            Additional::Open => true,
            Additional::Shape(shape) => shape.accepts(entry),
        }
    }

    /// Whether `entries` carries `name` with a value this record holds.
    fn holds(&self, entries: &BTreeMap<String, HVal>, name: &str) -> bool {
        entries
            .get(name)
            .is_some_and(|entry| self.holds_entry(name, entry))
    }

    /// Apply the project's `[tasks.schema] additional-properties` to this
    /// record and to every record it holds, for the records whose schema wrote
    /// no `additionalProperties`.
    pub(super) fn apply_default(&mut self, open: bool) {
        if !self.written {
            self.additional = if open {
                Additional::Open
            } else {
                Additional::Closed
            };
        }
        for shape in self.properties.values_mut() {
            shape.apply_default(open);
        }
        if let Additional::Shape(shape) = &mut self.additional {
            shape.apply_default(open);
        }
    }

    /// The record's own keywords as `name = value`, in the order `describe`
    /// prints them.
    pub(super) fn spelled(&self) -> Vec<String> {
        let mut parts = Vec::new();
        if !self.properties.is_empty() {
            let properties: Vec<String> = self
                .properties
                .iter()
                .map(|(name, shape)| format!("{} = {}", toml_key(name), shape.describe()))
                .collect();
            parts.push(format!("properties = {}", inline(&properties)));
        }
        if !self.required.is_empty() {
            let names: Vec<String> = self.required.iter().map(|name| quoted(name)).collect();
            parts.push(format!("required = [{}]", names.join(", ")));
        }
        if self.written {
            parts.push(format!(
                "additionalProperties = {}",
                self.additional_spelling()
            ));
        }
        parts
    }

    /// The `additionalProperties` value as a config spells it.
    fn additional_spelling(&self) -> String {
        match &self.additional {
            Additional::Closed => "false".to_owned(),
            Additional::Open => "true".to_owned(),
            Additional::Shape(shape) => shape.describe(),
        }
    }

    /// The record's own keywords into `out`, the schema [`Shape::to_schema`]
    /// builds. A record whose schema wrote no `additionalProperties` writes
    /// none. The schema then reads back as its author wrote it.
    pub(super) fn write_map(&self, out: &mut Map<String, Value>, config: bool) {
        if !self.properties.is_empty() {
            let properties: Map<String, Value> = self
                .properties
                .iter()
                .map(|(name, shape)| (name.clone(), shape.build_schema(config)))
                .collect();
            out.insert("properties".to_owned(), Value::Object(properties));
        }
        if !self.required.is_empty() {
            let names: Vec<Value> = self
                .required
                .iter()
                .map(|name| Value::String(name.clone()))
                .collect();
            out.insert("required".to_owned(), Value::Array(names));
        }
        if self.written {
            out.insert(
                "additionalProperties".to_owned(),
                self.additional_schema(config),
            );
        }
    }

    /// The `additionalProperties` value as the JSON Schema it came from.
    fn additional_schema(&self, config: bool) -> Value {
        match &self.additional {
            Additional::Closed => Value::Bool(false),
            Additional::Open => Value::Bool(true),
            Additional::Shape(shape) => shape.build_schema(config),
        }
    }
}
