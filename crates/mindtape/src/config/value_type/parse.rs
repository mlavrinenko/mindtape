//! [`Shape::from_schema`]: a JSON Schema value read as a [`Shape`], and
//! [`Shape::to_schema`], the same shape written back.
//!
//! A bare `type` value expands first, so `"number"` and `["string", "null"]`
//! take the same path as the table that spells them. The walk then refuses
//! every keyword the eight reads cannot answer, naming the JSON pointer and the
//! keyword.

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

/// The keywords that set the shape itself.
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

impl Shape {
    /// Read `schema` as a shape.
    ///
    /// # Errors
    /// A keyword outside the subset, a `type` the enum has no atom for, a
    /// `format` other than `path` or `date`, or a shape written where a
    /// keyword takes none. The problem carries the JSON pointer it is about.
    /// A caller prepends the config key or the file it read.
    pub fn from_schema(schema: &Value) -> Result<Self, Problem> {
        walk(&normalize(schema, "#")?, "#")
    }

    /// The shape as the JSON Schema it came from, the form a config writes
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

/// `schema` as the table it spells, at `at`. A bare `type` value expands to the
/// table around it, so `"number"` and `["string", "null"]` take the same path as
/// the table that spells them.
fn normalize(schema: &Value, at: &str) -> Result<Map<String, Value>, Problem> {
    match schema {
        Value::String(_) | Value::Array(_) => Ok(type_shorthand(schema)),
        Value::Object(entries) => Ok(entries.clone()),
        Value::Bool(_) => Err(Problem::new(format!("{at}: a boolean is not a schema"))
            .hint("write `type` and `properties` instead")),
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
fn walk(entries: &Map<String, Value>, at: &str) -> Result<Shape, Problem> {
    refuse_unknown(entries, at)?;
    let mut constraints = Constraints::default();
    carry(entries, &mut constraints, at)?;
    let Some(ty) = entries.get("type") else {
        return Err(Problem::new(format!("{at}: `type` is missing"))
            .hint("write `type = \"string\"` or another shape"));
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
            refuse_inapplicable(entries, "an array", &["type", "items", "enum", "const"], at)?;
            list(entries, constraints, at)
        }
        ["object"] if !nullable => {
            refuse_inapplicable(
                entries,
                "an object",
                &[
                    "type",
                    "properties",
                    "required",
                    "additionalProperties",
                    "enum",
                    "const",
                ],
                at,
            )?;
            record(entries, constraints, at)
        }
        names => {
            refuse_inapplicable(
                entries,
                "a scalar",
                &["type", "format", "enum", "const"],
                at,
            )?;
            atom(names, nullable, entries, constraints, at)
        }
    }
}

/// Refuse a structural keyword that does not apply to a shape of `kind`, which
/// `allowed` lists the keywords of. Without this, `properties` on an array
/// would vanish from `describe` and `to_schema` without a word.
fn refuse_inapplicable(
    entries: &Map<String, Value>,
    kind: &str,
    allowed: &[&str],
    at: &str,
) -> Result<(), Problem> {
    for keyword in STRUCTURAL {
        if entries.contains_key(keyword) && !allowed.contains(&keyword) {
            return Err(Problem::new(format!(
                "{at}/{keyword}: `{keyword}` does not apply to {kind}"
            )));
        }
    }
    Ok(())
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

/// The refusal of a `type` that is neither a name nor an array of names.
fn names_refusal(at: &str, keyword: &str) -> Problem {
    Problem::new(format!("{at}/{keyword}: `{keyword}` is an array of names"))
}

/// The refusal of a `type` `Mindtape` has no atom for.
fn unknown_type(name: &str, at: &str) -> Problem {
    let hint = match name {
        "bool" => "write `boolean`",
        "int" => "write `integer`",
        _ => "use one of null, boolean, integer, number, string, array or object",
    };
    Problem::new(format!(
        "{at}/type: {} is not a type",
        crate::config::quote(name)
    ))
    .hint(hint)
}

/// The refusal of `path` or `date` written as a `type` name, which is a
/// bare-string shorthand only.
fn shorthand_only(name: &str, at: &str) -> Problem {
    Problem::new(format!("{at}/type: `{name}` is a shorthand")).hint(format!(
        "write `type = \"string\"` and `format = \"{name}\"`"
    ))
}

/// The refusal of a `type` array that spells no name.
fn no_type(at: &str) -> Problem {
    Problem::new(format!("{at}/type: `type` names no shape"))
        .hint("write `type = \"string\"` or another shape")
}

/// The refusal of a `type` that is `null` alone.
fn only_null(at: &str) -> Problem {
    Problem::new(format!("{at}/type: `null` alone is no shape"))
        .hint("write `type = [\"string\", \"null\"]` for a nullable string")
}

/// The refusal of a union of shapes, which no shape expresses.
fn union_of_shapes(at: &str) -> Problem {
    Problem::new(format!("{at}/type: a union of shapes is not in the subset"))
        .hint("write one type, and `enum` for the values it takes")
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
        ("array" | "object", _) => Err(union_of_shapes(at)),
        (_, Some(_)) => Err(Problem::new(format!(
            "{at}/format: `format` applies to a string, not `{name}`"
        ))),
        (other, None) => Err(unknown_type(other, at)),
    }
}

/// The refusal of a `format` `Mindtape` has no atom for.
fn unknown_format(format: &str, at: &str) -> Problem {
    Problem::new(format!(
        "{at}/format: {} is not a format",
        crate::config::quote(format)
    ))
    .hint("use `path` or `date`")
}

/// A list of the shape `items` names.
fn list(
    entries: &Map<String, Value>,
    constraints: Constraints,
    at: &str,
) -> Result<Shape, Problem> {
    let Some(items) = entries.get("items") else {
        return Err(Problem::new(format!("{at}: an array needs `items`"))
            .hint("write `items = \"string\"`"));
    };
    let child = pointer(at, "items");
    let items = walk(&normalize(items, &child)?, &child)?;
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
            Ok((name.clone(), walk(&normalize(schema, &child)?, &child)?))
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
            "{at}/additionalProperties: an open record takes a shape"
        ))
        .hint("write `additionalProperties = \"string\"`")),
        Some(schema) => {
            let child = pointer(at, "additionalProperties");
            Ok(Some(walk(&normalize(schema, &child)?, &child)?))
        }
    }
}

/// Refuse every keyword outside the subset, naming the pointer and the keyword.
fn refuse_unknown(entries: &Map<String, Value>, at: &str) -> Result<(), Problem> {
    for keyword in entries.keys() {
        if !STRUCTURAL.contains(&keyword.as_str()) && !CARRIED.contains(&keyword.as_str()) {
            return Err(
                Problem::new(format!("{at}/{keyword}: `{keyword}` is not in the subset"))
                    .hint("a value takes one shape, so write `type` and `properties` instead"),
            );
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
            "{at}/{keyword}: `null` has no spelling in a config"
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
