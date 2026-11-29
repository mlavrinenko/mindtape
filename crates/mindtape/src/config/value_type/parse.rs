//! [`Shape::from_schema`]: a JSON Schema value read as a [`Shape`], and
//! [`Shape::to_schema`], the same shape written back.
//!
//! A bare `type` value is expanded first, so `"number"` and
//! `["string", "null"]` take the same path as the table that spells them. The
//! walk then refuses every keyword the eight reads cannot answer, naming the
//! JSON pointer and the keyword.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value};

use super::{Atom, Atoms, Constraints, Record, Shape};
use crate::problem::Problem;

/// The keywords a shape carries as a constraint or an annotation, which the
/// eight reads never look at.
const CARRIED: [&str; 22] = [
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
    "description",
    "title",
    "default",
    "examples",
    "deprecated",
    "$schema",
    "$comment",
];

/// The keywords that decide the shape itself.
const STRUCTURAL: [&str; 8] = [
    "type",
    "format",
    "properties",
    "required",
    "additionalProperties",
    "items",
    "enum",
    "const",
];

/// Every name a `type` may hold, the two Mindtape formats included.
const TYPE_NAMES: [&str; 9] = [
    "null", "boolean", "integer", "number", "string", "array", "object", "path", "date",
];

/// The names a `type` array may hold: JSON Schema's own scalar names. `path`
/// and `date` are a bare-string shorthand, not type names.
const SCALAR_NAMES: [&str; 4] = ["boolean", "integer", "number", "string"];

impl Shape {
    /// Read `schema` as a shape.
    ///
    /// # Errors
    /// A keyword outside the subset, a `type` the enum has no atom for, a
    /// `format` other than `path` or `date`, or a shape written where a
    /// keyword takes none. The problem names the JSON pointer it is about, so
    /// a caller prepends the config key or the file it read.
    pub fn from_schema(schema: &Value) -> Result<Self, Problem> {
        walk(&normalize(schema, "#")?, "#")
    }

    /// The shape as the JSON Schema it was read from, the form a config writes
    /// back.
    #[must_use]
    pub fn to_schema(&self) -> Value {
        let mut out = Map::new();
        match self {
            Self::Atom(atoms, constraints) => {
                out.insert("type".to_owned(), atoms.type_schema());
                if let Some(format) = atoms.format() {
                    out.insert("format".to_owned(), Value::String(format.to_owned()));
                }
                constraints.write_map(&mut out);
            }
            Self::List(items, constraints) => {
                out.insert("type".to_owned(), Value::String("array".to_owned()));
                out.insert("items".to_owned(), items.to_schema());
                constraints.write_map(&mut out);
            }
            Self::Record(record, constraints) => {
                out.insert("type".to_owned(), Value::String("object".to_owned()));
                record.write_map(&mut out);
                constraints.write_map(&mut out);
            }
        }
        Value::Object(out)
    }
}

/// `schema` with every bare `type` value expanded, at `at`.
fn normalize(schema: &Value, at: &str) -> Result<Value, Problem> {
    match schema {
        Value::String(_) | Value::Array(_) => Ok(type_shorthand(schema)),
        Value::Object(entries) => normalize_object(entries, at),
        Value::Bool(_) => Err(Problem::new(format!(
            "{at}: a boolean is not a schema; write `type` and `properties` instead"
        ))),
        Value::Null | Value::Number(_) => Err(Problem::new(format!(
            "{at}: a schema is a type name or a table"
        ))),
    }
}

/// The schema a bare `type` value stands for: `"number"` and
/// `["string", "null"]` are the `type` keyword's own value, written without the
/// table around it.
fn type_shorthand(value: &Value) -> Value {
    let mut out = Map::new();
    out.insert("type".to_owned(), value.clone());
    Value::Object(out)
}

/// `entries` with every nested shape normalized.
fn normalize_object(entries: &Map<String, Value>, at: &str) -> Result<Value, Problem> {
    let mut out = entries.clone();
    if let Some(items) = entries.get("items") {
        out.insert("items".to_owned(), normalize(items, &pointer(at, "items"))?);
    }
    if let Some(additional) = entries.get("additionalProperties")
        && !matches!(additional, Value::Bool(false))
    {
        out.insert(
            "additionalProperties".to_owned(),
            normalize(additional, &pointer(at, "additionalProperties"))?,
        );
    }
    if let Some(Value::Object(properties)) = entries.get("properties") {
        let mut normalized = Map::new();
        for (name, value) in properties {
            let child = pointer(at, &format!("properties/{name}"));
            normalized.insert(name.clone(), normalize(value, &child)?);
        }
        out.insert("properties".to_owned(), Value::Object(normalized));
    }
    Ok(Value::Object(out))
}

/// `schema`, already normalized, read as a shape.
fn walk(schema: &Value, at: &str) -> Result<Shape, Problem> {
    let Value::Object(entries) = schema else {
        return Err(Problem::new(format!("{at}: a schema is a table")));
    };
    refuse_unknown(entries, at)?;
    let mut constraints = Constraints::default();
    carry(entries, &mut constraints, at)?;
    let Some(ty) = entries.get("type") else {
        return Err(Problem::new(format!(
            "{at}: `type` is missing; write `type = \"string\"` or another shape"
        )));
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
        ["array"] if !nullable => list(entries, constraints, at),
        ["object"] if !nullable => record(entries, constraints, at),
        names if names.iter().all(|name| is_scalar_name(name)) => {
            atom(names, nullable, entries, constraints, at)
        }
        _ => Err(union_of_shapes(at)),
    }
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
    for name in &names {
        if !TYPE_NAMES.contains(name) {
            return Err(unknown_type(name, at));
        }
    }
    if ty.is_array()
        && let Some(name) = names.iter().find(|name| matches!(**name, "path" | "date"))
    {
        return Err(shorthand_only(name, at));
    }
    Ok(names)
}

/// Whether `name` is a scalar atom: a JSON Schema scalar name, or one of the
/// two Mindtape formats a bare string may spell.
fn is_scalar_name(name: &str) -> bool {
    SCALAR_NAMES.contains(&name) || matches!(name, "path" | "date")
}

/// The refusal of a `type` that is neither a name nor an array of names.
fn names_refusal(at: &str, keyword: &str) -> Problem {
    Problem::new(format!("{at}/{keyword}: `{keyword}` is an array of names"))
}

/// The refusal of a `type` Mindtape has no atom for.
fn unknown_type(name: &str, at: &str) -> Problem {
    let fix = match name {
        "bool" => "; write `boolean`",
        "int" => "; write `integer`",
        _ => "; use null, boolean, integer, number, string, array or object",
    };
    let quoted = crate::config::quote(name);
    Problem::new(format!("{at}/type: unknown type: {quoted}{fix}"))
}

/// The refusal of `path` or `date` written as a `type` name, which is a
/// bare-string shorthand only.
fn shorthand_only(name: &str, at: &str) -> Problem {
    Problem::new(format!(
        "{at}/type: `{name}` is a shorthand; write `type = \"string\"` and `format = \"{name}\"`"
    ))
}

/// The refusal of a `type` array that names nothing.
fn no_type(at: &str) -> Problem {
    Problem::new(format!(
        "{at}/type: `type` names no shape; write `type = \"string\"` or another shape"
    ))
}

/// The refusal of a `type` that is `null` alone.
fn only_null(at: &str) -> Problem {
    Problem::new(format!(
        "{at}/type: `null` alone is no shape; write `type = [\"string\", \"null\"]` for a nullable string"
    ))
}

/// The refusal of a union of shapes, which no shape expresses.
fn union_of_shapes(at: &str) -> Problem {
    Problem::new(format!(
        "{at}/type: a union of shapes is not in the subset; write one type, and `enum` for the values it takes"
    ))
}

/// A scalar of the atoms `names` allow, and `null` when `nullable`.
fn atom(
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
        ("string", Some(other)) => Err(unknown_format(other, at)),
        (_, Some(_)) => Err(Problem::new(format!(
            "{at}/format: `format` applies to a string, not `{name}`"
        ))),
        (other, None) => Err(unknown_type(other, at)),
    }
}

/// The refusal of a `format` Mindtape has no atom for.
fn unknown_format(format: &str, at: &str) -> Problem {
    Problem::new(format!(
        "{at}/format: unknown format: {}; use path or date",
        crate::config::quote(format)
    ))
}

/// A list of the shape `items` names.
fn list(
    entries: &Map<String, Value>,
    constraints: Constraints,
    at: &str,
) -> Result<Shape, Problem> {
    let Some(items) = entries.get("items") else {
        return Err(Problem::new(format!(
            "{at}: an array needs `items`; write `items = \"string\"`"
        )));
    };
    let items = walk(items, &pointer(at, "items"))?;
    Ok(Shape::List(Box::new(items), constraints))
}

/// A record of the fields `properties` names.
fn record(
    entries: &Map<String, Value>,
    constraints: Constraints,
    at: &str,
) -> Result<Shape, Problem> {
    let properties = properties(entries, at)?;
    let required = required(entries, at)?;
    let additional = additional(entries, at)?;
    Ok(Shape::Record(
        Record::with(properties, required, additional),
        constraints,
    ))
}

/// The shapes `properties` names, by field name.
fn properties(entries: &Map<String, Value>, at: &str) -> Result<BTreeMap<String, Shape>, Problem> {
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
            Ok((name.clone(), walk(schema, &child)?))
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

/// The shape an undeclared name takes, or `None` for a closed record.
fn additional(entries: &Map<String, Value>, at: &str) -> Result<Option<Shape>, Problem> {
    match entries.get("additionalProperties") {
        None | Some(Value::Bool(false)) => Ok(None),
        Some(Value::Bool(true)) => Err(Problem::new(format!(
            "{at}/additionalProperties: an open record takes a shape; write `additionalProperties = \"string\"`"
        ))),
        Some(schema) => Ok(Some(walk(schema, &pointer(at, "additionalProperties"))?)),
    }
}

/// Refuse every keyword outside the subset, naming the pointer and the keyword.
fn refuse_unknown(entries: &Map<String, Value>, at: &str) -> Result<(), Problem> {
    for keyword in entries.keys() {
        if !STRUCTURAL.contains(&keyword.as_str()) && !CARRIED.contains(&keyword.as_str()) {
            return Err(Problem::new(format!(
                "{at}/{keyword}: `{keyword}` is not in the subset; a value takes one shape, so write `type` and `properties` instead"
            )));
        }
    }
    Ok(())
}

/// Every constraint and annotation `entries` writes, into `constraints`.
fn carry(
    entries: &Map<String, Value>,
    constraints: &mut Constraints,
    at: &str,
) -> Result<(), Problem> {
    for keyword in CARRIED {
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
                "{at}/const: `const` and `enum` cannot both be written"
            )));
        }
        carry_one(constraints, "enum", &Value::Array(vec![value.clone()]), at)?;
    }
    Ok(())
}

/// One keyword into `constraints`, refusing a `null` a config cannot spell.
fn carry_one(
    constraints: &mut Constraints,
    keyword: &str,
    value: &Value,
    at: &str,
) -> Result<(), Problem> {
    if contains_null(value) {
        return Err(Problem::new(format!(
            "{}/{}: `null` has no spelling in a config",
            pointer(at, keyword),
            keyword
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
fn pointer(at: &str, segment: &str) -> String {
    format!("{at}/{segment}")
}
