//! The JSON Schema keyword subset a field's `type` or a collector's `returns`
//! may spell.
//!
//! `mt` reads a schema, not only validates against it. Every keyword outside the
//! subset gets a refusal that names it. A denylist cannot be total, because
//! `$dynamicRef` and `$id` would walk in.
//!
//! The structural keywords are the ones the reads answer. The constraints go to
//! the validator unread, and the annotations stay as written. `$ref` is
//! structural, so [`check`] recurses into the file it names, and [`load_refs`]
//! reads each such file once for both the walk and the validator.

// The side table that calls this lands in a later task, so the binary build has
// no caller yet. The tests are the one build that does.
#![cfg_attr(not(test), allow(dead_code))]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

use serde_json::{Map, Value};

use crate::problem::Problem;
use crate::suggest::Unknown;

/// Every keyword a schema may spell: the structural ones `mt` reads, the
/// constraints it hands to the validator, and the annotations it carries.
pub(crate) const ALLOWED: [&str; 32] = [
    // Structural.
    "type",
    "format",
    "properties",
    "required",
    "additionalProperties",
    "items",
    "enum",
    "const",
    "$ref",
    "$defs",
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

/// The keywords a schema may not spell, each with what to write instead. A
/// keyword in neither this table nor [`ALLOWED`] is a misspelling, and
/// [`refusal`] offers the nearest allowed name.
const REFUSED: [(&str, &str); 23] = [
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
        "$id",
        "write `$ref` with a path relative to the config file",
    ),
    ("$anchor", "write `$ref` with a JSON pointer into `$defs`"),
    (
        "$dynamicRef",
        "write `$ref` with a JSON pointer into `$defs`",
    ),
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

/// Every problem with `schema`, the schema a `type` or `returns` spells at
/// `key`. `base` is the directory a `$ref` resolves against.
#[must_use]
pub(crate) fn check(schema: &Value, key: &str, base: &Path) -> Vec<Problem> {
    let mut problems = Vec::new();
    let files = match load_refs(schema, base) {
        Ok(files) => files,
        Err(problem) => {
            problems.push(problem);
            BTreeMap::new()
        }
    };
    let mut walk = Walk {
        base,
        files: &files,
        seen: BTreeSet::new(),
        problems,
    };
    walk.node(schema, &Place::key(key));
    walk.problems
}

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

/// The child schemas of `map`: the ones a keyword in the subset nests. Every
/// other keyword holds a value. The walk never reads an `enum` entry as a
/// schema.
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

/// The refusal of `keyword`, led by `key`.
fn refusal(keyword: &str, key: &str) -> Problem {
    match REFUSED.iter().find(|(name, _)| *name == keyword) {
        Some((_, instead)) => Problem::new(format!(
            "{key}: `{keyword}` is not in the subset; {instead}"
        )),
        None => Problem::new(format!(
            "{key}: unknown keyword: `{keyword}`; use one of the subset's keywords"
        ))
        .with(Unknown::among(keyword, ALLOWED)),
    }
}

/// The keyword walk over one schema and every file it reaches.
struct Walk<'a> {
    /// The directory a `$ref` resolves against.
    base: &'a Path,
    /// Every file a `$ref` reached, read once.
    files: &'a BTreeMap<PathBuf, Value>,
    /// The files already walked. A repeat visit ends the cycle.
    seen: BTreeSet<PathBuf>,
    /// The problems found so far.
    problems: Vec<Problem>,
}

impl Walk<'_> {
    /// Every keyword of `node`, and every nested schema it holds.
    fn node(&mut self, node: &Value, place: &Place) {
        let Some(map) = node.as_object() else {
            return;
        };
        for (keyword, value) in map {
            if !ALLOWED.contains(&keyword.as_str()) {
                self.problems
                    .push(refusal(keyword, &place.refusal(keyword)));
                continue;
            }
            match keyword.as_str() {
                "properties" | "$defs" => self.named(value, place, keyword),
                "additionalProperties" | "items" | "propertyNames" => {
                    self.node(value, &place.child(keyword));
                }
                "$ref" => self.reference(value),
                _ => {}
            }
        }
    }

    /// Every entry of a `properties` or `$defs` table.
    fn named(&mut self, value: &Value, place: &Place, keyword: &str) {
        let Some(entries) = value.as_object() else {
            return;
        };
        for (name, sub) in entries {
            self.node(sub, &place.child(keyword).child(name));
        }
    }

    /// The file a `$ref` names, walked once.
    fn reference(&mut self, value: &Value) {
        let Some(reference) = value.as_str() else {
            return;
        };
        let Some(path) = external(self.base, reference) else {
            return;
        };
        if !self.seen.insert(path.clone()) {
            return;
        }
        let Some(file) = self.files.get(&path) else {
            return;
        };
        let named = reference.split('#').next().unwrap_or(reference);
        self.node(file, &Place::file(named));
    }
}

/// Where a keyword sits: the dotted config key of an inline schema, or the file
/// and JSON pointer of a schema read from disk.
struct Place {
    /// The key so far: `tasks.fields.x.type` inline, `schemas/x.json#` in a
    /// file.
    text: String,
    /// Whether `text` ends in `#`. A child then appends a JSON pointer segment
    /// rather than a dotted one.
    pointer: bool,
}

impl Place {
    /// The root of an inline schema, at the dotted config key `key`.
    fn key(key: &str) -> Self {
        Self {
            text: key.to_owned(),
            pointer: false,
        }
    }

    /// The root of the schema `path` holds.
    fn file(path: &str) -> Self {
        Self {
            text: format!("{path}#"),
            pointer: true,
        }
    }

    /// The place of `segment` inside this one.
    fn child(&self, segment: &str) -> Self {
        let text = if self.pointer {
            format!("{}/{}", self.text, escape(segment))
        } else {
            format!("{}.{segment}", self.text)
        };
        Self {
            text,
            pointer: self.pointer,
        }
    }

    /// The key a refusal of `keyword` leads with: the keyword's own dotted key
    /// inline, or the pointer of the nested schema in a file.
    fn refusal(&self, keyword: &str) -> String {
        if self.pointer {
            self.text.clone()
        } else {
            format!("{}.{keyword}", self.text)
        }
    }
}

/// `segment` as a JSON pointer segment: `~` and `/` escaped.
fn escape(segment: &str) -> String {
    segment.replace('~', "~0").replace('/', "~1")
}

#[cfg(test)]
#[path = "schema_subset_tests.rs"]
mod tests;
