//! The JSON Schema keyword subset a field's `type` or a collector's `returns`
//! may spell.
//!
//! `mt` reads a schema, not only validates against it. Every keyword outside the
//! subset gets a refusal that names it. A denylist cannot be total, because
//! `$dynamicRef` and `$id` would walk in.
//!
//! [`ALLOWED`] is the one list a `type` may spell. [`REFUSED`] holds each
//! keyword outside it, and [`refusal`] draws the refusal.
//! [`load_refs`] reads every file a `$ref` names, for the validator to resolve.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

use serde_json::{Map, Value};

use crate::problem::Problem;
use crate::suggest::Unknown;

/// Every keyword a schema may spell: the structural ones `mt` reads, the
/// constraints it hands to the validator, and the annotations it carries.
pub(crate) const ALLOWED: [&str; 33] = [
    // Structural.
    "type",
    "$ref",
    "format",
    "properties",
    "required",
    "additionalProperties",
    "items",
    "enum",
    "const",
    "oneOf",
    "anyOf",
    // Constraint.
    "minLength",
    "maxLength",
    "pattern",
    "minimum",
    "maximum",
    "exclusiveMinimum",
    "exclusiveMaximum",
    "multipleOf",
    "minItems",
    "maxItems",
    "uniqueItems",
    "minProperties",
    "maxProperties",
    "propertyNames",
    "dependentRequired",
    // Annotation.
    "description",
    "title",
    "default",
    "examples",
    "deprecated",
    "$schema",
    "$comment",
];

/// The keywords a schema may not spell. A keyword in neither this table nor
/// [`ALLOWED`] is a misspelling, and [`refusal`] offers the nearest allowed
/// name.
pub(crate) const REFUSED: [&str; 22] = [
    "allOf",
    "not",
    "if",
    "then",
    "else",
    "patternProperties",
    "dependentSchemas",
    "unevaluatedProperties",
    "unevaluatedItems",
    "prefixItems",
    "contains",
    "contentSchema",
    "$defs",
    "$id",
    "$anchor",
    "$dynamicRef",
    "additionalItems",
    "dependencies",
    "minContains",
    "contentEncoding",
    "readOnly",
    "writeOnly",
];

/// Every file `schema` reaches through `$ref`, read once and parsed, keyed by
/// the path it resolved to. `base` is the directory of the file that wrote
/// `schema`, which the first hop resolves against.
///
/// # Errors
/// Returns a [`Problem`] naming the path of a `$ref` file that is missing, or
/// that doesn't hold JSON.
pub(crate) fn load_refs(schema: &Value, base: &Path) -> Result<BTreeMap<PathBuf, Value>, Problem> {
    let mut files = BTreeMap::new();
    let mut seen = BTreeSet::new();
    collect(schema, base, &mut files, &mut seen)?;
    Ok(files)
}

/// [`load_refs`] over one node: the file its `$ref` names, then every nested
/// schema. `base` is the directory of the file that wrote `node`, and a `$ref`
/// inside the file just read resolves against that file's own directory. `seen`
/// ends a cycle of two files that reference each other.
fn collect(
    node: &Value,
    base: &Path,
    files: &mut BTreeMap<PathBuf, Value>,
    seen: &mut BTreeSet<PathBuf>,
) -> Result<(), Problem> {
    let Some(map) = node.as_object() else {
        return Ok(());
    };
    let reference = map.get("$ref").and_then(Value::as_str);
    if let Some(path) = reference.and_then(|reference| external(base, reference))
        && seen.insert(path.clone())
    {
        let value = read(&path)?;
        collect(&value, path.parent().unwrap_or(base), files, seen)?;
        files.insert(path, value);
    }
    for sub in subschemas(map) {
        collect(sub, base, files, seen)?;
    }
    Ok(())
}

/// The child schemas of `map`: the ones a keyword nests. Every other keyword
/// holds a value. The walk never reads an `enum` entry as a schema.
fn subschemas(map: &Map<String, Value>) -> Vec<&Value> {
    let mut out = Vec::new();
    out.extend(
        map.get("properties")
            .and_then(Value::as_object)
            .into_iter()
            .flat_map(Map::values),
    );
    for keyword in ["additionalProperties", "items", "propertyNames"] {
        out.extend(map.get(keyword));
    }
    for keyword in ["oneOf", "anyOf"] {
        out.extend(
            map.get(keyword)
                .and_then(Value::as_array)
                .into_iter()
                .flatten(),
        );
    }
    out
}

/// The file `reference` names, or `None` for a pointer into the schema itself.
pub(crate) fn external(base: &Path, reference: &str) -> Option<PathBuf> {
    let path = reference.split('#').next().unwrap_or(reference);
    if path.is_empty() {
        return None;
    }
    Some(resolve(base, path))
}

/// `path` joined to `base`, with `.` and `..` read out. The walk and the
/// validator then agree on which file a `$ref` names.
fn resolve(base: &Path, path: &str) -> PathBuf {
    let mut out = PathBuf::new();
    for part in base.join(path).components() {
        match part {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

/// The schema `path` holds, read once.
pub(crate) fn read(path: &Path) -> Result<Value, Problem> {
    let text = std::fs::read_to_string(path).map_err(|error| unreadable(path, &error))?;
    serde_json::from_str(&text).map_err(|error| {
        Problem::new(format!(
            "{}: not JSON: {error}; write a JSON Schema document",
            crate::display_path(path)
        ))
    })
}

/// The refusal of a `$ref` file that will not read.
fn unreadable(path: &Path, error: &std::io::Error) -> Problem {
    let what = if error.kind() == std::io::ErrorKind::NotFound {
        "no such file".to_owned()
    } else {
        error.to_string()
    };
    Problem::new(format!(
        "{}: {what}; write the path relative to the config file",
        crate::display_path(path)
    ))
}

/// The refusal of `keyword`, led by `key`. A keyword in [`REFUSED`] draws one
/// sentence: `mt` doesn't support it yet. A misspelling draws the nearest name
/// in [`ALLOWED`], and the enumeration rides along as the next step.
pub(crate) fn refusal(keyword: &str, key: &str) -> Problem {
    if REFUSED.contains(&keyword) {
        return Problem::new(format!("{key}: `{keyword}` is not supported yet"));
    }
    Problem::new(format!("{key}: unknown keyword: `{keyword}`"))
        .with(Unknown::among(keyword, ALLOWED))
        .hint("use one of the subset's keywords")
}

#[cfg(test)]
#[path = "schema_subset_tests.rs"]
mod tests;
