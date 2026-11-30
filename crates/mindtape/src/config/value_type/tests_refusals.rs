//! Every schema [`Shape::from_schema`] refuses, and the pointer it names.
#![allow(clippy::unwrap_used)]

use serde_json::json;

use super::Shape;
use crate::problem::Problem;

/// `schema` read as a shape.
fn read(schema: &serde_json::Value) -> Shape {
    Shape::from_schema(schema).unwrap()
}

/// The refusal `schema` earns.
fn refused(schema: &serde_json::Value) -> String {
    Shape::from_schema(schema).unwrap_err().text
}

/// A bare value that is no schema at all.
#[test]
fn a_bare_value_that_is_no_schema_is_refused() {
    assert_eq!(refused(&json!(true)), "#: a boolean is not a schema");
    assert_eq!(
        refused(&json!(null)),
        "#: a schema is a type name or a table"
    );
    assert_eq!(refused(&json!(1)), "#: a schema is a type name or a table");
}

/// A `type` that is neither a name nor an array of names.
#[test]
fn a_type_that_is_no_name_is_refused() {
    assert_eq!(
        refused(&json!({"type": 1})),
        "#/type: `type` is an array of names"
    );
    assert_eq!(
        refused(&json!({"type": [1]})),
        "#/type: `type` is an array of names"
    );
}

/// `null` alone is no shape, and a missing `type` is no schema.
#[test]
fn a_type_that_names_no_shape_is_refused() {
    assert_eq!(refused(&json!("null")), "#/type: `null` alone is no shape");
    assert_eq!(
        refused(&json!({"description": "x"})),
        "#: `type` is missing"
    );
}

/// `format` applies to a string alone.
#[test]
fn a_format_on_a_non_string_is_refused() {
    assert_eq!(
        refused(&json!({"type": "integer", "format": "path"})),
        "#/format: `format` applies to a string, not `integer`"
    );
}

/// `properties` is a table of shapes, and `required` is an array of names.
#[test]
fn a_properties_or_required_of_the_wrong_kind_is_refused() {
    assert_eq!(
        refused(&json!({"type": "object", "properties": 1})),
        "#/properties: `properties` is a table of shapes"
    );
    assert_eq!(
        refused(&json!({"type": "object", "required": 1})),
        "#/required: `required` is an array of names"
    );
    assert_eq!(
        refused(&json!({"type": "object", "required": [1]})),
        "#/required: `required` is an array of names"
    );
}

/// An open record takes a shape, and `true` is not one.
#[test]
fn an_open_record_takes_a_shape() {
    assert_eq!(
        refused(&json!({"type": "object", "additionalProperties": true})),
        "#/additionalProperties: an open record takes a shape"
    );
    let open = read(&json!({"type": "object", "additionalProperties": "string"}));
    assert_eq!(
        open.field("anything"),
        Some(&Shape::atom(super::Atom::String))
    );
}

/// `const` and `enum` cannot both appear, and `const` stands for the
/// one-element `enum` it means.
#[test]
fn a_const_and_an_enum_cannot_both_be_written() {
    assert_eq!(
        refused(&json!({"type": "string", "enum": ["a"], "const": "a"})),
        "#/const: `const` and `enum` cannot both be written"
    );
    assert_eq!(
        read(&json!({"type": "string", "const": "a"})).to_schema(),
        json!({"type": "string", "enum": ["a"]})
    );
}

/// A `null` inside a constraint has no spelling in a config.
#[test]
fn a_null_in_a_constraint_has_no_spelling() {
    assert_eq!(
        refused(&json!({"type": "string", "enum": [null]})),
        "#/enum: `null` has no spelling in a config"
    );
    assert_eq!(
        refused(&json!({"type": "string", "default": {"a": null}})),
        "#/default: `null` has no spelling in a config"
    );
}

/// A nested shape written as a bare name takes the same path as the table that
/// spells it.
#[test]
fn a_nested_shape_is_normalized() {
    assert_eq!(
        read(&json!({"type": "array", "items": "string"})),
        Shape::list(Shape::atom(super::Atom::String))
    );
    assert_eq!(
        read(&json!({
            "type": "object",
            "properties": {"a": "string"},
            "additionalProperties": "number"
        }))
        .to_schema(),
        json!({
            "type": "object",
            "properties": {"a": {"type": "string"}},
            "additionalProperties": {"type": "number"}
        })
    );
}

/// The old `Mindtape` names are not JSON Schema names. The refusal points at
/// the one to write instead.
#[test]
fn the_old_names_are_refused() {
    assert_eq!(refused(&json!("bool")), "#/type: 'bool' is not a type");
    assert_eq!(refused(&json!("int")), "#/type: 'int' is not a type");
}

/// An array with no `items` is any array in the standard, which `entry_type`
/// cannot answer.
#[test]
fn an_array_without_items_is_refused() {
    assert_eq!(
        refused(&json!({"type": "array"})),
        "#: an array needs `items`"
    );
}

/// `enum` inside `items` constrains each entry, and it reads back unchanged.
#[test]
fn an_enum_inside_items_is_read() {
    let shape = read(&json!({
        "type": "array",
        "items": {"type": "string", "enum": ["web-1", "web-2"]},
    }));
    assert_eq!(
        shape.describe(),
        "{ type = \"array\", items = { type = \"string\", enum = [\"web-1\", \"web-2\"] } }"
    );
}

/// `enum` beside `items` constrains the whole array, which is the standard's
/// reading, and it reads back unchanged.
#[test]
fn an_enum_beside_items_is_read() {
    let shape = read(&json!({
        "type": "array",
        "items": "string",
        "enum": [["web-1"], ["web-2"]],
    }));
    assert_eq!(
        shape.describe(),
        "{ type = \"array\", items = \"string\", enum = [[\"web-1\"], [\"web-2\"]] }"
    );
}

/// A keyword outside the subset earns a refusal at its JSON pointer, naming
/// the keyword and the workaround that works.
#[test]
fn an_unknown_keyword_is_refused_by_name() {
    let text = refused(&json!({"type": "object", "properties": {"effect": {"oneOf": []}}}));
    assert!(
        text.starts_with(
            "#/properties/effect/oneOf: `oneOf` is not in the subset; write `type = \
             [\"string\",\"object\"]`"
        ),
        "{text}"
    );
}

/// A union of two shapes is no shape, and the refusal says so.
#[test]
fn a_union_of_shapes_is_refused() {
    assert_eq!(
        refused(&json!({"type": ["string", "object"]})),
        "#/type: a union of shapes is not in the subset"
    );
}

/// A `format` `Mindtape` has no atom for earns a refusal. So does `path`
/// written as a `type` name in an array, which points at the format it means.
#[test]
fn a_format_is_refused_by_name() {
    assert_eq!(
        refused(&json!({"type": "string", "format": "email"})),
        "#/format: 'email' is not a format"
    );
    assert_eq!(
        refused(&json!({"type": ["path"]})),
        "#/type: `path` is a shorthand"
    );
}

/// A structural keyword that does not apply to the shape's `type` earns a
/// refusal, rather than dropping out of `describe` and `to_schema`.
#[test]
fn an_inapplicable_structural_keyword_is_refused() {
    assert_eq!(
        refused(&json!({
            "type": "array",
            "items": "string",
            "properties": {"a": "string"}
        })),
        "#/properties: `properties` does not apply to an array"
    );
    assert_eq!(
        refused(&json!({"type": "object", "items": "string"})),
        "#/items: `items` does not apply to an object"
    );
    assert_eq!(
        refused(&json!({"type": "string", "required": ["a"]})),
        "#/required: `required` does not apply to a scalar"
    );
}

/// The refusal a `type` of `"string"` earns when it writes `$schema = uri`.
fn refused_schema(uri: &str) -> Problem {
    Shape::from_schema(&json!({"$schema": uri, "type": "string"})).unwrap_err()
}

/// The hint every `$schema` refusal carries: the one URI the subset follows.
const DRAFT_HINT: &str =
    "write `$schema = \"https://json-schema.org/draft/2020-12/schema\"`, or drop the key";

/// A `$schema` naming another dialect draws a refusal at its pointer, and the
/// hint points at the URI the subset follows.
#[test]
fn a_schema_naming_another_draft_draws_a_refusal() {
    let problem = refused_schema("http://json-schema.org/draft-07/schema#");
    assert_eq!(problem.text, "#/$schema: `$schema` names draft-07");
    assert_eq!(problem.hint.as_deref(), Some(DRAFT_HINT));
    assert_eq!(
        refused_schema("https://json-schema.org/draft/2019-09/schema").text,
        "#/$schema: `$schema` names draft 2019-09"
    );
}

/// A `$schema` naming a URL no dialect answers draws the same refusal, and no
/// message from the validator reaches the user.
#[test]
fn a_schema_naming_an_unknown_url_draws_a_refusal() {
    let problem = refused_schema("https://example.com/nope");
    assert_eq!(
        problem.text,
        "#/$schema: `$schema` names 'https://example.com/nope' is not a schema `mt` reads"
    );
    assert_eq!(problem.hint.as_deref(), Some(DRAFT_HINT));
}

/// The one dialect the subset follows rides along as an annotation, and a
/// `$schema` that is no URI draws a refusal at its pointer.
#[test]
fn the_draft_2020_12_schema_rides_along() {
    let schema = json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "type": "string"
    });
    assert_eq!(read(&schema).to_schema(), schema);
    assert_eq!(
        refused(&json!({"$schema": 1, "type": "string"})),
        "#/$schema: `$schema` is a URI, not '1'"
    );
}

/// `walk` recurses, so a `$schema` nested in `properties` or `items` draws the
/// same refusal at its own pointer.
#[test]
fn a_nested_schema_naming_another_draft_draws_a_refusal() {
    assert_eq!(
        refused(&json!({
            "type": "object",
            "properties": {"a": {
                "$schema": "http://json-schema.org/draft-07/schema#",
                "type": "string"
            }}
        })),
        "#/properties/a/$schema: `$schema` names draft-07"
    );
    assert_eq!(
        refused(&json!({
            "type": "array",
            "items": {"$schema": "https://example.com/nope", "type": "string"}
        })),
        "#/items/$schema: `$schema` names 'https://example.com/nope' is not a schema `mt` reads"
    );
}

/// A refusal carries its next step as a hint, so a caller that prints hints
/// shows it under the problem.
#[test]
fn a_refusal_carries_its_next_step() {
    let problem = Shape::from_schema(&json!("bool")).unwrap_err();
    assert_eq!(problem.text, "#/type: 'bool' is not a type");
    assert_eq!(problem.hint.as_deref(), Some("write `boolean`"));
}

/// A refusal with no next step reaches serde as its text alone.
#[test]
fn a_refusal_without_a_hint_keeps_its_text() {
    let message = toml::from_str::<Shape>("type = \"object\"\nproperties = 1")
        .unwrap_err()
        .to_string();
    assert!(
        message.contains("#/properties: `properties` is a table of shapes"),
        "{message}"
    );
}

/// A misspelled keyword draws the nearest allowed name, and the suggestion
/// survives the serde boundary the config error crosses.
#[test]
fn a_misspelled_keyword_draws_the_nearest_name() {
    let message = toml::from_str::<Shape>("type = \"string\"\nminimun = 1")
        .unwrap_err()
        .to_string();
    assert!(
        message.contains("#/minimun: unknown keyword: `minimun`; did you mean minimum?"),
        "{message}"
    );
}
