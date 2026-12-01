//! Every schema [`Shape::from_schema`] refuses, and the pointer it names, plus
//! the `$ref` a `type` may write and the file it reads. Two tests hold the
//! refusals a field's `type` draws after the read: a literal on a record, and a
//! schema the validator will not compile.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::json;

use super::{Atom, Shape};
use crate::config::field_names::validate_field_names;
use crate::config::tasks::{FieldConfig, TasksConfig};
use crate::problem::Problem;
use crate::test_support::{
    defaulted_field, exampled_field, tempdir, tempdir_with_files, valued_field,
};

/// `schema` read as a shape.
fn read(schema: &serde_json::Value) -> Shape {
    Shape::from_schema(schema).unwrap()
}

/// The refusal `schema` earns.
pub(super) fn refused(schema: &serde_json::Value) -> String {
    Shape::from_schema(schema).unwrap_err().text
}

/// `schema` read as a shape, with `dir` the directory a `$ref` resolves
/// against.
fn read_at(schema: &serde_json::Value, dir: &Path) -> Shape {
    Shape::from_schema_at(schema, dir).unwrap()
}

/// The refusal `schema` earns, with `dir` the directory a `$ref` resolves
/// against.
fn refused_at(schema: &serde_json::Value, dir: &Path) -> String {
    Shape::from_schema_at(schema, dir).unwrap_err().text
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

/// An open record is not supported yet, and a shape opens one.
#[test]
fn an_open_record_is_not_supported_yet() {
    assert_eq!(
        refused(&json!({"type": "object", "additionalProperties": true})),
        "#/additionalProperties: an open record is not supported yet"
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

/// A literal on a record says `mt` doesn't support it yet, and names no other
/// spelling.
#[test]
fn a_literal_on_a_record_is_not_supported_yet() {
    let record = Shape::record(BTreeMap::from([(
        "impact".to_owned(),
        Shape::atom(Atom::Number),
    )]));
    let cases: [(&str, FieldConfig); 3] = [
        ("enum", valued_field(record.clone(), &["a"])),
        ("default", defaulted_field(record.clone(), "a")),
        ("examples", exampled_field(record, "a")),
    ];
    for (key, field) in cases {
        let mut tasks = TasksConfig::default();
        tasks.fields.insert("x-goals".to_owned(), field);
        let drawn = validate_field_names(&tasks);
        assert_eq!(drawn.len(), 1, "{key}");
        assert_eq!(
            drawn.first().unwrap().text,
            format!("tasks.fields.x-goals.{key}: not supported yet"),
            "{key}"
        );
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

/// `propertyNames` holds a schema that no shape reads, and the gate reads it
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

/// A `format` `Mindtape` has no atom for earns a refusal. So does `path`
/// written as a `type` name in an array, which points at the format it means.
#[test]
fn a_format_is_refused_by_name() {
    assert_eq!(
        refused(&json!({"type": "string", "format": "email"})),
        "#/format: `email` is not supported yet"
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

/// A `$ref` reads the file it names, and the file's schema sets the shape and
/// the constraints. `describe` and `to_schema` keep the `$ref` the config wrote.
#[test]
fn a_reference_reads_the_file_it_names() {
    let dir = tempdir_with_files(&[(
        "schemas/x-points.json",
        r#"{"type": "integer", "minimum": 1}"#,
    )]);
    let shape = read_at(&json!({"$ref": "schemas/x-points.json"}), dir.path());
    assert!(shape.is_atom(Atom::Int));
    assert_eq!(shape.constraints().iter().count(), 1);
    assert_eq!(shape.describe(), "{ \"$ref\" = \"schemas/x-points.json\" }");
    assert_eq!(shape.to_schema(), json!({"$ref": "schemas/x-points.json"}));
}

/// A reference resolves transitively: `a.json` names `b.json`, and the walk
/// reads both.
#[test]
fn a_reference_resolves_transitively() {
    let dir = tempdir_with_files(&[
        ("a.json", r#"{"$ref": "b.json"}"#),
        ("b.json", r#"{"type": "string"}"#),
    ]);
    let shape = read_at(&json!({"$ref": "a.json"}), dir.path());
    assert!(shape.is_atom(Atom::String));
    assert_eq!(shape.describe(), "{ \"$ref\" = \"a.json\" }");
}

/// A file that reaches itself fails the load, naming the file.
#[test]
fn a_reference_cycle_is_refused() {
    let dir = tempdir_with_files(&[("self.json", r#"{"$ref": "self.json"}"#)]);
    let path = dir.path().join("self.json");
    assert_eq!(
        refused_at(&json!({"$ref": "self.json"}), dir.path()),
        format!(
            "{}: a `$ref` cycle is not supported yet",
            crate::display_path(&path)
        )
    );
}

/// The walk refuses a keyword beside `$ref`, and the refusal stops there.
#[test]
fn a_keyword_beside_a_reference_is_refused() {
    let dir = tempdir_with_files(&[("x.json", r#"{"type": "string"}"#)]);
    let problem =
        Shape::from_schema_at(&json!({"$ref": "x.json", "minimum": 1}), dir.path()).unwrap_err();
    assert_eq!(
        problem.text,
        "#: `$ref` beside `minimum` is not supported yet"
    );
    assert_eq!(problem.hint, None);
}

/// A `$ref` to a missing file fails, naming the path it resolved to.
#[test]
fn a_reference_to_a_missing_file_is_refused() {
    let dir = tempdir();
    let path = dir.path().join("schemas").join("gone.json");
    assert_eq!(
        refused_at(&json!({"$ref": "schemas/gone.json"}), dir.path()),
        format!(
            "{}: no such file; write the path relative to the config file",
            crate::display_path(&path)
        )
    );
}

/// A `$ref` to a file that isn't JSON fails, naming the path.
#[test]
fn a_reference_to_a_file_that_is_not_json_is_refused() {
    let dir = tempdir_with_files(&[("x.json", "not json")]);
    let text = refused_at(&json!({"$ref": "x.json"}), dir.path());
    assert!(text.contains("not JSON"), "{text}");
    assert!(text.contains("write a JSON Schema document"), "{text}");
}

/// A pointer into the same schema is a reference the subset cannot resolve.
#[test]
fn a_pointer_reference_is_refused() {
    let dir = tempdir();
    assert_eq!(
        refused_at(&json!({"$ref": "#/$defs/x"}), dir.path()),
        "#/$ref: a pointer into the same schema is not supported yet"
    );
}

/// The walk refuses a `$ref` that is not a path.
#[test]
fn a_reference_that_is_no_path_is_refused() {
    let dir = tempdir();
    assert_eq!(
        refused_at(&json!({"$ref": 1}), dir.path()),
        "#/$ref: `$ref` is a path"
    );
}
