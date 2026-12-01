//! The union a field's `type` spells with `oneOf` or `anyOf`: the reads that
//! follow one branch, the spelling `describe` and `to_schema` print, and the
//! unions the load refuses.
#![allow(clippy::unwrap_used)]

use serde_json::json;
use typst_harvest::HVal;

use super::tests::read;
use super::tests_refusals::refused;
use super::{Atom, Shape, UnionKind};
use crate::test_support::{dict, text};

/// A union of a string and a record with a reason.
fn leaf() -> Shape {
    read(&json!({
        "oneOf": [
            {"type": "string"},
            {"type": "object", "properties": {"reason": "string"}}
        ]
    }))
}

/// A union of two shapes, where a leaf is `neutral` bare or a record with a
/// reason. The reads that need one branch follow the branch of their kind.
#[test]
fn a_union_reads_each_branch() {
    let ty = read(&json!({
        "oneOf": [
            {"const": "neutral"},
            {"type": "object", "properties": {"reason": "string"}, "required": ["reason"]}
        ]
    }));
    assert!(!ty.is_scalar());
    assert!(!ty.is_list());
    assert_eq!(ty.field("reason"), Some(&Shape::atom(Atom::String)));
    assert_eq!(ty.field("effect"), None);
    assert_eq!(
        ty.entry_type(),
        Some(&read(&json!({"type": "string", "enum": ["neutral"]})))
    );
    assert_eq!(
        ty.parse_text("neutral"),
        Some(HVal::Str("neutral".to_owned()))
    );
    assert!(ty.accepts(&text("neutral")));
    assert!(ty.accepts(&dict(&[("reason", text("helps"))])));
    assert!(!ty.accepts(&HVal::Int(1)));
    assert_eq!(
        ty.describe(),
        "{ oneOf = [{ type = \"string\", enum = [\"neutral\"] }, \
         { type = \"object\", properties = { reason = \"string\" }, required = [\"reason\"] }] }"
    );
}

/// `anyOf` reads as `oneOf` does, and `describe` and `to_schema` keep the
/// keyword the config wrote.
#[test]
fn any_of_reads_as_one_of_does() {
    let ty = read(&json!({
        "anyOf": [
            {"type": "string", "enum": ["neutral"]},
            {"type": "object", "properties": {"reason": "string"}}
        ]
    }));
    assert_eq!(
        ty,
        Shape::union(
            vec![
                read(&json!({"type": "string", "enum": ["neutral"]})),
                read(&json!({"type": "object", "properties": {"reason": "string"}})),
            ],
            UnionKind::AnyOf
        )
    );
    assert_eq!(
        ty.describe(),
        "{ anyOf = [{ type = \"string\", enum = [\"neutral\"] }, \
         { type = \"object\", properties = { reason = \"string\" } }] }"
    );
    assert_eq!(
        ty.to_schema(),
        json!({
            "anyOf": [
                {"type": "string", "enum": ["neutral"]},
                {
                    "type": "object",
                    "properties": {"reason": {"type": "string"}},
                    "additionalProperties": false
                }
            ]
        })
    );
}

/// A union written back as a schema reads as the same shape.
#[test]
fn a_union_round_trips_through_to_schema() {
    let schema = json!({
        "oneOf": [
            {"type": "string", "enum": ["neutral"]},
            {
                "type": "object",
                "properties": {"reason": {"type": "string"}},
                "required": ["reason"],
                "additionalProperties": false
            }
        ]
    });
    let ty = read(&schema);
    assert_eq!(ty.to_schema(), schema);
    assert_eq!(read(&ty.to_schema()), ty);
}

/// A `const` or an `enum` with no `type` names the atoms its values belong to,
/// and the values ride along as the `enum` the validator enforces.
#[test]
fn a_const_without_a_type_names_its_atom() {
    let cases = [
        (
            json!({"const": "neutral"}),
            json!({"type": "string", "enum": ["neutral"]}),
        ),
        (
            json!({"enum": ["a", 1]}),
            json!({"type": ["string", "integer"], "enum": ["a", 1]}),
        ),
        (json!({"const": 1}), json!({"type": "integer", "enum": [1]})),
        (
            json!({"const": 1.5}),
            json!({"type": "number", "enum": [1.5]}),
        ),
        (
            json!({"const": true}),
            json!({"type": "boolean", "enum": [true]}),
        ),
    ];
    for (schema, want) in cases {
        assert_eq!(read(&schema), read(&want), "{schema}");
    }
}

/// A union of one branch stays a union, so `describe` prints the keyword the
/// config wrote.
#[test]
fn a_union_of_one_branch_keeps_its_keyword() {
    let ty = read(&json!({"oneOf": [{"type": "string"}]}));
    assert_eq!(ty.describe(), "{ oneOf = [\"string\"] }");
    assert!(!ty.is_scalar());
    assert_eq!(ty.parse_text("x"), Some(HVal::Str("x".to_owned())));
}

/// A union carries the keywords beside its own, which the validator reads.
#[test]
fn a_union_carries_its_own_constraints() {
    let ty = read(&json!({
        "oneOf": [{"type": "string"}, {"type": "object"}],
        "description": "a leaf"
    }));
    assert_eq!(ty.constraints().iter().count(), 1);
    assert_eq!(
        ty.describe(),
        "{ oneOf = [\"string\", { type = \"object\" }], description = \"a leaf\" }"
    );
}

/// A writer that expands an `enum` reaches the branch a text entry takes.
#[test]
fn a_union_writes_its_entry_constraints_to_the_scalar_branch() {
    let mut ty = leaf();
    ty.entry_constraints_mut().insert("enum", json!(["a"]));
    assert_eq!(
        ty.describe(),
        "{ oneOf = [{ type = \"string\", enum = [\"a\"] }, \
         { type = \"object\", properties = { reason = \"string\" } }] }"
    );
}

/// A union with no scalar branch writes its own keywords, the shape a writer
/// reaches when no branch holds one entry.
#[test]
fn a_union_without_a_scalar_branch_writes_its_own_constraints() {
    let mut ty = read(&json!({
        "oneOf": [{"type": "array", "items": "string"}, {"type": "object"}]
    }));
    ty.entry_constraints_mut().insert("description", json!("x"));
    assert_eq!(
        ty.describe(),
        "{ oneOf = [{ type = \"array\", items = \"string\" }, { type = \"object\" }], \
         description = \"x\" }"
    );
}

/// A union whose branches give a read more than one branch to follow draws a
/// refusal, and the refusal specifies the branch that does it.
#[test]
fn a_union_a_read_cannot_answer_is_refused() {
    assert_eq!(
        refused(&json!({"oneOf": [{"type": "string"}, {"type": "integer"}]})),
        "#/oneOf/1: a second scalar branch is not supported yet"
    );
    assert_eq!(
        refused(&json!({
            "anyOf": [
                {"type": "object", "properties": {"a": "string"}},
                {"type": "object", "properties": {"b": "string"}}
            ]
        })),
        "#/anyOf/1: a second record branch is not supported yet"
    );
}

/// A union of a scalar and a record satisfies every read, and it loads.
#[test]
fn a_union_of_a_scalar_and_a_record_loads() {
    let shape = leaf();
    assert_eq!(shape.field("reason"), Some(&Shape::atom(Atom::String)));
    assert_eq!(
        shape.parse_text("x"),
        Some(typst_harvest::HVal::Str("x".to_owned()))
    );
}

/// A keyword that specifies a shape beside the union keyword is a conjunction
/// the subset cannot express, and the refusal says it is not supported yet.
#[test]
fn a_shape_keyword_beside_a_union_is_refused() {
    assert_eq!(
        refused(&json!({"type": "string", "oneOf": [{"type": "string"}]})),
        "#/type: `type` on a union is not supported yet"
    );
    assert_eq!(
        refused(&json!({"oneOf": [{"type": "string"}], "properties": {"a": "string"}})),
        "#/properties: `properties` on a union is not supported yet"
    );
}

/// Both union keywords apply at once in the standard, which is a shape the
/// subset cannot express.
#[test]
fn one_of_beside_any_of_is_refused() {
    assert_eq!(
        refused(&json!({"oneOf": [{"type": "string"}], "anyOf": [{"type": "string"}]})),
        "#: `oneOf` beside `anyOf` is not supported yet"
    );
}

/// A union keyword takes an array of shapes.
#[test]
fn a_union_that_is_no_array_is_refused() {
    assert_eq!(
        refused(&json!({"oneOf": 1})),
        "#/oneOf: `oneOf` is an array of shapes"
    );
}

/// A union branch that is itself a union gives every read more than one branch
/// to follow.
#[test]
fn a_nested_union_is_refused() {
    assert_eq!(
        refused(&json!({"oneOf": [{"oneOf": [{"type": "string"}]}]})),
        "#/oneOf/0: a union branch that is a union is not supported yet"
    );
}

/// A `const` or an `enum` value that is no scalar has no shape to name without
/// a `type`.
#[test]
fn a_const_without_a_type_that_is_no_scalar_is_refused() {
    assert_eq!(
        refused(&json!({"const": {"a": 1}})),
        "#: a `const` or `enum` value with no `type` is not supported yet"
    );
    assert_eq!(
        refused(&json!({"enum": [[1]]})),
        "#: a `const` or `enum` value with no `type` is not supported yet"
    );
}

/// A union of shapes spells each branch, and a refusal states both.
#[test]
fn a_union_is_named_by_each_branch() {
    assert_eq!(leaf().named(), "one of a string or a record");
}
