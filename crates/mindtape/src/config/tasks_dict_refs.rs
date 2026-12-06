//! Expanding `@dicts.<name>` references in `[tasks.tags] allowed` and each
//! `[tasks.fields.<name>]` `enum`.
//!
//! Expansion runs once, at config load (`crate::config::layers::build_config`),
//! after `[dicts]` itself has compiled, never per task. A field's shape keeps
//! the `enum` the project wrote beside the expanded values, so a later reader
//! can reference the dictionary its values come from.
//!
//! A list may mix literal entries and references freely. The result is their
//! union in declaration order, deduplicated (first occurrence wins). A
//! referenced dictionary contributes its own entries in the dictionary's own
//! (alphabetical) order, since [`Dicts`] carries no declaration order of its
//! own to preserve.

use std::collections::HashSet;

use serde_json::Value;

use super::dict_ref::{self, DictRef};
use super::dicts::Dicts;
use super::field_literal::FieldLiteral;
use super::field_names::enum_key;
use super::tasks::{FieldConfig, TasksConfig};
use super::value_type::Shape;
use crate::model::field_descriptor::canonical_text;
use crate::problem::Problem;
use crate::suggest::Unknown;

/// Expand every `@dicts.<name>` reference in `[tasks.tags] allowed` and each
/// `[tasks.fields.<name>] type`'s `enum` against `dicts`, in place. Run once,
/// at config load (`crate::config::layers::build_config`), after `[dicts]`
/// itself has compiled, never per task. Every downstream reader (validation,
/// `mt add` slot completion, the generated schema) then works from the expanded
/// list alone.
///
/// A field's shape keeps the `enum` the project wrote when it references a
/// dictionary, so `mt config show --resolved` prints the reference beside the
/// values it expands to. A literal that starts with `@` but not `@dicts.` fails
/// the load with the canonical spelling as the next step.
///
/// # Errors
/// One problem per unknown dictionary name referenced, each carrying a
/// nearest-match suggestion, and one per `@<name>` entry, joined one per line.
pub(crate) fn expand_dict_refs(tasks: &mut TasksConfig, dicts: &Dicts) -> Result<(), Problem> {
    let mut problems = Vec::new();
    if let Err(msg) = expand_list(&mut tasks.tags.allowed, None, dicts, "tasks.tags.allowed") {
        problems.push(msg);
    }
    for (name, field) in &mut tasks.fields {
        if let Err(msg) = expand_field(name, field, dicts) {
            problems.push(msg);
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(Problem::join(problems))
    }
}

/// Expand one field's `enum`, keeping the written list when it references a
/// dictionary.
fn expand_field(name: &str, field: &mut FieldConfig, dicts: &Dicts) -> Result<(), Problem> {
    let ty = field.ty.ty().clone();
    let label = format!("tasks.fields.{name}.{}", enum_key(&ty));
    let mut values = ty.enum_holder().constraints().enum_literals();
    if values.is_empty() {
        return Ok(());
    }
    let written = values.clone();
    let named = expand_list(&mut values, Some(&ty), dicts, &label)?;
    let expanded: Vec<Value> = values.iter().map(literal_value).collect();
    let constraints = field.ty.ty_mut().enum_holder_mut();
    let expanded = Value::Array(expanded);
    if named {
        let written: Vec<Value> = written.iter().map(literal_value).collect();
        constraints.set_enum(Some(Value::Array(written)), expanded);
    } else {
        constraints.set_enum_values(expanded);
    }
    Ok(())
}

/// One entry of an `enum`/`allowed` list, as [`expand_list`] reads it. The two
/// lists differ only in what an entry is: a tag is text, and a field's value is
/// the literal its `type` spells.
trait ListEntry: Clone {
    /// How the entry reads as a dictionary reference.
    fn dict_ref(&self) -> DictRef<'_>;

    /// The text two entries deduplicate by, or `None` when the entry cannot be
    /// one of the list's values and so keeps its place.
    fn key(&self, ty: Option<&Shape>) -> Option<String>;

    /// The entry a dictionary's `value` becomes.
    fn from_dict(value: &str) -> Self;
}

impl ListEntry for String {
    fn dict_ref(&self) -> DictRef<'_> {
        dict_ref::read(self)
    }

    fn key(&self, _ty: Option<&Shape>) -> Option<String> {
        Some(self.clone())
    }

    fn from_dict(value: &str) -> Self {
        value.to_owned()
    }
}

impl ListEntry for FieldLiteral {
    fn dict_ref(&self) -> DictRef<'_> {
        FieldLiteral::dict_ref(self)
    }

    fn key(&self, ty: Option<&Shape>) -> Option<String> {
        canonical_text(ty?, self)
    }

    fn from_dict(value: &str) -> Self {
        Self::Str(value.to_owned())
    }
}

/// Expand one `enum`/`allowed` list in place against `dicts`. A
/// `@dicts.<name>` entry becomes that dictionary's entries, a literal entry
/// stays as-is, and the result keeps the first occurrence of each value.
/// `label` names the list in an error message (`tasks.tags.allowed`,
/// `tasks.fields.x-kind.type.enum`), and `ty` is the field's type, which an
/// `enum` entry reads and a tag list ignores. Returns whether any entry
/// referenced a dictionary.
fn expand_list<T: ListEntry>(
    list: &mut Vec<T>,
    ty: Option<&Shape>,
    dicts: &Dicts,
    label: &str,
) -> Result<bool, Problem> {
    let mut out = Vec::with_capacity(list.len());
    let mut seen: HashSet<String> = HashSet::new();
    let mut problems = Vec::new();
    let mut named = false;
    for entry in list.iter() {
        match entry.dict_ref() {
            DictRef::Value => push_unique(&mut out, &mut seen, entry, ty),
            DictRef::Bare(name) => problems.push(dict_ref::bare_problem(label, name)),
            DictRef::Dict(name) => {
                named = true;
                let Some(dict) = dicts.get(name) else {
                    problems.push(unknown_dict(label, name, dicts));
                    continue;
                };
                for value in dict.entries() {
                    let entry = T::from_dict(value);
                    push_unique(&mut out, &mut seen, &entry, ty);
                }
            }
        }
    }
    if problems.is_empty() {
        *list = out;
        Ok(named)
    } else {
        Err(Problem::join(problems))
    }
}

/// Push `entry` unless a value with its canonical text is already in `out`.
fn push_unique<T: ListEntry>(
    out: &mut Vec<T>,
    seen: &mut HashSet<String>,
    entry: &T,
    ty: Option<&Shape>,
) {
    if entry.key(ty).is_none_or(|key| seen.insert(key)) {
        out.push(entry.clone());
    }
}

/// One literal as the `enum` entry that spells it, the inverse of
/// [`Constraints::enum_literals`](crate::config::value_type::Constraints::enum_literals).
/// A list and a record recurse, and a nested entry keeps its shape.
pub(crate) fn literal_value(literal: &FieldLiteral) -> Value {
    match literal {
        FieldLiteral::Str(text) => Value::String(text.clone()),
        FieldLiteral::Int(num) => Value::from(*num),
        FieldLiteral::Float(num) => Value::from(*num),
        FieldLiteral::Bool(flag) => Value::Bool(*flag),
        FieldLiteral::List(items) => Value::Array(items.iter().map(literal_value).collect()),
        FieldLiteral::Record(entries) => Value::Object(
            entries
                .iter()
                .map(|(name, entry)| (name.clone(), literal_value(entry)))
                .collect(),
        ),
    }
}

/// The problem an unknown `@dicts.<name>` name draws, with the nearest known
/// name.
fn unknown_dict(label: &str, name: &str, dicts: &Dicts) -> Problem {
    let known: Vec<String> = dicts.names().map(ToOwned::to_owned).collect();
    Problem::new(format!(
        "{label}: unknown dict: {}",
        crate::config::quote(name)
    ))
    .with(Unknown::among(name, known.iter().map(String::as_str)))
}

#[cfg(test)]
#[path = "tasks_dict_refs_tests.rs"]
mod tests;
