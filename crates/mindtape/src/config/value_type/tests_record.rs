//! The [`Record`] and [`Constraints`] accessors a caller reads.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::json;

use super::{Atom, Shape};

/// `schema` read as a shape.
fn read(schema: &serde_json::Value) -> Shape {
    Shape::from_schema(schema).unwrap()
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
    assert!(record.required().contains("x"));
    assert_eq!(record.additional(), None);
    let open = read(&json!({"type": "object", "additionalProperties": "string"}));
    let Shape::Record(record, _) = &open else {
        panic!("a record");
    };
    assert_eq!(record.additional(), Some(&Shape::atom(Atom::String)));
    assert_eq!(
        open.describe(),
        "{ type = \"object\", additionalProperties = \"string\" }"
    );
    assert_eq!(
        closed.to_schema(),
        json!({
            "type": "object",
            "properties": {"x": {"type": "number"}},
            "required": ["x"],
            "additionalProperties": false
        })
    );
    assert_eq!(
        Shape::record(BTreeMap::new()).to_schema(),
        json!({"type": "object", "additionalProperties": false})
    );
}

/// A closed record's schema says what the shape check does: the compiled
/// validator refuses a key the record doesn't declare.
#[test]
fn a_closed_record_compiles_closed() {
    let shape = read(&json!({
        "type": "object",
        "properties": {"effect": "string"}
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
