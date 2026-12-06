//! The constraint check a field's `default` and `examples` meet: the compiled
//! validator behind the field's `type`, and the leaf path a refusal spells.
//!
//! The fixtures are `field_names_tests`'s. A case here reads the same
//! `[tasks.fields.<name>]` entry a case there does.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use serde_json::json;

use super::tests::{loaded_texts, tasks};
use crate::config::field_literal::FieldLiteral;
use crate::config::tasks::FieldConfig;
use crate::config::value_type::Shape;
use crate::test_support::keyed;

/// A field whose `type` is `schema`, with `examples` of `examples`.
fn schema_field(schema: &serde_json::Value, examples: Vec<FieldLiteral>) -> FieldConfig {
    FieldConfig {
        ty: Shape::from_schema(schema)
            .expect("the schema is in the subset")
            .into(),
        examples,
        ..FieldConfig::default()
    }
}

/// A record literal of `entries`.
fn record_literal(entries: &[(&str, FieldLiteral)]) -> FieldLiteral {
    FieldLiteral::Record(keyed(entries))
}

/// The schema a record example's leaf meets: `impact` between 1 and 10.
fn goals_schema() -> serde_json::Value {
    json!({
        "type": "object",
        "properties": {"impact": {"type": "integer", "minimum": 1, "maximum": 10}},
    })
}

/// A scalar example over the field's `maximum` fails the load, and the message
/// spells the key with the entry's index.
#[test]
fn a_scalar_example_over_its_maximum_is_refused() {
    let field = schema_field(
        &json!({"type": "integer", "minimum": 0, "maximum": 10}),
        vec![FieldLiteral::Int(99)],
    );
    assert_eq!(
        loaded_texts(&tasks("x-score", field)),
        ["tasks.fields.x-score.examples[0]: 99 is not at most 10"]
    );
}

/// A record example's every leaf meets the property's constraints, and the
/// message spells the leaf.
#[test]
fn a_record_example_leaf_over_its_maximum_is_refused() {
    let field = schema_field(
        &goals_schema(),
        vec![record_literal(&[("impact", FieldLiteral::Int(99))])],
    );
    assert_eq!(
        loaded_texts(&tasks("x-goals", field)),
        ["tasks.fields.x-goals.examples[0].impact: 99 is not at most 10"]
    );
}

/// A list example's every element meets the item type, and the message spells
/// the element.
#[test]
fn a_list_example_element_over_its_maximum_is_refused() {
    let field = schema_field(
        &json!({"type": "array", "items": {"type": "integer", "maximum": 10}}),
        vec![FieldLiteral::List(vec![
            FieldLiteral::Int(1),
            FieldLiteral::Int(99),
        ])],
    );
    assert_eq!(
        loaded_texts(&tasks("x-scores", field)),
        ["tasks.fields.x-scores.examples[0][1]: 99 is not at most 10"]
    );
}

/// A `default` meets the same check an example does.
#[test]
fn a_default_over_its_maximum_is_refused() {
    let field = FieldConfig {
        default: Some(FieldLiteral::Int(99)),
        ..schema_field(&json!({"type": "integer", "maximum": 10}), Vec::new())
    };
    assert_eq!(
        loaded_texts(&tasks("x-score", field)),
        ["tasks.fields.x-score.default: 99 is not at most 10"]
    );
}

/// An example outside the field's `enum` fails the load, and the message offers
/// the nearest allowed value.
#[test]
fn an_example_outside_the_enum_is_refused() {
    let field = schema_field(
        &json!({"type": "string", "enum": ["alpha", "beta"]}),
        vec![FieldLiteral::Str("gamma".to_owned())],
    );
    assert_eq!(
        loaded_texts(&tasks("x-machine", field)),
        ["tasks.fields.x-machine.examples[0]: `gamma` is not an allowed value"]
    );
}

/// The allowed values compare canonically, so an example the `enum` holds under
/// another spelling passes. A task's value meets the same comparison.
#[test]
fn an_example_the_enum_holds_canonically_passes() {
    let field = schema_field(
        &json!({"type": "string", "format": "date", "enum": ["2026-1-1"]}),
        vec![FieldLiteral::Str("2026-01-01".to_owned())],
    );
    assert!(loaded_texts(&tasks("x-due", field)).is_empty());
}

/// An example that misses the field's `pattern` fails the load.
#[test]
fn an_example_that_misses_the_pattern_is_refused() {
    let field = schema_field(
        &json!({"type": "string", "pattern": "^[a-z]+$"}),
        vec![FieldLiteral::Str("Alpha".to_owned())],
    );
    assert_eq!(
        loaded_texts(&tasks("x-machine", field)),
        ["tasks.fields.x-machine.examples[0]: \"Alpha\" does not match \"^[a-z]+$\""]
    );
}

/// A record example missing a `required` key fails the load, and the message
/// spells the key.
#[test]
fn a_record_example_missing_a_required_key_is_refused() {
    let field = schema_field(
        &json!({
            "type": "object",
            "properties": {"impact": {"type": "integer"}, "reason": {"type": "string"}},
            "required": ["reason"],
        }),
        vec![record_literal(&[("impact", FieldLiteral::Int(3))])],
    );
    assert_eq!(
        loaded_texts(&tasks("x-goals", field)),
        ["tasks.fields.x-goals.examples[0]: (\"impact\": 3) is missing \"reason\""]
    );
}

/// An example inside every constraint passes, so the check is not a blanket
/// refusal. A string entry parses through the type, and a list field's scalar
/// entry is the one-element list it fills.
#[test]
fn an_example_inside_the_constraints_passes() {
    let cases: [(&str, FieldConfig); 3] = [
        (
            "x-score",
            schema_field(
                &json!({"type": "integer", "minimum": 0, "maximum": 10}),
                vec![FieldLiteral::Int(3)],
            ),
        ),
        (
            "x-score",
            schema_field(
                &json!({"type": "integer", "minimum": 0, "maximum": 10}),
                vec![FieldLiteral::Str("3".to_owned())],
            ),
        ),
        (
            "x-owners",
            schema_field(
                &json!({"type": "array", "items": "string"}),
                vec![FieldLiteral::Str("alpha".to_owned())],
            ),
        ),
    ];
    for (name, field) in cases {
        assert!(loaded_texts(&tasks(name, field)).is_empty(), "{name}");
    }
}

/// A record example the validator holds passes, so the leaf check is not a
/// blanket refusal.
#[test]
fn a_record_example_inside_the_constraints_passes() {
    let field = schema_field(
        &goals_schema(),
        vec![record_literal(&[("impact", FieldLiteral::Int(3))])],
    );
    assert!(loaded_texts(&tasks("x-goals", field)).is_empty());
}

/// A list example's element outside the item `enum` fails the load, and the
/// message spells the element.
#[test]
fn a_list_example_element_outside_the_enum_is_refused() {
    let field = schema_field(
        &json!({"type": "array", "items": {"type": "string", "enum": ["alpha"]}}),
        vec![FieldLiteral::List(vec![
            FieldLiteral::Str("alpha".to_owned()),
            FieldLiteral::Str("gamma".to_owned()),
        ])],
    );
    assert_eq!(
        loaded_texts(&tasks("x-owners", field)),
        ["tasks.fields.x-owners.examples[0][1]: `gamma` is not an allowed value"]
    );
}

/// A keyword the sentence has no phrase for quotes the schema of the leaf it
/// refused.
#[test]
fn an_example_outside_a_length_quotes_the_schema() {
    let field = schema_field(
        &json!({"type": "string", "minLength": 3}),
        vec![FieldLiteral::Str("ab".to_owned())],
    );
    assert_eq!(
        loaded_texts(&tasks("x-machine", field)),
        [
            "tasks.fields.x-machine.examples[0]: \"ab\" is outside `type = { type = \"string\", minLength = 3 }`"
        ]
    );
}
