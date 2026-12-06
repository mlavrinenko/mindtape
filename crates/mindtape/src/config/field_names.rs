//! Load-time checks of every `[tasks.fields.<name>]` key: the name itself, the
//! `type` it declares, the literal each `enum`, `default` and `examples` entry
//! writes, and the keys a project cannot write. A `default` and an `examples`
//! entry also meet the compiled validator behind the field's `type`, so a value
//! outside its constraints fails the load before a task reads it.
//!
//! Validation reads the names a project may declare and refuses any other key,
//! instead of loading it as an inert declaration. A field's `path` type is not
//! supported yet, and a list is
//! `type = { type = "array", items = "string" }`.

use crate::config::Config;
use crate::config::dict_ref::{self, DictRef};
use crate::config::field_literal::FieldLiteral;
use crate::config::tasks::{FieldConfig, TasksConfig};
use crate::config::value_type::{Atom, Shape};
use crate::model::field_descriptor::{Descriptor, canonical_text, descriptors};
use crate::model::fields;
use crate::problem::Problem;

/// Core fields that carry their own `[tasks.<name>]` table, which a
/// `[tasks.fields.<name>]` entry would shadow without effect.
const OWN_TABLE_FIELDS: [&str; 7] = [
    "status", "priority", "estimate", "tags", "id", "links", "recur",
];

impl TasksConfig {
    /// Whether `[tasks.fields]` declares `name`'s root: a filter, a sort, a
    /// column and a write read only a declared field.
    #[must_use]
    pub fn declares(&self, name: &str) -> bool {
        self.fields.contains_key(fields::root_of(name))
    }

    /// The JSON array the prelude reads from its `mindtape-declared`
    /// `sys.inputs` entry: every `x-<ns>` name `[tasks.fields]` declares.
    #[must_use]
    pub fn declared_sys_input(&self) -> String {
        let names: Vec<&str> = self
            .fields
            .keys()
            .filter(|name| name.starts_with("x-"))
            .map(String::as_str)
            .collect();
        serde_json::to_string(&names).unwrap_or_else(|_| "[]".to_owned())
    }
}

/// Every problem with the `[tasks.fields]` table. A name nothing reads, a
/// `type` the field cannot hold, a literal the type cannot read, and the
/// retired `multiple`, `values` and `example` keys. Each problem leads with the
/// dotted key it is about.
///
/// A `default` and an `examples` entry meet the compiled validator behind the
/// field's `type`, so a value outside `minimum`, `maximum`, `enum`, `pattern`
/// or `required` fails the load. A config built in memory carries no validator,
/// and the type's own read answers alone.
#[must_use]
pub(crate) fn validate_field_names(config: &Config) -> Vec<Problem> {
    let tasks = &config.tasks;
    let described = descriptors(config);
    let mut out: Vec<Problem> = tasks
        .fields
        .keys()
        .filter(|name| !fields::is_extra(name))
        .map(|name| {
            if OWN_TABLE_FIELDS.contains(&name.as_str()) {
                Problem::new(format!(
                    "tasks.fields.{name}: configured in [tasks.{name}], not here"
                ))
            } else {
                Problem::new(format!(
                    "tasks.fields.{name}: unknown field: {}; use an x-<ns> name",
                    crate::config::quote(name)
                ))
            }
        })
        .collect();
    out.extend(tasks.fields.iter().flat_map(|(name, field)| {
        let descriptor = described
            .iter()
            .find(|descriptor| descriptor.name.as_ref() == name.as_str());
        field_problems(name, field, descriptor)
    }));
    out
}

/// The problems one `[tasks.fields.<name>]` entry carries.
fn field_problems(
    name: &str,
    field: &FieldConfig,
    described: Option<&Descriptor<'_>>,
) -> Vec<Problem> {
    let mut out = Vec::new();
    if let Some(problem) = type_problem(name, field) {
        out.push(problem);
    }
    out.extend(retired_problems(name, field));
    out.extend(reference_problems(name, field));
    out.extend(literal_problems(name, field, described));
    out
}

/// The refusal of each key a project wrote before its replacement landed, one
/// per key the entry writes. The hint carries the replacement.
fn retired_problems(name: &str, field: &FieldConfig) -> Vec<Problem> {
    [
        (
            "multiple",
            field.multiple.is_some(),
            "write `type = { type = \"array\", items = \"string\" }` for a list",
        ),
        (
            "values",
            field.values.is_some(),
            "write `enum` inside `type`, as in `type = { type = \"string\", enum = [\"alpha\", \"beta\"] }`",
        ),
        (
            "example",
            field.example.is_some(),
            "write `examples`, a list of example values",
        ),
    ]
    .into_iter()
    .filter(|(_, written, _)| *written)
    .map(|(key, _, next)| {
        Problem::new(format!("tasks.fields.{name}.{key}: `{key}` is gone")).hint(next)
    })
    .collect()
}

/// A `type` the field cannot hold: `path` has no field reader.
fn type_problem(name: &str, field: &FieldConfig) -> Option<Problem> {
    if is_path(field.ty.ty()) {
        return Some(Problem::new(format!(
            "tasks.fields.{name}.type: `path` is not supported yet"
        )));
    }
    None
}

/// Whether `ty` is `path`, or a list of it. A field has no `count_paths()`
/// reader, so neither type has anything to read the value with.
fn is_path(ty: &Shape) -> bool {
    ty.entry_type().unwrap_or(ty).is_atom(Atom::Path)
}

/// An `enum`, `default` or `examples` entry the field's type cannot read, or
/// one the validator refuses. A record reads a record literal and a list reads
/// a list literal, and the leaves of either meet the validator. A record's
/// `enum` stays refused, because its allowed values are a list of records, a
/// separate feature. A union with no scalar branch has no entry type either,
/// and `mt` has no literal to read one as. The keys draw their refusal before
/// it reads any entry, or a record's `enum` would report "not a record"
/// instead.
fn literal_problems(
    name: &str,
    field: &FieldConfig,
    described: Option<&Descriptor<'_>>,
) -> Vec<Problem> {
    let ty = field.ty.ty();
    if ty.entry_type().is_none() {
        return match ty.resolved() {
            Shape::Record(..) => record_problems(name, field, described),
            _ => literal_refusals(
                name,
                field,
                "a union with no scalar branch is not supported yet",
            ),
        };
    }
    literals(field)
        .into_iter()
        .filter(|(key, literal)| *key != enum_key(ty) || !is_reference(literal))
        .filter_map(|literal| literal_problem(name, field, described, literal))
        .collect()
}

/// The refusal of a record's `enum`, and of each `default` and `examples`
/// entry the validator refuses. A record's leaves belong to its
/// `type.properties`.
fn record_problems(
    name: &str,
    field: &FieldConfig,
    described: Option<&Descriptor<'_>>,
) -> Vec<Problem> {
    let mut out = record_refusals(name, field);
    out.extend(
        literals(field)
            .into_iter()
            .filter(|(key, _)| *key != enum_key(field.ty.ty()))
            .filter_map(|literal| literal_problem(name, field, described, literal)),
    );
    out
}

/// The refusal of one literal, or `None` when the field's rules hold it. An
/// `enum` entry reads through the type alone, because a list field's `enum`
/// sits inside `items` and the validator behind the field reads the list. A
/// `default` and an `examples` entry meet the validator, or the type's own
/// read when the config never loaded from disk.
fn literal_problem(
    name: &str,
    field: &FieldConfig,
    described: Option<&Descriptor<'_>>,
    (key, literal): (String, FieldLiteral),
) -> Option<Problem> {
    let ty = field.ty.ty();
    let at = format!("tasks.fields.{name}.{key}");
    if key == enum_key(ty) {
        return unread(ty, &at, &literal);
    }
    match described {
        Some(described) if described.validator.is_some() => {
            described.literal_refusal(&at, &literal)
        }
        _ => unread(ty, &at, &literal),
    }
}

/// The refusal of a literal the field's type cannot read, or `None` when it
/// reads it. A record has no entry type, and its leaves belong to the
/// validator.
fn unread(ty: &Shape, at: &str, literal: &FieldLiteral) -> Option<Problem> {
    let entry = ty.entry_type()?;
    (!reads(ty, literal))
        .then(|| Problem::new(format!("{at}: `{literal}` is not {}", entry.named())))
}

/// The refusal of a record's `enum`. A record's `default` and `examples` read a
/// record literal, and their leaves meet the validator.
fn record_refusals(name: &str, field: &FieldConfig) -> Vec<Problem> {
    written_literals(field)
        .filter(|key| *key == "enum")
        .map(|key| Problem::new(format!("tasks.fields.{name}.{key}: not supported yet")))
        .collect()
}

/// Whether `ty` reads `literal` as a value it holds. A list reads a list
/// literal, and every other literal reads through [`canonical_text`], which
/// descends to a list's element type.
fn reads(ty: &Shape, literal: &FieldLiteral) -> bool {
    match literal {
        FieldLiteral::List(_) => ty.is_list(),
        _ => canonical_text(ty, literal).is_some(),
    }
}

/// The refusal of an `@<name>` entry: the canonical spelling is
/// `@dicts.<name>`.
fn reference_problems(name: &str, field: &FieldConfig) -> Vec<Problem> {
    let ty = field.ty.ty();
    let label = format!("tasks.fields.{name}.{}", enum_key(ty));
    ty.enum_holder()
        .constraints()
        .enum_literals()
        .into_iter()
        .filter_map(|literal| match literal {
            FieldLiteral::Str(text) => match dict_ref::read(&text) {
                DictRef::Bare(name) => Some(dict_ref::bare_problem(&label, name)),
                DictRef::Value | DictRef::Dict(_) => None,
            },
            FieldLiteral::Int(_)
            | FieldLiteral::Float(_)
            | FieldLiteral::Bool(_)
            | FieldLiteral::List(_)
            | FieldLiteral::Record(_) => None,
        })
        .collect()
}

/// Whether a literal references a dictionary. The loader expands a reference
/// before this check reads the list. A reference that reaches here comes from a
/// config parsed without a root, and its values are not literals yet.
fn is_reference(literal: &FieldLiteral) -> bool {
    !matches!(literal.dict_ref(), DictRef::Value)
}

/// One refusal per literal key the field writes, led by the key and followed by
/// `reason`.
fn literal_refusals(name: &str, field: &FieldConfig, reason: &str) -> Vec<Problem> {
    written_literals(field)
        .map(|key| Problem::new(format!("tasks.fields.{name}.{key}: {reason}")))
        .collect()
}

/// The literal keys the field writes, in the order a refusal lists them.
fn written_literals(field: &FieldConfig) -> impl Iterator<Item = &'static str> {
    [
        (
            "enum",
            !field.ty.ty().constraints().enum_literals().is_empty(),
        ),
        ("default", field.default.is_some()),
        ("examples", !field.examples.is_empty()),
    ]
    .into_iter()
    .filter(|(_, written)| *written)
    .map(|(key, _)| key)
}

/// The config key that holds a field's `enum`: inside `items` for a list, and
/// on `type` itself otherwise. A refusal quotes the key the project wrote.
#[must_use]
pub(crate) fn enum_key(ty: &Shape) -> &'static str {
    if ty.is_list() {
        "type.items.enum"
    } else {
        "type.enum"
    }
}

/// Every literal the field writes, keyed by the config key it sits under. An
/// `examples` entry carries its index. A refusal then quotes the entry it read.
fn literals(field: &FieldConfig) -> Vec<(String, FieldLiteral)> {
    let ty = field.ty.ty();
    let mut out: Vec<(String, FieldLiteral)> = ty
        .enum_holder()
        .constraints()
        .enum_literals()
        .into_iter()
        .map(|value| (enum_key(ty).to_owned(), value))
        .collect();
    out.extend(
        field
            .default
            .iter()
            .map(|value| ("default".to_owned(), value.clone())),
    );
    out.extend(
        field
            .examples
            .iter()
            .enumerate()
            .map(|(index, value)| (format!("examples[{index}]"), value.clone())),
    );
    out
}

#[cfg(test)]
#[path = "field_names_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "field_names_literal_tests.rs"]
mod literal_tests;
