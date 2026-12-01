//! The union a field's `type` spells with `oneOf` or `anyOf`: the branches it
//! lists, the shape a schema with no `type` implies, and the unions the eight
//! reads cannot answer.
//!
//! A union holds at most one scalar branch and at most one record branch,
//! because `parse_text` and `entry_type` follow the scalar branch and `field`
//! follows the record branch. A second one fails the load, and the refusal
//! specifies the branch that does it.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use super::parse::{SCALAR_READS, atom, carry, normalize, pointer, walk};
use super::refusals::refuse_inapplicable;
use super::{Constraints, Shape, UnionKind};
use crate::problem::Problem;

/// The keywords a union reads. `enum` and `const` beside the union keyword
/// constrain the whole value, which the validator enforces.
pub(super) const UNION_READS: [&str; 4] = ["oneOf", "anyOf", "enum", "const"];

/// The union keyword `entries` writes, or `None` for a schema that writes
/// neither. Both keywords apply at once in the standard, which is a shape the
/// subset cannot express.
pub(super) fn kind(entries: &Map<String, Value>, at: &str) -> Result<Option<UnionKind>, Problem> {
    match (entries.contains_key("oneOf"), entries.contains_key("anyOf")) {
        (true, true) => Err(Problem::new(format!(
            "{at}: `oneOf` beside `anyOf` is not supported yet"
        ))),
        (true, false) => Ok(Some(UnionKind::OneOf)),
        (false, true) => Ok(Some(UnionKind::AnyOf)),
        (false, false) => Ok(None),
    }
}

/// A union of the shapes `kind`'s keyword lists.
pub(super) fn read(
    entries: &Map<String, Value>,
    kind: UnionKind,
    at: &str,
    base: &Path,
    seen: &mut BTreeSet<PathBuf>,
) -> Result<Shape, Problem> {
    let mut constraints = Constraints::default();
    carry(entries, &mut constraints, at)?;
    refuse_inapplicable(entries, "a union", &UNION_READS, at)?;
    let keyword = kind.keyword();
    let Some(Value::Array(items)) = entries.get(keyword) else {
        return Err(Problem::new(format!(
            "{at}/{keyword}: `{keyword}` is an array of shapes"
        )));
    };
    let mut branches = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let child = pointer(at, &format!("{keyword}/{index}"));
        branches.push(walk(&normalize(item, &child)?, &child, base, seen)?);
    }
    refuse_ambiguous(&branches, at, keyword)?;
    Ok(Shape::Union(branches, kind, constraints))
}

/// Refuse a union whose branches give a read more than one branch to follow: a
/// second scalar branch defeats `parse_text` and `entry_type`, and a second
/// record branch defeats `field`. The refusal specifies the branch that does it.
fn refuse_ambiguous(branches: &[Shape], at: &str, keyword: &str) -> Result<(), Problem> {
    let mut scalar = false;
    let mut record = false;
    for (index, branch) in branches.iter().enumerate() {
        if matches!(branch.resolved(), Shape::Union(..)) {
            return Err(nested_union(at, keyword, index));
        }
        let (seen, kind) = if branch.is_scalar() {
            (&mut scalar, "scalar")
        } else if matches!(branch.resolved(), Shape::Record(..)) {
            (&mut record, "record")
        } else {
            continue;
        };
        if *seen {
            return Err(Problem::new(format!(
                "{at}/{keyword}/{index}: a second {kind} branch is not supported yet"
            )));
        }
        *seen = true;
    }
    Ok(())
}

/// The refusal of a union branch that is itself a union, which no read follows.
fn nested_union(at: &str, keyword: &str, index: usize) -> Problem {
    Problem::new(format!(
        "{at}/{keyword}/{index}: a union branch that is a union is not supported yet"
    ))
}

/// The shape a schema that writes no `type` implies: the atoms its `const` or
/// `enum` values belong to, with the values as the `enum` the validator
/// enforces. A schema with neither is empty, and `mt` doesn't support one yet.
pub(super) fn implied(
    entries: &Map<String, Value>,
    constraints: Constraints,
    at: &str,
) -> Result<Shape, Problem> {
    let Some(value) = entries.get("const").or_else(|| entries.get("enum")) else {
        return Err(Problem::new(format!(
            "{at}: an empty schema is not supported yet"
        )));
    };
    let values = match value {
        Value::Array(items) => items.as_slice(),
        other => std::slice::from_ref(other),
    };
    let mut names = Vec::with_capacity(values.len());
    for value in values {
        names.push(scalar_name(value, at)?);
    }
    refuse_inapplicable(entries, "a scalar", &SCALAR_READS, at)?;
    atom(&names, false, entries, constraints, at)
}

/// The `type` name a `const` or `enum` value belongs to.
fn scalar_name(value: &Value, at: &str) -> Result<&'static str, Problem> {
    match value {
        Value::Bool(_) => Ok("boolean"),
        Value::Number(num) if num.is_i64() || num.is_u64() => Ok("integer"),
        Value::Number(_) => Ok("number"),
        Value::String(_) => Ok("string"),
        Value::Null | Value::Array(_) | Value::Object(_) => Err(Problem::new(format!(
            "{at}: a `const` or `enum` value with no `type` is not supported yet"
        ))),
    }
}
