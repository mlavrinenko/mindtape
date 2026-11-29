#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use super::{check, load_refs};
use crate::test_support::{tempdir, write_file};
use serde_json::json;
use std::path::Path;

/// A directory no test writes to, for a schema with no `$ref`.
fn nowhere() -> &'static Path {
    Path::new("/nonexistent-config-dir")
}

#[test]
fn accepts_every_allowed_keyword() {
    let schema = json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$comment": "carried",
        "title": "a title",
        "description": "a description",
        "deprecated": true,
        "default": 1,
        "examples": [1],
        "type": "object",
        "format": "date",
        "properties": {"a": {"type": "string"}},
        "required": ["a"],
        "additionalProperties": {"type": "string"},
        "items": {"type": "string"},
        "enum": [{"a": "b"}],
        "const": {"a": "b"},
        "$ref": "#/$defs/x",
        "$defs": {"x": {"type": "string"}},
        "minLength": 1,
        "maxLength": 2,
        "pattern": "^a$",
        "minimum": 0,
        "maximum": 1,
        "exclusiveMinimum": 0,
        "exclusiveMaximum": 1,
        "multipleOf": 2,
        "minItems": 0,
        "maxItems": 1,
        "uniqueItems": true,
        "minProperties": 0,
        "maxProperties": 1,
        "propertyNames": {"pattern": "^a$"},
        "dependentRequired": {"a": ["b"]},
    });
    assert!(check(&schema, "tasks.fields.x.type", nowhere()).is_empty());
}

#[test]
fn refuses_one_of_with_the_workaround() {
    let schema = json!({"oneOf": [{"type": "string"}]});
    let problems = check(&schema, "tasks.fields.x.type", nowhere());
    assert_eq!(problems.len(), 1);
    assert!(
        problems[0].text.starts_with(
            "tasks.fields.x.type.oneOf: `oneOf` is not in the subset; write `type = \
             [\"string\",\"object\"]`"
        ),
        "{}",
        problems[0].text
    );
    assert!(
        problems[0].text.contains("[[tasks.rules]]"),
        "{}",
        problems[0].text
    );
}

#[test]
fn suggests_a_near_miss_keyword() {
    let schema = json!({"propertes": {"a": {"type": "string"}}});
    let problems = check(&schema, "tasks.fields.x.type", nowhere());
    assert_eq!(
        problems[0].text,
        "tasks.fields.x.type.propertes: unknown keyword: `propertes`; use one of the \
         subset's keywords"
    );
    let unknown = problems[0].unknown.as_ref().expect("a suggestion");
    assert_eq!(unknown.nearest.as_deref(), Some("properties"));
    assert_eq!(unknown.names.len(), 32);
}

#[test]
fn recurses_into_a_referenced_file() {
    let dir = tempdir();
    write_file(
        dir.path(),
        "schemas/x-goals.json",
        r#"{"properties": {"effect": {"oneOf": [{"type": "string"}]}}}"#,
    );
    let schema = json!({"$ref": "schemas/x-goals.json"});
    let problems = check(&schema, "tasks.fields.x.type", dir.path());
    assert_eq!(problems.len(), 1);
    assert!(
        problems[0]
            .text
            .starts_with("schemas/x-goals.json#/properties/effect: `oneOf` is not"),
        "{}",
        problems[0].text
    );
}

#[test]
fn reports_a_missing_file() {
    let dir = tempdir();
    let schema = json!({"$ref": "schemas/gone.json"});
    let problems = check(&schema, "tasks.fields.x.type", dir.path());
    let path = crate::display_path(dir.path().join("schemas").join("gone.json"));
    assert_eq!(
        problems,
        [crate::problem::Problem::new(format!(
            "{path}: no such file; write the path relative to the config file"
        ))]
    );
}

#[test]
fn a_reference_cycle_ends() {
    let dir = tempdir();
    write_file(dir.path(), "a.json", r#"{"$ref": "b.json"}"#);
    write_file(dir.path(), "b.json", r#"{"$ref": "a.json"}"#);
    let schema = json!({"$ref": "a.json"});
    assert!(check(&schema, "tasks.fields.x.type", dir.path()).is_empty());
    assert_eq!(load_refs(&schema, dir.path()).expect("both read").len(), 2);
}

#[test]
fn a_parent_step_resolves_against_the_config_directory() {
    let dir = tempdir();
    write_file(dir.path(), "shared/x.json", r#"{"not": {}}"#);
    let schema = json!({"$ref": "../shared/x.json"});
    let problems = check(&schema, "tasks.fields.x.type", &dir.path().join("schemas"));
    assert_eq!(problems.len(), 1);
    assert!(
        problems[0]
            .text
            .starts_with("../shared/x.json#: `not` is not"),
        "{}",
        problems[0].text
    );
}
