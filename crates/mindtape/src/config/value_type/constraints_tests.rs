#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use serde_json::{Value, json};

use super::Constraints;
use crate::config::field_literal::FieldLiteral;
use crate::config::value_type::Shape;

/// A shape whose `enum` is `written` and whose resolved `values` is `values`.
fn shape(written: &Value, values: &Value) -> Shape {
    let schema = json!({"type": "string", "enum": written, "values": values});
    Shape::from_schema(&schema).unwrap()
}

/// A resolved shape prints the reference on `enum` and the expanded list on
/// `values`, and reads the expanded list as its effective enum.
#[test]
fn a_resolved_shape_keeps_the_written_enum_beside_its_values() {
    let ty = shape(&json!(["@dicts.actors"]), &json!(["agent", "max"]));
    assert_eq!(
        ty.constraints().enum_literals(),
        [
            FieldLiteral::Str("agent".into()),
            FieldLiteral::Str("max".into())
        ]
    );
    assert_eq!(ty.constraints().dicts(), ["actors"]);
    let schema = ty.to_schema();
    assert_eq!(
        schema,
        json!({
            "type": "string",
            "enum": ["@dicts.actors"],
            "values": ["agent", "max"],
        })
    );
    assert_eq!(Shape::from_schema(&schema).unwrap(), ty);
}

/// The parser refuses `values` beside no `enum`, because it never came from
/// the resolved view. It cannot become an authored spelling of `enum`.
#[test]
fn values_without_an_enum_is_refused() {
    let err = Shape::from_schema(&json!({"type": "string", "values": ["a"]})).unwrap_err();
    assert_eq!(
        err.text,
        "#/values: `values` is the expanded list `mt config show --resolved` prints"
    );
    assert!(err.hint.is_some());
}

/// The parser refuses `values` beside a literal `enum` too, because it would
/// silently win over it. Only a dictionary reference earns the resolved key.
#[test]
fn values_beside_a_literal_enum_is_refused() {
    let err =
        Shape::from_schema(&json!({"type": "string", "enum": ["a"], "values": ["b"]})).unwrap_err();
    assert!(err.text.contains("`values` is the expanded list"), "{err}");
}

/// `values` must be an array, and a resolved shape refuses anything else.
#[test]
fn values_must_be_an_array() {
    let err = Shape::from_schema(&json!({
        "type": "string",
        "enum": ["@dicts.x"],
        "values": "a"
    }))
    .unwrap_err();
    assert_eq!(err.text, "#/values: `values` is an array");
}

/// A written enum with a literal list prints only `enum`. An ordinary config
/// prints as it always did.
#[test]
fn a_literal_enum_writes_no_values() {
    let ty = Shape::from_schema(&json!({"type": "string", "enum": ["a"]})).unwrap();
    assert_eq!(ty.to_schema(), json!({"type": "string", "enum": ["a"]}));
}

/// `Constraints::iter` exposes only the effective keywords, and `insert` drops
/// a written reference list when it replaces `enum`.
#[test]
fn inserting_an_enum_drops_the_written_list() {
    let mut constraints = Constraints::default();
    constraints.set_enum(Some(json!(["@dicts.x"])), json!(["a"]));
    assert_eq!(constraints.dicts(), ["x"]);
    constraints.insert("enum", json!(["b"]));
    assert!(constraints.dicts().is_empty());
    assert_eq!(constraints.enum_literals(), [FieldLiteral::Str("b".into())]);
}
