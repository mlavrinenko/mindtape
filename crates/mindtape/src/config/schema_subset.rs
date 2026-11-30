//! The JSON Schema keyword subset a field's `type` or a collector's `returns`
//! may spell.
//!
//! `mt` reads a schema, not only validates against it. Every keyword outside the
//! subset gets a refusal that names it. A denylist cannot be total, because
//! `$dynamicRef` and `$id` would walk in.
//!
//! [`ALLOWED`] is the one list a `type` may spell. [`REFUSED`] holds each
//! keyword outside it with what to write instead, and [`refusal`] draws both.
//! [`load_refs`] reads every file a `$ref` names, for the validator to resolve.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

use serde_json::{Map, Value};

use crate::problem::Problem;
use crate::suggest::Unknown;

/// Every keyword a schema may spell: the structural ones `mt` reads, the
/// constraints it hands to the validator, and the annotations it carries.
pub(crate) const ALLOWED: [&str; 30] = [
    // Structural.
    "type",
    "format",
    "properties",
    "required",
    "additionalProperties",
    "items",
    "enum",
    "const",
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

/// The workaround for a keyword that only names or points at a `$ref`. The
/// shape goes inline until `carry-a-ref-in-a-field-type` lands.
const INLINE_SHAPE: &str = "write the shape inline until `carry-a-ref-in-a-field-type` lands";

/// The keywords a schema may not spell, each with what to write instead. A
/// keyword in neither this table nor [`ALLOWED`] is a misspelling, and
/// [`refusal`] offers the nearest allowed name.
pub(crate) const REFUSED: [(&str, &str); 25] = [
    (
        "oneOf",
        "write `type = [\"string\",\"object\"]` with `properties` for the shared shape, and a `[[tasks.rules]]` check for the branch rule",
    ),
    (
        "anyOf",
        "write `type` with every shape it allows, and a `[[tasks.rules]]` check for the branch rule",
    ),
    ("allOf", "write every keyword once, in one schema"),
    (
        "not",
        "write the `type` and the constraints the value must meet",
    ),
    ("if", "write a `[[tasks.rules]]` check for the condition"),
    ("then", "write a `[[tasks.rules]]` check for the condition"),
    ("else", "write a `[[tasks.rules]]` check for the condition"),
    (
        "patternProperties",
        "write `properties` with a `propertyNames` pattern",
    ),
    ("dependentSchemas", "write `dependentRequired`"),
    ("unevaluatedProperties", "write `additionalProperties`"),
    ("unevaluatedItems", "write `items`"),
    ("prefixItems", "write `items` for one entry type"),
    (
        "contains",
        "write `items` with the constraint every entry meets",
    ),
    (
        "contentSchema",
        "write `type` and the constraints the value must meet",
    ),
    (
        "$ref",
        "write `type` and `properties` until `carry-a-ref-in-a-field-type` lands",
    ),
    ("$defs", INLINE_SHAPE),
    ("$id", INLINE_SHAPE),
    ("$anchor", INLINE_SHAPE),
    ("$dynamicRef", INLINE_SHAPE),
    ("additionalItems", "write `items`"),
    ("dependencies", "write `dependentRequired`"),
    (
        "minContains",
        "write `items` with the constraint every entry meets",
    ),
    ("contentEncoding", "write `pattern`"),
    ("readOnly", "drop it; Mindtape reads no such annotation"),
    ("writeOnly", "drop it; Mindtape reads no such annotation"),
];

/// Every file `schema` reaches through `$ref`, read once and parsed, keyed by
/// the path it resolved to. `base` is the directory a `$ref` resolves against.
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
/// schema. `seen` ends a cycle of two files that reference each other.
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
        collect(&value, base, files, seen)?;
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
    for keyword in ["properties", "$defs"] {
        out.extend(
            map.get(keyword)
                .and_then(Value::as_object)
                .into_iter()
                .flat_map(Map::values),
        );
    }
    for keyword in ["additionalProperties", "items", "propertyNames"] {
        out.extend(map.get(keyword));
    }
    out
}

/// The file `reference` names, or `None` for a pointer into the schema itself.
fn external(base: &Path, reference: &str) -> Option<PathBuf> {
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
fn read(path: &Path) -> Result<Value, Problem> {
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

/// The refusal of `keyword`, led by `key`. A keyword in [`REFUSED`] draws its
/// own workaround, and a misspelling draws the nearest name in [`ALLOWED`]. The
/// enumeration rides along as the next step. A one-line message that has a
/// nearest name to offer puts it in the enumeration's place.
pub(crate) fn refusal(keyword: &str, key: &str) -> Problem {
    match REFUSED.iter().find(|(name, _)| *name == keyword) {
        Some((_, instead)) => Problem::new(format!(
            "{key}: `{keyword}` is not in the subset; {instead}"
        )),
        None => Problem::new(format!("{key}: unknown keyword: `{keyword}`"))
            .with(Unknown::among(keyword, ALLOWED))
            .hint("use one of the subset's keywords"),
    }
}

#[cfg(test)]
#[path = "schema_subset_tests.rs"]
mod tests;
