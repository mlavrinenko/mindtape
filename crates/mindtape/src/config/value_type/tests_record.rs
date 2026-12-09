//! The [`Record`] and [`Constraints`] accessors a caller reads, and the
//! project's `[tasks.schema] additional-properties` over a record.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::json;

use super::{Atom, Shape};
use crate::test_support::{dict, text};

/// `schema` read as a shape.
fn read(schema: &serde_json::Value) -> Shape {
    Shape::from_schema(schema).unwrap()
}

/// The schema a record with one `a` leaf writes, carrying `additional` as its
/// `additionalProperties` value.
fn one_leaf(additional: &serde_json::Value) -> serde_json::Value {
    json!({
        "type": "object",
        "properties": {"a": {"type": "string"}},
        "additionalProperties": additional
    })
}

/// A record reports the names it requires and the shape it opens, and an open
/// record prints that shape.
#[test]
fn a_record_reports_its_required_names_and_its_open_shape() {
    let closed = read(&json!({
        "type": "object",
        "properties": {"x": "number"},
        "required": ["x"]
    }));
    let Shape::Record(record, _) = &closed else {
        panic!("a record");
    };
    assert_eq!(record.additional(), None);
    assert!(!record.allows_undeclared());
    let open = read(&json!({"type": "object", "additionalProperties": "string"}));
    let Shape::Record(record, _) = &open else {
        panic!("a record");
    };
    assert_eq!(record.additional(), Some(&Shape::atom(Atom::String)));
    assert!(record.allows_undeclared());
    assert_eq!(
        open.describe(),
        "{ type = \"object\", additionalProperties = \"string\" }"
    );
    assert_eq!(
        closed.to_schema(),
        json!({
            "type": "object",
            "properties": {"x": {"type": "number"}},
            "required": ["x"]
        })
    );
    assert_eq!(
        Shape::record(BTreeMap::new()).to_schema(),
        json!({"type": "object"})
    );
}

/// A `$ref` to an open record opens, and a union with one open branch opens.
/// A union of closed branches stays closed.
#[test]
fn a_reference_and_a_union_are_open_when_their_record_is() {
    let reference = Shape::Ref(
        Box::new(read(&json!({
            "type": "object",
            "additionalProperties": true
        }))),
        "x.json".to_owned(),
    );
    assert!(reference.allows_undeclared());
    let union = read(&json!({
        "oneOf": [
            {"type": "object", "additionalProperties": true},
            {"type": "string"}
        ]
    }));
    assert!(union.allows_undeclared());
    let closed = read(&json!({
        "oneOf": [
            {"type": "object", "properties": {"a": "string"}},
            {"type": "string"}
        ]
    }));
    assert!(!closed.allows_undeclared());
}

/// A record whose schema doesn't write `additionalProperties` takes the project's
/// `[tasks.schema] additional-properties`, and an open project accepts a key
/// the record doesn't declare. `to_schema` still writes only what the schema
/// wrote.
#[test]
fn a_record_reads_open_under_an_open_project() {
    let mut shape = read(&json!({"type": "object", "properties": {"a": "string"}}));
    assert!(!shape.accepts(&dict(&[("a", text("x")), ("b", text("y"))])));
    shape.apply_default(true);
    assert!(shape.accepts(&dict(&[("a", text("x")), ("b", text("y"))])));
    assert_eq!(
        shape.to_schema(),
        json!({"type": "object", "properties": {"a": {"type": "string"}}})
    );
}

/// A record whose schema writes `additionalProperties = false` stays closed
/// under an open project, and `to_schema` writes the keyword back.
#[test]
fn a_record_that_writes_false_stays_closed_under_an_open_project() {
    let mut shape = read(&json!({
        "type": "object",
        "properties": {"a": "string"},
        "additionalProperties": false
    }));
    shape.apply_default(true);
    assert!(!shape.accepts(&dict(&[("a", text("x")), ("b", text("y"))])));
    assert_eq!(shape.to_schema(), one_leaf(&json!(false)));
}

/// `additionalProperties = true` reads as open under either project setting,
/// and `to_schema` writes the keyword back.
#[test]
fn a_record_that_writes_true_reads_open() {
    for open in [false, true] {
        let mut shape = read(&json!({
            "type": "object",
            "properties": {"a": "string"},
            "additionalProperties": true
        }));
        shape.apply_default(open);
        assert!(shape.accepts(&dict(&[("a", text("x")), ("b", text("y"))])));
        assert_eq!(shape.to_schema(), one_leaf(&json!(true)));
    }
}

/// A record that writes `additionalProperties` prints the keyword back, as the
/// config spells it.
#[test]
fn a_record_that_writes_the_keyword_prints_it_back() {
    for (written, spelled) in [(json!(false), "false"), (json!(true), "true")] {
        let shape = read(&json!({
            "type": "object",
            "properties": {"a": "string"},
            "additionalProperties": written
        }));
        assert_eq!(
            shape.describe(),
            format!(
                "{{ type = \"object\", properties = {{ a = \"string\" }}, additionalProperties = {spelled} }}"
            )
        );
    }
}

/// A closed record's schema says what the shape check does: the compiled
/// validator refuses a key the record doesn't declare.
#[test]
fn a_closed_record_compiles_closed() {
    let shape = read(&json!({
        "type": "object",
        "properties": {"effect": "string"},
        "additionalProperties": false
    }));
    let validator = crate::config::schema_validator::compile(&shape.to_schema(), Path::new(""))
        .expect("the schema compiles");
    assert!(
        validator
            .refusal(&json!({"effect": "helps", "extra": "x"}), |_| false)
            .is_some()
    );
    assert!(
        validator
            .refusal(&json!({"effect": "helps"}), |_| false)
            .is_none()
    );
}

/// A constraint is readable, and an object one prints as a table.
#[test]
fn a_constraint_is_readable() {
    let ty = read(&json!({"type": "integer", "minimum": 1}));
    assert_eq!(ty.constraints().iter().next(), Some(("minimum", &json!(1))));
    assert_eq!(
        read(&json!({"type": "string", "default": {"a": 1}})).describe(),
        "{ type = \"string\", default = { a = 1 } }"
    );
}

/// A record carries its own constraints, which `describe` prints, and a list
/// carries none of its own.
#[test]
fn a_record_carries_its_constraints() {
    let ty = read(&json!({
        "type": "object",
        "properties": {"x": "number"},
        "description": "a goal"
    }));
    assert_eq!(ty.constraints().iter().count(), 1);
    assert_eq!(
        ty.describe(),
        "{ type = \"object\", properties = { x = \"number\" }, description = \"a goal\" }"
    );
    assert_eq!(
        Shape::list(Shape::atom(Atom::String))
            .constraints()
            .iter()
            .count(),
        0
    );
}
