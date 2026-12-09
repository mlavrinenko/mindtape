//! Every schema [`Shape::from_schema`] refuses, and the pointer it names. Two
//! tests hold the refusals a field's `type` draws after the read: a literal on
//! a record, and a schema the validator will not compile.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::json;
use typst_harvest::HVal;

use super::{Atom, Shape};
use crate::config::Config;
use crate::config::field_names::validate_field_names;
use crate::config::tasks::TasksConfig;
use crate::problem::Problem;
use crate::test_support::{defaulted_field, dict, exampled_field, valued_field};

/// `schema` read as a shape.
fn read(schema: &serde_json::Value) -> Shape {
    Shape::from_schema(schema).unwrap()
}

/// The refusal `schema` earns.
pub(super) fn refused(schema: &serde_json::Value) -> String {
    Shape::from_schema(schema).unwrap_err().text
}

/// `tasks` as a config built in memory, which carries no compiled validator.
fn config(tasks: &TasksConfig) -> Config {
    Config {
        tasks: tasks.clone(),
        ..Config::default()
    }
}

/// A bare value that is no schema at all.
#[test]
fn a_bare_value_that_is_no_schema_is_refused() {
    assert_eq!(
        refused(&json!(true)),
        "#: a boolean schema is not supported yet"
    );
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

/// `mt` has no shape for `null` alone, and a schema with no shape is empty.
#[test]
fn a_type_that_names_no_shape_is_refused() {
    assert_eq!(
        refused(&json!("null")),
        "#/type: `null` alone is not supported yet"
    );
    let empty = Shape::from_schema(&json!({})).unwrap_err();
    assert_eq!(empty.text, "#: an empty schema is not supported yet");
    assert_eq!(empty.hint, None);
    assert_eq!(
        refused(&json!({"description": "x"})),
        "#: an empty schema is not supported yet"
    );
}

/// `format` on a non-string is a shape the subset doesn't carry.
#[test]
fn a_format_on_a_non_string_is_refused() {
    assert_eq!(
        refused(&json!({"type": "integer", "format": "date"})),
        "#/format: `format` on `integer` is not supported yet"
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

/// `additionalProperties = true` opens a record to any name, and a shape opens
/// one to that shape.
#[test]
fn an_open_record_answers_every_name() {
    let open = read(&json!({"type": "object", "additionalProperties": true}));
    assert!(open.accepts(&dict(&[("anything", HVal::Int(1))])));
    let shaped = read(&json!({"type": "object", "additionalProperties": "string"}));
    assert_eq!(
        shaped.field("anything"),
        Some(&Shape::atom(super::Atom::String))
    );
}

/// `const` and `enum` cannot both appear, and `const` stands for the
/// one-element `enum` it means.
#[test]
fn a_const_and_an_enum_cannot_both_be_written() {
    assert_eq!(
        refused(&json!({"type": "string", "enum": ["a"], "const": "a"})),
        "#/const: `const` beside `enum` is not supported yet"
    );
    assert_eq!(
        read(&json!({"type": "string", "const": "a"})).to_schema(),
        json!({"type": "string", "enum": ["a"]})
    );
}

/// A `null` inside a constraint is a shape the subset doesn't carry.
#[test]
fn a_null_in_a_constraint_is_not_supported_yet() {
    assert_eq!(
        refused(&json!({"type": "string", "enum": ["a", null]})),
        "#/enum: `null` is not supported yet"
    );
    assert_eq!(
        refused(&json!({"type": "string", "default": {"a": null}})),
        "#/default: `null` is not supported yet"
    );
}

/// A record's `enum` says `mt` doesn't support it yet, and doesn't specify
/// another spelling. Its `default` and `examples` read a record literal, so
/// neither draws a refusal.
#[test]
fn an_enum_on_a_record_is_not_supported_yet() {
    let record = Shape::record(BTreeMap::from([(
        "impact".to_owned(),
        Shape::atom(Atom::Number),
    )]));
    let mut tasks = TasksConfig::default();
    tasks
        .fields
        .insert("x-goals".to_owned(), valued_field(record.clone(), &["a"]));
    let drawn = validate_field_names(&config(&tasks));
    assert_eq!(drawn.len(), 1);
    assert_eq!(
        drawn.first().unwrap().text,
        "tasks.fields.x-goals.enum: not supported yet"
    );
    for field in [
        defaulted_field(record.clone(), "a"),
        exampled_field(record, "a"),
    ] {
        let mut tasks = TasksConfig::default();
        tasks.fields.insert("x-goals".to_owned(), field);
        assert!(validate_field_names(&config(&tasks)).is_empty());
    }
}

/// A schema the validator will not compile says so in `mt`'s own words, and
/// the library's message stays out.
#[test]
fn a_schema_the_validator_refuses_quotes_no_library_text() {
    let problem = crate::config::schema_validator::compile(
        &json!({"type": "string", "pattern": "("}),
        Path::new("/nonexistent-config-dir"),
    )
    .unwrap_err();
    assert_eq!(problem.text, "#: not a schema the validator accepts");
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
        "#: `array` without `items` is not supported yet"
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
/// the keyword and saying `mt` doesn't support it yet.
#[test]
fn an_unknown_keyword_is_refused_by_name() {
    let text = refused(&json!({"type": "object", "properties": {"effect": {"allOf": []}}}));
    assert_eq!(
        text,
        "#/properties/effect/allOf: `allOf` is not supported yet"
    );
}

/// `propertyNames` holds a schema the walk doesn't read. The gate reads it here
/// all the same.
#[test]
fn a_keyword_under_property_names_is_refused_by_name() {
    let text = refused(&json!({
        "type": "object",
        "additionalProperties": "string",
        "propertyNames": {"allOf": [{"pattern": "^a"}]}
    }));
    assert_eq!(text, "#/propertyNames/allOf: `allOf` is not supported yet");
}

/// A union of two shapes is no shape, and the refusal says so.
#[test]
fn a_union_of_shapes_is_refused() {
    assert_eq!(
        refused(&json!({"type": ["string", "object"]})),
        "#/type: a union of shapes is not supported yet"
    );
}

/// A `format` `Mindtape` has no atom for earns a refusal that lists the ones
/// it reads. So does `path` written as a `type` name in an array, which points
/// at the format it means.
#[test]
fn a_format_is_refused_by_name() {
    let problem = Shape::from_schema(&json!({"type": "string", "format": "email"})).unwrap_err();
    assert_eq!(problem.text, "#/format: `email` is not supported yet");
    assert_eq!(
        problem.hint.as_deref(),
        Some("use one of `path`, `date` or `date-time`")
    );
    assert_eq!(
        refused(&json!({"type": ["path"]})),
        "#/type: `path` is a shorthand"
    );
}

/// A structural keyword that does not apply to the shape's `type` earns a
/// refusal saying it is not supported yet, rather than dropping out of
/// `describe` and `to_schema`.
#[test]
fn an_inapplicable_structural_keyword_is_refused() {
    assert_eq!(
        refused(&json!({
            "type": "array",
            "items": "string",
            "properties": {"a": "string"}
        })),
        "#/properties: `properties` on an array is not supported yet"
    );
    assert_eq!(
        refused(&json!({"type": "object", "items": "string"})),
        "#/items: `items` on an object is not supported yet"
    );
    assert_eq!(
        refused(&json!({"type": "string", "required": ["a"]})),
        "#/required: `required` on a scalar is not supported yet"
    );
}

/// The refusal a `type` of `"string"` earns when it writes `$schema = uri`.
fn refused_schema(uri: &str) -> Problem {
    Shape::from_schema(&json!({"$schema": uri, "type": "string"})).unwrap_err()
}

/// A `$schema` naming another dialect draws a refusal at its pointer, and no
/// hint.
#[test]
fn a_schema_naming_another_draft_draws_a_refusal() {
    let problem = refused_schema("http://json-schema.org/draft-07/schema#");
    assert_eq!(
        problem.text,
        "#/$schema: `$schema` names draft-07, which is not supported yet"
    );
    assert_eq!(problem.hint, None);
    assert_eq!(
        refused_schema("https://json-schema.org/draft/2019-09/schema").text,
        "#/$schema: `$schema` names draft 2019-09, which is not supported yet"
    );
}

/// A `$schema` naming a URL no dialect answers draws the same refusal, and no
/// message from the validator reaches the user.
#[test]
fn a_schema_naming_an_unknown_url_draws_a_refusal() {
    let problem = refused_schema("https://example.com/nope");
    assert_eq!(
        problem.text,
        "#/$schema: `$schema` names 'https://example.com/nope', which is not supported yet"
    );
    assert_eq!(problem.hint, None);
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
        "#/properties/a/$schema: `$schema` names draft-07, which is not supported yet"
    );
    assert_eq!(
        refused(&json!({
            "type": "array",
            "items": {"$schema": "https://example.com/nope", "type": "string"}
        })),
        "#/items/$schema: `$schema` names 'https://example.com/nope', which is not supported yet"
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
