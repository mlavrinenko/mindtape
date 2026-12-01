//! [`Record`]: the named fields a record shape declares, the names it requires,
//! and the shape an undeclared name takes.
//!
//! `Mindtape` closes a record, so `additional` is `None` by default and
//! [`Record::field`] answers `None` for a name the record does not declare. An
//! open record carries the shape every undeclared name takes.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value};
use typst_harvest::HVal;

use super::Shape;
use super::atoms::quoted;
use super::shape::{inline, toml_key};

/// A record's fields, the properties it requires, and what it does with a name
/// it does not declare.
///
/// `additional` is `None` for `additionalProperties: false`, the default.
/// `Mindtape` closes a record, and [`Shape::field`] answers `None` for an
/// undeclared name. An open record carries the shape every undeclared name
/// takes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Record {
    /// The declared fields, by name.
    properties: BTreeMap<String, Shape>,
    /// The names a value must carry.
    required: BTreeSet<String>,
    /// The shape an undeclared name takes, or `None` for a closed record.
    additional: Option<Box<Shape>>,
}

impl Record {
    /// A closed record with no required name, the shape a config that writes no
    /// `required` declares.
    #[must_use]
    pub fn new(properties: BTreeMap<String, Shape>) -> Self {
        Self {
            properties,
            required: BTreeSet::new(),
            additional: None,
        }
    }

    /// A record with the given `required` names and `additional` shape, the
    /// shape [`Shape::from_schema`] builds.
    #[must_use]
    pub(crate) fn with(
        properties: BTreeMap<String, Shape>,
        required: BTreeSet<String>,
        additional: Option<Shape>,
    ) -> Self {
        Self {
            properties,
            required,
            additional: additional.map(Box::new),
        }
    }

    /// The declared fields, by name.
    #[must_use]
    pub const fn properties(&self) -> &BTreeMap<String, Shape> {
        &self.properties
    }

    /// The names a value must carry.
    #[must_use]
    pub const fn required(&self) -> &BTreeSet<String> {
        &self.required
    }

    /// The shape an undeclared name takes, or `None` for a closed record.
    #[must_use]
    pub fn additional(&self) -> Option<&Shape> {
        self.additional.as_deref()
    }

    /// Whether the record's `properties` is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.properties.is_empty()
    }

    /// The shape `name` takes: its own property, else the open record's shape.
    pub(super) fn field(&self, name: &str) -> Option<&Shape> {
        self.properties.get(name).or(self.additional.as_deref())
    }

    /// Whether `value` is a dictionary this record holds.
    pub(super) fn accepts(&self, value: &HVal) -> bool {
        let HVal::Dict(entries) = value else {
            return false;
        };
        self.required.iter().all(|name| self.holds(entries, name))
            && entries
                .iter()
                .all(|(name, entry)| self.field(name).is_some_and(|shape| shape.accepts(entry)))
    }

    /// Whether `entries` carries `name` with a value its property holds.
    fn holds(&self, entries: &BTreeMap<String, HVal>, name: &str) -> bool {
        entries
            .get(name)
            .is_some_and(|entry| self.field(name).is_some_and(|shape| shape.accepts(entry)))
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
        if let Some(additional) = &self.additional {
            parts.push(format!("additionalProperties = {}", additional.describe()));
        }
        parts
    }

    /// The record's own keywords into `out`, the schema [`Shape::to_schema`]
    /// builds.
    pub(super) fn write_map(&self, out: &mut Map<String, Value>) {
        if !self.properties.is_empty() {
            let properties: Map<String, Value> = self
                .properties
                .iter()
                .map(|(name, shape)| (name.clone(), shape.to_schema()))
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
        if let Some(additional) = &self.additional {
            out.insert("additionalProperties".to_owned(), additional.to_schema());
        }
    }
}
