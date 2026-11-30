//! Load-time checks of every `[tasks.fields.<name>]` key: the name itself, the
//! `type` it declares, the literal each `values`, `default` and `example` entry
//! writes, and the keys a project cannot write.
//!
//! Validation reads only `kind` and `x-<ns>` names, and refuses any other key
//! instead of loading it as an inert declaration. A field has no path reader,
//! `kind` holds one string, and a list is `type = { type = "array", items = "string" }`.

use crate::config::field_literal::FieldLiteral;
use crate::config::tasks::{FieldConfig, FieldExample, TasksConfig};
use crate::config::value_type::{Atom, Shape};
use crate::model::field_descriptor::{canonical_text, named};
use crate::problem::Problem;

/// Core fields that carry their own `[tasks.<name>]` table, which a
/// `[tasks.fields.<name>]` entry would shadow without effect.
const OWN_TABLE_FIELDS: [&str; 9] = [
    "status",
    "priority",
    "difficulty",
    "assignee",
    "estimate",
    "tags",
    "id",
    "links",
    "recur",
];

/// Every problem with the `[tasks.fields]` table. A name nothing reads, a
/// `type` the field cannot hold, an `example` whose shape disagrees with the
/// type, a literal the type cannot read, and the retired `multiple` key. Each
/// problem leads with the dotted key it is about.
#[must_use]
pub(crate) fn validate_field_names(tasks: &TasksConfig) -> Vec<Problem> {
    let mut out: Vec<Problem> = tasks
        .fields
        .keys()
        .filter(|name| *name != "kind" && !name.starts_with("x-"))
        .map(|name| {
            if OWN_TABLE_FIELDS.contains(&name.as_str()) {
                Problem::new(format!(
                    "tasks.fields.{name}: configured in [tasks.{name}], not here"
                ))
            } else {
                Problem::new(format!(
                    "tasks.fields.{name}: unknown field: {}; use kind or an x-<ns> name",
                    crate::config::quote(name)
                ))
            }
        })
        .collect();
    out.extend(
        tasks
            .fields
            .iter()
            .flat_map(|(name, field)| field_problems(name, field)),
    );
    out
}

/// The problems one `[tasks.fields.<name>]` entry carries.
fn field_problems(name: &str, field: &FieldConfig) -> Vec<Problem> {
    let mut out = Vec::new();
    if let Some(problem) = type_problem(name, field) {
        out.push(problem);
    }
    if let Some(problem) = example_problem(name, field) {
        out.push(problem);
    }
    if field.multiple.is_some() {
        out.push(Problem::new(format!(
            "tasks.fields.{name}.multiple: `multiple` is gone; write `type = {{ type = \"array\", items = \"string\" }}` for a list"
        )));
    }
    if field.values.is_some() {
        out.push(Problem::new(format!(
            "tasks.fields.{name}.values: `values` is gone; write `enum` inside `type`, as in `type = {{ type = \"string\", enum = [\"alpha\", \"beta\"] }}`"
        )));
    }
    out.extend(literal_problems(name, field));
    out
}

/// A `type` the field cannot hold: `path` has no field reader, and `kind` is
/// one string.
fn type_problem(name: &str, field: &FieldConfig) -> Option<Problem> {
    if is_path(field.ty.ty()) {
        return Some(Problem::new(format!(
            "tasks.fields.{name}.type: a field has no path reader; use `string`"
        )));
    }
    if name == "kind" && !field.ty.ty().is_atom(Atom::String) {
        return Some(Problem::new(format!(
            "tasks.fields.{name}.type: `kind` holds one string, not {}",
            field.ty.ty().describe()
        )));
    }
    None
}

/// Whether `ty` is `path`, or a list of it. A field has no `count_paths()`
/// reader, so neither type has anything to read the value with.
fn is_path(ty: &Shape) -> bool {
    let entry = match ty {
        Shape::List(inner, _) => inner.as_ref(),
        other => other,
    };
    entry.is_atom(Atom::Path)
}

/// An `example` whose shape disagrees with the declared type: one value for a
/// list, or a list for a scalar.
fn example_problem(name: &str, field: &FieldConfig) -> Option<Problem> {
    let list = matches!(field.ty.ty(), Shape::List(..));
    let want = match field.example {
        Some(FieldExample::Many(_)) if !list => "one value",
        Some(FieldExample::One(_)) if list => "a list",
        _ => return None,
    };
    Some(Problem::new(format!(
        "tasks.fields.{name}.example: must be {want}"
    )))
}

/// A `values`, `default` or `example` entry the field's type cannot read. A
/// record has no entry type, and its values belong to its leaves. The three keys
/// draw their refusal before it reads any entry, or a record's `values` would
/// report "not a record" instead of pointing at the leaves.
fn literal_problems(name: &str, field: &FieldConfig) -> Vec<Problem> {
    let ty = field.ty.ty();
    let Some(entry) = ty.entry_type() else {
        return record_problems(name, field);
    };
    literals(field)
        .into_iter()
        .filter(|(_, literal)| canonical_text(ty, literal).is_none())
        .map(|(key, literal)| {
            Problem::new(format!(
                "tasks.fields.{name}.{key}: `{literal}` is not {}",
                named(entry)
            ))
        })
        .collect()
}

/// The refusal of `values`, `default` or `example` on a record, one per key the
/// entry writes. A record's values belong to its leaves, which a nested
/// `[tasks.fields.<name>.fields.<leaf>]` table declares. The next step sits in
/// the message rather than in a hint. `Config::validate` joins its problems,
/// and `ConfigError::invalid` keeps only the first one's hint, so a hint here
/// would reach no reader.
fn record_problems(name: &str, field: &FieldConfig) -> Vec<Problem> {
    [
        (
            "enum",
            !field.ty.ty().constraints().enum_literals().is_empty(),
        ),
        ("default", field.default.is_some()),
        ("example", field.example.is_some()),
    ]
    .into_iter()
    .filter(|(_, written)| *written)
    .map(|(key, _)| {
        Problem::new(format!(
            "tasks.fields.{name}.{key}: a record's values belong to its leaves; \
             declare [tasks.fields.{name}.fields.<leaf>] for each leaf"
        ))
    })
    .collect()
}

/// The config key that holds a field's `enum`: inside `items` for a list, and
/// on `type` itself otherwise. A refusal quotes the key the project wrote.
#[must_use]
pub(crate) fn enum_key(ty: &Shape) -> &'static str {
    if matches!(ty, Shape::List(..)) {
        "type.items.enum"
    } else {
        "type.enum"
    }
}

/// Every literal the field writes, keyed by the config key it sits under.
fn literals(field: &FieldConfig) -> Vec<(&'static str, FieldLiteral)> {
    let ty = field.ty.ty();
    let mut out: Vec<(&'static str, FieldLiteral)> = ty
        .entry_type()
        .unwrap_or(ty)
        .constraints()
        .enum_literals()
        .into_iter()
        .map(|value| (enum_key(ty), value))
        .collect();
    out.extend(field.default.iter().map(|value| ("default", value.clone())));
    match &field.example {
        Some(FieldExample::One(value)) => out.push(("example", value.clone())),
        Some(FieldExample::Many(values)) => {
            out.extend(values.iter().map(|value| ("example", value.clone())));
        }
        None => {}
    }
    out
}

#[cfg(test)]
#[path = "field_names_tests.rs"]
mod tests;
