//! Load-time checks of every `[tasks.fields.<name>]` key: the name itself, the
//! `type` it declares, and the keys a project cannot write.
//!
//! Validation reads only `kind` and `x-<ns>` names, and refuses any other key
//! instead of loading it as an inert declaration. A field has no path reader,
//! `kind` holds one string, and a list is `type = ["string"]`.

use crate::config::tasks::{FieldConfig, FieldExample, TasksConfig};
use crate::config::value_type::{ValueAtom, ValueType};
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

/// Every problem with the `[tasks.fields]` table: a name nothing reads, a
/// `type` the field cannot hold, an `example` whose shape disagrees with the
/// type, and the retired `multiple` key.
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
            "tasks.fields.{name}.multiple: `multiple` is gone; write `type = [\"string\"]` for a list"
        )));
    }
    out
}

/// A `type` the field cannot hold: `path` has no field reader, and `kind` is
/// one string.
fn type_problem(name: &str, field: &FieldConfig) -> Option<Problem> {
    if matches!(field.ty.ty(), ValueType::Atom(ValueAtom::Path)) {
        return Some(Problem::new(format!(
            "tasks.fields.{name}.type: a field has no path reader; use `string`"
        )));
    }
    if name == "kind" && !matches!(field.ty.ty(), ValueType::Atom(ValueAtom::String)) {
        return Some(Problem::new(format!(
            "tasks.fields.{name}.type: `kind` holds one string, not {}",
            field.ty.ty().describe()
        )));
    }
    None
}

/// An `example` whose shape disagrees with the declared type: one value for a
/// list, or a list for a scalar.
fn example_problem(name: &str, field: &FieldConfig) -> Option<Problem> {
    let list = matches!(field.ty.ty(), ValueType::List(_));
    let want = match field.example {
        Some(FieldExample::Many(_)) if !list => "one value",
        Some(FieldExample::One(_)) if list => "a list",
        _ => return None,
    };
    Some(Problem::new(format!(
        "tasks.fields.{name}.example: must be {want}"
    )))
}

#[cfg(test)]
#[path = "field_names_tests.rs"]
mod tests;
