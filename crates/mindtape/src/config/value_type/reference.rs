//! The `$ref` a field's `type` writes: the file it names, read and walked until
//! the chain ends.
//!
//! A `$ref` resolves against the directory of the file that wrote it. The first
//! hop resolves against the directory of the config file that declared the
//! field. Each hop after it resolves against the directory of the file the hop
//! before read. A file that reaches itself fails the load rather than looping.
//! The walk refuses a keyword beside `$ref`, because draft 2020-12 applies both
//! and the subset reads one schema per shape.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use super::Shape;
use super::parse::{normalize, walk};
use crate::config::schema_subset::{external, read};
use crate::problem::Problem;

/// The shape a `$ref` names: the file it points at, read and walked, with the
/// `$ref` text kept for `describe` and `to_schema`.
///
/// `base` is the directory of the file that wrote the `$ref`. `seen` holds the
/// files the chain already read, and a file that reaches itself fails the load.
/// Two branches that name the same file don't make a cycle. The walk drops it
/// again on the way out.
pub(super) fn shape(
    entries: &Map<String, Value>,
    value: &Value,
    at: &str,
    base: &Path,
    seen: &mut BTreeSet<PathBuf>,
) -> Result<Shape, Problem> {
    refuse_sibling(entries, at)?;
    let Some(text) = value.as_str() else {
        return Err(Problem::new(format!("{at}/$ref: `$ref` is a path")));
    };
    let Some(path) = external(base, text) else {
        return Err(Problem::new(format!(
            "{at}/$ref: a pointer into the same schema is not supported yet"
        )));
    };
    if !seen.insert(path.clone()) {
        return Err(cycle(&path));
    }
    let schema = read(&path)?;
    let child = format!("{at}/$ref");
    let inner = walk(
        &normalize(&schema, &child)?,
        &child,
        path.parent().unwrap_or(base),
        seen,
    )?;
    seen.remove(&path);
    Ok(Shape::Ref(Box::new(inner), text.to_owned()))
}

/// Refuse a keyword beside `$ref`.
fn refuse_sibling(entries: &Map<String, Value>, at: &str) -> Result<(), Problem> {
    let Some(keyword) = entries.keys().find(|keyword| keyword.as_str() != "$ref") else {
        return Ok(());
    };
    Err(Problem::new(format!(
        "{at}: `$ref` beside `{keyword}` is not supported yet"
    )))
}

/// The refusal of a `$ref` chain that reaches a file it already read. The text
/// states the file, and the caller's key states the field.
fn cycle(path: &Path) -> Problem {
    Problem::new(format!(
        "{}: a `$ref` cycle is not supported yet",
        crate::display_path(path)
    ))
}

/// Whether `schema` writes a `$ref` anywhere, which only a load can resolve.
pub(super) fn holds_ref(schema: &Value) -> bool {
    match schema {
        Value::Object(entries) => entries.contains_key("$ref") || entries.values().any(holds_ref),
        Value::Array(items) => items.iter().any(holds_ref),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => false,
    }
}
