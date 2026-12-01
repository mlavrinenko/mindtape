//! [`Shape`]: the closed set of shapes a field's value takes, and the eight
//! reads over it.
//!
//! A shape is a scalar, a list of one shape, a record of named fields, a
//! reference to another schema file, or a union of shapes. The enum has five
//! variants, and the compiler proves the eight reads cover every shape. A scalar
//! carries the [`Atoms`] its `type` allows, which is one atom or a union of
//! them. The keywords the reads never look at (`enum`, `minimum`, `pattern` and
//! the annotations) ride along in [`Constraints`], which [`Shape::describe`] and
//! the validator read.
//!
//! A reference carries the shape its file resolved to and the `$ref` text the
//! config wrote. Every read returns the resolved shape, and a field whose `type`
//! is a reference behaves as the file declares. `describe` and `to_schema` print
//! the `$ref` form. The config reads back as its author wrote it.
//!
//! A union carries its branches and the keyword it wrote, [`UnionKind::OneOf`]
//! or [`UnionKind::AnyOf`]. A read that needs one branch follows the branch of
//! its kind: [`Shape::field`] the record branch, [`Shape::parse_text`] and
//! [`Shape::entry_type`] the scalar branch. A union with two branches of one of
//! those kinds fails the load, because the read has no branch to follow.
//! [`Shape::accepts`] answers for every branch, and `describe` and `to_schema`
//! print the union form.

use std::collections::BTreeMap;
use std::fmt;

use serde_json::{Map, Value};
use typst_harvest::HVal;

use super::atoms::{Atom, Atoms, quoted};
use super::record::Record;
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

/// The keyword a union writes, which decides how many branches a value meets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnionKind {
    /// `oneOf`: exactly one branch accepts the value.
    OneOf,
    /// `anyOf`: at least one branch accepts the value.
    AnyOf,
}

impl UnionKind {
    /// The keyword a config writes.
    #[must_use]
    pub const fn keyword(self) -> &'static str {
        match self {
            Self::OneOf => "oneOf",
            Self::AnyOf => "anyOf",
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
    /// A union of shapes, written `{ oneOf = [ … ] }` or `{ anyOf = [ … ] }`:
    /// the branches, and the keyword the config wrote.
    Union(Vec<Self>, UnionKind, Constraints),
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

    /// A union of `branches` under `kind`, carrying no constraint.
    #[must_use]
    pub fn union(branches: Vec<Self>, kind: UnionKind) -> Self {
        Self::Union(branches, kind, Constraints::default())
    }

    /// The keywords this shape carries that the eight reads never look at.
    #[must_use]
    pub const fn constraints(&self) -> &Constraints {
        match self {
            Self::Atom(_, constraints)
            | Self::List(_, constraints)
            | Self::Record(_, constraints)
            | Self::Union(_, _, constraints) => constraints,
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
            | Self::Record(_, constraints)
            | Self::Union(_, _, constraints) => constraints,
        }
    }

    /// The keywords of the shape that holds one entry, for a writer: a list's
    /// element type, and the shape itself otherwise. A list's `enum` sits
    /// inside `items`, so a writer that expands it reaches the element type. A
    /// union reaches its scalar branch, the one [`Shape::entry_type`] answers.
    pub fn entry_constraints_mut(&mut self) -> &mut Constraints {
        match self {
            Self::List(items, _) => items.constraints_mut(),
            Self::Ref(inner, _) => inner.entry_constraints_mut(),
            Self::Union(branches, _, constraints) => {
                match branches.iter_mut().find(|branch| branch.is_scalar()) {
                    Some(branch) => branch.constraints_mut(),
                    None => constraints,
                }
            }
            Self::Atom(_, constraints) | Self::Record(_, constraints) => constraints,
        }
    }

    /// The atoms a scalar allows, or `None` for a list, a record and a union.
    #[must_use]
    pub fn atoms(&self) -> Option<&Atoms> {
        match self {
            Self::Atom(atoms, _) => Some(atoms),
            Self::Ref(inner, _) => inner.atoms(),
            Self::List(..) | Self::Record(..) | Self::Union(..) => None,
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
    /// the record neither declares nor opens. A union reads its record branch.
    #[must_use]
    pub fn field(&self, name: &str) -> Option<&Self> {
        match self {
            Self::Record(record, _) => record.field(name),
            Self::Ref(inner, _) => inner.field(name),
            Self::Union(branches, ..) => branches.iter().find_map(|branch| branch.field(name)),
            Self::Atom(..) | Self::List(..) => None,
        }
    }

    /// The shape one entry takes, which is a list's element type, an atom
    /// itself, and `None` for a record, whose values belong to its leaves. A
    /// union reads its scalar branch, the one a text entry parses as. A
    /// `enum` list and a `default` share this one descent. A list field's
    /// entries then meet the element type rather than the list.
    #[must_use]
    pub fn entry_type(&self) -> Option<&Self> {
        match self {
            Self::List(items, _) => Some(items),
            Self::Atom(..) => Some(self),
            Self::Ref(inner, _) => inner.entry_type(),
            Self::Union(branches, ..) => branches.iter().find(|branch| branch.is_scalar()),
            Self::Record(..) => None,
        }
    }

    /// `text` read as one entry of this shape, or `None` when the shape takes
    /// no text entry or the text does not parse. A `date` comes back padded, so
    /// `2026-1-1` and `2026-01-01` read as one value. A union reads its scalar
    /// branch.
    #[must_use]
    pub fn parse_text(&self, text: &str) -> Option<HVal> {
        match self {
            Self::Atom(atoms, _) => atoms.parse_text(text),
            Self::Ref(inner, _) => inner.parse_text(text),
            Self::Union(branches, ..) => branches
                .iter()
                .find(|branch| branch.is_scalar())?
                .parse_text(text),
            Self::List(..) | Self::Record(..) => None,
        }
    }

    /// Whether a regex query's output fits: a list of strings or of paths,
    /// neither of them nullable.
    #[must_use]
    pub fn is_regex_output(&self) -> bool {
        self.list_items()
            .is_some_and(|items| items.is_atom(Atom::String) || items.is_atom(Atom::Path))
    }

    /// Whether this is a list of paths, which `count_paths()` reads. A nullable
    /// path is not one: `count_paths()` would count the `null`s.
    #[must_use]
    pub fn is_path_list(&self) -> bool {
        self.list_items()
            .is_some_and(|items| items.is_atom(Atom::Path))
    }

    /// The element shape of a list, or `None` for every other shape.
    fn list_items(&self) -> Option<&Self> {
        match self.resolved() {
            Self::List(items, _) => Some(items),
            _ => None,
        }
    }

    /// Whether `value` matches this shape. The constraints belong to the
    /// validator, and `enum`, `minimum` and the rest do not narrow it here. A
    /// union matches when one of its branches does.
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
            Self::Union(branches, ..) => branches.iter().any(|branch| branch.accepts(value)),
        }
    }

    /// Apply the project's `[tasks.schema] additional-properties` to every
    /// record this shape holds, for the records whose schema wrote no
    /// `additionalProperties`.
    pub(super) fn apply_default(&mut self, open: bool) {
        match self {
            Self::Atom(..) => {}
            Self::List(items, _) => items.apply_default(open),
            Self::Record(record, _) => record.apply_default(open),
            Self::Ref(inner, _) => inner.apply_default(open),
            Self::Union(branches, ..) => {
                for branch in branches {
                    branch.apply_default(open);
                }
            }
        }
    }

    /// The type as a message names it: `a number`, `an int`, `a list of strings`,
    /// `a record`, `one of a string or a record`. One phrasing for the type refusal
    /// and for an `enum` entry the type cannot read.
    #[must_use]
    pub fn named(&self) -> String {
        match self.resolved() {
            Shape::Atom(atoms, _) => atoms.named(),
            Shape::List(inner, _) => inner.atoms().and_then(Atoms::single).map_or_else(
                || format!("a list of {}", inner.describe()),
                |atom| format!("a list of {}s", atom.as_str()),
            ),
            Shape::Union(branches, ..) => {
                let named: Vec<String> = branches.iter().map(Self::named).collect();
                format!("one of {}", named.join(" or "))
            }
            _ => "a record".to_owned(),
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
            Self::Union(branches, kind, constraints) => {
                let branches: Vec<String> = branches.iter().map(Self::describe).collect();
                let mut parts = vec![format!(
                    "{} = [{}]",
                    toml_key(kind.keyword()),
                    branches.join(", ")
                )];
                parts.extend(constraints.spelled());
                inline(&parts)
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
pub(super) fn inline(parts: &[String]) -> String {
    format!("{{ {} }}", parts.join(", "))
}

/// `name` as a TOML key: bare when it can be, quoted otherwise.
pub(super) fn toml_key(name: &str) -> String {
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
