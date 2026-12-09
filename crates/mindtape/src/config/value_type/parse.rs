//! [`Shape::from_schema`]: a JSON Schema value read as a [`Shape`], and
//! [`Shape::to_schema`], the same shape written back.
//!
//! A bare `type` value expands first, so `"number"` and `["string", "null"]`
//! take the same path as the table that spells them. The walk then refuses
//! every keyword outside the subset, naming the JSON pointer and the keyword.
//!
//! A `$ref` reads the file it names, against the directory the caller passes,
//! and walks that file's schema the same way. The chain ends at a shape with no
//! reference, and a file that reaches itself fails the load rather than looping.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use super::refusals::{
    names_refusal, no_type, only_null, refuse_inapplicable, refuse_schema, refuse_unknown,
    shorthand_only, union_of_shapes, unknown_format, unknown_type,
};
use super::{Additional, Atom, Atoms, Constraints, Record, Shape, union};
use crate::config::dict_ref;
use crate::config::schema_subset::ALLOWED;
use crate::problem::Problem;

/// The keywords a shape of each kind reads. Every other keyword in [`ALLOWED`]
/// rides along as a constraint or an annotation.
const ARRAY_READS: [&str; 4] = ["type", "items", "enum", "const"];
const OBJECT_READS: [&str; 6] = [
    "type",
    "properties",
    "required",
    "additionalProperties",
    "enum",
    "const",
];
pub(super) const SCALAR_READS: [&str; 4] = ["type", "format", "enum", "const"];
/// The keyword a reference reads, which no other shape spells.
const REF_READS: [&str; 1] = ["$ref"];

/// Whether `keyword` sets the shape itself, rather than riding along as a
/// constraint or an annotation.
pub(super) fn structural(keyword: &str) -> bool {
    ARRAY_READS.contains(&keyword)
        || OBJECT_READS.contains(&keyword)
        || SCALAR_READS.contains(&keyword)
        || union::UNION_READS.contains(&keyword)
        || REF_READS.contains(&keyword)
}

impl Shape {
    /// Read `schema` as a shape. A `$ref` resolves against the current
    /// directory, and a caller that knows the file the schema came from passes
    /// its directory to [`Shape::from_schema_at`].
    ///
    /// # Errors
    /// A keyword outside the subset, a `type` the enum has no atom for, a
    /// `format` other than `path` or `date`, or a shape written where a
    /// keyword takes none. The problem carries the JSON pointer it is about.
    /// A caller prepends the config key or the file it read.
    pub fn from_schema(schema: &Value) -> Result<Self, Problem> {
        Self::from_schema_at(schema, Path::new(""))
    }

    /// Read `schema` as a shape, resolving every `$ref` against `base`, the
    /// directory of the file that declared it.
    ///
    /// # Errors
    /// As [`Shape::from_schema`], and a `$ref` file that is missing, that
    /// doesn't hold JSON, or that reaches itself.
    pub fn from_schema_at(schema: &Value, base: &Path) -> Result<Self, Problem> {
        let mut seen = BTreeSet::new();
        walk(&normalize(schema, "#")?, "#", base, &mut seen)
    }

    /// The shape as the JSON Schema a config writes back: a dictionary
    /// reference keeps its `enum`, and the expanded list follows as `values`.
    #[must_use]
    pub fn to_schema(&self) -> Value {
        self.build_schema(true)
    }

    /// The shape as the validator reads it: `enum` holds the list the loader
    /// expanded from any dictionary reference.
    pub(crate) fn to_validation_schema(&self) -> Value {
        self.build_schema(false)
    }

    /// The shape as a JSON Schema, with `enum` as the validator reads it or as
    /// the resolved view prints it.
    pub(super) fn build_schema(&self, config: bool) -> Value {
        let mut out = Map::new();
        match self {
            Self::Atom(atoms, constraints) => {
                out.insert("type".to_owned(), atoms.type_schema());
                if let Some(format) = format_keyword(atoms, config) {
                    out.insert("format".to_owned(), Value::String(format.to_owned()));
                }
                write_constraints(constraints, &mut out, config);
            }
            Self::List(items, constraints) => {
                out.insert("type".to_owned(), Value::String("array".to_owned()));
                out.insert("items".to_owned(), items.build_schema(config));
                write_constraints(constraints, &mut out, config);
            }
            Self::Record(record, constraints) => {
                out.insert("type".to_owned(), Value::String("object".to_owned()));
                record.write_map(&mut out, config);
                write_constraints(constraints, &mut out, config);
            }
            Self::Ref(_, reference) => {
                out.insert("$ref".to_owned(), Value::String(reference.clone()));
            }
            Self::Union(branches, kind, constraints) => {
                let branches: Vec<Value> = branches
                    .iter()
                    .map(|branch| branch.build_schema(config))
                    .collect();
                out.insert(kind.keyword().to_owned(), Value::Array(branches));
                write_constraints(constraints, &mut out, config);
            }
        }
        Value::Object(out)
    }
}

/// Write `constraints` into `out`, as the validator reads them or as the
/// resolved view prints them.
fn write_constraints(constraints: &Constraints, out: &mut Map<String, Value>, config: bool) {
    if config {
        constraints.write_config_map(out);
    } else {
        constraints.write_map(out);
    }
}

/// `schema` as the table it spells, at `at`. A bare `type` value expands to the
/// table around it, so `"number"` and `["string", "null"]` take the same path as
/// the table that spells them.
pub(super) fn normalize(schema: &Value, at: &str) -> Result<Map<String, Value>, Problem> {
    match schema {
        Value::String(_) | Value::Array(_) => Ok(type_shorthand(schema)),
        Value::Object(entries) => Ok(entries.clone()),
        Value::Bool(_) => Err(Problem::new(format!(
            "{at}: a boolean schema is not supported yet"
        ))),
        Value::Null | Value::Number(_) => Err(Problem::new(format!(
            "{at}: a schema is a type name or a table"
        ))),
    }
}

/// The table a bare `type` value stands for: `"number"` and `["string", "null"]`
/// are the `type` keyword's own value, written without the table around it.
fn type_shorthand(value: &Value) -> Map<String, Value> {
    Map::from_iter([("type".to_owned(), value.clone())])
}

/// `entries`, already normalized, read as a shape.
pub(super) fn walk(
    entries: &Map<String, Value>,
    at: &str,
    base: &Path,
    seen: &mut BTreeSet<PathBuf>,
) -> Result<Shape, Problem> {
    if let Some(reference) = entries.get("$ref") {
        return super::reference::shape(entries, reference, at, base, seen);
    }
    refuse_unknown(entries, at)?;
    refuse_schema(entries, at)?;
    if let Some(kind) = union::kind(entries, at)? {
        return union::read(entries, kind, at, base, seen);
    }
    let mut constraints = Constraints::default();
    carry(entries, &mut constraints, at)?;
    let Some(ty) = entries.get("type") else {
        return union::implied(entries, constraints, at);
    };
    let names = type_names(ty, at)?;
    if names.is_empty() {
        return Err(no_type(at));
    }
    let nullable = names.contains(&"null");
    let rest: Vec<&str> = names
        .iter()
        .copied()
        .filter(|name| *name != "null")
        .collect();
    match rest.as_slice() {
        [] => Err(only_null(at)),
        ["array"] if !nullable => {
            refuse_inapplicable(entries, "an array", &ARRAY_READS, at)?;
            list(entries, constraints, at, base, seen)
        }
        ["object"] if !nullable => {
            refuse_inapplicable(entries, "an object", &OBJECT_READS, at)?;
            record(entries, constraints, at, base, seen)
        }
        names => {
            refuse_inapplicable(entries, "a scalar", &SCALAR_READS, at)?;
            atom(names, nullable, entries, constraints, at)
        }
    }
}

/// The `format` keyword the schema writes, or `None` when it writes none.
///
/// The validation view leaves `date-time` out. The validator asserts that
/// format as RFC 3339, which requires an offset, and `mt`'s timestamp is local
/// time with none. [`Atom::DateTime`] reads the one spelling itself, so the
/// keyword would only refuse a value `mt` accepts.
fn format_keyword(atoms: &Atoms, config: bool) -> Option<&'static str> {
    let format = atoms.format()?;
    (config || format != "date-time").then_some(format)
}

/// The names `ty` holds, each one a name a `type` may spell.
fn type_names<'a>(ty: &'a Value, at: &str) -> Result<Vec<&'a str>, Problem> {
    let names: Vec<&str> = match ty {
        Value::String(name) => vec![name.as_str()],
        Value::Array(items) => items
            .iter()
            .map(|item| item.as_str().ok_or_else(|| names_refusal(at, "type")))
            .collect::<Result<_, _>>()?,
        _ => return Err(names_refusal(at, "type")),
    };
    if ty.is_array()
        && let Some(name) = names.iter().find(|name| matches!(**name, "path" | "date"))
    {
        return Err(shorthand_only(name, at));
    }
    Ok(names)
}

/// A scalar of the atoms `names` allow, and `null` when `nullable`.
pub(super) fn atom(
    names: &[&str],
    nullable: bool,
    entries: &Map<String, Value>,
    constraints: Constraints,
    at: &str,
) -> Result<Shape, Problem> {
    let format = entries.get("format").and_then(Value::as_str);
    let mut kinds = Vec::with_capacity(names.len());
    for &name in names {
        kinds.push(atom_kind(name, format, at)?);
    }
    Ok(Shape::Atom(Atoms::new(kinds, nullable), constraints))
}

/// The atom one `type` name is, under `format`.
fn atom_kind(name: &str, format: Option<&str>, at: &str) -> Result<Atom, Problem> {
    match (name, format) {
        ("boolean", None) => Ok(Atom::Bool),
        ("integer", None) => Ok(Atom::Int),
        ("number", None) => Ok(Atom::Number),
        ("string", None) => Ok(Atom::String),
        ("string", Some("path")) | ("path", None) => Ok(Atom::Path),
        ("string", Some("date")) | ("date", None) => Ok(Atom::Date),
        ("string", Some("date-time")) => Ok(Atom::DateTime),
        ("string", Some(other)) => Err(unknown_format(other, at)),
        ("array" | "object", _) => Err(union_of_shapes(at)),
        (_, Some(_)) => Err(Problem::new(format!(
            "{at}/format: `format` on `{name}` is not supported yet"
        ))),
        (other, None) => Err(unknown_type(other, at)),
    }
}

/// A list of the shape `items` names.
fn list(
    entries: &Map<String, Value>,
    constraints: Constraints,
    at: &str,
    base: &Path,
    seen: &mut BTreeSet<PathBuf>,
) -> Result<Shape, Problem> {
    let Some(items) = entries.get("items") else {
        return Err(Problem::new(format!(
            "{at}: `array` without `items` is not supported yet"
        )));
    };
    let child = pointer(at, "items");
    let items = walk(&normalize(items, &child)?, &child, base, seen)?;
    Ok(Shape::List(Box::new(items), constraints))
}

/// A record of the fields `properties` names.
fn record(
    entries: &Map<String, Value>,
    constraints: Constraints,
    at: &str,
    base: &Path,
    seen: &mut BTreeSet<PathBuf>,
) -> Result<Shape, Problem> {
    let properties = properties(entries, at, base, seen)?;
    let required = required(entries, at)?;
    let additional = additional(entries, at, base, seen)?;
    Ok(Shape::Record(
        Record::with(properties, required, additional),
        constraints,
    ))
}

/// The shapes `properties` names, by field name.
fn properties(
    entries: &Map<String, Value>,
    at: &str,
    base: &Path,
    seen: &mut BTreeSet<PathBuf>,
) -> Result<BTreeMap<String, Shape>, Problem> {
    let Some(value) = entries.get("properties") else {
        return Ok(BTreeMap::new());
    };
    let Value::Object(properties) = value else {
        return Err(Problem::new(format!(
            "{at}/properties: `properties` is a table of shapes"
        )));
    };
    properties
        .iter()
        .map(|(name, schema)| {
            let child = pointer(at, &format!("properties/{name}"));
            Ok((
                name.clone(),
                walk(&normalize(schema, &child)?, &child, base, seen)?,
            ))
        })
        .collect()
}

/// The names `required` lists.
fn required(entries: &Map<String, Value>, at: &str) -> Result<BTreeSet<String>, Problem> {
    let Some(value) = entries.get("required") else {
        return Ok(BTreeSet::new());
    };
    let Value::Array(names) = value else {
        return Err(names_refusal(at, "required"));
    };
    names
        .iter()
        .map(|name| {
            name.as_str()
                .map(str::to_owned)
                .ok_or_else(|| names_refusal(at, "required"))
        })
        .collect()
}

/// The `additionalProperties` keyword the schema wrote, or `None` when it wrote
/// none and the project's `[tasks.schema] additional-properties` decides.
fn additional(
    entries: &Map<String, Value>,
    at: &str,
    base: &Path,
    seen: &mut BTreeSet<PathBuf>,
) -> Result<Option<Additional>, Problem> {
    match entries.get("additionalProperties") {
        None => Ok(None),
        Some(Value::Bool(false)) => Ok(Some(Additional::Closed)),
        Some(Value::Bool(true)) => Ok(Some(Additional::Open)),
        Some(schema) => {
            let child = pointer(at, "additionalProperties");
            let shape = walk(&normalize(schema, &child)?, &child, base, seen)?;
            Ok(Some(Additional::Shape(Box::new(shape))))
        }
    }
}

/// Every constraint and annotation `entries` writes, into `constraints`.
pub(super) fn carry(
    entries: &Map<String, Value>,
    constraints: &mut Constraints,
    at: &str,
) -> Result<(), Problem> {
    for keyword in ALLOWED {
        if structural(keyword) {
            continue;
        }
        if let Some(value) = entries.get(keyword) {
            carry_one(constraints, keyword, value, at)?;
        }
    }
    if let Some(value) = entries.get("enum") {
        carry_one(constraints, "enum", value, at)?;
    }
    if let Some(value) = entries.get("const") {
        if entries.contains_key("enum") {
            return Err(Problem::new(format!(
                "{at}/const: `const` beside `enum` is not supported yet"
            )));
        }
        carry_one(constraints, "enum", &Value::Array(vec![value.clone()]), at)?;
    }
    carry_values(entries, constraints, at)
}

/// Read the `values` the resolved view writes beside a dictionary reference.
/// Any other `values` would let an authored key override the `enum` beside it.
fn carry_values(
    entries: &Map<String, Value>,
    constraints: &mut Constraints,
    at: &str,
) -> Result<(), Problem> {
    let Some(value) = entries.get(super::constraints::RESOLVED_ENUM) else {
        return Ok(());
    };
    if !has_dict_ref(entries) {
        return Err(Problem::new(format!(
            "{at}/{}: `{}` is the expanded list `mt config show --resolved` prints",
            super::constraints::RESOLVED_ENUM,
            super::constraints::RESOLVED_ENUM
        ))
        .hint("write the values as `enum`, or reference a dictionary with `@dicts.<name>`"));
    }
    constraints.carry_resolved(value, entries.get("enum"), at)
}

/// Whether `entries` writes an `enum` holding a `@dicts.<name>` reference: the
/// only table where the resolved view writes `values`. Reading any other
/// `values` back would make an authored key override the `enum` beside it.
fn has_dict_ref(entries: &Map<String, Value>) -> bool {
    entries
        .get("enum")
        .and_then(Value::as_array)
        .is_some_and(|items| {
            items.iter().any(|item| {
                item.as_str()
                    .is_some_and(|text| text.starts_with(dict_ref::PREFIX))
            })
        })
}

/// One keyword into `constraints`, refusing a `null` the subset doesn't carry.
fn carry_one(
    constraints: &mut Constraints,
    keyword: &str,
    value: &Value,
    at: &str,
) -> Result<(), Problem> {
    if contains_null(value) {
        return Err(Problem::new(format!(
            "{at}/{keyword}: `null` is not supported yet"
        )));
    }
    constraints.insert(keyword, value.clone());
    Ok(())
}

/// Whether `value` holds a `null` anywhere.
fn contains_null(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::Array(items) => items.iter().any(contains_null),
        Value::Object(entries) => entries.values().any(contains_null),
        Value::Bool(_) | Value::Number(_) | Value::String(_) => false,
    }
}

/// The JSON pointer `at` extended by `segment`.
pub(super) fn pointer(at: &str, segment: &str) -> String {
    format!("{at}/{segment}")
}
