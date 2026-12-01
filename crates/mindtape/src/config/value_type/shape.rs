//! [`Shape`]: the closed set of shapes a field's value takes, and the eight
//! reads over it.
//!
//! A shape is a scalar, a list of one shape, a record of named fields, or a
//! reference to another schema file. The enum has four variants, and the
//! compiler proves the eight reads cover every shape. A scalar carries the
//! [`Atoms`] its `type` allows, which is one atom or a union of them. The
//! keywords the reads never look at (`enum`, `minimum`, `pattern` and the
//! annotations) ride along in [`Constraints`], which [`Shape::describe`] and the
//! validator read.
//!
//! A reference carries the shape its file resolved to and the `$ref` text the
//! config wrote. Every read returns the resolved shape, and a field whose `type`
//! is a reference behaves as the file declares. `describe` and `to_schema` print
//! the `$ref` form. The config reads back as its author wrote it.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde_json::{Map, Value};
use typst_harvest::HVal;

use super::atoms::{Atom, Atoms, quoted};
use crate::config::field_literal::FieldLiteral;

/// The keywords a [`Shape`] carries that the eight reads never look at: the
/// constraints the validator enforces and the annotations a reader sees.
///
/// A `const` sits in the map as the one-element `enum` it means.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Constraints(BTreeMap<String, Value>);

impl Constraints {
    /// Whether the shape carries no keyword at all.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// `keyword` set to `value`.
    pub fn insert(&mut self, keyword: impl Into<String>, value: Value) {
        self.0.insert(keyword.into(), value);
    }

    /// The values `enum` holds, as the literals a field's `type` spells. Empty
    /// when the shape writes no `enum`, and an entry that is not a string, a
    /// number or a boolean drops out, since a config cannot spell it.
    #[must_use]
    pub fn enum_literals(&self) -> Vec<FieldLiteral> {
        let Some(Value::Array(items)) = self.0.get("enum") else {
            return Vec::new();
        };
        items.iter().filter_map(literal).collect()
    }

    /// Every keyword and its value, in name order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Value)> {
        self.0
            .iter()
            .map(|(keyword, value)| (keyword.as_str(), value))
    }

    /// Every keyword as `name = value`, in name order.
    fn spelled(&self) -> Vec<String> {
        self.iter()
            .map(|(keyword, value)| format!("{keyword} = {}", toml_value(value)))
            .collect()
    }

    /// Every keyword into `out`, the schema [`Shape::to_schema`] builds.
    pub(super) fn write_map(&self, out: &mut Map<String, Value>) {
        for (keyword, value) in self.iter() {
            out.insert(keyword.to_owned(), value.clone());
        }
    }
}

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
    fn field(&self, name: &str) -> Option<&Shape> {
        self.properties.get(name).or(self.additional.as_deref())
    }

    /// Whether `value` is a dictionary this record holds.
    fn accepts(&self, value: &HVal) -> bool {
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
    fn spelled(&self) -> Vec<String> {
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

/// A shape a field's value takes, read from a JSON Schema.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// A scalar, written `"number"` or `{ type = ["string", "null"] }`.
    Atom(Atoms, Constraints),
    /// A list of one shape, written `{ type = "array", items = "path" }`.
    List(Box<Self>, Constraints),
    /// A record of named fields, written `{ type = "object", properties = … }`.
    Record(Record, Constraints),
    /// Another schema file, written `{ "$ref" = "schemas/x.json" }`: the shape
    /// the file resolved to, and the `$ref` text the config wrote.
    Ref(Box<Self>, String),
}

impl Shape {
    /// A scalar of one atom carrying no constraint.
    #[must_use]
    pub fn atom(atom: Atom) -> Self {
        Self::Atom(Atoms::one(atom), Constraints::default())
    }

    /// A list of `items` carrying no constraint.
    #[must_use]
    pub fn list(items: Self) -> Self {
        Self::List(Box::new(items), Constraints::default())
    }

    /// A closed record with no required name, the shape the same TOML declares.
    #[must_use]
    pub fn record(properties: BTreeMap<String, Self>) -> Self {
        Self::Record(Record::new(properties), Constraints::default())
    }

    /// The keywords this shape carries that the eight reads never look at.
    #[must_use]
    pub const fn constraints(&self) -> &Constraints {
        match self {
            Self::Atom(_, constraints)
            | Self::List(_, constraints)
            | Self::Record(_, constraints) => constraints,
            Self::Ref(inner, _) => inner.constraints(),
        }
    }

    /// The keywords this shape carries, for a writer. Config load expands an
    /// `@<dict>` entry of `enum` through this.
    pub const fn constraints_mut(&mut self) -> &mut Constraints {
        match self {
            Self::Ref(inner, _) => inner.constraints_mut(),
            Self::Atom(_, constraints)
            | Self::List(_, constraints)
            | Self::Record(_, constraints) => constraints,
        }
    }

    /// The keywords of the shape that holds one entry, for a writer: a list's
    /// element type, and the shape itself otherwise. A list's `enum` sits
    /// inside `items`, so a writer that expands it reaches the element type.
    pub fn entry_constraints_mut(&mut self) -> &mut Constraints {
        match self {
            Self::List(items, _) => items.constraints_mut(),
            Self::Ref(inner, _) => inner.entry_constraints_mut(),
            other => other.constraints_mut(),
        }
    }

    /// The atoms a scalar allows, or `None` for a list and a record.
    #[must_use]
    pub fn atoms(&self) -> Option<&Atoms> {
        match self {
            Self::Atom(atoms, _) => Some(atoms),
            Self::Ref(inner, _) => inner.atoms(),
            Self::List(..) | Self::Record(..) => None,
        }
    }

    /// Whether this is exactly `atom`, with no `null` and no second atom.
    #[must_use]
    pub fn is_atom(&self, atom: Atom) -> bool {
        self.atoms()
            .is_some_and(|atoms| atoms.single() == Some(atom) && !atoms.is_nullable())
    }

    /// Whether this is a scalar, which a filter may compare and `--sort` may
    /// order.
    #[must_use]
    pub fn is_scalar(&self) -> bool {
        matches!(self.resolved(), Self::Atom(..))
    }

    /// Whether this is a list, which a slot kind and an `example` read.
    #[must_use]
    pub fn is_list(&self) -> bool {
        matches!(self.resolved(), Self::List(..))
    }

    /// The shape a reference resolved to, or the shape itself. A caller that
    /// matches on the variant reads through this first. A reference then reads
    /// as the file it names.
    #[must_use]
    pub fn resolved(&self) -> &Self {
        match self {
            Self::Ref(inner, _) => inner.resolved(),
            shape => shape,
        }
    }

    /// The shape of one record field, or `None` for a non-record and for a name
    /// the record neither declares nor opens.
    #[must_use]
    pub fn field(&self, name: &str) -> Option<&Self> {
        match self {
            Self::Record(record, _) => record.field(name),
            Self::Ref(inner, _) => inner.field(name),
            Self::Atom(..) | Self::List(..) => None,
        }
    }

    /// The shape one entry takes, which is a list's element type, an atom
    /// itself, and `None` for a record, whose values belong to its leaves. A
    /// `enum` list and a `default` share this one descent. A list field's
    /// entries then meet the element type rather than the list.
    #[must_use]
    pub fn entry_type(&self) -> Option<&Self> {
        match self {
            Self::List(items, _) => Some(items),
            Self::Atom(..) => Some(self),
            Self::Ref(inner, _) => inner.entry_type(),
            Self::Record(..) => None,
        }
    }

    /// `text` read as one entry of this shape, or `None` when the shape takes
    /// no text entry or the text does not parse. A `date` comes back padded, so
    /// `2026-1-1` and `2026-01-01` read as one value.
    #[must_use]
    pub fn parse_text(&self, text: &str) -> Option<HVal> {
        match self {
            Self::Atom(atoms, _) => atoms.parse_text(text),
            Self::Ref(inner, _) => inner.parse_text(text),
            Self::List(..) | Self::Record(..) => None,
        }
    }

    /// Whether a regex query's output fits: a list of strings or of paths,
    /// neither of them nullable.
    #[must_use]
    pub fn is_regex_output(&self) -> bool {
        match self {
            Self::List(items, _) => items.is_atom(Atom::String) || items.is_atom(Atom::Path),
            Self::Ref(inner, _) => inner.is_regex_output(),
            Self::Atom(..) | Self::Record(..) => false,
        }
    }

    /// Whether this is a list of paths, which `count_paths()` reads. A nullable
    /// path is not one: `count_paths()` would count the `null`s.
    #[must_use]
    pub fn is_path_list(&self) -> bool {
        match self {
            Self::List(items, _) => items.is_atom(Atom::Path),
            Self::Ref(inner, _) => inner.is_path_list(),
            Self::Atom(..) | Self::Record(..) => false,
        }
    }

    /// Whether `value` matches this shape. The constraints belong to the
    /// validator, and `enum`, `minimum` and the rest do not narrow it here.
    #[must_use]
    pub fn accepts(&self, value: &HVal) -> bool {
        match self {
            Self::Atom(atoms, _) => atoms.accepts(value),
            Self::List(items, _) => match value {
                HVal::Array(entries) => entries.iter().all(|entry| items.accepts(entry)),
                _ => false,
            },
            Self::Record(record, _) => record.accepts(value),
            Self::Ref(inner, _) => inner.accepts(value),
        }
    }

    /// The shape as a config spells it: `"number"`, or
    /// `{ type = "array", items = "path" }`. Every spelling it prints is one
    /// [`Shape::from_schema`] reads back.
    #[must_use]
    pub fn describe(&self) -> String {
        match self {
            Self::Atom(atoms, constraints) => {
                if constraints.is_empty()
                    && let Some(atom) = atoms.bare()
                {
                    return atom.spelled();
                }
                let mut parts = vec![format!("type = {}", toml_value(&atoms.type_schema()))];
                if let Some(format) = atoms.format() {
                    parts.push(format!("format = {}", quoted(format)));
                }
                parts.extend(constraints.spelled());
                inline(&parts)
            }
            Self::List(items, constraints) => {
                let mut parts = vec![
                    format!("type = {}", quoted("array")),
                    format!("items = {}", items.describe()),
                ];
                parts.extend(constraints.spelled());
                inline(&parts)
            }
            Self::Record(record, constraints) => {
                let mut parts = vec![format!("type = {}", quoted("object"))];
                parts.extend(record.spelled());
                parts.extend(constraints.spelled());
                inline(&parts)
            }
            Self::Ref(_, reference) => {
                inline(&[format!("{} = {}", toml_key("$ref"), quoted(reference))])
            }
        }
    }
}

impl fmt::Display for Shape {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.describe())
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

/// `parts` as a TOML inline table.
fn inline(parts: &[String]) -> String {
    format!("{{ {} }}", parts.join(", "))
}

/// `name` as a TOML key: bare when it can be, quoted otherwise.
fn toml_key(name: &str) -> String {
    let bare = !name.is_empty()
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-');
    if bare { name.to_owned() } else { quoted(name) }
}

/// `value` as TOML inline syntax: a table for an object, an array for a list,
/// and the JSON spelling of a scalar otherwise.
fn toml_value(value: &Value) -> String {
    match value {
        Value::Object(entries) => {
            let parts: Vec<String> = entries
                .iter()
                .map(|(name, value)| format!("{} = {}", toml_key(name), toml_value(value)))
                .collect();
            inline(&parts)
        }
        Value::Array(items) => {
            let items: Vec<String> = items.iter().map(toml_value).collect();
            format!("[{}]", items.join(", "))
        }
        scalar => scalar.to_string(),
    }
}
